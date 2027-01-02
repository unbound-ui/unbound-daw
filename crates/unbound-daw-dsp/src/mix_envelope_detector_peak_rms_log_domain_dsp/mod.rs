#![cfg_attr(not(test), no_std)]

use core::fmt;

const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const INV_LN_10: f64 = 1.0 / LN_10;
const INV_LN_2: f64 = 1.0 / LN_2;
const SQRT_2: f64 = core::f64::consts::SQRT_2;
const FRAC_1_SQRT_2: f64 = core::f64::consts::FRAC_1_SQRT_2;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_ATTACK_MS: f64 = 0.01;
const MAX_ATTACK_MS: f64 = 500.0;
const MIN_RELEASE_MS: f64 = 1.0;
const MAX_RELEASE_MS: f64 = 5_000.0;
const MIN_RMS_WINDOW_MS: f64 = 0.5;
const MAX_RMS_WINDOW_MS: f64 = 2_000.0;
const MIN_HOLD_MS: f64 = 0.0;
const MAX_HOLD_MS: f64 = 500.0;
const MIN_FLOOR_DB: f64 = -160.0;
const MAX_FLOOR_DB: f64 = -24.0;
const MIN_CREST_SMOOTH_MS: f64 = 5.0;
const MAX_CREST_SMOOTH_MS: f64 = 500.0;
const DC_BLOCK_HZ: f64 = 5.0;
const PROGRAM_CREST_REF_DB: f64 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvelopeDetectorError {
    InvalidSampleRate,
    InvalidAttackTime,
    InvalidReleaseTime,
    InvalidRmsWindow,
    InvalidHoldTime,
    InvalidPeakRmsBlend,
    InvalidFloorDb,
    InvalidAutoReleaseStrength,
    InvalidStereoLink,
    InvalidCrestSmoothing,
    BufferLengthMismatch,
}

impl EnvelopeDetectorError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 至 384000 Hz 之间且为有限值",
            Self::InvalidAttackTime => "起音时间无效，必须在 0.01 ms 至 500.0 ms 之间且为有限值",
            Self::InvalidReleaseTime => "释放时间无效，必须在 1.0 ms 至 5000.0 ms 之间且为有限值",
            Self::InvalidRmsWindow => "均方根窗口无效，必须在 0.5 ms 至 2000.0 ms 之间且为有限值",
            Self::InvalidHoldTime => "保持时间无效，必须在 0.0 ms 至 500.0 ms 之间且为有限值",
            Self::InvalidPeakRmsBlend => "峰值与均方根混合比例无效，必须在 0.0 至 1.0 之间",
            Self::InvalidFloorDb => "检波底噪门限无效，必须在 -160.0 dB 至 -24.0 dB 之间",
            Self::InvalidAutoReleaseStrength => "自适应释放强度无效，必须在 0.0 至 1.0 之间",
            Self::InvalidStereoLink => "立体声联动系数无效，必须在 0.0 至 1.0 之间",
            Self::InvalidCrestSmoothing => "波峰因数平滑时间无效，必须在 5.0 ms 至 500.0 ms 之间",
            Self::BufferLengthMismatch => "输入与输出缓冲区长度不一致",
        }
    }
}

impl fmt::Display for EnvelopeDetectorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DetectionMode {
    Peak,
    Rms,
    #[default]
    HybridBlend,
    DualStage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BallisticsTopology {
    #[default]
    Decoupled,
    Branching,
    ProgramDependent,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DetectorConfig {
    pub sample_rate_hz: f64,
    pub mode: DetectionMode,
    pub topology: BallisticsTopology,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub rms_window_ms: f64,
    pub hold_ms: f64,
    pub peak_rms_blend: f64,
    pub floor_db: f64,
    pub auto_release_strength: f64,
    pub stereo_link: f64,
    pub dc_block_enabled: bool,
    pub crest_smoothing_ms: f64,
}

impl Default for DetectorConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            mode: DetectionMode::HybridBlend,
            topology: BallisticsTopology::Decoupled,
            attack_ms: 5.0,
            release_ms: 120.0,
            rms_window_ms: 25.0,
            hold_ms: 0.0,
            peak_rms_blend: 0.5,
            floor_db: -120.0,
            auto_release_strength: 0.5,
            stereo_link: 1.0,
            dc_block_enabled: false,
            crest_smoothing_ms: 80.0,
        }
    }
}

