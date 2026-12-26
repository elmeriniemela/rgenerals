//! Bink 1 movies (`.bik`), as TheVideoPlayer (BinkVideoPlayer) plays them: the
//! container's frame index and per-frame packets, the video decoder for revisions `f`
//! through `i` (YUV 4:2:0 planes, converted to RGBA), and the DCT audio decoder.
//! Ported from FFmpeg's `libavformat/bink.c`, `libavcodec/bink.c`, `binkdsp.c` and
//! `binkaudio.c` (LGPL-2.1+, see docs/NOTICE.md). Revision `b`, `k`, alpha planes and
//! RDFT audio are not used by stock movies and are refused.
use std::sync::{Arc, OnceLock};

mod tables;
use tables::*;

/// A parsed movie: its header, audio tracks and frame index over the file bytes.
pub struct Movie {
    pub width: u32,
    pub height: u32,
    /// Frames per second as a fraction (numerator, denominator).
    pub fps: (u32, u32),
    pub tracks: Vec<Track>,
    version: u8,
    /// Each frame's byte range in `data`.
    index: Vec<(usize, usize)>,
    data: Arc<[u8]>,
}

/// One audio track's format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Track {
    pub rate: u32,
    pub stereo: bool,
    pub dct: bool,
}

const AUDIO_STEREO: u16 = 0x2000;
const AUDIO_DCT: u16 = 0x1000;
const FLAG_ALPHA: u32 = 0x0010_0000;

fn u32_at(data: &[u8], at: usize) -> Result<u32, String> {
    data.get(at..at + 4)
        .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
        .ok_or_else(|| "bink: truncated header".into())
}

impl Movie {
    /// The demuxer's `read_header`.
    pub fn parse(data: Arc<[u8]>) -> Result<Movie, String> {
        if data.len() < 44 || &data[..3] != b"BIK" {
            return Err("bink: not a Bink 1 movie".into());
        }
        let version = data[3];
        if !(b'f'..=b'i').contains(&version) {
            return Err(format!(
                "bink: revision {} is not supported",
                version as char
            ));
        }
        let file_size = u32_at(&data, 4)? as usize + 8;
        let frames = u32_at(&data, 8)? as usize;
        let (width, height) = (u32_at(&data, 20)?, u32_at(&data, 24)?);
        let fps = (u32_at(&data, 28)?, u32_at(&data, 32)?);
        let flags = u32_at(&data, 36)?;
        let track_count = u32_at(&data, 40)? as usize;
        if frames == 0
            || frames > 1_000_000
            || width == 0
            || height == 0
            || fps.0 == 0
            || fps.1 == 0
        {
            return Err("bink: invalid header".into());
        }
        if flags & FLAG_ALPHA != 0 {
            return Err("bink: alpha planes are not supported".into());
        }
        let mut at = 44 + 4 * track_count;
        let mut tracks = Vec::new();
        for _ in 0..track_count {
            let b = data.get(at..at + 4).ok_or("bink: truncated header")?;
            let audio_flags = u16::from_le_bytes([b[2], b[3]]);
            tracks.push(Track {
                rate: u16::from_le_bytes([b[0], b[1]]) as u32,
                stereo: audio_flags & AUDIO_STEREO != 0,
                dct: audio_flags & AUDIO_DCT != 0,
            });
            at += 4;
        }
        at += 4 * track_count;
        let mut index = Vec::with_capacity(frames);
        let mut next = u32_at(&data, at)? as usize & !1;
        for i in 0..frames {
            let pos = next;
            next = if i == frames - 1 {
                file_size
            } else {
                u32_at(&data, at + 4 * (i + 1))? as usize & !1
            };
            if next <= pos || next > data.len() {
                return Err("bink: invalid frame index table".into());
            }
            index.push((pos, next));
        }
        Ok(Movie {
            width,
            height,
            fps,
            tracks,
            version,
            index,
            data,
        })
    }
    pub fn frames(&self) -> usize {
        self.index.len()
    }
    /// The demuxer's `read_packet` for one frame: each track's audio packet (empty
    /// when it has none) and the video packet.
    pub fn packet(&self, frame: usize) -> Result<(Vec<&[u8]>, &[u8]), String> {
        let (mut at, end) = self.index[frame];
        let mut audio = Vec::with_capacity(self.tracks.len());
        for _ in &self.tracks {
            let size = u32_at(&self.data, at)? as usize;
            if size > end - at - 4 {
                return Err("bink: audio packet larger than its frame".into());
            }
            let packet = &self.data[at + 4..at + 4 + size];
            audio.push(if size >= 4 { packet } else { &[][..] });
            at += 4 + size;
        }
        Ok((audio, &self.data[at..end]))
    }
}

/// FFmpeg's little-endian GetBitContext: bits are taken from each byte's least
/// significant end; reads past the end give zeros.
struct Bits<'a> {
    data: &'a [u8],
    pos: usize,
}

impl Bits<'_> {
    fn peek(&self, n: u32) -> u32 {
        let byte = self.pos >> 3;
        let mut word = 0u64;
        for i in 0..5 {
            word |= (*self.data.get(byte + i).unwrap_or(&0) as u64) << (8 * i);
        }
        ((word >> (self.pos & 7)) & ((1u64 << n) - 1)) as u32
    }
    fn read(&mut self, n: u32) -> u32 {
        let v = self.peek(n);
        self.pos += n as usize;
        v
    }
    fn bit(&mut self) -> bool {
        self.read(1) != 0
    }
    fn left(&self) -> isize {
        (self.data.len() * 8) as isize - self.pos as isize
    }
    fn align32(&mut self) {
        self.pos = (self.pos + 31) & !31;
    }
    /// `-get_bits1`: 0 or -1.
    fn sign(&mut self) -> i32 {
        -(self.read(1) as i32)
    }
}

/// The 16 static Bink VLCs as single-level lookup tables: (symbol, length) by the
/// next `bits` bits.
struct Vlc {
    bits: u32,
    table: Vec<(u8, u8)>,
}

