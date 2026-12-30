//! An icon in the system tray or menu bar, with a menu of commands (M23,
//! D0033).

use std::cell::RefCell;

use dovetail::{
  Callback, MenuItemSpec, SystemIcon, Tray, TraySpec, View, set_tray, use_state,
};
use dovetail_macros::component;

use crate::commands::Commands;
use crate::views::{ACTION_ID, Menu, model};

/// Takes the tray icon away when its component goes.
#[derive(Default)]
struct Shown {
  /// What the system was last given, so it is told only of changes.
  last: RefCell<Option<TraySpec>>,
}

impl Drop for Shown {
  fn drop(&mut self) {
    if self.last.borrow().is_some() {
      set_tray(None);
    }
  }
}

/// An item as the system's tray menus take it: they show no icons or
/// shortcuts.
fn plain(item: MenuItemSpec) -> MenuItemSpec {
  match item {
    MenuItemSpec::Command { id, label, enabled, checked, .. } => {
      MenuItemSpec::Command {
        id,
        label,
        enabled,
        key: None,
        icon: None,
        checked,
      }
    },
    MenuItemSpec::Submenu(mut menu) => {
      menu.items = menu.items.into_iter().map(plain).collect();
      MenuItemSpec::Submenu(menu)
    },
    MenuItemSpec::Separator => MenuItemSpec::Separator,
  }
}

/// An icon in the system tray (Windows and Linux) or the menu bar
/// (macOS), shown while this component is (M23).
///
/// - `menu` is its menu, made from commands as a [`MenuBar`]'s menus are:
///   disabled commands are greyed out, and a chosen one runs. Its title
///   is not shown.
/// - `tooltip` is shown when the pointer rests on it, and is its name for
///   assistive tools.
/// - `on_click` is called when it is clicked, where the system tells:
///   Windows and Linux. On macOS a click opens the menu.
/// - While it shows, the application keeps running with no window open,
///   whatever its exit policy, so the menu should have a command that
///   quits.
///
/// Make the icon once, as with `use_state(|| icon.system_icon()).get()`:
/// a new one is given to the system again each time this builds.
///
/// GNOME shows no tray icons without the AppIndicator extension:
/// [`dovetail::tray_shown`] says whether the system shows it.
///
/// [`MenuBar`]: crate::MenuBar
#[component]
pub fn TrayIcon(
  commands: Commands,
  icon: SystemIcon,
  #[prop(into)] tooltip: String,
  menu: Menu,
  #[prop(default)] on_click: Option<Callback<()>>,
) -> View {
  let shown = use_state(Shown::default);
  let (model, actions) = model(commands, std::slice::from_ref(&menu));
  let items: Vec<MenuItemSpec> = model
    .menus
    .into_iter()
    .next()
    .map(|m| m.items)
    .unwrap_or_default()
    .into_iter()
    .map(plain)
    .collect();
  let spec = TraySpec {
    icon: icon.clone(),
    tooltip: tooltip.clone(),
    menu: items,
  };
  let changed = shown.map(|s| s.last.borrow().as_ref() != Some(&spec));
  if changed {
    let on_choose = Callback::new(move |id: String| {
      match id
        .strip_prefix(ACTION_ID)
        .and_then(|n| n.parse::<usize>().ok())
      {
        Some(n) => {
          if let Some(a) = actions.get(n).filter(|a| a.enabled) {
            a.on_choose.call(());
          }
        },
        None => {
          commands.run(&id);
        },
      }
    });
    set_tray(Some(Tray {
      icon: spec.icon.clone(),
      tooltip: spec.tooltip.clone(),
      menu: spec.menu.clone(),
      on_choose,
      on_click,
    }));
    shown.map(|s| *s.last.borrow_mut() = Some(spec));
  }
  View::Empty
}
