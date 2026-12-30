//! The self-test: chooses each theme and checks, in the laid-out window:
//!
//! - the window's style (background, focus ring, selection, dark title
//!   bar) and the outermost element's background and text colour;
//! - the colours and shapes of a button, a disabled button, a switch, a
//!   text field and the extension's badge;
//! - that the overriding section's button has the error colour while the
//!   button outside it keeps the primary colour;
//! - that the system mode follows dark, light and high contrast while the
//!   window is open;
//! - that the switches make controls compact, docked panels islands, and
//!   the look flat (M35).
//!
//! Then it chooses the dark theme and compact density, and closes the
//! window at once, so only closing can write the change (M34). It checks
//! the settings file, and runs the example again with `--reopen`, which
//! checks that the window comes back dark and compact.
//!
//! The system's appearance is changed from inside the program, and the
//! settings are kept in a fresh folder of the test's own, so the user's
//! settings are not touched.

use dovetail::theme::{ButtonLook, DisabledLook, TextFieldLook};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use dovetail::desktop::{Application, Context, Frame, WindowId, WindowOptions};
use dovetail::layout::{Content, LayoutBox};
use dovetail::prelude::*;
use dovetail::theme::{ThemeData, choose, chosen_density, window_style};
use dovetail::{Role, SystemAppearance, set_system_appearance};

use crate::{Badge, Choice, Look, SETTINGS, chosen, themes};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
  Show(Choice),
  /// The light theme with every switch on.
  Switched,
  SystemDark,
  SystemLight,
  SystemHighContrast,
  /// The theme kept by the last run: dark and compact. Nothing is chosen.
  Kept,
}

/// What the first run keeps, for the second to find.
const KEPT: Look = Look {
  compact: true,
  islands: false,
  flat: false,
};

/// The settings file the first run leaves.
const KEPT_TEXT: &str = "dovetail-settings 1\n\
                         look.compact = true\n\
                         look.flat = false\n\
                         look.islands = false\n\
                         theme = dark\n";

fn element(b: &LayoutBox) -> Option<&dovetail::Element> {
  match &b.content {
    Content::Element(e) => Some(e),
    _ => None,
  }
}

fn text_of(
  boxes: &[LayoutBox],
  i: usize,
) -> String {
  let mut out = String::new();
  let mut stack = vec![i];
  while let Some(i) = stack.pop() {
    match &boxes[i].content {
      Content::Text { text, .. } => out.push_str(text),
      Content::Element(_) => stack.extend(boxes[i].children.iter().rev()),
      Content::Picture { .. } => {},
    }
  }
  out
}

/// The element with this role whose text starts with `text`.
fn find<'a>(
  boxes: &'a [LayoutBox],
  role: Role,
  text: &str,
) -> Option<&'a dovetail::Element> {
  (0..boxes.len()).find_map(|i| {
    let e = element(&boxes[i])?;
    (e.role == role && text_of(boxes, i).starts_with(text)).then_some(e)
  })
}

/// What a theme should look like in the window: every check, with what
/// was found when one fails.
fn check(
  boxes: &[LayoutBox],
  t: &ThemeData,
) -> Result<(), String> {
  let c = &t.colors;
  let root = boxes
    .iter()
    .find_map(|b| element(b).filter(|e| e.window_style.is_some()))
    .ok_or("no window style")?;
  let want = window_style(t);
  if root.window_style != Some(want) {
    return Err(format!(
      "window style {:?}, want {want:?}",
      root.window_style
    ));
  }
  if root.style.background != c.surface
    || root.style.text_color != Some(c.on_surface)
  {
    return Err("the outermost element's colours".into());
  }
  let ButtonLook { background: fill, text: ink, radius, .. } = t.button_look();
  let primary =
    find(boxes, Role::Button, "Primary").ok_or("no Primary button")?;
  if primary.style.background != fill
    || primary.style.text_color != Some(ink)
    || primary.style.radius != radius.into()
  {
    return Err(format!("the Primary button: {:?}", primary.style));
  }
  let DisabledLook { background: off, text: off_ink } = t.disabled_look();
  let disabled =
    find(boxes, Role::Button, "Disabled").ok_or("no Disabled button")?;
  // Outlined, as buttons are by default: the line, not a fill, is greyed.
  if disabled.style.border.color != off
    || disabled.style.text_color != Some(off_ink)
  {
    return Err("the Disabled button".into());
  }
  let switch = find(boxes, Role::Switch, "A switch").ok_or("no switch")?;
  let track = boxes
    .iter()
    .filter_map(element)
    .find(|e| e.style.background == t.toggle_look().on)
    .is_some();
  if !track || switch.toggled != Some(true) {
    return Err("the switch's track".into());
  }
  let field = boxes
    .iter()
    .filter_map(element)
    .find(|e| e.role == Role::TextInput)
    .ok_or("no text field")?;
  let TextFieldLook {
    background,
    border,
    focused_border: focused,
    ..
  } = t.text_field_look();
  if field.style.background != background
    || (field.style.border.color != border
      && field.style.border.color != focused)
  {
    return Err("the text field".into());
  }
  let badge = boxes
    .iter()
    .filter_map(element)
    .find(|e| e.label.as_deref() == Some("Badge"))
    .ok_or("no badge")?;
  let want = t
    .extensions
    .get::<Badge>()
    .copied()
    .ok_or("no extension")?;
  if badge.style.background != want.background
    || badge.style.text_color != Some(want.text)
  {
    return Err("the badge does not use the extension".into());
  }
  // The override: its button has the error colour; the one outside it
  // keeps the primary.
  let danger = find(boxes, Role::Button, "Delete").ok_or("no Delete button")?;
  if danger.style.background != c.error
    || danger.style.text_color != Some(c.on_error)
  {
    return Err(format!(
      "the overriding section's button: {:?}",
      danger.style.background
    ));
  }
  if c.error == c.primary {
    return Err("error and primary are the same".into());
  }
  // As tall as the density says, and the small dock's tab bars rounded
  // as islands or square when flat (M35).
  let primary_height = (0..boxes.len())
    .find(|&i| {
      element(&boxes[i]).is_some_and(|e| e.role == Role::Button)
        && text_of(boxes, i).starts_with("Primary")
    })
    .map(|i| boxes[i].rect.height);
  match primary_height {
    Some(h) if (h - t.sizes().control).abs() < 0.5 => {},
    h => {
      return Err(format!(
        "the Primary button is {h:?} high, for {}",
        t.sizes().control
      ));
    },
  }
  let corners = t.dock_look().radius;
  // A bar is the element round its tabs that has the fill: the nearest
  // before them, as parents come first.
  let fill = t.tab_look().bar;
  let bars: Vec<_> = (0..boxes.len())
    .filter(|&i| element(&boxes[i]).is_some_and(|e| e.role == Role::TabList))
    .filter_map(|i| {
      boxes[..i]
        .iter()
        .rev()
        .filter_map(element)
        .find(|e| e.style.background == fill)
    })
    .map(|e| e.style.radius)
    .collect();
  if bars.is_empty()
    || bars
      .iter()
      .any(|r| *r != dovetail::Corners::top(corners))
  {
    return Err(format!("tab bars {bars:?}, want corners of {corners}"));
  }
  Ok(())
}

