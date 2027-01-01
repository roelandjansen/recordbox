//! How sound files were written before the C library did it, and a comparison of the two.

use crate::edit_render as new;

/// Interleaved integer samples of `ch` channels at `bits` (16 or 24) as a PCM WAV file.
fn wav_bytes_n(pcm: &[i32], ch: u16, bits: u16, rate: u32) -> Vec<u8> {
    let bps = bits as u32 / 8;
    let data = pcm.len() as u32 * bps;
    let mut o = Vec::with_capacity(44 + data as usize);
    o.extend_from_slice(b"RIFF");
    o.extend_from_slice(&(36 + data + (data & 1)).to_le_bytes());
    o.extend_from_slice(b"WAVEfmt ");
    o.extend_from_slice(&16u32.to_le_bytes());
    o.extend_from_slice(&1u16.to_le_bytes());
    o.extend_from_slice(&ch.to_le_bytes());
    o.extend_from_slice(&rate.to_le_bytes());
    o.extend_from_slice(&(rate * ch as u32 * bps).to_le_bytes());
    o.extend_from_slice(&(ch * bits / 8).to_le_bytes());
    o.extend_from_slice(&bits.to_le_bytes());
    o.extend_from_slice(b"data");
    o.extend_from_slice(&data.to_le_bytes());
    for s in pcm {
        o.extend_from_slice(&s.to_le_bytes()[..bps as usize]);
    }
    if data & 1 == 1 {
        o.push(0);
    }
    o
}

/// A sample rate as the 80-bit extended float AIFF's COMM chunk wants.
fn extended(rate: u32) -> [u8; 10] {
    let mut o = [0u8; 10];
    if rate == 0 {
        return o;
    }
    let shift = rate.leading_zeros();
    let exp = 16383 + 31 - shift as u16;
    o[..2].copy_from_slice(&exp.to_be_bytes());
    o[2..6].copy_from_slice(&(rate << shift).to_be_bytes());
    o
}

/// Interleaved integer samples of `ch` channels at `bits` (16 or 24) as an AIFF file.
fn aiff_bytes_n(pcm: &[i32], ch: u16, bits: u16, rate: u32) -> Vec<u8> {
    let bps = bits as usize / 8;
    let data = (pcm.len() * bps) as u32;
    let mut o = Vec::with_capacity(54 + data as usize);
    o.extend_from_slice(b"FORM");
    o.extend_from_slice(&(4 + 26 + 16 + data + (data & 1)).to_be_bytes());
    o.extend_from_slice(b"AIFFCOMM");
    o.extend_from_slice(&18u32.to_be_bytes());
    o.extend_from_slice(&ch.to_be_bytes());
    o.extend_from_slice(&(pcm.len() as u32 / ch.max(1) as u32).to_be_bytes());
    o.extend_from_slice(&bits.to_be_bytes());
    o.extend_from_slice(&extended(rate));
    o.extend_from_slice(b"SSND");
    o.extend_from_slice(&(8 + data).to_be_bytes());
    o.extend_from_slice(&[0u8; 8]);
    for s in pcm {
        o.extend_from_slice(&s.to_be_bytes()[4 - bps..]);
    }
    if data & 1 == 1 {
        o.push(0);
    }
    o
}

// ---------------------------------------------------------------------------- FLAC

struct Bits {
    out: Vec<u8>,
    acc: u64,
    n: u32,
}

impl Bits {
    fn new() -> Bits {
        Bits { out: Vec::new(), acc: 0, n: 0 }
    }
    fn put(&mut self, v: u64, bits: u32) {
        let mut bits = bits;
        while bits > 0 {
            let take = bits.min(32);
            let part = (v >> (bits - take)) & ((1u64 << take) - 1);
            self.acc = (self.acc << take) | part;
            self.n += take;
            while self.n >= 8 {
                self.out.push((self.acc >> (self.n - 8)) as u8);
                self.n -= 8;
            }
            self.acc &= (1u64 << self.n) - 1;
            bits -= take;
        }
    }
    fn signed(&mut self, v: i32, bits: u32) {
        self.put((v as i64 as u64) & ((1u64 << bits) - 1), bits);
    }
    fn unary(&mut self, q: u32) {
        let mut q = q;
        while q >= 32 {
            self.put(0, 32);
            q -= 32;
        }
        self.put(1, q + 1);
    }
    fn align(&mut self) {
        if self.n > 0 {
            self.put(0, 8 - self.n);
        }
    }
}

