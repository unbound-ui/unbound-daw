use core::f32::consts::TAU;
use core::fmt;

#[cfg(test)]
mod tests;

pub const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f32 = 192_000.0;
pub const MIN_BPM: f32 = 20.0;
pub const MAX_BPM: f32 = 400.0;
pub const MIN_BEATS_PER_BAR: u8 = 1;
pub const MAX_BEATS_PER_BAR: u8 = 32;
pub const MIN_COUNT_IN_BARS: u8 = 1;
pub const MAX_COUNT_IN_BARS: u8 = 16;
pub const MIN_TONE_FREQ_HZ: f32 = 100.0;
pub const MIN_DECAY_MS: f32 = 5.0;
pub const MAX_DECAY_MS: f32 = 500.0;
pub const MIN_ATTACK_MS: f32 = 0.2;
pub const MAX_ATTACK_MS: f32 = 20.0;
pub const MIN_CEILING_LINEAR: f32 = 0.05;
pub const MAX_CEILING_LINEAR: f32 = 1.0;
pub const DENORMAL_FLOOR: f32 = 1.0e-30;
pub const MAX_CUE_VOICES: usize = 4;
pub const MAX_BLOCK_EVENTS: usize = 32;
pub const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CountInCueError {
    InvalidSampleRate { value_hz: f32 },
    InvalidBpm { value: f32 },
    InvalidBeatsPerBar { value: u8 },
    InvalidCountInBars { value: u8 },
    InvalidAccentFrequency { value_hz: f32, max_hz: f32 },
    InvalidNormalFrequency { value_hz: f32, max_hz: f32 },
    InvalidSubdivisionFrequency { value_hz: f32, max_hz: f32 },
    InvalidAttackMs { value_ms: f32 },
    InvalidDecayMs { value_ms: f32 },
    InvalidGain { value: f32 },
    InvalidLimiterCeiling { value: f32 },
    StereoLengthMismatch { left_len: usize, right_len: usize },
    InvalidStateForStart,
}

impl fmt::Display for CountInCueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidSampleRate { value_hz } => {
                write!(
                    f,
                    "采样率 {value_hz} Hz 无效，必须在 {MIN_SAMPLE_RATE_HZ} 至 {MAX_SAMPLE_RATE_HZ} Hz 之间且为有限数"
                )
            }
            Self::InvalidBpm { value } => {
                write!(
                    f,
                    "速度 {value} BPM 无效，必须在 {MIN_BPM} 至 {MAX_BPM} BPM 之间且为有限数"
                )
            }
            Self::InvalidBeatsPerBar { value } => {
                write!(
                    f,
                    "每小节拍数 {value} 无效，必须在 {MIN_BEATS_PER_BAR} 至 {MAX_BEATS_PER_BAR} 之间"
                )
            }
            Self::InvalidCountInBars { value } => {
                write!(
                    f,
                    "预备拍小节数 {value} 无效，必须在 {MIN_COUNT_IN_BARS} 至 {MAX_COUNT_IN_BARS} 之间"
                )
            }
            Self::InvalidAccentFrequency { value_hz, max_hz } => {
                write!(
                    f,
                    "强拍提示音频率 {value_hz} Hz 无效，必须在 {MIN_TONE_FREQ_HZ} 至 {max_hz} Hz 之间"
                )
            }
            Self::InvalidNormalFrequency { value_hz, max_hz } => {
                write!(
                    f,
                    "弱拍提示音频率 {value_hz} Hz 无效，必须在 {MIN_TONE_FREQ_HZ} 至 {max_hz} Hz 之间"
                )
            }
            Self::InvalidSubdivisionFrequency { value_hz, max_hz } => {
                write!(
                    f,
                    "细分拍提示音频率 {value_hz} Hz 无效，必须在 {MIN_TONE_FREQ_HZ} 至 {max_hz} Hz 之间"
                )
            }
            Self::InvalidAttackMs { value_ms } => {
                write!(
                    f,
                    "起音斜坡时间 {value_ms} ms 无效，必须在 {MIN_ATTACK_MS} 至 {MAX_ATTACK_MS} ms 之间"
                )
            }
            Self::InvalidDecayMs { value_ms } => {
                write!(
                    f,
                    "衰减包络时间 {value_ms} ms 无效，必须在 {MIN_DECAY_MS} 至 {MAX_DECAY_MS} ms 之间"
                )
            }
            Self::InvalidGain { value } => {
                write!(f, "增益系数 {value} 无效，必须在 0.0 至 2.0 之间且为有限数")
            }
            Self::InvalidLimiterCeiling { value } => {
                write!(
                    f,
                    "软限幅上限 {value} 无效，必须在 {MIN_CEILING_LINEAR} 至 {MAX_CEILING_LINEAR} 之间且为有限数"
                )
            }
            Self::StereoLengthMismatch {
                left_len,
                right_len,
            } => {
                write!(
                    f,
                    "立体声缓冲长度不一致：左声道 {left_len}，右声道 {right_len}"
                )
            }
            Self::InvalidStateForStart => {
                write!(f, "当前状态不允许启动预备拍，请先重置或等待完成")
            }
        }
    }
}

