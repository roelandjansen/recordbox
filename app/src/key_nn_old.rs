//! The network of the Enhanced key as it was in Rust, to compare the C library with. Tests only.

use crate::key_nn::NnKey;
use crate::key_nn_old_front as front;
use anyhow::{anyhow, bail, Result};
use std::io::Read;
use std::path::Path;

#[path = "key_nn_old_pitch.rs"]
pub mod pitch;

/// A convolution with its batch norm folded in, followed by ELU.
pub struct Conv {
    pub cin: usize,
    pub cout: usize,
    pub k: usize,
    /// [cout][cin * k * k]
    pub w: Vec<f32>,
    pub b: Vec<f32>,
}

pub struct Net {
    pub convs: Vec<Conv>,
}

const BN_EPS: f64 = 1e-5;
pub const N_KEYS: usize = 24;

impl Net {
    /// From a PyTorch state dict (`torch.save(model.state_dict())`, MusicalKeyCNN's `KeyNet`).
    pub fn load(path: &Path) -> Result<Net> {
        Net::from_tensors(&read_state_dict(path)?, "")
    }

    /// From named tensors (`prefix` + MusicalKeyCNN's names, e.g. "m0.conv1.conv.weight").
    fn from_tensors(tensors: &[(String, (Vec<usize>, Vec<f32>))], prefix: &str) -> Result<Net> {
        let get = |name: &str| -> Result<&(Vec<usize>, Vec<f32>)> {
            let full = format!("{prefix}{name}");
            tensors
                .iter()
                .find(|(n, _)| *n == full)
                .map(|(_, t)| t)
                .ok_or_else(|| anyhow!("{full} missing from the checkpoint"))
        };
        let mut convs = Vec::new();
        for i in 1..=9 {
            let (ws, w) = get(&format!("conv{i}.conv.weight"))?;
            let (_, g) = get(&format!("conv{i}.bn.weight"))?;
            let (_, beta) = get(&format!("conv{i}.bn.bias"))?;
            let (_, mean) = get(&format!("conv{i}.bn.running_mean"))?;
            let (_, var) = get(&format!("conv{i}.bn.running_var"))?;
            if ws.len() != 4 || ws[2] != ws[3] {
                bail!("conv{i}: unexpected weight shape {ws:?}");
            }
            let (cout, cin, k) = (ws[0], ws[1], ws[2]);
            let kk = cin * k * k;
            let mut wf = vec![0f32; cout * kk];
            let mut bf = vec![0f32; cout];
            for o in 0..cout {
                let s = g[o] as f64 / (var[o] as f64 + BN_EPS).sqrt();
                for j in 0..kk {
                    wf[o * kk + j] = (w[o * kk + j] as f64 * s) as f32;
                }
                bf[o] = (beta[o] as f64 - mean[o] as f64 * s) as f32;
            }
            convs.push(Conv { cin, cout, k, w: wf, b: bf });
        }
        let shape: Vec<(usize, usize, usize)> = convs.iter().map(|c| (c.cin, c.cout, c.k)).collect();
        let nf = convs[0].cout;
        let want = vec![
            (1, nf, 5),
            (nf, nf, 3),
            (nf, 2 * nf, 3),
            (2 * nf, 2 * nf, 3),
            (2 * nf, 4 * nf, 3),
            (4 * nf, 4 * nf, 3),
            (4 * nf, 8 * nf, 3),
            (8 * nf, 8 * nf, 3),
            (8 * nf, N_KEYS, 1),
        ];
        if shape != want {
            bail!("not a KeyNet checkpoint: {shape:?}");
        }
        Ok(Net { convs })
    }

