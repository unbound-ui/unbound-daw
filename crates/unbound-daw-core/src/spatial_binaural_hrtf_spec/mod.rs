use std::collections::BTreeMap;
use std::error::Error;
use std::f64::consts::{FRAC_PI_2, PI};
use std::fmt;

const DEFAULT_SPEED_OF_SOUND_MPS: f64 = 343.0;
const MIN_SPEED_OF_SOUND_MPS: f64 = 300.0;
const MAX_SPEED_OF_SOUND_MPS: f64 = 380.0;
const DEFAULT_HEAD_RADIUS_M: f64 = 0.0875;
const MIN_HEAD_RADIUS_M: f64 = 0.060;
const MAX_HEAD_RADIUS_M: f64 = 0.120;
const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
const MIN_SAMPLE_RATE_HZ: u32 = 44_100;
const MAX_SAMPLE_RATE_HZ: u32 = 192_000;
const MIN_AZIMUTH_DEG: f64 = -180.0;
const MAX_AZIMUTH_DEG: f64 = 180.0;
const AZIMUTH_SPAN_DEG: f64 = 360.0;
const MIN_ELEVATION_DEG: f64 = -45.0;
const MAX_ELEVATION_DEG: f64 = 90.0;
const DEFAULT_AZIMUTH_STEP_DEG: f64 = 15.0;
const DEFAULT_ELEVATION_STEP_DEG: f64 = 15.0;
const MIN_GRID_STEP_DEG: f64 = 1.0;
const MAX_GRID_STEP_DEG: f64 = 45.0;
const MAX_GRID_NODES: usize = 16_384;
const DEFAULT_MAX_ILD_DB: f64 = 24.0;
const MIN_ILD_CEILING_DB: f64 = 6.0;
const MAX_ILD_CEILING_DB: f64 = 36.0;
const DEFAULT_LAGRANGE_ORDER: u8 = 4;
const MIN_LAGRANGE_ORDER: u8 = 1;
const MAX_LAGRANGE_ORDER: u8 = 5;
const MILLIDEG_SCALE: f64 = 1_000.0;
const MILLIDB_SCALE: f64 = 1_000.0;
const MICROS_PER_SECOND: f64 = 1_000_000.0;
const SUBNORMAL_THRESHOLD: f64 = 1e-20;
const BOUND_EPSILON: f64 = 1e-9;
const PINNA_BASE_NOTCH_HZ: f64 = 7_500.0;
const PINNA_ELEVATION_SLOPE_HZ_PER_DEG: f64 = 35.0;
const PINNA_MIN_NOTCH_HZ: f64 = 4_500.0;
const PINNA_MAX_NOTCH_HZ: f64 = 12_000.0;
const ILD_MAX_HEAD_SHADOW_DB: f64 = 18.0;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BinauralHrtfSpecError {
    NonFiniteValue {
        field: &'static str,
    },
    OutOfRange {
        field: &'static str,
        min: &'static str,
        max: &'static str,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidLagrangeOrder {
        order: u8,
    },
    InvalidGridStep {
        axis: &'static str,
    },
    GridResolutionExceeded {
        nodes: usize,
        max_nodes: usize,
    },
    EmptyGrid,
    NonMonotonicAxis {
        axis: &'static str,
    },
    DuplicateGridNode {
        azimuth_mdeg: i32,
        elevation_mdeg: i32,
    },
    MissingGridNode {
        azimuth_mdeg: i32,
        elevation_mdeg: i32,
    },
    ItdBoundExceeded {
        measured_us: i64,
        max_allowed_us: i64,
    },
    IldBoundExceeded {
        measured_mdb: i64,
        max_allowed_mdb: i64,
    },
    InvalidWeightSum,
}

