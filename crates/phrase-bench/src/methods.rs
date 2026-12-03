//! Other ways to find where phrases start, to compare with openDJ's own
//! (a fit of piecewise-constant band levels with an 8/16-bar length
//! prior). All work on the same bars ([`BarFeatures`]) and hand their cuts
//! to the same labelling ([`phrases::from_cuts`]), so only the cuts differ.
//!
//! - `fixed-N`: a cut every N bars from the first bar line, the grid
//!   arithmetic phrase counters use.
//! - `foote`: Foote's checkerboard novelty on a self-similarity matrix of
//!   all bar features (bands, kick, chroma), peaks picked at least 8 bars
//!   apart (Foote 2000; MSAF "foote").
//! - `dp-full`: openDJ's fit, but over all bar features at once (chroma and
//!   kick as dimensions of the fit, not as a bonus on cuts).
//! - `scluster`: Laplacian spectral clustering of a bar recurrence graph
//!   (McFee & Ellis 2014; MSAF "scluster"): bars that sound alike, near or
//!   far, share a cluster; a cut where the cluster changes.

use opendj_engine::phrases::{self, BarFeatures, Params, Phrase};

/// Each bar as one vector: weighted bands, kick, then chroma scaled by
/// `chroma_weight` (zeros without chroma).
fn vectors(f: &BarFeatures, chroma_weight: f32) -> Vec<Vec<f32>> {
    let w = [1.5f32, 1.0, 0.7];
    (0..f.levels.len())
        .map(|i| {
            let mut v: Vec<f32> = (0..3).map(|k| w[k] * f.levels[i][k]).collect();
            v.push(f.kicks[i].min(2.0));
            match &f.chroma {
                Some(c) => v.extend(c[i].iter().map(|x| x * chroma_weight)),
                None => v.extend([0.0; 12]),
            }
            v
        })
        .collect()
}

fn dist2(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| (x - y) * (x - y)).sum()
}

pub fn fixed(f: &BarFeatures, every: usize) -> Vec<Phrase> {
    let cuts: Vec<usize> = (0..f.levels.len()).step_by(every).collect();
    phrases::from_cuts(f, &cuts, false)
}

/// Foote novelty on a Gaussian-similarity SSM, kernel `half` bars each way.
pub fn foote(f: &BarFeatures, snap: bool) -> Vec<Phrase> {
    let v = vectors(f, 0.6);
    let n = v.len();
    let half = 8usize;
    // Similarity scale: the median squared distance between neighbours,
    // so the kernel adapts to how much the track moves.
    let mut near: Vec<f32> = (1..n).map(|i| dist2(&v[i - 1], &v[i])).collect();
    near.sort_by(f32::total_cmp);
    let mut all: Vec<f32> = Vec::new();
    for i in 0..n {
        for j in (i + 1..n).step_by(3) {
            all.push(dist2(&v[i], &v[j]));
        }
    }
    all.sort_by(f32::total_cmp);
    let scale = all.get(all.len() / 2).copied().unwrap_or(1.0).max(1e-4);
    let sim = |i: usize, j: usize| (-dist2(&v[i], &v[j]) / scale).exp();
    let mut nov = vec![0f32; n];
    for (c, o) in nov.iter_mut().enumerate().take(n).skip(1) {
        let mut s = 0.0;
        let mut wsum = 0.0;
        for a in c.saturating_sub(half)..(c + half).min(n) {
            for b in c.saturating_sub(half)..(c + half).min(n) {
                let (da, db) = (a as f32 + 0.5 - c as f32, b as f32 + 0.5 - c as f32);
                let g = (-(da * da + db * db) / (2.0 * (half as f32 / 2.0).powi(2))).exp();
                let sign = if (a < c) == (b < c) { 1.0 } else { -1.0 };
                s += sign * g * sim(a, b);
                wsum += g;
            }
        }
        *o = (s / wsum.max(1e-6)).max(0.0);
    }
    let mean = nov.iter().sum::<f32>() / n as f32;
    let sd = (nov.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / n as f32).sqrt();
    let thresh = mean + 0.3 * sd;
    // Local maxima over ±4 bars above the threshold, strongest first,
    // kept at least 8 bars apart (4 from the ends).
    let mut peaks: Vec<usize> = (4..n.saturating_sub(4))
        .filter(|&i| {
            nov[i] > thresh && (i.saturating_sub(4)..(i + 5).min(n)).all(|j| nov[j] <= nov[i])
        })
        .collect();
    peaks.sort_by(|a, b| nov[*b].total_cmp(&nov[*a]));
    let mut cuts: Vec<usize> = vec![0];
    for p in peaks {
        if cuts
            .iter()
            .all(|&c| c.abs_diff(p) >= 8 || (c == 0 && p >= 4))
        {
            cuts.push(p);
        }
    }
    cuts.sort();
    phrases::from_cuts(f, &cuts, snap)
}

