use core::fmt;

const MAX_LOOKAHEAD_SAMPLES: usize = 256;
const SPECTRAL_BAND_COUNT: usize = 8;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_DB: f32 = -120.0;
const MAX_DB: f32 = 0.0;
const DENORMAL_FLOOR: f32 = 1e-24;
const MIN_LINEAR_LEVEL: f32 = 1e-6;
const LN_2: f32 = core::f32::consts::LN_2;
const LN_10: f32 = core::f32::consts::LN_10;
const LOG2_E: f32 = core::f32::consts::LOG2_E;
const LOG10_E: f32 = core::f32::consts::LOG10_E;
const TWO_PI: f32 = core::f32::consts::TAU;

const BAND_SPLIT_FREQS_HZ: [f32; SPECTRAL_BAND_COUNT - 1] =
    [100.0, 220.0, 480.0, 1_050.0, 2_300.0, 5_000.0, 10_500.0];

pub fn max_lookahead_samples() -> usize {
    MAX_LOOKAHEAD_SAMPLES
}

pub fn spectral_band_count() -> usize {
    SPECTRAL_BAND_COUNT
}

pub fn min_sample_rate_hz() -> f32 {
    MIN_SAMPLE_RATE_HZ
}

pub fn max_sample_rate_hz() -> f32 {
    MAX_SAMPLE_RATE_HZ
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum NoiseGateError {
    InvalidSampleRate,
    InvalidThresholdRange,
    HysteresisOrderInverted,
    InvalidAttackMs,
    InvalidHoldMs,
    InvalidReleaseMs,
    InvalidFloorDb,
    InvalidLookaheadSamples,
    InvalidKneeDb,
    InvalidSidechainHpf,
    InvalidSidechainLpf,
    SidechainBandInverted,
    InvalidSpectralOversubtract,
    InvalidSpectralSmoothing,
    InvalidSpectralFloorDb,
    InvalidNoiseProfileSample,
    BufferLengthMismatch,
}

impl NoiseGateError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率超出允许范围（8000 至 384000 赫兹）",
            Self::InvalidThresholdRange => "门限电平超出允许范围（-100 至 0 分贝）",
            Self::HysteresisOrderInverted => "闭合门限必须小于或等于开启门限",
            Self::InvalidAttackMs => "起音时间超出允许范围（0.05 至 200 毫秒）",
            Self::InvalidHoldMs => "保持时间超出允许范围（0 至 2000 毫秒）",
            Self::InvalidReleaseMs => "释放时间超出允许范围（1 至 5000 毫秒）",
            Self::InvalidFloorDb => "衰减底噪超出允许范围（-96 至 0 分贝）",
            Self::InvalidLookaheadSamples => "前瞻采样数超出上限（0 至 256）",
            Self::InvalidKneeDb => "软拐点宽度超出允许范围（0 至 24 分贝）",
            Self::InvalidSidechainHpf => "侧链高通频率超出允许范围（0 或 20 至 2000 赫兹）",
            Self::InvalidSidechainLpf => "侧链低通频率超出允许范围（0 或 500 至 20000 赫兹）",
            Self::SidechainBandInverted => "侧链高通频率必须低于侧链低通频率",
            Self::InvalidSpectralOversubtract => "频谱门限过减系数超出允许范围（0.5 至 4.0）",
            Self::InvalidSpectralSmoothing => "频谱门限平滑系数超出允许范围（0.0 至 0.99）",
            Self::InvalidSpectralFloorDb => "频谱门限底噪超出允许范围（-60 至 0 分贝）",
            Self::InvalidNoiseProfileSample => "噪声特征样本包含非有限或负数电平",
            Self::BufferLengthMismatch => "输入与输出音频缓冲区长度不一致",
        }
    }
}

impl fmt::Display for NoiseGateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum GateState {
    Closed,
    Attacking,
    Open,
    Holding,
    Releasing,
}