fn crc8(d: &[u8]) -> u8 {
    let mut c = 0u8;
    for b in d {
        c ^= b;
        for _ in 0..8 {
            c = if c & 0x80 != 0 { (c << 1) ^ 0x07 } else { c << 1 };
        }
    }
    c
}

fn crc16(d: &[u8]) -> u16 {
    let mut c = 0u16;
    for b in d {
        c ^= (*b as u16) << 8;
        for _ in 0..8 {
            c = if c & 0x8000 != 0 { (c << 1) ^ 0x8005 } else { c << 1 };
        }
    }
    c
}

fn fixed_residual(x: &[i32], order: usize, out: &mut Vec<i32>) {
    out.clear();
    for i in order..x.len() {
        out.push(match order {
            0 => x[i],
            1 => x[i] - x[i - 1],
            2 => x[i] - 2 * x[i - 1] + x[i - 2],
            3 => x[i] - 3 * x[i - 1] + 3 * x[i - 2] - x[i - 3],
            _ => x[i] - 4 * x[i - 1] + 6 * x[i - 2] - 4 * x[i - 3] + x[i - 4],
        });
    }
}

#[inline]
fn fold(r: i32) -> u32 {
    ((r << 1) ^ (r >> 31)) as u32
}

/// Cheapest Rice parameter (0..=14) for these residuals and the bits it takes.
fn best_rice(res: &[i32]) -> (u32, u64) {
    let sum: u64 = res.iter().map(|r| fold(*r) as u64).sum();
    let n = res.len() as u64;
    let mut best = (0u32, u64::MAX);
    // The cost is convex in k; start near log2(mean) and look at the neighbours.
    let mean = if n > 0 { sum / n } else { 0 };
    let guess = (64 - mean.leading_zeros()).saturating_sub(1).min(14);
    for k in guess.saturating_sub(1)..=(guess + 1).min(14) {
        let bits: u64 = n * (k as u64 + 1) + res.iter().map(|r| (fold(*r) >> k) as u64).sum::<u64>();
        if bits < best.1 {
            best = (k, bits);
        }
    }
    best
}

struct Plan {
    order: usize,
    /// Rice partition order and each partition's parameter.
    po: u32,
    ks: Vec<u32>,
    bits: u64,
    res: Vec<i32>,
}

/// The cheapest fixed predictor (up to `max_order`) and Rice partitioning for one channel
/// of a block. None when storing the samples as they are is cheaper.
fn plan_channel(x: &[i32], bps: u32, max_order: usize, max_po: u32) -> Option<Plan> {
    let n = x.len();
    let mut best: Option<Plan> = None;
    let mut res = Vec::with_capacity(n);
    for order in 0..=max_order.min(4).min(n.saturating_sub(1)) {
        fixed_residual(x, order, &mut res);
        for po in 0..=max_po {
            let parts = 1usize << po;
            if n % parts != 0 || (n >> po) <= order {
                break;
            }
            let mut bits = order as u64 * bps as u64 + 6;
            let mut ks = Vec::with_capacity(parts);
            let mut at = 0usize;
            for p in 0..parts {
                let cnt = (n >> po) - if p == 0 { order } else { 0 };
                let (k, b) = best_rice(&res[at..at + cnt]);
                bits += 4 + b;
                ks.push(k);
                at += cnt;
            }
            if best.as_ref().map(|b| bits < b.bits).unwrap_or(true) {
                best = Some(Plan { order, po, ks, bits, res: res.clone() });
            }
        }
    }
    best.filter(|b| b.bits < n as u64 * bps as u64)
}

