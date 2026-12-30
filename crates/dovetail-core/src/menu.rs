//! Menus handed to the system, where it has a menu bar of its own, such as
//! macOS (M08).
//!
//! The desktop crate installs a [`NativeMenus`] host with
//! [`set_native_menus`] on systems that have one. A menu bar component
//! then gives it a [`MenuModel`] instead of drawing menus in the window.

use std::cell::RefCell;
use std::rc::Rc;

use crate::input::{KeyCode, KeyEvent, Modifiers, NamedKey};
use crate::view::Callback;

/// The menus of a menu bar, in order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MenuModel {
  /// The menus, left to right.
  pub menus: Vec<MenuSpec>,
}

/// One menu, in the bar or inside another: its title and items.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuSpec {
  /// The title in the menu bar, or on the item that opens it.
  pub title: String,
  /// The items, top to bottom.
  pub items: Vec<MenuItemSpec>,
}

/// One item in a menu.
#[derive(Clone, Debug, PartialEq)]
pub enum MenuItemSpec {
  /// A line between groups of items.
  Separator,
  /// An item that runs a command.
  Command {
    /// The command's id, passed back when the item is chosen.
    id: String,
    /// The text shown.
    label: String,
    /// The item can be chosen now.
    enabled: bool,
    /// The keyboard shortcut shown next to it, if any.
    key: Option<MenuKey>,
    /// The command's icon, if it has one (M17).
    icon: Option<MenuIcon>,
    /// For a command that is on or off, whether it is on, shown with a
    /// tick (M25). `None` for a plain command.
    checked: Option<bool>,
  },
  /// A menu inside this one, opened from an item with its title (D0060).
  /// One with no items cannot be opened.
  Submenu(MenuSpec),
}

/// An icon for a system menu item (M17, D0024), drawn ready for the
/// system: this crate knows no image types.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuIcon {
  /// Its size in points (logical pixels) in the menu.
  pub size: f32,
  /// Width in pixels: more than `size` for sharp displays.
  pub width: u32,
  /// Height in pixels.
  pub height: u32,
  /// Red, green, blue and alpha bytes for each pixel, row by row, in sRGB,
  /// premultiplied by alpha, as system image types take them.
  pub pixels: Rc<[u8]>,
  /// A one-colour icon, which the system colours as it colours the menu's
  /// text; its colour bytes are black.
  pub template: bool,
}

/// A keyboard shortcut, as a system menu shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuKey {
  /// The key: a lower-case character such as `z`, or a name such as `F5`.
  pub key: String,
  /// With the platform's main modifier: Command on macOS, Ctrl elsewhere.
  pub primary: bool,
  /// With Shift.
  pub shift: bool,
  /// With Alt (Option on macOS).
  pub alt: bool,
  /// With the other modifier: Control on macOS, the Windows key elsewhere
  /// (M19).
  pub other: bool,
}

impl MenuKey {
  /// The key press this shortcut stands for, typing no text, or `None` for
  /// a key name that has no press.
  ///
  /// On macOS the menu bar runs an item when its shortcut is pressed,
  /// before the window sees the key. The desktop hands the key back to
  /// the window as this press first, so a focused text field gets it, as
  /// it does on the other systems.
  pub fn key_event(&self) -> Option<KeyEvent> {
    let mut chars = self.key.chars();
    let code = match (chars.next(), chars.next()) {
      (Some(' '), None) => KeyCode::Named(NamedKey::Space),
      (Some(c), None) => KeyCode::Character(c.to_lowercase().collect()),
      _ => KeyCode::Named(named_key(&self.key)?),
    };
    let mac = cfg!(target_os = "macos");
    let modifiers = Modifiers {
      shift: self.shift,
      alt: self.alt,
      // The main modifier is Command on macOS and Ctrl elsewhere; the
      // other is Control on macOS and the Windows key elsewhere.
      control: if mac { self.other } else { self.primary },
      meta: if mac { self.primary } else { self.other },
    };
    Some(KeyEvent::new(code, modifiers))
  }
}

