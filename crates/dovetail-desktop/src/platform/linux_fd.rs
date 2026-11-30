//! Sending a file descriptor over a Unix socket (M24, D0034): `sendmsg`
//! with `SCM_RIGHTS`, which the printing portal's `Print` needs for the
//! PDF. The standard library cannot do this yet.
//!
//! The structures are Linux's on 64-bit systems, which x86-64 and AArch64
//! share. Elsewhere sending a descriptor is refused, and the portal is not
//! used.
#![allow(unsafe_code)]

use std::io;
use std::os::fd::BorrowedFd;
use std::os::unix::net::UnixStream;

/// Sends `bytes` on `stream` with `fd` attached to them, then the rest of
/// `bytes` if the first send took only part.
#[cfg(all(target_os = "linux", target_pointer_width = "64"))]
pub(crate) fn send_with_fd(
  stream: &UnixStream,
  bytes: &[u8],
  fd: BorrowedFd<'_>,
) -> io::Result<()> {
  use std::io::Write;
  use std::os::fd::{AsRawFd, RawFd};

  let mut iov = IoVec {
    base: bytes.as_ptr() as *mut core::ffi::c_void,
    len: bytes.len(),
  };
  // One `cmsghdr` and one descriptor, padded to 8 bytes: `CMSG_SPACE(4)`.
  // `u64`s keep it aligned as `cmsghdr` needs.
  let mut control = [0u64; CONTROL_SPACE / 8];
  let header = CmsgHdr {
    len: CONTROL_LEN,
    level: SOL_SOCKET,
    kind: SCM_RIGHTS,
  };
  let raw: RawFd = fd.as_raw_fd();
  // SAFETY: `control` is 24 bytes, aligned to 8. The header takes the first
  // 16 bytes and the descriptor the next 4, which `CMSG_DATA` gives as the
  // bytes straight after the header on Linux.
  unsafe {
    let start = control.as_mut_ptr().cast::<u8>();
    std::ptr::write(start.cast::<CmsgHdr>(), header);
    std::ptr::write_unaligned(
      start.add(size_of::<CmsgHdr>()).cast::<RawFd>(),
      raw,
    );
  }
  let message = MsgHdr {
    name: std::ptr::null_mut(),
    name_len: 0,
    iov: &mut iov,
    iov_len: 1,
    control: control.as_mut_ptr().cast(),
    control_len: CONTROL_SPACE,
    flags: 0,
  };
  let sent = loop {
    // SAFETY: the socket is open for as long as `stream` is borrowed.
    // `message` points at `iov`, which points at `bytes`, and at `control`,
    // all of which live until the call returns. `sendmsg` only reads them.
    let n = unsafe { sendmsg(stream.as_raw_fd(), &message, MSG_NOSIGNAL) };
    if n >= 0 {
      break n as usize;
    }
    let error = io::Error::last_os_error();
    if error.kind() != io::ErrorKind::Interrupted {
      return Err(error);
    }
  };
  // The descriptor went with the first byte. The rest is plain bytes.
  let mut rest = stream;
  rest.write_all(&bytes[sent.min(bytes.len())..])
}

/// Elsewhere, sending a descriptor is refused.
#[cfg(not(all(target_os = "linux", target_pointer_width = "64")))]
pub(crate) fn send_with_fd(
  _stream: &UnixStream,
  _bytes: &[u8],
  _fd: BorrowedFd<'_>,
) -> io::Result<()> {
  Err(io::Error::new(
    io::ErrorKind::Unsupported,
    "sending a file descriptor is only built for 64-bit Linux",
  ))
}

#[cfg(all(target_os = "linux", target_pointer_width = "64"))]
use linux::*;

#[cfg(all(target_os = "linux", target_pointer_width = "64"))]
mod linux {
  use core::ffi::{c_int, c_void};

  /// `SOL_SOCKET` on Linux.
  pub(super) const SOL_SOCKET: c_int = 1;
  /// `SCM_RIGHTS` on Linux.
  pub(super) const SCM_RIGHTS: c_int = 1;
  /// `MSG_NOSIGNAL`: an error, not `SIGPIPE`, if the bus has gone.
  pub(super) const MSG_NOSIGNAL: c_int = 0x4000;
  /// `CMSG_LEN(4)`: the header and one descriptor.
  pub(super) const CONTROL_LEN: usize = size_of::<CmsgHdr>() + 4;
  /// `CMSG_SPACE(4)`: the same, padded to 8.
  pub(super) const CONTROL_SPACE: usize = size_of::<CmsgHdr>() + 8;

  /// `struct iovec`.
  #[repr(C)]
  pub(super) struct IoVec {
    pub(super) base: *mut c_void,
    pub(super) len: usize,
  }

  /// `struct msghdr`, as glibc has it. musl's `int` and padding for the
  /// two lengths are the same bytes on a little-endian system.
  #[repr(C)]
  pub(super) struct MsgHdr {
    pub(super) name: *mut c_void,
    pub(super) name_len: u32,
    pub(super) iov: *mut IoVec,
    pub(super) iov_len: usize,
    pub(super) control: *mut c_void,
    pub(super) control_len: usize,
    pub(super) flags: c_int,
  }

  /// `struct cmsghdr`.
  #[repr(C)]
  pub(super) struct CmsgHdr {
    pub(super) len: usize,
    pub(super) level: c_int,
    pub(super) kind: c_int,
  }

  // The sizes and places Linux's headers give, checked as the crate builds.
  const _: () = assert!(size_of::<IoVec>() == 16);
  const _: () = assert!(size_of::<MsgHdr>() == 56);
  const _: () = assert!(std::mem::offset_of!(MsgHdr, iov) == 16);
  const _: () = assert!(std::mem::offset_of!(MsgHdr, control) == 32);
  const _: () = assert!(std::mem::offset_of!(MsgHdr, flags) == 48);
  const _: () = assert!(size_of::<CmsgHdr>() == 16);
  const _: () = assert!(CONTROL_SPACE == 24 && CONTROL_LEN == 20);

  unsafe extern "C" {
    pub(super) fn sendmsg(
      socket: c_int,
      message: *const MsgHdr,
      flags: c_int,
    ) -> isize;
  }
}

#[cfg(all(test, target_os = "linux", target_pointer_width = "64"))]
mod tests {
  use super::*;

  #[test]
  fn the_structures_have_linux_sizes() {
    assert_eq!(size_of::<IoVec>(), 16);
    assert_eq!(size_of::<MsgHdr>(), 56);
    assert_eq!(size_of::<CmsgHdr>(), 16);
    assert_eq!((CONTROL_LEN, CONTROL_SPACE), (20, 24));
  }

  #[test]
  fn a_descriptor_arrives_with_the_bytes() {
    use std::io::Read;
    use std::os::fd::AsFd;
    let (a, mut b) = UnixStream::pair().unwrap();
    let file = std::fs::File::open("/proc/self/exe").unwrap();
    send_with_fd(&a, b"hello", file.as_fd()).unwrap();
    let mut got = [0u8; 5];
    // A plain read takes the bytes; the descriptor is closed unread.
    b.read_exact(&mut got).unwrap();
    assert_eq!(&got, b"hello");
  }
}