/// openDJ's DP over all bar features.
pub fn dp_full(f: &BarFeatures, per_section: f32, chroma_weight: f32) -> Vec<Phrase> {
    let v = vectors(f, chroma_weight);
    let n = v.len();
    let d = v[0].len();
    let mut s1 = vec![vec![0f32; d]; n + 1];
    let mut s2 = vec![0f32; n + 1];
    for i in 0..n {
        for k in 0..d {
            s1[i + 1][k] = s1[i][k] + v[i][k];
        }
        s2[i + 1] = s2[i] + v[i].iter().map(|x| x * x).sum::<f32>();
    }
    let sse = |a: usize, b: usize| {
        let len = (b - a) as f32;
        s2[b] - s2[a] - (0..d).map(|k| (s1[b][k] - s1[a][k]).powi(2)).sum::<f32>() / len
    };
    let price = |len: usize, edge: bool| -> Option<f32> {
        if len > 32 || len < if edge { 4 } else { 8 } {
            return None;
        }
        if !len.is_multiple_of(4) {
            return edge.then_some(1.2);
        }
        Some(if len.is_multiple_of(8) { 0.0 } else { 0.4 })
    };
    let mut best = vec![f32::INFINITY; n + 1];
    let mut from = vec![0usize; n + 1];
    best[0] = 0.0;
    for j in 1..=n {
        for i in j.saturating_sub(32)..j {
            if !best[i].is_finite() {
                continue;
            }
            let Some(p) = price(j - i, i == 0 || j == n) else {
                continue;
            };
            let c = best[i] + sse(i, j) + per_section + p;
            if c < best[j] {
                best[j] = c;
                from[j] = i;
            }
        }
    }
    if !best[n].is_finite() {
        return Vec::new();
    }
    let mut cuts = Vec::new();
    let mut j = n;
    while j > 0 {
        j = from[j];
        cuts.push(j);
    }
    cuts.reverse();
    phrases::from_cuts(f, &cuts, true)
}

#[allow(clippy::needless_range_loop)]
/// Eigenvalues and eigenvectors (columns) of a symmetric matrix, by cyclic
/// Jacobi rotations; ascending.
fn eigen(mut a: Vec<Vec<f64>>) -> (Vec<f64>, Vec<Vec<f64>>) {
    let n = a.len();
    let mut v = vec![vec![0f64; n]; n];
    (0..n).for_each(|i| v[i][i] = 1.0);
    for _sweep in 0..50 {
        let off: f64 = (0..n)
            .flat_map(|i| (0..n).filter(move |&j| j != i).map(move |j| (i, j)))
            .map(|(i, j)| a[i][j] * a[i][j])
            .sum();
        if off < 1e-18 {
            break;
        }
        for p in 0..n {
            for q in p + 1..n {
                if a[p][q].abs() < 1e-14 {
                    continue;
                }
                let theta = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
                let t = theta.signum().max(0.0).mul_add(2.0, -1.0)
                    / (theta.abs() + (theta * theta + 1.0).sqrt());
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for k in 0..n {
                    let (akp, akq) = (a[k][p], a[k][q]);
                    a[k][p] = c * akp - s * akq;
                    a[k][q] = s * akp + c * akq;
                }
                for k in 0..n {
                    let (apk, aqk) = (a[p][k], a[q][k]);
                    a[p][k] = c * apk - s * aqk;
                    a[q][k] = s * apk + c * aqk;
                }
                for k in 0..n {
                    let (vkp, vkq) = (v[k][p], v[k][q]);
                    v[k][p] = c * vkp - s * vkq;
                    v[k][q] = s * vkp + c * vkq;
                }
            }
        }
    }
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&x, &y| a[x][x].total_cmp(&a[y][y]));
    let vals = order.iter().map(|&i| a[i][i]).collect();
    let vecs = (0..n)
        .map(|r| order.iter().map(|&c| v[r][c]).collect())
        .collect();
    (vals, vecs)
}

