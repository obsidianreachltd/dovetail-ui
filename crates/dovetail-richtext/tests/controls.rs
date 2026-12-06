//! M26 "Done when" items 1, 2, 5 and 6, headless: the editor and view
//! used with the keyboard and pointer through a window's session, the
//! formatting toolbar following the selection, lists, links, and the
//! accessibility tree. The pointer's shapes over text and links are M32's.

extern crate dovetail_core as dovetail;

use std::cell::RefCell;
use std::rc::Rc;

use dovetail::{
  CursorIcon, KeyEvent, Modifiers, NamedKey, Role, View, use_state,
};
use dovetail_commands::{CommandButton, CommandScope, Commands, Shortcut};
use dovetail_controls::{Button, Column};
use dovetail_locale::{Locale, Localised};
use dovetail_macros::{component, ui};
use dovetail_richtext::{
  Block, FormattingToolbar, RichDocument, RichEditor, RichTextEditor,
  RichTextView, define_format_commands,
};
use dovetail_testing::{Options, TestUi, role};

thread_local! {
  static EDITOR: RefCell<Option<(RichEditor, Commands)>> = const { RefCell::new(None) };
  static LINKS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn editor() -> RichEditor {
  EDITOR.with_borrow(|e| e.expect("built").0)
}

#[component]
fn Writer() -> View {
  let editor = use_state(|| RichEditor::new(RichDocument::new())).get();
  let commands =
    use_state(move || define_format_commands(Commands::new(), editor)).get();
  EDITOR.with_borrow_mut(|e| *e = Some((editor, commands)));
  ui! {
    CommandScope {
      commands: commands,
      Column {
        FormattingToolbar { commands: commands, editor: editor }
        RichTextEditor {
          editor: editor,
          label: "Notes",
          height: Some(300.0),
          on_link: move |url: String| LINKS.with_borrow_mut(|l| l.push(url)),
        }
      }
    }
  }
}

fn writer() -> TestUi {
  let mut ui = TestUi::with_options(
    ui! { Writer {} },
    Options {
      size: (900.0, 600.0).into(),
      ..Options::default()
    },
  );
  ui.focus(role(Role::MultilineTextInput).label("Notes"));
  ui
}

fn shortcut_shift(c: char) -> KeyEvent {
  let mut e = KeyEvent::character(c)
    .with(Modifiers { shift: true, ..Modifiers::COMMAND });
  e.text = None;
  e
}

#[test]
fn typing_with_shortcuts_makes_styles_that_undo() {
  let mut ui = writer();
  ui.type_text("Plain ");
  ui.shortcut('b');
  ui.type_text("bold");
  ui.shortcut('b');
  ui.type_text(" and ");
  ui.shortcut('i');
  ui.type_text("italic");
  let d = editor().document();
  assert_eq!(d.text(), "Plain bold and italic");
  let styled: Vec<(String, bool, bool)> = d.paragraphs()[0]
    .runs
    .iter()
    .map(|r| (r.text.clone(), r.style.bold, r.style.italic))
    .collect();
  assert_eq!(
    styled,
    [
      ("Plain ".into(), false, false),
      ("bold".into(), true, false),
      (" and ".into(), false, false),
      ("italic".into(), false, true)
    ]
  );
  // The editor reads its text and value to assistive tools.
  let field = ui.find(role(Role::MultilineTextInput));
  assert_eq!(field.value(), Some("Plain bold and italic"));
  // Select "bold": Bold shows pressed; with "Plain bold", mixed.
  editor().set_selection(6, 10);
  ui.update();
  assert_eq!(
    ui.find(role(Role::Button).label("Bold")).is_on(),
    Some(true)
  );
  editor().set_selection(0, 10);
  ui.update();
  let bold = ui.find(role(Role::Button).label("Bold"));
  // Mixed: toggled, but neither on nor off.
  assert!(
    bold.node().toggled.is_some() && bold.is_on().is_none(),
    "{:?}",
    bold.node().toggled
  );
  // A click on Bold makes it all bold, and Undo takes it back.
  ui.click(role(Role::Button).label("Bold"));
  assert!(
    editor().document().paragraphs()[0].runs[0]
      .style
      .bold
  );
  ui.focus(role(Role::MultilineTextInput));
  ui.shortcut('z');
  assert!(
    !editor().document().paragraphs()[0].runs[0]
      .style
      .bold
  );
}

#[test]
fn headings_and_lists_from_the_toolbar_and_keys() {
  let mut ui = writer();
  ui.type_text("Title\nfirst\nsecond");
  editor().set_selection(0, 0);
  ui.update();
  ui.click(role(Role::RadioButton).label("Heading 1"));
  assert_eq!(
    editor().document().paragraphs()[0].format.block,
    Block::Heading(1)
  );
  // Select the two lines below and make them a numbered list.
  editor().set_selection(6, 18);
  ui.update();
  ui.click(role(Role::Button).label("Numbered list"));
  let blocks: Vec<Block> = editor()
    .document()
    .paragraphs()
    .iter()
    .map(|p| p.format.block)
    .collect();
  assert_eq!(
    blocks,
    [
      Block::Heading(1),
      Block::Numbered(0),
      Block::Numbered(0)
    ]
  );
  // Tab nests the second item; Shift+Tab takes it out again.
  editor().set_selection(18, 18);
  ui.focus(role(Role::MultilineTextInput));
  ui.key(NamedKey::Tab);
  assert_eq!(
    editor().document().paragraphs()[2].format.block,
    Block::Numbered(1)
  );
  ui.press(
    KeyEvent::named(NamedKey::Tab)
      .with(Modifiers { shift: true, ..Modifiers::default() }),
  );
  assert_eq!(
    editor().document().paragraphs()[2].format.block,
    Block::Numbered(0)
  );
  // Enter twice ends the list.
  ui.key(NamedKey::Enter);
  ui.key(NamedKey::Enter);
  let d = editor().document();
  assert_eq!(d.paragraphs().len(), 4);
  assert_eq!(d.paragraphs()[3].format.block, Block::Body);
  assert_eq!(d.to_markdown(), "# Title\n\n1. first\n2. second\n\n\n");
}

#[test]
fn up_and_down_move_by_lines_and_home_and_end_by_line_ends() {
  let mut ui = writer();
  ui.type_text("one\ntwo three\nfour");
  editor().set_selection(5, 5);
  ui.update();
  ui.key(NamedKey::ArrowUp);
  assert_eq!(editor().selection(), (1, 1));
  ui.key(NamedKey::ArrowDown);
  ui.key(NamedKey::ArrowDown);
  assert_eq!(editor().selection().1, 15, "the same place across");
  ui.key(NamedKey::Home);
  assert_eq!(editor().selection().1, 14);
  ui.press(
    KeyEvent::named(NamedKey::End)
      .with(Modifiers { shift: true, ..Modifiers::default() }),
  );
  assert_eq!(editor().selection(), (14, 18));
}

#[test]
fn copy_and_paste_keep_styles_and_plain_paste_drops_them() {
  let mut ui = writer();
  ui.type_text("a ");
  ui.shortcut('b');
  ui.type_text("bold");
  ui.shortcut('a');
  ui.shortcut('c');
  ui.key(NamedKey::End);
  ui.press(KeyEvent::named(NamedKey::End).with(Modifiers::COMMAND));
  ui.key(NamedKey::Enter);
  ui.shortcut('v');
  let d = editor().document();
  assert_eq!(d.text(), "a bold\na bold");
  assert!(d.paragraphs()[1].runs[1].style.bold);
  // A plain paste takes the style where it goes: at the start, plain.
  ui.press(KeyEvent::named(NamedKey::Home).with(Modifiers::COMMAND));
  ui.press(shortcut_shift('v'));
  let d = editor().document();
  assert_eq!(d.paragraphs()[0].text(), "a bolda bold");
  assert!(!d.paragraphs()[0].runs[0].style.bold);
  assert_eq!(d.paragraphs()[0].runs[0].text, "a bolda ");
}

#[test]
fn links_are_made_from_the_toolbar_and_followed_with_the_modifier() {
  let mut ui = writer();
  ui.type_text("see the site");
  editor().set_selection(8, 12);
  ui.update();
  ui.click(role(Role::Button).label("Link"));
  ui.focus(role(Role::TextInput).label("Link address"));
  ui.type_text("https://example.com\n");
  assert_eq!(
    editor().document().paragraphs()[0].runs[1]
      .style
      .link
      .as_deref(),
    Some("https://example.com")
  );
  // Mod+Enter in the link follows it, to the application's handler.
  editor().set_selection(10, 10);
  ui.focus(role(Role::MultilineTextInput));
  ui.press(KeyEvent::named(NamedKey::Enter).with(Modifiers::COMMAND));
  assert_eq!(LINKS.with_borrow(Clone::clone), ["https://example.com"]);
}

#[component]
fn Notes() -> View {
  let doc = RichDocument::from_markdown(
    "# Release notes\n\nVersion **2** is out. See [the site](https://example.com) and [the docs](https://example.com/docs).\n\n- faster\n- smaller\n",
  );
  ui! {
    Column {
      RichTextView {
        document: doc,
        label: "Release notes",
        on_link: move |url: String| LINKS.with_borrow_mut(|l| l.push(url)),
      }
      Button { text: "after" }
    }
  }
}

#[test]
fn a_view_wraps_and_its_links_are_reached_with_tab_and_followed() {
  LINKS.with_borrow_mut(Vec::clear);
  let mut ui = TestUi::with_options(
    ui! { Notes {} },
    Options {
      size: (260.0, 600.0).into(),
      ..Options::default()
    },
  );
  let view = ui.find(role(Role::MultilineTextInput).label("Release notes"));
  assert!(view.node().read_only, "read-only");
  // The narrow window wraps the paragraph onto several lines.
  assert!(view.rect().height > 120.0, "{:?}", view.rect());
  ui.focus(role(Role::MultilineTextInput));
  ui.key(NamedKey::Tab);
  ui.key(NamedKey::Enter);
  ui.key(NamedKey::Tab);
  ui.key(NamedKey::Enter);
  assert_eq!(
    LINKS.with_borrow(Clone::clone),
    [
      "https://example.com",
      "https://example.com/docs"
    ]
  );
  // Past the last link, Tab moves focus on.
  ui.key(NamedKey::Tab);
  assert_eq!(
    ui.focused()
      .and_then(|f| f.label().map(str::to_owned))
      .as_deref(),
    Some("after")
  );
  let _ = Rc::new(());
}

#[test]
fn the_toolbar_and_undo_steps_are_in_german() {
  let mut ui = TestUi::with_options(
    ui! { Writer {} },
    Options {
      size: (900.0, 600.0).into(),
      ..Options::default()
    }
    .in_locale(Locale::parse("de").unwrap()),
  );
  ui.find(role(Role::Group).label("Schriftschnitt"));
  ui.find(role(Role::RadioButton).label("Überschrift 1"));
  ui.focus(role(Role::MultilineTextInput).label("Notes"));
  ui.type_text("Hallo");
  assert_eq!(editor().history().undo_name().as_deref(), Some("Eingabe"));
  editor().set_selection(0, 5);
  ui.update();
  ui.click(role(Role::Button).label("Fett"));
  assert_eq!(
    editor().history().undo_name().as_deref(),
    Some("Formatieren")
  );
}

thread_local! {
  static SHOWN_IN: RefCell<Option<dovetail::Signal<Locale>>> = const { RefCell::new(None) };
}

/// Commands defined once, in English, and shown in two places: a button
/// in English and one inside a `Localised` whose locale the test changes.
/// No toolbar is shown.
#[component]
fn TwoLocales() -> View {
  let editor = use_state(|| RichEditor::new(RichDocument::new())).get();
  let commands =
    use_state(move || define_format_commands(Commands::new(), editor)).get();
  let shown_in = use_state(|| Locale::parse("de").unwrap());
  EDITOR.with_borrow_mut(|e| *e = Some((editor, commands)));
  SHOWN_IN.with_borrow_mut(|s| *s = Some(shown_in));
  ui! {
    CommandScope {
      commands: commands,
      Column {
        CommandButton { commands: commands, id: "format.bold" }
        Localised {
          locale: Some(shown_in.get()),
          CommandButton { commands: commands, id: "format.italic" }
        }
      }
    }
  }
}

#[test]
fn command_names_follow_the_locale_of_what_shows_them() {
  let mut ui = TestUi::with_options(
    ui! { TwoLocales {} },
    Options {
      size: (900.0, 600.0).into(),
      ..Options::default()
    },
  );
  ui.find(role(Role::Button).label("Bold"));
  ui.find(role(Role::Button).label("Kursiv"));
  // Outside any component, the system's locale: English in a test.
  let commands = EDITOR.with_borrow(|e| e.expect("built").1);
  assert_eq!(commands.info("format.italic").unwrap().name, "Italic");
  // The locale changes while the application runs.
  SHOWN_IN.with_borrow(|s| {
    s.expect("built")
      .set(Locale::parse("ar").unwrap())
  });
  ui.update();
  ui.find(role(Role::Button).label("مائل"));
  ui.find(role(Role::Button).label("Bold"));
  // The shortcuts are unchanged.
  assert_eq!(
    commands
      .info("format.italic")
      .unwrap()
      .shortcut
      .map(|s| s.to_string()),
    Some(Shortcut::parse("Mod+I").unwrap().to_string())
  );
}

#[component]
fn LinkView(editable: bool) -> View {
  let doc = RichDocument::from_markdown(
    "[the site](https://example.com) and some plain words",
  );
  let editor = use_state({
    let doc = doc.clone();
    move || RichEditor::new(doc)
  })
  .get();
  if editable {
    ui! { RichTextEditor { editor: editor, label: "Text" } }
  } else {
    ui! { RichTextView { document: doc, label: "Text" } }
  }
}

/// The window for M32's rich text cursors, and points over the link at the
/// start of the first line and over plain words at its end.
fn link_view(editable: bool) -> (TestUi, (f32, f32), (f32, f32)) {
  let ui = TestUi::with_options(
    ui! { LinkView { editable: editable } },
    Options {
      size: (600.0, 300.0).into(),
      ..Options::default()
    },
  );
  let rect = ui
    .find(role(Role::MultilineTextInput).label("Text"))
    .rect();
  let y = rect.y + 16.0;
  let link = (rect.x + 16.0, y);
  let plain = (rect.x + rect.width - 16.0, y);
  (ui, link, plain)
}

#[test]
fn a_view_shows_the_i_beam_and_the_hand_over_a_link() {
  let (mut ui, link, plain) = link_view(false);
  ui.move_to(plain, Modifiers::default());
  assert_eq!(ui.cursor_icon(), Some(CursorIcon::Text));
  ui.move_to(link, Modifiers::default());
  assert_eq!(ui.cursor_icon(), Some(CursorIcon::Pointer));
}

#[test]
fn an_editor_shows_the_hand_over_a_link_only_with_the_modifier() {
  let (mut ui, link, plain) = link_view(true);
  ui.move_to(link, Modifiers::default());
  assert_eq!(ui.cursor_icon(), Some(CursorIcon::Text));
  // Holding the shortcut modifier changes the cursor without a move.
  ui.hold(Modifiers::COMMAND);
  assert_eq!(ui.cursor_icon(), Some(CursorIcon::Pointer));
  ui.move_to(plain, Modifiers::COMMAND);
  assert_eq!(ui.cursor_icon(), Some(CursorIcon::Text));
  ui.move_to(link, Modifiers::COMMAND);
  ui.hold(Modifiers::default());
  assert_eq!(ui.cursor_icon(), Some(CursorIcon::Text));
}
