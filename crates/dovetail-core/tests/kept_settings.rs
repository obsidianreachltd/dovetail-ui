//! M34 step 4: `Settings` keeps named values in a file, reads them back
//! on the next run, keeps the good lines of a file with wrong ones, never
//! leaves the file half written, and builds again only the readers of a
//! value that changed.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};

use dovetail_core::host::{run_rescues, run_task_messages};
use dovetail_core::{
  BuildContext, Component, KeepFileError, Settings, Tree, View, use_state,
};

thread_local! {
  /// The settings the last `Host` made.
  static MADE: Cell<Option<Settings>> = const { Cell::new(None) };
  /// The name of each reader, each time it builds.
  static BUILT: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
}

fn built() -> Vec<&'static str> {
  let mut names = BUILT.with_borrow_mut(std::mem::take);
  names.sort_unstable();
  names
}

/// Reads one value, or the `theme` setting, or nothing, while it builds.
struct Reader;

#[derive(PartialEq)]
struct ReaderProps {
  settings: Settings,
  name: &'static str,
}

impl Component for Reader {
  type Props = ReaderProps;

  fn build(
    props: &ReaderProps,
    _: &mut BuildContext<'_>,
  ) -> View {
    BUILT.with_borrow_mut(|b| b.push(props.name));
    let text = match props.name {
      "nothing" => String::new(),
      "theme-setting" => props
        .settings
        .setting("theme", "system".to_owned())
        .get(),
      name => props
        .settings
        .get::<String>(name)
        .unwrap_or_default(),
    };
    View::text(text)
  }
}

/// Makes the settings, and with `readers` shows a reader of `theme`, one
/// of `unit`, one of the `theme` setting and one that reads nothing.
struct Host;

impl Component for Host {
  type Props = bool;

  fn build(
    readers: &bool,
    _: &mut BuildContext<'_>,
  ) -> View {
    let settings = use_state(Settings::new).get();
    MADE.set(Some(settings));
    if !*readers {
      return View::text("settings");
    }
    let reader =
      |name| View::component::<Reader>(ReaderProps { settings, name });
    View::fragment([
      reader("theme"),
      reader("unit"),
      reader("theme-setting"),
      reader("nothing"),
    ])
  }
}

/// A tree that made a fresh `Settings`, and the settings.
fn mount(readers: bool) -> (Tree, Settings) {
  let mut tree = Tree::new();
  tree.mount(View::component::<Host>(readers));
  (tree, MADE.get().expect("the host built"))
}

fn test_dir(name: &str) -> PathBuf {
  let dir = std::env::temp_dir()
    .join(format!("dovetail-kept-{name}-{}", std::process::id()));
  let _ = std::fs::remove_dir_all(&dir);
  dir
}

fn read(path: &Path) -> String {
  std::fs::read_to_string(path).expect("the settings file")
}

