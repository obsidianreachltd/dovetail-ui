//! M20 step 8: tests with real windows, run from `cargo test` on the main
//! thread (D0026).
//!
//! `cargo test -p dovetail-testing --features windows --test windows --
//! --ignored`

use std::cell::Cell;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use dovetail::Size;
use dovetail::controls::Tooltip;
use dovetail::desktop::WindowOptions;
use dovetail::log::Level;
use dovetail::prelude::*;
use dovetail::{Cancelled, Progress, Task, TaskEnd, spawn_task};
use dovetail_core::{
  CloseGuard, CursorIcon, Element, ElementKind, NamedKey, Role, Window,
  WindowLimits, WindowState, now, request_frame,
};
use dovetail_testing::windows::{TestWindows, run_window_tests};
use dovetail_testing::{label, role, text};

#[component]
fn Counter() -> View {
  let count = use_state(|| 0);
  ui! {
    Column {
      Text { value: count.map(|n| format!("Count: {n}")) }
      Button { text: "Increment", on_click: move |_| count.update(|n| *n += 1) }
    }
  }
}

#[component]
fn Form() -> View {
  let name = use_state(String::new);
  let saved = use_state(|| 0);
  ui! {
    Column {
      TextField { value: name.get(), on_change: move |v| name.set(v), label: "Name" }
      Text { value: name.map(|n| format!("Hello, {n}")) }
      Button { text: "Save", on_click: move |_| saved.update(|n| *n += 1) }
      Text { value: saved.map(|n| format!("Saved {n} times")) }
    }
  }
}

#[component]
fn Tipped() -> View {
  ui! {
    Column {
      Tooltip {
        text: "Saves the settings",
        Button { text: "Save" }
      }
    }
  }
}

/// Moves for 300 ms after it starts, asking for a frame on each build
/// until then (M18).
#[component]
fn Mover() -> View {
  let start = use_state(now).get();
  let elapsed = now() - start;
  let done = elapsed >= Duration::from_millis(300);
  if !done {
    request_frame();
  }
  ui! {
    Text { value: if done { "Done".to_string() } else { format!("{} ms", elapsed.as_millis()) } }
  }
}

fn a_real_window_draws_frames_only_while_asked(t: &mut TestWindows) {
  let w = t.open("Frames", (300.0, 200.0), ui! { Mover {} });
  let before = t.stats(w).presented;
  t.wait_until("the end of the movement", move |t| t.has(w, text("Done")));
  let moving = t.stats(w).presented - before;
  // About 18 frames at 60 a second; fewer on a slow machine, but more
  // than the one or two a change would draw.
  assert!(moving >= 5, "{moving} frames while moving");
  // Nothing moves now, so nothing is drawn.
  let after = t.stats(w).presented;
  t.pause(Duration::from_millis(300));
  assert_eq!(t.stats(w).presented, after, "no frames while still");
  t.close(w);
}

fn a_click_in_a_real_window_changes_the_text(t: &mut TestWindows) {
  let w = t.open("Counter", (300.0, 200.0), ui! { Counter {} });
  t.find(w, text("Count: 0"));
  t.click(w, role(Role::Button).label("Increment"));
  t.click(w, label("Increment"));
  t.find(w, text("Count: 2"));
  assert!(t.stats(w).presented >= 3, "a frame for each change");
  t.close(w);
}

#[component]
fn Logger() -> View {
  dovetail::info!("app", "the logger was built");
  ui! { Text { value: "Logged" } }
}

/// M29: a window test reads what its windows' components logged.
fn what_a_real_window_logs_is_seen(t: &mut TestWindows) {
  let w = t.open("Logger", (300.0, 200.0), ui! { Logger {} });
  t.find(w, text("Logged"));
  let logged: Vec<String> = t
    .logged(dovetail::log::Level::Info)
    .into_iter()
    .map(|r| format!("{} {}", r.part, r.message))
    .collect();
  assert!(
    logged.contains(&"app the logger was built".to_owned()),
    "{logged:?}"
  );
  t.close(w);
}

