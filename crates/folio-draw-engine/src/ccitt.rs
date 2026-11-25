//! CCITT fax coding as TIFF uses it (D10-11): Modified Huffman (compression 2), T.4 Group 3
//! one- and two-dimensional (compression 3) and T.6 Group 4 (compression 4). Decodes to packed
//! 1-bit rows, most significant bit first, a set bit for black.

use std::collections::HashMap;

const WHITE: &[(u16, &str)] = &[
    (0, "00110101"), (1, "000111"), (2, "0111"), (3, "1000"), (4, "1011"), (5, "1100"), (6, "1110"), (7, "1111"),
    (8, "10011"), (9, "10100"), (10, "00111"), (11, "01000"), (12, "001000"), (13, "000011"), (14, "110100"), (15, "110101"),
    (16, "101010"), (17, "101011"), (18, "0100111"), (19, "0001100"), (20, "0001000"), (21, "0010111"), (22, "0000011"), (23, "0000100"),
    (24, "0101000"), (25, "0101011"), (26, "0010011"), (27, "0100100"), (28, "0011000"), (29, "00000010"), (30, "00000011"), (31, "00011010"),
    (32, "00011011"), (33, "00010010"), (34, "00010011"), (35, "00010100"), (36, "00010101"), (37, "00010110"), (38, "00010111"), (39, "00101000"),
    (40, "00101001"), (41, "00101010"), (42, "00101011"), (43, "00101100"), (44, "00101101"), (45, "00000100"), (46, "00000101"), (47, "00001010"),
    (48, "00001011"), (49, "01010010"), (50, "01010011"), (51, "01010100"), (52, "01010101"), (53, "00100100"), (54, "00100101"), (55, "01011000"),
    (56, "01011001"), (57, "01011010"), (58, "01011011"), (59, "01001010"), (60, "01001011"), (61, "00110010"), (62, "00110011"), (63, "00110100"),
    (64, "11011"), (128, "10010"), (192, "010111"), (256, "0110111"), (320, "00110110"), (384, "00110111"), (448, "01100100"), (512, "01100101"),
    (576, "01101000"), (640, "01100111"), (704, "011001100"), (768, "011001101"), (832, "011010010"), (896, "011010011"), (960, "011010100"), (1024, "011010101"),
    (1088, "011010110"), (1152, "011010111"), (1216, "011011000"), (1280, "011011001"), (1344, "011011010"), (1408, "011011011"), (1472, "010011000"), (1536, "010011001"),
    (1600, "010011010"), (1664, "011000"), (1728, "010011011"),
];

const BLACK: &[(u16, &str)] = &[
    (0, "0000110111"), (1, "010"), (2, "11"), (3, "10"), (4, "011"), (5, "0011"), (6, "0010"), (7, "00011"),
    (8, "000101"), (9, "000100"), (10, "0000100"), (11, "0000101"), (12, "0000111"), (13, "00000100"), (14, "00000111"), (15, "000011000"),
    (16, "0000010111"), (17, "0000011000"), (18, "0000001000"), (19, "00001100111"), (20, "00001101000"), (21, "00001101100"), (22, "00000110111"), (23, "00000101000"),
    (24, "00000010111"), (25, "00000011000"), (26, "000011001010"), (27, "000011001011"), (28, "000011001100"), (29, "000011001101"), (30, "000001101000"), (31, "000001101001"),
    (32, "000001101010"), (33, "000001101011"), (34, "000011010010"), (35, "000011010011"), (36, "000011010100"), (37, "000011010101"), (38, "000011010110"), (39, "000011010111"),
    (40, "000001101100"), (41, "000001101101"), (42, "000011011010"), (43, "000011011011"), (44, "000001010100"), (45, "000001010101"), (46, "000001010110"), (47, "000001010111"),
    (48, "000001100100"), (49, "000001100101"), (50, "000001010010"), (51, "000001010011"), (52, "000000100100"), (53, "000000110111"), (54, "000000111000"), (55, "000000100111"),
    (56, "000000101000"), (57, "000001011000"), (58, "000001011001"), (59, "000000101011"), (60, "000000101100"), (61, "000001011010"), (62, "000001100110"), (63, "000001100111"),
    (64, "0000001111"), (128, "000011001000"), (192, "000011001001"), (256, "000001011011"), (320, "000000110011"), (384, "000000110100"), (448, "000000110101"), (512, "0000001101100"),
    (576, "0000001101101"), (640, "0000001001010"), (704, "0000001001011"), (768, "0000001001100"), (832, "0000001001101"), (896, "0000001110010"), (960, "0000001110011"), (1024, "0000001110100"),
    (1088, "0000001110101"), (1152, "0000001110110"), (1216, "0000001110111"), (1280, "0000001010010"), (1344, "0000001010011"), (1408, "0000001010100"), (1472, "0000001010101"), (1536, "0000001011010"),
    (1600, "0000001011011"), (1664, "0000001100100"), (1728, "0000001100101"),
];

