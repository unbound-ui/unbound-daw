#![cfg_attr(not(test), no_std)]

use core::fmt;

#[cfg(test)]
mod tests;

const NYQUIST_SAFETY_RATIO: f32 = 0.45;
const DENORMAL_FLOOR: f32 = 1.0e-24;
const LINEAR_DB_FLOOR: f32 = 1.0e-7;
const MIN_DETECTED_DB: f32 = -140.0;
const SETTLE_TOLERANCE_DB: f32 = 0.05;
const PEAK_DECAY_MS: f32 = 8.0;

const PI_F32: f32 = 3.141_592_7;
const TWO_PI_F32: f32 = 6.283_185_5;
const HALF_PI_F32: f32 = 1.570_796_4;
const LN_2: f32 = 0.693_147_2;
const LOG2_E: f32 = 1.442_695;
const LOG10_2: f32 = 0.301_03;
const LOG2_10: f32 = 3.321_928;
const SQRT_2: f32 = 1.414_213_5;
const INV_LN_2_TIMES_2: f32 = 2.885_39;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ExpanderGateError {
    InvalidSampleRate,
    InvalidOpenThreshold,
    InvalidCloseThreshold,
    CloseThresholdExceedsOpen,
    InvalidRatio,
    InvalidKneeWidth,
    InvalidRangeDb,
    InvalidAttackMs,
    InvalidHoldMs,
    InvalidReleaseMs,
    InvalidStereoLink,
    InvalidSidechainHpfHz,
    InvalidSidechainLpfHz,
    SidechainBandInverted,
    SidechainFreqExceedsNyquist,
    InvalidSidechainQ,
    InvalidRmsWindowMs,
    InvalidWetMix,
    BufferLengthMismatch,
    EmptyBuffer,
}

