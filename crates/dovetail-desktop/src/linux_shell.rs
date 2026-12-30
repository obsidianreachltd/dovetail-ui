//! Notifications, the tray icon and the taskbar entry on Linux (M23,
//! D0033), through our own D-Bus client, with a thread of its own that
//! reads the bus:
//!
//! - notifications: `org.freedesktop.Notifications`' `Notify` and
//!   `CloseNotification`, with the `ActionInvoked` and
//!   `NotificationClosed` signals;
//! - the tray icon: a `StatusNotifierItem` we serve, registered with
//!   `org.kde.StatusNotifierWatcher`, with its menu through
//!   `com.canonical.dbusmenu`, which the desktop draws. GNOME shows none
//!   without the AppIndicator extension, and the watcher's refusal says
//!   so;
//! - progress, a count and urgency: `com.canonical.Unity.LauncherEntry`'s
//!   `Update` signal, which the Ubuntu dock and KDE show.
//!
//! What the user does comes back as `dovetail_core::ShellEvent`s, queued
//! from the reading thread.

use std::collections::HashMap;
use std::io;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use dovetail_core::{
  NotificationHandle, ShellEvent, TaskbarProgress, TaskbarState,
};

use crate::dbus::{Connection, Kind, Message, Sender, Value};

const ITEM_PATH: &str = "/StatusNotifierItem";
const MENU_PATH: &str = "/MenuBar";
const ITEM: &str = "org.kde.StatusNotifierItem";
const MENU: &str = "com.canonical.dbusmenu";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
const NOTIFICATIONS: &str = "org.freedesktop.Notifications";
/// How long a call the UI thread waits for may take.
const WAIT: Duration = Duration::from_secs(2);

/// One line of the tray icon's menu.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum MenuLine {
  /// An item: its text, whether it can be chosen, and the id given back.
  Item { label: String, enabled: bool, id: String },
  /// A line between items.
  Separator,
  /// A menu inside this one (D0060): the text of the item that opens it,
  /// and its lines. It cannot be opened when there are none.
  Submenu { label: String, lines: Vec<MenuLine> },
}

/// The tray icon as the desktop asks for it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TrayData {
  /// Its tooltip and title.
  pub(crate) tooltip: String,
  /// Its pictures, each a side and straight RGBA.
  pub(crate) pictures: Vec<(u32, Vec<u8>)>,
  /// Its menu.
  pub(crate) menu: Vec<MenuLine>,
}

/// What the reading thread and the UI thread share.
#[derive(Default)]
struct Shared {
  tray: Option<TrayData>,
  /// Changes each time the menu does, as dbusmenu asks.
  revision: u32,
  /// Calls whose replies the UI thread waits for, by serial.
  waiting: HashMap<u32, mpsc::Sender<Message>>,
  /// `Notify` calls sent, by serial: our ids, until the server's come.
  sent: HashMap<u32, u64>,
  /// The server's notification ids, and ours.
  shown: HashMap<u32, u64>,
  /// The application's id, as the tray icon's.
  app_id: String,
}

/// The session bus, with the reading thread running.
pub(crate) struct Bus {
  sender: Sender,
  shared: Arc<Mutex<Shared>>,
  /// The name the tray icon is served under.
  service: String,
  registered: bool,
  /// The application's name, given with each notification.
  app_name: String,
  /// The `.desktop` file the application's windows belong to.
  desktop_id: String,
}

fn lock(shared: &Mutex<Shared>) -> std::sync::MutexGuard<'_, Shared> {
  shared
    .lock()
    .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn bus_call(
  member: &str,
  body: Vec<Value>,
) -> Message {
  Message::call(
    "org.freedesktop.DBus",
    "/org/freedesktop/DBus",
    "org.freedesktop.DBus",
    member,
    body,
  )
}

