//! The priority of a task's thread (M11, D0057).
//!
//! Each system is asked for the class in which work gives way to all other:
//! macOS's background quality of service, Windows' background mode, which
//! also lowers the thread's disk and memory priority, and Linux's idle
//! scheduling policy. Each call changes only the thread that makes it.
#![allow(unsafe_code)]

use dovetail_core::TaskPriority;

/// Gives the calling thread `priority`. False when the system refuses, or
/// has no way to do it.
pub(crate) fn set_thread_priority(priority: TaskPriority) -> bool {
  let set = system::set(priority == TaskPriority::Background);
  if !set {
    dovetail_core::detail!(
      "tasks",
      "the system did not give a task's thread the priority {priority:?}"
    );
  }
  set
}

#[cfg(target_os = "macos")]
mod system {
  use core::ffi::{c_int, c_uint};

  /// `QOS_CLASS_DEFAULT` and `QOS_CLASS_BACKGROUND`.
  const DEFAULT: c_uint = 0x15;
  const BACKGROUND: c_uint = 0x09;

  unsafe extern "C" {
    fn pthread_set_qos_class_self_np(
      class: c_uint,
      relative: c_int,
    ) -> c_int;
  }

  pub(super) fn set(background: bool) -> bool {
    let class = if background { BACKGROUND } else { DEFAULT };
    // SAFETY: the call takes a class and a relative priority of 0 by
    // value, and changes only the calling thread.
    unsafe { pthread_set_qos_class_self_np(class, 0) == 0 }
  }

  /// Whether the calling thread is in the background class now.
  #[cfg(test)]
  pub(super) fn in_background() -> bool {
    unsafe extern "C" {
      fn qos_class_self() -> c_uint;
    }
    // SAFETY: it takes nothing and returns the calling thread's class.
    unsafe { qos_class_self() == BACKGROUND }
  }
}

#[cfg(windows)]
mod system {
  type Handle = *mut core::ffi::c_void;

  /// `THREAD_MODE_BACKGROUND_BEGIN` and `THREAD_MODE_BACKGROUND_END`.
  const BEGIN: i32 = 0x0001_0000;
  const END: i32 = 0x0002_0000;

  #[link(name = "kernel32")]
  unsafe extern "system" {
    fn GetCurrentThread() -> Handle;
    fn SetThreadPriority(
      thread: Handle,
      priority: i32,
    ) -> i32;
  }

  pub(super) fn set(background: bool) -> bool {
    let mode = if background { BEGIN } else { END };
    // SAFETY: `GetCurrentThread` returns a pseudo handle that is always
    // valid, and these modes may be set only on the calling thread, which
    // it stands for.
    unsafe { SetThreadPriority(GetCurrentThread(), mode) != 0 }
  }
}

#[cfg(target_os = "linux")]
mod system {
  use core::ffi::c_int;

  /// `SCHED_OTHER` and `SCHED_IDLE`.
  const OTHER: c_int = 0;
  const IDLE: c_int = 5;

  /// `struct sched_param`, with room for the fields some C libraries add
  /// after its priority.
  #[repr(C)]
  struct Param {
    priority: c_int,
    rest: [u64; 7],
  }

  // `pthread_t` is an integer or a pointer, of a pointer's size.
  unsafe extern "C" {
    fn pthread_self() -> usize;
    fn pthread_setschedparam(
      thread: usize,
      policy: c_int,
      param: *const Param,
    ) -> c_int;
  }

  /// Leaving the idle policy needs the right to raise a priority, which
  /// ordinary programs do not have, so this usually refuses `false`.
  pub(super) fn set(background: bool) -> bool {
    let policy = if background { IDLE } else { OTHER };
    let param = Param { priority: 0, rest: [0; 7] };
    // SAFETY: `pthread_self` is the calling thread, which is alive, and
    // `param` is a live value at least as large as the system's, with the
    // priority of 0 that both policies need.
    unsafe { pthread_setschedparam(pthread_self(), policy, &param) == 0 }
  }

  /// Whether the calling thread has the idle policy now.
  #[cfg(test)]
  pub(super) fn in_background() -> bool {
    unsafe extern "C" {
      fn pthread_getschedparam(
        thread: usize,
        policy: *mut c_int,
        param: *mut Param,
      ) -> c_int;
    }
    let mut policy = 0;
    let mut param = Param { priority: 0, rest: [0; 7] };
    // SAFETY: as above, and both places are live and may be written.
    unsafe {
      pthread_getschedparam(pthread_self(), &mut policy, &mut param) == 0
        && policy == IDLE
    }
  }
}

#[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
mod system {
  pub(super) fn set(_: bool) -> bool {
    false
  }
}

#[cfg(all(test, any(target_os = "macos", windows, target_os = "linux")))]
mod tests {
  use super::*;

  /// On a thread of its own, as a thread may not be able to go back.
  #[test]
  fn a_thread_goes_to_the_background() {
    std::thread::spawn(|| {
      assert!(set_thread_priority(TaskPriority::Background));
      #[cfg(not(windows))]
      assert!(system::in_background());
      let raised = set_thread_priority(TaskPriority::Normal);
      // Linux may refuse.
      #[cfg(not(target_os = "linux"))]
      assert!(raised);
      #[cfg(not(windows))]
      assert_eq!(system::in_background(), !raised);
      #[cfg(windows)]
      let _ = raised;
    })
    .join()
    .expect("the thread ended");
  }
}
