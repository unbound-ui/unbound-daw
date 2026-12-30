use core::f32::consts::{FRAC_PI_2, PI};
use core::fmt;

pub const DEFAULT_SAMPLE_RATE_HZ: f32 = 48_000.0;
pub const MIN_SAMPLE_RATE_HZ: f32 = 1.0;
pub const MAX_SAMPLE_RATE_HZ: f32 = 768_000.0;
pub const DENORMAL_THRESHOLD: f32 = 1.0e-30;
pub const DEFAULT_MORPH_DURATION_MS: f32 = 50.0;
pub const DEFAULT_CROSSFADE_MS: f32 = 25.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MorphError {
    InvalidSampleRate,
    InvalidParamIndex,
    InvalidDuration,
    InvalidMix,
}

impl fmt::Display for MorphError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => write!(f, "invalid sample rate"),
            Self::InvalidParamIndex => write!(f, "parameter index out of range"),
            Self::InvalidDuration => write!(f, "invalid duration"),
            Self::InvalidMix => write!(f, "invalid crossfade mix value"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SanitizeStats {
    pub nan_count: u64,
    pub inf_count: u64,
    pub denormal_count: u64,
}

impl SanitizeStats {
    pub const fn new() -> Self {
        Self {
            nan_count: 0,
            inf_count: 0,
            denormal_count: 0,
        }
    }

    pub const fn total(&self) -> u64 {
        self.nan_count + self.inf_count + self.denormal_count
    }

    pub const fn reset(&mut self) {
        self.nan_count = 0;
        self.inf_count = 0;
        self.denormal_count = 0;
    }
}

#[inline]
pub fn sanitize_sample(sample: f32, stats: &mut SanitizeStats) -> f32 {
    if sample.is_nan() {
        stats.nan_count += 1;
        return 0.0;
    }
    if sample.is_infinite() {
        stats.inf_count += 1;
        return 0.0;
    }
    if sample != 0.0 && sample.abs() < DENORMAL_THRESHOLD {
        stats.denormal_count += 1;
        return 0.0;
    }
    if sample == 0.0 {
        return 0.0;
    }
    sample
}

#[inline]
pub fn sanitize_param(value: f32, fallback: f32, stats: &mut SanitizeStats) -> f32 {
    if value.is_nan() {
        stats.nan_count += 1;
        return fallback;
    }
    if value.is_infinite() {
        stats.inf_count += 1;
        return fallback;
    }
    if value != 0.0 && value.abs() < DENORMAL_THRESHOLD {
        stats.denormal_count += 1;
        return 0.0;
    }
    if value == 0.0 {
        return 0.0;
    }
    value
}

#[inline]
pub fn sanitize_unit(value: f32, stats: &mut SanitizeStats) -> f32 {
    let cleaned = sanitize_sample(value, stats);
    cleaned.clamp(0.0, 1.0)
}

#[inline]
pub fn sanitize_sample_rate(sample_rate_hz: f32) -> f32 {
    if !sample_rate_hz.is_finite() || sample_rate_hz < MIN_SAMPLE_RATE_HZ {
        return DEFAULT_SAMPLE_RATE_HZ;
    }
    sample_rate_hz.clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ)
}

