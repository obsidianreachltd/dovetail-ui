//! Files from the system on Windows (M21 prototype, D0013), through OLE in
//! `ole32.dll`, the shell in `shell32.dll`, and named pipes in
//! `kernel32.dll`:
//!
//! - a drop target of our own, registered in place of winit's, which says
//!   where the pointer is on every move and can refuse a drop there;
//! - dragging files out to other applications with `SHDoDragDrop`, from a
//!   data object the shell makes;
//! - the pointer's place in a window, read from the system;
//! - a named pipe that a second copy of the application writes to.
#![allow(unsafe_code)]

use std::cell::{Cell, RefCell};
use std::ffi::{OsString, c_void};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::ptr;

use crate::files::{DragOutEnd, SystemDrop};

type Handle = *mut c_void;
type HResult = i32;

const S_OK: HResult = 0;
const E_NOINTERFACE: HResult = 0x8000_4002_u32 as i32;
const DRAGDROP_S_DROP: HResult = 0x0004_0100;
const DRAGDROP_S_CANCEL: HResult = 0x0004_0101;
#[cfg(feature = "prototypes")]
const DRAGDROP_S_USEDEFAULTCURSORS: HResult = 0x0004_0102;
#[cfg(feature = "prototypes")]
const MK_LBUTTON: u32 = 1;
#[cfg(feature = "prototypes")]
const MK_RBUTTON: u32 = 2;
const DROPEFFECT_NONE: u32 = 0;
const DROPEFFECT_COPY: u32 = 1;
const CF_HDROP: u16 = 15;
const DVASPECT_CONTENT: u32 = 1;
const TYMED_HGLOBAL: u32 = 1;

const PIPE_ACCESS_INBOUND: u32 = 0x0000_0001;
const FILE_FLAG_FIRST_PIPE_INSTANCE: u32 = 0x0008_0000;
const PIPE_REJECT_REMOTE_CLIENTS: u32 = 0x0000_0008;
const INVALID_HANDLE: Handle = -1_isize as Handle;
const ERROR_PIPE_CONNECTED: u32 = 535;
/// A client connected, wrote and closed its end before the pipe waited:
/// what it wrote can still be read.
const ERROR_NO_DATA: u32 = 232;

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq)]
struct Guid {
  data1: u32,
  data2: u16,
  data3: u16,
  data4: [u8; 8],
}

/// `IUnknown`'s id, `00000000-0000-0000-C000-000000000046`.
const IID_IUNKNOWN: Guid = Guid {
  data1: 0,
  data2: 0,
  data3: 0,
  data4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46],
};
/// `IDropTarget`'s id, `00000122-0000-0000-C000-000000000046`.
const IID_IDROPTARGET: Guid = Guid {
  data1: 0x122,
  data2: 0,
  data3: 0,
  data4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46],
};
#[cfg(feature = "prototypes")]
/// `IDropSource`'s id, `00000121-0000-0000-C000-000000000046`.
const IID_IDROPSOURCE: Guid = Guid {
  data1: 0x121,
  data2: 0,
  data3: 0,
  data4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46],
};
/// `IDataObject`'s id, `0000010E-0000-0000-C000-000000000046`.
const IID_IDATAOBJECT: Guid = Guid {
  data1: 0x10E,
  data2: 0,
  data3: 0,
  data4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46],
};

/// `POINTL` and `POINT`: a point in pixels.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Point {
  x: i32,
  y: i32,
}

/// `FORMATETC`.
#[repr(C)]
struct FormatEtc {
  format: u16,
  device: *mut c_void,
  aspect: u32,
  index: i32,
  medium: u32,
}

/// `STGMEDIUM`, with its union as the one pointer it holds.
#[repr(C)]
struct StgMedium {
  medium: u32,
  data: Handle,
  release: *mut c_void,
}

#[link(name = "ole32")]
unsafe extern "system" {
  fn OleInitialize(reserved: *mut c_void) -> HResult;
  fn RegisterDragDrop(
    window: Handle,
    target: *mut c_void,
  ) -> HResult;
  fn RevokeDragDrop(window: Handle) -> HResult;
  fn ReleaseStgMedium(medium: *mut StgMedium);
  #[cfg(feature = "prototypes")]
  fn DoDragDrop(
    data: *mut c_void,
    source: *mut c_void,
    effects: u32,
    effect: *mut u32,
  ) -> HResult;
}

