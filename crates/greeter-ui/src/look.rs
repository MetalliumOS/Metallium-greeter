//! The appearance settings and the word the login screen is drawn from: whoever logs in last leaves their accent, theme, text size and contrast with the session
//! service (`LOOK`), since their own files are sealed until they log in, and the greeter asks for it (`LOOK_OF`). The keys and the packing are the window
//! protocol's setting keys (as Eclipse-ui's `eclipse-proto::setting` had them), so a desktop that stores the word and the greeter that reads it agree.
/// The accent colour: an index into the theme's palette (0..ACCENTS).
pub const ACCENT: u32 = 1;
/// The device name: up to [`NAME_MAX`] bytes of UTF-8.
pub const NAME: u32 = 2;
/// The colour scheme: [`DARK`] or [`LIGHT`].
pub const THEME: u32 = 3;
/// How much larger than usual text is drawn: 0 normal, 1 large, 2 larger.
pub const TEXT_SIZE: u32 = 4;
/// 1: no page transitions or other motion that is only decoration.
pub const REDUCE_MOTION: u32 = 5;
/// Seconds without input before the screen goes dark (0: never).
pub const SCREEN_TIMEOUT: u32 = 6;
/// 1: the clock shows 24 hours (14:05), 0: 12 hours (2:05 PM).
pub const CLOCK_24H: u32 = 7;
/// The time zone: minutes east of UTC plus [`ZONE_BIAS`] (so the value is never negative). See [`zone_minutes`].
pub const TIME_ZONE: u32 = 8;
/// 1: no grey text: everything is drawn in the foreground colour.
pub const HIGH_CONTRAST: u32 = 9;
/// The screen's brightness in percent (0..=100); the compositor passes it to the machine's backlight, where there is one.
pub const BRIGHTNESS: u32 = 10;

pub const ACCENTS: u32 = 8;
pub const DARK: u32 = 0;
pub const LIGHT: u32 = 1;
pub const TEXT_SIZES: u32 = 3;
pub const TIMEOUT_MAX: u32 = 3600;
/// UTC-12:00 is value 0, UTC+14:00 is the largest.
pub const ZONE_BIAS: u32 = 12 * 60;
pub const ZONE_MAX: u32 = ZONE_BIAS + 14 * 60;

/// Every key, in the order a client is told them when it arrives.
pub const KEYS: [u32; 10] = [ACCENT, NAME, THEME, TEXT_SIZE, REDUCE_MOTION, SCREEN_TIMEOUT, CLOCK_24H, TIME_ZONE, HIGH_CONTRAST, BRIGHTNESS];
/// Keys are numbered below this (a table indexed by key fits).
pub const KEY_LIMIT: usize = 11;

/// The largest value a numeric setting takes, or `None` for a key that is not one (the name, or an unknown key).
pub fn max(key: u32) -> Option<u32> {
    match key {
        ACCENT => Some(ACCENTS - 1),
        THEME => Some(LIGHT),
        TEXT_SIZE => Some(TEXT_SIZES - 1),
        REDUCE_MOTION | CLOCK_24H | HIGH_CONTRAST => Some(1),
        SCREEN_TIMEOUT => Some(TIMEOUT_MAX),
        TIME_ZONE => Some(ZONE_MAX),
        BRIGHTNESS => Some(100),
        _ => None,
    }
}

/// What a numeric setting is until somebody sets it.
pub fn default(key: u32) -> u32 {
    match key {
        CLOCK_24H => 1,
        TEXT_SIZE => 1, // Large: the normal faces are small on a phone
        TIME_ZONE => ZONE_BIAS,
        BRIGHTNESS => 80,
        _ => 0,
    }
}

/// The settings the login screen draws with, for whoever logged in last: the user's files are sealed until they log in, so the desktop gives these to
/// the session service (metallium-os `sessiond`, `LOOK`) and the greeter asks for them (`LOOK_OF`). In this order in [`unpack_look`]'s answer.
pub const LOOK_KEYS: [u32; 4] = [ACCENT, THEME, TEXT_SIZE, HIGH_CONTRAST];

/// [`LOOK_KEYS`] in one word: accent in bits 0..8, theme 8..12, text size 12..16, high contrast bit 16, and bit 23 set (a word with it clear is "none").
pub fn pack_look(value: impl Fn(u32) -> u32) -> u32 {
    (value(ACCENT) & 0xFF) | (value(THEME) & 0xF) << 8 | (value(TEXT_SIZE) & 0xF) << 12 | (value(HIGH_CONTRAST) & 1) << 16 | 1 << 23
}

/// A word from [`pack_look`] as the values of [`LOOK_KEYS`] (each clamped to its range); none for a word without the marker bit.
pub fn unpack_look(w: u32) -> Option<[u32; 4]> {
    if w & 1 << 23 == 0 {
        return None;
    }
    let raw = [w & 0xFF, w >> 8 & 0xF, w >> 12 & 0xF, w >> 16 & 1];
    Some(core::array::from_fn(|i| raw[i].min(max(LOOK_KEYS[i]).unwrap_or(u32::MAX))))
}

/// A [`TIME_ZONE`] value as minutes east of UTC.
pub fn zone_minutes(value: u32) -> i32 {
    value.min(ZONE_MAX) as i32 - ZONE_BIAS as i32
}

/// Minutes east of UTC as a [`TIME_ZONE`] value (clamped to the range).
pub fn zone_value(minutes: i32) -> u32 {
    (minutes + ZONE_BIAS as i32).clamp(0, ZONE_MAX as i32) as u32
}
pub const NAME_MAX: usize = 12;

/// A name as the three words of a SETTING event (NUL padded).
pub fn name_words(name: &str) -> [u32; 3] {
    let mut b = [0u8; NAME_MAX];
    let mut n = name.len().min(NAME_MAX);
    while !name.is_char_boundary(n) {
        n -= 1;
    }
    b[..n].copy_from_slice(&name.as_bytes()[..n]);
    [u32::from_le_bytes([b[0], b[1], b[2], b[3]]), u32::from_le_bytes([b[4], b[5], b[6], b[7]]), u32::from_le_bytes([b[8], b[9], b[10], b[11]])]
}

/// The bytes of a name given as three words, and how many of them are the name.
pub fn name_bytes(w: [u32; 3]) -> ([u8; NAME_MAX], usize) {
    let mut b = [0u8; NAME_MAX];
    for (i, word) in w.iter().enumerate() {
        b[i * 4..i * 4 + 4].copy_from_slice(&word.to_le_bytes());
    }
    let n = b.iter().position(|&c| c == 0).unwrap_or(NAME_MAX);
    (b, n)
}
