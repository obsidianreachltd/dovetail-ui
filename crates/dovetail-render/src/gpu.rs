use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use crate::block_on::block_on;
use crate::{
  DisplayAndWindowHandle, PhysicalSize, WgpuHasDisplayHandle, WindowSurface,
};

/// Why the GPU could not be set up.
#[derive(Debug)]
#[non_exhaustive]
pub enum GpuError {
  /// No GPU adapter fits (for example, no driver is installed).
  NoAdapter(wgpu::RequestAdapterError),
  /// The adapter was found, but it would not create a device.
  NoDevice(wgpu::RequestDeviceError),
  /// wgpu could not create a surface for a window.
  Surface(wgpu::CreateSurfaceError),
}

impl fmt::Display for GpuError {
  fn fmt(
    &self,
    f: &mut fmt::Formatter<'_>,
  ) -> fmt::Result {
    match self {
      GpuError::NoAdapter(e) => write!(f, "no suitable GPU adapter: {e}"),
      GpuError::NoDevice(e) => {
        write!(f, "the GPU adapter refused to create a device: {e}")
      },
      GpuError::Surface(e) => {
        write!(f, "could not create a window surface: {e}")
      },
    }
  }
}

impl std::error::Error for GpuError {
  fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
    match self {
      GpuError::NoAdapter(e) => Some(e),
      GpuError::NoDevice(e) => Some(e),
      GpuError::Surface(e) => Some(e),
    }
  }
}

/// One device and queue, made from one adapter.
pub(crate) struct DeviceSet {
  pub(crate) adapter: wgpu::Adapter,
  pub(crate) device: wgpu::Device,
  pub(crate) queue: wgpu::Queue,
  lost: Arc<AtomicBool>,
}

/// Which GPU device a [`Gpu`] has: it changes each time a lost device is
/// replaced, so pipelines and buffers made for the old one can be told
/// apart and made again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GpuGeneration(u64);

impl GpuGeneration {
  /// How many times the device had been replaced, since start-up, when
  /// this one was made.
  pub fn replacements(self) -> u64 {
    self.0
  }
}

/// The GPU, shared by every window in the application (D0009).
///
/// `Gpu` owns the wgpu instance, the adapter and the current device. When
/// windows are open and the device is lost, the whole `Gpu` and every
/// surface are replaced; see [`Gpu::replacing`].
///
/// This sets up a GPU with no window, and replaces its device if it is
/// lost. It needs a GPU, so it is only built here, not run:
///
/// ```no_run
/// use dovetail_render::Gpu;
///
/// let mut gpu = Gpu::headless().expect("a GPU");
/// let first = gpu.generation();
/// if gpu.is_lost() {
///   gpu.recover(None).expect("a new device");
///   assert!(gpu.generation() > first);
/// }
/// ```
pub struct Gpu {
  instance: wgpu::Instance,
  current: DeviceSet,
  /// How many times the device has been replaced.
  generation: GpuGeneration,
}

impl std::fmt::Debug for Gpu {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    f.debug_struct("Gpu")
      .field("adapter", &self.current.adapter.get_info().name)
      .field("generation", &self.generation)
      .finish_non_exhaustive()
  }
}

impl Gpu {
  /// Sets up the GPU together with the surface of the first window, so
  /// the adapter chosen is one that can draw into that window.
  ///
  /// On Windows it tries Direct3D 12 alone first, which starts in about
  /// half the time of every backend at once, and every backend if that
  /// fails (D0053). `WGPU_BACKEND` chooses instead, when it is set.
  ///
  /// `display` is the platform's display connection (from winit,
  /// `OwnedDisplayHandle`). Some backends need it, such as OpenGL on Wayland.
  ///
  /// # Errors
  ///
  /// [`GpuError::Surface`] when wgpu cannot make a surface for the window,
  /// [`GpuError::NoAdapter`] when no adapter can draw into it, and
  /// [`GpuError::NoDevice`] when the adapter will not make a device.
  pub fn with_window(
    display: Box<dyn WgpuHasDisplayHandle>,
    window: impl DisplayAndWindowHandle + Clone + 'static,
    size: PhysicalSize,
  ) -> Result<(Self, WindowSurface), GpuError> {
    let setup = setup_lock();
    if let Some(backends) = first_choice() {
      // Direct3D 12 needs no display connection; only OpenGL does.
      let mut options =
        wgpu::InstanceDescriptor::new_without_display_handle().with_env();
      options.backends = backends;
      let instance = wgpu::Instance::new(options);
      let made = instance
        .create_surface(window.clone())
        .map_err(GpuError::Surface)
        .and_then(|surface| {
          request_device(&instance, Some(&surface)).map(|d| (surface, d))
        });
      match made {
        Ok((surface, current)) => {
          drop(setup);
          let gpu = Self {
            instance,
            current,
            generation: GpuGeneration(0),
          };
          let surface = WindowSurface::from_raw(&gpu, surface, size);
          return Ok((gpu, surface));
        },
        Err(e) => dovetail_core::info!(
          "gpu",
          "{backends:?} could not be used, so every backend is tried: {e}"
        ),
      }
    }
    let instance = wgpu::Instance::new(
      wgpu::InstanceDescriptor::new_with_display_handle_from_env(display),
    );
    let surface = instance
      .create_surface(window)
      .map_err(GpuError::Surface)?;
    let current = request_device(&instance, Some(&surface))?;
    drop(setup);
    let gpu = Self {
      instance,
      current,
      generation: GpuGeneration(0),
    };
    let surface = WindowSurface::from_raw(&gpu, surface, size);
    Ok((gpu, surface))
  }

