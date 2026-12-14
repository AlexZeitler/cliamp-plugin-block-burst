//! Stereo step meter built from the same LED dots as led-burst, but
//! arranged into nested rectangular tiers. Each side of the center
//! divider shows a pyramid: a small inner block, then progressively
//! larger ones outward (cyan -> green -> yellow -> magenta -> red).
//! Each tier responds to a distinct frequency range and lights a span
//! of rows that grows with the energy in that range. All tier heights
//! scale with the panel height so the pyramid fills the visualizer area.
//!
//! The frame is returned as UTF-8 text with SGR escapes instead of the
//! 0xff cell buffer: the cell buffer always sets an explicit background
//! color, the text path keeps the terminal's default background.

use cliamp_plugin::{Frame, Reply, Value, plugin};
use std::cell::Cell;

const RESET: &str = "\x1b[0m";
// ANSI 16-color SGR codes (30-37 / 90-97) so the terminal theme
// (Omarchy, etc.) drives the actual RGB values. 256-color slots would
// be hardcoded and ignore the theme.
const LED_ON: &str = "■";
const LED_OFF: &str = "·";
const GAP: &str = " ";
const DIVIDER: &str = "\x1b[91m│\x1b[0m";

/// One tier of the pyramid.
struct Tier {
    leds_w: usize,       // width in LEDs (chars per row = 2 * leds_w - 1)
    band_lo: usize,      // first band (1-based, inclusive) the tier listens to
    band_hi: usize,      // last band (1-based, inclusive)
    threshold: f64,      // noise floor (0..1) subtracted from the tier energy
    color: &'static str, // lit LEDs (bright variant)
    dim: &'static str,   // unlit outline (normal variant of the same hue)
}

// Ordered inner -> outer. Orange has no ANSI-16 slot, magenta stands in
// so the hi-mid tier still has its own theme color.
const TIERS: [Tier; 5] = [
    Tier { leds_w: 2, band_lo: 1, band_hi: 2, threshold: 0.15, color: "\x1b[96m", dim: "\x1b[36m" }, // subbass: cyan
    Tier { leds_w: 3, band_lo: 3, band_hi: 4, threshold: 0.18, color: "\x1b[92m", dim: "\x1b[32m" }, // low-mid: green
    Tier { leds_w: 3, band_lo: 5, band_hi: 6, threshold: 0.18, color: "\x1b[93m", dim: "\x1b[33m" }, // mid: yellow
    Tier { leds_w: 3, band_lo: 7, band_hi: 8, threshold: 0.15, color: "\x1b[95m", dim: "\x1b[35m" }, // hi-mid: magenta
    Tier { leds_w: 4, band_lo: 9, band_hi: 10, threshold: 0.12, color: "\x1b[91m", dim: "\x1b[31m" }, // treble: red
];

// Show a dim outline of unlit tiers so the pyramid shape is always
// visible. Set to false to show only the lit tiers.
const SHOW_OUTLINE: bool = true;

// Cap on the pyramid height. A taller panel centers the pyramid
// vertically.
const MAX_ROWS: usize = 21;

// Energy lost per frame when the band level drops.
const DECAY: f64 = 0.08;

thread_local! {
    // Smoothed level per tier, held across frames.
    static ENERGY: Cell<[f64; TIERS.len()]> = const { Cell::new([0.0; TIERS.len()]) };
}

fn tier_char_width(t: &Tier) -> usize {
    2 * t.leds_w - 1
}

/// Width of one half: the tiers plus one spacer between adjacent tiers.
fn half_width() -> usize {
    TIERS.iter().map(tier_char_width).sum::<usize>() + TIERS.len() - 1
}

/// Tier `idx` (1-based) gets a height proportional to its index, so the
/// outermost fills the full panel and the innermost stays small but
/// still scales: rows=5 -> 1..5, rows=20 -> 4, 8, 12, 16, 20.
fn tier_height(idx: usize, n_tiers: usize, max_rows: usize) -> usize {
    if max_rows == 0 {
        return 0;
    }
    let h = ((idx * max_rows) as f64 / n_tiers as f64 + 0.5).floor() as usize;
    h.clamp(1, max_rows)
}

/// Top and bottom row (0-based, inclusive) of a vertically centered span
/// of height `h`.
fn top_bottom(h: usize, rows: usize) -> (i64, i64) {
    let mid = (rows as f64 - 1.0) / 2.0;
    let mut top = (mid - (h as f64 - 1.0) / 2.0 + 0.5).floor().max(0.0) as i64;
    let mut bottom = top + h as i64 - 1;
    if bottom > rows as i64 - 1 {
        bottom = rows as i64 - 1;
        top = bottom - h as i64 + 1;
    }
    (top, bottom)
}

/// Mean level across a band range (1-based, inclusive). Missing bands
/// count as 0.
fn range_level(bands: &[f32], lo: usize, hi: usize) -> f64 {
    let sum: f64 = (lo..=hi).map(|i| bands.get(i - 1).copied().unwrap_or(0.0) as f64).sum();
    sum / (hi - lo + 1) as f64
}

/// Snaps up to a rising level instantly and decays slowly otherwise.
fn smooth(energy: [f64; TIERS.len()], bands: &[f32]) -> [f64; TIERS.len()] {
    std::array::from_fn(|i| {
        let raw = range_level(bands, TIERS[i].band_lo, TIERS[i].band_hi);
        let prev = energy[i];
        if raw > prev { raw } else { raw.max(prev - DECAY) }
    })
}

