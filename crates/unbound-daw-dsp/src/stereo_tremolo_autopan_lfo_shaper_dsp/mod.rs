#![cfg_attr(not(test), no_std)]

use core::fmt;

#[cfg(test)]
mod tests;

const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const FRAC_PI_2: f64 = core::f64::consts::FRAC_PI_2;
const SQRT_2: f64 = core::f64::consts::SQRT_2;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;

const MIN_SR: f64 = 8_000.0;
const MAX_SR: f64 = 384_000.0;
const MIN_RATE_HZ: f64 = 0.01;
const MAX_RATE_HZ: f64 = 50.0;
const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 300.0;
const MIN_SYMMETRY: f64 = 0.05;
const MAX_SYMMETRY: f64 = 0.95;
const MIN_EDGE_SOFT: f64 = 0.005;
const MAX_EDGE_SOFT: f64 = 0.45;
const MIN_SMOOTH_MS: f64 = 0.1;
const MAX_SMOOTH_MS: f64 = 500.0;
const MIN_SLEW_MS: f64 = 0.01;
const MAX_SLEW_MS: f64 = 20.0;
const MIN_GAIN_DB: f64 = -24.0;
const MAX_GAIN_DB: f64 = 24.0;

const IDX_RATE: usize = 0;
const IDX_DEPTH: usize = 1;
const IDX_MORPH: usize = 2;
const IDX_PHASE: usize = 3;
const IDX_SYM: usize = 4;
const IDX_EDGE: usize = 5;
const IDX_CURVE: usize = 6;
const IDX_WET: usize = 7;
const IDX_GAIN: usize = 8;

#[inline]
fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

#[inline]
fn floor_f64(x: f64) -> f64 {
    if !x.is_finite() || abs_f64(x) >= 4_503_599_627_370_496.0 {
        return x;
    }
    let trunc = (x as i64) as f64;
    if x < trunc { trunc - 1.0 } else { trunc }
}

#[inline]
pub fn wrap_unit_phase(phase: f64) -> f64 {
    if !phase.is_finite() {
        return 0.0;
    }
    let wrapped = phase - floor_f64(phase);
    if !(0.0..1.0).contains(&wrapped) {
        0.0
    } else {
        wrapped
    }
}

#[inline]
pub fn sin_approx_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let k = floor_f64(x / TAU + 0.5);
    let mut r = x - k * TAU;
    if r > FRAC_PI_2 {
        r = PI - r;
    } else if r < -FRAC_PI_2 {
        r = -PI - r;
    }
    let r2 = r * r;
    r * (1.0
        + r2 * (-1.0 / 6.0
            + r2 * (1.0 / 120.0
                + r2 * (-1.0 / 5_040.0
                    + r2 * (1.0 / 362_880.0
                        + r2 * (-1.0 / 39_916_800.0
                            + r2 * (1.0 / 6_227_020_800.0 - r2 / 1_307_674_368_000.0)))))))
}

#[inline]
pub fn cos_approx_f64(x: f64) -> f64 {
    sin_approx_f64(x + FRAC_PI_2)
}

#[inline]
pub fn exp_approx_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let clamped = x.clamp(-700.0, 700.0);
    let k_f = floor_f64(clamped / LN_2 + 0.5);
    let r = clamped - k_f * LN_2;
    let poly = 1.0
        + r * (1.0
            + r * (0.5
                + r * (1.0 / 6.0
                    + r * (1.0 / 24.0
                        + r * (1.0 / 120.0
                            + r * (1.0 / 720.0
                                + r * (1.0 / 5_040.0 + r * (1.0 / 40_320.0 + r / 362_880.0))))))));
    let biased = ((k_f as i32) + 1023).clamp(1, 2046) as u64;
    poly * f64::from_bits(biased << 52)
}

#[inline]
pub fn sqrt_approx_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut y = f64::from_bits((x.to_bits() >> 1) + (0x3ff0_0000_0000_0000 >> 1));
    for _ in 0..5 {
        y = 0.5 * (y + x / y);
    }
    y
}

#[inline]
pub fn tanh_approx_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x >= 20.0 {
        return 1.0;
    }
    if x <= -20.0 {
        return -1.0;
    }
    let e2x = exp_approx_f64(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}

