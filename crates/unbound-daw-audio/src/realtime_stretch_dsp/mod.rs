use core::fmt;

pub const RING_CAPACITY: usize = 4096;
pub const MAX_WINDOW_SIZE: usize = 1024;
pub const MIN_WINDOW_SIZE: usize = 128;
pub const DEFAULT_WINDOW_SIZE: usize = 512;
pub const DEFAULT_OVERLAP_DIVISOR: usize = 4;
pub const MIN_STRETCH_RATIO: f32 = 0.25;
pub const MAX_STRETCH_RATIO: f32 = 4.0;
pub const MIN_PITCH_SEMITONES: f32 = -12.0;
pub const MAX_PITCH_SEMITONES: f32 = 12.0;
pub const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_SAMPLE_RATE_HZ: u32 = 192_000;
pub const DEFAULT_SAFETY_CEILING: f32 = 0.999;
pub const DENORMAL_FLUSH_THRESHOLD: f32 = 1.0e-20;
pub const MAX_WSOLA_SEARCH_RADIUS: usize = 128;
pub const DEFAULT_SMOOTHING_MS: f32 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StretchSynthesisMode {
    Ola,
    Wsola,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StretchError {
    InvalidSampleRate(u32),
    InvalidWindowSize(usize),
    InvalidOverlapDivisor(usize),
    InvalidSearchRadius(usize),
    InvalidSafetyCeiling,
    InvalidSmoothingMs,
}

impl fmt::Display for StretchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(rate) => write!(f, "invalid sample rate: {rate}"),
            Self::InvalidWindowSize(size) => write!(f, "invalid window size: {size}"),
            Self::InvalidOverlapDivisor(div) => write!(f, "invalid overlap divisor: {div}"),
            Self::InvalidSearchRadius(rad) => write!(f, "invalid search radius: {rad}"),
            Self::InvalidSafetyCeiling => f.write_str("invalid safety ceiling"),
            Self::InvalidSmoothingMs => f.write_str("invalid smoothing duration"),
        }
    }
}

impl core::error::Error for StretchError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StretchConfig {
    pub sample_rate_hz: u32,
    pub window_size: usize,
    pub overlap_divisor: usize,
    pub mode: StretchSynthesisMode,
    pub search_radius: usize,
    pub safety_ceiling: f32,
    pub smoothing_ms: f32,
}

impl StretchConfig {
    #[must_use]
    pub const fn new(sample_rate_hz: u32, mode: StretchSynthesisMode) -> Self {
        Self {
            sample_rate_hz,
            window_size: DEFAULT_WINDOW_SIZE,
            overlap_divisor: DEFAULT_OVERLAP_DIVISOR,
            mode,
            search_radius: 64,
            safety_ceiling: DEFAULT_SAFETY_CEILING,
            smoothing_ms: DEFAULT_SMOOTHING_MS,
        }
    }