impl GateState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Closed => "已闭合",
            Self::Attacking => "开启中",
            Self::Open => "已开启",
            Self::Holding => "保持中",
            Self::Releasing => "释放中",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct NoiseGateConfig {
    pub sample_rate_hz: f32,
    pub open_threshold_db: f32,
    pub close_threshold_db: f32,
    pub attack_ms: f32,
    pub hold_ms: f32,
    pub release_ms: f32,
    pub floor_db: f32,
    pub lookahead_samples: usize,
    pub knee_db: f32,
    pub sidechain_hpf_hz: f32,
    pub sidechain_lpf_hz: f32,
    pub spectral_gate_enabled: bool,
    pub spectral_oversubtract: f32,
    pub spectral_smoothing: f32,
    pub spectral_floor_db: f32,
    pub stereo_link: bool,
}

impl Default for NoiseGateConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            open_threshold_db: -36.0,
            close_threshold_db: -42.0,
            attack_ms: 2.0,
            hold_ms: 50.0,
            release_ms: 120.0,
            floor_db: -60.0,
            lookahead_samples: 32,
            knee_db: 6.0,
            sidechain_hpf_hz: 80.0,
            sidechain_lpf_hz: 12_000.0,
            spectral_gate_enabled: true,
            spectral_oversubtract: 1.5,
            spectral_smoothing: 0.85,
            spectral_floor_db: -24.0,
            stereo_link: true,
        }
    }
}

impl NoiseGateConfig {
    pub fn hysteresis_db(&self) -> f32 {
        (self.open_threshold_db - self.close_threshold_db).max(0.0)
    }

    pub fn validate(&self) -> Result<(), NoiseGateError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(NoiseGateError::InvalidSampleRate);
        }
        if !self.open_threshold_db.is_finite()
            || !self.close_threshold_db.is_finite()
            || self.open_threshold_db < -100.0
            || self.open_threshold_db > MAX_DB
            || self.close_threshold_db < -100.0
            || self.close_threshold_db > MAX_DB
        {
            return Err(NoiseGateError::InvalidThresholdRange);
        }
        if self.close_threshold_db > self.open_threshold_db {
            return Err(NoiseGateError::HysteresisOrderInverted);
        }
        if !self.attack_ms.is_finite() || self.attack_ms < 0.05 || self.attack_ms > 200.0 {
            return Err(NoiseGateError::InvalidAttackMs);
        }
        if !self.hold_ms.is_finite() || self.hold_ms < 0.0 || self.hold_ms > 2_000.0 {
            return Err(NoiseGateError::InvalidHoldMs);
        }
        if !self.release_ms.is_finite() || self.release_ms < 1.0 || self.release_ms > 5_000.0 {
            return Err(NoiseGateError::InvalidReleaseMs);
        }
        if !self.floor_db.is_finite() || self.floor_db < -96.0 || self.floor_db > MAX_DB {
            return Err(NoiseGateError::InvalidFloorDb);
        }
        if self.lookahead_samples > MAX_LOOKAHEAD_SAMPLES {
            return Err(NoiseGateError::InvalidLookaheadSamples);
        }
        if !self.knee_db.is_finite() || self.knee_db < 0.0 || self.knee_db > 24.0 {
            return Err(NoiseGateError::InvalidKneeDb);
        }
        if !self.sidechain_hpf_hz.is_finite()
            || (self.sidechain_hpf_hz != 0.0
                && (self.sidechain_hpf_hz < 20.0 || self.sidechain_hpf_hz > 2_000.0))
        {
            return Err(NoiseGateError::InvalidSidechainHpf);
        }
        if !self.sidechain_lpf_hz.is_finite()
            || (self.sidechain_lpf_hz != 0.0
                && (self.sidechain_lpf_hz < 500.0 || self.sidechain_lpf_hz > 20_000.0))
        {
            return Err(NoiseGateError::InvalidSidechainLpf);
        }
        if self.sidechain_hpf_hz > 0.0
            && self.sidechain_lpf_hz > 0.0
            && self.sidechain_hpf_hz >= self.sidechain_lpf_hz
        {
            return Err(NoiseGateError::SidechainBandInverted);
        }
        if !self.spectral_oversubtract.is_finite()
            || self.spectral_oversubtract < 0.5
            || self.spectral_oversubtract > 4.0
        {
            return Err(NoiseGateError::InvalidSpectralOversubtract);
        }
        if !self.spectral_smoothing.is_finite()
            || self.spectral_smoothing < 0.0
            || self.spectral_smoothing > 0.99
        {
            return Err(NoiseGateError::InvalidSpectralSmoothing);
        }
        if !self.spectral_floor_db.is_finite()
            || self.spectral_floor_db < -60.0
            || self.spectral_floor_db > MAX_DB
        {
            return Err(NoiseGateError::InvalidSpectralFloorDb);
        }
        Ok(())
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct NoiseGateTelemetry {
    pub state: GateState,
    pub detector_db: f32,
    pub gain_linear: f32,
    pub gain_reduction_db: f32,
    pub open_transitions: u64,
    pub close_transitions: u64,
    pub band_gains: [f32; SPECTRAL_BAND_COUNT],
    pub band_noise_floor_db: [f32; SPECTRAL_BAND_COUNT],
    pub sanitized_events: u64,
    pub is_learning: bool,
}