/// Make-up codes both colours share.
const EXTENDED: &[(u16, &str)] = &[
    (1792, "00000001000"), (1856, "00000001100"), (1920, "00000001101"), (1984, "000000010010"), (2048, "000000010011"), (2112, "000000010100"), (2176, "000000010101"),
    (2240, "000000010110"), (2304, "000000010111"), (2368, "000000011100"), (2432, "000000011101"), (2496, "000000011110"), (2560, "000000011111"),
];

type Table = HashMap<(u8, u16), u16>;

fn table(codes: &[(u16, &str)]) -> Table {
    let mut t = HashMap::new();
    for (run, s) in codes.iter().chain(EXTENDED.iter()) {
        t.insert((s.len() as u8, u16::from_str_radix(s, 2).unwrap()), *run);
    }
    t
}

struct Bits<'a> {
    d: &'a [u8],
    pos: usize, // in bits
}

impl Bits<'_> {
    fn bit(&mut self) -> Option<u8> {
        let b = *self.d.get(self.pos / 8)?;
        let v = (b >> (7 - self.pos % 8)) & 1;
        self.pos += 1;
        Some(v)
    }
    fn align(&mut self) {
        self.pos = (self.pos + 7) / 8 * 8;
    }
    /// An end-of-line code (eleven zeros and a one, after any fill zeros), if one is next.
    fn eol(&mut self) -> bool {
        let start = self.pos;
        let mut zeros = 0;
        while let Some(b) = self.bit() {
            if b == 1 {
                if zeros >= 11 {
                    return true;
                }
                break;
            }
            zeros += 1;
        }
        self.pos = start;
        false
    }
}

/// One run length (make-up codes and the terminating code added up).
fn run(b: &mut Bits, t: &Table) -> Option<usize> {
    let mut total = 0usize;
    loop {
        let mut code = 0u16;
        let mut found = None;
        for len in 1..=13u8 {
            code = (code << 1) | b.bit()? as u16;
            if let Some(&r) = t.get(&(len, code)) {
                found = Some(r);
                break;
            }
        }
        let r = found? as usize;
        total += r;
        if r < 64 {
            return Some(total);
        }
    }
}

/// Changing elements of a one-dimensional row (positions where the colour flips, white first).
fn row_1d(b: &mut Bits, w: usize, wt: &Table, bt: &Table) -> Option<Vec<usize>> {
    let mut ch = vec![];
    let mut x = 0usize;
    let mut black = false;
    while x < w {
        let r = run(b, if black { bt } else { wt })?;
        x = (x + r).min(w);
        ch.push(x);
        black = !black;
    }
    Some(ch)
}