impl std::error::Error for CountInCueError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subdivision {
    Quarter,
    Eighth,
    Triplet,
    Sixteenth,
}

impl Subdivision {
    pub const fn steps_per_beat(self) -> u8 {
        match self {
            Self::Quarter => 1,
            Self::Eighth => 2,
            Self::Triplet => 3,
            Self::Sixteenth => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CueBeatKind {
    Accent,
    Normal,
    Subdivision,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CountInState {
    Idle,
    CountingIn,
    Completed,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CountInEvent {
    pub frame_offset: usize,
    pub bar_index: u8,
    pub beat_index: u8,
    pub subdivision_index: u8,
    pub kind: CueBeatKind,
}

impl CountInEvent {
    const fn empty() -> Self {
        Self {
            frame_offset: 0,
            bar_index: 0,
            beat_index: 0,
            subdivision_index: 0,
            kind: CueBeatKind::Normal,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CountInCueConfig {
    pub sample_rate_hz: f32,
    pub bpm: f32,
    pub beats_per_bar: u8,
    pub count_in_bars: u8,
    pub subdivision: Subdivision,
    pub accent_freq_hz: f32,
    pub normal_freq_hz: f32,
    pub subdivision_freq_hz: f32,
    pub attack_ms: f32,
    pub decay_ms: f32,
    pub accent_gain: f32,
    pub normal_gain: f32,
    pub subdivision_gain: f32,
    pub limiter_ceiling: f32,
    pub emit_subdivision_pulses: bool,
}

impl Default for CountInCueConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            bpm: 120.0,
            beats_per_bar: 4,
            count_in_bars: 1,
            subdivision: Subdivision::Quarter,
            accent_freq_hz: 1_600.0,
            normal_freq_hz: 1_000.0,
            subdivision_freq_hz: 760.0,
            attack_ms: 1.5,
            decay_ms: 42.0,
            accent_gain: 0.85,
            normal_gain: 0.62,
            subdivision_gain: 0.32,
            limiter_ceiling: 0.92,
            emit_subdivision_pulses: false,
        }
    }
}

impl CountInCueConfig {
    pub fn validate(&self) -> Result<(), CountInCueError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(CountInCueError::InvalidSampleRate {
                value_hz: self.sample_rate_hz,
            });
        }
        if !self.bpm.is_finite() || self.bpm < MIN_BPM || self.bpm > MAX_BPM {
            return Err(CountInCueError::InvalidBpm { value: self.bpm });
        }
        if self.beats_per_bar < MIN_BEATS_PER_BAR || self.beats_per_bar > MAX_BEATS_PER_BAR {
            return Err(CountInCueError::InvalidBeatsPerBar {
                value: self.beats_per_bar,
            });
        }
        if self.count_in_bars < MIN_COUNT_IN_BARS || self.count_in_bars > MAX_COUNT_IN_BARS {
            return Err(CountInCueError::InvalidCountInBars {
                value: self.count_in_bars,
            });
        }
        let max_freq_hz = self.sample_rate_hz * 0.42;
        if !self.accent_freq_hz.is_finite()
            || self.accent_freq_hz < MIN_TONE_FREQ_HZ
            || self.accent_freq_hz > max_freq_hz
        {
            return Err(CountInCueError::InvalidAccentFrequency {
                value_hz: self.accent_freq_hz,
                max_hz: max_freq_hz,
            });
        }
        if !self.normal_freq_hz.is_finite()
            || self.normal_freq_hz < MIN_TONE_FREQ_HZ
            || self.normal_freq_hz > max_freq_hz
        {
            return Err(CountInCueError::InvalidNormalFrequency {
                value_hz: self.normal_freq_hz,
                max_hz: max_freq_hz,
            });
        }
        if !self.subdivision_freq_hz.is_finite()
            || self.subdivision_freq_hz < MIN_TONE_FREQ_HZ
            || self.subdivision_freq_hz > max_freq_hz
        {
            return Err(CountInCueError::InvalidSubdivisionFrequency {
                value_hz: self.subdivision_freq_hz,
                max_hz: max_freq_hz,
            });
        }
        if !self.attack_ms.is_finite()
            || self.attack_ms < MIN_ATTACK_MS
            || self.attack_ms > MAX_ATTACK_MS
        {
            return Err(CountInCueError::InvalidAttackMs {
                value_ms: self.attack_ms,
            });
        }
        if !self.decay_ms.is_finite()
            || self.decay_ms < MIN_DECAY_MS
            || self.decay_ms > MAX_DECAY_MS
        {
            return Err(CountInCueError::InvalidDecayMs {
                value_ms: self.decay_ms,
            });
        }
        for gain in [self.accent_gain, self.normal_gain, self.subdivision_gain] {
            if !gain.is_finite() || !(0.0..=2.0).contains(&gain) {
                return Err(CountInCueError::InvalidGain { value: gain });
            }
        }
        if !self.limiter_ceiling.is_finite()
            || self.limiter_ceiling < MIN_CEILING_LINEAR
            || self.limiter_ceiling > MAX_CEILING_LINEAR
        {
            return Err(CountInCueError::InvalidLimiterCeiling {
                value: self.limiter_ceiling,
            });
        }
        Ok(())
    }

    pub fn samples_per_step(&self) -> u64 {
        let steps = f64::from(self.subdivision.steps_per_beat());
        let step_seconds = 60.0 / (f64::from(self.bpm) * steps);
        let samples = (step_seconds * f64::from(self.sample_rate_hz)).round();
        if samples < 1.0 { 1 } else { samples as u64 }
    }

    pub const fn total_steps(&self) -> u32 {
        (self.count_in_bars as u32)
            * (self.beats_per_bar as u32)
            * (self.subdivision.steps_per_beat() as u32)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CountInBlockReport {
    pub state_after: CountInState,
    pub events: [CountInEvent; MAX_BLOCK_EVENTS],
    pub event_count: usize,
    pub dropped_event_count: usize,
    pub sanitized_sample_count: u64,
    pub limited_sample_count: u64,
    pub peak_output: f32,
    pub completed_in_block: bool,
    pub block_digest: u64,
}

impl CountInBlockReport {
    const fn empty(state_after: CountInState) -> Self {
        Self {
            state_after,
            events: [CountInEvent::empty(); MAX_BLOCK_EVENTS],
            event_count: 0,
            dropped_event_count: 0,
            sanitized_sample_count: 0,
            limited_sample_count: 0,
            peak_output: 0.0,
            completed_in_block: false,
            block_digest: FNV1A_OFFSET_BASIS,
        }
    }

    pub fn emitted_events(&self) -> &[CountInEvent] {
        &self.events[..self.event_count]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CountInTelemetry {
    pub state: CountInState,
    pub current_bar: u8,
    pub current_beat: u8,
    pub current_subdivision: u8,
    pub emitted_steps: u32,
    pub total_steps: u32,
    pub elapsed_samples: u64,
    pub active_voices: usize,
    pub total_sanitized_samples: u64,
    pub total_limited_samples: u64,
    pub stream_digest: u64,
}

#[derive(Debug, Clone, Copy)]
struct PulseVoice {
    active: bool,
    phase: f32,
    phase_inc: f32,
    env: f32,
    decay_mul: f32,
    gain: f32,
    harmonic_mix: f32,
    age_samples: u32,
    attack_samples: u32,
    total_samples: u32,
    fade_out_samples: u32,
    age_rank: u64,
}

impl PulseVoice {
    const fn inactive() -> Self {
        Self {
            active: false,
            phase: 0.0,
            phase_inc: 0.0,
            env: 0.0,
            decay_mul: 0.0,
            gain: 0.0,
            harmonic_mix: 0.0,
            age_samples: 0,
            attack_samples: 1,
            total_samples: 0,
            fade_out_samples: 1,
            age_rank: 0,
        }
    }

    fn trigger(
        &mut self,
        freq_hz: f32,
        sample_rate_hz: f32,
        gain: f32,
        harmonic_mix: f32,
        attack_samples: u32,
        decay_samples: u32,
        age_rank: u64,
    ) {
        let safe_attack = attack_samples.max(1);
        let safe_decay = decay_samples.max(16);
        let fade_out = ((sample_rate_hz * 0.002).round() as u32).clamp(4, safe_decay / 2 + 1);
        let decay_mul = (-5.5 / (safe_decay as f32)).exp();
        self.active = true;
        self.phase = 0.0;
        self.phase_inc = freq_hz / sample_rate_hz;
        self.env = 1.0;
        self.decay_mul = decay_mul;
        self.gain = gain;
        self.harmonic_mix = harmonic_mix;
        self.age_samples = 0;
        self.attack_samples = safe_attack;
        self.total_samples = safe_attack.saturating_add(safe_decay);
        self.fade_out_samples = fade_out;
        self.age_rank = age_rank;
    }

    fn next_sample(&mut self) -> f32 {
        if !self.active {
            return 0.0;
        }
        let angle = self.phase * TAU;
        let fundamental = angle.sin();
        let overtone = (angle * 2.0).sin() * self.harmonic_mix;
        let osc = fundamental + overtone;

        let attack_gain = if self.age_samples < self.attack_samples {
            (self.age_samples as f32 + 1.0) / (self.attack_samples as f32)
        } else {
            1.0
        };

        let remaining = self.total_samples.saturating_sub(self.age_samples);
        let tail_gain = if remaining <= self.fade_out_samples {
            (remaining as f32) / (self.fade_out_samples as f32)
        } else {
            1.0
        };

        let sample = osc * self.env * attack_gain * tail_gain * self.gain;

        self.phase += self.phase_inc;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        if self.age_samples >= self.attack_samples {
            self.env *= self.decay_mul;
        }
        self.age_samples = self.age_samples.saturating_add(1);

        if self.age_samples >= self.total_samples || self.env < 1.0e-5 {
            self.active = false;
            self.env = 0.0;
        }

        sample
    }
}

#[inline]
pub fn sanitize_sample(sample: f32) -> (f32, bool) {
    if !sample.is_finite() {
        return (0.0, true);
    }
    if sample.abs() < DENORMAL_FLOOR {
        return (0.0, sample != 0.0);
    }
    if sample == 0.0 {
        return (0.0, false);
    }
    (sample, false)
}

#[inline]
pub fn soft_limit_sample(sample: f32, ceiling: f32) -> (f32, bool, bool) {
    let (clean, sanitized) = sanitize_sample(sample);
    if ceiling <= 0.0 || !ceiling.is_finite() {
        return (0.0, true, false);
    }
    let abs = clean.abs();
    if abs <= ceiling * 0.72 {
        return (clean, sanitized, false);
    }
    let limited = ceiling * (clean / ceiling).tanh();
    let (final_clean, final_sanitized) = sanitize_sample(limited);
    let clamped = final_clean.clamp(-ceiling, ceiling);
    (clamped, sanitized || final_sanitized, true)
}

#[inline]
pub fn fnv1a_update_f32(hash: u64, sample: f32) -> u64 {
    let (clean, _) = sanitize_sample(sample);
    let bytes = clean.to_bits().to_le_bytes();
    let mut acc = hash;
    for byte in bytes {
        acc ^= u64::from(byte);
        acc = acc.wrapping_mul(FNV1A_PRIME);
    }
    acc
}

pub fn compute_fnv1a_digest(samples: &[f32]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for &sample in samples {
        hash = fnv1a_update_f32(hash, sample);
    }
    hash
}

#[derive(Debug, Clone)]
pub struct CountInCueEngine {
    config: CountInCueConfig,
    state: CountInState,
    voices: [PulseVoice; MAX_CUE_VOICES],
    voice_seq: u64,
    steps_per_beat: u8,
    step_interval_samples: u64,
    total_steps: u32,
    emitted_steps: u32,
    samples_until_next_step: u64,
    current_bar: u8,
    current_beat: u8,
    current_subdivision: u8,
    elapsed_samples: u64,
    total_sanitized_samples: u64,
    total_limited_samples: u64,
    stream_digest: u64,
}

impl CountInCueEngine {
    pub fn new(config: CountInCueConfig) -> Result<Self, CountInCueError> {
        config.validate()?;
        let steps_per_beat = config.subdivision.steps_per_beat();
        let step_interval_samples = config.samples_per_step();
        let total_steps = config.total_steps();
        Ok(Self {
            config,
            state: CountInState::Idle,
            voices: [PulseVoice::inactive(); MAX_CUE_VOICES],
            voice_seq: 0,
            steps_per_beat,
            step_interval_samples,
            total_steps,
            emitted_steps: 0,
            samples_until_next_step: 0,
            current_bar: 0,
            current_beat: 0,
            current_subdivision: 0,
            elapsed_samples: 0,
            total_sanitized_samples: 0,
            total_limited_samples: 0,
            stream_digest: FNV1A_OFFSET_BASIS,
        })
    }

    pub const fn config(&self) -> &CountInCueConfig {
        &self.config
    }

    pub const fn state(&self) -> CountInState {
        self.state
    }

    pub fn update_config(&mut self, config: CountInCueConfig) -> Result<(), CountInCueError> {
        config.validate()?;
        self.config = config;
        self.steps_per_beat = config.subdivision.steps_per_beat();
        self.step_interval_samples = config.samples_per_step();
        self.total_steps = config.total_steps();
        self.reset();
        Ok(())
    }

    pub fn start(&mut self) -> Result<(), CountInCueError> {
        match self.state {
            CountInState::Idle | CountInState::Completed | CountInState::Cancelled => {
                self.reset_counters();
                self.state = CountInState::CountingIn;
                self.samples_until_next_step = 0;
                Ok(())
            }
            CountInState::CountingIn => Err(CountInCueError::InvalidStateForStart),
        }
    }

    pub fn cancel(&mut self) {
        if self.state == CountInState::CountingIn {
            self.state = CountInState::Cancelled;
            self.silence_voices();
        }
    }

    pub fn reset(&mut self) {
        self.state = CountInState::Idle;
        self.silence_voices();
        self.reset_counters();
    }

    pub fn telemetry(&self) -> CountInTelemetry {
        let mut active_voices = 0_usize;
        for voice in &self.voices {
            if voice.active {
                active_voices += 1;
            }
        }
        CountInTelemetry {
            state: self.state,
            current_bar: self.current_bar,
            current_beat: self.current_beat,
            current_subdivision: self.current_subdivision,
            emitted_steps: self.emitted_steps,
            total_steps: self.total_steps,
            elapsed_samples: self.elapsed_samples,
            active_voices,
            total_sanitized_samples: self.total_sanitized_samples,
            total_limited_samples: self.total_limited_samples,
            stream_digest: self.stream_digest,
        }
    }

    pub fn process_block(&mut self, output: &mut [f32]) -> CountInBlockReport {
        let mut report = CountInBlockReport::empty(self.state);
        for (frame_offset, slot) in output.iter_mut().enumerate() {
            if self.state == CountInState::CountingIn && self.samples_until_next_step == 0 {
                if self.emitted_steps < self.total_steps {
                    let event = self.fire_next_step(frame_offset);
                    if report.event_count < MAX_BLOCK_EVENTS {
                        report.events[report.event_count] = event;
                        report.event_count += 1;
                    } else {
                        report.dropped_event_count += 1;
                    }
                    self.samples_until_next_step = self.step_interval_samples;
                } else {
                    self.state = CountInState::Completed;
                    report.completed_in_block = true;
                }
            }

            let raw_sum = self.mix_voices();
            let (out_sample, sanitized, limited) =
                soft_limit_sample(raw_sum, self.config.limiter_ceiling);
            *slot = out_sample;

            if sanitized {
                report.sanitized_sample_count += 1;
                self.total_sanitized_samples += 1;
            }
            if limited {
                report.limited_sample_count += 1;
                self.total_limited_samples += 1;
            }
            let abs = out_sample.abs();
            if abs > report.peak_output {
                report.peak_output = abs;
            }

            report.block_digest = fnv1a_update_f32(report.block_digest, out_sample);
            self.stream_digest = fnv1a_update_f32(self.stream_digest, out_sample);

            if self.state == CountInState::CountingIn {
                self.samples_until_next_step = self.samples_until_next_step.saturating_sub(1);
                if self.emitted_steps >= self.total_steps && self.samples_until_next_step == 0 {
                    self.state = CountInState::Completed;
                    report.completed_in_block = true;
                }
            }

            self.elapsed_samples = self.elapsed_samples.saturating_add(1);
        }
        report.state_after = self.state;
        report
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<CountInBlockReport, CountInCueError> {
        if left.len() != right.len() {
            return Err(CountInCueError::StereoLengthMismatch {
                left_len: left.len(),
                right_len: right.len(),
            });
        }
        let report = self.process_block(left);
        right.copy_from_slice(left);
        Ok(report)
    }

    pub fn sanitize_and_limit_in_place(&mut self, buffer: &mut [f32]) -> (u64, u64, u64) {
        let mut sanitized_count = 0_u64;
        let mut limited_count = 0_u64;
        let mut digest = FNV1A_OFFSET_BASIS;
        for sample in buffer.iter_mut() {
            let (out, sanitized, limited) = soft_limit_sample(*sample, self.config.limiter_ceiling);
            *sample = out;
            if sanitized {
                sanitized_count += 1;
                self.total_sanitized_samples += 1;
            }
            if limited {
                limited_count += 1;
                self.total_limited_samples += 1;
            }
            digest = fnv1a_update_f32(digest, out);
        }
        (sanitized_count, limited_count, digest)
    }

    fn reset_counters(&mut self) {
        self.emitted_steps = 0;
        self.samples_until_next_step = 0;
        self.current_bar = 0;
        self.current_beat = 0;
        self.current_subdivision = 0;
        self.elapsed_samples = 0;
        self.total_sanitized_samples = 0;
        self.total_limited_samples = 0;
        self.stream_digest = FNV1A_OFFSET_BASIS;
    }

    fn silence_voices(&mut self) {
        for voice in &mut self.voices {
            *voice = PulseVoice::inactive();
        }
    }

    fn fire_next_step(&mut self, frame_offset: usize) -> CountInEvent {
        let steps_per_beat = self.steps_per_beat as u32;
        let steps_per_bar = (self.config.beats_per_bar as u32) * steps_per_beat;
        let step_index = self.emitted_steps;
        let bar_index = (step_index / steps_per_bar) as u8;
        let step_in_bar = step_index % steps_per_bar;
        let beat_index = (step_in_bar / steps_per_beat) as u8;
        let subdivision_index = (step_in_bar % steps_per_beat) as u8;

        let kind = if subdivision_index == 0 {
            if beat_index == 0 {
                CueBeatKind::Accent
            } else {
                CueBeatKind::Normal
            }
        } else {
            CueBeatKind::Subdivision
        };

        self.current_bar = bar_index;
        self.current_beat = beat_index;
        self.current_subdivision = subdivision_index;
        self.emitted_steps = self.emitted_steps.saturating_add(1);

        let should_sound = match kind {
            CueBeatKind::Accent | CueBeatKind::Normal => true,
            CueBeatKind::Subdivision => self.config.emit_subdivision_pulses,
        };

        if should_sound {
            self.trigger_voice(kind);
        }

        CountInEvent {
            frame_offset,
            bar_index,
            beat_index,
            subdivision_index,
            kind,
        }
    }

    fn trigger_voice(&mut self, kind: CueBeatKind) {
        let (freq_hz, gain, harmonic_mix, decay_scale) = match kind {
            CueBeatKind::Accent => (
                self.config.accent_freq_hz,
                self.config.accent_gain,
                0.28,
                1.0,
            ),
            CueBeatKind::Normal => (
                self.config.normal_freq_hz,
                self.config.normal_gain,
                0.16,
                0.82,
            ),
            CueBeatKind::Subdivision => (
                self.config.subdivision_freq_hz,
                self.config.subdivision_gain,
                0.08,
                0.55,
            ),
        };

        let attack_samples =
            ((self.config.attack_ms * 0.001 * self.config.sample_rate_hz).round() as u32).max(1);
        let decay_samples =
            ((self.config.decay_ms * decay_scale * 0.001 * self.config.sample_rate_hz).round()
                as u32)
                .max(16);

        let mut target_idx = 0_usize;
        let mut oldest_rank = u64::MAX;
        for (idx, voice) in self.voices.iter().enumerate() {
            if !voice.active {
                target_idx = idx;
                break;
            }
            if voice.age_rank < oldest_rank {
                oldest_rank = voice.age_rank;
                target_idx = idx;
            }
        }

        self.voice_seq = self.voice_seq.saturating_add(1);
        self.voices[target_idx].trigger(
            freq_hz,
            self.config.sample_rate_hz,
            gain,
            harmonic_mix,
            attack_samples,
            decay_samples,
            self.voice_seq,
        );
    }

    fn mix_voices(&mut self) -> f32 {
        let mut sum = 0.0_f32;
        for voice in &mut self.voices {
            if voice.active {
                sum += voice.next_sample();
            }
        }
        sum
    }
}
