//! Setting up the GPU and the painter on many threads at once
//! finishes. NVIDIA's Vulkan driver on Windows hung in about one run in
//! four before setup took a lock.
//!
//! It needs a GPU adapter, so it does not run by default:
//! `cargo test -p dovetail-render --test gpu_setup -- --ignored`.

#[test]
#[ignore = "needs a GPU adapter"]
fn painters_made_on_many_threads_at_once_all_finish() {
  let threads: Vec<_> = (0..14)
    .map(|_| {
      std::thread::spawn(|| {
        let gpu = dovetail_render::Gpu::headless().expect("a GPU adapter");
        let _painter = dovetail_render::Painter::new(&gpu);
      })
    })
    .collect();
  for t in threads {
    t.join().expect("the thread finished");
  }
}

/// Objects made on some threads while other threads set up GPUs: listing
/// adapters loads and unloads drivers, and the Vulkan loader on Linux
/// crashed when wgpu named an object at the same time.
#[test]
#[ignore = "needs a GPU adapter"]
fn objects_made_while_other_threads_set_up_gpus_are_safe() {
  let makers: Vec<_> = (0..4)
    .map(|_| {
      std::thread::spawn(|| {
        let gpu = dovetail_render::Gpu::headless().expect("a GPU adapter");
        for _ in 0..400 {
          let _buffer = gpu
            .device()
            .create_buffer(&wgpu::BufferDescriptor {
              label: Some("named, if names are on"),
              size: 256,
              usage: wgpu::BufferUsages::VERTEX,
              mapped_at_creation: false,
            });
        }
      })
    })
    .collect();
  let setters: Vec<_> = (0..4)
    .map(|_| {
      std::thread::spawn(|| {
        for _ in 0..10 {
          dovetail_render::Gpu::headless().expect("a GPU adapter");
        }
      })
    })
    .collect();
  for t in makers.into_iter().chain(setters) {
    t.join().expect("the thread finished");
  }
}