/// The named key for a shortcut's word, as `dovetail-commands` writes it.
fn named_key(word: &str) -> Option<NamedKey> {
  Some(match word {
    "Enter" => NamedKey::Enter,
    "Esc" => NamedKey::Escape,
    "Tab" => NamedKey::Tab,
    "Space" => NamedKey::Space,
    "Backspace" => NamedKey::Backspace,
    "Delete" => NamedKey::Delete,
    "Insert" => NamedKey::Insert,
    "Left" => NamedKey::ArrowLeft,
    "Right" => NamedKey::ArrowRight,
    "Up" => NamedKey::ArrowUp,
    "Down" => NamedKey::ArrowDown,
    "Home" => NamedKey::Home,
    "End" => NamedKey::End,
    "PageUp" => NamedKey::PageUp,
    "PageDown" => NamedKey::PageDown,
    "F1" => NamedKey::F1,
    "F2" => NamedKey::F2,
    "F3" => NamedKey::F3,
    "F4" => NamedKey::F4,
    "F5" => NamedKey::F5,
    "F6" => NamedKey::F6,
    "F7" => NamedKey::F7,
    "F8" => NamedKey::F8,
    "F9" => NamedKey::F9,
    "F10" => NamedKey::F10,
    "F11" => NamedKey::F11,
    "F12" => NamedKey::F12,
    "Menu" => NamedKey::ContextMenu,
    _ => return None,
  })
}

/// A system menu bar that shows menus for the application.
pub trait NativeMenus {
  /// Shows `menus` in the system menu bar, replacing what was there.
  /// `on_choose` is called with a command's id when its item is chosen.
  fn set_menus(
    &self,
    menus: &MenuModel,
    on_choose: Callback<String>,
  );
}

thread_local! {
  static NATIVE: RefCell<Option<Rc<dyn NativeMenus>>> = const { RefCell::new(None) };
}

/// Installs the system menu bar for this thread, or removes it with `None`.
pub fn set_native_menus(host: Option<Rc<dyn NativeMenus>>) {
  NATIVE.with_borrow_mut(|n| *n = host);
}

/// The system menu bar, when this system has one that Dovetail uses.
pub fn native_menus() -> Option<Rc<dyn NativeMenus>> {
  NATIVE.with_borrow(Clone::clone)
}

#[cfg(test)]
mod tests {
  use super::*;

  fn command(
    key: &str,
    shift: bool,
  ) -> MenuKey {
    MenuKey {
      key: key.into(),
      primary: true,
      shift,
      alt: false,
      other: false,
    }
  }

  #[test]
  fn a_menu_shortcut_is_the_press_of_its_keys() {
    let undo = command("z", false).key_event().expect("a key");
    assert_eq!(undo.key, KeyCode::Character("z".into()));
    assert_eq!(undo.modifiers, Modifiers::COMMAND);
    assert_eq!(undo.text, None, "a shortcut types nothing");

    let redo = command("z", true).key_event().expect("a key");
    assert!(redo.modifiers.command() && redo.modifiers.shift);

    assert!(
      command("F5", false)
        .key_event()
        .expect("a key")
        .is(NamedKey::F5)
    );
    let space = command("Space", false)
      .key_event()
      .expect("a key");
    assert!(space.is(NamedKey::Space));
  }

  #[test]
  fn the_other_modifier_is_control_on_macos_and_the_windows_key_elsewhere() {
    let mut key = command("k", false);
    key.primary = false;
    key.other = true;
    let m = key.key_event().expect("a key").modifiers;
    if cfg!(target_os = "macos") {
      assert!(m.control && !m.meta);
    } else {
      assert!(m.meta && !m.control);
    }
  }

  #[test]
  fn an_unknown_key_name_has_no_press() {
    assert_eq!(command("Launch", false).key_event(), None);
  }
}
