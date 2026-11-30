//! Linux: notifications, a tray icon and taskbar progress, through our own
//! D-Bus client.
//!
//! - Notifications: `org.freedesktop.Notifications`' `Notify`, with the
//!   `ActionInvoked` and `NotificationClosed` signals.
//! - The tray icon: a `StatusNotifierItem` we serve ourselves, registered
//!   with `org.kde.StatusNotifierWatcher`. It has no dbusmenu: without a
//!   `Menu` property, the desktop calls `ContextMenu` on a right click,
//!   where an application could show a menu of its own.
//! - Progress and a count: `com.canonical.Unity.LauncherEntry`'s `Update`
//!   signal.

use std::io;
use std::thread;

use crate::dbus::{Connection, Kind, Message, Value};

/// What came from the desktop. Most of it is only logged, through
/// `Debug`.
#[derive(Debug)]
#[allow(dead_code)]
pub enum LinuxEvent {
  /// A notification was shown, with this id.
  Shown(u32),
  /// A notification's button, or `default` for the notification itself.
  Clicked(u32, String),
  /// A notification closed, and why (1 expired, 2 dismissed, 3 closed).
  Closed(u32, u32),
  /// The tray icon was clicked, at this point on the screen.
  TrayActivated(i32, i32),
  /// The tray icon was right-clicked: show a menu here.
  TrayMenu(i32, i32),
  /// Something worth logging.
  Log(String),
}

const PATH: &str = "/StatusNotifierItem";
const ITEM: &str = "org.kde.StatusNotifierItem";
/// The `.desktop` file the taskbar's entry belongs to.
const DESKTOP: &str = "application://dovetail-notify-tray.desktop";

/// The session bus, after the tray icon is registered.
pub struct Bus {
  sender: crate::dbus::Sender,
}

/// The tray icon's picture as `a(iiay)`: ARGB in network order.
fn pixmaps(
  width: u32,
  height: u32,
  rgba: &[u8],
) -> Value {
  let argb: Vec<Value> = rgba
    .as_chunks::<4>()
    .0
    .iter()
    .flat_map(|p| [p[3], p[0], p[1], p[2]])
    .map(Value::Byte)
    .collect();
  Value::Array(
    "(iiay)".into(),
    vec![Value::Struct(vec![
      Value::I32(width as i32),
      Value::I32(height as i32),
      Value::Array("y".into(), argb),
    ])],
  )
}

/// The item's properties.
fn properties(
  title: &str,
  icon: &Value,
) -> Vec<(&'static str, Value)> {
  vec![
    ("Category", Value::Str("ApplicationStatus".into())),
    ("Id", Value::Str("dovetail-notify-tray".into())),
    ("Title", Value::Str(title.into())),
    ("Status", Value::Str("Active".into())),
    ("IconName", Value::Str(String::new())),
    ("IconPixmap", icon.clone()),
    (
      "ToolTip",
      Value::Struct(vec![
        Value::Str(String::new()),
        Value::Array("(iiay)".into(), Vec::new()),
        Value::Str(title.into()),
        Value::Str(String::new()),
      ]),
    ),
    ("ItemIsMenu", Value::Bool(false)),
  ]
}

const INTROSPECTION: &str = r#"<node><interface name="org.kde.StatusNotifierItem">
<property name="Category" type="s" access="read"/><property name="Id" type="s" access="read"/>
<property name="Title" type="s" access="read"/><property name="Status" type="s" access="read"/>
<property name="IconName" type="s" access="read"/><property name="IconPixmap" type="a(iiay)" access="read"/>
<property name="ToolTip" type="(sa(iiay)ss)" access="read"/><property name="ItemIsMenu" type="b" access="read"/>
<method name="Activate"><arg type="i" direction="in"/><arg type="i" direction="in"/></method>
<method name="SecondaryActivate"><arg type="i" direction="in"/><arg type="i" direction="in"/></method>
<method name="ContextMenu"><arg type="i" direction="in"/><arg type="i" direction="in"/></method>
<method name="Scroll"><arg type="i" direction="in"/><arg type="s" direction="in"/></method>
</interface></node>"#;