/// k-means on rows, k-means++ seeding from a fixed seed, best of 5.
fn kmeans(x: &[Vec<f64>], k: usize) -> Vec<usize> {
    let n = x.len();
    let d2 = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(p, q)| (p - q) * (p - q)).sum::<f64>();
    let mut seed = 0x9e3779b97f4a7c15u64;
    let mut rnd = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    let mut best: (f64, Vec<usize>) = (f64::INFINITY, vec![0; n]);
    for _ in 0..5 {
        let mut cent: Vec<Vec<f64>> = vec![x[(rnd() * n as f64) as usize % n].clone()];
        while cent.len() < k {
            let w: Vec<f64> = x
                .iter()
                .map(|p| cent.iter().map(|c| d2(p, c)).fold(f64::INFINITY, f64::min))
                .collect();
            let total: f64 = w.iter().sum();
            let mut r = rnd() * total;
            let mut pick = n - 1;
            for (i, wi) in w.iter().enumerate() {
                r -= wi;
                if r <= 0.0 {
                    pick = i;
                    break;
                }
            }
            cent.push(x[pick].clone());
        }
        let mut lab = vec![0usize; n];
        for _ in 0..50 {
            for i in 0..n {
                lab[i] = (0..k)
                    .min_by(|&a, &b| d2(&x[i], &cent[a]).total_cmp(&d2(&x[i], &cent[b])))
                    .unwrap();
            }
            for (c, cv) in cent.iter_mut().enumerate() {
                let members: Vec<&Vec<f64>> =
                    (0..n).filter(|&i| lab[i] == c).map(|i| &x[i]).collect();
                if members.is_empty() {
                    continue;
                }
                for (dim, val) in cv.iter_mut().enumerate() {
                    *val = members.iter().map(|m| m[dim]).sum::<f64>() / members.len() as f64;
                }
            }
        }
        let cost: f64 = (0..n).map(|i| d2(&x[i], &cent[lab[i]])).sum();
        if cost < best.0 {
            best = (cost, lab);
        }
    }
    best.1
}