#[link(name = "shell32")]
unsafe extern "system" {
  fn DragQueryFileW(
    drop: Handle,
    index: u32,
    file: *mut u16,
    length: u32,
  ) -> u32;
  fn ILCreateFromPathW(path: *const u16) -> *mut c_void;
  fn ILFree(list: *mut c_void);
  fn ILFindLastID(list: *const c_void) -> *mut c_void;
  fn SHCreateDataObject(
    folder: *const c_void,
    count: u32,
    items: *const *mut c_void,
    inner: *mut c_void,
    id: *const Guid,
    object: *mut *mut c_void,
  ) -> HResult;
  fn SHDoDragDrop(
    window: Handle,
    data: *mut c_void,
    source: *mut c_void,
    effects: u32,
    effect: *mut u32,
  ) -> HResult;
  fn SHAddToRecentDocs(
    flags: u32,
    item: *const c_void,
  );
}

#[link(name = "user32")]
unsafe extern "system" {
  fn GetCursorPos(point: *mut Point) -> i32;
  fn ScreenToClient(
    window: Handle,
    point: *mut Point,
  ) -> i32;
  #[cfg(feature = "prototypes")]
  fn ClientToScreen(
    window: Handle,
    point: *mut Point,
  ) -> i32;
  #[cfg(feature = "prototypes")]
  fn SetCursorPos(
    x: i32,
    y: i32,
  ) -> i32;
  #[cfg(feature = "prototypes")]
  fn GetForegroundWindow() -> Handle;
  #[cfg(feature = "prototypes")]
  fn SendInput(
    count: u32,
    inputs: *const Input,
    size: i32,
  ) -> u32;
}

#[cfg(feature = "prototypes")]
/// `INPUT` holding a `MOUSEINPUT`, the largest member of its union. The
/// union holds a pointer-sized field, so on 64-bit systems it starts 8
/// bytes in; as a struct field of its own here, it lines up the same way.
#[repr(C)]
struct Input {
  kind: u32,
  mouse: MouseInput,
}

#[cfg(feature = "prototypes")]
/// `MOUSEINPUT`.
#[repr(C)]
struct MouseInput {
  dx: i32,
  dy: i32,
  data: u32,
  flags: u32,
  time: u32,
  extra: usize,
}

#[cfg(feature = "prototypes")]
const INPUT_MOUSE: u32 = 0;
#[cfg(feature = "prototypes")]
const MOUSEEVENTF_LEFTDOWN: u32 = 0x0002;
#[cfg(feature = "prototypes")]
const MOUSEEVENTF_LEFTUP: u32 = 0x0004;

#[link(name = "kernel32")]
unsafe extern "system" {
  fn CreateNamedPipeW(
    name: *const u16,
    open_mode: u32,
    pipe_mode: u32,
    instances: u32,
    out_size: u32,
    in_size: u32,
    timeout: u32,
    security: *mut c_void,
  ) -> Handle;
  fn ConnectNamedPipe(
    pipe: Handle,
    overlapped: *mut c_void,
  ) -> i32;
  fn DisconnectNamedPipe(pipe: Handle) -> i32;
  fn ReadFile(
    file: Handle,
    buffer: *mut u8,
    length: u32,
    read: *mut u32,
    overlapped: *mut c_void,
  ) -> i32;
  fn CloseHandle(handle: Handle) -> i32;
  fn GetLastError() -> u32;
}

fn wide(text: &std::ffi::OsStr) -> Vec<u16> {
  text.encode_wide().chain([0]).collect()
}

/// Makes sure OLE is set up on this thread, as drag and drop needs. winit
/// does it only for windows that keep its own drop target.
fn ole() -> bool {
  // SAFETY: OleInitialize takes a reserved null pointer. It may be called
  // more than once on a thread; S_FALSE (1) means it already was.
  let result = unsafe { OleInitialize(ptr::null_mut()) };
  result >= 0
}