/// Changing elements of a two-dimensional row, coded against the row above.
fn row_2d(b: &mut Bits, w: usize, refl: &[usize], wt: &Table, bt: &Table) -> Option<Vec<usize>> {
    let mut r: Vec<usize> = refl.to_vec();
    r.extend_from_slice(&[w, w, w]);
    let mut cur = vec![];
    let mut a0: i64 = -1;
    let mut black = false;
    while a0 < w as i64 {
        // b1: the first change on the row above, right of a0, to the colour opposite a0's
        let want = if black { 1 } else { 0 };
        let mut i = 0;
        while i < r.len() && ((r[i] as i64) <= a0 || i % 2 != want) {
            i += 1;
        }
        let b1 = r.get(i).copied().unwrap_or(w);
        let b2 = r.get(i + 1).copied().unwrap_or(w);
        let m = if b.bit()? == 1 {
            0 // V0
        } else if b.bit()? == 1 {
            if b.bit()? == 1 { 1 } else { -1 } // VR1 011, VL1 010
        } else if b.bit()? == 1 {
            // 001: horizontal
            let start = a0.max(0) as usize;
            let r1 = run(b, if black { bt } else { wt })?;
            let r2 = run(b, if black { wt } else { bt })?;
            let a1 = (start + r1).min(w);
            let a2 = (a1 + r2).min(w);
            cur.push(a1);
            cur.push(a2);
            a0 = a2 as i64;
            continue;
        } else if b.bit()? == 1 {
            // 0001: pass
            a0 = b2 as i64;
            continue;
        } else if b.bit()? == 1 {
            if b.bit()? == 1 { 2 } else { -2 } // 000011, 000010
        } else if b.bit()? == 1 {
            if b.bit()? == 1 { 3 } else { -3 } // 0000011, 0000010
        } else {
            return None; // an end-of-line or an extension: this row is over
        };
        let a1 = (b1 as i64 + m).clamp(0, w as i64);
        if a1 < a0.max(0) {
            return None;
        }
        cur.push(a1 as usize);
        a0 = a1;
        black = !black;
    }
    Some(cur)
}

fn paint(out: &mut [u8], row: usize, stride: usize, w: usize, ch: &[usize]) {
    let line = &mut out[row * stride..(row + 1) * stride];
    let mut x = 0usize;
    let mut black = false;
    for &c in ch.iter().chain(std::iter::once(&w)) {
        let c = c.min(w);
        if black {
            for p in x..c {
                line[p / 8] |= 0x80 >> (p % 8);
            }
        }
        x = x.max(c);
        black = !black;
    }
}

/// Decode `h` rows of `w` pixels. `comp` is the TIFF compression (2, 3 or 4); `t4` the
/// T4Options tag (bit 0: two-dimensional rows). Returns packed rows and whether every row came
/// through (false: the data ran out or broke, and the rest is white).
pub fn decode(d: &[u8], w: usize, h: usize, comp: u32, t4: u32) -> (Vec<u8>, bool) {
    let stride = (w + 7) / 8;
    let mut out = vec![0u8; stride * h];
    let (wt, bt) = (table(WHITE), table(BLACK));
    let mut b = Bits { d, pos: 0 };
    let mut refl: Vec<usize> = vec![];
    for y in 0..h {
        let ch = match comp {
            2 => {
                let r = row_1d(&mut b, w, &wt, &bt);
                b.align();
                r
            }
            3 => {
                // any end-of-line codes (and the fill before them)
                while b.eol() {}
                if t4 & 1 == 1 {
                    if b.bit() == Some(1) { row_1d(&mut b, w, &wt, &bt) } else { row_2d(&mut b, w, &refl, &wt, &bt) }
                } else {
                    row_1d(&mut b, w, &wt, &bt)
                }
            }
            _ => row_2d(&mut b, w, &refl, &wt, &bt),
        };
        match ch {
            Some(ch) => {
                paint(&mut out, y, stride, w, &ch);
                refl = ch;
            }
            None => return (out, false),
        }
    }
    (out, true)
}