    /// Mean logits over the final map's positions (before the softmax) of a bins x frames
    /// spectrogram, and the number of frames used.
    pub fn logits(&self, spec: &[f32], frames: usize) -> Option<[f64; N_KEYS]> {
        let f8 = frames / 8;
        if f8 == 0 {
            return None;
        }
        const CHUNK: usize = 2048;
        const HALO: usize = 64;
        let mut sum = [0f64; N_KEYS];
        let mut count = 0usize;
        let mut s = 0usize;
        let end8 = f8 * 8;
        while s < end8 {
            let e = (s + CHUNK).min(end8);
            let a = s.saturating_sub(HALO);
            let b = if e + HALO >= frames { frames } else { e + HALO };
            let len = b - a;
            // The chunk's input, bins x len.
            let mut x = vec![0f32; front::N_BINS * len];
            for r in 0..front::N_BINS {
                x[r * len..(r + 1) * len].copy_from_slice(&spec[r * frames + a..r * frames + b]);
            }
            let (out, h, w) = self.forward(x, front::N_BINS, len);
            // Final-map columns of this chunk: global a / 8 + j; keep [s / 8, e / 8).
            for j in 0..w {
                let g = a / 8 + j;
                if g < s / 8 || g >= e / 8 {
                    continue;
                }
                for c in 0..N_KEYS {
                    for y in 0..h {
                        sum[c] += out[(c * h + y) * w + j] as f64;
                    }
                }
                count += h;
            }
            s = e;
        }
        if count == 0 {
            return None;
        }
        let mut m = [0f64; N_KEYS];
        for c in 0..N_KEYS {
            m[c] = sum[c] / count as f64;
        }
        Some(m)
    }

    /// The network up to (not including) the global average: [24][h][w].
    pub fn forward(&self, x: Vec<f32>, h: usize, w: usize) -> (Vec<f32>, usize, usize) {
        let (mut x, mut h, mut w) = (x, h, w);
        for (i, c) in self.convs.iter().enumerate() {
            let pool = matches!(i, 1 | 3 | 5);
            x = conv_elu(c, &x, h, w, pool);
            if pool {
                h /= 2;
                w /= 2;
            }
        }
        (x, h, w)
    }
}

fn elu(v: f32) -> f32 {
    if v > 0.0 {
        v
    } else {
        v.exp_m1()
    }
}

/// 'same' convolution (zero padding k / 2) as tiles of im2col . sgemm, plus bias and ELU.
pub fn conv_elu(c: &Conv, x: &[f32], h: usize, w: usize, pool: bool) -> Vec<f32> {
    let (k, p) = (c.k, c.k / 2);
    let kk = c.cin * k * k;
    let (oh, ow) = if pool { (h / 2, w / 2) } else { (h, w) };
    let mut out = vec![0f32; c.cout * oh * ow];
    // Time columns per tile: im2col of at most about 4 MB.
    let wt = ((1usize << 20) / (kk * h).max(1)).clamp(1, w.max(1));
    let mut cols = vec![0f32; kk * h * wt];
    let mut res = vec![0f32; c.cout * h * wt];
    // An odd tile width can split a 2x2 pool. Keep the first column of
    // each split pair so GEMM sees precisely the original tile dimensions.
    let mut edge = if pool && wt % 2 == 1 && wt < w {
        vec![[0f32; 2]; c.cout * oh]
    } else {
        Vec::new()
    };
    let mut w0 = 0;
    while w0 < w {
        let n = wt.min(w - w0);
        let ncol = h * n;
        // For a fixed horizontal offset the vertical kernel rows are only
        // shifted copies of the same tile. Pack the centre row once, then
        // use contiguous copies for its neighbours, padding the edges.
        for ci in 0..c.cin {
            let plane = &x[ci * h * w..(ci + 1) * h * w];
            for kx in 0..k {
                let pad = p.saturating_sub(w0 + kx).min(n);
                let start = (w0 + kx).saturating_sub(p).min(w);
                let copied = (n - pad).min(w - start);
                let center = ((ci * k + p) * k + kx) * ncol;
                let dst = &mut cols[center..center + ncol];
                let rows = dst.chunks_exact_mut(n).zip(plane.chunks_exact(w));
                if copied == n {
                    for (d, src) in rows {
                        d.copy_from_slice(&src[start..start + n]);
                    }
                } else {
                    for (d, src) in rows {
                        d[..pad].fill(0.);
                        d[pad..pad + copied].copy_from_slice(&src[start..start + copied]);
                        d[pad + copied..].fill(0.);
                    }
                }
                for dy in 1..=p {
                    let skip = dy.min(h) * n;
                    let top = center - dy * k * ncol;
                    let bot = center + dy * k * ncol;
                    cols[top..top + skip].fill(0.);
                    cols.copy_within(center..center + ncol - skip, top + skip);
                    cols.copy_within(center + skip..center + ncol, bot);
                    cols[bot + ncol - skip..bot + ncol].fill(0.);
                }
            }
        }
        crate::vocal_rb_net::sgemm(
            c.cout,
            ncol,
            kk,
            &c.w,
            &cols[..kk * ncol],
            &mut res[..c.cout * ncol],
            0.0,
        );
        if pool {
            // Bias and ELU are monotone. Keep only each raw maximum,
            // then apply both once, in the same order as before.
            let skip = w0 % 2;
            let end = (w0 + n) / 2;
            let carry = (w0 + n) % 2 != 0 && w0 + n < w;
            for o in 0..c.cout {
                let b = c.b[o];
                for y in 0..oh {
                    let row = o * oh + y;
                    let i = (o * h + 2 * y) * n;
                    let (top, bottom) = res[i..i + 2 * n].split_at(n);
                    let dest = &mut out[row * ow..(row + 1) * ow];
                    if skip != 0 {
                        let [upper, lower] = edge[row];
                        dest[w0 / 2] = elu(upper.max(top[0]).max(lower).max(bottom[0]) + b);
                    }
                    let dest = &mut dest[w0 / 2 + skip..end];
                    for ((v, upper), lower) in dest
                        .iter_mut()
                        .zip(top[skip..].chunks_exact(2))
                        .zip(bottom[skip..].chunks_exact(2))
                    {
                        let m = upper[0].max(upper[1]).max(lower[0]).max(lower[1]);
                        *v = elu(m + b);
                    }
                    if carry {
                        edge[row] = [top[n - 1], bottom[n - 1]];
                    }
                }
            }
        } else {
            for o in 0..c.cout {
                let b = c.b[o];
                for y in 0..h {
                    let src = &res[(o * h + y) * n..(o * h + y) * n + n];
                    let dst = &mut out[(o * h + y) * w + w0..(o * h + y) * w + w0 + n];
                    for (d, s) in dst.iter_mut().zip(src) {
                        *d = elu(*s + b);
                    }
                }
            }
        }
        w0 += n;
    }
    out
}

