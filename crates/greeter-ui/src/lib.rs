//! greeter-ui: what the greeter draws with: the palette and accents, metrics for the screen, the typefaces, page drawing (`metro`) and the on-screen keyboard
//! (`osk`), and the settings word the session service keeps for the login screen (`look`).
//!
//! Taken from Eclipse-ui (the earlier desktop toolkit, same author, Apache-2.0 OR MIT) when the desktop moved to Metallium-window-service, so the greeter no
//! longer depends on that repository. Drawing sits on `metallium-gfx` and records into `metallium-draw` command lists.
#![no_std]
#![forbid(unsafe_code)]
extern crate alloc;
#[cfg(test)]
extern crate std;

/// The command-list types the drawing records into, for programs that only need to run one.
pub use metallium_draw;

pub mod fonts;
pub mod look;
pub mod metrics;
pub mod metro;
pub mod osk;
pub mod theme;
