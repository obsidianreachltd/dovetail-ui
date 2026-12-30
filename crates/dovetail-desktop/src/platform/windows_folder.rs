//! The system's dialog for choosing a folder on Windows (M11, D0063):
//! `IFileOpenDialog` in its folder mode, through COM (D0013). The older
//! open and save functions in `comdlg32.dll` cannot choose a folder.
#![allow(unsafe_code)]

use std::ffi::{OsStr, OsString, c_void};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::ptr;

use dovetail_core::{FileDialog, NoDialog};

use super::windows_shell::{Guid, guid, method, release};

type HResult = i32;

const CLSCTX_INPROC_SERVER: u32 = 1;
/// `HRESULT_FROM_WIN32(ERROR_CANCELLED)`: the user closed the dialog.
const CANCELLED: HResult = 0x8007_04C7_u32 as i32;

const FOS_NOCHANGEDIR: u32 = 0x0000_0008;
const FOS_PICKFOLDERS: u32 = 0x0000_0020;
/// Only what has a path: not This PC, or a phone.
const FOS_FORCEFILESYSTEM: u32 = 0x0000_0040;
const FOS_PATHMUSTEXIST: u32 = 0x0000_0800;
const OPTIONS: u32 =
  FOS_NOCHANGEDIR | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST;

/// `SIGDN_FILESYSPATH`: an item's name as a path.
const SIGDN_FILESYSPATH: u32 = 0x8005_8000;

/// `CLSID_FileOpenDialog`.
const CLSID_FILE_OPEN_DIALOG: Guid = guid(
  0xDC1C_5A9C,
  0xE88A,
  0x4DDE,
  [
    0xA5, 0xA1, 0x60, 0xF8, 0x2A, 0x20, 0xAE, 0xF7,
  ],
);
/// `IFileOpenDialog`'s id.
const IID_FILE_OPEN_DIALOG: Guid = guid(
  0xD57C_7288,
  0xD4AD,
  0x4768,
  [
    0xBE, 0x02, 0x9D, 0x96, 0x95, 0x32, 0xD9, 0x60,
  ],
);
/// `IShellItem`'s id.
const IID_SHELL_ITEM: Guid = guid(
  0x4382_6D1E,
  0xE718,
  0x42EE,
  [
    0xBC, 0x55, 0xA1, 0xE2, 0x61, 0xC3, 0x7B, 0xFE,
  ],
);

// Places in the methods of `IFileOpenDialog`, which start with those of
// `IUnknown`, `IModalWindow` and `IFileDialog`.
const SHOW: usize = 3;
const SET_OPTIONS: usize = 9;
const SET_FOLDER: usize = 12;
const SET_TITLE: usize = 17;
const GET_RESULT: usize = 20;
/// `GetDisplayName`'s place in `IShellItem`'s methods.
const GET_DISPLAY_NAME: usize = 5;

#[link(name = "ole32")]
unsafe extern "system" {
  fn OleInitialize(reserved: *mut c_void) -> HResult;
  fn CoCreateInstance(
    class: *const Guid,
    outer: *mut c_void,
    context: u32,
    id: *const Guid,
    object: *mut *mut c_void,
  ) -> HResult;
  fn CoTaskMemFree(memory: *mut c_void);
}

#[link(name = "shell32")]
unsafe extern "system" {
  fn SHCreateItemFromParsingName(
    path: *const u16,
    context: *mut c_void,
    id: *const Guid,
    item: *mut *mut c_void,
  ) -> HResult;
}

fn wide(text: &OsStr) -> Vec<u16> {
  text.encode_wide().chain([0]).collect()
}

/// A COM object held here, released when dropped.
struct Object(*mut c_void);

impl Object {
  /// The object a call made, if it worked.
  fn made(
    result: HResult,
    object: *mut c_void,
  ) -> Result<Object, HResult> {
    if result < 0 || object.is_null() {
      return Err(result);
    }
    Ok(Object(object))
  }
}

impl Drop for Object {
  fn drop(&mut self) {
    // SAFETY: the object is live and held here, and is released once.
    unsafe { release(self.0) };
  }
}

/// The shell's item for a folder that exists.
fn item(folder: &Path) -> Result<Object, HResult> {
  // The shell wants a whole path, with backslashes.
  let whole = std::path::absolute(folder).unwrap_or_else(|_| folder.to_owned());
  let path = wide(whole.as_os_str());
  let mut item = ptr::null_mut();
  // SAFETY: `path` ends in a zero and lives through the call, the context
  // may be null, and `item` is a local place for the object.
  let result = unsafe {
    SHCreateItemFromParsingName(
      path.as_ptr(),
      ptr::null_mut(),
      &IID_SHELL_ITEM,
      &mut item,
    )
  };
  Object::made(result, item)
}

/// The path of a shell item.
fn path_of(item: &Object) -> Result<PathBuf, HResult> {
  let mut name: *mut u16 = ptr::null_mut();
  // SAFETY: GetDisplayName is an IShellItem's method at this place. It
  // gives a string ending in a zero, which is read up to that zero and
  // then freed once, as its caller must.
  unsafe {
    let get: unsafe extern "system" fn(
      *mut c_void,
      u32,
      *mut *mut u16,
    ) -> HResult = method(item.0, GET_DISPLAY_NAME);
    let result = get(item.0, SIGDN_FILESYSPATH, &mut name);
    if result < 0 || name.is_null() {
      return Err(result);
    }
    let mut len = 0;
    while *name.add(len) != 0 {
      len += 1;
    }
    let path = OsString::from_wide(std::slice::from_raw_parts(name, len));
    CoTaskMemFree(name.cast());
    Ok(path.into())
  }
}

