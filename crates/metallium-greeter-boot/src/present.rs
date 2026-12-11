//! Showing the greeter's screens: the display driver's flush, through `metallium-surface` (the same presenter the desktop uses).
//!
//! One buffer and synchronous: the greeter redraws the whole screen when something changed, and it ends before the desktop starts (which opens its own fence and
//! second buffer), so it leaves nothing of its own with the driver.
use metallium_driver_rt::proto::gpu::{BUFFER_SHIFT, GPU_FLIP, GPU_FLUSH2, PRESENT_ASYNC};
use metallium_driver_rt::{call, fence_wait, svc, CAP_REVOKE};
use metallium_surface::{BufferDesc, Format, Outcome, Presenter, Proto, Rect, Transport};

/// How long to wait for the driver to finish a frame before giving up on a fence (ticks of 10 ms). Unused without a fence; the same figure the desktop uses.
const PATIENCE_TICKS: u64 = 20;

struct GpuLink {
    gpu: u64,
}

impl Transport for GpuLink {
    fn call(&mut self, words: [u64; 3]) -> Option<[u64; 3]> {
        let (st, r) = call(self.gpu, words);
        (st == 0).then_some(r)
    }
    fn fence_wait(&mut self, fence: u64, value: u64) -> bool {
        fence_wait(fence, value, PATIENCE_TICKS) == 0
    }
    fn fence_close(&mut self, fence: u64) {
        svc(CAP_REVOKE, fence, 1, 0, 0, 0);
    }
}

/// The screen as the display driver shows it.
pub struct Screen {
    presenter: Presenter<GpuLink>,
    w: i32,
    h: i32,
}

impl Screen {
    /// `w` x `h` words at `gpu`'s scanout buffer (`GPU_INFO`'s size). `None` if the size is not a buffer's.
    pub fn new(gpu: u64, w: usize, h: usize) -> Option<Screen> {
        let (w, h) = (w as i32, h as i32);
        let desc = BufferDesc::new(w, h, w, Format::Xrgb8888)?;
        // BACK_BUFFER is only named by a presenter with two buffers, which this is not.
        let proto = Proto { flush2: GPU_FLUSH2, flip: GPU_FLIP, async_flag: PRESENT_ASYNC, buffer_shift: BUFFER_SHIFT as u32, back_buffer: 0 };
        Some(Screen { presenter: Presenter::new(GpuLink { gpu }, proto, desc, 0, false), w, h })
    }

    /// Show the whole buffer.
    pub fn show(&mut self) {
        let _ = self.presenter.begin_frame();
        let outcome = self.presenter.end_frame(&[Rect::new(0, 0, self.w, self.h)]);
        debug_assert_eq!(outcome, Outcome::Presented);
    }
}
