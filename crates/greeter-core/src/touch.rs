//! Touch and pointer input for the greeter: the shell's on-screen keyboard, tappable fields and buttons, and where all of them go on the screen. A phone has no keyboard, so the first
//! account (and every login) has to be typeable with a finger. This is logic only, like the rest of the crate: [`Layout`] says where things are, [`Touch`] turns presses into
//! [`Key`]s for [`crate::Greeter::key`] (or a field to focus), and the boot crate draws the rectangles. The keyboard itself (its layers, its layout, its look) is
//! `eclipse_ui::osk`, the panel the shell shows, so the two cannot drift apart.
use crate::{Key, View};
use alloc::vec::Vec;
use eclipse_ui::osk::{self, State};
pub use metallium_gfx::Rect;

/// Line heights of the faces the drawing code will use, in pixels.
#[derive(Clone, Copy, Debug)]
pub struct Metrics {
    pub caption: i32,
    pub body: i32,
    pub title: i32,
    /// The face the recovery key is shown in.
    pub big: i32,
}

/// Where everything goes for one [`View`] on a `w` x `h` screen.
#[derive(Clone, Debug)]
pub struct Layout {
    pub margin: i32,
    /// Top of each block of text: the title, the first intro line, the recovery key (2 lines of the big face), the message.
    pub title_y: i32,
    pub intro_y: i32,
    pub key_y: i32,
    pub message_y: i32,
    pub fields: Vec<Rect>,
    pub actions: Vec<Rect>,
    /// The keyboard panel, when the screen has a field to type in.
    pub panel: Option<Rect>,
    /// Its keys in the current state.
    pub keys: Vec<(Rect, osk::Key)>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    Field(usize),
    Action(usize),
    Key(osk::Key),
}

impl Layout {
    /// The layout at the first of `sizes` (largest first) at which the screen's content fits above the keyboard (or on the screen, where there is none), and
    /// which one that was; the last size where none fits.
    pub fn fitting(w: i32, h: i32, view: &View, state: State, sizes: &[Metrics]) -> (Layout, usize) {
        for (k, m) in sizes.iter().enumerate() {
            let l = Layout::new(w, h, view, state, *m);
            if k + 1 == sizes.len() || l.fits(h) {
                return (l, k);
            }
        }
        (Layout::new(w, h, view, state, Metrics { caption: 18, body: 22, title: 27, big: 37 }), 0)
    }

    /// Whether the content (fields and buttons) ends above the keyboard with a little room, or on the screen where there is no keyboard.
    pub fn fits(&self, h: i32) -> bool {
        let last = self.actions.last().map(|r| r.bottom()).or(self.fields.last().map(|r| r.bottom())).unwrap_or(0);
        match self.panel {
            Some(p) => last + 8 <= p.y,
            None => last <= h,
        }
    }

    pub fn new(w: i32, h: i32, view: &View, state: State, m: Metrics) -> Layout {
        let margin = (w / 24).clamp(16, 48);
        let typing = !view.fields.is_empty();
        let kh = if typing { osk::height(w, h) } else { 0 };
        let kb_top = h - kh;
        let panel = typing.then(|| Rect::new(0, kb_top, w, kh));
        let keys = panel.map(|p| osk::layout(p, state)).unwrap_or_default();
        // The text above it, top to bottom. The fields take the tallest size that fits.
        let button_h = 44;
        let fixed = |fh: i32| {
            let mut y = margin;
            y += m.title + 12;
            y += view.intro.len() as i32 * m.body + if view.intro.is_empty() { 0 } else { 12 };
            if view.key.is_some() {
                y += 2 * m.big + 24;
            }
            y += view.fields.len() as i32 * (fh + 8);
            y += m.body + 8; // the message
            y + view.actions.len() as i32 * (button_h + 8)
        };
        let fh = [64, 56, 48, 44].into_iter().find(|&fh| fixed(fh) <= kb_top).unwrap_or(44);
        let mut y = margin;
        let title_y = y;
        y += m.title + 12;
        let intro_y = y;
        y += view.intro.len() as i32 * m.body + if view.intro.is_empty() { 0 } else { 12 };
        let key_y = y;
        if view.key.is_some() {
            y += 2 * m.big + 24;
        }
        let mut fields = Vec::new();
        for _ in &view.fields {
            fields.push(Rect::new(margin, y, w - 2 * margin, fh));
            y += fh + 8;
        }
        let message_y = y;
        y += m.body + 8;
        // buttons: side by side when there are several (they are short words), else the full width
        let mut actions = Vec::new();
        let n = view.actions.len() as i32;
        if n > 0 {
            let gap = 8;
            let bw = (w - 2 * margin - (n - 1) * gap) / n;
            for i in 0..n {
                actions.push(Rect::new(margin + i * (bw + gap), y, bw, button_h));
            }
        }
        Layout { margin, title_y, intro_y, key_y, message_y, fields, actions, panel, keys }
    }