/// The dialog, ready to show.
fn prepare(dialog: &FileDialog) -> Result<Object, HResult> {
  let title = wide(OsStr::new(&dialog.title));
  let mut made = ptr::null_mut();
  // SAFETY: COM is set up on this thread, which may be done more than
  // once; the ids are constants and `made` is a local place for the
  // object. The two methods are an IFileOpenDialog's at these places, and
  // the title ends in a zero and lives through its call.
  let shown = unsafe {
    OleInitialize(ptr::null_mut());
    let result = CoCreateInstance(
      &CLSID_FILE_OPEN_DIALOG,
      ptr::null_mut(),
      CLSCTX_INPROC_SERVER,
      &IID_FILE_OPEN_DIALOG,
      &mut made,
    );
    let shown = Object::made(result, made)?;
    let set_options: unsafe extern "system" fn(*mut c_void, u32) -> HResult =
      method(shown.0, SET_OPTIONS);
    // Without this it would choose files, so a failure stops here.
    let result = set_options(shown.0, OPTIONS);
    if result < 0 {
      return Err(result);
    }
    let set_title: unsafe extern "system" fn(
      *mut c_void,
      *const u16,
    ) -> HResult = method(shown.0, SET_TITLE);
    set_title(shown.0, title.as_ptr());
    shown
  };
  // A folder that has gone leaves the dialog to start where it likes.
  if let Some(folder) = &dialog.folder
    && let Ok(folder) = item(folder)
  {
    // SAFETY: SetFolder is an IFileOpenDialog's method at this place, and
    // takes a live shell item, which it holds for itself.
    unsafe {
      let set_folder: unsafe extern "system" fn(
        *mut c_void,
        *mut c_void,
      ) -> HResult = method(shown.0, SET_FOLDER);
      set_folder(shown.0, folder.0);
    }
  }
  Ok(shown)
}

/// Shows the dialog above the window `owner`, and gives the folder chosen,
/// or `None` when the user cancelled.
pub(super) fn choose(
  dialog: &FileDialog,
  owner: isize,
) -> Result<Option<PathBuf>, NoDialog> {
  let chosen = prepare(dialog).and_then(|shown| {
    let mut item = ptr::null_mut();
    // SAFETY: Show and GetResult are an IFileOpenDialog's methods at these
    // places. The owner is a window's handle, or null. `item` is a local
    // place for the item chosen, which is then held here.
    let item = unsafe {
      let show: unsafe extern "system" fn(*mut c_void, *mut c_void) -> HResult =
        method(shown.0, SHOW);
      match show(shown.0, owner as *mut c_void) {
        CANCELLED => return Ok(None),
        result if result < 0 => return Err(result),
        _ => {},
      }
      let get: unsafe extern "system" fn(
        *mut c_void,
        *mut *mut c_void,
      ) -> HResult = method(shown.0, GET_RESULT);
      let result = get(shown.0, &mut item);
      Object::made(result, item)?
    };
    path_of(&item).map(Some)
  });
  chosen.map_err(|e| {
    dovetail_core::warning!(
      "desktop",
      "the system's folder dialog failed: {e:#x}"
    );
    NoDialog::new()
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  const GET_OPTIONS: usize = 10;
  const GET_FOLDER: usize = 13;

  /// Everything but showing it, which would wait for a person.
  #[test]
  fn the_dialog_chooses_folders_and_starts_in_the_one_given() {
    let start = std::env::temp_dir()
      .join(format!("dovetail-folder-dialog-{}", std::process::id()));
    std::fs::create_dir_all(&start).expect("a folder to start in");
    let dialog = FileDialog::choose_folder("Export to").folder(&start);
    let shown = prepare(&dialog).expect("the system's dialog");
    // SAFETY: GetOptions and GetFolder are an IFileOpenDialog's methods at
    // these places, each given a local place for its answer.
    let (options, folder) = unsafe {
      let mut options = 0;
      let get: unsafe extern "system" fn(*mut c_void, *mut u32) -> HResult =
        method(shown.0, GET_OPTIONS);
      assert!(get(shown.0, &mut options) >= 0, "its options");
      let mut item = ptr::null_mut();
      let get: unsafe extern "system" fn(
        *mut c_void,
        *mut *mut c_void,
      ) -> HResult = method(shown.0, GET_FOLDER);
      let result = get(shown.0, &mut item);
      (options, Object::made(result, item).expect("its folder"))
    };
    assert_eq!(options & OPTIONS, OPTIONS);
    // The temporary folder may be given by its short name.
    let same = |p: &Path| std::fs::canonicalize(p).expect("a folder");
    assert_eq!(same(&path_of(&folder).expect("a path")), same(&start));
    let _ = std::fs::remove_dir_all(&start);
  }

  #[test]
  fn a_folder_that_has_gone_still_gives_a_dialog() {
    let gone = std::env::temp_dir().join("dovetail-no-such-folder");
    let dialog = FileDialog::choose_folder("Export to").folder(gone);
    assert!(prepare(&dialog).is_ok());
  }
}
