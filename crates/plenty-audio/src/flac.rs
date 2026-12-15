//! FLAC, our own encoder (lossless, about half a WAV for speech): blocks of 4096 frames, each channel the cheapest of
//! a constant, the fixed predictors of order 0 to 4 with Rice-coded leftovers (partitioned up to order 8), or the
//! samples as they are; stereo as left and right, left and side, side and right or mid and side, whichever is
//! smallest. The header carries the MD5 of the sound. A file cut short (the app closed mid-recording) still plays to
//! its last whole block: its header says "length unknown" until [`SoundWriter::finish`].

use std::io::{Seek, SeekFrom, Write};

use md5::{Digest, Md5};

use crate::{AudioError, SoundWriter};

/// Frames in a block.
pub const BLOCK: usize = 4096;
const MAX_PARTITION_ORDER: u32 = 8;

/// FLAC's CRC-8 (polynomial 0x07) of a frame header.
pub fn crc8(b: &[u8]) -> u8 {
    let mut c: u8 = 0;
    for &x in b {
        c ^= x;
        for _ in 0..8 {
            c = if c & 0x80 != 0 {
                (c << 1) ^ 0x07
            } else {
                c << 1
            };
        }
    }
    c
}

/// FLAC's CRC-16 (polynomial 0x8005) of a whole frame.
pub fn crc16(b: &[u8]) -> u16 {
    let mut c: u16 = 0;
    for &x in b {
        c ^= u16::from(x) << 8;
        for _ in 0..8 {
            c = if c & 0x8000 != 0 {
                (c << 1) ^ 0x8005
            } else {
                c << 1
            };
        }
    }
    c
}

/// Bits written most significant first.
#[derive(Default)]
struct Bits {
    out: Vec<u8>,
    acc: u64,
    n: u32,
}

impl Bits {
    fn put(&mut self, value: u64, bits: u32) {
        if bits == 0 {
            return;
        }
        // at most 32 bits at a time keeps the accumulator from overflowing
        if bits > 32 {
            self.put(value >> 32, bits - 32);
            self.put(value & 0xFFFF_FFFF, 32);
            return;
        }
        let mask = if bits == 64 {
            u64::MAX
        } else {
            (1u64 << bits) - 1
        };
        self.acc = (self.acc << bits) | (value & mask);
        self.n += bits;
        while self.n >= 8 {
            self.n -= 8;
            self.out.push((self.acc >> self.n) as u8);
        }
        self.acc &= (1u64 << self.n) - 1;
    }

    fn signed(&mut self, value: i64, bits: u32) {
        self.put(value as u64, bits);
    }

    fn unary(&mut self, q: u64) {
        let mut q = q;
        while q >= 32 {
            self.put(0, 32);
            q -= 32;
        }
        self.put(1, q as u32 + 1);
    }

    fn align(&mut self) {
        if self.n > 0 {
            let pad = 8 - self.n;
            self.put(0, pad);
        }
    }
}

fn zig(v: i64) -> u64 {
    ((v << 1) ^ (v >> 63)) as u64
}

/// The leftovers after the fixed predictor of `order`.
fn residual(x: &[i64], order: usize) -> Vec<i64> {
    let mut r = Vec::with_capacity(x.len().saturating_sub(order));
    for i in order..x.len() {
        let g = |k: usize| x.get(i - k).copied().unwrap_or(0);
        let p = match order {
            0 => 0,
            1 => g(1),
            2 => 2 * g(1) - g(2),
            3 => 3 * g(1) - 3 * g(2) + g(3),
            _ => 4 * g(1) - 6 * g(2) + 4 * g(3) - g(4),
        };
        r.push(g(0) - p);
    }
    r
}

