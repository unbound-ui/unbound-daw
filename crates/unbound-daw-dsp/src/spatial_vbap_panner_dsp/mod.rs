use core::error::Error;
use core::f32::consts::PI;
use core::fmt;

pub const MAX_SPEAKERS: usize = 8;
pub const MAX_PAIRS: usize = 8;
pub const MAX_TRIANGLES: usize = 16;

const TWO_PI: f32 = PI * 2.0;
const HALF_PI: f32 = PI * 0.5;
const LN_2: f32 = 0.693_147_2;
const INV_LN_2: f32 = 1.442_695;
const MIN_DET: f32 = 1.0e-5;
const GAIN_NEG_TOL: f32 = -1.0e-4;
const NORM_EPS: f32 = 1.0e-6;
const MIN_SAMPLE_RATE: f32 = 1.0;
const MAX_SAMPLE_RATE: f32 = 768_000.0;
const MAX_SMOOTHING_MS: f32 = 10_000.0;
const MAX_SPREAD_RADIUS_RAD: f32 = HALF_PI * 0.75;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VbapError {
    InvalidSampleRate,
    InvalidSmoothingTime,
    InvalidSpeakerCount,
    InvalidSpeakerVector,
    InvalidTriangleIndex,
    InvalidTriangleCount,
    DegenerateBasis,
    InvalidDirection,
    InvalidSpread,
    OutputBufferTooSmall,
}

impl VbapError {
    pub const fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须为有限正数且处于允许范围内",
            Self::InvalidSmoothingTime => "平滑时间常数无效，必须为非负有限数值",
            Self::InvalidSpeakerCount => "扬声器数量越界，无法构建有效的声像阵列",
            Self::InvalidSpeakerVector => "扬声器方向向量无效或长度过小",
            Self::InvalidTriangleIndex => "三角形扬声器索引越界或存在重复顶点",
            Self::InvalidTriangleCount => "三角形数量越界，超过固定容量上限",
            Self::DegenerateBasis => "扬声器基矩阵退化或共线共面，无法求逆",
            Self::InvalidDirection => "声源方向向量无效或包含非有限数值",
            Self::InvalidSpread => "扩散度参数无效，必须为有限数值",
            Self::OutputBufferTooSmall => "输出声道缓冲长度小于当前阵列声道数",
        }
    }
}

impl fmt::Display for VbapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl Error for VbapError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VbapMode {
    Mode2D,
    Mode3D,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpeakerPreset {
    Stereo,
    Surround51,
    Surround71,
}

impl SpeakerPreset {
    pub const fn channel_count(self) -> usize {
        match self {
            Self::Stereo => 2,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
        }
    }

    pub const fn directional_speaker_count(self) -> usize {
        match self {
            Self::Stereo => 2,
            Self::Surround51 => 5,
            Self::Surround71 => 7,
        }
    }

