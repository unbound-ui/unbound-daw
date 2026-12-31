#[cfg(test)]
mod tests;

const MAX_BANDS: usize = 8;
const MAX_CHANNELS: usize = 2;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MAX_NYQUIST_RATIO: f64 = 0.49;
const MIN_FREQUENCY_HZ: f64 = 10.0;
const MIN_BASE_Q: f64 = 0.5;
const MAX_BASE_Q: f64 = 60.0;
const MAX_LINKED_Q: f64 = 80.0;
const MIN_THRESHOLD_DB: f64 = -96.0;
const MAX_THRESHOLD_DB: f64 = 12.0;
const MIN_RATIO: f64 = 1.0;
const MAX_RATIO: f64 = 20.0;
const MIN_MAX_CUT_DB: f64 = 0.0;
const MAX_MAX_CUT_DB: f64 = 48.0;
const MIN_ATTACK_MS: f64 = 0.05;
const MAX_ATTACK_MS: f64 = 250.0;
const MIN_RELEASE_MS: f64 = 1.0;
const MAX_RELEASE_MS: f64 = 2_000.0;
const MIN_KNEE_DB: f64 = 0.0;
const MAX_KNEE_DB: f64 = 24.0;
const MIN_TRIM_DB: f64 = -24.0;
const MAX_TRIM_DB: f64 = 24.0;
const MIN_LINEAR_LEVEL: f64 = 1.0e-12;
const DENORMAL_THRESHOLD: f64 = 1.0e-30;
const FLOOR_DB: f64 = -120.0;
const PI: f64 = 3.1415926535897932384626433832795;
const HALF_PI: f64 = 1.5707963267948966192313216916398;
const TAU: f64 = 6.283185307179586476925286766559;
const LN2: f64 = 0.69314718055994530941723212145818;
const LN10: f64 = 2.3025850929940456840179914546844;
const DB_TO_LN_FACTOR: f64 = 0.11512925464970228420089957273422;
const LN_TO_DB_FACTOR: f64 = 8.6858896380650365530225783783321;
const MIN_CUT_EPSILON_DB: f64 = 1.0e-4;
const EXP_CLAMP: f64 = 700.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicNotchError {
    InvalidSampleRate,
    InvalidBandCount,
    InvalidBandIndex,
    InvalidFrequency,
    InvalidBaseQ,
    InvalidMaxQ,
    InvalidThresholdDb,
    InvalidRatio,
    InvalidMaxCutDb,
    InvalidAttackMs,
    InvalidReleaseMs,
    InvalidKneeDb,
    InvalidQLinkStrength,
    InvalidChannelCount,
    InvalidDryWet,
    InvalidOutputTrimDb,
    NonFiniteInput,
}

impl DynamicNotchError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且处于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidBandCount => "启用频段数超出上限，最多支持 8 个动态陷波频段",
            Self::InvalidBandIndex => "频段索引超出有效范围",
            Self::InvalidFrequency => {
                "中心频率必须为有限正数且不低于 10 Hz 并严格低于奈奎斯特频率的 0.49 倍"
            }
            Self::InvalidBaseQ => "基础 Q 值必须为有限数且处于 0.5 至 60.0 之间",
            Self::InvalidMaxQ => "最大联动 Q 值必须不小于基础 Q 值且不超过 80.0",
            Self::InvalidThresholdDb => "检测阈值必须为有限数且处于 -96.0 dB 至 12.0 dB 之间",
            Self::InvalidRatio => "压缩比必须为有限数且处于 1.0 至 20.0 之间",
            Self::InvalidMaxCutDb => "最大衰减深度必须为有限数且处于 0.0 dB 至 48.0 dB 之间",
            Self::InvalidAttackMs => "启动时间必须为有限数且处于 0.05 ms 至 250.0 ms 之间",
            Self::InvalidReleaseMs => "释放时间必须为有限数且处于 1.0 ms 至 2000.0 ms 之间",
            Self::InvalidKneeDb => "软拐点宽度必须为有限数且处于 0.0 dB 至 24.0 dB 之间",
            Self::InvalidQLinkStrength => "Q 值联动强度必须为有限数且处于 0.0 至 1.0 之间",
            Self::InvalidChannelCount => "声道数仅支持 1 或 2",
            Self::InvalidDryWet => "干湿比必须为有限数且处于 0.0 至 1.0 之间",
            Self::InvalidOutputTrimDb => "输出补偿增益必须为有限数且处于 -24.0 dB 至 24.0 dB 之间",
            Self::NonFiniteInput => "输入音频样本包含非有限数值",
        }
    }
}