/// The best Rice parameter for these leftovers and what it costs.
fn rice_best(r: &[i64]) -> (u32, u64) {
    if r.is_empty() {
        return (0, 0);
    }
    let sum: u64 = r.iter().map(|&v| zig(v)).sum();
    let mean = sum / r.len() as u64;
    let guess = if mean == 0 {
        0
    } else {
        63 - mean.leading_zeros()
    };
    let mut best = (0, u64::MAX);
    for k in guess.saturating_sub(1)..=(guess + 1).min(30) {
        let bits: u64 = r.iter().map(|&v| (zig(v) >> k) + 1 + u64::from(k)).sum();
        if bits < best.1 {
            best = (k, bits);
        }
    }
    best
}

/// How the leftovers are coded: the partition order, each partition's parameter, the bits, and whether 5-bit
/// parameters are needed.
struct Plan {
    order: u32,
    params: Vec<u32>,
    bits: u64,
    wide: bool,
}

fn plan(r: &[i64], n: usize, pred: usize) -> Plan {
    let mut best: Option<Plan> = None;
    for p in 0..=MAX_PARTITION_ORDER {
        let parts = 1usize << p;
        if !n.is_multiple_of(parts) || n / parts <= pred {
            break;
        }
        let mut params = Vec::with_capacity(parts);
        let mut bits = 0u64;
        let mut at = 0usize;
        for i in 0..parts {
            let count = n / parts - if i == 0 { pred } else { 0 };
            let slice = r.get(at..at + count).unwrap_or(&[]);
            let (k, b) = rice_best(slice);
            params.push(k);
            bits += b;
            at += count;
        }
        let wide = params.iter().any(|&k| k > 14);
        bits += 2 + 4 + parts as u64 * if wide { 5 } else { 4 };
        if best.as_ref().is_none_or(|b| bits < b.bits) {
            best = Some(Plan {
                order: p,
                params,
                bits,
                wide,
            });
        }
    }
    best.unwrap_or(Plan {
        order: 0,
        params: vec![0],
        bits: u64::MAX,
        wide: false,
    })
}

/// The cheapest way to code one channel: (bits, kind) where kind is constant, verbatim or a fixed order.
#[derive(Clone, Copy)]
enum Kind {
    Constant,
    Verbatim,
    Fixed(usize),
}

fn choose(x: &[i64], bps: u32) -> (u64, Kind) {
    let n = x.len();
    let header = 8u64;
    if x.windows(2).all(|w| w.first() == w.get(1)) {
        return (header + u64::from(bps), Kind::Constant);
    }
    let mut best = (header + n as u64 * u64::from(bps), Kind::Verbatim);
    for order in 0..=4usize {
        if n <= order {
            break;
        }
        let r = residual(x, order);
        let p = plan(&r, n, order);
        let bits = header + order as u64 * u64::from(bps) + p.bits;
        if bits < best.0 {
            best = (bits, Kind::Fixed(order));
        }
    }
    best
}

fn subframe(w: &mut Bits, x: &[i64], bps: u32, kind: Kind) {
    let n = x.len();
    match kind {
        Kind::Constant => {
            w.put(0, 8); // pad, type 000000, no wasted bits
            w.signed(x.first().copied().unwrap_or(0), bps);
        }
        Kind::Verbatim => {
            w.put(0b0000_0010, 8);
            for &v in x {
                w.signed(v, bps);
            }
        }
        Kind::Fixed(order) => {
            w.put(((0b001000 | order as u64) << 1) & 0x7E, 8);
            for &v in x.iter().take(order) {
                w.signed(v, bps);
            }
            let r = residual(x, order);
            let p = plan(&r, n, order);
            w.put(u64::from(p.wide), 2);
            w.put(u64::from(p.order), 4);
            let mut at = 0;
            let parts = 1usize << p.order;
            for (i, &k) in p.params.iter().enumerate() {
                w.put(u64::from(k), if p.wide { 5 } else { 4 });
                let count = n / parts - if i == 0 { order } else { 0 };
                for &v in r.get(at..at + count).unwrap_or(&[]) {
                    let u = zig(v);
                    w.unary(u >> k);
                    w.put(u & ((1u64 << k) - 1), k);
                }
                at += count;
            }
        }
    }
}

