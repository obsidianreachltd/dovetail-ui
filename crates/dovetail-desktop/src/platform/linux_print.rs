//! Printing on Linux and the other Unix systems (M24, D0034), through the
//! desktop's printing portal, `org.freedesktop.portal.Print`. Where there
//! is none, `dovetail-print` shows its own dialog and prints with `lp`.
//!
//! `PreparePrint` shows the system's print dialog, with its page setup, and
//! gives the settings chosen and a token. The pages are then drawn for the
//! paper chosen, written to PDF, and handed to `Print` as a file
//! descriptor, with the token so the dialog is not shown again.
//!
//! The calls block the UI thread while the dialog is open, as the modal
//! dialogs on Windows and macOS do. Where no one is choosing, the bus and
//! the portal have a few seconds to answer.

use std::cell::{Cell, RefCell};
use std::io;
use std::os::fd::{AsFd, BorrowedFd};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use dovetail_core::Callback;
use dovetail_print::{
  Margins, Orientation, PageSetup, Paper, PrintError, PrintJob, PrintOutcome,
  Printer, mm, write_pdf,
};

use crate::dbus::{Connection, Kind, Message, Value, reply_body};

/// The portal's bus name and object.
const DESKTOP: &str = "org.freedesktop.portal.Desktop";
const DESKTOP_PATH: &str = "/org/freedesktop/portal/desktop";
/// The portal's printing interface.
const PRINT: &str = "org.freedesktop.portal.Print";
/// The interface of the requests the portal answers later.
const REQUEST: &str = "org.freedesktop.portal.Request";

/// The bus itself.
const BUS: &str = "org.freedesktop.DBus";
const BUS_PATH: &str = "/org/freedesktop/DBus";

/// How long the bus has to answer whether there is a portal, as the
/// application starts.
const QUICK: Duration = Duration::from_millis(500);
/// How long the bus and the portal have to answer a call where no one is
/// choosing. The portal may be started for the first call, which takes a
/// moment.
const ANSWER: Duration = Duration::from_secs(10);

/// The portal's printer, or `None` where there is no session bus, the bus
/// will not pass file descriptors, or there is no portal.
pub(crate) fn printer() -> Option<Rc<dyn Printer>> {
  let mut bus = Connection::session(QUICK).ok()?;
  if !bus.fds || !portal_known(&mut bus).unwrap_or(false) {
    return None;
  }
  Some(Rc::new(PortalPrinter::default()))
}

/// Whether the portal is running, or the bus can start it. Neither starts
/// it, so this is quick.
fn portal_known(bus: &mut Connection) -> io::Result<bool> {
  let owned = bus.call(Message::call(
    BUS,
    BUS_PATH,
    BUS,
    "NameHasOwner",
    vec![Value::Str(DESKTOP.into())],
  ))?;
  if owned.first() == Some(&Value::Bool(true)) {
    return Ok(true);
  }
  let names = bus.call(Message::call(
    BUS,
    BUS_PATH,
    BUS,
    "ListActivatableNames",
    Vec::new(),
  ))?;
  Ok(matches!(
    names.first(),
    Some(Value::Array(_, names))
      if names.iter().any(|n| n.as_str() == Some(DESKTOP))
  ))
}

/// Prints through the portal.
#[derive(Default)]
struct PortalPrinter {
  /// The print settings the portal gave last, `a{sv}`, to start from next
  /// time: the printer, copies and the rest the user chose.
  settings: RefCell<Option<Value>>,
  /// Counts requests, to name each one.
  requests: Cell<u32>,
}

impl Printer for PortalPrinter {
  /// The portal has no page setup of its own: `PreparePrint` shows the
  /// whole print dialog, whose button prints. Shown as page setup, that
  /// would mislead, so this returns false and `dovetail-print` shows its
  /// own. The print dialog still lets the user change the paper.
  fn page_setup(
    &self,
    _setup: PageSetup,
    _done: Callback<Option<PageSetup>>,
  ) -> bool {
    false
  }

  fn print(
    &self,
    job: PrintJob,
    done: Callback<PrintOutcome>,
  ) -> bool {
    // Where the portal cannot be reached, or has no printing, the caller
    // falls back to its own dialog and `lp`.
    let Ok(mut bus) = open() else {
      return false;
    };
    let outcome = self.print_on(&mut bus, &job);
    done.call(outcome);
    true
  }
}

impl PortalPrinter {
  /// A new name for a request, which the portal puts in its path.
  fn token(&self) -> String {
    let n = self.requests.get().wrapping_add(1);
    self.requests.set(n);
    handle_token(std::process::id(), n)
  }