/// Pictures as `a(iiay)`: ARGB in network order.
fn pixmaps(pictures: &[(u32, Vec<u8>)]) -> Value {
  Value::Array(
    "(iiay)".into(),
    pictures
      .iter()
      .map(|(side, rgba)| {
        let argb = rgba
          .as_chunks::<4>()
          .0
          .iter()
          .flat_map(|p| [p[3], p[0], p[1], p[2]])
          .map(Value::Byte)
          .collect();
        Value::Struct(vec![
          Value::I32(*side as i32),
          Value::I32(*side as i32),
          Value::Array("y".into(), argb),
        ])
      })
      .collect(),
  )
}

/// The tray icon's properties.
fn item_properties(
  app_id: &str,
  tray: &TrayData,
) -> Vec<(&'static str, Value)> {
  vec![
    ("Category", Value::Str("ApplicationStatus".into())),
    ("Id", Value::Str(app_id.into())),
    ("Title", Value::Str(tray.tooltip.clone())),
    ("Status", Value::Str("Active".into())),
    ("IconName", Value::Str(String::new())),
    ("IconPixmap", pixmaps(&tray.pictures)),
    (
      "ToolTip",
      Value::Struct(vec![
        Value::Str(String::new()),
        Value::Array("(iiay)".into(), Vec::new()),
        Value::Str(tray.tooltip.clone()),
        Value::Str(String::new()),
      ]),
    ),
    ("ItemIsMenu", Value::Bool(false)),
    ("Menu", Value::Path(MENU_PATH.into())),
  ]
}

/// The menu's own properties.
fn menu_properties() -> Vec<(&'static str, Value)> {
  vec![
    ("Version", Value::U32(3)),
    ("TextDirection", Value::Str("ltr".into())),
    ("Status", Value::Str("normal".into())),
    ("IconThemePath", Value::strings(&[])),
  ]
}

/// One menu line's properties, as dbusmenu names them.
fn line_properties(line: &MenuLine) -> Vec<(&'static str, Value)> {
  match line {
    MenuLine::Item { label, enabled, .. } => vec![
      ("label", Value::Str(label.replace('_', "__"))),
      ("enabled", Value::Bool(*enabled)),
      ("visible", Value::Bool(true)),
    ],
    MenuLine::Separator => vec![
      ("type", Value::Str("separator".into())),
      ("visible", Value::Bool(true)),
    ],
    MenuLine::Submenu { label, lines } => vec![
      ("label", Value::Str(label.replace('_', "__"))),
      ("enabled", Value::Bool(!lines.is_empty())),
      ("visible", Value::Bool(true)),
      ("children-display", Value::Str("submenu".into())),
    ],
  }
}

/// Every line of the menu and of the menus inside it, with its number.
/// They are numbered from 1, a submenu's lines straight after the item
/// that opens it.
fn numbered(menu: &[MenuLine]) -> Vec<(i32, &MenuLine)> {
  fn add<'a>(
    menu: &'a [MenuLine],
    all: &mut Vec<(i32, &'a MenuLine)>,
  ) {
    for line in menu {
      all.push((all.len() as i32 + 1, line));
      if let MenuLine::Submenu { lines, .. } = line {
        add(lines, all);
      }
    }
  }
  let mut all = Vec::new();
  add(menu, &mut all);
  all
}

/// The line with this number.
fn line_at(
  menu: &[MenuLine],
  number: i32,
) -> Option<&MenuLine> {
  numbered(menu)
    .into_iter()
    .find_map(|(n, line)| (n == number).then_some(line))
}