fn typing_and_pasting_go_to_the_window(t: &mut TestWindows) {
  let w = t.open("Form", (400.0, 240.0), ui! { Form {} });
  let name = role(Role::TextInput).label("Name");
  t.click(w, name.clone());
  t.type_text(w, "Ann");
  t.paste(w, " Lee");
  assert_eq!(t.find(w, name.clone()).value(), Some("Ann Lee"));
  t.shortcut(w, 'a');
  t.shortcut(w, 'c');
  assert_eq!(t.clipboard().as_deref(), Some("Ann Lee"));
  t.key(w, NamedKey::Tab);
  t.key(w, NamedKey::Enter);
  t.find(w, text("Saved 1 times"));
  t.close(w);
}

/// A link and a button: one asks for a hand (M32).
fn pointers() -> View {
  Element::new(ElementKind::Column)
    .children([
      Element::new(ElementKind::Box)
        .role(Role::Link)
        .label("Help")
        .cursor(CursorIcon::Pointer)
        .children([View::text("Help")])
        .into(),
      Element::new(ElementKind::Box)
        .role(Role::Button)
        .label("OK")
        .children([View::text("OK")])
        .into(),
    ])
    .into()
}

fn a_real_window_chooses_the_cursor_under_the_pointer(t: &mut TestWindows) {
  let w = t.open("Cursors", (300.0, 200.0), pointers());
  assert_eq!(t.cursor_over(w, label("Help")), CursorIcon::Pointer);
  assert_eq!(t.cursor_over(w, label("OK")), CursorIcon::Default);
  t.leave(w);
  assert_eq!(t.cursor_icon(w), None);
  t.close(w);
}

fn two_windows_work_at_once(t: &mut TestWindows) {
  let a = t.open("First", (300.0, 200.0), ui! { Counter {} });
  let b = t.open("Second", (300.0, 200.0), ui! { Counter {} });
  t.click(b, label("Increment"));
  t.find(a, text("Count: 0"));
  t.find(b, text("Count: 1"));
  t.close(b);
  assert_eq!(t.windows().len(), 1, "closing one left the other");
  t.close(a);
}

thread_local! {
  static SHOWN: std::cell::Cell<Option<Signal<bool>>> =
    const { std::cell::Cell::new(None) };
}

/// A window that asks before it closes, as a document's does, and says
/// yes with its button.
#[component]
fn Guarded() -> View {
  let shown = use_state(|| true);
  SHOWN.set(Some(shown));
  let guard = use_state(CloseGuard::new).get();
  let asked = use_state(|| false);
  let content: View = Element::new(ElementKind::Column)
    .close_guard(guard, Callback::new(move |()| asked.set(true)))
    .children([
      ui! { Text { value: if asked.get() { "Asked" } else { "Open" } } },
      ui! { Button { text: "Close it", on_click: move |_| guard.close_now() } },
    ])
    .into();
  if !shown.get() {
    return View::Empty;
  }
  ui! {
    Window {
      title: "Guarded",
      size: (300.0, 200.0),
      on_close: move |()| shown.set(false),
      { content }
    }
  }
}

fn a_guarded_window_component_closes_through_on_close(t: &mut TestWindows) {
  t.set_root(ui! { Guarded {} });
  let w = t.window_titled("Guarded");
  t.request_close(w);
  t.find(w, text("Asked"));
  assert!(t.is_open(w), "the guard was asked, and the window stays");
  t.click(w, role(Role::Button).label("Close it"));
  t.wait_until("the window closes", |t| !t.is_open(w));
  let shown = SHOWN.get().expect("built");
  assert!(!shown.get(), "on_close was called, so the state follows");
  t.set_root(View::Empty);
}

thread_local! {
  /// How many times `Pair`'s windows were asked, and how many it showed
  /// were closed by their `on_close`.
  static ASKED: Cell<[u32; 2]> = const { Cell::new([0; 2]) };
  static CLOSED: Cell<u32> = const { Cell::new(0) };
}

