#![cfg_attr(not(test), no_std)]

use core::fmt;

#[cfg(test)]
mod tests;

const MAX_DYNAMIC_EQ_BANDS: usize = 4;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_FREQ_HZ: f64 = 20.0;
const MAX_NYQUIST_RATIO: f64 = 0.45;
const MIN_Q_FACTOR: f64 = 0.1;
const MAX_Q_FACTOR: f64 = 24.0;
const MIN_THRESHOLD_DB: f64 = -96.0;
const MAX_THRESHOLD_DB: f64 = 12.0;
const MIN_RATIO: f64 = 1.0;
const MAX_RATIO: f64 = 20.0;
const MIN_KNEE_DB: f64 = 0.0;
const MAX_KNEE_DB: f64 = 36.0;
const MIN_ATTACK_MS: f64 = 0.05;
const MAX_ATTACK_MS: f64 = 500.0;
const MIN_RELEASE_MS: f64 = 1.0;
const MAX_RELEASE_MS: f64 = 5_000.0;
const MIN_GAIN_DB: f64 = -24.0;
const MAX_GAIN_DB: f64 = 24.0;
const MAX_CONTROL_INTERVAL: usize = 64;
const MAX_SMOOTH_MS: f64 = 100.0;
const RMS_WINDOW_MS: f64 = 10.0;
const NOISE_FLOOR_LINEAR: f64 = 1.0e-12;
const NOISE_FLOOR_DB: f64 = -240.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-30;
const TWO_PI: f64 = 6.283_185_307_179_586;
const PI: f64 = 3.141_592_653_589_793;
const HALF_PI: f64 = 1.570_796_326_794_896_6;
const LN_2: f64 = 0.693_147_180_559_945_3;
const LN_10: f64 = 2.302_585_092_994_046;
const INV_LN_2: f64 = 1.442_695_040_888_963_4;

pub fn max_band_count() -> usize {
    MAX_DYNAMIC_EQ_BANDS
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicEqError {
    InvalidSampleRate,
    InvalidCenterFrequency,
    InvalidSidechainFrequency,
    InvalidQFactor,
    InvalidSidechainQFactor,
    InvalidThreshold,
    InvalidLowerThreshold,
    InvalidRatio,
    InvalidKneeWidth,
    InvalidAttackTime,
    InvalidReleaseTime,
    InvalidDynamicRange,
    InvalidStaticGain,
    InvalidControlInterval,
    InvalidSmoothingTime,
    InvalidBandCount,
    InvalidBandIndex,
    SidechainLengthMismatch,
}

impl DynamicEqError {
    pub fn message(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限数值且位于八千至三十八万四千赫兹之间",
            Self::InvalidCenterFrequency => {
                "中心频率必须为有限数值且位于二十赫兹与奈奎斯特安全上限之间"
            }
            Self::InvalidSidechainFrequency => {
                "侧链带通频率必须为有限数值且位于二十赫兹与奈奎斯特安全上限之间"
            }
            Self::InvalidQFactor => "滤波器品质因数必须为有限数值且位于零点一至二十四之间",
            Self::InvalidSidechainQFactor => {
                "侧链带通品质因数必须为有限数值且位于零点一至二十四之间"
            }
            Self::InvalidThreshold => "动态触发阈值必须为有限数值且位于负九十六至正十二分贝之间",
            Self::InvalidLowerThreshold => "双向扩展下阈值必须为有限数值且不高于触发阈值",
            Self::InvalidRatio => "动态压缩扩展比率必须为有限数值且位于一至二十之间",
            Self::InvalidKneeWidth => "软拐点宽度必须为有限数值且位于零至三十六分贝之间",
            Self::InvalidAttackTime => "起音时间必须为有限数值且位于零点零五至五百毫秒之间",
            Self::InvalidReleaseTime => "释音时间必须为有限数值且位于一至五千毫秒之间",
            Self::InvalidDynamicRange => {
                "双向动态增益限幅范围不合法，下限须不大于零且上限须不小于零"
            }
            Self::InvalidStaticGain => "静态基准增益必须为有限数值且位于负二十四至正二十四分贝之间",
            Self::InvalidControlInterval => "控制率更新间隔必须位于一至六十四采样之间",
            Self::InvalidSmoothingTime => "系数平滑时间必须为有限数值且位于零至一百毫秒之间",
            Self::InvalidBandCount => "多频段串联数量必须位于一至四段之间",
            Self::InvalidBandIndex => "目标频段索引超出当前已启用频段范围",
            Self::SidechainLengthMismatch => "外部侧链缓冲区长度与主音频缓冲区长度不一致",
        }
    }
}