  /// Sets up the GPU without any window, for tests and off-screen work.
  ///
  /// # Errors
  ///
  /// [`GpuError::NoAdapter`] when there is no adapter, and
  /// [`GpuError::NoDevice`] when the adapter will not make a device.
  pub fn headless() -> Result<Self, GpuError> {
    let _setup = setup_lock();
    // As for a window: the first choice alone, then every backend.
    if let Some(backends) = first_choice() {
      let mut options = headless_instance();
      options.backends = backends;
      let instance = wgpu::Instance::new(options);
      match request_device(&instance, None) {
        Ok(current) => {
          return Ok(Self {
            instance,
            current,
            generation: GpuGeneration(0),
          });
        },
        Err(e) => dovetail_core::info!(
          "gpu",
          "{backends:?} could not be used, so every backend is tried: {e}"
        ),
      }
    }
    let instance = wgpu::Instance::new(headless_instance());
    let current = request_device(&instance, None)?;
    Ok(Self {
      instance,
      current,
      generation: GpuGeneration(0),
    })
  }

  /// The wgpu instance. Window surfaces are created from it.
  pub(crate) fn instance(&self) -> &wgpu::Instance {
    &self.instance
  }

  pub(crate) fn current(&self) -> &DeviceSet {
    &self.current
  }

  /// The wgpu device. Custom render passes use it (M09).
  pub fn device(&self) -> &wgpu::Device {
    &self.current.device
  }

  /// The wgpu queue that work is submitted to.
  pub fn queue(&self) -> &wgpu::Queue {
    &self.current.queue
  }

  /// Facts about the adapter in use, such as its name and backend.
  pub fn adapter_info(&self) -> wgpu::AdapterInfo {
    self.current.adapter.get_info()
  }

  /// Which device this is: it changes each time the device is replaced.
  pub fn generation(&self) -> GpuGeneration {
    self.generation
  }

  /// True when the device has been lost and must be replaced: with
  /// [`Gpu::recover`] when there are no windows, and otherwise by the
  /// steps in [`Gpu::replacing`].
  pub fn is_lost(&self) -> bool {
    self.current.lost.load(Ordering::Acquire)
  }

  /// Marks this GPU as the replacement for a lost one whose
  /// [`Gpu::generation`] was `lost_generation`.
  ///
  /// Recovery with windows works like this:
  ///
  /// 1. Drop every [`WindowSurface`] while the lost GPU still exists. Each
  ///    one unconfigures itself on the device it was set up with.
  /// 2. Drop the lost GPU. On DX12 its command queue keeps the old
  ///    swapchains alive, and a window can have only one.
  /// 3. Make a new GPU with [`Gpu::with_window`] for one window, and new
  ///    surfaces for the others with [`WindowSurface::new`].
  /// 4. Call `new_gpu.replacing(lost_generation)`.
  ///
  /// Reconfiguring an old surface with a new device does not work: wgpu
  /// keeps the old swapchain, which then waits on the destroyed device.
  pub fn replacing(
    mut self,
    lost_generation: GpuGeneration,
  ) -> Self {
    self.generation = GpuGeneration(lost_generation.0 + 1);
    self
  }

  /// Replaces a lost device with a new one, for a GPU with no windows, or
  /// one that must draw into `compatible_with`.
  /// With windows, follow the steps in [`Gpu::replacing`]. Afterwards, call
  /// [`WindowSurface::reconfigure`](crate::WindowSurface::reconfigure) on
  /// every surface.
  ///
  /// # Errors
  ///
  /// [`GpuError::NoAdapter`] when there is no adapter, and
  /// [`GpuError::NoDevice`] when the adapter will not make a device. The lost
  /// device is kept then.
  pub fn recover(
    &mut self,
    compatible_with: Option<&WindowSurface>,
  ) -> Result<(), GpuError> {
    let _setup = setup_lock();
    self.current =
      request_device(&self.instance, compatible_with.map(|s| &s.surface))?;
    self.generation = GpuGeneration(self.generation.0 + 1);
    Ok(())
  }

  /// Destroys the device on purpose, as if the driver had been reset.
  /// Used to test that recovery works.
  #[cfg(feature = "device-loss-testing")]
  pub fn simulate_device_loss(&self) {
    self.current.device.destroy();
    // Destroying marks the device lost through the callback. Some
    // backends report it late, so mark it here as well.
    self.current.lost.store(true, Ordering::Release);
  }
}