fn vlcs() -> &'static [Vlc; 16] {
    static VLCS: OnceLock<[Vlc; 16]> = OnceLock::new();
    VLCS.get_or_init(|| {
        std::array::from_fn(|i| {
            let bits = BINK_TREE_LENS[i][15] as u32;
            let mut table = vec![(0, 0); 1 << bits];
            for sym in 0..16 {
                let len = BINK_TREE_LENS[i][sym] as u32;
                let code = BINK_TREE_BITS[i][sym] as usize;
                for fill in 0..1usize << (bits - len) {
                    table[code | fill << len] = (sym as u8, len as u8);
                }
            }
            Vlc { bits, table }
        })
    })
}

/// A Huffman tree: its VLC and the leaf-to-symbol mapping.
#[derive(Clone, Copy, Default)]
struct Tree {
    vlc: usize,
    syms: [u8; 16],
}

impl Tree {
    fn get(&self, gb: &mut Bits) -> i32 {
        let vlc = &vlcs()[self.vlc];
        let (sym, len) = vlc.table[gb.peek(vlc.bits) as usize];
        gb.pos += len as usize;
        self.syms[sym as usize] as i32
    }
    /// `read_tree`.
    fn read(gb: &mut Bits) -> Result<Tree, String> {
        if gb.left() < 4 {
            return Err("bink: truncated tree".into());
        }
        let mut tree = Tree {
            vlc: gb.read(4) as usize,
            syms: std::array::from_fn(|i| i as u8),
        };
        if tree.vlc == 0 {
            return Ok(tree);
        }
        if gb.bit() {
            let mut len = gb.read(3) as usize;
            let mut seen = [false; 16];
            for i in 0..=len {
                tree.syms[i] = gb.read(4) as u8;
                seen[tree.syms[i] as usize] = true;
            }
            for (i, seen) in seen.iter().enumerate() {
                if len >= 15 {
                    break;
                }
                if !seen {
                    len += 1;
                    tree.syms[len] = i as u8;
                }
            }
        } else {
            let len = gb.read(2);
            let mut input: [u8; 16] = std::array::from_fn(|i| i as u8);
            for i in 0..=len {
                let size = 1 << i;
                let mut out = [0u8; 16];
                for t in (0..16).step_by(size << 1) {
                    merge(gb, &mut out[t..t + 2 * size], &input[t..t + 2 * size], size);
                }
                input = out;
            }
            tree.syms = input;
        }
        Ok(tree)
    }
}

/// `merge`: two consecutive sorted halves interleaved by the read bits.
fn merge(gb: &mut Bits, dst: &mut [u8], src: &[u8], size: usize) {
    let (mut a, mut b, mut d) = (0, size, 0);
    let (mut left1, mut left2) = (size, size);
    loop {
        if !gb.bit() {
            dst[d] = src[a];
            a += 1;
            left1 -= 1;
        } else {
            dst[d] = src[b];
            b += 1;
            left2 -= 1;
        }
        d += 1;
        if left1 == 0 || left2 == 0 {
            break;
        }
    }
    for _ in 0..left1 {
        dst[d] = src[a];
        (a, d) = (a + 1, d + 1);
    }
    for _ in 0..left2 {
        dst[d] = src[b];
        (b, d) = (b + 1, d + 1);
    }
}

const BLOCK_TYPES: usize = 0;
const SUB_BLOCK_TYPES: usize = 1;
const COLORS: usize = 2;
const PATTERN: usize = 3;
const X_OFF: usize = 4;
const Y_OFF: usize = 5;
const INTRA_DC: usize = 6;
const INTER_DC: usize = 7;
const RUN: usize = 8;

const SKIP_BLOCK: i32 = 0;
const SCALED_BLOCK: i32 = 1;
const MOTION_BLOCK: i32 = 2;
const RUN_BLOCK: i32 = 3;
const RESIDUE_BLOCK: i32 = 4;
const INTRA_BLOCK: i32 = 5;
const FILL_BLOCK: i32 = 6;
const INTER_BLOCK: i32 = 7;
const PATTERN_BLOCK: i32 = 8;
const RAW_BLOCK: i32 = 9;

const RLE_LENS: [usize; 4] = [4, 8, 12, 32];
const DC_START_BITS: u32 = 11;

/// One data type's decoded values (`Bundle`): `dec` is the write position (`None`
/// once a zero count ends the plane's values), `ptr` the read position.
#[derive(Default)]
struct Bundle {
    len: u32,
    tree: Tree,
    data: Vec<i32>,
    dec: Option<usize>,
    ptr: usize,
}

impl Bundle {
    /// `CHECK_READ_VAL`: the count of values to decode now, if any.
    fn count(&mut self, gb: &mut Bits) -> Option<usize> {
        let dec = self.dec?;
        if dec > self.ptr {
            return None;
        }
        let t = gb.read(self.len) as usize;
        if t == 0 {
            self.dec = None;
            return None;
        }
        Some(t)
    }
    fn room(&self, t: usize) -> Result<(usize, usize), String> {
        let dec = self.dec.unwrap();
        if dec + t > self.data.len() {
            return Err("bink: too many bundle values".into());
        }
        Ok((dec, dec + t))
    }
    fn next(&mut self) -> i32 {
        let v = self.data[self.ptr];
        self.ptr += 1;
        v
    }
}

/// A decoded plane, padded to whole 16x16 blocks.
#[derive(Clone, Default)]
struct Plane {
    data: Vec<u8>,
    stride: usize,
}

/// The video decoder's state (`BinkContext`): the current and previous frames and the
/// bundles.
pub struct Video {
    width: usize,
    height: usize,
    version: u8,
    planes: [Plane; 3],
    last: [Plane; 3],
    bundles: [Bundle; 9],
    col_high: [Tree; 16],
    col_lastval: i32,
}

