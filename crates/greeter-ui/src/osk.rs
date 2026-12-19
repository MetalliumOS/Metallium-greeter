//! The on-screen keyboard as the greeter shows it. It is the system's one keyboard (`metallium_window::keyboard`, Metallium-window-service): the same keys, layers
//! (letters, symbols, more symbols: together every printable ASCII character) and look as the one apps and the lock screen type with, drawn in the greeter's own
//! picture (a secret typed here never passes through another program). This module puts it in the greeter's terms: its keys, the panel it sits on in the palette's
//! colours, an active Shift in the user's accent. What a key *sends* is the user's business (the greeter turns it into its own keys).
use crate::fonts::Fonts;
use crate::metro::dr;
use metallium_draw::{CommandList, Full};
use crate::theme::Palette;
use alloc::vec::Vec;
use metallium_gfx::{Canvas, Rect};
use metallium_window::keyboard as kbd;
use metallium_window::ui::Theme;

/// The keyboard's colours for a theme: the panel the keys sit on (it shows in the gaps), a letter key, a special key (Shift, Back, Enter, the layer keys) and the ink.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Colours {
    pub panel: u32,
    pub key: u32,
    pub special: u32,
    pub ink: u32,
}

impl Colours {
    /// Black panel, dark keys.
    pub const DARK: Colours = Colours { panel: 0x000000, key: 0x333333, special: 0x1F1F1F, ink: 0xE6E6E6 };

