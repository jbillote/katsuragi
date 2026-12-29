//! Reads numbers from MapleStory's status bar.
//!
//! The status bar is drawn with fixed bitmap fonts at a fixed size, so digits
//! are compared with known glyphs pixel by pixel. General OCR misreads text this
//! small.

use crate::PreviewFrame;
use crate::exp_font::{EXP_GLYPHS, GLYPH_HEIGHT, Glyph};
use crate::level_font::LEVEL_GLYPHS;

/// The white pixels of the "EXP." label, which every other position is relative to.
const EXP_LABEL: [&str; 9] = [
    "######.##..###.######",
    "##.....###.##..##..##",
    "##......####...##...#",
    "##.......###...##..##",
    "#####....###...######",
    "##......####...##....",
    "##......##.##..##....",
    "##.....##..##..##..##",
    "#########...##.##..##",
];

/// Whether the glyph has ink at this position. Anything outside it is blank.
fn has_ink(glyph: &Glyph, x: usize, y: usize) -> bool {
    let width = usize::from(glyph.width);
    x < width && glyph.rows[y] >> (width - 1 - x) & 1 == 1
}

// Positions relative to the top left of the EXP label.
/// Where the EXP text starts, just past the label.
const EXP_TEXT_X: usize = 22;
const EXP_TEXT_Y: usize = 2;
/// Room for the EXP text. It ends earlier, at the "[" before the percentage.
const EXP_TEXT_WIDTH: usize = 100;
/// The level's area starts this far left of the label, past the "LV." label.
const LEVEL_LEFT: usize = 402;
const LEVEL_WIDTH: usize = 44;
const LEVEL_Y: usize = 9;

/// Reads the level and EXP, or `None` if either can't be read with confidence.
pub(crate) fn read_level_and_exp(frame: &PreviewFrame) -> Option<(u32, u64)> {
    let pixels = Pixels::new(frame)?;
    let (x, y) = find_exp_label(&pixels)?;
    let level = read_level(&pixels, x.checked_sub(LEVEL_LEFT)?, y + LEVEL_Y)?;
    let exp = read_exp_text(&pixels, x + EXP_TEXT_X, y + EXP_TEXT_Y)?;
    Some((level, exp))
}

struct Pixels<'a> {
    width: usize,
    height: usize,
    /// Bytes per row, which can include padding after the last pixel.
    stride: usize,
    bgra: &'a [u8],
}

impl<'a> Pixels<'a> {
    fn new(frame: &'a PreviewFrame) -> Option<Self> {
        let (width, height) = (frame.width as usize, frame.height as usize);
        let stride = frame.bgra.len().checked_div(height)?;
        (stride >= width * 4).then_some(Self {
            width,
            height,
            stride,
            bgra: &frame.bgra,
        })
    }

    /// The pixel's blue, green and red. Anything outside the frame is black.
    fn bgr(&self, x: usize, y: usize) -> [u8; 3] {
        if x >= self.width || y >= self.height {
            return [0; 3];
        }
        let i = y * self.stride + x * 4;
        [self.bgra[i], self.bgra[i + 1], self.bgra[i + 2]]
    }

    fn is_white(&self, x: usize, y: usize) -> bool {
        self.bgr(x, y).iter().all(|&channel| channel >= 230)
    }

    /// Whether this is the green of the brackets around the EXP percentage.
    fn is_bracket(&self, x: usize, y: usize) -> bool {
        let [b, g, r] = self.bgr(x, y);
        g >= 180 && b <= 100 && (100..=200).contains(&r)
    }

    /// Whether this is part of the orange tile behind a level digit.
    fn is_level_tile(&self, x: usize, y: usize) -> bool {
        let [b, g, r] = self.bgr(x, y);
        r >= 180 && (80..=160).contains(&g) && b <= 60
    }
}