    pub const fn lfe_channel(self) -> Option<usize> {
        match self {
            Self::Stereo => None,
            Self::Surround51 => Some(3),
            Self::Surround71 => Some(3),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub const ZERO: Self = Self {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };

    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    pub fn from_angles_deg(azimuth_deg: f32, elevation_deg: f32) -> Self {
        let az = azimuth_deg * (PI / 180.0);
        let el = elevation_deg * (PI / 180.0);
        let cos_el = cos_f32(el);
        Self {
            x: sin_f32(az) * cos_el,
            y: cos_f32(az) * cos_el,
            z: sin_f32(el),
        }
    }

    pub fn dot(self, rhs: Self) -> f32 {
        self.x * rhs.x + self.y * rhs.y + self.z * rhs.z
    }

    pub fn cross(self, rhs: Self) -> Self {
        Self {
            x: self.y * rhs.z - self.z * rhs.y,
            y: self.z * rhs.x - self.x * rhs.z,
            z: self.x * rhs.y - self.y * rhs.x,
        }
    }

    pub fn norm_sq(self) -> f32 {
        self.dot(self)
    }

    pub fn norm(self) -> f32 {
        sqrt_f32(self.norm_sq())
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }

    pub fn normalized(self) -> Option<Self> {
        if !self.is_finite() {
            return None;
        }
        let n = self.norm();
        if !n.is_finite() || n <= NORM_EPS {
            return None;
        }
        let inv = 1.0 / n;
        Some(Self {
            x: self.x * inv,
            y: self.y * inv,
            z: self.z * inv,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SanitizeStats {
    pub nan_replaced: u64,
    pub inf_replaced: u64,
    pub subnormal_flushed: u64,
}

impl SanitizeStats {
    pub const fn total_events(self) -> u64 {
        self.nan_replaced
            .saturating_add(self.inf_replaced)
            .saturating_add(self.subnormal_flushed)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct SpeakerPair {
    i0: usize,
    i1: usize,
    inv: [f32; 4],
}

impl SpeakerPair {
    const EMPTY: Self = Self {
        i0: 0,
        i1: 0,
        inv: [0.0; 4],
    };
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct SpeakerTriangle {
    i0: usize,
    i1: usize,
    i2: usize,
    inv: [f32; 9],
}

impl SpeakerTriangle {
    const EMPTY: Self = Self {
        i0: 0,
        i1: 0,
        i2: 0,
        inv: [0.0; 9],
    };
}

#[derive(Debug, Clone, Copy)]
pub struct VbapPanner {
    mode: VbapMode,
    channel_count: usize,
    speaker_count: usize,
    lfe_channel: Option<usize>,
    speaker_channels: [usize; MAX_SPEAKERS],
    speakers: [Vec3; MAX_SPEAKERS],
    pairs: [SpeakerPair; MAX_PAIRS],
    pair_count: usize,
    triangles: [SpeakerTriangle; MAX_TRIANGLES],
    triangle_count: usize,
    sample_rate: f32,
    smoothing_ms: f32,
    smooth_coeff: f32,
    spread: f32,
    lfe_send: f32,
    target_gains: [f32; MAX_SPEAKERS],
    current_gains: [f32; MAX_SPEAKERS],
    stats: SanitizeStats,
}

impl VbapPanner {
    pub fn from_preset(
        preset: SpeakerPreset,
        sample_rate: f32,
        smoothing_ms: f32,
    ) -> Result<Self, VbapError> {
        let mut panner = Self::empty(
            VbapMode::Mode2D,
            preset.channel_count(),
            preset.lfe_channel(),
            sample_rate,
            smoothing_ms,
        )?;
        match preset {
            SpeakerPreset::Stereo => {
                panner.set_speaker_entry(0, 0, Vec3::from_angles_deg(-30.0, 0.0))?;
                panner.set_speaker_entry(1, 1, Vec3::from_angles_deg(30.0, 0.0))?;
                panner.speaker_count = 2;
                panner.add_pair(0, 1)?;
            }
            SpeakerPreset::Surround51 => {
                panner.set_speaker_entry(0, 0, Vec3::from_angles_deg(-30.0, 0.0))?;
                panner.set_speaker_entry(1, 2, Vec3::from_angles_deg(0.0, 0.0))?;
                panner.set_speaker_entry(2, 1, Vec3::from_angles_deg(30.0, 0.0))?;
                panner.set_speaker_entry(3, 5, Vec3::from_angles_deg(110.0, 0.0))?;
                panner.set_speaker_entry(4, 4, Vec3::from_angles_deg(-110.0, 0.0))?;
                panner.speaker_count = 5;
                panner.add_ring_pairs()?;
            }
            SpeakerPreset::Surround71 => {
                panner.set_speaker_entry(0, 0, Vec3::from_angles_deg(-30.0, 0.0))?;
                panner.set_speaker_entry(1, 2, Vec3::from_angles_deg(0.0, 0.0))?;
                panner.set_speaker_entry(2, 1, Vec3::from_angles_deg(30.0, 0.0))?;
                panner.set_speaker_entry(3, 5, Vec3::from_angles_deg(90.0, 0.0))?;
                panner.set_speaker_entry(4, 7, Vec3::from_angles_deg(150.0, 0.0))?;
                panner.set_speaker_entry(5, 6, Vec3::from_angles_deg(-150.0, 0.0))?;
                panner.set_speaker_entry(6, 4, Vec3::from_angles_deg(-90.0, 0.0))?;
                panner.speaker_count = 7;
                panner.add_ring_pairs()?;
            }
        }
        panner.set_direction_angles_deg(0.0, 0.0)?;
        panner.snap_gains();
        Ok(panner)
    }

    pub fn from_speakers_2d(
        azimuths_deg: &[f32],
        sample_rate: f32,
        smoothing_ms: f32,
    ) -> Result<Self, VbapError> {
        let count = azimuths_deg.len();
        if !(2..=MAX_SPEAKERS).contains(&count) {
            return Err(VbapError::InvalidSpeakerCount);
        }
        let mut panner = Self::empty(VbapMode::Mode2D, count, None, sample_rate, smoothing_ms)?;
        let mut idx = 0;
        while idx < count {
            let az = azimuths_deg[idx];
            if !az.is_finite() {
                return Err(VbapError::InvalidSpeakerVector);
            }
            panner.set_speaker_entry(idx, idx, Vec3::from_angles_deg(az, 0.0))?;
            idx += 1;
        }
        panner.speaker_count = count;
        if count == 2 {
            panner.add_pair(0, 1)?;
        } else {
            panner.add_ring_pairs()?;
        }
        panner.set_direction_angles_deg(0.0, 0.0)?;
        panner.snap_gains();
        Ok(panner)
    }

    pub fn from_speakers_3d(
        directions: &[Vec3],
        triangles: &[[usize; 3]],
        sample_rate: f32,
        smoothing_ms: f32,
    ) -> Result<Self, VbapError> {
        let count = directions.len();
        if !(3..=MAX_SPEAKERS).contains(&count) {
            return Err(VbapError::InvalidSpeakerCount);
        }
        if triangles.is_empty() || triangles.len() > MAX_TRIANGLES {
            return Err(VbapError::InvalidTriangleCount);
        }
        let mut panner = Self::empty(VbapMode::Mode3D, count, None, sample_rate, smoothing_ms)?;
        let mut idx = 0;
        while idx < count {
            panner.set_speaker_entry(idx, idx, directions[idx])?;
            idx += 1;
        }
        panner.speaker_count = count;
        let mut tri_idx = 0;
        while tri_idx < triangles.len() {
            let t = triangles[tri_idx];
            panner.add_triangle(t[0], t[1], t[2])?;
            tri_idx += 1;
        }
        panner.set_direction(Vec3::new(0.0, 1.0, 0.0))?;
        panner.snap_gains();
        Ok(panner)
    }

    fn empty(
        mode: VbapMode,
        channel_count: usize,
        lfe_channel: Option<usize>,
        sample_rate: f32,
        smoothing_ms: f32,
    ) -> Result<Self, VbapError> {
        if !sample_rate.is_finite() || !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&sample_rate) {
            return Err(VbapError::InvalidSampleRate);
        }
        if !smoothing_ms.is_finite() || !(0.0..=MAX_SMOOTHING_MS).contains(&smoothing_ms) {
            return Err(VbapError::InvalidSmoothingTime);
        }
        let smooth_coeff = compute_smooth_coeff(sample_rate, smoothing_ms);
        Ok(Self {
            mode,
            channel_count,
            speaker_count: 0,
            lfe_channel,
            speaker_channels: [0; MAX_SPEAKERS],
            speakers: [Vec3::ZERO; MAX_SPEAKERS],
            pairs: [SpeakerPair::EMPTY; MAX_PAIRS],
            pair_count: 0,
            triangles: [SpeakerTriangle::EMPTY; MAX_TRIANGLES],
            triangle_count: 0,
            sample_rate,
            smoothing_ms,
            smooth_coeff,
            spread: 0.0,
            lfe_send: 0.0,
            target_gains: [0.0; MAX_SPEAKERS],
            current_gains: [0.0; MAX_SPEAKERS],
            stats: SanitizeStats::default(),
        })
    }

    fn set_speaker_entry(
        &mut self,
        speaker_idx: usize,
        channel_idx: usize,
        raw: Vec3,
    ) -> Result<(), VbapError> {
        if speaker_idx >= MAX_SPEAKERS || channel_idx >= self.channel_count {
            return Err(VbapError::InvalidSpeakerCount);
        }
        let unit = match raw.normalized() {
            Some(v) => v,
            None => return Err(VbapError::InvalidSpeakerVector),
        };
        let normalized_dir = match self.mode {
            VbapMode::Mode2D => {
                let planar = Vec3::new(unit.x, unit.y, 0.0);
                match planar.normalized() {
                    Some(v) => v,
                    None => return Err(VbapError::InvalidSpeakerVector),
                }
            }
            VbapMode::Mode3D => unit,
        };
        self.speaker_channels[speaker_idx] = channel_idx;
        self.speakers[speaker_idx] = normalized_dir;
        Ok(())
    }

    fn add_ring_pairs(&mut self) -> Result<(), VbapError> {
        let count = self.speaker_count;
        let mut idx = 0;
        while idx < count {
            let next = (idx + 1) % count;
            self.add_pair(idx, next)?;
            idx += 1;
        }
        Ok(())
    }

    fn add_pair(&mut self, i0: usize, i1: usize) -> Result<(), VbapError> {
        if self.pair_count >= MAX_PAIRS {
            return Err(VbapError::InvalidSpeakerCount);
        }
        if i0 >= self.speaker_count || i1 >= self.speaker_count || i0 == i1 {
            return Err(VbapError::InvalidSpeakerCount);
        }
        let a = self.speakers[i0];
        let b = self.speakers[i1];
        let inv = match invert_2x2(a.x, b.x, a.y, b.y) {
            Some(m) => m,
            None => return Err(VbapError::DegenerateBasis),
        };
        self.pairs[self.pair_count] = SpeakerPair { i0, i1, inv };
        self.pair_count += 1;
        Ok(())
    }

    fn add_triangle(&mut self, i0: usize, i1: usize, i2: usize) -> Result<(), VbapError> {
        if self.triangle_count >= MAX_TRIANGLES {
            return Err(VbapError::InvalidTriangleCount);
        }
        if i0 >= self.speaker_count || i1 >= self.speaker_count || i2 >= self.speaker_count {
            return Err(VbapError::InvalidTriangleIndex);
        }
        if i0 == i1 || i1 == i2 || i0 == i2 {
            return Err(VbapError::InvalidTriangleIndex);
        }
        let s0 = self.speakers[i0];
        let s1 = self.speakers[i1];
        let s2 = self.speakers[i2];
        let inv = match invert_3x3(s0, s1, s2) {
            Some(m) => m,
            None => return Err(VbapError::DegenerateBasis),
        };
        self.triangles[self.triangle_count] = SpeakerTriangle { i0, i1, i2, inv };
        self.triangle_count += 1;
        Ok(())
    }

    pub const fn mode(&self) -> VbapMode {
        self.mode
    }

    pub const fn channel_count(&self) -> usize {
        self.channel_count
    }

    pub const fn speaker_count(&self) -> usize {
        self.speaker_count
    }

    pub const fn lfe_channel(&self) -> Option<usize> {
        self.lfe_channel
    }

    pub const fn sample_rate(&self) -> f32 {
        self.sample_rate
    }

    pub const fn smoothing_ms(&self) -> f32 {
        self.smoothing_ms
    }

    pub const fn spread(&self) -> f32 {
        self.spread
    }

    pub const fn lfe_send(&self) -> f32 {
        self.lfe_send
    }

    pub const fn stats(&self) -> SanitizeStats {
        self.stats
    }

    pub fn reset_stats(&mut self) {
        self.stats = SanitizeStats::default();
    }

    pub fn set_smoothing_ms(&mut self, smoothing_ms: f32) -> Result<(), VbapError> {
        if !smoothing_ms.is_finite() || !(0.0..=MAX_SMOOTHING_MS).contains(&smoothing_ms) {
            return Err(VbapError::InvalidSmoothingTime);
        }
        self.smoothing_ms = smoothing_ms;
        self.smooth_coeff = compute_smooth_coeff(self.sample_rate, smoothing_ms);
        Ok(())
    }

    pub fn set_lfe_send(&mut self, gain: f32) {
        let clean = sanitize_f32(gain, &mut self.stats);
        self.lfe_send = clean.clamp(0.0, 1.0);
    }

    pub fn set_spread(&mut self, spread: f32) -> Result<(), VbapError> {
        if !spread.is_finite() {
            self.record_non_finite(spread);
            return Err(VbapError::InvalidSpread);
        }
        let clean = sanitize_f32(spread, &mut self.stats);
        self.spread = clean.clamp(0.0, 1.0);
        Ok(())
    }

    pub fn set_direction_angles_deg(
        &mut self,
        azimuth_deg: f32,
        elevation_deg: f32,
    ) -> Result<(), VbapError> {
        if !azimuth_deg.is_finite() {
            self.record_non_finite(azimuth_deg);
            return Err(VbapError::InvalidDirection);
        }
        if !elevation_deg.is_finite() {
            self.record_non_finite(elevation_deg);
            return Err(VbapError::InvalidDirection);
        }
        let az = sanitize_f32(azimuth_deg, &mut self.stats);
        let el = sanitize_f32(elevation_deg, &mut self.stats).clamp(-90.0, 90.0);
        let dir = Vec3::from_angles_deg(az, el);
        self.set_direction(dir)
    }

    pub fn set_direction(&mut self, direction: Vec3) -> Result<(), VbapError> {
        if !direction.is_finite() {
            self.record_non_finite(direction.x);
            self.record_non_finite(direction.y);
            self.record_non_finite(direction.z);
            return Err(VbapError::InvalidDirection);
        }
        let sx = sanitize_f32(direction.x, &mut self.stats);
        let sy = sanitize_f32(direction.y, &mut self.stats);
        let sz = sanitize_f32(direction.z, &mut self.stats);
        let projected = match self.mode {
            VbapMode::Mode2D => Vec3::new(sx, sy, 0.0),
            VbapMode::Mode3D => Vec3::new(sx, sy, sz),
        };
        let unit = match projected.normalized() {
            Some(v) => v,
            None => return Err(VbapError::InvalidDirection),
        };
        let mut computed = [0.0_f32; MAX_SPEAKERS];
        if self.spread <= NORM_EPS {
            self.solve_point(unit, &mut computed);
        } else {
            self.solve_with_spread(unit, &mut computed);
        }
        normalize_equal_power(&mut computed, self.speaker_count);
        let mut idx = 0;
        while idx < self.speaker_count {
            self.target_gains[idx] = sanitize_f32(computed[idx], &mut self.stats);
            idx += 1;
        }
        Ok(())
    }

    pub fn snap_gains(&mut self) {
        let mut idx = 0;
        while idx < self.speaker_count {
            self.current_gains[idx] = sanitize_f32(self.target_gains[idx], &mut self.stats);
            idx += 1;
        }
    }

    pub fn target_gains_by_channel(&self, out: &mut [f32]) -> Result<(), VbapError> {
        if out.len() < self.channel_count {
            return Err(VbapError::OutputBufferTooSmall);
        }
        out[..self.channel_count].fill(0.0);
        let mut idx = 0;
        while idx < self.speaker_count {
            let ch = self.speaker_channels[idx];
            out[ch] = self.target_gains[idx];
            idx += 1;
        }
        if let Some(lfe_ch) = self.lfe_channel {
            out[lfe_ch] = self.lfe_send;
        }
        Ok(())
    }

    pub fn current_gains_by_channel(&self, out: &mut [f32]) -> Result<(), VbapError> {
        if out.len() < self.channel_count {
            return Err(VbapError::OutputBufferTooSmall);
        }
        out[..self.channel_count].fill(0.0);
        let mut idx = 0;
        while idx < self.speaker_count {
            let ch = self.speaker_channels[idx];
            out[ch] = self.current_gains[idx];
            idx += 1;
        }
        if let Some(lfe_ch) = self.lfe_channel {
            out[lfe_ch] = self.lfe_send;
        }
        Ok(())
    }

    pub fn process_sample(&mut self, input: f32, out: &mut [f32]) -> Result<(), VbapError> {
        if out.len() < self.channel_count {
            return Err(VbapError::OutputBufferTooSmall);
        }
        let sample = sanitize_f32(input, &mut self.stats);
        out[..self.channel_count].fill(0.0);
        let coeff = self.smooth_coeff;
        let mut idx = 0;
        while idx < self.speaker_count {
            let target = self.target_gains[idx];
            let next = if coeff >= 1.0 {
                target
            } else {
                self.current_gains[idx] + coeff * (target - self.current_gains[idx])
            };
            let clean_gain = sanitize_f32(next, &mut self.stats);
            self.current_gains[idx] = clean_gain;
            let ch = self.speaker_channels[idx];
            out[ch] = sanitize_f32(sample * clean_gain, &mut self.stats);
            idx += 1;
        }
        if let Some(lfe_ch) = self.lfe_channel {
            out[lfe_ch] = sanitize_f32(sample * self.lfe_send, &mut self.stats);
        }
        Ok(())
    }

    pub fn process_block(
        &mut self,
        input: &[f32],
        output_channels: &mut [&mut [f32]],
    ) -> Result<(), VbapError> {
        if output_channels.len() < self.channel_count {
            return Err(VbapError::OutputBufferTooSmall);
        }
        let frames = input.len();
        let mut ch = 0;
        while ch < self.channel_count {
            if output_channels[ch].len() < frames {
                return Err(VbapError::OutputBufferTooSmall);
            }
            ch += 1;
        }
        let mut frame = 0;
        let mut scratch = [0.0_f32; MAX_SPEAKERS];
        while frame < frames {
            self.process_sample(input[frame], &mut scratch[..self.channel_count])?;
            let mut c = 0;
            while c < self.channel_count {
                output_channels[c][frame] = scratch[c];
                c += 1;
            }
            frame += 1;
        }
        Ok(())
    }

    fn record_non_finite(&mut self, value: f32) {
        if value.is_nan() {
            self.stats.nan_replaced = self.stats.nan_replaced.saturating_add(1);
        } else if value.is_infinite() {
            self.stats.inf_replaced = self.stats.inf_replaced.saturating_add(1);
        }
    }

    fn solve_point(&self, dir: Vec3, out: &mut [f32; MAX_SPEAKERS]) {
        out.fill(0.0);
        match self.mode {
            VbapMode::Mode2D => {
                let mut best_min = f32::NEG_INFINITY;
                let mut best_idx = 0_usize;
                let mut best_g = [0.0_f32; 2];
                let mut found = false;
                let mut p_idx = 0;
                while p_idx < self.pair_count {
                    let pair = self.pairs[p_idx];
                    let g0 = pair.inv[0] * dir.x + pair.inv[1] * dir.y;
                    let g1 = pair.inv[2] * dir.x + pair.inv[3] * dir.y;
                    let min_g = min_f32(g0, g1);
                    if min_g >= GAIN_NEG_TOL && min_g > best_min {
                        best_min = min_g;
                        best_idx = p_idx;
                        best_g[0] = max_f32(g0, 0.0);
                        best_g[1] = max_f32(g1, 0.0);
                        found = true;
                    }
                    p_idx += 1;
                }
                if found {
                    let pair = self.pairs[best_idx];
                    out[pair.i0] = best_g[0];
                    out[pair.i1] = best_g[1];
                } else {
                    self.assign_nearest_speaker(dir, out);
                }
            }
            VbapMode::Mode3D => {
                let mut best_min = f32::NEG_INFINITY;
                let mut best_idx = 0_usize;
                let mut best_g = [0.0_f32; 3];
                let mut found = false;
                let mut t_idx = 0;
                while t_idx < self.triangle_count {
                    let tri = self.triangles[t_idx];
                    let g0 = tri.inv[0] * dir.x + tri.inv[1] * dir.y + tri.inv[2] * dir.z;
                    let g1 = tri.inv[3] * dir.x + tri.inv[4] * dir.y + tri.inv[5] * dir.z;
                    let g2 = tri.inv[6] * dir.x + tri.inv[7] * dir.y + tri.inv[8] * dir.z;
                    let min_g = min_f32(min_f32(g0, g1), g2);
                    if min_g >= GAIN_NEG_TOL && min_g > best_min {
                        best_min = min_g;
                        best_idx = t_idx;
                        best_g[0] = max_f32(g0, 0.0);
                        best_g[1] = max_f32(g1, 0.0);
                        best_g[2] = max_f32(g2, 0.0);
                        found = true;
                    }
                    t_idx += 1;
                }
                if found {
                    let tri = self.triangles[best_idx];
                    out[tri.i0] = best_g[0];
                    out[tri.i1] = best_g[1];
                    out[tri.i2] = best_g[2];
                } else {
                    self.assign_nearest_speaker(dir, out);
                }
            }
        }
    }

    fn solve_with_spread(&self, dir: Vec3, out: &mut [f32; MAX_SPEAKERS]) {
        out.fill(0.0);
        let radius = self.spread * MAX_SPREAD_RADIUS_RAD;
        let mut accum_sq = [0.0_f32; MAX_SPEAKERS];
        let mut sample_gains = [0.0_f32; MAX_SPEAKERS];
        match self.mode {
            VbapMode::Mode2D => {
                let offsets = [-1.0_f32, -0.5, 0.0, 0.5, 1.0];
                let mut k = 0;
                while k < offsets.len() {
                    let angle = offsets[k] * radius;
                    let ca = cos_f32(angle);
                    let sa = sin_f32(angle);
                    let virtual_dir =
                        Vec3::new(dir.x * ca + dir.y * sa, -dir.x * sa + dir.y * ca, 0.0);
                    self.solve_point(virtual_dir, &mut sample_gains);
                    normalize_equal_power(&mut sample_gains, self.speaker_count);
                    let mut i = 0;
                    while i < self.speaker_count {
                        let g = sample_gains[i];
                        accum_sq[i] += g * g;
                        i += 1;
                    }
                    k += 1;
                }
            }
            VbapMode::Mode3D => {
                let ref_up = if abs_f32(dir.z) < 0.9 {
                    Vec3::new(0.0, 0.0, 1.0)
                } else {
                    Vec3::new(1.0, 0.0, 0.0)
                };
                let right = match dir.cross(ref_up).normalized() {
                    Some(v) => v,
                    None => Vec3::new(1.0, 0.0, 0.0),
                };
                let up = match right.cross(dir).normalized() {
                    Some(v) => v,
                    None => Vec3::new(0.0, 0.0, 1.0),
                };
                let s = sin_f32(radius);
                let c = cos_f32(radius);
                let virtual_dirs = [
                    dir,
                    Vec3::new(
                        dir.x * c + right.x * s,
                        dir.y * c + right.y * s,
                        dir.z * c + right.z * s,
                    ),
                    Vec3::new(
                        dir.x * c - right.x * s,
                        dir.y * c - right.y * s,
                        dir.z * c - right.z * s,
                    ),
                    Vec3::new(
                        dir.x * c + up.x * s,
                        dir.y * c + up.y * s,
                        dir.z * c + up.z * s,
                    ),
                    Vec3::new(
                        dir.x * c - up.x * s,
                        dir.y * c - up.y * s,
                        dir.z * c - up.z * s,
                    ),
                ];
                let mut k = 0;
                while k < virtual_dirs.len() {
                    let vd = match virtual_dirs[k].normalized() {
                        Some(v) => v,
                        None => dir,
                    };
                    self.solve_point(vd, &mut sample_gains);
                    normalize_equal_power(&mut sample_gains, self.speaker_count);
                    let mut i = 0;
                    while i < self.speaker_count {
                        let g = sample_gains[i];
                        accum_sq[i] += g * g;
                        i += 1;
                    }
                    k += 1;
                }
            }
        }
        let mut i = 0;
        while i < self.speaker_count {
            out[i] = sqrt_f32(accum_sq[i]);
            i += 1;
        }
    }

    fn assign_nearest_speaker(&self, dir: Vec3, out: &mut [f32; MAX_SPEAKERS]) {
        let mut best_dot = f32::NEG_INFINITY;
        let mut best_idx = 0_usize;
        let mut idx = 0;
        while idx < self.speaker_count {
            let d = self.speakers[idx].dot(dir);
            if d > best_dot {
                best_dot = d;
                best_idx = idx;
            }
            idx += 1;
        }
        out[best_idx] = 1.0;
    }
}

pub fn sanitize_f32(value: f32, stats: &mut SanitizeStats) -> f32 {
    if value.is_nan() {
        stats.nan_replaced = stats.nan_replaced.saturating_add(1);
        return 0.0;
    }
    if value.is_infinite() {
        stats.inf_replaced = stats.inf_replaced.saturating_add(1);
        return 0.0;
    }
    if value.is_subnormal() {
        stats.subnormal_flushed = stats.subnormal_flushed.saturating_add(1);
        return 0.0;
    }
    value
}

fn compute_smooth_coeff(sample_rate: f32, smoothing_ms: f32) -> f32 {
    if smoothing_ms <= 0.0 {
        return 1.0;
    }
    let tau_samples = smoothing_ms * 0.001 * sample_rate;
    if tau_samples <= NORM_EPS {
        return 1.0;
    }
    let coeff = 1.0 - exp_f32(-1.0 / tau_samples);
    coeff.clamp(0.0, 1.0)
}

fn normalize_equal_power(gains: &mut [f32; MAX_SPEAKERS], count: usize) {
    let mut sum_sq = 0.0_f32;
    let mut idx = 0;
    while idx < count {
        let g = gains[idx];
        sum_sq += g * g;
        idx += 1;
    }
    let norm = sqrt_f32(sum_sq);
    if !norm.is_finite() || norm <= NORM_EPS {
        return;
    }
    let inv = 1.0 / norm;
    let mut j = 0;
    while j < count {
        gains[j] *= inv;
        j += 1;
    }
}

fn invert_2x2(m00: f32, m01: f32, m10: f32, m11: f32) -> Option<[f32; 4]> {
    let det = m00 * m11 - m01 * m10;
    if !det.is_finite() || abs_f32(det) < MIN_DET {
        return None;
    }
    let inv_det = 1.0 / det;
    Some([m11 * inv_det, -m01 * inv_det, -m10 * inv_det, m00 * inv_det])
}

fn invert_3x3(c0: Vec3, c1: Vec3, c2: Vec3) -> Option<[f32; 9]> {
    let r0 = c1.cross(c2);
    let r1 = c2.cross(c0);
    let r2 = c0.cross(c1);
    let det = c0.dot(r0);
    if !det.is_finite() || abs_f32(det) < MIN_DET {
        return None;
    }
    let inv_det = 1.0 / det;
    Some([
        r0.x * inv_det,
        r0.y * inv_det,
        r0.z * inv_det,
        r1.x * inv_det,
        r1.y * inv_det,
        r1.z * inv_det,
        r2.x * inv_det,
        r2.y * inv_det,
        r2.z * inv_det,
    ])
}

fn abs_f32(x: f32) -> f32 {
    f32::from_bits(x.to_bits() & 0x7fff_ffff)
}

fn min_f32(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

fn max_f32(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

fn wrap_pi(mut x: f32) -> f32 {
    let turns = floor_f32((x + PI) / TWO_PI);
    x -= turns * TWO_PI;
    if x > PI {
        x -= TWO_PI;
    } else if x < -PI {
        x += TWO_PI;
    }
    x
}

fn floor_f32(x: f32) -> f32 {
    let truncated = x as i32;
    let t = truncated as f32;
    if x < t { t - 1.0 } else { t }
}

pub fn sin_f32(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let mut a = wrap_pi(x);
    if a > HALF_PI {
        a = PI - a;
    } else if a < -HALF_PI {
        a = -PI - a;
    }
    let a2 = a * a;
    let mut q = -1.0 / 39_916_800.0;
    q = q * a2 + 1.0 / 362_880.0;
    q = q * a2 - 1.0 / 5_040.0;
    q = q * a2 + 1.0 / 120.0;
    q = q * a2 - 1.0 / 6.0;
    q = q * a2 + 1.0;
    a * q
}

pub fn cos_f32(x: f32) -> f32 {
    sin_f32(x + HALF_PI)
}

pub fn sqrt_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut y = f32::from_bits(0x5f37_5a86 - (x.to_bits() >> 1));
    let half = 0.5 * x;
    y = y * (1.5 - half * y * y);
    y = y * (1.5 - half * y * y);
    y = y * (1.5 - half * y * y);
    x * y
}

pub fn exp_f32(x: f32) -> f32 {
    if x.is_nan() {
        return 0.0;
    }
    if x <= -87.0 {
        return 0.0;
    }
    if x >= 88.0 {
        return f32::MAX;
    }
    let k_f = floor_f32(x * INV_LN_2 + 0.5);
    let k = k_f as i32;
    let r = x - k_f * LN_2;
    let mut p = 1.0 / 720.0;
    p = p * r + 1.0 / 120.0;
    p = p * r + 1.0 / 24.0;
    p = p * r + 1.0 / 6.0;
    p = p * r + 0.5;
    p = p * r + 1.0;
    p = p * r + 1.0;
    let pow2 = f32::from_bits(((k + 127) as u32) << 23);
    p * pow2
}

#[cfg(test)]
mod tests;