#[derive(Copy, Clone, Debug)]
struct OnePoleFilter {
    coeff: f32,
    state: f32,
}

impl OnePoleFilter {
    fn new(coeff: f32) -> Self {
        Self {
            coeff: clamp_f32(coeff, 0.0, 0.999_99),
            state: 0.0,
        }
    }

    fn set_cutoff_hz(&mut self, cutoff_hz: f32, sample_rate_hz: f32) {
        if cutoff_hz <= 0.0 || sample_rate_hz <= 0.0 {
            self.coeff = 0.0;
            return;
        }
        let nyquist = sample_rate_hz * 0.49;
        let clamped_hz = clamp_f32(cutoff_hz, 1.0, nyquist);
        let omega = TWO_PI * clamped_hz / sample_rate_hz;
        self.coeff = clamp_f32(exp_approx_f32(-omega), 0.0, 0.999_99);
    }

    fn reset(&mut self) {
        self.state = 0.0;
    }

    fn process_lp(&mut self, input: f32) -> f32 {
        let out = (1.0 - self.coeff) * input + self.coeff * self.state;
        self.state = flush_denormal(out);
        self.state
    }

    fn process_hp(&mut self, input: f32) -> f32 {
        let lp = self.process_lp(input);
        flush_denormal(input - lp)
    }
}

#[derive(Copy, Clone, Debug)]
struct LookaheadBuffer {
    data: [f32; MAX_LOOKAHEAD_SAMPLES],
    write_pos: usize,
    delay_samples: usize,
}

impl LookaheadBuffer {
    fn new(delay_samples: usize) -> Self {
        Self {
            data: [0.0; MAX_LOOKAHEAD_SAMPLES],
            write_pos: 0,
            delay_samples: delay_samples.min(MAX_LOOKAHEAD_SAMPLES),
        }
    }

    fn set_delay(&mut self, delay_samples: usize) {
        self.delay_samples = delay_samples.min(MAX_LOOKAHEAD_SAMPLES);
    }

    fn reset(&mut self) {
        self.data = [0.0; MAX_LOOKAHEAD_SAMPLES];
        self.write_pos = 0;
    }

    fn process(&mut self, input: f32) -> f32 {
        if self.delay_samples == 0 {
            return input;
        }
        let read_pos =
            (self.write_pos + MAX_LOOKAHEAD_SAMPLES - self.delay_samples) % MAX_LOOKAHEAD_SAMPLES;
        let delayed = self.data[read_pos];
        self.data[self.write_pos] = input;
        self.write_pos = (self.write_pos + 1) % MAX_LOOKAHEAD_SAMPLES;
        delayed
    }
}

#[derive(Copy, Clone, Debug)]
struct SpectralGateBank {
    lp_filters: [OnePoleFilter; SPECTRAL_BAND_COUNT - 1],
    band_env: [f32; SPECTRAL_BAND_COUNT],
    noise_floor: [f32; SPECTRAL_BAND_COUNT],
    band_gain: [f32; SPECTRAL_BAND_COUNT],
    env_attack_coeff: f32,
    env_release_coeff: f32,
}

impl SpectralGateBank {
    fn new(sample_rate_hz: f32) -> Self {
        let mut lp_filters = [OnePoleFilter::new(0.0); SPECTRAL_BAND_COUNT - 1];
        for (idx, freq) in BAND_SPLIT_FREQS_HZ.iter().enumerate() {
            lp_filters[idx].set_cutoff_hz(*freq, sample_rate_hz);
        }
        Self {
            lp_filters,
            band_env: [0.0; SPECTRAL_BAND_COUNT],
            noise_floor: [db_to_linear(-54.0); SPECTRAL_BAND_COUNT],
            band_gain: [1.0; SPECTRAL_BAND_COUNT],
            env_attack_coeff: one_pole_coeff_from_ms(3.0, sample_rate_hz),
            env_release_coeff: one_pole_coeff_from_ms(45.0, sample_rate_hz),
        }
    }

