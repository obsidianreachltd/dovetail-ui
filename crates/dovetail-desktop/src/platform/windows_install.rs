//! Installing for one user on Windows (M27, D0035): registry
//! keys under `HKEY_CURRENT_USER`, deleted again with all below them, and
//! telling the shell that file types changed. The shortcut is made by
//! `windows_shell`.
#![allow(unsafe_code)]

use std::ptr;

/// `HKEY_CURRENT_USER`.
const HKEY_CURRENT_USER: isize = 0x8000_0001_u32 as i32 as isize;
const KEY_WRITE: u32 = 0x2_0006;
const REG_DWORD: u32 = 4;
/// `SHCNE_ASSOCCHANGED` and `SHCNF_IDLIST`.
const SHCNE_ASSOCCHANGED: i32 = 0x0800_0000;
const SHCNF_IDLIST: u32 = 0;

#[link(name = "advapi32")]
unsafe extern "system" {
  fn RegCreateKeyExW(
    key: isize,
    sub_key: *const u16,
    reserved: u32,
    class: *const u16,
    options: u32,
    access: u32,
    security: *mut std::ffi::c_void,
    result: *mut isize,
    disposition: *mut u32,
  ) -> i32;
  fn RegSetValueExW(
    key: isize,
    name: *const u16,
    reserved: u32,
    kind: u32,
    data: *const u8,
    size: u32,
  ) -> i32;
  fn RegCloseKey(key: isize) -> i32;
  fn RegDeleteTreeW(
    key: isize,
    sub_key: *const u16,
  ) -> i32;
  fn RegDeleteKeyValueW(
    key: isize,
    sub_key: *const u16,
    name: *const u16,
  ) -> i32;
  fn RegGetValueW(
    key: isize,
    sub_key: *const u16,
    name: *const u16,
    flags: u32,
    kind: *mut u32,
    data: *mut std::ffi::c_void,
    size: *mut u32,
  ) -> i32;
}

/// `RRF_RT_REG_SZ`: read string values only.
const RRF_RT_REG_SZ: u32 = 0x0000_0002;

/// The string value `name` under `HKEY_CURRENT_USER\path`, or its default
/// value with `None`.
pub(crate) fn user_string(
  path: &str,
  name: Option<&str>,
) -> Option<String> {
  let path = wide(path);
  let name = name.map(wide);
  let name_ptr = name.as_ref().map_or(ptr::null(), |n| n.as_ptr());
  let mut size = 0u32;
  // SAFETY: wide strings ending in zeros; the first call only asks the
  // size, and the second writes at most `size` bytes into a buffer that
  // big, as the system said.
  unsafe {
    if RegGetValueW(
      HKEY_CURRENT_USER,
      path.as_ptr(),
      name_ptr,
      RRF_RT_REG_SZ,
      ptr::null_mut(),
      ptr::null_mut(),
      &mut size,
    ) != 0
    {
      return None;
    }
    let mut buffer = vec![0u16; (size as usize).div_ceil(2) + 1];
    let mut size = (buffer.len() * 2) as u32;
    if RegGetValueW(
      HKEY_CURRENT_USER,
      path.as_ptr(),
      name_ptr,
      RRF_RT_REG_SZ,
      ptr::null_mut(),
      buffer.as_mut_ptr().cast(),
      &mut size,
    ) != 0
    {
      return None;
    }
    let end = buffer
      .iter()
      .position(|&c| c == 0)
      .unwrap_or(buffer.len());
    Some(String::from_utf16_lossy(&buffer[..end]))
  }
}

/// Deletes the value `name` under `HKEY_CURRENT_USER\path`, or its default
/// value with `None`. True when it is gone, or was never there.
pub(crate) fn delete_user_value(
  path: &str,
  name: Option<&str>,
) -> bool {
  let path = wide(path);
  let name = name.map(wide);
  // SAFETY: wide strings ending in zeros, or null for the default value.
  let result = unsafe {
    RegDeleteKeyValueW(
      HKEY_CURRENT_USER,
      path.as_ptr(),
      name.as_ref().map_or(ptr::null(), |n| n.as_ptr()),
    )
  };
  result == 0 || result == 2
}

