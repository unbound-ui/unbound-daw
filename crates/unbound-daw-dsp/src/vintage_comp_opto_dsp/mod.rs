#[cfg(test)]
mod tests;

use core::error::Error;
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_PEAK_REDUCTION: f32 = 0.0;
const MAX_PEAK_REDUCTION: f32 = 100.0;
const MIN_GAIN_DB: f32 = -24.0;
const MAX_GAIN_DB: f32 = 24.0;
const MIN_MIX: f32 = 0.0;
const MAX_MIX: f32 = 1.0;
const MIN_HF_EMPHASIS: f32 = 0.0;
const MAX_HF_EMPHASIS: f32 = 100.0;
const MIN_STEREO_LINK: f32 = 0.0;
const MAX_STEREO_LINK: f32 = 1.0;
const MIN_TUBE_DRIVE: f32 = 0.0;
const MAX_TUBE_DRIVE: f32 = 1.0;
const MIN_SIDECHAIN_HPF_HZ: f32 = 20.0;
const MAX_SIDECHAIN_HPF_HZ: f32 = 400.0;

const OPTO_ATTACK_MS: f64 = 10.0;
const OPTO_SLOW_ATTACK_MS: f64 = 85.0;
const OPTO_FAST_RELEASE_MS: f64 = 60.0;
const OPTO_SLOW_RELEASE_BASE_MS: f64 = 480.0;
const OPTO_SLOW_RELEASE_MEMORY_MS: f64 = 4_520.0;
const MEMORY_CHARGE_MS: f64 = 420.0;
const MEMORY_DECAY_MS: f64 = 3_200.0;
const MEMORY_REF_GR_DB: f64 = 18.0;
const PARAM_SMOOTH_MS: f64 = 5.0;

const COMPRESS_RATIO: f64 = 3.2;
const LIMIT_RATIO: f64 = 12.0;
const COMPRESS_KNEE_DB: f64 = 10.0;
const LIMIT_KNEE_DB: f64 = 4.0;
const MAX_GR_DB: f64 = 36.0;
const PEAK_REDUCTION_THRESHOLD_SPAN_DB: f64 = 44.0;
const PEAK_REDUCTION_TOP_THRESHOLD_DB: f64 = -2.0;

const DETECTOR_FLOOR: f64 = 1.0e-12;
const DENORMAL_EPS: f64 = 1.0e-15;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const INV_LN_10: f64 = 0.434_294_481_903_251_8;
const TAU: f64 = core::f64::consts::TAU;
const HF_EMPHASIS_PIVOT_HZ: f64 = 2_200.0;
const HF_EMPHASIS_MAX_GAIN: f64 = 3.5;
const TUBE_SECOND_HARMONIC_SCALE: f64 = 0.06;
const TUBE_DRIVE_MAX_AMOUNT: f64 = 1.85;
const TUBE_DC_BLOCK_HZ: f64 = 18.0;
const PEAK_METER_DECAY_MS: f64 = 180.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptoCompError {
    InvalidSampleRate,
    InvalidPeakReduction,
    InvalidGainDb,
    InvalidMix,
    InvalidHfEmphasis,
    InvalidStereoLink,
    InvalidTubeDrive,
    InvalidSidechainHpfHz,
    ChannelBufferMismatch,
    OddInterleavedLength,
}

impl OptoCompError {
    pub const fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 至 384000 Hz 之间且为有限数值",
            Self::InvalidPeakReduction => "峰值衰减量无效，必须在 0.0 至 100.0 之间且为有限数值",
            Self::InvalidGainDb => "输出补偿增益无效，必须在 -24.0 dB 至 24.0 dB 之间且为有限数值",
            Self::InvalidMix => "干湿比无效，必须在 0.0 至 1.0 之间且为有限数值",
            Self::InvalidHfEmphasis => "高频预加重无效，必须在 0.0 至 100.0 之间且为有限数值",
            Self::InvalidStereoLink => "立体声联动系数无效，必须在 0.0 至 1.0 之间且为有限数值",
            Self::InvalidTubeDrive => "电子管激励无效，必须在 0.0 至 1.0 之间且为有限数值",
            Self::InvalidSidechainHpfHz => {
                "侧链高通频率无效，必须在 20.0 Hz 至 400.0 Hz 之间且为有限数值"
            }
            Self::ChannelBufferMismatch => "左右声道缓冲区长度不一致",
            Self::OddInterleavedLength => "交错立体声缓冲区长度必须为偶数",
        }
    }
}