impl DetectorConfig {
    pub fn validate(&self) -> Result<(), EnvelopeDetectorError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(EnvelopeDetectorError::InvalidSampleRate);
        }
        if !self.attack_ms.is_finite()
            || self.attack_ms < MIN_ATTACK_MS
            || self.attack_ms > MAX_ATTACK_MS
        {
            return Err(EnvelopeDetectorError::InvalidAttackTime);
        }
        if !self.release_ms.is_finite()
            || self.release_ms < MIN_RELEASE_MS
            || self.release_ms > MAX_RELEASE_MS
        {
            return Err(EnvelopeDetectorError::InvalidReleaseTime);
        }
        if !self.rms_window_ms.is_finite()
            || self.rms_window_ms < MIN_RMS_WINDOW_MS
            || self.rms_window_ms > MAX_RMS_WINDOW_MS
        {
            return Err(EnvelopeDetectorError::InvalidRmsWindow);
        }
        if !self.hold_ms.is_finite() || self.hold_ms < MIN_HOLD_MS || self.hold_ms > MAX_HOLD_MS {
            return Err(EnvelopeDetectorError::InvalidHoldTime);
        }
        if !self.peak_rms_blend.is_finite()
            || self.peak_rms_blend < 0.0
            || self.peak_rms_blend > 1.0
        {
            return Err(EnvelopeDetectorError::InvalidPeakRmsBlend);
        }
        if !self.floor_db.is_finite()
            || self.floor_db < MIN_FLOOR_DB
            || self.floor_db > MAX_FLOOR_DB
        {
            return Err(EnvelopeDetectorError::InvalidFloorDb);
        }
        if !self.auto_release_strength.is_finite()
            || self.auto_release_strength < 0.0
            || self.auto_release_strength > 1.0
        {
            return Err(EnvelopeDetectorError::InvalidAutoReleaseStrength);
        }
        if !self.stereo_link.is_finite() || self.stereo_link < 0.0 || self.stereo_link > 1.0 {
            return Err(EnvelopeDetectorError::InvalidStereoLink);
        }
        if !self.crest_smoothing_ms.is_finite()
            || self.crest_smoothing_ms < MIN_CREST_SMOOTH_MS
            || self.crest_smoothing_ms > MAX_CREST_SMOOTH_MS
        {
            return Err(EnvelopeDetectorError::InvalidCrestSmoothing);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DetectorTelemetry {
    pub peak_db: f64,
    pub rms_db: f64,
    pub envelope_db: f64,
    pub envelope_linear: f64,
    pub crest_factor_db: f64,
    pub dynamic_release_ms: f64,
    pub is_holding: bool,
    pub non_finite_sanitized_count: u64,
    pub processed_frames: u64,
}

#[derive(Debug, Clone, Copy)]
struct DcBlocker {
    r: f64,
    x_prev: f64,
    y_prev: f64,
}

impl DcBlocker {
    fn new(sample_rate_hz: f64) -> Self {
        let omega = 2.0 * core::f64::consts::PI * DC_BLOCK_HZ / sample_rate_hz;
        let r = clamp_f64(1.0 - omega, 0.9, 0.9999);
        Self {
            r,
            x_prev: 0.0,
            y_prev: 0.0,
        }
    }

    fn reset(&mut self) {
        self.x_prev = 0.0;
        self.y_prev = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let y = input - self.x_prev + self.r * self.y_prev;
        self.x_prev = input;
        self.y_prev = y;
        if y.is_finite() { y } else { 0.0 }
    }
}

#[derive(Debug, Clone, Copy)]
struct ChannelState {
    dc: DcBlocker,
    rms_energy: f64,
    peak_db: f64,
    branch_attack_db: f64,
    branch_release_db: f64,
    env_db: f64,
    crest_db: f64,
    hold_counter: u64,
    dynamic_release_ms: f64,
}

impl ChannelState {
    fn new(sample_rate_hz: f64, floor_db: f64, release_ms: f64) -> Self {
        Self {
            dc: DcBlocker::new(sample_rate_hz),
            rms_energy: 0.0,
            peak_db: floor_db,
            branch_attack_db: floor_db,
            branch_release_db: floor_db,
            env_db: floor_db,
            crest_db: 0.0,
            hold_counter: 0,
            dynamic_release_ms: release_ms,
        }
    }

    fn reset(&mut self, floor_db: f64, release_ms: f64) {
        self.dc.reset();
        self.rms_energy = 0.0;
        self.peak_db = floor_db;
        self.branch_attack_db = floor_db;
        self.branch_release_db = floor_db;
        self.env_db = floor_db;
        self.crest_db = 0.0;
        self.hold_counter = 0;
        self.dynamic_release_ms = release_ms;
    }
}

#[derive(Debug, Clone, Copy)]
struct DetectorCoeffs {
    attack_coeff: f64,
    release_coeff: f64,
    rms_coeff: f64,
    crest_coeff: f64,
    hold_samples: u64,
    floor_linear: f64,
    floor_energy: f64,
}

impl DetectorCoeffs {
    fn from_config(config: &DetectorConfig) -> Self {
        let sr = config.sample_rate_hz;
        let attack_coeff = time_ms_to_coeff(config.attack_ms, sr);
        let release_coeff = time_ms_to_coeff(config.release_ms, sr);
        let rms_coeff = time_ms_to_coeff(config.rms_window_ms, sr);
        let crest_coeff = time_ms_to_coeff(config.crest_smoothing_ms, sr);
        let hold_f = config.hold_ms * 0.001 * sr;
        let hold_samples = if hold_f > 0.0 && hold_f.is_finite() {
            (hold_f + 0.5) as u64
        } else {
            0
        };
        let floor_linear = db_to_linear(config.floor_db);
        let floor_energy = floor_linear * floor_linear;
        Self {
            attack_coeff,
            release_coeff,
            rms_coeff,
            crest_coeff,
            hold_samples,
            floor_linear,
            floor_energy,
        }
    }
}

#[derive(Debug, Clone)]
pub struct LogDomainEnvelopeDetector {
    config: DetectorConfig,
    coeffs: DetectorCoeffs,
    left: ChannelState,
    right: ChannelState,
    non_finite_sanitized_count: u64,
    processed_frames: u64,
}

impl LogDomainEnvelopeDetector {
    pub fn new(config: DetectorConfig) -> Result<Self, EnvelopeDetectorError> {
        config.validate()?;
        let coeffs = DetectorCoeffs::from_config(&config);
        let left = ChannelState::new(config.sample_rate_hz, config.floor_db, config.release_ms);
        let right = ChannelState::new(config.sample_rate_hz, config.floor_db, config.release_ms);
        Ok(Self {
            config,
            coeffs,
            left,
            right,
            non_finite_sanitized_count: 0,
            processed_frames: 0,
        })
    }

    pub fn set_config(&mut self, config: DetectorConfig) -> Result<(), EnvelopeDetectorError> {
        config.validate()?;
        self.coeffs = DetectorCoeffs::from_config(&config);
        self.left.dc = DcBlocker::new(config.sample_rate_hz);
        self.right.dc = DcBlocker::new(config.sample_rate_hz);
        if self.left.env_db < config.floor_db {
            self.left.env_db = config.floor_db;
        }
        if self.right.env_db < config.floor_db {
            self.right.env_db = config.floor_db;
        }
        if self.left.peak_db < config.floor_db {
            self.left.peak_db = config.floor_db;
        }
        if self.right.peak_db < config.floor_db {
            self.right.peak_db = config.floor_db;
        }
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left
            .reset(self.config.floor_db, self.config.release_ms);
        self.right
            .reset(self.config.floor_db, self.config.release_ms);
        self.non_finite_sanitized_count = 0;
        self.processed_frames = 0;
    }

    pub fn config(&self) -> &DetectorConfig {
        &self.config
    }

    pub fn current_envelope_db(&self) -> f64 {
        self.left.env_db
    }

    pub fn current_crest_factor_db(&self) -> f64 {
        self.left.crest_db
    }

    pub fn telemetry(&self) -> DetectorTelemetry {
        let rms_db = energy_to_db(
            self.left.rms_energy,
            self.config.floor_db,
            self.coeffs.floor_energy,
        );
        let env_db = self.left.env_db;
        let env_lin = if env_db <= self.config.floor_db {
            0.0
        } else {
            db_to_linear(env_db)
        };
        DetectorTelemetry {
            peak_db: self.left.peak_db,
            rms_db,
            envelope_db: env_db,
            envelope_linear: env_lin,
            crest_factor_db: self.left.crest_db,
            dynamic_release_ms: self.left.dynamic_release_ms,
            is_holding: self.left.hold_counter > 0,
            non_finite_sanitized_count: self.non_finite_sanitized_count,
            processed_frames: self.processed_frames,
        }
    }

    pub fn process_sample(&mut self, sample: f64) -> f64 {
        let clean = self.sanitize_sample(sample);
        let shaped = if self.config.dc_block_enabled {
            self.left.dc.process(clean)
        } else {
            clean
        };
        let env = self.step_channel_left(shaped);
        self.processed_frames = self.processed_frames.saturating_add(1);
        env
    }

    pub fn process_sample_linear(&mut self, sample: f64) -> f64 {
        let db = self.process_sample(sample);
        if db <= self.config.floor_db {
            0.0
        } else {
            db_to_linear(db)
        }
    }

    pub fn process_stereo_frame(&mut self, left: f64, right: f64) -> (f64, f64) {
        let clean_l = self.sanitize_sample(left);
        let clean_r = self.sanitize_sample(right);
        let shaped_l = if self.config.dc_block_enabled {
            self.left.dc.process(clean_l)
        } else {
            clean_l
        };
        let shaped_r = if self.config.dc_block_enabled {
            self.right.dc.process(clean_r)
        } else {
            clean_r
        };

        let link = self.config.stereo_link;
        let abs_l = abs_f64(shaped_l);
        let abs_r = abs_f64(shaped_r);
        let sq_l = shaped_l * shaped_l;
        let sq_r = shaped_r * shaped_r;

        let max_abs = max_f64(abs_l, abs_r);
        let avg_sq = 0.5 * (sq_l + sq_r);

        let eff_abs_l = abs_l + link * (max_abs - abs_l);
        let eff_abs_r = abs_r + link * (max_abs - abs_r);
        let eff_sq_l = sq_l + link * (avg_sq - sq_l);
        let eff_sq_r = sq_r + link * (avg_sq - sq_r);

        let out_l = advance_channel(
            &mut self.left,
            &self.config,
            &self.coeffs,
            eff_abs_l,
            eff_sq_l,
        );
        let out_r = advance_channel(
            &mut self.right,
            &self.config,
            &self.coeffs,
            eff_abs_r,
            eff_sq_r,
        );
        self.processed_frames = self.processed_frames.saturating_add(1);
        (out_l, out_r)
    }

    pub fn process_block_db(
        &mut self,
        input: &[f64],
        output_db: &mut [f64],
    ) -> Result<(), EnvelopeDetectorError> {
        if input.len() != output_db.len() {
            return Err(EnvelopeDetectorError::BufferLengthMismatch);
        }
        for (sample, out) in input.iter().zip(output_db.iter_mut()) {
            *out = self.process_sample(*sample);
        }
        Ok(())
    }

    pub fn process_block_linear(
        &mut self,
        input: &[f64],
        output_linear: &mut [f64],
    ) -> Result<(), EnvelopeDetectorError> {
        if input.len() != output_linear.len() {
            return Err(EnvelopeDetectorError::BufferLengthMismatch);
        }
        for (sample, out) in input.iter().zip(output_linear.iter_mut()) {
            *out = self.process_sample_linear(*sample);
        }
        Ok(())
    }

    pub fn process_stereo_block_db(
        &mut self,
        left_in: &[f64],
        right_in: &[f64],
        left_out_db: &mut [f64],
        right_out_db: &mut [f64],
    ) -> Result<(), EnvelopeDetectorError> {
        let len = left_in.len();
        if right_in.len() != len || left_out_db.len() != len || right_out_db.len() != len {
            return Err(EnvelopeDetectorError::BufferLengthMismatch);
        }
        for i in 0..len {
            let (l_db, r_db) = self.process_stereo_frame(left_in[i], right_in[i]);
            left_out_db[i] = l_db;
            right_out_db[i] = r_db;
        }
        Ok(())
    }

    pub fn process_block_f32_db(
        &mut self,
        input: &[f32],
        output_db: &mut [f32],
    ) -> Result<(), EnvelopeDetectorError> {
        if input.len() != output_db.len() {
            return Err(EnvelopeDetectorError::BufferLengthMismatch);
        }
        for (sample, out) in input.iter().zip(output_db.iter_mut()) {
            *out = self.process_sample(f64::from(*sample)) as f32;
        }
        Ok(())
    }

    fn sanitize_sample(&mut self, sample: f64) -> f64 {
        if sample.is_finite() {
            sample
        } else {
            self.non_finite_sanitized_count = self.non_finite_sanitized_count.saturating_add(1);
            0.0
        }
    }

    fn step_channel_left(&mut self, shaped: f64) -> f64 {
        let abs_s = abs_f64(shaped);
        let sq_s = shaped * shaped;
        advance_channel(&mut self.left, &self.config, &self.coeffs, abs_s, sq_s)
    }
}

fn advance_channel(
    state: &mut ChannelState,
    config: &DetectorConfig,
    coeffs: &DetectorCoeffs,
    abs_sample: f64,
    sq_sample: f64,
) -> f64 {
    let floor_db = config.floor_db;

    let raw_peak_db = linear_to_db(abs_sample, floor_db, coeffs.floor_linear);
    state.rms_energy = coeffs.rms_coeff * state.rms_energy + (1.0 - coeffs.rms_coeff) * sq_sample;
    if !state.rms_energy.is_finite() || state.rms_energy < 0.0 {
        state.rms_energy = 0.0;
    }
    let raw_rms_db = energy_to_db(state.rms_energy, floor_db, coeffs.floor_energy);

    if raw_peak_db >= state.peak_db {
        state.peak_db = raw_peak_db;
    } else {
        state.peak_db =
            coeffs.release_coeff * state.peak_db + (1.0 - coeffs.release_coeff) * raw_peak_db;
    }

    let inst_crest = max_f64(0.0, state.peak_db - raw_rms_db);
    state.crest_db = coeffs.crest_coeff * state.crest_db + (1.0 - coeffs.crest_coeff) * inst_crest;
    if !state.crest_db.is_finite() || state.crest_db < 0.0 {
        state.crest_db = 0.0;
    }

    let dyn_release_ms = compute_dynamic_release_ms(
        config.release_ms,
        state.crest_db,
        config.auto_release_strength,
    );
    state.dynamic_release_ms = dyn_release_ms;

    let rel_coeff = match config.topology {
        BallisticsTopology::ProgramDependent => {
            time_ms_to_coeff(dyn_release_ms, config.sample_rate_hz)
        }
        BallisticsTopology::Decoupled | BallisticsTopology::Branching => coeffs.release_coeff,
    };

    let target_db = match config.mode {
        DetectionMode::Peak => raw_peak_db,
        DetectionMode::Rms => raw_rms_db,
        DetectionMode::HybridBlend => {
            raw_rms_db + config.peak_rms_blend * (raw_peak_db - raw_rms_db)
        }
        DetectionMode::DualStage => {
            let blended = raw_rms_db + config.peak_rms_blend * (state.peak_db - raw_rms_db);
            max_f64(raw_rms_db, blended)
        }
    };

    let next_env = match config.topology {
        BallisticsTopology::Branching => {
            if target_db > state.branch_release_db {
                state.hold_counter = coeffs.hold_samples;
            }
            if target_db >= state.branch_attack_db {
                state.branch_attack_db = coeffs.attack_coeff * state.branch_attack_db
                    + (1.0 - coeffs.attack_coeff) * target_db;
            } else {
                state.branch_attack_db =
                    rel_coeff * state.branch_attack_db + (1.0 - rel_coeff) * target_db;
            }
            if target_db >= state.branch_release_db {
                state.branch_release_db = target_db;
            } else if state.hold_counter > 0 {
                state.hold_counter = state.hold_counter.saturating_sub(1);
            } else {
                state.branch_release_db =
                    rel_coeff * state.branch_release_db + (1.0 - rel_coeff) * target_db;
            }
            max_f64(
                floor_db,
                max_f64(state.branch_attack_db, state.branch_release_db),
            )
        }
        BallisticsTopology::Decoupled | BallisticsTopology::ProgramDependent => {
            if target_db >= state.env_db {
                state.hold_counter = coeffs.hold_samples;
                coeffs.attack_coeff * state.env_db + (1.0 - coeffs.attack_coeff) * target_db
            } else if state.hold_counter > 0 {
                state.hold_counter = state.hold_counter.saturating_sub(1);
                state.env_db
            } else {
                rel_coeff * state.env_db + (1.0 - rel_coeff) * target_db
            }
        }
    };

    state.env_db = if next_env.is_finite() {
        max_f64(floor_db, next_env)
    } else {
        floor_db
    };
    state.env_db
}

fn compute_dynamic_release_ms(base_release_ms: f64, crest_db: f64, strength: f64) -> f64 {
    if strength <= 0.0 {
        return base_release_ms;
    }
    let ratio = clamp_f64(crest_db / PROGRAM_CREST_REF_DB, 0.0, 2.0);
    let speed_factor = 1.0 + strength * ratio * 2.5;
    clamp_f64(
        base_release_ms / speed_factor,
        MIN_RELEASE_MS,
        MAX_RELEASE_MS,
    )
}

fn time_ms_to_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    let tau_samples = time_ms * 0.001 * sample_rate_hz;
    if tau_samples <= 0.0 || !tau_samples.is_finite() {
        return 0.0;
    }
    clamp_f64(exp_f64(-1.0 / tau_samples), 0.0, 0.999_999_9)
}