/// Two windows with work to keep. The first agrees to close at once, and
/// the second asks its user.
#[component]
fn Pair() -> View {
  let guards = [
    use_state(CloseGuard::new).get(),
    use_state(CloseGuard::new).get(),
  ];
  let asking = use_state(|| false);
  let count = |i: usize| {
    let mut asked = ASKED.get();
    asked[i] += 1;
    ASKED.set(asked);
  };
  let clean: View = Element::new(ElementKind::Column)
    .close_guard(
      guards[0],
      Callback::new(move |()| {
        count(0);
        guards[0].close_now();
      }),
    )
    .children([ui! { Text { value: "Saved" } }])
    .into();
  let stay = move |_| {
    asking.set(false);
    guards[1].keep_open();
  };
  let changed: View = Element::new(ElementKind::Column)
    .close_guard(
      guards[1],
      Callback::new(move |()| {
        count(1);
        asking.set(true);
      }),
    )
    .children([
      ui! { Text { value: if asking.get() { "Asked" } else { "Changed" } } },
      ui! { Button { text: "Cancel", on_click: stay } },
      ui! { Button { text: "Lose it", on_click: move |_| guards[1].close_now() } },
    ])
    .into();
  let closed = move |()| CLOSED.set(CLOSED.get() + 1);
  ui! {
    Column {
      Window { title: "Clean", size: (300.0, 200.0), on_close: closed, { clean } }
      Window { title: "Changed", size: (300.0, 200.0), on_close: closed, { changed } }
    }
  }
}

fn open_pair(
  t: &mut TestWindows
) -> [dovetail_testing::windows::TestWindow; 2] {
  ASKED.set([0; 2]);
  CLOSED.set(0);
  t.set_root(ui! { Pair {} });
  let pair = [
    t.window_titled("Clean"),
    t.window_titled("Changed"),
  ];
  t.find(pair[0], text("Saved"));
  t.find(pair[1], text("Changed"));
  pair
}

/// D0055: quitting asks as a close button does, and Cancel keeps every
/// window, also those that agreed.
fn cancelling_a_quit_keeps_every_window(t: &mut TestWindows) {
  let [clean, changed] = open_pair(t);
  t.request_quit();
  t.find(changed, text("Asked"));
  assert!(t.is_open(clean), "nothing closes while one is asked");
  t.click(changed, role(Role::Button).label("Cancel"));
  t.find(changed, text("Changed"));
  // The quit is given up: agreeing later closes that window alone.
  t.click(changed, role(Role::Button).label("Lose it"));
  t.wait_until("the window asks to close", |_| CLOSED.get() == 1);
  assert!(t.is_open(clean) && !t.would_end());
  t.set_root(View::Empty);
}

fn a_quit_ends_the_application_once_every_window_agrees(t: &mut TestWindows) {
  let [clean, changed] = open_pair(t);
  t.request_quit();
  t.find(changed, text("Asked"));
  let asked = ASKED.get()[0];
  t.click(changed, role(Role::Button).label("Lose it"));
  t.wait_until("the application ends", |t| t.would_end());
  assert!(!t.is_open(clean) && !t.is_open(changed));
  // The first window's user could have changed it during the question.
  assert!(ASKED.get()[0] > asked, "the clean window is asked again");
  assert_eq!(ASKED.get()[1], 1, "one question is asked once");
  assert_eq!(CLOSED.get(), 0, "windows go with the application");
}

/// Closing one window with its button is not an answer to a quit.
fn a_close_button_gives_up_a_quit(t: &mut TestWindows) {
  let [clean, changed] = open_pair(t);
  t.request_quit();
  t.find(changed, text("Asked"));
  t.request_close(changed);
  t.click(changed, role(Role::Button).label("Lose it"));
  t.wait_until("the window asks to close", |_| CLOSED.get() == 1);
  assert!(t.is_open(clean) && !t.would_end());
  t.set_root(View::Empty);
}

/// A box that takes files from other programs, and says how many came
/// (M21).
#[component]
fn FileBin() -> View {
  use dovetail::{DropHandler, DropKind, DroppedFiles, Element, ElementKind};
  let dropped = use_state(|| 0usize);
  let bin = Element::new(ElementKind::Box)
    .style(dovetail::Style {
      width: dovetail::Length::Fixed(200.0),
      height: dovetail::Length::Fixed(80.0),
      ..dovetail::Style::default()
    })
    .role(Role::Group)
    .label("Bin")
    .on_drop(DropHandler::new(move |e| {
      let Some(files) = e.data.get::<DroppedFiles>() else {
        return false;
      };
      if e.kind == DropKind::Drop {
        dropped.update(|n| *n += files.0.len());
      }
      true
    }));
  ui! {
    Column {
      Text { value: dropped.map(|n| format!("Dropped {n}")) }
      { View::from(bin) }
    }
  }
}