  /// Shows the dialog, then prints what it chose.
  fn print_on(
    &self,
    bus: &mut Connection,
    job: &PrintJob,
  ) -> PrintOutcome {
    let settings = self
      .settings
      .borrow()
      .clone()
      .unwrap_or_else(Value::empty_dict);
    let prepare =
      prepare_print(&job.title, settings, &job.setup, &self.token());
    let (response, results) = match request(bus, &prepare, None) {
      Ok(r) => r,
      Err(e) => return failed(&e),
    };
    match response {
      0 => {},
      1 => return PrintOutcome::Cancelled,
      _ => {
        return PrintOutcome::Failed(PrintError::System(
          "The print dialog closed without printing.".into(),
        ));
      },
    }
    if let Some(s) = results.get("settings")
      && s.signature() == "a{sv}"
    {
      *self.settings.borrow_mut() = Some(s.clone());
    }
    let setup = results
      .get("page-setup")
      .map_or(job.setup, |d| read_page_setup(d, job.setup));
    let Some(token) = results.get("token").and_then(Value::as_u32) else {
      return PrintOutcome::Failed(PrintError::System(
        "The printing portal gave no token to print with.".into(),
      ));
    };

    // The portal prints a job on one size of paper.
    let (doc, reduced) = job.document(&setup).fitted_to(setup.size());
    let pages = doc.pages.len();
    let pdf = write_pdf(&doc);
    if pdf.is_empty() {
      return PrintOutcome::Failed(PrintError::System(
        "The pages could not be written.".into(),
      ));
    }
    let (file, path) = match temp_pdf(&pdf) {
      Ok(f) => f,
      Err(e) => return failed(&e),
    };
    let call = print_call(&job.title, token, &self.token());
    let printed = request(bus, &call, Some(file.as_fd()));
    // The portal has its own copy of the descriptor by now.
    drop(file);
    let _ = std::fs::remove_file(&path);
    match printed {
      Ok((0, _)) => PrintOutcome::printed(pages, reduced),
      Ok((1, _)) => PrintOutcome::Cancelled,
      Ok(_) => PrintOutcome::Failed(PrintError::System(
        "The printing portal did not print.".into(),
      )),
      Err(e) => failed(&e),
    }
  }
}

/// A failure, with a message for the user.
fn failed(error: &io::Error) -> PrintOutcome {
  PrintOutcome::Failed(PrintError::System(format!(
    "The printing portal failed: {error}."
  )))
}

/// Connects to the session bus, checks that the portal has printing, and
/// asks for its requests' answers.
fn open() -> io::Result<Connection> {
  let mut bus = Connection::session(ANSWER)?;
  if !bus.fds {
    return Err(io::Error::other("the bus does not pass file descriptors"));
  }
  let version = bus.call(Message::call(
    DESKTOP,
    DESKTOP_PATH,
    "org.freedesktop.DBus.Properties",
    "Get",
    vec![
      Value::Str(PRINT.into()),
      Value::Str("version".into()),
    ],
  ))?;
  if version
    .first()
    .and_then(|v| v.unwrap_variant().as_u32())
    .is_none()
  {
    return Err(io::Error::other("the portal has no printing"));
  }
  bus.call(Message::call(
    BUS,
    BUS_PATH,
    BUS,
    "AddMatch",
    vec![Value::Str(format!(
      "type='signal',interface='{REQUEST}',member='Response'"
    ))],
  ))?;
  Ok(bus)
}

/// Sends a portal call, with `fd` if there is one, and waits for its
/// request's `Response`: the response code (0 for done, 1 for cancelled)
/// and the results.
fn request(
  bus: &mut Connection,
  call: &Message,
  fd: Option<BorrowedFd<'_>>,
) -> io::Result<(u32, Value)> {
  let serial = match fd {
    Some(fd) => bus.send_with_fd(call, fd)?,
    None => bus.send(call)?,
  };
  // The answer may come before the reply, so keep what comes first.
  let mut early = Vec::new();
  let reply = bus.wait_for(serial, |m| early.push(m))?;
  let body = reply_body(reply)?;
  let handle = body
    .first()
    .and_then(Value::as_str)
    .ok_or_else(|| io::Error::other("the portal gave no request"))?
    .to_owned();
  let answer = match early
    .into_iter()
    .find_map(|m| response(&m, &handle))
  {
    Some(a) => a,
    None => {
      // Someone is choosing now, for as long as it takes.
      bus.set_timeout(None)?;
      let answer = loop {
        let m = bus.read()?;
        if let Some(a) = response(&m, &handle) {
          break a;
        }
      };
      bus.set_timeout(Some(ANSWER))?;
      answer
    },
  };
  Ok(answer)
}