pub fn linear_to_db(linear: f64, floor_db: f64, floor_linear: f64) -> f64 {
    let v = abs_f64(linear);
    if !v.is_finite() || v <= floor_linear {
        return floor_db;
    }
    let db = 20.0 * ln_f64(v) * INV_LN_10;
    if db.is_finite() {
        max_f64(floor_db, db)
    } else {
        floor_db
    }
}

pub fn energy_to_db(energy: f64, floor_db: f64, floor_energy: f64) -> f64 {
    if !energy.is_finite() || energy <= floor_energy {
        return floor_db;
    }
    let db = 10.0 * ln_f64(energy) * INV_LN_10;
    if db.is_finite() {
        max_f64(floor_db, db)
    } else {
        floor_db
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 0.0;
    }
    exp_f64(db * LN_10 * 0.05)
}

pub fn abs_f64(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & 0x7fff_ffff_ffff_ffff)
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

pub fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return f64::NEG_INFINITY;
    }
    if x == 1.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let exp_bits = ((bits >> 52) & 0x7ff) as i64;
    let mut frac_bits = bits & 0x000f_ffff_ffff_ffff;
    let mut exp: i64 = exp_bits - 1023;

    if exp_bits == 0 {
        let shift = frac_bits.leading_zeros() as i64 - 11;
        frac_bits <<= shift as u32;
        frac_bits &= 0x000f_ffff_ffff_ffff;
        exp -= shift - 1;
    }

    let mut m = f64::from_bits(0x3ff0_0000_0000_0000 | frac_bits);
    if m > SQRT_2 {
        m *= 0.5;
        exp += 1;
    } else if m < FRAC_1_SQRT_2 {
        m *= 2.0;
        exp -= 1;
    }

    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut term = y;
    let mut sum = term;
    let mut n = 3.0;
    while n <= 23.0 {
        term *= y2;
        sum += term / n;
        n += 2.0;
    }
    2.0 * sum + (exp as f64) * LN_2
}

