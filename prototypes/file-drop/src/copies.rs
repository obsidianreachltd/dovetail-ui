//! One running copy: the first copy listens, and a later one sends it its
//! folder and command line, then ends.
//!
//! Windows uses a named pipe, made through `dovetail-desktop`'s platform
//! code. Linux and macOS use a Unix socket in the user's runtime folder,
//! which needs no `unsafe`.

use std::ffi::OsString;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The first line of a message from a later copy.
pub const HEADER: &str = "dovetail-open 1";

/// A later copy's message: the header, its folder, then each argument,
/// each ending in a zero byte. Paths that are not UTF-8 are changed into
/// it, which a real version must not do.
pub fn encode(
  folder: &Path,
  args: &[OsString],
) -> Vec<u8> {
  let mut message = Vec::new();
  for part in [
    HEADER.into(),
    folder.as_os_str().to_owned(),
  ]
  .iter()
  .chain(args)
  {
    message.extend_from_slice(part.to_string_lossy().as_bytes());
    message.push(0);
  }
  message
}

/// The folder and arguments in a message, if it is one.
pub fn decode(message: &[u8]) -> Option<(PathBuf, Vec<String>)> {
  let text = std::str::from_utf8(message).ok()?;
  let mut parts = text.strip_suffix('\0')?.split('\0');
  if parts.next()? != HEADER {
    return None;
  }
  let folder = PathBuf::from(parts.next()?);
  Some((folder, parts.map(str::to_owned).collect()))
}

/// The files among `args`, made whole against `folder`. Words starting
/// with `-` are options, not files.
pub fn files(
  folder: &Path,
  args: &[String],
) -> Vec<PathBuf> {
  args
    .iter()
    .filter(|a| !a.starts_with('-'))
    .map(|a| folder.join(a))
    .collect()
}

/// How this copy started.
pub enum Start {
  /// It is the first: it listens for later ones.
  First(Listener),
  /// A first copy was running and has been sent the message.
  Sent,
}

/// The first copy's end, which later copies write to.
pub struct Listener {
  #[cfg(windows)]
  pipe: dovetail_desktop::prototype_files::Pipe,
  #[cfg(unix)]
  socket: std::os::unix::net::UnixListener,
  #[cfg(unix)]
  path: PathBuf,
}

impl Listener {
  /// Waits for the next later copy, and gives what it sent.
  pub fn next(&self) -> Option<Vec<u8>> {
    #[cfg(windows)]
    {
      self.pipe.next()
    }
    #[cfg(unix)]
    {
      use std::io::Read;
      let (mut stream, _) = self.socket.accept().ok()?;
      let mut message = Vec::new();
      stream.read_to_end(&mut message).ok()?;
      Some(message)
    }
  }
}

#[cfg(unix)]
impl Drop for Listener {
  fn drop(&mut self) {
    let _ = std::fs::remove_file(&self.path);
  }
}

/// Where a Unix copy's socket is: the user's runtime folder, which only
/// the user can enter, or the temporary folder.
#[cfg(unix)]
pub fn socket_path(name: &str) -> PathBuf {
  std::env::var_os("XDG_RUNTIME_DIR")
    .filter(|d| !d.is_empty())
    .map_or_else(std::env::temp_dir, PathBuf::from)
    .join(format!("{name}.sock"))
}

/// Becomes the first copy for `name`, or sends `message` to the first.
pub fn start(
  name: &str,
  message: &[u8],
) -> io::Result<Start> {
  #[cfg(windows)]
  {
    if let Some(pipe) = dovetail_desktop::prototype_files::Pipe::create(name) {
      return Ok(Start::First(Listener { pipe }));
    }
    // The first copy has the pipe. It may be busy with another copy for a
    // moment, so try for a while.
    let path = format!(r"\\.\pipe\{name}");
    let give_up = Instant::now() + Duration::from_secs(5);
    loop {
      match std::fs::OpenOptions::new()
        .write(true)
        .open(&path)
      {
        Ok(mut pipe) => {
          pipe.write_all(message)?;
          return Ok(Start::Sent);
        },
        Err(e) if Instant::now() > give_up => return Err(e),
        Err(_) => std::thread::sleep(Duration::from_millis(50)),
      }
    }
  }
  #[cfg(unix)]
  {
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::{UnixListener, UnixStream};
    let path = socket_path(name);
    let give_up = Instant::now() + Duration::from_secs(5);
    loop {
      match UnixStream::connect(&path) {
        Ok(mut stream) => {
          stream.write_all(message)?;
          return Ok(Start::Sent);
        },
        // No first copy, or one that ended without taking its socket
        // away: take its place.
        Err(e)
          if matches!(
            e.kind(),
            io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
          ) =>
        {
          let _ = std::fs::remove_file(&path);
          match UnixListener::bind(&path) {
            Ok(socket) => {
              std::fs::set_permissions(
                &path,
                std::fs::Permissions::from_mode(0o600),
              )?;
              return Ok(Start::First(Listener { socket, path }));
            },
            // Another copy started at the same moment and bound first.
            Err(e) if e.kind() == io::ErrorKind::AddrInUse => {},
            Err(e) => return Err(e),
          }
        },
        Err(e) if Instant::now() > give_up => return Err(e),
        Err(_) => {},
      }
      if Instant::now() > give_up {
        return Err(io::Error::other("no first copy answered"));
      }
      std::thread::sleep(Duration::from_millis(50));
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_message_is_read_back_as_it_was_written() {
    let folder = Path::new("/home/someone/papers");
    let args: Vec<OsString> = vec![
      "--flag".into(),
      "notes.txt".into(),
      "日本 語.txt".into(),
    ];
    let (f, a) = decode(&encode(folder, &args)).expect("a message");
    assert_eq!(f, folder);
    assert_eq!(a, ["--flag", "notes.txt", "日本 語.txt"]);
    assert_eq!(
      files(&f, &a),
      [
        folder.join("notes.txt"),
        folder.join("日本 語.txt")
      ]
    );
  }

  #[test]
  fn other_messages_are_refused() {
    assert_eq!(decode(b"hello\0/\0"), None);
    assert_eq!(decode(b"dovetail-open 1\0/"), None);
    assert_eq!(decode(&[0xff, 0]), None);
  }

  #[test]
  fn a_whole_path_stays_whole() {
    let whole = std::env::temp_dir().join("a.txt");
    let args = [whole.to_string_lossy().into_owned()];
    assert_eq!(files(Path::new("elsewhere"), &args), [whole]);
  }
}
