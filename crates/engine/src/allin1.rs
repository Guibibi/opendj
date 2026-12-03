//! Pure-Rust neural music structure segmentation (`allin1` / Harmonix Set).
//!
//! Runs the full 8-fold `harmonix-all` All-In-One DiNAT ensemble natively in
//! Rust using openDJ's existing 4-stem HTDemucs separation (`bass`, `drums`,
//! `other`, `vocals`), `rustfft`, `matrixmultiply` (NEON/AVX SGEMM), and
//! `rayon` — zero Python and zero external runtime dependencies.
//!
//! Model weights (`harmonix-fold0..7_mlx.npz`, ~1.2 MB each, ~9.6 MB total)
//! are downloaded once on demand and verified against their SHA-256 hashes.

use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use rayon::prelude::*;
use rustfft::{num_complex::Complex, FftPlanner};

use crate::decode::Decoder;
use crate::phrases::{Phrase, PhraseKind};
use crate::separation::{self, model_or_fetch};
use crate::stems::{self, StemSource};
use crate::track::{Marker, MarkerKind, Track};

/// Verified Harmonix 8-fold ensemble `.npz` weights (MIT / Apache-2.0).
pub const MODELS: [(&str, &str); 8] = [
    (
        "harmonix-fold0_mlx.npz",
        "2d04d162842b048c34d9476c061f2612e4b9cd339d264aa2fb6ec88c59fde1c0",
    ),
    (
        "harmonix-fold1_mlx.npz",
        "1b83331d32a80762e92947c74be32dbc7d10cbed1abf980deab63bb3de556c8b",
    ),
    (
        "harmonix-fold2_mlx.npz",
        "de816995b2132c8fc20a3547829d3fe5de342a6c58fd38ce8c93f2c85bc6d5e8",
    ),
    (
        "harmonix-fold3_mlx.npz",
        "e9aaa20b6fbbff8416b50d2a9496c3ecc24b2752c5bc2765876a3a5ec9725e9c",
    ),
    (
        "harmonix-fold4_mlx.npz",
        "1aa4bcfdf29908121107e4655be7f5baae9bcd49afc5c9763441033df8a20513",
    ),
    (
        "harmonix-fold5_mlx.npz",
        "435bebb4ebe55b158d2656e541e737b66fb844725dd56f5a2ff0dc2964046005",
    ),
    (
        "harmonix-fold6_mlx.npz",
        "0f86b5f00468f1546f558fdc72a4cb3fa91342c039bbf381d6c85f0e31d0b76d",
    ),
    (
        "harmonix-fold7_mlx.npz",
        "682a87d253dbdcd1d9e343c6fae73e118d32441d86a3a409714779fc49ad327f",
    ),
];

/// GitHub raw base URL for the verified `.npz` weights (used by app's model fetcher).
pub const WEIGHTS_BASE_URL: &str =
    "https://raw.githubusercontent.com/ssmall256/all-in-one-mlx/da5f3474503fde41860b454a48bc9e7899cd5dfa/mlx-weights";

pub const HARMONIX_LABELS: [&str; 10] = [
    "start", "end", "intro", "outro", "break", "bridge", "inst", "solo", "verse", "chorus",
];

/// Raw segment predicted by `allin1` before mapping/merging into openDJ phrases.
#[derive(Clone, Debug, PartialEq)]
pub struct Segment {
    pub start: f64,
    pub end: f64,
    pub label: &'static str,
}

/// Progress stages reported while analyzing a track's structure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Downloading,
    Separating,
    Analyzing,
}

const SPEC_SAMPLE_RATE: u32 = 44_100;
const SPEC_FRAME_SIZE: usize = 2048;
const SPEC_FPS: usize = 100;
const SPEC_NUM_BANDS: usize = 12;
const SPEC_FMIN: f64 = 30.0;
const SPEC_FMAX: f64 = 17000.0;
const SPEC_FREF: f64 = 440.0;

const DIM_EMBED: usize = 24;
const NUM_HEADS: usize = 2;
const HEAD_DIM: usize = DIM_EMBED / NUM_HEADS; // 12
const KERNEL_SIZE: usize = 5;
const NEIGHBORHOOD: usize = KERNEL_SIZE / 2; // 2
const DEPTH: usize = 11;
const DILATION_MAX: usize = 3200;
const NUM_STEMS: usize = 4;
const NUM_LABELS: usize = 10;
const LN_EPS: f32 = 1e-5;
const MIN_HOPS_PER_BEAT: usize = 24;

// ---------------------------------------------------------------------------
// Minimal .npz / .npy float32 weight loader
// ---------------------------------------------------------------------------

struct NpzWeights {
    tensors: HashMap<String, Vec<f32>>,
}

impl NpzWeights {
    fn load(path: &Path) -> Result<Self, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("read {}: {e}", path.display()))?;
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes))
            .map_err(|e| format!("open npz {}: {e}", path.display()))?;
        let mut tensors = HashMap::with_capacity(archive.len());
        let mut buf = Vec::new();
        for i in 0..archive.len() {
            let mut entry = archive
                .by_index(i)
                .map_err(|e| format!("zip entry {i}: {e}"))?;
            let name = entry
                .name()
                .map_err(|e| format!("zip entry name {i}: {e}"))?
                .trim_end_matches(".npy")
                .to_string();
            buf.clear();
            entry
                .read_to_end(&mut buf)
                .map_err(|e| format!("read entry {name}: {e}"))?;
            let data = parse_npy_f32(&buf).map_err(|e| format!("{name}: {e}"))?;
            tensors.insert(name, data);
        }
        Ok(Self { tensors })
    }

    fn take(&mut self, key: &str) -> Result<Vec<f32>, String> {
        self.tensors
            .remove(key)
            .ok_or_else(|| format!("missing tensor {key}"))
    }
}