impl Video {
    pub fn new(movie: &Movie) -> Video {
        let (width, height) = (movie.width as usize, movie.height as usize);
        let plane = |chroma: bool| {
            let shift = 3 + chroma as usize;
            let bw = (width + (1 << shift) - 1) >> shift;
            let bh = (height + (1 << shift) - 1) >> shift;
            let stride = bw.div_ceil(2) * 16;
            Plane {
                data: vec![0; stride * bh.div_ceil(2) * 16],
                stride,
            }
        };
        let planes = [plane(false), plane(true), plane(true)];
        let blocks = width.div_ceil(8) * height.div_ceil(8);
        Video {
            width,
            height,
            version: movie.version,
            last: planes.clone(),
            planes,
            bundles: std::array::from_fn(|_| Bundle {
                data: vec![0; blocks * 64],
                ..Bundle::default()
            }),
            col_high: [Tree::default(); 16],
            col_lastval: 0,
        }
    }
    /// The decoded frame's Y, U and V planes: (bytes, stride, width, height).
    pub fn plane(&self, i: usize) -> (&[u8], usize, usize, usize) {
        let p = &self.planes[i];
        let shift = (i > 0) as usize;
        (&p.data, p.stride, self.width >> shift, self.height >> shift)
    }
    /// The frame as RGBA bytes (BT.601, video range).
    pub fn rgba(&self, out: &mut Vec<u8>) {
        out.clear();
        out.reserve(self.width * self.height * 4);
        let [y, u, v] = &self.planes;
        for row in 0..self.height {
            for col in 0..self.width {
                let l = 1.164 * (y.data[row * y.stride + col] as f32 - 16.0);
                let c = (row / 2) * u.stride + col / 2;
                let (cb, cr) = (u.data[c] as f32 - 128.0, v.data[c] as f32 - 128.0);
                let clamp = |x: f32| x.round().clamp(0.0, 255.0) as u8;
                out.extend_from_slice(&[
                    clamp(l + 1.596 * cr),
                    clamp(l - 0.813 * cr - 0.391 * cb),
                    clamp(l + 2.018 * cb),
                    255,
                ]);
            }
        }
    }
    /// `decode_frame`: decodes one video packet into a new frame.
    pub fn decode(&mut self, packet: &[u8]) -> Result<(), String> {
        std::mem::swap(&mut self.planes, &mut self.last);
        let mut gb = Bits {
            data: packet,
            pos: 32,
        };
        let bits = packet.len() * 8;
        for plane in 0..3 {
            // Revision `h` and later store V before U.
            let index = if plane == 0 || self.version < b'h' {
                plane
            } else {
                plane ^ 3
            };
            self.decode_plane(&mut gb, index, plane > 0)?;
            if gb.pos >= bits {
                break;
            }
        }
        Ok(())
    }
    /// `init_lengths`.
    fn init_lengths(&mut self, width: usize, bw: usize) {
        let width = width.div_ceil(8) * 8;
        let log = |x: usize| x.ilog2() + 1;
        let b = &mut self.bundles;
        b[BLOCK_TYPES].len = log((width >> 3) + 511);
        b[SUB_BLOCK_TYPES].len = log((width >> 4) + 511);
        b[COLORS].len = log(bw * 64 + 511);
        for i in [INTRA_DC, INTER_DC, X_OFF, Y_OFF] {
            b[i].len = log((width >> 3) + 511);
        }
        b[PATTERN].len = log((bw << 3) + 511);
        b[RUN].len = log(bw * 48 + 511);
    }
    /// `read_bundle` for every data type.
    fn read_bundles(&mut self, gb: &mut Bits) -> Result<(), String> {
        for i in 0..9 {
            if i == COLORS {
                for t in 0..16 {
                    self.col_high[t] = Tree::read(gb)?;
                }
                self.col_lastval = 0;
            }
            if i != INTRA_DC && i != INTER_DC {
                self.bundles[i].tree = Tree::read(gb)?;
            }
            let b = &mut self.bundles[i];
            (b.dec, b.ptr) = (Some(0), 0);
        }
        Ok(())
    }
    /// `read_block_types` and `read_runs` (`types`: values 12.. repeat the last).
    fn read_symbols(&mut self, gb: &mut Bits, which: usize, types: bool) -> Result<(), String> {
        let b = &mut self.bundles[which];
        let Some(t) = b.count(gb) else { return Ok(()) };
        let (mut dec, end) = b.room(t)?;
        if gb.left() < 1 {
            return Err("bink: truncated bundle".into());
        }
        if gb.bit() {
            let v = gb.read(4) as i32;
            b.data[dec..end].fill(v);
            dec = end;
        } else {
            let mut last = 0;
            while dec < end {
                let v = b.tree.get(gb);
                if !types || v < 12 {
                    last = v;
                    b.data[dec] = v;
                    dec += 1;
                } else {
                    let run = RLE_LENS[v as usize - 12];
                    if end - dec < run {
                        return Err("bink: block type run out of bounds".into());
                    }
                    b.data[dec..dec + run].fill(last);
                    dec += run;
                }
            }
        }
        b.dec = Some(dec);
        Ok(())
    }
    /// `read_motion_values`.
    fn read_motion(&mut self, gb: &mut Bits, which: usize) -> Result<(), String> {
        let b = &mut self.bundles[which];
        let Some(t) = b.count(gb) else { return Ok(()) };
        let (mut dec, end) = b.room(t)?;
        if gb.left() < 1 {
            return Err("bink: truncated bundle".into());
        }
        let signed = |gb: &mut Bits, v: i32| {
            if v != 0 {
                let sign = gb.sign();
                (v ^ sign) - sign
            } else {
                0
            }
        };
        if gb.bit() {
            let v = gb.read(4) as i32;
            let v = signed(gb, v);
            b.data[dec..end].fill(v);
            dec = end;
        } else {
            while dec < end {
                let v = b.tree.get(gb);
                b.data[dec] = signed(gb, v);
                dec += 1;
            }
        }
        b.dec = Some(dec);
        Ok(())
    }
    /// `read_patterns`.
    fn read_patterns(&mut self, gb: &mut Bits) -> Result<(), String> {
        let b = &mut self.bundles[PATTERN];
        let Some(t) = b.count(gb) else { return Ok(()) };
        let (mut dec, end) = b.room(t)?;
        while dec < end {
            if gb.left() < 2 {
                return Err("bink: truncated patterns".into());
            }
            let low = b.tree.get(gb);
            b.data[dec] = low | b.tree.get(gb) << 4;
            dec += 1;
        }
        b.dec = Some(dec);
        Ok(())
    }
    /// `read_colors` (revision `i` and later keep the byte as is).
    fn read_colors(&mut self, gb: &mut Bits, version_i: bool) -> Result<(), String> {
        let Some(t) = self.bundles[COLORS].count(gb) else {
            return Ok(());
        };
        let (mut dec, end) = self.bundles[COLORS].room(t)?;
        if gb.left() < 1 {
            return Err("bink: truncated colors".into());
        }
        let fill = gb.bit();
        while dec < end {
            if !fill && gb.left() < 2 {
                return Err("bink: truncated colors".into());
            }
            self.col_lastval = self.col_high[self.col_lastval as usize].get(gb);
            let mut v = self.col_lastval << 4 | self.bundles[COLORS].tree.get(gb);
            if !version_i {
                let sign = (v as u8 as i8 as i32) >> 7;
                v = (((v & 0x7F) ^ sign) - sign + 0x80) & 0xFF;
            }
            if fill {
                self.bundles[COLORS].data[dec..end].fill(v);
                dec = end;
            } else {
                self.bundles[COLORS].data[dec] = v;
                dec += 1;
            }
        }
        self.bundles[COLORS].dec = Some(dec);
        Ok(())
    }
    /// `read_dcs`.
    fn read_dcs(&mut self, gb: &mut Bits, which: usize, has_sign: bool) -> Result<(), String> {
        let b = &mut self.bundles[which];
        let Some(len) = b.count(gb) else {
            return Ok(());
        };
        let mut dec = b.dec.unwrap();
        let start = DC_START_BITS - has_sign as u32;
        if gb.left() < start as isize {
            return Err("bink: truncated DC values".into());
        }
        let mut v = gb.read(start) as i32;
        if v != 0 && has_sign {
            let sign = gb.sign();
            v = (v ^ sign) - sign;
        }
        if dec + len > b.data.len() {
            return Err("bink: too many DC values".into());
        }
        b.data[dec] = v;
        dec += 1;
        let len = len - 1;
        for i in (0..len).step_by(8) {
            let len2 = (len - i).min(8);
            let bsize = gb.read(4);
            for _ in 0..len2 {
                if bsize != 0 {
                    let mut v2 = gb.read(bsize) as i32;
                    if v2 != 0 {
                        let sign = gb.sign();
                        v2 = (v2 ^ sign) - sign;
                    }
                    v += v2;
                    if !(-32768..=32767).contains(&v) {
                        return Err("bink: DC value out of bounds".into());
                    }
                }
                b.data[dec] = v;
                dec += 1;
            }
        }
        b.dec = Some(dec);
        Ok(())
    }
    fn value(&mut self, which: usize) -> i32 {
        self.bundles[which].next()
    }
    /// `bink_put_pixels`: the 8x8 block at the motion offset in the previous frame.
    fn put_motion(
        &mut self,
        index: usize,
        x: usize,
        y: usize,
        ref_end: usize,
    ) -> Result<(), String> {
        let xoff = self.value(X_OFF) as isize;
        let yoff = self.value(Y_OFF) as isize;
        let stride = self.planes[index].stride;
        let at = (y * stride + x) as isize + xoff + yoff * stride as isize;
        if at < 0 || at as usize > ref_end {
            return Err("bink: motion copy out of bounds".into());
        }
        let (dst, src) = (&mut self.planes[index].data, &self.last[index].data);
        for r in 0..8 {
            let d = (y + r) * stride + x;
            let s = at as usize + r * stride;
            dst[d..d + 8].copy_from_slice(&src[s..s + 8]);
        }
        Ok(())
    }
    /// The DCT coefficients of an intra or inter block, unquantized.
    fn dct_block(
        &mut self,
        gb: &mut Bits,
        dc: usize,
        quant: &[[u32; 64]; 16],
    ) -> Result<[i32; 64], String> {
        let mut block = [0i32; 64];
        block[0] = self.value(dc);
        let mut coef_idx = [0usize; 64];
        let (q, count) = read_dct_coeffs(gb, &mut block, &mut coef_idx)?;
        let quant = &quant[q];
        let unq = |v: i32, q: u32| ((v as u32).wrapping_mul(q) as i32) >> 11;
        block[0] = unq(block[0], quant[0]);
        for &idx in &coef_idx[..count] {
            let s = BINK_SCAN[idx] as usize;
            block[s] = unq(block[s], quant[idx]);
        }
        Ok(block)
    }
    /// The colors of a run block in `pattern` order, into `out(position, color)`.
    fn run_block(&mut self, gb: &mut Bits, mut out: impl FnMut(usize, u8)) -> Result<(), String> {
        let scan = &BINK_PATTERNS[gb.read(4) as usize];
        let (mut i, mut s) = (0, 0);
        loop {
            let run = self.value(RUN) as usize + 1;
            i += run;
            if i > 64 {
                return Err("bink: run out of bounds".into());
            }
            if gb.bit() {
                let v = self.value(COLORS) as u8;
                for _ in 0..run {
                    out(scan[s] as usize, v);
                    s += 1;
                }
            } else {
                for _ in 0..run {
                    out(scan[s] as usize, self.value(COLORS) as u8);
                    s += 1;
                }
            }
            if i >= 63 {
                break;
            }
        }
        if i == 63 {
            out(scan[s] as usize, self.value(COLORS) as u8);
        }
        Ok(())
    }
    /// `bink_decode_plane`.
    fn decode_plane(&mut self, gb: &mut Bits, index: usize, chroma: bool) -> Result<(), String> {
        let shift = 3 + chroma as usize;
        let bw = (self.width + (1 << shift) - 1) >> shift;
        let bh = (self.height + (1 << shift) - 1) >> shift;
        let width = self.width >> chroma as usize;
        let version_i = self.version >= b'i';
        self.init_lengths(width.max(8), bw);
        self.read_bundles(gb)?;
        let stride = self.planes[index].stride;
        let ref_end = (bw - 1 + stride * (bh - 1)) * 8;
        for by in 0..bh {
            self.read_symbols(gb, BLOCK_TYPES, true)?;
            self.read_symbols(gb, SUB_BLOCK_TYPES, true)?;
            self.read_colors(gb, version_i)?;
            self.read_patterns(gb)?;
            self.read_motion(gb, X_OFF)?;
            self.read_motion(gb, Y_OFF)?;
            self.read_dcs(gb, INTRA_DC, false)?;
            self.read_dcs(gb, INTER_DC, true)?;
            self.read_symbols(gb, RUN, false)?;
            let y = by * 8;
            let mut bx = 0;
            while bx < bw {
                let x = bx * 8;
                let dst = y * stride + x;
                let blk = self.value(BLOCK_TYPES);
                // A 16x16 block's other quarters were decoded with it.
                if (by & 1 != 0 || bx & 1 != 0) && blk == SCALED_BLOCK {
                    bx += 2;
                    continue;
                }
                match blk {
                    SKIP_BLOCK => {
                        let (d, s) = (&mut self.planes[index].data, &self.last[index].data);
                        for r in 0..8 {
                            let o = dst + r * stride;
                            d[o..o + 8].copy_from_slice(&s[o..o + 8]);
                        }
                    }
                    SCALED_BLOCK => {
                        let sub = self.value(SUB_BLOCK_TYPES);
                        let mut ublock = [0u8; 64];
                        match sub {
                            RUN_BLOCK => {
                                if gb.left() < 4 {
                                    return Err("bink: truncated run block".into());
                                }
                                self.run_block(gb, |p, v| ublock[p] = v)?;
                            }
                            INTRA_BLOCK => {
                                let block = self.dct_block(gb, INTRA_DC, &BINK_INTRA_QUANT)?;
                                idct_put(&mut ublock, 0, 8, block);
                            }
                            FILL_BLOCK => {
                                let v = self.value(COLORS) as u8;
                                let d = &mut self.planes[index].data;
                                for r in 0..16 {
                                    d[dst + r * stride..dst + r * stride + 16].fill(v);
                                }
                            }
                            PATTERN_BLOCK => {
                                let col = [self.value(COLORS) as u8, self.value(COLORS) as u8];
                                for j in 0..8 {
                                    let mut v = self.value(PATTERN);
                                    for i in 0..8 {
                                        ublock[i + j * 8] = col[(v & 1) as usize];
                                        v >>= 1;
                                    }
                                }
                            }
                            RAW_BLOCK => {
                                for p in ublock.iter_mut() {
                                    *p = self.value(COLORS) as u8;
                                }
                            }
                            _ => return Err(format!("bink: bad 16x16 block type {sub}")),
                        }
                        if sub != FILL_BLOCK {
                            let d = &mut self.planes[index].data;
                            for j in 0..16 {
                                for i in 0..16 {
                                    d[dst + j * stride + i] = ublock[(j / 2) * 8 + i / 2];
                                }
                            }
                        }
                        bx += 1;
                    }
                    MOTION_BLOCK => self.put_motion(index, x, y, ref_end)?,
                    RUN_BLOCK => {
                        // The runs always cover all 64 positions.
                        let mut ublock = [0u8; 64];
                        self.run_block(gb, |p, v| ublock[p] = v)?;
                        let d = &mut self.planes[index].data;
                        for (p, v) in ublock.into_iter().enumerate() {
                            d[dst + (p >> 3) * stride + (p & 7)] = v;
                        }
                    }
                    RESIDUE_BLOCK => {
                        self.put_motion(index, x, y, ref_end)?;
                        let mut block = [0i32; 64];
                        let masks = gb.read(7) as i32;
                        read_residue(gb, &mut block, masks);
                        let d = &mut self.planes[index].data;
                        for j in 0..8 {
                            for i in 0..8 {
                                let p = &mut d[dst + j * stride + i];
                                *p = (*p as i32 + block[j * 8 + i] as i16 as i32) as u8;
                            }
                        }
                    }
                    INTRA_BLOCK => {
                        let block = self.dct_block(gb, INTRA_DC, &BINK_INTRA_QUANT)?;
                        idct_put(&mut self.planes[index].data, dst, stride, block);
                    }
                    FILL_BLOCK => {
                        let v = self.value(COLORS) as u8;
                        let d = &mut self.planes[index].data;
                        for r in 0..8 {
                            d[dst + r * stride..dst + r * stride + 8].fill(v);
                        }
                    }
                    INTER_BLOCK => {
                        self.put_motion(index, x, y, ref_end)?;
                        let block = self.dct_block(gb, INTER_DC, &BINK_INTER_QUANT)?;
                        idct_add(&mut self.planes[index].data, dst, stride, block);
                    }
                    PATTERN_BLOCK => {
                        let col = [self.value(COLORS) as u8, self.value(COLORS) as u8];
                        for i in 0..8 {
                            let mut v = self.value(PATTERN);
                            for j in 0..8 {
                                self.planes[index].data[dst + i * stride + j] =
                                    col[(v & 1) as usize];
                                v >>= 1;
                            }
                        }
                    }
                    RAW_BLOCK => {
                        for i in 0..8 {
                            for j in 0..8 {
                                let v = self.value(COLORS) as u8;
                                self.planes[index].data[dst + i * stride + j] = v;
                            }
                        }
                    }
                    _ => return Err(format!("bink: bad block type {blk}")),
                }
                bx += 1;
            }
        }
        gb.align32();
        Ok(())
    }
}