impl fmt::Display for DynamicEqError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterShape {
    Peaking,
    LowShelf,
    HighShelf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidechainSource {
    Internal,
    External,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectorMode {
    Peak,
    Rms,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicMode {
    CompressCut,
    ExpandBoost,
    Bidirectional,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoeffUpdateRate {
    PerSample,
    ControlRate(usize),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicEqBandConfig {
    pub enabled: bool,
    pub shape: FilterShape,
    pub center_freq_hz: f64,
    pub q: f64,
    pub static_gain_db: f64,
    pub sidechain_source: SidechainSource,
    pub sidechain_filter_enabled: bool,
    pub sidechain_freq_hz: f64,
    pub sidechain_q: f64,
    pub detector_mode: DetectorMode,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub dynamic_mode: DynamicMode,
    pub threshold_db: f64,
    pub lower_threshold_db: f64,
    pub noise_floor_db: f64,
    pub ratio: f64,
    pub knee_db: f64,
    pub min_dynamic_gain_db: f64,
    pub max_dynamic_gain_db: f64,
    pub update_rate: CoeffUpdateRate,
    pub coeff_smooth_ms: f64,
}

impl DynamicEqBandConfig {
    pub fn new_peaking(center_freq_hz: f64, q: f64, threshold_db: f64) -> Self {
        Self {
            enabled: true,
            shape: FilterShape::Peaking,
            center_freq_hz,
            q,
            static_gain_db: 0.0,
            sidechain_source: SidechainSource::Internal,
            sidechain_filter_enabled: true,
            sidechain_freq_hz: center_freq_hz,
            sidechain_q: q,
            detector_mode: DetectorMode::Rms,
            attack_ms: 10.0,
            release_ms: 80.0,
            dynamic_mode: DynamicMode::CompressCut,
            threshold_db,
            lower_threshold_db: threshold_db - 18.0,
            noise_floor_db: -80.0,
            ratio: 4.0,
            knee_db: 6.0,
            min_dynamic_gain_db: -12.0,
            max_dynamic_gain_db: 12.0,
            update_rate: CoeffUpdateRate::PerSample,
            coeff_smooth_ms: 2.0,
        }
    }

    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), DynamicEqError> {
        validate_sample_rate(sample_rate_hz)?;
        let nyquist_limit = sample_rate_hz * MAX_NYQUIST_RATIO;
        if !self.center_freq_hz.is_finite()
            || self.center_freq_hz < MIN_FREQ_HZ
            || self.center_freq_hz > nyquist_limit
        {
            return Err(DynamicEqError::InvalidCenterFrequency);
        }
        if !self.sidechain_freq_hz.is_finite()
            || self.sidechain_freq_hz < MIN_FREQ_HZ
            || self.sidechain_freq_hz > nyquist_limit
        {
            return Err(DynamicEqError::InvalidSidechainFrequency);
        }
        if !self.q.is_finite() || self.q < MIN_Q_FACTOR || self.q > MAX_Q_FACTOR {
            return Err(DynamicEqError::InvalidQFactor);
        }
        if !self.sidechain_q.is_finite()
            || self.sidechain_q < MIN_Q_FACTOR
            || self.sidechain_q > MAX_Q_FACTOR
        {
            return Err(DynamicEqError::InvalidSidechainQFactor);
        }
        if !self.static_gain_db.is_finite()
            || self.static_gain_db < MIN_GAIN_DB
            || self.static_gain_db > MAX_GAIN_DB
        {
            return Err(DynamicEqError::InvalidStaticGain);
        }
        if !self.threshold_db.is_finite()
            || self.threshold_db < MIN_THRESHOLD_DB
            || self.threshold_db > MAX_THRESHOLD_DB
        {
            return Err(DynamicEqError::InvalidThreshold);
        }
        if !self.lower_threshold_db.is_finite()
            || self.lower_threshold_db < MIN_THRESHOLD_DB
            || self.lower_threshold_db > self.threshold_db
        {
            return Err(DynamicEqError::InvalidLowerThreshold);
        }
        if !self.noise_floor_db.is_finite()
            || self.noise_floor_db < NOISE_FLOOR_DB
            || self.noise_floor_db > MAX_THRESHOLD_DB
        {
            return Err(DynamicEqError::InvalidLowerThreshold);
        }
        if !self.ratio.is_finite() || self.ratio < MIN_RATIO || self.ratio > MAX_RATIO {
            return Err(DynamicEqError::InvalidRatio);
        }
        if !self.knee_db.is_finite() || self.knee_db < MIN_KNEE_DB || self.knee_db > MAX_KNEE_DB {
            return Err(DynamicEqError::InvalidKneeWidth);
        }
        if !self.attack_ms.is_finite()
            || self.attack_ms < MIN_ATTACK_MS
            || self.attack_ms > MAX_ATTACK_MS
        {
            return Err(DynamicEqError::InvalidAttackTime);
        }
        if !self.release_ms.is_finite()
            || self.release_ms < MIN_RELEASE_MS
            || self.release_ms > MAX_RELEASE_MS
        {
            return Err(DynamicEqError::InvalidReleaseTime);
        }
        if !self.min_dynamic_gain_db.is_finite()
            || !self.max_dynamic_gain_db.is_finite()
            || self.min_dynamic_gain_db < MIN_GAIN_DB
            || self.min_dynamic_gain_db > 0.0
            || self.max_dynamic_gain_db < 0.0
            || self.max_dynamic_gain_db > MAX_GAIN_DB
        {
            return Err(DynamicEqError::InvalidDynamicRange);
        }
        let interval = match self.update_rate {
            CoeffUpdateRate::PerSample => 1,
            CoeffUpdateRate::ControlRate(step) => step,
        };
        if interval == 0 || interval > MAX_CONTROL_INTERVAL {
            return Err(DynamicEqError::InvalidControlInterval);
        }
        if !self.coeff_smooth_ms.is_finite()
            || self.coeff_smooth_ms < 0.0
            || self.coeff_smooth_ms > MAX_SMOOTH_MS
        {
            return Err(DynamicEqError::InvalidSmoothingTime);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandMeterReading {
    pub detector_level_db: f32,
    pub dynamic_gain_db: f32,
    pub total_gain_db: f32,
    pub active: bool,
}

impl BandMeterReading {
    const fn silent() -> Self {
        Self {
            detector_level_db: -120.0,
            dynamic_gain_db: 0.0,
            total_gain_db: 0.0,
            active: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChainMeterSnapshot {
    pub band_count: usize,
    pub bands: [BandMeterReading; MAX_DYNAMIC_EQ_BANDS],
    pub peak_gain_reduction_db: f32,
    pub peak_gain_boost_db: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    const fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    fn lerp_toward(&mut self, target: Self, alpha: f64) {
        self.b0 += (target.b0 - self.b0) * alpha;
        self.b1 += (target.b1 - self.b1) * alpha;
        self.b2 += (target.b2 - self.b2) * alpha;
        self.a1 += (target.a1 - self.a1) * alpha;
        self.a2 += (target.a2 - self.a2) * alpha;
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    const fn zero() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, x: f64, c: BiquadCoeffs) -> f64 {
        let y = c.b0 * x + self.z1;
        let next_z1 = c.b1 * x - c.a1 * y + self.z2;
        let next_z2 = c.b2 * x - c.a2 * y;
        self.z1 = flush_denormal(next_z1);
        self.z2 = flush_denormal(next_z2);
        y
    }
}

#[derive(Debug, Clone, Copy)]
struct EnvelopeFollower {
    mode: DetectorMode,
    attack_coeff: f64,
    release_coeff: f64,
    rms_avg_coeff: f64,
    rms_sq_state: f64,
    state: f64,
}

impl EnvelopeFollower {
    fn new(mode: DetectorMode, attack_ms: f64, release_ms: f64, sample_rate_hz: f64) -> Self {
        Self {
            mode,
            attack_coeff: time_ms_to_coeff(attack_ms, sample_rate_hz),
            release_coeff: time_ms_to_coeff(release_ms, sample_rate_hz),
            rms_avg_coeff: time_ms_to_coeff(RMS_WINDOW_MS, sample_rate_hz),
            rms_sq_state: 0.0,
            state: 0.0,
        }
    }

    fn update_params(
        &mut self,
        mode: DetectorMode,
        attack_ms: f64,
        release_ms: f64,
        sample_rate_hz: f64,
    ) {
        self.mode = mode;
        self.attack_coeff = time_ms_to_coeff(attack_ms, sample_rate_hz);
        self.release_coeff = time_ms_to_coeff(release_ms, sample_rate_hz);
        self.rms_avg_coeff = time_ms_to_coeff(RMS_WINDOW_MS, sample_rate_hz);
    }

    fn reset(&mut self) {
        self.rms_sq_state = 0.0;
        self.state = 0.0;
    }

    fn process_db(&mut self, input: f64) -> f64 {
        let target = match self.mode {
            DetectorMode::Peak => abs_f64(input),
            DetectorMode::Rms => {
                let sq = input * input;
                self.rms_sq_state = flush_denormal(
                    self.rms_sq_state + self.rms_avg_coeff * (sq - self.rms_sq_state),
                );
                sqrt_f64(if self.rms_sq_state > 0.0 {
                    self.rms_sq_state
                } else {
                    0.0
                })
            }
        };
        let coeff = if target > self.state {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.state = flush_denormal(self.state + coeff * (target - self.state));
        linear_to_db_f64(self.state)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct DynamicEqBand {
    config: DynamicEqBandConfig,
    sample_rate_hz: f64,
    sidechain_coeffs: BiquadCoeffs,
    sidechain_state: BiquadState,
    envelope: EnvelopeFollower,
    current_coeffs: BiquadCoeffs,
    target_coeffs: BiquadCoeffs,
    main_state: BiquadState,
    coeff_smooth_alpha: f64,
    control_counter: usize,
    control_interval: usize,
    last_detector_db: f64,
    last_dynamic_gain_db: f64,
    last_total_gain_db: f64,
}

impl DynamicEqBand {
    pub fn new(config: DynamicEqBandConfig, sample_rate_hz: f64) -> Result<Self, DynamicEqError> {
        config.validate(sample_rate_hz)?;
        let sidechain_coeffs =
            compute_bandpass_coeffs(config.sidechain_freq_hz, config.sidechain_q, sample_rate_hz);
        let initial_coeffs = compute_eq_coeffs(
            config.shape,
            config.center_freq_hz,
            config.q,
            config.static_gain_db,
            sample_rate_hz,
        );
        let control_interval = match config.update_rate {
            CoeffUpdateRate::PerSample => 1,
            CoeffUpdateRate::ControlRate(step) => step,
        };
        let coeff_smooth_alpha = if config.coeff_smooth_ms <= 0.0 {
            1.0
        } else {
            time_ms_to_coeff(config.coeff_smooth_ms, sample_rate_hz)
        };
        Ok(Self {
            config,
            sample_rate_hz,
            sidechain_coeffs,
            sidechain_state: BiquadState::zero(),
            envelope: EnvelopeFollower::new(
                config.detector_mode,
                config.attack_ms,
                config.release_ms,
                sample_rate_hz,
            ),
            current_coeffs: initial_coeffs,
            target_coeffs: initial_coeffs,
            main_state: BiquadState::zero(),
            coeff_smooth_alpha,
            control_counter: 0,
            control_interval,
            last_detector_db: NOISE_FLOOR_DB,
            last_dynamic_gain_db: 0.0,
            last_total_gain_db: config.static_gain_db,
        })
    }

    pub fn update_config(&mut self, config: DynamicEqBandConfig) -> Result<(), DynamicEqError> {
        config.validate(self.sample_rate_hz)?;
        self.config = config;
        self.sidechain_coeffs = compute_bandpass_coeffs(
            config.sidechain_freq_hz,
            config.sidechain_q,
            self.sample_rate_hz,
        );
        self.envelope.update_params(
            config.detector_mode,
            config.attack_ms,
            config.release_ms,
            self.sample_rate_hz,
        );
        self.control_interval = match config.update_rate {
            CoeffUpdateRate::PerSample => 1,
            CoeffUpdateRate::ControlRate(step) => step,
        };
        self.coeff_smooth_alpha = if config.coeff_smooth_ms <= 0.0 {
            1.0
        } else {
            time_ms_to_coeff(config.coeff_smooth_ms, self.sample_rate_hz)
        };
        self.target_coeffs = compute_eq_coeffs(
            config.shape,
            config.center_freq_hz,
            config.q,
            clamp_f64(
                config.static_gain_db + self.last_dynamic_gain_db,
                MIN_GAIN_DB,
                MAX_GAIN_DB,
            ),
            self.sample_rate_hz,
        );
        Ok(())
    }

    pub fn reset(&mut self) {
        self.sidechain_state.reset();
        self.envelope.reset();
        self.main_state.reset();
        let base_coeffs = compute_eq_coeffs(
            self.config.shape,
            self.config.center_freq_hz,
            self.config.q,
            self.config.static_gain_db,
            self.sample_rate_hz,
        );
        self.current_coeffs = base_coeffs;
        self.target_coeffs = base_coeffs;
        self.control_counter = 0;
        self.last_detector_db = NOISE_FLOOR_DB;
        self.last_dynamic_gain_db = 0.0;
        self.last_total_gain_db = self.config.static_gain_db;
    }

    pub fn config(&self) -> DynamicEqBandConfig {
        self.config
    }

    pub fn meter_reading(&self) -> BandMeterReading {
        BandMeterReading {
            detector_level_db: self.last_detector_db as f32,
            dynamic_gain_db: self.last_dynamic_gain_db as f32,
            total_gain_db: self.last_total_gain_db as f32,
            active: self.config.enabled,
        }
    }

    pub fn process_sample(&mut self, main_in: f32, external_sidechain: Option<f32>) -> f32 {
        let clean_main = sanitize_sample(main_in);
        if !self.config.enabled {
            self.last_dynamic_gain_db = 0.0;
            self.last_total_gain_db = 0.0;
            return clean_main as f32;
        }
        let raw_sc = match self.config.sidechain_source {
            SidechainSource::Internal => clean_main,
            SidechainSource::External => match external_sidechain {
                Some(v) => sanitize_sample(v),
                None => clean_main,
            },
        };
        let filtered_sc = if self.config.sidechain_filter_enabled {
            self.sidechain_state.process(raw_sc, self.sidechain_coeffs)
        } else {
            raw_sc
        };
        let detector_db = self.envelope.process_db(filtered_sc);
        self.last_detector_db = detector_db;

        let dyn_gain_db = compute_dynamic_gain_db(detector_db, &self.config);
        self.last_dynamic_gain_db = dyn_gain_db;
        let total_gain_db = clamp_f64(
            self.config.static_gain_db + dyn_gain_db,
            MIN_GAIN_DB,
            MAX_GAIN_DB,
        );
        self.last_total_gain_db = total_gain_db;

        if self.control_counter == 0 {
            self.target_coeffs = compute_eq_coeffs(
                self.config.shape,
                self.config.center_freq_hz,
                self.config.q,
                total_gain_db,
                self.sample_rate_hz,
            );
        }
        self.control_counter += 1;
        if self.control_counter >= self.control_interval {
            self.control_counter = 0;
        }

        if self.coeff_smooth_alpha >= 1.0 {
            self.current_coeffs = self.target_coeffs;
        } else {
            self.current_coeffs
                .lerp_toward(self.target_coeffs, self.coeff_smooth_alpha);
        }

        let out = self.main_state.process(clean_main, self.current_coeffs);
        out as f32
    }
}

#[derive(Debug, Clone, Copy)]
pub struct DynamicEqChain {
    bands: [DynamicEqBand; MAX_DYNAMIC_EQ_BANDS],
    band_count: usize,
    sample_rate_hz: f64,
}

impl DynamicEqChain {
    pub fn new(
        configs: &[DynamicEqBandConfig],
        sample_rate_hz: f64,
    ) -> Result<Self, DynamicEqError> {
        validate_sample_rate(sample_rate_hz)?;
        if configs.is_empty() || configs.len() > MAX_DYNAMIC_EQ_BANDS {
            return Err(DynamicEqError::InvalidBandCount);
        }
        let default_disabled = disabled_placeholder_config();
        let placeholder_band = DynamicEqBand::new(default_disabled, sample_rate_hz)?;
        let mut bands = [placeholder_band; MAX_DYNAMIC_EQ_BANDS];
        let mut idx = 0;
        while idx < configs.len() {
            bands[idx] = DynamicEqBand::new(configs[idx], sample_rate_hz)?;
            idx += 1;
        }
        Ok(Self {
            bands,
            band_count: configs.len(),
            sample_rate_hz,
        })
    }

    pub fn band_count(&self) -> usize {
        self.band_count
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn update_band(
        &mut self,
        index: usize,
        config: DynamicEqBandConfig,
    ) -> Result<(), DynamicEqError> {
        if index >= self.band_count {
            return Err(DynamicEqError::InvalidBandIndex);
        }
        self.bands[index].update_config(config)
    }

    pub fn reset(&mut self) {
        let mut idx = 0;
        while idx < self.band_count {
            self.bands[idx].reset();
            idx += 1;
        }
    }

    pub fn process_sample(&mut self, main_in: f32, external_sidechain: Option<f32>) -> f32 {
        let mut sample = main_in;
        let mut idx = 0;
        while idx < self.band_count {
            sample = self.bands[idx].process_sample(sample, external_sidechain);
            idx += 1;
        }
        sample
    }

    pub fn process_block(
        &mut self,
        main_buffer: &mut [f32],
        external_sidechain: Option<&[f32]>,
    ) -> Result<(), DynamicEqError> {
        if let Some(sc) = external_sidechain {
            if sc.len() != main_buffer.len() {
                return Err(DynamicEqError::SidechainLengthMismatch);
            }
            let mut i = 0;
            while i < main_buffer.len() {
                main_buffer[i] = self.process_sample(main_buffer[i], Some(sc[i]));
                i += 1;
            }
        } else {
            let mut i = 0;
            while i < main_buffer.len() {
                main_buffer[i] = self.process_sample(main_buffer[i], None);
                i += 1;
            }
        }
        Ok(())
    }

    pub fn band_meter(&self, index: usize) -> Result<BandMeterReading, DynamicEqError> {
        if index >= self.band_count {
            return Err(DynamicEqError::InvalidBandIndex);
        }
        Ok(self.bands[index].meter_reading())
    }

    pub fn meter_snapshot(&self) -> ChainMeterSnapshot {
        let mut readings = [BandMeterReading::silent(); MAX_DYNAMIC_EQ_BANDS];
        let mut peak_cut: f32 = 0.0;
        let mut peak_boost: f32 = 0.0;
        let mut idx = 0;
        while idx < self.band_count {
            let r = self.bands[idx].meter_reading();
            readings[idx] = r;
            if r.active {
                if r.dynamic_gain_db < peak_cut {
                    peak_cut = r.dynamic_gain_db;
                }
                if r.dynamic_gain_db > peak_boost {
                    peak_boost = r.dynamic_gain_db;
                }
            }
            idx += 1;
        }
        ChainMeterSnapshot {
            band_count: self.band_count,
            bands: readings,
            peak_gain_reduction_db: peak_cut,
            peak_gain_boost_db: peak_boost,
        }
    }
}

fn disabled_placeholder_config() -> DynamicEqBandConfig {
    let mut cfg = DynamicEqBandConfig::new_peaking(1_000.0, 1.0, -18.0);
    cfg.enabled = false;
    cfg
}

fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), DynamicEqError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(DynamicEqError::InvalidSampleRate);
    }
    Ok(())
}

fn sanitize_sample(x: f32) -> f64 {
    let v = x as f64;
    if v.is_finite() { v } else { 0.0 }
}

fn flush_denormal(x: f64) -> f64 {
    if abs_f64(x) < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

fn soft_knee_excess(delta_db: f64, knee_db: f64) -> f64 {
    if knee_db <= 0.0 {
        if delta_db > 0.0 { delta_db } else { 0.0 }
    } else {
        let half_knee = 0.5 * knee_db;
        if delta_db <= -half_knee {
            0.0
        } else if delta_db >= half_knee {
            delta_db
        } else {
            let shifted = delta_db + half_knee;
            (shifted * shifted) / (2.0 * knee_db)
        }
    }
}

fn compute_dynamic_gain_db(detector_db: f64, cfg: &DynamicEqBandConfig) -> f64 {
    let slope = 1.0 - (1.0 / cfg.ratio);
    match cfg.dynamic_mode {
        DynamicMode::CompressCut => {
            let excess = soft_knee_excess(detector_db - cfg.threshold_db, cfg.knee_db);
            let raw_gain = -excess * slope;
            clamp_f64(raw_gain, cfg.min_dynamic_gain_db, 0.0)
        }
        DynamicMode::ExpandBoost => {
            let excess = soft_knee_excess(detector_db - cfg.threshold_db, cfg.knee_db);
            let raw_gain = excess * slope;
            clamp_f64(raw_gain, 0.0, cfg.max_dynamic_gain_db)
        }
        DynamicMode::Bidirectional => {
            let cut_excess = soft_knee_excess(detector_db - cfg.threshold_db, cfg.knee_db);
            let cut_gain = clamp_f64(-cut_excess * slope, cfg.min_dynamic_gain_db, 0.0);
            let boost_gain = if detector_db > cfg.noise_floor_db {
                let deficit = soft_knee_excess(cfg.lower_threshold_db - detector_db, cfg.knee_db);
                clamp_f64(deficit * slope, 0.0, cfg.max_dynamic_gain_db)
            } else {
                0.0
            };
            clamp_f64(
                cut_gain + boost_gain,
                cfg.min_dynamic_gain_db,
                cfg.max_dynamic_gain_db,
            )
        }
    }
}

fn compute_bandpass_coeffs(freq_hz: f64, q: f64, sample_rate_hz: f64) -> BiquadCoeffs {
    let w0 = TWO_PI * freq_hz / sample_rate_hz;
    let (sin_w0, cos_w0) = sin_cos_f64(w0);
    let alpha = sin_w0 / (2.0 * q);
    let a0 = 1.0 + alpha;
    if abs_f64(a0) < 1.0e-18 {
        return BiquadCoeffs::identity();
    }
    let inv_a0 = 1.0 / a0;
    BiquadCoeffs {
        b0: alpha * inv_a0,
        b1: 0.0,
        b2: -alpha * inv_a0,
        a1: (-2.0 * cos_w0) * inv_a0,
        a2: (1.0 - alpha) * inv_a0,
    }
}

fn compute_eq_coeffs(
    shape: FilterShape,
    freq_hz: f64,
    q: f64,
    gain_db: f64,
    sample_rate_hz: f64,
) -> BiquadCoeffs {
    if abs_f64(gain_db) < 1.0e-6 {
        return BiquadCoeffs::identity();
    }
    let a_amp = pow10_f64(gain_db / 40.0);
    let w0 = TWO_PI * freq_hz / sample_rate_hz;
    let (sin_w0, cos_w0) = sin_cos_f64(w0);
    let alpha = sin_w0 / (2.0 * q);

    let (b0, b1, b2, a0, a1, a2) = match shape {
        FilterShape::Peaking => (
            1.0 + alpha * a_amp,
            -2.0 * cos_w0,
            1.0 - alpha * a_amp,
            1.0 + alpha / a_amp,
            -2.0 * cos_w0,
            1.0 - alpha / a_amp,
        ),
        FilterShape::LowShelf => {
            let two_sqrt_a_alpha = 2.0 * sqrt_f64(a_amp) * alpha;
            let a_plus = a_amp + 1.0;
            let a_minus = a_amp - 1.0;
            (
                a_amp * (a_plus - a_minus * cos_w0 + two_sqrt_a_alpha),
                2.0 * a_amp * (a_minus - a_plus * cos_w0),
                a_amp * (a_plus - a_minus * cos_w0 - two_sqrt_a_alpha),
                a_plus + a_minus * cos_w0 + two_sqrt_a_alpha,
                -2.0 * (a_minus + a_plus * cos_w0),
                a_plus + a_minus * cos_w0 - two_sqrt_a_alpha,
            )
        }
        FilterShape::HighShelf => {
            let two_sqrt_a_alpha = 2.0 * sqrt_f64(a_amp) * alpha;
            let a_plus = a_amp + 1.0;
            let a_minus = a_amp - 1.0;
            (
                a_amp * (a_plus + a_minus * cos_w0 + two_sqrt_a_alpha),
                -2.0 * a_amp * (a_minus + a_plus * cos_w0),
                a_amp * (a_plus + a_minus * cos_w0 - two_sqrt_a_alpha),
                a_plus - a_minus * cos_w0 + two_sqrt_a_alpha,
                2.0 * (a_minus - a_plus * cos_w0),
                a_plus - a_minus * cos_w0 - two_sqrt_a_alpha,
            )
        }
    };

    if abs_f64(a0) < 1.0e-18 {
        return BiquadCoeffs::identity();
    }
    let inv_a0 = 1.0 / a0;
    BiquadCoeffs {
        b0: b0 * inv_a0,
        b1: b1 * inv_a0,
        b2: b2 * inv_a0,
        a1: a1 * inv_a0,
        a2: a2 * inv_a0,
    }
}

fn time_ms_to_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    let samples = (time_ms * 0.001) * sample_rate_hz;
    if samples <= 0.0 {
        return 1.0;
    }
    let c = 1.0 - exp_f64(-1.0 / samples);
    clamp_f64(c, 0.0, 1.0)
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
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

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let bits = x.to_bits();
    let approx_bits = (bits >> 1) + (1_023u64 << 51);
    let mut y = f64::from_bits(approx_bits);
    let mut iter = 0;
    while iter < 6 {
        y = 0.5 * (y + x / y);
        iter += 1;
    }
    y
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    let k = floor_f64((x + PI) / TWO_PI);
    let mut r = x - k * TWO_PI;
    let mut cos_sign = 1.0;
    if r > HALF_PI {
        r = PI - r;
        cos_sign = -1.0;
    } else if r < -HALF_PI {
        r = -PI - r;
        cos_sign = -1.0;
    }
    let r2 = r * r;
    let sin_val = r
        * (1.0
            + r2 * (-1.0 / 6.0
                + r2 * (1.0 / 120.0
                    + r2 * (-1.0 / 5_040.0
                        + r2 * (1.0 / 362_880.0
                            + r2 * (-1.0 / 39_916_800.0 + r2 * (1.0 / 6_227_020_800.0)))))));
    let cos_mag = 1.0
        + r2 * (-0.5
            + r2 * (1.0 / 24.0
                + r2 * (-1.0 / 720.0
                    + r2 * (1.0 / 40_320.0
                        + r2 * (-1.0 / 3_628_800.0 + r2 * (1.0 / 479_001_600.0))))));
    (sin_val, cos_sign * cos_mag)
}

fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    let f = i as f64;
    if x < f { f - 1.0 } else { f }
}

fn exp_f64(x: f64) -> f64 {
    let clamped = clamp_f64(x, -700.0, 700.0);
    let k_float = floor_f64(clamped * INV_LN_2 + 0.5);
    let k = k_float as i32;
    let r = clamped - k_float * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 12 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let scale = ldexp_pow2(k);
    sum * scale
}

fn ldexp_pow2(exp: i32) -> f64 {
    let clamped_exp = if exp < -1022 {
        -1022
    } else if exp > 1023 {
        1023
    } else {
        exp
    };
    let biased = (clamped_exp + 1023) as u64;
    f64::from_bits(biased << 52)
}

fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return -700.0;
    }
    let bits = x.to_bits();
    let exp_biased = ((bits >> 52) & 0x7ff) as i32;
    let exp = exp_biased - 1023;
    let mantissa_bits = (bits & 0x000f_ffff_ffff_ffff) | (1023u64 << 52);
    let m = f64::from_bits(mantissa_bits);
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut power = t;
    let mut series = 0.0;
    let mut k = 1;
    while k <= 19 {
        series += power / (k as f64);
        power *= t2;
        k += 2;
    }
    (exp as f64) * LN_2 + 2.0 * series
}

fn linear_to_db_f64(linear: f64) -> f64 {
    let safe = if linear > NOISE_FLOOR_LINEAR {
        linear
    } else {
        NOISE_FLOOR_LINEAR
    };
    20.0 * (ln_f64(safe) / LN_10)
}