/// The two numbers of a call such as `Activate(ii)`.
fn point(m: &Message) -> (i32, i32) {
  match (m.body.first(), m.body.get(1)) {
    (Some(Value::I32(x)), Some(Value::I32(y))) => (*x, *y),
    _ => (0, 0),
  }
}

/// Answers a call to our tray icon.
fn answer(
  m: &Message,
  title: &str,
  icon: &Value,
  on_event: &dyn Fn(LinuxEvent),
) -> Message {
  let props = properties(title, icon);
  match (m.interface.as_deref(), m.member.as_deref()) {
    (Some("org.freedesktop.DBus.Properties"), Some("Get")) => {
      let name = m
        .body
        .get(1)
        .and_then(Value::as_str)
        .unwrap_or_default();
      match props.into_iter().find(|(k, _)| *k == name) {
        Some((_, v)) => Message::reply(m, vec![Value::Variant(Box::new(v))]),
        None => {
          Message::error(m, "org.freedesktop.DBus.Error.UnknownProperty", name)
        },
      }
    },
    (Some("org.freedesktop.DBus.Properties"), Some("GetAll")) => {
      // Only the item's own interface has properties.
      let props = if m.body.first().and_then(Value::as_str) == Some(ITEM) {
        props
      } else {
        Vec::new()
      };
      Message::reply(m, vec![Value::dict(props)])
    },
    (Some("org.freedesktop.DBus.Introspectable"), Some("Introspect")) => {
      Message::reply(m, vec![Value::Str(INTROSPECTION.into())])
    },
    (_, Some("Activate" | "SecondaryActivate")) => {
      let (x, y) = point(m);
      on_event(LinuxEvent::TrayActivated(x, y));
      Message::reply(m, Vec::new())
    },
    (_, Some("ContextMenu")) => {
      let (x, y) = point(m);
      on_event(LinuxEvent::TrayMenu(x, y));
      Message::reply(m, Vec::new())
    },
    (_, Some("Scroll")) => Message::reply(m, Vec::new()),
    _ => {
      Message::error(m, "org.freedesktop.DBus.Error.UnknownMethod", "not here")
    },
  }
}