    pub fn hit(&self, x: i32, y: i32) -> Option<Target> {
        if let Some((_, k)) = self.keys.iter().find(|(r, _)| r.contains(x, y)) {
            return Some(Target::Key(*k));
        }
        if let Some(i) = self.actions.iter().position(|r| r.contains(x, y)) {
            return Some(Target::Action(i));
        }
        self.fields.iter().position(|r| r.contains(x, y)).map(Target::Field)
    }
}

/// What a finished tap asks of the greeter.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tap {
    Key(Key),
    Focus(usize),
}

/// Touch state: the keyboard and the press in progress.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Touch {
    pub osk: State,
    pub pressed: Option<Target>,
}

impl Touch {
    pub fn down(&mut self, x: i32, y: i32, layout: &Layout) {
        self.pressed = layout.hit(x, y);
    }

    /// Sliding off what was pressed cancels the press.
    pub fn moved(&mut self, x: i32, y: i32, layout: &Layout) {
        if self.pressed.is_some() && layout.hit(x, y) != self.pressed {
            self.pressed = None;
        }
    }

    /// Lifting on what was pressed is a tap.
    pub fn up(&mut self, x: i32, y: i32, layout: &Layout, view: &View) -> Option<Tap> {
        let was = self.pressed.take()?;
        if layout.hit(x, y) != Some(was) {
            return None;
        }
        match was {
            Target::Field(i) => Some(Tap::Focus(i)),
            Target::Action(i) => view.actions.get(i).map(|a| Tap::Key(a.key)),
            Target::Key(k) => {
                let key = match k {
                    osk::Key::Ch(c) if c.is_ascii() => Some(Key::Char(c as u8)),
                    osk::Key::Ch(_) => None,
                    osk::Key::Space => Some(Key::Char(b' ')),
                    osk::Key::Back => Some(Key::Backspace),
                    osk::Key::Enter => Some(Key::Enter),
                    osk::Key::Shift | osk::Key::Layer | osk::Key::More => None,
                };
                self.osk.press(k);
                key.map(Tap::Key)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Backend, Fail, Greeter, Outcome, Volume};
    use alloc::string::ToString;

    const M: Metrics = Metrics { caption: 18, body: 22, title: 27, big: 37 };
    /// The same faces one text size up (Large, the system's default text size, which the greeter uses).
    const M_LARGE: Metrics = Metrics { caption: 22, body: 27, title: 37, big: 37 };

    struct Fake {
        switched: u32,
    }
    impl Backend for Fake {
        fn volume(&mut self) -> Volume {
            Volume::Open
        }
        fn unlock_volume(&mut self, _: &[u8]) -> Result<(), Fail> {
            Ok(())
        }
        fn accounts(&mut self) -> Option<usize> {
            Some(0)
        }
        fn create_account(&mut self, _: &str, _: &[u8]) -> Result<[u8; 16], Fail> {
            Ok([7; 16])
        }
        fn login(&mut self, _: &str, _: &[u8]) -> Result<(), Fail> {
            Ok(())
        }
        fn reset(&mut self, _: &str, _: &[u8; 16]) -> Result<(), Fail> {
            Ok(())
        }
        fn set_passphrase(&mut self, _: &[u8]) -> Result<(), Fail> {
            Ok(())
        }
        fn switch_user(&mut self) -> bool {
            self.switched += 1;
            true
        }
    }
    fn fake() -> Fake {
        Fake { switched: 0 }
    }

    const SCREENS: [(i32, i32); 4] = [(1024, 768), (1080, 2400), (720, 1280), (360, 640)];

    fn press_at(g: &mut Greeter, t: &mut Touch, b: &mut Fake, (w, h): (i32, i32), pick: impl Fn(&Layout) -> Option<Rect>) {
        let v = g.view();
        let l = Layout::new(w, h, &v, t.osk, M);
        let r = pick(&l).expect("the thing to tap is on the screen");
        let (x, y) = (r.x + r.w / 2, r.y + r.h / 2);
        t.down(x, y, &l);
        match t.up(x, y, &l, &v) {
            Some(Tap::Key(k)) => {
                g.key(k, b);
            }
            Some(Tap::Focus(i)) => g.focus(i),
            None => {}
        }
    }

    /// Taps the key `k` (on the layer the keyboard is on now).
    fn tap_key(g: &mut Greeter, t: &mut Touch, b: &mut Fake, k: osk::Key, s: (i32, i32)) {
        press_at(g, t, b, s, |l| l.keys.iter().find(|(_, key)| *key == k).map(|(r, _)| *r));
    }

    fn type_on(g: &mut Greeter, t: &mut Touch, b: &mut Fake, text: &str, s: (i32, i32)) {
        for c in text.chars() {
            if c == ' ' {
                tap_key(g, t, b, osk::Key::Space, s);
                continue;
            }
            // find the layer that has the character, going through the layer keys
            for _ in 0..4 {
                let l = Layout::new(s.0, s.1, &g.view(), t.osk, M);
                if l.keys.iter().any(|(_, k)| *k == osk::Key::Ch(c)) {
                    break;
                }
                let st = t.osk;
                // a capital through Shift; a letter or a symbol through the layer keys
                let step = if c.is_ascii_uppercase() && !st.symbols {
                    osk::Key::Shift
                } else if c.is_ascii_alphabetic() || !st.symbols {
                    osk::Key::Layer
                } else {
                    osk::Key::More
                };
                tap_key(g, t, b, step, s);
            }
            tap_key(g, t, b, osk::Key::Ch(c), s);
        }
    }

    #[test]
    fn every_printable_character_can_be_typed_with_a_finger() {
        let s = (1024, 768);
        let mut b = fake();
        let mut g = Greeter::new(&mut b);
        let mut t = Touch::default();
        let all: alloc::string::String = (0x21u8..0x7f).map(|c| c as char).collect();
        type_on(&mut g, &mut t, &mut b, &all, s);
        // the passphrase field holds them all (the name field is first: move on to it)
        g.focus(0);
        assert!(g.view().fields[0].focused);
    }

    #[test]
    fn keys_fit_the_screen_and_do_not_overlap() {
        for (w, h) in SCREENS {
            for st in [State::default(), State { shift: true, ..State::default() }, State { symbols: true, ..State::default() }, State { symbols: true, more: true, shift: false }] {
                let mut b = fake();
                let g = Greeter::new(&mut b);
                let l = Layout::new(w, h, &g.view(), st, M);
                assert!(!l.keys.is_empty());
                for (i, (r, ka)) in l.keys.iter().enumerate() {
                    assert!(r.x >= 0 && r.y >= 0 && r.right() <= w && r.bottom() <= h, "{w}x{h} {ka:?}");
                    assert!(r.w >= 20 && r.h >= 40, "touch target too small: {r:?}");
                    for (q, kb) in &l.keys[i + 1..] {
                        assert!(r.right() <= q.x || q.right() <= r.x || r.bottom() <= q.y || q.bottom() <= r.y, "{ka:?} overlaps {kb:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_keyboard_is_the_shells_keyboard() {
        // the same panel as `eclipse_ui::osk` gives the shell, for the same screen: same height, same keys, same rectangles
        for (w, h) in SCREENS {
            let mut b = fake();
            let g = Greeter::new(&mut b);
            let l = Layout::new(w, h, &g.view(), State::default(), M);
            let area = l.panel.unwrap();
            assert_eq!(area.h, osk::height(w, h));
            assert_eq!(area.bottom(), h, "the panel sits at the bottom of the screen");
            assert_eq!(l.keys, osk::layout(area, State::default()));
        }
    }

    #[test]
    fn the_text_fits_above_the_keyboard_on_every_screen() {
        // the tallest screens: the recovery screen's four fields and its Back button, and the login screen's two and its buttons
        for (w, h) in SCREENS {
            let mut b = fake();
            let mut g = Greeter::new(&mut b);
            for screen in 0..3 {
                if screen == 1 {
                    g.screen = crate::Screen::Login;
                    g.show(crate::Screen::Login);
                } else if screen == 2 {
                    g.show(crate::Screen::Recovery);
                }
                let v = g.view();
                let (l, _) = Layout::fitting(w, h, &v, State::default(), &[M_LARGE, M]);
                let top = l.panel.unwrap().y;
                let last = l.actions.last().map(|r| r.bottom()).or(l.fields.last().map(|r| r.bottom())).unwrap();
                assert!(last + 8 <= top, "{w}x{h} {}: content ends at {last}, keyboard starts at {top}", v.title);
                assert!(l.fields.iter().all(|f| f.h >= 44 && f.right() <= w));
            }
        }
    }

    #[test]
    fn a_screen_too_full_at_the_large_size_steps_down_and_others_keep_it() {
        let mut b = fake();
        let mut g = Greeter::new(&mut b);
        g.show(crate::Screen::Recovery);
        let v = g.view();
        let (l, k) = Layout::fitting(1024, 768, &v, State::default(), &[M_LARGE, M]);
        assert_eq!(k, 1, "the recovery screen on a short landscape screen uses the smaller size");
        assert!(l.fits(768));
        let (l, k) = Layout::fitting(1080, 2400, &v, State::default(), &[M_LARGE, M]);
        assert_eq!(k, 0, "a phone has room for the large size");
        assert!(l.fits(2400));
        g.show(crate::Screen::Login);
        g.screen = crate::Screen::Login;
        let v = g.view();
        for (w, h) in SCREENS {
            assert!(Layout::fitting(w, h, &v, State::default(), &[M_LARGE, M]).0.fits(h), "{w}x{h}: login fits");
        }
    }

    #[test]
    fn the_recovery_key_screen_has_no_keyboard_and_a_button() {
        for (w, h) in SCREENS {
            let mut b = fake();
            let mut g = Greeter::new(&mut b);
            g.show(crate::Screen::ShowKey);
            g.shown_key = crate::recovery::encode(&[7; 16]);
            let v = g.view();
            let l = Layout::new(w, h, &v, State::default(), M);
            assert!(l.keys.is_empty() && l.fields.is_empty() && l.panel.is_none());
            assert_eq!(l.actions.len(), 1);
            assert!(l.actions[0].bottom() <= h);
            assert!(l.key_y + 2 * M.big <= l.actions[0].y);
            // tapping the button goes on, like Enter
            let mut t = Touch::default();
            let (x, y) = (l.actions[0].x + 5, l.actions[0].y + 5);
            t.down(x, y, &l);
            assert_eq!(t.up(x, y, &l, &v), Some(Tap::Key(Key::Enter)));
        }
    }

    #[test]
    fn the_first_account_can_be_made_with_a_finger() {
        for s in SCREENS {
            let (mut b, mut t) = (fake(), Touch::default());
            let mut g = Greeter::new(&mut b);
            assert_eq!(g.view().title, "Welcome");
            type_on(&mut g, &mut t, &mut b, "ana", s);
            tap_key(&mut g, &mut t, &mut b, osk::Key::Enter, s);
            type_on(&mut g, &mut t, &mut b, "Hunter2-pass!", s);
            tap_key(&mut g, &mut t, &mut b, osk::Key::Enter, s);
            type_on(&mut g, &mut t, &mut b, "Hunter2-pass!", s);
            assert_eq!(g.view().submit, "Create");
            tap_key(&mut g, &mut t, &mut b, osk::Key::Enter, s);
            let v = g.view();
            assert_eq!(v.title, "Write down the recovery key", "{s:?}: {:?}", v.message);
            assert!(v.key.is_some());
            // "I have written it down" goes on to the login screen
            press_at(&mut g, &mut t, &mut b, s, |l| l.actions.first().copied());
            assert_eq!(g.view().title, "Log in");
            let _ = Outcome::Continue;
        }
    }

    #[test]
    fn tapping_a_field_focuses_it_and_forgot_my_passphrase_opens_recovery() {
        let s = (1080, 2400);
        let (mut b, mut t) = (fake(), Touch::default());
        let mut g = Greeter::new(&mut b);
        g.show(crate::Screen::Login);
        let v = g.view();
        assert!(v.fields[0].focused);
        let l = Layout::new(s.0, s.1, &v, t.osk, M);
        let (x, y) = (l.fields[1].x + 10, l.fields[1].y + 10);
        t.down(x, y, &l);
        assert_eq!(t.up(x, y, &l, &v), Some(Tap::Focus(1)));
        g.focus(1);
        assert!(g.view().fields[1].focused);
        let (x, y) = (l.actions[0].x + 10, l.actions[0].y + 10);
        t.down(x, y, &l);
        let Some(Tap::Key(k)) = t.up(x, y, &l, &v) else { panic!("no key") };
        g.key(k, &mut b);
        assert_eq!(g.view().title, "Recover an account");
        assert_eq!(g.view().actions[0].key, Key::Escape);
    }

    #[test]
    fn the_login_screen_has_a_switch_user_button_that_leaves_the_login_alone() {
        for s in SCREENS {
            let (mut b, mut t) = (fake(), Touch::default());
            let mut g = Greeter::new(&mut b);
            g.show(crate::Screen::Login);
            type_on(&mut g, &mut t, &mut b, "ana", s);
            let v = g.view();
            assert_eq!(v.actions.iter().map(|a| a.label.as_str()).collect::<alloc::vec::Vec<_>>(), ["Forgot my passphrase", "Switch user"]);
            press_at(&mut g, &mut t, &mut b, s, |l| l.actions.get(1).copied());
            assert_eq!(b.switched, 1, "{s:?}");
            assert_eq!(g.view().title, "Log in");
            assert_eq!(g.view().fields[0].text, "ana", "what was typed stays");
        }
        // where there is nowhere to go the user is told
        struct Stuck;
        impl Backend for Stuck {
            fn volume(&mut self) -> Volume {
                Volume::Open
            }
            fn unlock_volume(&mut self, _: &[u8]) -> Result<(), Fail> {
                Ok(())
            }
            fn accounts(&mut self) -> Option<usize> {
                Some(1)
            }
            fn create_account(&mut self, _: &str, _: &[u8]) -> Result<[u8; 16], Fail> {
                Err(Fail::Other)
            }
            fn login(&mut self, _: &str, _: &[u8]) -> Result<(), Fail> {
                Err(Fail::Wrong)
            }
            fn reset(&mut self, _: &str, _: &[u8; 16]) -> Result<(), Fail> {
                Err(Fail::Wrong)
            }
            fn set_passphrase(&mut self, _: &[u8]) -> Result<(), Fail> {
                Err(Fail::Other)
            }
        }
        let mut b = Stuck;
        let mut g = Greeter::new(&mut b);
        g.key(Key::SwitchUser, &mut b);
        assert_eq!(g.view().message.map(|m| (m.error, m.text.contains("no other login"))), Some((true, true)));
        let _ = "".to_string();
    }

    #[test]
    fn sliding_off_a_key_cancels_it() {
        let mut b = fake();
        let g = Greeter::new(&mut b);
        let v = g.view();
        let mut t = Touch::default();
        let l = Layout::new(1080, 2400, &v, t.osk, M);
        let r = l.keys[0].0;
        t.down(r.x + 5, r.y + 5, &l);
        t.moved(5, 5, &l);
        assert_eq!(t.up(5, 5, &l, &v), None);
        // lifting on a different key is no tap either
        let r2 = l.keys[1].0;
        t.down(r.x + 5, r.y + 5, &l);
        assert_eq!(t.up(r2.x + 5, r2.y + 5, &l, &v), None);
    }
}
