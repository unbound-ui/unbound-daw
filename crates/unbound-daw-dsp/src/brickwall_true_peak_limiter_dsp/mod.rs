use core::error::Error;
use core::f32::consts::LN_2;
use core::f32::consts::LOG2_E;
use core::fmt;

const POLYPHASE_PHASES: usize = 4;
const POLYPHASE_TAPS: usize = 12;
const POLYPHASE_GROUP_DELAY: usize = 5;
const MAX_LOOKAHEAD_CAPACITY: usize = 512;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_CEILING_DBTP: f32 = -24.0;
const MAX_CEILING_DBTP: f32 = 0.0;
const MIN_INPUT_GAIN_DB: f32 = -24.0;
const MAX_INPUT_GAIN_DB: f32 = 24.0;
const MIN_LOOKAHEAD_MS: f32 = 0.0;
const MAX_LOOKAHEAD_MS: f32 = 10.0;
const MIN_HOLD_MS: f32 = 0.0;
const MAX_HOLD_MS: f32 = 50.0;
const MIN_FAST_RELEASE_MS: f32 = 1.0;
const MAX_FAST_RELEASE_MS: f32 = 500.0;
const MIN_SLOW_RELEASE_MS: f32 = 5.0;
const MAX_SLOW_RELEASE_MS: f32 = 5_000.0;
const MIN_MARGIN_DB: f32 = 0.0;
const MAX_MARGIN_DB: f32 = 3.0;
const LN10_OVER_20: f32 = 0.115_129_25;
const TWENTY_OVER_LN10: f32 = 8.685_89;
const MIN_LINEAR_LEVEL: f32 = 1.0e-7;
const MIN_DB_FLOOR: f32 = -140.0;
const DENORMAL_THRESHOLD: f32 = 1.0e-20;

const POLYPHASE_COEFFS: [[f32; POLYPHASE_TAPS]; POLYPHASE_PHASES] = [
    [
        0.000_000_00,
        0.000_000_00,
        0.000_000_00,
        0.000_000_00,
        0.000_000_00,
        1.000_000_00,
        0.000_000_00,
        0.000_000_00,
        0.000_000_00,
        0.000_000_00,
        0.000_000_00,
        0.000_000_00,
    ],
    [
        -0.000_131_15,
        0.001_891_86,
        -0.011_289_85,
        0.043_507_02,
        -0.140_130_40,
        0.891_416_19,
        0.274_367_27,
        -0.078_281_49,
        0.023_043_80,
        -0.004_968_54,
        0.000_587_53,
        -0.000_012_23,
    ],
    [
        -0.000_068_94,
        0.001_537_48,
        -0.010_756_80,
        0.045_138_20,
        -0.147_644_44,
        0.611_794_50,
        0.611_794_50,
        -0.147_644_44,
        0.045_138_20,
        -0.010_756_80,
        0.001_537_48,
        -0.000_068_94,
    ],
    [
        -0.000_012_23,
        0.000_587_53,
        -0.004_968_54,
        0.023_043_80,
        -0.078_281_49,
        0.274_367_27,
        0.891_416_19,
        -0.140_130_40,
        0.043_507_02,
        -0.011_289_85,
        0.001_891_86,
        -0.000_131_15,
    ],
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrickwallTruePeakError {
    InvalidSampleRate,
    InvalidCeilingDb,
    InvalidInputGainDb,
    InvalidLookaheadMs,
    LookaheadTooLong,
    InvalidHoldMs,
    InvalidFastReleaseMs,
    InvalidSlowReleaseMs,
    ReleaseOrderInvalid,
    InvalidReleaseBlend,
    InvalidTruePeakMarginDb,
    InvalidStereoLinkAmount,
    InvalidDryWetMix,
    BufferLengthMismatch,
    OddInterleavedBuffer,
}

impl BrickwallTruePeakError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 至 384000 Hz 之间",
            Self::InvalidCeilingDb => "真峰值天花板上限无效，必须在 -24.0 dBTP 至 0.0 dBTP 之间",
            Self::InvalidInputGainDb => "输入驱动增益无效，必须在 -24.0 dB 至 24.0 dB 之间",
            Self::InvalidLookaheadMs => "前瞻时间无效，必须在 0.0 ms 至 10.0 ms 之间",
            Self::LookaheadTooLong => "前瞻采样点数超出环形缓冲区固定容量上限",
            Self::InvalidHoldMs => "保持时间无效，必须在 0.0 ms 至 50.0 ms 之间",
            Self::InvalidFastReleaseMs => "快段释放时间无效，必须在 1.0 ms 至 500.0 ms 之间",
            Self::InvalidSlowReleaseMs => "慢段释放时间无效，必须在 5.0 ms 至 5000.0 ms 之间",
            Self::ReleaseOrderInvalid => "慢段释放时间不得小于快段释放时间",
            Self::InvalidReleaseBlend => "双段释放混合系数无效，必须在 0.0 至 1.0 之间",
            Self::InvalidTruePeakMarginDb => "真峰值安全余量无效，必须在 0.0 dB 至 3.0 dB 之间",
            Self::InvalidStereoLinkAmount => "立体声联动系数无效，必须在 0.0 至 1.0 之间",
            Self::InvalidDryWetMix => "干湿混合比例无效，必须在 0.0 至 1.0 之间",
            Self::BufferLengthMismatch => "左右声道缓冲区长度不一致",
            Self::OddInterleavedBuffer => "交错立体声缓冲区长度必须为偶数",
        }
    }
}