    fn update_sample_rate(&mut self, sample_rate_hz: f32) {
        for (idx, freq) in BAND_SPLIT_FREQS_HZ.iter().enumerate() {
            self.lp_filters[idx].set_cutoff_hz(*freq, sample_rate_hz);
        }
        self.env_attack_coeff = one_pole_coeff_from_ms(3.0, sample_rate_hz);
        self.env_release_coeff = one_pole_coeff_from_ms(45.0, sample_rate_hz);
    }

    fn reset_state(&mut self) {
        for filter in &mut self.lp_filters {
            filter.reset();
        }
        self.band_env = [0.0; SPECTRAL_BAND_COUNT];
        self.band_gain = [1.0; SPECTRAL_BAND_COUNT];
    }

    fn reset_noise_profile(&mut self) {
        self.noise_floor = [db_to_linear(-54.0); SPECTRAL_BAND_COUNT];
    }

    fn set_noise_profile(&mut self, profile: &[f32; SPECTRAL_BAND_COUNT]) {
        self.noise_floor = *profile;
    }

    fn noise_profile(&self) -> &[f32; SPECTRAL_BAND_COUNT] {
        &self.noise_floor
    }

    fn split_bands(&mut self, input: f32) -> [f32; SPECTRAL_BAND_COUNT] {
        let mut bands = [0.0; SPECTRAL_BAND_COUNT];
        let mut prev_lp = 0.0;
        for (idx, filter) in self.lp_filters.iter_mut().enumerate() {
            let lp = filter.process_lp(input);
            bands[idx] = lp - prev_lp;
            prev_lp = lp;
        }
        bands[SPECTRAL_BAND_COUNT - 1] = input - prev_lp;
        bands
    }

    fn process_sample(
        &mut self,
        input: f32,
        oversubtract: f32,
        smoothing: f32,
        floor_linear: f32,
        learning: bool,
    ) -> f32 {
        let bands = self.split_bands(input);
        let mut sum = 0.0;
        let learn_coeff = 0.995;
        for (idx, band_sample) in bands.iter().enumerate() {
            let level = abs_f32(*band_sample);
            let env_prev = self.band_env[idx];
            let env_coeff = if level > env_prev {
                self.env_attack_coeff
            } else {
                self.env_release_coeff
            };
            let env_next = flush_denormal(env_coeff * env_prev + (1.0 - env_coeff) * level);
            self.band_env[idx] = env_next;

            if learning {
                self.noise_floor[idx] = flush_denormal(
                    learn_coeff * self.noise_floor[idx] + (1.0 - learn_coeff) * env_next,
                );
            }

            let threshold = (self.noise_floor[idx] * oversubtract).max(MIN_LINEAR_LEVEL);
            let target_gain = if env_next >= threshold {
                1.0
            } else {
                let ratio = env_next / threshold;
                let shaped = ratio * ratio;
                clamp_f32(shaped, floor_linear, 1.0)
            };

            let smoothed =
                flush_denormal(smoothing * self.band_gain[idx] + (1.0 - smoothing) * target_gain);
            self.band_gain[idx] = clamp_f32(smoothed, floor_linear, 1.0);
            sum += *band_sample * self.band_gain[idx];
        }
        flush_denormal(sum)
    }

    fn noise_floor_db(&self) -> [f32; SPECTRAL_BAND_COUNT] {
        let mut out = [MIN_DB; SPECTRAL_BAND_COUNT];
        for (idx, val) in self.noise_floor.iter().enumerate() {
            out[idx] = linear_to_db(*val);
        }
        out
    }
}

