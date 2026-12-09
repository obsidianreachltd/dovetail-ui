//! M34 step 3: the layout file is written safely, so a write that fails
//! leaves the old file whole.

extern crate dovetail_core as dovetail;

use std::cell::Cell;
use std::path::{Path, PathBuf};

use dovetail::{View, use_state};
use dovetail_docking::{Axis, Dock, DockLayout, Node, PanelInfo, TabStack};
use dovetail_macros::{component, ui};
use dovetail_testing::TestUi;

thread_local! {
  static DOCK: Cell<Option<Dock>> = const { Cell::new(None) };
}

/// Board beside Inspector, with Console behind Inspector. Hands its dock
/// to the test.
#[component]
fn App() -> View {
  let dock = use_state(|| {
    Dock::new(
      vec![
        PanelInfo::new("board", "Board"),
        PanelInfo::new("inspector", "Inspector"),
        PanelInfo::new("console", "Console"),
      ],
      DockLayout::new(Node::split(
        Axis::Horizontal,
        vec![
          (0.5, Node::Tabs(TabStack::one("board"))),
          (0.5, Node::Tabs(TabStack::of(&["inspector", "console"]))),
        ],
      )),
      |id| View::text(id.to_string()),
    )
  })
  .get();
  DOCK.set(Some(dock));
  View::text("dock")
}

fn test_dir() -> PathBuf {
  let dir = std::env::temp_dir()
    .join(format!("dovetail-dock-kept-{}", std::process::id()));
  let _ = std::fs::remove_dir_all(&dir);
  dir
}

fn read(path: &Path) -> String {
  std::fs::read_to_string(path).expect("the layout file")
}

#[test]
fn a_write_that_fails_leaves_the_old_layout_whole() {
  let dir = test_dir();
  let path = dir.join("layout.txt");
  let _ui = TestUi::new(ui! { App {} });
  let dock = DOCK.get().expect("the dock was built");

  dock
    .keep_in_file(&path)
    .expect("no file is no error");
  let old = read(&path);
  assert_eq!(old, dock.layout().to_text(), "written at once");

  // A folder where the fresh file would go stops the write part way.
  std::fs::create_dir_all(dir.join("layout.txt.saving")).unwrap();
  dock.activate("console");
  assert!(dock.write_error().is_some(), "the error is kept");
  assert_eq!(read(&path), old, "left whole");

  std::fs::remove_dir(dir.join("layout.txt.saving")).unwrap();
  dock.activate("inspector");
  dock.activate("console");
  assert!(dock.write_error().is_none(), "written when it next changes");
  assert_eq!(read(&path), dock.layout().to_text());
  let _ = std::fs::remove_dir_all(&dir);
}