impl BinauralHrtfSpecError {
    pub const fn message_zh(&self) -> &'static str {
        match self {
            Self::NonFiniteValue { .. } => "输入参数包含非有限数值（NaN 或无穷大）",
            Self::OutOfRange { .. } => "输入参数超出规范允许边界",
            Self::InvalidSampleRate { .. } => "采样率超出双耳渲染支持范围（44100 至 192000 Hz）",
            Self::InvalidLagrangeOrder { .. } => "拉格朗日分数延迟插值阶数必须位于 1 至 5 之间",
            Self::InvalidGridStep { .. } => "HRTF 网格角度步长非法（须位于 1 至 45 度之间）",
            Self::GridResolutionExceeded { .. } => "HRTF 插值网格节点总数超出规范上限",
            Self::EmptyGrid => "HRTF 插值网格为空，无法执行方向插值",
            Self::NonMonotonicAxis { .. } => "HRTF 网格坐标轴未严格递增",
            Self::DuplicateGridNode { .. } => "HRTF 网格中存在重复的方位角/仰角节点",
            Self::MissingGridNode { .. } => "HRTF 插值单元缺少必需的角点节点",
            Self::ItdBoundExceeded { .. } => "双耳时间差 ITD 超出球头声学模型边界上限",
            Self::IldBoundExceeded { .. } => "双耳声级差 ILD 超出头影效应边界上限",
            Self::InvalidWeightSum => "双耳插值权重之和非法或未归一化",
        }
    }
}

impl fmt::Display for BinauralHrtfSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteValue { field } => {
                write!(f, "字段 `{field}` 包含非有限数值（NaN 或无穷大）")
            }
            Self::OutOfRange { field, min, max } => {
                write!(f, "字段 `{field}` 超出允许范围 [{min}, {max}]")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率 {sample_rate_hz} Hz 超出支持范围 [{MIN_SAMPLE_RATE_HZ}, {MAX_SAMPLE_RATE_HZ}] Hz"
                )
            }
            Self::InvalidLagrangeOrder { order } => {
                write!(
                    f,
                    "拉格朗日插值阶数 {order} 非法，允许范围为 [{MIN_LAGRANGE_ORDER}, {MAX_LAGRANGE_ORDER}]"
                )
            }
            Self::InvalidGridStep { axis } => {
                write!(
                    f,
                    "坐标轴 `{axis}` 的网格步长非法，允许范围为 [{MIN_GRID_STEP_DEG}, {MAX_GRID_STEP_DEG}] 度"
                )
            }
            Self::GridResolutionExceeded { nodes, max_nodes } => {
                write!(f, "HRTF 网格节点数 {nodes} 超出上限 {max_nodes}")
            }
            Self::EmptyGrid => write!(f, "{}", self.message_zh()),
            Self::NonMonotonicAxis { axis } => {
                write!(f, "HRTF 网格坐标轴 `{axis}` 未保持严格递增")
            }
            Self::DuplicateGridNode {
                azimuth_mdeg,
                elevation_mdeg,
            } => {
                write!(
                    f,
                    "HRTF 网格存在重复节点（方位角 {azimuth_mdeg} mdeg，仰角 {elevation_mdeg} mdeg）"
                )
            }
            Self::MissingGridNode {
                azimuth_mdeg,
                elevation_mdeg,
            } => {
                write!(
                    f,
                    "HRTF 插值单元缺少节点（方位角 {azimuth_mdeg} mdeg，仰角 {elevation_mdeg} mdeg）"
                )
            }
            Self::ItdBoundExceeded {
                measured_us,
                max_allowed_us,
            } => {
                write!(
                    f,
                    "双耳时间差 ITD {measured_us} us 超出上限 ±{max_allowed_us} us"
                )
            }
            Self::IldBoundExceeded {
                measured_mdb,
                max_allowed_mdb,
            } => {
                write!(
                    f,
                    "双耳声级差 ILD {measured_mdb} mdB 超出上限 ±{max_allowed_mdb} mdB"
                )
            }
            Self::InvalidWeightSum => write!(f, "{}", self.message_zh()),
        }
    }
}

impl Error for BinauralHrtfSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HrtfInterpolationMethod {
    NearestNeighbor,
    Bilinear,
    SphericalBarycentric,
}