/// The response code and results, if `m` is the `Response` of the request
/// at `handle`.
fn response(
  m: &Message,
  handle: &str,
) -> Option<(u32, Value)> {
  if m.kind != Kind::Signal
    || m.path.as_deref() != Some(handle)
    || m.interface.as_deref() != Some(REQUEST)
    || m.member.as_deref() != Some("Response")
  {
    return None;
  }
  let code = m.body.first()?.as_u32()?;
  let results = m
    .body
    .get(1)
    .cloned()
    .unwrap_or_else(Value::empty_dict);
  Some((code, results))
}

/// A request's name: letters, digits and underscores only, as a path's
/// element must be.
fn handle_token(
  process: u32,
  n: u32,
) -> String {
  format!("dovetail_{process}_{n}")
}

/// The `PreparePrint` call, which shows the print dialog.
fn prepare_print(
  title: &str,
  settings: Value,
  setup: &PageSetup,
  token: &str,
) -> Message {
  Message::call(
    DESKTOP,
    DESKTOP_PATH,
    PRINT,
    "PreparePrint",
    vec![
      // No parent window: Dovetail's windows have no exported handle yet.
      Value::Str(String::new()),
      Value::Str(title.into()),
      settings,
      page_setup_dict(setup),
      Value::dict(vec![
        ("handle_token", Value::Str(token.into())),
        ("modal", Value::Bool(true)),
      ]),
    ],
  )
}

/// The `Print` call, which prints the file sent with it, as `PreparePrint`
/// chose with `print_token`.
fn print_call(
  title: &str,
  print_token: u32,
  token: &str,
) -> Message {
  Message::call(
    DESKTOP,
    DESKTOP_PATH,
    PRINT,
    "Print",
    vec![
      Value::Str(String::new()),
      Value::Str(title.into()),
      Value::Fd(0),
      Value::dict(vec![
        ("handle_token", Value::Str(token.into())),
        ("modal", Value::Bool(true)),
        ("token", Value::U32(print_token)),
      ]),
    ],
  )
}

/// Points in millimetres.
fn to_mm(points: f32) -> f64 {
  f64::from(points) * 25.4 / 72.0
}

/// The paper's name in the PWG's list, which GTK's page setup knows.
fn pwg_name(paper: Paper) -> Option<&'static str> {
  Some(match paper {
    Paper::A3 => "iso_a3",
    Paper::A4 => "iso_a4",
    Paper::A5 => "iso_a5",
    Paper::Letter => "na_letter",
    Paper::Legal => "na_legal",
    Paper::Tabloid => "na_ledger",
    Paper::Custom { .. } => return None,
  })
}

/// `setup` as the portal's page setup, `a{sv}`, with sizes in millimetres:
/// the paper's name, its size upright, which way round it goes, and the
/// margins.
fn page_setup_dict(setup: &PageSetup) -> Value {
  let dovetail_core::Size { width, height } = setup.paper.size();
  let m = setup.margins;
  let mut entries = Vec::new();
  if let Some(name) = pwg_name(setup.paper) {
    entries.push(("Name", Value::Str(name.into())));
  }
  entries.extend([
    ("DisplayName", Value::Str(setup.paper.name())),
    ("Width", Value::F64(to_mm(width))),
    ("Height", Value::F64(to_mm(height))),
    ("MarginTop", Value::F64(to_mm(m.top))),
    ("MarginBottom", Value::F64(to_mm(m.bottom))),
    ("MarginLeft", Value::F64(to_mm(m.left))),
    ("MarginRight", Value::F64(to_mm(m.right))),
    (
      "Orientation",
      Value::Str(
        match setup.orientation {
          Orientation::Portrait => "portrait",
          Orientation::Landscape => "landscape",
        }
        .into(),
      ),
    ),
  ]);
  Value::dict(entries)
}

/// The page setup the portal chose, from its `a{sv}`, with what it does
/// not say taken from `before`.
///
/// The portal's margins are the printer's: where it cannot print. The
/// application's margins are kept unless the printer needs more.
fn read_page_setup(
  dict: &Value,
  before: PageSetup,
) -> PageSetup {
  let number = |key: &str| {
    dict
      .get(key)
      .and_then(Value::as_f64)
      .map(|n| n as f32)
  };
  let paper = match (number("Width"), number("Height")) {
    (Some(w), Some(h)) if w > 0.0 && h > 0.0 => Paper::from_size(mm(w), mm(h)),
    _ => before.paper,
  };
  let orientation = match dict.get("Orientation").and_then(Value::as_str) {
    Some("landscape" | "reverse_landscape") => Orientation::Landscape,
    Some("portrait" | "reverse_portrait") => Orientation::Portrait,
    _ => before.orientation,
  };
  let margin = |key: &str, ours: f32| {
    number(key).map_or(ours, |printer| ours.max(mm(printer)))
  };
  let b = before.margins;
  PageSetup {
    paper,
    orientation,
    margins: Margins {
      top: margin("MarginTop", b.top),
      right: margin("MarginRight", b.right),
      bottom: margin("MarginBottom", b.bottom),
      left: margin("MarginLeft", b.left),
    },
  }
}

