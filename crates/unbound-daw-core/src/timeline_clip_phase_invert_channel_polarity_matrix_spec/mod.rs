use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_TRIM_DB: f64 = -60.0;
const MAX_TRIM_DB: f64 = 24.0;
const INV_SQRT_2: f64 = core::f64::consts::FRAC_1_SQRT_2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClipChannelLayout {
    Mono,
    Stereo,
    MidSide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PolarityState {
    Normal,
    Inverted,
}

impl PolarityState {
    pub fn multiplier(self) -> f64 {
        match self {
            Self::Normal => 1.0,
            Self::Inverted => -1.0,
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            Self::Normal => Self::Inverted,
            Self::Inverted => Self::Normal,
        }
    }

    pub fn is_inverted(self) -> bool {
        matches!(self, Self::Inverted)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelSwapMode {
    None,
    SwapLeftRight,
}

impl ChannelSwapMode {
    pub fn is_swapped(self) -> bool {
        matches!(self, Self::SwapLeftRight)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MonoSumMode {
    Disabled,
    MidHalf,
    UnitySum,
    LeftOnly,
    RightOnly,
    SideHalf,
    EqualPower,
}

impl MonoSumMode {
    pub fn is_enabled(self) -> bool {
        !matches!(self, Self::Disabled)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelPolaritySpec {
    pub clip_id: u64,
    pub layout: ClipChannelLayout,
    pub left_polarity: PolarityState,
    pub right_polarity: PolarityState,
    pub swap_mode: ChannelSwapMode,
    pub mono_sum: MonoSumMode,
    pub trim_db: f64,
    pub output_mono_dual: bool,
}

impl ChannelPolaritySpec {
    pub fn unity_stereo(clip_id: u64) -> Self {
        Self {
            clip_id,
            layout: ClipChannelLayout::Stereo,
            left_polarity: PolarityState::Normal,
            right_polarity: PolarityState::Normal,
            swap_mode: ChannelSwapMode::None,
            mono_sum: MonoSumMode::Disabled,
            trim_db: 0.0,
            output_mono_dual: false,
        }
    }

    pub fn unity_mono(clip_id: u64) -> Self {
        Self {
            clip_id,
            layout: ClipChannelLayout::Mono,
            left_polarity: PolarityState::Normal,
            right_polarity: PolarityState::Normal,
            swap_mode: ChannelSwapMode::None,
            mono_sum: MonoSumMode::Disabled,
            trim_db: 0.0,
            output_mono_dual: true,
        }
    }

    pub fn has_any_inversion(&self) -> bool {
        self.left_polarity.is_inverted() || self.right_polarity.is_inverted()
    }

    pub fn is_identity_intent(&self) -> bool {
        !self.has_any_inversion()
            && !self.swap_mode.is_swapped()
            && !self.mono_sum.is_enabled()
            && self.trim_db.abs() <= f64::EPSILON
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Matrix2x2 {
    pub ll: f64,
    pub lr: f64,
    pub rl: f64,
    pub rr: f64,
}

impl Matrix2x2 {
    pub fn identity() -> Self {
        Self {
            ll: 1.0,
            lr: 0.0,
            rl: 0.0,
            rr: 1.0,
        }
    }

    pub fn apply_stereo(&self, left: f64, right: f64) -> (f64, f64) {
        (
            self.ll * left + self.lr * right,
            self.rl * left + self.rr * right,
        )
    }

    pub fn apply_mono(&self, sample: f64) -> (f64, f64) {
        (self.ll * sample, self.rl * sample)
    }

    pub fn determinant(&self) -> f64 {
        self.ll * self.rr - self.lr * self.rl
    }

    pub fn frobenius_norm(&self) -> f64 {
        (self.ll * self.ll + self.lr * self.lr + self.rl * self.rl + self.rr * self.rr).sqrt()
    }

    pub fn max_row_l1_norm(&self) -> f64 {
        let row_l = self.ll.abs() + self.lr.abs();
        let row_r = self.rl.abs() + self.rr.abs();
        row_l.max(row_r)
    }

    pub fn is_identity(&self, tolerance: f64) -> bool {
        self.approx_eq(&Self::identity(), tolerance)
    }

    pub fn approx_eq(&self, other: &Self, tolerance: f64) -> bool {
        (self.ll - other.ll).abs() <= tolerance
            && (self.lr - other.lr).abs() <= tolerance
            && (self.rl - other.rl).abs() <= tolerance
            && (self.rr - other.rr).abs() <= tolerance
    }

    pub fn compose(&self, next: &Self) -> Self {
        Self {
            ll: next.ll * self.ll + next.lr * self.rl,
            lr: next.ll * self.lr + next.lr * self.rr,
            rl: next.rl * self.ll + next.rr * self.rl,
            rr: next.rl * self.lr + next.rr * self.rr,
        }
    }

    pub fn is_orthogonal(&self, tolerance: f64) -> bool {
        let g00 = self.ll * self.ll + self.rl * self.rl;
        let g01 = self.ll * self.lr + self.rl * self.rr;
        let g11 = self.lr * self.lr + self.rr * self.rr;
        (g00 - 1.0).abs() <= tolerance && g01.abs() <= tolerance && (g11 - 1.0).abs() <= tolerance
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PhaseMatrixError {
    EmptyClipId,
    InvalidTrimDb(f64),
    TrimDbOutOfRange { value: f64, min: f64, max: f64 },
    MonoSwapNotAllowed,
    MonoSumOnMonoClip,
    MidSideRequiresStereoSum,
    NonFiniteSample,
    DuplicateClipId(u64),
    ClipNotFound(u64),
    EmptyFrameBuffer,
    ChannelLengthMismatch { left_len: usize, right_len: usize },
    InvalidCorrelationThreshold(f64),
    InvalidCancelTolerance(f64),
}

impl fmt::Display for PhaseMatrixError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyClipId => write!(f, "片段标识不能为空（clip_id 不能为 0）"),
            Self::InvalidTrimDb(v) => write!(f, "增益微调 dB 必须为有限数值，当前值为 {v}"),
            Self::TrimDbOutOfRange { value, min, max } => {
                write!(f, "增益微调 {value} dB 超出允许范围 [{min}, {max}] dB")
            }
            Self::MonoSwapNotAllowed => write!(f, "单声道片段不允许启用左右声道互换"),
            Self::MonoSumOnMonoClip => write!(f, "单声道片段不支持立体声单声道求和模式"),
            Self::MidSideRequiresStereoSum => {
                write!(
                    f,
                    "中侧（Mid/Side）布局启用声道互换前必须先退出非法求和状态"
                )
            }
            Self::NonFiniteSample => write!(f, "音频采样包含 NaN 或无穷大数值"),
            Self::DuplicateClipId(id) => write!(f, "片段极性台账中已存在重复的片段标识 {id}"),
            Self::ClipNotFound(id) => write!(f, "未在片段极性台账中找到片段标识 {id}"),
            Self::EmptyFrameBuffer => write!(f, "音频帧缓冲区不能为空"),
            Self::ChannelLengthMismatch {
                left_len,
                right_len,
            } => write!(
                f,
                "左右声道采样长度不一致：左声道 {left_len}，右声道 {right_len}"
            ),
            Self::InvalidCorrelationThreshold(v) => {
                write!(f, "相位相关性阈值必须位于 [-1.0, 1.0]，当前值为 {v}")
            }
            Self::InvalidCancelTolerance(v) => {
                write!(f, "反相抵消检测容差必须为非负有限数值，当前值为 {v}")
            }
        }
    }
}

impl std::error::Error for PhaseMatrixError {}

#[derive(Debug, Clone, PartialEq)]
pub struct PhaseCorrelationReport {
    pub sample_count: usize,
    pub correlation: f64,
    pub is_mono_compatible: bool,
    pub is_phase_inverted_pair: bool,
    pub peak_left: f64,
    pub peak_right: f64,
    pub sum_peak: f64,
    pub headroom_loss_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CancellationCheckReport {
    pub max_abs_residual: f64,
    pub rms_residual: f64,
    pub fully_cancelled: bool,
}

#[derive(Debug, Clone, Default)]
pub struct ClipPolarityLedger {
    entries: BTreeMap<u64, ChannelPolaritySpec>,
}

impl ClipPolarityLedger {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, spec: ChannelPolaritySpec) -> Result<(), PhaseMatrixError> {
        validate_spec(&spec)?;
        if self.entries.contains_key(&spec.clip_id) {
            return Err(PhaseMatrixError::DuplicateClipId(spec.clip_id));
        }
        self.entries.insert(spec.clip_id, spec);
        Ok(())
    }

    pub fn update(&mut self, spec: ChannelPolaritySpec) -> Result<(), PhaseMatrixError> {
        validate_spec(&spec)?;
        if !self.entries.contains_key(&spec.clip_id) {
            return Err(PhaseMatrixError::ClipNotFound(spec.clip_id));
        }
        self.entries.insert(spec.clip_id, spec);
        Ok(())
    }

    pub fn remove(&mut self, clip_id: u64) -> Result<ChannelPolaritySpec, PhaseMatrixError> {
        self.entries
            .remove(&clip_id)
            .ok_or(PhaseMatrixError::ClipNotFound(clip_id))
    }

    pub fn get(&self, clip_id: u64) -> Option<&ChannelPolaritySpec> {
        self.entries.get(&clip_id)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn inverted_clip_ids(&self) -> BTreeSet<u64> {
        self.entries
            .iter()
            .filter(|(_, spec)| spec.has_any_inversion())
            .map(|(id, _)| *id)
            .collect()
    }

    pub fn swapped_clip_ids(&self) -> BTreeSet<u64> {
        self.entries
            .iter()
            .filter(|(_, spec)| spec.swap_mode.is_swapped())
            .map(|(id, _)| *id)
            .collect()
    }

    pub fn mono_summed_clip_ids(&self) -> BTreeSet<u64> {
        self.entries
            .iter()
            .filter(|(_, spec)| spec.mono_sum.is_enabled())
            .map(|(id, _)| *id)
            .collect()
    }

    pub fn compile_matrix_for(&self, clip_id: u64) -> Result<Matrix2x2, PhaseMatrixError> {
        let spec = self
            .entries
            .get(&clip_id)
            .ok_or(PhaseMatrixError::ClipNotFound(clip_id))?;
        compile_matrix(spec)
    }

    pub fn non_identity_count(&self, tolerance: f64) -> Result<usize, PhaseMatrixError> {
        let mut count = 0usize;
        for spec in self.entries.values() {
            let matrix = compile_matrix(spec)?;
            if !matrix.is_identity(tolerance) {
                count += 1;
            }
        }
        Ok(count)
    }
}

pub fn is_valid_swap_for_layout(layout: ClipChannelLayout, swap: ChannelSwapMode) -> bool {
    match layout {
        ClipChannelLayout::Mono => !swap.is_swapped(),
        ClipChannelLayout::Stereo | ClipChannelLayout::MidSide => true,
    }
}

pub fn validate_spec(spec: &ChannelPolaritySpec) -> Result<(), PhaseMatrixError> {
    if spec.clip_id == 0 {
        return Err(PhaseMatrixError::EmptyClipId);
    }
    if !spec.trim_db.is_finite() {
        return Err(PhaseMatrixError::InvalidTrimDb(spec.trim_db));
    }
    if spec.trim_db < MIN_TRIM_DB || spec.trim_db > MAX_TRIM_DB {
        return Err(PhaseMatrixError::TrimDbOutOfRange {
            value: spec.trim_db,
            min: MIN_TRIM_DB,
            max: MAX_TRIM_DB,
        });
    }
    if !is_valid_swap_for_layout(spec.layout, spec.swap_mode) {
        return Err(PhaseMatrixError::MonoSwapNotAllowed);
    }
    if matches!(spec.layout, ClipChannelLayout::Mono) && spec.mono_sum.is_enabled() {
        return Err(PhaseMatrixError::MonoSumOnMonoClip);
    }
    if matches!(spec.layout, ClipChannelLayout::MidSide)
        && spec.swap_mode.is_swapped()
        && matches!(spec.mono_sum, MonoSumMode::UnitySum)
    {
        return Err(PhaseMatrixError::MidSideRequiresStereoSum);
    }
    Ok(())
}

pub fn db_to_linear(db: f64) -> Result<f64, PhaseMatrixError> {
    if !db.is_finite() {
        return Err(PhaseMatrixError::InvalidTrimDb(db));
    }
    if db < MIN_TRIM_DB || db > MAX_TRIM_DB {
        return Err(PhaseMatrixError::TrimDbOutOfRange {
            value: db,
            min: MIN_TRIM_DB,
            max: MAX_TRIM_DB,
        });
    }
    Ok(10.0_f64.powf(db / 20.0))
}

pub fn compile_matrix(spec: &ChannelPolaritySpec) -> Result<Matrix2x2, PhaseMatrixError> {
    validate_spec(spec)?;
    let gain = db_to_linear(spec.trim_db)?;
    let pl = spec.left_polarity.multiplier();
    let pr = spec.right_polarity.multiplier();

    let stage1 = match spec.layout {
        ClipChannelLayout::Mono => Matrix2x2 {
            ll: pl,
            lr: 0.0,
            rl: if spec.output_mono_dual { pl } else { 0.0 },
            rr: 0.0,
        },
        ClipChannelLayout::Stereo => {
            if spec.swap_mode.is_swapped() {
                Matrix2x2 {
                    ll: 0.0,
                    lr: pl,
                    rl: pr,
                    rr: 0.0,
                }
            } else {
                Matrix2x2 {
                    ll: pl,
                    lr: 0.0,
                    rl: 0.0,
                    rr: pr,
                }
            }
        }
        ClipChannelLayout::MidSide => {
            let decode = Matrix2x2 {
                ll: 1.0,
                lr: 1.0,
                rl: 1.0,
                rr: -1.0,
            };
            let polarity = if spec.swap_mode.is_swapped() {
                Matrix2x2 {
                    ll: 0.0,
                    lr: pl,
                    rl: pr,
                    rr: 0.0,
                }
            } else {
                Matrix2x2 {
                    ll: pl,
                    lr: 0.0,
                    rl: 0.0,
                    rr: pr,
                }
            };
            polarity.compose(&decode)
        }
    };

    let sum_stage = match spec.mono_sum {
        MonoSumMode::Disabled => Matrix2x2::identity(),
        MonoSumMode::MidHalf => Matrix2x2 {
            ll: 0.5,
            lr: 0.5,
            rl: 0.5,
            rr: 0.5,
        },
        MonoSumMode::UnitySum => Matrix2x2 {
            ll: 1.0,
            lr: 1.0,
            rl: 1.0,
            rr: 1.0,
        },
        MonoSumMode::LeftOnly => Matrix2x2 {
            ll: 1.0,
            lr: 0.0,
            rl: 1.0,
            rr: 0.0,
        },
        MonoSumMode::RightOnly => Matrix2x2 {
            ll: 0.0,
            lr: 1.0,
            rl: 0.0,
            rr: 1.0,
        },
        MonoSumMode::SideHalf => Matrix2x2 {
            ll: 0.5,
            lr: -0.5,
            rl: 0.5,
            rr: -0.5,
        },
        MonoSumMode::EqualPower => Matrix2x2 {
            ll: INV_SQRT_2,
            lr: INV_SQRT_2,
            rl: INV_SQRT_2,
            rr: INV_SQRT_2,
        },
    };

    let combined = stage1.compose(&sum_stage);
    Ok(Matrix2x2 {
        ll: combined.ll * gain,
        lr: combined.lr * gain,
        rl: combined.rl * gain,
        rr: combined.rr * gain,
    })
}

pub fn process_stereo_frame(
    spec: &ChannelPolaritySpec,
    left: f64,
    right: f64,
) -> Result<(f64, f64), PhaseMatrixError> {
    if !left.is_finite() || !right.is_finite() {
        return Err(PhaseMatrixError::NonFiniteSample);
    }
    let matrix = compile_matrix(spec)?;
    Ok(matrix.apply_stereo(left, right))
}

pub fn process_mono_frame(
    spec: &ChannelPolaritySpec,
    sample: f64,
) -> Result<(f64, f64), PhaseMatrixError> {
    if !sample.is_finite() {
        return Err(PhaseMatrixError::NonFiniteSample);
    }
    let matrix = compile_matrix(spec)?;
    Ok(matrix.apply_mono(sample))
}

pub fn process_stereo_buffer(
    spec: &ChannelPolaritySpec,
    left: &[f64],
    right: &[f64],
) -> Result<(Vec<f64>, Vec<f64>), PhaseMatrixError> {
    if left.len() != right.len() {
        return Err(PhaseMatrixError::ChannelLengthMismatch {
            left_len: left.len(),
            right_len: right.len(),
        });
    }
    if left.is_empty() {
        return Err(PhaseMatrixError::EmptyFrameBuffer);
    }
    let matrix = compile_matrix(spec)?;
    let mut out_left = Vec::with_capacity(left.len());
    let mut out_right = Vec::with_capacity(right.len());
    for (&l, &r) in left.iter().zip(right.iter()) {
        if !l.is_finite() || !r.is_finite() {
            return Err(PhaseMatrixError::NonFiniteSample);
        }
        let (ol, or) = matrix.apply_stereo(l, r);
        out_left.push(ol);
        out_right.push(or);
    }
    Ok((out_left, out_right))
}

pub fn analyze_phase_correlation(
    left: &[f64],
    right: &[f64],
    min_compatible: f64,
) -> Result<PhaseCorrelationReport, PhaseMatrixError> {
    if !min_compatible.is_finite() || !(-1.0..=1.0).contains(&min_compatible) {
        return Err(PhaseMatrixError::InvalidCorrelationThreshold(
            min_compatible,
        ));
    }
    if left.len() != right.len() {
        return Err(PhaseMatrixError::ChannelLengthMismatch {
            left_len: left.len(),
            right_len: right.len(),
        });
    }
    if left.is_empty() {
        return Err(PhaseMatrixError::EmptyFrameBuffer);
    }
    let mut dot = 0.0;
    let mut energy_l = 0.0;
    let mut energy_r = 0.0;
    let mut peak_l = 0.0_f64;
    let mut peak_r = 0.0_f64;
    let mut sum_peak = 0.0_f64;

    for (&l, &r) in left.iter().zip(right.iter()) {
        if !l.is_finite() || !r.is_finite() {
            return Err(PhaseMatrixError::NonFiniteSample);
        }
        dot += l * r;
        energy_l += l * l;
        energy_r += r * r;
        peak_l = peak_l.max(l.abs());
        peak_r = peak_r.max(r.abs());
        sum_peak = sum_peak.max((0.5 * (l + r)).abs());
    }

    let denom = (energy_l * energy_r).sqrt();
    let correlation = if denom <= f64::EPSILON {
        0.0
    } else {
        (dot / denom).clamp(-1.0, 1.0)
    };
    let max_channel_peak = peak_l.max(peak_r);
    let headroom_loss_db = if max_channel_peak <= f64::EPSILON || sum_peak <= f64::EPSILON {
        0.0
    } else {
        20.0 * (sum_peak / max_channel_peak).log10()
    };

    Ok(PhaseCorrelationReport {
        sample_count: left.len(),
        correlation,
        is_mono_compatible: correlation >= min_compatible,
        is_phase_inverted_pair: correlation <= -0.95,
        peak_left: peak_l,
        peak_right: peak_r,
        sum_peak,
        headroom_loss_db,
    })
}

pub fn verify_phase_cancellation(
    a: &[f64],
    b: &[f64],
    tolerance: f64,
) -> Result<CancellationCheckReport, PhaseMatrixError> {
    if !tolerance.is_finite() || tolerance < 0.0 {
        return Err(PhaseMatrixError::InvalidCancelTolerance(tolerance));
    }
    if a.len() != b.len() {
        return Err(PhaseMatrixError::ChannelLengthMismatch {
            left_len: a.len(),
            right_len: b.len(),
        });
    }
    if a.is_empty() {
        return Err(PhaseMatrixError::EmptyFrameBuffer);
    }
    let mut max_abs = 0.0_f64;
    let mut sum_sq = 0.0_f64;
    for (&sa, &sb) in a.iter().zip(b.iter()) {
        if !sa.is_finite() || !sb.is_finite() {
            return Err(PhaseMatrixError::NonFiniteSample);
        }
        let residual = (sa + sb).abs();
        max_abs = max_abs.max(residual);
        sum_sq += residual * residual;
    }
    let rms = (sum_sq / (a.len() as f64)).sqrt();
    Ok(CancellationCheckReport {
        max_abs_residual: max_abs,
        rms_residual: rms,
        fully_cancelled: max_abs <= tolerance,
    })
}

pub fn compose_clip_chain(specs: &[ChannelPolaritySpec]) -> Result<Matrix2x2, PhaseMatrixError> {
    let mut acc = Matrix2x2::identity();
    for spec in specs {
        let next = compile_matrix(spec)?;
        acc = acc.compose(&next);
    }
    Ok(acc)
}

pub fn recommend_mono_sum_mode(correlation: f64) -> MonoSumMode {
    if !correlation.is_finite() {
        return MonoSumMode::Disabled;
    }
    if correlation <= -0.5 {
        MonoSumMode::LeftOnly
    } else if correlation < 0.2 {
        MonoSumMode::EqualPower
    } else {
        MonoSumMode::MidHalf
    }
}

#[cfg(test)]
mod tests;
