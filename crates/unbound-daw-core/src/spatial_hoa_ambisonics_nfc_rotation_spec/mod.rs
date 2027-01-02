use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;

const MIN_HOA_ORDER: usize = 1;
const MAX_HOA_ORDER: usize = 5;
const MAX_HOA_CHANNELS: usize = 36;
const DEFAULT_SPEED_OF_SOUND_MPS: f64 = 343.0;
const MIN_NFC_DISTANCE_M: f64 = 0.05;
const MAX_NFC_DISTANCE_M: f64 = 100.0;
const MIN_FREQUENCY_HZ: f64 = 1.0;
const MAX_FREQUENCY_HZ: f64 = 96_000.0;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const DEFAULT_ORTHOGONALITY_TOLERANCE: f64 = 1e-10;
const DEFAULT_ENERGY_TOLERANCE: f64 = 1e-9;
const DENORMAL_THRESHOLD: f64 = 1e-20;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HoaOrder {
    First = 1,
    Second = 2,
    Third = 3,
    Fourth = 4,
    Fifth = 5,
}

impl HoaOrder {
    pub fn from_usize(order: usize) -> Result<Self, HoaNfcRotationError> {
        match order {
            1 => Ok(Self::First),
            2 => Ok(Self::Second),
            3 => Ok(Self::Third),
            4 => Ok(Self::Fourth),
            5 => Ok(Self::Fifth),
            _ => Err(HoaNfcRotationError::UnsupportedOrder {
                requested: order,
                min_order: MIN_HOA_ORDER,
                max_order: MAX_HOA_ORDER,
            }),
        }
    }

    pub fn as_usize(self) -> usize {
        self as usize
    }

