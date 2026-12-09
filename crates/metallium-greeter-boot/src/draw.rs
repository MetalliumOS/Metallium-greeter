//! Drawing a [`View`] into the scanout buffer the way the shell looks: flat colour on black, large light type, flat squares, the user's accent colour for what is focused or
//! pressed, and the shell's own on-screen keyboard panel (`eclipse_ui::osk`) along the bottom.
use greeter_core::touch::{Layout, Metrics, Rect, Target, Touch};
use greeter_core::View;
use eclipse_ui::fonts::Fonts;
use eclipse_ui::metrics::Metrics as Screen;
use eclipse_ui::theme::{Palette, ACCENTS, ON_ACCENT};
use metallium_gfx::typeface::LARGE;
use metallium_gfx::Canvas;

/// Errors, in Metro's red.
const ERR: u32 = 0xE51400;

/// How the screen is drawn: the colours, the accent and the text size of whoever logged in last (the session service keeps them; the greeter runs before anybody's
/// own settings can be read), or what a new account has where there is nobody yet.
#[derive(Clone, Copy)]
pub struct Style {
    pal: Palette,
    accent: u32,
    text_size: u32,
}

impl Style {
    /// From the values of eclipse-proto `setting::LOOK_KEYS`, or the defaults.
    pub fn new(look: Option<[u32; 4]>) -> Style {
        use eclipse_proto::setting as k;
        let [accent, theme, text, hc] = look.unwrap_or([k::default(k::ACCENT), k::default(k::THEME), k::default(k::TEXT_SIZE), k::default(k::HIGH_CONTRAST)]);
        Style { pal: Palette::new(theme, hc != 0), accent: ACCENTS[accent as usize % ACCENTS.len()], text_size: text }
    }
}

fn rect(r: Rect) -> Rect {
    r
}

/// The faces for a `w` x `h` screen at text size `step`: the shell's, chosen the same way.
fn fonts(w: usize, h: usize, step: u32) -> Fonts {
    Fonts::sized(&Screen::for_screen(w as i32, h as i32), step)
}

/// The line heights `Layout::new` needs, from the faces `draw` uses.
fn metrics(w: usize, h: usize, step: u32) -> Metrics {
    let f = fonts(w, h, step);
    Metrics { caption: f.small.line_height(), body: f.body.line_height(), title: f.title.line_height(), big: LARGE.line_height() }
}

/// The screen's layout and the text size it is drawn at: the style's (the last user's, or the default), smaller where that does not fit above the keyboard.
pub fn layout(w: usize, h: usize, v: &View, osk: eclipse_ui::osk::State, style: &Style) -> (Layout, u32) {
    let top = style.text_size;
    let steps: alloc::vec::Vec<u32> = (0..=top).rev().collect();
    let sizes: alloc::vec::Vec<Metrics> = steps.iter().map(|s| metrics(w, h, *s)).collect();
    let (l, k) = Layout::fitting(w as i32, h as i32, v, osk, &sizes);
    (l, steps[k])
}

/// A box outline `t` pixels thick.
fn outline(c: &mut Canvas, r: Rect, t: i32, colour: u32) {
    c.fill(Rect::new(r.x, r.y, r.w, t), colour);
    c.fill(Rect::new(r.x, r.bottom() - t, r.w, t), colour);
    c.fill(Rect::new(r.x, r.y, t, r.h), colour);
    c.fill(Rect::new(r.right() - t, r.y, t, r.h), colour);
}

/// Draw the whole screen (`fb` is `w * h` words).
pub fn draw(fb: &mut [u32], w: usize, h: usize, v: &View, (l, step): &(Layout, u32), t: &Touch, style: &Style) {
    let f = fonts(w, h, *step);
    let (pal, accent) = (&style.pal, style.accent);
    #[allow(non_snake_case)]
    let (FOREGROUND, SUBTLE, FIELD, ACCENT) = (pal.foreground, pal.subtle, pal.panel, accent);
    let mut c = Canvas::new(fb, w as i32, h as i32, w as i32);
    c.fill(Rect::new(0, 0, w as i32, h as i32), pal.background);
    c.label(l.margin, l.title_y, f.title, FOREGROUND, 255, &v.title);
    for (i, line) in v.intro.iter().enumerate() {
        c.label(l.margin, l.intro_y + i as i32 * f.body.line_height(), f.body, SUBTLE, 255, line);
    }
    if let Some(key) = &v.key {
        // two lines: the first four groups, then the rest
        let cut = key.match_indices('-').nth(3).map_or(key.len(), |(i, _)| i);
        let (a, b) = (&key[..cut], key.get(cut + 1..).unwrap_or(""));
        c.label(l.margin, l.key_y, &LARGE, ACCENT, 255, a);
        c.label(l.margin, l.key_y + LARGE.line_height(), &LARGE, ACCENT, 255, b);
    }
    for (field, r) in v.fields.iter().zip(&l.fields) {
        let r = rect(*r);
        c.fill(r, FIELD);
        if field.focused {
            outline(&mut c, r, 2, ACCENT);
        }
        // the label small above the value in a tall field, to the left of it in a short one
        let (label_y, value_y, value_x) = if r.h >= 56 {
            (r.y + 6, r.y + r.h - f.body.line_height() - 8, r.x + 14)
        } else {
            let lw = f.small.width(&field.label);
            (r.y + (r.h - f.small.line_height()) / 2, r.y + (r.h - f.body.line_height()) / 2, r.x + 14 + lw + 14)
        };
        c.label(r.x + 14, label_y, f.small, if field.focused { ACCENT } else { SUBTLE }, 255, &field.label);
        let end = value_x + c.label(value_x, value_y, f.body, FOREGROUND, 255, &field.text);
        if field.focused {
            c.fill(Rect::new(end + 2, value_y + 2, 2, f.body.line_height() - 4), ACCENT);
        }
    }
    if let Some(m) = &v.message {
        c.label(l.margin, l.message_y, f.body, if m.error { ERR } else { ACCENT }, 255, &m.text);
    }
    for (i, (a, r)) in v.actions.iter().zip(&l.actions).enumerate() {
        let down = t.pressed == Some(Target::Action(i));
        let primary = v.fields.is_empty();
        // flat squares, as tiles are: the main button of a screen is an accent tile, the others are plain ones; a pressed one takes the accent
        let bg = if down || primary { ACCENT } else { FIELD };
        c.fill(rect(*r), bg);
        c.label_centered(rect(*r), f.body, if bg == ACCENT { ON_ACCENT } else { FOREGROUND }, 255, &a.label);
    }
    if let Some(panel) = l.panel {
        let down = match t.pressed {
            Some(Target::Key(k)) => Some(k),
            _ => None,
        };
        eclipse_ui::osk::draw(&mut c, panel, t.osk, down, &f, pal, ACCENT, &v.submit);
    }
}