fn rate_code(rate: u32) -> u64 {
    match rate {
        88_200 => 1,
        176_400 => 2,
        192_000 => 3,
        8_000 => 4,
        16_000 => 5,
        22_050 => 6,
        24_000 => 7,
        32_000 => 8,
        44_100 => 9,
        48_000 => 10,
        96_000 => 11,
        _ => 0, // from STREAMINFO
    }
}

fn utf8(w: &mut Bits, v: u64) {
    if v < 0x80 {
        w.put(v, 8);
        return;
    }
    let mut bytes = 2;
    while bytes < 7 && v >= 1u64 << (5 * bytes + 1) {
        bytes += 1;
    }
    let lead_bits = 7 - bytes;
    let first = (0xFFu64 << (8 - bytes)) & 0xFF;
    w.put(first | (v >> (6 * (bytes - 1))) & ((1 << lead_bits) - 1), 8);
    for i in (0..bytes - 1).rev() {
        w.put(0x80 | ((v >> (6 * i)) & 0x3F), 8);
    }
}

/// One frame of `n` frames (channels as separate lists), numbered `number`.
pub fn encode_frame(ch: &[Vec<i64>], rate: u32, number: u64) -> Vec<u8> {
    let n = ch.first().map(Vec::len).unwrap_or(0);
    let channels = ch.len();
    // which channel layout is cheapest
    let (assign, subs): (u64, Vec<(Vec<i64>, u32)>) = match ch {
        [l, r] => {
            let side: Vec<i64> = l.iter().zip(r).map(|(a, b)| a - b).collect();
            let mid: Vec<i64> = l.iter().zip(r).map(|(a, b)| (a + b) >> 1).collect();
            let cl = choose(l, 16).0;
            let cr = choose(r, 16).0;
            let cs = choose(&side, 17).0;
            let cm = choose(&mid, 16).0;
            let options = [(cl + cr, 1u64), (cl + cs, 8), (cs + cr, 9), (cm + cs, 10)];
            let best = options.iter().min_by_key(|o| o.0).map(|o| o.1).unwrap_or(1);
            match best {
                8 => (8, vec![(l.clone(), 16), (side, 17)]),
                9 => (9, vec![(side, 17), (r.clone(), 16)]),
                10 => (10, vec![(mid, 16), (side, 17)]),
                _ => (1, vec![(l.clone(), 16), (r.clone(), 16)]),
            }
        }
        _ => (
            channels.saturating_sub(1) as u64,
            ch.iter().map(|c| (c.clone(), 16)).collect(),
        ),
    };
    let mut w = Bits::default();
    w.put(0xFFF8, 16); // sync, fixed block size
    w.put(7, 4); // block size: 16 bits at the end of the header
    w.put(rate_code(rate), 4);
    w.put(assign, 4);
    w.put(0b100, 3); // 16 bits a sample
    w.put(0, 1);
    utf8(&mut w, number);
    w.put(n.saturating_sub(1) as u64, 16);
    let c8 = crc8(&w.out);
    w.put(u64::from(c8), 8);
    for (x, bps) in &subs {
        let (_, kind) = choose(x, *bps);
        subframe(&mut w, x, *bps, kind);
    }
    w.align();
    let c16 = crc16(&w.out);
    w.put(u64::from(c16), 16);
    w.out
}

/// A FLAC being written.
pub struct FlacWriter<W: Write + Seek + Send> {
    out: W,
    rate: u32,
    channels: usize,
    held: Vec<i16>,
    frames: u64,
    number: u64,
    md5: Md5,
    min_frame: u32,
    max_frame: u32,
    bytes: u64,
}