#[derive(Copy, Clone, Debug)]
pub struct NoiseGateHysteresisDsp {
    config: NoiseGateConfig,
    attack_coeff: f32,
    release_coeff: f32,
    detector_attack_coeff: f32,
    detector_release_coeff: f32,
    floor_linear: f32,
    spectral_floor_linear: f32,
    hold_samples: u32,
    hold_counter: u32,
    sidechain_hpf: OnePoleFilter,
    sidechain_lpf: OnePoleFilter,
    lookahead_left: LookaheadBuffer,
    lookahead_right: LookaheadBuffer,
    spectral_left: SpectralGateBank,
    spectral_right: SpectralGateBank,
    detector_env: f32,
    gate_gain: f32,
    state: GateState,
    open_transitions: u64,
    close_transitions: u64,
    sanitized_events: u64,
    bypassed: bool,
    learning: bool,
}

impl NoiseGateHysteresisDsp {
    pub fn new(config: NoiseGateConfig) -> Result<Self, NoiseGateError> {
        config.validate()?;
        let mut sidechain_hpf = OnePoleFilter::new(0.0);
        let mut sidechain_lpf = OnePoleFilter::new(0.0);
        sidechain_hpf.set_cutoff_hz(config.sidechain_hpf_hz, config.sample_rate_hz);
        sidechain_lpf.set_cutoff_hz(config.sidechain_lpf_hz, config.sample_rate_hz);
        let floor_linear = db_to_linear(config.floor_db);
        let spectral_floor_linear = db_to_linear(config.spectral_floor_db);
        let hold_samples = ms_to_samples(config.hold_ms, config.sample_rate_hz);

        Ok(Self {
            config,
            attack_coeff: one_pole_coeff_from_ms(config.attack_ms, config.sample_rate_hz),
            release_coeff: one_pole_coeff_from_ms(config.release_ms, config.sample_rate_hz),
            detector_attack_coeff: one_pole_coeff_from_ms(0.5, config.sample_rate_hz),
            detector_release_coeff: one_pole_coeff_from_ms(25.0, config.sample_rate_hz),
            floor_linear,
            spectral_floor_linear,
            hold_samples,
            hold_counter: 0,
            sidechain_hpf,
            sidechain_lpf,
            lookahead_left: LookaheadBuffer::new(config.lookahead_samples),
            lookahead_right: LookaheadBuffer::new(config.lookahead_samples),
            spectral_left: SpectralGateBank::new(config.sample_rate_hz),
            spectral_right: SpectralGateBank::new(config.sample_rate_hz),
            detector_env: 0.0,
            gate_gain: floor_linear,
            state: GateState::Closed,
            open_transitions: 0,
            close_transitions: 0,
            sanitized_events: 0,
            bypassed: false,
            learning: false,
        })
    }

    pub fn set_config(&mut self, config: NoiseGateConfig) -> Result<(), NoiseGateError> {
        config.validate()?;
        self.attack_coeff = one_pole_coeff_from_ms(config.attack_ms, config.sample_rate_hz);
        self.release_coeff = one_pole_coeff_from_ms(config.release_ms, config.sample_rate_hz);
        self.detector_attack_coeff = one_pole_coeff_from_ms(0.5, config.sample_rate_hz);
        self.detector_release_coeff = one_pole_coeff_from_ms(25.0, config.sample_rate_hz);
        self.floor_linear = db_to_linear(config.floor_db);
        self.spectral_floor_linear = db_to_linear(config.spectral_floor_db);
        self.hold_samples = ms_to_samples(config.hold_ms, config.sample_rate_hz);
        self.sidechain_hpf
            .set_cutoff_hz(config.sidechain_hpf_hz, config.sample_rate_hz);
        self.sidechain_lpf
            .set_cutoff_hz(config.sidechain_lpf_hz, config.sample_rate_hz);
        self.lookahead_left.set_delay(config.lookahead_samples);
        self.lookahead_right.set_delay(config.lookahead_samples);
        self.spectral_left.update_sample_rate(config.sample_rate_hz);
        self.spectral_right
            .update_sample_rate(config.sample_rate_hz);
        self.config = config;
        Ok(())
    }

    pub fn config(&self) -> &NoiseGateConfig {
        &self.config
    }

    pub fn reset(&mut self) {
        self.hold_counter = 0;
        self.sidechain_hpf.reset();
        self.sidechain_lpf.reset();
        self.lookahead_left.reset();
        self.lookahead_right.reset();
        self.spectral_left.reset_state();
        self.spectral_right.reset_state();
        self.detector_env = 0.0;
        self.gate_gain = self.floor_linear;
        self.state = GateState::Closed;
        self.open_transitions = 0;
        self.close_transitions = 0;
        self.sanitized_events = 0;
    }