/// McFee & Ellis' Laplacian segmentation on bars, `k` cluster types.
pub fn scluster(f: &BarFeatures, k: usize, snap: bool) -> Vec<Phrase> {
    let v = vectors(f, 0.6);
    let n = v.len();
    // Stack each bar with the next (time-delay embedding), as librosa does.
    let st: Vec<Vec<f32>> = (0..n)
        .map(|i| {
            let mut s = v[i].clone();
            s.extend(&v[(i + 1).min(n - 1)]);
            s
        })
        .collect();
    let knn = 1 + (2.0 * (n as f64).log2()).ceil() as usize;
    // Mutual k-nearest-neighbour recurrence, away from the diagonal.
    let near: Vec<Vec<usize>> = (0..n)
        .map(|i| {
            let mut o: Vec<usize> = (0..n).filter(|&j| j.abs_diff(i) > 1).collect();
            o.sort_by(|&a, &b| dist2(&st[i], &st[a]).total_cmp(&dist2(&st[i], &st[b])));
            o.truncate(knn);
            o
        })
        .collect();
    let mut rec = vec![vec![0f64; n]; n];
    for i in 0..n {
        for &j in &near[i] {
            if near[j].contains(&i) {
                rec[i][j] = 1.0;
            }
        }
    }
    // Path: neighbours by how alike they sound.
    let steps: Vec<f32> = (1..n).map(|i| dist2(&v[i - 1], &v[i])).collect();
    let mut sorted = steps.clone();
    sorted.sort_by(f32::total_cmp);
    let sigma = sorted[sorted.len() / 2].max(1e-4) as f64;
    let mut path = vec![vec![0f64; n]; n];
    for i in 1..n {
        let w = (-(steps[i - 1] as f64) / sigma).exp();
        path[i - 1][i] = w;
        path[i][i - 1] = w;
    }
    // Balance the two so a random walk is as likely to follow either.
    let deg = |m: &Vec<Vec<f64>>| -> Vec<f64> { m.iter().map(|r| r.iter().sum()).collect() };
    let (dr, dp) = (deg(&rec), deg(&path));
    let num: f64 = dp.iter().zip(&dr).map(|(p, r)| p * (p + r)).sum();
    let den: f64 = dp.iter().zip(&dr).map(|(p, r)| (p + r) * (p + r)).sum();
    let mu = if den > 0.0 { num / den } else { 0.5 };
    let a: Vec<Vec<f64>> = (0..n)
        .map(|i| {
            (0..n)
                .map(|j| mu * rec[i][j] + (1.0 - mu) * path[i][j])
                .collect()
        })
        .collect();
    let d: Vec<f64> = deg(&a).iter().map(|x| x.max(1e-9).sqrt().recip()).collect();
    let lap: Vec<Vec<f64>> = (0..n)
        .map(|i| {
            (0..n)
                .map(|j| f64::from(u8::from(i == j)) - d[i] * a[i][j] * d[j])
                .collect()
        })
        .collect();
    let (_, vecs) = eigen(lap);
    let rows: Vec<Vec<f64>> = (0..n)
        .map(|i| {
            let r: Vec<f64> = vecs[i][..k].to_vec();
            let len = r.iter().map(|x| x * x).sum::<f64>().sqrt().max(1e-9);
            r.iter().map(|x| x / len).collect()
        })
        .collect();
    let lab = kmeans(&rows, k);
    // Runs shorter than 4 bars join the run before.
    let mut cuts = vec![0usize];
    for i in 1..n {
        if lab[i] != lab[i - 1] && i - cuts.last().unwrap() >= 4 && n - i >= 4 {
            cuts.push(i);
        }
    }
    phrases::from_cuts(f, &cuts, snap)
}

/// The named methods, each from a track's bar features to its phrases.
pub type Method = (&'static str, Box<dyn Fn(&BarFeatures) -> Vec<Phrase>>);

pub fn all() -> Vec<Method> {
    let current = |p: Params| move |f: &BarFeatures| detect_bars(f, &p);
    vec![
        ("current", Box::new(current(Params::default()))),
        (
            "current-no-snap",
            Box::new(current(Params {
                snap: false,
                ..Params::default()
            })),
        ),
        (
            "current-no-chroma",
            Box::new(|f: &BarFeatures| {
                let mut g = f.clone();
                g.chroma = None;
                detect_bars(&g, &Params::default())
            }),
        ),
        ("fixed-16", Box::new(|f: &BarFeatures| fixed(f, 16))),
        ("fixed-8", Box::new(|f: &BarFeatures| fixed(f, 8))),
        ("foote", Box::new(|f: &BarFeatures| foote(f, true))),
        ("dp-full", Box::new(|f: &BarFeatures| dp_full(f, 1.2, 0.6))),
        ("scluster", Box::new(|f: &BarFeatures| scluster(f, 5, true))),
    ]
}

/// openDJ's detector on bars already measured.
pub fn detect_bars(f: &BarFeatures, p: &Params) -> Vec<Phrase> {
    phrases::detect_bars(f, p)
}