/// The point in the window `window`'s client area, from one on the screen.
fn to_client(
  window: Handle,
  mut point: Point,
) -> (f64, f64) {
  // SAFETY: the window is live while its drop target is registered, and
  // `point` is a local POINT.
  unsafe { ScreenToClient(window, &mut point) };
  (f64::from(point.x), f64::from(point.y))
}

// ---------------------------------------------------------------------------
// The drop target.

/// `IDropTarget`'s methods, in order, after `IUnknown`'s.
#[repr(C)]
struct TargetMethods {
  query_interface: unsafe extern "system" fn(
    *mut Target,
    *const Guid,
    *mut *mut c_void,
  ) -> HResult,
  add_ref: unsafe extern "system" fn(*mut Target) -> u32,
  release: unsafe extern "system" fn(*mut Target) -> u32,
  drag_enter: unsafe extern "system" fn(
    *mut Target,
    *mut c_void,
    u32,
    Point,
    *mut u32,
  ) -> HResult,
  drag_over:
    unsafe extern "system" fn(*mut Target, u32, Point, *mut u32) -> HResult,
  drag_leave: unsafe extern "system" fn(*mut Target) -> HResult,
  drop: unsafe extern "system" fn(
    *mut Target,
    *mut c_void,
    u32,
    Point,
    *mut u32,
  ) -> HResult,
}

/// Our drop target: a COM object whose first field points at its methods.
#[repr(C)]
struct Target {
  methods: *const TargetMethods,
  references: Cell<u32>,
  window: Handle,
  handler: Box<dyn Fn(SystemDrop) -> bool>,
  files: RefCell<Vec<PathBuf>>,
}

static TARGET_METHODS: TargetMethods = TargetMethods {
  query_interface: target_query_interface,
  add_ref: target_add_ref,
  release: target_release,
  drag_enter: target_drag_enter,
  drag_over: target_drag_over,
  drag_leave: target_drag_leave,
  drop: target_drop,
};

unsafe extern "system" fn target_query_interface(
  this: *mut Target,
  id: *const Guid,
  object: *mut *mut c_void,
) -> HResult {
  // SAFETY: COM passes a live object, an interface id and a place for the
  // answer. Only IUnknown and IDropTarget are given out, both this object.
  unsafe {
    if *id == IID_IUNKNOWN || *id == IID_IDROPTARGET {
      target_add_ref(this);
      *object = this.cast();
      S_OK
    } else {
      *object = ptr::null_mut();
      E_NOINTERFACE
    }
  }
}

unsafe extern "system" fn target_add_ref(this: *mut Target) -> u32 {
  // SAFETY: COM only calls this on a live object. The object is used on
  // the one thread OLE was set up on, so a Cell is enough.
  let target = unsafe { &*this };
  let n = target.references.get() + 1;
  target.references.set(n);
  n
}

unsafe extern "system" fn target_release(this: *mut Target) -> u32 {
  // SAFETY: as in add_ref. When the count reaches nothing, the object was
  // made by Box::into_raw in `register_drop_target` and no one holds it.
  unsafe {
    let n = (*this).references.get() - 1;
    (*this).references.set(n);
    if n == 0 {
      drop(Box::from_raw(this));
    }
    n
  }
}