impl fmt::Display for OptoCompError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for OptoCompError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum OptoCompMode {
    #[default]
    Compress,
    Limit,
}

impl OptoCompMode {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Compress => "光学压缩",
            Self::Limit => "光学限幅",
        }
    }

    const fn ratio(self) -> f64 {
        match self {
            Self::Compress => COMPRESS_RATIO,
            Self::Limit => LIMIT_RATIO,
        }
    }

    const fn knee_db(self) -> f64 {
        match self {
            Self::Compress => COMPRESS_KNEE_DB,
            Self::Limit => LIMIT_KNEE_DB,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OptoCompConfig {
    pub mode: OptoCompMode,
    pub peak_reduction: f32,
    pub gain_db: f32,
    pub mix: f32,
    pub hf_emphasis: f32,
    pub sidechain_hpf_hz: f32,
    pub stereo_link: f32,
    pub tube_drive: f32,
    pub bypass: bool,
}

impl Default for OptoCompConfig {
    fn default() -> Self {
        Self {
            mode: OptoCompMode::Compress,
            peak_reduction: 35.0,
            gain_db: 0.0,
            mix: 1.0,
            hf_emphasis: 25.0,
            sidechain_hpf_hz: 60.0,
            stereo_link: 1.0,
            tube_drive: 0.15,
            bypass: false,
        }
    }
}

impl OptoCompConfig {
    pub fn validate(&self) -> Result<(), OptoCompError> {
        if !is_in_range(self.peak_reduction, MIN_PEAK_REDUCTION, MAX_PEAK_REDUCTION) {
            return Err(OptoCompError::InvalidPeakReduction);
        }
        if !is_in_range(self.gain_db, MIN_GAIN_DB, MAX_GAIN_DB) {
            return Err(OptoCompError::InvalidGainDb);
        }
        if !is_in_range(self.mix, MIN_MIX, MAX_MIX) {
            return Err(OptoCompError::InvalidMix);
        }
        if !is_in_range(self.hf_emphasis, MIN_HF_EMPHASIS, MAX_HF_EMPHASIS) {
            return Err(OptoCompError::InvalidHfEmphasis);
        }
        if !is_in_range(
            self.sidechain_hpf_hz,
            MIN_SIDECHAIN_HPF_HZ,
            MAX_SIDECHAIN_HPF_HZ,
        ) {
            return Err(OptoCompError::InvalidSidechainHpfHz);
        }
        if !is_in_range(self.stereo_link, MIN_STEREO_LINK, MAX_STEREO_LINK) {
            return Err(OptoCompError::InvalidStereoLink);
        }
        if !is_in_range(self.tube_drive, MIN_TUBE_DRIVE, MAX_TUBE_DRIVE) {
            return Err(OptoCompError::InvalidTubeDrive);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct OptoCompTelemetry {
    pub gain_reduction_db_left: f32,
    pub gain_reduction_db_right: f32,
    pub gain_reduction_db_max: f32,
    pub memory_charge_left: f32,
    pub memory_charge_right: f32,
    pub fast_stage_db_left: f32,
    pub slow_stage_db_left: f32,
    pub effective_release_ms_left: f32,
    pub effective_release_ms_right: f32,
    pub peak_out_db_left: f32,
    pub peak_out_db_right: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct OptoCellState {
    env_fast_db: f64,
    env_slow_db: f64,
    memory_charge: f64,
    attack_coeff: f64,
    slow_attack_coeff: f64,
    fast_release_coeff: f64,
    memory_charge_coeff: f64,
    memory_decay_coeff: f64,
    sample_rate_hz: f64,
}

impl OptoCellState {
    pub fn new(sample_rate_hz: f64) -> Result<Self, OptoCompError> {
        validate_sample_rate(sample_rate_hz)?;
        let mut cell = Self {
            env_fast_db: 0.0,
            env_slow_db: 0.0,
            memory_charge: 0.0,
            attack_coeff: 0.0,
            slow_attack_coeff: 0.0,
            fast_release_coeff: 0.0,
            memory_charge_coeff: 0.0,
            memory_decay_coeff: 0.0,
            sample_rate_hz,
        };
        cell.recompute_coeffs();
        Ok(cell)
    }

    pub fn reset(&mut self) {
        self.env_fast_db = 0.0;
        self.env_slow_db = 0.0;
        self.memory_charge = 0.0;
    }

    pub fn update_sample_rate(&mut self, sample_rate_hz: f64) -> Result<(), OptoCompError> {
        validate_sample_rate(sample_rate_hz)?;
        self.sample_rate_hz = sample_rate_hz;
        self.recompute_coeffs();
        Ok(())
    }

    pub fn process_target_gr_db(&mut self, target_gr_db: f64) -> f64 {
        let target = sanitize_f64(target_gr_db).clamp(0.0, MAX_GR_DB);
        let memory_target = (target / MEMORY_REF_GR_DB).clamp(0.0, 1.0);
        let mem_coeff = if memory_target > self.memory_charge {
            self.memory_charge_coeff
        } else {
            self.memory_decay_coeff
        };
        self.memory_charge = mem_coeff * self.memory_charge + (1.0 - mem_coeff) * memory_target;
        self.memory_charge = flush_denormal(self.memory_charge).clamp(0.0, 1.0);

        let fast_coeff = if target > self.env_fast_db {
            self.attack_coeff
        } else {
            self.fast_release_coeff
        };
        self.env_fast_db = fast_coeff * self.env_fast_db + (1.0 - fast_coeff) * target;
        self.env_fast_db = flush_denormal(self.env_fast_db).clamp(0.0, MAX_GR_DB);

        let slow_release_ms = self.effective_release_ms();
        let slow_coeff = if target > self.env_slow_db {
            self.slow_attack_coeff
        } else {
            time_constant_coeff(slow_release_ms, self.sample_rate_hz)
        };
        self.env_slow_db = slow_coeff * self.env_slow_db + (1.0 - slow_coeff) * target;
        self.env_slow_db = flush_denormal(self.env_slow_db).clamp(0.0, MAX_GR_DB);

        self.env_fast_db.max(self.env_slow_db).clamp(0.0, MAX_GR_DB)
    }

    pub const fn memory_charge(&self) -> f64 {
        self.memory_charge
    }

    pub const fn fast_stage_db(&self) -> f64 {
        self.env_fast_db
    }

    pub const fn slow_stage_db(&self) -> f64 {
        self.env_slow_db
    }

    pub fn effective_release_ms(&self) -> f64 {
        OPTO_SLOW_RELEASE_BASE_MS + OPTO_SLOW_RELEASE_MEMORY_MS * self.memory_charge
    }

    fn recompute_coeffs(&mut self) {
        self.attack_coeff = time_constant_coeff(OPTO_ATTACK_MS, self.sample_rate_hz);
        self.slow_attack_coeff = time_constant_coeff(OPTO_SLOW_ATTACK_MS, self.sample_rate_hz);
        self.fast_release_coeff = time_constant_coeff(OPTO_FAST_RELEASE_MS, self.sample_rate_hz);
        self.memory_charge_coeff = time_constant_coeff(MEMORY_CHARGE_MS, self.sample_rate_hz);
        self.memory_decay_coeff = time_constant_coeff(MEMORY_DECAY_MS, self.sample_rate_hz);
    }
}

#[derive(Clone, Copy, Debug)]
struct SidechainFilter {
    hpf_lp_state: f64,
    hpf_coeff: f64,
    hf_lp_state: f64,
    hf_coeff: f64,
    hf_gain: f64,
}

impl SidechainFilter {
    fn new(sample_rate_hz: f64, hpf_hz: f64, hf_emphasis: f64) -> Self {
        let mut filter = Self {
            hpf_lp_state: 0.0,
            hpf_coeff: 0.0,
            hf_lp_state: 0.0,
            hf_coeff: 0.0,
            hf_gain: 0.0,
        };
        filter.update(sample_rate_hz, hpf_hz, hf_emphasis);
        filter
    }

    fn reset(&mut self) {
        self.hpf_lp_state = 0.0;
        self.hf_lp_state = 0.0;
    }

    fn update(&mut self, sample_rate_hz: f64, hpf_hz: f64, hf_emphasis: f64) {
        let nyquist = sample_rate_hz * 0.45;
        let clamped_hpf = hpf_hz.clamp(f64::from(MIN_SIDECHAIN_HPF_HZ), nyquist);
        self.hpf_coeff = exp_f64(-TAU * clamped_hpf / sample_rate_hz).clamp(0.0, 0.999_999);
        let clamped_hf = HF_EMPHASIS_PIVOT_HZ.min(nyquist);
        self.hf_coeff = exp_f64(-TAU * clamped_hf / sample_rate_hz).clamp(0.0, 0.999_999);
        let norm_hf = (hf_emphasis / f64::from(MAX_HF_EMPHASIS)).clamp(0.0, 1.0);
        self.hf_gain = norm_hf * HF_EMPHASIS_MAX_GAIN;
    }

    fn process(&mut self, sample: f64) -> f64 {
        let x = sanitize_f64(sample);
        self.hpf_lp_state =
            flush_denormal(self.hpf_coeff * self.hpf_lp_state + (1.0 - self.hpf_coeff) * x);
        let hp = x - self.hpf_lp_state;
        self.hf_lp_state =
            flush_denormal(self.hf_coeff * self.hf_lp_state + (1.0 - self.hf_coeff) * hp);
        let hf_band = hp - self.hf_lp_state;
        sanitize_f64(hp + self.hf_gain * hf_band)
    }
}

#[derive(Clone, Copy, Debug)]
struct DcBlocker {
    prev_in: f64,
    prev_out: f64,
    coeff: f64,
}

impl DcBlocker {
    fn new(sample_rate_hz: f64) -> Self {
        let coeff = exp_f64(-TAU * TUBE_DC_BLOCK_HZ / sample_rate_hz).clamp(0.9, 0.999_9);
        Self {
            prev_in: 0.0,
            prev_out: 0.0,
            coeff,
        }
    }

    fn update_sample_rate(&mut self, sample_rate_hz: f64) {
        self.coeff = exp_f64(-TAU * TUBE_DC_BLOCK_HZ / sample_rate_hz).clamp(0.9, 0.999_9);
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    fn process(&mut self, sample: f64) -> f64 {
        let x = sanitize_f64(sample);
        let y = flush_denormal(x - self.prev_in + self.coeff * self.prev_out);
        self.prev_in = x;
        self.prev_out = y;
        sanitize_f64(y)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct VintageOptoCompressor {
    sample_rate_hz: f64,
    config: OptoCompConfig,
    cell_left: OptoCellState,
    cell_right: OptoCellState,
    sc_left: SidechainFilter,
    sc_right: SidechainFilter,
    dc_left: DcBlocker,
    dc_right: DcBlocker,
    smooth_gain_lin: f64,
    smooth_mix: f64,
    smooth_drive: f64,
    smooth_coeff: f64,
    peak_decay_coeff: f64,
    peak_env_left: f64,
    peak_env_right: f64,
    telemetry: OptoCompTelemetry,
}

impl VintageOptoCompressor {
    pub fn new(sample_rate_hz: f64, config: OptoCompConfig) -> Result<Self, OptoCompError> {
        validate_sample_rate(sample_rate_hz)?;
        config.validate()?;
        let cell_left = OptoCellState::new(sample_rate_hz)?;
        let cell_right = OptoCellState::new(sample_rate_hz)?;
        let sc_left = SidechainFilter::new(
            sample_rate_hz,
            f64::from(config.sidechain_hpf_hz),
            f64::from(config.hf_emphasis),
        );
        let sc_right = SidechainFilter::new(
            sample_rate_hz,
            f64::from(config.sidechain_hpf_hz),
            f64::from(config.hf_emphasis),
        );
        let dc_left = DcBlocker::new(sample_rate_hz);
        let dc_right = DcBlocker::new(sample_rate_hz);
        let smooth_coeff = time_constant_coeff(PARAM_SMOOTH_MS, sample_rate_hz);
        let peak_decay_coeff = time_constant_coeff(PEAK_METER_DECAY_MS, sample_rate_hz);
        let gain_lin = db_to_lin(f64::from(config.gain_db));
        let mut comp = Self {
            sample_rate_hz,
            config,
            cell_left,
            cell_right,
            sc_left,
            sc_right,
            dc_left,
            dc_right,
            smooth_gain_lin: gain_lin,
            smooth_mix: f64::from(config.mix),
            smooth_drive: f64::from(config.tube_drive),
            smooth_coeff,
            peak_decay_coeff,
            peak_env_left: 0.0,
            peak_env_right: 0.0,
            telemetry: OptoCompTelemetry {
                effective_release_ms_left: OPTO_SLOW_RELEASE_BASE_MS as f32,
                effective_release_ms_right: OPTO_SLOW_RELEASE_BASE_MS as f32,
                peak_out_db_left: -120.0,
                peak_out_db_right: -120.0,
                ..OptoCompTelemetry::default()
            },
        };
        comp.sync_telemetry(0.0, 0.0);
        Ok(comp)
    }

    pub fn reset(&mut self) {
        self.cell_left.reset();
        self.cell_right.reset();
        self.sc_left.reset();
        self.sc_right.reset();
        self.dc_left.reset();
        self.dc_right.reset();
        self.smooth_gain_lin = db_to_lin(f64::from(self.config.gain_db));
        self.smooth_mix = f64::from(self.config.mix);
        self.smooth_drive = f64::from(self.config.tube_drive);
        self.peak_env_left = 0.0;
        self.peak_env_right = 0.0;
        self.sync_telemetry(0.0, 0.0);
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) -> Result<(), OptoCompError> {
        validate_sample_rate(sample_rate_hz)?;
        self.sample_rate_hz = sample_rate_hz;
        self.cell_left.update_sample_rate(sample_rate_hz)?;
        self.cell_right.update_sample_rate(sample_rate_hz)?;
        self.sc_left.update(
            sample_rate_hz,
            f64::from(self.config.sidechain_hpf_hz),
            f64::from(self.config.hf_emphasis),
        );
        self.sc_right.update(
            sample_rate_hz,
            f64::from(self.config.sidechain_hpf_hz),
            f64::from(self.config.hf_emphasis),
        );
        self.dc_left.update_sample_rate(sample_rate_hz);
        self.dc_right.update_sample_rate(sample_rate_hz);
        self.smooth_coeff = time_constant_coeff(PARAM_SMOOTH_MS, sample_rate_hz);
        self.peak_decay_coeff = time_constant_coeff(PEAK_METER_DECAY_MS, sample_rate_hz);
        Ok(())
    }

    pub fn set_config(&mut self, config: OptoCompConfig) -> Result<(), OptoCompError> {
        config.validate()?;
        self.config = config;
        self.sc_left.update(
            self.sample_rate_hz,
            f64::from(config.sidechain_hpf_hz),
            f64::from(config.hf_emphasis),
        );
        self.sc_right.update(
            self.sample_rate_hz,
            f64::from(config.sidechain_hpf_hz),
            f64::from(config.hf_emphasis),
        );
        Ok(())
    }

    pub const fn config(&self) -> OptoCompConfig {
        self.config
    }

    pub const fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub const fn telemetry(&self) -> OptoCompTelemetry {
        self.telemetry
    }

    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_left = f64::from(sanitize_f32(left));
        let dry_right = f64::from(sanitize_f32(right));

        if self.config.bypass {
            self.update_peaks(abs_f64(dry_left), abs_f64(dry_right));
            self.sync_telemetry(0.0, 0.0);
            return (dry_left as f32, dry_right as f32);
        }

        let target_gain_lin = db_to_lin(f64::from(self.config.gain_db));
        let target_mix = f64::from(self.config.mix);
        let target_drive = f64::from(self.config.tube_drive);
        self.smooth_gain_lin =
            self.smooth_coeff * self.smooth_gain_lin + (1.0 - self.smooth_coeff) * target_gain_lin;
        self.smooth_mix =
            self.smooth_coeff * self.smooth_mix + (1.0 - self.smooth_coeff) * target_mix;
        self.smooth_drive =
            self.smooth_coeff * self.smooth_drive + (1.0 - self.smooth_coeff) * target_drive;

        let sc_left = abs_f64(self.sc_left.process(dry_left));
        let sc_right = abs_f64(self.sc_right.process(dry_right));
        let linked = sc_left.max(sc_right);
        let link = f64::from(self.config.stereo_link);
        let det_left = sc_left * (1.0 - link) + linked * link;
        let det_right = sc_right * (1.0 - link) + linked * link;

        let threshold_db = threshold_from_peak_reduction(f64::from(self.config.peak_reduction));
        let ratio = self.config.mode.ratio();
        let knee_db = self.config.mode.knee_db();

        let target_gr_left = compute_gain_reduction_db(
            lin_to_db(det_left.max(DETECTOR_FLOOR)),
            threshold_db,
            ratio,
            knee_db,
        );
        let target_gr_right = compute_gain_reduction_db(
            lin_to_db(det_right.max(DETECTOR_FLOOR)),
            threshold_db,
            ratio,
            knee_db,
        );

        let gr_left_db = self.cell_left.process_target_gr_db(target_gr_left);
        let gr_right_db = self.cell_right.process_target_gr_db(target_gr_right);

        let gain_left = db_to_lin(-gr_left_db) * self.smooth_gain_lin;
        let gain_right = db_to_lin(-gr_right_db) * self.smooth_gain_lin;

        let sat_left = self
            .dc_left
            .process(apply_tube_warmth(dry_left * gain_left, self.smooth_drive));
        let sat_right = self
            .dc_right
            .process(apply_tube_warmth(dry_right * gain_right, self.smooth_drive));

        let out_left =
            sanitize_f64(dry_left * (1.0 - self.smooth_mix) + sat_left * self.smooth_mix);
        let out_right =
            sanitize_f64(dry_right * (1.0 - self.smooth_mix) + sat_right * self.smooth_mix);

        self.update_peaks(abs_f64(out_left), abs_f64(out_right));
        self.sync_telemetry(gr_left_db, gr_right_db);
        (out_left as f32, out_right as f32)
    }

    pub fn process_stereo(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), OptoCompError> {
        if left.len() != right.len() {
            return Err(OptoCompError::ChannelBufferMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_sample(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn process_interleaved_stereo(&mut self, buffer: &mut [f32]) -> Result<(), OptoCompError> {
        if !buffer.len().is_multiple_of(2) {
            return Err(OptoCompError::OddInterleavedLength);
        }
        let mut idx = 0;
        while idx < buffer.len() {
            let (out_l, out_r) = self.process_sample(buffer[idx], buffer[idx + 1]);
            buffer[idx] = out_l;
            buffer[idx + 1] = out_r;
            idx += 2;
        }
        Ok(())
    }

    pub fn process_mono(&mut self, samples: &mut [f32]) {
        for s in samples.iter_mut() {
            let (out_l, _) = self.process_sample(*s, *s);
            *s = out_l;
        }
    }

    fn update_peaks(&mut self, abs_left: f64, abs_right: f64) {
        self.peak_env_left =
            flush_denormal(abs_left.max(self.peak_env_left * self.peak_decay_coeff));
        self.peak_env_right =
            flush_denormal(abs_right.max(self.peak_env_right * self.peak_decay_coeff));
    }

    fn sync_telemetry(&mut self, gr_left_db: f64, gr_right_db: f64) {
        let max_gr = gr_left_db.max(gr_right_db);
        self.telemetry = OptoCompTelemetry {
            gain_reduction_db_left: sanitize_f32(gr_left_db as f32),
            gain_reduction_db_right: sanitize_f32(gr_right_db as f32),
            gain_reduction_db_max: sanitize_f32(max_gr as f32),
            memory_charge_left: sanitize_f32(self.cell_left.memory_charge() as f32),
            memory_charge_right: sanitize_f32(self.cell_right.memory_charge() as f32),
            fast_stage_db_left: sanitize_f32(self.cell_left.fast_stage_db() as f32),
            slow_stage_db_left: sanitize_f32(self.cell_left.slow_stage_db() as f32),
            effective_release_ms_left: sanitize_f32(self.cell_left.effective_release_ms() as f32),
            effective_release_ms_right: sanitize_f32(self.cell_right.effective_release_ms() as f32),
            peak_out_db_left: sanitize_f32(lin_to_db(self.peak_env_left.max(1.0e-6)) as f32),
            peak_out_db_right: sanitize_f32(lin_to_db(self.peak_env_right.max(1.0e-6)) as f32),
        };
    }
}

pub fn compute_gain_reduction_db(
    input_db: f64,
    threshold_db: f64,
    ratio: f64,
    knee_db: f64,
) -> f64 {
    let x = sanitize_f64(input_db);
    let t = sanitize_f64(threshold_db);
    let r = sanitize_f64(ratio).max(1.0);
    let slope = 1.0 - 1.0 / r;
    let w = sanitize_f64(knee_db).max(0.0);
    if w <= 1.0e-6 {
        if x > t {
            return ((x - t) * slope).clamp(0.0, MAX_GR_DB);
        }
        return 0.0;
    }
    let half_w = w * 0.5;
    let diff = x - t;
    if diff <= -half_w {
        0.0
    } else if diff >= half_w {
        (diff * slope).clamp(0.0, MAX_GR_DB)
    } else {
        let u = diff + half_w;
        ((slope * u * u) / (2.0 * w)).clamp(0.0, MAX_GR_DB)
    }
}

fn threshold_from_peak_reduction(peak_reduction: f64) -> f64 {
    let norm = (sanitize_f64(peak_reduction) / f64::from(MAX_PEAK_REDUCTION)).clamp(0.0, 1.0);
    PEAK_REDUCTION_TOP_THRESHOLD_DB - norm * PEAK_REDUCTION_THRESHOLD_SPAN_DB
}

fn apply_tube_warmth(sample: f64, drive: f64) -> f64 {
    let x = sanitize_f64(sample);
    let d = sanitize_f64(drive).clamp(0.0, 1.0);
    if d <= 1.0e-6 {
        return x;
    }
    let amount = 1.0 + d * TUBE_DRIVE_MAX_AMOUNT;
    let asym = x + (TUBE_SECOND_HARMONIC_SCALE * d) * x * x;
    let shaped = tanh_f64(asym * amount);
    let norm = tanh_f64(amount).max(1.0e-6);
    sanitize_f64(shaped / norm)
}

fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), OptoCompError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(OptoCompError::InvalidSampleRate);
    }
    Ok(())
}

fn is_in_range(value: f32, min_val: f32, max_val: f32) -> bool {
    value.is_finite() && value >= min_val && value <= max_val
}

fn sanitize_f32(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

fn sanitize_f64(value: f64) -> f64 {
    if value.is_finite() { value } else { 0.0 }
}

fn flush_denormal(value: f64) -> f64 {
    if abs_f64(value) < DENORMAL_EPS {
        0.0
    } else {
        value
    }
}

fn abs_f64(value: f64) -> f64 {
    if value < 0.0 { -value } else { value }
}

fn time_constant_coeff(ms: f64, sample_rate_hz: f64) -> f64 {
    let denom = ms.max(0.05) * sample_rate_hz.max(MIN_SAMPLE_RATE_HZ);
    exp_f64(-1_000.0 / denom).clamp(0.0, 0.999_999)
}

fn db_to_lin(db: f64) -> f64 {
    exp_f64(sanitize_f64(db).clamp(-160.0, 60.0) * (LN_10 * 0.05))
}

fn lin_to_db(lin: f64) -> f64 {
    let v = sanitize_f64(lin).max(DETECTOR_FLOOR);
    20.0 * ln_f64(v) * INV_LN_10
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_positive() { f64::MAX } else { 0.0 };
    }
    let clamped = x.clamp(-700.0, 700.0);
    let k_float = (clamped / LN_2) + if clamped >= 0.0 { 0.5 } else { -0.5 };
    let k = k_float as i32;
    let r = clamped - (f64::from(k) * LN_2);
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut i = 1;
    while i <= 14 {
        term *= r / f64::from(i);
        sum += term;
        i += 1;
    }
    scale_pow2(sum, k)
}

fn scale_pow2(mut value: f64, mut exp: i32) -> f64 {
    while exp > 0 {
        let step = exp.min(60);
        let factor = (1_u64 << (step as u32)) as f64;
        value *= factor;
        exp -= step;
    }
    while exp < 0 {
        let step = (-exp).min(60);
        let factor = (1_u64 << (step as u32)) as f64;
        value /= factor;
        exp += step;
    }
    value
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return -120.0;
    }
    let mut m = x;
    let mut k: i32 = 0;
    while m >= 2.0 {
        m *= 0.5;
        k += 1;
    }
    while m < 1.0 {
        m *= 2.0;
        k -= 1;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut term = y;
    let mut sum = y;
    let mut n = 3;
    while n <= 23 {
        term *= y2;
        sum += term / f64::from(n);
        n += 2;
    }
    2.0 * sum + f64::from(k) * LN_2
}

fn tanh_f64(x: f64) -> f64 {
    let clamped = sanitize_f64(x).clamp(-20.0, 20.0);
    let e2x = exp_f64(2.0 * clamped);
    (e2x - 1.0) / (e2x + 1.0)
}
