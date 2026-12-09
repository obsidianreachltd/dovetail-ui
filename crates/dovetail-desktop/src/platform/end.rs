//! Ending the process at once after a panic (M29, D0045).
//!
//! `std::process::exit` still runs code on the way out: on Windows the
//! destructors of the main thread's thread-locals, and on Unix those and
//! the C library's exit handlers. After a panic the state they drop is not
//! to be trusted, and one that panics while dropping aborts the process
//! with another code. So the process is ended by the system, with nothing
//! more run. What was written to files is kept: the log is not buffered,
//! and the report is written whole.
#![allow(unsafe_code)]

/// Ends the process now with `code`, running nothing more.
#[cfg(windows)]
pub(crate) fn end_now(code: i32) -> ! {
  type Handle = *mut core::ffi::c_void;
  #[link(name = "kernel32")]
  unsafe extern "system" {
    fn GetCurrentProcess() -> Handle;
    fn TerminateProcess(
      process: Handle,
      code: u32,
    ) -> i32;
  }
  // SAFETY: `GetCurrentProcess` returns a pseudo handle that is always
  // valid, and ending our own process is what is wanted. The code is
  // passed as the system keeps it, so 101 stays 101.
  unsafe {
    TerminateProcess(GetCurrentProcess(), code as u32);
  }
  // Only reached if the system refused, which it does not for its own
  // process.
  std::process::abort()
}

/// Ends the process now with `code`, running nothing more.
#[cfg(unix)]
pub(crate) fn end_now(code: i32) -> ! {
  unsafe extern "C" {
    fn _exit(code: core::ffi::c_int) -> !;
  }
  // SAFETY: `_exit` takes any code and ends the process at once, without
  // the C library's exit handlers or thread-local destructors.
  unsafe { _exit(code) }
}