#[test]
fn values_are_written_once_the_event_is_handled_and_read_on_the_next_run() {
  let dir = test_dir("next-run");
  let path = dir.join("settings.txt");
  let (tree, settings) = mount(false);
  assert_eq!(settings.keep_in_file(&path), Ok(()), "no file is no error");

  settings.set("theme", "dark");
  settings.set("zoom", 1.5);
  settings.set("note", "two\nlines");
  assert!(!path.exists(), "not written while the event is handled");
  run_task_messages();
  assert_eq!(
    read(&path),
    "dovetail-settings 1\nnote = two\\nlines\ntheme = dark\nzoom = 1.5\n"
  );
  settings.remove("note");
  settings.flush();
  assert!(!read(&path).contains("note"), "flush writes at once");
  drop(tree);

  let (_tree, next) = mount(false);
  assert_eq!(next.keep_in_file(&path), Ok(()));
  assert_eq!(next.get::<String>("theme").as_deref(), Some("dark"));
  assert_eq!(next.get::<f32>("zoom"), Some(1.5));
  assert_eq!(next.get::<u32>("zoom"), None, "does not read as a u32");
  assert_eq!(next.get::<String>("missing"), None);
  assert_eq!(next.names(""), ["theme", "zoom"]);
  let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_file_is_not_written_when_nothing_changed() {
  let dir = test_dir("unchanged");
  let path = dir.join("settings.txt");
  let (_tree, settings) = mount(false);
  settings.keep_in_file(&path).unwrap();
  settings.set("theme", "dark");
  settings.flush();
  std::fs::remove_file(&path).unwrap();

  // The same value, and a value set and taken back, write nothing.
  settings.set("theme", "dark");
  settings.set("unit", "mm");
  settings.remove("unit");
  run_task_messages();
  settings.flush();
  assert!(!path.exists(), "nothing was written");
  let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_change_waiting_to_be_written_is_written_when_the_settings_go() {
  let dir = test_dir("on-drop");
  let path = dir.join("settings.txt");
  let (tree, settings) = mount(false);
  settings.keep_in_file(&path).unwrap();
  settings.set("theme", "light");
  assert!(!path.exists());
  drop(tree);
  assert_eq!(read(&path), "dovetail-settings 1\ntheme = light\n");
  let _ = std::fs::remove_dir_all(&dir);
}

/// A panic writes a change still waiting (M29); with none waiting, the
/// rescue has nothing to say.
#[test]
fn a_change_waiting_to_be_written_is_written_after_a_panic() {
  let dir = test_dir("rescue");
  let path = dir.join("settings.txt");
  let (_tree, settings) = mount(false);
  settings.keep_in_file(&path).unwrap();
  assert!(run_rescues().is_empty());
  settings.set("theme", "light");
  assert!(!path.exists());
  assert_eq!(run_rescues(), ["a change to the settings was written"]);
  assert_eq!(
    read(&path),
    "dovetail-settings 1
theme = light
"
  );
  assert!(run_rescues().is_empty(), "written once");
  let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_with_wrong_lines_keeps_its_other_values() {
  let dir = test_dir("wrong");
  std::fs::create_dir_all(&dir).unwrap();
  let path = dir.join("settings.txt");
  let text = "dovetail-settings 1\ntheme = dark\nnot a setting\nunit = mm\n";
  std::fs::write(&path, text).unwrap();

  let (_tree, settings) = mount(false);
  let Err(KeepFileError::Format(error)) = settings.keep_in_file(&path) else {
    panic!("the wrong line is reported");
  };
  assert_eq!(error.lines.len(), 1);
  assert_eq!(error.lines[0].line, 3);
  assert_eq!(settings.get::<String>("theme").as_deref(), Some("dark"));
  assert_eq!(settings.get::<String>("unit").as_deref(), Some("mm"));
  assert_eq!(read(&path), text, "left as it is until a value changes");

  settings.set("unit", "in");
  settings.flush();
  assert_eq!(
    read(&path),
    "dovetail-settings 1\ntheme = dark\nunit = in\n"
  );
  let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_that_cannot_be_read_gives_no_values() {
  let dir = test_dir("unreadable");
  let path = dir.join("settings.txt");
  // A folder where the file should be cannot be read as one.
  std::fs::create_dir_all(&path).unwrap();
  let (_tree, settings) = mount(false);
  assert!(matches!(
    settings.keep_in_file(&path),
    Err(KeepFileError::Io(_))
  ));
  assert_eq!(settings.names(""), Vec::<String>::new());
  settings.set("theme", "dark");
  settings.flush();
  assert!(
    settings.write_error().is_some(),
    "it cannot be written either"
  );
  assert!(path.is_dir(), "left as it is");
  let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_write_that_fails_leaves_the_old_file_whole() {
  let dir = test_dir("whole");
  let path = dir.join("settings.txt");
  let (_tree, settings) = mount(false);
  settings.keep_in_file(&path).unwrap();
  settings.set("theme", "dark");
  settings.flush();
  let old = read(&path);

  // A folder where the fresh file would go stops the write part way.
  std::fs::create_dir_all(dir.join("settings.txt.saving")).unwrap();
  settings.set("theme", "light");
  settings.flush();
  assert!(settings.write_error().is_some(), "the error is kept");
  assert_eq!(read(&path), old, "left whole");

  std::fs::remove_dir(dir.join("settings.txt.saving")).unwrap();
  settings.set("unit", "mm");
  settings.flush();
  assert!(
    settings.write_error().is_none(),
    "written when it next changes"
  );
  assert_eq!(read(&path), settings.to_text());
  let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn only_the_readers_of_a_changed_value_are_built_again() {
  let (mut tree, settings) = mount(true);
  assert_eq!(
    built(),
    [
      "nothing",
      "theme",
      "theme-setting",
      "unit"
    ]
  );

  settings.set("unit", "mm");
  tree.update();
  assert_eq!(built(), ["unit"]);

  settings.set("theme", "dark");
  tree.update();
  assert_eq!(built(), ["theme", "theme-setting"]);

  // The same value again changes nothing.
  settings.set("theme", "dark");
  tree.update();
  assert_eq!(built(), Vec::<&str>::new());

  // Readers stay readers after being built again.
  settings.remove("theme");
  tree.update();
  assert_eq!(built(), ["theme", "theme-setting"]);
}

#[test]
fn a_setting_gives_its_default_until_one_is_kept() {
  let (_tree, settings) = mount(false);
  let zoom = settings.setting("zoom", 1.0_f32);
  assert_eq!(zoom.name(), "zoom");
  assert_eq!(zoom.get(), 1.0);
  zoom.set(2.0);
  assert_eq!(zoom.get(), 2.0);
  assert_eq!(settings.get::<f32>("zoom"), Some(2.0));
  settings.set("zoom", "not a number");
  assert_eq!(
    zoom.get(),
    1.0,
    "a value that does not read gives the default"
  );
  zoom.reset();
  assert_eq!(settings.names(""), Vec::<String>::new());
  assert_eq!(zoom.get(), 1.0);
}

#[test]
#[should_panic(expected = "cannot be a setting's name")]
fn a_name_that_is_not_allowed_is_a_mistake() {
  let (_tree, settings) = mount(false);
  settings.set("two words", 1);
}

thread_local! {
  static PANEL: Cell<Option<dovetail_core::ComponentId>> = const { Cell::new(None) };
}

/// A panel that changes the settings from its handlers.
struct Panel;

impl Component for Panel {
  type Props = ();

  fn build(
    (): &(),
    cx: &mut BuildContext<'_>,
  ) -> View {
    PANEL.set(Some(cx.id()));
    View::text("panel")
  }
}

/// M36: a change made by a component that is then removed is still
/// written, and so are later changes. The write's timer has no owner.
#[test]
fn a_change_from_a_component_that_goes_is_still_written() {
  let dir = test_dir("owner-goes");
  let path = dir.join("settings.txt");
  let (_tree, settings) = mount(false);
  settings.keep_in_file(&path).unwrap();
  let mut panel = Tree::new();
  panel.mount(View::component::<Panel>(()));
  // As the panel's click handler would, running as the panel.
  dovetail_core::with_owner(PANEL.get(), || settings.set("theme", "dark"));
  drop(panel);
  run_task_messages();
  assert_eq!(read(&path), "dovetail-settings 1\ntheme = dark\n");
  settings.set("theme", "light");
  run_task_messages();
  assert_eq!(read(&path), "dovetail-settings 1\ntheme = light\n");
  let _ = std::fs::remove_dir_all(&dir);
}