fn write_subframe(w: &mut Bits, x: &[i32], bps: u32, plan: &Option<Plan>) {
    match plan {
        None => {
            // VERBATIM
            w.put(0b0000_0010, 8);
            for s in x {
                w.signed(*s, bps);
            }
        }
        Some(p) => {
            w.put(((0b001000 | p.order as u64) << 1) | 0, 8);
            for s in &x[..p.order] {
                w.signed(*s, bps);
            }
            w.put(0, 2);
            w.put(p.po as u64, 4);
            let n = x.len();
            let mut at = 0usize;
            for (i, k) in p.ks.iter().enumerate() {
                let cnt = (n >> p.po) - if i == 0 { p.order } else { 0 };
                w.put(*k as u64, 4);
                for r in &p.res[at..at + cnt] {
                    let u = fold(*r);
                    w.unary(u >> k);
                    if *k > 0 {
                        w.put((u & ((1 << k) - 1)) as u64, *k);
                    }
                }
                at += cnt;
            }
        }
    }
}

fn utf8_number(w: &mut Bits, v: u64) {
    if v < 0x80 {
        w.put(v, 8);
        return;
    }
    let bytes = if v < 0x800 { 2 } else if v < 0x1_0000 { 3 } else if v < 0x20_0000 { 4 } else if v < 0x400_0000 { 5 } else { 6 };
    let lead = (0xFFu64 << (8 - bytes)) & 0xFF;
    w.put(lead | (v >> (6 * (bytes - 1))), 8);
    for i in (0..bytes - 1).rev() {
        w.put(0x80 | ((v >> (6 * i)) & 0x3F), 8);
    }
}

/// FLAC of interleaved integer samples: `ch` 1 or 2 channels, `bits` 16 or 24.
fn flac_bytes_n(pcm: &[i32], ch: u16, bits: u16, rate: u32, level: u8) -> Vec<u8> {
    let level = level.min(8) as usize;
    let block = if level < 3 { 1152 } else { 4096 };
    let max_order = [1, 2, 2, 3, 4, 4, 4, 4, 4][level];
    let max_po = [0, 0, 2, 2, 3, 4, 5, 6, 8][level];
    let mono = ch == 1;
    let bps = bits as u32;
    let try_ms = level >= 3 && !mono;
    let chn = if mono { 1 } else { 2 };
    let frames = pcm.len() / chn;
    let mut out = Vec::with_capacity(pcm.len());
    out.extend_from_slice(b"fLaC");
    let mut si = Bits::new();
    si.put(0x80, 8);
    si.put(34, 24);
    si.put(block as u64, 16);
    si.put(block as u64, 16);
    si.put(0, 24);
    si.put(0, 24);
    si.put(rate as u64, 20);
    si.put(chn as u64 - 1, 3);
    si.put(bps as u64 - 1, 5);
    si.put(frames as u64, 36);
    out.extend_from_slice(&si.out);
    out.extend_from_slice(&[0u8; 16]);
    let (mut l, mut r, mut m, mut s) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut number = 0u64;
    let mut at = 0usize;
    while at < frames {
        let n = block.min(frames - at);
        l.clear();
        r.clear();
        m.clear();
        s.clear();
        for i in at..at + n {
            if mono {
                l.push(pcm[i]);
                continue;
            }
            let (a, b) = (pcm[i * 2], pcm[i * 2 + 1]);
            l.push(a);
            r.push(b);
            m.push((a + b) >> 1);
            s.push(a - b);
        }
        // (Partitions must divide the block, so a short last block gets none.)
        let po = if n == block { max_po } else { 0 };
        let cost = |p: &Option<Plan>, bps: u32| p.as_ref().map(|p| p.bits).unwrap_or(n as u64 * bps as u64);
        let (pl, pr) = (plan_channel(&l, bps, max_order, po), if mono { None } else { plan_channel(&r, bps, max_order, po) });
        // (Channel assignment: 0 one channel, 1 left/right, 10 mid/side.)
        let mut choice = (if mono { 0u64 } else { 1u64 }, [(&l, bps, pl), (&r, bps, pr)]);
        if try_ms {
            let (pm, ps) = (plan_channel(&m, bps, max_order, po), plan_channel(&s, bps + 1, max_order, po));
            let lr = cost(&choice.1[0].2, bps) + cost(&choice.1[1].2, bps);
            if cost(&pm, bps) + cost(&ps, bps + 1) < lr {
                choice = (10, [(&m, bps, pm), (&s, bps + 1, ps)]);
            }
        }
        let mut w = Bits::new();
        w.put(0b1111_1111_1111_1000, 16);
        w.put(if n == 4096 { 0b1100 } else if n == 1152 { 0b0011 } else { 0b0111 }, 4);
        w.put(match rate {
            44100 => 0b1001,
            48000 => 0b1010,
            _ => 0,
        }, 4);
        w.put(choice.0, 4);
        w.put(if bps == 24 { 0b110 } else { 0b100 }, 3);
        w.put(0, 1);
        utf8_number(&mut w, number);
        if n != 4096 && n != 1152 {
            w.put(n as u64 - 1, 16);
        }
        let c = crc8(&w.out);
        w.put(c as u64, 8);
        for (x, bps, plan) in choice.1.iter().take(chn) {
            write_subframe(&mut w, x, *bps, plan);
        }
        w.align();
        let c = crc16(&w.out);
        w.put(c as u64, 16);
        out.extend_from_slice(&w.out);
        number += 1;
        at += n;
    }
    out
}

