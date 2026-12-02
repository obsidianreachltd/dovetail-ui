//! A task's progress and a count on the application's taskbar buttons or
//! dock icon (M23, D0033).

use dovetail::{
  Progress, TaskbarProgress, View, set_badge, set_taskbar_progress, use_state,
};
use dovetail_macros::component;

/// Takes the progress away when its component goes.
struct ProgressShown;

impl Drop for ProgressShown {
  fn drop(&mut self) {
    set_taskbar_progress(TaskbarProgress::None);
  }
}

/// Takes the count away when its component goes.
struct BadgeShown;

impl Drop for BadgeShown {
  fn drop(&mut self) {
    set_badge(None);
  }
}

/// What the taskbar shows for a task's progress.
pub(crate) fn taskbar_progress(
  progress: Option<&Progress>,
  paused: bool,
  failed: bool,
) -> TaskbarProgress {
  match progress.map(|p| p.fraction) {
    None => TaskbarProgress::None,
    Some(None) if !paused && !failed => TaskbarProgress::Unknown,
    Some(fraction) => {
      let f = fraction.unwrap_or(0.0).clamp(0.0, 1.0);
      if failed {
        TaskbarProgress::Failed(f)
      } else if paused {
        TaskbarProgress::Paused(f)
      } else {
        TaskbarProgress::Normal(f)
      }
    },
  }
}

/// Shows a task's progress on the application's taskbar buttons
/// (Windows), dock icon (macOS) or dock entry (Linux, where the dock shows
/// it), while this component is shown (M23). Give it the latest
/// `Progress` a task reported, or `None` before the task starts; a
/// progress with no fraction shows that work goes on. `paused` and
/// `failed` show those states, on Windows.
///
/// One task at a time: the application has one taskbar state.
#[component]
pub fn TaskbarTask(
  #[prop(default)] progress: Option<Progress>,
  #[prop(default)] paused: bool,
  #[prop(default)] failed: bool,
) -> View {
  use_state(|| ProgressShown);
  set_taskbar_progress(taskbar_progress(progress.as_ref(), paused, failed));
  View::Empty
}

/// Shows `count` on the application's taskbar buttons or dock icon while
/// this component is shown, or nothing with `None` (M23). macOS and
/// Linux docks show the number; Windows shows a dot, and tells assistive
/// tools the number.
#[component]
pub fn Badge(#[prop(default)] count: Option<u32>) -> View {
  use_state(|| BadgeShown);
  set_badge(count);
  View::Empty
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn progress_becomes_the_taskbar_state() {
    let p = |fraction| Progress { fraction, message: String::new() };
    assert_eq!(taskbar_progress(None, false, false), TaskbarProgress::None);
    assert_eq!(
      taskbar_progress(Some(&p(None)), false, false),
      TaskbarProgress::Unknown
    );
    assert_eq!(
      taskbar_progress(Some(&p(Some(0.25))), false, false),
      TaskbarProgress::Normal(0.25)
    );
    assert_eq!(
      taskbar_progress(Some(&p(Some(0.5))), true, false),
      TaskbarProgress::Paused(0.5)
    );
    assert_eq!(
      taskbar_progress(Some(&p(Some(2.0))), false, true),
      TaskbarProgress::Failed(1.0)
    );
  }
}