impl Step {
  fn says(self) -> String {
    match self {
      Step::Show(c) => {
        format!("the {c:?} theme reaches the window and every control")
      },
      Step::Switched => {
        "the switches make controls compact, panels islands, and the look flat"
          .into()
      },
      Step::SystemDark => {
        "the System theme turns dark when the system does".into()
      },
      Step::SystemLight => "and light again".into(),
      Step::SystemHighContrast => {
        "and takes high contrast when the system asks for it".into()
      },
      Step::Kept => {
        "the dark theme and compact density chosen before came back".into()
      },
    }
  }

  /// The switches at this step: all on for `Switched`, otherwise off.
  fn look(self) -> Look {
    match self {
      Step::Switched => Look { compact: true, islands: true, flat: true },
      Step::Kept => KEPT,
      _ => Look::default(),
    }
  }

  /// The theme chosen at this step.
  fn choice(self) -> Choice {
    match self {
      Step::Show(c) => c,
      Step::Switched => Choice::Light,
      Step::Kept => Choice::Dark,
      _ => Choice::System,
    }
  }

  /// What the window should show at this step.
  fn wanted(self) -> ThemeData {
    let appearance = match self {
      Step::Show(_) | Step::Switched | Step::SystemLight | Step::Kept => {
        SystemAppearance::default()
      },
      Step::SystemDark => SystemAppearance { dark: true, ..Default::default() },
      Step::SystemHighContrast => SystemAppearance {
        high_contrast: true,
        ..Default::default()
      },
    };
    set_system_appearance(appearance);
    let (data, dark, mode) = themes(self.choice(), self.look());
    let t = choose(&data, dark.as_ref(), mode);
    // A run with `DOVETAIL_DENSITY` set is at that density, whatever the
    // switch says.
    match chosen_density() {
      Some(density) => t.with_density(density),
      None => t,
    }
  }
}

struct Test {
  main: Option<WindowId>,
  /// The folder the settings are kept in.
  folder: PathBuf,
  steps: Vec<Step>,
  at: usize,
  acted: bool,
  /// At the end, choose the theme to keep, and close the window at once.
  keep_at_end: bool,
}

static PASSED: AtomicBool = AtomicBool::new(false);

impl Application for Test {
  fn started(
    &mut self,
    cx: &mut Context<'_>,
  ) {
    set_system_appearance(SystemAppearance::default());
    let options = WindowOptions::new("Themes self-test")
      .with_size(dovetail::Size::new(700.0, 560.0));
    let folder = Some(self.folder.clone());
    match cx.open_ui_window(options, ui! { crate::App { folder: folder } }) {
      Ok(id) => self.main = Some(id),
      Err(e) => {
        println!("FAIL  could not open the window: {e}");
        cx.exit();
      },
    }
    cx.wake_after(Duration::from_secs(20));
  }

  fn draw(
    &mut self,
    _: &mut Context<'_>,
    _: WindowId,
    _: &mut Frame,
  ) {
  }