/// `read_dct_coeffs`: the coefficients (in scan order positions) and quantizer index;
/// returns (quantizer, coefficient count).
fn read_dct_coeffs(
    gb: &mut Bits,
    block: &mut [i32; 64],
    coef_idx: &mut [usize; 64],
) -> Result<(usize, usize), String> {
    if gb.left() < 4 {
        return Err("bink: truncated DCT block".into());
    }
    let mut coef_list = [0i32; 128];
    let mut mode_list = [0i32; 128];
    let (mut list_start, mut list_end) = (64usize, 64usize);
    for (c, m) in [(4, 0), (24, 0), (44, 0), (1, 3), (2, 3), (3, 3)] {
        coef_list[list_end] = c;
        mode_list[list_end] = m;
        list_end += 1;
    }
    let mut count = 0;
    let value = |gb: &mut Bits, bits: i32| {
        if bits == 0 {
            1 - ((gb.read(1) as i32) << 1)
        } else {
            let t = gb.read(bits as u32) as i32 | 1 << bits;
            let sign = gb.sign();
            (t ^ sign) - sign
        }
    };
    let mut bits = gb.read(4) as i32 - 1;
    while bits >= 0 {
        let mut pos = list_start;
        while pos < list_end {
            if (mode_list[pos] | coef_list[pos]) == 0 || !gb.bit() {
                pos += 1;
                continue;
            }
            let mut ccoef = coef_list[pos];
            let mode = mode_list[pos];
            match mode {
                0 | 2 => {
                    if mode == 0 {
                        coef_list[pos] = ccoef + 4;
                        mode_list[pos] = 1;
                    } else {
                        coef_list[pos] = 0;
                        mode_list[pos] = 0;
                        pos += 1;
                    }
                    for _ in 0..4 {
                        if gb.bit() {
                            list_start -= 1;
                            coef_list[list_start] = ccoef;
                            mode_list[list_start] = 3;
                        } else {
                            block[BINK_SCAN[ccoef as usize] as usize] = value(gb, bits);
                            coef_idx[count] = ccoef as usize;
                            count += 1;
                        }
                        ccoef += 1;
                    }
                }
                1 => {
                    mode_list[pos] = 2;
                    for _ in 0..3 {
                        ccoef += 4;
                        coef_list[list_end] = ccoef;
                        mode_list[list_end] = 2;
                        list_end += 1;
                    }
                }
                _ => {
                    block[BINK_SCAN[ccoef as usize] as usize] = value(gb, bits);
                    coef_idx[count] = ccoef as usize;
                    count += 1;
                    coef_list[pos] = 0;
                    mode_list[pos] = 0;
                    pos += 1;
                }
            }
        }
        bits -= 1;
    }
    Ok((gb.read(4) as usize, count))
}