fn files_dropped_through_a_real_window_reach_the_target(t: &mut TestWindows) {
  let w = t.open("Files", (300.0, 200.0), ui! { FileBin {} });
  let files = [
    std::env::temp_dir().join("one.txt"),
    std::env::temp_dir().join("two.txt"),
  ];
  assert!(t.drag_files_over(w, label("Bin"), &files));
  t.files_left(w);
  assert!(t.drop_files(w, label("Bin"), &files));
  t.find(w, text("Dropped 2"));
  // Over the text, nothing takes them.
  assert!(!t.drop_files(w, text("Dropped 2"), &files));
  t.find(w, text("Dropped 2"));
  // In a second window, the drop goes to that window only.
  let other = t.open("More files", (300.0, 200.0), ui! { FileBin {} });
  assert!(t.drop_files(other, label("Bin"), &files[..1]));
  t.find(other, text("Dropped 1"));
  t.find(w, text("Dropped 2"));
  t.close(other);
  t.close(w);
}

fn a_tooltip_shows_after_a_real_wait(t: &mut TestWindows) {
  let w = t.open("Tooltip", (300.0, 200.0), ui! { Tipped {} });
  t.hover(w, label("Save"));
  t.wait_until("the tooltip", move |t| {
    t.has(w, role(Role::Tooltip).label("Saves the settings"))
  });
  t.close(w);
}

/// True when `a` is within a pixel of `b`, in each direction.
fn near(
  a: (f32, f32),
  b: (f32, f32),
) -> bool {
  (a.0 - b.0).abs() <= 1.0 && (a.1 - b.1).abs() <= 1.0
}

fn size_limits_hold_in_a_real_window(t: &mut TestWindows) {
  let options = WindowOptions::new("Limits")
    .with_size(Size::new(400.0, 300.0))
    .with_limits(WindowLimits {
      min_size: Some((320.0, 240.0).into()),
      max_size: Some((500.0, 400.0).into()),
      resizable: true,
    });
  let w = t.open_with(options, ui! { Counter {} });
  t.set_size(w, (100.0, 100.0));
  t.wait_until("the smallest size", move |t| {
    near(t.place(w).size.into(), (320.0, 240.0))
  });
  t.set_size(w, (900.0, 900.0));
  t.wait_until("the largest size", move |t| {
    near(t.place(w).size.into(), (500.0, 400.0))
  });
  t.close(w);
}

fn a_real_window_is_maximised_and_restored(t: &mut TestWindows) {
  let w = t.open("Maximise", (400.0, 300.0), ui! { Counter {} });
  assert_eq!(t.state(w), WindowState::Normal);
  t.set_state(w, WindowState::Maximised);
  t.wait_until("the window to grow", move |t| {
    let (width, height): (f32, f32) = (t.place(w).size).into();
    width > 400.0 && height > 300.0
  });
  t.set_state(w, WindowState::Normal);
  t.wait_until("the window's own size again", move |t| {
    near(t.place(w).size.into(), (400.0, 300.0))
  });
  // It still works.
  t.click(w, label("Increment"));
  t.find(w, text("Count: 1"));
  t.close(w);
}

fn a_real_window_opens_maximised(t: &mut TestWindows) {
  let options =
    WindowOptions::new("Opens maximised").with_state(WindowState::Maximised);
  let w = t.open_with(options, ui! { Counter {} });
  t.wait_until("the window to be maximised", move |t| {
    t.state(w) == WindowState::Maximised
  });
  t.close(w);
}

fn a_real_window_goes_full_screen_and_back(t: &mut TestWindows) {
  let w = t.open("Full screen", (400.0, 300.0), ui! { Counter {} });
  t.set_state(w, WindowState::FullScreen);
  t.wait_until("the window to fill the screen", move |t| {
    let (width, height): (f32, f32) = (t.place(w).size).into();
    width > 400.0 && height > 300.0
  });
  t.set_state(w, WindowState::Normal);
  t.wait_until("the window's own size again", move |t| {
    near(t.place(w).size.into(), (400.0, 300.0))
  });
  t.close(w);
}