/// A 16-bit PCM WAV file's bytes for interleaved samples.
fn wav16_bytes(sr: u32, channels: u16, samples: &[f32]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + samples.len() * 2);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sr.to_le_bytes());
    out.extend_from_slice(&(sr * channels as u32 * 2).to_le_bytes());
    out.extend_from_slice(&(channels * 2).to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        let v = (s.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

#[test]
fn sound_files_are_written_as_before() {
    use rand::{rngs::StdRng, Rng, SeedableRng};
    let mut r = StdRng::seed_from_u64(46);
    for i in 0..400 {
        let (ch, rate, level) = (r.gen_range(1..3u16), [44100, 48000, 96000, 8000][r.gen_range(0..4)], r.gen_range(0..10));
        let frames = [0, 1, 2, 5, 1151, 1152, 1153, 4096, 5000, 9000][r.gen_range(0..10)];
        let (step, noise) = (r.gen_range(0.0..0.5f64), [0, 1, 40, 3000, 30000][r.gen_range(0..5)]);
        let pcm: Vec<i32> = (0..frames * ch as usize).map(|i| (((i / ch as usize) as f64 * step).sin() * 20000.0) as i32 + r.gen_range(-noise..=noise)).map(|v| v.clamp(-32768, 32767)).collect();
        let high: Vec<i32> = pcm.iter().map(|v| v * 256 + r.gen_range(0..256)).collect();
        for (pcm, bits) in [(&pcm, 16), (&high, 24)] {
            assert!(new::wav_bytes_n(pcm, ch, bits, rate) == wav_bytes_n(pcm, ch, bits, rate), "{i}");
            assert!(new::aiff_bytes_n(pcm, ch, bits, rate) == aiff_bytes_n(pcm, ch, bits, rate), "{i}");
        }
        assert!(new::flac_bytes_n(&pcm, ch, 16, rate, level) == flac_bytes_n(&pcm, ch, 16, rate, level), "{i} {frames} {level}");
        // (The old one had no code for the large differences of 24 bits.)
        assert!(new::flac_bytes_n(&high, ch, 24, rate, level).len() <= flac_bytes_n(&high, ch, 24, rate, level).len() + 1100, "{i} {frames} {level}");
        let floats: Vec<f32> = pcm.iter().map(|v| *v as f32 / 30000.0).collect();
        assert!(crate::player_ext::wav16_bytes(rate, ch, &floats) == wav16_bytes(rate, ch, &floats), "{i}");
    }
}