impl<W: Write + Seek + Send> FlacWriter<W> {
    /// Starts a FLAC (mono or stereo, 16-bit; any rate up to 655,350 Hz).
    pub fn new(mut out: W, rate: u32, channels: u16) -> Result<Self, AudioError> {
        if !(1..=2).contains(&channels) || rate == 0 || rate >= 1 << 20 {
            return Err(AudioError::Unsupported);
        }
        let head = streaminfo(rate, channels, 0, 0, 0, [0; 16]);
        out.write_all(&head)?;
        Ok(FlacWriter {
            out,
            rate,
            channels: usize::from(channels),
            held: Vec::new(),
            frames: 0,
            number: 0,
            md5: Md5::new(),
            min_frame: u32::MAX,
            max_frame: 0,
            bytes: head.len() as u64,
        })
    }

    fn block(&mut self, pcm: &[i16]) -> Result<(), AudioError> {
        let n = pcm.len() / self.channels;
        if n == 0 {
            return Ok(());
        }
        let mut ch = vec![Vec::with_capacity(n); self.channels];
        for f in pcm.chunks_exact(self.channels) {
            for (c, s) in ch.iter_mut().zip(f) {
                c.push(i64::from(*s));
            }
        }
        let frame = encode_frame(&ch, self.rate, self.number);
        self.out.write_all(&frame)?;
        let len = u32::try_from(frame.len()).unwrap_or(u32::MAX);
        self.min_frame = self.min_frame.min(len);
        self.max_frame = self.max_frame.max(len);
        self.bytes += frame.len() as u64;
        self.number += 1;
        self.frames += n as u64;
        Ok(())
    }
}

/// "fLaC" and the STREAMINFO block (the only metadata block).
fn streaminfo(
    rate: u32,
    channels: u16,
    total: u64,
    min_frame: u32,
    max_frame: u32,
    md5: [u8; 16],
) -> Vec<u8> {
    let mut w = Bits::default();
    w.out.extend_from_slice(b"fLaC");
    w.put(1, 1); // the last metadata block
    w.put(0, 7); // STREAMINFO
    w.put(34, 24);
    w.put(BLOCK as u64, 16);
    w.put(BLOCK as u64, 16);
    w.put(u64::from(min_frame), 24);
    w.put(u64::from(max_frame), 24);
    w.put(u64::from(rate), 20);
    w.put(u64::from(channels) - 1, 3);
    w.put(15, 5);
    w.put(total, 36);
    for b in md5 {
        w.put(u64::from(b), 8);
    }
    w.out
}

impl<W: Write + Seek + Send> SoundWriter for FlacWriter<W> {
    fn write(&mut self, pcm: &[i16]) -> Result<(), AudioError> {
        let mut bytes = Vec::with_capacity(pcm.len() * 2);
        for s in pcm {
            bytes.extend_from_slice(&s.to_le_bytes());
        }
        self.md5.update(&bytes);
        self.held.extend_from_slice(pcm);
        let size = BLOCK * self.channels;
        while self.held.len() >= size {
            let rest = self.held.split_off(size);
            let block = std::mem::replace(&mut self.held, rest);
            self.block(&block)?;
        }
        Ok(())
    }

    fn finish(mut self: Box<Self>) -> Result<(), AudioError> {
        let last = std::mem::take(&mut self.held);
        self.block(&last)?;
        let md5: [u8; 16] = self.md5.clone().finalize().into();
        let min = if self.min_frame == u32::MAX {
            0
        } else {
            self.min_frame
        };
        let head = streaminfo(
            self.rate,
            self.channels as u16,
            self.frames,
            min,
            self.max_frame,
            md5,
        );
        self.out.seek(SeekFrom::Start(0))?;
        self.out.write_all(&head)?;
        self.out.seek(SeekFrom::End(0))?;
        self.out.flush()?;
        Ok(())
    }