    pub fn reset_noise_profile(&mut self) {
        self.spectral_left.reset_noise_profile();
        self.spectral_right.reset_noise_profile();
    }

    pub fn set_noise_profile(
        &mut self,
        profile_linear: &[f32; SPECTRAL_BAND_COUNT],
    ) -> Result<(), NoiseGateError> {
        for sample in profile_linear {
            if !sample.is_finite() || *sample < 0.0 {
                return Err(NoiseGateError::InvalidNoiseProfileSample);
            }
        }
        self.spectral_left.set_noise_profile(profile_linear);
        self.spectral_right.set_noise_profile(profile_linear);
        Ok(())
    }

    pub fn noise_profile(&self) -> &[f32; SPECTRAL_BAND_COUNT] {
        self.spectral_left.noise_profile()
    }

    pub fn set_bypassed(&mut self, bypassed: bool) {
        self.bypassed = bypassed;
    }

    pub fn is_bypassed(&self) -> bool {
        self.bypassed
    }

    pub fn set_noise_learn(&mut self, enabled: bool) {
        self.learning = enabled;
    }

    pub fn is_noise_learning(&self) -> bool {
        self.learning
    }

    pub fn process_sample_mono(&mut self, input: f32) -> f32 {
        self.process_sample_with_sidechain_mono(input, input)
    }

    pub fn process_sample_with_sidechain_mono(&mut self, input: f32, sidechain: f32) -> f32 {
        let clean_in = self.sanitize_and_count(input);
        let clean_sc = self.sanitize_and_count(sidechain);
        if self.bypassed {
            return clean_in;
        }
        let filtered_sc = self.filter_sidechain(clean_sc);
        let gain = self.advance_gate(abs_f32(filtered_sc));
        let delayed = self.lookahead_left.process(clean_in);
        let denoised = if self.config.spectral_gate_enabled {
            self.spectral_left.process_sample(
                delayed,
                self.config.spectral_oversubtract,
                self.config.spectral_smoothing,
                self.spectral_floor_linear,
                self.learning,
            )
        } else {
            delayed
        };
        flush_denormal(denoised * gain)
    }

    pub fn process_sample_stereo(&mut self, left: f32, right: f32) -> (f32, f32) {
        let clean_l = self.sanitize_and_count(left);
        let clean_r = self.sanitize_and_count(right);
        if self.bypassed {
            return (clean_l, clean_r);
        }
        let key_raw = if self.config.stereo_link {
            let abs_l = abs_f32(clean_l);
            let abs_r = abs_f32(clean_r);
            abs_l.max(abs_r)
        } else {
            abs_f32(0.5 * (clean_l + clean_r))
        };
        let filtered_key = self.filter_sidechain(key_raw);
        let gain = self.advance_gate(abs_f32(filtered_key));
        let delayed_l = self.lookahead_left.process(clean_l);
        let delayed_r = self.lookahead_right.process(clean_r);
        let (out_l, out_r) = if self.config.spectral_gate_enabled {
            (
                self.spectral_left.process_sample(
                    delayed_l,
                    self.config.spectral_oversubtract,
                    self.config.spectral_smoothing,
                    self.spectral_floor_linear,
                    self.learning,
                ),
                self.spectral_right.process_sample(
                    delayed_r,
                    self.config.spectral_oversubtract,
                    self.config.spectral_smoothing,
                    self.spectral_floor_linear,
                    self.learning,
                ),
            )
        } else {
            (delayed_l, delayed_r)
        };
        (flush_denormal(out_l * gain), flush_denormal(out_r * gain))
    }

