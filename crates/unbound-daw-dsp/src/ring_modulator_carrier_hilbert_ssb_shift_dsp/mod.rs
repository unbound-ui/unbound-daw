#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::f64::consts::{FRAC_PI_2, FRAC_PI_4, LN_2, LN_10, PI, TAU};
use core::fmt;

#[cfg(test)]
mod tests;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_DRIVE: f64 = 0.1;
const MAX_DRIVE: f64 = 20.0;
const MAX_FEEDBACK: f64 = 0.95;
const MIN_OUTPUT_GAIN_DB: f64 = -60.0;
const MAX_OUTPUT_GAIN_DB: f64 = 24.0;
const MAX_SMOOTHING_MS: f64 = 500.0;
const MAX_STEREO_PHASE_DEG: f64 = 180.0;
const DC_BLOCKER_CUTOFF_HZ: f64 = 10.0;
const FEEDBACK_LP_CUTOFF_HZ: f64 = 6_000.0;
const DENORMAL_THRESHOLD_F64: f64 = 1.0e-30;
const DENORMAL_THRESHOLD_F32: f32 = 1.0e-30;

const HILBERT_BRANCH_A_COEFFS: [f64; 4] = [
    0.692_387_8 * 0.692_387_8,
    0.936_065_432_295_9 * 0.936_065_432_295_9,
    0.988_229_522_686_0 * 0.988_229_522_686_0,
    0.998_748_845_273_7 * 0.998_748_845_273_7,
];

const HILBERT_BRANCH_B_COEFFS: [f64; 4] = [
    0.402_192_116_242_6 * 0.402_192_116_242_6,
    0.856_171_088_242_0 * 0.856_171_088_242_0,
    0.972_290_954_565_1 * 0.972_290_954_565_1,
    0.995_288_479_127_8 * 0.995_288_479_127_8,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RingModSsbError {
    InvalidSampleRate,
    InvalidCarrierFrequency,
    InvalidStereoSpread,
    InvalidModulationDepth,
    InvalidSidebandBalance,
    InvalidWetMix,
    InvalidFeedback,
    InvalidDrive,
    InvalidStereoPhaseOffset,
    InvalidOutputGainDb,
    InvalidSmoothingMs,
    BufferLengthMismatch,
}

impl RingModSsbError {
    pub fn description_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且处于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidCarrierFrequency => "载波频移频率必须为有限数值且绝对值小于奈奎斯特频率",
            Self::InvalidStereoSpread => {
                "立体声频移展宽必须为有限数值且叠加后绝对值小于奈奎斯特频率"
            }
            Self::InvalidModulationDepth => "调制深度必须为 0.0 至 1.0 之间的有限数值",
            Self::InvalidSidebandBalance => "单边带平衡度必须为 -1.0 至 1.0 之间的有限数值",
            Self::InvalidWetMix => "干湿比必须为 0.0 至 1.0 之间的有限数值",
            Self::InvalidFeedback => "反馈系数必须为 -0.95 至 0.95 之间的有限数值",
            Self::InvalidDrive => "二极管驱动增益必须为 0.1 至 20.0 之间的有限数值",
            Self::InvalidStereoPhaseOffset => {
                "立体声载波相位偏移必须为 -180.0 至 180.0 度之间的有限数值"
            }
            Self::InvalidOutputGainDb => "输出增益必须为 -60.0 dB 至 24.0 dB 之间的有限数值",
            Self::InvalidSmoothingMs => "参数平滑时间必须为 0.0 ms 至 500.0 ms 之间的有限数值",
            Self::BufferLengthMismatch => "左右声道或外部载波缓冲区长度不一致",
        }
    }
}

impl fmt::Display for RingModSsbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.description_zh())
    }
}

impl Error for RingModSsbError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CarrierWaveform {
    Sine,
    Triangle,
    Sawtooth,
    Square,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModulationMode {
    RingModulation,
    AmplitudeModulation,
    SsbUpperSideband,
    SsbLowerSideband,
    SsbDualSidebandBlend,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiodeNonlinearityMode {
    Linear,
    DiodeBridge,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RingModSsbConfig {
    pub sample_rate_hz: f64,
    pub mode: ModulationMode,
    pub waveform: CarrierWaveform,
    pub nonlinearity: DiodeNonlinearityMode,
    pub carrier_freq_hz: f64,
    pub stereo_shift_spread_hz: f64,
    pub stereo_phase_offset_deg: f64,
    pub modulation_depth: f64,
    pub sideband_balance: f64,
    pub feedback: f64,
    pub diode_drive: f64,
    pub wet_mix: f64,
    pub output_gain_db: f64,
    pub smoothing_ms: f64,
    pub dc_blocker_enabled: bool,
}

impl Default for RingModSsbConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            mode: ModulationMode::SsbUpperSideband,
            waveform: CarrierWaveform::Sine,
            nonlinearity: DiodeNonlinearityMode::Linear,
            carrier_freq_hz: 120.0,
            stereo_shift_spread_hz: 0.0,
            stereo_phase_offset_deg: 0.0,
            modulation_depth: 1.0,
            sideband_balance: 1.0,
            feedback: 0.0,
            diode_drive: 1.5,
            wet_mix: 1.0,
            output_gain_db: 0.0,
            smoothing_ms: 8.0,
            dc_blocker_enabled: true,
        }
    }
}