/// The paths in an `IDataObject`'s `CF_HDROP`, if it has one.
///
/// # Safety
///
/// `data` must be a live `IDataObject`.
unsafe fn files_of(data: *mut c_void) -> Vec<PathBuf> {
  /// The start of `IDataObject`'s methods, up to `GetData`.
  #[repr(C)]
  struct DataMethods {
    query_interface: *const c_void,
    add_ref: *const c_void,
    release: *const c_void,
    get_data: unsafe extern "system" fn(
      *mut c_void,
      *const FormatEtc,
      *mut StgMedium,
    ) -> HResult,
  }
  if data.is_null() {
    return Vec::new();
  }
  let format = FormatEtc {
    format: CF_HDROP,
    device: ptr::null_mut(),
    aspect: DVASPECT_CONTENT,
    index: -1,
    medium: TYMED_HGLOBAL,
  };
  let mut medium = StgMedium {
    medium: 0,
    data: ptr::null_mut(),
    release: ptr::null_mut(),
  };
  let mut files = Vec::new();
  // SAFETY: the caller gives a live IDataObject, whose first field points
  // at its methods. GetData fills `medium`, which is released below. An
  // HGLOBAL holding a DROPFILES is what DragQueryFileW reads as an HDROP.
  unsafe {
    let methods = *data.cast::<*const DataMethods>();
    if ((*methods).get_data)(data, &format, &mut medium) < 0 {
      return files;
    }
    let count = DragQueryFileW(medium.data, u32::MAX, ptr::null_mut(), 0);
    for i in 0..count {
      let length = DragQueryFileW(medium.data, i, ptr::null_mut(), 0);
      let mut name = vec![0u16; length as usize + 1];
      let got = DragQueryFileW(medium.data, i, name.as_mut_ptr(), length + 1);
      name.truncate(got as usize);
      files.push(PathBuf::from(OsString::from_wide(&name)));
    }
    ReleaseStgMedium(&mut medium);
  }
  files
}

/// Sets what the drop would do: copy if the handler takes it and the
/// source allows a copy.
///
/// # Safety
///
/// `effect` must point at the effects OLE gave.
unsafe fn answer(
  effect: *mut u32,
  takes: bool,
) {
  // SAFETY: the caller's promise.
  unsafe {
    *effect = if takes && *effect & DROPEFFECT_COPY != 0 {
      DROPEFFECT_COPY
    } else {
      DROPEFFECT_NONE
    };
  }
}

unsafe extern "system" fn target_drag_enter(
  this: *mut Target,
  data: *mut c_void,
  _keys: u32,
  point: Point,
  effect: *mut u32,
) -> HResult {
  // SAFETY: OLE gives this live object, a live data object, and the
  // effects allowed, on the thread the target was registered on.
  unsafe {
    let target = &*this;
    let files = files_of(data);
    *target.files.borrow_mut() = files.clone();
    let point = to_client(target.window, point);
    let takes = (target.handler)(SystemDrop::Enter { files, point });
    answer(effect, takes);
  }
  S_OK
}

unsafe extern "system" fn target_drag_over(
  this: *mut Target,
  _keys: u32,
  point: Point,
  effect: *mut u32,
) -> HResult {
  // SAFETY: as in DragEnter.
  unsafe {
    let target = &*this;
    let point = to_client(target.window, point);
    let takes = (target.handler)(SystemDrop::Over { point });
    answer(effect, takes);
  }
  S_OK
}

unsafe extern "system" fn target_drag_leave(this: *mut Target) -> HResult {
  // SAFETY: as in DragEnter.
  let target = unsafe { &*this };
  target.files.borrow_mut().clear();
  (target.handler)(SystemDrop::Leave);
  S_OK
}

unsafe extern "system" fn target_drop(
  this: *mut Target,
  data: *mut c_void,
  _keys: u32,
  point: Point,
  effect: *mut u32,
) -> HResult {
  // SAFETY: as in DragEnter.
  unsafe {
    let target = &*this;
    let mut files = files_of(data);
    if files.is_empty() {
      files = std::mem::take(&mut *target.files.borrow_mut());
    }
    let point = to_client(target.window, point);
    let takes = (target.handler)(SystemDrop::Drop { files, point });
    answer(effect, takes);
  }
  S_OK
}

/// Our drop target on a window, taken away again when this is dropped.
pub(crate) struct DropTarget {
  window: Handle,
  target: *mut Target,
}

impl Drop for DropTarget {
  fn drop(&mut self) {
    // SAFETY: the window had this target registered. RevokeDragDrop gives
    // up OLE's reference; ours, from Box::into_raw, is given up here.
    unsafe {
      RevokeDragDrop(self.window);
      target_release(self.target);
    }
  }
}