fn find_exp_label(pixels: &Pixels) -> Option<(usize, usize)> {
    let max_x = pixels.width.checked_sub(EXP_LABEL[0].len())?;
    let max_y = pixels.height.checked_sub(EXP_LABEL.len())?;
    // The status bar is at the bottom of the window, so search upwards.
    (0..=max_y)
        .rev()
        .flat_map(|y| (0..=max_x).map(move |x| (x, y)))
        .find(|&(x, y)| {
            EXP_LABEL.iter().enumerate().all(|(dy, row)| {
                row.bytes()
                    .enumerate()
                    .all(|(dx, p)| pixels.is_white(x + dx, y + dy) == (p == b'#'))
            })
        })
}

/// Reads text like "5,751 [0.69%]", up to the bracket.
fn read_exp_text(pixels: &Pixels, left: usize, top: usize) -> Option<u64> {
    let rows = top..top + GLYPH_HEIGHT;
    let end =
        (left..left + EXP_TEXT_WIDTH).find(|&x| rows.clone().any(|y| pixels.is_bracket(x, y)))?;
    let mut digits = Vec::new();
    for (start, end) in runs(left, end, |x| rows.clone().any(|y| pixels.is_white(x, y))) {
        // Commas only touch the bottom of the line.
        let is_comma = (top..top + 4).all(|y| (start..end).all(|x| !pixels.is_white(x, y)));
        if !is_comma {
            digits.push(match_digit(pixels, start, end, top, EXP_GLYPHS)?);
        }
    }
    to_number(&digits)
}

/// Reads the level, which has each digit on an orange tile of its own.
fn read_level(pixels: &Pixels, left: usize, top: usize) -> Option<u32> {
    let rows = top..top + GLYPH_HEIGHT;
    let mut digits = Vec::new();
    // A digit's stroke can cover the full height of a column, so white counts as tile.
    for (start, end) in runs(left, left + LEVEL_WIDTH, |x| {
        rows.clone()
            .any(|y| pixels.is_level_tile(x, y) || pixels.is_white(x, y))
    }) {
        let is_ink = |x: &usize| rows.clone().any(|y| pixels.is_white(*x, y));
        let first = (start..end).find(is_ink)?;
        let last = (start..end).rev().find(is_ink)?;
        digits.push(match_digit(pixels, first, last + 1, top, LEVEL_GLYPHS)?);
    }
    to_number(&digits)?.try_into().ok()
}

/// Splits `left..right` into the ranges of neighboring columns that pass `filled`.
fn runs(left: usize, right: usize, filled: impl Fn(usize) -> bool) -> Vec<(usize, usize)> {
    let mut runs = Vec::new();
    let mut start = None;
    for x in left..=right {
        match (x < right && filled(x), start) {
            (true, None) => start = Some(x),
            (false, Some(from)) => {
                runs.push((from, x));
                start = None;
            }
            _ => {}
        }
    }
    runs
}

/// Finds the digit whose glyph is closest to the white pixels in the columns
/// `start..end`. A glyph that doesn't match exactly is only accepted if it is
/// much closer than every other one. Glyphs that aren't digits are ignored.
fn match_digit(
    pixels: &Pixels,
    start: usize,
    end: usize,
    top: usize,
    glyphs: &[Glyph],
) -> Option<u64> {
    let mut candidates: Vec<(usize, u32)> = glyphs
        .iter()
        .filter_map(|glyph| Some((glyph.ch.to_digit(10)?, glyph)))
        .map(|(digit, glyph)| {
            let width = usize::from(glyph.width).max(end - start);
            let differences = (0..GLYPH_HEIGHT)
                .flat_map(|dy| (0..width).map(move |dx| (dx, dy)))
                .filter(|&(dx, dy)| {
                    let ink = start + dx < end && pixels.is_white(start + dx, top + dy);
                    ink != has_ink(glyph, dx, dy)
                })
                .count();
            (differences, digit)
        })
        .collect();
    candidates.sort_unstable();

    let [(best, digit), (second, _), ..] = candidates[..] else {
        return None;
    };
    (best * 3 <= second && best <= 5).then_some(digit.into())
}

fn to_number(digits: &[u64]) -> Option<u64> {
    if digits.is_empty() {
        return None;
    }
    digits
        .iter()
        .try_fold(0u64, |n, digit| n.checked_mul(10)?.checked_add(*digit))
}
