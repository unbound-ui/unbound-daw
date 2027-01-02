#![cfg_attr(not(test), no_std)]

use core::fmt;

const MIN_SAMPLE_RATE: f32 = 8_000.0;
const MAX_SAMPLE_RATE: f32 = 384_000.0;
const MIN_THRESHOLD_DB: f32 = -96.0;
const MAX_THRESHOLD_DB: f32 = 12.0;
const MAX_HYSTERESIS_DB: f32 = 36.0;
const MIN_RANGE_DB: f32 = -96.0;
const MAX_RANGE_DB: f32 = 0.0;
const MIN_RATIO: f32 = 1.0;
const MAX_RATIO: f32 = 100.0;
const MIN_ATTACK_MS: f32 = 0.05;
const MAX_ATTACK_MS: f32 = 500.0;
const MIN_HOLD_MS: f32 = 0.0;
const MAX_HOLD_MS: f32 = 5_000.0;
const MIN_RELEASE_MS: f32 = 1.0;
const MAX_RELEASE_MS: f32 = 10_000.0;
const MIN_RMS_MS: f32 = 0.5;
const MAX_RMS_MS: f32 = 250.0;
const MAX_LOOKAHEAD_SAMPLES: usize = 512;
const LN_2: f32 = 0.693_147_2;
const INV_LN_2: f32 = 1.442_695;
const LN_10: f32 = 2.302_585_1;
const MIN_LIN_FLOOR: f32 = 1.0e-6;
const STATE_EPS_LIN: f32 = 1.0e-4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GateError {
    InvalidSampleRate,
    InvalidThreshold,
    InvalidHysteresis,
    InvalidTiming,
    InvalidRange,
    InvalidRatio,
    InvalidMix,
    InvalidLookahead,
    BufferLengthMismatch,
    SidechainLengthMismatch,
}

impl GateError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidThreshold => "开门阈值必须为有限数值且位于 -96 dB 至 12 dB 之间",
            Self::InvalidHysteresis => "滞回宽度必须为有限数值且位于 0 dB 至 36 dB 之间",
            Self::InvalidTiming => "起振、保持、释放或均方根窗口时间参数超出允许范围",
            Self::InvalidRange => "衰减范围必须为有限数值且位于 -96 dB 至 0 dB 之间",
            Self::InvalidRatio => "扩展比必须为有限数值且位于 1.0 至 100.0 之间",
            Self::InvalidMix => "干湿比必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidLookahead => "前瞻缓冲采样数超过固定上限 512",
            Self::BufferLengthMismatch => "输入与输出缓冲区长度不一致",
            Self::SidechainLengthMismatch => "侧链缓冲区长度与输入缓冲区长度不一致",
        }
    }
}

impl fmt::Display for GateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GateMode {
    Gate,
    Expander,
    Duck,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetectorMode {
    Peak,
    Rms,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StereoLinkMode {
    MaxLinked,
    AverageLinked,
    DualMono,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GateState {
    Closed,
    Attack,
    Open,
    Hold,
    Release,
}

impl GateState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Closed => "关闭",
            Self::Attack => "开启过渡",
            Self::Open => "开启",
            Self::Hold => "保持",
            Self::Release => "释放过渡",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoiseGateConfig {
    pub sample_rate: f32,
    pub mode: GateMode,
    pub detector_mode: DetectorMode,
    pub stereo_link: StereoLinkMode,
    pub open_threshold_db: f32,
    pub hysteresis_db: f32,
    pub range_db: f32,
    pub ratio: f32,
    pub attack_ms: f32,
    pub hold_ms: f32,
    pub release_ms: f32,
    pub rms_window_ms: f32,
    pub lookahead_samples: usize,
    pub dry_wet: f32,
    pub invert_duck_polarity: bool,
    pub bypass: bool,
}

impl Default for NoiseGateConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            mode: GateMode::Gate,
            detector_mode: DetectorMode::Peak,
            stereo_link: StereoLinkMode::MaxLinked,
            open_threshold_db: -36.0,
            hysteresis_db: 4.0,
            range_db: -40.0,
            ratio: 4.0,
            attack_ms: 1.0,
            hold_ms: 40.0,
            release_ms: 120.0,
            rms_window_ms: 5.0,
            lookahead_samples: 0,
            dry_wet: 1.0,
            invert_duck_polarity: false,
            bypass: false,
        }
    }
}