    pub fn channel_count(self) -> usize {
        let n = self.as_usize() + 1;
        n * n
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::First => "一阶 Ambisonics（FOA，4 通道）",
            Self::Second => "二阶 Ambisonics（HOA-2，9 通道）",
            Self::Third => "三阶 Ambisonics（HOA-3，16 通道）",
            Self::Fourth => "四阶 Ambisonics（HOA-4，25 通道）",
            Self::Fifth => "五阶 Ambisonics（HOA-5，36 通道）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HoaNormalizationScheme {
    Sn3d,
    N3d,
}

impl HoaNormalizationScheme {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Sn3d => "SN3D（施密特半归一化）",
            Self::N3d => "N3D（三维全归一化）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MaxReWeightingMode {
    Basic,
    MaxRe,
    InPhase,
    DualBandMaxRe,
}

impl MaxReWeightingMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Basic => "基础等权解码（Basic）",
            Self::MaxRe => "最大能量矢量解码（Max-rE）",
            Self::InPhase => "同相无反相旁瓣解码（In-Phase）",
            Self::DualBandMaxRe => "双频段分频解码（低频 Basic / 高频 Max-rE）",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum HoaNfcRotationError {
    UnsupportedOrder {
        requested: usize,
        min_order: usize,
        max_order: usize,
    },
    InvalidAcnIndex {
        acn: usize,
        max_exclusive: usize,
    },
    InvalidDegreeOrderPair {
        degree_n: usize,
        order_m: isize,
    },
    FrameLengthMismatch {
        expected: usize,
        actual: usize,
    },
    NonFiniteValue {
        field_zh: &'static str,
    },
    ZeroQuaternionNorm,
    InvalidDistanceRange {
        field_zh: &'static str,
        value_m: f64,
    },
    InvalidAcousticParameter {
        field_zh: &'static str,
        value: f64,
    },
    InvalidFrequency {
        freq_hz: f64,
    },
    InvalidSampleRate {
        sample_rate_hz: f64,
    },
    OrthogonalityViolation {
        degree_n: usize,
        max_error: f64,
        tolerance: f64,
    },
    EnergyConservationViolation {
        relative_error: f64,
        tolerance: f64,
    },
}

impl HoaNfcRotationError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::UnsupportedOrder {
                requested,
                min_order,
                max_order,
            } => format!(
                "不支持的高阶 Ambisonics 阶次：{requested}，规范允许范围为 {min_order} 至 {max_order} 阶"
            ),
            Self::InvalidAcnIndex { acn, max_exclusive } => {
                format!(
                    "ACN 通道索引越界：{acn}，当前允许上限为 {}",
                    max_exclusive.saturating_sub(1)
                )
            }
            Self::InvalidDegreeOrderPair { degree_n, order_m } => {
                format!(
                    "无效的球谐阶度组合：阶次 n={degree_n}，度数 m={order_m}（需满足 |m| <= n 且 n <= {MAX_HOA_ORDER}）"
                )
            }
            Self::FrameLengthMismatch { expected, actual } => {
                format!("HOA 帧通道长度不匹配：期望 {expected} 通道，实际传入 {actual} 通道")
            }
            Self::NonFiniteValue { field_zh } => {
                format!("参数「{field_zh}」包含非法数值（NaN 或无穷大）")
            }
            Self::ZeroQuaternionNorm => {
                "四元数范数过小或为零，无法归一化为单位旋转四元数".to_string()
            }
            Self::InvalidDistanceRange { field_zh, value_m } => {
                format!(
                    "距离参数「{field_zh}」超出安全范围：{value_m:.4} 米（允许 {MIN_NFC_DISTANCE_M} 至 {MAX_NFC_DISTANCE_M} 米）"
                )
            }
            Self::InvalidAcousticParameter { field_zh, value } => {
                format!("声学配置参数「{field_zh}」数值非法：{value:.4}")
            }
            Self::InvalidFrequency { freq_hz } => {
                format!(
                    "评估频率超出有效范围：{freq_hz:.2} 赫兹（允许 {MIN_FREQUENCY_HZ} 至 {MAX_FREQUENCY_HZ} 赫兹）"
                )
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                format!(
                    "采样率超出有效范围：{sample_rate_hz:.1} 赫兹（允许 {MIN_SAMPLE_RATE_HZ} 至 {MAX_SAMPLE_RATE_HZ} 赫兹）"
                )
            }
            Self::OrthogonalityViolation {
                degree_n,
                max_error,
                tolerance,
            } => format!(
                "第 {degree_n} 阶旋转矩阵正交性校验未通过：最大误差 {max_error:.3e} 超过容差 {tolerance:.3e}"
            ),
            Self::EnergyConservationViolation {
                relative_error,
                tolerance,
            } => format!(
                "声场旋转能量守恒校验未通过：相对误差 {relative_error:.3e} 超过容差 {tolerance:.3e}"
            ),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct AcnChannelAddress {
    pub acn: usize,
    pub degree_n: usize,
    pub order_m: isize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SphericalDirection {
    pub azimuth_rad: f64,
    pub elevation_rad: f64,
}

impl SphericalDirection {
    pub fn from_radians(azimuth_rad: f64, elevation_rad: f64) -> Result<Self, HoaNfcRotationError> {
        ensure_finite(azimuth_rad, "方位角（弧度）")?;
        ensure_finite(elevation_rad, "仰角（弧度）")?;
        Ok(Self {
            azimuth_rad: sanitize_scalar(azimuth_rad),
            elevation_rad: sanitize_scalar(elevation_rad),
        })
    }

    pub fn from_degrees(azimuth_deg: f64, elevation_deg: f64) -> Result<Self, HoaNfcRotationError> {
        ensure_finite(azimuth_deg, "方位角（度）")?;
        ensure_finite(elevation_deg, "仰角（度）")?;
        Self::from_radians(azimuth_deg.to_radians(), elevation_deg.to_radians())
    }

    pub fn to_unit_cartesian(self) -> [f64; 3] {
        let cos_el = self.elevation_rad.cos();
        let sin_el = self.elevation_rad.sin();
        let cos_az = self.azimuth_rad.cos();
        let sin_az = self.azimuth_rad.sin();
        [
            sanitize_scalar(cos_el * cos_az),
            sanitize_scalar(cos_el * sin_az),
            sanitize_scalar(sin_el),
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EulerYawPitchRoll {
    pub yaw_rad: f64,
    pub pitch_rad: f64,
    pub roll_rad: f64,
}

impl EulerYawPitchRoll {
    pub fn from_radians(
        yaw_rad: f64,
        pitch_rad: f64,
        roll_rad: f64,
    ) -> Result<Self, HoaNfcRotationError> {
        ensure_finite(yaw_rad, "偏航角 Yaw（弧度）")?;
        ensure_finite(pitch_rad, "俯仰角 Pitch（弧度）")?;
        ensure_finite(roll_rad, "滚转角 Roll（弧度）")?;
        Ok(Self {
            yaw_rad: sanitize_scalar(yaw_rad),
            pitch_rad: sanitize_scalar(pitch_rad),
            roll_rad: sanitize_scalar(roll_rad),
        })
    }

    pub fn from_degrees(
        yaw_deg: f64,
        pitch_deg: f64,
        roll_deg: f64,
    ) -> Result<Self, HoaNfcRotationError> {
        ensure_finite(yaw_deg, "偏航角 Yaw（度）")?;
        ensure_finite(pitch_deg, "俯仰角 Pitch（度）")?;
        ensure_finite(roll_deg, "滚转角 Roll（度）")?;
        Self::from_radians(
            yaw_deg.to_radians(),
            pitch_deg.to_radians(),
            roll_deg.to_radians(),
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UnitQuaternion {
    pub w: f64,
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl UnitQuaternion {
    pub fn identity() -> Self {
        Self {
            w: 1.0,
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }
    }

    pub fn from_components(w: f64, x: f64, y: f64, z: f64) -> Result<Self, HoaNfcRotationError> {
        ensure_finite(w, "四元数实部 w")?;
        ensure_finite(x, "四元数虚部 x")?;
        ensure_finite(y, "四元数虚部 y")?;
        ensure_finite(z, "四元数虚部 z")?;
        let norm_sq = w * w + x * x + y * y + z * z;
        if !norm_sq.is_finite() || norm_sq <= 1e-24 {
            return Err(HoaNfcRotationError::ZeroQuaternionNorm);
        }
        let inv_norm = 1.0 / norm_sq.sqrt();
        let sign = if w < 0.0 { -1.0 } else { 1.0 };
        Ok(Self {
            w: sanitize_scalar(w * inv_norm * sign),
            x: sanitize_scalar(x * inv_norm * sign),
            y: sanitize_scalar(y * inv_norm * sign),
            z: sanitize_scalar(z * inv_norm * sign),
        })
    }

    pub fn from_axis_angle(axis: [f64; 3], angle_rad: f64) -> Result<Self, HoaNfcRotationError> {
        ensure_finite(axis[0], "旋转轴 X 分量")?;
        ensure_finite(axis[1], "旋转轴 Y 分量")?;
        ensure_finite(axis[2], "旋转轴 Z 分量")?;
        ensure_finite(angle_rad, "旋转角（弧度）")?;
        let axis_norm_sq = axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2];
        if axis_norm_sq <= 1e-24 {
            return Err(HoaNfcRotationError::ZeroQuaternionNorm);
        }
        let inv_axis = 1.0 / axis_norm_sq.sqrt();
        let half = 0.5 * angle_rad;
        let sin_half = half.sin();
        Self::from_components(
            half.cos(),
            axis[0] * inv_axis * sin_half,
            axis[1] * inv_axis * sin_half,
            axis[2] * inv_axis * sin_half,
        )
    }

    pub fn from_yaw_pitch_roll(euler: EulerYawPitchRoll) -> Result<Self, HoaNfcRotationError> {
        let q_yaw = Self::from_axis_angle([0.0, 0.0, 1.0], euler.yaw_rad)?;
        let q_pitch = Self::from_axis_angle([0.0, 1.0, 0.0], euler.pitch_rad)?;
        let q_roll = Self::from_axis_angle([1.0, 0.0, 0.0], euler.roll_rad)?;
        q_yaw.multiply(q_pitch)?.multiply(q_roll)
    }

    pub fn conjugate(self) -> Self {
        Self {
            w: sanitize_scalar(self.w),
            x: sanitize_scalar(-self.x),
            y: sanitize_scalar(-self.y),
            z: sanitize_scalar(-self.z),
        }
    }

    pub fn multiply(self, rhs: Self) -> Result<Self, HoaNfcRotationError> {
        let w = self.w * rhs.w - self.x * rhs.x - self.y * rhs.y - self.z * rhs.z;
        let x = self.w * rhs.x + self.x * rhs.w + self.y * rhs.z - self.z * rhs.y;
        let y = self.w * rhs.y - self.x * rhs.z + self.y * rhs.w + self.z * rhs.x;
        let z = self.w * rhs.z + self.x * rhs.y - self.y * rhs.x + self.z * rhs.w;
        Self::from_components(w, x, y, z)
    }

    pub fn slerp(self, target: Self, t: f64) -> Result<Self, HoaNfcRotationError> {
        ensure_finite(t, "球面线性插值系数 t")?;
        if !(0.0..=1.0).contains(&t) {
            return Err(HoaNfcRotationError::InvalidAcousticParameter {
                field_zh: "球面线性插值系数 t",
                value: t,
            });
        }
        let mut dot = self.w * target.w + self.x * target.x + self.y * target.y + self.z * target.z;
        let mut end = target;
        if dot < 0.0 {
            dot = -dot;
            end = Self {
                w: -target.w,
                x: -target.x,
                y: -target.y,
                z: -target.z,
            };
        }
        let clamped_dot = dot.clamp(-1.0, 1.0);
        if clamped_dot > 0.999_995 {
            let w = self.w + t * (end.w - self.w);
            let x = self.x + t * (end.x - self.x);
            let y = self.y + t * (end.y - self.y);
            let z = self.z + t * (end.z - self.z);
            return Self::from_components(w, x, y, z);
        }
        let theta = clamped_dot.acos();
        let sin_theta = theta.sin();
        let s0 = ((1.0 - t) * theta).sin() / sin_theta;
        let s1 = (t * theta).sin() / sin_theta;
        Self::from_components(
            s0 * self.w + s1 * end.w,
            s0 * self.x + s1 * end.x,
            s0 * self.y + s1 * end.y,
            s0 * self.z + s1 * end.z,
        )
    }

    pub fn to_rotation_matrix_3x3(self) -> [[f64; 3]; 3] {
        let w = self.w;
        let x = self.x;
        let y = self.y;
        let z = self.z;
        let xx = x * x;
        let yy = y * y;
        let zz = z * z;
        let xy = x * y;
        let xz = x * z;
        let yz = y * z;
        let wx = w * x;
        let wy = w * y;
        let wz = w * z;
        [
            [
                sanitize_scalar(1.0 - 2.0 * (yy + zz)),
                sanitize_scalar(2.0 * (xy - wz)),
                sanitize_scalar(2.0 * (xz + wy)),
            ],
            [
                sanitize_scalar(2.0 * (xy + wz)),
                sanitize_scalar(1.0 - 2.0 * (xx + zz)),
                sanitize_scalar(2.0 * (yz - wx)),
            ],
            [
                sanitize_scalar(2.0 * (xz - wy)),
                sanitize_scalar(2.0 * (yz + wx)),
                sanitize_scalar(1.0 - 2.0 * (xx + yy)),
            ],
        ]
    }

    pub fn rotate_vec3(self, vec: [f64; 3]) -> [f64; 3] {
        let m = self.to_rotation_matrix_3x3();
        [
            sanitize_scalar(m[0][0] * vec[0] + m[0][1] * vec[1] + m[0][2] * vec[2]),
            sanitize_scalar(m[1][0] * vec[0] + m[1][1] * vec[1] + m[1][2] * vec[2]),
            sanitize_scalar(m[2][0] * vec[0] + m[2][1] * vec[1] + m[2][2] * vec[2]),
        ]
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OrderRotationBlock {
    pub degree_n: usize,
    pub dimension: usize,
    pub elements_row_major: Vec<f64>,
}

impl OrderRotationBlock {
    pub fn get(&self, row: usize, col: usize) -> f64 {
        self.elements_row_major[row * self.dimension + col]
    }

    pub fn get_signed(&self, m_row: isize, m_col: isize) -> f64 {
        let offset = self.degree_n as isize;
        let r = (m_row + offset) as usize;
        let c = (m_col + offset) as usize;
        self.get(r, c)
    }

    pub fn orthogonality_max_error(&self) -> f64 {
        let d = self.dimension;
        let mut max_err: f64 = 0.0;
        for i in 0..d {
            for j in 0..d {
                let mut dot = 0.0;
                for k in 0..d {
                    dot += self.get(k, i) * self.get(k, j);
                }
                let expected = if i == j { 1.0 } else { 0.0 };
                let err = (dot - expected).abs();
                if err > max_err {
                    max_err = err;
                }
            }
        }
        sanitize_scalar(max_err)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HoaRotationMatrix {
    pub order: HoaOrder,
    pub quaternion: UnitQuaternion,
    pub blocks: BTreeMap<usize, OrderRotationBlock>,
}

impl HoaRotationMatrix {
    pub fn from_quaternion(
        order: HoaOrder,
        quaternion: UnitQuaternion,
    ) -> Result<Self, HoaNfcRotationError> {
        let r3 = quaternion.to_rotation_matrix_3x3();
        let mut blocks: BTreeMap<usize, OrderRotationBlock> = BTreeMap::new();

        blocks.insert(
            0,
            OrderRotationBlock {
                degree_n: 0,
                dimension: 1,
                elements_row_major: vec![1.0],
            },
        );

        let axis_perm = [1usize, 2usize, 0usize];
        let mut r1_elements = Vec::with_capacity(9);
        for &row_axis in &axis_perm {
            for &col_axis in &axis_perm {
                r1_elements.push(sanitize_scalar(r3[row_axis][col_axis]));
            }
        }
        let r1_block = OrderRotationBlock {
            degree_n: 1,
            dimension: 3,
            elements_row_major: r1_elements,
        };
        blocks.insert(1, r1_block);

        for degree_n in 2..=order.as_usize() {
            let prev_block = match blocks.get(&(degree_n - 1)) {
                Some(block) => block,
                None => {
                    return Err(HoaNfcRotationError::UnsupportedOrder {
                        requested: degree_n,
                        min_order: MIN_HOA_ORDER,
                        max_order: MAX_HOA_ORDER,
                    });
                }
            };
            let first_block = match blocks.get(&1) {
                Some(block) => block,
                None => {
                    return Err(HoaNfcRotationError::UnsupportedOrder {
                        requested: 1,
                        min_order: MIN_HOA_ORDER,
                        max_order: MAX_HOA_ORDER,
                    });
                }
            };
            let dim = 2 * degree_n + 1;
            let mut next_elements = vec![0.0; dim * dim];
            let l_isize = degree_n as isize;
            for m in -l_isize..=l_isize {
                for n in -l_isize..=l_isize {
                    let val =
                        compute_ivanic_ruedenberg_entry(first_block, prev_block, degree_n, m, n);
                    let row = (m + l_isize) as usize;
                    let col = (n + l_isize) as usize;
                    next_elements[row * dim + col] = sanitize_scalar(val);
                }
            }
            blocks.insert(
                degree_n,
                OrderRotationBlock {
                    degree_n,
                    dimension: dim,
                    elements_row_major: next_elements,
                },
            );
        }

        let matrix = Self {
            order,
            quaternion,
            blocks,
        };
        matrix.verify_orthogonality(DEFAULT_ORTHOGONALITY_TOLERANCE)?;
        Ok(matrix)
    }

    pub fn from_yaw_pitch_roll(
        order: HoaOrder,
        euler: EulerYawPitchRoll,
    ) -> Result<Self, HoaNfcRotationError> {
        let q = UnitQuaternion::from_yaw_pitch_roll(euler)?;
        Self::from_quaternion(order, q)
    }

    pub fn verify_orthogonality(
        &self,
        tolerance: f64,
    ) -> Result<BTreeMap<usize, f64>, HoaNfcRotationError> {
        ensure_finite(tolerance, "正交误差容差")?;
        if tolerance <= 0.0 {
            return Err(HoaNfcRotationError::InvalidAcousticParameter {
                field_zh: "正交误差容差",
                value: tolerance,
            });
        }
        let mut errors = BTreeMap::new();
        for (&degree_n, block) in &self.blocks {
            let err = block.orthogonality_max_error();
            if err > tolerance {
                return Err(HoaNfcRotationError::OrthogonalityViolation {
                    degree_n,
                    max_error: err,
                    tolerance,
                });
            }
            errors.insert(degree_n, err);
        }
        Ok(errors)
    }

    pub fn rotate_frame(&self, input: &[f64]) -> Result<Vec<f64>, HoaNfcRotationError> {
        let expected = self.order.channel_count();
        if input.len() != expected {
            return Err(HoaNfcRotationError::FrameLengthMismatch {
                expected,
                actual: input.len(),
            });
        }
        for &sample in input {
            ensure_finite(sample, "HOA 通道采样值")?;
        }

        let mut output = vec![0.0; expected];
        for (&degree_n, block) in &self.blocks {
            let start = degree_n * degree_n;
            let dim = block.dimension;
            for r in 0..dim {
                let mut acc = 0.0;
                for c in 0..dim {
                    acc += block.get(r, c) * input[start + c];
                }
                output[start + r] = sanitize_scalar(acc);
            }
        }
        Ok(output)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OrderEnergyConservationMetrics {
    pub degree_n: usize,
    pub input_energy: f64,
    pub rotated_energy: f64,
    pub absolute_error: f64,
    pub relative_error: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnergyConservationReport {
    pub total_input_energy: f64,
    pub total_rotated_energy: f64,
    pub total_relative_error: f64,
    pub per_order_metrics: BTreeMap<usize, OrderEnergyConservationMetrics>,
    pub conserved: bool,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NfcCompensationConfig {
    pub order: HoaOrder,
    pub source_distance_m: f64,
    pub reference_radius_m: f64,
    pub speed_of_sound_mps: f64,
    pub high_pass_cutoff_hz: f64,
    pub max_low_freq_boost_db: f64,
    pub min_gain_floor_db: f64,
    pub per_order_boost_cap_db: BTreeMap<usize, f64>,
}

impl NfcCompensationConfig {
    pub fn studio_default(
        order: HoaOrder,
        source_distance_m: f64,
        reference_radius_m: f64,
    ) -> Result<Self, HoaNfcRotationError> {
        let mut per_order_boost_cap_db = BTreeMap::new();
        for degree_n in 1..=order.as_usize() {
            let cap = match degree_n {
                1 => 12.0,
                2 => 15.0,
                3 => 18.0,
                4 => 20.0,
                _ => 22.0,
            };
            per_order_boost_cap_db.insert(degree_n, cap);
        }
        let cfg = Self {
            order,
            source_distance_m,
            reference_radius_m,
            speed_of_sound_mps: DEFAULT_SPEED_OF_SOUND_MPS,
            high_pass_cutoff_hz: 30.0,
            max_low_freq_boost_db: 18.0,
            min_gain_floor_db: -36.0,
            per_order_boost_cap_db,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), HoaNfcRotationError> {
        ensure_finite(self.source_distance_m, "声源距离")?;
        ensure_finite(self.reference_radius_m, "参考扬声器半径")?;
        ensure_finite(self.speed_of_sound_mps, "声速")?;
        ensure_finite(self.high_pass_cutoff_hz, "近场高通保护截止频率")?;
        ensure_finite(self.max_low_freq_boost_db, "低频最大增益上限")?;
        ensure_finite(self.min_gain_floor_db, "最低增益下限")?;

        if !(MIN_NFC_DISTANCE_M..=MAX_NFC_DISTANCE_M).contains(&self.source_distance_m) {
            return Err(HoaNfcRotationError::InvalidDistanceRange {
                field_zh: "声源距离",
                value_m: self.source_distance_m,
            });
        }
        if !(MIN_NFC_DISTANCE_M..=MAX_NFC_DISTANCE_M).contains(&self.reference_radius_m) {
            return Err(HoaNfcRotationError::InvalidDistanceRange {
                field_zh: "参考扬声器半径",
                value_m: self.reference_radius_m,
            });
        }
        if !(250.0..=450.0).contains(&self.speed_of_sound_mps) {
            return Err(HoaNfcRotationError::InvalidAcousticParameter {
                field_zh: "声速",
                value: self.speed_of_sound_mps,
            });
        }
        if !(5.0..=500.0).contains(&self.high_pass_cutoff_hz) {
            return Err(HoaNfcRotationError::InvalidAcousticParameter {
                field_zh: "近场高通保护截止频率",
                value: self.high_pass_cutoff_hz,
            });
        }
        if !(0.0..=36.0).contains(&self.max_low_freq_boost_db) {
            return Err(HoaNfcRotationError::InvalidAcousticParameter {
                field_zh: "低频最大增益上限",
                value: self.max_low_freq_boost_db,
            });
        }
        if !(-96.0..=0.0).contains(&self.min_gain_floor_db) {
            return Err(HoaNfcRotationError::InvalidAcousticParameter {
                field_zh: "最低增益下限",
                value: self.min_gain_floor_db,
            });
        }
        for (&degree_n, &cap_db) in &self.per_order_boost_cap_db {
            if degree_n == 0 || degree_n > MAX_HOA_ORDER {
                return Err(HoaNfcRotationError::UnsupportedOrder {
                    requested: degree_n,
                    min_order: MIN_HOA_ORDER,
                    max_order: MAX_HOA_ORDER,
                });
            }
            ensure_finite(cap_db, "分阶低频增益上限")?;
            if !(0.0..=36.0).contains(&cap_db) {
                return Err(HoaNfcRotationError::InvalidAcousticParameter {
                    field_zh: "分阶低频增益上限",
                    value: cap_db,
                });
            }
        }
        Ok(())
    }

    pub fn effective_boost_cap_db(&self, degree_n: usize) -> f64 {
        if degree_n == 0 {
            return 0.0;
        }
        match self.per_order_boost_cap_db.get(&degree_n) {
            Some(&order_cap) => order_cap.min(self.max_low_freq_boost_db),
            None => self.max_low_freq_boost_db,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NfcFrequencySample {
    pub freq_hz: f64,
    pub raw_gain_db: f64,
    pub high_pass_attenuation_db: f64,
    pub limited_gain_db: f64,
    pub phase_rad: f64,
    pub boost_clamped: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NfcOrderProfile {
    pub degree_n: usize,
    pub effective_boost_cap_db: f64,
    pub samples: Vec<NfcFrequencySample>,
    pub clamped_frequency_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NfcBiquadSection {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
    pub max_pole_radius: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MaxReDecodingConfig {
    pub order: HoaOrder,
    pub mode: MaxReWeightingMode,
    pub energy_preserving: bool,
    pub dual_band_crossover_hz: Option<f64>,
}

impl MaxReDecodingConfig {
    pub fn default_max_re(order: HoaOrder) -> Self {
        Self {
            order,
            mode: MaxReWeightingMode::MaxRe,
            energy_preserving: true,
            dual_band_crossover_hz: None,
        }
    }

    pub fn dual_band(order: HoaOrder, crossover_hz: f64) -> Result<Self, HoaNfcRotationError> {
        ensure_finite(crossover_hz, "双频段分频点频率")?;
        if !(200.0..=4000.0).contains(&crossover_hz) {
            return Err(HoaNfcRotationError::InvalidAcousticParameter {
                field_zh: "双频段分频点频率",
                value: crossover_hz,
            });
        }
        Ok(Self {
            order,
            mode: MaxReWeightingMode::DualBandMaxRe,
            energy_preserving: true,
            dual_band_crossover_hz: Some(crossover_hz),
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MaxReWeightProfile {
    pub order: HoaOrder,
    pub mode: MaxReWeightingMode,
    pub predicted_r_e: f64,
    pub energy_normalization_gain: f64,
    pub per_order_weights: BTreeMap<usize, f64>,
    pub per_channel_weights: Vec<f64>,
    pub description_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HoaNfcRotationSpec {
    pub order: HoaOrder,
    pub input_normalization: HoaNormalizationScheme,
    pub output_normalization: HoaNormalizationScheme,
    pub rotation: UnitQuaternion,
    pub nfc_config: NfcCompensationConfig,
    pub decoding_config: MaxReDecodingConfig,
    pub evaluation_frequencies_hz: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HoaNfcRotationDiagnosticReport {
    pub order: HoaOrder,
    pub channel_count: usize,
    pub rotated_frame: Vec<f64>,
    pub weighted_output_frame: Vec<f64>,
    pub orthogonality_errors: BTreeMap<usize, f64>,
    pub energy_report: EnergyConservationReport,
    pub nfc_profiles: BTreeMap<usize, NfcOrderProfile>,
    pub max_re_profile: MaxReWeightProfile,
    pub active_clamped_orders: BTreeSet<usize>,
    pub deterministic_fingerprint: u64,
    pub summary_zh: String,
}

pub fn max_supported_hoa_order() -> usize {
    MAX_HOA_ORDER
}

pub fn max_supported_hoa_channels() -> usize {
    MAX_HOA_CHANNELS
}

pub fn acn_index(degree_n: usize, order_m: isize) -> Result<usize, HoaNfcRotationError> {
    if degree_n > MAX_HOA_ORDER || order_m.unsigned_abs() > degree_n {
        return Err(HoaNfcRotationError::InvalidDegreeOrderPair { degree_n, order_m });
    }
    let center = (degree_n * (degree_n + 1)) as isize;
    Ok((center + order_m) as usize)
}

pub fn acn_to_nm(acn: usize, order: HoaOrder) -> Result<AcnChannelAddress, HoaNfcRotationError> {
    let max_exclusive = order.channel_count();
    if acn >= max_exclusive {
        return Err(HoaNfcRotationError::InvalidAcnIndex { acn, max_exclusive });
    }
    let degree_n = (acn as f64).sqrt().floor() as usize;
    let center = (degree_n * (degree_n + 1)) as isize;
    let order_m = acn as isize - center;
    Ok(AcnChannelAddress {
        acn,
        degree_n,
        order_m,
    })
}

pub fn build_acn_channel_table(order: HoaOrder) -> BTreeMap<usize, AcnChannelAddress> {
    let mut table = BTreeMap::new();
    for degree_n in 0..=order.as_usize() {
        let bound = degree_n as isize;
        for order_m in -bound..=bound {
            if let Ok(acn) = acn_index(degree_n, order_m) {
                table.insert(
                    acn,
                    AcnChannelAddress {
                        acn,
                        degree_n,
                        order_m,
                    },
                );
            }
        }
    }
    table
}

pub fn normalization_conversion_factor(
    degree_n: usize,
    from: HoaNormalizationScheme,
    to: HoaNormalizationScheme,
) -> Result<f64, HoaNfcRotationError> {
    if degree_n > MAX_HOA_ORDER {
        return Err(HoaNfcRotationError::UnsupportedOrder {
            requested: degree_n,
            min_order: MIN_HOA_ORDER,
            max_order: MAX_HOA_ORDER,
        });
    }
    let factor = match (from, to) {
        (HoaNormalizationScheme::Sn3d, HoaNormalizationScheme::Sn3d)
        | (HoaNormalizationScheme::N3d, HoaNormalizationScheme::N3d) => 1.0,
        (HoaNormalizationScheme::Sn3d, HoaNormalizationScheme::N3d) => {
            ((2 * degree_n + 1) as f64).sqrt()
        }
        (HoaNormalizationScheme::N3d, HoaNormalizationScheme::Sn3d) => {
            1.0 / ((2 * degree_n + 1) as f64).sqrt()
        }
    };
    Ok(sanitize_scalar(factor))
}

pub fn convert_hoa_frame_normalization(
    order: HoaOrder,
    frame: &[f64],
    from: HoaNormalizationScheme,
    to: HoaNormalizationScheme,
) -> Result<Vec<f64>, HoaNfcRotationError> {
    let expected = order.channel_count();
    if frame.len() != expected {
        return Err(HoaNfcRotationError::FrameLengthMismatch {
            expected,
            actual: frame.len(),
        });
    }
    let mut converted = Vec::with_capacity(expected);
    for (acn, &val) in frame.iter().enumerate() {
        ensure_finite(val, "HOA 帧通道样点")?;
        let addr = acn_to_nm(acn, order)?;
        let scale = normalization_conversion_factor(addr.degree_n, from, to)?;
        converted.push(sanitize_scalar(val * scale));
    }
    Ok(converted)
}

pub fn encode_direction_sn3d(
    order: HoaOrder,
    direction: SphericalDirection,
) -> Result<Vec<f64>, HoaNfcRotationError> {
    let n_max = order.as_usize();
    let count = order.channel_count();
    let mut coeffs = vec![0.0; count];
    let sin_el = direction.elevation_rad.sin().clamp(-1.0, 1.0);
    let cos_el = (1.0 - sin_el * sin_el).max(0.0).sqrt();

    let mut p_table = [[0.0f64; MAX_HOA_ORDER + 1]; MAX_HOA_ORDER + 1];
    p_table[0][0] = 1.0;
    if n_max >= 1 {
        p_table[1][0] = sin_el;
    }
    for m in 1..=n_max {
        p_table[m][m] = (2 * m - 1) as f64 * cos_el * p_table[m - 1][m - 1];
        if m + 1 <= n_max {
            p_table[m + 1][m] = (2 * m + 1) as f64 * sin_el * p_table[m][m];
        }
    }
    for m in 0..=n_max {
        if m + 2 <= n_max {
            for n in (m + 2)..=n_max {
                let num = (2 * n - 1) as f64 * sin_el * p_table[n - 1][m]
                    - (n + m - 1) as f64 * p_table[n - 2][m];
                p_table[n][m] = num / (n - m) as f64;
            }
        }
    }

    for degree_n in 0..=n_max {
        let bound = degree_n as isize;
        for order_m in -bound..=bound {
            let abs_m = order_m.unsigned_abs();
            let norm = sn3d_schmidt_factor(degree_n, abs_m);
            let trig = if order_m < 0 {
                (abs_m as f64 * direction.azimuth_rad).sin()
            } else if order_m == 0 {
                1.0
            } else {
                (abs_m as f64 * direction.azimuth_rad).cos()
            };
            let acn = acn_index(degree_n, order_m)?;
            coeffs[acn] = sanitize_scalar(norm * p_table[degree_n][abs_m] * trig);
        }
    }

    Ok(coeffs)
}

pub fn encode_unit_cartesian_sn3d(
    order: HoaOrder,
    vec: [f64; 3],
) -> Result<Vec<f64>, HoaNfcRotationError> {
    ensure_finite(vec[0], "笛卡尔坐标 X")?;
    ensure_finite(vec[1], "笛卡尔坐标 Y")?;
    ensure_finite(vec[2], "笛卡尔坐标 Z")?;
    let norm = (vec[0] * vec[0] + vec[1] * vec[1] + vec[2] * vec[2]).sqrt();
    if norm <= 1e-18 {
        return Err(HoaNfcRotationError::InvalidAcousticParameter {
            field_zh: "方向向量模长",
            value: norm,
        });
    }
    let ux = vec[0] / norm;
    let uy = vec[1] / norm;
    let uz = (vec[2] / norm).clamp(-1.0, 1.0);
    let az = uy.atan2(ux);
    let el = uz.asin();
    let dir = SphericalDirection::from_radians(az, el)?;
    encode_direction_sn3d(order, dir)
}

pub fn verify_rotation_energy_conservation(
    order: HoaOrder,
    input_frame: &[f64],
    rotated_frame: &[f64],
    tolerance: f64,
) -> Result<EnergyConservationReport, HoaNfcRotationError> {
    ensure_finite(tolerance, "能量守恒误差容差")?;
    if tolerance <= 0.0 {
        return Err(HoaNfcRotationError::InvalidAcousticParameter {
            field_zh: "能量守恒误差容差",
            value: tolerance,
        });
    }
    let expected = order.channel_count();
    if input_frame.len() != expected {
        return Err(HoaNfcRotationError::FrameLengthMismatch {
            expected,
            actual: input_frame.len(),
        });
    }
    if rotated_frame.len() != expected {
        return Err(HoaNfcRotationError::FrameLengthMismatch {
            expected,
            actual: rotated_frame.len(),
        });
    }

    let mut per_order_metrics = BTreeMap::new();
    let mut total_input_energy = 0.0;
    let mut total_rotated_energy = 0.0;

    for degree_n in 0..=order.as_usize() {
        let start = degree_n * degree_n;
        let dim = 2 * degree_n + 1;
        let mut e_in = 0.0;
        let mut e_out = 0.0;
        for offset in 0..dim {
            let a = input_frame[start + offset];
            let b = rotated_frame[start + offset];
            ensure_finite(a, "旋转前 HOA 通道样点")?;
            ensure_finite(b, "旋转后 HOA 通道样点")?;
            e_in += a * a;
            e_out += b * b;
        }
        total_input_energy += e_in;
        total_rotated_energy += e_out;
        let abs_err = (e_out - e_in).abs();
        let rel_err = if e_in > 1e-18 {
            abs_err / e_in
        } else {
            abs_err
        };
        per_order_metrics.insert(
            degree_n,
            OrderEnergyConservationMetrics {
                degree_n,
                input_energy: sanitize_scalar(e_in),
                rotated_energy: sanitize_scalar(e_out),
                absolute_error: sanitize_scalar(abs_err),
                relative_error: sanitize_scalar(rel_err),
            },
        );
    }

    let total_abs_err = (total_rotated_energy - total_input_energy).abs();
    let total_relative_error = if total_input_energy > 1e-18 {
        total_abs_err / total_input_energy
    } else {
        total_abs_err
    };

    if total_relative_error > tolerance {
        return Err(HoaNfcRotationError::EnergyConservationViolation {
            relative_error: total_relative_error,
            tolerance,
        });
    }

    let summary_zh = format!(
        "声场旋转能量守恒校验通过：输入总能量 {:.6}，旋转后总能量 {:.6}，相对误差 {:.3e}",
        total_input_energy, total_rotated_energy, total_relative_error
    );

    Ok(EnergyConservationReport {
        total_input_energy: sanitize_scalar(total_input_energy),
        total_rotated_energy: sanitize_scalar(total_rotated_energy),
        total_relative_error: sanitize_scalar(total_relative_error),
        per_order_metrics,
        conserved: true,
        summary_zh,
    })
}

pub fn evaluate_nfc_order_response(
    config: &NfcCompensationConfig,
    degree_n: usize,
    freq_hz: f64,
) -> Result<NfcFrequencySample, HoaNfcRotationError> {
    config.validate()?;
    if degree_n > config.order.as_usize() {
        return Err(HoaNfcRotationError::UnsupportedOrder {
            requested: degree_n,
            min_order: 0,
            max_order: config.order.as_usize(),
        });
    }
    ensure_finite(freq_hz, "评估频率")?;
    if !(MIN_FREQUENCY_HZ..=MAX_FREQUENCY_HZ).contains(&freq_hz) {
        return Err(HoaNfcRotationError::InvalidFrequency { freq_hz });
    }

    if degree_n == 0 {
        return Ok(NfcFrequencySample {
            freq_hz: sanitize_scalar(freq_hz),
            raw_gain_db: 0.0,
            high_pass_attenuation_db: 0.0,
            limited_gain_db: 0.0,
            phase_rad: 0.0,
            boost_clamped: false,
        });
    }

    let omega = 2.0 * PI * freq_hz;
    let kr_src = omega * config.source_distance_m / config.speed_of_sound_mps;
    let kr_ref = omega * config.reference_radius_m / config.speed_of_sound_mps;

    let f_src = evaluate_spherical_hankel_ratio(degree_n, kr_src);
    let f_ref = evaluate_spherical_hankel_ratio(degree_n, kr_ref);
    let h_nfc = complex_div(f_src, f_ref);

    let raw_mag = complex_abs(h_nfc).max(1e-12);
    let raw_gain_db = 20.0 * raw_mag.log10();
    let phase_rad = h_nfc.1.atan2(h_nfc.0);

    let hp_ratio = freq_hz / config.high_pass_cutoff_hz;
    let hp_mag = (hp_ratio * hp_ratio) / (1.0 + hp_ratio * hp_ratio);
    let hp_attenuation_db = if raw_gain_db > 0.0 {
        20.0 * hp_mag.max(1e-6).log10()
    } else {
        0.0
    };

    let shaped_gain_db = if raw_gain_db > 0.0 {
        (raw_gain_db * hp_mag).max(0.0)
    } else {
        raw_gain_db
    };

    let cap_db = config.effective_boost_cap_db(degree_n);
    let boost_clamped = shaped_gain_db > cap_db;
    let limited_gain_db = shaped_gain_db.clamp(config.min_gain_floor_db, cap_db);

    Ok(NfcFrequencySample {
        freq_hz: sanitize_scalar(freq_hz),
        raw_gain_db: sanitize_scalar(raw_gain_db),
        high_pass_attenuation_db: sanitize_scalar(hp_attenuation_db),
        limited_gain_db: sanitize_scalar(limited_gain_db),
        phase_rad: sanitize_scalar(phase_rad),
        boost_clamped,
    })
}

pub fn build_nfc_compensation_profile(
    config: &NfcCompensationConfig,
    frequencies_hz: &[f64],
) -> Result<BTreeMap<usize, NfcOrderProfile>, HoaNfcRotationError> {
    config.validate()?;
    if frequencies_hz.is_empty() {
        return Err(HoaNfcRotationError::InvalidFrequency { freq_hz: 0.0 });
    }
    let mut profiles = BTreeMap::new();
    for degree_n in 0..=config.order.as_usize() {
        let mut samples = Vec::with_capacity(frequencies_hz.len());
        let mut clamped_count = 0usize;
        for &freq_hz in frequencies_hz {
            let sample = evaluate_nfc_order_response(config, degree_n, freq_hz)?;
            if sample.boost_clamped {
                clamped_count += 1;
            }
            samples.push(sample);
        }
        profiles.insert(
            degree_n,
            NfcOrderProfile {
                degree_n,
                effective_boost_cap_db: sanitize_scalar(config.effective_boost_cap_db(degree_n)),
                samples,
                clamped_frequency_count: clamped_count,
            },
        );
    }
    Ok(profiles)
}

pub fn synthesize_nfc_sos_chain(
    config: &NfcCompensationConfig,
    degree_n: usize,
    sample_rate_hz: f64,
) -> Result<Vec<NfcBiquadSection>, HoaNfcRotationError> {
    config.validate()?;
    ensure_finite(sample_rate_hz, "采样率")?;
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(HoaNfcRotationError::InvalidSampleRate { sample_rate_hz });
    }
    if degree_n > config.order.as_usize() {
        return Err(HoaNfcRotationError::UnsupportedOrder {
            requested: degree_n,
            min_order: 0,
            max_order: config.order.as_usize(),
        });
    }
    if degree_n == 0 {
        return Ok(Vec::new());
    }

    let roots = reverse_bessel_roots(degree_n);
    let beta_src = config.speed_of_sound_mps / config.source_distance_m;
    let beta_ref = config.speed_of_sound_mps / config.reference_radius_m;
    let hp_omega = 2.0 * PI * config.high_pass_cutoff_hz;
    let two_fs = 2.0 * sample_rate_hz;

    let mut sections = Vec::new();
    for &(re_root, im_root) in &roots {
        if im_root.abs() < 1e-12 {
            let z_rad = (-re_root * beta_src).max(hp_omega);
            let p_rad = (-re_root * beta_ref).max(hp_omega);
            let a0 = two_fs + p_rad;
            let b0 = (two_fs + z_rad) / a0;
            let b1 = (z_rad - two_fs) / a0;
            let a1 = (p_rad - two_fs) / a0;
            sections.push(NfcBiquadSection {
                b0: sanitize_scalar(b0),
                b1: sanitize_scalar(b1),
                b2: 0.0,
                a1: sanitize_scalar(a1),
                a2: 0.0,
                max_pole_radius: sanitize_scalar(a1.abs()),
            });
        } else {
            let z_re = (re_root * beta_src).min(-hp_omega);
            let z_im = im_root * beta_src;
            let p_re = (re_root * beta_ref).min(-hp_omega);
            let p_im = im_root * beta_ref;

            let z_norm_sq = z_re * z_re + z_im * z_im;
            let p_norm_sq = p_re * p_re + p_im * p_im;
            let z_c1 = -2.0 * z_re;
            let p_c1 = -2.0 * p_re;

            let t_sq = two_fs * two_fs;
            let a0 = t_sq + p_c1 * two_fs + p_norm_sq;
            let b0 = (t_sq + z_c1 * two_fs + z_norm_sq) / a0;
            let b1 = (2.0 * (z_norm_sq - t_sq)) / a0;
            let b2 = (t_sq - z_c1 * two_fs + z_norm_sq) / a0;
            let a1 = (2.0 * (p_norm_sq - t_sq)) / a0;
            let a2 = (t_sq - p_c1 * two_fs + p_norm_sq) / a0;
            let pole_radius = a2.abs().sqrt();

            sections.push(NfcBiquadSection {
                b0: sanitize_scalar(b0),
                b1: sanitize_scalar(b1),
                b2: sanitize_scalar(b2),
                a1: sanitize_scalar(a1),
                a2: sanitize_scalar(a2),
                max_pole_radius: sanitize_scalar(pole_radius),
            });
        }
    }

    Ok(sections)
}

pub fn compute_max_re_weights(
    config: &MaxReDecodingConfig,
) -> Result<MaxReWeightProfile, HoaNfcRotationError> {
    if let Some(crossover_hz) = config.dual_band_crossover_hz {
        ensure_finite(crossover_hz, "双频段分频点频率")?;
        if !(200.0..=4000.0).contains(&crossover_hz) {
            return Err(HoaNfcRotationError::InvalidAcousticParameter {
                field_zh: "双频段分频点频率",
                value: crossover_hz,
            });
        }
    }

    let n_max = config.order.as_usize();
    let max_root = largest_legendre_root(n_max + 1);
    let mut raw_order_weights = BTreeMap::new();

    for degree_n in 0..=n_max {
        let weight = match config.mode {
            MaxReWeightingMode::Basic => 1.0,
            MaxReWeightingMode::MaxRe | MaxReWeightingMode::DualBandMaxRe => {
                legendre_p(degree_n, max_root)
            }
            MaxReWeightingMode::InPhase => {
                let num = factorial_f64(n_max) * factorial_f64(n_max);
                let den = factorial_f64(n_max + degree_n + 1) * factorial_f64(n_max - degree_n);
                let norm0 = factorial_f64(n_max + 1) * factorial_f64(n_max)
                    / (factorial_f64(n_max) * factorial_f64(n_max));
                (num / den) * norm0
            }
        };
        raw_order_weights.insert(degree_n, sanitize_scalar(weight));
    }

    let mut unweighted_energy = 0.0;
    let mut weighted_energy = 0.0;
    for (&degree_n, &w) in &raw_order_weights {
        let mult = (2 * degree_n + 1) as f64;
        unweighted_energy += mult;
        weighted_energy += mult * w * w;
    }

    let energy_normalization_gain = if config.energy_preserving && weighted_energy > 1e-18 {
        (unweighted_energy / weighted_energy).sqrt()
    } else {
        1.0
    };

    let mut per_order_weights = BTreeMap::new();
    let mut per_channel_weights = Vec::with_capacity(config.order.channel_count());
    for degree_n in 0..=n_max {
        let base_w = match raw_order_weights.get(&degree_n) {
            Some(&v) => v,
            None => 1.0,
        };
        let final_w = sanitize_scalar(base_w * energy_normalization_gain);
        per_order_weights.insert(degree_n, final_w);
        for _ in 0..(2 * degree_n + 1) {
            per_channel_weights.push(final_w);
        }
    }

    let predicted_r_e = match config.mode {
        MaxReWeightingMode::Basic => compute_r_e_for_weights(n_max, &raw_order_weights),
        MaxReWeightingMode::MaxRe | MaxReWeightingMode::DualBandMaxRe => max_root,
        MaxReWeightingMode::InPhase => compute_r_e_for_weights(n_max, &raw_order_weights),
    };

    let description_zh = match config.dual_band_crossover_hz {
        Some(fc) => format!(
            "{}，{}，双频段分频点 {:.1} 赫兹，理论能量矢量模长 rE={:.4}",
            config.order.label_zh(),
            config.mode.label_zh(),
            fc,
            predicted_r_e
        ),
        None => format!(
            "{}，{}，理论能量矢量模长 rE={:.4}",
            config.order.label_zh(),
            config.mode.label_zh(),
            predicted_r_e
        ),
    };

    Ok(MaxReWeightProfile {
        order: config.order,
        mode: config.mode,
        predicted_r_e: sanitize_scalar(predicted_r_e),
        energy_normalization_gain: sanitize_scalar(energy_normalization_gain),
        per_order_weights,
        per_channel_weights,
        description_zh,
    })
}

pub fn apply_decoding_weights(
    order: HoaOrder,
    frame: &[f64],
    config: &MaxReDecodingConfig,
) -> Result<Vec<f64>, HoaNfcRotationError> {
    if config.order != order {
        return Err(HoaNfcRotationError::UnsupportedOrder {
            requested: config.order.as_usize(),
            min_order: order.as_usize(),
            max_order: order.as_usize(),
        });
    }
    let expected = order.channel_count();
    if frame.len() != expected {
        return Err(HoaNfcRotationError::FrameLengthMismatch {
            expected,
            actual: frame.len(),
        });
    }
    let profile = compute_max_re_weights(config)?;
    let mut out = Vec::with_capacity(expected);
    for (idx, &sample) in frame.iter().enumerate() {
        ensure_finite(sample, "待加权 HOA 帧样点")?;
        out.push(sanitize_scalar(sample * profile.per_channel_weights[idx]));
    }
    Ok(out)
}

pub fn evaluate_hoa_nfc_rotation_pipeline(
    spec: &HoaNfcRotationSpec,
    input_frame: &[f64],
) -> Result<HoaNfcRotationDiagnosticReport, HoaNfcRotationError> {
    spec.nfc_config.validate()?;
    if spec.nfc_config.order != spec.order || spec.decoding_config.order != spec.order {
        return Err(HoaNfcRotationError::UnsupportedOrder {
            requested: spec.nfc_config.order.as_usize(),
            min_order: spec.order.as_usize(),
            max_order: spec.order.as_usize(),
        });
    }

    let sn3d_frame = convert_hoa_frame_normalization(
        spec.order,
        input_frame,
        spec.input_normalization,
        HoaNormalizationScheme::Sn3d,
    )?;

    let rotation_matrix = HoaRotationMatrix::from_quaternion(spec.order, spec.rotation)?;
    let orthogonality_errors =
        rotation_matrix.verify_orthogonality(DEFAULT_ORTHOGONALITY_TOLERANCE)?;
    let rotated_sn3d = rotation_matrix.rotate_frame(&sn3d_frame)?;
    let energy_report = verify_rotation_energy_conservation(
        spec.order,
        &sn3d_frame,
        &rotated_sn3d,
        DEFAULT_ENERGY_TOLERANCE,
    )?;

    let nfc_profiles =
        build_nfc_compensation_profile(&spec.nfc_config, &spec.evaluation_frequencies_hz)?;
    let mut active_clamped_orders = BTreeSet::new();
    for (&degree_n, profile) in &nfc_profiles {
        if profile.clamped_frequency_count > 0 {
            active_clamped_orders.insert(degree_n);
        }
    }

    let max_re_profile = compute_max_re_weights(&spec.decoding_config)?;
    let weighted_sn3d = apply_decoding_weights(spec.order, &rotated_sn3d, &spec.decoding_config)?;
    let rotated_frame = convert_hoa_frame_normalization(
        spec.order,
        &rotated_sn3d,
        HoaNormalizationScheme::Sn3d,
        spec.output_normalization,
    )?;
    let weighted_output_frame = convert_hoa_frame_normalization(
        spec.order,
        &weighted_sn3d,
        HoaNormalizationScheme::Sn3d,
        spec.output_normalization,
    )?;

    let fingerprint = compute_pipeline_fingerprint(
        spec.order,
        &rotated_frame,
        &weighted_output_frame,
        max_re_profile.predicted_r_e,
        &active_clamped_orders,
    );

    let summary_zh = format!(
        "{} 规范管线完成：{} -> {}，正交旋转与能量守恒通过，触发低频增益钳位阶次数量={}，指纹=0x{:016x}",
        spec.order.label_zh(),
        spec.input_normalization.label_zh(),
        spec.output_normalization.label_zh(),
        active_clamped_orders.len(),
        fingerprint
    );

    Ok(HoaNfcRotationDiagnosticReport {
        order: spec.order,
        channel_count: spec.order.channel_count(),
        rotated_frame,
        weighted_output_frame,
        orthogonality_errors,
        energy_report,
        nfc_profiles,
        max_re_profile,
        active_clamped_orders,
        deterministic_fingerprint: fingerprint,
        summary_zh,
    })
}

fn ensure_finite(value: f64, field_zh: &'static str) -> Result<(), HoaNfcRotationError> {
    if !value.is_finite() {
        return Err(HoaNfcRotationError::NonFiniteValue { field_zh });
    }
    Ok(())
}

fn sanitize_scalar(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_THRESHOLD {
        0.0
    } else if value == 0.0 {
        0.0
    } else {
        value
    }
}

fn factorial_f64(n: usize) -> f64 {
    let mut acc = 1.0;
    for k in 2..=n {
        acc *= k as f64;
    }
    acc
}

fn sn3d_schmidt_factor(degree_n: usize, abs_m: usize) -> f64 {
    let kronecker = if abs_m == 0 { 1.0 } else { 0.0 };
    let ratio = factorial_f64(degree_n - abs_m) / factorial_f64(degree_n + abs_m);
    ((2.0 - kronecker) * ratio).sqrt()
}

fn compute_ivanic_ruedenberg_entry(
    r1: &OrderRotationBlock,
    r_prev: &OrderRotationBlock,
    degree_n: usize,
    m: isize,
    n: isize,
) -> f64 {
    let l = degree_n as isize;
    let d = if n.abs() < l {
        ((l + n) * (l - n)) as f64
    } else {
        (2 * l * (2 * l - 1)) as f64
    };

    let abs_m = m.abs();
    let delta_m0 = if m == 0 { 1.0 } else { 0.0 };

    let u_num = ((l + m) * (l - m)) as f64;
    let u = if u_num > 0.0 { (u_num / d).sqrt() } else { 0.0 };

    let v_num = (1.0 + delta_m0) * ((l + abs_m - 1) * (l + abs_m)) as f64;
    let v = if v_num > 0.0 {
        0.5 * (v_num / d).sqrt() * (1.0 - 2.0 * delta_m0)
    } else {
        0.0
    };

    let w_num = ((l - abs_m - 1) * (l - abs_m)) as f64;
    let w = if w_num > 0.0 && m != 0 {
        -0.5 * (w_num / d).sqrt()
    } else {
        0.0
    };

    let mut acc = 0.0;
    if u != 0.0 {
        acc += u * ir_p(r1, r_prev, l, 0, m, n);
    }
    if v != 0.0 {
        acc += v * ir_v(r1, r_prev, l, m, n);
    }
    if w != 0.0 {
        acc += w * ir_w(r1, r_prev, l, m, n);
    }
    acc
}

fn ir_p(
    r1: &OrderRotationBlock,
    r_prev: &OrderRotationBlock,
    l: isize,
    i: isize,
    a: isize,
    b: isize,
) -> f64 {
    if b == l {
        r1.get_signed(i, 1) * r_prev.get_signed(a, l - 1)
            - r1.get_signed(i, -1) * r_prev.get_signed(a, -(l - 1))
    } else if b == -l {
        r1.get_signed(i, 1) * r_prev.get_signed(a, -(l - 1))
            + r1.get_signed(i, -1) * r_prev.get_signed(a, l - 1)
    } else {
        r1.get_signed(i, 0) * r_prev.get_signed(a, b)
    }
}

fn ir_v(r1: &OrderRotationBlock, r_prev: &OrderRotationBlock, l: isize, m: isize, n: isize) -> f64 {
    if m == 0 {
        ir_p(r1, r_prev, l, 1, 1, n) + ir_p(r1, r_prev, l, -1, -1, n)
    } else if m > 0 {
        let delta = if m == 1 { 1.0 } else { 0.0 };
        let term1 = ir_p(r1, r_prev, l, 1, m - 1, n) * (1.0_f64 + delta).sqrt();
        let term2 = if m == 1 {
            0.0
        } else {
            ir_p(r1, r_prev, l, -1, -(m - 1), n)
        };
        term1 - term2
    } else {
        let delta = if m == -1 { 1.0 } else { 0.0 };
        let term1 = if m == -1 {
            0.0
        } else {
            ir_p(r1, r_prev, l, 1, m + 1, n)
        };
        let term2 = ir_p(r1, r_prev, l, -1, -(m + 1), n) * (1.0_f64 + delta).sqrt();
        term1 + term2
    }
}

fn ir_w(r1: &OrderRotationBlock, r_prev: &OrderRotationBlock, l: isize, m: isize, n: isize) -> f64 {
    if m > 0 {
        ir_p(r1, r_prev, l, 1, m + 1, n) + ir_p(r1, r_prev, l, -1, -(m + 1), n)
    } else if m < 0 {
        ir_p(r1, r_prev, l, 1, m - 1, n) - ir_p(r1, r_prev, l, -1, -(m - 1), n)
    } else {
        0.0
    }
}

fn evaluate_spherical_hankel_ratio(degree_n: usize, kr: f64) -> (f64, f64) {
    let mut sum_re = 0.0;
    let mut sum_im = 0.0;
    for k in 0..=degree_n {
        let coeff = factorial_f64(degree_n + k)
            / (factorial_f64(degree_n - k) * factorial_f64(k) * (2.0f64).powi(k as i32));
        let mag = coeff / kr.powi(k as i32);
        match k % 4 {
            0 => sum_re += mag,
            1 => sum_im -= mag,
            2 => sum_re -= mag,
            _ => sum_im += mag,
        }
    }
    (sum_re, sum_im)
}

fn complex_div(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    let den = (b.0 * b.0 + b.1 * b.1).max(1e-30);
    ((a.0 * b.0 + a.1 * b.1) / den, (a.1 * b.0 - a.0 * b.1) / den)
}

fn complex_abs(z: (f64, f64)) -> f64 {
    (z.0 * z.0 + z.1 * z.1).sqrt()
}

fn reverse_bessel_roots(degree_n: usize) -> Vec<(f64, f64)> {
    match degree_n {
        1 => vec![(-1.0, 0.0)],
        2 => vec![(-1.5, 0.866_025_403_784_438_6)],
        3 => vec![
            (-2.322_185_354_626_086, 0.0),
            (-1.838_907_322_686_957, 1.754_380_959_783_722),
        ],
        4 => vec![
            (-2.896_210_602_820_055, 0.867_234_128_934_504),
            (-2.103_789_397_179_945, 2.657_418_041_856_753),
        ],
        5 => vec![
            (-3.646_738_595_329_659, 0.0),
            (-3.351_956_399_153_789, 1.742_661_416_182_939),
            (-2.324_674_303_181_381, 3.571_022_920_337_934),
        ],
        _ => Vec::new(),
    }
}

fn legendre_p(degree_n: usize, x: f64) -> f64 {
    if degree_n == 0 {
        return 1.0;
    }
    if degree_n == 1 {
        return x;
    }
    let mut p_prev2 = 1.0;
    let mut p_prev1 = x;
    for k in 2..=degree_n {
        let kf = k as f64;
        let p_curr = ((2.0 * kf - 1.0) * x * p_prev1 - (kf - 1.0) * p_prev2) / kf;
        p_prev2 = p_prev1;
        p_prev1 = p_curr;
    }
    p_prev1
}

fn legendre_p_derivative(degree_n: usize, x: f64) -> f64 {
    if degree_n == 0 {
        return 0.0;
    }
    let nf = degree_n as f64;
    let denom = (x * x - 1.0).abs().max(1e-15);
    let sign = if x * x < 1.0 { -1.0 } else { 1.0 };
    nf * (x * legendre_p(degree_n, x) - legendre_p(degree_n - 1, x)) / (sign * denom)
}

fn largest_legendre_root(degree_n: usize) -> f64 {
    let nf = degree_n as f64;
    let mut x = (PI * (1.0 - 0.25) / (nf + 0.5)).cos();
    for _ in 0..24 {
        let fx = legendre_p(degree_n, x);
        let dfx = legendre_p_derivative(degree_n, x);
        if dfx.abs() < 1e-18 {
            break;
        }
        let step = fx / dfx;
        x = (x - step).clamp(-0.999_999_999_999, 0.999_999_999_999);
        if step.abs() < 1e-15 {
            break;
        }
    }
    x
}

fn compute_r_e_for_weights(n_max: usize, weights: &BTreeMap<usize, f64>) -> f64 {
    let mut num = 0.0;
    let mut den = 0.0;
    for n in 0..=n_max {
        let a_n = match weights.get(&n) {
            Some(&v) => v,
            None => 0.0,
        };
        den += (2 * n + 1) as f64 * a_n * a_n;
        if n < n_max {
            let a_next = match weights.get(&(n + 1)) {
                Some(&v) => v,
                None => 0.0,
            };
            num += 2.0 * (n + 1) as f64 * a_n * a_next;
        }
    }
    if den > 1e-18 {
        (num / den).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn compute_pipeline_fingerprint(
    order: HoaOrder,
    rotated_frame: &[f64],
    weighted_frame: &[f64],
    predicted_r_e: f64,
    clamped_orders: &BTreeSet<usize>,
) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    hash = fnv1a_update_bytes(hash, &(order.as_usize() as u64).to_le_bytes());
    for &v in rotated_frame {
        let quantized = (sanitize_scalar(v) * 1e9).round() as i64;
        hash = fnv1a_update_bytes(hash, &quantized.to_le_bytes());
    }
    for &v in weighted_frame {
        let quantized = (sanitize_scalar(v) * 1e9).round() as i64;
        hash = fnv1a_update_bytes(hash, &quantized.to_le_bytes());
    }
    let re_q = (sanitize_scalar(predicted_r_e) * 1e9).round() as i64;
    hash = fnv1a_update_bytes(hash, &re_q.to_le_bytes());
    for &deg in clamped_orders {
        hash = fnv1a_update_bytes(hash, &(deg as u64).to_le_bytes());
    }
    hash
}

fn fnv1a_update_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests;
