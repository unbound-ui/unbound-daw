use core::f32::consts::PI;
use core::fmt;

pub const MAX_SPEAKER_CHANNELS: usize = 16;
pub const MAX_VBAP_TRIANGLES: usize = 32;
pub const MAX_ITD_DELAY_SAMPLES: usize = 128;
pub const DEFAULT_SAFETY_CEILING_LINEAR: f32 = 0.999;
pub const DENORMAL_FLUSH_THRESHOLD: f32 = 1.0e-20;
pub const SPEED_OF_SOUND_MPS: f32 = 343.0;
pub const DEFAULT_HEAD_RADIUS_M: f32 = 0.0875;
pub const MIN_HEAD_RADIUS_M: f32 = 0.065;
pub const MAX_HEAD_RADIUS_M: f32 = 0.115;
pub const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_SAMPLE_RATE_HZ: u32 = 384_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpeakerLayoutKind {
    Stereo20,
    Surround51,
    Surround71,
    Atmos714,
    Atmos916,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeakerUnitVector {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl SpeakerUnitVector {
    #[must_use]
    pub fn from_cartesian(x: f32, y: f32, z: f32) -> Self {
        let sx = sanitize_finite_or_zero(x);
        let sy = sanitize_finite_or_zero(y);
        let sz = sanitize_finite_or_zero(z);
        let norm_sq = sx * sx + sy * sy + sz * sz;
        if norm_sq <= 1.0e-12 {
            return Self {
                x: 0.0,
                y: 1.0,
                z: 0.0,
            };
        }
        let inv = 1.0 / norm_sq.sqrt();
        Self {
            x: sx * inv,
            y: sy * inv,
            z: sz * inv,
        }
    }

    #[must_use]
    pub fn from_spherical_deg(azimuth_deg: f32, elevation_deg: f32) -> Self {
        let az = wrap_azimuth_deg(azimuth_deg) * (PI / 180.0);
        let el = clamp_elevation_deg(elevation_deg) * (PI / 180.0);
        let cos_el = el.cos();
        Self::from_cartesian(cos_el * az.sin(), cos_el * az.cos(), el.sin())
    }

    #[must_use]
    pub const fn dot(self, other: Self) -> f32 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    #[must_use]
    pub const fn cross(self, other: Self) -> Self {
        Self {
            x: self.y * other.z - self.z * other.y,
            y: self.z * other.x - self.x * other.z,
            z: self.x * other.y - self.y * other.x,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VbapTriangle {
    pub i0: usize,
    pub i1: usize,
    pub i2: usize,
    pub inv_basis: [[f32; 3]; 3],
}

impl VbapTriangle {
    #[must_use]
    pub fn try_new(
        i0: usize,
        i1: usize,
        i2: usize,
        v0: SpeakerUnitVector,
        v1: SpeakerUnitVector,
        v2: SpeakerUnitVector,
    ) -> Option<Self> {
        let det = v0.x * (v1.y * v2.z - v1.z * v2.y) - v1.x * (v0.y * v2.z - v0.z * v2.y)
            + v2.x * (v0.y * v1.z - v0.z * v1.y);
        if !det.is_finite() || det.abs() < 1.0e-5 {
            return None;
        }
        let inv_det = 1.0 / det;
        let inv_basis = [
            [
                (v1.y * v2.z - v1.z * v2.y) * inv_det,
                (v2.x * v1.z - v1.x * v2.z) * inv_det,
                (v1.x * v2.y - v1.y * v2.x) * inv_det,
            ],
            [
                (v2.y * v0.z - v0.y * v2.z) * inv_det,
                (v0.x * v2.z - v2.x * v0.z) * inv_det,
                (v2.x * v0.y - v0.x * v2.y) * inv_det,
            ],
            [
                (v0.y * v1.z - v1.y * v0.z) * inv_det,
                (v1.x * v0.z - v0.x * v1.z) * inv_det,
                (v0.x * v1.y - v1.x * v0.y) * inv_det,
            ],
        ];
        Some(Self {
            i0,
            i1,
            i2,
            inv_basis,
        })
    }

    #[must_use]
    pub fn solve(&self, target: SpeakerUnitVector) -> [f32; 3] {
        [
            self.inv_basis[0][0] * target.x
                + self.inv_basis[0][1] * target.y
                + self.inv_basis[0][2] * target.z,
            self.inv_basis[1][0] * target.x
                + self.inv_basis[1][1] * target.y
                + self.inv_basis[1][2] * target.z,
            self.inv_basis[2][0] * target.x
                + self.inv_basis[2][1] * target.y
                + self.inv_basis[2][2] * target.z,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeakerArrayConfig {
    speaker_count: usize,
    speakers: [SpeakerUnitVector; MAX_SPEAKER_CHANNELS],
    triangle_count: usize,
    triangles: [VbapTriangle; MAX_VBAP_TRIANGLES],
}

impl SpeakerArrayConfig {
    #[must_use]
    pub fn for_layout(layout: SpeakerLayoutKind) -> Self {
        let mut speakers = [SpeakerUnitVector {
            x: 0.0,
            y: 1.0,
            z: 0.0,
        }; MAX_SPEAKER_CHANNELS];
        let mut triangle_defs = [(0usize, 0usize, 0usize); MAX_VBAP_TRIANGLES];
        let (speaker_count, triangle_count) = match layout {
            SpeakerLayoutKind::Stereo20 => {
                speakers[0] = SpeakerUnitVector::from_spherical_deg(-30.0, 0.0);
                speakers[1] = SpeakerUnitVector::from_spherical_deg(30.0, 0.0);
                (2, 0)
            }
            SpeakerLayoutKind::Surround51 => {
                speakers[0] = SpeakerUnitVector::from_spherical_deg(-30.0, 0.0);
                speakers[1] = SpeakerUnitVector::from_spherical_deg(30.0, 0.0);
                speakers[2] = SpeakerUnitVector::from_spherical_deg(0.0, 0.0);
                speakers[3] = SpeakerUnitVector::from_spherical_deg(-110.0, 0.0);
                speakers[4] = SpeakerUnitVector::from_spherical_deg(110.0, 0.0);
                speakers[5] = SpeakerUnitVector::from_spherical_deg(0.0, 90.0);
                let defs = [(0, 2, 5), (2, 1, 5), (1, 4, 5), (4, 3, 5), (3, 0, 5)];
                let mut i = 0;
                while i < defs.len() {
                    triangle_defs[i] = defs[i];
                    i += 1;
                }
                (6, defs.len())
            }
            SpeakerLayoutKind::Surround71 => {
                speakers[0] = SpeakerUnitVector::from_spherical_deg(-30.0, 0.0);
                speakers[1] = SpeakerUnitVector::from_spherical_deg(30.0, 0.0);
                speakers[2] = SpeakerUnitVector::from_spherical_deg(0.0, 0.0);
                speakers[3] = SpeakerUnitVector::from_spherical_deg(-90.0, 0.0);
                speakers[4] = SpeakerUnitVector::from_spherical_deg(90.0, 0.0);
                speakers[5] = SpeakerUnitVector::from_spherical_deg(-135.0, 0.0);
                speakers[6] = SpeakerUnitVector::from_spherical_deg(135.0, 0.0);
                speakers[7] = SpeakerUnitVector::from_spherical_deg(0.0, 90.0);
                let defs = [
                    (0, 2, 7),
                    (2, 1, 7),
                    (1, 4, 7),
                    (4, 6, 7),
                    (6, 5, 7),
                    (5, 3, 7),
                    (3, 0, 7),
                ];
                let mut i = 0;
                while i < defs.len() {
                    triangle_defs[i] = defs[i];
                    i += 1;
                }
                (8, defs.len())
            }
            SpeakerLayoutKind::Atmos714 => {
                speakers[0] = SpeakerUnitVector::from_spherical_deg(-30.0, 0.0);
                speakers[1] = SpeakerUnitVector::from_spherical_deg(30.0, 0.0);
                speakers[2] = SpeakerUnitVector::from_spherical_deg(0.0, 0.0);
                speakers[3] = SpeakerUnitVector::from_spherical_deg(-90.0, 0.0);
                speakers[4] = SpeakerUnitVector::from_spherical_deg(90.0, 0.0);
                speakers[5] = SpeakerUnitVector::from_spherical_deg(-135.0, 0.0);
                speakers[6] = SpeakerUnitVector::from_spherical_deg(135.0, 0.0);
                speakers[7] = SpeakerUnitVector::from_spherical_deg(-45.0, 45.0);
                speakers[8] = SpeakerUnitVector::from_spherical_deg(45.0, 45.0);
                speakers[9] = SpeakerUnitVector::from_spherical_deg(-135.0, 45.0);
                speakers[10] = SpeakerUnitVector::from_spherical_deg(135.0, 45.0);
                speakers[11] = SpeakerUnitVector::from_spherical_deg(0.0, 90.0);
                let defs = [
                    (0, 2, 7),
                    (2, 1, 8),
                    (2, 7, 8),
                    (1, 4, 8),
                    (4, 6, 10),
                    (4, 8, 10),
                    (6, 5, 10),
                    (5, 10, 9),
                    (5, 3, 9),
                    (3, 0, 7),
                    (3, 7, 9),
                    (7, 8, 11),
                    (8, 10, 11),
                    (10, 9, 11),
                    (9, 7, 11),
                ];
                let mut i = 0;
                while i < defs.len() {
                    triangle_defs[i] = defs[i];
                    i += 1;
                }
                (12, defs.len())
            }
            SpeakerLayoutKind::Atmos916 => {
                speakers[0] = SpeakerUnitVector::from_spherical_deg(-30.0, 0.0);
                speakers[1] = SpeakerUnitVector::from_spherical_deg(30.0, 0.0);
                speakers[2] = SpeakerUnitVector::from_spherical_deg(0.0, 0.0);
                speakers[3] = SpeakerUnitVector::from_spherical_deg(-60.0, 0.0);
                speakers[4] = SpeakerUnitVector::from_spherical_deg(60.0, 0.0);
                speakers[5] = SpeakerUnitVector::from_spherical_deg(-90.0, 0.0);
                speakers[6] = SpeakerUnitVector::from_spherical_deg(90.0, 0.0);
                speakers[7] = SpeakerUnitVector::from_spherical_deg(-135.0, 0.0);
                speakers[8] = SpeakerUnitVector::from_spherical_deg(135.0, 0.0);
                speakers[9] = SpeakerUnitVector::from_spherical_deg(-45.0, 45.0);
                speakers[10] = SpeakerUnitVector::from_spherical_deg(45.0, 45.0);
                speakers[11] = SpeakerUnitVector::from_spherical_deg(-90.0, 45.0);
                speakers[12] = SpeakerUnitVector::from_spherical_deg(90.0, 45.0);
                speakers[13] = SpeakerUnitVector::from_spherical_deg(-135.0, 45.0);
                speakers[14] = SpeakerUnitVector::from_spherical_deg(135.0, 45.0);
                speakers[15] = SpeakerUnitVector::from_spherical_deg(0.0, 90.0);
                let defs = [
                    (0, 2, 9),
                    (2, 1, 10),
                    (2, 9, 10),
                    (0, 3, 9),
                    (1, 4, 10),
                    (3, 5, 11),
                    (3, 9, 11),
                    (4, 6, 12),
                    (4, 10, 12),
                    (5, 7, 13),
                    (5, 11, 13),
                    (6, 8, 14),
                    (6, 12, 14),
                    (7, 8, 13),
                    (8, 14, 13),
                    (9, 10, 15),
                    (10, 12, 15),
                    (12, 14, 15),
                    (14, 13, 15),
                    (13, 11, 15),
                    (11, 9, 15),
                ];
                let mut i = 0;
                while i < defs.len() {
                    triangle_defs[i] = defs[i];
                    i += 1;
                }
                (16, defs.len())
            }
        };
        let empty_tri = VbapTriangle {
            i0: 0,
            i1: 0,
            i2: 0,
            inv_basis: [[0.0; 3]; 3],
        };
        let mut triangles = [empty_tri; MAX_VBAP_TRIANGLES];
        let mut built = 0usize;
        let mut idx = 0usize;
        while idx < triangle_count {
            let (i0, i1, i2) = triangle_defs[idx];
            if i0 < speaker_count
                && i1 < speaker_count
                && i2 < speaker_count
                && let Some(tri) =
                    VbapTriangle::try_new(i0, i1, i2, speakers[i0], speakers[i1], speakers[i2])
            {
                triangles[built] = tri;
                built += 1;
            }
            idx += 1;
        }
        Self {
            speaker_count,
            speakers,
            triangle_count: built,
            triangles,
        }
    }

    #[must_use]
    pub fn speaker_count(&self) -> usize {
        self.speaker_count
    }

    #[must_use]
    pub fn triangle_count(&self) -> usize {
        self.triangle_count
    }

    #[must_use]
    pub fn speaker(&self, index: usize) -> Option<SpeakerUnitVector> {
        if index < self.speaker_count {
            Some(self.speakers[index])
        } else {
            None
        }
    }

    pub fn compute_vbap_gains(
        &self,
        azimuth_deg: f32,
        elevation_deg: f32,
        spread: f32,
        gains_out: &mut [f32; MAX_SPEAKER_CHANNELS],
    ) -> (usize, Option<[usize; 3]>) {
        *gains_out = [0.0; MAX_SPEAKER_CHANNELS];
        if self.speaker_count == 0 {
            return (0, None);
        }
        let target = SpeakerUnitVector::from_spherical_deg(azimuth_deg, elevation_deg);
        let spread_clamped = clamp_unit(spread);
        let mut active_tri = None;
        if self.triangle_count == 0 {
            self.accumulate_pairwise_gains(target, 1.0, gains_out);
            if self.speaker_count >= 2 {
                active_tri = None;
            }
        } else {
            active_tri = self.accumulate_triangle_gains(target, 1.0, gains_out);
            if spread_clamped > 1.0e-5 {
                let offset_deg = spread_clamped * 35.0;
                let weight = spread_clamped * 0.6;
                let offsets = [
                    (offset_deg, 0.0),
                    (-offset_deg, 0.0),
                    (0.0, offset_deg),
                    (0.0, -offset_deg),
                ];
                let mut k = 0usize;
                while k < offsets.len() {
                    let (d_az, d_el) = offsets[k];
                    let aux = SpeakerUnitVector::from_spherical_deg(
                        azimuth_deg + d_az,
                        elevation_deg + d_el,
                    );
                    let _ = self.accumulate_triangle_gains(aux, weight, gains_out);
                    k += 1;
                }
            }
        }
        normalize_vbap_gains(gains_out, self.speaker_count);
        let mut active_count = 0usize;
        let mut i = 0usize;
        while i < self.speaker_count {
            if gains_out[i] > 1.0e-6 {
                active_count += 1;
            }
            i += 1;
        }
        (active_count, active_tri)
    }

    fn accumulate_pairwise_gains(
        &self,
        target: SpeakerUnitVector,
        weight: f32,
        gains_out: &mut [f32; MAX_SPEAKER_CHANNELS],
    ) {
        if self.speaker_count == 1 {
            gains_out[0] += weight;
            return;
        }
        let az_norm = ((target.x.atan2(target.y) * (180.0 / PI)) / 30.0).clamp(-1.0, 1.0);
        let angle = (az_norm + 1.0) * (PI * 0.25);
        gains_out[0] += weight * angle.cos();
        gains_out[1] += weight * angle.sin();
    }

    fn accumulate_triangle_gains(
        &self,
        target: SpeakerUnitVector,
        weight: f32,
        gains_out: &mut [f32; MAX_SPEAKER_CHANNELS],
    ) -> Option<[usize; 3]> {
        let mut best_idx = 0usize;
        let mut best_min = f32::NEG_INFINITY;
        let mut best_gains = [0.0f32; 3];
        let mut found_positive = false;
        let mut t = 0usize;
        while t < self.triangle_count {
            let tri = &self.triangles[t];
            let g = tri.solve(target);
            if g[0].is_finite() && g[1].is_finite() && g[2].is_finite() {
                let min_g = g[0].min(g[1]).min(g[2]);
                let is_inside = min_g >= -1.0e-5;
                if is_inside && (!found_positive || min_g > best_min) {
                    found_positive = true;
                    best_min = min_g;
                    best_idx = t;
                    best_gains = g;
                } else if !found_positive && min_g > best_min {
                    best_min = min_g;
                    best_idx = t;
                    best_gains = g;
                }
            }
            t += 1;
        }
        if !best_min.is_finite() {
            return None;
        }
        let tri = &self.triangles[best_idx];
        let g0 = best_gains[0].max(0.0);
        let g1 = best_gains[1].max(0.0);
        let g2 = best_gains[2].max(0.0);
        let norm_sq = g0 * g0 + g1 * g1 + g2 * g2;
        if norm_sq <= 1.0e-12 {
            let nearest = self.nearest_speaker(target);
            if nearest < self.speaker_count {
                gains_out[nearest] += weight;
            }
            return None;
        }
        let inv = weight / norm_sq.sqrt();
        gains_out[tri.i0] += g0 * inv;
        gains_out[tri.i1] += g1 * inv;
        gains_out[tri.i2] += g2 * inv;
        Some([tri.i0, tri.i1, tri.i2])
    }

    fn nearest_speaker(&self, target: SpeakerUnitVector) -> usize {
        let mut best_idx = 0usize;
        let mut best_dot = f32::NEG_INFINITY;
        let mut i = 0usize;
        while i < self.speaker_count {
            let d = self.speakers[i].dot(target);
            if d > best_dot {
                best_dot = d;
                best_idx = i;
            }
            i += 1;
        }
        best_idx
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialPannerParams {
    pub azimuth_deg: f32,
    pub elevation_deg: f32,
    pub distance_norm: f32,
    pub spread: f32,
    pub head_radius_m: f32,
    pub bypass_binaural: bool,
    pub safety_ceiling: f32,
}

impl Default for SpatialPannerParams {
    fn default() -> Self {
        Self {
            azimuth_deg: 0.0,
            elevation_deg: 0.0,
            distance_norm: 0.25,
            spread: 0.0,
            head_radius_m: DEFAULT_HEAD_RADIUS_M,
            bypass_binaural: false,
            safety_ceiling: DEFAULT_SAFETY_CEILING_LINEAR,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SpatialPannerTelemetry {
    pub peak_abs_output: f32,
    pub active_speaker_count: usize,
    pub sanitized_non_finite_count: u64,
    pub sanitized_denormal_count: u64,
    pub clamped_sample_count: u64,
    pub last_itd_samples: f32,
    pub last_ild_db: f32,
    pub last_elevation_gain_db: f32,
    pub last_active_triangle: Option<[usize; 3]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpatialPannerError {
    InvalidSampleRate(u32),
    InvalidSpeakerCount(usize),
    BufferLengthMismatch,
    InvalidSafetyCeiling,
    InvalidHeadRadius,
}

impl fmt::Display for SpatialPannerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(sr) => write!(f, "invalid sample rate: {sr}"),
            Self::InvalidSpeakerCount(count) => write!(f, "invalid speaker count: {count}"),
            Self::BufferLengthMismatch => f.write_str("buffer length mismatch"),
            Self::InvalidSafetyCeiling => f.write_str("invalid safety ceiling"),
            Self::InvalidHeadRadius => f.write_str("invalid head radius"),
        }
    }
}

impl core::error::Error for SpatialPannerError {}

#[derive(Debug, Clone, Copy)]
struct OnePoleLowpass {
    z1: f32,
}

impl OnePoleLowpass {
    const fn new() -> Self {
        Self { z1: 0.0 }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
    }

    fn process(&mut self, input: f32, coeff: f32) -> f32 {
        let out = input + coeff * (self.z1 - input);
        self.z1 = if out.is_finite() && out.abs() >= DENORMAL_FLUSH_THRESHOLD {
            out
        } else {
            0.0
        };
        self.z1
    }
}

#[derive(Debug, Clone, Copy)]
struct ElevationTiltFilter {
    lp_state: f32,
}

impl ElevationTiltFilter {
    const fn new() -> Self {
        Self { lp_state: 0.0 }
    }

    fn reset(&mut self) {
        self.lp_state = 0.0;
    }

    fn process(&mut self, input: f32, lp_coeff: f32, high_shelf_linear: f32) -> f32 {
        let lp = input + lp_coeff * (self.lp_state - input);
        self.lp_state = if lp.is_finite() && lp.abs() >= DENORMAL_FLUSH_THRESHOLD {
            lp
        } else {
            0.0
        };
        let hp = input - self.lp_state;
        self.lp_state + hp * high_shelf_linear
    }
}

#[derive(Debug, Clone, Copy)]
pub struct BinauralCueValues {
    pub itd_samples_left: f32,
    pub itd_samples_right: f32,
    pub signed_itd_samples: f32,
    pub gain_left: f32,
    pub gain_right: f32,
    pub ild_db: f32,
    pub shadow_lp_left: f32,
    pub shadow_lp_right: f32,
    pub elevation_high_gain: f32,
    pub elevation_gain_db: f32,
    pub distance_gain: f32,
    pub air_absorption_lp: f32,
}

#[derive(Debug, Clone)]
pub struct SpatialPannerDsp {
    sample_rate_hz: u32,
    layout: SpeakerArrayConfig,
    itd_left_line: [f32; MAX_ITD_DELAY_SAMPLES],
    itd_right_line: [f32; MAX_ITD_DELAY_SAMPLES],
    write_pos: usize,
    shadow_left: OnePoleLowpass,
    shadow_right: OnePoleLowpass,
    elev_left: ElevationTiltFilter,
    elev_right: ElevationTiltFilter,
    air_lp_left: OnePoleLowpass,
    air_lp_right: OnePoleLowpass,
    telemetry: SpatialPannerTelemetry,
}

impl SpatialPannerDsp {
    pub fn new(
        sample_rate_hz: u32,
        layout_kind: SpeakerLayoutKind,
    ) -> Result<Self, SpatialPannerError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
            return Err(SpatialPannerError::InvalidSampleRate(sample_rate_hz));
        }
        let layout = SpeakerArrayConfig::for_layout(layout_kind);
        if layout.speaker_count() == 0 || layout.speaker_count() > MAX_SPEAKER_CHANNELS {
            return Err(SpatialPannerError::InvalidSpeakerCount(
                layout.speaker_count(),
            ));
        }
        Ok(Self {
            sample_rate_hz,
            layout,
            itd_left_line: [0.0; MAX_ITD_DELAY_SAMPLES],
            itd_right_line: [0.0; MAX_ITD_DELAY_SAMPLES],
            write_pos: 0,
            shadow_left: OnePoleLowpass::new(),
            shadow_right: OnePoleLowpass::new(),
            elev_left: ElevationTiltFilter::new(),
            elev_right: ElevationTiltFilter::new(),
            air_lp_left: OnePoleLowpass::new(),
            air_lp_right: OnePoleLowpass::new(),
            telemetry: SpatialPannerTelemetry::default(),
        })
    }

    pub fn from_speaker_count(
        sample_rate_hz: u32,
        speaker_count: usize,
    ) -> Result<Self, SpatialPannerError> {
        let layout = match speaker_count {
            2 => SpeakerLayoutKind::Stereo20,
            6 => SpeakerLayoutKind::Surround51,
            8 => SpeakerLayoutKind::Surround71,
            12 => SpeakerLayoutKind::Atmos714,
            16 => SpeakerLayoutKind::Atmos916,
            _ => return Err(SpatialPannerError::InvalidSpeakerCount(speaker_count)),
        };
        Self::new(sample_rate_hz, layout)
    }

    pub fn reset(&mut self) {
        self.itd_left_line = [0.0; MAX_ITD_DELAY_SAMPLES];
        self.itd_right_line = [0.0; MAX_ITD_DELAY_SAMPLES];
        self.write_pos = 0;
        self.shadow_left.reset();
        self.shadow_right.reset();
        self.elev_left.reset();
        self.elev_right.reset();
        self.air_lp_left.reset();
        self.air_lp_right.reset();
        self.telemetry = SpatialPannerTelemetry::default();
    }

    #[must_use]
    pub const fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    #[must_use]
    pub const fn speaker_count(&self) -> usize {
        self.layout.speaker_count
    }

    #[must_use]
    pub const fn telemetry(&self) -> SpatialPannerTelemetry {
        self.telemetry
    }

    #[must_use]
    pub const fn layout(&self) -> &SpeakerArrayConfig {
        &self.layout
    }

    pub fn compute_speaker_gains(
        &self,
        azimuth_deg: f32,
        elevation_deg: f32,
        spread: f32,
        gains_out: &mut [f32; MAX_SPEAKER_CHANNELS],
    ) -> usize {
        let (count, _tri) =
            self.layout
                .compute_vbap_gains(azimuth_deg, elevation_deg, spread, gains_out);
        count
    }

    pub fn process_binaural_block(
        &mut self,
        mono_in: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
        params: &SpatialPannerParams,
    ) -> Result<SpatialPannerTelemetry, SpatialPannerError> {
        if mono_in.len() != out_left.len() || mono_in.len() != out_right.len() {
            return Err(SpatialPannerError::BufferLengthMismatch);
        }
        validate_params(params)?;
        let mut vbap_gains = [0.0f32; MAX_SPEAKER_CHANNELS];
        let (active_speakers, active_tri) = self.layout.compute_vbap_gains(
            params.azimuth_deg,
            params.elevation_deg,
            params.spread,
            &mut vbap_gains,
        );
        let cues = compute_binaural_cues(
            params.azimuth_deg,
            params.elevation_deg,
            params.distance_norm,
            params.head_radius_m,
            self.sample_rate_hz,
        );
        let elev_lp_coeff = one_pole_coeff_hz(2_500.0, self.sample_rate_hz);
        let mut peak_abs = 0.0f32;
        let mut i = 0usize;
        while i < mono_in.len() {
            let (clean_in, non_finite, denormal) = sanitize_input_sample(mono_in[i]);
            if non_finite {
                self.telemetry.sanitized_non_finite_count =
                    self.telemetry.sanitized_non_finite_count.saturating_add(1);
            }
            if denormal {
                self.telemetry.sanitized_denormal_count =
                    self.telemetry.sanitized_denormal_count.saturating_add(1);
            }
            let (raw_l, raw_r) = if params.bypass_binaural {
                self.write_delay_sample(clean_in, clean_in);
                (clean_in, clean_in)
            } else {
                self.write_delay_sample(clean_in, clean_in);
                let dl = self.read_delay_linear(true, cues.itd_samples_left);
                let dr = self.read_delay_linear(false, cues.itd_samples_right);
                let sl = self.shadow_left.process(dl, cues.shadow_lp_left) * cues.gain_left;
                let sr = self.shadow_right.process(dr, cues.shadow_lp_right) * cues.gain_right;
                let el = self
                    .elev_left
                    .process(sl, elev_lp_coeff, cues.elevation_high_gain);
                let er = self
                    .elev_right
                    .process(sr, elev_lp_coeff, cues.elevation_high_gain);
                let al = self.air_lp_left.process(el, cues.air_absorption_lp) * cues.distance_gain;
                let ar = self.air_lp_right.process(er, cues.air_absorption_lp) * cues.distance_gain;
                (al, ar)
            };
            let (final_l, nf_l, cl_l) = sanitize_sample(raw_l, params.safety_ceiling);
            let (final_r, nf_r, cl_r) = sanitize_sample(raw_r, params.safety_ceiling);
            if nf_l || nf_r {
                self.telemetry.sanitized_non_finite_count = self
                    .telemetry
                    .sanitized_non_finite_count
                    .saturating_add(u64::from(nf_l) + u64::from(nf_r));
            }
            if cl_l || cl_r {
                self.telemetry.clamped_sample_count = self
                    .telemetry
                    .clamped_sample_count
                    .saturating_add(u64::from(cl_l) + u64::from(cl_r));
            }
            out_left[i] = final_l;
            out_right[i] = final_r;
            let sample_peak = final_l.abs().max(final_r.abs());
            if sample_peak > peak_abs {
                peak_abs = sample_peak;
            }
            i += 1;
        }
        self.telemetry.peak_abs_output = peak_abs;
        self.telemetry.active_speaker_count = active_speakers;
        self.telemetry.last_itd_samples = cues.signed_itd_samples;
        self.telemetry.last_ild_db = cues.ild_db;
        self.telemetry.last_elevation_gain_db = cues.elevation_gain_db;
        self.telemetry.last_active_triangle = active_tri;
        Ok(self.telemetry)
    }

    pub fn process_vbap_block(
        &mut self,
        mono_in: &[f32],
        outputs: &mut [&mut [f32]],
        params: &SpatialPannerParams,
    ) -> Result<SpatialPannerTelemetry, SpatialPannerError> {
        if outputs.len() < self.layout.speaker_count {
            return Err(SpatialPannerError::InvalidSpeakerCount(outputs.len()));
        }
        validate_params(params)?;
        let frames = mono_in.len();
        let mut ch = 0usize;
        while ch < self.layout.speaker_count {
            if outputs[ch].len() != frames {
                return Err(SpatialPannerError::BufferLengthMismatch);
            }
            ch += 1;
        }
        let mut gains = [0.0f32; MAX_SPEAKER_CHANNELS];
        let (active_speakers, active_tri) = self.layout.compute_vbap_gains(
            params.azimuth_deg,
            params.elevation_deg,
            params.spread,
            &mut gains,
        );
        let distance_gain = compute_distance_attenuation(params.distance_norm);
        let mut peak_abs = 0.0f32;
        let mut i = 0usize;
        while i < frames {
            let (clean_in, non_finite, denormal) = sanitize_input_sample(mono_in[i]);
            if non_finite {
                self.telemetry.sanitized_non_finite_count =
                    self.telemetry.sanitized_non_finite_count.saturating_add(1);
            }
            if denormal {
                self.telemetry.sanitized_denormal_count =
                    self.telemetry.sanitized_denormal_count.saturating_add(1);
            }
            let attenuated = clean_in * distance_gain;
            let mut c = 0usize;
            while c < self.layout.speaker_count {
                let raw = attenuated * gains[c];
                let (clean_out, nf_out, clamped) = sanitize_sample(raw, params.safety_ceiling);
                if nf_out {
                    self.telemetry.sanitized_non_finite_count =
                        self.telemetry.sanitized_non_finite_count.saturating_add(1);
                }
                if clamped {
                    self.telemetry.clamped_sample_count =
                        self.telemetry.clamped_sample_count.saturating_add(1);
                }
                outputs[c][i] = clean_out;
                let a = clean_out.abs();
                if a > peak_abs {
                    peak_abs = a;
                }
                c += 1;
            }
            i += 1;
        }
        self.telemetry.peak_abs_output = peak_abs;
        self.telemetry.active_speaker_count = active_speakers;
        self.telemetry.last_active_triangle = active_tri;
        Ok(self.telemetry)
    }

    fn write_delay_sample(&mut self, left: f32, right: f32) {
        self.itd_left_line[self.write_pos] = left;
        self.itd_right_line[self.write_pos] = right;
        self.write_pos = (self.write_pos + 1) % MAX_ITD_DELAY_SAMPLES;
    }

    fn read_delay_linear(&self, is_left: bool, delay_samples: f32) -> f32 {
        let max_delay = (MAX_ITD_DELAY_SAMPLES - 2) as f32;
        let d = delay_samples.clamp(0.0, max_delay);
        let d_int = d as usize;
        let frac = d - (d_int as f32);
        let latest = (self.write_pos + MAX_ITD_DELAY_SAMPLES - 1) % MAX_ITD_DELAY_SAMPLES;
        let idx0 = (latest + MAX_ITD_DELAY_SAMPLES - d_int) % MAX_ITD_DELAY_SAMPLES;
        let idx1 = (idx0 + MAX_ITD_DELAY_SAMPLES - 1) % MAX_ITD_DELAY_SAMPLES;
        let line = if is_left {
            &self.itd_left_line
        } else {
            &self.itd_right_line
        };
        line[idx0] + (line[idx1] - line[idx0]) * frac
    }
}

#[must_use]
pub fn sanitize_input_sample(sample: f32) -> (f32, bool, bool) {
    if !sample.is_finite() {
        return (0.0, true, false);
    }
    if sample == 0.0 {
        return (0.0, false, false);
    }
    if sample.abs() < DENORMAL_FLUSH_THRESHOLD {
        return (0.0, false, true);
    }
    (sample, false, false)
}

#[must_use]
pub fn sanitize_sample(sample: f32, safety_ceiling: f32) -> (f32, bool, bool) {
    if !sample.is_finite() {
        return (0.0, true, false);
    }
    let ceiling = if safety_ceiling.is_finite() && safety_ceiling > 0.0 {
        safety_ceiling
    } else {
        DEFAULT_SAFETY_CEILING_LINEAR
    };
    if sample == 0.0 || sample.abs() < DENORMAL_FLUSH_THRESHOLD {
        return (0.0, false, false);
    }
    if sample > ceiling {
        return (ceiling, false, true);
    }
    if sample < -ceiling {
        return (-ceiling, false, true);
    }
    (sample, false, false)
}

pub fn normalize_vbap_gains(gains: &mut [f32; MAX_SPEAKER_CHANNELS], active_count: usize) {
    let limit = active_count.min(MAX_SPEAKER_CHANNELS);
    let mut sum_sq = 0.0f32;
    let mut i = 0usize;
    while i < limit {
        let g = if gains[i].is_finite() && gains[i] > 0.0 {
            gains[i]
        } else {
            0.0
        };
        gains[i] = g;
        sum_sq += g * g;
        i += 1;
    }
    if sum_sq <= 1.0e-12 {
        return;
    }
    let inv = 1.0 / sum_sq.sqrt();
    let mut j = 0usize;
    while j < limit {
        gains[j] *= inv;
        j += 1;
    }
    let mut k = limit;
    while k < MAX_SPEAKER_CHANNELS {
        gains[k] = 0.0;
        k += 1;
    }
}

#[must_use]
pub fn compute_woodworth_itd_samples(
    azimuth_deg: f32,
    elevation_deg: f32,
    head_radius_m: f32,
    sample_rate_hz: u32,
) -> f32 {
    let az_deg = wrap_azimuth_deg(azimuth_deg);
    let el_rad = clamp_elevation_deg(elevation_deg) * (PI / 180.0);
    let abs_az_rad = az_deg.abs() * (PI / 180.0);
    let r = head_radius_m.clamp(MIN_HEAD_RADIUS_M, MAX_HEAD_RADIUS_M);
    let path_factor = if abs_az_rad <= PI * 0.5 {
        abs_az_rad + abs_az_rad.sin()
    } else {
        (PI - abs_az_rad) + abs_az_rad.sin()
    };
    let delay_sec = (r / SPEED_OF_SOUND_MPS) * path_factor * el_rad.cos();
    let samples = delay_sec * (sample_rate_hz as f32);
    let clamped = samples.clamp(0.0, (MAX_ITD_DELAY_SAMPLES - 2) as f32);
    if az_deg >= 0.0 { clamped } else { -clamped }
}

#[must_use]
pub fn compute_distance_attenuation(distance_norm: f32) -> f32 {
    let d = clamp_unit(distance_norm);
    1.0 / (1.0 + 2.0 * d)
}

#[must_use]
pub fn compute_binaural_cues(
    azimuth_deg: f32,
    elevation_deg: f32,
    distance_norm: f32,
    head_radius_m: f32,
    sample_rate_hz: u32,
) -> BinauralCueValues {
    let az_deg = wrap_azimuth_deg(azimuth_deg);
    let el_deg = clamp_elevation_deg(elevation_deg);
    let az_rad = az_deg * (PI / 180.0);
    let el_rad = el_deg * (PI / 180.0);
    let signed_itd = compute_woodworth_itd_samples(az_deg, el_deg, head_radius_m, sample_rate_hz);
    let (itd_left, itd_right) = if signed_itd >= 0.0 {
        (signed_itd, 0.0)
    } else {
        (0.0, -signed_itd)
    };
    let lateral = az_rad.sin() * el_rad.cos();
    let max_ild_db = 9.0f32;
    let ild_db = lateral * max_ild_db;
    let gain_left = db_to_linear(-ild_db.max(0.0) * 0.85);
    let gain_right = db_to_linear(-(-ild_db).max(0.0) * 0.85);
    let shadow_cutoff_left = 18_000.0 - lateral.max(0.0) * 14_500.0;
    let shadow_cutoff_right = 18_000.0 - (-lateral).max(0.0) * 14_500.0;
    let elev_norm = el_deg / 90.0;
    let elevation_gain_db = elev_norm * 4.5;
    let elevation_high_gain = db_to_linear(elevation_gain_db);
    let d = clamp_unit(distance_norm);
    let distance_gain = compute_distance_attenuation(d);
    let air_cutoff = 19_000.0 - d * 11_000.0;
    BinauralCueValues {
        itd_samples_left: itd_left,
        itd_samples_right: itd_right,
        signed_itd_samples: signed_itd,
        gain_left,
        gain_right,
        ild_db,
        shadow_lp_left: one_pole_coeff_hz(shadow_cutoff_left, sample_rate_hz),
        shadow_lp_right: one_pole_coeff_hz(shadow_cutoff_right, sample_rate_hz),
        elevation_high_gain,
        elevation_gain_db,
        distance_gain,
        air_absorption_lp: one_pole_coeff_hz(air_cutoff, sample_rate_hz),
    }
}

fn validate_params(params: &SpatialPannerParams) -> Result<(), SpatialPannerError> {
    if !params.safety_ceiling.is_finite() || params.safety_ceiling <= 0.0 {
        return Err(SpatialPannerError::InvalidSafetyCeiling);
    }
    if !params.head_radius_m.is_finite()
        || params.head_radius_m < MIN_HEAD_RADIUS_M
        || params.head_radius_m > MAX_HEAD_RADIUS_M
    {
        return Err(SpatialPannerError::InvalidHeadRadius);
    }
    Ok(())
}

#[must_use]
fn sanitize_finite_or_zero(value: f32) -> f32 {
    if value.is_finite() && value != 0.0 {
        value
    } else {
        0.0
    }
}

#[must_use]
fn clamp_unit(value: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    value.clamp(0.0, 1.0)
}

#[must_use]
fn clamp_elevation_deg(elevation_deg: f32) -> f32 {
    if !elevation_deg.is_finite() {
        return 0.0;
    }
    elevation_deg.clamp(-90.0, 90.0)
}

#[must_use]
fn wrap_azimuth_deg(azimuth_deg: f32) -> f32 {
    if !azimuth_deg.is_finite() {
        return 0.0;
    }
    let mut a = azimuth_deg % 360.0;
    if a > 180.0 {
        a -= 360.0;
    } else if a < -180.0 {
        a += 360.0;
    }
    a
}

#[must_use]
fn one_pole_coeff_hz(cutoff_hz: f32, sample_rate_hz: u32) -> f32 {
    let sr = sample_rate_hz as f32;
    if sr <= 0.0 || !cutoff_hz.is_finite() {
        return 0.0;
    }
    let clamped_hz = cutoff_hz.clamp(100.0, sr * 0.45);
    let w = -2.0 * PI * clamped_hz / sr;
    w.exp().clamp(0.0, 0.9999)
}

#[must_use]
fn db_to_linear(db: f32) -> f32 {
    if !db.is_finite() {
        return 1.0;
    }
    10.0f32.powf(db * 0.05)
}

#[cfg(test)]
mod tests;