impl RingModSsbConfig {
    pub fn validate(&self) -> Result<(), RingModSsbError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(RingModSsbError::InvalidSampleRate);
        }
        let nyquist = self.sample_rate_hz * 0.5;
        if !self.carrier_freq_hz.is_finite() || abs_f64(self.carrier_freq_hz) >= nyquist {
            return Err(RingModSsbError::InvalidCarrierFrequency);
        }
        if !self.stereo_shift_spread_hz.is_finite()
            || abs_f64(self.carrier_freq_hz + self.stereo_shift_spread_hz) >= nyquist
            || abs_f64(self.carrier_freq_hz - self.stereo_shift_spread_hz) >= nyquist
        {
            return Err(RingModSsbError::InvalidStereoSpread);
        }
        if !self.stereo_phase_offset_deg.is_finite()
            || abs_f64(self.stereo_phase_offset_deg) > MAX_STEREO_PHASE_DEG
        {
            return Err(RingModSsbError::InvalidStereoPhaseOffset);
        }
        if !self.modulation_depth.is_finite()
            || self.modulation_depth < 0.0
            || self.modulation_depth > 1.0
        {
            return Err(RingModSsbError::InvalidModulationDepth);
        }
        if !self.sideband_balance.is_finite()
            || self.sideband_balance < -1.0
            || self.sideband_balance > 1.0
        {
            return Err(RingModSsbError::InvalidSidebandBalance);
        }
        if !self.feedback.is_finite() || abs_f64(self.feedback) > MAX_FEEDBACK {
            return Err(RingModSsbError::InvalidFeedback);
        }
        if !self.diode_drive.is_finite()
            || self.diode_drive < MIN_DRIVE
            || self.diode_drive > MAX_DRIVE
        {
            return Err(RingModSsbError::InvalidDrive);
        }
        if !self.wet_mix.is_finite() || self.wet_mix < 0.0 || self.wet_mix > 1.0 {
            return Err(RingModSsbError::InvalidWetMix);
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < MIN_OUTPUT_GAIN_DB
            || self.output_gain_db > MAX_OUTPUT_GAIN_DB
        {
            return Err(RingModSsbError::InvalidOutputGainDb);
        }
        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < 0.0
            || self.smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(RingModSsbError::InvalidSmoothingMs);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RingModSsbTelemetry {
    pub input_peak_l: f32,
    pub input_peak_r: f32,
    pub output_peak_l: f32,
    pub output_peak_r: f32,
    pub carrier_phase_l_rad: f64,
    pub carrier_phase_r_rad: f64,
    pub hilbert_quadrature_energy_l: f64,
    pub hilbert_quadrature_energy_r: f64,
    pub processed_frames: u64,
    pub non_finite_sanitized_count: u64,
}

#[derive(Debug, Clone, Copy)]
struct AllpassSecondOrder {
    coeff: f64,
    x1: f64,
    x2: f64,
    y1: f64,
    y2: f64,
}

impl AllpassSecondOrder {
    fn new(coeff: f64) -> Self {
        Self {
            coeff,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.x2 = 0.0;
        self.y1 = 0.0;
        self.y2 = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let out = flush_denormal_f64(self.coeff * (self.y2 - input) + self.x2);
        self.x2 = self.x1;
        self.x1 = input;
        self.y2 = self.y1;
        self.y1 = out;
        out
    }
}

#[derive(Debug, Clone, Copy)]
struct HilbertTransformer {
    branch_a: [AllpassSecondOrder; 4],
    branch_b: [AllpassSecondOrder; 4],
    branch_a_delay: f64,
}

impl HilbertTransformer {
    fn new() -> Self {
        Self {
            branch_a: [
                AllpassSecondOrder::new(HILBERT_BRANCH_A_COEFFS[0]),
                AllpassSecondOrder::new(HILBERT_BRANCH_A_COEFFS[1]),
                AllpassSecondOrder::new(HILBERT_BRANCH_A_COEFFS[2]),
                AllpassSecondOrder::new(HILBERT_BRANCH_A_COEFFS[3]),
            ],
            branch_b: [
                AllpassSecondOrder::new(HILBERT_BRANCH_B_COEFFS[0]),
                AllpassSecondOrder::new(HILBERT_BRANCH_B_COEFFS[1]),
                AllpassSecondOrder::new(HILBERT_BRANCH_B_COEFFS[2]),
                AllpassSecondOrder::new(HILBERT_BRANCH_B_COEFFS[3]),
            ],
            branch_a_delay: 0.0,
        }
    }

    fn reset(&mut self) {
        for stage in &mut self.branch_a {
            stage.reset();
        }
        for stage in &mut self.branch_b {
            stage.reset();
        }
        self.branch_a_delay = 0.0;
    }

    fn process(&mut self, input: f64) -> (f64, f64) {
        let mut a = input;
        for stage in &mut self.branch_a {
            a = stage.process(a);
        }
        let quadrature = self.branch_a_delay;
        self.branch_a_delay = a;

        let mut in_phase = input;
        for stage in &mut self.branch_b {
            in_phase = stage.process(in_phase);
        }
        (in_phase, quadrature)
    }
}

#[derive(Debug, Clone, Copy)]
struct DcBlocker {
    r: f64,
    x1: f64,
    y1: f64,
}

impl DcBlocker {
    fn new(sample_rate_hz: f64) -> Self {
        let coeff = exp_f64(-TAU * DC_BLOCKER_CUTOFF_HZ / sample_rate_hz);
        Self {
            r: coeff.clamp(0.9, 0.9999),
            x1: 0.0,
            y1: 0.0,
        }
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let out = flush_denormal_f64(input - self.x1 + self.r * self.y1);
        self.x1 = input;
        self.y1 = out;
        out
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleLowpass {
    alpha: f64,
    state: f64,
}

impl OnePoleLowpass {
    fn new(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        let c = cutoff_hz.min(sample_rate_hz * 0.45);
        let alpha = 1.0 - exp_f64(-TAU * c / sample_rate_hz);
        Self {
            alpha: alpha.clamp(0.001, 1.0),
            state: 0.0,
        }
    }

    fn reset(&mut self) {
        self.state = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        self.state = flush_denormal_f64(self.state + self.alpha * (input - self.state));
        self.state
    }
}

#[derive(Debug, Clone, Copy)]
struct ParamSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl ParamSmoother {
    fn new(initial: f64, sample_rate_hz: f64, smoothing_ms: f64) -> Self {
        Self {
            current: initial,
            target: initial,
            coeff: compute_smoothing_coeff(sample_rate_hz, smoothing_ms),
        }
    }

    fn set_target(&mut self, target: f64, sample_rate_hz: f64, smoothing_ms: f64) {
        self.target = target;
        self.coeff = compute_smoothing_coeff(sample_rate_hz, smoothing_ms);
        if self.coeff >= 1.0 {
            self.current = target;
        }
    }

    fn snap(&mut self, value: f64) {
        self.current = value;
        self.target = value;
    }

    fn next(&mut self) -> f64 {
        self.current = flush_denormal_f64(self.current + self.coeff * (self.target - self.current));
        self.current
    }
}

#[derive(Debug, Clone, Copy)]
struct QuadratureCarrierOsc {
    phase: f64,
}

impl QuadratureCarrierOsc {
    fn new(initial_phase_turns: f64) -> Self {
        Self {
            phase: wrap_unit_phase(initial_phase_turns),
        }
    }

    fn reset(&mut self, initial_phase_turns: f64) {
        self.phase = wrap_unit_phase(initial_phase_turns);
    }

    fn sample_and_advance(
        &mut self,
        freq_hz: f64,
        sample_rate_hz: f64,
        waveform: CarrierWaveform,
    ) -> (f64, f64) {
        let dt = freq_hz / sample_rate_hz;
        let p_i = self.phase;
        let p_q = wrap_unit_phase(p_i - 0.25);
        let (ci, cq) = match waveform {
            CarrierWaveform::Sine => {
                let (s, c) = sin_cos_f64(TAU * p_i);
                (c, s)
            }
            CarrierWaveform::Triangle => (eval_triangle(p_i), eval_triangle(p_q)),
            CarrierWaveform::Sawtooth => {
                let abs_dt = abs_f64(dt);
                (
                    eval_polyblep_saw(p_i, abs_dt),
                    eval_polyblep_saw(p_q, abs_dt),
                )
            }
            CarrierWaveform::Square => {
                let abs_dt = abs_f64(dt);
                (
                    eval_polyblep_square(p_i, abs_dt),
                    eval_polyblep_square(p_q, abs_dt),
                )
            }
        };
        self.phase = wrap_unit_phase(p_i + dt);
        (ci, cq)
    }

    fn phase_radians(&self) -> f64 {
        self.phase * TAU
    }
}

#[derive(Debug, Clone, Copy)]
struct ChannelState {
    hilbert: HilbertTransformer,
    carrier: QuadratureCarrierOsc,
    dc_blocker: DcBlocker,
    feedback_lp: OnePoleLowpass,
    feedback_state: f64,
    quadrature_energy_ema: f64,
}

impl ChannelState {
    fn new(sample_rate_hz: f64, initial_phase_turns: f64) -> Self {
        Self {
            hilbert: HilbertTransformer::new(),
            carrier: QuadratureCarrierOsc::new(initial_phase_turns),
            dc_blocker: DcBlocker::new(sample_rate_hz),
            feedback_lp: OnePoleLowpass::new(sample_rate_hz, FEEDBACK_LP_CUTOFF_HZ),
            feedback_state: 0.0,
            quadrature_energy_ema: 0.0,
        }
    }

    fn reset(&mut self, initial_phase_turns: f64) {
        self.hilbert.reset();
        self.carrier.reset(initial_phase_turns);
        self.dc_blocker.reset();
        self.feedback_lp.reset();
        self.feedback_state = 0.0;
        self.quadrature_energy_ema = 0.0;
    }
}

#[derive(Debug, Clone)]
pub struct RingModulatorHilbertSsbDsp {
    config: RingModSsbConfig,
    left: ChannelState,
    right: ChannelState,
    carrier_freq_l: ParamSmoother,
    carrier_freq_r: ParamSmoother,
    modulation_depth: ParamSmoother,
    sideband_balance: ParamSmoother,
    feedback: ParamSmoother,
    diode_drive: ParamSmoother,
    wet_mix: ParamSmoother,
    output_gain: ParamSmoother,
    processed_frames: u64,
    non_finite_sanitized_count: u64,
}

impl RingModulatorHilbertSsbDsp {
    pub fn new(config: RingModSsbConfig) -> Result<Self, RingModSsbError> {
        config.validate()?;
        let sr = config.sample_rate_hz;
        let sm = config.smoothing_ms;
        let right_phase_turns = config.stereo_phase_offset_deg / 360.0;
        let out_gain_lin = db_to_linear_f64(config.output_gain_db);
        Ok(Self {
            config,
            left: ChannelState::new(sr, 0.0),
            right: ChannelState::new(sr, right_phase_turns),
            carrier_freq_l: ParamSmoother::new(
                config.carrier_freq_hz + config.stereo_shift_spread_hz,
                sr,
                sm,
            ),
            carrier_freq_r: ParamSmoother::new(
                config.carrier_freq_hz - config.stereo_shift_spread_hz,
                sr,
                sm,
            ),
            modulation_depth: ParamSmoother::new(config.modulation_depth, sr, sm),
            sideband_balance: ParamSmoother::new(config.sideband_balance, sr, sm),
            feedback: ParamSmoother::new(config.feedback, sr, sm),
            diode_drive: ParamSmoother::new(config.diode_drive, sr, sm),
            wet_mix: ParamSmoother::new(config.wet_mix, sr, sm),
            output_gain: ParamSmoother::new(out_gain_lin, sr, sm),
            processed_frames: 0,
            non_finite_sanitized_count: 0,
        })
    }

    pub fn config(&self) -> RingModSsbConfig {
        self.config
    }

    pub fn update_config(&mut self, config: RingModSsbConfig) -> Result<(), RingModSsbError> {
        config.validate()?;
        let sr_changed = abs_f64(config.sample_rate_hz - self.config.sample_rate_hz) > 1.0e-9;
        let sr = config.sample_rate_hz;
        let sm = config.smoothing_ms;
        if sr_changed {
            self.left.dc_blocker = DcBlocker::new(sr);
            self.right.dc_blocker = DcBlocker::new(sr);
            self.left.feedback_lp = OnePoleLowpass::new(sr, FEEDBACK_LP_CUTOFF_HZ);
            self.right.feedback_lp = OnePoleLowpass::new(sr, FEEDBACK_LP_CUTOFF_HZ);
        }
        self.carrier_freq_l.set_target(
            config.carrier_freq_hz + config.stereo_shift_spread_hz,
            sr,
            sm,
        );
        self.carrier_freq_r.set_target(
            config.carrier_freq_hz - config.stereo_shift_spread_hz,
            sr,
            sm,
        );
        self.modulation_depth
            .set_target(config.modulation_depth, sr, sm);
        self.sideband_balance
            .set_target(config.sideband_balance, sr, sm);
        self.feedback.set_target(config.feedback, sr, sm);
        self.diode_drive.set_target(config.diode_drive, sr, sm);
        self.wet_mix.set_target(config.wet_mix, sr, sm);
        self.output_gain
            .set_target(db_to_linear_f64(config.output_gain_db), sr, sm);
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        let right_phase_turns = self.config.stereo_phase_offset_deg / 360.0;
        self.left.reset(0.0);
        self.right.reset(right_phase_turns);
        self.carrier_freq_l
            .snap(self.config.carrier_freq_hz + self.config.stereo_shift_spread_hz);
        self.carrier_freq_r
            .snap(self.config.carrier_freq_hz - self.config.stereo_shift_spread_hz);
        self.modulation_depth.snap(self.config.modulation_depth);
        self.sideband_balance.snap(self.config.sideband_balance);
        self.feedback.snap(self.config.feedback);
        self.diode_drive.snap(self.config.diode_drive);
        self.wet_mix.snap(self.config.wet_mix);
        self.output_gain
            .snap(db_to_linear_f64(self.config.output_gain_db));
        self.processed_frames = 0;
        self.non_finite_sanitized_count = 0;
    }

    pub fn process_mono_in_place(&mut self, samples: &mut [f32]) -> RingModSsbTelemetry {
        let mut in_peak = 0.0_f32;
        let mut out_peak = 0.0_f32;

        for slot in samples.iter_mut() {
            let (clean_in, bad) = sanitize_input_f32(*slot);
            if bad {
                self.non_finite_sanitized_count = self.non_finite_sanitized_count.saturating_add(1);
            }
            let abs_in = abs_f32(clean_in);
            if abs_in > in_peak {
                in_peak = abs_in;
            }

            let freq_l = self.carrier_freq_l.next();
            let _ = self.carrier_freq_r.next();
            let depth = self.modulation_depth.next();
            let balance = self.sideband_balance.next();
            let fb = self.feedback.next();
            let drive = self.diode_drive.next();
            let mix = self.wet_mix.next();
            let gain = self.output_gain.next();

            let (ci, cq) = self.left.carrier.sample_and_advance(
                freq_l,
                self.config.sample_rate_hz,
                self.config.waveform,
            );
            let out_f64 = process_channel_core(
                &mut self.left,
                f64::from(clean_in),
                ci,
                cq,
                self.config.mode,
                self.config.nonlinearity,
                self.config.dc_blocker_enabled,
                depth,
                balance,
                fb,
                drive,
                mix,
                gain,
            );
            let out_f32 = sanitize_output_f32(out_f64);
            let abs_out = abs_f32(out_f32);
            if abs_out > out_peak {
                out_peak = abs_out;
            }
            *slot = out_f32;
            self.processed_frames = self.processed_frames.saturating_add(1);
        }

        RingModSsbTelemetry {
            input_peak_l: in_peak,
            input_peak_r: 0.0,
            output_peak_l: out_peak,
            output_peak_r: 0.0,
            carrier_phase_l_rad: self.left.carrier.phase_radians(),
            carrier_phase_r_rad: self.right.carrier.phase_radians(),
            hilbert_quadrature_energy_l: self.left.quadrature_energy_ema,
            hilbert_quadrature_energy_r: self.right.quadrature_energy_ema,
            processed_frames: self.processed_frames,
            non_finite_sanitized_count: self.non_finite_sanitized_count,
        }
    }

    pub fn process_stereo_in_place(
        &mut self,
        left_buf: &mut [f32],
        right_buf: &mut [f32],
    ) -> Result<RingModSsbTelemetry, RingModSsbError> {
        if left_buf.len() != right_buf.len() {
            return Err(RingModSsbError::BufferLengthMismatch);
        }
        let mut in_peak_l = 0.0_f32;
        let mut in_peak_r = 0.0_f32;
        let mut out_peak_l = 0.0_f32;
        let mut out_peak_r = 0.0_f32;

        for (slot_l, slot_r) in left_buf.iter_mut().zip(right_buf.iter_mut()) {
            let (clean_l, bad_l) = sanitize_input_f32(*slot_l);
            let (clean_r, bad_r) = sanitize_input_f32(*slot_r);
            if bad_l {
                self.non_finite_sanitized_count = self.non_finite_sanitized_count.saturating_add(1);
            }
            if bad_r {
                self.non_finite_sanitized_count = self.non_finite_sanitized_count.saturating_add(1);
            }
            in_peak_l = in_peak_l.max(abs_f32(clean_l));
            in_peak_r = in_peak_r.max(abs_f32(clean_r));

            let freq_l = self.carrier_freq_l.next();
            let freq_r = self.carrier_freq_r.next();
            let depth = self.modulation_depth.next();
            let balance = self.sideband_balance.next();
            let fb = self.feedback.next();
            let drive = self.diode_drive.next();
            let mix = self.wet_mix.next();
            let gain = self.output_gain.next();

            let (ci_l, cq_l) = self.left.carrier.sample_and_advance(
                freq_l,
                self.config.sample_rate_hz,
                self.config.waveform,
            );
            let (ci_r, cq_r) = self.right.carrier.sample_and_advance(
                freq_r,
                self.config.sample_rate_hz,
                self.config.waveform,
            );

            let out_l_f64 = process_channel_core(
                &mut self.left,
                f64::from(clean_l),
                ci_l,
                cq_l,
                self.config.mode,
                self.config.nonlinearity,
                self.config.dc_blocker_enabled,
                depth,
                balance,
                fb,
                drive,
                mix,
                gain,
            );
            let out_r_f64 = process_channel_core(
                &mut self.right,
                f64::from(clean_r),
                ci_r,
                cq_r,
                self.config.mode,
                self.config.nonlinearity,
                self.config.dc_blocker_enabled,
                depth,
                balance,
                fb,
                drive,
                mix,
                gain,
            );

            let out_l = sanitize_output_f32(out_l_f64);
            let out_r = sanitize_output_f32(out_r_f64);
            out_peak_l = out_peak_l.max(abs_f32(out_l));
            out_peak_r = out_peak_r.max(abs_f32(out_r));
            *slot_l = out_l;
            *slot_r = out_r;
            self.processed_frames = self.processed_frames.saturating_add(1);
        }

        Ok(RingModSsbTelemetry {
            input_peak_l: in_peak_l,
            input_peak_r: in_peak_r,
            output_peak_l: out_peak_l,
            output_peak_r: out_peak_r,
            carrier_phase_l_rad: self.left.carrier.phase_radians(),
            carrier_phase_r_rad: self.right.carrier.phase_radians(),
            hilbert_quadrature_energy_l: self.left.quadrature_energy_ema,
            hilbert_quadrature_energy_r: self.right.quadrature_energy_ema,
            processed_frames: self.processed_frames,
            non_finite_sanitized_count: self.non_finite_sanitized_count,
        })
    }

    pub fn process_stereo_with_external_carrier(
        &mut self,
        left_buf: &mut [f32],
        right_buf: &mut [f32],
        carrier_left: &[f32],
        carrier_right: &[f32],
    ) -> Result<RingModSsbTelemetry, RingModSsbError> {
        let len = left_buf.len();
        if right_buf.len() != len || carrier_left.len() != len || carrier_right.len() != len {
            return Err(RingModSsbError::BufferLengthMismatch);
        }
        let mut in_peak_l = 0.0_f32;
        let mut in_peak_r = 0.0_f32;
        let mut out_peak_l = 0.0_f32;
        let mut out_peak_r = 0.0_f32;

        for idx in 0..len {
            let (clean_l, bad_l) = sanitize_input_f32(left_buf[idx]);
            let (clean_r, bad_r) = sanitize_input_f32(right_buf[idx]);
            let (ext_cl, bad_cl) = sanitize_input_f32(carrier_left[idx]);
            let (ext_cr, bad_cr) = sanitize_input_f32(carrier_right[idx]);
            if bad_l || bad_r || bad_cl || bad_cr {
                self.non_finite_sanitized_count = self.non_finite_sanitized_count.saturating_add(1);
            }
            in_peak_l = in_peak_l.max(abs_f32(clean_l));
            in_peak_r = in_peak_r.max(abs_f32(clean_r));

            let _ = self.carrier_freq_l.next();
            let _ = self.carrier_freq_r.next();
            let depth = self.modulation_depth.next();
            let balance = self.sideband_balance.next();
            let fb = self.feedback.next();
            let drive = self.diode_drive.next();
            let mix = self.wet_mix.next();
            let gain = self.output_gain.next();

            let out_l_f64 = process_channel_core(
                &mut self.left,
                f64::from(clean_l),
                f64::from(ext_cl),
                0.0,
                ModulationMode::RingModulation,
                self.config.nonlinearity,
                self.config.dc_blocker_enabled,
                depth,
                balance,
                fb,
                drive,
                mix,
                gain,
            );
            let out_r_f64 = process_channel_core(
                &mut self.right,
                f64::from(clean_r),
                f64::from(ext_cr),
                0.0,
                ModulationMode::RingModulation,
                self.config.nonlinearity,
                self.config.dc_blocker_enabled,
                depth,
                balance,
                fb,
                drive,
                mix,
                gain,
            );

            let out_l = sanitize_output_f32(out_l_f64);
            let out_r = sanitize_output_f32(out_r_f64);
            out_peak_l = out_peak_l.max(abs_f32(out_l));
            out_peak_r = out_peak_r.max(abs_f32(out_r));
            left_buf[idx] = out_l;
            right_buf[idx] = out_r;
            self.processed_frames = self.processed_frames.saturating_add(1);
        }

        Ok(RingModSsbTelemetry {
            input_peak_l: in_peak_l,
            input_peak_r: in_peak_r,
            output_peak_l: out_peak_l,
            output_peak_r: out_peak_r,
            carrier_phase_l_rad: self.left.carrier.phase_radians(),
            carrier_phase_r_rad: self.right.carrier.phase_radians(),
            hilbert_quadrature_energy_l: self.left.quadrature_energy_ema,
            hilbert_quadrature_energy_r: self.right.quadrature_energy_ema,
            processed_frames: self.processed_frames,
            non_finite_sanitized_count: self.non_finite_sanitized_count,
        })
    }
}

#[allow(clippy::too_many_arguments)]
fn process_channel_core(
    ch: &mut ChannelState,
    dry_input: f64,
    carrier_i: f64,
    carrier_q: f64,
    mode: ModulationMode,
    nonlinearity: DiodeNonlinearityMode,
    dc_blocker_enabled: bool,
    depth: f64,
    balance: f64,
    feedback: f64,
    drive: f64,
    wet_mix: f64,
    output_gain: f64,
) -> f64 {
    let fb_filtered = ch.feedback_lp.process(ch.feedback_state);
    let excited = soft_limit_f64(dry_input + feedback * fb_filtered);
    let (sig_i, sig_q) = ch.hilbert.process(excited);

    let quad_sq = sig_q * sig_q;
    ch.quadrature_energy_ema =
        flush_denormal_f64(ch.quadrature_energy_ema * 0.995 + quad_sq * 0.005);

    let raw_wet = match mode {
        ModulationMode::RingModulation => {
            let modulated = eval_ring_product(excited, carrier_i, nonlinearity, drive);
            excited * (1.0 - depth) + modulated * depth
        }
        ModulationMode::AmplitudeModulation => {
            let unipolar_carrier = 0.5 + 0.5 * carrier_i;
            let am_factor = (1.0 - depth) + depth * unipolar_carrier;
            match nonlinearity {
                DiodeNonlinearityMode::Linear => excited * am_factor,
                DiodeNonlinearityMode::DiodeBridge => {
                    let norm = tanh_f64(drive).max(1.0e-6);
                    tanh_f64(drive * excited * am_factor) / norm
                }
            }
        }
        ModulationMode::SsbUpperSideband => {
            let shifted = sig_i * carrier_i - sig_q * carrier_q;
            let shaped = apply_ssb_nonlinearity(shifted, nonlinearity, drive);
            sig_i * (1.0 - depth) + shaped * depth
        }
        ModulationMode::SsbLowerSideband => {
            let shifted = sig_i * carrier_i + sig_q * carrier_q;
            let shaped = apply_ssb_nonlinearity(shifted, nonlinearity, drive);
            sig_i * (1.0 - depth) + shaped * depth
        }
        ModulationMode::SsbDualSidebandBlend => {
            let shifted = sig_i * carrier_i - balance * sig_q * carrier_q;
            let shaped = apply_ssb_nonlinearity(shifted, nonlinearity, drive);
            sig_i * (1.0 - depth) + shaped * depth
        }
    };

    let wet_clean = if dc_blocker_enabled {
        ch.dc_blocker.process(raw_wet)
    } else {
        raw_wet
    };

    ch.feedback_state = soft_limit_f64(wet_clean);
    let blended = dry_input * (1.0 - wet_mix) + wet_clean * wet_mix;
    flush_denormal_f64(blended * output_gain)
}

fn eval_ring_product(
    signal: f64,
    carrier: f64,
    nonlinearity: DiodeNonlinearityMode,
    drive: f64,
) -> f64 {
    match nonlinearity {
        DiodeNonlinearityMode::Linear => signal * carrier,
        DiodeNonlinearityMode::DiodeBridge => {
            let s = signal * drive;
            let c = carrier * drive;
            let pos = diode_pair_transfer(s + c);
            let neg = diode_pair_transfer(s - c);
            let norm = (drive * drive).min(4.0).max(0.5);
            tanh_f64((pos - neg) / norm)
        }
    }
}

fn diode_pair_transfer(v: f64) -> f64 {
    let av = abs_f64(v);
    let soft_knee = av * av / (1.0 + av);
    soft_knee * 0.5
}

fn apply_ssb_nonlinearity(sample: f64, nonlinearity: DiodeNonlinearityMode, drive: f64) -> f64 {
    match nonlinearity {
        DiodeNonlinearityMode::Linear => sample,
        DiodeNonlinearityMode::DiodeBridge => {
            let norm = tanh_f64(drive).max(1.0e-6);
            tanh_f64(sample * drive) / norm
        }
    }
}

fn soft_limit_f64(x: f64) -> f64 {
    if abs_f64(x) <= 0.75 {
        x
    } else {
        1.5 * tanh_f64(x / 1.5)
    }
}

fn compute_smoothing_coeff(sample_rate_hz: f64, smoothing_ms: f64) -> f64 {
    if smoothing_ms <= 1.0e-6 {
        return 1.0;
    }
    let tau_samples = sample_rate_hz * smoothing_ms * 0.001;
    (1.0 - exp_f64(-1.0 / tau_samples)).clamp(1.0e-6, 1.0)
}

fn eval_triangle(phase_turns: f64) -> f64 {
    let p = wrap_unit_phase(phase_turns + 0.25);
    if p < 0.5 {
        4.0 * p - 1.0
    } else {
        3.0 - 4.0 * p
    }
}

fn polyblep(t: f64, dt: f64) -> f64 {
    if dt <= 1.0e-9 {
        return 0.0;
    }
    if t < dt {
        let u = t / dt;
        u + u - u * u - 1.0
    } else if t > 1.0 - dt {
        let u = (t - 1.0) / dt;
        u * u + u + u + 1.0
    } else {
        0.0
    }
}

fn eval_polyblep_saw(phase_turns: f64, abs_dt: f64) -> f64 {
    let p = wrap_unit_phase(phase_turns);
    let raw = 2.0 * p - 1.0;
    raw - polyblep(p, abs_dt)
}

fn eval_polyblep_square(phase_turns: f64, abs_dt: f64) -> f64 {
    let p = wrap_unit_phase(phase_turns);
    let raw = if p < 0.5 { 1.0 } else { -1.0 };
    let half_p = wrap_unit_phase(p + 0.5);
    raw + polyblep(p, abs_dt) - polyblep(half_p, abs_dt)
}

fn wrap_unit_phase(phase: f64) -> f64 {
    let mut p = phase - floor_f64(phase);
    if p < 0.0 {
        p += 1.0;
    }
    if p >= 1.0 {
        p -= 1.0;
    }
    p
}

fn sanitize_input_f32(sample: f32) -> (f32, bool) {
    if !sample.is_finite() {
        return (0.0, true);
    }
    if sample.is_subnormal() || abs_f32(sample) < DENORMAL_THRESHOLD_F32 {
        return (0.0, false);
    }
    (sample, false)
}

fn sanitize_output_f32(sample: f64) -> f32 {
    if !sample.is_finite() {
        return 0.0;
    }
    let s = sample as f32;
    if !s.is_finite() || s.is_subnormal() || abs_f32(s) < DENORMAL_THRESHOLD_F32 {
        0.0
    } else {
        s
    }
}

fn flush_denormal_f64(x: f64) -> f64 {
    if !x.is_finite() || x.is_subnormal() || abs_f64(x) < DENORMAL_THRESHOLD_F64 {
        0.0
    } else {
        x
    }
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

fn floor_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let trunc = (x as i64) as f64;
    if x < trunc { trunc - 1.0 } else { trunc }
}

fn db_to_linear_f64(db: f64) -> f64 {
    exp_f64(db * (LN_10 * 0.05))
}

fn exp_f64(x: f64) -> f64 {
    if x >= 709.0 {
        return f64::MAX;
    }
    if x <= -709.0 {
        return 0.0;
    }
    let k_f = floor_f64(x / LN_2 + 0.5);
    let k = k_f as i32;
    let r = x - k_f * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    term *= r;
    sum += term;
    term *= r * 0.5;
    sum += term;
    term *= r / 3.0;
    sum += term;
    term *= r * 0.25;
    sum += term;
    term *= r * 0.2;
    sum += term;
    term *= r / 6.0;
    sum += term;
    term *= r / 7.0;
    sum += term;
    term *= r * 0.125;
    sum += term;
    term *= r / 9.0;
    sum += term;
    term *= r * 0.1;
    sum += term;
    term *= r / 11.0;
    sum += term;
    scale_pow2_f64(sum, k)
}

fn scale_pow2_f64(val: f64, exp2: i32) -> f64 {
    let biased = (1023 + exp2).clamp(1, 2046) as u64;
    let factor = f64::from_bits(biased << 52);
    val * factor
}

fn tanh_f64(x: f64) -> f64 {
    if x > 18.0 {
        return 1.0;
    }
    if x < -18.0 {
        return -1.0;
    }
    let e2x = exp_f64(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}

fn sin_cos_f64(radians: f64) -> (f64, f64) {
    let q_f = floor_f64(radians / FRAC_PI_2 + 0.5);
    let q = (q_f as i64).rem_euclid(4) as u8;
    let r = radians - q_f * FRAC_PI_2;
    let (sr, cr) = if abs_f64(r) <= FRAC_PI_4 {
        (sin_poly_f64(r), cos_poly_f64(r))
    } else if r > 0.0 {
        let u = FRAC_PI_2 - r;
        (cos_poly_f64(u), sin_poly_f64(u))
    } else {
        let u = FRAC_PI_2 + r;
        (-cos_poly_f64(u), sin_poly_f64(u))
    };
    match q {
        0 => (sr, cr),
        1 => (cr, -sr),
        2 => (-sr, -cr),
        _ => (-cr, sr),
    }
}

fn sin_poly_f64(x: f64) -> f64 {
    let x2 = x * x;
    let p = 1.0
        - x2 / 6.0
            * (1.0
                - x2 / 20.0
                    * (1.0
                        - x2 / 42.0 * (1.0 - x2 / 72.0 * (1.0 - x2 / 110.0 * (1.0 - x2 / 156.0)))));
    x * p
}

fn cos_poly_f64(x: f64) -> f64 {
    let x2 = x * x;
    1.0 - x2
        * 0.5
        * (1.0
            - x2 / 12.0
                * (1.0 - x2 / 30.0 * (1.0 - x2 / 56.0 * (1.0 - x2 / 90.0 * (1.0 - x2 / 132.0)))))
}

pub fn hilbert_nominal_phase_error_rad(freq_hz: f64, sample_rate_hz: f64) -> f64 {
    if !freq_hz.is_finite()
        || !sample_rate_hz.is_finite()
        || sample_rate_hz <= 0.0
        || freq_hz <= 0.0
        || freq_hz >= sample_rate_hz * 0.5
    {
        return PI;
    }
    let omega = TAU * freq_hz / sample_rate_hz;
    let mut phase_a = -omega;
    let mut phase_b = 0.0;
    let (s2, c2) = sin_cos_f64(2.0 * omega);
    for coeff in HILBERT_BRANCH_A_COEFFS {
        phase_a += allpass_stage_phase(coeff, omega, s2, c2);
    }
    for coeff in HILBERT_BRANCH_B_COEFFS {
        phase_b += allpass_stage_phase(coeff, omega, s2, c2);
    }
    let diff = wrap_signed_pi(phase_b - phase_a);
    abs_f64(diff - FRAC_PI_2)
}

fn allpass_stage_phase(coeff: f64, omega: f64, sin_2w: f64, cos_2w: f64) -> f64 {
    let num = -coeff * sin_2w;
    let den = 1.0 - coeff * cos_2w;
    -2.0 * omega + 2.0 * atan2_f64(num, den)
}

fn wrap_signed_pi(mut angle: f64) -> f64 {
    while angle > PI {
        angle -= TAU;
    }
    while angle < -PI {
        angle += TAU;
    }
    angle
}

fn atan_core_f64(x: f64) -> f64 {
    let x2 = x * x;
    let mut sum = 0.0;
    let mut power = x;
    let mut sign = 1.0;
    let mut k = 1_usize;
    while k <= 25 {
        sum += sign * power / (k as f64);
        power *= x2;
        sign = -sign;
        k += 2;
    }
    sum
}

fn atan_f64(x: f64) -> f64 {
    let neg = x < 0.0;
    let ax = abs_f64(x);
    let val = if ax <= 0.414_213_562_373_095_03 {
        atan_core_f64(ax)
    } else if ax <= 2.414_213_562_373_095 {
        FRAC_PI_4 + atan_core_f64((ax - 1.0) / (ax + 1.0))
    } else {
        FRAC_PI_2 - atan_core_f64(1.0 / ax)
    };
    if neg { -val } else { val }
}

fn atan2_f64(y: f64, x: f64) -> f64 {
    if x > 0.0 {
        atan_f64(y / x)
    } else if x < 0.0 && y >= 0.0 {
        atan_f64(y / x) + PI
    } else if x < 0.0 && y < 0.0 {
        atan_f64(y / x) - PI
    } else if y > 0.0 {
        FRAC_PI_2
    } else if y < 0.0 {
        -FRAC_PI_2
    } else {
        0.0
    }
}