#[inline]
pub fn db_to_linear_f64(db: f64) -> f64 {
    if !db.is_finite() {
        1.0
    } else {
        exp_approx_f64(db * (LN_10 / 20.0))
    }
}

#[inline]
fn sanitize_f64(x: f64) -> f64 {
    if !x.is_finite() || abs_f64(x) < 1.0e-30 {
        0.0
    } else {
        x
    }
}

#[inline]
fn chk(v: f64, lo: f64, hi: f64, err: StereoTremoloError) -> Result<(), StereoTremoloError> {
    if v.is_finite() && (lo..=hi).contains(&v) {
        Ok(())
    } else {
        Err(err)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoTremoloError {
    InvalidSampleRate,
    InvalidRateHz,
    InvalidBpm,
    InvalidDepth,
    InvalidModeMorph,
    InvalidStereoPhaseDeg,
    InvalidSymmetry,
    InvalidEdgeSoftness,
    InvalidShapeCurve,
    InvalidSmoothingMs,
    InvalidSlewRate,
    InvalidWetMix,
    InvalidOutputGainDb,
    InvalidRetriggerPhaseDeg,
    MismatchedChannelLengths,
    OddInterleavedLength,
}

impl StereoTremoloError {
    pub fn message(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须位于 8000 至 384000 Hz 之间",
            Self::InvalidRateHz => "低频振荡器频率无效，必须位于 0.01 至 50 Hz 之间",
            Self::InvalidBpm => "节拍速度无效，必须位于 20 至 300 BPM 之间",
            Self::InvalidDepth => "调制深度无效，必须位于 0.0 至 1.0 之间",
            Self::InvalidModeMorph => "颤音与自动声像切换比例无效，必须位于 0.0 至 1.0 之间",
            Self::InvalidStereoPhaseDeg => "立体声相位偏置无效，必须位于 0.0 至 360.0 度之间",
            Self::InvalidSymmetry => "波形对称度无效，必须位于 0.05 至 0.95 之间",
            Self::InvalidEdgeSoftness => "软边宽度无效，必须位于 0.005 至 0.45 之间",
            Self::InvalidShapeCurve => "波形弯曲整形量无效，必须位于 -1.0 至 1.0 之间",
            Self::InvalidSmoothingMs => "参数防咔哒平滑时间无效，必须位于 0.1 至 500.0 毫秒之间",
            Self::InvalidSlewRate => "包络斜率限制无效，必须位于 0.01 至 20.0 每毫秒之间",
            Self::InvalidWetMix => "干湿混合比无效，必须位于 0.0 至 1.0 之间",
            Self::InvalidOutputGainDb => "输出增益无效，必须位于 -24.0 至 24.0 dB 之间",
            Self::InvalidRetriggerPhaseDeg => "重触发初始相位无效，必须位于 0.0 至 360.0 度之间",
            Self::MismatchedChannelLengths => "左右声道缓冲区长度不一致，无法执行立体声块处理",
            Self::OddInterleavedLength => "交错立体声缓冲区长度必须为偶数",
        }
    }
}

impl fmt::Display for StereoTremoloError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LfoWaveform {
    Sine,
    Triangle,
    SoftSquare,
    SawUp,
    SawDown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteDivision {
    Whole,
    Half,
    DottedQuarter,
    Quarter,
    DottedEighth,
    Eighth,
    TripletEighth,
    Sixteenth,
}

impl NoteDivision {
    pub fn cycles_per_beat(self) -> f64 {
        match self {
            Self::Whole => 0.25,
            Self::Half => 0.5,
            Self::DottedQuarter => 2.0 / 3.0,
            Self::Quarter => 1.0,
            Self::DottedEighth => 4.0 / 3.0,
            Self::Eighth => 2.0,
            Self::TripletEighth => 3.0,
            Self::Sixteenth => 4.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LfoRateMode {
    FreeHz(f64),
    TempoSync { bpm: f64, division: NoteDivision },
}

impl LfoRateMode {
    pub fn validate(&self) -> Result<f64, StereoTremoloError> {
        use StereoTremoloError as E;
        match *self {
            Self::FreeHz(hz) => {
                chk(hz, MIN_RATE_HZ, MAX_RATE_HZ, E::InvalidRateHz)?;
                Ok(hz)
            }
            Self::TempoSync { bpm, division } => {
                chk(bpm, MIN_BPM, MAX_BPM, E::InvalidBpm)?;
                let hz = (bpm / 60.0) * division.cycles_per_beat();
                chk(hz, MIN_RATE_HZ, MAX_RATE_HZ, E::InvalidRateHz)?;
                Ok(hz)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanLaw {
    ConstantPowerSinCos,
    ConstantPowerMinus45Db,
    LinearMinus6Db,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoPanTopology {
    EqualPowerMonoLinked,
    PhaseOffsetStereoBalance,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoTremoloConfig {
    pub sample_rate_hz: f64,
    pub waveform: LfoWaveform,
    pub rate_mode: LfoRateMode,
    pub depth: f64,
    pub mode_morph: f64,
    pub stereo_phase_deg: f64,
    pub symmetry: f64,
    pub edge_softness: f64,
    pub shape_curve: f64,
    pub pan_law: PanLaw,
    pub autopan_topology: AutoPanTopology,
    pub center_unity_compensation: bool,
    pub smoothing_ms: f64,
    pub max_slew_per_ms: f64,
    pub wet_mix: f64,
    pub output_gain_db: f64,
}

impl Default for StereoTremoloConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            waveform: LfoWaveform::Sine,
            rate_mode: LfoRateMode::FreeHz(4.0),
            depth: 0.75,
            mode_morph: 0.0,
            stereo_phase_deg: 0.0,
            symmetry: 0.5,
            edge_softness: 0.08,
            shape_curve: 0.0,
            pan_law: PanLaw::ConstantPowerSinCos,
            autopan_topology: AutoPanTopology::EqualPowerMonoLinked,
            center_unity_compensation: true,
            smoothing_ms: 8.0,
            max_slew_per_ms: 2.5,
            wet_mix: 1.0,
            output_gain_db: 0.0,
        }
    }
}

impl StereoTremoloConfig {
    pub fn classic_autopan(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            rate_mode: LfoRateMode::FreeHz(1.25),
            depth: 0.9,
            mode_morph: 1.0,
            stereo_phase_deg: 180.0,
            edge_softness: 0.1,
            smoothing_ms: 10.0,
            max_slew_per_ms: 2.0,
            ..Self::default()
        }
    }

    pub fn rhythmic_soft_chop(sample_rate_hz: f64, bpm: f64) -> Self {
        Self {
            sample_rate_hz,
            waveform: LfoWaveform::SoftSquare,
            rate_mode: LfoRateMode::TempoSync {
                bpm,
                division: NoteDivision::Eighth,
            },
            depth: 0.95,
            mode_morph: 0.2,
            stereo_phase_deg: 180.0,
            symmetry: 0.45,
            edge_softness: 0.12,
            shape_curve: 0.1,
            autopan_topology: AutoPanTopology::PhaseOffsetStereoBalance,
            smoothing_ms: 5.0,
            max_slew_per_ms: 3.5,
            ..Self::default()
        }
    }

    pub fn validate(&self) -> Result<f64, StereoTremoloError> {
        use StereoTremoloError as E;
        chk(self.sample_rate_hz, MIN_SR, MAX_SR, E::InvalidSampleRate)?;
        let hz = self.rate_mode.validate()?;
        chk(self.depth, 0.0, 1.0, E::InvalidDepth)?;
        chk(self.mode_morph, 0.0, 1.0, E::InvalidModeMorph)?;
        chk(self.stereo_phase_deg, 0.0, 360.0, E::InvalidStereoPhaseDeg)?;
        chk(
            self.symmetry,
            MIN_SYMMETRY,
            MAX_SYMMETRY,
            E::InvalidSymmetry,
        )?;
        chk(
            self.edge_softness,
            MIN_EDGE_SOFT,
            MAX_EDGE_SOFT,
            E::InvalidEdgeSoftness,
        )?;
        chk(self.shape_curve, -1.0, 1.0, E::InvalidShapeCurve)?;
        chk(
            self.smoothing_ms,
            MIN_SMOOTH_MS,
            MAX_SMOOTH_MS,
            E::InvalidSmoothingMs,
        )?;
        chk(
            self.max_slew_per_ms,
            MIN_SLEW_MS,
            MAX_SLEW_MS,
            E::InvalidSlewRate,
        )?;
        chk(self.wet_mix, 0.0, 1.0, E::InvalidWetMix)?;
        chk(
            self.output_gain_db,
            MIN_GAIN_DB,
            MAX_GAIN_DB,
            E::InvalidOutputGainDb,
        )?;
        Ok(hz)
    }

    fn smoother_targets(&self, effective_hz: f64) -> [f64; 9] {
        [
            effective_hz,
            self.depth,
            self.mode_morph,
            self.stereo_phase_deg / 360.0,
            self.symmetry,
            self.edge_softness,
            self.shape_curve,
            self.wet_mix,
            db_to_linear_f64(self.output_gain_db),
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoTremoloSnapshot {
    pub left_phase_unit: f64,
    pub right_phase_unit: f64,
    pub left_lfo_bipolar: f64,
    pub right_lfo_bipolar: f64,
    pub left_gain_linear: f64,
    pub right_gain_linear: f64,
    pub pan_position: f64,
    pub equal_power_sum_sq: f64,
    pub effective_rate_hz: f64,
    pub processed_frames: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoBlockSummary {
    pub frames_processed: usize,
    pub peak_left: f32,
    pub peak_right: f32,
    pub min_gain_left: f32,
    pub max_gain_left: f32,
    pub min_gain_right: f32,
    pub max_gain_right: f32,
    pub max_gain_step_left: f32,
    pub max_gain_step_right: f32,
}

#[derive(Debug, Clone, Copy)]
struct OnePoleSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl OnePoleSmoother {
    fn new(initial: f64, smoothing_ms: f64, sample_rate_hz: f64) -> Self {
        let mut s = Self {
            current: initial,
            target: initial,
            coeff: 1.0,
        };
        s.set_smoothing(smoothing_ms, sample_rate_hz);
        s
    }

    fn set_smoothing(&mut self, smoothing_ms: f64, sample_rate_hz: f64) {
        let tau = ((smoothing_ms * 0.001) * sample_rate_hz).max(1.0);
        self.coeff = 1.0 - exp_approx_f64(-1.0 / tau);
    }

    fn snap(&mut self, value: f64) {
        self.current = value;
        self.target = value;
    }

    #[inline]
    fn next(&mut self) -> f64 {
        self.current += self.coeff * (self.target - self.current);
        if abs_f64(self.target - self.current) < 1.0e-12 {
            self.current = self.target;
        }
        self.current
    }
}

#[derive(Debug, Clone, Copy)]
struct SlewLimiter {
    current: f64,
    max_step: f64,
}

impl SlewLimiter {
    fn new(initial: f64, max_slew_per_ms: f64, sample_rate_hz: f64) -> Self {
        Self {
            current: initial,
            max_step: ((max_slew_per_ms * 1_000.0) / sample_rate_hz).max(1.0e-6),
        }
    }

    fn set_rate(&mut self, max_slew_per_ms: f64, sample_rate_hz: f64) {
        self.max_step = ((max_slew_per_ms * 1_000.0) / sample_rate_hz).max(1.0e-6);
    }

    #[inline]
    fn process(&mut self, target: f64) -> f64 {
        self.current += (target - self.current).clamp(-self.max_step, self.max_step);
        self.current
    }
}

struct BlockSummaryAcc {
    frames: usize,
    peak_l: f64,
    peak_r: f64,
    min_gl: f64,
    max_gl: f64,
    min_gr: f64,
    max_gr: f64,
    prev_gl: f64,
    prev_gr: f64,
    max_step_l: f64,
    max_step_r: f64,
}

impl BlockSummaryAcc {
    fn new(init_gl: f64, init_gr: f64) -> Self {
        Self {
            frames: 0,
            peak_l: 0.0,
            peak_r: 0.0,
            min_gl: f64::INFINITY,
            max_gl: f64::NEG_INFINITY,
            min_gr: f64::INFINITY,
            max_gr: f64::NEG_INFINITY,
            prev_gl: init_gl,
            prev_gr: init_gr,
            max_step_l: 0.0,
            max_step_r: 0.0,
        }
    }

    #[inline]
    fn record(&mut self, out_l: f64, out_r: f64, gl: f64, gr: f64) {
        self.frames += 1;
        self.peak_l = self.peak_l.max(abs_f64(out_l));
        self.peak_r = self.peak_r.max(abs_f64(out_r));
        self.min_gl = self.min_gl.min(gl);
        self.max_gl = self.max_gl.max(gl);
        self.min_gr = self.min_gr.min(gr);
        self.max_gr = self.max_gr.max(gr);
        self.max_step_l = self.max_step_l.max(abs_f64(gl - self.prev_gl));
        self.max_step_r = self.max_step_r.max(abs_f64(gr - self.prev_gr));
        self.prev_gl = gl;
        self.prev_gr = gr;
    }

    fn finish(self, fallback_gl: f64, fallback_gr: f64) -> StereoBlockSummary {
        let (min_l, max_l, min_r, max_r) = if self.frames == 0 {
            (fallback_gl, fallback_gl, fallback_gr, fallback_gr)
        } else {
            (self.min_gl, self.max_gl, self.min_gr, self.max_gr)
        };
        StereoBlockSummary {
            frames_processed: self.frames,
            peak_left: self.peak_l as f32,
            peak_right: self.peak_r as f32,
            min_gain_left: min_l as f32,
            max_gain_left: max_l as f32,
            min_gain_right: min_r as f32,
            max_gain_right: max_r as f32,
            max_gain_step_left: self.max_step_l as f32,
            max_gain_step_right: self.max_step_r as f32,
        }
    }
}

#[inline]
pub fn warp_phase_symmetry(phase: f64, symmetry: f64) -> f64 {
    let p = wrap_unit_phase(phase);
    let s = symmetry.clamp(MIN_SYMMETRY, MAX_SYMMETRY);
    if p < s {
        0.5 * (p / s)
    } else {
        0.5 + 0.5 * ((p - s) / (1.0 - s))
    }
}

#[inline]
pub fn apply_lfo_shape_curve(value: f64, shape_curve: f64) -> f64 {
    let v = value.clamp(-1.0, 1.0);
    let c = shape_curve.clamp(-1.0, 1.0);
    if abs_f64(c) < 1.0e-9 {
        return v;
    }
    if c > 0.0 {
        let drive = 1.0 + 3.0 * c;
        let denom = tanh_approx_f64(drive);
        if abs_f64(denom) < 1.0e-12 {
            v
        } else {
            (tanh_approx_f64(v * drive) / denom).clamp(-1.0, 1.0)
        }
    } else {
        let k = -c;
        let a = abs_f64(v);
        (v * ((1.0 - k) + k * a * a)).clamp(-1.0, 1.0)
    }
}

#[inline]
pub fn evaluate_lfo_waveform(
    phase: f64,
    waveform: LfoWaveform,
    symmetry: f64,
    edge_softness: f64,
    shape_curve: f64,
) -> f64 {
    let p = wrap_unit_phase(phase);
    let s = symmetry.clamp(MIN_SYMMETRY, MAX_SYMMETRY);
    let soft = edge_softness.clamp(MIN_EDGE_SOFT, MAX_EDGE_SOFT);
    let raw = match waveform {
        LfoWaveform::Sine => sin_approx_f64(TAU * warp_phase_symmetry(p, s)),
        LfoWaveform::Triangle => {
            let wp = warp_phase_symmetry(p, s);
            if wp < 0.25 {
                4.0 * wp
            } else if wp < 0.75 {
                2.0 - 4.0 * wp
            } else {
                4.0 * wp - 4.0
            }
        }
        LfoWaveform::SoftSquare => {
            let w = soft * s.min(1.0 - s);
            let hw = 0.5 * w;
            if p < hw {
                -cos_approx_f64(PI * (0.5 + 0.5 * (p / hw)))
            } else if p < s - hw {
                1.0
            } else if p < s + hw {
                cos_approx_f64(PI * ((p - (s - hw)) / w))
            } else if p < 1.0 - hw {
                -1.0
            } else {
                -cos_approx_f64(PI * (0.5 * ((p - (1.0 - hw)) / hw)))
            }
        }
        LfoWaveform::SawUp | LfoWaveform::SawDown => {
            let wp = warp_phase_symmetry(p, s);
            let reset_w = soft * 0.5;
            let ramp_end = 1.0 - reset_w;
            let up = if wp < ramp_end {
                -1.0 + 2.0 * (wp / ramp_end)
            } else {
                cos_approx_f64(PI * ((wp - ramp_end) / reset_w))
            };
            if waveform == LfoWaveform::SawUp {
                up
            } else {
                -up
            }
        }
    };
    apply_lfo_shape_curve(raw, shape_curve)
}

#[inline]
pub fn evaluate_pan_law(
    pan_position: f64,
    pan_law: PanLaw,
    center_unity_compensation: bool,
) -> (f64, f64) {
    let u = 0.5 * (pan_position.clamp(-1.0, 1.0) + 1.0);
    let theta = u * FRAC_PI_2;
    let (raw_l, raw_r, comp) = match pan_law {
        PanLaw::ConstantPowerSinCos => (cos_approx_f64(theta), sin_approx_f64(theta), SQRT_2),
        PanLaw::ConstantPowerMinus45Db => {
            let gl = sqrt_approx_f64((cos_approx_f64(theta) * (1.0 - u)).max(0.0));
            let gr = sqrt_approx_f64((sin_approx_f64(theta) * u).max(0.0));
            (gl, gr, 1.0 / sqrt_approx_f64(0.5 / SQRT_2))
        }
        PanLaw::LinearMinus6Db => (1.0 - u, u, 2.0),
    };
    if center_unity_compensation {
        (raw_l * comp, raw_r * comp)
    } else {
        (raw_l, raw_r)
    }
}

#[derive(Debug, Clone)]
pub struct StereoTremoloAutopanDsp {
    config: StereoTremoloConfig,
    phase_unit: f64,
    smoothers: [OnePoleSmoother; 9],
    left_gain_slew: SlewLimiter,
    right_gain_slew: SlewLimiter,
    last: StereoTremoloSnapshot,
}

impl StereoTremoloAutopanDsp {
    pub fn new(config: StereoTremoloConfig) -> Result<Self, StereoTremoloError> {
        let hz = config.validate()?;
        let (sr, sm, slew) = (
            config.sample_rate_hz,
            config.smoothing_ms,
            config.max_slew_per_ms,
        );
        let init = config.smoother_targets(hz);
        let mut engine = Self {
            config,
            phase_unit: 0.0,
            smoothers: init.map(|v| OnePoleSmoother::new(v, sm, sr)),
            left_gain_slew: SlewLimiter::new(1.0, slew, sr),
            right_gain_slew: SlewLimiter::new(1.0, slew, sr),
            last: StereoTremoloSnapshot {
                left_phase_unit: 0.0,
                right_phase_unit: wrap_unit_phase(init[IDX_PHASE]),
                left_lfo_bipolar: 0.0,
                right_lfo_bipolar: 0.0,
                left_gain_linear: 1.0,
                right_gain_linear: 1.0,
                pan_position: 0.0,
                equal_power_sum_sq: 1.0,
                effective_rate_hz: hz,
                processed_frames: 0,
            },
        };
        engine.prime_initial_gains();
        Ok(engine)
    }

    fn prime_initial_gains(&mut self) {
        let p_l = self.phase_unit;
        let p_r = wrap_unit_phase(p_l + self.smoothers[IDX_PHASE].current);
        let (lfo_l, lfo_r, g_l, g_r, pan, eq_sq) = self.compute_target_gains(
            p_l,
            p_r,
            self.smoothers[IDX_DEPTH].current,
            self.smoothers[IDX_MORPH].current,
            self.smoothers[IDX_SYM].current,
            self.smoothers[IDX_EDGE].current,
            self.smoothers[IDX_CURVE].current,
        );
        self.left_gain_slew.current = g_l;
        self.right_gain_slew.current = g_r;
        self.last = StereoTremoloSnapshot {
            left_phase_unit: p_l,
            right_phase_unit: p_r,
            left_lfo_bipolar: lfo_l,
            right_lfo_bipolar: lfo_r,
            left_gain_linear: g_l,
            right_gain_linear: g_r,
            pan_position: pan,
            equal_power_sum_sq: eq_sq,
            effective_rate_hz: self.smoothers[IDX_RATE].current,
            processed_frames: self.last.processed_frames,
        };
    }

    pub fn config(&self) -> StereoTremoloConfig {
        self.config
    }

    pub fn update_config(&mut self, next: StereoTremoloConfig) -> Result<(), StereoTremoloError> {
        let hz = next.validate()?;
        for (smoother, target) in self.smoothers.iter_mut().zip(next.smoother_targets(hz)) {
            smoother.set_smoothing(next.smoothing_ms, next.sample_rate_hz);
            smoother.target = target;
        }
        self.left_gain_slew
            .set_rate(next.max_slew_per_ms, next.sample_rate_hz);
        self.right_gain_slew
            .set_rate(next.max_slew_per_ms, next.sample_rate_hz);
        self.config = next;
        Ok(())
    }

    pub fn set_rate_mode(&mut self, rate_mode: LfoRateMode) -> Result<(), StereoTremoloError> {
        let hz = rate_mode.validate()?;
        self.config.rate_mode = rate_mode;
        self.smoothers[IDX_RATE].target = hz;
        Ok(())
    }

    pub fn set_depth(&mut self, depth: f64) -> Result<(), StereoTremoloError> {
        chk(depth, 0.0, 1.0, StereoTremoloError::InvalidDepth)?;
        self.config.depth = depth;
        self.smoothers[IDX_DEPTH].target = depth;
        Ok(())
    }

    pub fn set_mode_morph(&mut self, mode_morph: f64) -> Result<(), StereoTremoloError> {
        chk(mode_morph, 0.0, 1.0, StereoTremoloError::InvalidModeMorph)?;
        self.config.mode_morph = mode_morph;
        self.smoothers[IDX_MORPH].target = mode_morph;
        Ok(())
    }

    pub fn set_stereo_phase_deg(&mut self, phase_deg: f64) -> Result<(), StereoTremoloError> {
        chk(
            phase_deg,
            0.0,
            360.0,
            StereoTremoloError::InvalidStereoPhaseDeg,
        )?;
        self.config.stereo_phase_deg = phase_deg;
        self.smoothers[IDX_PHASE].target = phase_deg / 360.0;
        Ok(())
    }

    pub fn set_waveform(&mut self, waveform: LfoWaveform) {
        self.config.waveform = waveform;
    }

    pub fn reset(&mut self) {
        let hz = self.config.rate_mode.validate().unwrap_or(4.0);
        self.phase_unit = 0.0;
        for (smoother, val) in self
            .smoothers
            .iter_mut()
            .zip(self.config.smoother_targets(hz))
        {
            smoother.snap(val);
        }
        self.last.processed_frames = 0;
        self.prime_initial_gains();
    }

    pub fn reset_phase(&mut self, phase_deg: f64) -> Result<(), StereoTremoloError> {
        chk(
            phase_deg,
            0.0,
            360.0,
            StereoTremoloError::InvalidRetriggerPhaseDeg,
        )?;
        self.phase_unit = wrap_unit_phase(phase_deg / 360.0);
        Ok(())
    }

    pub fn snapshot(&self) -> StereoTremoloSnapshot {
        self.last
    }

    #[inline]
    #[allow(clippy::too_many_arguments)]
    fn compute_target_gains(
        &self,
        left_phase: f64,
        right_phase: f64,
        depth: f64,
        mode_morph: f64,
        symmetry: f64,
        edge_softness: f64,
        shape_curve: f64,
    ) -> (f64, f64, f64, f64, f64, f64) {
        let lfo_l = evaluate_lfo_waveform(
            left_phase,
            self.config.waveform,
            symmetry,
            edge_softness,
            shape_curve,
        );
        let lfo_r = evaluate_lfo_waveform(
            right_phase,
            self.config.waveform,
            symmetry,
            edge_softness,
            shape_curve,
        );
        let trem_l = 1.0 - depth * (1.0 - 0.5 * (lfo_l + 1.0));
        let trem_r = 1.0 - depth * (1.0 - 0.5 * (lfo_r + 1.0));
        let pan_pos = (depth * lfo_l).clamp(-1.0, 1.0);
        let (pan_l, pan_r) = match self.config.autopan_topology {
            AutoPanTopology::EqualPowerMonoLinked => evaluate_pan_law(
                pan_pos,
                self.config.pan_law,
                self.config.center_unity_compensation,
            ),
            AutoPanTopology::PhaseOffsetStereoBalance => {
                let (pl, _) = evaluate_pan_law(
                    pan_pos,
                    self.config.pan_law,
                    self.config.center_unity_compensation,
                );
                let (_, pr) = evaluate_pan_law(
                    (-depth * lfo_r).clamp(-1.0, 1.0),
                    self.config.pan_law,
                    self.config.center_unity_compensation,
                );
                (pl, pr)
            }
        };
        let (raw_l, raw_r) = evaluate_pan_law(pan_pos, self.config.pan_law, false);
        let inv = 1.0 - mode_morph;
        (
            lfo_l,
            lfo_r,
            inv * trem_l + mode_morph * pan_l,
            inv * trem_r + mode_morph * pan_r,
            pan_pos,
            raw_l * raw_l + raw_r * raw_r,
        )
    }

    #[inline]
    pub fn process_sample_f64(&mut self, left: f64, right: f64) -> (f64, f64) {
        let (in_l, in_r) = (sanitize_f64(left), sanitize_f64(right));
        let mut vals = [0.0; 9];
        for (slot, smoother) in vals.iter_mut().zip(self.smoothers.iter_mut()) {
            *slot = smoother.next();
        }
        let p_l = self.phase_unit;
        let p_r = wrap_unit_phase(p_l + vals[IDX_PHASE]);
        let (lfo_l, lfo_r, target_l, target_r, pan_pos, eq_sq) = self.compute_target_gains(
            p_l,
            p_r,
            vals[IDX_DEPTH],
            vals[IDX_MORPH],
            vals[IDX_SYM],
            vals[IDX_EDGE],
            vals[IDX_CURVE],
        );
        let smooth_l = self.left_gain_slew.process(target_l);
        let smooth_r = self.right_gain_slew.process(target_r);
        let wet = vals[IDX_WET];
        let dry = 1.0 - wet;
        let out_l = (in_l * dry + in_l * smooth_l * wet) * vals[IDX_GAIN];
        let out_r = (in_r * dry + in_r * smooth_r * wet) * vals[IDX_GAIN];

        self.last = StereoTremoloSnapshot {
            left_phase_unit: p_l,
            right_phase_unit: p_r,
            left_lfo_bipolar: lfo_l,
            right_lfo_bipolar: lfo_r,
            left_gain_linear: smooth_l,
            right_gain_linear: smooth_r,
            pan_position: pan_pos,
            equal_power_sum_sq: eq_sq,
            effective_rate_hz: vals[IDX_RATE],
            processed_frames: self.last.processed_frames.saturating_add(1),
        };
        self.phase_unit =
            wrap_unit_phase(self.phase_unit + vals[IDX_RATE] / self.config.sample_rate_hz);
        (sanitize_f64(out_l), sanitize_f64(out_r))
    }

    #[inline]
    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let (out_l, out_r) = self.process_sample_f64(left as f64, right as f64);
        (out_l as f32, out_r as f32)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<StereoBlockSummary, StereoTremoloError> {
        if left.len() != right.len() {
            return Err(StereoTremoloError::MismatchedChannelLengths);
        }
        let mut acc = BlockSummaryAcc::new(self.last.left_gain_linear, self.last.right_gain_linear);
        for (sl, sr) in left.iter_mut().zip(right.iter_mut()) {
            let (ol, or) = self.process_sample_f64(*sl as f64, *sr as f64);
            *sl = ol as f32;
            *sr = or as f32;
            acc.record(
                ol,
                or,
                self.last.left_gain_linear,
                self.last.right_gain_linear,
            );
        }
        Ok(acc.finish(self.last.left_gain_linear, self.last.right_gain_linear))
    }

    pub fn process_interleaved(
        &mut self,
        interleaved: &mut [f32],
    ) -> Result<StereoBlockSummary, StereoTremoloError> {
        if !interleaved.len().is_multiple_of(2) {
            return Err(StereoTremoloError::OddInterleavedLength);
        }
        let mut acc = BlockSummaryAcc::new(self.last.left_gain_linear, self.last.right_gain_linear);
        for pair in interleaved.chunks_exact_mut(2) {
            let (ol, or) = self.process_sample_f64(pair[0] as f64, pair[1] as f64);
            pair[0] = ol as f32;
            pair[1] = or as f32;
            acc.record(
                ol,
                or,
                self.last.left_gain_linear,
                self.last.right_gain_linear,
            );
        }
        Ok(acc.finish(self.last.left_gain_linear, self.last.right_gain_linear))
    }
}
