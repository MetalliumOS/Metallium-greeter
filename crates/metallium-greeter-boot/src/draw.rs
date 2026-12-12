//! Drawing a [`View`] into the scanout buffer the way the shell looks: flat colour on black, large light type, flat squares, the user's accent colour for what is focused or
//! pressed, and the shell's own on-screen keyboard panel (`eclipse_ui::osk`) along the bottom.
use greeter_core::touch::{Layout, Metrics, Rect, Target, Touch};
use greeter_core::View;
use eclipse_ui::fonts::{record_text_centered, Fonts};
use eclipse_ui::metallium_draw::{CommandList, Full, Rect as GRect};
use eclipse_ui::metro::face_of;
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

/// A box outline `t` pixels thick, recorded.
fn outline(l: &mut CommandList, r: Rect, t: i32, colour: u32) -> Result<(), Full> {
    l.fill(g(Rect::new(r.x, r.y, r.w, t)), colour)?;
    l.fill(g(Rect::new(r.x, r.bottom() - t, r.w, t)), colour)?;
    l.fill(g(Rect::new(r.x, r.y, t, r.h)), colour)?;
    l.fill(g(Rect::new(r.right() - t, r.y, t, r.h)), colour)
}

fn g(r: Rect) -> GRect {
    GRect::new(r.x, r.y, r.w, r.h)
}

/// Draw the whole screen (`fb` is `w * h` words): the list [`record`] makes, run on the buffer.
pub fn draw(fb: &mut [u32], w: usize, h: usize, v: &View, layout: &(Layout, u32), t: &Touch, style: &Style) {
    if let Ok(list) = record(w, h, v, layout, t, style) {
        let mut c = Canvas::new(fb, w as i32, h as i32, w as i32);
        eclipse_ui::metro::run(&list, &mut c);
    }
}

/// The whole screen as a command list (see `metallium-draw`): what is drawn can be looked at without pixels.
pub fn record(w: usize, h: usize, v: &View, (l, step): &(Layout, u32), t: &Touch, style: &Style) -> Result<CommandList, Full> {
    let f = fonts(w, h, *step);
    let (pal, accent) = (&style.pal, style.accent);
    #[allow(non_snake_case)]
    let (FOREGROUND, SUBTLE, FIELD, ACCENT) = (pal.foreground, pal.subtle, pal.panel, accent);
    let mut c = CommandList::new();
    let label = |c: &mut CommandList, x: i32, y: i32, face: &metallium_gfx::typeface::Face, colour: u32, text: &str| c.label(x, y, face_of(face), colour, 255, text);
    c.fill(GRect::new(0, 0, w as i32, h as i32), pal.background)?;
    label(&mut c, l.margin, l.title_y, f.title, FOREGROUND, &v.title)?;
    for (i, line) in v.intro.iter().enumerate() {
        label(&mut c, l.margin, l.intro_y + i as i32 * f.body.line_height(), f.body, SUBTLE, line)?;
    }
    if let Some(key) = &v.key {
        // two lines: the first four groups, then the rest
        let cut = key.match_indices('-').nth(3).map_or(key.len(), |(i, _)| i);
        let (a, b) = (&key[..cut], key.get(cut + 1..).unwrap_or(""));
        label(&mut c, l.margin, l.key_y, &LARGE, ACCENT, a)?;
        label(&mut c, l.margin, l.key_y + LARGE.line_height(), &LARGE, ACCENT, b)?;
    }
    for (field, r) in v.fields.iter().zip(&l.fields) {
        let r = rect(*r);
        c.fill(g(r), FIELD)?;
        if field.focused {
            outline(&mut c, r, 2, ACCENT)?;
        }
        // the label small above the value in a tall field, to the left of it in a short one
        let (label_y, value_y, value_x) = if r.h >= 56 {
            (r.y + 6, r.y + r.h - f.body.line_height() - 8, r.x + 14)
        } else {
            let lw = f.small.width(&field.label);
            (r.y + (r.h - f.small.line_height()) / 2, r.y + (r.h - f.body.line_height()) / 2, r.x + 14 + lw + 14)
        };
        label(&mut c, r.x + 14, label_y, f.small, if field.focused { ACCENT } else { SUBTLE }, &field.label)?;
        label(&mut c, value_x, value_y, f.body, FOREGROUND, &field.text)?;
        let end = value_x + f.body.width(&field.text);
        if field.focused {
            c.fill(GRect::new(end + 2, value_y + 2, 2, f.body.line_height() - 4), ACCENT)?;
        }
    }
    if let Some(m) = &v.message {
        label(&mut c, l.margin, l.message_y, f.body, if m.error { ERR } else { ACCENT }, &m.text)?;
    }
    for (i, (a, r)) in v.actions.iter().zip(&l.actions).enumerate() {
        let down = t.pressed == Some(Target::Action(i));
        let primary = v.fields.is_empty();
        // flat squares, as tiles are: the main button of a screen is an accent tile, the others are plain ones; a pressed one takes the accent
        let bg = if down || primary { ACCENT } else { FIELD };
        c.fill(g(rect(*r)), bg)?;
        record_text_centered(&mut c, rect(*r), f.body, if bg == ACCENT { ON_ACCENT } else { FOREGROUND }, &a.label)?;
    }
    if let Some(panel) = l.panel {
        let down = match t.pressed {
            Some(Target::Key(k)) => Some(k),
            _ => None,
        };
        eclipse_ui::osk::record(&mut c, panel, t.osk, down, &f, pal, ACCENT, &v.submit)?;
    }
    Ok(c)
}