/// Writes `pdf` to a new file that only this user can read, and opens it
/// to read. The caller deletes it.
fn temp_pdf(pdf: &[u8]) -> io::Result<(std::fs::File, PathBuf)> {
  use std::io::Write;
  use std::os::unix::fs::OpenOptionsExt;
  let nanos = std::time::SystemTime::now()
    .duration_since(std::time::UNIX_EPOCH)
    .map_or(0, |d| d.subsec_nanos());
  let path = std::env::temp_dir()
    .join(format!("dovetail-print-{}-{nanos}.pdf", std::process::id()));
  let mut out = std::fs::OpenOptions::new()
    .write(true)
    .create_new(true)
    .mode(0o600)
    .open(&path)?;
  let written = out.write_all(pdf).and_then(|()| out.sync_all());
  drop(out);
  let opened = written.and_then(|()| std::fs::File::open(&path));
  match opened {
    Ok(file) => Ok((file, path)),
    Err(e) => {
      let _ = std::fs::remove_file(&path);
      Err(e)
    },
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn prepare_print_is_encoded_and_read_back() {
    let setup = PageSetup::new(Paper::A4).orientation(Orientation::Landscape);
    let call = prepare_print(
      "Report",
      Value::empty_dict(),
      &setup,
      &handle_token(42, 1),
    );
    let bytes = call.encode(9);
    let back = Message::decode(&bytes).unwrap();
    assert_eq!(back.member.as_deref(), Some("PreparePrint"));
    assert_eq!(back.interface.as_deref(), Some(PRINT));
    let signature: String = back.body.iter().map(Value::signature).collect();
    assert_eq!(signature, "ssa{sv}a{sv}a{sv}");
    let page = &back.body[3];
    assert_eq!(page.get("Name").and_then(Value::as_str), Some("iso_a4"));
    let width = page.get("Width").and_then(Value::as_f64).unwrap();
    assert!((width - 210.0).abs() < 0.01);
    assert_eq!(
      page.get("Orientation").and_then(Value::as_str),
      Some("landscape")
    );
    assert_eq!(
      back.body[4]
        .get("handle_token")
        .and_then(Value::as_str),
      Some("dovetail_42_1")
    );
  }

  #[test]
  fn print_sends_a_descriptor_and_the_token() {
    let call = print_call("Report", 7, "dovetail_1_2");
    let signature: String = call.body.iter().map(Value::signature).collect();
    assert_eq!(signature, "ssha{sv}");
    assert_eq!(call.body[3].get("token"), Some(&Value::U32(7)));
  }

  #[test]
  fn the_portals_page_setup_is_read() {
    let before = PageSetup::new(Paper::A4);
    let dict = Value::dict(vec![
      ("PPDName", Value::Str("Letter".into())),
      ("Width", Value::F64(215.9)),
      ("Height", Value::F64(279.4)),
      ("MarginTop", Value::F64(25.4)),
      ("MarginBottom", Value::F64(3.0)),
      ("Orientation", Value::Str("reverse_landscape".into())),
    ]);
    let setup = read_page_setup(&dict, before);
    assert_eq!(setup.paper, Paper::Letter);
    assert_eq!(setup.orientation, Orientation::Landscape);
    // The printer needs an inch at the top, more than the half inch kept.
    assert!((setup.margins.top - 72.0).abs() < 0.01);
    assert_eq!(setup.margins.bottom, 36.0);
    assert_eq!(setup.margins.left, 36.0);
    // A dictionary that says nothing keeps what was there.
    assert_eq!(read_page_setup(&Value::empty_dict(), before), before);
  }

  #[test]
  fn a_response_is_found_by_its_path() {
    let mut m = Message::call(
      "",
      "/org/freedesktop/portal/desktop/request/1_5/dovetail_1_1",
      REQUEST,
      "Response",
      vec![
        Value::U32(0),
        Value::dict(vec![("token", Value::U32(3))]),
      ],
    );
    m.kind = Kind::Signal;
    m.destination = None;
    let path = m.path.clone().unwrap();
    let (code, results) = response(&m, &path).unwrap();
    assert_eq!(code, 0);
    assert_eq!(results.get("token"), Some(&Value::U32(3)));
    assert!(response(&m, "/elsewhere").is_none());
  }
}