    pub fn process_block_mono(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), NoiseGateError> {
        if input.len() != output.len() {
            return Err(NoiseGateError::BufferLengthMismatch);
        }
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            *dst = self.process_sample_mono(*src);
        }
        Ok(())
    }

    pub fn process_block_stereo(
        &mut self,
        left_in: &[f32],
        right_in: &[f32],
        left_out: &mut [f32],
        right_out: &mut [f32],
    ) -> Result<(), NoiseGateError> {
        if left_in.len() != right_in.len()
            || left_in.len() != left_out.len()
            || left_in.len() != right_out.len()
        {
            return Err(NoiseGateError::BufferLengthMismatch);
        }
        for i in 0..left_in.len() {
            let (l, r) = self.process_sample_stereo(left_in[i], right_in[i]);
            left_out[i] = l;
            right_out[i] = r;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> NoiseGateTelemetry {
        NoiseGateTelemetry {
            state: self.state,
            detector_db: linear_to_db(self.detector_env),
            gain_linear: self.gate_gain,
            gain_reduction_db: linear_to_db(self.gate_gain),
            open_transitions: self.open_transitions,
            close_transitions: self.close_transitions,
            band_gains: self.spectral_left.band_gain,
            band_noise_floor_db: self.spectral_left.noise_floor_db(),
            sanitized_events: self.sanitized_events,
            is_learning: self.learning,
        }
    }

    fn sanitize_and_count(&mut self, value: f32) -> f32 {
        if !value.is_finite() {
            self.sanitized_events = self.sanitized_events.saturating_add(1);
            return 0.0;
        }
        flush_denormal(value)
    }

    fn filter_sidechain(&mut self, value: f32) -> f32 {
        let mut x = value;
        if self.config.sidechain_hpf_hz > 0.0 {
            x = self.sidechain_hpf.process_hp(x);
        }
        if self.config.sidechain_lpf_hz > 0.0 {
            x = self.sidechain_lpf.process_lp(x);
        }
        x
    }

    fn advance_gate(&mut self, detector_abs: f32) -> f32 {
        let det_coeff = if detector_abs > self.detector_env {
            self.detector_attack_coeff
        } else {
            self.detector_release_coeff
        };
        self.detector_env =
            flush_denormal(det_coeff * self.detector_env + (1.0 - det_coeff) * detector_abs);
        let level_db = linear_to_db(self.detector_env);
        let open_db = self.config.open_threshold_db;
        let close_db = self.config.close_threshold_db;

        match self.state {
            GateState::Closed => {
                if level_db >= open_db {
                    self.state = GateState::Attacking;
                    self.hold_counter = self.hold_samples;
                    self.open_transitions = self.open_transitions.saturating_add(1);
                }
            }
            GateState::Attacking => {
                if level_db < close_db {
                    if self.hold_samples > 0 {
                        self.state = GateState::Holding;
                        self.hold_counter = self.hold_samples;
                    } else {
                        self.state = GateState::Releasing;
                        self.close_transitions = self.close_transitions.saturating_add(1);
                    }
                } else if self.gate_gain >= 0.995 {
                    self.state = GateState::Open;
                    self.gate_gain = 1.0;
                }
            }
            GateState::Open => {
                if level_db < close_db {
                    if self.hold_samples > 0 {
                        self.state = GateState::Holding;
                        self.hold_counter = self.hold_samples;
                    } else {
                        self.state = GateState::Releasing;
                        self.close_transitions = self.close_transitions.saturating_add(1);
                    }
                }
            }
            GateState::Holding => {
                if level_db >= open_db {
                    self.state = GateState::Open;
                    self.hold_counter = self.hold_samples;
                } else if self.hold_counter > 0 {
                    self.hold_counter -= 1;
                } else {
                    self.state = GateState::Releasing;
                    self.close_transitions = self.close_transitions.saturating_add(1);
                }
            }
            GateState::Releasing => {
                if level_db >= open_db {
                    self.state = GateState::Attacking;
                    self.hold_counter = self.hold_samples;
                    self.open_transitions = self.open_transitions.saturating_add(1);
                } else if self.gate_gain <= self.floor_linear + 1e-4 {
                    self.state = GateState::Closed;
                    self.gate_gain = self.floor_linear;
                }
            }
        }

        let target_gain = match self.state {
            GateState::Attacking | GateState::Open | GateState::Holding => {
                self.compute_soft_knee_gain(level_db, 1.0)
            }
            GateState::Closed | GateState::Releasing => self.floor_linear,
        };

        let coeff = if target_gain > self.gate_gain {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        let next_gain = coeff * self.gate_gain + (1.0 - coeff) * target_gain;
        self.gate_gain = clamp_f32(flush_denormal(next_gain), self.floor_linear, 1.0);
        self.gate_gain
    }

    fn compute_soft_knee_gain(&self, level_db: f32, active_target: f32) -> f32 {
        let knee = self.config.knee_db;
        if knee <= 0.0 || matches!(self.state, GateState::Open | GateState::Holding) {
            return active_target;
        }
        let half_knee = 0.5 * knee;
        let open_db = self.config.open_threshold_db;
        if level_db >= open_db + half_knee {
            return active_target;
        }
        if level_db <= open_db - half_knee {
            return self.floor_linear;
        }
        let t = (level_db - (open_db - half_knee)) / knee;
        let blend = t * t * (3.0 - 2.0 * t);
        self.floor_linear + (active_target - self.floor_linear) * blend
    }
}

fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn abs_f32(x: f32) -> f32 {
    f32::from_bits(x.to_bits() & 0x7fff_ffff)
}

fn flush_denormal(x: f32) -> f32 {
    if !x.is_finite() || abs_f32(x) < DENORMAL_FLOOR {
        0.0
    } else {
        x
    }
}

fn floor_f32(x: f32) -> f32 {
    let i = x as i32;
    let f = i as f32;
    if f > x { f - 1.0 } else { f }
}

fn exp_approx_f32(x: f32) -> f32 {
    let xc = clamp_f32(x, -87.0, 88.0);
    let y = xc * LOG2_E;
    let k = floor_f32(y + 0.5) as i32;
    let r = (y - k as f32) * LN_2;
    let poly = 1.0 + r * (1.0 + r * (0.5 + r * (1.0 / 6.0 + r * (1.0 / 24.0 + r * (1.0 / 120.0)))));
    let scale_bits = ((k + 127) as u32) << 23;
    poly * f32::from_bits(scale_bits)
}

fn ln_approx_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return MIN_DB;
    }
    let bits = x.to_bits();
    let mut exponent = ((bits >> 23) & 0xff) as i32 - 127;
    let mut mantissa = f32::from_bits((bits & 0x007f_ffff) | 0x3f80_0000);
    if mantissa > core::f32::consts::SQRT_2 {
        mantissa *= 0.5;
        exponent += 1;
    }
    let u = (mantissa - 1.0) / (mantissa + 1.0);
    let u2 = u * u;
    let poly = 1.0 + u2 * (1.0 / 3.0 + u2 * (1.0 / 5.0 + u2 * (1.0 / 7.0 + u2 / 9.0)));
    2.0 * u * poly + (exponent as f32) * LN_2
}

