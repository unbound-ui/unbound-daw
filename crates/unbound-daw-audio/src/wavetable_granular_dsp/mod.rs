use core::f32::consts::TAU;

pub const DEFAULT_TABLE_FRAMES: usize = 8;
pub const DEFAULT_TABLE_SIZE: usize = 256;
pub const DEFAULT_GRAIN_BUFFER_LEN: usize = 4096;
pub const DEFAULT_MAX_GRAINS: usize = 16;
pub const DEFAULT_SAMPLE_RATE: f32 = 48_000.0;
pub const DEFAULT_SAFETY_CEILING: f32 = 1.0;
pub const DENORMAL_THRESHOLD: f32 = 1.0e-30;
pub const MIN_SAMPLE_RATE: f32 = 1_000.0;
pub const MAX_SAMPLE_RATE: f32 = 384_000.0;
pub const MIN_GRAIN_SIZE: usize = 16;
pub const MIN_SAFETY_CEILING: f32 = 0.1;
pub const MAX_SAFETY_CEILING: f32 = 4.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SanitizeStats {
    pub nan_count: u64,
    pub inf_count: u64,
    pub subnormal_count: u64,
    pub clamp_count: u64,
}

impl SanitizeStats {
    pub const fn new() -> Self {
        Self {
            nan_count: 0,
            inf_count: 0,
            subnormal_count: 0,
            clamp_count: 0,
        }
    }

    pub const fn total_sanitized(self) -> u64 {
        self.nan_count + self.inf_count + self.subnormal_count
    }