impl fmt::Display for BrickwallTruePeakError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for BrickwallTruePeakError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StereoLinkMode {
    LinkedMax,
    Independent,
    Blended,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LimiterPreset {
    StreamingMinus1Dbtp,
    BroadcastMinus2Dbtp,
    CdMasterMinus03Dbtp,
    TransparentPeak,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BrickwallTruePeakConfig {
    pub sample_rate_hz: f32,
    pub ceiling_dbtp: f32,
    pub input_gain_db: f32,
    pub lookahead_ms: f32,
    pub hold_ms: f32,
    pub fast_release_ms: f32,
    pub slow_release_ms: f32,
    pub release_blend: f32,
    pub true_peak_margin_db: f32,
    pub stereo_link_mode: StereoLinkMode,
    pub stereo_link_amount: f32,
    pub dry_wet_mix: f32,
    pub bypass: bool,
}

impl BrickwallTruePeakConfig {
    pub fn default_config(sample_rate_hz: f32) -> Result<Self, BrickwallTruePeakError> {
        let cfg = Self {
            sample_rate_hz,
            ceiling_dbtp: -1.0,
            input_gain_db: 0.0,
            lookahead_ms: 1.5,
            hold_ms: 2.0,
            fast_release_ms: 25.0,
            slow_release_ms: 220.0,
            release_blend: 0.45,
            true_peak_margin_db: 0.1,
            stereo_link_mode: StereoLinkMode::LinkedMax,
            stereo_link_amount: 1.0,
            dry_wet_mix: 1.0,
            bypass: false,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn from_preset(
        preset: LimiterPreset,
        sample_rate_hz: f32,
    ) -> Result<Self, BrickwallTruePeakError> {
        let mut cfg = Self::default_config(sample_rate_hz)?;
        match preset {
            LimiterPreset::StreamingMinus1Dbtp => {
                cfg.ceiling_dbtp = -1.0;
                cfg.lookahead_ms = 1.5;
                cfg.hold_ms = 2.0;
                cfg.fast_release_ms = 25.0;
                cfg.slow_release_ms = 220.0;
                cfg.release_blend = 0.45;
                cfg.true_peak_margin_db = 0.1;
            }
            LimiterPreset::BroadcastMinus2Dbtp => {
                cfg.ceiling_dbtp = -2.0;
                cfg.lookahead_ms = 2.0;
                cfg.hold_ms = 3.0;
                cfg.fast_release_ms = 35.0;
                cfg.slow_release_ms = 350.0;
                cfg.release_blend = 0.55;
                cfg.true_peak_margin_db = 0.15;
            }
            LimiterPreset::CdMasterMinus03Dbtp => {
                cfg.ceiling_dbtp = -0.3;
                cfg.lookahead_ms = 1.0;
                cfg.hold_ms = 1.0;
                cfg.fast_release_ms = 18.0;
                cfg.slow_release_ms = 160.0;
                cfg.release_blend = 0.35;
                cfg.true_peak_margin_db = 0.05;
            }
            LimiterPreset::TransparentPeak => {
                cfg.ceiling_dbtp = -1.0;
                cfg.lookahead_ms = 3.0;
                cfg.hold_ms = 4.0;
                cfg.fast_release_ms = 45.0;
                cfg.slow_release_ms = 420.0;
                cfg.release_blend = 0.6;
                cfg.true_peak_margin_db = 0.1;
            }
        }
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), BrickwallTruePeakError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(BrickwallTruePeakError::InvalidSampleRate);
        }
        if !self.ceiling_dbtp.is_finite()
            || self.ceiling_dbtp < MIN_CEILING_DBTP
            || self.ceiling_dbtp > MAX_CEILING_DBTP
        {
            return Err(BrickwallTruePeakError::InvalidCeilingDb);
        }
        if !self.input_gain_db.is_finite()
            || self.input_gain_db < MIN_INPUT_GAIN_DB
            || self.input_gain_db > MAX_INPUT_GAIN_DB
        {
            return Err(BrickwallTruePeakError::InvalidInputGainDb);
        }
        if !self.lookahead_ms.is_finite()
            || self.lookahead_ms < MIN_LOOKAHEAD_MS
            || self.lookahead_ms > MAX_LOOKAHEAD_MS
        {
            return Err(BrickwallTruePeakError::InvalidLookaheadMs);
        }
        let lookahead = ms_to_samples(self.lookahead_ms, self.sample_rate_hz);
        if lookahead >= MAX_LOOKAHEAD_CAPACITY {
            return Err(BrickwallTruePeakError::LookaheadTooLong);
        }
        if !self.hold_ms.is_finite() || self.hold_ms < MIN_HOLD_MS || self.hold_ms > MAX_HOLD_MS {
            return Err(BrickwallTruePeakError::InvalidHoldMs);
        }
        if !self.fast_release_ms.is_finite()
            || self.fast_release_ms < MIN_FAST_RELEASE_MS
            || self.fast_release_ms > MAX_FAST_RELEASE_MS
        {
            return Err(BrickwallTruePeakError::InvalidFastReleaseMs);
        }
        if !self.slow_release_ms.is_finite()
            || self.slow_release_ms < MIN_SLOW_RELEASE_MS
            || self.slow_release_ms > MAX_SLOW_RELEASE_MS
        {
            return Err(BrickwallTruePeakError::InvalidSlowReleaseMs);
        }
        if self.slow_release_ms < self.fast_release_ms {
            return Err(BrickwallTruePeakError::ReleaseOrderInvalid);
        }
        if !self.release_blend.is_finite() || self.release_blend < 0.0 || self.release_blend > 1.0 {
            return Err(BrickwallTruePeakError::InvalidReleaseBlend);
        }
        if !self.true_peak_margin_db.is_finite()
            || self.true_peak_margin_db < MIN_MARGIN_DB
            || self.true_peak_margin_db > MAX_MARGIN_DB
        {
            return Err(BrickwallTruePeakError::InvalidTruePeakMarginDb);
        }
        if !self.stereo_link_amount.is_finite()
            || self.stereo_link_amount < 0.0
            || self.stereo_link_amount > 1.0
        {
            return Err(BrickwallTruePeakError::InvalidStereoLinkAmount);
        }
        if !self.dry_wet_mix.is_finite() || self.dry_wet_mix < 0.0 || self.dry_wet_mix > 1.0 {
            return Err(BrickwallTruePeakError::InvalidDryWetMix);
        }
        Ok(())
    }

    pub fn ceiling_linear(&self) -> f32 {
        db_to_linear(self.ceiling_dbtp)
    }

    pub fn detection_ceiling_linear(&self) -> f32 {
        db_to_linear(self.ceiling_dbtp - self.true_peak_margin_db)
    }

    pub fn lookahead_samples(&self) -> usize {
        ms_to_samples(self.lookahead_ms, self.sample_rate_hz)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BrickwallTruePeakTelemetry {
    pub frames_processed: u64,
    pub current_gain_db: f32,
    pub max_gain_reduction_db: f32,
    pub input_sample_peak: f32,
    pub input_true_peak: f32,
    pub output_sample_peak: f32,
    pub output_true_peak: f32,
    pub clamped_samples: u64,
    pub non_finite_sanitized: u64,
    pub denormal_flushed: u64,
}

impl BrickwallTruePeakTelemetry {
    pub fn new() -> Self {
        Self {
            frames_processed: 0,
            current_gain_db: 0.0,
            max_gain_reduction_db: 0.0,
            input_sample_peak: 0.0,
            input_true_peak: 0.0,
            output_sample_peak: 0.0,
            output_true_peak: 0.0,
            clamped_samples: 0,
            non_finite_sanitized: 0,
            denormal_flushed: 0,
        }
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }
}

impl Default for BrickwallTruePeakTelemetry {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Debug)]
pub struct Polyphase4xDetector {
    history: [f32; POLYPHASE_TAPS],
    write_pos: usize,
    last_phases: [f32; POLYPHASE_PHASES],
}

impl Polyphase4xDetector {
    pub fn new() -> Self {
        Self {
            history: [0.0; POLYPHASE_TAPS],
            write_pos: 0,
            last_phases: [0.0; POLYPHASE_PHASES],
        }
    }

    pub fn reset(&mut self) {
        self.history = [0.0; POLYPHASE_TAPS];
        self.write_pos = 0;
        self.last_phases = [0.0; POLYPHASE_PHASES];
    }

    pub fn group_delay_samples(&self) -> usize {
        POLYPHASE_GROUP_DELAY
    }

    pub fn current_phase_values(&self) -> [f32; POLYPHASE_PHASES] {
        self.last_phases
    }

    pub fn process_sample(&mut self, sample: f32) -> f32 {
        self.history[self.write_pos] = sample;
        let mut peak = 0.0f32;
        let mut phase = 0usize;
        while phase < POLYPHASE_PHASES {
            let mut acc = 0.0f32;
            let coeffs = &POLYPHASE_COEFFS[phase];
            let mut tap = 0usize;
            while tap < POLYPHASE_TAPS {
                let idx = (self.write_pos + POLYPHASE_TAPS - tap) % POLYPHASE_TAPS;
                acc += coeffs[tap] * self.history[idx];
                tap += 1;
            }
            self.last_phases[phase] = acc;
            let mag = acc.abs();
            if mag > peak {
                peak = mag;
            }
            phase += 1;
        }
        self.write_pos = (self.write_pos + 1) % POLYPHASE_TAPS;
        peak
    }
}

impl Default for Polyphase4xDetector {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Debug)]
pub struct LookaheadRingBuffer {
    buffer: [f32; MAX_LOOKAHEAD_CAPACITY],
    write_pos: usize,
    delay: usize,
}

impl LookaheadRingBuffer {
    pub fn new(delay_samples: usize) -> Result<Self, BrickwallTruePeakError> {
        if delay_samples >= MAX_LOOKAHEAD_CAPACITY {
            return Err(BrickwallTruePeakError::LookaheadTooLong);
        }
        Ok(Self {
            buffer: [0.0; MAX_LOOKAHEAD_CAPACITY],
            write_pos: 0,
            delay: delay_samples,
        })
    }

    pub fn reset(&mut self) {
        self.buffer = [0.0; MAX_LOOKAHEAD_CAPACITY];
        self.write_pos = 0;
    }

    pub fn delay_samples(&self) -> usize {
        self.delay
    }

    pub fn set_delay(&mut self, delay_samples: usize) -> Result<(), BrickwallTruePeakError> {
        if delay_samples >= MAX_LOOKAHEAD_CAPACITY {
            return Err(BrickwallTruePeakError::LookaheadTooLong);
        }
        self.delay = delay_samples;
        Ok(())
    }

    pub fn push_pop(&mut self, input: f32) -> f32 {
        if self.delay == 0 {
            return input;
        }
        self.buffer[self.write_pos] = input;
        let read_pos =
            (self.write_pos + MAX_LOOKAHEAD_CAPACITY - self.delay) % MAX_LOOKAHEAD_CAPACITY;
        let out = self.buffer[read_pos];
        self.write_pos = (self.write_pos + 1) % MAX_LOOKAHEAD_CAPACITY;
        out
    }
}

#[derive(Clone, Debug)]
pub struct DualStageReleaseEnvelope {
    fast_coeff: f32,
    slow_coeff: f32,
    blend: f32,
    hold_samples: usize,
    hold_counter: usize,
    fast_gain: f32,
    slow_gain: f32,
    combined_gain: f32,
}

impl DualStageReleaseEnvelope {
    pub fn new(
        sample_rate_hz: f32,
        fast_release_ms: f32,
        slow_release_ms: f32,
        blend: f32,
        hold_ms: f32,
    ) -> Result<Self, BrickwallTruePeakError> {
        if !sample_rate_hz.is_finite()
            || sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(BrickwallTruePeakError::InvalidSampleRate);
        }
        if !fast_release_ms.is_finite()
            || fast_release_ms < MIN_FAST_RELEASE_MS
            || fast_release_ms > MAX_FAST_RELEASE_MS
        {
            return Err(BrickwallTruePeakError::InvalidFastReleaseMs);
        }
        if !slow_release_ms.is_finite()
            || slow_release_ms < MIN_SLOW_RELEASE_MS
            || slow_release_ms > MAX_SLOW_RELEASE_MS
        {
            return Err(BrickwallTruePeakError::InvalidSlowReleaseMs);
        }
        if slow_release_ms < fast_release_ms {
            return Err(BrickwallTruePeakError::ReleaseOrderInvalid);
        }
        if !blend.is_finite() || blend < 0.0 || blend > 1.0 {
            return Err(BrickwallTruePeakError::InvalidReleaseBlend);
        }
        if !hold_ms.is_finite() || hold_ms < MIN_HOLD_MS || hold_ms > MAX_HOLD_MS {
            return Err(BrickwallTruePeakError::InvalidHoldMs);
        }
        Ok(Self {
            fast_coeff: one_pole_coeff(fast_release_ms, sample_rate_hz),
            slow_coeff: one_pole_coeff(slow_release_ms, sample_rate_hz),
            blend,
            hold_samples: ms_to_samples(hold_ms, sample_rate_hz),
            hold_counter: 0,
            fast_gain: 1.0,
            slow_gain: 1.0,
            combined_gain: 1.0,
        })
    }

    pub fn configure(
        &mut self,
        sample_rate_hz: f32,
        fast_release_ms: f32,
        slow_release_ms: f32,
        blend: f32,
        hold_ms: f32,
    ) {
        self.fast_coeff = one_pole_coeff(fast_release_ms, sample_rate_hz);
        self.slow_coeff = one_pole_coeff(slow_release_ms, sample_rate_hz);
        self.blend = blend;
        self.hold_samples = ms_to_samples(hold_ms, sample_rate_hz);
        if self.hold_counter > self.hold_samples {
            self.hold_counter = self.hold_samples;
        }
    }

    pub fn reset(&mut self) {
        self.hold_counter = 0;
        self.fast_gain = 1.0;
        self.slow_gain = 1.0;
        self.combined_gain = 1.0;
    }

    pub fn current_gain(&self) -> f32 {
        self.combined_gain
    }

    pub fn fast_gain(&self) -> f32 {
        self.fast_gain
    }

    pub fn slow_gain(&self) -> f32 {
        self.slow_gain
    }

    pub fn hold_remaining(&self) -> usize {
        self.hold_counter
    }

    pub fn update_gain(&mut self, target_gain: f32, attack_coeff: f32) -> f32 {
        let clamped_target = target_gain.clamp(0.0, 1.0);
        if clamped_target < self.combined_gain {
            let next_gain = if attack_coeff <= 0.0 {
                clamped_target
            } else {
                attack_coeff * self.combined_gain + (1.0 - attack_coeff) * clamped_target
            };
            let snapped = next_gain.min(clamped_target);
            self.fast_gain = snapped;
            self.slow_gain = snapped;
            self.combined_gain = snapped;
            self.hold_counter = self.hold_samples;
        } else if self.hold_counter > 0 {
            self.hold_counter -= 1;
        } else {
            self.fast_gain =
                self.fast_coeff * self.fast_gain + (1.0 - self.fast_coeff) * clamped_target;
            self.slow_gain =
                self.slow_coeff * self.slow_gain + (1.0 - self.slow_coeff) * clamped_target;
            let blended = self.fast_gain * (1.0 - self.blend) + self.slow_gain * self.blend;
            self.combined_gain = blended.min(1.0);
        }
        self.combined_gain
    }
}

#[derive(Clone, Debug)]
pub struct BrickwallTruePeakLimiter {
    config: BrickwallTruePeakConfig,
    input_gain_linear: f32,
    ceiling_linear: f32,
    detection_ceiling_linear: f32,
    attack_coeff: f32,
    detector_l: Polyphase4xDetector,
    detector_r: Polyphase4xDetector,
    out_detector_l: Polyphase4xDetector,
    out_detector_r: Polyphase4xDetector,
    delay_l: LookaheadRingBuffer,
    delay_r: LookaheadRingBuffer,
    envelope_l: DualStageReleaseEnvelope,
    envelope_r: DualStageReleaseEnvelope,
    telemetry: BrickwallTruePeakTelemetry,
}

impl BrickwallTruePeakLimiter {
    pub fn new(config: BrickwallTruePeakConfig) -> Result<Self, BrickwallTruePeakError> {
        config.validate()?;
        let lookahead = config.lookahead_samples();
        let delay_l = LookaheadRingBuffer::new(lookahead)?;
        let delay_r = LookaheadRingBuffer::new(lookahead)?;
        let envelope_l = DualStageReleaseEnvelope::new(
            config.sample_rate_hz,
            config.fast_release_ms,
            config.slow_release_ms,
            config.release_blend,
            config.hold_ms,
        )?;
        let envelope_r = DualStageReleaseEnvelope::new(
            config.sample_rate_hz,
            config.fast_release_ms,
            config.slow_release_ms,
            config.release_blend,
            config.hold_ms,
        )?;
        let attack_coeff = if config.lookahead_ms <= 0.0 {
            0.0
        } else {
            one_pole_coeff(config.lookahead_ms * 0.25, config.sample_rate_hz)
        };
        Ok(Self {
            input_gain_linear: db_to_linear(config.input_gain_db),
            ceiling_linear: config.ceiling_linear(),
            detection_ceiling_linear: config.detection_ceiling_linear(),
            attack_coeff,
            config,
            detector_l: Polyphase4xDetector::new(),
            detector_r: Polyphase4xDetector::new(),
            out_detector_l: Polyphase4xDetector::new(),
            out_detector_r: Polyphase4xDetector::new(),
            delay_l,
            delay_r,
            envelope_l,
            envelope_r,
            telemetry: BrickwallTruePeakTelemetry::new(),
        })
    }

