use core::f64::consts::FRAC_PI_2;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const CHANNEL_COUNT_714: usize = 12;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;
const INV_SQRT_2: f64 = core::f64::consts::FRAC_1_SQRT_2;
const HALF: f64 = 0.5;
const EPSILON: f64 = 1.0e-12;

fn sanitize_f64(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn normalize_azimuth_deg(azimuth_deg: f64) -> f64 {
    let mut angle = azimuth_deg % 360.0;
    if angle > 180.0 {
        angle -= 360.0;
    } else if angle < -180.0 {
        angle += 360.0;
    }
    sanitize_f64(angle)
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Speaker714Channel {
    Left,
    Right,
    Center,
    Lfe,
    LeftSurround,
    RightSurround,
    LeftRearSurround,
    RightRearSurround,
    TopFrontLeft,
    TopFrontRight,
    TopRearLeft,
    TopRearRight,
}

impl Speaker714Channel {
    pub fn all() -> [Self; CHANNEL_COUNT_714] {
        [
            Self::Left,
            Self::Right,
            Self::Center,
            Self::Lfe,
            Self::LeftSurround,
            Self::RightSurround,
            Self::LeftRearSurround,
            Self::RightRearSurround,
            Self::TopFrontLeft,
            Self::TopFrontRight,
            Self::TopRearLeft,
            Self::TopRearRight,
        ]
    }

    pub fn index(self) -> usize {
        match self {
            Self::Left => 0,
            Self::Right => 1,
            Self::Center => 2,
            Self::Lfe => 3,
            Self::LeftSurround => 4,
            Self::RightSurround => 5,
            Self::LeftRearSurround => 6,
            Self::RightRearSurround => 7,
            Self::TopFrontLeft => 8,
            Self::TopFrontRight => 9,
            Self::TopRearLeft => 10,
            Self::TopRearRight => 11,
        }
    }

    pub fn from_index(index: usize) -> Result<Self, HeightElevationError> {
        match index {
            0 => Ok(Self::Left),
            1 => Ok(Self::Right),
            2 => Ok(Self::Center),
            3 => Ok(Self::Lfe),
            4 => Ok(Self::LeftSurround),
            5 => Ok(Self::RightSurround),
            6 => Ok(Self::LeftRearSurround),
            7 => Ok(Self::RightRearSurround),
            8 => Ok(Self::TopFrontLeft),
            9 => Ok(Self::TopFrontRight),
            10 => Ok(Self::TopRearLeft),
            11 => Ok(Self::TopRearRight),
            _ => Err(HeightElevationError::UnknownChannelIndex { index }),
        }
    }

    pub fn is_height(self) -> bool {
        matches!(
            self,
            Self::TopFrontLeft | Self::TopFrontRight | Self::TopRearLeft | Self::TopRearRight
        )
    }

    pub fn is_lfe(self) -> bool {
        matches!(self, Self::Lfe)
    }

    pub fn is_bed(self) -> bool {
        !self.is_height() && !self.is_lfe()
    }

    pub fn nominal_azimuth_deg(self) -> f64 {
        match self {
            Self::Left => 30.0,
            Self::Right => -30.0,
            Self::Center | Self::Lfe => 0.0,
            Self::LeftSurround => 100.0,
            Self::RightSurround => -100.0,
            Self::LeftRearSurround => 140.0,
            Self::RightRearSurround => -140.0,
            Self::TopFrontLeft => 45.0,
            Self::TopFrontRight => -45.0,
            Self::TopRearLeft => 135.0,
            Self::TopRearRight => -135.0,
        }
    }

    pub fn nominal_elevation_deg(self) -> f64 {
        if self.is_height() { 45.0 } else { 0.0 }
    }

    pub fn unit_direction(self) -> [f64; 3] {
        let az = self.nominal_azimuth_deg().to_radians();
        let el = self.nominal_elevation_deg().to_radians();
        let cos_el = el.cos();
        [
            sanitize_f64(-az.sin() * cos_el),
            sanitize_f64(az.cos() * cos_el),
            sanitize_f64(el.sin()),
        ]
    }

    pub fn short_code(self) -> &'static str {
        match self {
            Self::Left => "L",
            Self::Right => "R",
            Self::Center => "C",
            Self::Lfe => "LFE",
            Self::LeftSurround => "Ls",
            Self::RightSurround => "Rs",
            Self::LeftRearSurround => "Lrs",
            Self::RightRearSurround => "Rrs",
            Self::TopFrontLeft => "Tfl",
            Self::TopFrontRight => "Tfr",
            Self::TopRearLeft => "Trl",
            Self::TopRearRight => "Trr",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Left => "左前置",
            Self::Right => "右前置",
            Self::Center => "中置",
            Self::Lfe => "低频效果",
            Self::LeftSurround => "左环绕",
            Self::RightSurround => "右环绕",
            Self::LeftRearSurround => "左后环绕",
            Self::RightRearSurround => "右后环绕",
            Self::TopFrontLeft => "顶前左",
            Self::TopFrontRight => "顶前右",
            Self::TopRearLeft => "顶后左",
            Self::TopRearRight => "顶后右",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HeightSpeakerPair {
    TopFront,
    TopRear,
}

impl HeightSpeakerPair {
    pub fn channels(self) -> [Speaker714Channel; 2] {
        match self {
            Self::TopFront => [
                Speaker714Channel::TopFrontLeft,
                Speaker714Channel::TopFrontRight,
            ],
            Self::TopRear => [
                Speaker714Channel::TopRearLeft,
                Speaker714Channel::TopRearRight,
            ],
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::TopFront => "顶置前声道对",
            Self::TopRear => "顶置后声道对",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DownmixTargetLayout {
    Layout514,
    Layout712,
    Layout512,
    Layout71,
    Layout51,
    Layout20,
}

impl DownmixTargetLayout {
    pub fn all() -> [Self; 6] {
        [
            Self::Layout514,
            Self::Layout712,
            Self::Layout512,
            Self::Layout71,
            Self::Layout51,
            Self::Layout20,
        ]
    }

    pub fn channel_count(self) -> usize {
        match self {
            Self::Layout514 => 10,
            Self::Layout712 => 10,
            Self::Layout512 => 8,
            Self::Layout71 => 8,
            Self::Layout51 => 6,
            Self::Layout20 => 2,
        }
    }

    pub fn channel_labels(self) -> &'static [&'static str] {
        match self {
            Self::Layout514 => &["L", "R", "C", "LFE", "Ls", "Rs", "Tfl", "Tfr", "Trl", "Trr"],
            Self::Layout712 => &["L", "R", "C", "LFE", "Ls", "Rs", "Lrs", "Rrs", "Tl", "Tr"],
            Self::Layout512 => &["L", "R", "C", "LFE", "Ls", "Rs", "Tl", "Tr"],
            Self::Layout71 => &["L", "R", "C", "LFE", "Ls", "Rs", "Lrs", "Rrs"],
            Self::Layout51 => &["L", "R", "C", "LFE", "Ls", "Rs"],
            Self::Layout20 => &["L", "R"],
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Layout514 => "5.1.4 环绕天空声道",
            Self::Layout712 => "7.1.2 环绕双顶置声道",
            Self::Layout512 => "5.1.2 环绕双顶置声道",
            Self::Layout71 => "7.1 平面环绕声",
            Self::Layout51 => "5.1 平面环绕声",
            Self::Layout20 => "2.0 立体声",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ElevationPanningLaw {
    ConstantPower,
    LinearAmplitude,
    Vbap3dCosine,
}

impl ElevationPanningLaw {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ConstantPower => "等功率仰角法则",
            Self::LinearAmplitude => "线性幅值仰角法则",
            Self::Vbap3dCosine => "三维余弦向量幅值法则",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeightElevationError {
    NonFiniteInput {
        field: &'static str,
    },
    TopElevationOutOfRange,
    SplitAngleOutOfRange,
    SpreadOutOfRange,
    InvalidLfeGain,
    ElevationOutOfRange,
    ZeroDirectionVector,
    UnknownChannelIndex {
        index: usize,
    },
    InvalidMatrixRow {
        row: usize,
        rows: usize,
    },
    InvalidMatrixDimension {
        rows: usize,
        cols: usize,
        expected_rows: usize,
        expected_cols: usize,
    },
}

impl fmt::Display for HeightElevationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteInput { field } => {
                write!(f, "参数 {field} 包含非有限数值（NaN 或无穷大）")
            }
            Self::TopElevationOutOfRange => {
                write!(f, "顶置天空声道标称仰角必须在 20 度至 75 度之间")
            }
            Self::SplitAngleOutOfRange => {
                write!(f, "前后顶置声道分界角必须在 45 度至 135 度之间")
            }
            Self::SpreadOutOfRange => {
                write!(f, "顶置声场扩散度必须在 0.0 至 1.0 之间")
            }
            Self::InvalidLfeGain => {
                write!(f, "低频效果发送增益必须在 0.0 至 1.0 之间")
            }
            Self::ElevationOutOfRange => {
                write!(f, "目标仰角必须在 -90 度至 90 度之间")
            }
            Self::ZeroDirectionVector => {
                write!(f, "输入三维方向向量为零向量，无法计算仰角与方位角")
            }
            Self::UnknownChannelIndex { index } => {
                write!(f, "未知的 7.1.4 声道索引：{index}")
            }
            Self::InvalidMatrixRow { row, rows } => {
                write!(f, "下混矩阵行索引 {row} 越界，总行数 {rows}")
            }
            Self::InvalidMatrixDimension {
                rows,
                cols,
                expected_rows,
                expected_cols,
            } => write!(
                f,
                "下混矩阵维度非法：实际 {rows}x{cols}，预期 {expected_rows}x{expected_cols}"
            ),
        }
    }
}

impl std::error::Error for HeightElevationError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElevationPanningConfig {
    pub law: ElevationPanningLaw,
    pub top_layer_elevation_deg: f64,
    pub front_rear_split_deg: f64,
    pub overhead_spread: f64,
    pub lfe_send_gain: f64,
}

impl Default for ElevationPanningConfig {
    fn default() -> Self {
        Self {
            law: ElevationPanningLaw::ConstantPower,
            top_layer_elevation_deg: 45.0,
            front_rear_split_deg: 90.0,
            overhead_spread: 0.0,
            lfe_send_gain: 0.0,
        }
    }
}

impl ElevationPanningConfig {
    pub fn validate(&self) -> Result<(), HeightElevationError> {
        if !self.top_layer_elevation_deg.is_finite() {
            return Err(HeightElevationError::NonFiniteInput {
                field: "顶置标称仰角",
            });
        }
        if !(20.0..=75.0).contains(&self.top_layer_elevation_deg) {
            return Err(HeightElevationError::TopElevationOutOfRange);
        }
        if !self.front_rear_split_deg.is_finite() {
            return Err(HeightElevationError::NonFiniteInput {
                field: "前后分界角",
            });
        }
        if !(45.0..=135.0).contains(&self.front_rear_split_deg) {
            return Err(HeightElevationError::SplitAngleOutOfRange);
        }
        if !self.overhead_spread.is_finite() {
            return Err(HeightElevationError::NonFiniteInput {
                field: "顶置扩散度",
            });
        }
        if !(0.0..=1.0).contains(&self.overhead_spread) {
            return Err(HeightElevationError::SpreadOutOfRange);
        }
        if !self.lfe_send_gain.is_finite() {
            return Err(HeightElevationError::NonFiniteInput {
                field: "低频效果发送增益",
            });
        }
        if !(0.0..=1.0).contains(&self.lfe_send_gain) {
            return Err(HeightElevationError::InvalidLfeGain);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HeightPanningResult {
    pub gains: [f64; CHANNEL_COUNT_714],
    pub bed_energy: f64,
    pub height_energy: f64,
    pub total_energy: f64,
    pub top_front_gain: f64,
    pub top_rear_gain: f64,
    pub elevation_ratio: f64,
}

impl HeightPanningResult {
    pub fn gain_for(&self, channel: Speaker714Channel) -> f64 {
        self.gains[channel.index()]
    }

    pub fn top_layer_gains(&self) -> BTreeMap<Speaker714Channel, f64> {
        let mut map = BTreeMap::new();
        map.insert(
            Speaker714Channel::TopFrontLeft,
            self.gains[Speaker714Channel::TopFrontLeft.index()],
        );
        map.insert(
            Speaker714Channel::TopFrontRight,
            self.gains[Speaker714Channel::TopFrontRight.index()],
        );
        map.insert(
            Speaker714Channel::TopRearLeft,
            self.gains[Speaker714Channel::TopRearLeft.index()],
        );
        map.insert(
            Speaker714Channel::TopRearRight,
            self.gains[Speaker714Channel::TopRearRight.index()],
        );
        map
    }

    pub fn is_energy_normalized(&self, tolerance: f64) -> bool {
        (self.total_energy - 1.0).abs() <= tolerance
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DownmixMatrix {
    pub target: DownmixTargetLayout,
    pub rows: usize,
    pub cols: usize,
    pub coefficients: Vec<f64>,
}

impl DownmixMatrix {
    pub fn build(
        target: DownmixTargetLayout,
        normalize_rows: bool,
        include_lfe: bool,
    ) -> Result<Self, HeightElevationError> {
        let rows = target.channel_count();
        let cols = CHANNEL_COUNT_714;
        let mut coefficients = vec![0.0_f64; rows * cols];
        let set = |buf: &mut [f64], row: usize, ch: Speaker714Channel, val: f64| {
            buf[row * cols + ch.index()] = val;
        };

        match target {
            DownmixTargetLayout::Layout514 => {
                set(&mut coefficients, 0, Speaker714Channel::Left, 1.0);
                set(&mut coefficients, 1, Speaker714Channel::Right, 1.0);
                set(&mut coefficients, 2, Speaker714Channel::Center, 1.0);
                if include_lfe {
                    set(&mut coefficients, 3, Speaker714Channel::Lfe, 1.0);
                }
                set(&mut coefficients, 4, Speaker714Channel::LeftSurround, 1.0);
                set(
                    &mut coefficients,
                    4,
                    Speaker714Channel::LeftRearSurround,
                    INV_SQRT_2,
                );
                set(&mut coefficients, 5, Speaker714Channel::RightSurround, 1.0);
                set(
                    &mut coefficients,
                    5,
                    Speaker714Channel::RightRearSurround,
                    INV_SQRT_2,
                );
                set(&mut coefficients, 6, Speaker714Channel::TopFrontLeft, 1.0);
                set(&mut coefficients, 7, Speaker714Channel::TopFrontRight, 1.0);
                set(&mut coefficients, 8, Speaker714Channel::TopRearLeft, 1.0);
                set(&mut coefficients, 9, Speaker714Channel::TopRearRight, 1.0);
            }
            DownmixTargetLayout::Layout712 => {
                set(&mut coefficients, 0, Speaker714Channel::Left, 1.0);
                set(&mut coefficients, 1, Speaker714Channel::Right, 1.0);
                set(&mut coefficients, 2, Speaker714Channel::Center, 1.0);
                if include_lfe {
                    set(&mut coefficients, 3, Speaker714Channel::Lfe, 1.0);
                }
                set(&mut coefficients, 4, Speaker714Channel::LeftSurround, 1.0);
                set(&mut coefficients, 5, Speaker714Channel::RightSurround, 1.0);
                set(
                    &mut coefficients,
                    6,
                    Speaker714Channel::LeftRearSurround,
                    1.0,
                );
                set(
                    &mut coefficients,
                    7,
                    Speaker714Channel::RightRearSurround,
                    1.0,
                );
                set(
                    &mut coefficients,
                    8,
                    Speaker714Channel::TopFrontLeft,
                    INV_SQRT_2,
                );
                set(
                    &mut coefficients,
                    8,
                    Speaker714Channel::TopRearLeft,
                    INV_SQRT_2,
                );
                set(
                    &mut coefficients,
                    9,
                    Speaker714Channel::TopFrontRight,
                    INV_SQRT_2,
                );
                set(
                    &mut coefficients,
                    9,
                    Speaker714Channel::TopRearRight,
                    INV_SQRT_2,
                );
            }
            DownmixTargetLayout::Layout512 => {
                set(&mut coefficients, 0, Speaker714Channel::Left, 1.0);
                set(&mut coefficients, 1, Speaker714Channel::Right, 1.0);
                set(&mut coefficients, 2, Speaker714Channel::Center, 1.0);
                if include_lfe {
                    set(&mut coefficients, 3, Speaker714Channel::Lfe, 1.0);
                }
                set(&mut coefficients, 4, Speaker714Channel::LeftSurround, 1.0);
                set(
                    &mut coefficients,
                    4,
                    Speaker714Channel::LeftRearSurround,
                    INV_SQRT_2,
                );
                set(&mut coefficients, 5, Speaker714Channel::RightSurround, 1.0);
                set(
                    &mut coefficients,
                    5,
                    Speaker714Channel::RightRearSurround,
                    INV_SQRT_2,
                );
                set(
                    &mut coefficients,
                    6,
                    Speaker714Channel::TopFrontLeft,
                    INV_SQRT_2,
                );
                set(
                    &mut coefficients,
                    6,
                    Speaker714Channel::TopRearLeft,
                    INV_SQRT_2,
                );
                set(
                    &mut coefficients,
                    7,
                    Speaker714Channel::TopFrontRight,
                    INV_SQRT_2,
                );
                set(
                    &mut coefficients,
                    7,
                    Speaker714Channel::TopRearRight,
                    INV_SQRT_2,
                );
            }
            DownmixTargetLayout::Layout71 => {
                set(&mut coefficients, 0, Speaker714Channel::Left, 1.0);
                set(
                    &mut coefficients,
                    0,
                    Speaker714Channel::TopFrontLeft,
                    INV_SQRT_2,
                );
                set(&mut coefficients, 1, Speaker714Channel::Right, 1.0);
                set(
                    &mut coefficients,
                    1,
                    Speaker714Channel::TopFrontRight,
                    INV_SQRT_2,
                );
                set(&mut coefficients, 2, Speaker714Channel::Center, 1.0);
                if include_lfe {
                    set(&mut coefficients, 3, Speaker714Channel::Lfe, 1.0);
                }
                set(&mut coefficients, 4, Speaker714Channel::LeftSurround, 1.0);
                set(&mut coefficients, 5, Speaker714Channel::RightSurround, 1.0);
                set(
                    &mut coefficients,
                    6,
                    Speaker714Channel::LeftRearSurround,
                    1.0,
                );
                set(
                    &mut coefficients,
                    6,
                    Speaker714Channel::TopRearLeft,
                    INV_SQRT_2,
                );
                set(
                    &mut coefficients,
                    7,
                    Speaker714Channel::RightRearSurround,
                    1.0,
                );
                set(
                    &mut coefficients,
                    7,
                    Speaker714Channel::TopRearRight,
                    INV_SQRT_2,
                );
            }
            DownmixTargetLayout::Layout51 => {
                set(&mut coefficients, 0, Speaker714Channel::Left, 1.0);
                set(&mut coefficients, 0, Speaker714Channel::TopFrontLeft, HALF);
                set(&mut coefficients, 1, Speaker714Channel::Right, 1.0);
                set(&mut coefficients, 1, Speaker714Channel::TopFrontRight, HALF);
                set(&mut coefficients, 2, Speaker714Channel::Center, 1.0);
                if include_lfe {
                    set(&mut coefficients, 3, Speaker714Channel::Lfe, 1.0);
                }
                set(&mut coefficients, 4, Speaker714Channel::LeftSurround, 1.0);
                set(
                    &mut coefficients,
                    4,
                    Speaker714Channel::LeftRearSurround,
                    INV_SQRT_2,
                );
                set(&mut coefficients, 4, Speaker714Channel::TopRearLeft, HALF);
                set(&mut coefficients, 5, Speaker714Channel::RightSurround, 1.0);
                set(
                    &mut coefficients,
                    5,
                    Speaker714Channel::RightRearSurround,
                    INV_SQRT_2,
                );
                set(&mut coefficients, 5, Speaker714Channel::TopRearRight, HALF);
            }
            DownmixTargetLayout::Layout20 => {
                set(&mut coefficients, 0, Speaker714Channel::Left, 1.0);
                set(&mut coefficients, 0, Speaker714Channel::Center, INV_SQRT_2);
                set(
                    &mut coefficients,
                    0,
                    Speaker714Channel::LeftSurround,
                    INV_SQRT_2,
                );
                set(
                    &mut coefficients,
                    0,
                    Speaker714Channel::LeftRearSurround,
                    INV_SQRT_2,
                );
                set(&mut coefficients, 0, Speaker714Channel::TopFrontLeft, HALF);
                set(&mut coefficients, 0, Speaker714Channel::TopRearLeft, HALF);
                set(&mut coefficients, 1, Speaker714Channel::Right, 1.0);
                set(&mut coefficients, 1, Speaker714Channel::Center, INV_SQRT_2);
                set(
                    &mut coefficients,
                    1,
                    Speaker714Channel::RightSurround,
                    INV_SQRT_2,
                );
                set(
                    &mut coefficients,
                    1,
                    Speaker714Channel::RightRearSurround,
                    INV_SQRT_2,
                );
                set(&mut coefficients, 1, Speaker714Channel::TopFrontRight, HALF);
                set(&mut coefficients, 1, Speaker714Channel::TopRearRight, HALF);
                if include_lfe {
                    set(&mut coefficients, 0, Speaker714Channel::Lfe, INV_SQRT_2);
                    set(&mut coefficients, 1, Speaker714Channel::Lfe, INV_SQRT_2);
                }
            }
        }

        if normalize_rows {
            for r in 0..rows {
                let start = r * cols;
                let end = start + cols;
                let power: f64 = coefficients[start..end].iter().map(|c| c * c).sum();
                if power > EPSILON {
                    let scale = 1.0 / power.sqrt();
                    for val in &mut coefficients[start..end] {
                        *val = sanitize_f64(*val * scale);
                    }
                }
            }
        }

        let matrix = Self {
            target,
            rows,
            cols,
            coefficients,
        };
        matrix.verify_finite()?;
        Ok(matrix)
    }

    pub fn verify_finite(&self) -> Result<(), HeightElevationError> {
        let expected_rows = self.target.channel_count();
        if self.rows != expected_rows
            || self.cols != CHANNEL_COUNT_714
            || self.coefficients.len() != expected_rows * CHANNEL_COUNT_714
        {
            return Err(HeightElevationError::InvalidMatrixDimension {
                rows: self.rows,
                cols: self.cols,
                expected_rows,
                expected_cols: CHANNEL_COUNT_714,
            });
        }
        if self.coefficients.iter().any(|c| !c.is_finite()) {
            return Err(HeightElevationError::NonFiniteInput {
                field: "下混矩阵系数",
            });
        }
        Ok(())
    }

    pub fn coefficient(
        &self,
        out_row: usize,
        in_channel: Speaker714Channel,
    ) -> Result<f64, HeightElevationError> {
        if out_row >= self.rows {
            return Err(HeightElevationError::InvalidMatrixRow {
                row: out_row,
                rows: self.rows,
            });
        }
        Ok(self.coefficients[out_row * self.cols + in_channel.index()])
    }

    pub fn row_power_sum(&self, out_row: usize) -> Result<f64, HeightElevationError> {
        if out_row >= self.rows {
            return Err(HeightElevationError::InvalidMatrixRow {
                row: out_row,
                rows: self.rows,
            });
        }
        let start = out_row * self.cols;
        let end = start + self.cols;
        Ok(self.coefficients[start..end].iter().map(|c| c * c).sum())
    }

    pub fn apply(
        &self,
        input: &[f64; CHANNEL_COUNT_714],
    ) -> Result<Vec<f64>, HeightElevationError> {
        if input.iter().any(|s| !s.is_finite()) {
            return Err(HeightElevationError::NonFiniteInput {
                field: "输入声道采样",
            });
        }
        self.verify_finite()?;
        let mut output = vec![0.0_f64; self.rows];
        for (r, out_val) in output.iter_mut().enumerate() {
            let start = r * self.cols;
            let mut acc = 0.0_f64;
            for (c, &in_val) in input.iter().enumerate() {
                acc += self.coefficients[start + c] * in_val;
            }
            *out_val = sanitize_f64(acc);
        }
        Ok(output)
    }

    pub fn to_sparse_map(&self) -> BTreeMap<String, BTreeMap<Speaker714Channel, f64>> {
        let labels = self.target.channel_labels();
        let all_channels = Speaker714Channel::all();
        let mut map = BTreeMap::new();
        for (r, &label) in labels.iter().enumerate() {
            let mut row_map = BTreeMap::new();
            let start = r * self.cols;
            for &ch in &all_channels {
                let coeff = self.coefficients[start + ch.index()];
                if coeff.abs() > EPSILON {
                    row_map.insert(ch, coeff);
                }
            }
            map.insert(label.to_string(), row_map);
        }
        map
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HeightElevationSpec {
    pub config: ElevationPanningConfig,
    channel_angles: BTreeMap<Speaker714Channel, (f64, f64)>,
}

impl Default for HeightElevationSpec {
    fn default() -> Self {
        let mut channel_angles = BTreeMap::new();
        for ch in Speaker714Channel::all() {
            channel_angles.insert(ch, (ch.nominal_azimuth_deg(), ch.nominal_elevation_deg()));
        }
        Self {
            config: ElevationPanningConfig::default(),
            channel_angles,
        }
    }
}

impl HeightElevationSpec {
    pub fn new(config: ElevationPanningConfig) -> Result<Self, HeightElevationError> {
        config.validate()?;
        let mut channel_angles = BTreeMap::new();
        for ch in Speaker714Channel::all() {
            let el = if ch.is_height() {
                config.top_layer_elevation_deg
            } else {
                0.0
            };
            channel_angles.insert(ch, (ch.nominal_azimuth_deg(), el));
        }
        Ok(Self {
            config,
            channel_angles,
        })
    }

    pub fn height_channel_angles(&self) -> BTreeMap<Speaker714Channel, (f64, f64)> {
        self.channel_angles
            .iter()
            .filter(|(ch, _)| ch.is_height())
            .map(|(&ch, &angles)| (ch, angles))
            .collect()
    }

    pub fn supported_downmix_targets(&self) -> BTreeSet<DownmixTargetLayout> {
        DownmixTargetLayout::all().into_iter().collect()
    }

    pub fn compute_panning(
        &self,
        azimuth_deg: f64,
        elevation_deg: f64,
    ) -> Result<HeightPanningResult, HeightElevationError> {
        self.config.validate()?;
        if !azimuth_deg.is_finite() {
            return Err(HeightElevationError::NonFiniteInput { field: "方位角" });
        }
        if !elevation_deg.is_finite() {
            return Err(HeightElevationError::NonFiniteInput { field: "仰角" });
        }
        if !(-90.0..=90.0).contains(&elevation_deg) {
            return Err(HeightElevationError::ElevationOutOfRange);
        }

        let az = normalize_azimuth_deg(azimuth_deg);
        let top_el = self.config.top_layer_elevation_deg;

        let (bed_weight, height_weight, zenith_blend, elevation_ratio) = if elevation_deg <= 0.0 {
            (1.0, 0.0, 0.0, 0.0)
        } else if elevation_deg < top_el {
            let t = elevation_deg / top_el;
            let (bw, hw) = match self.config.law {
                ElevationPanningLaw::ConstantPower => {
                    let theta = t * FRAC_PI_2;
                    (theta.cos(), theta.sin())
                }
                ElevationPanningLaw::LinearAmplitude => (1.0 - t, t),
                ElevationPanningLaw::Vbap3dCosine => {
                    let theta = t * FRAC_PI_2;
                    let top_scale = 1.0 / (top_el.to_radians().sin().max(0.25));
                    (theta.cos(), (theta.sin() * top_scale).min(1.5))
                }
            };
            (bw, hw, 0.0, t)
        } else {
            let zb = if (90.0 - top_el).abs() <= EPSILON {
                1.0
            } else {
                ((elevation_deg - top_el) / (90.0 - top_el)).clamp(0.0, 1.0)
            };
            (0.0, 1.0, zb, 1.0)
        };

        let mut gains = [0.0_f64; CHANNEL_COUNT_714];
        if bed_weight > EPSILON {
            let bed_gains = compute_bed_horizontal_gains(az);
            for (i, &g) in bed_gains.iter().enumerate() {
                gains[i] = sanitize_f64(g * bed_weight);
            }
        }

        if height_weight > EPSILON {
            let spread = (self.config.overhead_spread
                + zenith_blend * (1.0 - self.config.overhead_spread))
                .clamp(0.0, 1.0);
            let [tfl, tfr, trl, trr] =
                compute_height_quad_gains(az, self.config.front_rear_split_deg, spread);
            gains[Speaker714Channel::TopFrontLeft.index()] = sanitize_f64(tfl * height_weight);
            gains[Speaker714Channel::TopFrontRight.index()] = sanitize_f64(tfr * height_weight);
            gains[Speaker714Channel::TopRearLeft.index()] = sanitize_f64(trl * height_weight);
            gains[Speaker714Channel::TopRearRight.index()] = sanitize_f64(trr * height_weight);
        }

        if matches!(
            self.config.law,
            ElevationPanningLaw::ConstantPower | ElevationPanningLaw::Vbap3dCosine
        ) {
            let raw_energy: f64 = gains
                .iter()
                .enumerate()
                .filter(|(idx, _)| *idx != Speaker714Channel::Lfe.index())
                .map(|(_, g)| g * g)
                .sum();
            if raw_energy > EPSILON {
                let scale = 1.0 / raw_energy.sqrt();
                for (idx, g) in gains.iter_mut().enumerate() {
                    if idx != Speaker714Channel::Lfe.index() {
                        *g = sanitize_f64(*g * scale);
                    }
                }
            }
        }

        gains[Speaker714Channel::Lfe.index()] = sanitize_f64(self.config.lfe_send_gain);

        let bed_energy: f64 = [
            Speaker714Channel::Left,
            Speaker714Channel::Right,
            Speaker714Channel::Center,
            Speaker714Channel::LeftSurround,
            Speaker714Channel::RightSurround,
            Speaker714Channel::LeftRearSurround,
            Speaker714Channel::RightRearSurround,
        ]
        .iter()
        .map(|ch| {
            let g = gains[ch.index()];
            g * g
        })
        .sum();

        let tfl_g = gains[Speaker714Channel::TopFrontLeft.index()];
        let tfr_g = gains[Speaker714Channel::TopFrontRight.index()];
        let trl_g = gains[Speaker714Channel::TopRearLeft.index()];
        let trr_g = gains[Speaker714Channel::TopRearRight.index()];

        let top_front_gain = (tfl_g * tfl_g + tfr_g * tfr_g).sqrt();
        let top_rear_gain = (trl_g * trl_g + trr_g * trr_g).sqrt();
        let height_energy = tfl_g * tfl_g + tfr_g * tfr_g + trl_g * trl_g + trr_g * trr_g;
        let total_energy = bed_energy + height_energy;

        Ok(HeightPanningResult {
            gains,
            bed_energy: sanitize_f64(bed_energy),
            height_energy: sanitize_f64(height_energy),
            total_energy: sanitize_f64(total_energy),
            top_front_gain: sanitize_f64(top_front_gain),
            top_rear_gain: sanitize_f64(top_rear_gain),
            elevation_ratio: sanitize_f64(elevation_ratio),
        })
    }

    pub fn compute_cartesian_panning(
        &self,
        x: f64,
        y: f64,
        z: f64,
    ) -> Result<HeightPanningResult, HeightElevationError> {
        if !x.is_finite() {
            return Err(HeightElevationError::NonFiniteInput { field: "坐标 X" });
        }
        if !y.is_finite() {
            return Err(HeightElevationError::NonFiniteInput { field: "坐标 Y" });
        }
        if !z.is_finite() {
            return Err(HeightElevationError::NonFiniteInput { field: "坐标 Z" });
        }
        let radius = (x * x + y * y + z * z).sqrt();
        if radius <= EPSILON {
            return Err(HeightElevationError::ZeroDirectionVector);
        }
        let horiz = (x * x + y * y).sqrt();
        let elevation_deg = z.atan2(horiz).to_degrees().clamp(-90.0, 90.0);
        let azimuth_deg = if horiz <= EPSILON {
            0.0
        } else {
            (-x).atan2(y).to_degrees()
        };
        self.compute_panning(azimuth_deg, elevation_deg)
    }

    pub fn build_downmix_matrix(
        &self,
        target: DownmixTargetLayout,
        normalize_rows: bool,
        include_lfe: bool,
    ) -> Result<DownmixMatrix, HeightElevationError> {
        DownmixMatrix::build(target, normalize_rows, include_lfe)
    }

    pub fn fingerprint_fnv1a_64(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        let law_tag: u8 = match self.config.law {
            ElevationPanningLaw::ConstantPower => 1,
            ElevationPanningLaw::LinearAmplitude => 2,
            ElevationPanningLaw::Vbap3dCosine => 3,
        };
        fnv1a_update(&mut hash, &[law_tag]);
        fnv1a_update(
            &mut hash,
            &self.config.top_layer_elevation_deg.to_le_bytes(),
        );
        fnv1a_update(&mut hash, &self.config.front_rear_split_deg.to_le_bytes());
        fnv1a_update(&mut hash, &self.config.overhead_spread.to_le_bytes());
        fnv1a_update(&mut hash, &self.config.lfe_send_gain.to_le_bytes());
        for (&ch, &(az, el)) in &self.channel_angles {
            fnv1a_update(&mut hash, &[ch.index() as u8]);
            fnv1a_update(&mut hash, &az.to_le_bytes());
            fnv1a_update(&mut hash, &el.to_le_bytes());
        }
        hash
    }
}

fn compute_bed_horizontal_gains(az_deg: f64) -> [f64; 8] {
    let mut gains = [0.0_f64; 8];
    let abs_az = az_deg.abs();
    let is_left = az_deg >= 0.0;

    if abs_az <= 30.0 {
        let t = abs_az / 30.0;
        let theta = t * FRAC_PI_2;
        gains[Speaker714Channel::Center.index()] = theta.cos();
        let side = if is_left {
            Speaker714Channel::Left.index()
        } else {
            Speaker714Channel::Right.index()
        };
        gains[side] = theta.sin();
    } else if abs_az <= 100.0 {
        let t = (abs_az - 30.0) / 70.0;
        let theta = t * FRAC_PI_2;
        let (front, surround) = if is_left {
            (
                Speaker714Channel::Left.index(),
                Speaker714Channel::LeftSurround.index(),
            )
        } else {
            (
                Speaker714Channel::Right.index(),
                Speaker714Channel::RightSurround.index(),
            )
        };
        gains[front] = theta.cos();
        gains[surround] = theta.sin();
    } else if abs_az <= 140.0 {
        let t = (abs_az - 100.0) / 40.0;
        let theta = t * FRAC_PI_2;
        let (surround, rear) = if is_left {
            (
                Speaker714Channel::LeftSurround.index(),
                Speaker714Channel::LeftRearSurround.index(),
            )
        } else {
            (
                Speaker714Channel::RightSurround.index(),
                Speaker714Channel::RightRearSurround.index(),
            )
        };
        gains[surround] = theta.cos();
        gains[rear] = theta.sin();
    } else {
        let t = (abs_az - 140.0) / 40.0;
        let theta = t * FRAC_PI_2 * 0.5;
        let (same_rear, opp_rear) = if is_left {
            (
                Speaker714Channel::LeftRearSurround.index(),
                Speaker714Channel::RightRearSurround.index(),
            )
        } else {
            (
                Speaker714Channel::RightRearSurround.index(),
                Speaker714Channel::LeftRearSurround.index(),
            )
        };
        gains[same_rear] = theta.cos();
        gains[opp_rear] = theta.sin();
    }

    gains
}

fn compute_height_quad_gains(az_deg: f64, split_deg: f64, spread: f64) -> [f64; 4] {
    let abs_az = az_deg.abs();
    let is_left = az_deg >= 0.0;

    let front_az = (split_deg * HALF).clamp(15.0, 75.0);
    let rear_az = (180.0 - front_az).clamp(105.0, 165.0);

    let (front_w, rear_w) = if abs_az <= front_az {
        (1.0, 0.0)
    } else if abs_az >= rear_az {
        (0.0, 1.0)
    } else {
        let t = (abs_az - front_az) / (rear_az - front_az);
        let theta = t * FRAC_PI_2;
        (theta.cos(), theta.sin())
    };

    let side_angle = if abs_az <= front_az {
        abs_az / front_az
    } else if abs_az >= rear_az {
        (180.0 - abs_az) / (180.0 - rear_az)
    } else {
        1.0
    };
    let lr_theta = (1.0 - side_angle.clamp(0.0, 1.0)) * FRAC_PI_2 * 0.5;
    let (left_w, right_w) = if is_left {
        (lr_theta.cos(), lr_theta.sin())
    } else {
        (lr_theta.sin(), lr_theta.cos())
    };

    let raw = [
        front_w * left_w,
        front_w * right_w,
        rear_w * left_w,
        rear_w * right_w,
    ];

    let blend_theta = spread * FRAC_PI_2;
    let dir_scale = blend_theta.cos();
    let omni_scale = blend_theta.sin() * HALF;

    let mixed = [
        raw[0] * dir_scale + omni_scale,
        raw[1] * dir_scale + omni_scale,
        raw[2] * dir_scale + omni_scale,
        raw[3] * dir_scale + omni_scale,
    ];
    let energy: f64 = mixed.iter().map(|v| v * v).sum();
    if energy > EPSILON {
        let scale = 1.0 / energy.sqrt();
        [
            sanitize_f64(mixed[0] * scale),
            sanitize_f64(mixed[1] * scale),
            sanitize_f64(mixed[2] * scale),
            sanitize_f64(mixed[3] * scale),
        ]
    } else {
        [HALF, HALF, HALF, HALF]
    }
}

#[cfg(test)]
mod tests;