/// The layout, `(ia{sv}av)`, of the line numbered `parent`, or of the
/// whole menu for 0, with the lines inside it `depth` levels down, or all
/// of them when `depth` is negative. `None` when there is no such line.
fn layout(
  menu: &[MenuLine],
  parent: i32,
  depth: i32,
) -> Option<Value> {
  // `next` is the number of the first line.
  fn children(
    lines: &[MenuLine],
    mut next: i32,
    depth: i32,
  ) -> Value {
    let mut out = Vec::new();
    for line in lines {
      if depth == 0 {
        break;
      }
      out.push(Value::Variant(Box::new(one(line, next, depth - 1))));
      next += 1;
      if let MenuLine::Submenu { lines, .. } = line {
        next += numbered(lines).len() as i32;
      }
    }
    Value::Array("v".into(), out)
  }
  fn one(
    line: &MenuLine,
    number: i32,
    depth: i32,
  ) -> Value {
    let inside: &[MenuLine] = match line {
      MenuLine::Submenu { lines, .. } => lines,
      _ => &[],
    };
    Value::Struct(vec![
      Value::I32(number),
      Value::dict(line_properties(line)),
      children(inside, number + 1, depth),
    ])
  }
  if parent == 0 {
    return Some(Value::Struct(vec![
      Value::I32(0),
      Value::dict(vec![("children-display", Value::Str("submenu".into()))]),
      children(menu, 1, depth),
    ]));
  }
  line_at(menu, parent).map(|line| one(line, parent, depth))
}

const ITEM_INTROSPECTION: &str = r#"<node><interface name="org.kde.StatusNotifierItem">
<property name="Category" type="s" access="read"/><property name="Id" type="s" access="read"/>
<property name="Title" type="s" access="read"/><property name="Status" type="s" access="read"/>
<property name="IconName" type="s" access="read"/><property name="IconPixmap" type="a(iiay)" access="read"/>
<property name="ToolTip" type="(sa(iiay)ss)" access="read"/><property name="ItemIsMenu" type="b" access="read"/>
<property name="Menu" type="o" access="read"/>
<method name="Activate"><arg type="i" direction="in"/><arg type="i" direction="in"/></method>
<method name="SecondaryActivate"><arg type="i" direction="in"/><arg type="i" direction="in"/></method>
<method name="ContextMenu"><arg type="i" direction="in"/><arg type="i" direction="in"/></method>
<method name="Scroll"><arg type="i" direction="in"/><arg type="s" direction="in"/></method>
<signal name="NewIcon"/><signal name="NewToolTip"/><signal name="NewTitle"/>
</interface></node>"#;

const MENU_INTROSPECTION: &str = r#"<node><interface name="com.canonical.dbusmenu">
<property name="Version" type="u" access="read"/><property name="TextDirection" type="s" access="read"/>
<property name="Status" type="s" access="read"/><property name="IconThemePath" type="as" access="read"/>
<method name="GetLayout"><arg type="i" direction="in"/><arg type="i" direction="in"/><arg type="as" direction="in"/><arg type="u" direction="out"/><arg type="(ia{sv}av)" direction="out"/></method>
<method name="GetGroupProperties"><arg type="ai" direction="in"/><arg type="as" direction="in"/><arg type="a(ia{sv})" direction="out"/></method>
<method name="GetProperty"><arg type="i" direction="in"/><arg type="s" direction="in"/><arg type="v" direction="out"/></method>
<method name="Event"><arg type="i" direction="in"/><arg type="s" direction="in"/><arg type="v" direction="in"/><arg type="u" direction="in"/></method>
<method name="EventGroup"><arg type="a(isvu)" direction="in"/><arg type="ai" direction="out"/></method>
<method name="AboutToShow"><arg type="i" direction="in"/><arg type="b" direction="out"/></method>
<method name="AboutToShowGroup"><arg type="ai" direction="in"/><arg type="ai" direction="out"/><arg type="ai" direction="out"/></method>
<signal name="LayoutUpdated"><arg type="u"/><arg type="i"/></signal>
</interface></node>"#;