fn parse_npy_f32(buf: &[u8]) -> Result<Vec<f32>, String> {
    if buf.len() < 12 || &buf[..6] != b"\x93NUMPY" {
        return Err("invalid npy magic".into());
    }
    let major = buf[6];
    let (hdr_len, hdr_start) = if major == 1 {
        (u16::from_le_bytes([buf[8], buf[9]]) as usize, 10usize)
    } else if major == 2 || major == 3 {
        (
            u32::from_le_bytes([buf[8], buf[9], buf[10], buf[11]]) as usize,
            12usize,
        )
    } else {
        return Err(format!("unsupported npy version {major}"));
    };
    let data_start = hdr_start + hdr_len;
    if data_start > buf.len() {
        return Err("truncated npy header".into());
    }
    let hdr = std::str::from_utf8(&buf[hdr_start..data_start]).unwrap_or("");
    if !hdr.contains("<f4") {
        return Err(format!("expected <f4 dtype, got {hdr}"));
    }
    let raw = &buf[data_start..];
    if raw.len() % 4 != 0 {
        return Err("misaligned f32 payload".into());
    }
    let mut out = Vec::with_capacity(raw.len() / 4);
    for chunk in raw.chunks_exact(4) {
        out.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Model parameters
// ---------------------------------------------------------------------------

struct LayerNorm {
    weight: Vec<f32>,
    bias: Vec<f32>,
    dim: usize,
}

impl LayerNorm {
    fn load(w: &mut NpzWeights, prefix: &str, dim: usize) -> Result<Self, String> {
        Ok(Self {
            weight: w.take(&format!("{prefix}.weight"))?,
            bias: w.take(&format!("{prefix}.bias"))?,
            dim,
        })
    }

    fn apply_slice(&self, input: &[f32], output: &mut [f32]) {
        let d = self.dim;
        debug_assert_eq!(input.len(), output.len());
        let inv_d = 1.0 / d as f32;
        for (inp, out) in input.chunks_exact(d).zip(output.chunks_exact_mut(d)) {
            let mut sum = 0.0f32;
            for &v in inp {
                sum += v;
            }
            let mean = sum * inv_d;
            let mut var = 0.0f32;
            for &v in inp {
                let diff = v - mean;
                var += diff * diff;
            }
            let inv_std = 1.0 / (var * inv_d + LN_EPS).sqrt();
            for i in 0..d {
                out[i] = (inp[i] - mean) * inv_std * self.weight[i] + self.bias[i];
            }
        }
    }
}

struct Linear {
    weight: Vec<f32>, // [out_dim, in_dim] row-major
    bias: Vec<f32>,   // [out_dim]
    in_dim: usize,
    out_dim: usize,
}

impl Linear {
    fn load(w: &mut NpzWeights, prefix: &str, in_dim: usize, out_dim: usize) -> Result<Self, String> {
        let weight = w.take(&format!("{prefix}.weight"))?;
        let bias = w.take(&format!("{prefix}.bias"))?;
        if weight.len() != out_dim * in_dim || bias.len() != out_dim {
            return Err(format!("bad linear shape at {prefix}"));
        }
        Ok(Self {
            weight,
            bias,
            in_dim,
            out_dim,
        })
    }

    /// Computes `out = x @ weight^T + bias` for `x: [rows, in_dim]`, `out: [rows, out_dim]`.
    fn apply(&self, x: &[f32], rows: usize, out: &mut [f32]) {
        let m = rows;
        let k = self.in_dim;
        let n = self.out_dim;
        debug_assert_eq!(x.len(), m * k);
        debug_assert_eq!(out.len(), m * n);
        // x is [m, k] row-major (rs=k, cs=1)
        // weight^T is [k, n] with rs=1, cs=k (since weight is [n, k] row-major)
        // out is [m, n] row-major (rs=n, cs=1)
        unsafe {
            matrixmultiply::sgemm(
                m,
                k,
                n,
                1.0,
                x.as_ptr(),
                k as isize,
                1,
                self.weight.as_ptr(),
                1,
                k as isize,
                0.0,
                out.as_mut_ptr(),
                n as isize,
                1,
            );
        }
        for row in out.chunks_exact_mut(n) {
            for j in 0..n {
                row[j] += self.bias[j];
            }
        }
    }
}

struct Conv2d {
    weight: Vec<f32>, // MLX layout: [out_c, kh, kw, in_c]
    bias: Vec<f32>,   // [out_c]
    in_c: usize,
    out_c: usize,
    kh: usize,
    kw: usize,
}

impl Conv2d {
    fn load(
        w: &mut NpzWeights,
        prefix: &str,
        in_c: usize,
        out_c: usize,
        kh: usize,
        kw: usize,
    ) -> Result<Self, String> {
        let weight = w.take(&format!("{prefix}.weight"))?;
        let bias = w.take(&format!("{prefix}.bias"))?;
        if weight.len() != out_c * kh * kw * in_c || bias.len() != out_c {
            return Err(format!("bad conv2d shape at {prefix}"));
        }
        Ok(Self {
            weight,
            bias,
            in_c,
            out_c,
            kh,
            kw,
        })
    }
}

struct Embeddings {
    conv0: Conv2d, // 1 -> 12, k=(3,3), pad=(1,0)
    conv1: Conv2d, // 12 -> 24, k=(1,12), pad=(0,0)
    conv2: Conv2d, // 24 -> 24, k=(3,3), pad=(1,0)
    norm: LayerNorm,
}

impl Embeddings {
    fn load(w: &mut NpzWeights) -> Result<Self, String> {
        Ok(Self {
            conv0: Conv2d::load(w, "embeddings.conv0", 1, 12, 3, 3)?,
            conv1: Conv2d::load(w, "embeddings.conv1", 12, 24, 1, 12)?,
            conv2: Conv2d::load(w, "embeddings.conv2", 24, 24, 3, 3)?,
            norm: LayerNorm::load(w, "embeddings.norm", DIM_EMBED)?,
        })
    }

    /// Runs embeddings on one stem spectrogram `[t, 81]` -> `[t, 24]`.
    fn forward_stem(&self, spec: &[f32], t: usize) -> Vec<f32> {
        // conv0: [t, 81, 1] -> [t, 79, 12] (pad_h=1, pad_w=0), then maxpool(1,3) -> [t, 26, 12] + ELU
        let mut c0 = vec![0.0f32; t * 79 * 12];
        conv2d_forward(&self.conv0, spec, t, 81, 1, 0, &mut c0);
        let mut p0 = vec![0.0f32; t * 26 * 12];
        maxpool_w3_elu(&c0, t, 79, 12, &mut p0);
        drop(c0);

        // conv1: [t, 26, 12] -> [t, 15, 24] (k=(1,12), pad=(0,0)), then maxpool(1,3) -> [t, 5, 24] + ELU
        let mut c1 = vec![0.0f32; t * 15 * 24];
        conv2d_forward(&self.conv1, &p0, t, 26, 0, 0, &mut c1);
        drop(p0);
        let mut p1 = vec![0.0f32; t * 5 * 24];
        maxpool_w3_elu(&c1, t, 15, 24, &mut p1);
        drop(c1);

        // conv2: [t, 5, 24] -> [t, 3, 24] (k=(3,3), pad=(1,0)), then maxpool(1,3) -> [t, 1, 24] + ELU
        let mut c2 = vec![0.0f32; t * 3 * 24];
        conv2d_forward(&self.conv2, &p1, t, 5, 1, 0, &mut c2);
        drop(p1);
        let mut p2 = vec![0.0f32; t * 24];
        maxpool_w3_elu(&c2, t, 3, 24, &mut p2);
        drop(c2);

        let mut out = vec![0.0f32; t * 24];
        self.norm.apply_slice(&p2, &mut out);
        out
    }
}

#[inline]
fn elu(x: f32) -> f32 {
    if x > 0.0 {
        x
    } else {
        x.exp() - 1.0
    }
}

/// Fast exact GELU: `0.5 * x * (1 + erf(x / sqrt(2)))` (Abramowitz & Stegun 7.1.26, max err 1.5e-7).
#[inline]
fn gelu(x: f32) -> f32 {
    let z = x * std::f32::consts::FRAC_1_SQRT_2;
    let a = z.abs();
    let t = 1.0 / (1.0 + 0.3275911 * a);
    let poly = t
        * (0.254829592
            + t * (-0.284496736 + t * (1.421413741 + t * (-1.453152027 + t * 1.061405429))));
    let erf = (1.0 - poly * (-a * a).exp()).copysign(z);
    0.5 * x * (1.0 + erf)
}

fn conv2d_forward(
    conv: &Conv2d,
    input: &[f32],
    h: usize,
    w: usize,
    pad_h: usize,
    pad_w: usize,
    output: &mut [f32],
) {
    let oh = h + 2 * pad_h - conv.kh + 1;
    let ow = w + 2 * pad_w - conv.kw + 1;
    let ic = conv.in_c;
    let oc = conv.out_c;
    let patch_dim = conv.kh * conv.kw * ic;

    // Im2col + SGEMM: much faster than nested scalar loops on Apple Silicon.
    let rows = oh * ow;
    let mut col = vec![0.0f32; rows * patch_dim];
    for yi in 0..oh {
        for xi in 0..ow {
            let row_off = (yi * ow + xi) * patch_dim;
            let mut p = row_off;
            for ky in 0..conv.kh {
                let sy = yi as isize + ky as isize - pad_h as isize;
                for kx in 0..conv.kw {
                    let sx = xi as isize + kx as isize - pad_w as isize;
                    if sy >= 0 && sy < h as isize && sx >= 0 && sx < w as isize {
                        let src = ((sy as usize) * w + (sx as usize)) * ic;
                        col[p..p + ic].copy_from_slice(&input[src..src + ic]);
                    }
                    p += ic;
                }
            }
        }
    }
    // col: [rows, patch_dim], conv.weight: [oc, patch_dim]
    unsafe {
        matrixmultiply::sgemm(
            rows,
            patch_dim,
            oc,
            1.0,
            col.as_ptr(),
            patch_dim as isize,
            1,
            conv.weight.as_ptr(),
            1,
            patch_dim as isize,
            0.0,
            output.as_mut_ptr(),
            oc as isize,
            1,
        );
    }
    for row in output.chunks_exact_mut(oc) {
        for c in 0..oc {
            row[c] += conv.bias[c];
        }
    }
}

fn maxpool_w3_elu(input: &[f32], h: usize, w: usize, c: usize, output: &mut [f32]) {
    let ow = w / 3;
    for y in 0..h {
        for ox in 0..ow {
            let x0 = (y * w + ox * 3) * c;
            let x1 = x0 + c;
            let x2 = x1 + c;
            let dst = (y * ow + ox) * c;
            for ch in 0..c {
                let m = input[x0 + ch].max(input[x1 + ch]).max(input[x2 + ch]);
                output[dst + ch] = elu(m);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Neighborhood Attention 1D & 2D (exact NATTEN v0.17 shifted-window semantics)
// ---------------------------------------------------------------------------

#[inline]
fn get_window_start(
    index: usize,
    length: usize,
    _kernel_size: usize,
    neighborhood: usize,
    dilation: usize,
) -> usize {
    let idx = index as isize;
    let len = length as isize;
    let nh = neighborhood as isize;
    let d = dilation.max(1) as isize;
    let dilation_idx = idx % d;
    let index_pdp = idx / d;
    let mut length_pdp = (len + d - 1) / d;
    let num_padded = length_pdp * d - len;
    if dilation_idx >= d - num_padded {
        length_pdp -= 1;
    }
    let mut start_idx = (index_pdp - nh).max(0);
    if index_pdp + nh >= length_pdp {
        start_idx += length_pdp - index_pdp - nh - 1;
    }
    (start_idx.max(0) * d + dilation_idx) as usize
}

#[inline]
fn get_pb_start(
    index: usize,
    length: usize,
    kernel_size: usize,
    neighborhood: usize,
    dilation: usize,
) -> usize {
    let i = index as isize;
    let l = length as isize;
    let k = kernel_size as isize;
    let nh = neighborhood as isize;
    let d = dilation as isize;
    if d <= 1 {
        let mut p = nh;
        if i < nh {
            p += nh - i;
        }
        if i + nh >= l {
            p += l - i - 1 - nh;
        }
        return p as usize;
    }
    if i - nh * d < 0 {
        return (k - 1 - (i / d)) as usize;
    }
    if i + nh * d >= l {
        return ((l - i - 1) / d) as usize;
    }
    nh as usize
}

struct NaModule {
    query: Linear,
    key: Linear,
    value: Linear,
    rpb: Vec<f32>, // 1D: [NUM_HEADS, 9], 2D: [NUM_HEADS, 9, 9]
    out_dense: Linear,
    dilation: usize,
}

impl NaModule {
    fn load(w: &mut NpzWeights, prefix: &str, dilation: usize) -> Result<Self, String> {
        Ok(Self {
            query: Linear::load(w, &format!("{prefix}.self.query"), DIM_EMBED, DIM_EMBED)?,
            key: Linear::load(w, &format!("{prefix}.self.key"), DIM_EMBED, DIM_EMBED)?,
            value: Linear::load(w, &format!("{prefix}.self.value"), DIM_EMBED, DIM_EMBED)?,
            rpb: w.take(&format!("{prefix}.self.rpb"))?,
            out_dense: Linear::load(w, &format!("{prefix}.output.dense"), DIM_EMBED, DIM_EMBED)?,
            dilation,
        })
    }

    /// 1D neighborhood attention on `[batch, t, 24]` -> `[batch, t, 24]`.
    fn forward_1d(&self, x: &[f32], batch: usize, t: usize) -> Vec<f32> {
        let rows = batch * t;
        let mut q = vec![0.0f32; rows * DIM_EMBED];
        let mut k = vec![0.0f32; rows * DIM_EMBED];
        let mut v = vec![0.0f32; rows * DIM_EMBED];
        self.query.apply(x, rows, &mut q);
        self.key.apply(x, rows, &mut k);
        self.value.apply(x, rows, &mut v);

        let scale = (HEAD_DIM as f32).powf(-0.5);
        let dil = self.dilation;
        let rpb_stride = 2 * KERNEL_SIZE - 1; // 9

        // Precompute window starts & pb starts once for 0..t.
        let mut starts = Vec::with_capacity(t);
        let mut pbs = Vec::with_capacity(t);
        for ti in 0..t {
            starts.push(get_window_start(ti, t, KERNEL_SIZE, NEIGHBORHOOD, dil));
            pbs.push(get_pb_start(ti, t, KERNEL_SIZE, NEIGHBORHOOD, dil));
        }

        let mut ctx = vec![0.0f32; rows * DIM_EMBED];
        for b in 0..batch {
            let base = b * t * DIM_EMBED;
            for ti in 0..t {
                let ni = starts[ti];
                let pi = pbs[ti];
                let q_row = base + ti * DIM_EMBED;
                for h in 0..NUM_HEADS {
                    let h_off = h * HEAD_DIM;
                    let rpb_h = h * rpb_stride + pi;
                    let mut scores = [0.0f32; KERNEL_SIZE];
                    let mut max_s = f32::NEG_INFINITY;
                    for ki in 0..KERNEL_SIZE {
                        let kt = ni + ki * dil;
                        let k_row = base + kt * DIM_EMBED + h_off;
                        let mut dot = 0.0f32;
                        for d in 0..HEAD_DIM {
                            dot += q[q_row + h_off + d] * k[k_row + d];
                        }
                        let s = dot * scale + self.rpb[rpb_h + ki];
                        scores[ki] = s;
                        if s > max_s {
                            max_s = s;
                        }
                    }
                    let mut sum_e = 0.0f32;
                    for s in &mut scores {
                        *s = (*s - max_s).exp();
                        sum_e += *s;
                    }
                    let inv_e = 1.0 / sum_e;
                    let out_row = q_row + h_off;
                    for d in 0..HEAD_DIM {
                        let mut acc = 0.0f32;
                        for ki in 0..KERNEL_SIZE {
                            let kt = ni + ki * dil;
                            acc += scores[ki] * inv_e * v[base + kt * DIM_EMBED + h_off + d];
                        }
                        ctx[out_row + d] = acc;
                    }
                }
            }
        }

        let mut out = vec![0.0f32; rows * DIM_EMBED];
        self.out_dense.apply(&ctx, rows, &mut out);
        out
    }

    /// 2D neighborhood attention on `[h_dim, w_dim, 24]` (N=1) -> `[h_dim, w_dim, 24]`.
    fn forward_2d(&self, x: &[f32], h_dim: usize, w_dim: usize) -> Vec<f32> {
        let rows = h_dim * w_dim;
        let mut q = vec![0.0f32; rows * DIM_EMBED];
        let mut k = vec![0.0f32; rows * DIM_EMBED];
        let mut v = vec![0.0f32; rows * DIM_EMBED];
        self.query.apply(x, rows, &mut q);
        self.key.apply(x, rows, &mut k);
        self.value.apply(x, rows, &mut v);

        let scale = (HEAD_DIM as f32).powf(-0.5);
        let rpb_s = 2 * KERNEL_SIZE - 1; // 9
        let rpb_plane = rpb_s * rpb_s; // 81

        let ni_arr: Vec<usize> = (0..h_dim)
            .map(|i| get_window_start(i, h_dim, KERNEL_SIZE, NEIGHBORHOOD, 1))
            .collect();
        let pi_arr: Vec<usize> = (0..h_dim)
            .map(|i| get_pb_start(i, h_dim, KERNEL_SIZE, NEIGHBORHOOD, 1))
            .collect();
        let nj_arr: Vec<usize> = (0..w_dim)
            .map(|j| get_window_start(j, w_dim, KERNEL_SIZE, NEIGHBORHOOD, 1))
            .collect();
        let pj_arr: Vec<usize> = (0..w_dim)
            .map(|j| get_pb_start(j, w_dim, KERNEL_SIZE, NEIGHBORHOOD, 1))
            .collect();

        let mut ctx = vec![0.0f32; rows * DIM_EMBED];
        for i in 0..h_dim {
            let ni = ni_arr[i];
            let pi = pi_arr[i];
            for j in 0..w_dim {
                let nj = nj_arr[j];
                let pj = pj_arr[j];
                let q_row = (i * w_dim + j) * DIM_EMBED;
                for h in 0..NUM_HEADS {
                    let h_off = h * HEAD_DIM;
                    let rpb_h = h * rpb_plane;
                    let mut scores = [0.0f32; KERNEL_SIZE * KERNEL_SIZE];
                    let mut max_s = f32::NEG_INFINITY;
                    let mut idx = 0;
                    for ki in 0..KERNEL_SIZE {
                        let k_i = ni + ki;
                        let rpb_row = rpb_h + (pi + ki) * rpb_s + pj;
                        for kj in 0..KERNEL_SIZE {
                            let k_j = nj + kj;
                            let k_row = (k_i * w_dim + k_j) * DIM_EMBED + h_off;
                            let mut dot = 0.0f32;
                            for d in 0..HEAD_DIM {
                                dot += q[q_row + h_off + d] * k[k_row + d];
                            }
                            let s = dot * scale + self.rpb[rpb_row + kj];
                            scores[idx] = s;
                            if s > max_s {
                                max_s = s;
                            }
                            idx += 1;
                        }
                    }
                    let mut sum_e = 0.0f32;
                    for s in &mut scores {
                        *s = (*s - max_s).exp();
                        sum_e += *s;
                    }
                    let inv_e = 1.0 / sum_e;
                    let mut acc = [0.0f32; HEAD_DIM];
                    let mut idx = 0;
                    for ki in 0..KERNEL_SIZE {
                        let k_i = ni + ki;
                        for kj in 0..KERNEL_SIZE {
                            let k_j = nj + kj;
                            let w_att = scores[idx] * inv_e;
                            let v_row = (k_i * w_dim + k_j) * DIM_EMBED + h_off;
                            for d in 0..HEAD_DIM {
                                acc[d] += w_att * v[v_row + d];
                            }
                            idx += 1;
                        }
                    }
                    let out_row = q_row + h_off;
                    ctx[out_row..out_row + HEAD_DIM].copy_from_slice(&acc);
                }
            }
        }

        let mut out = vec![0.0f32; rows * DIM_EMBED];
        self.out_dense.apply(&ctx, rows, &mut out);
        out
    }
}

struct TimeLayer {
    ln_before: LayerNorm,
    attn1: NaModule,
    attn2: NaModule,
    ln_after: LayerNorm, // dim = 48
    mlp_in: Linear,      // 48 -> 192
    mlp_out: Linear,     // 192 -> 24
    window_size: usize,  // 5 * dil * 2
}

impl TimeLayer {
    fn load(w: &mut NpzWeights, prefix: &str, dilation: usize) -> Result<Self, String> {
        Ok(Self {
            ln_before: LayerNorm::load(w, &format!("{prefix}.layernorm_before"), DIM_EMBED)?,
            attn1: NaModule::load(w, &format!("{prefix}.attention"), dilation)?,
            attn2: NaModule::load(w, &format!("{prefix}.attention2"), dilation * 2)?,
            ln_after: LayerNorm::load(w, &format!("{prefix}.layernorm_after"), DIM_EMBED * 2)?,
            mlp_in: Linear::load(w, &format!("{prefix}.intermediate.dense"), DIM_EMBED * 2, DIM_EMBED * 8)?,
            mlp_out: Linear::load(w, &format!("{prefix}.output.dense"), DIM_EMBED * 8, DIM_EMBED)?,
            window_size: KERNEL_SIZE * dilation * 2,
        })
    }

    /// Runs on `[NUM_STEMS, t, 24]` -> `[NUM_STEMS, t, 24]`.
    fn forward(&self, input: &[f32], t: usize) -> Vec<f32> {
        let mut normed = vec![0.0f32; NUM_STEMS * t * DIM_EMBED];
        self.ln_before.apply_slice(input, &mut normed);

        let t_pad = t.max(self.window_size);
        let padded = if t_pad > t {
            let mut p = vec![0.0f32; NUM_STEMS * t_pad * DIM_EMBED];
            for s in 0..NUM_STEMS {
                let src = s * t * DIM_EMBED;
                let dst = s * t_pad * DIM_EMBED;
                p[dst..dst + t * DIM_EMBED].copy_from_slice(&normed[src..src + t * DIM_EMBED]);
            }
            p
        } else {
            normed
        };

        let a1 = self.attn1.forward_1d(&padded, NUM_STEMS, t_pad);
        let a2 = self.attn2.forward_1d(&padded, NUM_STEMS, t_pad);
        drop(padded);

        let rows = NUM_STEMS * t;
        let mut cat = vec![0.0f32; rows * (DIM_EMBED * 2)];
        let mut shortcut = vec![0.0f32; rows * DIM_EMBED];
        for s in 0..NUM_STEMS {
            for ti in 0..t {
                let src_in = (s * t + ti) * DIM_EMBED;
                let src_a = (s * t_pad + ti) * DIM_EMBED;
                let dst_cat = (s * t + ti) * (DIM_EMBED * 2);
                for c in 0..DIM_EMBED {
                    let h1 = input[src_in + c] + a1[src_a + c];
                    let h2 = input[src_in + c] + a2[src_a + c];
                    cat[dst_cat + c] = h1;
                    cat[dst_cat + DIM_EMBED + c] = h2;
                    shortcut[src_in + c] = 0.5 * (h1 + h2);
                }
            }
        }
        drop(a1);
        drop(a2);

        let mut cat_norm = vec![0.0f32; rows * (DIM_EMBED * 2)];
        self.ln_after.apply_slice(&cat, &mut cat_norm);
        drop(cat);

        let mut mid = vec![0.0f32; rows * (DIM_EMBED * 8)];
        self.mlp_in.apply(&cat_norm, rows, &mut mid);
        drop(cat_norm);
        for v in &mut mid {
            *v = gelu(*v);
        }

        let mut out = vec![0.0f32; rows * DIM_EMBED];
        self.mlp_out.apply(&mid, rows, &mut out);
        for i in 0..out.len() {
            out[i] += shortcut[i];
        }
        out
    }
}

struct InstLayer {
    ln_before: LayerNorm,
    attn: NaModule,
    ln_after: LayerNorm,
    mlp_in: Linear,  // 24 -> 96
    mlp_out: Linear, // 96 -> 24
}

impl InstLayer {
    fn load(w: &mut NpzWeights, prefix: &str) -> Result<Self, String> {
        Ok(Self {
            ln_before: LayerNorm::load(w, &format!("{prefix}.layernorm_before"), DIM_EMBED)?,
            attn: NaModule::load(w, &format!("{prefix}.attention"), 1)?,
            ln_after: LayerNorm::load(w, &format!("{prefix}.layernorm_after"), DIM_EMBED)?,
            mlp_in: Linear::load(w, &format!("{prefix}.intermediate.dense"), DIM_EMBED, DIM_EMBED * 4)?,
            mlp_out: Linear::load(w, &format!("{prefix}.output.dense"), DIM_EMBED * 4, DIM_EMBED)?,
        })
    }

    /// Runs on `[NUM_STEMS, t, 24]` -> `[NUM_STEMS, t, 24]`.
    fn forward(&self, input: &[f32], t: usize) -> Vec<f32> {
        let mut normed = vec![0.0f32; NUM_STEMS * t * DIM_EMBED];
        self.ln_before.apply_slice(input, &mut normed);

        // H=4 < 5, so always pad H to 5 and W to max(t, 5).
        let h_pad = NUM_STEMS.max(KERNEL_SIZE); // 5
        let w_pad = t.max(KERNEL_SIZE);
        let mut padded = vec![0.0f32; h_pad * w_pad * DIM_EMBED];
        for s in 0..NUM_STEMS {
            let src = s * t * DIM_EMBED;
            let dst = s * w_pad * DIM_EMBED;
            padded[dst..dst + t * DIM_EMBED].copy_from_slice(&normed[src..src + t * DIM_EMBED]);
        }
        drop(normed);

        let a = self.attn.forward_2d(&padded, h_pad, w_pad);
        drop(padded);

        let rows = NUM_STEMS * t;
        let mut h = vec![0.0f32; rows * DIM_EMBED];
        for s in 0..NUM_STEMS {
            for ti in 0..t {
                let src_in = (s * t + ti) * DIM_EMBED;
                let src_a = (s * w_pad + ti) * DIM_EMBED;
                for c in 0..DIM_EMBED {
                    h[src_in + c] = input[src_in + c] + a[src_a + c];
                }
            }
        }
        drop(a);

        let mut h_norm = vec![0.0f32; rows * DIM_EMBED];
        self.ln_after.apply_slice(&h, &mut h_norm);

        let mut mid = vec![0.0f32; rows * (DIM_EMBED * 4)];
        self.mlp_in.apply(&h_norm, rows, &mut mid);
        drop(h_norm);
        for v in &mut mid {
            *v = gelu(*v);
        }

        let mut out = vec![0.0f32; rows * DIM_EMBED];
        self.mlp_out.apply(&mid, rows, &mut out);
        for i in 0..out.len() {
            out[i] += h[i];
        }
        out
    }
}

struct Block {
    time: TimeLayer,
    inst: InstLayer,
}

struct FoldModel {
    embeddings: Embeddings,
    layers: Vec<Block>,
    norm: LayerNorm,
    section_head: Linear,  // 96 -> 1
    function_head: Linear, // 96 -> 10
}

impl FoldModel {
    fn load(path: &Path) -> Result<Self, String> {
        let mut w = NpzWeights::load(path)?;
        let embeddings = Embeddings::load(&mut w)?;
        let mut layers = Vec::with_capacity(DEPTH);
        for i in 0..DEPTH {
            let dil = (1usize << i).min(DILATION_MAX);
            let time = TimeLayer::load(&mut w, &format!("encoder.layers.{i}.timelayer"), dil)?;
            let inst = InstLayer::load(&mut w, &format!("encoder.layers.{i}.instlayer"))?;
            layers.push(Block { time, inst });
        }
        let norm = LayerNorm::load(&mut w, "norm", DIM_EMBED)?;
        let section_head = Linear::load(
            &mut w,
            "section_classifier.classifier",
            NUM_STEMS * DIM_EMBED,
            1,
        )?;
        let function_head = Linear::load(
            &mut w,
            "function_classifier.classifier",
            NUM_STEMS * DIM_EMBED,
            NUM_LABELS,
        )?;
        Ok(Self {
            embeddings,
            layers,
            norm,
            section_head,
            function_head,
        })
    }

    /// Runs one fold on `specs: &[Vec<f32>; 4]` (each `[t * 81]`).
    /// Returns `(logits_section: Vec<f32>[t], logits_function: Vec<f32>[t * 10])`.
    fn forward(&self, specs: &[Vec<f32>; NUM_STEMS], t: usize) -> (Vec<f32>, Vec<f32>) {
        let mut h = Vec::with_capacity(NUM_STEMS * t * DIM_EMBED);
        for s in 0..NUM_STEMS {
            h.extend_from_slice(&self.embeddings.forward_stem(&specs[s], t));
        }
        for block in &self.layers {
            h = block.time.forward(&h, t);
            h = block.inst.forward(&h, t);
        }
        let mut h_norm = vec![0.0f32; NUM_STEMS * t * DIM_EMBED];
        self.norm.apply_slice(&h, &mut h_norm);
        drop(h);

        // Transpose [K=4, T, C=24] -> [T, K*C=96]
        let kc = NUM_STEMS * DIM_EMBED;
        let mut flat = vec![0.0f32; t * kc];
        for ti in 0..t {
            let dst_t = ti * kc;
            for s in 0..NUM_STEMS {
                let src = (s * t + ti) * DIM_EMBED;
                let dst = dst_t + s * DIM_EMBED;
                flat[dst..dst + DIM_EMBED].copy_from_slice(&h_norm[src..src + DIM_EMBED]);
            }
        }
        drop(h_norm);

        let mut logits_sec = vec![0.0f32; t];
        self.section_head.apply(&flat, t, &mut logits_sec);
        let mut logits_fn = vec![0.0f32; t * NUM_LABELS];
        self.function_head.apply(&flat, t, &mut logits_fn);
        (logits_sec, logits_fn)
    }
}

// ---------------------------------------------------------------------------
// 81-bin Logarithmic Filtered Spectrogram (100% madmom / allin1 parity)
// ---------------------------------------------------------------------------

struct Filterbank {
    /// Sparse per-band `(start_bin, weights)` for all 81 bands.
    bands: Vec<(usize, Vec<f32>)>,
}

fn build_filterbank(sample_rate: u32) -> Filterbank {
    let num_fft_bins = SPEC_FRAME_SIZE / 2; // 1024
    let sr = sample_rate as f64;
    let bin_freqs: Vec<f64> = (0..num_fft_bins)
        .map(|i| i as f64 * sr / SPEC_FRAME_SIZE as f64)
        .collect();

    let left = ((SPEC_FMIN / SPEC_FREF).log2() * SPEC_NUM_BANDS as f64).floor() as i32;
    let right = ((SPEC_FMAX / SPEC_FREF).log2() * SPEC_NUM_BANDS as f64).ceil() as i32;
    let mut freqs = Vec::new();
    for k in left..right {
        let f = SPEC_FREF * 2.0f64.powf(k as f64 / SPEC_NUM_BANDS as f64);
        if f >= SPEC_FMIN && f <= SPEC_FMAX {
            freqs.push(f);
        }
    }

    let mut bins: Vec<usize> = freqs
        .iter()
        .map(|&f| {
            let pos = bin_freqs.partition_point(|&bf| bf < f);
            let idx = pos.clamp(1, num_fft_bins - 1);
            let l = bin_freqs[idx - 1];
            let r = bin_freqs[idx];
            if f - l < r - f {
                idx - 1
            } else {
                idx
            }
        })
        .collect();
    bins.sort_unstable();
    bins.dedup();

    let mut bands = Vec::with_capacity(bins.len().saturating_sub(2));
    for idx in 0..bins.len().saturating_sub(2) {
        let start = bins[idx];
        let mut center = bins[idx + 1];
        let mut stop = bins[idx + 2];
        if stop - start < 2 {
            center = start;
            stop = start + 1;
        }
        let rel_center = center - start;
        let rel_stop = stop - start;
        let mut weights = vec![0.0f32; rel_stop];
        for i in 0..rel_center {
            weights[i] = i as f32 / rel_center as f32;
        }
        let fall = rel_stop - rel_center;
        for i in 0..fall {
            weights[rel_center + i] = 1.0 - i as f32 / fall as f32;
        }
        let sum: f32 = weights.iter().sum();
        if sum > 0.0 {
            for w in &mut weights {
                *w /= sum;
            }
        }
        bands.push((start, weights));
    }
    Filterbank { bands }
}

fn compute_log_spectrogram(mono: &[f32], sample_rate: u32, fb: &Filterbank) -> Vec<f32> {
    let hop = sample_rate as f64 / SPEC_FPS as f64;
    let num_frames = ((mono.len() as f64) / hop).ceil().max(1.0) as usize;
    let num_bands = fb.bands.len();
    let half = SPEC_FRAME_SIZE / 2;

    // np.hanning(2048): 0.5 - 0.5 * cos(2*pi*n/(N-1))
    let window: Vec<f32> = (0..SPEC_FRAME_SIZE)
        .map(|n| {
            let a = 2.0 * std::f64::consts::PI * n as f64 / (SPEC_FRAME_SIZE - 1) as f64;
            (0.5 - 0.5 * a.cos()) as f32
        })
        .collect();

    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(SPEC_FRAME_SIZE);
    let mut scratch = vec![Complex::new(0.0f32, 0.0f32); fft.get_inplace_scratch_len()];
    let mut buf = vec![Complex::new(0.0f32, 0.0f32); SPEC_FRAME_SIZE];
    let mut mag = vec![0.0f32; half];
    let mut out = vec![0.0f32; num_frames * num_bands];

    let n_samples = mono.len() as isize;
    for fi in 0..num_frames {
        let ref_sample = (fi as f64 * hop) as isize;
        let start = ref_sample - half as isize;
        for j in 0..SPEC_FRAME_SIZE {
            let idx = start + j as isize;
            let s = if idx >= 0 && idx < n_samples {
                mono[idx as usize]
            } else {
                0.0
            };
            buf[j] = Complex::new(s * window[j], 0.0);
        }
        fft.process_with_scratch(&mut buf, &mut scratch);
        for k in 0..half {
            mag[k] = buf[k].norm();
        }
        let row = fi * num_bands;
        for (b_idx, (b_start, weights)) in fb.bands.iter().enumerate() {
            let mut sum = 0.0f32;
            for (k, &w) in weights.iter().enumerate() {
                let bin = *b_start + k;
                if bin < half {
                    sum += mag[bin] * w;
                }
            }
            out[row + b_idx] = (sum + 1.0).log10();
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Post-processing (exact functional_mlx.py + helpers.py parity)
// ---------------------------------------------------------------------------

fn postprocess_segments(
    logits_section: &[f32],
    logits_function: &[f32], // [t * 10]
    t: usize,
) -> Vec<Segment> {
    if t == 0 {
        return Vec::new();
    }
    // 1. Sigmoid on section logits
    let raw_sec: Vec<f32> = logits_section
        .iter()
        .map(|&x| 1.0 / (1.0 + (-x).exp()))
        .collect();

    // 2. Local maxima window (filter_size = 4 * 24 + 1 = 97)
    let half_w = 2 * MIN_HOPS_PER_BEAT; // 48
    let mut prob_sec = vec![0.0f32; t];
    for i in 0..t {
        let lo = i.saturating_sub(half_w);
        let hi = (i + half_w + 1).min(t);
        let mut mx = f32::NEG_INFINITY;
        for &v in &raw_sec[lo..hi] {
            if v > mx {
                mx = v;
            }
        }
        if raw_sec[i] == mx {
            prob_sec[i] = raw_sec[i];
        }
    }

    // 3. Softmax on function logits per frame -> prob_fn[t * 10]
    let mut prob_fn = vec![0.0f32; t * NUM_LABELS];
    for i in 0..t {
        let row = &logits_function[i * NUM_LABELS..(i + 1) * NUM_LABELS];
        let max_v = row.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let mut sum_e = 0.0f32;
        for c in 0..NUM_LABELS {
            let e = (row[c] - max_v).exp();
            prob_fn[i * NUM_LABELS + c] = e;
            sum_e += e;
        }
        let inv = 1.0 / sum_e;
        for c in 0..NUM_LABELS {
            prob_fn[i * NUM_LABELS + c] *= inv;
        }
    }

    // 4. Peak picking: window_past = 12 * 100 = 1200, window_future = 12 * 100 = 1200
    let wp = 12 * SPEC_FPS;
    let wf = 12 * SPEC_FPS;
    // Prefix sum for O(1) window means (zero-padded outside 0..t).
    let mut pref = vec![0.0f64; t + 1];
    for i in 0..t {
        pref[i + 1] = pref[i] + prob_sec[i] as f64;
    }

    let mut boundary_indices = Vec::new();
    for i in 0..t {
        let v = prob_sec[i];
        if v <= 0.0 {
            continue;
        }
        let lo = i.saturating_sub(wp);
        let hi = (i + wf + 1).min(t);
        let mut mx = 0.0f32;
        for &x in &prob_sec[lo..hi] {
            if x > mx {
                mx = x;
            }
        }
        if v != mx {
            continue;
        }
        // Past mean over [i - wp, i) zero-padded to length wp
        let past_sum = pref[i] - pref[i.saturating_sub(wp)];
        let past_mean = past_sum / wp as f64;
        // Future mean over (i, i + wf] zero-padded to length wf
        let fut_lo = (i + 1).min(t);
        let fut_hi = (i + 1 + wf).min(t);
        let fut_sum = pref[fut_hi] - pref[fut_lo];
        let fut_mean = fut_sum / wf as f64;
        let strength = v as f64 - 0.5 * (past_mean + fut_mean);
        if strength > 0.0 && i > 0 {
            boundary_indices.push(i);
        }
    }

    let duration = t as f64 / SPEC_FPS as f64;
    let mut cuts = Vec::with_capacity(boundary_indices.len() + 2);
    cuts.push(0usize);
    cuts.extend_from_slice(&boundary_indices);
    if *cuts.last().unwrap() < t {
        cuts.push(t);
    }

    let mut segments = Vec::with_capacity(cuts.len().saturating_sub(1));
    for win in cuts.windows(2) {
        let (a, b) = (win[0], win[1]);
        if b <= a {
            continue;
        }
        let mut sums = [0.0f64; NUM_LABELS];
        for i in a..b {
            let row = &prob_fn[i * NUM_LABELS..(i + 1) * NUM_LABELS];
            for c in 0..NUM_LABELS {
                sums[c] += row[c] as f64;
            }
        }
        let mut best_c = 0;
        let mut best_v = f64::NEG_INFINITY;
        for c in 0..NUM_LABELS {
            if sums[c] > best_v {
                best_v = sums[c];
                best_c = c;
            }
        }
        let start = a as f64 / SPEC_FPS as f64;
        let end = if b == t {
            duration
        } else {
            b as f64 / SPEC_FPS as f64
        };
        segments.push(Segment {
            start,
            end,
            label: HARMONIX_LABELS[best_c],
        });
    }
    segments
}

// ---------------------------------------------------------------------------
// Ensemble loader & public API
// ---------------------------------------------------------------------------

fn find_weight(name: &str) -> Result<PathBuf, String> {
    // 1. Check openDJ's own models dir first.
    if let Some(p) = separation::model(name) {
        return Ok(p);
    }
    // 2. Reuse local ~/.cache/all-in-one-mlx/weights if already cached.
    if let Some(home) = std::env::var_os("HOME") {
        let local = PathBuf::from(home)
            .join(".cache/all-in-one-mlx/weights")
            .join(name);
        if local.is_file() {
            return Ok(local);
        }
    }
    // 3. Download via openDJ's verified model fetcher.
    model_or_fetch(name, &MODELS)
}

fn load_ensemble(report: &dyn Fn(Stage)) -> Result<Arc<Vec<FoldModel>>, String> {
    static ENSEMBLE: OnceLock<Arc<Vec<FoldModel>>> = OnceLock::new();
    if let Some(e) = ENSEMBLE.get() {
        return Ok(e.clone());
    }
    let need_download = MODELS.iter().any(|(name, _)| {
        separation::model(name).is_none()
            && std::env::var_os("HOME").is_none_or(|h| {
                !PathBuf::from(h)
                    .join(".cache/all-in-one-mlx/weights")
                    .join(name)
                    .is_file()
            })
    });
    if need_download {
        report(Stage::Downloading);
    }
    let mut paths = Vec::with_capacity(MODELS.len());
    for (name, _) in MODELS {
        paths.push(find_weight(name)?);
    }
    let folds: Result<Vec<FoldModel>, String> = paths
        .par_iter()
        .map(|p| FoldModel::load(p))
        .collect();
    let arc = Arc::new(folds?);
    let _ = ENSEMBLE.set(arc.clone());
    Ok(arc)
}

fn decode_mono(path: &Path) -> Result<(Vec<f32>, u32), String> {
    let audio = Decoder::open(path)
        .map_err(|e| format!("open {}: {e}", path.display()))?
        .run(|_| true)
        .map_err(|e| format!("decode {}: {e}", path.display()))?;
    let mut mono = Vec::with_capacity(audio.len());
    for i in 0..audio.len() {
        let [l, r] = audio.frame(i);
        mono.push(0.5 * (l + r));
    }
    Ok((mono, audio.sample_rate))
}

/// Loads the 4 stems for `path` in `allin1` order (`[bass, drums, other, vocals]`),
/// reusing openDJ's cached HQ stems or running HTDemucs separation if not yet cached.
fn load_stems_for_allin1(
    path: &Path,
    report: &dyn Fn(Stage),
) -> Result<([Vec<f32>; NUM_STEMS], u32), String> {
    let source = match stems::find(path) {
        Some(StemSource::Files(files)) if files.len() == 4 => StemSource::Files(files),
        _ => {
            report(Stage::Separating);
            separation::separate_hq(path)?
        }
    };
    let StemSource::Files(files) = source else {
        return Err("allin1 requires separated 4-stem files".into());
    };
    // openDJ's separated_files order: [0: drums, 1: bass, 2: other, 3: vocals]
    // Note: on v1.0 separations, files[2] (other.flac) may be omitted and derived
    // as original - drums - bass - vocals.
    let (drums, sr) = decode_mono(&files[0])?;
    let (bass, _) = decode_mono(&files[1])?;
    let (vocals, _) = decode_mono(&files[3])?;
    let other = if files[2].is_file() {
        decode_mono(&files[2])?.0
    } else {
        let (orig_raw, orig_sr) = decode_mono(path)?;
        let orig = if orig_sr != sr {
            opendj_separation::resample(&orig_raw, orig_sr, sr)?
        } else {
            orig_raw
        };
        let n = orig.len().min(drums.len()).min(bass.len()).min(vocals.len());
        (0..n)
            .map(|i| orig[i] - drums[i] - bass[i] - vocals[i])
            .collect()
    };
    // Ensure equal length across all 4 stems.
    let n = bass.len().min(drums.len()).min(other.len()).min(vocals.len());
    Ok((
        [
            bass[..n].to_vec(),
            drums[..n].to_vec(),
            other[..n].to_vec(),
            vocals[..n].to_vec(),
        ],
        sr,
    ))
}

/// Runs the full 8-fold `allin1` ensemble on pre-loaded `[bass, drums, other, vocals]` stems.
pub fn analyze_stems(
    stems_bdov: &[Vec<f32>; NUM_STEMS],
    sample_rate: u32,
    report: &dyn Fn(Stage),
) -> Result<Vec<Segment>, String> {
    let ensemble = load_ensemble(report)?;
    report(Stage::Analyzing);

    // `allin1` was trained at 44.1 kHz (hop = 441 samples = 100 FPS, giving
    // exactly 81 log-filterbank bands between 30 Hz and 17 kHz). Resample
    // stems at other rates (e.g. 48 kHz / 96 kHz) to 44.1 kHz before STFT.
    let resampled_storage: Option<Vec<Vec<f32>>> = if sample_rate != SPEC_SAMPLE_RATE {
        let res: Result<Vec<Vec<f32>>, String> = stems_bdov
            .par_iter()
            .map(|s| opendj_separation::resample(s, sample_rate, SPEC_SAMPLE_RATE))
            .collect();
        let mut vecs = res?;
        let min_len = vecs.iter().map(Vec::len).min().unwrap_or(0);
        for v in &mut vecs {
            v.truncate(min_len);
        }
        Some(vecs)
    } else {
        None
    };
    let stems_44k: [&[f32]; NUM_STEMS] = match &resampled_storage {
        Some(v) => [&v[0], &v[1], &v[2], &v[3]],
        None => [
            &stems_bdov[0],
            &stems_bdov[1],
            &stems_bdov[2],
            &stems_bdov[3],
        ],
    };

    let fb = build_filterbank(SPEC_SAMPLE_RATE);
    let specs_vec: Vec<Vec<f32>> = stems_44k
        .par_iter()
        .map(|s| compute_log_spectrogram(s, SPEC_SAMPLE_RATE, &fb))
        .collect();
    let num_bands = fb.bands.len();
    if num_bands != 81 {
        return Err(format!("expected 81 log-filterbank bands, got {num_bands}"));
    }
    let t = specs_vec[0].len() / num_bands;
    let specs: [Vec<f32>; NUM_STEMS] = specs_vec
        .try_into()
        .map_err(|_| "expected 4 stem spectrograms")?;

    let fold_outs: Vec<(Vec<f32>, Vec<f32>)> = ensemble
        .par_iter()
        .map(|fold| fold.forward(&specs, t))
        .collect();

    let n_folds = fold_outs.len() as f32;
    let mut avg_sec = vec![0.0f32; t];
    let mut avg_fn = vec![0.0f32; t * NUM_LABELS];
    for (sec, func) in &fold_outs {
        for i in 0..t {
            avg_sec[i] += sec[i] / n_folds;
        }
        for i in 0..t * NUM_LABELS {
            avg_fn[i] += func[i] / n_folds;
        }
    }

    Ok(postprocess_segments(&avg_sec, &avg_fn, t))
}

/// Runs `allin1` structure analysis on an audio file (reusing cached HQ stems if present).
pub fn analyze_file(path: &Path, report: &dyn Fn(Stage)) -> Result<Vec<Segment>, String> {
    let (stems_bdov, sr) = load_stems_for_allin1(path, report)?;
    analyze_stems(&stems_bdov, sr, report)
}

/// Converts `allin1` raw segments into openDJ `Phrase`s, snapped to `track`'s
/// beatgrid when available, with consecutive identical labels merged.
pub fn segments_to_phrases(segments: &[Segment], track: Option<&Track>) -> Vec<Phrase> {
    let snap = |sec: f64| -> f64 {
        let Some(t) = track.filter(|t| t.bpm > 0.0) else {
            return sec;
        };
        if sec <= 0.5 {
            return 0.0;
        }
        // Snap to nearest bar line if within 1.5 beats, else nearest beat.
        let beat = t.beat_at(sec);
        let nearest_bar = (beat / 4.0).round() * 4.0;
        let chosen = if (beat - nearest_bar).abs() <= 1.5 {
            nearest_bar
        } else {
            beat.round()
        };
        t.seconds_at(chosen).max(0.0)
    };

    let mut out: Vec<Phrase> = Vec::new();
    for seg in segments {
        let dur = seg.end - seg.start;
        // Skip tiny silence "start" / "end" slivers (< 1.5s at track edges).
        if matches!(seg.label, "start" | "end") && dur < 1.5 {
            continue;
        }
        let kind = match seg.label {
            "start" | "intro" => PhraseKind::Intro,
            "end" | "outro" => PhraseKind::Outro,
            "verse" => PhraseKind::Verse,
            "chorus" => PhraseKind::Chorus,
            "break" | "bridge" => PhraseKind::Breakdown,
            "inst" | "solo" => PhraseKind::Drop,
            _ => PhraseKind::Verse,
        };
        let start = if out.is_empty() { 0.0 } else { snap(seg.start) };
        if let Some(last) = out.last() {
            if last.kind == kind || (start - last.start).abs() < 1.5 {
                continue;
            }
        }
        out.push(Phrase {
            start,
            kind,
            energy: 0,
        });
    }
    out
}

/// Converts `allin1` phrases into authoritative (`detected = false`) openDJ markers.
pub fn to_ai_markers(phrases: &[Phrase], duration: f64) -> Vec<Marker> {
    phrases
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let end = phrases
                .get(i + 1)
                .map(|n| n.start)
                .or_else(|| (duration > p.start).then_some(duration));
            Marker {
                kind: MarkerKind::Phrase,
                seconds: p.start,
                end,
                name: p.kind.name().to_string(),
                color: None,
                // Authoritative AI phrases (stored with source = "allin1") so
                // energy-based phrases::detect() never overwrites them.
                detected: false,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filterbank_has_81_bands_at_44100() {
        let fb = build_filterbank(44100);
        assert_eq!(fb.bands.len(), 81);
    }

    #[test]
    fn natten_window_semantics_match_reference() {
        // Length 5, kernel 5, dilation 1: every position sees [0..5)
        for i in 0..5 {
            assert_eq!(get_window_start(i, 5, 5, 2, 1), 0);
            assert_eq!(get_pb_start(i, 5, 5, 2, 1), 4 - i);
        }
        // Dilation 2, length 20
        assert_eq!(get_window_start(0, 20, 5, 2, 2), 0);
        assert_eq!(get_window_start(1, 20, 5, 2, 2), 1);
        assert_eq!(get_window_start(4, 20, 5, 2, 2), 0);
        assert_eq!(get_window_start(6, 20, 5, 2, 2), 2);
        assert_eq!(get_pb_start(0, 20, 5, 2, 2), 4);
        assert_eq!(get_pb_start(6, 20, 5, 2, 2), 2);
    }

    #[test]
    fn segments_map_and_merge_cleanly() {
        let segs = vec![
            Segment { start: 0.0, end: 0.3, label: "start" },
            Segment { start: 0.3, end: 19.0, label: "intro" },
            Segment { start: 19.0, end: 40.0, label: "verse" },
            Segment { start: 40.0, end: 60.0, label: "verse" },
            Segment { start: 60.0, end: 82.0, label: "chorus" },
            Segment { start: 82.0, end: 100.0, label: "outro" },
            Segment { start: 100.0, end: 101.0, label: "end" },
        ];
        let p = segments_to_phrases(&segs, None);
        let kinds: Vec<PhraseKind> = p.iter().map(|x| x.kind).collect();
        assert_eq!(
            kinds,
            vec![
                PhraseKind::Intro,
                PhraseKind::Verse,
                PhraseKind::Chorus,
                PhraseKind::Outro
            ]
        );
        assert_eq!(p[0].start, 0.0);
    }

    /// Optional integration benchmark against local stems & cached weights
    /// (run with `cargo test -p opendj-engine --profile fast allin1::tests::benchmark_local_tracks -- --ignored --nocapture`).
    #[test]
    #[ignore]
    fn benchmark_local_tracks() {
        let bench_root = Path::new(
            "/Users/omlxgui/.gemini/antigravity-cli/brain/3c5e71dd-a37f-40a1-9d70-cc61eeeca893/scratch/allin1_bench",
        );
        let names = [
            "Adagio! - NY to Philly",
            "The East Flatbush Project - A Madman's Dream - Dirty",
        ];
        for name in names {
            let dir = bench_root.join("demix/htdemucs").join(name);
            if !dir.is_dir() {
                continue;
            }
            let (bass, sr) = decode_mono(&dir.join("bass.wav")).unwrap();
            let (drums, _) = decode_mono(&dir.join("drums.wav")).unwrap();
            let (other, _) = decode_mono(&dir.join("other.wav")).unwrap();
            let (vocals, _) = decode_mono(&dir.join("vocals.wav")).unwrap();
            let n = bass.len().min(drums.len()).min(other.len()).min(vocals.len());
            let stems = [
                bass[..n].to_vec(),
                drums[..n].to_vec(),
                other[..n].to_vec(),
                vocals[..n].to_vec(),
            ];

            // Compare spectrogram against reference .npy if present.
            let ref_spec_path = bench_root.join("spec").join(format!("{name}.npy"));
            if ref_spec_path.is_file() {
                let ref_bytes = std::fs::read(&ref_spec_path).unwrap();
                let ref_spec = parse_npy_f32(&ref_bytes).unwrap();
                let fb = build_filterbank(sr);
                let mut our_spec = Vec::new();
                for s in &stems {
                    our_spec.extend_from_slice(&compute_log_spectrogram(s, sr, &fb));
                }
                let ref_t = ref_spec.len() / (4 * 81);
                let our_t = our_spec.len() / (4 * 81);
                let min_t = ref_t.min(our_t);
                let mut max_diff = 0.0f32;
                let mut sum_sq = 0.0f64;
                for st in 0..4 {
                    for frame in 0..min_t {
                        for b in 0..81 {
                            let r = ref_spec[(st * ref_t + frame) * 81 + b];
                            let o = our_spec[(st * our_t + frame) * 81 + b];
                            let d = (r - o).abs();
                            if d > max_diff {
                                max_diff = d;
                            }
                            sum_sq += (d as f64) * (d as f64);
                        }
                    }
                }
                let rmse = (sum_sq / (4 * min_t * 81) as f64).sqrt();
                eprintln!(
                    "  [spec parity] ref_t={ref_t} our_t={our_t} max_diff={max_diff:.5} rmse={rmse:.5}"
                );
                // Also run the 8-fold ensemble directly on ref_spec to isolate neural net parity.
                let ensemble = load_ensemble(&|_| {}).unwrap();
                let ref_specs: [Vec<f32>; NUM_STEMS] = std::array::from_fn(|s| {
                    ref_spec[s * ref_t * 81..(s + 1) * ref_t * 81].to_vec()
                });
                let fold_outs: Vec<(Vec<f32>, Vec<f32>)> = ensemble
                    .par_iter()
                    .map(|fold| fold.forward(&ref_specs, ref_t))
                    .collect();
                let n_folds = fold_outs.len() as f32;
                let mut avg_sec = vec![0.0f32; ref_t];
                let mut avg_fn = vec![0.0f32; ref_t * NUM_LABELS];
                for (sec, func) in &fold_outs {
                    for i in 0..ref_t {
                        avg_sec[i] += sec[i] / n_folds;
                    }
                    for i in 0..ref_t * NUM_LABELS {
                        avg_fn[i] += func[i] / n_folds;
                    }
                }
                let ref_segs = postprocess_segments(&avg_sec, &avg_fn, ref_t);
                eprintln!("  [on ref_spec] {} segments:", ref_segs.len());
                for s in &ref_segs {
                    eprintln!("    {:02}:{:05.2} -> {:02}:{:05.2}  {}", (s.start / 60.0) as u32, s.start % 60.0, (s.end / 60.0) as u32, s.end % 60.0, s.label);
                }
            }

            let t0 = std::time::Instant::now();
            let segs = analyze_stems(&stems, sr, &|st| eprintln!("  [{:?}] {}", st, name)).unwrap();
            let elapsed = t0.elapsed();
            eprintln!("\n=== RUST allin1: {} ({:.2}s) ===", name, elapsed.as_secs_f64());
            for s in &segs {
                eprintln!(
                    "  {:02}:{:05.2} -> {:02}:{:05.2} ({:5.1}s)  {}",
                    (s.start / 60.0) as u32,
                    s.start % 60.0,
                    (s.end / 60.0) as u32,
                    s.end % 60.0,
                    s.end - s.start,
                    s.label
                );
            }
        }
    }
}