    /// For a palette: the dark theme keeps its own fixed colours; a light theme takes the palette's (the panel is its rule colour, so high contrast gives black gaps between white keys).
    pub fn of(pal: &Palette) -> Colours {
        if pal.background & 0xFF > 0x80 {
            Colours { panel: pal.line, key: pal.background, special: pal.panel_active, ink: pal.foreground }
        } else {
            Colours::DARK
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    Ch(char),
    Space,
    Shift,
    Back,
    Enter,
    /// Switch between letters and symbols.
    Layer,
    /// Switch between the two symbol layers.
    More,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct State {
    pub symbols: bool,
    pub shift: bool,
    /// With `symbols`: the second symbol layer.
    pub more: bool,
}

impl State {
    /// What pressing `k` does to the panel (Shift is one-shot: a character lets go of it). Returns nothing; the caller decides what a key sends.
    pub fn press(&mut self, k: Key) {
        match k {
            Key::Shift => self.shift = !self.shift,
            Key::Layer => *self = State { symbols: !self.symbols, ..State::default() },
            Key::More => {
                self.more = !self.more;
                self.shift = false;
            }
            Key::Ch(_) => self.shift = false,
            Key::Space | Key::Back | Key::Enter => {}
        }
    }
}

impl State {
    fn layer(self) -> kbd::Layer {
        kbd::Layer { symbols: self.symbols, shift: self.shift, more: self.more }
    }
}

/// The height of the panel for a screen: the system keyboard's keys at the width it has there (`keyboard::width_on`), on a short screen no more than two fifths
/// of its height (the greeter's fullest screen, recovery, needs the rest).
pub fn height(screen_w: i32, screen_h: i32) -> i32 {
    kbd::keys_height(kbd::width_within(kbd::width_on(screen_w, screen_h), screen_h * 2 / 5))
}

/// Where the keys sit in `area`: the widest keyboard that fits, centred.
fn place(area: Rect) -> (i32, i32, i32) {
    let kw = kbd::width_within(area.w, area.h);
    (area.x + (area.w - kw) / 2, area.y + (area.h - kbd::keys_height(kw)).max(0) / 2, kw)
}

fn ours(k: kbd::Key, st: State) -> Key {
    match k {
        kbd::Key::Char(c) => Key::Ch(if st.shift && !st.symbols { c.to_ascii_uppercase() } else { c }),
        kbd::Key::Shift => Key::Shift,
        kbd::Key::Backspace => Key::Back,
        kbd::Key::Space => Key::Space,
        kbd::Key::Enter => Key::Enter,
        kbd::Key::Symbols(_) => Key::Layer,
        kbd::Key::More(_) => Key::More,
    }
}

/// The system keyboard's keys in `area` (as [`layout`] has them, with the toolkit's own keys).
fn system_keys(area: Rect, st: State) -> Vec<(metallium_draw::Rect, kbd::Key)> {
    let (x0, y0, kw) = place(area);
    kbd::keys(st.layer(), kw).into_iter().map(|(r, k)| (metallium_draw::Rect::new(r.x + x0, r.y + y0, r.w, r.h), k)).collect()
}

/// Every key of the panel `area` shows in this state, with its rectangle.
pub fn layout(area: Rect, st: State) -> Vec<(Rect, Key)> {
    system_keys(area, st).into_iter().map(|(r, k)| (Rect::new(r.x, r.y, r.w, r.h), ours(k, st))).collect()
}

/// The key under a point (one in a gap between keys counts for the nearest, as on the system keyboard).
pub fn hit(area: Rect, st: State, x: i32, y: i32) -> Option<(Rect, Key)> {
    let keys = system_keys(area, st);
    kbd::key_at(&keys, x, y).map(|i| (Rect::new(keys[i].0.x, keys[i].0.y, keys[i].0.w, keys[i].0.h), ours(keys[i].1, st)))
}

/// The system's look for a palette: its own on the dark theme; a light or high-contrast palette's colours for the keys and their ink. The accent is the user's.
fn theme(pal: &Palette, accent: u32) -> Theme {
    let mut t = Theme { accent, ..Theme::default() };
    if pal.background & 0xFF > 0x80 {
        let c = Colours::of(pal);
        t.control = c.key;
        t.card = c.special;
        t.ink = c.ink;
    }
    t
}

/// Draw the panel (see [`record`]).
pub fn draw(c: &mut Canvas, area: Rect, st: State, down: Option<Key>, f: &Fonts, pal: &Palette, accent: u32, enter: &str) {
    let mut l = CommandList::new();
    let _ = record(&mut l, area, st, down, f, pal, accent, enter);
    crate::metro::run(&l, c);
}

/// [`draw`] recorded into a command list: the panel in the palette's colour, and on it the system keyboard (`keyboard::draw_into`), the key under the finger lit.
/// (Enter shows the system keyboard's return arrow; `enter`, the screen's word for it, is said by the screen's button.)
pub fn record(l: &mut CommandList, area: Rect, st: State, down: Option<Key>, _f: &Fonts, pal: &Palette, accent: u32, _enter: &str) -> Result<(), Full> {
    l.fill(dr(area), Colours::of(pal).panel)?;
    let keys = system_keys(area, st);
    let pressed: Vec<usize> = down.and_then(|d| keys.iter().position(|k| ours(k.1, st) == d)).into_iter().collect();
    kbd::draw_into(l, &theme(pal, accent), st.layer(), &keys, &pressed);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dark_theme_keeps_its_colours_and_the_light_theme_has_light_keys() {
        use crate::theme::Palette;
        assert_eq!(Colours::of(&Palette::DARK), Colours::DARK);
        assert_eq!(Colours::of(&Palette::new(0, true)), Colours::DARK, "high contrast dark is the same keyboard");
        let l = Colours::of(&Palette::LIGHT);
        assert_eq!((l.key, l.ink), (0xFFFFFF, 0x000000), "white keys, black ink");
        assert_ne!(l.panel, l.key, "the gaps between keys show");
        assert_ne!(l.special, l.key, "special keys are told apart");
        let hc = Colours::of(&Palette::new(1, true));
        assert_eq!((hc.panel, hc.key), (0x000000, 0xFFFFFF), "high contrast light: black gaps between white keys");
    }

    #[test]
    fn every_printable_character_can_be_typed() {
        let mut seen = [false; 128];
        for (symbols, more) in [(false, false), (true, false), (true, true)] {
            for shift in [false, true] {
                for (_, k) in layout(Rect::new(0, 0, 1000, height(1000, 700)), State { symbols, shift, more }) {
                    match k {
                        Key::Ch(c) => seen[c as usize] = true,
                        Key::Space => seen[b' ' as usize] = true,
                        _ => {}
                    }
                }
            }
        }
        let missing: Vec<char> = (0x20u8..0x7f).filter(|&c| !seen[c as usize]).map(|c| c as char).collect();
        assert!(missing.is_empty(), "cannot type {missing:?}");
    }

    #[test]
    fn keys_fit_the_panel_and_do_not_overlap_on_every_layer() {
        for (w, h) in [(360, 640), (1024, 768), (1080, 2400), (1920, 1080)] {
            let area = Rect::new(0, 100, w, height(w, h));
            for st in [State::default(), State { shift: true, ..State::default() }, State { symbols: true, ..State::default() }, State { symbols: true, more: true, shift: false }] {
                let keys = layout(area, st);
                for (i, (a, ka)) in keys.iter().enumerate() {
                    assert!(a.x >= 0 && a.right() <= w && a.y >= area.y && a.bottom() <= area.bottom(), "{w}x{h} {ka:?}");
                    for (b, kb) in &keys[i + 1..] {
                        assert!(a.right() <= b.x || b.right() <= a.x || a.bottom() <= b.y || b.bottom() <= a.y, "{ka:?} overlaps {kb:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_state_follows_shift_the_layers_and_characters() {
        let mut s = State::default();
        s.press(Key::Shift);
        assert!(s.shift);
        s.press(Key::Ch('a'));
        assert!(!s.shift, "shift is one-shot");
        s.press(Key::Layer);
        s.press(Key::More);
        assert_eq!(s, State { symbols: true, more: true, shift: false });
        s.press(Key::Layer);
        assert_eq!(s, State::default(), "back to the letters, the symbol layer forgotten");
    }

    #[test]
    fn the_keys_are_the_system_keyboards() {
        let area = Rect::new(0, 0, 1080, height(1080, 2340));
        for st in [State::default(), State { symbols: true, ..State::default() }, State { symbols: true, more: true, shift: false }] {
            let ours = layout(area, st);
            let system = kbd::keys(st.layer(), 1080);
            assert_eq!(ours.len(), system.len());
            for ((a, _), (b, _)) in ours.iter().zip(&system) {
                assert_eq!((a.x, a.y, a.w, a.h), (b.x, b.y, b.w, b.h));
            }
            // a finger in a gap still finds a key, as on the system keyboard
            let (q, w) = (ours[0].0, ours[1].0);
            assert!(hit(area, st, (q.right() + w.x) / 2, q.y + 10).is_some());
        }
    }
}