pub fn exp_f64(x: f64) -> f64 {
    if x.is_nan() {
        return 0.0;
    }
    if x > 709.0 {
        return f64::from_bits(0x7fef_ffff_ffff_ffff);
    }
    if x < -745.0 {
        return 0.0;
    }
    let kf = x * INV_LN_2;
    let k = if kf >= 0.0 {
        (kf + 0.5) as i64
    } else {
        (kf - 0.5) as i64
    };
    let r = x - (k as f64) * LN_2;

    let mut term = 1.0;
    let mut sum = 1.0;
    let mut i = 1.0;
    while i <= 14.0 {
        term *= r / i;
        sum += term;
        i += 1.0;
    }

    if k > -1022 && k < 1024 {
        let pow2 = f64::from_bits(((k + 1023) as u64) << 52);
        sum * pow2
    } else {
        let mut res = sum;
        let mut rem = k;
        while rem <= -1022 {
            res *= f64::from_bits(1u64 << 52);
            rem += 1022;
        }
        if rem != 0 {
            res *= f64::from_bits(((rem + 1023) as u64) << 52);
        }
        res
    }
}

pub fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut r = f64::from_bits((x.to_bits() >> 1) + 0x1ff8_0000_0000_0000);
    r = 0.5 * (r + x / r);
    r = 0.5 * (r + x / r);
    r = 0.5 * (r + x / r);
    r = 0.5 * (r + x / r);
    r = 0.5 * (r + x / r);
    r
}

#[cfg(test)]
mod tests;