#[link(name = "shell32")]
unsafe extern "system" {
  fn SHChangeNotify(
    event: i32,
    flags: u32,
    item1: *const std::ffi::c_void,
    item2: *const std::ffi::c_void,
  );
}

fn wide(text: &str) -> Vec<u16> {
  text.encode_utf16().chain([0]).collect()
}

/// Sets a number value under `HKEY_CURRENT_USER`, making the key if it is
/// not there.
pub(crate) fn set_user_number(
  path: &str,
  name: &str,
  value: u32,
) -> bool {
  let (path, name) = (wide(path), wide(name));
  let mut key = 0isize;
  // SAFETY: wide strings ending in zeros, a four-byte value, and a key
  // that is closed.
  unsafe {
    if RegCreateKeyExW(
      HKEY_CURRENT_USER,
      path.as_ptr(),
      0,
      ptr::null(),
      0,
      KEY_WRITE,
      ptr::null_mut(),
      &mut key,
      ptr::null_mut(),
    ) != 0
    {
      return false;
    }
    let bytes = value.to_le_bytes();
    let done =
      RegSetValueExW(key, name.as_ptr(), 0, REG_DWORD, bytes.as_ptr(), 4) == 0;
    RegCloseKey(key);
    done
  }
}

/// Deletes a key under `HKEY_CURRENT_USER` and everything below it. True
/// when it is gone, or was never there.
pub(crate) fn delete_user_key(path: &str) -> bool {
  let path = wide(path);
  // SAFETY: a wide string ending in zero.
  let result = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, path.as_ptr()) };
  // ERROR_FILE_NOT_FOUND: nothing to delete.
  result == 0 || result == 2
}

/// Tells the shell that file types changed, so Explorer shows the new
/// icons and Open with lists.
pub(crate) fn file_types_changed() {
  // SAFETY: no items are given with this event.
  unsafe {
    SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, ptr::null(), ptr::null())
  };
}

#[link(name = "kernel32")]
unsafe extern "system" {
  fn BeginUpdateResourceW(
    file: *const u16,
    delete_existing: i32,
  ) -> *mut std::ffi::c_void;
  fn UpdateResourceW(
    update: *mut std::ffi::c_void,
    kind: *const u16,
    name: *const u16,
    language: u16,
    data: *const std::ffi::c_void,
    size: u32,
  ) -> i32;
  fn EndUpdateResourceW(
    update: *mut std::ffi::c_void,
    discard: i32,
  ) -> i32;
}

/// Writes resources into a finished program: each its type, its name as
/// numbers, its language and its data.
pub(crate) fn update_resources(
  exe: &std::path::Path,
  resources: &[(u16, u16, u16, Vec<u8>)],
) -> Result<(), String> {
  let path: Vec<u16> = exe
    .as_os_str()
    .to_string_lossy()
    .encode_utf16()
    .chain([0])
    .collect();
  // SAFETY: a wide path ending in zero. The update handle is ended once,
  // discarding it when a resource fails. Types and names are numbers made
  // into pointers, as MAKEINTRESOURCE does, and each data buffer lives
  // through its call.
  unsafe {
    let update = BeginUpdateResourceW(path.as_ptr(), 0);
    if update.is_null() {
      return Err(format!("{} cannot be opened for resources", exe.display()));
    }
    for (kind, name, language, data) in resources {
      if UpdateResourceW(
        update,
        usize::from(*kind) as *const u16,
        usize::from(*name) as *const u16,
        *language,
        data.as_ptr().cast(),
        data.len() as u32,
      ) == 0
      {
        EndUpdateResourceW(update, 1);
        return Err(format!("resource {kind}/{name} could not be written"));
      }
    }
    if EndUpdateResourceW(update, 0) == 0 {
      return Err("the resources could not be saved".into());
    }
  }
  Ok(())
}