/// Answers `Get` and `GetAll` from `properties`, which belong to
/// `interface`.
fn answer_properties(
  m: &Message,
  interface: &str,
  properties: Vec<(&'static str, Value)>,
) -> Message {
  let asked = m.body.first().and_then(Value::as_str);
  let properties = if asked == Some(interface) {
    properties
  } else {
    Vec::new()
  };
  if m.member.as_deref() == Some("GetAll") {
    return Message::reply(m, vec![Value::dict(properties)]);
  }
  let name = m
    .body
    .get(1)
    .and_then(Value::as_str)
    .unwrap_or_default();
  match properties.into_iter().find(|(k, _)| *k == name) {
    Some((_, v)) => Message::reply(m, vec![Value::Variant(Box::new(v))]),
    None => {
      Message::error(m, "org.freedesktop.DBus.Error.UnknownProperty", name)
    },
  }
}

/// A menu event: an item clicked gives its id.
fn menu_event(
  menu: &[MenuLine],
  item: i32,
  event: &str,
) {
  if event != "clicked" {
    return;
  }
  if let Some(MenuLine::Item { id, enabled: true, .. }) = line_at(menu, item) {
    dovetail_core::host::queue_shell_event(ShellEvent::TrayChosen(id.clone()));
  }
}

/// Answers a call to the tray icon or its menu.
fn answer(
  m: &Message,
  shared: &Mutex<Shared>,
) -> Message {
  let (tray, revision, app_id) = {
    let s = lock(shared);
    (s.tray.clone(), s.revision, s.app_id.clone())
  };
  let Some(tray) = tray else {
    return Message::error(
      m,
      "org.freedesktop.DBus.Error.UnknownObject",
      "gone",
    );
  };
  let path = m.path.as_deref().unwrap_or_default();
  match (path, m.interface.as_deref(), m.member.as_deref()) {
    (_, Some("org.freedesktop.DBus.Introspectable"), Some("Introspect")) => {
      let xml = if path == MENU_PATH {
        MENU_INTROSPECTION
      } else {
        ITEM_INTROSPECTION
      };
      Message::reply(m, vec![Value::Str(xml.into())])
    },
    (_, Some("org.freedesktop.DBus.Peer"), Some("Ping")) => {
      Message::reply(m, Vec::new())
    },
    (ITEM_PATH, Some(PROPERTIES), _) => {
      answer_properties(m, ITEM, item_properties(&app_id, &tray))
    },
    (ITEM_PATH, _, Some("Activate" | "SecondaryActivate" | "ContextMenu")) => {
      // A desktop that does not show dbusmenu asks for a menu at
      // ContextMenu; until Dovetail draws one there, it opens the
      // application as a click does.
      dovetail_core::host::queue_shell_event(ShellEvent::TrayClicked);
      Message::reply(m, Vec::new())
    },
    (ITEM_PATH, _, Some("Scroll")) => Message::reply(m, Vec::new()),
    (MENU_PATH, Some(PROPERTIES), _) => {
      answer_properties(m, MENU, menu_properties())
    },
    (MENU_PATH, _, Some("GetLayout")) => {
      // The desktop may ask for one submenu at a time.
      let number = |at: usize, or: i32| match m.body.get(at) {
        Some(Value::I32(n)) => *n,
        _ => or,
      };
      let parent = number(0, 0);
      match layout(&tray.menu, parent, number(1, -1)) {
        Some(found) => Message::reply(m, vec![Value::U32(revision), found]),
        None => Message::error(
          m,
          "org.freedesktop.DBus.Error.InvalidArgs",
          &format!("no item {parent}"),
        ),
      }
    },
    (MENU_PATH, _, Some("GetGroupProperties")) => {
      let wanted: Vec<i32> = match m.body.first() {
        Some(Value::Array(_, ids)) => ids
          .iter()
          .filter_map(|v| match v {
            Value::I32(i) => Some(*i),
            _ => None,
          })
          .collect(),
        _ => Vec::new(),
      };
      let groups = numbered(&tray.menu)
        .into_iter()
        .filter(|(id, _)| wanted.is_empty() || wanted.contains(id))
        .map(|(id, line)| {
          Value::Struct(vec![
            Value::I32(id),
            Value::dict(line_properties(line)),
          ])
        })
        .collect();
      Message::reply(m, vec![Value::Array("(ia{sv})".into(), groups)])
    },
    (MENU_PATH, _, Some("GetProperty")) => {
      let id = match m.body.first() {
        Some(Value::I32(i)) => *i,
        _ => 0,
      };
      let name = m
        .body
        .get(1)
        .and_then(Value::as_str)
        .unwrap_or_default();
      let value = line_at(&tray.menu, id).and_then(|line| {
        line_properties(line)
          .into_iter()
          .find(|(k, _)| *k == name)
      });
      match value {
        Some((_, v)) => Message::reply(m, vec![Value::Variant(Box::new(v))]),
        None => {
          Message::error(m, "org.freedesktop.DBus.Error.InvalidArgs", name)
        },
      }
    },
    (MENU_PATH, _, Some("Event")) => {
      if let (Some(Value::I32(id)), Some(event)) =
        (m.body.first(), m.body.get(1).and_then(Value::as_str))
      {
        menu_event(&tray.menu, *id, event);
      }
      Message::reply(m, Vec::new())
    },
    (MENU_PATH, _, Some("EventGroup")) => {
      if let Some(Value::Array(_, events)) = m.body.first() {
        for e in events {
          if let Value::Struct(fields) = e
            && let (Some(Value::I32(id)), Some(event)) =
              (fields.first(), fields.get(1).and_then(Value::as_str))
          {
            menu_event(&tray.menu, *id, event);
          }
        }
      }
      Message::reply(m, vec![Value::Array("i".into(), Vec::new())])
    },
    (MENU_PATH, _, Some("AboutToShow")) => {
      Message::reply(m, vec![Value::Bool(false)])
    },
    (MENU_PATH, _, Some("AboutToShowGroup")) => Message::reply(
      m,
      vec![
        Value::Array("i".into(), Vec::new()),
        Value::Array("i".into(), Vec::new()),
      ],
    ),
    _ => {
      Message::error(m, "org.freedesktop.DBus.Error.UnknownMethod", "not here")
    },
  }
}

/// What a signal from the notification server means.
fn notification_signal(
  m: &Message,
  shared: &Mutex<Shared>,
) {
  let id = m.body.first().and_then(Value::as_u32);
  let Some(server) = id else {
    return;
  };
  match m.member.as_deref() {
    Some("ActionInvoked") => {
      let ours = lock(shared).shown.get(&server).copied();
      let key = m
        .body
        .get(1)
        .and_then(Value::as_str)
        .unwrap_or_default();
      if let Some(id) = ours {
        let button = key
          .strip_prefix('b')
          .and_then(|n| n.parse::<usize>().ok());
        dovetail_core::host::queue_shell_event(
          ShellEvent::NotificationClicked {
            id: NotificationHandle::from_number(id),
            button,
          },
        );
      }
    },
    Some("NotificationClosed") => {
      let ours = lock(shared).shown.remove(&server);
      if let Some(id) = ours {
        dovetail_core::host::queue_shell_event(ShellEvent::NotificationClosed(
          NotificationHandle::from_number(id),
        ));
      }
    },
    _ => {},
  }
}

/// Reads the bus until it closes.
fn read(
  mut connection: Connection,
  answers: Sender,
  shared: Arc<Mutex<Shared>>,
) {
  loop {
    let Ok(m) = connection.read() else {
      return;
    };
    match m.kind {
      Kind::Call => {
        let reply = match m.path.as_deref() {
          Some(ITEM_PATH | MENU_PATH) => answer(&m, &shared),
          _ => Message::error(
            &m,
            "org.freedesktop.DBus.Error.UnknownObject",
            "not here",
          ),
        };
        let _ = answers.send(&reply);
      },
      Kind::Signal if m.interface.as_deref() == Some(NOTIFICATIONS) => {
        notification_signal(&m, &shared);
      },
      Kind::Return | Kind::Error => {
        let Some(serial) = m.reply_serial else {
          continue;
        };
        let mut s = lock(&shared);
        if let Some(waiter) = s.waiting.remove(&serial) {
          let _ = waiter.send(m);
        } else if let Some(ours) = s.sent.remove(&serial)
          && m.kind == Kind::Return
          && let Some(server) = m.body.first().and_then(Value::as_u32)
        {
          // A `Notify` answered with the server's id.
          s.shown.insert(server, ours);
        }
      },
      Kind::Signal => {},
    }
  }
}

impl Bus {
  /// Connects to the session bus and starts reading it. `app_name` is
  /// shown with notifications, `app_id` names the tray icon, and
  /// `desktop_id` is the `.desktop` file's name without `.desktop`.
  pub(crate) fn start(
    app_name: &str,
    app_id: &str,
    desktop_id: &str,
  ) -> io::Result<Bus> {
    let connection = Connection::session(WAIT)?;
    connection.set_timeout(None)?;
    let sender = connection.sender();
    let shared = Arc::new(Mutex::new(Shared {
      app_id: app_id.to_owned(),
      ..Shared::default()
    }));
    sender.send(&bus_call(
      "AddMatch",
      vec![Value::Str(format!(
        "type='signal',interface='{NOTIFICATIONS}'"
      ))],
    ))?;
    let (answers, reading) = (connection.sender(), Arc::clone(&shared));
    std::thread::Builder::new()
      .name("dovetail-dbus".into())
      .spawn(move || read(connection, answers, reading))?;
    Ok(Bus {
      sender,
      shared,
      service: format!("org.kde.StatusNotifierItem-{}-1", std::process::id()),
      registered: false,
      app_name: app_name.to_owned(),
      desktop_id: desktop_id.to_owned(),
    })
  }

  /// Sends `call` and waits for its reply, from the reading thread.
  fn call(
    &self,
    call: &Message,
  ) -> Option<Message> {
    let (tell, reply) = mpsc::channel();
    {
      // The reply cannot be read before it is waited for: the reading
      // thread takes the same lock.
      let mut s = lock(&self.shared);
      let serial = self.sender.send(call).ok()?;
      s.waiting.insert(serial, tell);
    }
    reply.recv_timeout(WAIT).ok()
  }

  /// Shows a notification, known by `id`.
  pub(crate) fn notify(
    &self,
    id: u64,
    title: &str,
    text: &str,
    buttons: &[String],
    picture: Option<(u32, Vec<u8>)>,
  ) -> bool {
    let mut actions = vec!["default".to_owned(), "Open".to_owned()];
    for (i, label) in buttons.iter().take(2).enumerate() {
      actions.extend([format!("b{i}"), label.clone()]);
    }
    let actions: Vec<&str> = actions.iter().map(String::as_str).collect();
    let mut hints = vec![
      ("urgency", Value::Byte(1)),
      ("desktop-entry", Value::Str(self.desktop_id.clone())),
    ];
    if let Some((side, rgba)) = picture {
      // `image-data`: width, height, row stride, alpha, bits per sample,
      // channels, and the pixels.
      hints.push((
        "image-data",
        Value::Struct(vec![
          Value::I32(side as i32),
          Value::I32(side as i32),
          Value::I32(side as i32 * 4),
          Value::Bool(true),
          Value::I32(8),
          Value::I32(4),
          Value::Array("y".into(), rgba.into_iter().map(Value::Byte).collect()),
        ]),
      ));
    }
    let call = Message::call(
      NOTIFICATIONS,
      "/org/freedesktop/Notifications",
      NOTIFICATIONS,
      "Notify",
      vec![
        Value::Str(self.app_name.clone()),
        Value::U32(0),
        Value::Str(String::new()),
        Value::Str(title.into()),
        Value::Str(text.into()),
        Value::strings(&actions),
        Value::dict(hints),
        Value::I32(-1),
      ],
    );
    let mut s = lock(&self.shared);
    match self.sender.send(&call) {
      Ok(serial) => {
        s.sent.insert(serial, id);
        true
      },
      Err(_) => false,
    }
  }

  /// Closes the notification known by `id`.
  pub(crate) fn withdraw(
    &self,
    id: u64,
  ) {
    let server = {
      let mut s = lock(&self.shared);
      let server = s
        .shown
        .iter()
        .find(|(_, o)| **o == id)
        .map(|(k, _)| *k);
      if let Some(k) = server {
        s.shown.remove(&k);
      }
      server
    };
    if let Some(server) = server {
      let _ = self.sender.send(&Message::call(
        NOTIFICATIONS,
        "/org/freedesktop/Notifications",
        NOTIFICATIONS,
        "CloseNotification",
        vec![Value::U32(server)],
      ));
    }
  }

  /// Shows the tray icon, changes it, or takes it away with `None`. True
  /// when the watcher took it.
  pub(crate) fn set_tray(
    &mut self,
    tray: Option<TrayData>,
  ) -> bool {
    let Some(tray) = tray else {
      lock(&self.shared).tray = None;
      if self.registered {
        // Without its name, the watcher lets the item go.
        let _ = self.sender.send(&bus_call(
          "ReleaseName",
          vec![Value::Str(self.service.clone())],
        ));
        self.registered = false;
      }
      return false;
    };
    let menu_changed = {
      let mut s = lock(&self.shared);
      let changed = s
        .tray
        .as_ref()
        .is_none_or(|t| t.menu != tray.menu);
      if changed {
        s.revision = s.revision.wrapping_add(1);
      }
      s.tray = Some(tray);
      changed
    };
    if self.registered {
      for member in ["NewIcon", "NewToolTip", "NewTitle"] {
        let _ = self.sender.send(&Message::signal(
          ITEM_PATH,
          ITEM,
          member,
          Vec::new(),
        ));
      }
      if menu_changed {
        let revision = lock(&self.shared).revision;
        let _ = self.sender.send(&Message::signal(
          MENU_PATH,
          MENU,
          "LayoutUpdated",
          vec![Value::U32(revision), Value::I32(0)],
        ));
      }
      return true;
    }
    // 4: do not queue for the name.
    let named = self.call(&bus_call(
      "RequestName",
      vec![
        Value::Str(self.service.clone()),
        Value::U32(4),
      ],
    ));
    if named.is_none_or(|r| r.kind == Kind::Error) {
      return false;
    }
    // The watcher may ask for the item's properties before it answers;
    // the reading thread answers them.
    let reply = self.call(&Message::call(
      "org.kde.StatusNotifierWatcher",
      "/StatusNotifierWatcher",
      "org.kde.StatusNotifierWatcher",
      "RegisterStatusNotifierItem",
      vec![Value::Str(self.service.clone())],
    ));
    self.registered = reply.is_some_and(|r| r.kind == Kind::Return);
    if !self.registered {
      let _ = self.sender.send(&bus_call(
        "ReleaseName",
        vec![Value::Str(self.service.clone())],
      ));
    }
    self.registered
  }

  /// Shows the taskbar state on the application's entry in the dock.
  pub(crate) fn launcher(
    &self,
    state: &TaskbarState,
  ) {
    let progress = match state.progress {
      TaskbarProgress::None => None,
      TaskbarProgress::Unknown => Some(0.0),
      TaskbarProgress::Normal(f)
      | TaskbarProgress::Paused(f)
      | TaskbarProgress::Failed(f) => Some(f64::from(f.clamp(0.0, 1.0))),
    };
    let _ = self.sender.send(&Message::signal(
      "/com/canonical/unity/launcherentry/1",
      "com.canonical.Unity.LauncherEntry",
      "Update",
      vec![
        Value::Str(format!("application://{}.desktop", self.desktop_id)),
        Value::dict(vec![
          ("progress", Value::F64(progress.unwrap_or(0.0))),
          ("progress-visible", Value::Bool(progress.is_some())),
          ("count", Value::I64(i64::from(state.badge.unwrap_or(0)))),
          ("count-visible", Value::Bool(state.badge.is_some())),
          ("urgent", Value::Bool(state.attention)),
        ]),
      ],
    ));
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn menu() -> Vec<MenuLine> {
    vec![
      MenuLine::Item {
        label: "Show_window".into(),
        enabled: true,
        id: "app.show".into(),
      },
      MenuLine::Separator,
      MenuLine::Item {
        label: "Quit".into(),
        enabled: false,
        id: "app.quit".into(),
      },
    ]
  }

  fn whole(menu: &[MenuLine]) -> Value {
    layout(menu, 0, -1).expect("the whole menu")
  }

  /// The numbers of the lines in a layout, each followed by those inside
  /// it.
  fn numbers(layout: &Value) -> Vec<i32> {
    let Value::Struct(f) = layout else {
      panic!("a struct");
    };
    let (Value::I32(n), Value::Array(_, children)) = (&f[0], &f[2]) else {
      panic!("a number and an array");
    };
    let mut all = vec![*n];
    for c in children {
      let Value::Variant(c) = c else {
        panic!("a variant");
      };
      all.extend(numbers(c));
    }
    all
  }

  #[test]
  fn submenus_are_numbered_in_order_and_given_one_at_a_time() {
    let item = |id: &str| MenuLine::Item {
      label: id.into(),
      enabled: true,
      id: id.into(),
    };
    let menu = vec![
      item("a"),
      MenuLine::Submenu {
        label: "More".into(),
        lines: vec![
          item("b"),
          MenuLine::Submenu {
            label: "Even more".into(),
            lines: vec![item("c")],
          },
        ],
      },
      item("d"),
    ];
    assert_eq!(numbers(&whole(&menu)), [0, 1, 2, 3, 4, 5, 6]);
    assert_eq!(line_at(&menu, 5), Some(&item("c")));
    assert_eq!(line_at(&menu, 6), Some(&item("d")));
    assert_eq!(line_at(&menu, 0), None);
    // One level of the whole menu, and one level of a submenu.
    assert_eq!(numbers(&layout(&menu, 0, 1).unwrap()), [0, 1, 2, 6]);
    let more = layout(&menu, 2, 1).unwrap();
    assert_eq!(numbers(&more), [2, 3, 4]);
    let Value::Struct(more) = more else {
      panic!("a struct");
    };
    assert_eq!(
      more[1].get("children-display"),
      Some(&Value::Str("submenu".into()))
    );
    assert_eq!(layout(&menu, 9, -1), None);
  }

  #[test]
  fn the_menu_layout_numbers_lines_from_one() {
    let Value::Struct(root) = whole(&menu()) else {
      panic!("a struct");
    };
    assert_eq!(root[0], Value::I32(0));
    let Value::Array(sig, children) = &root[2] else {
      panic!("an array");
    };
    assert_eq!(sig, "v");
    assert_eq!(children.len(), 3);
    let Value::Variant(first) = &children[0] else {
      panic!("a variant");
    };
    let Value::Struct(first) = first.as_ref() else {
      panic!("a struct");
    };
    assert_eq!(first[0], Value::I32(1));
    assert_eq!(
      first[1].get("label"),
      Some(&Value::Str("Show__window".into())),
      "underscores are doubled, or they mark a mnemonic"
    );
    // The whole layout encodes, with dbusmenu's signature.
    assert_eq!(whole(&menu()).signature(), "(ia{sv}av)");
    let m = Message::reply(
      &Message::call("a", "/", "b", "c", Vec::new()),
      vec![Value::U32(1), whole(&menu())],
    );
    let bytes = m.encode(7);
    let back = Message::decode(&bytes).expect("it reads back");
    assert_eq!(back.body.len(), 2);
  }

  #[test]
  fn pictures_are_argb() {
    let Value::Array(sig, list) = pixmaps(&[(1, vec![1, 2, 3, 4])]) else {
      panic!("an array");
    };
    assert_eq!(sig, "(iiay)");
    let Value::Struct(f) = &list[0] else {
      panic!("a struct");
    };
    assert_eq!(
      f[2],
      Value::Array("y".into(), [4, 1, 2, 3].map(Value::Byte).to_vec())
    );
  }
}