/// `read_residue`: up to `masks_count` + 1 bit-plane refinements of the residue.
fn read_residue(gb: &mut Bits, block: &mut [i32; 64], mut masks_count: i32) {
    let mut coef_list = [0i32; 128];
    let mut mode_list = [0i32; 128];
    let (mut list_start, mut list_end) = (64usize, 64usize);
    for (c, m) in [(4, 0), (24, 0), (44, 0), (0, 2)] {
        coef_list[list_end] = c;
        mode_list[list_end] = m;
        list_end += 1;
    }
    let mut nz = [0usize; 64];
    let mut nz_count = 0;
    let mut mask = 1i32 << gb.read(3);
    while mask != 0 {
        for &n in &nz[..nz_count] {
            if !gb.bit() {
                continue;
            }
            if block[n] < 0 {
                block[n] -= mask;
            } else {
                block[n] += mask;
            }
            masks_count -= 1;
            if masks_count < 0 {
                return;
            }
        }
        let mut pos = list_start;
        while pos < list_end {
            if (coef_list[pos] | mode_list[pos]) == 0 || !gb.bit() {
                pos += 1;
                continue;
            }
            let mut ccoef = coef_list[pos];
            let mode = mode_list[pos];
            match mode {
                0 | 2 => {
                    if mode == 0 {
                        coef_list[pos] = ccoef + 4;
                        mode_list[pos] = 1;
                    } else {
                        coef_list[pos] = 0;
                        mode_list[pos] = 0;
                        pos += 1;
                    }
                    for _ in 0..4 {
                        if gb.bit() {
                            list_start -= 1;
                            coef_list[list_start] = ccoef;
                            mode_list[list_start] = 3;
                        } else {
                            let s = BINK_SCAN[ccoef as usize] as usize;
                            nz[nz_count] = s;
                            nz_count += 1;
                            let sign = gb.sign();
                            block[s] = (mask ^ sign) - sign;
                            masks_count -= 1;
                            if masks_count < 0 {
                                return;
                            }
                        }
                        ccoef += 1;
                    }
                }
                1 => {
                    mode_list[pos] = 2;
                    for _ in 0..3 {
                        ccoef += 4;
                        coef_list[list_end] = ccoef;
                        mode_list[list_end] = 2;
                        list_end += 1;
                    }
                }
                _ => {
                    let s = BINK_SCAN[ccoef as usize] as usize;
                    nz[nz_count] = s;
                    nz_count += 1;
                    let sign = gb.sign();
                    block[s] = (mask ^ sign) - sign;
                    coef_list[pos] = 0;
                    mode_list[pos] = 0;
                    pos += 1;
                    masks_count -= 1;
                    if masks_count < 0 {
                        return;
                    }
                }
            }
        }
        mask >>= 1;
    }
}