impl fmt::Display for ExpanderGateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::InvalidSampleRate => "采样率必须为有限值且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidOpenThreshold => "开启门限必须为有限值且位于 -96.0 dB 至 0.0 dB 之间",
            Self::InvalidCloseThreshold => "关闭门限必须为有限值且位于 -108.0 dB 至 0.0 dB 之间",
            Self::CloseThresholdExceedsOpen => "关闭门限不能高于开启门限，请确保迟滞区间有效",
            Self::InvalidRatio => "扩展比必须为有限值且位于 1.5:1 至 20.0:1 之间",
            Self::InvalidKneeWidth => "拐点宽度必须为有限值且位于 0.0 dB 至 24.0 dB 之间",
            Self::InvalidRangeDb => "最大衰减范围必须为有限值且位于 -96.0 dB 至 0.0 dB 之间",
            Self::InvalidAttackMs => "启动时间必须为有限值且位于 0.05 ms 至 250.0 ms 之间",
            Self::InvalidHoldMs => "保持时间必须为有限值且位于 0.0 ms 至 2000.0 ms 之间",
            Self::InvalidReleaseMs => "释放时间必须为有限值且位于 5.0 ms 至 5000.0 ms 之间",
            Self::InvalidStereoLink => "立体声链接比例必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidSidechainHpfHz => "侧链高通截止频率必须在 20.0 Hz 至 12000.0 Hz 之间",
            Self::InvalidSidechainLpfHz => "侧链低通截止频率必须在 100.0 Hz 至 20000.0 Hz 之间",
            Self::SidechainBandInverted => "侧链高通截止频率必须严格低于侧链低通截止频率",
            Self::SidechainFreqExceedsNyquist => "侧链滤波器截止频率必须低于采样率奈奎斯特安全上限",
            Self::InvalidSidechainQ => "侧链滤波器品质因数必须为有限值且位于 0.35 至 8.0 之间",
            Self::InvalidRmsWindowMs => "均方根检波窗口必须为有限值且位于 0.5 ms 至 100.0 ms 之间",
            Self::InvalidWetMix => "干湿混合比例必须为有限值且位于 0.0 至 1.0 之间",
            Self::BufferLengthMismatch => "左右声道或外部侧链音频缓冲区长度不一致",
            Self::EmptyBuffer => "待处理的音频缓冲区不能为空",
        };
        f.write_str(msg)
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum GatePhase {
    Closed,
    Opening,
    Open,
    Holding,
    Closing,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum DetectorMode {
    Peak,
    Rms,
    PeakRmsBlend,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum StereoLinkMode {
    Max,
    Average,
    RmsSum,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ExpanderGatePreset {
    DrumTightGate,
    VocalGentleExpander,
    BroadcastSpeechGate,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct SidechainFilterConfig {
    pub hpf_enabled: bool,
    pub hpf_hz: f32,
    pub lpf_enabled: bool,
    pub lpf_hz: f32,
    pub q: f32,
    pub listen: bool,
}

impl Default for SidechainFilterConfig {
    fn default() -> Self {
        Self {
            hpf_enabled: true,
            hpf_hz: 120.0,
            lpf_enabled: true,
            lpf_hz: 6_000.0,
            q: 0.707_106_77,
            listen: false,
        }
    }
}

impl SidechainFilterConfig {
    pub fn validate(&self, sample_rate: f32) -> Result<(), ExpanderGateError> {
        use ExpanderGateError as E;
        let nyq = sample_rate * NYQUIST_SAFETY_RATIO;
        check_range(self.q, 0.35, 8.0, E::InvalidSidechainQ)?;
        check_range(self.hpf_hz, 20.0, 12_000.0, E::InvalidSidechainHpfHz)?;
        check_range(self.lpf_hz, 100.0, 20_000.0, E::InvalidSidechainLpfHz)?;
        if (self.hpf_enabled && self.hpf_hz >= nyq) || (self.lpf_enabled && self.lpf_hz >= nyq) {
            return Err(E::SidechainFreqExceedsNyquist);
        }
        if self.hpf_enabled && self.lpf_enabled && self.hpf_hz >= self.lpf_hz {
            return Err(E::SidechainBandInverted);
        }
        Ok(())
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct ExpanderGateConfig {
    pub sample_rate: f32,
    pub open_threshold_db: f32,
    pub close_threshold_db: f32,
    pub ratio: f32,
    pub knee_db: f32,
    pub range_db: f32,
    pub attack_ms: f32,
    pub hold_ms: f32,
    pub release_ms: f32,
    pub detector_mode: DetectorMode,
    pub rms_window_ms: f32,
    pub stereo_link: f32,
    pub stereo_link_mode: StereoLinkMode,
    pub sidechain: SidechainFilterConfig,
    pub wet_mix: f32,
    pub bypass: bool,
}

impl ExpanderGateConfig {
    pub fn default_for_sample_rate(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            open_threshold_db: -30.0,
            close_threshold_db: -36.0,
            ratio: 4.0,
            knee_db: 3.0,
            range_db: -40.0,
            attack_ms: 1.0,
            hold_ms: 40.0,
            release_ms: 150.0,
            detector_mode: DetectorMode::Peak,
            rms_window_ms: 10.0,
            stereo_link: 1.0,
            stereo_link_mode: StereoLinkMode::Max,
            sidechain: SidechainFilterConfig::default(),
            wet_mix: 1.0,
            bypass: false,
        }
    }

    pub fn from_preset(preset: ExpanderGatePreset, sample_rate: f32) -> Self {
        let mut c = Self::default_for_sample_rate(sample_rate);
        let max_lpf = (sample_rate * 0.4).clamp(2_000.0, 12_000.0);
        match preset {
            ExpanderGatePreset::DrumTightGate => {
                (
                    c.open_threshold_db,
                    c.close_threshold_db,
                    c.ratio,
                    c.knee_db,
                ) = (-24.0, -32.0, 16.0, 0.5);
                (c.range_db, c.attack_ms, c.hold_ms, c.release_ms) = (-60.0, 0.2, 25.0, 85.0);
                (c.sidechain.hpf_hz, c.sidechain.lpf_hz) = (90.0, max_lpf.min(5_500.0));
            }
            ExpanderGatePreset::VocalGentleExpander => {
                (
                    c.open_threshold_db,
                    c.close_threshold_db,
                    c.ratio,
                    c.knee_db,
                ) = (-36.0, -42.0, 2.2, 6.0);
                (c.range_db, c.attack_ms, c.hold_ms, c.release_ms) = (-18.0, 4.0, 70.0, 260.0);
                (c.detector_mode, c.rms_window_ms, c.stereo_link_mode) =
                    (DetectorMode::PeakRmsBlend, 12.0, StereoLinkMode::Average);
                (c.sidechain.hpf_hz, c.sidechain.lpf_hz) = (180.0, max_lpf.min(4_500.0));
            }
            ExpanderGatePreset::BroadcastSpeechGate => {
                (
                    c.open_threshold_db,
                    c.close_threshold_db,
                    c.ratio,
                    c.knee_db,
                ) = (-32.0, -39.0, 6.0, 4.0);
                (c.range_db, c.attack_ms, c.hold_ms, c.release_ms) = (-30.0, 1.5, 120.0, 220.0);
                (c.detector_mode, c.stereo_link_mode) = (DetectorMode::Rms, StereoLinkMode::RmsSum);
                (c.sidechain.hpf_hz, c.sidechain.lpf_hz, c.sidechain.q) =
                    (150.0, max_lpf.min(3_800.0), 0.8);
            }
        }
        c
    }

    pub fn hysteresis_db(&self) -> f32 {
        (self.open_threshold_db - self.close_threshold_db).max(0.0)
    }

    pub fn validate(&self) -> Result<(), ExpanderGateError> {
        use ExpanderGateError as E;
        check_range(self.sample_rate, 8_000.0, 384_000.0, E::InvalidSampleRate)?;
        check_range(self.open_threshold_db, -96.0, 0.0, E::InvalidOpenThreshold)?;
        check_range(
            self.close_threshold_db,
            -108.0,
            0.0,
            E::InvalidCloseThreshold,
        )?;
        if self.close_threshold_db > self.open_threshold_db {
            return Err(E::CloseThresholdExceedsOpen);
        }
        check_range(self.ratio, 1.5, 20.0, E::InvalidRatio)?;
        check_range(self.knee_db, 0.0, 24.0, E::InvalidKneeWidth)?;
        check_range(self.range_db, -96.0, 0.0, E::InvalidRangeDb)?;
        check_range(self.attack_ms, 0.05, 250.0, E::InvalidAttackMs)?;
        check_range(self.hold_ms, 0.0, 2_000.0, E::InvalidHoldMs)?;
        check_range(self.release_ms, 5.0, 5_000.0, E::InvalidReleaseMs)?;
        check_range(self.stereo_link, 0.0, 1.0, E::InvalidStereoLink)?;
        check_range(self.rms_window_ms, 0.5, 100.0, E::InvalidRmsWindowMs)?;
        check_range(self.wet_mix, 0.0, 1.0, E::InvalidWetMix)?;
        self.sidechain.validate(self.sample_rate)
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct ChannelMeter {
    pub phase: GatePhase,
    pub sidechain_db: f32,
    pub gain_reduction_db: f32,
    pub hold_remaining_ms: f32,
    pub peak_reduction_db: f32,
    pub open_events: u64,
    pub close_events: u64,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct StereoGateMeter {
    pub left: ChannelMeter,
    pub right: ChannelMeter,
    pub linked_gain_reduction_db: f32,
}

#[derive(Copy, Clone, Debug)]
struct BiquadStage {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl BiquadStage {
    fn update_coeffs(&mut self, sample_rate: f32, freq_hz: f32, q: f32, highpass: bool) {
        let (sin_w, cos_w) = sin_cos_f32(TWO_PI_F32 * (freq_hz / sample_rate));
        let alpha = sin_w / (2.0 * q);
        let inv_a0 = 1.0 / (1.0 + alpha);
        let (b0_raw, b1_raw) = if highpass {
            (0.5 * (1.0 + cos_w), -(1.0 + cos_w))
        } else {
            (0.5 * (1.0 - cos_w), 1.0 - cos_w)
        };
        (self.b0, self.b1, self.b2) = (b0_raw * inv_a0, b1_raw * inv_a0, b0_raw * inv_a0);
        (self.a1, self.a2) = ((-2.0 * cos_w) * inv_a0, (1.0 - alpha) * inv_a0);
    }

    fn process(&mut self, input: f32) -> f32 {
        let x = sanitize_sample(input);
        let y = self.b0 * x + self.z1;
        self.z1 = sanitize_sample(self.b1 * x - self.a1 * y + self.z2);
        self.z2 = sanitize_sample(self.b2 * x - self.a2 * y);
        sanitize_sample(y)
    }

    fn magnitude_squared_at(&self, omega: f32) -> f32 {
        let (s1, c1) = sin_cos_f32(omega);
        let (s2, c2) = sin_cos_f32(2.0 * omega);
        let nr = self.b0 + self.b1 * c1 + self.b2 * c2;
        let ni = -(self.b1 * s1 + self.b2 * s2);
        let dr = 1.0 + self.a1 * c1 + self.a2 * c2;
        let di = -(self.a1 * s1 + self.a2 * s2);
        (nr * nr + ni * ni) / (dr * dr + di * di).max(DENORMAL_FLOOR)
    }
}

#[derive(Copy, Clone, Debug)]
struct SidechainBandpass {
    hpf_enabled: bool,
    lpf_enabled: bool,
    hpf: BiquadStage,
    lpf: BiquadStage,
}

impl SidechainBandpass {
    fn new(sample_rate: f32, cfg: &SidechainFilterConfig) -> Self {
        let zero = BiquadStage {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        };
        let mut bp = Self {
            hpf_enabled: false,
            lpf_enabled: false,
            hpf: zero,
            lpf: zero,
        };
        bp.reconfigure(sample_rate, cfg);
        bp
    }

    fn reconfigure(&mut self, sample_rate: f32, cfg: &SidechainFilterConfig) {
        (self.hpf_enabled, self.lpf_enabled) = (cfg.hpf_enabled, cfg.lpf_enabled);
        if cfg.hpf_enabled {
            self.hpf.update_coeffs(sample_rate, cfg.hpf_hz, cfg.q, true);
        } else {
            (self.hpf.z1, self.hpf.z2) = (0.0, 0.0);
        }
        if cfg.lpf_enabled {
            self.lpf
                .update_coeffs(sample_rate, cfg.lpf_hz, cfg.q, false);
        } else {
            (self.lpf.z1, self.lpf.z2) = (0.0, 0.0);
        }
    }

    fn reset(&mut self) {
        (self.hpf.z1, self.hpf.z2, self.lpf.z1, self.lpf.z2) = (0.0, 0.0, 0.0, 0.0);
    }

    fn process(&mut self, input: f32) -> f32 {
        let mut s = sanitize_sample(input);
        if self.hpf_enabled {
            s = self.hpf.process(s);
        }
        if self.lpf_enabled {
            s = self.lpf.process(s);
        }
        s
    }

    fn magnitude_db_at(&self, sample_rate: f32, freq_hz: f32) -> f32 {
        let omega = TWO_PI_F32 * (freq_hz.clamp(1.0, sample_rate * 0.499) / sample_rate);
        let mut mag_sq = 1.0_f32;
        if self.hpf_enabled {
            mag_sq *= self.hpf.magnitude_squared_at(omega);
        }
        if self.lpf_enabled {
            mag_sq *= self.lpf.magnitude_squared_at(omega);
        }
        linear_to_db(sqrt_f32(mag_sq.max(0.0)))
    }
}

#[derive(Copy, Clone, Debug)]
struct EnvelopeCoeffs {
    attack: f32,
    release: f32,
    rms: f32,
    peak_decay: f32,
    hold_samples: u32,
}

#[derive(Copy, Clone, Debug)]
struct ChannelGateState {
    sidechain_filter: SidechainBandpass,
    rms_power: f32,
    peak_env: f32,
    phase: GatePhase,
    hold_counter_samples: u32,
    gain_db: f32,
    last_sidechain_db: f32,
    peak_reduction_db: f32,
    open_events: u64,
    close_events: u64,
}

impl ChannelGateState {
    fn new(sample_rate: f32, cfg: &ExpanderGateConfig) -> Self {
        Self {
            sidechain_filter: SidechainBandpass::new(sample_rate, &cfg.sidechain),
            rms_power: 0.0,
            peak_env: 0.0,
            phase: GatePhase::Closed,
            hold_counter_samples: 0,
            gain_db: cfg.range_db,
            last_sidechain_db: MIN_DETECTED_DB,
            peak_reduction_db: 0.0,
            open_events: 0,
            close_events: 0,
        }
    }

    fn reset(&mut self, range_db: f32) {
        self.sidechain_filter.reset();
        (self.rms_power, self.peak_env, self.hold_counter_samples) = (0.0, 0.0, 0);
        (self.phase, self.gain_db, self.last_sidechain_db) =
            (GatePhase::Closed, range_db, MIN_DETECTED_DB);
        (self.peak_reduction_db, self.open_events, self.close_events) = (0.0, 0, 0);
    }

    fn detect_amplitude(
        &mut self,
        sc_in: f32,
        mode: DetectorMode,
        c: &EnvelopeCoeffs,
    ) -> (f32, f32) {
        let filtered = self.sidechain_filter.process(sc_in);
        let rect = filtered.abs();
        self.rms_power = sanitize_sample(c.rms * self.rms_power + (1.0 - c.rms) * rect * rect);
        self.peak_env = if rect >= self.peak_env {
            rect
        } else {
            sanitize_sample(c.peak_decay * self.peak_env)
        };
        let rms_amp = sqrt_f32(self.rms_power.max(0.0));
        let amp = match mode {
            DetectorMode::Peak => self.peak_env,
            DetectorMode::Rms => rms_amp,
            DetectorMode::PeakRmsBlend => 0.5 * (self.peak_env + rms_amp),
        };
        (filtered, amp)
    }

    fn advance_envelope(
        &mut self,
        det_amp: f32,
        cfg: &ExpanderGateConfig,
        c: &EnvelopeCoeffs,
    ) -> f32 {
        let level_db = linear_to_db(det_amp);
        self.last_sidechain_db = level_db;

        match self.phase {
            GatePhase::Closed | GatePhase::Closing => {
                if level_db >= cfg.open_threshold_db {
                    self.phase = if self.gain_db < -SETTLE_TOLERANCE_DB {
                        GatePhase::Opening
                    } else {
                        GatePhase::Open
                    };
                    self.hold_counter_samples = c.hold_samples;
                    self.open_events = self.open_events.saturating_add(1);
                }
            }
            GatePhase::Opening | GatePhase::Open => {
                if level_db < cfg.close_threshold_db {
                    if c.hold_samples > 0 {
                        (self.phase, self.hold_counter_samples) =
                            (GatePhase::Holding, c.hold_samples);
                    } else {
                        self.phase = GatePhase::Closing;
                        self.close_events = self.close_events.saturating_add(1);
                    }
                } else {
                    if self.gain_db >= -SETTLE_TOLERANCE_DB {
                        self.phase = GatePhase::Open;
                    }
                    self.hold_counter_samples = c.hold_samples;
                }
            }
            GatePhase::Holding => {
                if level_db >= cfg.open_threshold_db {
                    (self.phase, self.hold_counter_samples) = (GatePhase::Open, c.hold_samples);
                } else if self.hold_counter_samples > 1 {
                    self.hold_counter_samples -= 1;
                } else {
                    (self.hold_counter_samples, self.phase) = (0, GatePhase::Closing);
                    self.close_events = self.close_events.saturating_add(1);
                }
            }
        }

        let target_db = match self.phase {
            GatePhase::Opening | GatePhase::Open | GatePhase::Holding => 0.0,
            GatePhase::Closing | GatePhase::Closed => compute_downward_expansion_db(
                level_db,
                cfg.close_threshold_db,
                cfg.ratio,
                cfg.knee_db,
                cfg.range_db,
            ),
        };
        let coeff = if target_db > self.gain_db {
            c.attack
        } else {
            c.release
        };
        self.gain_db = (coeff * self.gain_db + (1.0 - coeff) * target_db).clamp(cfg.range_db, 0.0);

        if self.phase == GatePhase::Opening && self.gain_db >= -SETTLE_TOLERANCE_DB {
            self.phase = GatePhase::Open;
        } else if self.phase == GatePhase::Closing
            && target_db <= cfg.range_db + SETTLE_TOLERANCE_DB
            && self.gain_db <= cfg.range_db + SETTLE_TOLERANCE_DB
        {
            self.phase = GatePhase::Closed;
        }
        self.peak_reduction_db = self.peak_reduction_db.min(self.gain_db);
        db_to_linear(self.gain_db)
    }

    fn to_meter(&self, sample_rate: f32) -> ChannelMeter {
        let hold_remaining_ms = if self.phase == GatePhase::Holding {
            (self.hold_counter_samples as f32) * 1_000.0 / sample_rate
        } else {
            0.0
        };
        ChannelMeter {
            phase: self.phase,
            sidechain_db: self.last_sidechain_db,
            gain_reduction_db: self.gain_db,
            hold_remaining_ms,
            peak_reduction_db: self.peak_reduction_db,
            open_events: self.open_events,
            close_events: self.close_events,
        }
    }
}

#[derive(Clone, Debug)]
pub struct StereoDownwardExpanderHoldGate {
    config: ExpanderGateConfig,
    coeffs: EnvelopeCoeffs,
    left: ChannelGateState,
    right: ChannelGateState,
}

impl StereoDownwardExpanderHoldGate {
    pub fn new(config: ExpanderGateConfig) -> Result<Self, ExpanderGateError> {
        config.validate()?;
        let coeffs = make_coeffs(&config);
        let left = ChannelGateState::new(config.sample_rate, &config);
        let right = ChannelGateState::new(config.sample_rate, &config);
        Ok(Self {
            config,
            coeffs,
            left,
            right,
        })
    }

    pub fn from_preset(preset: ExpanderGatePreset, sr: f32) -> Result<Self, ExpanderGateError> {
        Self::new(ExpanderGateConfig::from_preset(preset, sr))
    }

    pub fn config(&self) -> &ExpanderGateConfig {
        &self.config
    }

    pub fn update_config(&mut self, next: ExpanderGateConfig) -> Result<(), ExpanderGateError> {
        next.validate()?;
        self.coeffs = make_coeffs(&next);
        self.left
            .sidechain_filter
            .reconfigure(next.sample_rate, &next.sidechain);
        self.right
            .sidechain_filter
            .reconfigure(next.sample_rate, &next.sidechain);
        self.left.gain_db = self.left.gain_db.clamp(next.range_db, 0.0);
        self.right.gain_db = self.right.gain_db.clamp(next.range_db, 0.0);
        self.left.hold_counter_samples =
            self.left.hold_counter_samples.min(self.coeffs.hold_samples);
        self.right.hold_counter_samples = self
            .right
            .hold_counter_samples
            .min(self.coeffs.hold_samples);
        self.config = next;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left.reset(self.config.range_db);
        self.right.reset(self.config.range_db);
    }

    pub fn reset_peak_meters(&mut self) {
        self.left.peak_reduction_db = self.left.gain_db;
        self.right.peak_reduction_db = self.right.gain_db;
    }

    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        self.process_sample_with_sidechain(left, right, left, right)
    }

    pub fn process_sample_with_sidechain(
        &mut self,
        left: f32,
        right: f32,
        sidechain_left: f32,
        sidechain_right: f32,
    ) -> (f32, f32) {
        let (dry_l, dry_r) = (sanitize_sample(left), sanitize_sample(right));
        let (sc_l, det_l) =
            self.left
                .detect_amplitude(sidechain_left, self.config.detector_mode, &self.coeffs);
        let (sc_r, det_r) =
            self.right
                .detect_amplitude(sidechain_right, self.config.detector_mode, &self.coeffs);
        let linked = match self.config.stereo_link_mode {
            StereoLinkMode::Max => det_l.max(det_r),
            StereoLinkMode::Average => 0.5 * (det_l + det_r),
            StereoLinkMode::RmsSum => sqrt_f32(0.5 * (det_l * det_l + det_r * det_r)),
        };
        let link = self.config.stereo_link;
        let gain_l =
            self.left
                .advance_envelope(det_l + link * (linked - det_l), &self.config, &self.coeffs);
        let gain_r = self.right.advance_envelope(
            det_r + link * (linked - det_r),
            &self.config,
            &self.coeffs,
        );
        if self.config.sidechain.listen {
            return (sc_l, sc_r);
        }
        if self.config.bypass {
            return (dry_l, dry_r);
        }
        let wet = self.config.wet_mix;
        let dry_w = 1.0 - wet;
        (
            sanitize_sample(dry_l * (dry_w + wet * gain_l)),
            sanitize_sample(dry_r * (dry_w + wet * gain_r)),
        )
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), ExpanderGateError> {
        if left.is_empty() || right.is_empty() {
            return Err(ExpanderGateError::EmptyBuffer);
        }
        if left.len() != right.len() {
            return Err(ExpanderGateError::BufferLengthMismatch);
        }
        for i in 0..left.len() {
            (left[i], right[i]) = self.process_sample(left[i], right[i]);
        }
        Ok(())
    }

    pub fn process_block_with_sidechain(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        sc_left: &[f32],
        sc_right: &[f32],
    ) -> Result<(), ExpanderGateError> {
        if left.is_empty() || right.is_empty() || sc_left.is_empty() || sc_right.is_empty() {
            return Err(ExpanderGateError::EmptyBuffer);
        }
        if left.len() != right.len() || left.len() != sc_left.len() || left.len() != sc_right.len()
        {
            return Err(ExpanderGateError::BufferLengthMismatch);
        }
        for i in 0..left.len() {
            (left[i], right[i]) =
                self.process_sample_with_sidechain(left[i], right[i], sc_left[i], sc_right[i]);
        }
        Ok(())
    }

    pub fn meter(&self) -> StereoGateMeter {
        let left = self.left.to_meter(self.config.sample_rate);
        let right = self.right.to_meter(self.config.sample_rate);
        StereoGateMeter {
            linked_gain_reduction_db: left.gain_reduction_db.min(right.gain_reduction_db),
            left,
            right,
        }
    }

    pub fn evaluate_static_gain_db(&self, input_db: f32) -> f32 {
        if !input_db.is_finite() {
            return self.config.range_db;
        }
        compute_downward_expansion_db(
            input_db,
            self.config.close_threshold_db,
            self.config.ratio,
            self.config.knee_db,
            self.config.range_db,
        )
    }

    pub fn sidechain_magnitude_db(&self, freq_hz: f32) -> f32 {
        self.left
            .sidechain_filter
            .magnitude_db_at(self.config.sample_rate, freq_hz)
    }
}

pub fn compute_downward_expansion_db(
    level_db: f32,
    threshold_db: f32,
    ratio: f32,
    knee_db: f32,
    range_db: f32,
) -> f32 {
    let slope = (ratio - 1.0).max(0.0);
    let raw_db = if knee_db <= 1.0e-4 {
        if level_db >= threshold_db {
            0.0
        } else {
            -slope * (threshold_db - level_db)
        }
    } else {
        let half = 0.5 * knee_db;
        if level_db >= threshold_db + half {
            0.0
        } else if level_db <= threshold_db - half {
            -slope * (threshold_db - level_db)
        } else {
            let delta = (threshold_db + half) - level_db;
            -slope * (delta * delta) / (2.0 * knee_db)
        }
    };
    raw_db.clamp(range_db, 0.0)
}

pub fn db_to_linear(db: f32) -> f32 {
    if !db.is_finite() {
        0.0
    } else {
        exp2_f32(db * (0.05 * LOG2_10))
    }
}

pub fn linear_to_db(linear: f32) -> f32 {
    if !linear.is_finite() {
        MIN_DETECTED_DB
    } else {
        (20.0 * LOG10_2 * log2_f32(linear.abs().max(LINEAR_DB_FLOOR))).max(MIN_DETECTED_DB)
    }
}

fn make_coeffs(cfg: &ExpanderGateConfig) -> EnvelopeCoeffs {
    EnvelopeCoeffs {
        attack: time_ms_to_coeff(cfg.attack_ms, cfg.sample_rate),
        release: time_ms_to_coeff(cfg.release_ms, cfg.sample_rate),
        rms: time_ms_to_coeff(cfg.rms_window_ms, cfg.sample_rate),
        peak_decay: time_ms_to_coeff(PEAK_DECAY_MS, cfg.sample_rate),
        hold_samples: ms_to_samples(cfg.hold_ms, cfg.sample_rate),
    }
}

fn check_range(
    val: f32,
    min: f32,
    max: f32,
    err: ExpanderGateError,
) -> Result<(), ExpanderGateError> {
    if !val.is_finite() || val < min || val > max {
        Err(err)
    } else {
        Ok(())
    }
}

fn sanitize_sample(x: f32) -> f32 {
    if !x.is_finite() || x.abs() < DENORMAL_FLOOR {
        0.0
    } else {
        x
    }
}

fn ms_to_samples(ms: f32, sample_rate: f32) -> u32 {
    if !ms.is_finite() || ms <= 0.0 {
        return 0;
    }
    let rounded = floor_f32((ms * 0.001) * sample_rate + 0.5);
    if rounded <= 0.0 {
        0
    } else if rounded >= (u32::MAX as f32) {
        u32::MAX
    } else {
        rounded as u32
    }
}

fn time_ms_to_coeff(ms: f32, sample_rate: f32) -> f32 {
    if !ms.is_finite() || ms <= 0.0 {
        return 0.0;
    }
    let denom = ms * 0.001 * sample_rate;
    if denom <= 1.0e-6 {
        0.0
    } else {
        exp2_f32((-1.0 / denom) * LOG2_E).clamp(0.0, 0.999_999)
    }
}

fn floor_f32(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    if x >= 8_388_608.0 || x <= -8_388_608.0 {
        return x;
    }
    let trunc = (x as i32) as f32;
    if x < trunc { trunc - 1.0 } else { trunc }
}

fn sqrt_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut y = f32::from_bits((x.to_bits() >> 1) + 0x1fc0_0000);
    for _ in 0..4 {
        y = 0.5 * (y + x / y);
    }
    y
}

fn log2_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return -126.0;
    }
    let bits = x.to_bits();
    let mut exp = ((bits >> 23) & 0xff) as i32 - 127;
    let mut m = f32::from_bits((bits & 0x007f_ffff) | 0x3f80_0000);
    if m >= SQRT_2 {
        m *= 0.5;
        exp += 1;
    }
    let z = (m - 1.0) / (m + 1.0);
    let z2 = z * z;
    let poly =
        1.0 + z2 * ((1.0 / 3.0) + z2 * ((1.0 / 5.0) + z2 * ((1.0 / 7.0) + z2 * (1.0 / 9.0))));
    (exp as f32) + INV_LN_2_TIMES_2 * z * poly
}

fn exp2_f32(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let clamped = x.clamp(-126.0, 127.0);
    let k = floor_f32(clamped + 0.5);
    let t = (clamped - k) * LN_2;
    let poly = 1.0
        + t * (1.0
            + t * (0.5
                + t * ((1.0 / 6.0)
                    + t * ((1.0 / 24.0) + t * ((1.0 / 120.0) + t * (1.0 / 720.0))))));
    f32::from_bits((((k as i32) + 127) as u32) << 23) * poly
}

fn sin_cos_f32(x: f32) -> (f32, f32) {
    if !x.is_finite() {
        return (0.0, 1.0);
    }
    let mut r = x - TWO_PI_F32 * floor_f32((x + PI_F32) / TWO_PI_F32);
    let mut cos_sign = 1.0_f32;
    if r > HALF_PI_F32 {
        r = PI_F32 - r;
        cos_sign = -1.0;
    } else if r < -HALF_PI_F32 {
        r = -PI_F32 - r;
        cos_sign = -1.0;
    }
    let r2 = r * r;
    let s = r
        * (1.0
            + r2 * ((-1.0 / 6.0)
                + r2 * ((1.0 / 120.0) + r2 * ((-1.0 / 5_040.0) + r2 * (1.0 / 362_880.0)))));
    let c = cos_sign
        * (1.0 + r2 * (-0.5 + r2 * ((1.0 / 24.0) + r2 * ((-1.0 / 720.0) + r2 * (1.0 / 40_320.0)))));
    (s, c)
}