/// Connects, shows the tray icon, and listens on a thread of its own.
/// `on_event` is called on that thread.
pub fn start(
  title: &str,
  icon: (u32, u32, Vec<u8>),
  on_event: impl Fn(LinuxEvent) + Send + 'static,
) -> io::Result<Bus> {
  let mut c = Connection::session()?;
  let sender = c.sender();
  on_event(LinuxEvent::Log(format!(
    "connected to the session bus as {}",
    c.name
  )));
  let bus_call = |member: &str, body: Vec<Value>| {
    Message::call(
      "org.freedesktop.DBus",
      "/org/freedesktop/DBus",
      "org.freedesktop.DBus",
      member,
      body,
    )
  };
  let serial = sender.send(&bus_call(
    "AddMatch",
    vec![Value::Str(
      "type='signal',interface='org.freedesktop.Notifications'".into(),
    )],
  ))?;
  c.wait_for(serial, |_| {})?;
  let service = format!("org.kde.StatusNotifierItem-{}-1", std::process::id());
  // 4: do not queue for the name.
  let serial = sender.send(&bus_call(
    "RequestName",
    vec![
      Value::Str(service.clone()),
      Value::U32(4),
    ],
  ))?;
  c.wait_for(serial, |_| {})?;
  let icon = pixmaps(icon.0, icon.1, &icon.2);
  let title = title.to_owned();
  let serial = sender.send(&Message::call(
    "org.kde.StatusNotifierWatcher",
    "/StatusNotifierWatcher",
    "org.kde.StatusNotifierWatcher",
    "RegisterStatusNotifierItem",
    vec![Value::Str(service)],
  ))?;
  // The watcher may ask for our properties before it answers.
  let reply = loop {
    let m = c.read()?;
    if m.reply_serial == Some(serial) {
      break m;
    }
    if m.kind == Kind::Call && m.path.as_deref() == Some(PATH) {
      sender.send(&answer(&m, &title, &icon, &on_event))?;
    }
  };
  if reply.kind == Kind::Error {
    on_event(LinuxEvent::Log(format!(
      "no tray: {:?} (GNOME needs the AppIndicator extension)",
      reply.error_name
    )));
  } else {
    on_event(LinuxEvent::Log("the tray icon is registered".into()));
  }
  let answers = c.sender();
  thread::spawn(move || {
    loop {
      let m = match c.read() {
        Ok(m) => m,
        Err(e) => {
          on_event(LinuxEvent::Log(format!("the bus closed: {e}")));
          return;
        },
      };
      match m.kind {
        Kind::Call if m.path.as_deref() == Some(PATH) => {
          let _ = answers.send(&answer(&m, &title, &icon, &on_event));
        },
        Kind::Call => {
          let _ = answers.send(&Message::error(
            &m,
            "org.freedesktop.DBus.Error.UnknownObject",
            "not here",
          ));
        },
        Kind::Signal if m.member.as_deref() == Some("ActionInvoked") => {
          if let (Some(id), Some(key)) = (
            m.body.first().and_then(Value::as_u32),
            m.body.get(1).and_then(Value::as_str),
          ) {
            on_event(LinuxEvent::Clicked(id, key.to_owned()));
          }
        },
        Kind::Signal if m.member.as_deref() == Some("NotificationClosed") => {
          if let (Some(id), Some(why)) = (
            m.body.first().and_then(Value::as_u32),
            m.body.get(1).and_then(Value::as_u32),
          ) {
            on_event(LinuxEvent::Closed(id, why));
          }
        },
        // The reply to a Notify gives its id.
        Kind::Return => {
          if let Some(id) = m.body.first().and_then(Value::as_u32) {
            on_event(LinuxEvent::Shown(id));
          }
        },
        Kind::Error => on_event(LinuxEvent::Log(format!(
          "error: {:?} {:?}",
          m.error_name, m.body
        ))),
        _ => {},
      }
    }
  });
  Ok(Bus { sender })
}

impl Bus {
  /// Shows a notification with buttons, each an id and a label. Its id
  /// comes back as `LinuxEvent::Shown`.
  pub fn notify(
    &self,
    title: &str,
    body: &str,
    buttons: &[(&str, &str)],
  ) -> io::Result<()> {
    let mut actions = vec!["default", "Open"];
    for (id, label) in buttons.iter().take(2) {
      actions.extend([*id, *label]);
    }
    self.sender.send(&Message::call(
      "org.freedesktop.Notifications",
      "/org/freedesktop/Notifications",
      "org.freedesktop.Notifications",
      "Notify",
      vec![
        Value::Str("Dovetail notify-tray".into()),
        Value::U32(0),
        Value::Str(String::new()),
        Value::Str(title.into()),
        Value::Str(body.into()),
        Value::strings(&actions),
        Value::dict(vec![("urgency", Value::Byte(1))]),
        Value::I32(-1),
      ],
    ))?;
    Ok(())
  }

  /// Shows progress and a count on the application's taskbar entry, where
  /// the dock shows them.
  pub fn launcher(
    &self,
    progress: Option<f64>,
    count: Option<i64>,
    urgent: bool,
  ) -> io::Result<()> {
    self.sender.send(&Message::signal(
      "/com/canonical/unity/launcherentry/1",
      "com.canonical.Unity.LauncherEntry",
      "Update",
      vec![
        Value::Str(DESKTOP.into()),
        Value::dict(vec![
          ("progress", Value::F64(progress.unwrap_or(0.0))),
          ("progress-visible", Value::Bool(progress.is_some())),
          ("count", Value::I64(count.unwrap_or(0))),
          ("count-visible", Value::Bool(count.is_some())),
          ("urgent", Value::Bool(urgent)),
        ]),
      ],
    ))?;
    Ok(())
  }
}
