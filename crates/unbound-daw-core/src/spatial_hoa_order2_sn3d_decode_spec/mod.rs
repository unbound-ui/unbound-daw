use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const HOA2_ORDER: usize = 2;
const HOA2_CHANNEL_COUNT: usize = 9;
const MAX_SPEAKERS_LIMIT: usize = 16;
const MIN_SPEAKERS_HOA2: usize = 9;
const NORMALIZATION_TOLERANCE: f64 = 1e-6;
const ORTHOGONALITY_TOLERANCE: f64 = 1e-5;
const CONDITION_NUMBER_LIMIT: f64 = 100.0;
const DECODE_RESIDUAL_TOLERANCE: f64 = 1e-4;
const UNIT_VECTOR_TOLERANCE: f64 = 1e-4;
const PIVOT_TOLERANCE: f64 = 1e-12;
const DENORMAL_THRESHOLD: f64 = 1e-20;
const JACOBI_MAX_SWEEPS: usize = 64;
const JACOBI_EPS: f64 = 1e-13;
const SQRT_3: f64 = 1.732_050_807_568_877_2;
const HALF_SQRT_3: f64 = 0.866_025_403_784_438_6;
const SQRT_5: f64 = 2.236_067_977_499_79;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NormalizationConvention {
    Sn3d,
    N3d,
    Fuma,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Hoa2ChannelSpec {
    pub acn: usize,
    pub order: usize,
    pub degree: i32,
    pub label: &'static str,
}

impl Hoa2ChannelSpec {
    pub fn all() -> [Self; HOA2_CHANNEL_COUNT] {
        [
            Self {
                acn: 0,
                order: 0,
                degree: 0,
                label: "W",
            },
            Self {
                acn: 1,
                order: 1,
                degree: -1,
                label: "Y",
            },
            Self {
                acn: 2,
                order: 1,
                degree: 0,
                label: "Z",
            },
            Self {
                acn: 3,
                order: 1,
                degree: 1,
                label: "X",
            },
            Self {
                acn: 4,
                order: 2,
                degree: -2,
                label: "V",
            },
            Self {
                acn: 5,
                order: 2,
                degree: -1,
                label: "T",
            },
            Self {
                acn: 6,
                order: 2,
                degree: 0,
                label: "R",
            },
            Self {
                acn: 7,
                order: 2,
                degree: 1,
                label: "S",
            },
            Self {
                acn: 8,
                order: 2,
                degree: 2,
                label: "U",
            },
        ]
    }

    pub fn channel_count() -> usize {
        HOA2_CHANNEL_COUNT
    }

    pub fn max_order() -> usize {
        HOA2_ORDER
    }

    pub fn from_acn(acn: usize) -> Result<Self, Hoa2DecodeSpecError> {
        let specs = Self::all();
        specs
            .get(acn)
            .copied()
            .ok_or(Hoa2DecodeSpecError::InvalidAcnIndex { acn })
    }

    pub fn acn_from_order_degree(order: usize, degree: i32) -> Result<usize, Hoa2DecodeSpecError> {
        if order > HOA2_ORDER {
            return Err(Hoa2DecodeSpecError::InvalidOrderDegree { order, degree });
        }
        let max_deg = order as i32;
        if degree < -max_deg || degree > max_deg {
            return Err(Hoa2DecodeSpecError::InvalidOrderDegree { order, degree });
        }
        let base = order * order + order;
        let acn = (base as i32 + degree) as usize;
        Ok(acn)
    }

    pub fn expected_sn3d_factor(&self) -> f64 {
        sn3d_factor(self.order, self.degree)
    }

    pub fn expected_n3d_factor(&self) -> f64 {
        self.expected_sn3d_factor() * sn3d_to_n3d_ratio(self.order)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerLayoutEntry {
    pub speaker_id: u32,
    pub label: String,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub weight: f64,
}

impl SpeakerLayoutEntry {
    pub fn new(
        speaker_id: u32,
        label: impl Into<String>,
        azimuth_deg: f64,
        elevation_deg: f64,
        weight: f64,
    ) -> Self {
        Self {
            speaker_id,
            label: label.into(),
            azimuth_deg,
            elevation_deg,
            weight,
        }
    }

    pub fn direction(&self) -> Result<[f64; 3], Hoa2DecodeSpecError> {
        if !self.azimuth_deg.is_finite() {
            return Err(Hoa2DecodeSpecError::NonFiniteInput { field: "方位角" });
        }
        if !self.elevation_deg.is_finite() {
            return Err(Hoa2DecodeSpecError::NonFiniteInput { field: "仰角" });
        }
        let az = self.azimuth_deg.to_radians();
        let el = self.elevation_deg.to_radians();
        spherical_to_unit_cartesian(az, el)
    }

    pub fn encoding_row(&self) -> Result<[f64; HOA2_CHANNEL_COUNT], Hoa2DecodeSpecError> {
        let dir = self.direction()?;
        eval_hoa2_sn3d_basis(dir)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hoa2DecodeConfig {
    pub normalization_tolerance: f64,
    pub orthogonality_tolerance: f64,
    pub condition_number_limit: f64,
    pub decode_residual_tolerance: f64,
    pub unit_vector_tolerance: f64,
    pub regularization_lambda: f64,
    pub min_speakers: usize,
    pub max_speakers: usize,
}

impl Default for Hoa2DecodeConfig {
    fn default() -> Self {
        Self {
            normalization_tolerance: NORMALIZATION_TOLERANCE,
            orthogonality_tolerance: ORTHOGONALITY_TOLERANCE,
            condition_number_limit: CONDITION_NUMBER_LIMIT,
            decode_residual_tolerance: DECODE_RESIDUAL_TOLERANCE,
            unit_vector_tolerance: UNIT_VECTOR_TOLERANCE,
            regularization_lambda: 0.0,
            min_speakers: MIN_SPEAKERS_HOA2,
            max_speakers: MAX_SPEAKERS_LIMIT,
        }
    }
}

impl Hoa2DecodeConfig {
    pub fn validate(&self) -> Result<(), Hoa2DecodeSpecError> {
        check_positive_finite(self.normalization_tolerance, "归一化容差")?;
        check_positive_finite(self.orthogonality_tolerance, "正交性容差")?;
        check_positive_finite(self.condition_number_limit, "条件数上限")?;
        check_positive_finite(self.decode_residual_tolerance, "解码残差容差")?;
        check_positive_finite(self.unit_vector_tolerance, "单位向量容差")?;
        if !self.regularization_lambda.is_finite() || self.regularization_lambda < 0.0 {
            return Err(Hoa2DecodeSpecError::InvalidRegularization);
        }
        if self.min_speakers == 0 || self.min_speakers > self.max_speakers {
            return Err(Hoa2DecodeSpecError::SpeakerCountOutOfRange {
                count: self.min_speakers,
                min: 1,
                max: self.max_speakers,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PseudoinverseDecodeReport {
    pub speaker_count: usize,
    pub channel_count: usize,
    pub rank: usize,
    pub condition_number: f64,
    pub reconstruction_max_error: f64,
    pub reconstruction_frobenius_error: f64,
    pub max_speaker_gain: f64,
    pub order_energy_diag: [f64; HOA2_ORDER + 1],
    pub decode_matrix: Vec<[f64; HOA2_CHANNEL_COUNT]>,
    pub speaker_energy_by_id: BTreeMap<u32, f64>,
    pub valid: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hoa2DecodeSpecError {
    InvalidAcnIndex {
        acn: usize,
    },
    InvalidOrderDegree {
        order: usize,
        degree: i32,
    },
    NonFiniteInput {
        field: &'static str,
    },
    InvalidTolerance {
        field: &'static str,
    },
    InvalidRegularization,
    SpeakerCountOutOfRange {
        count: usize,
        min: usize,
        max: usize,
    },
    DuplicateSpeakerId {
        speaker_id: u32,
    },
    InvalidSpeakerWeight {
        speaker_id: u32,
    },
    NonUnitDirectionVector,
    DimensionMismatch {
        expected: usize,
        actual: usize,
    },
    RankDeficientLayout {
        rank: usize,
        required: usize,
    },
    ConditionNumberExceeded,
    ReconstructionErrorExceeded,
    NormalizationErrorExceeded {
        acn: usize,
    },
    AdditionTheoremViolated {
        order: usize,
    },
}

impl Hoa2DecodeSpecError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidAcnIndex { .. } => "HOA2 通道索引超出有效范围（0 至 8）",
            Self::InvalidOrderDegree { .. } => "球谐函数阶数或次数超出二阶范围",
            Self::NonFiniteInput { .. } => "空间解码参数包含非法数值（NaN 或无穷大）",
            Self::InvalidTolerance { .. } => "校验容差参数必须为有限正数",
            Self::InvalidRegularization => "正则化阻尼系数必须为有限非负数",
            Self::SpeakerCountOutOfRange { .. } => "扬声器数量超出 HOA2 解码允许范围",
            Self::DuplicateSpeakerId { .. } => "扬声器布局存在重复编号",
            Self::InvalidSpeakerWeight { .. } => "扬声器权重必须为有限正数",
            Self::NonUnitDirectionVector => "方向向量未归一化为单位长度",
            Self::DimensionMismatch { .. } => "解码矩阵维度与扬声器数量不匹配",
            Self::RankDeficientLayout { .. } => "扬声器几何布局秩不足，无法稳定执行 HOA2 伪逆解码",
            Self::ConditionNumberExceeded => "编码矩阵条件数超出稳定解码上限",
            Self::ReconstructionErrorExceeded => "伪逆解码重编码误差超出允许容差",
            Self::NormalizationErrorExceeded { .. } => "ACN/SN3D 通道归一化校验未通过",
            Self::AdditionTheoremViolated { .. } => "球谐函数加法定理能量守恒校验未通过",
        }
    }
}

impl fmt::Display for Hoa2DecodeSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl std::error::Error for Hoa2DecodeSpecError {}

pub fn sanitize_f64(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

pub fn sn3d_to_n3d_ratio(order: usize) -> f64 {
    match order {
        0 => 1.0,
        1 => SQRT_3,
        2 => SQRT_5,
        _ => ((2 * order + 1) as f64).sqrt(),
    }
}

pub fn sn3d_factor(order: usize, degree: i32) -> f64 {
    let abs_m = degree.unsigned_abs() as usize;
    if abs_m > order {
        return 0.0;
    }
    let delta_factor = if abs_m == 0 { 1.0 } else { 2.0 };
    let num = factorial(order - abs_m);
    let den = factorial(order + abs_m);
    if den == 0.0 {
        return 0.0;
    }
    (delta_factor * num / den).sqrt()
}

pub fn spherical_to_unit_cartesian(
    azimuth_rad: f64,
    elevation_rad: f64,
) -> Result<[f64; 3], Hoa2DecodeSpecError> {
    if !azimuth_rad.is_finite() {
        return Err(Hoa2DecodeSpecError::NonFiniteInput { field: "方位角" });
    }
    if !elevation_rad.is_finite() {
        return Err(Hoa2DecodeSpecError::NonFiniteInput { field: "仰角" });
    }
    let cos_el = elevation_rad.cos();
    let x = sanitize_f64(cos_el * azimuth_rad.cos());
    let y = sanitize_f64(cos_el * azimuth_rad.sin());
    let z = sanitize_f64(elevation_rad.sin());
    Ok([x, y, z])
}

pub fn eval_hoa2_sn3d_basis(
    direction: [f64; 3],
) -> Result<[f64; HOA2_CHANNEL_COUNT], Hoa2DecodeSpecError> {
    let [x, y, z] = direction;
    if !x.is_finite() || !y.is_finite() || !z.is_finite() {
        return Err(Hoa2DecodeSpecError::NonFiniteInput {
            field: "方向向量"
        });
    }
    let norm_sq = x * x + y * y + z * z;
    if (norm_sq - 1.0).abs() > UNIT_VECTOR_TOLERANCE {
        return Err(Hoa2DecodeSpecError::NonUnitDirectionVector);
    }
    Ok([
        1.0,
        sanitize_f64(y),
        sanitize_f64(z),
        sanitize_f64(x),
        sanitize_f64(SQRT_3 * x * y),
        sanitize_f64(SQRT_3 * y * z),
        sanitize_f64(0.5 * (3.0 * z * z - 1.0)),
        sanitize_f64(SQRT_3 * x * z),
        sanitize_f64(HALF_SQRT_3 * (x * x - y * y)),
    ])
}

pub fn eval_hoa2_n3d_basis(
    direction: [f64; 3],
) -> Result<[f64; HOA2_CHANNEL_COUNT], Hoa2DecodeSpecError> {
    let sn3d = eval_hoa2_sn3d_basis(direction)?;
    Ok(convert_sn3d_to_n3d(&sn3d))
}

pub fn convert_sn3d_to_n3d(frame: &[f64; HOA2_CHANNEL_COUNT]) -> [f64; HOA2_CHANNEL_COUNT] {
    let specs = Hoa2ChannelSpec::all();
    let mut out = [0.0; HOA2_CHANNEL_COUNT];
    for (idx, spec) in specs.iter().enumerate() {
        out[idx] = sanitize_f64(frame[idx] * sn3d_to_n3d_ratio(spec.order));
    }
    out
}

pub fn convert_n3d_to_sn3d(frame: &[f64; HOA2_CHANNEL_COUNT]) -> [f64; HOA2_CHANNEL_COUNT] {
    let specs = Hoa2ChannelSpec::all();
    let mut out = [0.0; HOA2_CHANNEL_COUNT];
    for (idx, spec) in specs.iter().enumerate() {
        out[idx] = sanitize_f64(frame[idx] / sn3d_to_n3d_ratio(spec.order));
    }
    out
}

pub fn verify_addition_theorem(
    direction: [f64; 3],
    tolerance: f64,
) -> Result<[f64; HOA2_ORDER + 1], Hoa2DecodeSpecError> {
    check_positive_finite(tolerance, "容差")?;
    let basis = eval_hoa2_sn3d_basis(direction)?;
    let e0 = basis[0] * basis[0];
    let e1 = basis[1] * basis[1] + basis[2] * basis[2] + basis[3] * basis[3];
    let e2 = basis[4] * basis[4]
        + basis[5] * basis[5]
        + basis[6] * basis[6]
        + basis[7] * basis[7]
        + basis[8] * basis[8];
    let energies = [e0, e1, e2];
    for (order, energy) in energies.iter().enumerate() {
        if (energy - 1.0).abs() > tolerance {
            return Err(Hoa2DecodeSpecError::AdditionTheoremViolated { order });
        }
    }
    Ok(energies)
}

pub fn validate_sn3d_channel_gains(
    gains: &[f64; HOA2_CHANNEL_COUNT],
    tolerance: f64,
) -> Result<(), Hoa2DecodeSpecError> {
    check_positive_finite(tolerance, "容差")?;
    let specs = Hoa2ChannelSpec::all();
    for (idx, spec) in specs.iter().enumerate() {
        let value = gains[idx];
        if !value.is_finite() {
            return Err(Hoa2DecodeSpecError::NonFiniteInput {
                field: "通道增益"
            });
        }
        let expected = spec.expected_sn3d_factor();
        if (value - expected).abs() > tolerance {
            return Err(Hoa2DecodeSpecError::NormalizationErrorExceeded { acn: idx });
        }
    }
    Ok(())
}

pub fn validate_speaker_layout(
    speakers: &[SpeakerLayoutEntry],
    config: &Hoa2DecodeConfig,
) -> Result<BTreeSet<u32>, Hoa2DecodeSpecError> {
    config.validate()?;
    let count = speakers.len();
    if count < config.min_speakers || count > config.max_speakers {
        return Err(Hoa2DecodeSpecError::SpeakerCountOutOfRange {
            count,
            min: config.min_speakers,
            max: config.max_speakers,
        });
    }
    let mut ids = BTreeSet::new();
    for entry in speakers {
        if !entry.weight.is_finite() || entry.weight <= 0.0 {
            return Err(Hoa2DecodeSpecError::InvalidSpeakerWeight {
                speaker_id: entry.speaker_id,
            });
        }
        let _dir = entry.direction()?;
        if !ids.insert(entry.speaker_id) {
            return Err(Hoa2DecodeSpecError::DuplicateSpeakerId {
                speaker_id: entry.speaker_id,
            });
        }
    }
    Ok(ids)
}

pub fn build_encoding_matrix(
    speakers: &[SpeakerLayoutEntry],
) -> Result<Vec<[f64; HOA2_CHANNEL_COUNT]>, Hoa2DecodeSpecError> {
    let mut matrix = Vec::with_capacity(speakers.len());
    for speaker in speakers {
        matrix.push(speaker.encoding_row()?);
    }
    Ok(matrix)
}

pub fn compute_gram_matrix(
    encoding: &[[f64; HOA2_CHANNEL_COUNT]],
) -> [[f64; HOA2_CHANNEL_COUNT]; HOA2_CHANNEL_COUNT] {
    let mut gram = [[0.0; HOA2_CHANNEL_COUNT]; HOA2_CHANNEL_COUNT];
    for row in encoding {
        for r in 0..HOA2_CHANNEL_COUNT {
            let rv = row[r];
            for c in 0..HOA2_CHANNEL_COUNT {
                gram[r][c] += rv * row[c];
            }
        }
    }
    gram
}

pub fn compute_weighted_gram_matrix(
    encoding: &[[f64; HOA2_CHANNEL_COUNT]],
    speakers: &[SpeakerLayoutEntry],
) -> Result<[[f64; HOA2_CHANNEL_COUNT]; HOA2_CHANNEL_COUNT], Hoa2DecodeSpecError> {
    if encoding.len() != speakers.len() {
        return Err(Hoa2DecodeSpecError::DimensionMismatch {
            expected: speakers.len(),
            actual: encoding.len(),
        });
    }
    let mut gram = [[0.0; HOA2_CHANNEL_COUNT]; HOA2_CHANNEL_COUNT];
    for (row, speaker) in encoding.iter().zip(speakers.iter()) {
        let w = speaker.weight;
        for r in 0..HOA2_CHANNEL_COUNT {
            let rv = row[r] * w;
            for c in 0..HOA2_CHANNEL_COUNT {
                gram[r][c] += rv * row[c];
            }
        }
    }
    Ok(gram)
}

pub fn compute_pseudoinverse_decode(
    speakers: &[SpeakerLayoutEntry],
    config: &Hoa2DecodeConfig,
) -> Result<PseudoinverseDecodeReport, Hoa2DecodeSpecError> {
    let _ids = validate_speaker_layout(speakers, config)?;
    let encoding = build_encoding_matrix(speakers)?;
    let raw_gram = compute_weighted_gram_matrix(&encoding, speakers)?;
    let eigenvalues = jacobi_eigenvalues_9x9(&raw_gram);
    let max_eig = eigenvalues.iter().copied().fold(0.0_f64, f64::max);
    let rank_threshold = (max_eig * 1e-10).max(PIVOT_TOLERANCE);
    let rank = eigenvalues
        .iter()
        .filter(|&&ev| ev > rank_threshold)
        .count();

    if rank < HOA2_CHANNEL_COUNT && config.regularization_lambda == 0.0 {
        return Err(Hoa2DecodeSpecError::RankDeficientLayout {
            rank,
            required: HOA2_CHANNEL_COUNT,
        });
    }

    let min_eig = eigenvalues.iter().copied().fold(f64::INFINITY, f64::min);
    let raw_cond = if min_eig <= 0.0 || !min_eig.is_finite() {
        f64::INFINITY
    } else {
        (max_eig / min_eig).sqrt()
    };

    if config.regularization_lambda == 0.0 && raw_cond > config.condition_number_limit {
        return Err(Hoa2DecodeSpecError::ConditionNumberExceeded);
    }

    let mut damped_gram = raw_gram;
    if config.regularization_lambda > 0.0 {
        for idx in 0..HOA2_CHANNEL_COUNT {
            damped_gram[idx][idx] += config.regularization_lambda;
        }
    }

    let inv_gram = invert_symmetric_9x9(&damped_gram, PIVOT_TOLERANCE).map_err(|_| {
        Hoa2DecodeSpecError::RankDeficientLayout {
            rank,
            required: HOA2_CHANNEL_COUNT,
        }
    })?;

    let mut decode_matrix = Vec::with_capacity(speakers.len());
    for (row, speaker) in encoding.iter().zip(speakers.iter()) {
        let mut d_row = [0.0; HOA2_CHANNEL_COUNT];
        for c in 0..HOA2_CHANNEL_COUNT {
            let mut sum = 0.0;
            for k in 0..HOA2_CHANNEL_COUNT {
                sum += row[k] * inv_gram[k][c];
            }
            d_row[c] = sanitize_f64(sum * speaker.weight);
        }
        decode_matrix.push(d_row);
    }

    let mut report = evaluate_decode_metrics(speakers, &encoding, &decode_matrix, rank, raw_cond);
    let within_residual = report.reconstruction_max_error <= config.decode_residual_tolerance;
    let within_cond =
        config.regularization_lambda > 0.0 || raw_cond <= config.condition_number_limit;
    report.valid = within_residual && within_cond && rank == HOA2_CHANNEL_COUNT;

    if config.regularization_lambda == 0.0 && !within_residual {
        return Err(Hoa2DecodeSpecError::ReconstructionErrorExceeded);
    }

    Ok(report)
}

pub fn validate_decode_matrix(
    speakers: &[SpeakerLayoutEntry],
    decode_matrix: &[[f64; HOA2_CHANNEL_COUNT]],
    config: &Hoa2DecodeConfig,
) -> Result<PseudoinverseDecodeReport, Hoa2DecodeSpecError> {
    let _ids = validate_speaker_layout(speakers, config)?;
    if decode_matrix.len() != speakers.len() {
        return Err(Hoa2DecodeSpecError::DimensionMismatch {
            expected: speakers.len(),
            actual: decode_matrix.len(),
        });
    }
    for row in decode_matrix {
        for &val in row {
            if !val.is_finite() {
                return Err(Hoa2DecodeSpecError::NonFiniteInput {
                    field: "解码矩阵"
                });
            }
        }
    }
    let encoding = build_encoding_matrix(speakers)?;
    let raw_gram = compute_weighted_gram_matrix(&encoding, speakers)?;
    let eigenvalues = jacobi_eigenvalues_9x9(&raw_gram);
    let max_eig = eigenvalues.iter().copied().fold(0.0_f64, f64::max);
    let min_eig = eigenvalues.iter().copied().fold(f64::INFINITY, f64::min);
    let rank_threshold = (max_eig * 1e-10).max(PIVOT_TOLERANCE);
    let rank = eigenvalues
        .iter()
        .filter(|&&ev| ev > rank_threshold)
        .count();
    let cond = if min_eig <= 0.0 || !min_eig.is_finite() {
        f64::INFINITY
    } else {
        (max_eig / min_eig).sqrt()
    };

    let mut report = evaluate_decode_metrics(speakers, &encoding, decode_matrix, rank, cond);
    report.valid = report.reconstruction_max_error <= config.decode_residual_tolerance
        && cond <= config.condition_number_limit
        && rank == HOA2_CHANNEL_COUNT;
    Ok(report)
}

fn evaluate_decode_metrics(
    speakers: &[SpeakerLayoutEntry],
    encoding: &[[f64; HOA2_CHANNEL_COUNT]],
    decode_matrix: &[[f64; HOA2_CHANNEL_COUNT]],
    rank: usize,
    condition_number: f64,
) -> PseudoinverseDecodeReport {
    let mut product = [[0.0; HOA2_CHANNEL_COUNT]; HOA2_CHANNEL_COUNT];
    for (enc_row, dec_row) in encoding.iter().zip(decode_matrix.iter()) {
        for r in 0..HOA2_CHANNEL_COUNT {
            let er = enc_row[r];
            for c in 0..HOA2_CHANNEL_COUNT {
                product[r][c] += er * dec_row[c];
            }
        }
    }

    let mut max_err = 0.0_f64;
    let mut frob_sq = 0.0_f64;
    for r in 0..HOA2_CHANNEL_COUNT {
        for c in 0..HOA2_CHANNEL_COUNT {
            let target = if r == c { 1.0 } else { 0.0 };
            let diff = product[r][c] - target;
            let abs_diff = diff.abs();
            if abs_diff > max_err {
                max_err = abs_diff;
            }
            frob_sq += diff * diff;
        }
    }

    let order_energy_diag = [
        product[0][0],
        (product[1][1] + product[2][2] + product[3][3]) / 3.0,
        (product[4][4] + product[5][5] + product[6][6] + product[7][7] + product[8][8]) / 5.0,
    ];

    let mut max_speaker_gain = 0.0_f64;
    let mut speaker_energy_by_id = BTreeMap::new();
    for (speaker, dec_row) in speakers.iter().zip(decode_matrix.iter()) {
        let mut energy = 0.0;
        for &gain in dec_row {
            let abs_g = gain.abs();
            if abs_g > max_speaker_gain {
                max_speaker_gain = abs_g;
            }
            energy += gain * gain;
        }
        speaker_energy_by_id.insert(speaker.speaker_id, sanitize_f64(energy));
    }

    PseudoinverseDecodeReport {
        speaker_count: speakers.len(),
        channel_count: HOA2_CHANNEL_COUNT,
        rank,
        condition_number,
        reconstruction_max_error: max_err,
        reconstruction_frobenius_error: frob_sq.sqrt(),
        max_speaker_gain,
        order_energy_diag,
        decode_matrix: decode_matrix.to_vec(),
        speaker_energy_by_id,
        valid: false,
    }
}

fn invert_symmetric_9x9(
    matrix: &[[f64; HOA2_CHANNEL_COUNT]; HOA2_CHANNEL_COUNT],
    pivot_tol: f64,
) -> Result<[[f64; HOA2_CHANNEL_COUNT]; HOA2_CHANNEL_COUNT], Hoa2DecodeSpecError> {
    let mut a = *matrix;
    let mut inv = [[0.0; HOA2_CHANNEL_COUNT]; HOA2_CHANNEL_COUNT];
    for i in 0..HOA2_CHANNEL_COUNT {
        inv[i][i] = 1.0;
    }

    for col in 0..HOA2_CHANNEL_COUNT {
        let mut pivot_row = col;
        let mut pivot_abs = a[col][col].abs();
        for row in (col + 1)..HOA2_CHANNEL_COUNT {
            let cand = a[row][col].abs();
            if cand > pivot_abs {
                pivot_abs = cand;
                pivot_row = row;
            }
        }
        if !pivot_abs.is_finite() || pivot_abs <= pivot_tol {
            return Err(Hoa2DecodeSpecError::RankDeficientLayout {
                rank: col,
                required: HOA2_CHANNEL_COUNT,
            });
        }
        if pivot_row != col {
            a.swap(col, pivot_row);
            inv.swap(col, pivot_row);
        }
        let diag = a[col][col];
        for c in 0..HOA2_CHANNEL_COUNT {
            a[col][c] /= diag;
            inv[col][c] /= diag;
        }
        for row in 0..HOA2_CHANNEL_COUNT {
            if row == col {
                continue;
            }
            let factor = a[row][col];
            if factor == 0.0 {
                continue;
            }
            for c in 0..HOA2_CHANNEL_COUNT {
                a[row][c] -= factor * a[col][c];
                inv[row][c] -= factor * inv[col][c];
            }
        }
    }
    Ok(inv)
}

fn jacobi_eigenvalues_9x9(
    matrix: &[[f64; HOA2_CHANNEL_COUNT]; HOA2_CHANNEL_COUNT],
) -> [f64; HOA2_CHANNEL_COUNT] {
    let mut a = *matrix;
    for _sweep in 0..JACOBI_MAX_SWEEPS {
        let mut max_off = 0.0_f64;
        for p in 0..HOA2_CHANNEL_COUNT {
            for q in (p + 1)..HOA2_CHANNEL_COUNT {
                let apq = a[p][q].abs();
                if apq > max_off {
                    max_off = apq;
                }
            }
        }
        if max_off <= JACOBI_EPS {
            break;
        }
        for p in 0..HOA2_CHANNEL_COUNT {
            for q in (p + 1)..HOA2_CHANNEL_COUNT {
                let apq = a[p][q];
                if apq.abs() <= JACOBI_EPS {
                    continue;
                }
                let app = a[p][p];
                let aqq = a[q][q];
                let tau = (aqq - app) / (2.0 * apq);
                let t = if tau >= 0.0 {
                    1.0 / (tau + (1.0 + tau * tau).sqrt())
                } else {
                    -1.0 / (-tau + (1.0 + tau * tau).sqrt())
                };
                let c = 1.0 / (1.0 + t * t).sqrt();
                let s = t * c;

                a[p][p] = app - t * apq;
                a[q][q] = aqq + t * apq;
                a[p][q] = 0.0;
                a[q][p] = 0.0;

                for k in 0..HOA2_CHANNEL_COUNT {
                    if k == p || k == q {
                        continue;
                    }
                    let akp = a[k][p];
                    let akq = a[k][q];
                    let new_kp = c * akp - s * akq;
                    let new_kq = s * akp + c * akq;
                    a[k][p] = new_kp;
                    a[p][k] = new_kp;
                    a[k][q] = new_kq;
                    a[q][k] = new_kq;
                }
            }
        }
    }
    let mut eigs = [0.0; HOA2_CHANNEL_COUNT];
    for i in 0..HOA2_CHANNEL_COUNT {
        eigs[i] = sanitize_f64(a[i][i]);
    }
    eigs
}

fn factorial(n: usize) -> f64 {
    let mut acc = 1.0;
    for i in 2..=n {
        acc *= i as f64;
    }
    acc
}

fn check_positive_finite(value: f64, field: &'static str) -> Result<(), Hoa2DecodeSpecError> {
    if !value.is_finite() || value <= 0.0 {
        return Err(Hoa2DecodeSpecError::InvalidTolerance { field });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