const A1: i32 = 2896;
const A2: i32 = 2217;
const A3: i32 = 3784;
const A4: i32 = -5352;

fn mul(x: i32, y: i32) -> i32 {
    ((x as u32).wrapping_mul(y as u32) as i32) >> 11
}

/// `IDCT_TRANSFORM` over eight values `s` (stride-free), giving eight outputs.
fn idct8(s: [i32; 8]) -> [i32; 8] {
    let a0 = s[0].wrapping_add(s[4]);
    let a1 = s[0].wrapping_sub(s[4]);
    let a2 = s[2].wrapping_add(s[6]);
    let a3 = mul(A1, s[2].wrapping_sub(s[6]));
    let a4 = s[5].wrapping_add(s[3]);
    let a5 = s[5].wrapping_sub(s[3]);
    let a6 = s[1].wrapping_add(s[7]);
    let a7 = s[1].wrapping_sub(s[7]);
    let b0 = a4.wrapping_add(a6);
    let b1 = mul(A3, a5.wrapping_add(a7));
    let b2 = mul(A4, a5).wrapping_sub(b0).wrapping_add(b1);
    let b3 = mul(A1, a6.wrapping_sub(a4)).wrapping_sub(b2);
    let b4 = mul(A2, a7).wrapping_add(b3).wrapping_sub(b1);
    [
        a0.wrapping_add(a2).wrapping_add(b0),
        a1.wrapping_add(a3).wrapping_sub(a2).wrapping_add(b2),
        a1.wrapping_sub(a3).wrapping_add(a2).wrapping_add(b3),
        a0.wrapping_sub(a2).wrapping_sub(b4),
        a0.wrapping_sub(a2).wrapping_add(b4),
        a1.wrapping_sub(a3).wrapping_add(a2).wrapping_sub(b3),
        a1.wrapping_add(a3).wrapping_sub(a2).wrapping_sub(b2),
        a0.wrapping_add(a2).wrapping_sub(b0),
    ]
}