/// Registers a drop target of our own on `window`, an `HWND` whose
/// window was made without winit's (`with_drag_and_drop(false)`).
/// `handler` is told what the drag does, and says whether the files would
/// be taken at that point. The error is OLE's `HRESULT`.
pub(crate) fn register_drop_target(
  window: isize,
  handler: Box<dyn Fn(SystemDrop) -> bool>,
) -> Result<DropTarget, i32> {
  if !ole() {
    return Err(-1);
  }
  let window = window as Handle;
  let target = Box::into_raw(Box::new(Target {
    methods: &TARGET_METHODS,
    references: Cell::new(1),
    window,
    handler,
    files: RefCell::new(Vec::new()),
  }));
  // SAFETY: the window is live, and the target a COM object whose first
  // field points at IDropTarget's methods. OLE takes its own reference.
  let result = unsafe { RegisterDragDrop(window, target.cast()) };
  if result < 0 {
    // SAFETY: our reference is the only one, so this frees it.
    unsafe { target_release(target) };
    return Err(result);
  }
  Ok(DropTarget { window, target })
}

// ---------------------------------------------------------------------------
// Dragging out.

#[cfg(feature = "prototypes")]
/// `IDropSource`'s methods, in order, after `IUnknown`'s.
#[repr(C)]
struct SourceMethods {
  query_interface: unsafe extern "system" fn(
    *mut Source,
    *const Guid,
    *mut *mut c_void,
  ) -> HResult,
  add_ref: unsafe extern "system" fn(*mut Source) -> u32,
  release: unsafe extern "system" fn(*mut Source) -> u32,
  query_continue_drag:
    unsafe extern "system" fn(*mut Source, i32, u32) -> HResult,
  give_feedback: unsafe extern "system" fn(*mut Source, u32) -> HResult,
}

#[cfg(feature = "prototypes")]
/// Our drop source. It holds nothing, so counting references is not
/// needed: one lives on the stack for each drag.
#[repr(C)]
struct Source {
  methods: *const SourceMethods,
}

#[cfg(feature = "prototypes")]
static SOURCE_METHODS: SourceMethods = SourceMethods {
  query_interface: source_query_interface,
  add_ref: source_count,
  release: source_count,
  query_continue_drag: source_query_continue_drag,
  give_feedback: source_give_feedback,
};

#[cfg(feature = "prototypes")]
unsafe extern "system" fn source_query_interface(
  this: *mut Source,
  id: *const Guid,
  object: *mut *mut c_void,
) -> HResult {
  // SAFETY: COM passes an interface id and a place for the answer. Only
  // IUnknown and IDropSource are given out, both this object.
  unsafe {
    if *id == IID_IUNKNOWN || *id == IID_IDROPSOURCE {
      *object = this.cast();
      S_OK
    } else {
      *object = ptr::null_mut();
      E_NOINTERFACE
    }
  }
}

#[cfg(feature = "prototypes")]
unsafe extern "system" fn source_count(_: *mut Source) -> u32 {
  1
}

#[cfg(feature = "prototypes")]
unsafe extern "system" fn source_query_continue_drag(
  _: *mut Source,
  escape: i32,
  keys: u32,
) -> HResult {
  if escape != 0 {
    DRAGDROP_S_CANCEL
  } else if keys & (MK_LBUTTON | MK_RBUTTON) == 0 {
    DRAGDROP_S_DROP
  } else {
    S_OK
  }
}

#[cfg(feature = "prototypes")]
unsafe extern "system" fn source_give_feedback(
  _: *mut Source,
  _: u32,
) -> HResult {
  DRAGDROP_S_USEDEFAULTCURSORS
}

/// Which loop runs a drag out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DragLoop {
  /// The shell's `SHDoDragDrop`, with its own drop source and the files'
  /// picture under the pointer.
  Shell,
  #[cfg(feature = "prototypes")]
  /// OLE's `DoDragDrop`, with our drop source and no picture.
  Ole,
}