    fn bytes(&self) -> u64 {
        self.bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decode::Decoder;
    use crate::testing::speechy;
    use std::io::Cursor;

    fn round_trip(src: &[i16], ch: u16, rate: u32) -> Vec<u8> {
        let mut buf = Cursor::new(Vec::new());
        {
            let mut w = Box::new(FlacWriter::new(&mut buf, rate, ch).unwrap());
            for piece in src.chunks(1000 * usize::from(ch)) {
                w.write(piece).unwrap();
            }
            w.finish().unwrap();
        }
        let bytes = buf.into_inner();
        // read back with symphonia's FLAC decoder: an independent reader, which checks each frame's CRCs
        let mut d = Decoder::from_bytes(bytes.clone(), Some("flac")).unwrap();
        assert_eq!(d.rate(), rate);
        assert_eq!(d.channels(), usize::from(ch));
        assert_eq!(d.frames(), Some((src.len() / usize::from(ch)) as u64));
        let mut back = Vec::new();
        while let Some(p) = d.next_piece().unwrap() {
            back.extend_from_slice(&p);
        }
        assert_eq!(back, src, "every sample kept");
        // the MD5 in the header is of the sound
        let mut le = Vec::new();
        for s in src {
            le.extend_from_slice(&s.to_le_bytes());
        }
        let want: [u8; 16] = Md5::digest(&le).into();
        assert_eq!(&bytes[26..42], &want);
        bytes
    }

    // 0.20.3's AudioTest FLAC cases, the same sounds
    #[test]
    fn keeps_every_sample_mono() {
        round_trip(&speechy(30_000, 1, 44_100), 1, 44_100);
    }

    #[test]
    fn keeps_every_sample_stereo() {
        round_trip(&speechy(20_011, 2, 48_000), 2, 48_000);
    }

    #[test]
    fn keeps_noise() {
        let mut seed = 1u32;
        let noise: Vec<i16> = (0..9000)
            .map(|_| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (seed >> 16) as i16
            })
            .collect();
        round_trip(&noise, 2, 22_050);
    }

    #[test]
    fn keeps_silence_and_odd_rates() {
        round_trip(&vec![0i16; 5000], 1, 11_025);
    }

    #[test]
    fn keeps_loud_square_waves() {
        let sq: Vec<i16> = (0..40_000)
            .map(|i| if (i / 40) % 2 == 0 { 32767 } else { -32768 })
            .collect();
        round_trip(&sq, 2, 16_000);
    }

    #[test]
    fn keeps_a_few_samples() {
        round_trip(&[1, -2, 3], 1, 8_000);
    }

    #[test]
    fn smaller_than_wav_for_speech() {
        let src = speechy(44_100 * 2, 1, 44_100);
        let bytes = round_trip(&src, 1, 44_100);
        assert!(
            (bytes.len() as f64) < src.len() as f64 * 2.0 * 0.8,
            "{}",
            bytes.len()
        );
    }

    #[test]
    fn crcs_match_flacs() {
        // the check values of CRC-8 (poly 0x07) and CRC-16 (poly 0x8005) for "123456789"
        assert_eq!(crc8(b"123456789"), 0xF4);
        assert_eq!(crc16(b"123456789"), 0xFEE8);
    }

    #[test]
    fn a_file_cut_short_still_plays() {
        let src = speechy(BLOCK * 3 + 100, 1, 16_000);
        let mut buf = Cursor::new(Vec::new());
        {
            let mut w = FlacWriter::new(&mut buf, 16_000, 1).unwrap();
            w.write(&src).unwrap();
            // never finished: the app was closed
        }
        let mut d = Decoder::from_bytes(buf.into_inner(), Some("flac")).unwrap();
        let mut back = Vec::new();
        while let Ok(Some(p)) = d.next_piece() {
            back.extend_from_slice(&p);
        }
        assert_eq!(back.len(), BLOCK * 3, "every whole block");
        assert_eq!(back, src[..BLOCK * 3]);
    }

    #[test]
    fn frame_numbers_past_127() {
        let mut w = Bits::default();
        utf8(&mut w, 0x7F);
        utf8(&mut w, 0x80);
        utf8(&mut w, 0x7FF);
        utf8(&mut w, 0x800);
        assert_eq!(w.out, [0x7F, 0xC2, 0x80, 0xDF, 0xBF, 0xE0, 0xA0, 0x80]);
        assert!(FlacWriter::new(Cursor::new(Vec::new()), 44_100, 3).is_err());
    }
}