impl core::fmt::Display for DynamicNotchError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.message())
    }
}

impl core::error::Error for DynamicNotchError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListenMode {
    Normal,
    RemovedDelta,
    DetectorBand,
}

impl ListenMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Normal => "正常输出",
            Self::RemovedDelta => "差值监听",
            Self::DetectorBand => "检测频带",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicNotchBandConfig {
    pub enabled: bool,
    pub freq_hz: f64,
    pub base_q: f64,
    pub max_q: f64,
    pub q_link_strength: f64,
    pub threshold_db: f64,
    pub ratio: f64,
    pub knee_db: f64,
    pub max_cut_db: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
}

impl Default for DynamicNotchBandConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            freq_hz: 2_500.0,
            base_q: 4.0,
            max_q: 24.0,
            q_link_strength: 0.85,
            threshold_db: -24.0,
            ratio: 4.0,
            knee_db: 6.0,
            max_cut_db: 18.0,
            attack_ms: 2.0,
            release_ms: 80.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicNotchConfig {
    pub sample_rate_hz: f64,
    pub channels: usize,
    pub band_count: usize,
    pub global_bypass: bool,
    pub listen_mode: ListenMode,
    pub dry_wet: f64,
    pub output_trim_db: f64,
    pub bands: [DynamicNotchBandConfig; MAX_BANDS],
}