/// The instance options for a GPU with no window: wgpu's, from the build
/// and the environment, but without debug names.
///
/// With debug names (`InstanceFlags::DEBUG`, on in debug builds), wgpu
/// names every Vulkan object it makes through `VK_EXT_debug_utils`. Headless
/// GPUs are made on several threads at once, as tests run, and the Vulkan
/// loader on Linux can crash in a naming call on one thread while another
/// thread lists the adapters, because listing them loads and unloads
/// drivers. `WGPU_DEBUG=1` still turns the names on, for a debugger.
fn headless_instance() -> wgpu::InstanceDescriptor {
  let mut options = wgpu::InstanceDescriptor::new_without_display_handle();
  options.flags.remove(wgpu::InstanceFlags::DEBUG);
  options.with_env()
}

/// The backends tried alone before every backend, unless `WGPU_BACKEND`
/// chooses (D0053). Making an instance starts every backend it has, so on
/// Windows, with Vulkan and Direct3D 12 both there, asking for one saves
/// about half a second. Other systems have one backend that matters
/// already: Metal on macOS, and on Linux, Vulkan, or OpenGL where there is
/// no Vulkan.
fn first_choice() -> Option<wgpu::Backends> {
  if std::env::var_os("WGPU_BACKEND").is_some() {
    return None;
  }
  cfg!(windows).then_some(wgpu::Backends::DX12)
}

/// Held while a GPU instance, device or the painter's pipelines are made,
/// so only one thread does it at a time. NVIDIA's Vulkan driver on Windows
/// has hung when several threads did it at once.
static SETUP: Mutex<()> = Mutex::new(());

/// Waits for [`SETUP`]. A thread that panicked while holding it left
/// nothing half made that matters, so a poisoned lock is taken anyway.
pub(crate) fn setup_lock() -> MutexGuard<'static, ()> {
  SETUP
    .lock()
    .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn request_device(
  instance: &wgpu::Instance,
  compatible_with: Option<&wgpu::Surface<'_>>,
) -> Result<DeviceSet, GpuError> {
  let adapter =
    block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
      compatible_surface: compatible_with,
      ..Default::default()
    }))
    .map_err(GpuError::NoAdapter)?;

  let (device, queue) =
    block_on(adapter.request_device(&wgpu::DeviceDescriptor {
      label: Some("dovetail device"),
      ..Default::default()
    }))
    .map_err(GpuError::NoDevice)?;

  let lost = Arc::new(AtomicBool::new(false));
  let flag = Arc::clone(&lost);
  device.set_device_lost_callback(move |reason, message| {
    dovetail_core::warning!(
      "gpu",
      "the device was lost ({reason:?}): {message}"
    );
    flag.store(true, Ordering::Release);
  });

  // A lost device reports errors for every call made before recovery.
  // Without a handler, wgpu would stop the program on the first one.
  let flag = Arc::clone(&lost);
  device.on_uncaptured_error(Arc::new(move |error: wgpu::Error| {
    if !flag.load(Ordering::Acquire) {
      dovetail_core::error!("gpu", "{error}");
    }
  }));

  Ok(DeviceSet { adapter, device, queue, lost })
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn windows_tries_direct3d_12_alone_first() {
    if std::env::var_os("WGPU_BACKEND").is_some() {
      return;
    }
    let expected = cfg!(windows).then_some(wgpu::Backends::DX12);
    assert_eq!(first_choice(), expected);
  }

  #[test]
  fn headless_gpus_do_not_name_their_objects() {
    if std::env::var_os("WGPU_DEBUG").is_some() {
      return;
    }
    let flags = headless_instance().flags;
    assert!(!flags.contains(wgpu::InstanceFlags::DEBUG), "{flags:?}");
    // Validation stays as wgpu chooses for the build.
    assert_eq!(
      flags.contains(wgpu::InstanceFlags::VALIDATION),
      wgpu::InstanceFlags::from_env_or_default()
        .contains(wgpu::InstanceFlags::VALIDATION)
    );
  }

  /// Needs a GPU or a software adapter, so it is not run by default.
  /// Run it with `cargo test -p dovetail-render --features device-loss-testing -- --ignored`.
  #[test]
  #[ignore = "needs a GPU adapter"]
  #[cfg(feature = "device-loss-testing")]
  fn lost_device_is_detected_and_replaced() {
    let mut gpu = Gpu::headless().expect("GPU");
    assert!(!gpu.is_lost());
    gpu.simulate_device_loss();
    assert!(gpu.is_lost());
    gpu.recover(None).expect("recover");
    assert!(!gpu.is_lost());
    assert_eq!(gpu.generation().replacements(), 1);

    // The new device works: submit an empty command buffer.
    let encoder = gpu
      .device()
      .create_command_encoder(&Default::default());
    gpu.queue().submit([encoder.finish()]);
  }
}