  fn frame_presented(
    &mut self,
    cx: &mut Context<'_>,
    _: WindowId,
  ) {
    let (Some(main), Some(settings)) = (self.main, SETTINGS.get()) else {
      return;
    };
    let Some(&step) = self.steps.get(self.at) else {
      return;
    };
    if !self.acted {
      // Choose the theme, and set the system's appearance, for this step.
      // The kept theme is only looked at.
      let _ = step.wanted();
      if step != Step::Kept {
        chosen(settings).set(step.choice());
        step.look().keep(settings);
      }
      self.acted = true;
      cx.request_redraw(main);
      return;
    }
    let wanted = step.wanted();
    match check(cx.ui_boxes(main), &wanted) {
      Ok(()) => {
        println!("PASS  {}", step.says());
        self.at += 1;
        self.acted = false;
        if self.at == self.steps.len() {
          set_system_appearance(SystemAppearance::default());
          PASSED.store(true, Ordering::Relaxed);
          if self.keep_at_end {
            println!("PASS  light, dark, custom and system themes all work");
            // Nothing is written before the window closes, so closing
            // must write the change.
            chosen(settings).set(Choice::Dark);
            KEPT.keep(settings);
          }
          cx.close_window(main);
          return;
        }
      },
      Err(e) => {
        // An earlier frame; a later one shows the change. The reason is
        // kept for the time-out.
        self.last_error(e);
      },
    }
    cx.request_redraw(main);
  }

  fn woke(
    &mut self,
    cx: &mut Context<'_>,
  ) {
    let waiting = self
      .steps
      .get(self.at)
      .map_or_else(String::new, |s| s.says());
    println!("FAIL  timed out waiting for: {waiting}");
    LAST.with_borrow(|e| println!("      last: {e}"));
    set_system_appearance(SystemAppearance::default());
    cx.exit();
  }
}

thread_local! {
  static LAST: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

impl Test {
  fn last_error(
    &self,
    e: String,
  ) {
    LAST.with_borrow_mut(|l| *l = e);
  }
}

/// Runs `test`, and says whether it passed.
fn run_test(test: Test) -> bool {
  PASSED.store(false, Ordering::Relaxed);
  match dovetail::desktop::run(test) {
    Ok(()) => PASSED.load(Ordering::Relaxed),
    Err(e) => {
      eprintln!("themes: {e}");
      false
    },
  }
}

/// The second run: opens the example on the settings the first one kept.
fn reopen(folder: &Path) -> ExitCode {
  let test = Test {
    main: None,
    folder: folder.to_owned(),
    steps: vec![Step::Kept],
    at: 0,
    acted: false,
    keep_at_end: false,
  };
  if run_test(test) {
    ExitCode::SUCCESS
  } else {
    ExitCode::FAILURE
  }
}

pub fn run() -> ExitCode {
  let mut args = std::env::args().skip_while(|a| a != "--reopen");
  if let Some(folder) = args.nth(1) {
    return reopen(Path::new(&folder));
  }
  let folder = std::env::temp_dir()
    .join(format!("dovetail-themes-self-test-{}", std::process::id()));
  let _ = std::fs::remove_dir_all(&folder);
  let result = first_run(&folder);
  let _ = std::fs::remove_dir_all(&folder);
  result
}

/// The first run: every theme, then the theme to keep, then a second run
/// of the example to find it.
fn first_run(folder: &Path) -> ExitCode {
  let test = Test {
    main: None,
    folder: folder.to_owned(),
    steps: vec![
      Step::Show(Choice::Light),
      Step::Switched,
      Step::Show(Choice::Dark),
      Step::Show(Choice::Custom),
      Step::Show(Choice::System),
      Step::SystemDark,
      Step::SystemLight,
      Step::SystemHighContrast,
    ],
    at: 0,
    acted: false,
    keep_at_end: true,
  };
  if !run_test(test) {
    return ExitCode::FAILURE;
  }
  let file = folder.join("settings.txt");
  match std::fs::read_to_string(&file) {
    Ok(text) if text == KEPT_TEXT => {
      println!(
        "PASS  closing the window wrote the theme to {}",
        file.display()
      );
    },
    Ok(text) => {
      println!("FAIL  the settings file reads:\n{text}\nnot:\n{KEPT_TEXT}");
      return ExitCode::FAILURE;
    },
    Err(e) => {
      println!("FAIL  no settings file at {}: {e}", file.display());
      return ExitCode::FAILURE;
    },
  }
  // The window cannot open again in this run: the program ends with its
  // last window. So the example is run again, on the same folder.
  let status = std::env::current_exe().and_then(|exe| {
    std::process::Command::new(exe)
      .arg("--self-test")
      .arg("--reopen")
      .arg(folder)
      .status()
  });
  match status {
    Ok(s) if s.success() => {
      println!("PASS  the theme and switches are kept between runs");
      ExitCode::SUCCESS
    },
    Ok(s) => {
      println!("FAIL  the second run ended with {s}");
      ExitCode::FAILURE
    },
    Err(e) => {
      println!("FAIL  the second run could not start: {e}");
      ExitCode::FAILURE
    },
  }
}
