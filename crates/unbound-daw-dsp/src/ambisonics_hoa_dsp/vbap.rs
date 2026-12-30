use std::collections::BTreeSet;
use std::f64::consts::PI;

use serde::{Deserialize, Serialize};

use super::error::AmbisonicsHoaError;
use super::harmonics::{
    HOA3_CHANNEL_COUNT, HoaOrder, SphericalDirection, acn_order, evaluate_sn3d_from_unit_vec,
    sanitize_f32, sanitize_f64,
};

pub const MAX_SPEAKERS: usize = 12;
pub const MAX_VBAP_TRIANGLES: usize = 32;
pub const MAX_VBAP_PAIRS: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum HoaDecodeMode {
    Basic,
    MaxRe,
    AllRad,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct VbapTriangle {
    indices: [usize; 3],
    inv_basis: [[f64; 3]; 3],
}

impl Default for VbapTriangle {
    fn default() -> Self {
        Self {
            indices: [0; 3],
            inv_basis: [[0.0; 3]; 3],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct VbapPair {
    indices: [usize; 2],
    inv_basis: [[f64; 2]; 2],
}

impl Default for VbapPair {
    fn default() -> Self {
        Self {
            indices: [0; 2],
            inv_basis: [[0.0; 2]; 2],
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VbapSpeakerDecoder {
    speaker_count: usize,
    speaker_dirs: [SphericalDirection; MAX_SPEAKERS],
    speaker_vecs: [[f64; 3]; MAX_SPEAKERS],
    is_3d: bool,
    triangle_count: usize,
    triangles: [VbapTriangle; MAX_VBAP_TRIANGLES],
    pair_count: usize,
    pairs: [VbapPair; MAX_VBAP_PAIRS],
    order: HoaOrder,
    decode_mode: HoaDecodeMode,
    decode_matrix: [[f64; HOA3_CHANNEL_COUNT]; MAX_SPEAKERS],
}

impl VbapSpeakerDecoder {
    pub fn new(
        speakers: &[SphericalDirection],
        order: HoaOrder,
        decode_mode: HoaDecodeMode,
    ) -> Result<Self, AmbisonicsHoaError> {
        let count = speakers.len();
        if !(2..=MAX_SPEAKERS).contains(&count) {
            return Err(AmbisonicsHoaError::InvalidSpeakerCount {
                count,
                max: MAX_SPEAKERS,
            });
        }

        let mut speaker_dirs = [SphericalDirection::new(0.0, 0.0); MAX_SPEAKERS];
        let mut speaker_vecs = [[1.0, 0.0, 0.0]; MAX_SPEAKERS];
        let mut max_abs_elev = 0.0_f64;

        for (i, dir) in speakers.iter().enumerate() {
            if !dir.is_finite() {
                return Err(AmbisonicsHoaError::NonFiniteSpeakerDirection { index: i });
            }
            let sanitized = dir.sanitized();
            speaker_dirs[i] = sanitized;
            speaker_vecs[i] = sanitized.to_ambisonic_unit_vec();
            let abs_el = sanitized.elevation_deg.abs();
            if abs_el > max_abs_elev {
                max_abs_elev = abs_el;
            }
        }

        for i in 0..count {
            for j in (i + 1)..count {
                let d = dot3(speaker_vecs[i], speaker_vecs[j]);
                if d > 1.0 - 1e-8 {
                    return Err(AmbisonicsHoaError::DegenerateSpeakerLayout);
                }
            }
        }

        let (pairs, pair_count) = build_2d_pairs(&speaker_dirs[..count]);
        let is_3d = max_abs_elev > 1.0 && count >= 4;
        let (triangles, triangle_count) = if is_3d {
            build_3d_hull_triangles(&speaker_vecs[..count])
        } else {
            ([VbapTriangle::default(); MAX_VBAP_TRIANGLES], 0)
        };

        if !is_3d && pair_count == 0 {
            return Err(AmbisonicsHoaError::DegenerateSpeakerLayout);
        }
        if is_3d && triangle_count == 0 && pair_count == 0 {
            return Err(AmbisonicsHoaError::DegenerateSpeakerLayout);
        }

        let mut decoder = Self {
            speaker_count: count,
            speaker_dirs,
            speaker_vecs,
            is_3d: is_3d && triangle_count > 0,
            triangle_count,
            triangles,
            pair_count,
            pairs,
            order,
            decode_mode,
            decode_matrix: [[0.0_f64; HOA3_CHANNEL_COUNT]; MAX_SPEAKERS],
        };
        decoder.rebuild_decode_matrix();
        Ok(decoder)
    }

    pub const fn speaker_count(&self) -> usize {
        self.speaker_count
    }

    pub const fn is_3d(&self) -> bool {
        self.is_3d
    }

    pub const fn triangle_count(&self) -> usize {
        self.triangle_count
    }

    pub const fn pair_count(&self) -> usize {
        self.pair_count
    }

    pub const fn order(&self) -> HoaOrder {
        self.order
    }

    pub const fn decode_mode(&self) -> HoaDecodeMode {
        self.decode_mode
    }

    pub const fn decode_matrix(&self) -> &[[f64; HOA3_CHANNEL_COUNT]; MAX_SPEAKERS] {
        &self.decode_matrix
    }

    pub fn compute_vbap_gains(&self, direction: SphericalDirection) -> [f64; MAX_SPEAKERS] {
        let p = direction.to_ambisonic_unit_vec();
        self.compute_vbap_gains_vec(p)
    }

    pub fn compute_vbap_gains_vec(&self, unit_vec: [f64; 3]) -> [f64; MAX_SPEAKERS] {
        let mut p = [
            sanitize_f64(unit_vec[0]),
            sanitize_f64(unit_vec[1]),
            sanitize_f64(unit_vec[2]),
        ];
        let norm = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
        if norm > 1e-15 {
            p[0] /= norm;
            p[1] /= norm;
            p[2] /= norm;
        } else {
            p = [1.0, 0.0, 0.0];
        }

        let mut gains = [0.0_f64; MAX_SPEAKERS];

        if self.is_3d && self.triangle_count > 0 {
            let mut best_min = f64::NEG_INFINITY;
            let mut best_tri = 0_usize;
            let mut best_g = [0.0_f64; 3];

            for (ti, tri) in self.triangles.iter().enumerate().take(self.triangle_count) {
                let g = mul3_vec(&tri.inv_basis, p);
                let min_g = g[0].min(g[1]).min(g[2]);
                if min_g > best_min {
                    best_min = min_g;
                    best_tri = ti;
                    best_g = g;
                }
            }

            if best_min >= -1e-7 {
                let tri = &self.triangles[best_tri];
                let g0 = best_g[0].max(0.0);
                let g1 = best_g[1].max(0.0);
                let g2 = best_g[2].max(0.0);
                let energy = g0 * g0 + g1 * g1 + g2 * g2;
                if energy > 1e-24 {
                    let inv_norm = 1.0 / energy.sqrt();
                    gains[tri.indices[0]] = sanitize_f64(g0 * inv_norm);
                    gains[tri.indices[1]] = sanitize_f64(g1 * inv_norm);
                    gains[tri.indices[2]] = sanitize_f64(g2 * inv_norm);
                    return gains;
                }
            }
        }

        if self.pair_count > 0 {
            let h_norm = (p[0] * p[0] + p[1] * p[1]).sqrt();
            if h_norm > 1e-12 {
                let p2 = [p[0] / h_norm, p[1] / h_norm];
                let mut best_min = f64::NEG_INFINITY;
                let mut best_pair = 0_usize;
                let mut best_g = [0.0_f64; 2];

                for (pi, pair) in self.pairs.iter().enumerate().take(self.pair_count) {
                    let g0 = pair.inv_basis[0][0] * p2[0] + pair.inv_basis[0][1] * p2[1];
                    let g1 = pair.inv_basis[1][0] * p2[0] + pair.inv_basis[1][1] * p2[1];
                    let min_g = g0.min(g1);
                    if min_g > best_min {
                        best_min = min_g;
                        best_pair = pi;
                        best_g = [g0, g1];
                    }
                }

                if best_min >= -1e-7 {
                    let pair = &self.pairs[best_pair];
                    let g0 = best_g[0].max(0.0);
                    let g1 = best_g[1].max(0.0);
                    let energy = g0 * g0 + g1 * g1;
                    if energy > 1e-24 {
                        let inv_norm = 1.0 / energy.sqrt();
                        gains[pair.indices[0]] = sanitize_f64(g0 * inv_norm);
                        gains[pair.indices[1]] = sanitize_f64(g1 * inv_norm);
                        return gains;
                    }
                }
            }
        }

        let mut best_dot = f64::NEG_INFINITY;
        let mut best_idx = 0_usize;
        for (i, &vec) in self
            .speaker_vecs
            .iter()
            .enumerate()
            .take(self.speaker_count)
        {
            let d = dot3(vec, p);
            if d > best_dot {
                best_dot = d;
                best_idx = i;
            }
        }
        gains[best_idx] = 1.0;
        gains
    }

    pub fn decode_hoa_frame_f32(&self, hoa_in: &[f32; HOA3_CHANNEL_COUNT]) -> [f32; MAX_SPEAKERS] {
        let channels = self.order.channel_count();
        let mut out = [0.0_f32; MAX_SPEAKERS];
        for s in 0..self.speaker_count {
            let row = &self.decode_matrix[s];
            let mut sum = 0.0_f64;
            for c in 0..channels {
                sum += row[c] * f64::from(sanitize_f32(hoa_in[c]));
            }
            out[s] = sanitize_f32(sum as f32);
        }
        out
    }

    pub fn decode_hoa_block(
        &self,
        hoa_in: &[[f32; HOA3_CHANNEL_COUNT]],
        speakers_out: &mut [[f32; MAX_SPEAKERS]],
    ) {
        let frames = hoa_in.len().min(speakers_out.len());
        for i in 0..frames {
            speakers_out[i] = self.decode_hoa_frame_f32(&hoa_in[i]);
        }
    }

    fn rebuild_decode_matrix(&mut self) {
        let channels = self.order.channel_count();
        let weights = max_re_order_weights(self.order);
        self.decode_matrix = [[0.0_f64; HOA3_CHANNEL_COUNT]; MAX_SPEAKERS];

        match self.decode_mode {
            HoaDecodeMode::Basic | HoaDecodeMode::MaxRe => {
                let scale = 1.0 / (self.speaker_count as f64);
                for s in 0..self.speaker_count {
                    let y = evaluate_sn3d_from_unit_vec(self.speaker_vecs[s], self.order);
                    for c in 0..channels {
                        let l = acn_order(c);
                        let order_mult = (2 * l + 1) as f64;
                        let mode_w = if matches!(self.decode_mode, HoaDecodeMode::MaxRe) {
                            weights[l]
                        } else {
                            1.0
                        };
                        self.decode_matrix[s][c] = sanitize_f64(scale * order_mult * mode_w * y[c]);
                    }
                }
            }
            HoaDecodeMode::AllRad => {
                let grid_count = 240_usize;
                let golden_angle = PI * (3.0 - 5.0_f64.sqrt());
                let inv_grid = 1.0 / (grid_count as f64);

                for j in 0..grid_count {
                    let z = 1.0 - 2.0 * ((j as f64) + 0.5) * inv_grid;
                    let r = (1.0 - z * z).max(0.0).sqrt();
                    let theta = golden_angle * (j as f64);
                    let u = [r * theta.cos(), r * theta.sin(), z];
                    let g = self.compute_vbap_gains_vec(u);
                    let y = evaluate_sn3d_from_unit_vec(u, self.order);

                    for s in 0..self.speaker_count {
                        let gs = g[s];
                        if gs == 0.0 {
                            continue;
                        }
                        for c in 0..channels {
                            let l = acn_order(c);
                            let factor = ((2 * l + 1) as f64) * weights[l] * inv_grid;
                            self.decode_matrix[s][c] += gs * y[c] * factor;
                        }
                    }
                }

                let mut w_energy = 0.0_f64;
                for row in self.decode_matrix.iter().take(self.speaker_count) {
                    w_energy += row[0] * row[0];
                }
                if w_energy > 1e-18 {
                    let norm = 1.0 / w_energy.sqrt();
                    for row in self.decode_matrix.iter_mut().take(self.speaker_count) {
                        for cell in row.iter_mut().take(channels) {
                            *cell = sanitize_f64(*cell * norm);
                        }
                    }
                }
            }
        }
    }
}

pub fn max_re_order_weights(order: HoaOrder) -> [f64; 4] {
    match order {
        HoaOrder::First => [1.0, (1.0_f64 / 3.0_f64).sqrt(), 0.0, 0.0],
        HoaOrder::Third => {
            let re = ((15.0 + 2.0 * 30.0_f64.sqrt()) / 35.0).sqrt();
            let p1 = re;
            let p2 = 0.5 * (3.0 * re * re - 1.0);
            let p3 = 0.5 * re * (5.0 * re * re - 3.0);
            [1.0, p1, p2, p3]
        }
    }
}

pub fn stereo_20_speakers() -> [SphericalDirection; 2] {
    [
        SphericalDirection::new(30.0, 0.0),
        SphericalDirection::new(-30.0, 0.0),
    ]
}

pub fn surround_50_speakers() -> [SphericalDirection; 5] {
    [
        SphericalDirection::new(30.0, 0.0),
        SphericalDirection::new(-30.0, 0.0),
        SphericalDirection::new(0.0, 0.0),
        SphericalDirection::new(110.0, 0.0),
        SphericalDirection::new(-110.0, 0.0),
    ]
}

pub fn atmos_704_speakers() -> [SphericalDirection; 11] {
    [
        SphericalDirection::new(30.0, 0.0),
        SphericalDirection::new(-30.0, 0.0),
        SphericalDirection::new(0.0, 0.0),
        SphericalDirection::new(90.0, 0.0),
        SphericalDirection::new(-90.0, 0.0),
        SphericalDirection::new(135.0, 0.0),
        SphericalDirection::new(-135.0, 0.0),
        SphericalDirection::new(45.0, 45.0),
        SphericalDirection::new(-45.0, 45.0),
        SphericalDirection::new(135.0, 45.0),
        SphericalDirection::new(-135.0, 45.0),
    ]
}

fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn sub3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn invert_3x3_columns(c0: [f64; 3], c1: [f64; 3], c2: [f64; 3]) -> Option<[[f64; 3]; 3]> {
    let cross12 = cross3(c1, c2);
    let det = dot3(c0, cross12);
    if det.abs() < 1e-6 {
        return None;
    }
    let inv_det = 1.0 / det;
    let cross20 = cross3(c2, c0);
    let cross01 = cross3(c0, c1);
    Some([
        [
            cross12[0] * inv_det,
            cross12[1] * inv_det,
            cross12[2] * inv_det,
        ],
        [
            cross20[0] * inv_det,
            cross20[1] * inv_det,
            cross20[2] * inv_det,
        ],
        [
            cross01[0] * inv_det,
            cross01[1] * inv_det,
            cross01[2] * inv_det,
        ],
    ])
}

fn mul3_vec(m: &[[f64; 3]; 3], v: [f64; 3]) -> [f64; 3] {
    [
        m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2],
        m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2],
        m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2],
    ]
}

fn build_2d_pairs(dirs: &[SphericalDirection]) -> ([VbapPair; MAX_VBAP_PAIRS], usize) {
    let mut ring: Vec<(usize, f64)> = Vec::new();
    for (idx, d) in dirs.iter().enumerate() {
        if d.elevation_deg.abs() <= 15.0 {
            let az = d.azimuth_deg.to_radians().rem_euclid(2.0 * PI);
            ring.push((idx, az));
        }
    }
    if ring.len() < 2 {
        ring.clear();
        for (idx, d) in dirs.iter().enumerate() {
            let az = d.azimuth_deg.to_radians().rem_euclid(2.0 * PI);
            ring.push((idx, az));
        }
    }
    ring.sort_by(|a, b| a.1.total_cmp(&b.1));

    let mut pairs = [VbapPair::default(); MAX_VBAP_PAIRS];
    let mut count = 0_usize;
    let n = ring.len();
    if n < 2 {
        return (pairs, 0);
    }

    let num_pairs = if n == 2 { 1 } else { n };
    for i in 0..num_pairs {
        if count >= MAX_VBAP_PAIRS {
            break;
        }
        let (mut idx_a, mut az_a) = ring[i];
        let (mut idx_b, mut az_b) = ring[(i + 1) % n];
        let mut span = if idx_b == ring[0].0 && n > 2 {
            (2.0 * PI) - az_a + az_b
        } else {
            (az_b - az_a).rem_euclid(2.0 * PI)
        };
        if n == 2 && span > PI {
            std::mem::swap(&mut idx_a, &mut idx_b);
            std::mem::swap(&mut az_a, &mut az_b);
            span = (2.0 * PI) - span;
        }
        if span >= PI - 1e-4 {
            continue;
        }
        let ax = az_a.cos();
        let ay = az_a.sin();
        let bx = az_b.cos();
        let by = az_b.sin();
        let det = ax * by - ay * bx;
        if det.abs() < 1e-6 {
            continue;
        }
        let inv_det = 1.0 / det;
        pairs[count] = VbapPair {
            indices: [idx_a, idx_b],
            inv_basis: [[by * inv_det, -bx * inv_det], [-ay * inv_det, ax * inv_det]],
        };
        count += 1;
    }

    (pairs, count)
}

fn build_3d_hull_triangles(vecs: &[[f64; 3]]) -> ([VbapTriangle; MAX_VBAP_TRIANGLES], usize) {
    let n = vecs.len();
    let mut triangles = [VbapTriangle::default(); MAX_VBAP_TRIANGLES];
    let mut tri_count = 0_usize;
    let mut seen_faces: BTreeSet<Vec<usize>> = BTreeSet::new();

    for i in 0..n {
        for j in (i + 1)..n {
            for k in (j + 1)..n {
                let raw_n = cross3(sub3(vecs[j], vecs[i]), sub3(vecs[k], vecs[i]));
                let norm = dot3(raw_n, raw_n).sqrt();
                if norm < 1e-8 {
                    continue;
                }
                let mut normal = [raw_n[0] / norm, raw_n[1] / norm, raw_n[2] / norm];
                let d_origin = dot3(normal, vecs[i]);
                if d_origin < 0.0 {
                    normal = [-normal[0], -normal[1], -normal[2]];
                }
                let plane_d = dot3(normal, vecs[i]);

                let mut all_inside = true;
                let mut coplanar: Vec<usize> = Vec::new();
                for (p, &vp) in vecs.iter().enumerate() {
                    let signed = dot3(normal, vp) - plane_d;
                    if signed > 1e-7 {
                        all_inside = false;
                        break;
                    }
                    if signed.abs() <= 1e-7 {
                        coplanar.push(p);
                    }
                }
                if !all_inside || coplanar.len() < 3 {
                    continue;
                }
                coplanar.sort_unstable();
                if !seen_faces.insert(coplanar.clone()) {
                    continue;
                }

                let mut centroid = [0.0_f64; 3];
                for &idx in &coplanar {
                    centroid[0] += vecs[idx][0];
                    centroid[1] += vecs[idx][1];
                    centroid[2] += vecs[idx][2];
                }
                let inv_len = 1.0 / (coplanar.len() as f64);
                centroid[0] *= inv_len;
                centroid[1] *= inv_len;
                centroid[2] *= inv_len;

                let ref_axis = if normal[2].abs() < 0.9 {
                    [0.0, 0.0, 1.0]
                } else {
                    [1.0, 0.0, 0.0]
                };
                let t1_raw = cross3(ref_axis, normal);
                let t1_norm = dot3(t1_raw, t1_raw).sqrt();
                if t1_norm < 1e-12 {
                    continue;
                }
                let t1 = [
                    t1_raw[0] / t1_norm,
                    t1_raw[1] / t1_norm,
                    t1_raw[2] / t1_norm,
                ];
                let t2 = cross3(normal, t1);

                let mut ordered: Vec<(usize, f64)> = coplanar
                    .iter()
                    .map(|&idx| {
                        let rel = sub3(vecs[idx], centroid);
                        let angle = dot3(rel, t2).atan2(dot3(rel, t1));
                        (idx, angle)
                    })
                    .collect();
                ordered.sort_by(|a, b| a.1.total_cmp(&b.1));

                let anchor = ordered[0].0;
                for m in 1..(ordered.len() - 1) {
                    if tri_count >= MAX_VBAP_TRIANGLES {
                        break;
                    }
                    let b = ordered[m].0;
                    let c = ordered[m + 1].0;
                    if let Some(inv_basis) = invert_3x3_columns(vecs[anchor], vecs[b], vecs[c]) {
                        triangles[tri_count] = VbapTriangle {
                            indices: [anchor, b, c],
                            inv_basis,
                        };
                        tri_count += 1;
                    }
                }
            }
        }
    }

    (triangles, tri_count)
}