impl HrtfInterpolationMethod {
    pub const fn label_zh(&self) -> &'static str {
        match self {
            Self::NearestNeighbor => "最近邻查找",
            Self::Bilinear => "双线性角域插值",
            Self::SphericalBarycentric => "球面重心插值",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BinauralDistanceCue {
    Off,
    Near,
    Mid,
    Far,
}

impl BinauralDistanceCue {
    pub const fn early_reflection_send(&self) -> f64 {
        match self {
            Self::Off => 0.0,
            Self::Near => 0.15,
            Self::Mid => 0.35,
            Self::Far => 0.60,
        }
    }

    pub const fn label_zh(&self) -> &'static str {
        match self {
            Self::Off => "关闭",
            Self::Near => "近场",
            Self::Mid => "中场",
            Self::Far => "远场",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HrtfHeadModelConfig {
    pub head_radius_m: f64,
    pub speed_of_sound_mps: f64,
    pub sample_rate_hz: u32,
    pub lagrange_order: u8,
    pub max_ild_db: f64,
    pub max_itd_override_us: Option<f64>,
}

impl Default for HrtfHeadModelConfig {
    fn default() -> Self {
        Self {
            head_radius_m: DEFAULT_HEAD_RADIUS_M,
            speed_of_sound_mps: DEFAULT_SPEED_OF_SOUND_MPS,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            lagrange_order: DEFAULT_LAGRANGE_ORDER,
            max_ild_db: DEFAULT_MAX_ILD_DB,
            max_itd_override_us: None,
        }
    }
}

impl HrtfHeadModelConfig {
    pub fn validate(&self) -> Result<(), BinauralHrtfSpecError> {
        ensure_finite(self.head_radius_m, "head_radius_m")?;
        if self.head_radius_m < MIN_HEAD_RADIUS_M || self.head_radius_m > MAX_HEAD_RADIUS_M {
            return Err(BinauralHrtfSpecError::OutOfRange {
                field: "head_radius_m",
                min: "0.060",
                max: "0.120",
            });
        }
        ensure_finite(self.speed_of_sound_mps, "speed_of_sound_mps")?;
        if self.speed_of_sound_mps < MIN_SPEED_OF_SOUND_MPS
            || self.speed_of_sound_mps > MAX_SPEED_OF_SOUND_MPS
        {
            return Err(BinauralHrtfSpecError::OutOfRange {
                field: "speed_of_sound_mps",
                min: "300.0",
                max: "380.0",
            });
        }
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(BinauralHrtfSpecError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.lagrange_order < MIN_LAGRANGE_ORDER || self.lagrange_order > MAX_LAGRANGE_ORDER {
            return Err(BinauralHrtfSpecError::InvalidLagrangeOrder {
                order: self.lagrange_order,
            });
        }
        ensure_finite(self.max_ild_db, "max_ild_db")?;
        if self.max_ild_db < MIN_ILD_CEILING_DB || self.max_ild_db > MAX_ILD_CEILING_DB {
            return Err(BinauralHrtfSpecError::OutOfRange {
                field: "max_ild_db",
                min: "6.0",
                max: "36.0",
            });
        }
        if let Some(override_us) = self.max_itd_override_us {
            ensure_finite(override_us, "max_itd_override_us")?;
            let max_physical_us = self.woodworth_max_itd_us();
            if override_us <= 0.0 || override_us > max_physical_us + BOUND_EPSILON {
                return Err(BinauralHrtfSpecError::OutOfRange {
                    field: "max_itd_override_us",
                    min: "0.0",
                    max: "物理最大 ITD",
                });
            }
        }
        Ok(())
    }

    pub fn woodworth_max_itd_seconds(&self) -> f64 {
        sanitize_f64(self.head_radius_m * (1.0 + FRAC_PI_2) / self.speed_of_sound_mps)
    }

    pub fn woodworth_max_itd_us(&self) -> f64 {
        sanitize_f64(self.woodworth_max_itd_seconds() * MICROS_PER_SECOND)
    }

    pub fn effective_itd_limit_us(&self) -> f64 {
        match self.max_itd_override_us {
            Some(limit) => sanitize_f64(limit.min(self.woodworth_max_itd_us())),
            None => self.woodworth_max_itd_us(),
        }
    }

    pub fn max_delay_samples(&self) -> f64 {
        sanitize_f64(self.effective_itd_limit_us() / MICROS_PER_SECOND * self.sample_rate_hz as f64)
    }

    pub fn minimum_delay_capacity_samples(&self) -> usize {
        let base = self.max_delay_samples().ceil() as usize;
        base.saturating_add(usize::from(self.lagrange_order))
            .saturating_add(2)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HrtfDirection {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
}

impl HrtfDirection {
    pub fn new(azimuth_deg: f64, elevation_deg: f64) -> Result<Self, BinauralHrtfSpecError> {
        let normalized_az = normalize_azimuth_deg(azimuth_deg)?;
        ensure_finite(elevation_deg, "elevation_deg")?;
        if !(MIN_ELEVATION_DEG..=MAX_ELEVATION_DEG).contains(&elevation_deg) {
            return Err(BinauralHrtfSpecError::OutOfRange {
                field: "elevation_deg",
                min: "-45.0",
                max: "90.0",
            });
        }
        Ok(Self {
            azimuth_deg: normalized_az,
            elevation_deg: sanitize_f64(elevation_deg),
        })
    }

    pub fn lateral_angle_rad(&self) -> f64 {
        let az = self.azimuth_deg.to_radians();
        let el = self.elevation_deg.to_radians();
        let cos_el = el.cos();
        if cos_el.abs() < BOUND_EPSILON {
            return 0.0;
        }
        let s = (az.sin() * cos_el).clamp(-1.0, 1.0);
        if s.abs() < BOUND_EPSILON {
            0.0
        } else {
            sanitize_f64(s.asin())
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HrtfCues {
    pub itd_us: f64,
    pub itd_samples: f64,
    pub ild_db: f64,
    pub pinna_notch_hz: f64,
    pub distance_cue: BinauralDistanceCue,
    pub early_reflection_send: f64,
}

impl HrtfCues {
    pub fn validate_bounds(
        &self,
        config: &HrtfHeadModelConfig,
    ) -> Result<(), BinauralHrtfSpecError> {
        config.validate()?;
        ensure_finite(self.itd_us, "itd_us")?;
        ensure_finite(self.itd_samples, "itd_samples")?;
        ensure_finite(self.ild_db, "ild_db")?;
        ensure_finite(self.pinna_notch_hz, "pinna_notch_hz")?;
        let itd_limit_us = config.effective_itd_limit_us();
        if self.itd_us.abs() > itd_limit_us + BOUND_EPSILON {
            return Err(BinauralHrtfSpecError::ItdBoundExceeded {
                measured_us: self.itd_us.round() as i64,
                max_allowed_us: itd_limit_us.round() as i64,
            });
        }
        if self.ild_db.abs() > config.max_ild_db + BOUND_EPSILON {
            return Err(BinauralHrtfSpecError::IldBoundExceeded {
                measured_mdb: (self.ild_db * MILLIDB_SCALE).round() as i64,
                max_allowed_mdb: (config.max_ild_db * MILLIDB_SCALE).round() as i64,
            });
        }
        if !(PINNA_MIN_NOTCH_HZ..=PINNA_MAX_NOTCH_HZ).contains(&self.pinna_notch_hz) {
            return Err(BinauralHrtfSpecError::OutOfRange {
                field: "pinna_notch_hz",
                min: "4500.0",
                max: "12000.0",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HrtfGridNode {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub itd_us: f64,
    pub ild_db: f64,
    pub pinna_notch_hz: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BilinearCellWeights {
    pub az_low_idx: usize,
    pub az_high_idx: usize,
    pub el_low_idx: usize,
    pub el_high_idx: usize,
    pub w00: f64,
    pub w10: f64,
    pub w01: f64,
    pub w11: f64,
}

impl BilinearCellWeights {
    pub fn sum(&self) -> f64 {
        sanitize_f64(self.w00 + self.w10 + self.w01 + self.w11)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HrtfInterpolationGrid {
    pub azimuth_axis_deg: Vec<f64>,
    pub elevation_axis_deg: Vec<f64>,
    pub nodes: BTreeMap<(i32, i32), HrtfGridNode>,
    pub head_config: HrtfHeadModelConfig,
    pub method: HrtfInterpolationMethod,
}

impl HrtfInterpolationGrid {
    pub fn build_default_uniform() -> Result<Self, BinauralHrtfSpecError> {
        Self::build_uniform(
            HrtfHeadModelConfig::default(),
            DEFAULT_AZIMUTH_STEP_DEG,
            DEFAULT_ELEVATION_STEP_DEG,
            HrtfInterpolationMethod::Bilinear,
        )
    }

    pub fn build_uniform(
        head_config: HrtfHeadModelConfig,
        az_step_deg: f64,
        el_step_deg: f64,
        method: HrtfInterpolationMethod,
    ) -> Result<Self, BinauralHrtfSpecError> {
        head_config.validate()?;
        ensure_finite(az_step_deg, "az_step_deg")?;
        ensure_finite(el_step_deg, "el_step_deg")?;
        if !(MIN_GRID_STEP_DEG..=MAX_GRID_STEP_DEG).contains(&az_step_deg) {
            return Err(BinauralHrtfSpecError::InvalidGridStep { axis: "azimuth" });
        }
        if !(MIN_GRID_STEP_DEG..=MAX_GRID_STEP_DEG).contains(&el_step_deg) {
            return Err(BinauralHrtfSpecError::InvalidGridStep { axis: "elevation" });
        }
        let az_count = (AZIMUTH_SPAN_DEG / az_step_deg).floor() as usize;
        let el_span = MAX_ELEVATION_DEG - MIN_ELEVATION_DEG;
        let el_count = (el_span / el_step_deg).floor() as usize + 1;
        if az_count == 0 || el_count == 0 {
            return Err(BinauralHrtfSpecError::EmptyGrid);
        }
        let total_nodes = az_count.saturating_mul(el_count);
        if total_nodes > MAX_GRID_NODES {
            return Err(BinauralHrtfSpecError::GridResolutionExceeded {
                nodes: total_nodes,
                max_nodes: MAX_GRID_NODES,
            });
        }
        let mut azimuth_axis_deg = Vec::with_capacity(az_count);
        for i in 0..az_count {
            let az = sanitize_f64(MIN_AZIMUTH_DEG + (i as f64) * az_step_deg);
            if az < MAX_AZIMUTH_DEG - BOUND_EPSILON {
                azimuth_axis_deg.push(az);
            }
        }
        let mut elevation_axis_deg = Vec::with_capacity(el_count);
        for j in 0..el_count {
            let el =
                sanitize_f64((MIN_ELEVATION_DEG + (j as f64) * el_step_deg).min(MAX_ELEVATION_DEG));
            if elevation_axis_deg
                .last()
                .is_none_or(|prev| el > *prev + BOUND_EPSILON)
            {
                elevation_axis_deg.push(el);
            }
        }
        if let Some(last) = elevation_axis_deg.last()
            && *last < MAX_ELEVATION_DEG - BOUND_EPSILON
        {
            elevation_axis_deg.push(MAX_ELEVATION_DEG);
        }
        let projected_nodes = azimuth_axis_deg
            .len()
            .saturating_mul(elevation_axis_deg.len());
        if projected_nodes > MAX_GRID_NODES {
            return Err(BinauralHrtfSpecError::GridResolutionExceeded {
                nodes: projected_nodes,
                max_nodes: MAX_GRID_NODES,
            });
        }
        let mut nodes = BTreeMap::new();
        for &az in &azimuth_axis_deg {
            for &el in &elevation_axis_deg {
                let dir = HrtfDirection::new(az, el)?;
                let itd_us = woodworth_itd_us(dir, &head_config)?;
                let ild_db = brown_duda_ild_db(dir, &head_config)?;
                let pinna_notch_hz = pinna_notch_n1_hz(el)?;
                let key = quantize_key(dir.azimuth_deg, dir.elevation_deg);
                let prev = nodes.insert(
                    key,
                    HrtfGridNode {
                        azimuth_deg: dir.azimuth_deg,
                        elevation_deg: dir.elevation_deg,
                        itd_us,
                        ild_db,
                        pinna_notch_hz,
                    },
                );
                if prev.is_some() {
                    return Err(BinauralHrtfSpecError::DuplicateGridNode {
                        azimuth_mdeg: key.0,
                        elevation_mdeg: key.1,
                    });
                }
            }
        }
        let grid = Self {
            azimuth_axis_deg,
            elevation_axis_deg,
            nodes,
            head_config,
            method,
        };
        grid.validate()?;
        Ok(grid)
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn validate(&self) -> Result<(), BinauralHrtfSpecError> {
        self.head_config.validate()?;
        if self.azimuth_axis_deg.is_empty()
            || self.elevation_axis_deg.is_empty()
            || self.nodes.is_empty()
        {
            return Err(BinauralHrtfSpecError::EmptyGrid);
        }
        let total = self
            .azimuth_axis_deg
            .len()
            .saturating_mul(self.elevation_axis_deg.len());
        if total > MAX_GRID_NODES {
            return Err(BinauralHrtfSpecError::GridResolutionExceeded {
                nodes: total,
                max_nodes: MAX_GRID_NODES,
            });
        }
        for pair in self.azimuth_axis_deg.windows(2) {
            ensure_finite(pair[0], "azimuth_axis_deg")?;
            ensure_finite(pair[1], "azimuth_axis_deg")?;
            if pair[1] <= pair[0] + BOUND_EPSILON {
                return Err(BinauralHrtfSpecError::NonMonotonicAxis { axis: "azimuth" });
            }
        }
        for pair in self.elevation_axis_deg.windows(2) {
            ensure_finite(pair[0], "elevation_axis_deg")?;
            ensure_finite(pair[1], "elevation_axis_deg")?;
            if pair[1] <= pair[0] + BOUND_EPSILON {
                return Err(BinauralHrtfSpecError::NonMonotonicAxis { axis: "elevation" });
            }
        }
        for &az in &self.azimuth_axis_deg {
            if az < MIN_AZIMUTH_DEG || az >= MAX_AZIMUTH_DEG {
                return Err(BinauralHrtfSpecError::OutOfRange {
                    field: "azimuth_axis_deg",
                    min: "-180.0",
                    max: "180.0",
                });
            }
        }
        for &el in &self.elevation_axis_deg {
            if !(MIN_ELEVATION_DEG..=MAX_ELEVATION_DEG).contains(&el) {
                return Err(BinauralHrtfSpecError::OutOfRange {
                    field: "elevation_axis_deg",
                    min: "-45.0",
                    max: "90.0",
                });
            }
        }
        let itd_limit = self.head_config.effective_itd_limit_us();
        for (&key, node) in &self.nodes {
            ensure_finite(node.itd_us, "node.itd_us")?;
            ensure_finite(node.ild_db, "node.ild_db")?;
            ensure_finite(node.pinna_notch_hz, "node.pinna_notch_hz")?;
            if node.itd_us.abs() > itd_limit + BOUND_EPSILON {
                return Err(BinauralHrtfSpecError::ItdBoundExceeded {
                    measured_us: node.itd_us.round() as i64,
                    max_allowed_us: itd_limit.round() as i64,
                });
            }
            if node.ild_db.abs() > self.head_config.max_ild_db + BOUND_EPSILON {
                return Err(BinauralHrtfSpecError::IldBoundExceeded {
                    measured_mdb: (node.ild_db * MILLIDB_SCALE).round() as i64,
                    max_allowed_mdb: (self.head_config.max_ild_db * MILLIDB_SCALE).round() as i64,
                });
            }
            if key != quantize_key(node.azimuth_deg, node.elevation_deg) {
                return Err(BinauralHrtfSpecError::MissingGridNode {
                    azimuth_mdeg: key.0,
                    elevation_mdeg: key.1,
                });
            }
        }
        Ok(())
    }

    pub fn compute_bilinear_weights(
        &self,
        direction: HrtfDirection,
    ) -> Result<BilinearCellWeights, BinauralHrtfSpecError> {
        if self.azimuth_axis_deg.is_empty() || self.elevation_axis_deg.is_empty() {
            return Err(BinauralHrtfSpecError::EmptyGrid);
        }
        let (az_lo, az_hi, tx) =
            locate_azimuth_bracket(&self.azimuth_axis_deg, direction.azimuth_deg);
        let (el_lo, el_hi, ty) =
            locate_elevation_bracket(&self.elevation_axis_deg, direction.elevation_deg);
        let (w00, w10, w01, w11) = match self.method {
            HrtfInterpolationMethod::NearestNeighbor => {
                let near_az_hi = tx >= 0.5;
                let near_el_hi = ty >= 0.5;
                match (near_az_hi, near_el_hi) {
                    (false, false) => (1.0, 0.0, 0.0, 0.0),
                    (true, false) => (0.0, 1.0, 0.0, 0.0),
                    (false, true) => (0.0, 0.0, 1.0, 0.0),
                    (true, true) => (0.0, 0.0, 0.0, 1.0),
                }
            }
            HrtfInterpolationMethod::Bilinear | HrtfInterpolationMethod::SphericalBarycentric => {
                let w00 = (1.0 - tx) * (1.0 - ty);
                let w10 = tx * (1.0 - ty);
                let w01 = (1.0 - tx) * ty;
                let w11 = tx * ty;
                (
                    sanitize_f64(w00),
                    sanitize_f64(w10),
                    sanitize_f64(w01),
                    sanitize_f64(w11),
                )
            }
        };
        let weights = BilinearCellWeights {
            az_low_idx: az_lo,
            az_high_idx: az_hi,
            el_low_idx: el_lo,
            el_high_idx: el_hi,
            w00,
            w10,
            w01,
            w11,
        };
        if (weights.sum() - 1.0).abs() > 1e-6 {
            return Err(BinauralHrtfSpecError::InvalidWeightSum);
        }
        Ok(weights)
    }

    pub fn interpolate_cues(
        &self,
        direction: HrtfDirection,
        distance_cue: BinauralDistanceCue,
    ) -> Result<HrtfCues, BinauralHrtfSpecError> {
        let w = self.compute_bilinear_weights(direction)?;
        let n00 = self.fetch_node(w.az_low_idx, w.el_low_idx)?;
        let n10 = self.fetch_node(w.az_high_idx, w.el_low_idx)?;
        let n01 = self.fetch_node(w.az_low_idx, w.el_high_idx)?;
        let n11 = self.fetch_node(w.az_high_idx, w.el_high_idx)?;
        let itd_us = sanitize_f64(
            w.w00 * n00.itd_us + w.w10 * n10.itd_us + w.w01 * n01.itd_us + w.w11 * n11.itd_us,
        );
        let ild_db = sanitize_f64(
            w.w00 * n00.ild_db + w.w10 * n10.ild_db + w.w01 * n01.ild_db + w.w11 * n11.ild_db,
        );
        let pinna_notch_hz = sanitize_f64(
            w.w00 * n00.pinna_notch_hz
                + w.w10 * n10.pinna_notch_hz
                + w.w01 * n01.pinna_notch_hz
                + w.w11 * n11.pinna_notch_hz,
        );
        let itd_samples =
            sanitize_f64(itd_us / MICROS_PER_SECOND * self.head_config.sample_rate_hz as f64);
        let cues = HrtfCues {
            itd_us,
            itd_samples,
            ild_db,
            pinna_notch_hz,
            distance_cue,
            early_reflection_send: distance_cue.early_reflection_send(),
        };
        cues.validate_bounds(&self.head_config)?;
        Ok(cues)
    }

    pub fn deterministic_fingerprint(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv1a_update_u64(hash, self.azimuth_axis_deg.len() as u64);
        hash = fnv1a_update_u64(hash, self.elevation_axis_deg.len() as u64);
        hash = fnv1a_update_u64(hash, u64::from(self.head_config.sample_rate_hz));
        hash = fnv1a_update_u64(hash, u64::from(self.head_config.lagrange_order));
        hash = fnv1a_update_u64(hash, sanitize_f64(self.head_config.head_radius_m).to_bits());
        hash = fnv1a_update_u64(
            hash,
            sanitize_f64(self.head_config.speed_of_sound_mps).to_bits(),
        );
        for (&(az_k, el_k), node) in &self.nodes {
            hash = fnv1a_update_u64(hash, az_k as u32 as u64);
            hash = fnv1a_update_u64(hash, el_k as u32 as u64);
            hash = fnv1a_update_u64(hash, sanitize_f64(node.itd_us).to_bits());
            hash = fnv1a_update_u64(hash, sanitize_f64(node.ild_db).to_bits());
            hash = fnv1a_update_u64(hash, sanitize_f64(node.pinna_notch_hz).to_bits());
        }
        hash
    }

    fn fetch_node(
        &self,
        az_idx: usize,
        el_idx: usize,
    ) -> Result<&HrtfGridNode, BinauralHrtfSpecError> {
        let az = self
            .azimuth_axis_deg
            .get(az_idx)
            .copied()
            .ok_or(BinauralHrtfSpecError::EmptyGrid)?;
        let el = self
            .elevation_axis_deg
            .get(el_idx)
            .copied()
            .ok_or(BinauralHrtfSpecError::EmptyGrid)?;
        let key = quantize_key(az, el);
        self.nodes
            .get(&key)
            .ok_or(BinauralHrtfSpecError::MissingGridNode {
                azimuth_mdeg: key.0,
                elevation_mdeg: key.1,
            })
    }
}

pub fn woodworth_itd_seconds(
    direction: HrtfDirection,
    config: &HrtfHeadModelConfig,
) -> Result<f64, BinauralHrtfSpecError> {
    config.validate()?;
    let theta = direction.lateral_angle_rad();
    let abs_theta = theta.abs().min(FRAC_PI_2);
    let itd_mag = config.head_radius_m * (abs_theta + abs_theta.sin()) / config.speed_of_sound_mps;
    let signed = if theta >= 0.0 { itd_mag } else { -itd_mag };
    let limit = config.effective_itd_limit_us() / MICROS_PER_SECOND;
    Ok(sanitize_f64(signed.clamp(-limit, limit)))
}

pub fn woodworth_itd_us(
    direction: HrtfDirection,
    config: &HrtfHeadModelConfig,
) -> Result<f64, BinauralHrtfSpecError> {
    let sec = woodworth_itd_seconds(direction, config)?;
    Ok(sanitize_f64(sec * MICROS_PER_SECOND))
}

pub fn brown_duda_ild_db(
    direction: HrtfDirection,
    config: &HrtfHeadModelConfig,
) -> Result<f64, BinauralHrtfSpecError> {
    config.validate()?;
    let theta = direction.lateral_angle_rad();
    let raw_db = ILD_MAX_HEAD_SHADOW_DB * theta.sin() * (PI / 2.0).sin();
    let ceiling = config.max_ild_db;
    Ok(sanitize_f64(raw_db.clamp(-ceiling, ceiling)))
}

pub fn pinna_notch_n1_hz(elevation_deg: f64) -> Result<f64, BinauralHrtfSpecError> {
    ensure_finite(elevation_deg, "elevation_deg")?;
    if !(MIN_ELEVATION_DEG..=MAX_ELEVATION_DEG).contains(&elevation_deg) {
        return Err(BinauralHrtfSpecError::OutOfRange {
            field: "elevation_deg",
            min: "-45.0",
            max: "90.0",
        });
    }
    let hz = (PINNA_BASE_NOTCH_HZ + elevation_deg * PINNA_ELEVATION_SLOPE_HZ_PER_DEG)
        .clamp(PINNA_MIN_NOTCH_HZ, PINNA_MAX_NOTCH_HZ);
    Ok(sanitize_f64(hz))
}

pub fn normalize_azimuth_deg(azimuth_deg: f64) -> Result<f64, BinauralHrtfSpecError> {
    ensure_finite(azimuth_deg, "azimuth_deg")?;
    let mut wrapped =
        (azimuth_deg - MIN_AZIMUTH_DEG).rem_euclid(AZIMUTH_SPAN_DEG) + MIN_AZIMUTH_DEG;
    if wrapped >= MAX_AZIMUTH_DEG - BOUND_EPSILON {
        wrapped = MIN_AZIMUTH_DEG;
    }
    Ok(sanitize_f64(wrapped))
}

pub fn sanitize_f64(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < SUBNORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

fn ensure_finite(value: f64, field: &'static str) -> Result<(), BinauralHrtfSpecError> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(BinauralHrtfSpecError::NonFiniteValue { field })
    }
}

fn quantize_key(azimuth_deg: f64, elevation_deg: f64) -> (i32, i32) {
    let az = (sanitize_f64(azimuth_deg) * MILLIDEG_SCALE).round() as i32;
    let el = (sanitize_f64(elevation_deg) * MILLIDEG_SCALE).round() as i32;
    (az, el)
}

fn locate_azimuth_bracket(axis: &[f64], target_deg: f64) -> (usize, usize, f64) {
    let len = axis.len();
    if len == 1 {
        return (0, 0, 0.0);
    }
    for i in 0..len - 1 {
        let lo = axis[i];
        let hi = axis[i + 1];
        if target_deg >= lo && target_deg <= hi {
            let span = hi - lo;
            let t = if span > BOUND_EPSILON {
                ((target_deg - lo) / span).clamp(0.0, 1.0)
            } else {
                0.0
            };
            return (i, i + 1, sanitize_f64(t));
        }
    }
    let last = axis[len - 1];
    let first_wrapped = axis[0] + AZIMUTH_SPAN_DEG;
    let target_wrapped = if target_deg < axis[0] {
        target_deg + AZIMUTH_SPAN_DEG
    } else {
        target_deg
    };
    let span = first_wrapped - last;
    let t = if span > BOUND_EPSILON {
        ((target_wrapped - last) / span).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (len - 1, 0, sanitize_f64(t))
}

fn locate_elevation_bracket(axis: &[f64], target_deg: f64) -> (usize, usize, f64) {
    let len = axis.len();
    if len == 1 || target_deg <= axis[0] {
        return (0, 0, 0.0);
    }
    if target_deg >= axis[len - 1] {
        return (len - 1, len - 1, 0.0);
    }
    for i in 0..len - 1 {
        let lo = axis[i];
        let hi = axis[i + 1];
        if target_deg >= lo && target_deg <= hi {
            let span = hi - lo;
            let t = if span > BOUND_EPSILON {
                ((target_deg - lo) / span).clamp(0.0, 1.0)
            } else {
                0.0
            };
            return (i, i + 1, sanitize_f64(t));
        }
    }
    (len - 1, len - 1, 0.0)
}

fn fnv1a_update_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}
