//! The freedesktop list of recent files, `recently-used.xbel` in the
//! user's data folder (M21, D0032), which file managers' Recent and file
//! dialogs read. It holds every application's files, so an entry is added
//! or replaced without touching the others, and the file is replaced
//! whole, through a new file renamed over it, as GLib does.
//!
//! Only Linux uses it; it is built everywhere so its tests run everywhere.
#![cfg_attr(any(windows, target_os = "macos"), allow(dead_code))]

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// The list's file: `$XDG_DATA_HOME/recently-used.xbel`, or
/// `~/.local/share/recently-used.xbel`.
fn list_file() -> Option<PathBuf> {
  let var = |name: &str| {
    std::env::var_os(name)
      .filter(|v| !v.is_empty())
      .map(PathBuf::from)
  };
  let data = var("XDG_DATA_HOME")
    .or_else(|| var("HOME").map(|h| h.join(".local").join("share")))?;
  Some(data.join("recently-used.xbel"))
}

/// Adds `path` to the list, or makes it the newest if it is there.
pub(crate) fn add(path: &Path) -> Result<(), String> {
  let file = list_file().ok_or("the user's data folder is not known")?;
  let old = std::fs::read_to_string(&file).unwrap_or_default();
  let identity = dovetail_core::identity();
  let name = identity
    .as_ref()
    .map(|i| i.name.clone())
    .filter(|n| !n.is_empty())
    .unwrap_or_else(|| program_name().unwrap_or_else(|| "dovetail".into()));
  let exec = std::env::current_exe()
    .map(|e| format!("'{}' %u", e.display()))
    .unwrap_or_default();
  let text = with_entry(
    &old,
    &Entry {
      uri: file_uri(path).ok_or("the path is not whole")?,
      mime: mime_of(path),
      application: name,
      exec,
      when: timestamp(SystemTime::now()),
    },
  );
  if let Some(folder) = file.parent() {
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
  }
  let new = file.with_extension(format!("xbel.{}.new", std::process::id()));
  std::fs::write(&new, text).map_err(|e| e.to_string())?;
  std::fs::rename(&new, &file).map_err(|e| {
    let _ = std::fs::remove_file(&new);
    e.to_string()
  })
}

fn program_name() -> Option<String> {
  std::env::current_exe()
    .ok()?
    .file_stem()
    .map(|s| s.to_string_lossy().into_owned())
}

/// One file added to the list.
struct Entry {
  uri: String,
  mime: String,
  application: String,
  exec: String,
  when: String,
}

/// The list `old` with `entry` added at its end, taking out an older
/// entry for the same file. `old` that is not a list is replaced.
fn with_entry(
  old: &str,
  entry: &Entry,
) -> String {
  let mut kept = String::new();
  let body = old.find("<xbel").and_then(|start| {
    let open_end = old[start..].find('>')? + start + 1;
    let close = old.rfind("</xbel>")?;
    (close >= open_end).then(|| (&old[..open_end], &old[open_end..close]))
  });
  let head = match body {
    Some((head, inner)) => {
      // Every bookmark but the one for this file.
      let mut rest = inner;
      while let Some(start) = rest.find("<bookmark ") {
        kept.push_str(&rest[..start]);
        let after = &rest[start..];
        let end = after
          .find("</bookmark>")
          .map_or(after.len(), |e| e + "</bookmark>".len());
        let block = &after[..end];
        if !block.contains(&format!("href=\"{}\"", escape(&entry.uri))) {
          kept.push_str(block);
        }
        rest = &after[end..];
      }
      kept.push_str(rest);
      head.to_owned()
    },
    None => {
      kept.push('\n');
      concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
        "<xbel version=\"1.0\"\n",
        "      xmlns:bookmark=\"http://www.freedesktop.org/standards/desktop-bookmarks\"\n",
        "      xmlns:mime=\"http://www.freedesktop.org/standards/shared-mime-info\"\n",
        ">"
      )
      .to_owned()
    },
  };
  let kept = kept.trim_end();
  let when = escape(&entry.when);
  format!(
    "{head}{kept}\n  <bookmark href=\"{uri}\" added=\"{when}\" modified=\"{when}\" visited=\"{when}\">\n    <info>\n      <metadata owner=\"http://freedesktop.org\">\n        <mime:mime-type type=\"{mime}\"/>\n        <bookmark:applications>\n          <bookmark:application name=\"{app}\" exec=\"{exec}\" modified=\"{when}\" count=\"1\"/>\n        </bookmark:applications>\n      </metadata>\n    </info>\n  </bookmark>\n</xbel>\n",
    uri = escape(&entry.uri),
    mime = escape(&entry.mime),
    app = escape(&entry.application),
    exec = escape(&entry.exec),
  )
}