/// On macOS a window closed while it left full screen came back, and stayed
/// over the next one, which was hidden and drew nothing (M19).
fn a_real_window_closed_while_leaving_full_screen_stays_closed(
  t: &mut TestWindows
) {
  let w = t.open("Leaving", (600.0, 500.0), ui! { Counter {} });
  t.set_state(w, WindowState::FullScreen);
  t.wait_until("the window to fill the screen", move |t| {
    let (width, height): (f32, f32) = (t.place(w).size).into();
    width > 600.0 && height > 500.0
  });
  t.set_state(w, WindowState::Normal);
  t.close(w);
  assert!(!t.is_open(w), "it is closed at once for the application");
  // Smaller, so the closed window would cover it.
  let next = t.open("Next", (300.0, 200.0), ui! { Counter {} });
  // Longer than the system takes to leave full screen.
  t.pause(Duration::from_secs(1));
  t.click(next, label("Increment"));
  t.find(next, text("Count: 1"));
  t.close(next);
}

thread_local! {
  /// How many of the late callbacks ran: the timer's, and the task's
  /// progress and end.
  static LATE: Cell<u32> = const { Cell::new(0) };
}

/// Set by the task's work once it sees it was cancelled.
static WORK_STOPPED: AtomicBool = AtomicBool::new(false);

/// Starts a timer and a task from a click, and changes its own state from
/// their callbacks with `update`, as the guide's spacing check does.
#[component]
fn Starter() -> View {
  let seen = use_state(|| 0u32);
  let started = use_state(|| false);
  let start = move |_| {
    Task::after(
      Duration::from_millis(200),
      Callback::new(move |()| {
        LATE.set(LATE.get() + 1);
        seen.update(|n| *n += 1);
      }),
    );
    spawn_task(
      |cx| -> Result<(), Cancelled> {
        loop {
          if cx.check().is_err() {
            WORK_STOPPED.store(true, Ordering::SeqCst);
            return Err(Cancelled);
          }
          cx.progress(0.5, "working");
          std::thread::sleep(Duration::from_millis(5));
        }
      },
      Some(Callback::new(move |_: Progress| {
        LATE.set(LATE.get() + 1);
        seen.update(|n| *n += 1);
      })),
      Callback::new(move |_: TaskEnd<(), Cancelled>| {
        LATE.set(LATE.get() + 1);
        seen.update(|n| *n += 1);
      }),
    );
    started.set(true);
  };
  ui! {
    Column {
      Button { text: "Start", on_click: start }
      Text { value: if started.get() { "Started" } else { "Waiting" } }
    }
  }
}

/// D0057: the desktop gives a background task's thread its priority.
fn a_background_task_gets_its_priority(t: &mut TestWindows) {
  use dovetail::{TaskPriority, spawn_task_with};
  let (tell, told) = std::sync::mpsc::channel();
  t.with(move |_| {
    spawn_task_with(
      TaskPriority::Background,
      move |cx| {
        let _ = tell.send(cx.priority());
        Ok::<_, Cancelled>(())
      },
      None,
      Callback::new(|_: TaskEnd<(), Cancelled>| {}),
    );
  });
  let given = told.recv_timeout(Duration::from_secs(10));
  assert_eq!(given, Ok(TaskPriority::Background));
}

/// M36: a window that closes while its timer waits and its task runs.
/// Neither calls back once the window has gone, the task's work is told to
/// stop, and nothing is logged or panics (D0046).
fn a_window_that_closes_while_a_timer_waits_is_not_called_back(
  t: &mut TestWindows
) {
  LATE.set(0);
  WORK_STOPPED.store(false, Ordering::SeqCst);
  let w = t.open("Starter", (300.0, 200.0), ui! { Starter {} });
  t.click(w, role(Role::Button).label("Start"));
  t.find(w, text("Started"));
  // Close before the timer fires. The task may have reported progress by
  // now, so count only what comes after.
  t.close(w);
  let before = LATE.get();
  t.pause(Duration::from_millis(500));
  assert_eq!(LATE.get(), before, "a callback ran after its window closed");
  t.wait_until("the task's work to stop", |_| {
    WORK_STOPPED.load(Ordering::SeqCst)
  });
  t.pause(Duration::from_millis(100));
  assert_eq!(LATE.get(), before, "a callback ran after its window closed");
  assert_eq!(dovetail::host::tasks_running(), 0, "the task still runs");
  // The log holds the whole program's warnings, such as a slow frame in
  // an earlier test, so look only for a late change to state.
  let late: Vec<_> = t
    .logged(Level::Warning)
    .into_iter()
    .filter(|r| r.part == "state")
    .collect();
  assert!(late.is_empty(), "{late:?}");
}