/// Rows a tier occupies: its fixed outline and the lit span inside it.
struct TierRows {
    target: (i64, i64),
    lit: Option<(i64, i64)>,
}

impl TierRows {
    fn new(idx: usize, t: &Tier, energy: f64, n_rows: usize) -> Self {
        let target_h = tier_height(idx + 1, TIERS.len(), n_rows);
        // Map energy 0..1 onto height 0..target_h. The threshold acts as
        // a noise floor so quiet bands don't pin a row lit.
        let effective = (energy - t.threshold).max(0.0) / (1.0 - t.threshold).max(0.01);
        let lit_h = ((target_h as f64 * effective + 0.5).floor() as usize).min(target_h);
        TierRows {
            target: top_bottom(target_h, n_rows),
            lit: (lit_h > 0).then(|| top_bottom(lit_h, n_rows)),
        }
    }
}

fn led_row(t: &Tier, lit: bool) -> String {
    let (color, ch) = if lit { (t.color, LED_ON) } else { (t.dim, LED_OFF) };
    vec![format!("{color}{ch}"); t.leds_w].join(&format!("{RESET}{GAP}"))
}

/// One half of a line. The left half runs outer -> inner, the right half
/// inner -> outer.
fn half_line(row: i64, state: &[TierRows], left: bool) -> String {
    let order: Vec<usize> = if left {
        (0..TIERS.len()).rev().collect()
    } else {
        (0..TIERS.len()).collect()
    };
    let parts: Vec<String> = order
        .into_iter()
        .map(|i| {
            let (t, s) = (&TIERS[i], &state[i]);
            let in_target = (s.target.0..=s.target.1).contains(&row);
            let in_lit = s.lit.is_some_and(|(top, bottom)| (top..=bottom).contains(&row));
            if in_target && in_lit {
                led_row(t, true)
            } else if in_target && SHOW_OUTLINE {
                led_row(t, false)
            } else {
                " ".repeat(tier_char_width(t))
            }
        })
        .collect();
    parts.join(" ") + RESET
}

/// Draws one frame and returns the new tier energy. Returns an empty
/// string and leaves the energy unchanged if the panel is too small.
fn render(bands: &[f32], rows: usize, cols: usize, energy: [f64; TIERS.len()]) -> (String, [f64; TIERS.len()]) {
    let line_w = 2 * half_width() + 3;
    if cols < line_w || rows < 1 {
        return (String::new(), energy);
    }
    let n_rows = rows.min(MAX_ROWS);
    let energy = smooth(energy, bands);
    let state: Vec<TierRows> = TIERS
        .iter()
        .enumerate()
        .map(|(i, t)| TierRows::new(i, t, energy[i], n_rows))
        .collect();

    // Center the fixed-size meter in both directions inside the panel.
    let pad_left = " ".repeat((cols - line_w) / 2);
    let pad_right = " ".repeat(cols - line_w - (cols - line_w) / 2);
    let mut lines = vec![String::new(); (rows - n_rows) / 2];
    lines.extend((0..n_rows as i64).map(|row| {
        format!(
            "{pad_left}{} {DIVIDER} {}{pad_right}",
            half_line(row, &state, true),
            half_line(row, &state, false)
        )
    }));
    (lines.join("\n"), energy)
}

fn handle(method: &str, _: &Value) -> Reply {
    if method == "vis.init" {
        ENERGY.set([0.0; TIERS.len()]);
    }
    Ok(Value::Null)
}

fn draw(f: &Frame) -> Vec<u8> {
    let (text, energy) = render(&f.bands, f.rows, f.cols, ENERGY.get());
    ENERGY.set(energy);
    text.into_bytes()
}

plugin!(handle, draw);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tier_heights_scale_with_the_panel() {
        let heights = |rows| (1..=5).map(|i| tier_height(i, 5, rows)).collect::<Vec<_>>();
        assert_eq!(heights(5), [1, 2, 3, 4, 5]);
        assert_eq!(heights(20), [4, 8, 12, 16, 20]);
    }

    #[test]
    fn panel_too_narrow_draws_nothing() {
        let (text, energy) = render(&[1.0; 10], 5, 60, [0.3; 5]);
        assert_eq!(text, "");
        assert_eq!(energy, [0.3; 5]);
        assert_ne!(render(&[1.0; 10], 5, 61, [0.0; 5]).0, "");
    }

    #[test]
    fn capped_pyramid_is_centered_vertically() {
        let (text, _) = render(&[0.5; 10], 44, 80, [0.0; 5]);
        let lines: Vec<&str> = text.split('\n').collect();
        let top = (44 - MAX_ROWS) / 2;
        assert_eq!(lines.len(), top + MAX_ROWS);
        assert!(lines[..top].iter().all(|s| s.is_empty()));
        assert!(!lines[top].is_empty());
    }

    #[test]
    fn small_panel_has_no_top_padding() {
        let (text, _) = render(&[0.5; 10], 5, 80, [0.0; 5]);
        assert!(text.split('\n').all(|s| !s.is_empty()));
    }

    #[test]
    fn energy_snaps_up_and_decays() {
        let up = smooth([0.0; 5], &[0.9; 10]);
        assert_eq!(up, [0.9f32 as f64; 5]);
        let down = smooth(up, &[0.0; 10]);
        assert!((down[0] - (0.9f32 as f64 - DECAY)).abs() < 1e-12);
    }
}