/// Several networks whose probabilities are averaged (an ensemble; one member for the released
/// checkpoint, where this is exactly its softmax).
pub struct Ensemble {
    pub members: Vec<Net>,
}

impl Ensemble {
    /// A `.pt` state dict (one network).
    pub fn load(path: &Path) -> Result<Ensemble> {
        Ok(Ensemble {
            members: vec![Net::load(path)?],
        })
    }

    /// Mean of the members' probabilities for a bins x frames spectrogram.
    pub fn probabilities(&self, spec: &[f32], frames: usize) -> Option<[f64; N_KEYS]> {
        let mut acc = [0f64; N_KEYS];
        for m in &self.members {
            let p = softmax(&m.logits(spec, frames)?);
            for i in 0..N_KEYS {
                acc[i] += p[i] / self.members.len() as f64;
            }
        }
        Some(acc)
    }
}

/// The tensors of a PyTorch state dict (zip format), as (name, (shape, f32 values)).
fn read_state_dict(path: &Path) -> Result<Vec<(String, (Vec<usize>, Vec<f32>))>> {
    let infos = candle_core::pickle::read_pth_tensor_info(path, false, None).map_err(|e| anyhow!("{e}"))?;
    let mut zip = zip::ZipArchive::new(std::io::BufReader::new(std::fs::File::open(path)?))?;
    let mut out = Vec::new();
    for info in infos {
        if info.dtype != candle_core::DType::F32 {
            continue; // num_batches_tracked (int64)
        }
        if !info.layout.is_contiguous() {
            bail!("{}: not contiguous", info.name);
        }
        let mut reader = zip.by_name(&info.path)?;
        let skip = info.layout.start_offset();
        if skip > 0 {
            std::io::copy(&mut reader.by_ref().take((skip * 4) as u64), &mut std::io::sink())?;
        }
        let n = info.layout.shape().elem_count();
        let mut bytes = vec![0u8; n * 4];
        reader.read_exact(&mut bytes)?;
        let vals: Vec<f32> = bytes.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
        out.push((info.name.clone(), (info.layout.dims().to_vec(), vals)));
    }
    Ok(out)
}

pub fn softmax(l: &[f64; N_KEYS]) -> [f64; N_KEYS] {
    let m = l.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    let mut p = [0f64; N_KEYS];
    let mut s = 0.0;
    for i in 0..N_KEYS {
        p[i] = (l[i] - m).exp();
        s += p[i];
    }
    for v in &mut p {
        *v /= s;
    }
    p
}

pub fn pick(p: &[f64; N_KEYS]) -> NnKey {
    let mut best = 0;
    for i in 1..N_KEYS {
        if p[i] > p[best] {
            best = i;
        }
    }
    NnKey {
        key: best as i32,
        conf: p[best] as f32,
        pitch: None,
    }
}