    pub fn from_preset(
        preset: LimiterPreset,
        sample_rate_hz: f32,
    ) -> Result<Self, BrickwallTruePeakError> {
        let cfg = BrickwallTruePeakConfig::from_preset(preset, sample_rate_hz)?;
        Self::new(cfg)
    }

    pub fn config(&self) -> &BrickwallTruePeakConfig {
        &self.config
    }

    pub fn set_config(
        &mut self,
        config: BrickwallTruePeakConfig,
    ) -> Result<(), BrickwallTruePeakError> {
        config.validate()?;
        let lookahead = config.lookahead_samples();
        self.delay_l.set_delay(lookahead)?;
        self.delay_r.set_delay(lookahead)?;
        self.envelope_l.configure(
            config.sample_rate_hz,
            config.fast_release_ms,
            config.slow_release_ms,
            config.release_blend,
            config.hold_ms,
        );
        self.envelope_r.configure(
            config.sample_rate_hz,
            config.fast_release_ms,
            config.slow_release_ms,
            config.release_blend,
            config.hold_ms,
        );
        self.attack_coeff = if config.lookahead_ms <= 0.0 {
            0.0
        } else {
            one_pole_coeff(config.lookahead_ms * 0.25, config.sample_rate_hz)
        };
        self.input_gain_linear = db_to_linear(config.input_gain_db);
        self.ceiling_linear = config.ceiling_linear();
        self.detection_ceiling_linear = config.detection_ceiling_linear();
        self.config = config;
        Ok(())
    }

