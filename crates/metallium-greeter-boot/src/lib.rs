#![no_std]
//! The greeter's side of the Metallium-OS greeter contract (metallium-os `docs/GREETER-INTERFACE.md`).
//!
//! The screen task calls [`metallium_greeter_run`] while the data volume is locked, before anything else; it returns once nothing is left to ask. The screens and what they
//! do are in `greeter-core` (host-tested); this crate draws them with the OS's font, reads the keyboard driver's character stream and talks to the data store and the
//! session service.
extern crate alloc;

mod backend;
mod draw;
mod present;

use greeter_core::touch::{Tap, Touch};
use greeter_core::{Greeter, Key, Outcome};
use metallium_driver_rt::proto::gpu::GPU_INFO;
use metallium_driver_rt::proto::input::{ev, INPUT_POLL, KBD_POLL};
use metallium_driver_rt::{call, println, sleep};

/// Run the greeter. `gpu`, `input`, `store` and `sessions` are capability slots (the display driver, the input driver, the data store, the session service or 0);
/// `fb_handle` is where the scanout buffer is mapped (the screen task did it).
pub fn metallium_greeter_run(gpu: u64, input: u64, store: u64, sessions: u64, _framebuffer: u64, fb_handle: usize) {
    // This crate's copy of `metallium-driver-rt` has its own statics: like every boot service, it lets the kernel choose mapping addresses.
    metallium_driver_rt::auto_maps();
    let (st, r) = call(gpu, [GPU_INFO, 0, 0]);
    let (w, h) = if st == 0 && r[0] != 0 { ((r[0] & 0xFFFF_FFFF) as usize, (r[0] >> 32) as usize) } else { (1024, 768) };
    // SAFETY: `fb_handle` is the scanout buffer the screen task mapped read-write: `w * h` 32-bit words (the display driver's `GPU_INFO` size); the greeter is the only
    // code that draws while it runs (the screen task is waiting for this call to return).
    let fb = unsafe { core::slice::from_raw_parts_mut(fb_handle as *mut u32, w * h) };
    let mut screen = present::Screen::new(gpu, w, h);
    let mut be = backend::OsBackend { store, sessions, input };
    // drawn the way whoever logged in last had their desktop (asked each time: after a logout it is that user's newest look)
    let style = draw::Style::new(be.last_look());
    let mut g = Greeter::new(&mut be);
    // The screens look as the shell does (flat, black, the shell's own on-screen keyboard) whatever the machine has; a hardware keyboard works as well as a finger or a mouse.
    let (mut touch, mut shown) = (Touch::default(), None);
    let (mut px, mut py) = (0i32, 0i32);
    println!("[greeter] up ({} screen)", g.view().title);
    // Development builds only: `METALLIUM_AUTOLOGIN=name:passphrase` types the account in the way a person would (make it on a machine with none, then log in), so a
    // phone that boots from RAM and forgets its accounts does not need them typed every time. The pair is in the image: never set it for one that is given to anyone.
    if let Some((name, pass)) = option_env!("METALLIUM_AUTOLOGIN").and_then(|s| s.split_once(':')) {
        println!("[greeter] automatic login as {name} (METALLIUM_AUTOLOGIN)");
        let typed = |g: &mut Greeter, be: &mut backend::OsBackend, text: &str| {
            for b in text.bytes() {
                g.key(Key::Char(b), be);
            }
            g.key(Key::Enter, be);
        };
        for _ in 0..6 {
            match g.view().title.as_str() {
                "Welcome" => {
                    typed(&mut g, &mut be, name);
                    typed(&mut g, &mut be, pass);
                    typed(&mut g, &mut be, pass);
                }
                "Write down the recovery key" => {
                    g.key(Key::Enter, &mut be);
                }
                "Log in" => {
                    if g.view().fields.first().map_or(true, |f| f.text.is_empty()) {
                        typed(&mut g, &mut be, name);
                    }
                    typed(&mut g, &mut be, pass);
                }
                _ => break,
            }
            if g.is_done() {
                break;
            }
        }
    }
    'outer: loop {
        if g.poll(&mut be) == Outcome::Done {
            break;
        }
        let v = g.view();
        if shown.as_ref() != Some(&(v.clone(), touch)) {
            draw::draw(fb, w, h, &v, &draw::layout(w, h, &v, touch.osk, &style), &touch, &style);
            if let Some(s) = screen.as_mut() {
                s.show();
            }
            shown = Some((v, touch));
        }
        let mut busy = false;
        {
            loop {
                let (st, r) = call(input, [INPUT_POLL, 0, 0]);
                let n = if st == 0 { (r[0] & 0xFF) as usize } else { 0 };
                if n == 0 {
                    break;
                }
                busy = true;
                for e in r[1..1 + n.min(2)].iter() {
                    let (kind, code, value) = (e & 0xFF, ((e >> 8) & 0xFFFF) as u16, (e >> 32) as u32 as i32);
                    let down = match kind {
                        ev::MOVE => {
                            px = ((value as u32 & 0xFFFF) as usize * (w - 1) / 32767) as i32;
                            py = ((value as u32 >> 16) as usize * (h - 1) / 32767) as i32;
                            None
                        }
                        ev::BUTTON if code == 1 => Some(value != 0),
                        _ => continue,
                    };
                    let v = g.view();
                    let (layout, _) = draw::layout(w, h, &v, touch.osk, &style);
                    match down {
                        None => touch.moved(px, py, &layout),
                        Some(true) => touch.down(px, py, &layout),
                        Some(false) => match touch.up(px, py, &layout, &v) {
                            Some(Tap::Key(k)) => {
                                if g.key(k, &mut be) == Outcome::Done {
                                    break 'outer;
                                }
                            }
                            Some(Tap::Focus(i)) => g.focus(i),
                            None => {}
                        },
                    }
                }
            }
        }
        let (st, r) = call(input, [KBD_POLL, 0, 0]);
        let n = if st == 0 { r[0].min(16) } else { 0 };
        if n == 0 {
            if !busy {
                sleep(1);
            }
            continue;
        }
        for i in 0..n {
            let byte = (r[1 + i as usize / 8] >> (8 * (i % 8))) as u8;
            if let Some(k) = Key::from_byte(byte) {
                if g.key(k, &mut be) == Outcome::Done {
                    break 'outer;
                }
            }
        }
    }
    // leave a clean screen for whatever comes next
    fb.fill(0x000000);
    if let Some(s) = screen.as_mut() {
        s.show();
    }
    println!("[greeter] done");
}
