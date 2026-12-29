//! Bitmap font for the EXP readout in the Classic MapleStory status bar.
//!
//! Extracted from 1368x800 client screenshots (no DPI/compositor scaling). Each row is a
//! bitmask whose low `width` bits are used: the leftmost pixel is bit `width - 1`, so the
//! binary literals read left to right like the glyph itself. Rows run top to bottom.

/// Height in pixels of every glyph in this font.
pub const GLYPH_HEIGHT: usize = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Glyph {
    pub ch: char,
    pub width: u8,
    pub rows: [u8; GLYPH_HEIGHT],
}

// Keeps one row per line, so the glyphs stay readable.
#[rustfmt::skip]
pub const EXP_GLYPHS: &[Glyph] = &[
    Glyph {
        ch: '0',
        width: 5,
        rows: [
            0b01110,
            0b10001,
            0b10001,
            0b10001,
            0b10001,
            0b10001,
            0b01110,
        ],
    },
    Glyph {
        ch: '1',
        width: 2,
        rows: [
            0b01,
            0b11,
            0b01,
            0b01,
            0b01,
            0b01,
            0b01,
        ],
    },
    Glyph {
        ch: '2',
        width: 5,
        rows: [
            0b01110,
            0b10001,
            0b00001,
            0b00010,
            0b00100,
            0b01000,
            0b11111,
        ],
    },
    Glyph {
        ch: '3',
        width: 5,
        rows: [
            0b01110,
            0b10001,
            0b00001,
            0b00110,
            0b00001,
            0b10001,
            0b01110,
        ],
    },
    Glyph {
        ch: '4',
        width: 5,
        rows: [
            0b00010,
            0b00110,
            0b01010,
            0b10010,
            0b11111,
            0b00010,
            0b00010,
        ],
    },
    Glyph {
        ch: '5',
        width: 5,
        rows: [
            0b11111,
            0b10000,
            0b10000,
            0b01110,
            0b00001,
            0b10001,
            0b01110,
        ],
    },
    Glyph {
        ch: '6',
        width: 5,
        rows: [
            0b01110,
            0b10001,
            0b10000,
            0b11110,
            0b10001,
            0b10001,
            0b01110,
        ],
    },
    Glyph {
        ch: '7',
        width: 5,
        rows: [
            0b11111,
            0b00001,
            0b00001,
            0b00001,
            0b00010,
            0b00100,
            0b00100,
        ],
    },
    Glyph {
        ch: '8',
        width: 5,
        rows: [
            0b01110,
            0b10001,
            0b10001,
            0b01110,
            0b10001,
            0b10001,
            0b01110,
        ],
    },
    Glyph {
        ch: '9',
        width: 5,
        rows: [
            0b01110,
            0b10001,
            0b10001,
            0b01111,
            0b00001,
            0b10001,
            0b01110,
        ],
    },
    Glyph {
        ch: ',',
        width: 2,
        rows: [
            0b00,
            0b00,
            0b00,
            0b00,
            0b00,
            0b01,
            0b10,
        ],
    },
    Glyph {
        ch: '.',
        width: 1,
        rows: [
            0b0,
            0b0,
            0b0,
            0b0,
            0b0,
            0b0,
            0b1,
        ],
    },
    Glyph {
        ch: '[',
        width: 2,
        rows: [
            0b11,
            0b10,
            0b10,
            0b10,
            0b10,
            0b10,
            0b11,
        ],
    },
    Glyph {
        ch: ']',
        width: 2,
        rows: [
            0b11,
            0b01,
            0b01,
            0b01,
            0b01,
            0b01,
            0b11,
        ],
    },
    Glyph {
        ch: '%',
        width: 7,
        rows: [
            0b0100001,
            0b1010010,
            0b0100100,
            0b0001000,
            0b0010010,
            0b0100101,
            0b1000010,
        ],
    },
];