    pub fn set_ceiling_dbtp(&mut self, ceiling_dbtp: f32) -> Result<(), BrickwallTruePeakError> {
        let mut next = self.config;
        next.ceiling_dbtp = ceiling_dbtp;
        self.set_config(next)
    }

    pub fn set_input_gain_db(&mut self, input_gain_db: f32) -> Result<(), BrickwallTruePeakError> {
        let mut next = self.config;
        next.input_gain_db = input_gain_db;
        self.set_config(next)
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
    }

    pub fn latency_samples(&self) -> usize {
        self.delay_l.delay_samples()
    }

    pub fn telemetry(&self) -> &BrickwallTruePeakTelemetry {
        &self.telemetry
    }

    pub fn reset_telemetry(&mut self) {
        self.telemetry.reset();
    }

    pub fn reset(&mut self) {
        self.detector_l.reset();
        self.detector_r.reset();
        self.out_detector_l.reset();
        self.out_detector_r.reset();
        self.delay_l.reset();
        self.delay_r.reset();
        self.envelope_l.reset();
        self.envelope_r.reset();
        self.telemetry.reset();
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let (clean_l, nf_l, dn_l) = sanitize_sample(left);
        let (clean_r, nf_r, dn_r) = sanitize_sample(right);
        if nf_l || nf_r {
            self.telemetry.non_finite_sanitized += u64::from(nf_l) + u64::from(nf_r);
        }
        if dn_l || dn_r {
            self.telemetry.denormal_flushed += u64::from(dn_l) + u64::from(dn_r);
        }

        let in_l = clean_l * self.input_gain_linear;
        let in_r = clean_r * self.input_gain_linear;
        let in_sample_peak = in_l.abs().max(in_r.abs());
        if in_sample_peak > self.telemetry.input_sample_peak {
            self.telemetry.input_sample_peak = in_sample_peak;
        }

        let tp_l = self.detector_l.process_sample(in_l);
        let tp_r = self.detector_r.process_sample(in_r);
        let in_true_peak = tp_l.max(tp_r);
        if in_true_peak > self.telemetry.input_true_peak {
            self.telemetry.input_true_peak = in_true_peak;
        }

        let delayed_l = self.delay_l.push_pop(in_l);
        let delayed_r = self.delay_r.push_pop(in_r);

        let peak_l = tp_l.max(delayed_l.abs());
        let peak_r = tp_r.max(delayed_r.abs());
        let target_l = if peak_l > self.detection_ceiling_linear {
            self.detection_ceiling_linear / peak_l
        } else {
            1.0
        };
        let target_r = if peak_r > self.detection_ceiling_linear {
            self.detection_ceiling_linear / peak_r
        } else {
            1.0
        };

        let (eff_target_l, eff_target_r) = match self.config.stereo_link_mode {
            StereoLinkMode::LinkedMax => {
                let min_gain = target_l.min(target_r);
                (min_gain, min_gain)
            }
            StereoLinkMode::Independent => (target_l, target_r),
            StereoLinkMode::Blended => {
                let min_gain = target_l.min(target_r);
                let link = self.config.stereo_link_amount;
                let l = target_l * (1.0 - link) + min_gain * link;
                let r = target_r * (1.0 - link) + min_gain * link;
                (l, r)
            }
        };

        let gain_l = self.envelope_l.update_gain(eff_target_l, self.attack_coeff);
        let gain_r = self.envelope_r.update_gain(eff_target_r, self.attack_coeff);

        self.telemetry.frames_processed += 1;
        if self.config.bypass {
            let out_tp_l = self.out_detector_l.process_sample(delayed_l);
            let out_tp_r = self.out_detector_r.process_sample(delayed_r);
            let out_sp = delayed_l.abs().max(delayed_r.abs());
            let out_tp = out_tp_l.max(out_tp_r);
            if out_sp > self.telemetry.output_sample_peak {
                self.telemetry.output_sample_peak = out_sp;
            }
            if out_tp > self.telemetry.output_true_peak {
                self.telemetry.output_true_peak = out_tp;
            }
            self.telemetry.current_gain_db = 0.0;
            return (delayed_l, delayed_r);
        }

        let wet_l = delayed_l * gain_l;
        let wet_r = delayed_r * gain_r;
        let mix = self.config.dry_wet_mix;
        let mixed_l = delayed_l * (1.0 - mix) + wet_l * mix;
        let mixed_r = delayed_r * (1.0 - mix) + wet_r * mix;

        let (out_l, clamped_l) = clamp_to_ceiling(mixed_l, self.ceiling_linear);
        let (out_r, clamped_r) = clamp_to_ceiling(mixed_r, self.ceiling_linear);
        if clamped_l || clamped_r {
            self.telemetry.clamped_samples += u64::from(clamped_l) + u64::from(clamped_r);
        }

        let out_sample_peak = out_l.abs().max(out_r.abs());
        if out_sample_peak > self.telemetry.output_sample_peak {
            self.telemetry.output_sample_peak = out_sample_peak;
        }
        let out_tp_l = self.out_detector_l.process_sample(out_l);
        let out_tp_r = self.out_detector_r.process_sample(out_r);
        let out_true_peak = out_tp_l.max(out_tp_r);
        if out_true_peak > self.telemetry.output_true_peak {
            self.telemetry.output_true_peak = out_true_peak;
        }

        let active_gain = gain_l.min(gain_r);
        let gain_db = linear_to_db(active_gain);
        self.telemetry.current_gain_db = gain_db;
        if gain_db < self.telemetry.max_gain_reduction_db {
            self.telemetry.max_gain_reduction_db = gain_db;
        }

        (out_l, out_r)
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), BrickwallTruePeakError> {
        if left.len() != right.len() {
            return Err(BrickwallTruePeakError::BufferLengthMismatch);
        }
        let mut i = 0usize;
        while i < left.len() {
            let (out_l, out_r) = self.process_frame(left[i], right[i]);
            left[i] = out_l;
            right[i] = out_r;
            i += 1;
        }
        Ok(())
    }