impl NoiseGateConfig {
    pub fn close_threshold_db(&self) -> f32 {
        (self.open_threshold_db - self.hysteresis_db).max(-120.0)
    }

    pub fn validate(&self) -> Result<(), GateError> {
        if !self.sample_rate.is_finite()
            || self.sample_rate < MIN_SAMPLE_RATE
            || self.sample_rate > MAX_SAMPLE_RATE
        {
            return Err(GateError::InvalidSampleRate);
        }
        if !self.open_threshold_db.is_finite()
            || self.open_threshold_db < MIN_THRESHOLD_DB
            || self.open_threshold_db > MAX_THRESHOLD_DB
        {
            return Err(GateError::InvalidThreshold);
        }
        if !self.hysteresis_db.is_finite()
            || self.hysteresis_db < 0.0
            || self.hysteresis_db > MAX_HYSTERESIS_DB
        {
            return Err(GateError::InvalidHysteresis);
        }
        if !self.range_db.is_finite()
            || self.range_db < MIN_RANGE_DB
            || self.range_db > MAX_RANGE_DB
        {
            return Err(GateError::InvalidRange);
        }
        if !self.ratio.is_finite() || self.ratio < MIN_RATIO || self.ratio > MAX_RATIO {
            return Err(GateError::InvalidRatio);
        }
        if !self.attack_ms.is_finite()
            || self.attack_ms < MIN_ATTACK_MS
            || self.attack_ms > MAX_ATTACK_MS
            || !self.hold_ms.is_finite()
            || self.hold_ms < MIN_HOLD_MS
            || self.hold_ms > MAX_HOLD_MS
            || !self.release_ms.is_finite()
            || self.release_ms < MIN_RELEASE_MS
            || self.release_ms > MAX_RELEASE_MS
            || !self.rms_window_ms.is_finite()
            || self.rms_window_ms < MIN_RMS_MS
            || self.rms_window_ms > MAX_RMS_MS
        {
            return Err(GateError::InvalidTiming);
        }
        if self.lookahead_samples > MAX_LOOKAHEAD_SAMPLES {
            return Err(GateError::InvalidLookahead);
        }
        if !self.dry_wet.is_finite() || self.dry_wet < 0.0 || self.dry_wet > 1.0 {
            return Err(GateError::InvalidMix);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoiseGateTelemetry {
    pub state: GateState,
    pub detector_db: f32,
    pub gain_reduction_db: f32,
    pub current_gain_lin: f32,
    pub hold_remaining_samples: u32,
    pub open_transitions: u64,
    pub close_transitions: u64,
    pub duck_active: bool,
    pub bypassed: bool,
}

#[derive(Clone, Copy, Debug)]
struct ChannelEngine {
    state: GateState,
    env_lin: f32,
    rms_sq: f32,
    gain_lin: f32,
    hold_remaining: u32,
    last_detector_db: f32,
}

impl ChannelEngine {
    fn new(initial_gain: f32) -> Self {
        Self {
            state: GateState::Closed,
            env_lin: 0.0,
            rms_sq: 0.0,
            gain_lin: initial_gain,
            hold_remaining: 0,
            last_detector_db: -120.0,
        }
    }

    fn reset(&mut self, initial_gain: f32) {
        self.state = GateState::Closed;
        self.env_lin = 0.0;
        self.rms_sq = 0.0;
        self.gain_lin = initial_gain;
        self.hold_remaining = 0;
        self.last_detector_db = -120.0;
    }
}

#[derive(Clone, Copy, Debug)]
struct DerivedCoeffs {
    attack_coeff: f32,
    release_coeff: f32,
    rms_coeff: f32,
    det_release_coeff: f32,
    range_lin: f32,
    open_threshold_db: f32,
    close_threshold_db: f32,
    hold_samples: u32,
}

impl DerivedCoeffs {
    fn from_config(cfg: &NoiseGateConfig) -> Self {
        let hold_f = (cfg.hold_ms * 0.001) * cfg.sample_rate;
        let hold_samples = if hold_f <= 0.0 {
            0
        } else if hold_f >= (u32::MAX as f32) {
            u32::MAX
        } else {
            (hold_f + 0.5) as u32
        };
        let det_rel_ms = (cfg.release_ms * 0.5).clamp(2.0, 200.0);
        Self {
            attack_coeff: time_coeff_ms(cfg.attack_ms, cfg.sample_rate),
            release_coeff: time_coeff_ms(cfg.release_ms, cfg.sample_rate),
            rms_coeff: time_coeff_ms(cfg.rms_window_ms, cfg.sample_rate),
            det_release_coeff: time_coeff_ms(det_rel_ms, cfg.sample_rate),
            range_lin: db_to_lin(cfg.range_db),
            open_threshold_db: cfg.open_threshold_db,
            close_threshold_db: cfg.close_threshold_db(),
            hold_samples,
        }
    }
}

#[derive(Clone, Debug)]
pub struct NoiseGateHysteresisHoldRangeDuckDsp {
    config: NoiseGateConfig,
    coeffs: DerivedCoeffs,
    ch_l: ChannelEngine,
    ch_r: ChannelEngine,
    delay_l: [f32; MAX_LOOKAHEAD_SAMPLES],
    delay_r: [f32; MAX_LOOKAHEAD_SAMPLES],
    delay_pos: usize,
    open_transitions: u64,
    close_transitions: u64,
}

impl NoiseGateHysteresisHoldRangeDuckDsp {
    pub fn new(config: NoiseGateConfig) -> Result<Self, GateError> {
        config.validate()?;
        let coeffs = DerivedCoeffs::from_config(&config);
        let init_gain = initial_gain_for(&config, &coeffs);
        Ok(Self {
            config,
            coeffs,
            ch_l: ChannelEngine::new(init_gain),
            ch_r: ChannelEngine::new(init_gain),
            delay_l: [0.0; MAX_LOOKAHEAD_SAMPLES],
            delay_r: [0.0; MAX_LOOKAHEAD_SAMPLES],
            delay_pos: 0,
            open_transitions: 0,
            close_transitions: 0,
        })
    }

    pub fn config(&self) -> NoiseGateConfig {
        self.config
    }

    pub fn set_config(&mut self, config: NoiseGateConfig) -> Result<(), GateError> {
        config.validate()?;
        let prev_mode = self.config.mode;
        let prev_invert = self.config.invert_duck_polarity;
        self.config = config;
        self.coeffs = DerivedCoeffs::from_config(&self.config);
        if prev_mode != self.config.mode || prev_invert != self.config.invert_duck_polarity {
            self.reset();
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        let init_gain = initial_gain_for(&self.config, &self.coeffs);
        self.ch_l.reset(init_gain);
        self.ch_r.reset(init_gain);
        self.delay_l = [0.0; MAX_LOOKAHEAD_SAMPLES];
        self.delay_r = [0.0; MAX_LOOKAHEAD_SAMPLES];
        self.delay_pos = 0;
        self.open_transitions = 0;
        self.close_transitions = 0;
    }

    pub fn telemetry(&self) -> NoiseGateTelemetry {
        let gain = self.ch_l.gain_lin.clamp(0.0, 1.0);
        let gr_db = if gain >= 0.999_9 {
            0.0
        } else {
            lin_to_db(gain).min(0.0)
        };
        let duck_active = matches!(self.config.mode, GateMode::Duck)
            && matches!(
                self.ch_l.state,
                GateState::Attack | GateState::Open | GateState::Hold
            );
        NoiseGateTelemetry {
            state: self.ch_l.state,
            detector_db: self.ch_l.last_detector_db,
            gain_reduction_db: gr_db,
            current_gain_lin: gain,
            hold_remaining_samples: self.ch_l.hold_remaining,
            open_transitions: self.open_transitions,
            close_transitions: self.close_transitions,
            duck_active,
            bypassed: self.config.bypass,
        }
    }

    pub fn process_sample_mono(&mut self, input: f32, sidechain: Option<f32>) -> f32 {
        let x = sanitize_f32(input);
        let sc = sanitize_f32(sidechain.unwrap_or(x));
        let delayed = self.push_delay_mono(x);
        if self.config.bypass {
            return delayed;
        }
        let det_db = update_detector(
            &mut self.ch_l,
            sc,
            self.config.detector_mode,
            self.coeffs.rms_coeff,
            self.coeffs.det_release_coeff,
        );
        let (opened, closed) =
            step_state_and_gain(&mut self.ch_l, det_db, &self.config, &self.coeffs);
        if opened {
            self.open_transitions = self.open_transitions.saturating_add(1);
        }
        if closed {
            self.close_transitions = self.close_transitions.saturating_add(1);
        }
        let wet = delayed * self.ch_l.gain_lin;
        let out = delayed * (1.0 - self.config.dry_wet) + wet * self.config.dry_wet;
        sanitize_f32(out)
    }

    pub fn process_sample_stereo(
        &mut self,
        left: f32,
        right: f32,
        sc_left: Option<f32>,
        sc_right: Option<f32>,
    ) -> (f32, f32) {
        let xl = sanitize_f32(left);
        let xr = sanitize_f32(right);
        let scl = sanitize_f32(sc_left.unwrap_or(xl));
        let scr = sanitize_f32(sc_right.unwrap_or(xr));
        let (dl, dr) = self.push_delay_stereo(xl, xr);
        if self.config.bypass {
            return (dl, dr);
        }
        let (gain_l, gain_r) = match self.config.stereo_link {
            StereoLinkMode::DualMono => {
                let db_l = update_detector(
                    &mut self.ch_l,
                    scl,
                    self.config.detector_mode,
                    self.coeffs.rms_coeff,
                    self.coeffs.det_release_coeff,
                );
                let db_r = update_detector(
                    &mut self.ch_r,
                    scr,
                    self.config.detector_mode,
                    self.coeffs.rms_coeff,
                    self.coeffs.det_release_coeff,
                );
                let (ol, cl) =
                    step_state_and_gain(&mut self.ch_l, db_l, &self.config, &self.coeffs);
                let _ = step_state_and_gain(&mut self.ch_r, db_r, &self.config, &self.coeffs);
                if ol {
                    self.open_transitions = self.open_transitions.saturating_add(1);
                }
                if cl {
                    self.close_transitions = self.close_transitions.saturating_add(1);
                }
                (self.ch_l.gain_lin, self.ch_r.gain_lin)
            }
            StereoLinkMode::MaxLinked => {
                let key = if abs_f32(scl) >= abs_f32(scr) {
                    scl
                } else {
                    scr
                };
                let det_db = update_detector(
                    &mut self.ch_l,
                    key,
                    self.config.detector_mode,
                    self.coeffs.rms_coeff,
                    self.coeffs.det_release_coeff,
                );
                self.ch_r.last_detector_db = det_db;
                let (opened, closed) =
                    step_state_and_gain(&mut self.ch_l, det_db, &self.config, &self.coeffs);
                self.ch_r.state = self.ch_l.state;
                self.ch_r.gain_lin = self.ch_l.gain_lin;
                self.ch_r.hold_remaining = self.ch_l.hold_remaining;
                if opened {
                    self.open_transitions = self.open_transitions.saturating_add(1);
                }
                if closed {
                    self.close_transitions = self.close_transitions.saturating_add(1);
                }
                (self.ch_l.gain_lin, self.ch_l.gain_lin)
            }
            StereoLinkMode::AverageLinked => {
                let key = 0.5 * (abs_f32(scl) + abs_f32(scr));
                let det_db = update_detector(
                    &mut self.ch_l,
                    key,
                    self.config.detector_mode,
                    self.coeffs.rms_coeff,
                    self.coeffs.det_release_coeff,
                );
                self.ch_r.last_detector_db = det_db;
                let (opened, closed) =
                    step_state_and_gain(&mut self.ch_l, det_db, &self.config, &self.coeffs);
                self.ch_r.state = self.ch_l.state;
                self.ch_r.gain_lin = self.ch_l.gain_lin;
                self.ch_r.hold_remaining = self.ch_l.hold_remaining;
                if opened {
                    self.open_transitions = self.open_transitions.saturating_add(1);
                }
                if closed {
                    self.close_transitions = self.close_transitions.saturating_add(1);
                }
                (self.ch_l.gain_lin, self.ch_l.gain_lin)
            }
        };
        let dry = 1.0 - self.config.dry_wet;
        let out_l = sanitize_f32(dl * dry + (dl * gain_l) * self.config.dry_wet);
        let out_r = sanitize_f32(dr * dry + (dr * gain_r) * self.config.dry_wet);
        (out_l, out_r)
    }

    pub fn process_block_mono(
        &mut self,
        input: &[f32],
        output: &mut [f32],
        sidechain: Option<&[f32]>,
    ) -> Result<NoiseGateTelemetry, GateError> {
        if input.len() != output.len() {
            return Err(GateError::BufferLengthMismatch);
        }
        if let Some(sc) = sidechain
            && sc.len() != input.len()
        {
            return Err(GateError::SidechainLengthMismatch);
        }
        for i in 0..input.len() {
            let sc_sample = sidechain.map(|buf| buf[i]);
            output[i] = self.process_sample_mono(input[i], sc_sample);
        }
        Ok(self.telemetry())
    }

    pub fn process_block_stereo(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
        sc_l: Option<&[f32]>,
        sc_r: Option<&[f32]>,
    ) -> Result<NoiseGateTelemetry, GateError> {
        let len = in_l.len();
        if in_r.len() != len || out_l.len() != len || out_r.len() != len {
            return Err(GateError::BufferLengthMismatch);
        }
        if let Some(buf) = sc_l
            && buf.len() != len
        {
            return Err(GateError::SidechainLengthMismatch);
        }
        if let Some(buf) = sc_r
            && buf.len() != len
        {
            return Err(GateError::SidechainLengthMismatch);
        }
        for i in 0..len {
            let s_l = sc_l.map(|b| b[i]);
            let s_r = sc_r.map(|b| b[i]);
            let (l, r) = self.process_sample_stereo(in_l[i], in_r[i], s_l, s_r);
            out_l[i] = l;
            out_r[i] = r;
        }
        Ok(self.telemetry())
    }

    pub fn process_in_place_mono(&mut self, buffer: &mut [f32]) -> NoiseGateTelemetry {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample_mono(*sample, None);
        }
        self.telemetry()
    }

    pub fn process_in_place_stereo(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<NoiseGateTelemetry, GateError> {
        if left.len() != right.len() {
            return Err(GateError::BufferLengthMismatch);
        }
        for i in 0..left.len() {
            let (l, r) = self.process_sample_stereo(left[i], right[i], None, None);
            left[i] = l;
            right[i] = r;
        }
        Ok(self.telemetry())
    }

    fn push_delay_mono(&mut self, x: f32) -> f32 {
        let la = self.config.lookahead_samples;
        if la == 0 {
            return x;
        }
        let read_idx = (self.delay_pos + MAX_LOOKAHEAD_SAMPLES - la) % MAX_LOOKAHEAD_SAMPLES;
        let out = self.delay_l[read_idx];
        self.delay_l[self.delay_pos] = x;
        self.delay_pos = (self.delay_pos + 1) % MAX_LOOKAHEAD_SAMPLES;
        out
    }

    fn push_delay_stereo(&mut self, xl: f32, xr: f32) -> (f32, f32) {
        let la = self.config.lookahead_samples;
        if la == 0 {
            return (xl, xr);
        }
        let read_idx = (self.delay_pos + MAX_LOOKAHEAD_SAMPLES - la) % MAX_LOOKAHEAD_SAMPLES;
        let out_l = self.delay_l[read_idx];
        let out_r = self.delay_r[read_idx];
        self.delay_l[self.delay_pos] = xl;
        self.delay_r[self.delay_pos] = xr;
        self.delay_pos = (self.delay_pos + 1) % MAX_LOOKAHEAD_SAMPLES;
        (out_l, out_r)
    }
}

fn initial_gain_for(cfg: &NoiseGateConfig, coeffs: &DerivedCoeffs) -> f32 {
    match cfg.mode {
        GateMode::Gate | GateMode::Expander => coeffs.range_lin,
        GateMode::Duck => {
            if cfg.invert_duck_polarity {
                coeffs.range_lin
            } else {
                1.0
            }
        }
    }
}

fn update_detector(
    ch: &mut ChannelEngine,
    sample: f32,
    detector_mode: DetectorMode,
    rms_coeff: f32,
    det_release_coeff: f32,
) -> f32 {
    let mag = abs_f32(sample);
    let level = match detector_mode {
        DetectorMode::Peak => {
            if mag >= ch.env_lin {
                ch.env_lin = mag;
            } else {
                ch.env_lin = det_release_coeff * ch.env_lin + (1.0 - det_release_coeff) * mag;
            }
            ch.env_lin
        }
        DetectorMode::Rms => {
            let sq = mag * mag;
            ch.rms_sq = rms_coeff * ch.rms_sq + (1.0 - rms_coeff) * sq;
            sqrt_f32(ch.rms_sq)
        }
    };
    let db = lin_to_db(level);
    ch.last_detector_db = db;
    db
}

fn step_state_and_gain(
    ch: &mut ChannelEngine,
    det_db: f32,
    cfg: &NoiseGateConfig,
    coeffs: &DerivedCoeffs,
) -> (bool, bool) {
    let mut opened = false;
    let mut closed = false;
    match ch.state {
        GateState::Closed => {
            if det_db >= coeffs.open_threshold_db {
                ch.state = GateState::Attack;
                ch.hold_remaining = coeffs.hold_samples;
                opened = true;
            }
        }
        GateState::Attack => {
            if det_db < coeffs.close_threshold_db {
                if coeffs.hold_samples > 0 {
                    ch.state = GateState::Hold;
                    ch.hold_remaining = coeffs.hold_samples;
                } else {
                    ch.state = GateState::Release;
                }
            }
        }
        GateState::Open => {
            if det_db < coeffs.close_threshold_db {
                if coeffs.hold_samples > 0 {
                    ch.state = GateState::Hold;
                    ch.hold_remaining = coeffs.hold_samples;
                } else {
                    ch.state = GateState::Release;
                }
            }
        }
        GateState::Hold => {
            if det_db >= coeffs.open_threshold_db {
                ch.state = GateState::Open;
                ch.hold_remaining = coeffs.hold_samples;
            } else if ch.hold_remaining > 0 {
                ch.hold_remaining -= 1;
                if ch.hold_remaining == 0 {
                    ch.state = GateState::Release;
                }
            } else {
                ch.state = GateState::Release;
            }
        }
        GateState::Release => {
            if det_db >= coeffs.open_threshold_db {
                ch.state = GateState::Attack;
                ch.hold_remaining = coeffs.hold_samples;
                opened = true;
            }
        }
    }

    let (active_gain, idle_gain) = match cfg.mode {
        GateMode::Gate => (1.0, coeffs.range_lin),
        GateMode::Expander => {
            let under_db = (det_db - coeffs.close_threshold_db).min(0.0);
            let exp_db = (under_db * (cfg.ratio - 1.0)).max(cfg.range_db);
            (1.0, db_to_lin(exp_db))
        }
        GateMode::Duck => {
            if cfg.invert_duck_polarity {
                (1.0, coeffs.range_lin)
            } else {
                (coeffs.range_lin, 1.0)
            }
        }
    };

    let (target_gain, coeff) = match ch.state {
        GateState::Attack => (active_gain, coeffs.attack_coeff),
        GateState::Open | GateState::Hold => (active_gain, coeffs.attack_coeff),
        GateState::Release | GateState::Closed => (idle_gain, coeffs.release_coeff),
    };

    ch.gain_lin = coeff * ch.gain_lin + (1.0 - coeff) * target_gain;
    ch.gain_lin = sanitize_f32(ch.gain_lin).clamp(0.0, 1.0);

    if matches!(ch.state, GateState::Attack) && abs_f32(ch.gain_lin - active_gain) <= STATE_EPS_LIN
    {
        ch.gain_lin = active_gain;
        ch.state = GateState::Open;
    } else if matches!(ch.state, GateState::Release)
        && abs_f32(ch.gain_lin - idle_gain) <= STATE_EPS_LIN
    {
        ch.gain_lin = idle_gain;
        ch.state = GateState::Closed;
        closed = true;
    }

    (opened, closed)
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

fn sanitize_f32(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
}

fn time_coeff_ms(ms: f32, sample_rate: f32) -> f32 {
    let denom = ms * 0.001 * sample_rate;
    if denom <= 1.0e-6 {
        return 0.0;
    }
    exp_f32(-1.0 / denom).clamp(0.0, 0.999_999)
}

fn db_to_lin(db: f32) -> f32 {
    if !db.is_finite() || db <= -120.0 {
        return 0.0;
    }
    if db >= 24.0 {
        return exp_f32(24.0 * (LN_10 * 0.05));
    }
    exp_f32(db * (LN_10 * 0.05))
}

fn lin_to_db(lin: f32) -> f32 {
    let v = abs_f32(sanitize_f32(lin));
    if v <= MIN_LIN_FLOOR {
        return -120.0;
    }
    (20.0 * ln_f32(v) / LN_10).clamp(-120.0, 24.0)
}

fn exp_f32(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let clamped = x.clamp(-80.0, 80.0);
    let kf = clamped * INV_LN_2;
    let k = if kf >= 0.0 {
        (kf + 0.5) as i32
    } else {
        (kf - 0.5) as i32
    };
    let r = clamped - (k as f32) * LN_2;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r3 * r;
    let r5 = r4 * r;
    let er = 1.0 + r + r2 * 0.5 + r3 * (1.0 / 6.0) + r4 * (1.0 / 24.0) + r5 * (1.0 / 120.0);
    scale_pow2(er, k)
}

fn scale_pow2(val: f32, exp: i32) -> f32 {
    let mut out = val;
    if exp > 0 {
        let mut i = 0;
        while i < exp {
            out *= 2.0;
            i += 1;
        }
    } else if exp < 0 {
        let mut i = 0;
        let limit = -exp;
        while i < limit {
            out *= 0.5;
            i += 1;
        }
    }
    out
}

fn ln_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return -120.0;
    }
    let mut m = x;
    let mut k = 0i32;
    while m >= 1.414_213_5 {
        m *= 0.5;
        k += 1;
    }
    while m < 0.707_106_77 {
        m *= 2.0;
        k -= 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut term = t;
    let mut sum = term;
    let mut n = 1;
    while n <= 5 {
        term *= t2;
        sum += term / ((2 * n + 1) as f32);
        n += 1;
    }
    2.0 * sum + (k as f32) * LN_2
}

fn sqrt_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut g = if x > 1.0 { x * 0.5 } else { 1.0 };
    let mut i = 0;
    while i < 10 {
        g = 0.5 * (g + x / g);
        i += 1;
    }
    g
}

#[cfg(test)]
mod tests;
