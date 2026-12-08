//! B0022: setting up the GPU and the painter on many threads at once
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