/// A main window that shows a panel kept in front of it, and a window
/// that is not.
#[component]
fn WithPanel() -> View {
  ui! {
    Column {
      Text { value: "Main" }
      Window {
        title: "Panel",
        size: (240.0, 160.0),
        keep_in_front: true,
        Counter {}
      }
      Window { title: "Free", size: (240.0, 160.0), Text { value: "Free" } }
    }
  }
}

/// D0059: a floating panel went behind the main window when that was
/// clicked. The order is read from the system on Windows only.
fn a_window_kept_in_front_stays_there_and_goes_with_its_window(
  t: &mut TestWindows
) {
  let main = t.open("Main", (500.0, 400.0), ui! { WithPanel {} });
  let panel = t.window_titled("Panel");
  let free = t.window_titled("Free");
  assert_eq!(t.blocked_by(main), None, "the main window takes input");
  t.click(panel, label("Increment"));
  t.find(panel, text("Count: 1"));
  if cfg!(windows) {
    t.raise(main);
    // The window that is not kept shows that the main one did come up.
    t.wait_until("the main window to come up", move |t| {
      t.is_in_front_of(main, free) == Some(true)
    });
    assert_eq!(
      t.is_in_front_of(panel, main),
      Some(true),
      "the panel stays in front"
    );
  }
  // Windows destroys an owned window with its owner; Dovetail lets go of
  // it as well.
  t.close(main);
  t.wait_until("every window to close", |t| t.windows().is_empty());
}

fn main() -> ExitCode {
  run_window_tests(&[
    (
      "a_window_kept_in_front_stays_there_and_goes_with_its_window",
      a_window_kept_in_front_stays_there_and_goes_with_its_window,
    ),
    (
      "a_background_task_gets_its_priority",
      a_background_task_gets_its_priority,
    ),
    (
      "a_guarded_window_component_closes_through_on_close",
      a_guarded_window_component_closes_through_on_close,
    ),
    (
      "cancelling_a_quit_keeps_every_window",
      cancelling_a_quit_keeps_every_window,
    ),
    (
      "a_quit_ends_the_application_once_every_window_agrees",
      a_quit_ends_the_application_once_every_window_agrees,
    ),
    (
      "a_close_button_gives_up_a_quit",
      a_close_button_gives_up_a_quit,
    ),
    (
      "size_limits_hold_in_a_real_window",
      size_limits_hold_in_a_real_window,
    ),
    (
      "a_real_window_is_maximised_and_restored",
      a_real_window_is_maximised_and_restored,
    ),
    (
      "a_real_window_opens_maximised",
      a_real_window_opens_maximised,
    ),
    (
      "a_real_window_goes_full_screen_and_back",
      a_real_window_goes_full_screen_and_back,
    ),
    (
      "a_real_window_closed_while_leaving_full_screen_stays_closed",
      a_real_window_closed_while_leaving_full_screen_stays_closed,
    ),
    (
      "a_click_in_a_real_window_changes_the_text",
      a_click_in_a_real_window_changes_the_text,
    ),
    (
      "typing_and_pasting_go_to_the_window",
      typing_and_pasting_go_to_the_window,
    ),
    ("two_windows_work_at_once", two_windows_work_at_once),
    (
      "what_a_real_window_logs_is_seen",
      what_a_real_window_logs_is_seen,
    ),
    (
      "a_real_window_chooses_the_cursor_under_the_pointer",
      a_real_window_chooses_the_cursor_under_the_pointer,
    ),
    (
      "files_dropped_through_a_real_window_reach_the_target",
      files_dropped_through_a_real_window_reach_the_target,
    ),
    (
      "a_tooltip_shows_after_a_real_wait",
      a_tooltip_shows_after_a_real_wait,
    ),
    (
      "a_real_window_draws_frames_only_while_asked",
      a_real_window_draws_frames_only_while_asked,
    ),
    (
      "a_window_that_closes_while_a_timer_waits_is_not_called_back",
      a_window_that_closes_while_a_timer_waits_is_not_called_back,
    ),
  ])
}