/// Drags `files` out of `window`, an `HWND`, until the buttons are let go
/// or Escape is pressed. With no button held, the files drop at once
/// where the pointer is. The error is the shell's `HRESULT`.
pub(crate) fn drag_out(
  window: isize,
  files: &[&Path],
  drag_loop: DragLoop,
) -> Result<DragOutEnd, i32> {
  if !ole() || files.is_empty() {
    return Err(-1);
  }
  // The shell wants the folder the files are in, and each file as an
  // item of that folder. All the files must share it.
  let folder_path = match files[0].parent() {
    Some(f) if files.iter().all(|p| p.parent() == Some(f)) => f,
    _ => return Err(-2),
  };
  let list = |p: &Path| {
    let path = wide(p.as_os_str());
    // SAFETY: `path` is a wide string ending in a zero. Each list made is
    // freed below with ILFree.
    unsafe { ILCreateFromPathW(path.as_ptr()) }
  };
  let folder = list(folder_path);
  let items: Vec<*mut c_void> = files.iter().map(|f| list(f)).collect();
  let free = |folder: *mut c_void, items: &[*mut c_void]| {
    for &item in items.iter().chain([&folder]) {
      // SAFETY: each is an ITEMIDLIST from ILCreateFromPathW, or null,
      // which ILFree ignores.
      unsafe { ILFree(item) };
    }
  };
  if folder.is_null() || items.iter().any(|i| i.is_null()) {
    free(folder, &items);
    return Err(-3);
  }
  // SAFETY: each item is a live ITEMIDLIST; its last part is the file as
  // an item of its folder, inside the same memory.
  let children: Vec<*mut c_void> = items
    .iter()
    .map(|&i| unsafe { ILFindLastID(i) })
    .collect();
  let mut object: *mut c_void = ptr::null_mut();
  // SAFETY: the folder is a full ITEMIDLIST, and each child an item of it.
  // The shell copies them, so they are freed straight after.
  let made = unsafe {
    SHCreateDataObject(
      folder,
      children.len() as u32,
      children.as_ptr(),
      ptr::null_mut(),
      &IID_IDATAOBJECT,
      &mut object,
    )
  };
  free(folder, &items);
  if made < 0 || object.is_null() {
    return Err(made);
  }
  let mut effect = DROPEFFECT_NONE;
  // SAFETY: the window is live, and `object` an IDataObject. With no drop
  // source the shell uses its own; ours lives on the stack for the whole
  // loop, which ends before this returns. The loop runs on this thread, which
  // OLE was set up on. The object is released with its own Release, the
  // third method.
  let result = unsafe {
    let result = match drag_loop {
      DragLoop::Shell => SHDoDragDrop(
        window as Handle,
        object,
        ptr::null_mut(),
        DROPEFFECT_COPY,
        &mut effect,
      ),
      #[cfg(feature = "prototypes")]
      DragLoop::Ole => {
        let mut source = Source { methods: &SOURCE_METHODS };
        DoDragDrop(
          object,
          (&mut source as *mut Source).cast(),
          DROPEFFECT_COPY,
          &mut effect,
        )
      },
    };
    let methods = *object
      .cast::<*const [unsafe extern "system" fn(*mut c_void) -> u32; 3]>();
    ((*methods)[2])(object);
    result
  };
  match result {
    DRAGDROP_S_DROP if effect & DROPEFFECT_COPY != 0 => Ok(DragOutEnd::Taken),
    DRAGDROP_S_DROP => Ok(DragOutEnd::Refused),
    DRAGDROP_S_CANCEL => Ok(DragOutEnd::Cancelled),
    other => Err(other),
  }
}

// ---------------------------------------------------------------------------
// The pointer.

/// Where the pointer is in `window`'s client area, in pixels, read from
/// the system. It may be outside the window.
pub(crate) fn pointer_in(window: isize) -> Option<(f64, f64)> {
  let mut point = Point::default();
  // SAFETY: `point` is a local POINT.
  if unsafe { GetCursorPos(&mut point) } == 0 {
    return None;
  }
  Some(to_client(window as Handle, point))
}

#[cfg(feature = "prototypes")]
/// Moves the pointer to `point` in `window`'s client area, in pixels.
/// Only for automatic checks, which check first that the window is in
/// front.
pub(crate) fn move_pointer(
  window: isize,
  point: (i32, i32),
) -> bool {
  let mut p = Point { x: point.0, y: point.1 };
  // SAFETY: the window is live, and `p` a local POINT.
  unsafe {
    ClientToScreen(window as Handle, &mut p) != 0 && SetCursorPos(p.x, p.y) != 0
  }
}