/// The column pass (`bink_idct_col`) then the rows with `MUNGE_ROW`.
fn idct(block: [i32; 64]) -> [i32; 64] {
    let mut temp = [0i32; 64];
    for i in 0..8 {
        let col: [i32; 8] = std::array::from_fn(|k| block[i + 8 * k]);
        let out = if col[1..].iter().all(|&v| v == 0) {
            [col[0]; 8]
        } else {
            idct8(col)
        };
        for k in 0..8 {
            temp[i + 8 * k] = out[k];
        }
    }
    let mut out = [0i32; 64];
    for i in 0..8 {
        let row = idct8(std::array::from_fn(|k| temp[8 * i + k]));
        for k in 0..8 {
            out[8 * i + k] = row[k].wrapping_add(0x7F) >> 8;
        }
    }
    out
}

/// `bink_idct_put_c`: the results are stored truncated to bytes.
fn idct_put(dst: &mut [u8], at: usize, stride: usize, block: [i32; 64]) {
    let out = idct(block);
    for i in 0..8 {
        for k in 0..8 {
            dst[at + i * stride + k] = out[8 * i + k] as u8;
        }
    }
}

/// `bink_idct_add_c`: added to the motion-compensated pixels, wrapping.
fn idct_add(dst: &mut [u8], at: usize, stride: usize, block: [i32; 64]) {
    let out = idct(block);
    for i in 0..8 {
        for k in 0..8 {
            let p = &mut dst[at + i * stride + k];
            *p = (*p as i32).wrapping_add(out[8 * i + k]) as u8;
        }
    }
}

/// `ff_wma_critical_freqs`: the band edges in Hz.
const CRITICAL_FREQS: [u32; 25] = [
    100, 200, 300, 400, 510, 630, 770, 920, 1080, 1270, 1480, 1720, 2000, 2320, 2700, 3150, 3700,
    4400, 5300, 6400, 7700, 9500, 12000, 15500, 24500,
];
const RLE_LENGTHS: [usize; 16] = [2, 3, 4, 5, 6, 8, 9, 10, 11, 12, 13, 14, 15, 16, 32, 64];

/// The DCT audio decoder (`BinkAudioContext`, AV_CODEC_ID_BINKAUDIO_DCT).
pub struct Audio {
    pub channels: usize,
    pub rate: u32,
    frame_len: usize,
    overlap_len: usize,
    bands: Vec<usize>,
    quant_table: [f32; 96],
    root: f32,
    previous: [Vec<f32>; 2],
    first: bool,
    fft: Fft,
}

impl Audio {
    // Movie audio is presentation only, so host libm is fine here.
    #[allow(clippy::disallowed_methods)]
    pub fn new(track: &Track) -> Result<Audio, String> {
        if !track.dct {
            return Err("bink: RDFT audio is not supported".into());
        }
        let rate = track.rate;
        let bits = if rate < 22050 {
            9
        } else if rate < 44100 {
            10
        } else {
            11
        };
        let frame_len = 1usize << bits;
        let overlap_len = frame_len / 16;
        let half = (rate as u64).div_ceil(2) as u32;
        let root = frame_len as f32 / ((frame_len as f32).sqrt() * 32768.0);
        let quant_table = std::array::from_fn(|i| (i as f32 * 0.152_891_65_f32).exp() * root);
        let mut num_bands = 1;
        while num_bands < 25 && half > CRITICAL_FREQS[num_bands - 1] {
            num_bands += 1;
        }
        let mut bands = vec![2usize];
        for f in &CRITICAL_FREQS[..num_bands - 1] {
            bands.push((*f as usize * frame_len / half as usize) & !1);
        }
        bands.push(frame_len);
        Ok(Audio {
            channels: 1 + track.stereo as usize,
            rate,
            frame_len,
            overlap_len,
            bands,
            quant_table,
            root,
            previous: [vec![0.0; overlap_len], vec![0.0; overlap_len]],
            first: true,
            fft: Fft::new(2 * frame_len),
        })
    }
    /// One audio packet's blocks, appended to `out` as interleaved samples in -1..1.
    pub fn decode(&mut self, packet: &[u8], out: &mut Vec<f32>) -> Result<(), String> {
        if packet.len() < 4 {
            return Err("bink: audio packet too small".into());
        }
        let mut gb = Bits {
            data: packet,
            pos: 32,
        };
        loop {
            self.decode_block(&mut gb, out)?;
            gb.align32();
            if gb.left() <= 0 {
                return Ok(());
            }
        }
    }
    fn float(gb: &mut Bits) -> f32 {
        let power = gb.read(5) as i32;
        let f = gb.read(23) as f32 * 2f32.powi(power - 23);
        if gb.bit() { -f } else { f }
    }
    /// `decode_block` for the DCT variant.
    fn decode_block(&mut self, gb: &mut Bits, out: &mut Vec<f32>) -> Result<(), String> {
        gb.read(2);
        let mut samples: [Vec<f32>; 2] = [Vec::new(), Vec::new()];
        for channel in samples.iter_mut().take(self.channels) {
            let mut coeffs = vec![0f32; self.frame_len];
            if gb.left() < 58 {
                return Err("bink: truncated audio block".into());
            }
            coeffs[0] = Self::float(gb) * self.root;
            coeffs[1] = Self::float(gb) * self.root;
            let num_bands = self.bands.len() - 1;
            if gb.left() < num_bands as isize * 8 {
                return Err("bink: truncated audio block".into());
            }
            let quant: Vec<f32> = (0..num_bands)
                .map(|_| self.quant_table[(gb.read(8) as usize).min(95)])
                .collect();
            let (mut k, mut q) = (0, quant[0]);
            let mut i = 2;
            while i < self.frame_len {
                let j = if gb.bit() {
                    i + RLE_LENGTHS[gb.read(4) as usize] * 8
                } else {
                    i + 8
                };
                let j = j.min(self.frame_len);
                let width = gb.read(4);
                if width == 0 {
                    i = j;
                    while self.bands[k] < i {
                        q = quant[k];
                        k += 1;
                    }
                } else {
                    while i < j {
                        if self.bands[k] == i {
                            q = quant[k];
                            k += 1;
                        }
                        let coeff = gb.read(width);
                        if coeff != 0 {
                            let v = q * coeff as f32;
                            coeffs[i] = if gb.bit() { -v } else { v };
                        }
                        i += 1;
                    }
                }
            }
            // `coeffs[0] /= 0.5`, then av_tx's DCT-III halves the first term.
            *channel = self.fft.dct3(&coeffs, 2.0 / self.frame_len as f32);
        }
        let count = self.overlap_len * self.channels;
        let tail = self.frame_len - self.overlap_len;
        for (ch, (s, previous)) in samples.iter_mut().zip(&mut self.previous).enumerate() {
            if ch >= self.channels {
                break;
            }
            if !self.first {
                // The original's cross-fade weights step by the channel count.
                for (i, (v, p)) in s
                    .iter_mut()
                    .zip(previous.iter())
                    .take(self.overlap_len)
                    .enumerate()
                {
                    let j = ch + i * self.channels;
                    *v = (p * (count - j) as f32 + *v * j as f32) / count as f32;
                }
            }
            previous.copy_from_slice(&s[tail..]);
        }
        self.first = false;
        for i in 0..self.frame_len - self.overlap_len {
            for s in &samples[..self.channels] {
                out.push(s[i]);
            }
        }
        Ok(())
    }
}

