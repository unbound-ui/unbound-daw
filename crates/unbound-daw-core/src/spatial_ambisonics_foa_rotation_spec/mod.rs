use std::error::Error;
use std::f64::consts::{FRAC_1_SQRT_2, PI, SQRT_2};
use std::fmt;

const FOA_CHANNEL_COUNT: usize = 4;
const MAX_SPEAKER_COUNT: usize = 64;
const DEFAULT_TOLERANCE: f64 = 1.0e-9;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const SUBNORMAL_FLOOR: f64 = 1.0e-30;
const MIN_SPHERE_SAMPLES: usize = 6;
const MAX_SPHERE_SAMPLES: usize = 4096;

const CHANNEL_SPECS: [FoaChannelSpec; FOA_CHANNEL_COUNT] = [
    FoaChannelSpec {
        acn_index: 0,
        fuma_index: 0,
        degree: 0,
        order_index: 0,
        label: "W",
        fuma_to_sn3d_gain: SQRT_2,
        sn3d_to_fuma_gain: FRAC_1_SQRT_2,
    },
    FoaChannelSpec {
        acn_index: 1,
        fuma_index: 2,
        degree: 1,
        order_index: -1,
        label: "Y",
        fuma_to_sn3d_gain: 1.0,
        sn3d_to_fuma_gain: 1.0,
    },
    FoaChannelSpec {
        acn_index: 2,
        fuma_index: 3,
        degree: 1,
        order_index: 0,
        label: "Z",
        fuma_to_sn3d_gain: 1.0,
        sn3d_to_fuma_gain: 1.0,
    },
    FoaChannelSpec {
        acn_index: 3,
        fuma_index: 1,
        degree: 1,
        order_index: 1,
        label: "X",
        fuma_to_sn3d_gain: 1.0,
        sn3d_to_fuma_gain: 1.0,
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoaFormat {
    AcnSn3d,
    FuMa,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RotationOrder {
    YawPitchRoll,
    RollPitchYaw,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoaDecoderMode {
    Basic,
    MaxRe,
    InPhase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoaSpeakerPreset {
    Quad,
    Surround50,
    Octahedron6,
    Cube8,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FoaChannelSpec {
    pub acn_index: usize,
    pub fuma_index: usize,
    pub degree: u8,
    pub order_index: i8,
    pub label: &'static str,
    pub fuma_to_sn3d_gain: f64,
    pub sn3d_to_fuma_gain: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FoaFrame {
    pub channels: [f64; 4],
    pub format: FoaFormat,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EulerAngles {
    pub yaw_rad: f64,
    pub pitch_rad: f64,
    pub roll_rad: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FoaRotationMatrix {
    pub entries: [[f64; 4]; 4],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OrthogonalityReport {
    pub max_abs_error: f64,
    pub determinant: f64,
    pub determinant_error: f64,
    pub w_channel_error: f64,
    pub is_valid: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnergyReport {
    pub input_energy: f64,
    pub output_energy: f64,
    pub absolute_error: f64,
    pub relative_error: f64,
    pub is_conserved: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerDirection {
    pub label: String,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub gain: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FoaDecodeMatrix {
    pub speakers: Vec<SpeakerDirection>,
    pub mode: FoaDecoderMode,
    pub format: FoaFormat,
    pub weights: Vec<[f64; 4]>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DecodeEnergyReport {
    pub min_energy: f64,
    pub max_energy: f64,
    pub mean_energy: f64,
    pub max_deviation: f64,
    pub ripple_db: f64,
    pub is_conserved: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FoaRotationError {
    InvalidChannelIndex { index: usize },
    NonFiniteValue { context: &'static str },
    InvalidTolerance { tolerance: f64 },
    InvalidSliceLength { expected: usize, actual: usize },
    MatrixNotOrthogonal { max_error: f64, determinant: f64 },
    EnergyNotConserved { relative_error: f64, tolerance: f64 },
    EmptySpeakers,
    TooManySpeakers { count: usize, max: usize },
    DuplicateSpeakerLabel { label: String },
    InvalidSpeakerGain { label: String, gain: f64 },
    InvalidSpeakerAngle { label: String },
    InvalidSampleCount { count: usize },
}

impl FoaRotationError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidChannelIndex { index } => {
                format!("一阶声道索引越界：{index}（有效范围为 0..=3）")
            }
            Self::NonFiniteValue { context } => {
                format!("检测到非有限数值（NaN 或 Inf）：{context}")
            }
            Self::InvalidTolerance { tolerance } => {
                format!("校验容差非法：{tolerance}（必须为有限非负数）")
            }
            Self::InvalidSliceLength { expected, actual } => {
                format!("缓冲区长度不匹配：期望 {expected}，实际 {actual}")
            }
            Self::MatrixNotOrthogonal {
                max_error,
                determinant,
            } => {
                format!(
                    "旋转矩阵未通过正交性校验：最大误差 {max_error:.3e}，行列式 {determinant:.6}"
                )
            }
            Self::EnergyNotConserved {
                relative_error,
                tolerance,
            } => {
                format!("声场能量未守恒：相对误差 {relative_error:.3e} 超过容差 {tolerance:.3e}")
            }
            Self::EmptySpeakers => "扬声器布局不能为空".to_string(),
            Self::TooManySpeakers { count, max } => {
                format!("扬声器数量 {count} 超过上限 {max}")
            }
            Self::DuplicateSpeakerLabel { label } => {
                format!("扬声器标签重复：{label}")
            }
            Self::InvalidSpeakerGain { label, gain } => {
                format!("扬声器 {label} 增益非法：{gain}（必须为有限正数）")
            }
            Self::InvalidSpeakerAngle { label } => {
                format!("扬声器 {label} 角度非法（方位角或俯仰角非有限或俯仰角超出 [-90, 90]）")
            }
            Self::InvalidSampleCount { count } => {
                format!(
                    "球面采样点数非法：{count}（有效范围为 {MIN_SPHERE_SAMPLES}..={MAX_SPHERE_SAMPLES}）"
                )
            }
        }
    }
}

impl fmt::Display for FoaRotationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for FoaRotationError {}

fn flush_subnormal(value: f64) -> f64 {
    if value.abs() < SUBNORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

fn validate_finite(value: f64, context: &'static str) -> Result<f64, FoaRotationError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(FoaRotationError::NonFiniteValue { context })
    }
}

fn validate_tolerance(tolerance: f64) -> Result<f64, FoaRotationError> {
    if tolerance.is_finite() && tolerance >= 0.0 {
        Ok(tolerance)
    } else {
        Err(FoaRotationError::InvalidTolerance { tolerance })
    }
}

fn fnv1a_update_f64(hash: u64, value: f64) -> u64 {
    let normalized = if value == 0.0 { 0.0 } else { value };
    let mut current = hash;
    for byte in normalized.to_le_bytes() {
        current ^= u64::from(byte);
        current = current.wrapping_mul(FNV_PRIME);
    }
    current
}

pub fn default_tolerance() -> f64 {
    DEFAULT_TOLERANCE
}

pub fn channel_specs() -> [FoaChannelSpec; 4] {
    CHANNEL_SPECS
}

pub fn acn_index_to_fuma(acn_index: usize) -> Result<usize, FoaRotationError> {
    match CHANNEL_SPECS.get(acn_index) {
        Some(spec) => Ok(spec.fuma_index),
        None => Err(FoaRotationError::InvalidChannelIndex { index: acn_index }),
    }
}

pub fn fuma_index_to_acn(fuma_index: usize) -> Result<usize, FoaRotationError> {
    for spec in &CHANNEL_SPECS {
        if spec.fuma_index == fuma_index {
            return Ok(spec.acn_index);
        }
    }
    Err(FoaRotationError::InvalidChannelIndex { index: fuma_index })
}

pub fn channel_spec_by_acn(acn_index: usize) -> Result<FoaChannelSpec, FoaRotationError> {
    match CHANNEL_SPECS.get(acn_index) {
        Some(spec) => Ok(*spec),
        None => Err(FoaRotationError::InvalidChannelIndex { index: acn_index }),
    }
}

pub fn channel_spec_by_fuma(fuma_index: usize) -> Result<FoaChannelSpec, FoaRotationError> {
    let acn_index = fuma_index_to_acn(fuma_index)?;
    channel_spec_by_acn(acn_index)
}

impl FoaFrame {
    pub fn new(channels: [f64; 4], format: FoaFormat) -> Result<Self, FoaRotationError> {
        let frame = Self { channels, format };
        frame.validate_finite()?;
        Ok(frame)
    }

    pub fn validate_finite(&self) -> Result<(), FoaRotationError> {
        for value in self.channels {
            validate_finite(value, "声场帧声道样本")?;
        }
        Ok(())
    }

    pub fn to_acn_sn3d(&self) -> Result<Self, FoaRotationError> {
        self.validate_finite()?;
        match self.format {
            FoaFormat::AcnSn3d => Ok(*self),
            FoaFormat::FuMa => Ok(Self {
                channels: [
                    flush_subnormal(self.channels[0] * SQRT_2),
                    flush_subnormal(self.channels[2]),
                    flush_subnormal(self.channels[3]),
                    flush_subnormal(self.channels[1]),
                ],
                format: FoaFormat::AcnSn3d,
            }),
        }
    }

    pub fn to_fuma(&self) -> Result<Self, FoaRotationError> {
        self.validate_finite()?;
        match self.format {
            FoaFormat::FuMa => Ok(*self),
            FoaFormat::AcnSn3d => Ok(Self {
                channels: [
                    flush_subnormal(self.channels[0] * FRAC_1_SQRT_2),
                    flush_subnormal(self.channels[3]),
                    flush_subnormal(self.channels[1]),
                    flush_subnormal(self.channels[2]),
                ],
                format: FoaFormat::FuMa,
            }),
        }
    }

    pub fn convert_to(&self, target: FoaFormat) -> Result<Self, FoaRotationError> {
        match target {
            FoaFormat::AcnSn3d => self.to_acn_sn3d(),
            FoaFormat::FuMa => self.to_fuma(),
        }
    }

    pub fn encode_direction(
        azimuth_rad: f64,
        elevation_rad: f64,
        gain: f64,
        format: FoaFormat,
    ) -> Result<Self, FoaRotationError> {
        validate_finite(azimuth_rad, "方位角")?;
        validate_finite(elevation_rad, "俯仰角")?;
        validate_finite(gain, "编码增益")?;
        let cos_el = elevation_rad.cos();
        let x = flush_subnormal(gain * cos_el * azimuth_rad.cos());
        let y = flush_subnormal(gain * cos_el * azimuth_rad.sin());
        let z = flush_subnormal(gain * elevation_rad.sin());
        let w = flush_subnormal(gain);
        let acn = Self {
            channels: [w, y, z, x],
            format: FoaFormat::AcnSn3d,
        };
        acn.convert_to(format)
    }

    pub fn energy(&self) -> Result<f64, FoaRotationError> {
        let acn = self.to_acn_sn3d()?;
        let sum = acn
            .channels
            .iter()
            .fold(0.0, |acc, sample| acc + sample * sample);
        Ok(sum)
    }

    pub fn digest_fnv1a(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        let fmt_tag: u8 = match self.format {
            FoaFormat::AcnSn3d => 1,
            FoaFormat::FuMa => 2,
        };
        hash ^= u64::from(fmt_tag);
        hash = hash.wrapping_mul(FNV_PRIME);
        for sample in self.channels {
            hash = fnv1a_update_f64(hash, sample);
        }
        hash
    }
}

impl EulerAngles {
    pub fn from_radians(yaw_rad: f64, pitch_rad: f64, roll_rad: f64) -> Self {
        Self {
            yaw_rad,
            pitch_rad,
            roll_rad,
        }
    }

    pub fn from_degrees(yaw_deg: f64, pitch_deg: f64, roll_deg: f64) -> Self {
        Self {
            yaw_rad: yaw_deg * (PI / 180.0),
            pitch_rad: pitch_deg * (PI / 180.0),
            roll_rad: roll_deg * (PI / 180.0),
        }
    }

    pub fn validate_finite(&self) -> Result<(), FoaRotationError> {
        validate_finite(self.yaw_rad, "偏航角 yaw")?;
        validate_finite(self.pitch_rad, "俯仰角 pitch")?;
        validate_finite(self.roll_rad, "横滚角 roll")?;
        Ok(())
    }
}

fn mat3_mul(a: [[f64; 3]; 3], b: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let mut out = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            let mut sum = 0.0;
            for k in 0..3 {
                sum += a[i][k] * b[k][j];
            }
            out[i][j] = flush_subnormal(sum);
        }
    }
    out
}

fn rot_z_3x3(yaw: f64) -> [[f64; 3]; 3] {
    let c = yaw.cos();
    let s = yaw.sin();
    [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]]
}

fn rot_y_3x3(pitch: f64) -> [[f64; 3]; 3] {
    let c = pitch.cos();
    let s = pitch.sin();
    [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]]
}

fn rot_x_3x3(roll: f64) -> [[f64; 3]; 3] {
    let c = roll.cos();
    let s = roll.sin();
    [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]]
}

fn xyz_to_acn_entries(r: [[f64; 3]; 3]) -> [[f64; 4]; 4] {
    let acn_to_xyz = [1usize, 2usize, 0usize];
    let mut entries = [[0.0; 4]; 4];
    entries[0][0] = 1.0;
    for row in 0..3 {
        for col in 0..3 {
            let xr = acn_to_xyz[row];
            let xc = acn_to_xyz[col];
            entries[row + 1][col + 1] = flush_subnormal(r[xr][xc]);
        }
    }
    entries
}

impl FoaRotationMatrix {
    pub fn identity() -> Self {
        Self {
            entries: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
        }
    }

    pub fn from_euler(angles: EulerAngles, order: RotationOrder) -> Result<Self, FoaRotationError> {
        angles.validate_finite()?;
        let rz = rot_z_3x3(angles.yaw_rad);
        let ry = rot_y_3x3(angles.pitch_rad);
        let rx = rot_x_3x3(angles.roll_rad);
        let r_xyz = match order {
            RotationOrder::YawPitchRoll => mat3_mul(mat3_mul(rz, ry), rx),
            RotationOrder::RollPitchYaw => mat3_mul(mat3_mul(rx, ry), rz),
        };
        Ok(Self {
            entries: xyz_to_acn_entries(r_xyz),
        })
    }

    pub fn from_yaw_pitch_roll_deg(
        yaw_deg: f64,
        pitch_deg: f64,
        roll_deg: f64,
    ) -> Result<Self, FoaRotationError> {
        Self::from_euler(
            EulerAngles::from_degrees(yaw_deg, pitch_deg, roll_deg),
            RotationOrder::YawPitchRoll,
        )
    }

    pub fn multiply(&self, rhs: &Self) -> Self {
        let mut out = [[0.0; 4]; 4];
        for i in 0..4 {
            for j in 0..4 {
                let mut sum = 0.0;
                for k in 0..4 {
                    sum += self.entries[i][k] * rhs.entries[k][j];
                }
                out[i][j] = flush_subnormal(sum);
            }
        }
        Self { entries: out }
    }

    pub fn transpose(&self) -> Self {
        let mut out = [[0.0; 4]; 4];
        for i in 0..4 {
            for j in 0..4 {
                out[i][j] = self.entries[j][i];
            }
        }
        Self { entries: out }
    }

    pub fn determinant(&self) -> f64 {
        let m = &self.entries;
        let minor = |skip_col: usize| -> f64 {
            let mut cols = [0usize; 3];
            let mut idx = 0;
            for c in 0..4 {
                if c != skip_col {
                    cols[idx] = c;
                    idx += 1;
                }
            }
            let a = m[1][cols[0]];
            let b = m[1][cols[1]];
            let c = m[1][cols[2]];
            let d = m[2][cols[0]];
            let e = m[2][cols[1]];
            let f = m[2][cols[2]];
            let g = m[3][cols[0]];
            let h = m[3][cols[1]];
            let i = m[3][cols[2]];
            a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g)
        };
        m[0][0] * minor(0) - m[0][1] * minor(1) + m[0][2] * minor(2) - m[0][3] * minor(3)
    }

    pub fn validate_finite(&self) -> Result<(), FoaRotationError> {
        for row in &self.entries {
            for value in row {
                validate_finite(*value, "旋转矩阵元素")?;
            }
        }
        Ok(())
    }

    pub fn apply_frame(&self, frame: &FoaFrame) -> Result<FoaFrame, FoaRotationError> {
        self.validate_finite()?;
        let acn = frame.to_acn_sn3d()?;
        let mut rotated = [0.0; 4];
        for row in 0..4 {
            let mut sum = 0.0;
            for col in 0..4 {
                sum += self.entries[row][col] * acn.channels[col];
            }
            rotated[row] = flush_subnormal(sum);
        }
        let result = FoaFrame {
            channels: rotated,
            format: FoaFormat::AcnSn3d,
        };
        result.convert_to(frame.format)
    }

    pub fn apply_slice(
        &self,
        input: &[f64],
        output: &mut [f64],
        format: FoaFormat,
    ) -> Result<(), FoaRotationError> {
        if input.len() != FOA_CHANNEL_COUNT {
            return Err(FoaRotationError::InvalidSliceLength {
                expected: FOA_CHANNEL_COUNT,
                actual: input.len(),
            });
        }
        if output.len() != FOA_CHANNEL_COUNT {
            return Err(FoaRotationError::InvalidSliceLength {
                expected: FOA_CHANNEL_COUNT,
                actual: output.len(),
            });
        }
        let frame = FoaFrame::new([input[0], input[1], input[2], input[3]], format)?;
        let rotated = self.apply_frame(&frame)?;
        output.copy_from_slice(&rotated.channels);
        Ok(())
    }

    pub fn apply_direction(&self, dir: [f64; 3]) -> Result<[f64; 3], FoaRotationError> {
        for value in dir {
            validate_finite(value, "方向向量分量")?;
        }
        let frame = FoaFrame::new([1.0, dir[1], dir[2], dir[0]], FoaFormat::AcnSn3d)?;
        let rotated = self.apply_frame(&frame)?;
        Ok([
            rotated.channels[3],
            rotated.channels[1],
            rotated.channels[2],
        ])
    }

    pub fn digest_fnv1a(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        for row in &self.entries {
            for value in row {
                hash = fnv1a_update_f64(hash, *value);
            }
        }
        hash
    }
}

pub fn validate_orthogonality(
    matrix: &FoaRotationMatrix,
    tolerance: f64,
) -> Result<OrthogonalityReport, FoaRotationError> {
    validate_tolerance(tolerance)?;
    matrix.validate_finite()?;
    let gram = matrix.transpose().multiply(matrix);
    let mut max_abs_error = 0.0f64;
    for i in 0..4 {
        for j in 0..4 {
            let expected = if i == j { 1.0 } else { 0.0 };
            let err = (gram.entries[i][j] - expected).abs();
            if err > max_abs_error {
                max_abs_error = err;
            }
        }
    }
    let determinant = matrix.determinant();
    let determinant_error = (determinant - 1.0).abs();
    let mut w_channel_error = (matrix.entries[0][0] - 1.0).abs();
    for idx in 1..4 {
        let row_err = matrix.entries[0][idx].abs();
        let col_err = matrix.entries[idx][0].abs();
        if row_err > w_channel_error {
            w_channel_error = row_err;
        }
        if col_err > w_channel_error {
            w_channel_error = col_err;
        }
    }
    let is_valid = max_abs_error <= tolerance
        && determinant_error <= tolerance
        && w_channel_error <= tolerance;
    Ok(OrthogonalityReport {
        max_abs_error,
        determinant,
        determinant_error,
        w_channel_error,
        is_valid,
    })
}

pub fn assert_orthogonal(
    matrix: &FoaRotationMatrix,
    tolerance: f64,
) -> Result<OrthogonalityReport, FoaRotationError> {
    let report = validate_orthogonality(matrix, tolerance)?;
    if report.is_valid {
        Ok(report)
    } else {
        Err(FoaRotationError::MatrixNotOrthogonal {
            max_error: report.max_abs_error,
            determinant: report.determinant,
        })
    }
}

pub fn check_energy_conservation(
    before: &FoaFrame,
    after: &FoaFrame,
    tolerance: f64,
) -> Result<EnergyReport, FoaRotationError> {
    validate_tolerance(tolerance)?;
    let input_energy = before.energy()?;
    let output_energy = after.energy()?;
    let absolute_error = (output_energy - input_energy).abs();
    let denom = if input_energy > 1.0e-12 {
        input_energy
    } else {
        1.0
    };
    let relative_error = absolute_error / denom;
    let is_conserved = relative_error <= tolerance;
    Ok(EnergyReport {
        input_energy,
        output_energy,
        absolute_error,
        relative_error,
        is_conserved,
    })
}

pub fn assert_energy_conserved(
    before: &FoaFrame,
    after: &FoaFrame,
    tolerance: f64,
) -> Result<EnergyReport, FoaRotationError> {
    let report = check_energy_conservation(before, after, tolerance)?;
    if report.is_conserved {
        Ok(report)
    } else {
        Err(FoaRotationError::EnergyNotConserved {
            relative_error: report.relative_error,
            tolerance,
        })
    }
}

impl FoaDecoderMode {
    pub fn order_gains(&self) -> (f64, f64) {
        match self {
            Self::Basic => (1.0, 1.0),
            Self::MaxRe => (1.0, 1.0 / 3.0f64.sqrt()),
            Self::InPhase => (1.0, 1.0 / 3.0),
        }
    }
}

pub fn preset_speakers(preset: FoaSpeakerPreset) -> Vec<SpeakerDirection> {
    match preset {
        FoaSpeakerPreset::Quad => vec![
            SpeakerDirection {
                label: "FL".to_string(),
                azimuth_deg: 45.0,
                elevation_deg: 0.0,
                gain: 1.0,
            },
            SpeakerDirection {
                label: "BL".to_string(),
                azimuth_deg: 135.0,
                elevation_deg: 0.0,
                gain: 1.0,
            },
            SpeakerDirection {
                label: "BR".to_string(),
                azimuth_deg: -135.0,
                elevation_deg: 0.0,
                gain: 1.0,
            },
            SpeakerDirection {
                label: "FR".to_string(),
                azimuth_deg: -45.0,
                elevation_deg: 0.0,
                gain: 1.0,
            },
        ],
        FoaSpeakerPreset::Surround50 => vec![
            SpeakerDirection {
                label: "L".to_string(),
                azimuth_deg: 30.0,
                elevation_deg: 0.0,
                gain: 1.0,
            },
            SpeakerDirection {
                label: "C".to_string(),
                azimuth_deg: 0.0,
                elevation_deg: 0.0,
                gain: 1.0,
            },
            SpeakerDirection {
                label: "R".to_string(),
                azimuth_deg: -30.0,
                elevation_deg: 0.0,
                gain: 1.0,
            },
            SpeakerDirection {
                label: "Ls".to_string(),
                azimuth_deg: 110.0,
                elevation_deg: 0.0,
                gain: 1.0,
            },
            SpeakerDirection {
                label: "Rs".to_string(),
                azimuth_deg: -110.0,
                elevation_deg: 0.0,
                gain: 1.0,
            },
        ],
        FoaSpeakerPreset::Octahedron6 => vec![
            SpeakerDirection {
                label: "Front".to_string(),
                azimuth_deg: 0.0,
                elevation_deg: 0.0,
                gain: 1.0,
            },
            SpeakerDirection {
                label: "Left".to_string(),
                azimuth_deg: 90.0,
                elevation_deg: 0.0,
                gain: 1.0,
            },
            SpeakerDirection {
                label: "Back".to_string(),
                azimuth_deg: 180.0,
                elevation_deg: 0.0,
                gain: 1.0,
            },
            SpeakerDirection {
                label: "Right".to_string(),
                azimuth_deg: -90.0,
                elevation_deg: 0.0,
                gain: 1.0,
            },
            SpeakerDirection {
                label: "Top".to_string(),
                azimuth_deg: 0.0,
                elevation_deg: 90.0,
                gain: 1.0,
            },
            SpeakerDirection {
                label: "Bottom".to_string(),
                azimuth_deg: 0.0,
                elevation_deg: -90.0,
                gain: 1.0,
            },
        ],
        FoaSpeakerPreset::Cube8 => {
            let el = (1.0f64 / 3.0f64.sqrt()).asin().to_degrees();
            vec![
                SpeakerDirection {
                    label: "UFL".to_string(),
                    azimuth_deg: 45.0,
                    elevation_deg: el,
                    gain: 1.0,
                },
                SpeakerDirection {
                    label: "UBL".to_string(),
                    azimuth_deg: 135.0,
                    elevation_deg: el,
                    gain: 1.0,
                },
                SpeakerDirection {
                    label: "UBR".to_string(),
                    azimuth_deg: -135.0,
                    elevation_deg: el,
                    gain: 1.0,
                },
                SpeakerDirection {
                    label: "UFR".to_string(),
                    azimuth_deg: -45.0,
                    elevation_deg: el,
                    gain: 1.0,
                },
                SpeakerDirection {
                    label: "LFL".to_string(),
                    azimuth_deg: 45.0,
                    elevation_deg: -el,
                    gain: 1.0,
                },
                SpeakerDirection {
                    label: "LBL".to_string(),
                    azimuth_deg: 135.0,
                    elevation_deg: -el,
                    gain: 1.0,
                },
                SpeakerDirection {
                    label: "LBR".to_string(),
                    azimuth_deg: -135.0,
                    elevation_deg: -el,
                    gain: 1.0,
                },
                SpeakerDirection {
                    label: "LFR".to_string(),
                    azimuth_deg: -45.0,
                    elevation_deg: -el,
                    gain: 1.0,
                },
            ]
        }
    }
}

fn validate_speakers(speakers: &[SpeakerDirection]) -> Result<(), FoaRotationError> {
    if speakers.is_empty() {
        return Err(FoaRotationError::EmptySpeakers);
    }
    if speakers.len() > MAX_SPEAKER_COUNT {
        return Err(FoaRotationError::TooManySpeakers {
            count: speakers.len(),
            max: MAX_SPEAKER_COUNT,
        });
    }
    for (i, spk) in speakers.iter().enumerate() {
        if !spk.azimuth_deg.is_finite()
            || !spk.elevation_deg.is_finite()
            || !(-90.0..=90.0).contains(&spk.elevation_deg)
        {
            return Err(FoaRotationError::InvalidSpeakerAngle {
                label: spk.label.clone(),
            });
        }
        if !spk.gain.is_finite() || spk.gain <= 0.0 {
            return Err(FoaRotationError::InvalidSpeakerGain {
                label: spk.label.clone(),
                gain: spk.gain,
            });
        }
        for other in &speakers[..i] {
            if other.label == spk.label {
                return Err(FoaRotationError::DuplicateSpeakerLabel {
                    label: spk.label.clone(),
                });
            }
        }
    }
    Ok(())
}

impl FoaDecodeMatrix {
    pub fn from_speakers(
        speakers: Vec<SpeakerDirection>,
        mode: FoaDecoderMode,
        format: FoaFormat,
    ) -> Result<Self, FoaRotationError> {
        validate_speakers(&speakers)?;
        let (g0, g1) = mode.order_gains();
        let norm_scale = 1.0 / (speakers.len() as f64).sqrt();
        let mut weights = Vec::with_capacity(speakers.len());
        for spk in &speakers {
            let az = spk.azimuth_deg * (PI / 180.0);
            let el = spk.elevation_deg * (PI / 180.0);
            let cos_el = el.cos();
            let x = cos_el * az.cos();
            let y = cos_el * az.sin();
            let z = el.sin();
            let s = norm_scale * spk.gain;
            let acn_w = s * g0;
            let acn_y = s * g1 * y;
            let acn_z = s * g1 * z;
            let acn_x = s * g1 * x;
            let row = match format {
                FoaFormat::AcnSn3d => [
                    flush_subnormal(acn_w),
                    flush_subnormal(acn_y),
                    flush_subnormal(acn_z),
                    flush_subnormal(acn_x),
                ],
                FoaFormat::FuMa => [
                    flush_subnormal(acn_w * SQRT_2),
                    flush_subnormal(acn_x),
                    flush_subnormal(acn_y),
                    flush_subnormal(acn_z),
                ],
            };
            weights.push(row);
        }
        Ok(Self {
            speakers,
            mode,
            format,
            weights,
        })
    }

    pub fn from_preset(
        preset: FoaSpeakerPreset,
        mode: FoaDecoderMode,
        format: FoaFormat,
    ) -> Result<Self, FoaRotationError> {
        Self::from_speakers(preset_speakers(preset), mode, format)
    }

    pub fn decode_frame(&self, frame: &FoaFrame) -> Result<Vec<f64>, FoaRotationError> {
        let converted = frame.convert_to(self.format)?;
        let mut outputs = Vec::with_capacity(self.weights.len());
        for row in &self.weights {
            let mut sum = 0.0;
            for ch in 0..4 {
                sum += row[ch] * converted.channels[ch];
            }
            outputs.push(flush_subnormal(sum));
        }
        Ok(outputs)
    }

    pub fn verify_spherical_energy(
        &self,
        sample_count: usize,
        tolerance: f64,
    ) -> Result<DecodeEnergyReport, FoaRotationError> {
        if !(MIN_SPHERE_SAMPLES..=MAX_SPHERE_SAMPLES).contains(&sample_count) {
            return Err(FoaRotationError::InvalidSampleCount {
                count: sample_count,
            });
        }
        validate_tolerance(tolerance)?;
        let golden_angle = PI * (3.0 - 5.0f64.sqrt());
        let mut min_energy = f64::INFINITY;
        let mut max_energy = 0.0f64;
        let mut sum_energy = 0.0f64;
        for idx in 0..sample_count {
            let t = (idx as f64 + 0.5) / sample_count as f64;
            let z = 1.0 - 2.0 * t;
            let elevation = z.clamp(-1.0, 1.0).asin();
            let azimuth = golden_angle * idx as f64;
            let frame = FoaFrame::encode_direction(azimuth, elevation, 1.0, self.format)?;
            let speaker_outputs = self.decode_frame(&frame)?;
            let energy = speaker_outputs.iter().fold(0.0, |acc, s| acc + s * s);
            if energy < min_energy {
                min_energy = energy;
            }
            if energy > max_energy {
                max_energy = energy;
            }
            sum_energy += energy;
        }
        let mean_energy = sum_energy / sample_count as f64;
        let max_deviation = (max_energy - mean_energy)
            .abs()
            .max((mean_energy - min_energy).abs());
        let ripple_db = if min_energy > 1.0e-12 {
            10.0 * (max_energy / min_energy).log10()
        } else {
            f64::INFINITY
        };
        let is_conserved = max_deviation <= tolerance;
        Ok(DecodeEnergyReport {
            min_energy,
            max_energy,
            mean_energy,
            max_deviation,
            ripple_db,
            is_conserved,
        })
    }
}

#[cfg(test)]
mod tests;
