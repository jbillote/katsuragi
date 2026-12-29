//! Bitmap font for the level number in the Classic MapleStory status bar.
//!
//! Extracted from 1368x800 client screenshots (no DPI/compositor scaling). Same bit layout
//! as `exp_font`: each row uses its low `width` bits, the leftmost pixel is bit
//! `width - 1`, and rows run top to bottom.
//!
//! Glyph pixels are pure white (#ffffff) drawn on orange tiles with a darker orange
//! outline, so threshold on white only (every channel > 235).

use super::exp_font::{GLYPH_HEIGHT, Glyph};

// Keeps one row per line, so the glyphs stay readable.
#[rustfmt::skip]
pub const LEVEL_GLYPHS: &[Glyph] = &[
    Glyph {
        ch: '0',
        width: 7,
        rows: [
            0b0111110,
            0b1100011,
            0b1100011,
            0b1100011,
            0b1100011,
            0b1100011,
            0b0111110,
        ],
    },
    Glyph {
        ch: '1',
        width: 3,
        rows: [
            0b011,
            0b111,
            0b011,
            0b011,
            0b011,
            0b011,
            0b011,
        ],
    },
    Glyph {
        ch: '2',
        width: 7,
        rows: [
            0b0111110,
            0b1100011,
            0b0000011,
            0b0011110,
            0b0110000,
            0b1100000,
            0b1111111,
        ],
    },
    Glyph {
        ch: '3',
        width: 7,
        rows: [
            0b0111110,
            0b1100011,
            0b0000011,
            0b0011110,
            0b0000011,
            0b1100011,
            0b0111110,
        ],
    },
    Glyph {
        ch: '4',
        width: 7,
        rows: [
            0b0001110,
            0b0011110,
            0b0110110,
            0b1100110,
            0b1111111,
            0b0000110,
            0b0000110,
        ],
    },
    Glyph {
        ch: '5',
        width: 7,
        rows: [
            0b1111111,
            0b1100000,
            0b1100000,
            0b0111110,
            0b0000011,
            0b1100011,
            0b0111110,
        ],
    },
    Glyph {
        ch: '6',
        width: 7,
        rows: [
            0b0111110,
            0b1100011,
            0b1100000,
            0b1111110,
            0b1100011,
            0b1100011,
            0b0111110,
        ],
    },
    Glyph {
        ch: '7',
        width: 7,
        rows: [
            0b1111111,
            0b0000011,
            0b0000110,
            0b0001100,
            0b0001100,
            0b0011000,
            0b0011000,
        ],
    },
    Glyph {
        ch: '8',
        width: 7,
        rows: [
            0b0111110,
            0b1100011,
            0b1100011,
            0b0111110,
            0b1100011,
            0b1100011,
            0b0111110,
        ],
    },
    Glyph {
        ch: '9',
        width: 7,
        rows: [
            0b0111110,
            0b1100011,
            0b1100011,
            0b0111111,
            0b0000011,
            0b1100011,
            0b0111110,
        ],
    },
];

// Every glyph uses the shared 7-row height.
const _: () = assert!(GLYPH_HEIGHT == 7);