    pub fn merge_from(&mut self, other: Self) {
        self.nan_count = self.nan_count.saturating_add(other.nan_count);
        self.inf_count = self.inf_count.saturating_add(other.inf_count);
        self.subnormal_count = self.subnormal_count.saturating_add(other.subnormal_count);
        self.clamp_count = self.clamp_count.saturating_add(other.clamp_count);
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StereoFrame {
    pub left: f32,
    pub right: f32,
}

impl StereoFrame {
    pub const ZERO: Self = Self {
        left: 0.0,
        right: 0.0,
    };

    pub const fn new(left: f32, right: f32) -> Self {
        Self { left, right }
    }
}

#[inline]
pub fn sanitize_sample(sample: f32) -> f32 {
    if !sample.is_finite() {
        return 0.0;
    }
    if sample == 0.0 || sample.is_subnormal() || sample.abs() < DENORMAL_THRESHOLD {
        return 0.0;
    }
    sample
}

#[inline]
pub fn sanitize_sample_tracked(sample: f32, stats: &mut SanitizeStats) -> f32 {
    if sample.is_nan() {
        stats.nan_count = stats.nan_count.saturating_add(1);
        return 0.0;
    }
    if sample.is_infinite() {
        stats.inf_count = stats.inf_count.saturating_add(1);
        return 0.0;
    }
    if sample == 0.0 {
        return 0.0;
    }
    if sample.is_subnormal() || sample.abs() < DENORMAL_THRESHOLD {
        stats.subnormal_count = stats.subnormal_count.saturating_add(1);
        return 0.0;
    }
    sample
}

#[inline]
pub fn sanitize_and_clamp(sample: f32, ceiling: f32, stats: &mut SanitizeStats) -> f32 {
    let clean = sanitize_sample_tracked(sample, stats);
    let safe_ceiling = if ceiling.is_finite() {
        ceiling.clamp(MIN_SAFETY_CEILING, MAX_SAFETY_CEILING)
    } else {
        DEFAULT_SAFETY_CEILING
    };
    if clean > safe_ceiling {
        stats.clamp_count = stats.clamp_count.saturating_add(1);
        return safe_ceiling;
    }
    if clean < -safe_ceiling {
        stats.clamp_count = stats.clamp_count.saturating_add(1);
        return -safe_ceiling;
    }
    clean
}

#[inline]
pub fn sanitize_unit(value: f32, fallback: f32) -> f32 {
    let base = if value.is_finite() { value } else { fallback };
    base.clamp(0.0, 1.0)
}

#[inline]
pub fn sanitize_sample_rate(sample_rate: f32) -> f32 {
    if sample_rate.is_finite() {
        sample_rate.clamp(MIN_SAMPLE_RATE, MAX_SAMPLE_RATE)
    } else {
        DEFAULT_SAMPLE_RATE
    }
}

#[inline]
pub fn wrap_phase(phase: f32) -> f32 {
    if !phase.is_finite() {
        return 0.0;
    }
    let wrapped = phase - phase.floor();
    if wrapped >= 1.0 || wrapped < 0.0 {
        0.0
    } else {
        sanitize_sample(wrapped)
    }
}

#[inline]
pub fn hann_window(position: f32) -> f32 {
    if !position.is_finite() || position <= 0.0 || position >= 1.0 {
        return 0.0;
    }
    let value = 0.5 * (1.0 - (TAU * position).cos());
    sanitize_unit(value, 0.0)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OnePoleSmoother {
    current: f32,
    target: f32,
    coeff: f32,
}

impl OnePoleSmoother {
    pub fn new(initial: f32, time_ms: f32, sample_rate: f32) -> Self {
        let value = sanitize_sample(initial);
        let mut smoother = Self {
            current: value,
            target: value,
            coeff: 1.0,
        };
        smoother.set_time_ms(time_ms, sample_rate);
        smoother
    }

    pub fn set_time_ms(&mut self, time_ms: f32, sample_rate: f32) {
        let sr = sanitize_sample_rate(sample_rate);
        if !time_ms.is_finite() || time_ms <= 0.0 {
            self.coeff = 1.0;
            return;
        }
        let samples = (time_ms * 0.001) * sr;
        if samples <= 1.0 {
            self.coeff = 1.0;
        } else {
            let alpha = 1.0 - (-1.0 / samples).exp();
            self.coeff = sanitize_unit(alpha, 1.0);
        }
    }

    pub fn set_target(&mut self, target: f32) {
        if target.is_finite() {
            self.target = sanitize_sample(target);
        }
    }

    pub fn snap(&mut self, value: f32) {
        if value.is_finite() {
            let clean = sanitize_sample(value);
            self.current = clean;
            self.target = clean;
        }
    }

    #[inline]
    pub fn next_value(&mut self) -> f32 {
        let diff = self.target - self.current;
        self.current = sanitize_sample(self.current + diff * self.coeff);
        if (self.target - self.current).abs() < DENORMAL_THRESHOLD {
            self.current = self.target;
        }
        self.current
    }

    pub const fn current(&self) -> f32 {
        self.current
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WavetableBank<
    const FRAMES: usize = DEFAULT_TABLE_FRAMES,
    const SIZE: usize = DEFAULT_TABLE_SIZE,
> {
    frames: [[f32; SIZE]; FRAMES],
}

impl<const FRAMES: usize, const SIZE: usize> WavetableBank<FRAMES, SIZE> {
    pub const fn zeroed() -> Self {
        Self {
            frames: [[0.0; SIZE]; FRAMES],
        }
    }

    pub fn builtin_morph() -> Self {
        let mut bank = Self::zeroed();
        if FRAMES == 0 || SIZE == 0 {
            return bank;
        }
        let denom_frames = if FRAMES > 1 { (FRAMES - 1) as f32 } else { 1.0 };
        let denom_size = SIZE as f32;
        let mut frame_idx = 0usize;
        while frame_idx < FRAMES {
            let morph = if FRAMES > 1 {
                frame_idx as f32 / denom_frames
            } else {
                0.0
            };
            let mut sample_idx = 0usize;
            while sample_idx < SIZE {
                let phase = sample_idx as f32 / denom_size;
                let sine = (TAU * phase).sin();
                let triangle = 1.0 - 4.0 * (phase - 0.5).abs();
                let saw = 2.0 * phase - 1.0;
                let square = if phase < 0.5 { 1.0 } else { -1.0 };
                let value = if morph < 1.0 / 3.0 {
                    let t = morph * 3.0;
                    sine + (triangle - sine) * t
                } else if morph < 2.0 / 3.0 {
                    let t = (morph - 1.0 / 3.0) * 3.0;
                    triangle + (saw - triangle) * t
                } else {
                    let t = ((morph - 2.0 / 3.0) * 3.0).clamp(0.0, 1.0);
                    saw + (square - saw) * t
                };
                bank.frames[frame_idx][sample_idx] = sanitize_sample(value).clamp(-1.0, 1.0);
                sample_idx += 1;
            }
            frame_idx += 1;
        }
        bank
    }

    pub fn set_frame(&mut self, frame_index: usize, samples: &[f32]) -> bool {
        if frame_index >= FRAMES {
            return false;
        }
        let copy_len = samples.len().min(SIZE);
        let mut i = 0usize;
        while i < copy_len {
            self.frames[frame_index][i] = sanitize_sample(samples[i]);
            i += 1;
        }
        while i < SIZE {
            self.frames[frame_index][i] = 0.0;
            i += 1;
        }
        true
    }

    #[inline]
    pub fn sample_frame_linear(&self, frame_index: usize, phase: f32) -> f32 {
        if FRAMES == 0 || SIZE == 0 {
            return 0.0;
        }
        let fi = frame_index.min(FRAMES - 1);
        let wrapped = wrap_phase(phase);
        let pos = wrapped * (SIZE as f32);
        let idx0 = (pos as usize) % SIZE;
        let idx1 = if idx0 + 1 == SIZE { 0 } else { idx0 + 1 };
        let frac = pos - pos.floor();
        let s0 = sanitize_sample(self.frames[fi][idx0]);
        let s1 = sanitize_sample(self.frames[fi][idx1]);
        sanitize_sample(s0 + (s1 - s0) * frac)
    }

    #[inline]
    pub fn sample_morph_linear(&self, morph_pos: f32, phase: f32) -> f32 {
        if FRAMES == 0 || SIZE == 0 {
            return 0.0;
        }
        if FRAMES == 1 {
            return self.sample_frame_linear(0, phase);
        }
        let morph = sanitize_unit(morph_pos, 0.0);
        let scaled = morph * ((FRAMES - 1) as f32);
        let f0 = (scaled as usize).min(FRAMES - 1);
        let f1 = (f0 + 1).min(FRAMES - 1);
        let frac = scaled - (f0 as f32);
        let a = self.sample_frame_linear(f0, phase);
        if f0 == f1 || frac <= 0.0 {
            return a;
        }
        let b = self.sample_frame_linear(f1, phase);
        sanitize_sample(a + (b - a) * frac)
    }
}

impl<const FRAMES: usize, const SIZE: usize> Default for WavetableBank<FRAMES, SIZE> {
    fn default() -> Self {
        Self::builtin_morph()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WavetableOscillator<
    const FRAMES: usize = DEFAULT_TABLE_FRAMES,
    const SIZE: usize = DEFAULT_TABLE_SIZE,
> {
    bank: WavetableBank<FRAMES, SIZE>,
    phase: f32,
    sample_rate: f32,
    frequency_hz: f32,
    morph_position: f32,
    gain: f32,
    stats: SanitizeStats,
}

impl<const FRAMES: usize, const SIZE: usize> WavetableOscillator<FRAMES, SIZE> {
    pub fn new(sample_rate: f32) -> Self {
        Self::with_bank(sample_rate, WavetableBank::builtin_morph())
    }

    pub fn with_bank(sample_rate: f32, bank: WavetableBank<FRAMES, SIZE>) -> Self {
        Self {
            bank,
            phase: 0.0,
            sample_rate: sanitize_sample_rate(sample_rate),
            frequency_hz: 220.0,
            morph_position: 0.0,
            gain: 0.5,
            stats: SanitizeStats::new(),
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        self.sample_rate = sanitize_sample_rate(sample_rate);
    }

    pub fn set_frequency_hz(&mut self, frequency_hz: f32) {
        if frequency_hz.is_finite() {
            let max_freq = self.sample_rate * 0.49;
            self.frequency_hz = frequency_hz.clamp(0.0, max_freq);
        }
    }

    pub fn set_morph_position(&mut self, morph: f32) {
        self.morph_position = sanitize_unit(morph, self.morph_position);
    }

    pub fn set_gain(&mut self, gain: f32) {
        if gain.is_finite() {
            self.gain = gain.clamp(0.0, 2.0);
        }
    }

    pub fn set_phase(&mut self, phase: f32) {
        self.phase = wrap_phase(phase);
    }

    pub const fn phase(&self) -> f32 {
        self.phase
    }

    pub const fn frequency_hz(&self) -> f32 {
        self.frequency_hz
    }

    pub const fn morph_position(&self) -> f32 {
        self.morph_position
    }

    pub const fn gain(&self) -> f32 {
        self.gain
    }

    pub const fn stats(&self) -> SanitizeStats {
        self.stats
    }

    pub fn reset_stats(&mut self) {
        self.stats.reset();
    }

    pub fn reset(&mut self) {
        self.phase = 0.0;
        self.stats.reset();
    }

    pub fn set_frame(&mut self, frame_index: usize, samples: &[f32]) -> bool {
        self.bank.set_frame(frame_index, samples)
    }

    #[inline]
    pub fn next_sample(&mut self) -> f32 {
        self.next_sample_with_pm(0.0)
    }

    #[inline]
    pub fn next_sample_with_pm(&mut self, phase_offset: f32) -> f32 {
        let safe_offset = sanitize_sample_tracked(phase_offset, &mut self.stats);
        let read_phase = wrap_phase(self.phase + safe_offset);
        let raw = self
            .bank
            .sample_morph_linear(self.morph_position, read_phase)
            * self.gain;
        let out = sanitize_sample_tracked(raw, &mut self.stats);
        let inc = if self.sample_rate > 0.0 {
            self.frequency_hz / self.sample_rate
        } else {
            0.0
        };
        self.phase = wrap_phase(self.phase + inc);
        out
    }

    pub fn process_block(&mut self, out: &mut [f32]) {
        for slot in out.iter_mut() {
            *slot = self.next_sample();
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct XorShift32 {
    state: u32,
}

impl XorShift32 {
    const fn new(seed: u32) -> Self {
        let initial = if seed == 0 { 0x6D2B_79F5 } else { seed };
        Self { state: initial }
    }

    #[inline]
    fn next_u32(&mut self) -> u32 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;
        x
    }

    #[inline]
    fn next_bipolar(&mut self) -> f32 {
        let u = (self.next_u32() >> 8) as f32;
        let norm = u * (1.0 / 16_777_216.0);
        (norm * 2.0) - 1.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GranularParams {
    pub grain_size_samples: usize,
    pub density_hz: f32,
    pub pitch_ratio: f32,
    pub position_norm: f32,
    pub spray_norm: f32,
    pub stereo_width: f32,
    pub mix: f32,
    pub safety_ceiling: f32,
}

impl Default for GranularParams {
    fn default() -> Self {
        Self {
            grain_size_samples: 512,
            density_hz: 24.0,
            pitch_ratio: 1.0,
            position_norm: 0.25,
            spray_norm: 0.1,
            stereo_width: 0.5,
            mix: 0.5,
            safety_ceiling: DEFAULT_SAFETY_CEILING,
        }
    }
}

impl GranularParams {
    pub fn clamped(mut self, max_grain_size: usize) -> Self {
        let upper_grain = max_grain_size.max(MIN_GRAIN_SIZE);
        self.grain_size_samples = self.grain_size_samples.clamp(MIN_GRAIN_SIZE, upper_grain);
        self.density_hz = if self.density_hz.is_finite() {
            self.density_hz.clamp(0.0, 500.0)
        } else {
            24.0
        };
        self.pitch_ratio = if self.pitch_ratio.is_finite() {
            self.pitch_ratio.clamp(0.25, 4.0)
        } else {
            1.0
        };
        self.position_norm = sanitize_unit(self.position_norm, 0.25);
        self.spray_norm = sanitize_unit(self.spray_norm, 0.0);
        self.stereo_width = sanitize_unit(self.stereo_width, 0.5);
        self.mix = sanitize_unit(self.mix, 0.5);
        self.safety_ceiling = if self.safety_ceiling.is_finite() {
            self.safety_ceiling
                .clamp(MIN_SAFETY_CEILING, MAX_SAFETY_CEILING)
        } else {
            DEFAULT_SAFETY_CEILING
        };
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct GrainSlot {
    active: bool,
    read_pos: f32,
    read_inc: f32,
    age_samples: usize,
    duration_samples: usize,
    pan_left: f32,
    pan_right: f32,
    amplitude: f32,
}

impl GrainSlot {
    const fn inactive() -> Self {
        Self {
            active: false,
            read_pos: 0.0,
            read_inc: 1.0,
            age_samples: 0,
            duration_samples: 1,
            pan_left: 0.707_106_77,
            pan_right: 0.707_106_77,
            amplitude: 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GranularEngine<
    const BUF_LEN: usize = DEFAULT_GRAIN_BUFFER_LEN,
    const MAX_GRAINS: usize = DEFAULT_MAX_GRAINS,
> {
    ring_left: [f32; BUF_LEN],
    ring_right: [f32; BUF_LEN],
    write_idx: usize,
    grains: [GrainSlot; MAX_GRAINS],
    spawn_counter: f32,
    rng: XorShift32,
    params: GranularParams,
    sample_rate: f32,
    stats: SanitizeStats,
}

impl<const BUF_LEN: usize, const MAX_GRAINS: usize> GranularEngine<BUF_LEN, MAX_GRAINS> {
    pub fn new(sample_rate: f32) -> Self {
        let sr = sanitize_sample_rate(sample_rate);
        let max_grain = (BUF_LEN / 2).max(MIN_GRAIN_SIZE);
        Self {
            ring_left: [0.0; BUF_LEN],
            ring_right: [0.0; BUF_LEN],
            write_idx: 0,
            grains: [GrainSlot::inactive(); MAX_GRAINS],
            spawn_counter: 0.0,
            rng: XorShift32::new(0x1357_9BDF),
            params: GranularParams::default().clamped(max_grain),
            sample_rate: sr,
            stats: SanitizeStats::new(),
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        self.sample_rate = sanitize_sample_rate(sample_rate);
    }

    pub fn set_params(&mut self, params: GranularParams) {
        let max_grain = (BUF_LEN / 2).max(MIN_GRAIN_SIZE);
        self.params = params.clamped(max_grain);
    }

    pub const fn params(&self) -> GranularParams {
        self.params
    }

    pub const fn stats(&self) -> SanitizeStats {
        self.stats
    }

    pub fn reset_stats(&mut self) {
        self.stats.reset();
    }

    pub fn active_grain_count(&self) -> usize {
        let mut count = 0usize;
        for grain in self.grains.iter() {
            if grain.active {
                count += 1;
            }
        }
        count
    }

    pub fn reset(&mut self) {
        self.ring_left = [0.0; BUF_LEN];
        self.ring_right = [0.0; BUF_LEN];
        self.write_idx = 0;
        self.grains = [GrainSlot::inactive(); MAX_GRAINS];
        self.spawn_counter = 0.0;
        self.rng = XorShift32::new(0x1357_9BDF);
        self.stats.reset();
    }

    pub fn seed_rng(&mut self, seed: u32) {
        self.rng = XorShift32::new(seed);
    }

    pub fn trigger_grain(&mut self) -> bool {
        if BUF_LEN == 0 || MAX_GRAINS == 0 {
            return false;
        }
        let mut chosen = None;
        for (idx, grain) in self.grains.iter().enumerate() {
            if !grain.active {
                chosen = Some(idx);
                break;
            }
        }
        let slot_idx = match chosen {
            Some(idx) => idx,
            None => return false,
        };
        let duration = self.params.grain_size_samples.max(MIN_GRAIN_SIZE);
        let max_delay = BUF_LEN.saturating_sub(1) as f32;
        let base_delay = self.params.position_norm * max_delay * 0.5;
        let spray_offset = self.rng.next_bipolar() * self.params.spray_norm * max_delay * 0.25;
        let delay = (base_delay + spray_offset).clamp(0.0, max_delay);
        let buf_len_f = BUF_LEN as f32;
        let mut start_pos = (self.write_idx as f32) - delay;
        while start_pos < 0.0 {
            start_pos += buf_len_f;
        }
        while start_pos >= buf_len_f {
            start_pos -= buf_len_f;
        }
        let pan = (self.rng.next_bipolar() * self.params.stereo_width).clamp(-1.0, 1.0);
        let angle = (pan + 1.0) * 0.25 * core::f32::consts::PI;
        self.grains[slot_idx] = GrainSlot {
            active: true,
            read_pos: start_pos,
            read_inc: self.params.pitch_ratio,
            age_samples: 0,
            duration_samples: duration,
            pan_left: sanitize_sample(angle.cos()),
            pan_right: sanitize_sample(angle.sin()),
            amplitude: 1.0,
        };
        true
    }

    #[inline]
    fn read_linear(buffer: &[f32; BUF_LEN], pos: f32) -> f32 {
        if BUF_LEN == 0 {
            return 0.0;
        }
        let buf_len_f = BUF_LEN as f32;
        let mut wrapped = pos;
        if !wrapped.is_finite() {
            return 0.0;
        }
        wrapped -= (wrapped / buf_len_f).floor() * buf_len_f;
        if wrapped < 0.0 {
            wrapped += buf_len_f;
        }
        let idx0 = (wrapped as usize) % BUF_LEN;
        let idx1 = if idx0 + 1 == BUF_LEN { 0 } else { idx0 + 1 };
        let frac = wrapped - wrapped.floor();
        let s0 = sanitize_sample(buffer[idx0]);
        let s1 = sanitize_sample(buffer[idx1]);
        sanitize_sample(s0 + (s1 - s0) * frac)
    }

    #[inline]
    pub fn process_sample(&mut self, input: StereoFrame) -> StereoFrame {
        if BUF_LEN == 0 {
            return StereoFrame::ZERO;
        }
        let dry_l = sanitize_sample_tracked(input.left, &mut self.stats);
        let dry_r = sanitize_sample_tracked(input.right, &mut self.stats);

        self.ring_left[self.write_idx] = dry_l;
        self.ring_right[self.write_idx] = dry_r;

        if self.params.density_hz > 0.0 {
            let spawn_interval = self.sample_rate / self.params.density_hz;
            self.spawn_counter -= 1.0;
            if self.spawn_counter <= 0.0 {
                let _ = self.trigger_grain();
                self.spawn_counter += spawn_interval.max(1.0);
                if self.spawn_counter < 0.0 {
                    self.spawn_counter = spawn_interval.max(1.0);
                }
            }
        }

        let buf_len_f = BUF_LEN as f32;
        let mut wet_l = 0.0_f32;
        let mut wet_r = 0.0_f32;
        let mut weight_sum = 0.0_f32;

        for grain in self.grains.iter_mut() {
            if !grain.active {
                continue;
            }
            let norm_age = if grain.duration_samples > 1 {
                grain.age_samples as f32 / (grain.duration_samples - 1) as f32
            } else {
                0.5
            };
            let win = hann_window(norm_age);
            if win > 0.0 {
                let gl = Self::read_linear(&self.ring_left, grain.read_pos);
                let gr = Self::read_linear(&self.ring_right, grain.read_pos);
                let mono_cross = 0.5 * (gl + gr);
                let w = win * grain.amplitude;
                wet_l += mono_cross * grain.pan_left * w;
                wet_r += mono_cross * grain.pan_right * w;
                weight_sum += w;
            }
            grain.read_pos += grain.read_inc;
            if grain.read_pos >= buf_len_f {
                grain.read_pos -= buf_len_f;
            }
            grain.age_samples = grain.age_samples.saturating_add(1);
            if grain.age_samples >= grain.duration_samples {
                grain.active = false;
            }
        }

        self.write_idx += 1;
        if self.write_idx >= BUF_LEN {
            self.write_idx = 0;
        }

        if weight_sum > 1.0 {
            let norm = 1.0 / weight_sum;
            wet_l *= norm;
            wet_r *= norm;
        }

        let mix = self.params.mix;
        let out_l = dry_l * (1.0 - mix) + wet_l * mix;
        let out_r = dry_r * (1.0 - mix) + wet_r * mix;
        let ceiling = self.params.safety_ceiling;

        StereoFrame::new(
            sanitize_and_clamp(out_l, ceiling, &mut self.stats),
            sanitize_and_clamp(out_r, ceiling, &mut self.stats),
        )
    }

    pub fn process_block(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        let frames = in_l.len().min(in_r.len()).min(out_l.len()).min(out_r.len());
        let mut i = 0usize;
        while i < frames {
            let frame = self.process_sample(StereoFrame::new(in_l[i], in_r[i]));
            out_l[i] = frame.left;
            out_r[i] = frame.right;
            i += 1;
        }
    }

    pub fn process_inplace(&mut self, left: &mut [f32], right: &mut [f32]) {
        let frames = left.len().min(right.len());
        let mut i = 0usize;
        while i < frames {
            let frame = self.process_sample(StereoFrame::new(left[i], right[i]));
            left[i] = frame.left;
            right[i] = frame.right;
            i += 1;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WavetableGranularDsp<
    const FRAMES: usize = DEFAULT_TABLE_FRAMES,
    const SIZE: usize = DEFAULT_TABLE_SIZE,
    const BUF_LEN: usize = DEFAULT_GRAIN_BUFFER_LEN,
    const MAX_GRAINS: usize = DEFAULT_MAX_GRAINS,
> {
    oscillator: WavetableOscillator<FRAMES, SIZE>,
    granular: GranularEngine<BUF_LEN, MAX_GRAINS>,
    bypass: bool,
    safety_ceiling: f32,
    bypass_stats: SanitizeStats,
}

impl<const FRAMES: usize, const SIZE: usize, const BUF_LEN: usize, const MAX_GRAINS: usize>
    WavetableGranularDsp<FRAMES, SIZE, BUF_LEN, MAX_GRAINS>
{
    pub fn new(sample_rate: f32) -> Self {
        let sr = sanitize_sample_rate(sample_rate);
        Self {
            oscillator: WavetableOscillator::new(sr),
            granular: GranularEngine::new(sr),
            bypass: false,
            safety_ceiling: DEFAULT_SAFETY_CEILING,
            bypass_stats: SanitizeStats::new(),
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        let sr = sanitize_sample_rate(sample_rate);
        self.oscillator.set_sample_rate(sr);
        self.granular.set_sample_rate(sr);
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.bypass = bypass;
    }

    pub const fn is_bypassed(&self) -> bool {
        self.bypass
    }

    pub fn set_osc_frequency_hz(&mut self, freq_hz: f32) {
        self.oscillator.set_frequency_hz(freq_hz);
    }

    pub fn set_osc_morph(&mut self, morph: f32) {
        self.oscillator.set_morph_position(morph);
    }

    pub fn set_osc_gain(&mut self, gain: f32) {
        self.oscillator.set_gain(gain);
    }

    pub fn set_granular_params(&mut self, params: GranularParams) {
        self.safety_ceiling = if params.safety_ceiling.is_finite() {
            params
                .safety_ceiling
                .clamp(MIN_SAFETY_CEILING, MAX_SAFETY_CEILING)
        } else {
            DEFAULT_SAFETY_CEILING
        };
        self.granular.set_params(params);
    }

    pub fn set_safety_ceiling(&mut self, ceiling: f32) {
        let safe = if ceiling.is_finite() {
            ceiling.clamp(MIN_SAFETY_CEILING, MAX_SAFETY_CEILING)
        } else {
            DEFAULT_SAFETY_CEILING
        };
        self.safety_ceiling = safe;
        let mut params = self.granular.params();
        params.safety_ceiling = safe;
        self.granular.set_params(params);
    }

    pub const fn oscillator(&self) -> &WavetableOscillator<FRAMES, SIZE> {
        &self.oscillator
    }

    pub fn oscillator_mut(&mut self) -> &mut WavetableOscillator<FRAMES, SIZE> {
        &mut self.oscillator
    }

    pub const fn granular(&self) -> &GranularEngine<BUF_LEN, MAX_GRAINS> {
        &self.granular
    }

    pub fn granular_mut(&mut self) -> &mut GranularEngine<BUF_LEN, MAX_GRAINS> {
        &mut self.granular
    }

    pub fn stats(&self) -> SanitizeStats {
        let mut total = self.oscillator.stats();
        total.merge_from(self.granular.stats());
        total.merge_from(self.bypass_stats);
        total
    }

    pub fn reset_stats(&mut self) {
        self.oscillator.reset_stats();
        self.granular.reset_stats();
        self.bypass_stats.reset();
    }

    pub fn reset(&mut self) {
        self.oscillator.reset();
        self.granular.reset();
        self.bypass_stats.reset();
    }

    #[inline]
    pub fn process_synth_sample(&mut self) -> StereoFrame {
        let osc_sample = self.oscillator.next_sample();
        if self.bypass {
            let clean = sanitize_and_clamp(osc_sample, self.safety_ceiling, &mut self.bypass_stats);
            return StereoFrame::new(clean, clean);
        }
        self.granular
            .process_sample(StereoFrame::new(osc_sample, osc_sample))
    }

    pub fn process_synth_block(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        let frames = out_l.len().min(out_r.len());
        let mut i = 0usize;
        while i < frames {
            let frame = self.process_synth_sample();
            out_l[i] = frame.left;
            out_r[i] = frame.right;
            i += 1;
        }
    }

    #[inline]
    pub fn process_stereo_sample(&mut self, input: StereoFrame) -> StereoFrame {
        if self.bypass {
            return StereoFrame::new(
                sanitize_and_clamp(input.left, self.safety_ceiling, &mut self.bypass_stats),
                sanitize_and_clamp(input.right, self.safety_ceiling, &mut self.bypass_stats),
            );
        }
        self.granular.process_sample(input)
    }

    pub fn process_stereo_block(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        let frames = in_l.len().min(in_r.len()).min(out_l.len()).min(out_r.len());
        let mut i = 0usize;
        while i < frames {
            let frame = self.process_stereo_sample(StereoFrame::new(in_l[i], in_r[i]));
            out_l[i] = frame.left;
            out_r[i] = frame.right;
            i += 1;
        }
    }

    pub fn process_stereo_inplace(&mut self, left: &mut [f32], right: &mut [f32]) {
        let frames = left.len().min(right.len());
        let mut i = 0usize;
        while i < frames {
            let frame = self.process_stereo_sample(StereoFrame::new(left[i], right[i]));
            left[i] = frame.left;
            right[i] = frame.right;
            i += 1;
        }
    }
}

#[cfg(test)]
mod tests;