/// Text made safe inside an XML attribute.
fn escape(text: &str) -> String {
  let mut out = String::with_capacity(text.len());
  for c in text.chars() {
    match c {
      '&' => out.push_str("&amp;"),
      '<' => out.push_str("&lt;"),
      '>' => out.push_str("&gt;"),
      '"' => out.push_str("&quot;"),
      '\'' => out.push_str("&apos;"),
      c => out.push(c),
    }
  }
  out
}

/// A `file://` URI for a whole path, with its bytes encoded as URIs need.
fn file_uri(path: &Path) -> Option<String> {
  if !path.is_absolute() {
    return None;
  }
  let text = path.to_string_lossy().replace('\\', "/");
  let mut uri = String::from("file://");
  if !text.starts_with('/') {
    uri.push('/');
  }
  for b in text.bytes() {
    if b.is_ascii_alphanumeric() || b"-._~/".contains(&b) {
      uri.push(char::from(b));
    } else {
      uri.push_str(&format!("%{b:02X}"));
    }
  }
  Some(uri)
}

/// The file's type, from the application's file types (M27), or a few
/// common ones.
fn mime_of(path: &Path) -> String {
  let ext = path
    .extension()
    .map(|e| e.to_string_lossy().to_ascii_lowercase())
    .unwrap_or_default();
  match ext.as_str() {
    "txt" | "text" => "text/plain",
    "md" => "text/markdown",
    "png" => "image/png",
    "jpg" | "jpeg" => "image/jpeg",
    "svg" => "image/svg+xml",
    "pdf" => "application/pdf",
    _ => "application/octet-stream",
  }
  .to_owned()
}

/// A time as the list writes it, such as `2026-12-01T09:30:05Z`, in UTC.
fn timestamp(time: SystemTime) -> String {
  let secs = time
    .duration_since(UNIX_EPOCH)
    .map_or(0, |d| d.as_secs());
  let (days, rest) = (secs / 86_400, secs % 86_400);
  // Days since 1970-01-01 as a date (Howard Hinnant's civil_from_days).
  let z = days as i64 + 719_468;
  let era = z.div_euclid(146_097);
  let doe = z - era * 146_097;
  let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
  let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
  let mp = (5 * doy + 2) / 153;
  let day = doy - (153 * mp + 2) / 5 + 1;
  let month = if mp < 10 { mp + 3 } else { mp - 9 };
  let year = yoe + era * 400 + i64::from(month <= 2);
  format!(
    "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
    rest / 3600,
    rest / 60 % 60,
    rest % 60
  )
}

#[cfg(test)]
mod tests {
  use std::time::Duration;

  use super::*;

  fn entry(uri: &str) -> Entry {
    Entry {
      uri: uri.into(),
      mime: "text/plain".into(),
      application: "Files & Co".into(),
      exec: "'/opt/app' %u".into(),
      when: "2026-12-01T09:30:05Z".into(),
    }
  }

  #[test]
  fn a_new_list_has_the_entry() {
    let text = with_entry("", &entry("file:///home/a/x.txt"));
    assert!(text.starts_with("<?xml"));
    assert!(text.contains("<bookmark href=\"file:///home/a/x.txt\""));
    assert!(text.contains("name=\"Files &amp; Co\""));
    assert!(text.contains("exec=\"&apos;/opt/app&apos; %u\""));
    assert!(text.trim_end().ends_with("</xbel>"));
  }

  #[test]
  fn other_entries_are_kept_and_this_file_is_moved_last() {
    let first = with_entry("", &entry("file:///a"));
    let second = with_entry(&first, &entry("file:///b"));
    let again = with_entry(&second, &entry("file:///a"));
    assert_eq!(again.matches("<bookmark href=").count(), 2);
    let (a, b) = (
      again.find("file:///a").expect("a"),
      again.find("file:///b").expect("b"),
    );
    assert!(b < a, "the file added again is last, as the newest");
    // Another application's entry, written its way, stays as it was.
    let foreign = "<?xml version=\"1.0\"?>\n<xbel version=\"1.0\">\n<bookmark href=\"file:///other\" added=\"x\"><info/></bookmark>\n</xbel>\n";
    let mixed = with_entry(foreign, &entry("file:///a"));
    assert!(mixed.contains(
      "<bookmark href=\"file:///other\" added=\"x\"><info/></bookmark>"
    ));
    assert!(mixed.contains("file:///a"));
  }

  #[cfg(unix)]
  #[test]
  fn paths_become_file_uris() {
    assert_eq!(
      file_uri(Path::new("/home/ann/my file é.txt")).as_deref(),
      Some("file:///home/ann/my%20file%20%C3%A9.txt")
    );
    assert_eq!(file_uri(Path::new("relative.txt")), None);
  }

  #[test]
  fn times_are_written_in_utc() {
    assert_eq!(timestamp(UNIX_EPOCH), "1970-01-01T00:00:00Z");
    let t = UNIX_EPOCH + Duration::from_secs(1_796_117_405);
    assert_eq!(timestamp(t), "2026-12-01T09:30:05Z");
  }
}