/// A radix-2 complex FFT used for the audio's DCT-III.
struct Fft {
    n: usize,
    twiddles: Vec<(f32, f32)>,
    /// `e^{i pi m / n}` for the DCT's n/2 inputs.
    pre: Vec<(f32, f32)>,
}

// Presentation only (movie audio), so host libm is fine here.
#[allow(clippy::disallowed_methods)]
impl Fft {
    fn new(n: usize) -> Fft {
        let turn = |k: usize, of: usize| {
            let a = 2.0 * std::f64::consts::PI * k as f64 / of as f64;
            (a.cos() as f32, a.sin() as f32)
        };
        Fft {
            n,
            twiddles: (0..n / 2).map(|k| turn(k, n)).collect(),
            pre: (0..n / 2).map(|k| turn(k, 2 * n)).collect(),
        }
    }
    /// In place, `X[k] = sum x[n] e^{+2 pi i n k / N}`.
    fn transform(&self, re: &mut [f32], im: &mut [f32]) {
        let n = self.n;
        let mut j = 0;
        for i in 1..n {
            let mut bit = n >> 1;
            while j & bit != 0 {
                j ^= bit;
                bit >>= 1;
            }
            j |= bit;
            if i < j {
                re.swap(i, j);
                im.swap(i, j);
            }
        }
        let mut len = 2;
        while len <= n {
            let step = n / len;
            for start in (0..n).step_by(len) {
                for k in 0..len / 2 {
                    let (c, s) = self.twiddles[k * step];
                    let (a, b) = (start + k, start + k + len / 2);
                    let (xr, xi) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c);
                    (re[b], im[b]) = (re[a] - xr, im[a] - xi);
                    (re[a], im[a]) = (re[a] + xr, im[a] + xi);
                }
            }
            len <<= 1;
        }
    }
    /// `y[k] = scale * sum_n x[n] cos(pi n (2k + 1) / (2N))` for the N = n/2 inputs.
    fn dct3(&self, x: &[f32], scale: f32) -> Vec<f32> {
        let n = x.len();
        let mut re = vec![0f32; self.n];
        let mut im = vec![0f32; self.n];
        for (i, (&v, &(c, s))) in x.iter().zip(&self.pre).enumerate() {
            re[i] = v * c;
            im[i] = v * s;
        }
        self.transform(&mut re, &mut im);
        re[..n].iter().map(|v| v * scale).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bits_are_read_from_the_low_end_of_each_byte() {
        let mut gb = Bits {
            data: &[0b1010_0110, 0xFF],
            pos: 0,
        };
        assert_eq!(gb.read(1), 0);
        assert_eq!(gb.read(3), 0b011);
        assert_eq!(gb.read(6), 0b11_1010);
        assert_eq!(gb.left(), 6);
        gb.align32();
        assert_eq!((gb.read(8), gb.left()), (0, -24));
    }

    #[test]
    fn a_dc_only_block_fills_with_its_rounded_mean() {
        let mut block = [0i32; 64];
        block[0] = 1000;
        let mut out = [0u8; 64];
        idct_put(&mut out, 0, 8, block);
        // (1000 + 0x7F) >> 8 in every pixel; adding wraps bytes.
        assert!(out.iter().all(|&p| p == 4));
        let mut base = [254u8; 64];
        idct_add(&mut base, 0, 8, block);
        assert!(base.iter().all(|&p| p == 2));
    }

    #[test]
    fn tree_zero_keeps_symbols_and_a_listed_tree_fills_the_rest_in_order() {
        let mut gb = Bits { data: &[0], pos: 0 };
        let tree = Tree::read(&mut gb).unwrap();
        assert_eq!(tree.syms, std::array::from_fn(|i| i as u8));
        // VLC 1, listed: len 1 (two symbols), 5 then 3.
        let bits: u64 = 1 | 1 << 4 | 1 << 5 | 5 << 8 | 3 << 12;
        let bytes = bits.to_le_bytes();
        let mut gb = Bits {
            data: &bytes,
            pos: 0,
        };
        let tree = Tree::read(&mut gb).unwrap();
        assert_eq!(tree.vlc, 1);
        assert_eq!(&tree.syms[..5], &[5, 3, 0, 1, 2]);
        assert_eq!(gb.pos, 16);
    }

    #[test]
    #[allow(clippy::disallowed_methods)]
    fn the_dct3_matches_its_definition() {
        let x: Vec<f32> = (0..16).map(|i| ((i * 7) % 5) as f32 - 2.0).collect();
        let y = Fft::new(32).dct3(&x, 0.5);
        for (k, v) in y.iter().enumerate() {
            let want: f64 = x
                .iter()
                .enumerate()
                .map(|(n, &xn)| {
                    xn as f64 * (std::f64::consts::PI * n as f64 * (2 * k + 1) as f64 / 32.0).cos()
                })
                .sum::<f64>()
                * 0.5;
            assert!((*v as f64 - want).abs() < 1e-4, "{k}: {v} vs {want}");
        }
    }
}