    pub fn process_interleaved_stereo(
        &mut self,
        buffer: &mut [f32],
    ) -> Result<(), BrickwallTruePeakError> {
        if buffer.len() % 2 != 0 {
            return Err(BrickwallTruePeakError::OddInterleavedBuffer);
        }
        let mut i = 0usize;
        while i < buffer.len() {
            let (out_l, out_r) = self.process_frame(buffer[i], buffer[i + 1]);
            buffer[i] = out_l;
            buffer[i + 1] = out_r;
            i += 2;
        }
        Ok(())
    }
}

fn sanitize_sample(x: f32) -> (f32, bool, bool) {
    if !x.is_finite() {
        return (0.0, true, false);
    }
    if x != 0.0 && x.abs() < DENORMAL_THRESHOLD {
        return (0.0, false, true);
    }
    (x, false, false)
}

fn clamp_to_ceiling(sample: f32, ceiling_linear: f32) -> (f32, bool) {
    if sample > ceiling_linear {
        (ceiling_linear, true)
    } else if sample < -ceiling_linear {
        (-ceiling_linear, true)
    } else {
        (sample, false)
    }
}

fn ms_to_samples(time_ms: f32, sample_rate_hz: f32) -> usize {
    if time_ms <= 0.0 || sample_rate_hz <= 0.0 {
        return 0;
    }
    let raw = time_ms * 0.001 * sample_rate_hz;
    if raw <= 0.0 {
        0
    } else {
        floor_f32(raw + 0.5) as usize
    }
}

fn floor_f32(x: f32) -> f32 {
    let i = x as i32;
    if (i as f32) > x {
        (i - 1) as f32
    } else {
        i as f32
    }
}

fn ln_approx(x: f32) -> f32 {
    if x <= 0.0 || !x.is_finite() {
        return -88.0;
    }
    let bits = x.to_bits();
    let exp = ((bits >> 23) & 0xff) as i32 - 127;
    let mant_bits = (bits & 0x007f_ffff) | 0x3f80_0000;
    let m = f32::from_bits(mant_bits);
    let (m_norm, e_adj) = if m > 1.414_213_5 {
        (m * 0.5, exp + 1)
    } else {
        (m, exp)
    };
    let y = (m_norm - 1.0) / (m_norm + 1.0);
    let y2 = y * y;
    let mut term = y;
    let mut sum = y;
    let mut i = 1u32;
    while i <= 6 {
        term *= y2;
        sum += term / (2 * i + 1) as f32;
        i += 1;
    }
    2.0 * sum + (e_adj as f32) * LN_2
}

fn exp_approx(x: f32) -> f32 {
    if !x.is_finite() {
        return if x.is_sign_positive() { f32::MAX } else { 0.0 };
    }
    let clamped = x.clamp(-88.0, 88.0);
    let scaled = clamped * LOG2_E;
    let k = floor_f32(scaled + 0.5);
    let r = clamped - k * LN_2;
    let mut p = 1.0f32;
    let mut term = 1.0f32;
    let mut i = 1u32;
    while i <= 7 {
        term *= r / (i as f32);
        p += term;
        i += 1;
    }
    let ki = k as i32;
    if ki < -126 {
        return 0.0;
    }
    if ki > 127 {
        return f32::MAX;
    }
    let pow2 = f32::from_bits(((ki + 127) as u32) << 23);
    p * pow2
}

fn db_to_linear(db: f32) -> f32 {
    exp_approx(db * LN10_OVER_20)
}

fn linear_to_db(linear: f32) -> f32 {
    if linear <= MIN_LINEAR_LEVEL {
        MIN_DB_FLOOR
    } else {
        ln_approx(linear) * TWENTY_OVER_LN10
    }
}

fn one_pole_coeff(time_ms: f32, sample_rate_hz: f32) -> f32 {
    if time_ms <= 0.0 || sample_rate_hz <= 0.0 {
        0.0
    } else {
        exp_approx(-1_000.0 / (time_ms * sample_rate_hz))
    }
}

#[cfg(test)]
mod tests;