    pub fn validate(&self) -> Result<(), StretchError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(StretchError::InvalidSampleRate(self.sample_rate_hz));
        }
        if !self.window_size.is_power_of_two()
            || self.window_size < MIN_WINDOW_SIZE
            || self.window_size > MAX_WINDOW_SIZE
        {
            return Err(StretchError::InvalidWindowSize(self.window_size));
        }
        if !matches!(self.overlap_divisor, 2 | 4 | 8) {
            return Err(StretchError::InvalidOverlapDivisor(self.overlap_divisor));
        }
        if self.search_radius > MAX_WSOLA_SEARCH_RADIUS {
            return Err(StretchError::InvalidSearchRadius(self.search_radius));
        }
        if !self.safety_ceiling.is_finite()
            || self.safety_ceiling <= 0.0
            || self.safety_ceiling > 1.0
        {
            return Err(StretchError::InvalidSafetyCeiling);
        }
        if !self.smoothing_ms.is_finite() || self.smoothing_ms < 0.0 || self.smoothing_ms > 500.0 {
            return Err(StretchError::InvalidSmoothingMs);
        }
        Ok(())
    }

    #[must_use]
    pub const fn synthesis_hop(&self) -> usize {
        if self.overlap_divisor == 0 {
            self.window_size
        } else {
            self.window_size / self.overlap_divisor
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StretchParams {
    pub time_stretch_ratio: f32,
    pub pitch_semitones: f32,
    pub preserve_formants: bool,
    pub wet_mix: f32,
}

impl StretchParams {
    #[must_use]
    pub const fn identity() -> Self {
        Self {
            time_stretch_ratio: 1.0,
            pitch_semitones: 0.0,
            preserve_formants: false,
            wet_mix: 1.0,
        }
    }

    #[must_use]
    pub fn sanitized(self) -> Self {
        let stretch = if self.time_stretch_ratio.is_finite() {
            self.time_stretch_ratio
                .clamp(MIN_STRETCH_RATIO, MAX_STRETCH_RATIO)
        } else {
            1.0
        };
        let pitch = if self.pitch_semitones.is_finite() {
            self.pitch_semitones
                .clamp(MIN_PITCH_SEMITONES, MAX_PITCH_SEMITONES)
        } else {
            0.0
        };
        let wet = if self.wet_mix.is_finite() {
            self.wet_mix.clamp(0.0, 1.0)
        } else {
            1.0
        };
        Self {
            time_stretch_ratio: stretch,
            pitch_semitones: pitch,
            preserve_formants: self.preserve_formants,
            wet_mix: wet,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct StretchTelemetry {
    pub frames_processed: u64,
    pub grains_synthesized: u64,
    pub last_wsola_offset: i32,
    pub sanitized_non_finite_count: u64,
    pub clamped_peak_count: u64,
    pub peak_abs_output: f32,
    pub smoothed_stretch_ratio: f32,
    pub smoothed_pitch_ratio: f32,
    pub smoothed_wet_mix: f32,
}

#[derive(Debug, Clone)]
pub struct FixedRingBuffer<const N: usize> {
    data: [f32; N],
    write_idx: usize,
    count: usize,
}

impl<const N: usize> FixedRingBuffer<N> {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            data: [0.0; N],
            write_idx: 0,
            count: 0,
        }
    }

    pub fn clear(&mut self) {
        self.data.fill(0.0);
        self.write_idx = 0;
        self.count = 0;
    }

    #[must_use]
    pub const fn capacity(&self) -> usize {
        N
    }

    #[must_use]
    pub const fn len(&self) -> usize {
        self.count
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.count == 0
    }

    #[must_use]
    pub const fn is_full(&self) -> bool {
        self.count == N
    }

    pub fn push(&mut self, value: f32) {
        if N == 0 {
            return;
        }
        let clean = if value.is_finite() {
            if value.abs() < DENORMAL_FLUSH_THRESHOLD {
                0.0
            } else {
                value
            }
        } else {
            0.0
        };
        if let Some(slot) = self.data.get_mut(self.write_idx) {
            *slot = clean;
        }
        self.write_idx = (self.write_idx + 1) % N;
        if self.count < N {
            self.count += 1;
        }
    }

    #[must_use]
    pub fn read_back(&self, offset_from_newest: usize) -> f32 {
        if N == 0 || offset_from_newest >= self.count {
            return 0.0;
        }
        let idx = (self.write_idx + N - 1 - offset_from_newest) % N;
        self.data.get(idx).copied().unwrap_or(0.0)
    }

    #[must_use]
    pub fn read_interpolated_back(&self, offset_from_newest: f64) -> f32 {
        if N == 0 || self.count == 0 || !offset_from_newest.is_finite() || offset_from_newest < 0.0
        {
            return 0.0;
        }
        let max_idx = self.count.saturating_sub(1);
        let base_idx = offset_from_newest.floor() as usize;
        if base_idx >= max_idx {
            return self.read_back(max_idx);
        }
        let frac = (offset_from_newest - base_idx as f64) as f32;
        let a = self.read_back(base_idx);
        let b = self.read_back(base_idx + 1);
        a + (b - a) * frac
    }
}

impl<const N: usize> Default for FixedRingBuffer<N> {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OnePoleSmoother {
    current: f32,
    target: f32,
    coeff: f32,
}

impl OnePoleSmoother {
    #[must_use]
    pub fn new(initial: f32, sample_rate_hz: u32, smoothing_ms: f32) -> Self {
        let init = if initial.is_finite() { initial } else { 0.0 };
        let coeff = compute_smoothing_coeff(sample_rate_hz, smoothing_ms);
        Self {
            current: init,
            target: init,
            coeff,
        }
    }

    pub fn set_target(&mut self, target: f32) {
        if target.is_finite() {
            self.target = target;
        }
    }

    pub fn snap_to_target(&mut self) {
        self.current = self.target;
    }

    pub fn reset(&mut self, value: f32) {
        let clean = if value.is_finite() { value } else { 0.0 };
        self.current = clean;
        self.target = clean;
    }

    #[must_use]
    pub fn current(&self) -> f32 {
        self.current
    }

    #[must_use]
    pub fn target(&self) -> f32 {
        self.target
    }

    pub fn next_sample(&mut self) -> f32 {
        let delta = self.target - self.current;
        if delta.abs() <= 1.0e-6 {
            self.current = self.target;
        } else {
            self.current += delta * self.coeff;
        }
        if self.current.abs() < DENORMAL_FLUSH_THRESHOLD {
            self.current = 0.0;
        }
        self.current
    }

    pub fn advance_samples(&mut self, count: usize) -> f32 {
        let mut last = self.current;
        for _ in 0..count {
            last = self.next_sample();
        }
        last
    }
}

#[must_use]
pub fn compute_smoothing_coeff(sample_rate_hz: u32, smoothing_ms: f32) -> f32 {
    if !smoothing_ms.is_finite() || smoothing_ms <= 0.0 || sample_rate_hz == 0 {
        return 1.0;
    }
    let tau_samples = (sample_rate_hz as f32) * (smoothing_ms * 0.001);
    if tau_samples <= 1.0 {
        return 1.0;
    }
    (1.0 - (-1.0 / tau_samples).exp()).clamp(1.0e-5, 1.0)
}

#[must_use]
pub fn sanitize_sample(sample: f32, safety_ceiling: f32) -> (f32, bool, bool) {
    let ceiling = if safety_ceiling.is_finite() && safety_ceiling > 0.0 {
        safety_ceiling.min(1.0)
    } else {
        DEFAULT_SAFETY_CEILING
    };
    if !sample.is_finite() {
        return (0.0, true, false);
    }
    if sample.abs() < DENORMAL_FLUSH_THRESHOLD {
        return (0.0, false, false);
    }
    if sample > ceiling {
        (ceiling, false, true)
    } else if sample < -ceiling {
        (-ceiling, false, true)
    } else {
        (sample, false, false)
    }
}

#[must_use]
pub fn semitones_to_pitch_ratio(semitones: f32) -> f32 {
    if !semitones.is_finite() {
        return 1.0;
    }
    let clamped = semitones.clamp(MIN_PITCH_SEMITONES, MAX_PITCH_SEMITONES);
    2.0_f32.powf(clamped / 12.0)
}

pub fn compute_hann_window(window_size: usize, out: &mut [f32]) {
    let len = window_size.min(out.len());
    if len == 0 {
        return;
    }
    if len == 1 {
        if let Some(first) = out.first_mut() {
            *first = 1.0;
        }
        return;
    }
    let denom = len as f32;
    let tau = core::f32::consts::TAU;
    for (i, slot) in out.iter_mut().take(len).enumerate() {
        *slot = 0.5 * (1.0 - (tau * (i as f32) / denom).cos());
    }
}

#[must_use]
pub fn find_best_wsola_offset(
    ring: &FixedRingBuffer<RING_CAPACITY>,
    base_back: usize,
    window_size: usize,
    reference: &[f32],
    search_radius: usize,
) -> i32 {
    if search_radius == 0 || window_size == 0 || reference.is_empty() {
        return 0;
    }
    let compare_len = window_size.min(reference.len());
    let mut best_offset: i32 = 0;
    let mut best_score: f32 = f32::NEG_INFINITY;
    let radius = search_radius as i32;
    let mut offset = -radius;
    while offset <= radius {
        let candidate_back = if offset >= 0 {
            base_back.saturating_add(offset as usize)
        } else {
            base_back.saturating_sub(offset.unsigned_abs() as usize)
        };
        if candidate_back.saturating_add(compare_len) < ring.len() {
            let mut dot = 0.0_f32;
            let mut energy = 0.0_f32;
            for i in 0..compare_len {
                let sample = ring.read_back(candidate_back + compare_len - 1 - i);
                let ref_s = reference.get(i).copied().unwrap_or(0.0);
                dot += sample * ref_s;
                energy += sample * sample;
            }
            let score = if energy > 1.0e-9 {
                dot / energy.sqrt()
            } else {
                0.0
            };
            if score > best_score {
                best_score = score;
                best_offset = offset;
            }
        }
        offset += 1;
    }
    best_offset
}

pub fn apply_formant_tilt_correction(grain: &mut [f32], pitch_ratio: f32, sample_rate_hz: u32) {
    if grain.len() < 4 || !pitch_ratio.is_finite() || sample_rate_hz == 0 {
        return;
    }
    let deviation = pitch_ratio - 1.0;
    if deviation.abs() < 1.0e-3 {
        return;
    }
    let alpha = ((2.0 * core::f32::consts::PI * 950.0) / sample_rate_hz as f32).clamp(0.02, 0.45);
    let tilt_strength = (-deviation.clamp(-0.5, 1.0)).clamp(-0.6, 0.6);
    let mut lp = 0.0_f32;
    let mut rms_in = 0.0_f32;
    let mut rms_out = 0.0_f32;
    for sample in grain.iter_mut() {
        let x = *sample;
        rms_in += x * x;
        lp += alpha * (x - lp);
        let hp = x - lp;
        let corrected = if tilt_strength >= 0.0 {
            x + tilt_strength * (hp - lp * 0.25)
        } else {
            x + (-tilt_strength) * (lp - hp * 0.25)
        };
        *sample = corrected;
        rms_out += corrected * corrected;
    }
    if rms_in > 1.0e-12 && rms_out > 1.0e-12 {
        let gain = (rms_in / rms_out).sqrt().clamp(0.5, 2.0);
        for sample in grain.iter_mut() {
            *sample *= gain;
        }
    }
}

#[derive(Debug, Clone)]
pub struct RealtimeStretchDsp {
    config: StretchConfig,
    input_ring: FixedRingBuffer<RING_CAPACITY>,
    output_ring: [f32; RING_CAPACITY],
    window_lut: [f32; MAX_WINDOW_SIZE],
    grain_buf: [f32; MAX_WINDOW_SIZE],
    reference_tail: [f32; MAX_WINDOW_SIZE],
    out_read_idx: usize,
    hop_countdown: usize,
    has_reference: bool,
    preserve_formants: bool,
    ratio_smoother: OnePoleSmoother,
    pitch_smoother: OnePoleSmoother,
    wet_smoother: OnePoleSmoother,
    overlap_norm: f32,
    telemetry: StretchTelemetry,
}

impl RealtimeStretchDsp {
    pub fn new(config: StretchConfig) -> Result<Self, StretchError> {
        config.validate()?;
        let mut window_lut = [0.0_f32; MAX_WINDOW_SIZE];
        compute_hann_window(config.window_size, &mut window_lut);
        let overlap_norm =
            compute_ola_norm(&window_lut, config.window_size, config.synthesis_hop());
        let mut telemetry = StretchTelemetry::default();
        telemetry.smoothed_stretch_ratio = 1.0;
        telemetry.smoothed_pitch_ratio = 1.0;
        telemetry.smoothed_wet_mix = 1.0;
        Ok(Self {
            config,
            input_ring: FixedRingBuffer::new(),
            output_ring: [0.0_f32; RING_CAPACITY],
            window_lut,
            grain_buf: [0.0_f32; MAX_WINDOW_SIZE],
            reference_tail: [0.0_f32; MAX_WINDOW_SIZE],
            out_read_idx: 0,
            hop_countdown: 0,
            has_reference: false,
            preserve_formants: false,
            ratio_smoother: OnePoleSmoother::new(1.0, config.sample_rate_hz, config.smoothing_ms),
            pitch_smoother: OnePoleSmoother::new(1.0, config.sample_rate_hz, config.smoothing_ms),
            wet_smoother: OnePoleSmoother::new(1.0, config.sample_rate_hz, config.smoothing_ms),
            overlap_norm,
            telemetry,
        })
    }

    pub fn reset(&mut self) {
        self.input_ring.clear();
        self.output_ring.fill(0.0);
        self.grain_buf.fill(0.0);
        self.reference_tail.fill(0.0);
        self.out_read_idx = 0;
        self.hop_countdown = 0;
        self.has_reference = false;
        self.ratio_smoother.reset(1.0);
        self.pitch_smoother.reset(1.0);
        self.wet_smoother.reset(1.0);
        self.telemetry = StretchTelemetry {
            smoothed_stretch_ratio: 1.0,
            smoothed_pitch_ratio: 1.0,
            smoothed_wet_mix: 1.0,
            ..StretchTelemetry::default()
        };
    }

    #[must_use]
    pub const fn config(&self) -> StretchConfig {
        self.config
    }

    #[must_use]
    pub const fn latency_frames(&self) -> usize {
        self.config.window_size
    }

    #[must_use]
    pub const fn telemetry(&self) -> StretchTelemetry {
        self.telemetry
    }

    pub fn set_params(&mut self, params: StretchParams) {
        let clean = params.sanitized();
        self.ratio_smoother.set_target(clean.time_stretch_ratio);
        self.pitch_smoother
            .set_target(semitones_to_pitch_ratio(clean.pitch_semitones));
        self.wet_smoother.set_target(clean.wet_mix);
        self.preserve_formants = clean.preserve_formants;
    }

    pub fn set_params_immediate(&mut self, params: StretchParams) {
        self.set_params(params);
        self.ratio_smoother.snap_to_target();
        self.pitch_smoother.snap_to_target();
        self.wet_smoother.snap_to_target();
        self.telemetry.smoothed_stretch_ratio = self.ratio_smoother.current();
        self.telemetry.smoothed_pitch_ratio = self.pitch_smoother.current();
        self.telemetry.smoothed_wet_mix = self.wet_smoother.current();
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let (clean_in, in_non_finite, _) = sanitize_sample(input, self.config.safety_ceiling);
        if in_non_finite {
            self.telemetry.sanitized_non_finite_count =
                self.telemetry.sanitized_non_finite_count.saturating_add(1);
        }
        self.input_ring.push(clean_in);

        let stretch = self
            .ratio_smoother
            .next_sample()
            .clamp(MIN_STRETCH_RATIO, MAX_STRETCH_RATIO);
        let pitch = self.pitch_smoother.next_sample().clamp(0.5, 2.0);
        let wet = self.wet_smoother.next_sample().clamp(0.0, 1.0);

        self.telemetry.smoothed_stretch_ratio = stretch;
        self.telemetry.smoothed_pitch_ratio = pitch;
        self.telemetry.smoothed_wet_mix = wet;

        if self.hop_countdown == 0 {
            self.synthesize_grain(stretch, pitch);
            self.hop_countdown = self.config.synthesis_hop();
        }
        self.hop_countdown = self.hop_countdown.saturating_sub(1);

        let wet_sample = self
            .output_ring
            .get(self.out_read_idx)
            .copied()
            .unwrap_or(0.0);
        if let Some(slot) = self.output_ring.get_mut(self.out_read_idx) {
            *slot = 0.0;
        }
        self.out_read_idx = (self.out_read_idx + 1) % RING_CAPACITY;

        let dry_delayed = self.input_ring.read_back(self.config.window_size / 2);
        let mixed = dry_delayed * (1.0 - wet) + wet_sample * wet;
        let (safe_out, out_non_finite, out_clamped) =
            sanitize_sample(mixed, self.config.safety_ceiling);
        if out_non_finite {
            self.telemetry.sanitized_non_finite_count =
                self.telemetry.sanitized_non_finite_count.saturating_add(1);
        }
        if out_clamped {
            self.telemetry.clamped_peak_count = self.telemetry.clamped_peak_count.saturating_add(1);
        }
        let abs_out = safe_out.abs();
        if abs_out > self.telemetry.peak_abs_output {
            self.telemetry.peak_abs_output = abs_out;
        }
        self.telemetry.frames_processed = self.telemetry.frames_processed.saturating_add(1);
        safe_out
    }

    pub fn process_block(&mut self, input: &[f32], output: &mut [f32]) -> usize {
        let frames = input.len().min(output.len());
        for i in 0..frames {
            let x = input.get(i).copied().unwrap_or(0.0);
            if let Some(y) = output.get_mut(i) {
                *y = self.process_sample(x);
            }
        }
        frames
    }

    pub fn process_inplace(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    pub fn synthesize_stretched(
        &mut self,
        input: &[f32],
        output: &mut [f32],
        params: StretchParams,
    ) -> usize {
        let clean = params.sanitized();
        let target_frames = ((input.len() as f32) * clean.time_stretch_ratio)
            .round()
            .max(0.0) as usize;
        let frames = target_frames.min(output.len());
        if input.is_empty() || frames == 0 {
            return 0;
        }
        self.reset();
        self.set_params_immediate(clean);

        let win = self.config.window_size;
        let synth_hop = self.config.synthesis_hop();
        let pitch = semitones_to_pitch_ratio(clean.pitch_semitones);
        let analysis_hop = (synth_hop as f32) / clean.time_stretch_ratio;

        output.fill(0.0);
        let mut out_pos: usize = 0;
        let mut in_pos: f32 = 0.0;
        let mut grain_idx: usize = 0;
        let mut ref_len: usize = 0;
        let max_in = input.len();

        while out_pos < frames && (in_pos as usize) < max_in {
            let base_in = in_pos as usize;
            let offset = match self.config.mode {
                StretchSynthesisMode::Ola => 0,
                StretchSynthesisMode::Wsola => {
                    if self.has_reference && ref_len > 0 && self.config.search_radius > 0 {
                        find_slice_wsola_offset(
                            input,
                            base_in,
                            win,
                            self.reference_tail.get(..ref_len).unwrap_or(&[]),
                            self.config.search_radius,
                        )
                    } else {
                        0
                    }
                }
            };
            self.telemetry.last_wsola_offset = offset;

            let start_in = if offset >= 0 {
                base_in.saturating_add(offset as usize)
            } else {
                base_in.saturating_sub(offset.unsigned_abs() as usize)
            };

            let span = (win as f32) * pitch;
            for i in 0..win {
                let src_pos = (start_in as f32) + (i as f32) * pitch;
                let s = read_slice_linear(input, src_pos);
                let (clean_s, was_nf, _) = sanitize_sample(s, self.config.safety_ceiling);
                if was_nf {
                    self.telemetry.sanitized_non_finite_count =
                        self.telemetry.sanitized_non_finite_count.saturating_add(1);
                }
                if let Some(slot) = self.grain_buf.get_mut(i) {
                    *slot = clean_s;
                }
            }

            if self.preserve_formants && (pitch - 1.0).abs() >= 1.0e-3 {
                if let Some(grain) = self.grain_buf.get_mut(..win) {
                    apply_formant_tilt_correction(grain, pitch, self.config.sample_rate_hz);
                }
            }

            for i in 0..win {
                let dst = out_pos + i;
                if dst >= frames {
                    break;
                }
                let g = self.grain_buf.get(i).copied().unwrap_or(0.0);
                let w = self.window_lut.get(i).copied().unwrap_or(0.0);
                if let Some(slot) = output.get_mut(dst) {
                    *slot += g * w * self.overlap_norm;
                }
            }

            let next_ref_len = win.saturating_sub(synth_hop).min(MAX_WINDOW_SIZE);
            let ref_src = start_in.saturating_add(synth_hop);
            for i in 0..next_ref_len {
                let s = read_slice_linear(input, (ref_src as f32) + (i as f32) * pitch);
                if let Some(slot) = self.reference_tail.get_mut(i) {
                    *slot = s;
                }
            }
            let _ = span;
            ref_len = next_ref_len;
            self.has_reference = ref_len > 0;
            self.telemetry.grains_synthesized = self.telemetry.grains_synthesized.saturating_add(1);
            grain_idx = grain_idx.saturating_add(1);
            in_pos += analysis_hop.max(1.0);
            out_pos += synth_hop;
        }

        for sample in output.iter_mut().take(frames) {
            let (safe, was_nf, was_clamped) = sanitize_sample(*sample, self.config.safety_ceiling);
            if was_nf {
                self.telemetry.sanitized_non_finite_count =
                    self.telemetry.sanitized_non_finite_count.saturating_add(1);
            }
            if was_clamped {
                self.telemetry.clamped_peak_count =
                    self.telemetry.clamped_peak_count.saturating_add(1);
            }
            let abs_s = safe.abs();
            if abs_s > self.telemetry.peak_abs_output {
                self.telemetry.peak_abs_output = abs_s;
            }
            *sample = safe;
        }
        self.telemetry.frames_processed = frames as u64;
        frames
    }

    fn synthesize_grain(&mut self, stretch_ratio: f32, pitch_ratio: f32) {
        let win = self.config.window_size;
        let synth_hop = self.config.synthesis_hop();
        let read_span = (win as f64) * (pitch_ratio as f64);
        let extra_back = ((stretch_ratio - 1.0).max(0.0) * (synth_hop as f32)).round() as usize;
        let base_back = win.saturating_add(extra_back).min(RING_CAPACITY / 2);

        let wsola_offset = match self.config.mode {
            StretchSynthesisMode::Ola => 0,
            StretchSynthesisMode::Wsola => {
                if self.has_reference && self.config.search_radius > 0 {
                    let ref_len = win.saturating_sub(synth_hop);
                    find_best_wsola_offset(
                        &self.input_ring,
                        base_back,
                        ref_len,
                        self.reference_tail.get(..ref_len).unwrap_or(&[]),
                        self.config.search_radius,
                    )
                } else {
                    0
                }
            }
        };
        self.telemetry.last_wsola_offset = wsola_offset;

        let adjusted_back = if wsola_offset >= 0 {
            base_back.saturating_add(wsola_offset as usize)
        } else {
            base_back.saturating_sub(wsola_offset.unsigned_abs() as usize)
        };

        let start_back = (adjusted_back as f64).max(read_span);
        for i in 0..win {
            let offset_back = (start_back - (i as f64) * (pitch_ratio as f64)).max(0.0);
            let sample = self.input_ring.read_interpolated_back(offset_back);
            if let Some(slot) = self.grain_buf.get_mut(i) {
                *slot = sample;
            }
        }

        if self.preserve_formants && (pitch_ratio - 1.0).abs() >= 1.0e-3 {
            if let Some(grain) = self.grain_buf.get_mut(..win) {
                apply_formant_tilt_correction(grain, pitch_ratio, self.config.sample_rate_hz);
            }
        }

        for i in 0..win {
            let g = self.grain_buf.get(i).copied().unwrap_or(0.0);
            let w = self.window_lut.get(i).copied().unwrap_or(0.0);
            let idx = (self.out_read_idx + i) % RING_CAPACITY;
            if let Some(slot) = self.output_ring.get_mut(idx) {
                *slot += g * w * self.overlap_norm;
            }
        }

        let tail_len = win.saturating_sub(synth_hop);
        for i in 0..tail_len {
            let src = self.grain_buf.get(synth_hop + i).copied().unwrap_or(0.0);
            if let Some(slot) = self.reference_tail.get_mut(i) {
                *slot = src;
            }
        }
        self.has_reference = tail_len > 0;
        self.telemetry.grains_synthesized = self.telemetry.grains_synthesized.saturating_add(1);
    }
}

fn compute_ola_norm(window: &[f32], window_size: usize, hop: usize) -> f32 {
    if window_size == 0 || hop == 0 {
        return 1.0;
    }
    let mut accum = 0.0_f32;
    let mut idx = 0;
    while idx < window_size {
        accum += window.get(idx).copied().unwrap_or(0.0);
        idx += hop;
    }
    if accum > 1.0e-6 { 1.0 / accum } else { 1.0 }
}

fn read_slice_linear(input: &[f32], pos: f32) -> f32 {
    if input.is_empty() || !pos.is_finite() || pos < 0.0 {
        return 0.0;
    }
    let idx = pos.floor() as usize;
    if idx >= input.len() {
        return 0.0;
    }
    let frac = pos - (idx as f32);
    let a = input.get(idx).copied().unwrap_or(0.0);
    let b = input.get(idx + 1).copied().unwrap_or(a);
    a + (b - a) * frac
}

fn find_slice_wsola_offset(
    input: &[f32],
    base_pos: usize,
    window_size: usize,
    reference: &[f32],
    search_radius: usize,
) -> i32 {
    if input.is_empty() || window_size == 0 || reference.is_empty() || search_radius == 0 {
        return 0;
    }
    let compare_len = window_size.min(reference.len());
    let mut best_offset: i32 = 0;
    let mut best_score: f32 = f32::NEG_INFINITY;
    let radius = search_radius as i32;
    let mut offset = -radius;
    while offset <= radius {
        let candidate = if offset >= 0 {
            base_pos.saturating_add(offset as usize)
        } else {
            base_pos.saturating_sub(offset.unsigned_abs() as usize)
        };
        if candidate.saturating_add(compare_len) <= input.len() {
            let mut dot = 0.0_f32;
            let mut energy = 0.0_f32;
            for i in 0..compare_len {
                let s = input.get(candidate + i).copied().unwrap_or(0.0);
                let r = reference.get(i).copied().unwrap_or(0.0);
                dot += s * r;
                energy += s * s;
            }
            let score = if energy > 1.0e-9 {
                dot / energy.sqrt()
            } else {
                0.0
            };
            if score > best_score {
                best_score = score;
                best_offset = offset;
            }
        }
        offset += 1;
    }
    best_offset
}

#[cfg(test)]
mod tests;