#[inline]
pub fn ms_to_frames(duration_ms: f32, sample_rate_hz: f32) -> u64 {
    if !duration_ms.is_finite() || duration_ms <= 0.0 {
        return 0;
    }
    let sr = sanitize_sample_rate(sample_rate_hz);
    let raw = (duration_ms as f64) * (sr as f64) * 0.001;
    if !raw.is_finite() || raw <= 0.0 {
        return 0;
    }
    let rounded = raw.round();
    if rounded >= u64::MAX as f64 {
        u64::MAX
    } else {
        rounded as u64
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MorphCurve {
    Linear,
    #[default]
    EqualPower,
    SCurve,
    RaisedCosine,
    Exponential,
}

impl MorphCurve {
    #[inline]
    pub fn shape(self, progress: f32) -> f32 {
        let t = if progress.is_finite() {
            progress.clamp(0.0, 1.0)
        } else {
            0.0
        };
        match self {
            Self::Linear => t,
            Self::EqualPower => (t * FRAC_PI_2).sin(),
            Self::SCurve => t * t * (3.0 - 2.0 * t),
            Self::RaisedCosine => 0.5 * (1.0 - (t * PI).cos()),
            Self::Exponential => {
                let k = 4.0_f32;
                let denom = k.exp() - 1.0;
                ((k * t).exp() - 1.0) / denom
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CrossfadeCurve {
    Linear,
    #[default]
    EqualPower,
    EqualPowerSqrt,
    RaisedCosineEqualPower,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfadeGains {
    pub gain_a: f32,
    pub gain_b: f32,
}

impl CrossfadeGains {
    pub const FULL_A: Self = Self {
        gain_a: 1.0,
        gain_b: 0.0,
    };

    pub const FULL_B: Self = Self {
        gain_a: 0.0,
        gain_b: 1.0,
    };

    #[inline]
    pub fn power_sum(&self) -> f32 {
        self.gain_a * self.gain_a + self.gain_b * self.gain_b
    }

    #[inline]
    pub fn amplitude_sum(&self) -> f32 {
        self.gain_a + self.gain_b
    }
}

#[inline]
pub fn compute_crossfade_gains(mix: f32, curve: CrossfadeCurve) -> CrossfadeGains {
    let t = if mix.is_finite() {
        mix.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if t == 0.0 {
        return CrossfadeGains::FULL_A;
    }
    if t == 1.0 {
        return CrossfadeGains::FULL_B;
    }
    match curve {
        CrossfadeCurve::Linear => CrossfadeGains {
            gain_a: 1.0 - t,
            gain_b: t,
        },
        CrossfadeCurve::EqualPower => {
            let angle = t * FRAC_PI_2;
            CrossfadeGains {
                gain_a: angle.cos(),
                gain_b: angle.sin(),
            }
        }
        CrossfadeCurve::EqualPowerSqrt => CrossfadeGains {
            gain_a: (1.0 - t).sqrt(),
            gain_b: t.sqrt(),
        },
        CrossfadeCurve::RaisedCosineEqualPower => {
            let shaped = 0.5 * (1.0 - (t * PI).cos());
            let angle = shaped * FRAC_PI_2;
            CrossfadeGains {
                gain_a: angle.cos(),
                gain_b: angle.sin(),
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParameterSnapshot<const N: usize> {
    values: [f32; N],
}

impl<const N: usize> Default for ParameterSnapshot<N> {
    fn default() -> Self {
        Self::zeros()
    }
}

impl<const N: usize> ParameterSnapshot<N> {
    pub const fn zeros() -> Self {
        Self { values: [0.0; N] }
    }

    pub const fn splat(value: f32) -> Self {
        let v = if value.is_finite() { value } else { 0.0 };
        Self { values: [v; N] }
    }

    pub fn from_array(raw: [f32; N], stats: &mut SanitizeStats) -> Self {
        let mut values = [0.0; N];
        let mut i = 0;
        while i < N {
            values[i] = sanitize_sample(raw[i], stats);
            i += 1;
        }
        Self { values }
    }

    #[inline]
    pub const fn len(&self) -> usize {
        N
    }

    #[inline]
    pub const fn is_empty(&self) -> bool {
        N == 0
    }

    #[inline]
    pub fn as_array(&self) -> &[f32; N] {
        &self.values
    }

    #[inline]
    pub fn as_slice(&self) -> &[f32] {
        &self.values
    }

    #[inline]
    pub fn get(&self, index: usize) -> Option<f32> {
        self.values.get(index).copied()
    }

    pub fn set(
        &mut self,
        index: usize,
        value: f32,
        stats: &mut SanitizeStats,
    ) -> Result<(), MorphError> {
        let slot = self
            .values
            .get_mut(index)
            .ok_or(MorphError::InvalidParamIndex)?;
        *slot = sanitize_param(value, *slot, stats);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.values = [0.0; N];
    }

    #[inline]
    pub fn interpolate(&self, target: &Self, shaped_progress: f32) -> Self {
        let w = if shaped_progress.is_finite() {
            shaped_progress.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if w == 0.0 {
            return *self;
        }
        if w == 1.0 {
            return *target;
        }
        let inv = 1.0 - w;
        let mut values = [0.0; N];
        let mut i = 0;
        while i < N {
            values[i] = self.values[i] * inv + target.values[i] * w;
            i += 1;
        }
        Self { values }
    }

    #[inline]
    pub fn interpolate_param(
        &self,
        target: &Self,
        index: usize,
        shaped_progress: f32,
    ) -> Option<f32> {
        let a = *self.values.get(index)?;
        let b = *target.values.get(index)?;
        let w = if shaped_progress.is_finite() {
            shaped_progress.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if w == 0.0 {
            return Some(a);
        }
        if w == 1.0 {
            return Some(b);
        }
        Some(a * (1.0 - w) + b * w)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MorphStatus {
    #[default]
    Idle,
    Morphing,
    Completed,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SnapshotMorpher<const N: usize> {
    source: ParameterSnapshot<N>,
    target: ParameterSnapshot<N>,
    current: ParameterSnapshot<N>,
    duration_frames: u64,
    elapsed_frames: u64,
    curve: MorphCurve,
    status: MorphStatus,
    stats: SanitizeStats,
}

impl<const N: usize> Default for SnapshotMorpher<N> {
    fn default() -> Self {
        Self::new(ParameterSnapshot::zeros(), MorphCurve::EqualPower)
    }
}

impl<const N: usize> SnapshotMorpher<N> {
    pub const fn new(initial: ParameterSnapshot<N>, curve: MorphCurve) -> Self {
        Self {
            source: initial,
            target: initial,
            current: initial,
            duration_frames: 0,
            elapsed_frames: 0,
            curve,
            status: MorphStatus::Idle,
            stats: SanitizeStats::new(),
        }
    }

    #[inline]
    pub const fn curve(&self) -> MorphCurve {
        self.curve
    }

    #[inline]
    pub const fn set_curve(&mut self, curve: MorphCurve) {
        self.curve = curve;
    }

    #[inline]
    pub const fn status(&self) -> MorphStatus {
        self.status
    }

    #[inline]
    pub const fn is_morphing(&self) -> bool {
        matches!(self.status, MorphStatus::Morphing)
    }

    #[inline]
    pub const fn duration_frames(&self) -> u64 {
        self.duration_frames
    }

    #[inline]
    pub const fn elapsed_frames(&self) -> u64 {
        self.elapsed_frames
    }

    #[inline]
    pub fn progress(&self) -> f32 {
        if self.duration_frames == 0 {
            return if matches!(self.status, MorphStatus::Idle) {
                0.0
            } else {
                1.0
            };
        }
        (self.elapsed_frames as f64 / self.duration_frames as f64).clamp(0.0, 1.0) as f32
    }

    #[inline]
    pub fn shaped_progress(&self) -> f32 {
        self.curve.shape(self.progress())
    }

    #[inline]
    pub fn source(&self) -> &ParameterSnapshot<N> {
        &self.source
    }

    #[inline]
    pub fn target(&self) -> &ParameterSnapshot<N> {
        &self.target
    }

    #[inline]
    pub fn current(&self) -> &ParameterSnapshot<N> {
        &self.current
    }

    #[inline]
    pub const fn sanitize_stats(&self) -> SanitizeStats {
        self.stats
    }

    pub const fn reset_sanitize_stats(&mut self) {
        self.stats.reset();
    }

    pub fn start_morph(
        &mut self,
        source: ParameterSnapshot<N>,
        target: ParameterSnapshot<N>,
        duration_frames: u64,
    ) {
        let clean_source = ParameterSnapshot::from_array(*source.as_array(), &mut self.stats);
        let clean_target = ParameterSnapshot::from_array(*target.as_array(), &mut self.stats);
        self.source = clean_source;
        self.target = clean_target;
        self.duration_frames = duration_frames;
        self.elapsed_frames = 0;
        if duration_frames == 0 {
            self.current = clean_target;
            self.status = MorphStatus::Completed;
        } else {
            self.current = clean_source;
            self.status = MorphStatus::Morphing;
        }
    }

    pub fn start_morph_ms(
        &mut self,
        source: ParameterSnapshot<N>,
        target: ParameterSnapshot<N>,
        duration_ms: f32,
        sample_rate_hz: f32,
    ) {
        let frames = ms_to_frames(duration_ms, sample_rate_hz);
        self.start_morph(source, target, frames);
    }

    pub fn retarget(&mut self, target: ParameterSnapshot<N>, duration_frames: u64) {
        let start = self.current;
        self.start_morph(start, target, duration_frames);
    }

    pub fn retarget_ms(
        &mut self,
        target: ParameterSnapshot<N>,
        duration_ms: f32,
        sample_rate_hz: f32,
    ) {
        let frames = ms_to_frames(duration_ms, sample_rate_hz);
        self.retarget(target, frames);
    }

    pub fn snap_to_target(&mut self) {
        self.current = self.target;
        self.elapsed_frames = self.duration_frames;
        self.status = MorphStatus::Completed;
    }

    pub fn reset(&mut self, snapshot: ParameterSnapshot<N>) {
        let clean = ParameterSnapshot::from_array(*snapshot.as_array(), &mut self.stats);
        self.source = clean;
        self.target = clean;
        self.current = clean;
        self.duration_frames = 0;
        self.elapsed_frames = 0;
        self.status = MorphStatus::Idle;
    }

    pub fn set_progress(&mut self, progress: f32) {
        let p = sanitize_unit(progress, &mut self.stats);
        if self.duration_frames > 0 {
            self.elapsed_frames = ((p as f64) * (self.duration_frames as f64)).round() as u64;
        }
        let shaped = self.curve.shape(p);
        self.current = self.source.interpolate(&self.target, shaped);
        if p >= 1.0 {
            self.status = MorphStatus::Completed;
        } else if p <= 0.0 && self.duration_frames == 0 {
            self.status = MorphStatus::Idle;
        } else {
            self.status = MorphStatus::Morphing;
        }
    }

    #[inline]
    pub fn advance_frame(&mut self) -> ParameterSnapshot<N> {
        if !matches!(self.status, MorphStatus::Morphing) {
            return self.current;
        }
        self.elapsed_frames = self.elapsed_frames.saturating_add(1);
        if self.duration_frames == 0 || self.elapsed_frames >= self.duration_frames {
            self.elapsed_frames = self.duration_frames;
            self.current = self.target;
            self.status = MorphStatus::Completed;
            return self.current;
        }
        let raw_t = (self.elapsed_frames as f64 / self.duration_frames as f64) as f32;
        let shaped = self.curve.shape(raw_t);
        self.current = self.source.interpolate(&self.target, shaped);
        self.current
    }

    #[inline]
    pub fn advance_block(&mut self, frames: usize) -> ParameterSnapshot<N> {
        if frames == 0 || !matches!(self.status, MorphStatus::Morphing) {
            return self.current;
        }
        let step = frames as u64;
        let next = self.elapsed_frames.saturating_add(step);
        if self.duration_frames == 0 || next >= self.duration_frames {
            self.elapsed_frames = self.duration_frames;
            self.current = self.target;
            self.status = MorphStatus::Completed;
            return self.current;
        }
        self.elapsed_frames = next;
        let raw_t = (self.elapsed_frames as f64 / self.duration_frames as f64) as f32;
        let shaped = self.curve.shape(raw_t);
        self.current = self.source.interpolate(&self.target, shaped);
        self.current
    }

    pub fn render_parameter_curve(
        &mut self,
        param_index: usize,
        out: &mut [f32],
    ) -> Result<usize, MorphError> {
        if param_index >= N {
            return Err(MorphError::InvalidParamIndex);
        }
        let mut i = 0;
        while i < out.len() {
            let snap = self.advance_frame();
            if let Some(v) = snap.get(param_index) {
                out[i] = v;
            }
            i += 1;
        }
        Ok(out.len())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OnePoleSmoother {
    current: f32,
    target: f32,
    coeff: f32,
    sample_rate_hz: f32,
    stats: SanitizeStats,
}

impl OnePoleSmoother {
    pub fn new(initial: f32, time_constant_ms: f32, sample_rate_hz: f32) -> Self {
        let mut stats = SanitizeStats::new();
        let clean_init = sanitize_sample(initial, &mut stats);
        let sr = sanitize_sample_rate(sample_rate_hz);
        let coeff = Self::compute_coeff(time_constant_ms, sr);
        Self {
            current: clean_init,
            target: clean_init,
            coeff,
            sample_rate_hz: sr,
            stats,
        }
    }

    #[inline]
    fn compute_coeff(time_constant_ms: f32, sample_rate_hz: f32) -> f32 {
        if !time_constant_ms.is_finite() || time_constant_ms <= 0.0 {
            return 0.0;
        }
        let tau_samples = (time_constant_ms as f64) * (sample_rate_hz as f64) * 0.001;
        if !tau_samples.is_finite() || tau_samples <= 0.0 {
            return 0.0;
        }
        (-1.0_f64 / tau_samples).exp() as f32
    }

    pub fn set_time_constant_ms(&mut self, time_constant_ms: f32) {
        self.coeff = Self::compute_coeff(time_constant_ms, self.sample_rate_hz);
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f32, time_constant_ms: f32) {
        self.sample_rate_hz = sanitize_sample_rate(sample_rate_hz);
        self.coeff = Self::compute_coeff(time_constant_ms, self.sample_rate_hz);
    }

    #[inline]
    pub fn set_target(&mut self, target: f32) {
        self.target = sanitize_param(target, self.target, &mut self.stats);
    }

    #[inline]
    pub fn snap_to(&mut self, value: f32) {
        let cleaned = sanitize_sample(value, &mut self.stats);
        self.current = cleaned;
        self.target = cleaned;
    }

    #[inline]
    pub const fn current(&self) -> f32 {
        self.current
    }

    #[inline]
    pub const fn target(&self) -> f32 {
        self.target
    }

    #[inline]
    pub const fn sanitize_stats(&self) -> SanitizeStats {
        self.stats
    }

    #[inline]
    pub fn next_sample(&mut self) -> f32 {
        if self.coeff == 0.0 {
            self.current = self.target;
            return self.current;
        }
        let next = self.target + (self.current - self.target) * self.coeff;
        let cleaned = sanitize_sample(next, &mut self.stats);
        if (cleaned - self.target).abs() <= DENORMAL_THRESHOLD {
            self.current = self.target;
        } else {
            self.current = cleaned;
        }
        self.current
    }

    pub fn process_block(&mut self, out: &mut [f32]) -> usize {
        let mut i = 0;
        while i < out.len() {
            out[i] = self.next_sample();
            i += 1;
        }
        out.len()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CrossfadeSlot {
    #[default]
    A,
    B,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AbCrossfader {
    start_mix: f32,
    target_mix: f32,
    current_mix: f32,
    fade_frames: u64,
    elapsed_frames: u64,
    curve: CrossfadeCurve,
    bypass: bool,
    stats: SanitizeStats,
}

impl Default for AbCrossfader {
    fn default() -> Self {
        Self::new(CrossfadeSlot::A, CrossfadeCurve::EqualPower, 0)
    }
}

impl AbCrossfader {
    pub const fn new(initial_slot: CrossfadeSlot, curve: CrossfadeCurve, fade_frames: u64) -> Self {
        let mix = match initial_slot {
            CrossfadeSlot::A => 0.0,
            CrossfadeSlot::B => 1.0,
        };
        Self {
            start_mix: mix,
            target_mix: mix,
            current_mix: mix,
            fade_frames,
            elapsed_frames: fade_frames,
            curve,
            bypass: false,
            stats: SanitizeStats::new(),
        }
    }

    pub fn with_duration_ms(
        initial_slot: CrossfadeSlot,
        curve: CrossfadeCurve,
        duration_ms: f32,
        sample_rate_hz: f32,
    ) -> Self {
        let frames = ms_to_frames(duration_ms, sample_rate_hz);
        Self::new(initial_slot, curve, frames)
    }

    #[inline]
    pub const fn curve(&self) -> CrossfadeCurve {
        self.curve
    }

    #[inline]
    pub const fn set_curve(&mut self, curve: CrossfadeCurve) {
        self.curve = curve;
    }

    #[inline]
    pub const fn fade_frames(&self) -> u64 {
        self.fade_frames
    }

    #[inline]
    pub const fn set_fade_frames(&mut self, fade_frames: u64) {
        self.fade_frames = fade_frames;
        if self.elapsed_frames > fade_frames {
            self.elapsed_frames = fade_frames;
        }
    }

    pub fn set_fade_ms(&mut self, duration_ms: f32, sample_rate_hz: f32) {
        self.set_fade_frames(ms_to_frames(duration_ms, sample_rate_hz));
    }

    #[inline]
    pub const fn is_bypassed(&self) -> bool {
        self.bypass
    }

    #[inline]
    pub const fn set_bypass(&mut self, bypass: bool) {
        self.bypass = bypass;
    }

    #[inline]
    pub const fn current_mix(&self) -> f32 {
        self.current_mix
    }

    #[inline]
    pub const fn target_mix(&self) -> f32 {
        self.target_mix
    }

    #[inline]
    pub const fn is_fading(&self) -> bool {
        self.elapsed_frames < self.fade_frames
    }

    #[inline]
    pub const fn sanitize_stats(&self) -> SanitizeStats {
        self.stats
    }

    pub const fn reset_sanitize_stats(&mut self) {
        self.stats.reset();
    }

    #[inline]
    pub fn current_gains(&self) -> CrossfadeGains {
        compute_crossfade_gains(self.current_mix, self.curve)
    }

    pub fn select_slot(&mut self, slot: CrossfadeSlot) {
        let target = match slot {
            CrossfadeSlot::A => 0.0,
            CrossfadeSlot::B => 1.0,
        };
        self.set_target_mix(target);
    }

    pub fn toggle_slot(&mut self) {
        if self.target_mix < 0.5 {
            self.select_slot(CrossfadeSlot::B);
        } else {
            self.select_slot(CrossfadeSlot::A);
        }
    }

    pub fn set_target_mix(&mut self, mix: f32) {
        let cleaned = sanitize_unit(mix, &mut self.stats);
        if (cleaned - self.target_mix).abs() == 0.0 && !self.is_fading() {
            return;
        }
        self.start_mix = self.current_mix;
        self.target_mix = cleaned;
        if self.fade_frames == 0 || (self.start_mix - self.target_mix).abs() == 0.0 {
            self.current_mix = cleaned;
            self.elapsed_frames = self.fade_frames;
        } else {
            self.elapsed_frames = 0;
        }
    }

    pub fn snap_to_mix(&mut self, mix: f32) {
        let cleaned = sanitize_unit(mix, &mut self.stats);
        self.start_mix = cleaned;
        self.target_mix = cleaned;
        self.current_mix = cleaned;
        self.elapsed_frames = self.fade_frames;
    }

    pub fn snap_to_slot(&mut self, slot: CrossfadeSlot) {
        let mix = match slot {
            CrossfadeSlot::A => 0.0,
            CrossfadeSlot::B => 1.0,
        };
        self.snap_to_mix(mix);
    }

    #[inline]
    pub fn advance_mix(&mut self) -> f32 {
        if self.elapsed_frames >= self.fade_frames || self.fade_frames == 0 {
            self.current_mix = self.target_mix;
            self.elapsed_frames = self.fade_frames;
            return self.current_mix;
        }
        self.elapsed_frames = self.elapsed_frames.saturating_add(1);
        if self.elapsed_frames >= self.fade_frames {
            self.current_mix = self.target_mix;
        } else {
            let frac = (self.elapsed_frames as f64 / self.fade_frames as f64) as f32;
            self.current_mix = self.start_mix + (self.target_mix - self.start_mix) * frac;
        }
        self.current_mix
    }

    #[inline]
    pub fn process_sample(&mut self, sample_a: f32, sample_b: f32) -> f32 {
        let a = sanitize_sample(sample_a, &mut self.stats);
        let b = sanitize_sample(sample_b, &mut self.stats);
        if self.bypass {
            return a;
        }
        let mix = self.advance_mix();
        let gains = compute_crossfade_gains(mix, self.curve);
        let mixed = a * gains.gain_a + b * gains.gain_b;
        sanitize_sample(mixed, &mut self.stats)
    }

    #[inline]
    pub fn process_stereo_frame(&mut self, a_l: f32, a_r: f32, b_l: f32, b_r: f32) -> (f32, f32) {
        let ca_l = sanitize_sample(a_l, &mut self.stats);
        let ca_r = sanitize_sample(a_r, &mut self.stats);
        let cb_l = sanitize_sample(b_l, &mut self.stats);
        let cb_r = sanitize_sample(b_r, &mut self.stats);
        if self.bypass {
            return (ca_l, ca_r);
        }
        let mix = self.advance_mix();
        let gains = compute_crossfade_gains(mix, self.curve);
        let out_l = sanitize_sample(ca_l * gains.gain_a + cb_l * gains.gain_b, &mut self.stats);
        let out_r = sanitize_sample(ca_r * gains.gain_a + cb_r * gains.gain_b, &mut self.stats);
        (out_l, out_r)
    }

    pub fn process_mono_block(&mut self, a: &[f32], b: &[f32], out: &mut [f32]) -> usize {
        let n = a.len().min(b.len()).min(out.len());
        let mut i = 0;
        while i < n {
            out[i] = self.process_sample(a[i], b[i]);
            i += 1;
        }
        n
    }

    pub fn process_mono_inplace(&mut self, a: &mut [f32], b: &[f32]) -> usize {
        let n = a.len().min(b.len());
        let mut i = 0;
        while i < n {
            a[i] = self.process_sample(a[i], b[i]);
            i += 1;
        }
        n
    }

    pub fn process_stereo_block(
        &mut self,
        a_l: &[f32],
        a_r: &[f32],
        b_l: &[f32],
        b_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> usize {
        let n = a_l
            .len()
            .min(a_r.len())
            .min(b_l.len())
            .min(b_r.len())
            .min(out_l.len())
            .min(out_r.len());
        let mut i = 0;
        while i < n {
            let (l, r) = self.process_stereo_frame(a_l[i], a_r[i], b_l[i], b_r[i]);
            out_l[i] = l;
            out_r[i] = r;
            i += 1;
        }
        n
    }

    pub fn process_stereo_inplace(
        &mut self,
        a_l: &mut [f32],
        a_r: &mut [f32],
        b_l: &[f32],
        b_r: &[f32],
    ) -> usize {
        let n = a_l.len().min(a_r.len()).min(b_l.len()).min(b_r.len());
        let mut i = 0;
        while i < n {
            let (l, r) = self.process_stereo_frame(a_l[i], a_r[i], b_l[i], b_r[i]);
            a_l[i] = l;
            a_r[i] = r;
            i += 1;
        }
        n
    }
}

#[cfg(test)]
mod tests;