#[cfg(feature = "prototypes")]
/// Presses or lets go of the primary button where the pointer is, as real
/// input. Only for automatic checks, which check first that their window
/// is in front.
pub(crate) fn press_primary(down: bool) -> bool {
  let input = Input {
    kind: INPUT_MOUSE,
    mouse: MouseInput {
      dx: 0,
      dy: 0,
      data: 0,
      flags: if down {
        MOUSEEVENTF_LEFTDOWN
      } else {
        MOUSEEVENTF_LEFTUP
      },
      time: 0,
      extra: 0,
    },
  };
  // SAFETY: one INPUT, given with its size.
  unsafe { SendInput(1, &input, size_of::<Input>() as i32) == 1 }
}

#[cfg(feature = "prototypes")]
/// Whether `window`, an `HWND`, is the one in front.
pub(crate) fn is_in_front(window: isize) -> bool {
  // SAFETY: GetForegroundWindow takes nothing.
  unsafe { GetForegroundWindow() == window as Handle }
}

// ---------------------------------------------------------------------------
// Recent files.

/// `SHARD_PATHW`: the item is a path, as a wide string.
const SHARD_PATHW: u32 = 3;

/// Adds `path` to the user's recent files, which the jump list's Recent
/// section shows for the file types the application is registered for
/// (M21).
pub(crate) fn add_to_recent(path: &Path) {
  let wide = wide(path.as_os_str());
  // SAFETY: the item is a wide string ending in a zero, read during the
  // call only.
  unsafe { SHAddToRecentDocs(SHARD_PATHW, wide.as_ptr().cast()) };
}

// ---------------------------------------------------------------------------
// One running copy.

/// A named pipe that later copies of the application write to. Only one
/// can be made for a name: the first copy has it.
pub(crate) struct Pipe(Handle);

// SAFETY: a pipe handle can be used from any thread; the pipe is used by
// one thread at a time, the one that holds it.
unsafe impl Send for Pipe {}

impl Pipe {
  /// Makes the pipe `\\.\pipe\name`. `None` when another copy has it.
  pub(crate) fn create(name: &str) -> Option<Pipe> {
    let path = wide(std::ffi::OsStr::new(&format!(r"\\.\pipe\{name}")));
    // SAFETY: the name is a wide string ending in a zero. With no security
    // given, the pipe's default rights let only its owner, the system and
    // administrators write to it; others may only read, and this end is
    // only read. Remote clients are refused.
    let pipe = unsafe {
      CreateNamedPipeW(
        path.as_ptr(),
        PIPE_ACCESS_INBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE,
        PIPE_REJECT_REMOTE_CLIENTS,
        1,
        0,
        64 * 1024,
        0,
        ptr::null_mut(),
      )
    };
    (pipe != INVALID_HANDLE).then_some(Pipe(pipe))
  }

  /// Waits for the next copy to write, and gives what it wrote. `None`
  /// when the pipe failed.
  pub(crate) fn next(&self) -> Option<Vec<u8>> {
    // SAFETY: the pipe is live. ConnectNamedPipe waits for a client; if
    // one came between, it fails with ERROR_PIPE_CONNECTED, or with
    // ERROR_NO_DATA if that one has closed its end already, which is
    // fine. ReadFile reads into a local buffer of the size given, until
    // the client closes its end.
    unsafe {
      if ConnectNamedPipe(self.0, ptr::null_mut()) == 0
        && !matches!(GetLastError(), ERROR_PIPE_CONNECTED | ERROR_NO_DATA)
      {
        return None;
      }
      let mut message = Vec::new();
      let mut buffer = [0u8; 4096];
      loop {
        let mut read = 0u32;
        let ok = ReadFile(
          self.0,
          buffer.as_mut_ptr(),
          buffer.len() as u32,
          &mut read,
          ptr::null_mut(),
        );
        message.extend_from_slice(&buffer[..read as usize]);
        if ok == 0 || read == 0 {
          break;
        }
      }
      DisconnectNamedPipe(self.0);
      Some(message)
    }
  }
}

impl Drop for Pipe {
  fn drop(&mut self) {
    // SAFETY: the handle is the pipe's, closed once.
    unsafe { CloseHandle(self.0) };
  }
}