fn pow10_approx_f32(x: f32) -> f32 {
    exp_approx_f32(x * LN_10)
}

fn log10_approx_f32(x: f32) -> f32 {
    ln_approx_f32(x) * LOG10_E
}

pub fn db_to_linear(db: f32) -> f32 {
    if !db.is_finite() || db <= MIN_DB {
        0.0
    } else if db >= 24.0 {
        pow10_approx_f32(24.0 * 0.05)
    } else {
        pow10_approx_f32(db * 0.05)
    }
}

pub fn linear_to_db(linear: f32) -> f32 {
    let a = abs_f32(linear);
    if !a.is_finite() || a <= MIN_LINEAR_LEVEL {
        MIN_DB
    } else {
        (20.0 * log10_approx_f32(a)).clamp(MIN_DB, 24.0)
    }
}

pub fn one_pole_coeff_from_ms(ms: f32, sample_rate_hz: f32) -> f32 {
    if !ms.is_finite() || !sample_rate_hz.is_finite() || ms <= 0.0 || sample_rate_hz <= 0.0 {
        return 0.0;
    }
    let samples = ms * 0.001 * sample_rate_hz;
    if samples <= 1e-4 {
        return 0.0;
    }
    clamp_f32(exp_approx_f32(-1.0 / samples), 0.0, 0.999_999)
}

fn ms_to_samples(ms: f32, sample_rate_hz: f32) -> u32 {
    if !ms.is_finite() || !sample_rate_hz.is_finite() || ms <= 0.0 || sample_rate_hz <= 0.0 {
        return 0;
    }
    let raw = ms * 0.001 * sample_rate_hz;
    if raw >= u32::MAX as f32 {
        u32::MAX
    } else {
        raw as u32
    }
}

#[cfg(test)]
mod tests;