impl Default for DynamicNotchConfig {
    fn default() -> Self {
        let mut bands = [DynamicNotchBandConfig::default(); MAX_BANDS];
        bands[0].enabled = true;
        bands[0].freq_hz = 250.0;
        bands[0].base_q = 4.0;
        bands[0].max_q = 20.0;
        bands[1].enabled = true;
        bands[1].freq_hz = 1_000.0;
        bands[1].base_q = 6.0;
        bands[1].max_q = 28.0;
        bands[2].enabled = true;
        bands[2].freq_hz = 3_200.0;
        bands[2].base_q = 8.0;
        bands[2].max_q = 36.0;
        Self {
            sample_rate_hz: 48_000.0,
            channels: MAX_CHANNELS,
            band_count: 3,
            global_bypass: false,
            listen_mode: ListenMode::Normal,
            dry_wet: 1.0,
            output_trim_db: 0.0,
            bands,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandTelemetry {
    pub enabled: bool,
    pub freq_hz: f64,
    pub detector_level_db: f64,
    pub reduction_db: f64,
    pub effective_q: f64,
}

impl Default for BandTelemetry {
    fn default() -> Self {
        Self {
            enabled: false,
            freq_hz: 0.0,
            detector_level_db: FLOOR_DB,
            reduction_db: 0.0,
            effective_q: MIN_BASE_Q,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicNotchTelemetry {
    pub sample_rate_hz: f64,
    pub active_band_count: usize,
    pub global_bypass: bool,
    pub peak_reduction_db: f64,
    pub bands: [BandTelemetry; MAX_BANDS],
}

#[derive(Debug, Clone, Copy, Default)]
struct TptSvfState {
    ic1eq: f64,
    ic2eq: f64,
}

impl TptSvfState {
    fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }

    fn tick_bandpass_norm(&mut self, input: f64, coeffs: TptSvfCoeffs) -> f64 {
        let v3 = input - self.ic2eq;
        let v1 = coeffs.a1 * self.ic1eq + coeffs.a2 * v3;
        let v2 = self.ic2eq + coeffs.a2 * self.ic1eq + coeffs.a3 * v3;
        self.ic1eq = flush_denormal(2.0 * v1 - self.ic1eq);
        self.ic2eq = flush_denormal(2.0 * v2 - self.ic2eq);
        coeffs.k * v1
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct TptSvfCoeffs {
    g: f64,
    k: f64,
    a1: f64,
    a2: f64,
    a3: f64,
}

impl TptSvfCoeffs {
    fn compute(sample_rate_hz: f64, freq_hz: f64, q: f64) -> Self {
        let clamped_q = clamp_f64(q, MIN_BASE_Q, MAX_LINKED_Q);
        let max_freq = sample_rate_hz * MAX_NYQUIST_RATIO;
        let clamped_freq = clamp_f64(freq_hz, MIN_FREQUENCY_HZ, max_freq);
        let g = tan_f64(PI * clamped_freq / sample_rate_hz);
        let k = 1.0 / clamped_q;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        Self { g, k, a1, a2, a3 }
    }
}

#[derive(Debug, Clone, Copy)]
struct BandProcessor {
    config: DynamicNotchBandConfig,
    detector_coeffs: TptSvfCoeffs,
    notch_coeffs: TptSvfCoeffs,
    detector_states: [TptSvfState; MAX_CHANNELS],
    notch_states: [TptSvfState; MAX_CHANNELS],
    attack_coeff: f64,
    release_coeff: f64,
    envelope: f64,
    detector_level_db: f64,
    reduction_db: f64,
    effective_q: f64,
}

impl BandProcessor {
    fn new(sample_rate_hz: f64, config: DynamicNotchBandConfig) -> Self {
        let detector_coeffs = TptSvfCoeffs::compute(sample_rate_hz, config.freq_hz, config.base_q);
        let notch_coeffs = detector_coeffs;
        let attack_coeff = time_ms_to_coeff(config.attack_ms, sample_rate_hz);
        let release_coeff = time_ms_to_coeff(config.release_ms, sample_rate_hz);
        Self {
            config,
            detector_coeffs,
            notch_coeffs,
            detector_states: [TptSvfState::default(); MAX_CHANNELS],
            notch_states: [TptSvfState::default(); MAX_CHANNELS],
            attack_coeff,
            release_coeff,
            envelope: 0.0,
            detector_level_db: FLOOR_DB,
            reduction_db: 0.0,
            effective_q: config.base_q,
        }
    }

    fn reset(&mut self) {
        let mut ch = 0;
        while ch < MAX_CHANNELS {
            self.detector_states[ch].reset();
            self.notch_states[ch].reset();
            ch += 1;
        }
        self.envelope = 0.0;
        self.detector_level_db = FLOOR_DB;
        self.reduction_db = 0.0;
        self.effective_q = self.config.base_q;
    }

    fn update_sample_rate(&mut self, sample_rate_hz: f64) {
        self.detector_coeffs =
            TptSvfCoeffs::compute(sample_rate_hz, self.config.freq_hz, self.config.base_q);
        self.notch_coeffs =
            TptSvfCoeffs::compute(sample_rate_hz, self.config.freq_hz, self.effective_q);
        self.attack_coeff = time_ms_to_coeff(self.config.attack_ms, sample_rate_hz);
        self.release_coeff = time_ms_to_coeff(self.config.release_ms, sample_rate_hz);
    }

    fn update_envelope_and_coeffs(&mut self, det_level: f64, sample_rate_hz: f64) {
        let coeff = if det_level > self.envelope {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.envelope = flush_denormal(det_level + coeff * (self.envelope - det_level));
        self.detector_level_db = linear_to_db(self.envelope);

        let target_reduction_db = compute_soft_knee_reduction_db(
            self.detector_level_db,
            self.config.threshold_db,
            self.config.ratio,
            self.config.knee_db,
            self.config.max_cut_db,
        );
        self.reduction_db = target_reduction_db;

        let link_ratio = if self.config.max_cut_db > MIN_CUT_EPSILON_DB {
            clamp_f64(target_reduction_db / self.config.max_cut_db, 0.0, 1.0)
        } else {
            0.0
        };
        let q_span = self.config.max_q - self.config.base_q;
        self.effective_q = clamp_f64(
            self.config.base_q + q_span * self.config.q_link_strength * link_ratio,
            self.config.base_q,
            self.config.max_q,
        );
        self.notch_coeffs =
            TptSvfCoeffs::compute(sample_rate_hz, self.config.freq_hz, self.effective_q);
    }

    fn process_mono(&mut self, sample: f64, sample_rate_hz: f64) -> (f64, f64) {
        let det_bp = self.detector_states[0].tick_bandpass_norm(sample, self.detector_coeffs);
        let det_level = abs_f64(det_bp);
        self.update_envelope_and_coeffs(det_level, sample_rate_hz);
        let bp_norm = self.notch_states[0].tick_bandpass_norm(sample, self.notch_coeffs);
        let gain_lin = if self.reduction_db > MIN_CUT_EPSILON_DB {
            db_to_linear(-self.reduction_db)
        } else {
            1.0
        };
        let wet = sample + (gain_lin - 1.0) * bp_norm;
        (wet, det_bp)
    }

    fn process_stereo(
        &mut self,
        left: f64,
        right: f64,
        sample_rate_hz: f64,
    ) -> ((f64, f64), (f64, f64)) {
        let det_l = self.detector_states[0].tick_bandpass_norm(left, self.detector_coeffs);
        let det_r = self.detector_states[1].tick_bandpass_norm(right, self.detector_coeffs);
        let det_level = max_f64(abs_f64(det_l), abs_f64(det_r));
        self.update_envelope_and_coeffs(det_level, sample_rate_hz);
        let bp_l = self.notch_states[0].tick_bandpass_norm(left, self.notch_coeffs);
        let bp_r = self.notch_states[1].tick_bandpass_norm(right, self.notch_coeffs);
        let gain_lin = if self.reduction_db > MIN_CUT_EPSILON_DB {
            db_to_linear(-self.reduction_db)
        } else {
            1.0
        };
        let wet_scale = gain_lin - 1.0;
        let out_l = left + wet_scale * bp_l;
        let out_r = right + wet_scale * bp_r;
        ((out_l, out_r), (det_l, det_r))
    }

    fn telemetry(&self) -> BandTelemetry {
        BandTelemetry {
            enabled: self.config.enabled,
            freq_hz: self.config.freq_hz,
            detector_level_db: self.detector_level_db,
            reduction_db: self.reduction_db,
            effective_q: self.effective_q,
        }
    }
}

pub fn validate_band_config(
    sample_rate_hz: f64,
    config: &DynamicNotchBandConfig,
) -> Result<(), DynamicNotchError> {
    if !sample_rate_hz.is_finite()
        || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
    {
        return Err(DynamicNotchError::InvalidSampleRate);
    }
    let max_freq = sample_rate_hz * MAX_NYQUIST_RATIO;
    if !config.freq_hz.is_finite() || config.freq_hz < MIN_FREQUENCY_HZ || config.freq_hz > max_freq
    {
        return Err(DynamicNotchError::InvalidFrequency);
    }
    if !config.base_q.is_finite() || !(MIN_BASE_Q..=MAX_BASE_Q).contains(&config.base_q) {
        return Err(DynamicNotchError::InvalidBaseQ);
    }
    if !config.max_q.is_finite() || config.max_q < config.base_q || config.max_q > MAX_LINKED_Q {
        return Err(DynamicNotchError::InvalidMaxQ);
    }
    if !config.q_link_strength.is_finite() || !(0.0..=1.0).contains(&config.q_link_strength) {
        return Err(DynamicNotchError::InvalidQLinkStrength);
    }
    if !config.threshold_db.is_finite()
        || !(MIN_THRESHOLD_DB..=MAX_THRESHOLD_DB).contains(&config.threshold_db)
    {
        return Err(DynamicNotchError::InvalidThresholdDb);
    }
    if !config.ratio.is_finite() || !(MIN_RATIO..=MAX_RATIO).contains(&config.ratio) {
        return Err(DynamicNotchError::InvalidRatio);
    }
    if !config.knee_db.is_finite() || !(MIN_KNEE_DB..=MAX_KNEE_DB).contains(&config.knee_db) {
        return Err(DynamicNotchError::InvalidKneeDb);
    }
    if !config.max_cut_db.is_finite()
        || !(MIN_MAX_CUT_DB..=MAX_MAX_CUT_DB).contains(&config.max_cut_db)
    {
        return Err(DynamicNotchError::InvalidMaxCutDb);
    }
    if !config.attack_ms.is_finite() || !(MIN_ATTACK_MS..=MAX_ATTACK_MS).contains(&config.attack_ms)
    {
        return Err(DynamicNotchError::InvalidAttackMs);
    }
    if !config.release_ms.is_finite()
        || !(MIN_RELEASE_MS..=MAX_RELEASE_MS).contains(&config.release_ms)
    {
        return Err(DynamicNotchError::InvalidReleaseMs);
    }
    Ok(())
}

pub fn validate_config(config: &DynamicNotchConfig) -> Result<(), DynamicNotchError> {
    if !config.sample_rate_hz.is_finite()
        || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&config.sample_rate_hz)
    {
        return Err(DynamicNotchError::InvalidSampleRate);
    }
    if config.channels != 1 && config.channels != MAX_CHANNELS {
        return Err(DynamicNotchError::InvalidChannelCount);
    }
    if config.band_count > MAX_BANDS {
        return Err(DynamicNotchError::InvalidBandCount);
    }
    if !config.dry_wet.is_finite() || !(0.0..=1.0).contains(&config.dry_wet) {
        return Err(DynamicNotchError::InvalidDryWet);
    }
    if !config.output_trim_db.is_finite()
        || !(MIN_TRIM_DB..=MAX_TRIM_DB).contains(&config.output_trim_db)
    {
        return Err(DynamicNotchError::InvalidOutputTrimDb);
    }
    let mut i = 0;
    while i < config.band_count {
        validate_band_config(config.sample_rate_hz, &config.bands[i])?;
        i += 1;
    }
    Ok(())
}

#[derive(Debug, Clone, Copy)]
pub struct DynamicNotchResonanceDsp {
    config: DynamicNotchConfig,
    output_trim_gain: f64,
    bands: [BandProcessor; MAX_BANDS],
}

impl DynamicNotchResonanceDsp {
    pub fn new(config: DynamicNotchConfig) -> Result<Self, DynamicNotchError> {
        validate_config(&config)?;
        let default_band =
            BandProcessor::new(config.sample_rate_hz, DynamicNotchBandConfig::default());
        let mut bands = [default_band; MAX_BANDS];
        let mut i = 0;
        while i < MAX_BANDS {
            bands[i] = BandProcessor::new(config.sample_rate_hz, config.bands[i]);
            i += 1;
        }
        Ok(Self {
            output_trim_gain: db_to_linear(config.output_trim_db),
            config,
            bands,
        })
    }

    pub fn with_default_config(sample_rate_hz: f64) -> Result<Self, DynamicNotchError> {
        let config = DynamicNotchConfig {
            sample_rate_hz,
            ..DynamicNotchConfig::default()
        };
        Self::new(config)
    }

    pub fn config(&self) -> &DynamicNotchConfig {
        &self.config
    }

    pub fn reset(&mut self) {
        let mut i = 0;
        while i < MAX_BANDS {
            self.bands[i].reset();
            i += 1;
        }
    }

    pub fn set_config(&mut self, config: DynamicNotchConfig) -> Result<(), DynamicNotchError> {
        validate_config(&config)?;
        let mut i = 0;
        while i < MAX_BANDS {
            let prev = self.bands[i];
            let mut next = BandProcessor::new(config.sample_rate_hz, config.bands[i]);
            next.detector_states = prev.detector_states;
            next.notch_states = prev.notch_states;
            next.envelope = prev.envelope;
            next.detector_level_db = prev.detector_level_db;
            next.reduction_db = prev.reduction_db;
            next.effective_q = clamp_f64(
                prev.effective_q,
                config.bands[i].base_q,
                config.bands[i].max_q,
            );
            next.notch_coeffs = TptSvfCoeffs::compute(
                config.sample_rate_hz,
                config.bands[i].freq_hz,
                next.effective_q,
            );
            self.bands[i] = next;
            i += 1;
        }
        self.output_trim_gain = db_to_linear(config.output_trim_db);
        self.config = config;
        Ok(())
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) -> Result<(), DynamicNotchError> {
        if !sample_rate_hz.is_finite()
            || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
        {
            return Err(DynamicNotchError::InvalidSampleRate);
        }
        let mut i = 0;
        while i < self.config.band_count {
            validate_band_config(sample_rate_hz, &self.config.bands[i])?;
            i += 1;
        }
        self.config.sample_rate_hz = sample_rate_hz;
        let mut j = 0;
        while j < MAX_BANDS {
            self.bands[j].update_sample_rate(sample_rate_hz);
            j += 1;
        }
        Ok(())
    }

    pub fn set_band_config(
        &mut self,
        index: usize,
        band_config: DynamicNotchBandConfig,
    ) -> Result<(), DynamicNotchError> {
        if index >= MAX_BANDS {
            return Err(DynamicNotchError::InvalidBandIndex);
        }
        validate_band_config(self.config.sample_rate_hz, &band_config)?;
        self.config.bands[index] = band_config;
        let prev = self.bands[index];
        let mut next = BandProcessor::new(self.config.sample_rate_hz, band_config);
        next.detector_states = prev.detector_states;
        next.notch_states = prev.notch_states;
        next.envelope = prev.envelope;
        next.detector_level_db = prev.detector_level_db;
        next.reduction_db = prev.reduction_db;
        next.effective_q = clamp_f64(prev.effective_q, band_config.base_q, band_config.max_q);
        next.notch_coeffs = TptSvfCoeffs::compute(
            self.config.sample_rate_hz,
            band_config.freq_hz,
            next.effective_q,
        );
        self.bands[index] = next;
        Ok(())
    }

    pub fn set_band_enabled(
        &mut self,
        index: usize,
        enabled: bool,
    ) -> Result<(), DynamicNotchError> {
        if index >= MAX_BANDS {
            return Err(DynamicNotchError::InvalidBandIndex);
        }
        self.config.bands[index].enabled = enabled;
        self.bands[index].config.enabled = enabled;
        if !enabled {
            self.bands[index].reset();
        }
        Ok(())
    }

    pub fn set_listen_mode(&mut self, mode: ListenMode) {
        self.config.listen_mode = mode;
    }

    pub fn set_global_bypass(&mut self, bypass: bool) {
        self.config.global_bypass = bypass;
    }

    pub fn process_sample_mono(&mut self, sample: f64) -> f64 {
        let dry = sanitize_sample(sample);
        if self.config.global_bypass {
            return dry;
        }
        let mut wet = dry;
        let mut det_sum = 0.0;
        let mut i = 0;
        while i < self.config.band_count {
            if self.bands[i].config.enabled {
                let (next_wet, det_bp) =
                    self.bands[i].process_mono(wet, self.config.sample_rate_hz);
                wet = next_wet;
                det_sum += det_bp;
            }
            i += 1;
        }
        let mixed = match self.config.listen_mode {
            ListenMode::Normal => dry + (wet - dry) * self.config.dry_wet,
            ListenMode::RemovedDelta => dry - wet,
            ListenMode::DetectorBand => det_sum,
        };
        sanitize_sample(mixed * self.output_trim_gain)
    }

    pub fn process_sample_stereo(&mut self, left: f64, right: f64) -> (f64, f64) {
        let dry_l = sanitize_sample(left);
        let dry_r = sanitize_sample(right);
        if self.config.global_bypass {
            return (dry_l, dry_r);
        }
        let mut wet_l = dry_l;
        let mut wet_r = dry_r;
        let mut det_l_sum = 0.0;
        let mut det_r_sum = 0.0;
        let mut i = 0;
        while i < self.config.band_count {
            if self.bands[i].config.enabled {
                let ((next_l, next_r), (det_l, det_r)) =
                    self.bands[i].process_stereo(wet_l, wet_r, self.config.sample_rate_hz);
                wet_l = next_l;
                wet_r = next_r;
                det_l_sum += det_l;
                det_r_sum += det_r;
            }
            i += 1;
        }
        let (mixed_l, mixed_r) = match self.config.listen_mode {
            ListenMode::Normal => (
                dry_l + (wet_l - dry_l) * self.config.dry_wet,
                dry_r + (wet_r - dry_r) * self.config.dry_wet,
            ),
            ListenMode::RemovedDelta => (dry_l - wet_l, dry_r - wet_r),
            ListenMode::DetectorBand => (det_l_sum, det_r_sum),
        };
        (
            sanitize_sample(mixed_l * self.output_trim_gain),
            sanitize_sample(mixed_r * self.output_trim_gain),
        )
    }

    pub fn process_block_mono(&mut self, buffer: &mut [f64]) {
        let mut i = 0;
        while i < buffer.len() {
            buffer[i] = self.process_sample_mono(buffer[i]);
            i += 1;
        }
    }

    pub fn process_block_stereo(&mut self, left: &mut [f64], right: &mut [f64]) {
        let frames = if left.len() < right.len() {
            left.len()
        } else {
            right.len()
        };
        let mut i = 0;
        while i < frames {
            let (out_l, out_r) = self.process_sample_stereo(left[i], right[i]);
            left[i] = out_l;
            right[i] = out_r;
            i += 1;
        }
    }

    pub fn process_block_stereo_f32(&mut self, left: &mut [f32], right: &mut [f32]) {
        let frames = if left.len() < right.len() {
            left.len()
        } else {
            right.len()
        };
        let mut i = 0;
        while i < frames {
            let (out_l, out_r) = self.process_sample_stereo(left[i] as f64, right[i] as f64);
            left[i] = out_l as f32;
            right[i] = out_r as f32;
            i += 1;
        }
    }

    pub fn process_block_checked_stereo(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), DynamicNotchError> {
        let frames = if left.len() < right.len() {
            left.len()
        } else {
            right.len()
        };
        let mut i = 0;
        while i < frames {
            if !left[i].is_finite() || !right[i].is_finite() {
                return Err(DynamicNotchError::NonFiniteInput);
            }
            i += 1;
        }
        self.process_block_stereo(left, right);
        Ok(())
    }

    pub fn telemetry(&self) -> DynamicNotchTelemetry {
        let mut bands = [BandTelemetry::default(); MAX_BANDS];
        let mut active_band_count = 0usize;
        let mut peak_reduction_db = 0.0;
        let mut i = 0;
        while i < self.config.band_count {
            let t = self.bands[i].telemetry();
            bands[i] = t;
            if t.enabled {
                active_band_count += 1;
                if t.reduction_db > peak_reduction_db {
                    peak_reduction_db = t.reduction_db;
                }
            }
            i += 1;
        }
        DynamicNotchTelemetry {
            sample_rate_hz: self.config.sample_rate_hz,
            active_band_count,
            global_bypass: self.config.global_bypass,
            peak_reduction_db,
            bands,
        }
    }

    pub fn estimate_band_magnitude_db(
        &self,
        index: usize,
        probe_freq_hz: f64,
    ) -> Result<f64, DynamicNotchError> {
        if index >= self.config.band_count {
            return Err(DynamicNotchError::InvalidBandIndex);
        }
        let max_freq = self.config.sample_rate_hz * MAX_NYQUIST_RATIO;
        if !probe_freq_hz.is_finite()
            || probe_freq_hz < MIN_FREQUENCY_HZ
            || probe_freq_hz > max_freq
        {
            return Err(DynamicNotchError::InvalidFrequency);
        }
        let band = &self.bands[index];
        if !band.config.enabled || band.reduction_db <= MIN_CUT_EPSILON_DB {
            return Ok(0.0);
        }
        let g0 = band.notch_coeffs.g;
        let g_probe = tan_f64(PI * probe_freq_hz / self.config.sample_rate_hz);
        let omega = g_probe / g0;
        let k = band.notch_coeffs.k;
        let gain_lin = db_to_linear(-band.reduction_db);
        let real_part = 1.0 - omega * omega;
        let imag_part = k * omega;
        let num_imag = gain_lin * imag_part;
        let num_mag_sq = real_part * real_part + num_imag * num_imag;
        let den_mag_sq = real_part * real_part + imag_part * imag_part;
        let mag_sq = if den_mag_sq > 0.0 {
            num_mag_sq / den_mag_sq
        } else {
            1.0
        };
        Ok(10.0 * log10_f64(max_f64(mag_sq, MIN_LINEAR_LEVEL * MIN_LINEAR_LEVEL)))
    }
}

fn compute_soft_knee_reduction_db(
    level_db: f64,
    threshold_db: f64,
    ratio: f64,
    knee_db: f64,
    max_cut_db: f64,
) -> f64 {
    if max_cut_db <= MIN_CUT_EPSILON_DB || ratio <= 1.0 {
        return 0.0;
    }
    let overshoot = level_db - threshold_db;
    let slope = 1.0 - 1.0 / ratio;
    let half_knee = 0.5 * knee_db;
    let raw_reduction = if knee_db > 0.0 && overshoot > -half_knee && overshoot < half_knee {
        let delta = overshoot + half_knee;
        slope * (delta * delta) / (2.0 * knee_db)
    } else if overshoot >= half_knee {
        slope * overshoot
    } else {
        0.0
    };
    clamp_f64(raw_reduction, 0.0, max_cut_db)
}

fn time_ms_to_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    let time_s = max_f64(time_ms * 0.001, 1.0e-6);
    exp_f64(-1.0 / (time_s * sample_rate_hz))
}

fn sanitize_sample(sample: f64) -> f64 {
    if sample.is_finite() {
        flush_denormal(sample)
    } else {
        0.0
    }
}

fn flush_denormal(value: f64) -> f64 {
    if abs_f64(value) < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a >= b { a } else { b }
}

fn clamp_f64(x: f64, low: f64, high: f64) -> f64 {
    if x < low {
        low
    } else if x > high {
        high
    } else {
        x
    }
}

fn db_to_linear(db: f64) -> f64 {
    exp_f64(db * DB_TO_LN_FACTOR)
}

fn linear_to_db(linear: f64) -> f64 {
    LN_TO_DB_FACTOR * ln_f64(max_f64(linear, MIN_LINEAR_LEVEL))
}

fn sin_cos_f64(angle: f64) -> (f64, f64) {
    let mut x = angle;
    let wraps = (x / TAU) as i64;
    x -= (wraps as f64) * TAU;
    if x > PI {
        x -= TAU;
    } else if x < -PI {
        x += TAU;
    }
    let mut sign_cos = 1.0;
    if x > HALF_PI {
        x = PI - x;
        sign_cos = -1.0;
    } else if x < -HALF_PI {
        x = -PI - x;
        sign_cos = -1.0;
    }
    let x2 = x * x;
    let sin_val = x
        * (1.0
            - x2 / 6.0
                * (1.0
                    - x2 / 20.0
                        * (1.0
                            - x2 / 42.0
                                * (1.0 - x2 / 72.0 * (1.0 - x2 / 110.0 * (1.0 - x2 / 156.0))))));
    let cos_val = sign_cos
        * (1.0
            - x2 / 2.0
                * (1.0
                    - x2 / 12.0
                        * (1.0
                            - x2 / 30.0
                                * (1.0 - x2 / 56.0 * (1.0 - x2 / 90.0 * (1.0 - x2 / 132.0))))));
    (sin_val, cos_val)
}

fn tan_f64(angle: f64) -> f64 {
    let (s, c) = sin_cos_f64(angle);
    if abs_f64(c) < 1.0e-6 {
        if s >= 0.0 { 1.0e6 } else { -1.0e6 }
    } else {
        s / c
    }
}

fn exp_f64(x: f64) -> f64 {
    let clamped = clamp_f64(x, -EXP_CLAMP, EXP_CLAMP);
    let scaled = clamped / LN2;
    let k = if scaled >= 0.0 {
        (scaled + 0.5) as i64
    } else {
        (scaled - 0.5) as i64
    };
    let r = clamped - (k as f64) * LN2;
    let r2 = r * r;
    let poly = 1.0
        + r
        + r2 * (0.5
            + r * (1.0 / 6.0
                + r * (1.0 / 24.0
                    + r * (1.0 / 120.0
                        + r * (1.0 / 720.0
                            + r * (1.0 / 5_040.0
                                + r * (1.0 / 40_320.0
                                    + r * (1.0 / 362_880.0 + r * (1.0 / 3_628_800.0)))))))));
    let exp_biased = k + 1_023;
    if exp_biased <= 0 {
        return 0.0;
    }
    if exp_biased >= 2_047 {
        return f64::from_bits(0x7fefffffffffffff);
    }
    let scale = f64::from_bits((exp_biased as u64) << 52);
    poly * scale
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return -EXP_CLAMP;
    }
    let bits = x.to_bits();
    let exp_bits = ((bits >> 52) & 0x7ff) as i64;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let exp = exp_bits - 1_023;
    let m = f64::from_bits(mant_bits);
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut sum = 1.0;
    let mut term = 1.0;
    let mut n = 1u32;
    while n <= 9 {
        term *= y2;
        sum += term / ((2 * n + 1) as f64);
        n += 1;
    }
    (exp as f64) * LN2 + 2.0 * y * sum
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN10
}
