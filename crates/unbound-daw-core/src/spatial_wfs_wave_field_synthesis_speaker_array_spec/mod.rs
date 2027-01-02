use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::PI;
use std::fmt;

const DEFAULT_SPEED_OF_SOUND_MPS: f64 = 343.0;
const MIN_SPEED_OF_SOUND_MPS: f64 = 250.0;
const MAX_SPEED_OF_SOUND_MPS: f64 = 450.0;
const MIN_SAMPLE_RATE_HZ: f64 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384000.0;
const MIN_DISTANCE_EPSILON_M: f64 = 1e-4;
const MIN_FOCUSED_DISTANCE_M: f64 = 0.05;
const DEFAULT_REF_DISTANCE_M: f64 = 2.0;
const DEFAULT_AIR_DENSITY_KG_M3: f64 = 1.2041;
const DEFAULT_MAX_SPL_DB: f64 = 108.0;
const MIN_GAIN_DB: f64 = -144.0;
const MAX_GAIN_DB: f64 = 36.0;
const MAX_ELEMENT_COUNT: usize = 512;
const MIN_LINEAR_ELEMENTS: usize = 2;
const MIN_CIRCULAR_ELEMENTS: usize = 4;
const DEFAULT_MAX_DELAY_MS: f64 = 250.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WfsErrorKind {
    InvalidParameter,
    InvalidArrayConfig,
    InvalidSourceConfig,
    InvalidSampleRate,
    InvalidSpeedOfSound,
    InvalidWindowConfig,
    ElementIndexOutOfBounds,
    AliasingBudgetExceeded,
    FocusedDistanceTooClose,
    NumericOverflow,
    EmptyCollection,
    InconsistentState,
}

impl fmt::Display for WfsErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::InvalidParameter => "参数无效",
            Self::InvalidArrayConfig => "阵列配置非法",
            Self::InvalidSourceConfig => "声源配置非法",
            Self::InvalidSampleRate => "采样率非法",
            Self::InvalidSpeedOfSound => "声速参数非法",
            Self::InvalidWindowConfig => "渐隐窗参数非法",
            Self::ElementIndexOutOfBounds => "扬声器索引越界",
            Self::AliasingBudgetExceeded => "空间混叠频率超出预算",
            Self::FocusedDistanceTooClose => "聚焦声源距离过近",
            Self::NumericOverflow => "数值计算异常或溢出",
            Self::EmptyCollection => "集合为空",
            Self::InconsistentState => "内部状态不一致",
        };
        f.write_str(label)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WfsSpecError {
    pub kind: WfsErrorKind,
    pub field: String,
    pub message: String,
}

impl WfsSpecError {
    pub fn new(kind: WfsErrorKind, field: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            kind,
            field: field.into(),
            message: message.into(),
        }
    }

    pub fn invalid_param(field: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(WfsErrorKind::InvalidParameter, field, message)
    }

    pub fn invalid_array(field: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(WfsErrorKind::InvalidArrayConfig, field, message)
    }

    pub fn invalid_source(field: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(WfsErrorKind::InvalidSourceConfig, field, message)
    }

    pub fn invalid_window(field: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(WfsErrorKind::InvalidWindowConfig, field, message)
    }

    pub fn empty(field: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(WfsErrorKind::EmptyCollection, field, message)
    }

    pub fn numeric(field: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(WfsErrorKind::NumericOverflow, field, message)
    }
}

impl fmt::Display for WfsSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}: {}", self.kind, self.field, self.message)
    }
}

impl Error for WfsSpecError {}

pub type WfsResult<T> = Result<T, WfsSpecError>;

fn ensure_finite(value: f64, field: &str) -> WfsResult<f64> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(WfsSpecError::numeric(
            field,
            "数值必须为有限浮点数，不能为无穷或 NaN",
        ))
    }
}

fn ensure_positive_finite(value: f64, field: &str) -> WfsResult<f64> {
    let checked = ensure_finite(value, field)?;
    if checked > 0.0 {
        Ok(checked)
    } else {
        Err(WfsSpecError::invalid_param(field, "参数必须严格大于零"))
    }
}

fn ensure_non_negative_finite(value: f64, field: &str) -> WfsResult<f64> {
    let checked = ensure_finite(value, field)?;
    if checked >= 0.0 {
        Ok(checked)
    } else {
        Err(WfsSpecError::invalid_param(field, "参数不能为负数"))
    }
}

fn clamp_f64(value: f64, min_val: f64, max_val: f64) -> f64 {
    if value < min_val {
        min_val
    } else if value > max_val {
        max_val
    } else {
        value
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    if db <= MIN_GAIN_DB {
        0.0
    } else {
        10.0_f64.powf(db / 20.0)
    }
}

pub fn linear_to_db(linear: f64) -> f64 {
    if linear <= 0.0 || !linear.is_finite() {
        MIN_GAIN_DB
    } else {
        let db = 20.0 * linear.log10();
        if db < MIN_GAIN_DB { MIN_GAIN_DB } else { db }
    }
}

pub fn deg_to_rad(deg: f64) -> f64 {
    deg * PI / 180.0
}

pub fn rad_to_deg(rad: f64) -> f64 {
    rad * 180.0 / PI
}

pub fn wrap_angle_rad(angle_rad: f64) -> f64 {
    let two_pi = 2.0 * PI;
    let mut wrapped = angle_rad % two_pi;
    if wrapped <= -PI {
        wrapped += two_pi;
    } else if wrapped > PI {
        wrapped -= two_pi;
    }
    wrapped
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec2 {
    pub x: f64,
    pub y: f64,
}

impl Vec2 {
    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    pub fn zero() -> Self {
        Self { x: 0.0, y: 0.0 }
    }

    pub fn from_polar(radius: f64, angle_rad: f64) -> Self {
        Self {
            x: radius * angle_rad.cos(),
            y: radius * angle_rad.sin(),
        }
    }

    pub fn validate(self, field: &str) -> WfsResult<Self> {
        ensure_finite(self.x, field)?;
        ensure_finite(self.y, field)?;
        Ok(self)
    }

    pub fn add(self, other: Self) -> Self {
        Self {
            x: self.x + other.x,
            y: self.y + other.y,
        }
    }

    pub fn sub(self, other: Self) -> Self {
        Self {
            x: self.x - other.x,
            y: self.y - other.y,
        }
    }

    pub fn scale(self, factor: f64) -> Self {
        Self {
            x: self.x * factor,
            y: self.y * factor,
        }
    }

    pub fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y
    }

    pub fn cross(self, other: Self) -> f64 {
        self.x * other.y - self.y * other.x
    }

    pub fn norm_sq(self) -> f64 {
        self.x * self.x + self.y * self.y
    }

    pub fn norm(self) -> f64 {
        self.norm_sq().sqrt()
    }

    pub fn distance_to(self, other: Self) -> f64 {
        self.sub(other).norm()
    }

    pub fn normalize(self) -> WfsResult<Self> {
        let len = self.norm();
        if !len.is_finite() || len <= MIN_DISTANCE_EPSILON_M {
            return Err(WfsSpecError::invalid_param(
                "vector",
                "向量长度过小或非有限，无法归一化",
            ));
        }
        Ok(self.scale(1.0 / len))
    }

    pub fn angle_rad(self) -> f64 {
        self.y.atan2(self.x)
    }

    pub fn rotate(self, angle_rad: f64) -> Self {
        let c = angle_rad.cos();
        let s = angle_rad.sin();
        Self {
            x: self.x * c - self.y * s,
            y: self.x * s + self.y * c,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AcousticMediumConfig {
    pub temperature_c: f64,
    pub relative_humidity_pct: f64,
    pub pressure_kpa: f64,
    pub speed_of_sound_mps: f64,
    pub reference_density_kg_m3: f64,
}

impl AcousticMediumConfig {
    pub fn standard_room() -> Self {
        Self {
            temperature_c: 20.0,
            relative_humidity_pct: 50.0,
            pressure_kpa: 101.325,
            speed_of_sound_mps: DEFAULT_SPEED_OF_SOUND_MPS,
            reference_density_kg_m3: DEFAULT_AIR_DENSITY_KG_M3,
        }
    }

    pub fn from_environment(
        temperature_c: f64,
        relative_humidity_pct: f64,
        pressure_kpa: f64,
    ) -> WfsResult<Self> {
        let speed = Self::compute_speed_of_sound(temperature_c, relative_humidity_pct)?;
        let temp_k = temperature_c + 273.15;
        let density = (pressure_kpa * 1000.0) / (287.05 * temp_k);
        let cfg = Self {
            temperature_c,
            relative_humidity_pct,
            pressure_kpa,
            speed_of_sound_mps: speed,
            reference_density_kg_m3: density,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn compute_speed_of_sound(
        temperature_c: f64,
        relative_humidity_pct: f64,
    ) -> WfsResult<f64> {
        ensure_finite(temperature_c, "medium.temperature_c")?;
        ensure_finite(relative_humidity_pct, "medium.relative_humidity_pct")?;
        if !(-40.0..=60.0).contains(&temperature_c) {
            return Err(WfsSpecError::invalid_param(
                "medium.temperature_c",
                "环境温度必须在 -40 到 60 摄氏度之间",
            ));
        }
        if !(0.0..=100.0).contains(&relative_humidity_pct) {
            return Err(WfsSpecError::invalid_param(
                "medium.relative_humidity_pct",
                "相对湿度必须在 0 到 100 百分比之间",
            ));
        }
        let dry_speed = 331.3 * (1.0 + temperature_c / 273.15).sqrt();
        let humidity_correction = 0.0124 * relative_humidity_pct * (temperature_c / 20.0).max(0.2);
        let speed = dry_speed + humidity_correction;
        if !(MIN_SPEED_OF_SOUND_MPS..=MAX_SPEED_OF_SOUND_MPS).contains(&speed) {
            return Err(WfsSpecError::new(
                WfsErrorKind::InvalidSpeedOfSound,
                "medium.speed_of_sound_mps",
                "计算得到的声速超出合理物理范围",
            ));
        }
        Ok(speed)
    }

    pub fn validate(&self) -> WfsResult<()> {
        ensure_finite(self.temperature_c, "medium.temperature_c")?;
        ensure_finite(self.relative_humidity_pct, "medium.relative_humidity_pct")?;
        ensure_positive_finite(self.pressure_kpa, "medium.pressure_kpa")?;
        ensure_positive_finite(
            self.reference_density_kg_m3,
            "medium.reference_density_kg_m3",
        )?;
        let c = ensure_finite(self.speed_of_sound_mps, "medium.speed_of_sound_mps")?;
        if !(MIN_SPEED_OF_SOUND_MPS..=MAX_SPEED_OF_SOUND_MPS).contains(&c) {
            return Err(WfsSpecError::new(
                WfsErrorKind::InvalidSpeedOfSound,
                "medium.speed_of_sound_mps",
                "声速必须在 250.0 到 450.0 米每秒之间",
            ));
        }
        if !(0.0..=100.0).contains(&self.relative_humidity_pct) {
            return Err(WfsSpecError::invalid_param(
                "medium.relative_humidity_pct",
                "相对湿度必须在 0 到 100 百分比之间",
            ));
        }
        Ok(())
    }

    pub fn wavelength_m(&self, frequency_hz: f64) -> WfsResult<f64> {
        let f = ensure_positive_finite(frequency_hz, "frequency_hz")?;
        Ok(self.speed_of_sound_mps / f)
    }

    pub fn wavenumber_rad_m(&self, frequency_hz: f64) -> WfsResult<f64> {
        let f = ensure_positive_finite(frequency_hz, "frequency_hz")?;
        Ok(2.0 * PI * f / self.speed_of_sound_mps)
    }

    pub fn acoustic_impedance(&self) -> f64 {
        self.reference_density_kg_m3 * self.speed_of_sound_mps
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ArrayTopologyKind {
    Linear,
    Circular,
    ArcSegment,
}

impl ArrayTopologyKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性阵列",
            Self::Circular => "环形闭环阵列",
            Self::ArcSegment => "圆弧开环阵列",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DirectivityModel {
    Omnidirectional,
    Cardioid,
    Supercardioid,
    Subcardioid,
    Dipole,
    BaffleHalfSpace,
}

impl DirectivityModel {
    pub fn evaluate(self, cos_theta: f64) -> f64 {
        let c = clamp_f64(cos_theta, -1.0, 1.0);
        match self {
            Self::Omnidirectional => 1.0,
            Self::Cardioid => (0.5 + 0.5 * c).max(0.0),
            Self::Supercardioid => (0.37 + 0.63 * c).abs(),
            Self::Subcardioid => (0.7 + 0.3 * c).max(0.0),
            Self::Dipole => c.abs(),
            Self::BaffleHalfSpace => {
                if c > 0.0 {
                    c
                } else {
                    0.0
                }
            }
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Omnidirectional => "全向",
            Self::Cardioid => "心形",
            Self::Supercardioid => "超心形",
            Self::Subcardioid => "宽心形",
            Self::Dipole => "偶极",
            Self::BaffleHalfSpace => "半空间障板",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerElement {
    pub id: String,
    pub index: usize,
    pub position: Vec2,
    pub normal: Vec2,
    pub spacing_left_m: f64,
    pub spacing_right_m: f64,
    pub effective_spacing_m: f64,
    pub directivity: DirectivityModel,
    pub max_spl_db: f64,
    pub gain_trim_db: f64,
    pub polarity_inverted: bool,
    pub active: bool,
}

impl SpeakerElement {
    pub fn validate(&self) -> WfsResult<()> {
        if self.id.trim().is_empty() {
            return Err(WfsSpecError::invalid_array(
                "element.id",
                "扬声器标识不能为空",
            ));
        }
        self.position.validate("element.position")?;
        let n = self.normal.validate("element.normal")?;
        if (n.norm() - 1.0).abs() > 1e-3 {
            return Err(WfsSpecError::invalid_array(
                "element.normal",
                "扬声器法向量必须为单位向量",
            ));
        }
        ensure_positive_finite(self.spacing_left_m, "element.spacing_left_m")?;
        ensure_positive_finite(self.spacing_right_m, "element.spacing_right_m")?;
        ensure_positive_finite(self.effective_spacing_m, "element.effective_spacing_m")?;
        let spl = ensure_finite(self.max_spl_db, "element.max_spl_db")?;
        if !(40.0..=160.0).contains(&spl) {
            return Err(WfsSpecError::invalid_array(
                "element.max_spl_db",
                "最大声压级必须在 40 到 160 dB 之间",
            ));
        }
        let trim = ensure_finite(self.gain_trim_db, "element.gain_trim_db")?;
        if !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&trim) {
            return Err(WfsSpecError::invalid_array(
                "element.gain_trim_db",
                "单元增益微调超出允许范围",
            ));
        }
        Ok(())
    }

    pub fn linear_trim(&self) -> f64 {
        let base = db_to_linear(self.gain_trim_db);
        if self.polarity_inverted { -base } else { base }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinearArrayConfig {
    pub name: String,
    pub element_count: usize,
    pub element_spacing_m: f64,
    pub center: Vec2,
    pub normal_azimuth_rad: f64,
    pub listener_reference_distance_m: f64,
    pub directivity: DirectivityModel,
    pub default_max_spl_db: f64,
}

impl LinearArrayConfig {
    pub fn standard_16ch() -> Self {
        Self {
            name: "标准16单元线性阵列".to_string(),
            element_count: 16,
            element_spacing_m: 0.15,
            center: Vec2::zero(),
            normal_azimuth_rad: PI * 0.5,
            listener_reference_distance_m: DEFAULT_REF_DISTANCE_M,
            directivity: DirectivityModel::Cardioid,
            default_max_spl_db: DEFAULT_MAX_SPL_DB,
        }
    }

    pub fn total_length_m(&self) -> f64 {
        if self.element_count <= 1 {
            0.0
        } else {
            (self.element_count - 1) as f64 * self.element_spacing_m
        }
    }

    pub fn validate(&self) -> WfsResult<()> {
        if self.name.trim().is_empty() {
            return Err(WfsSpecError::invalid_array(
                "linear.name",
                "线性阵列名称不能为空",
            ));
        }
        if self.element_count < MIN_LINEAR_ELEMENTS || self.element_count > MAX_ELEMENT_COUNT {
            return Err(WfsSpecError::invalid_array(
                "linear.element_count",
                "线性阵列单元数量必须在 2 到 512 之间",
            ));
        }
        let spacing = ensure_positive_finite(self.element_spacing_m, "linear.element_spacing_m")?;
        if !(0.01..=5.0).contains(&spacing) {
            return Err(WfsSpecError::invalid_array(
                "linear.element_spacing_m",
                "扬声器间距必须在 0.01 到 5.0 米之间",
            ));
        }
        self.center.validate("linear.center")?;
        ensure_finite(self.normal_azimuth_rad, "linear.normal_azimuth_rad")?;
        ensure_positive_finite(
            self.listener_reference_distance_m,
            "linear.listener_reference_distance_m",
        )?;
        ensure_finite(self.default_max_spl_db, "linear.default_max_spl_db")?;
        Ok(())
    }

    pub fn build_elements(&self) -> WfsResult<Vec<SpeakerElement>> {
        self.validate()?;
        let normal = Vec2::from_polar(1.0, self.normal_azimuth_rad);
        let tangent = Vec2::new(normal.y, -normal.x);
        let half_len = self.total_length_m() * 0.5;
        let mut elements = Vec::with_capacity(self.element_count);
        for idx in 0..self.element_count {
            let offset = -half_len + idx as f64 * self.element_spacing_m;
            elements.push(SpeakerElement {
                id: format!("L{:03}", idx + 1),
                index: idx,
                position: self.center.add(tangent.scale(offset)),
                normal,
                spacing_left_m: self.element_spacing_m,
                spacing_right_m: self.element_spacing_m,
                effective_spacing_m: self.element_spacing_m,
                directivity: self.directivity,
                max_spl_db: self.default_max_spl_db,
                gain_trim_db: 0.0,
                polarity_inverted: false,
                active: true,
            });
        }
        Ok(elements)
    }

    pub fn build_spec(&self, medium: AcousticMediumConfig) -> WfsResult<SpeakerArraySpec> {
        medium.validate()?;
        let elements = self.build_elements()?;
        let normal = Vec2::from_polar(1.0, self.normal_azimuth_rad);
        let spec = SpeakerArraySpec {
            name: self.name.clone(),
            topology: ArrayTopologyKind::Linear,
            elements,
            reference_point: self
                .center
                .add(normal.scale(self.listener_reference_distance_m)),
            medium,
        };
        spec.validate()?;
        Ok(spec)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CircularArrayConfig {
    pub name: String,
    pub element_count: usize,
    pub radius_m: f64,
    pub center: Vec2,
    pub start_angle_rad: f64,
    pub arc_span_rad: f64,
    pub inward_facing: bool,
    pub directivity: DirectivityModel,
    pub default_max_spl_db: f64,
}

impl CircularArrayConfig {
    pub fn standard_32ch_ring(radius_m: f64) -> Self {
        Self {
            name: "标准32单元环形阵列".to_string(),
            element_count: 32,
            radius_m,
            center: Vec2::zero(),
            start_angle_rad: 0.0,
            arc_span_rad: 2.0 * PI,
            inward_facing: true,
            directivity: DirectivityModel::Cardioid,
            default_max_spl_db: DEFAULT_MAX_SPL_DB,
        }
    }

    pub fn is_closed_ring(&self) -> bool {
        (self.arc_span_rad - 2.0 * PI).abs() < 1e-4
    }

    pub fn angle_step_rad(&self) -> f64 {
        if self.is_closed_ring() {
            self.arc_span_rad / self.element_count as f64
        } else {
            self.arc_span_rad / (self.element_count - 1) as f64
        }
    }

    pub fn arc_spacing_m(&self) -> f64 {
        self.radius_m * self.angle_step_rad().abs()
    }

    pub fn chord_spacing_m(&self) -> f64 {
        2.0 * self.radius_m * (self.angle_step_rad().abs() * 0.5).sin()
    }

    pub fn validate(&self) -> WfsResult<()> {
        if self.name.trim().is_empty() {
            return Err(WfsSpecError::invalid_array(
                "circular.name",
                "环形阵列名称不能为空",
            ));
        }
        if self.element_count < MIN_CIRCULAR_ELEMENTS || self.element_count > MAX_ELEMENT_COUNT {
            return Err(WfsSpecError::invalid_array(
                "circular.element_count",
                "环形阵列单元数量必须在 4 到 512 之间",
            ));
        }
        let r = ensure_positive_finite(self.radius_m, "circular.radius_m")?;
        if !(0.2..=50.0).contains(&r) {
            return Err(WfsSpecError::invalid_array(
                "circular.radius_m",
                "环形阵列半径必须在 0.2 到 50.0 米之间",
            ));
        }
        self.center.validate("circular.center")?;
        ensure_finite(self.start_angle_rad, "circular.start_angle_rad")?;
        let span = ensure_positive_finite(self.arc_span_rad, "circular.arc_span_rad")?;
        if span > 2.0 * PI + 1e-4 {
            return Err(WfsSpecError::invalid_array(
                "circular.arc_span_rad",
                "圆弧张角不能超过 2π 弧度",
            ));
        }
        ensure_finite(self.default_max_spl_db, "circular.default_max_spl_db")?;
        Ok(())
    }

    pub fn build_elements(&self) -> WfsResult<Vec<SpeakerElement>> {
        self.validate()?;
        let step = self.angle_step_rad();
        let chord = self.chord_spacing_m().max(MIN_DISTANCE_EPSILON_M);
        let mut elements = Vec::with_capacity(self.element_count);
        for idx in 0..self.element_count {
            let angle = self.start_angle_rad + idx as f64 * step;
            let radial = Vec2::from_polar(1.0, angle);
            let normal = if self.inward_facing {
                radial.scale(-1.0)
            } else {
                radial
            };
            elements.push(SpeakerElement {
                id: format!("C{:03}", idx + 1),
                index: idx,
                position: self.center.add(radial.scale(self.radius_m)),
                normal,
                spacing_left_m: chord,
                spacing_right_m: chord,
                effective_spacing_m: chord,
                directivity: self.directivity,
                max_spl_db: self.default_max_spl_db,
                gain_trim_db: 0.0,
                polarity_inverted: false,
                active: true,
            });
        }
        Ok(elements)
    }

    pub fn build_spec(&self, medium: AcousticMediumConfig) -> WfsResult<SpeakerArraySpec> {
        medium.validate()?;
        let elements = self.build_elements()?;
        let topology = if self.is_closed_ring() {
            ArrayTopologyKind::Circular
        } else {
            ArrayTopologyKind::ArcSegment
        };
        let spec = SpeakerArraySpec {
            name: self.name.clone(),
            topology,
            elements,
            reference_point: self.center,
            medium,
        };
        spec.validate()?;
        Ok(spec)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerArraySpec {
    pub name: String,
    pub topology: ArrayTopologyKind,
    pub elements: Vec<SpeakerElement>,
    pub reference_point: Vec2,
    pub medium: AcousticMediumConfig,
}

impl SpeakerArraySpec {
    pub fn validate(&self) -> WfsResult<()> {
        if self.name.trim().is_empty() {
            return Err(WfsSpecError::invalid_array(
                "array.name",
                "阵列名称不能为空",
            ));
        }
        if self.elements.is_empty() {
            return Err(WfsSpecError::empty(
                "array.elements",
                "阵列中至少需要包含一个扬声器",
            ));
        }
        self.reference_point.validate("array.reference_point")?;
        self.medium.validate()?;
        let mut seen_ids = BTreeSet::new();
        for (expected_idx, elem) in self.elements.iter().enumerate() {
            elem.validate()?;
            if elem.index != expected_idx {
                return Err(WfsSpecError::new(
                    WfsErrorKind::InconsistentState,
                    "array.elements",
                    "扬声器索引序列必须从 0 开始且连续",
                ));
            }
            if !seen_ids.insert(elem.id.as_str()) {
                return Err(WfsSpecError::invalid_array(
                    "array.elements.id",
                    "阵列中存在重复的扬声器标识",
                ));
            }
        }
        Ok(())
    }

    pub fn element_count(&self) -> usize {
        self.elements.len()
    }

    pub fn active_element_count(&self) -> usize {
        self.elements.iter().filter(|e| e.active).count()
    }

    pub fn element_by_id(&self, id: &str) -> Option<&SpeakerElement> {
        self.elements.iter().find(|e| e.id == id)
    }

    pub fn min_spacing_m(&self) -> f64 {
        let mut min_val = f64::INFINITY;
        for elem in &self.elements {
            if elem.effective_spacing_m < min_val {
                min_val = elem.effective_spacing_m;
            }
        }
        if min_val.is_finite() { min_val } else { 0.0 }
    }

    pub fn max_spacing_m(&self) -> f64 {
        let mut max_val = 0.0_f64;
        for elem in &self.elements {
            if elem.effective_spacing_m > max_val {
                max_val = elem.effective_spacing_m;
            }
        }
        max_val
    }

    pub fn mean_spacing_m(&self) -> f64 {
        if self.elements.is_empty() {
            return 0.0;
        }
        let sum: f64 = self.elements.iter().map(|e| e.effective_spacing_m).sum();
        sum / self.elements.len() as f64
    }

    pub fn total_aperture_m(&self) -> f64 {
        if self.elements.len() < 2 {
            return 0.0;
        }
        match self.topology {
            ArrayTopologyKind::Linear => self.elements[0]
                .position
                .distance_to(self.elements[self.elements.len() - 1].position),
            ArrayTopologyKind::Circular | ArrayTopologyKind::ArcSegment => {
                self.elements.iter().map(|e| e.effective_spacing_m).sum()
            }
        }
    }

    pub fn spacing_histogram(&self, bucket_width_m: f64) -> WfsResult<BTreeMap<String, usize>> {
        let bw = ensure_positive_finite(bucket_width_m, "bucket_width_m")?;
        let mut map = BTreeMap::new();
        for elem in &self.elements {
            let bucket = (elem.effective_spacing_m / bw).floor() * bw;
            let key = format!("{:.3}-{:.3}m", bucket, bucket + bw);
            let entry = map.entry(key).or_insert(0);
            *entry += 1;
        }
        Ok(map)
    }

    pub fn summary_map(&self) -> BTreeMap<String, f64> {
        let mut map = BTreeMap::new();
        map.insert("element_count".to_string(), self.element_count() as f64);
        map.insert(
            "active_element_count".to_string(),
            self.active_element_count() as f64,
        );
        map.insert("min_spacing_m".to_string(), self.min_spacing_m());
        map.insert("max_spacing_m".to_string(), self.max_spacing_m());
        map.insert("mean_spacing_m".to_string(), self.mean_spacing_m());
        map.insert("total_aperture_m".to_string(), self.total_aperture_m());
        map.insert(
            "speed_of_sound_mps".to_string(),
            self.medium.speed_of_sound_mps,
        );
        map
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SourceFocusMode {
    NonFocusedPoint,
    PlaneWave,
    FocusedPoint,
}

impl SourceFocusMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NonFocusedPoint => "非聚焦虚拟点声源",
            Self::PlaneWave => "虚拟平面波",
            Self::FocusedPoint => "聚焦点声源",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VirtualSourceSpec {
    pub id: String,
    pub label: String,
    pub position: Vec2,
    pub direction: Vec2,
    pub focus_mode: SourceFocusMode,
    pub level_db: f64,
    pub reference_distance_m: f64,
    pub max_frequency_hz: f64,
    pub mute: bool,
    pub solo: bool,
}

impl VirtualSourceSpec {
    pub fn non_focused_point(id: impl Into<String>, position: Vec2, level_db: f64) -> Self {
        Self {
            id: id.into(),
            label: "非聚焦点声源".to_string(),
            position,
            direction: Vec2::new(0.0, 1.0),
            focus_mode: SourceFocusMode::NonFocusedPoint,
            level_db,
            reference_distance_m: DEFAULT_REF_DISTANCE_M,
            max_frequency_hz: 20000.0,
            mute: false,
            solo: false,
        }
    }

    pub fn focused_point(
        id: impl Into<String>,
        position: Vec2,
        focus_direction: Vec2,
        level_db: f64,
    ) -> Self {
        Self {
            id: id.into(),
            label: "聚焦点声源".to_string(),
            position,
            direction: focus_direction,
            focus_mode: SourceFocusMode::FocusedPoint,
            level_db,
            reference_distance_m: DEFAULT_REF_DISTANCE_M,
            max_frequency_hz: 20000.0,
            mute: false,
            solo: false,
        }
    }

    pub fn plane_wave(id: impl Into<String>, propagation_dir: Vec2, level_db: f64) -> Self {
        Self {
            id: id.into(),
            label: "虚拟平面波".to_string(),
            position: Vec2::zero(),
            direction: propagation_dir,
            focus_mode: SourceFocusMode::PlaneWave,
            level_db,
            reference_distance_m: DEFAULT_REF_DISTANCE_M,
            max_frequency_hz: 20000.0,
            mute: false,
            solo: false,
        }
    }

    pub fn validate(&self) -> WfsResult<()> {
        if self.id.trim().is_empty() {
            return Err(WfsSpecError::invalid_source(
                "source.id",
                "声源标识不能为空",
            ));
        }
        self.position.validate("source.position")?;
        self.direction.validate("source.direction")?;
        if matches!(
            self.focus_mode,
            SourceFocusMode::PlaneWave | SourceFocusMode::FocusedPoint
        ) && self.direction.norm() <= MIN_DISTANCE_EPSILON_M
        {
            return Err(WfsSpecError::invalid_source(
                "source.direction",
                "平面波或聚焦声源方向向量长度不能为零",
            ));
        }
        let level = ensure_finite(self.level_db, "source.level_db")?;
        if !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&level) {
            return Err(WfsSpecError::invalid_source(
                "source.level_db",
                "声源电平超出有效分贝范围",
            ));
        }
        ensure_positive_finite(self.reference_distance_m, "source.reference_distance_m")?;
        let fmax = ensure_positive_finite(self.max_frequency_hz, "source.max_frequency_hz")?;
        if fmax > MAX_SAMPLE_RATE_HZ * 0.5 {
            return Err(WfsSpecError::invalid_source(
                "source.max_frequency_hz",
                "声源最高频率超过系统奈奎斯特上限",
            ));
        }
        Ok(())
    }

    pub fn linear_level(&self) -> f64 {
        db_to_linear(self.level_db)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SourceSceneSpec {
    pub scene_name: String,
    pub sources: Vec<VirtualSourceSpec>,
    pub master_gain_db: f64,
    pub sample_rate_hz: f64,
    pub target_listener: Vec2,
}

impl SourceSceneSpec {
    pub fn validate(&self) -> WfsResult<()> {
        if self.scene_name.trim().is_empty() {
            return Err(WfsSpecError::invalid_source(
                "scene.scene_name",
                "场景名称不能为空",
            ));
        }
        let sr = ensure_positive_finite(self.sample_rate_hz, "scene.sample_rate_hz")?;
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sr) {
            return Err(WfsSpecError::new(
                WfsErrorKind::InvalidSampleRate,
                "scene.sample_rate_hz",
                "采样率必须在 8000 到 384000 Hz 之间",
            ));
        }
        let master = ensure_finite(self.master_gain_db, "scene.master_gain_db")?;
        if !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&master) {
            return Err(WfsSpecError::invalid_source(
                "scene.master_gain_db",
                "总增益超出有效范围",
            ));
        }
        self.target_listener.validate("scene.target_listener")?;
        let mut seen = BTreeSet::new();
        for src in &self.sources {
            src.validate()?;
            if !seen.insert(src.id.as_str()) {
                return Err(WfsSpecError::invalid_source(
                    "scene.sources.id",
                    "场景中存在重复的声源标识",
                ));
            }
        }
        Ok(())
    }

    pub fn active_sources(&self) -> Vec<&VirtualSourceSpec> {
        let solo_mode = self.sources.iter().any(|s| s.solo);
        self.sources
            .iter()
            .filter(|s| !s.mute && (!solo_mode || s.solo))
            .collect()
    }

    pub fn count_by_mode(&self) -> BTreeMap<SourceFocusMode, usize> {
        let mut map = BTreeMap::new();
        for src in &self.sources {
            let entry = map.entry(src.focus_mode).or_insert(0);
            *entry += 1;
        }
        map
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TaperWindowKind {
    Rectangular,
    Linear,
    Cosine,
    Hann,
    Hamming,
    Blackman,
    Tukey,
    RaisedCosine,
}

impl TaperWindowKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Rectangular => "矩形窗",
            Self::Linear => "线性渐隐窗",
            Self::Cosine => "余弦渐隐窗",
            Self::Hann => "汉宁窗",
            Self::Hamming => "汉明窗",
            Self::Blackman => "布莱克曼窗",
            Self::Tukey => "图基平顶余弦窗",
            Self::RaisedCosine => "升余弦渐隐窗",
        }
    }

    pub fn side_lobe_suppression_db(self) -> f64 {
        match self {
            Self::Rectangular => 13.3,
            Self::Linear => 26.5,
            Self::Cosine => 23.0,
            Self::Hann => 31.5,
            Self::Hamming => 42.7,
            Self::Blackman => 58.1,
            Self::Tukey => 28.0,
            Self::RaisedCosine => 32.0,
        }
    }

    pub fn main_lobe_factor(self) -> f64 {
        match self {
            Self::Rectangular => 1.0,
            Self::Linear => 1.33,
            Self::Cosine => 1.23,
            Self::Hann => 1.44,
            Self::Hamming => 1.36,
            Self::Blackman => 1.73,
            Self::Tukey => 1.20,
            Self::RaisedCosine => 1.38,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TaperConfig {
    pub kind: TaperWindowKind,
    pub edge_fraction: f64,
    pub floor_gain: f64,
}

impl TaperConfig {
    pub fn default_tukey() -> Self {
        Self {
            kind: TaperWindowKind::Tukey,
            edge_fraction: 0.2,
            floor_gain: 0.0,
        }
    }

    pub fn validate(&self) -> WfsResult<()> {
        let edge = ensure_finite(self.edge_fraction, "taper.edge_fraction")?;
        if !(0.0..=0.5).contains(&edge) {
            return Err(WfsSpecError::invalid_window(
                "taper.edge_fraction",
                "渐隐窗边缘比例必须在 0.0 到 0.5 之间",
            ));
        }
        let floor = ensure_finite(self.floor_gain, "taper.floor_gain")?;
        if !(0.0..=1.0).contains(&floor) {
            return Err(WfsSpecError::invalid_window(
                "taper.floor_gain",
                "渐隐窗底噪增益必须在 0.0 到 1.0 之间",
            ));
        }
        Ok(())
    }

    pub fn evaluate_normalized(&self, u: f64) -> f64 {
        let pos = clamp_f64(u, 0.0, 1.0);
        let raw = match self.kind {
            TaperWindowKind::Rectangular => 1.0,
            TaperWindowKind::Linear => {
                if self.edge_fraction <= 1e-6 {
                    1.0
                } else if pos < self.edge_fraction {
                    pos / self.edge_fraction
                } else if pos > 1.0 - self.edge_fraction {
                    (1.0 - pos) / self.edge_fraction
                } else {
                    1.0
                }
            }
            TaperWindowKind::Cosine => (PI * pos).sin(),
            TaperWindowKind::Hann => 0.5 * (1.0 - (2.0 * PI * pos).cos()),
            TaperWindowKind::Hamming => 0.54 - 0.46 * (2.0 * PI * pos).cos(),
            TaperWindowKind::Blackman => {
                0.42 - 0.5 * (2.0 * PI * pos).cos() + 0.08 * (4.0 * PI * pos).cos()
            }
            TaperWindowKind::Tukey => {
                let alpha = self.edge_fraction * 2.0;
                if alpha <= 1e-6 {
                    1.0
                } else if pos < alpha * 0.5 {
                    0.5 * (1.0 + (PI * (2.0 * pos / alpha - 1.0)).cos())
                } else if pos <= 1.0 - alpha * 0.5 {
                    1.0
                } else {
                    0.5 * (1.0 + (PI * (2.0 * pos / alpha - 2.0 / alpha + 1.0)).cos())
                }
            }
            TaperWindowKind::RaisedCosine => {
                let e = self.edge_fraction;
                if e <= 1e-6 {
                    1.0
                } else if pos < e {
                    0.5 * (1.0 - (PI * pos / e).cos())
                } else if pos > 1.0 - e {
                    0.5 * (1.0 - (PI * (1.0 - pos) / e).cos())
                } else {
                    1.0
                }
            }
        };
        self.floor_gain + (1.0 - self.floor_gain) * clamp_f64(raw, 0.0, 1.0)
    }

    pub fn evaluate_for_index(&self, index: usize, count: usize) -> f64 {
        if count <= 1 {
            1.0
        } else {
            self.evaluate_normalized(index as f64 / (count - 1) as f64)
        }
    }

    pub fn compute_window_vector(&self, count: usize) -> WfsResult<Vec<f64>> {
        self.validate()?;
        if count == 0 {
            return Err(WfsSpecError::empty(
                "taper.count",
                "计算渐隐窗向量时单元数量必须大于零",
            ));
        }
        Ok((0..count)
            .map(|idx| self.evaluate_for_index(idx, count))
            .collect())
    }

    pub fn energy_loss_db(&self, count: usize) -> WfsResult<f64> {
        let vec = self.compute_window_vector(count)?;
        let energy: f64 = vec.iter().map(|w| w * w).sum();
        Ok(10.0 * (energy / count as f64).max(1e-12).log10())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ApertureSelectionPolicy {
    pub min_cos_incidence: f64,
    pub focused_back_plane_margin_m: f64,
    pub enable_secondary_source_mask: bool,
    pub taper: TaperConfig,
}

impl ApertureSelectionPolicy {
    pub fn standard() -> Self {
        Self {
            min_cos_incidence: 0.0,
            focused_back_plane_margin_m: MIN_FOCUSED_DISTANCE_M,
            enable_secondary_source_mask: true,
            taper: TaperConfig::default_tukey(),
        }
    }

    pub fn validate(&self) -> WfsResult<()> {
        let min_cos = ensure_finite(self.min_cos_incidence, "aperture.min_cos_incidence")?;
        if !(-1.0..=1.0).contains(&min_cos) {
            return Err(WfsSpecError::invalid_param(
                "aperture.min_cos_incidence",
                "最小入射余弦阈值必须在 -1.0 到 1.0 之间",
            ));
        }
        ensure_positive_finite(
            self.focused_back_plane_margin_m,
            "aperture.focused_back_plane_margin_m",
        )?;
        self.taper.validate()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreEqFilterSpec {
    pub low_shelf_hz: f64,
    pub high_shelf_hz: f64,
    pub slope_db_per_oct: f64,
    pub reference_gain_db: f64,
    pub sample_rate_hz: f64,
}

impl PreEqFilterSpec {
    pub fn standard_wfs_25d(sample_rate_hz: f64) -> Self {
        Self {
            low_shelf_hz: 100.0,
            high_shelf_hz: 1500.0,
            slope_db_per_oct: 3.0,
            reference_gain_db: 0.0,
            sample_rate_hz,
        }
    }

    pub fn nyquist_hz(&self) -> f64 {
        self.sample_rate_hz * 0.5
    }

    pub fn validate(&self) -> WfsResult<()> {
        let sr = ensure_positive_finite(self.sample_rate_hz, "pre_eq.sample_rate_hz")?;
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sr) {
            return Err(WfsSpecError::new(
                WfsErrorKind::InvalidSampleRate,
                "pre_eq.sample_rate_hz",
                "预均衡采样率超出有效范围",
            ));
        }
        let lo = ensure_positive_finite(self.low_shelf_hz, "pre_eq.low_shelf_hz")?;
        let hi = ensure_positive_finite(self.high_shelf_hz, "pre_eq.high_shelf_hz")?;
        if lo >= hi {
            return Err(WfsSpecError::invalid_param(
                "pre_eq.low_shelf_hz",
                "预均衡下转折频率必须严格低于上转折频率",
            ));
        }
        if hi >= self.nyquist_hz() {
            return Err(WfsSpecError::invalid_param(
                "pre_eq.high_shelf_hz",
                "预均衡上转折频率必须低于奈奎斯特频率",
            ));
        }
        let slope = ensure_finite(self.slope_db_per_oct, "pre_eq.slope_db_per_oct")?;
        if !(0.0..=12.0).contains(&slope) {
            return Err(WfsSpecError::invalid_param(
                "pre_eq.slope_db_per_oct",
                "预均衡斜率必须在 0.0 到 12.0 dB 每倍频程之间",
            ));
        }
        ensure_finite(self.reference_gain_db, "pre_eq.reference_gain_db")?;
        Ok(())
    }

    pub fn magnitude_response_db_at(&self, frequency_hz: f64) -> WfsResult<f64> {
        self.validate()?;
        let f = ensure_positive_finite(frequency_hz, "frequency_hz")?;
        if f <= self.low_shelf_hz {
            Ok(self.reference_gain_db)
        } else {
            let clamped_f = if f >= self.high_shelf_hz {
                self.high_shelf_hz
            } else {
                f
            };
            Ok(self.reference_gain_db
                + (clamped_f / self.low_shelf_hz).log2() * self.slope_db_per_oct)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DelayInterpolationMode {
    Nearest,
    Linear,
    CubicHermite,
    Lagrange4,
    ThiranAllpass,
}

impl DelayInterpolationMode {
    pub fn tap_count(self) -> usize {
        match self {
            Self::Nearest => 1,
            Self::Linear => 2,
            Self::CubicHermite | Self::Lagrange4 | Self::ThiranAllpass => 4,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Nearest => "最近邻取整",
            Self::Linear => "线性插值",
            Self::CubicHermite => "三次埃尔米特插值",
            Self::Lagrange4 => "四阶拉格朗日插值",
            Self::ThiranAllpass => "Thiran 全通分数延迟",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AliasingRiskLevel {
    Negligible,
    Low,
    Moderate,
    High,
    Critical,
}

impl AliasingRiskLevel {
    pub fn from_ratio(target_freq_hz: f64, aliasing_freq_hz: f64) -> Self {
        if aliasing_freq_hz <= 0.0 || !aliasing_freq_hz.is_finite() {
            return Self::Critical;
        }
        let ratio = target_freq_hz / aliasing_freq_hz;
        if ratio <= 0.8 {
            Self::Negligible
        } else if ratio <= 1.2 {
            Self::Low
        } else if ratio <= 2.5 {
            Self::Moderate
        } else if ratio <= 6.0 {
            Self::High
        } else {
            Self::Critical
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Negligible => "可忽略",
            Self::Low => "低风险",
            Self::Moderate => "中等风险",
            Self::High => "高风险",
            Self::Critical => "严重混叠",
        }
    }

    pub fn is_acceptable(self) -> bool {
        matches!(self, Self::Negligible | Self::Low)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DrivingFunctionConfig {
    pub sample_rate_hz: f64,
    pub reference_distance_m: f64,
    pub max_delay_ms: f64,
    pub normalize_delay_to_min: bool,
    pub allow_negative_delays: bool,
    pub clamp_gain_linear: f64,
    pub interpolation_mode: DelayInterpolationMode,
    pub pre_eq: PreEqFilterSpec,
    pub aperture_policy: ApertureSelectionPolicy,
}

impl DrivingFunctionConfig {
    pub fn standard(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            reference_distance_m: DEFAULT_REF_DISTANCE_M,
            max_delay_ms: DEFAULT_MAX_DELAY_MS,
            normalize_delay_to_min: true,
            allow_negative_delays: false,
            clamp_gain_linear: 8.0,
            interpolation_mode: DelayInterpolationMode::CubicHermite,
            pre_eq: PreEqFilterSpec::standard_wfs_25d(sample_rate_hz),
            aperture_policy: ApertureSelectionPolicy::standard(),
        }
    }

    pub fn validate(&self) -> WfsResult<()> {
        let sr = ensure_positive_finite(self.sample_rate_hz, "config.sample_rate_hz")?;
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sr) {
            return Err(WfsSpecError::new(
                WfsErrorKind::InvalidSampleRate,
                "config.sample_rate_hz",
                "驱动函数采样率必须在 8000 到 384000 Hz 之间",
            ));
        }
        ensure_positive_finite(self.reference_distance_m, "config.reference_distance_m")?;
        let max_delay = ensure_positive_finite(self.max_delay_ms, "config.max_delay_ms")?;
        if max_delay > 5000.0 {
            return Err(WfsSpecError::invalid_param(
                "config.max_delay_ms",
                "最大允许延迟不能超过 5000 毫秒",
            ));
        }
        ensure_positive_finite(self.clamp_gain_linear, "config.clamp_gain_linear")?;
        self.pre_eq.validate()?;
        self.aperture_policy.validate()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DrivingWeightEntry {
    pub speaker_id: String,
    pub speaker_index: usize,
    pub distance_m: f64,
    pub signed_delay_sec: f64,
    pub delay_samples: f64,
    pub integer_delay_samples: i64,
    pub fractional_delay: f64,
    pub raw_amplitude: f64,
    pub taper_weight: f64,
    pub directivity_weight: f64,
    pub final_gain: f64,
    pub final_gain_db: f64,
    pub phase_inverted: bool,
    pub is_active: bool,
    pub cos_incidence: f64,
    pub is_focused_active: bool,
    pub local_aliasing_hz: f64,
    pub aliasing_risk: AliasingRiskLevel,
}

impl DrivingWeightEntry {
    pub fn validate(&self) -> WfsResult<()> {
        ensure_non_negative_finite(self.distance_m, "entry.distance_m")?;
        ensure_finite(self.signed_delay_sec, "entry.signed_delay_sec")?;
        ensure_finite(self.delay_samples, "entry.delay_samples")?;
        ensure_finite(self.fractional_delay, "entry.fractional_delay")?;
        ensure_finite(self.raw_amplitude, "entry.raw_amplitude")?;
        ensure_finite(self.taper_weight, "entry.taper_weight")?;
        ensure_finite(self.directivity_weight, "entry.directivity_weight")?;
        ensure_finite(self.final_gain, "entry.final_gain")?;
        ensure_finite(self.local_aliasing_hz, "entry.local_aliasing_hz")?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DrivingMatrixResult {
    pub source_id: String,
    pub focus_mode: SourceFocusMode,
    pub entries: Vec<DrivingWeightEntry>,
    pub min_delay_sec: f64,
    pub max_delay_sec: f64,
    pub delay_span_sec: f64,
    pub causal_shift_sec: f64,
    pub total_energy: f64,
    pub rms_gain: f64,
    pub peak_gain: f64,
    pub peak_to_rms_ratio: f64,
    pub active_count: usize,
    pub muted_count: usize,
}

impl DrivingMatrixResult {
    pub fn to_gain_map(&self) -> BTreeMap<String, f64> {
        let mut map = BTreeMap::new();
        for entry in &self.entries {
            map.insert(entry.speaker_id.clone(), entry.final_gain);
        }
        map
    }

    pub fn to_delay_sample_map(&self) -> BTreeMap<String, f64> {
        let mut map = BTreeMap::new();
        for entry in &self.entries {
            map.insert(entry.speaker_id.clone(), entry.delay_samples);
        }
        map
    }

    pub fn summary_stats(&self) -> BTreeMap<String, f64> {
        let mut map = BTreeMap::new();
        map.insert("active_count".to_string(), self.active_count as f64);
        map.insert("muted_count".to_string(), self.muted_count as f64);
        map.insert("min_delay_ms".to_string(), self.min_delay_sec * 1000.0);
        map.insert("max_delay_ms".to_string(), self.max_delay_sec * 1000.0);
        map.insert("delay_span_ms".to_string(), self.delay_span_sec * 1000.0);
        map.insert(
            "causal_shift_ms".to_string(),
            self.causal_shift_sec * 1000.0,
        );
        map.insert("total_energy".to_string(), self.total_energy);
        map.insert("rms_gain".to_string(), self.rms_gain);
        map.insert("peak_gain".to_string(), self.peak_gain);
        map.insert("peak_to_rms_ratio".to_string(), self.peak_to_rms_ratio);
        map
    }
}

pub fn compute_aliasing_frequency_hz(
    speed_of_sound_mps: f64,
    spacing_m: f64,
    sin_incidence: f64,
) -> WfsResult<f64> {
    let c = ensure_positive_finite(speed_of_sound_mps, "speed_of_sound_mps")?;
    let dx = ensure_positive_finite(spacing_m, "spacing_m")?;
    let s = ensure_finite(sin_incidence, "sin_incidence")?
        .abs()
        .min(1.0);
    Ok(c / (dx * (1.0 + s)))
}

pub fn compute_broadside_aliasing_hz(speed_of_sound_mps: f64, spacing_m: f64) -> WfsResult<f64> {
    let c = ensure_positive_finite(speed_of_sound_mps, "speed_of_sound_mps")?;
    let dx = ensure_positive_finite(spacing_m, "spacing_m")?;
    Ok(c / (2.0 * dx))
}

pub fn evaluate_driving_matrix(
    array: &SpeakerArraySpec,
    source: &VirtualSourceSpec,
    config: &DrivingFunctionConfig,
) -> WfsResult<DrivingMatrixResult> {
    array.validate()?;
    source.validate()?;
    config.validate()?;

    let c = array.medium.speed_of_sound_mps;
    let d_ref = config.reference_distance_m.max(MIN_FOCUSED_DISTANCE_M);
    let src_gain = source.linear_level();
    let count = array.elements.len();
    let taper_weights = config.aperture_policy.taper.compute_window_vector(count)?;

    let mut raw_entries = Vec::with_capacity(count);
    let mut min_active_delay = f64::INFINITY;

    for (idx, elem) in array.elements.iter().enumerate() {
        let taper_w = taper_weights[idx];
        let to_elem = elem.position.sub(source.position);
        let dist = to_elem.norm();

        let (signed_delay_sec, raw_amp, cos_inc, is_focused_active, active_flag) =
            match source.focus_mode {
                SourceFocusMode::NonFocusedPoint => {
                    let safe_dist = dist.max(MIN_FOCUSED_DISTANCE_M);
                    let dir = if dist > MIN_DISTANCE_EPSILON_M {
                        to_elem.scale(1.0 / dist)
                    } else {
                        elem.normal
                    };
                    let cos_phi = dir.dot(elem.normal);
                    let mask_ok = !config.aperture_policy.enable_secondary_source_mask
                        || cos_phi >= config.aperture_policy.min_cos_incidence;
                    let amp = if mask_ok && elem.active {
                        src_gain * (d_ref / (d_ref + safe_dist)).sqrt() * cos_phi.max(0.0)
                            / safe_dist.sqrt()
                    } else {
                        0.0
                    };
                    (safe_dist / c, amp, cos_phi, false, elem.active && mask_ok)
                }
                SourceFocusMode::FocusedPoint => {
                    if dist < config.aperture_policy.focused_back_plane_margin_m {
                        return Err(WfsSpecError::new(
                            WfsErrorKind::FocusedDistanceTooClose,
                            "source.position",
                            "聚焦声源与扬声器单元距离过近，可能导致驱动幅度发散",
                        ));
                    }
                    let focus_dir = source.direction.normalize()?;
                    let elem_to_src = source.position.sub(elem.position).normalize()?;
                    let cos_phi = elem_to_src.dot(elem.normal);
                    let side_dot = source.position.sub(elem.position).dot(focus_dir);
                    let mask_ok = !config.aperture_policy.enable_secondary_source_mask
                        || (cos_phi >= config.aperture_policy.min_cos_incidence && side_dot >= 0.0);
                    let denom = (d_ref - dist).abs().max(MIN_FOCUSED_DISTANCE_M);
                    let amp = if mask_ok && elem.active {
                        src_gain * (d_ref / denom).sqrt() * cos_phi.max(0.0) / dist.sqrt()
                    } else {
                        0.0
                    };
                    (
                        -dist / c,
                        amp,
                        cos_phi,
                        mask_ok && elem.active,
                        elem.active && mask_ok,
                    )
                }
                SourceFocusMode::PlaneWave => {
                    let wave_dir = source.direction.normalize()?;
                    let cos_phi = wave_dir.dot(elem.normal);
                    let mask_ok = !config.aperture_policy.enable_secondary_source_mask
                        || cos_phi >= config.aperture_policy.min_cos_incidence;
                    let delay_dist = elem.position.sub(array.reference_point).dot(wave_dir);
                    let amp = if mask_ok && elem.active {
                        src_gain * 2.0 * cos_phi.max(0.0)
                    } else {
                        0.0
                    };
                    (delay_dist / c, amp, cos_phi, false, elem.active && mask_ok)
                }
            };

        if active_flag {
            if signed_delay_sec < min_active_delay {
                min_active_delay = signed_delay_sec;
            }
        }

        let dir_weight = elem.directivity.evaluate(cos_inc);
        let sin_inc = (1.0 - cos_inc * cos_inc).max(0.0).sqrt();
        let local_alias = compute_aliasing_frequency_hz(c, elem.effective_spacing_m, sin_inc)?;
        let alias_risk = AliasingRiskLevel::from_ratio(source.max_frequency_hz, local_alias);
        let clamped = clamp_f64(
            raw_amp * taper_w * dir_weight * elem.linear_trim(),
            -config.clamp_gain_linear,
            config.clamp_gain_linear,
        );

        raw_entries.push(DrivingWeightEntry {
            speaker_id: elem.id.clone(),
            speaker_index: idx,
            distance_m: dist,
            signed_delay_sec,
            delay_samples: 0.0,
            integer_delay_samples: 0,
            fractional_delay: 0.0,
            raw_amplitude: raw_amp,
            taper_weight: taper_w,
            directivity_weight: dir_weight,
            final_gain: clamped,
            final_gain_db: linear_to_db(clamped.abs()),
            phase_inverted: clamped < 0.0,
            is_active: active_flag && clamped.abs() > 1e-9,
            cos_incidence: cos_inc,
            is_focused_active,
            local_aliasing_hz: local_alias,
            aliasing_risk: alias_risk,
        });
    }

    if !min_active_delay.is_finite() {
        min_active_delay = 0.0;
    }

    let causal_shift_sec = if config.normalize_delay_to_min
        || (!config.allow_negative_delays && min_active_delay < 0.0)
    {
        -min_active_delay
    } else {
        0.0
    };

    let max_delay_sec = config.max_delay_ms / 1000.0;
    let mut final_min_delay = f64::INFINITY;
    let mut final_max_delay = f64::NEG_INFINITY;
    let mut total_energy = 0.0_f64;
    let mut peak_gain = 0.0_f64;
    let mut active_count = 0usize;
    let mut muted_count = 0usize;

    for entry in &mut raw_entries {
        let lower = if config.allow_negative_delays {
            -max_delay_sec
        } else {
            0.0
        };
        let shifted = clamp_f64(
            entry.signed_delay_sec + causal_shift_sec,
            lower,
            max_delay_sec,
        );
        entry.signed_delay_sec = shifted;
        entry.delay_samples = shifted * config.sample_rate_hz;
        let int_part = entry.delay_samples.floor() as i64;
        entry.integer_delay_samples = int_part;
        entry.fractional_delay = entry.delay_samples - int_part as f64;
        entry.validate()?;

        if entry.is_active {
            active_count += 1;
            if shifted < final_min_delay {
                final_min_delay = shifted;
            }
            if shifted > final_max_delay {
                final_max_delay = shifted;
            }
            let mag = entry.final_gain.abs();
            total_energy += mag * mag;
            if mag > peak_gain {
                peak_gain = mag;
            }
        } else {
            muted_count += 1;
        }
    }

    if !final_min_delay.is_finite() {
        final_min_delay = 0.0;
    }
    if !final_max_delay.is_finite() {
        final_max_delay = 0.0;
    }
    let rms_gain = if active_count > 0 {
        (total_energy / active_count as f64).sqrt()
    } else {
        0.0
    };
    let peak_to_rms_ratio = if rms_gain > 1e-12 {
        peak_gain / rms_gain
    } else {
        0.0
    };

    Ok(DrivingMatrixResult {
        source_id: source.id.clone(),
        focus_mode: source.focus_mode,
        entries: raw_entries,
        min_delay_sec: final_min_delay,
        max_delay_sec: final_max_delay,
        delay_span_sec: (final_max_delay - final_min_delay).max(0.0),
        causal_shift_sec,
        total_energy,
        rms_gain,
        peak_gain,
        peak_to_rms_ratio,
        active_count,
        muted_count,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct AliasingBandProfile {
    pub nominal_hz: f64,
    pub broadside_hz: f64,
    pub grazing_hz: f64,
    pub effective_spacing_m: f64,
    pub max_steering_angle_deg: f64,
    pub risk_level: AliasingRiskLevel,
    pub recommended_cutoff_hz: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AliasingSuppressionPlan {
    pub low_pass_crossover_hz: f64,
    pub recommended_spacing_m: f64,
    pub required_element_count_for_target: usize,
    pub recommended_taper: TaperWindowKind,
    pub strategies_zh: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AliasingReport {
    pub array_name: String,
    pub target_upper_freq_hz: f64,
    pub global_profile: AliasingBandProfile,
    pub per_source_aliasing_hz: BTreeMap<String, f64>,
    pub element_risk_counts: BTreeMap<AliasingRiskLevel, usize>,
    pub suppression_plan: AliasingSuppressionPlan,
    pub overall_risk: AliasingRiskLevel,
    pub pass_budget: bool,
    pub summary_zh: String,
}

pub fn estimate_spatial_aliasing(
    array: &SpeakerArraySpec,
    sources: &[VirtualSourceSpec],
    target_upper_freq_hz: f64,
) -> WfsResult<AliasingReport> {
    array.validate()?;
    let target_hz = ensure_positive_finite(target_upper_freq_hz, "target_upper_freq_hz")?;
    let c = array.medium.speed_of_sound_mps;
    let dx = array.max_spacing_m();
    let broadside_hz = compute_broadside_aliasing_hz(c, dx)?;
    let grazing_hz = compute_aliasing_frequency_hz(c, dx, 1.0)?;
    let nominal_hz = compute_aliasing_frequency_hz(c, dx, 0.5)?;
    let overall_risk = AliasingRiskLevel::from_ratio(target_hz, nominal_hz);

    let mut per_source = BTreeMap::new();
    let mut risk_counts = BTreeMap::new();
    let mut max_angle_deg = 0.0_f64;

    for src in sources {
        src.validate()?;
        let mut worst_src_hz = f64::INFINITY;
        for elem in &array.elements {
            let cos_inc = match src.focus_mode {
                SourceFocusMode::NonFocusedPoint => {
                    let v = elem.position.sub(src.position);
                    let len = v.norm();
                    if len > MIN_DISTANCE_EPSILON_M {
                        v.scale(1.0 / len).dot(elem.normal)
                    } else {
                        1.0
                    }
                }
                SourceFocusMode::FocusedPoint => {
                    let v = src.position.sub(elem.position);
                    let len = v.norm();
                    if len > MIN_DISTANCE_EPSILON_M {
                        v.scale(1.0 / len).dot(elem.normal)
                    } else {
                        1.0
                    }
                }
                SourceFocusMode::PlaneWave => match src.direction.normalize() {
                    Ok(dir) => dir.dot(elem.normal),
                    Err(_) => 1.0,
                },
            };
            let clamped_cos = clamp_f64(cos_inc.abs(), 0.0, 1.0);
            let angle_deg = rad_to_deg(clamped_cos.acos());
            if angle_deg > max_angle_deg {
                max_angle_deg = angle_deg;
            }
            let sin_inc = (1.0 - clamped_cos * clamped_cos).max(0.0).sqrt();
            let elem_alias = compute_aliasing_frequency_hz(c, elem.effective_spacing_m, sin_inc)?;
            if elem_alias < worst_src_hz {
                worst_src_hz = elem_alias;
            }
            let lvl = AliasingRiskLevel::from_ratio(target_hz, elem_alias);
            let count_entry = risk_counts.entry(lvl).or_insert(0);
            *count_entry += 1;
        }
        per_source.insert(
            src.id.clone(),
            if worst_src_hz.is_finite() {
                worst_src_hz
            } else {
                nominal_hz
            },
        );
    }

    let recommended_spacing_m = c / (2.0 * target_hz);
    let aperture = array.total_aperture_m();
    let required_elements = if aperture > 0.0 {
        ((aperture / recommended_spacing_m).ceil() as usize + 1).clamp(2, MAX_ELEMENT_COUNT)
    } else {
        array.element_count()
    };

    let mut strategies = Vec::new();
    let recommended_taper = if matches!(
        overall_risk,
        AliasingRiskLevel::Critical | AliasingRiskLevel::High
    ) {
        strategies.push("启用高频低通分频并切换至 VBAP/点声源混合渲染".to_string());
        strategies.push("加密扬声器阵列间距以提升空间奈奎斯特上限".to_string());
        strategies.push("应用 Blackman 边缘渐隐窗抑制截断衍射".to_string());
        TaperWindowKind::Blackman
    } else if matches!(overall_risk, AliasingRiskLevel::Moderate) {
        strategies.push("限制大入射角声源以降低最差混叠频率下降幅度".to_string());
        strategies.push("采用 Tukey 或 RaisedCosine 边缘渐隐窗减少旁瓣能量".to_string());
        TaperWindowKind::Tukey
    } else {
        strategies.push("当前阵列间距满足目标频段空间采样预算".to_string());
        TaperWindowKind::RaisedCosine
    };

    let summary_zh = format!(
        "阵列「{}」标称混叠频率 {:.1} Hz（正轴 {:.1} Hz，掠射 {:.1} Hz），目标上限 {:.1} Hz，综合风险：{}",
        array.name,
        nominal_hz,
        broadside_hz,
        grazing_hz,
        target_hz,
        overall_risk.label_zh()
    );

    Ok(AliasingReport {
        array_name: array.name.clone(),
        target_upper_freq_hz: target_hz,
        global_profile: AliasingBandProfile {
            nominal_hz,
            broadside_hz,
            grazing_hz,
            effective_spacing_m: dx,
            max_steering_angle_deg: max_angle_deg,
            risk_level: overall_risk,
            recommended_cutoff_hz: nominal_hz * 0.9,
        },
        per_source_aliasing_hz: per_source,
        element_risk_counts: risk_counts,
        suppression_plan: AliasingSuppressionPlan {
            low_pass_crossover_hz: nominal_hz.min(target_hz),
            recommended_spacing_m,
            required_element_count_for_target: required_elements,
            recommended_taper,
            strategies_zh: strategies,
        },
        overall_risk,
        pass_budget: overall_risk.is_acceptable(),
        summary_zh,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WfsAuditSeverity {
    Info,
    Warning,
    Error,
}

impl WfsAuditSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Error => "错误",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WfsAuditFinding {
    pub code: String,
    pub severity: WfsAuditSeverity,
    pub scope: String,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WfsAuditReport {
    pub passed: bool,
    pub error_count: usize,
    pub warning_count: usize,
    pub info_count: usize,
    pub findings: Vec<WfsAuditFinding>,
    pub metrics: BTreeMap<String, f64>,
    pub tags: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WfsSceneSnapshot {
    pub array_name: String,
    pub scene_name: String,
    pub driving_results: Vec<DrivingMatrixResult>,
    pub aliasing_report: AliasingReport,
    pub channel_peak_estimates: BTreeMap<String, f64>,
    pub total_active_links: usize,
    pub peak_channel_gain: f64,
    pub overload_channels: Vec<String>,
}

pub fn evaluate_scene_snapshot(
    array: &SpeakerArraySpec,
    scene: &SourceSceneSpec,
    config: &DrivingFunctionConfig,
    target_upper_freq_hz: f64,
) -> WfsResult<WfsSceneSnapshot> {
    array.validate()?;
    scene.validate()?;
    config.validate()?;

    let active_sources = scene.active_sources();
    let master_linear = db_to_linear(scene.master_gain_db);
    let mut driving_results = Vec::with_capacity(active_sources.len());
    let mut channel_peaks: BTreeMap<String, f64> = BTreeMap::new();
    let mut total_active_links = 0usize;

    for elem in &array.elements {
        channel_peaks.insert(elem.id.clone(), 0.0);
    }

    let mut owned_sources = Vec::with_capacity(active_sources.len());
    for src in active_sources {
        let matrix = evaluate_driving_matrix(array, src, config)?;
        total_active_links += matrix.active_count;
        for entry in &matrix.entries {
            if entry.is_active {
                let accum = channel_peaks.entry(entry.speaker_id.clone()).or_insert(0.0);
                *accum += entry.final_gain.abs() * master_linear;
            }
        }
        driving_results.push(matrix);
        owned_sources.push(src.clone());
    }

    let mut peak_channel_gain = 0.0_f64;
    let mut overload_channels = Vec::new();
    for (id, peak) in &channel_peaks {
        if *peak > peak_channel_gain {
            peak_channel_gain = *peak;
        }
        if *peak > 1.0 {
            overload_channels.push(id.clone());
        }
    }

    let aliasing_report = estimate_spatial_aliasing(array, &owned_sources, target_upper_freq_hz)?;

    Ok(WfsSceneSnapshot {
        array_name: array.name.clone(),
        scene_name: scene.scene_name.clone(),
        driving_results,
        aliasing_report,
        channel_peak_estimates: channel_peaks,
        total_active_links,
        peak_channel_gain,
        overload_channels,
    })
}

pub fn audit_wfs_setup(
    array: &SpeakerArraySpec,
    scene: &SourceSceneSpec,
    config: &DrivingFunctionConfig,
    target_upper_freq_hz: f64,
) -> WfsResult<WfsAuditReport> {
    let snapshot = evaluate_scene_snapshot(array, scene, config, target_upper_freq_hz)?;
    let mut findings = Vec::new();
    let mut tags = BTreeSet::new();
    let mut metrics = BTreeMap::new();

    metrics.insert("element_count".to_string(), array.element_count() as f64);
    metrics.insert(
        "active_element_count".to_string(),
        array.active_element_count() as f64,
    );
    metrics.insert(
        "total_active_links".to_string(),
        snapshot.total_active_links as f64,
    );
    metrics.insert("peak_channel_gain".to_string(), snapshot.peak_channel_gain);
    metrics.insert(
        "nominal_aliasing_hz".to_string(),
        snapshot.aliasing_report.global_profile.nominal_hz,
    );

    if array.active_element_count() < MIN_LINEAR_ELEMENTS {
        findings.push(WfsAuditFinding {
            code: "WFS-E001".to_string(),
            severity: WfsAuditSeverity::Error,
            scope: array.name.clone(),
            message_zh: "启用中的扬声器数量不足，无法形成有效波场合成".to_string(),
        });
        tags.insert("insufficient_speakers".to_string());
    }

    if !snapshot.aliasing_report.pass_budget {
        let sev = match snapshot.aliasing_report.overall_risk {
            AliasingRiskLevel::Critical => WfsAuditSeverity::Error,
            _ => WfsAuditSeverity::Warning,
        };
        findings.push(WfsAuditFinding {
            code: "WFS-A001".to_string(),
            severity: sev,
            scope: array.name.clone(),
            message_zh: snapshot.aliasing_report.summary_zh.clone(),
        });
        tags.insert("spatial_aliasing".to_string());
    }

    if !snapshot.overload_channels.is_empty() {
        findings.push(WfsAuditFinding {
            code: "WFS-G001".to_string(),
            severity: WfsAuditSeverity::Warning,
            scope: scene.scene_name.clone(),
            message_zh: format!(
                "检测到 {} 个通道叠加峰值增益超过 0 dBFS，建议降低总增益或启用限幅",
                snapshot.overload_channels.len()
            ),
        });
        tags.insert("gain_overload".to_string());
    }

    if matches!(
        config.aperture_policy.taper.kind,
        TaperWindowKind::Rectangular
    ) {
        findings.push(WfsAuditFinding {
            code: "WFS-W001".to_string(),
            severity: WfsAuditSeverity::Info,
            scope: "taper".to_string(),
            message_zh: "当前使用矩形窗，阵列边缘截断衍射可能明显".to_string(),
        });
        tags.insert("rectangular_window".to_string());
    }

    let focused_sources = scene
        .sources
        .iter()
        .filter(|s| s.focus_mode == SourceFocusMode::FocusedPoint)
        .count();
    if focused_sources > 0 && !config.normalize_delay_to_min && config.allow_negative_delays {
        findings.push(WfsAuditFinding {
            code: "WFS-F001".to_string(),
            severity: WfsAuditSeverity::Info,
            scope: "focused_source".to_string(),
            message_zh: "聚焦声源未归一化最小延迟，需由上游缓冲提供时间反转补偿".to_string(),
        });
        tags.insert("non_causal_focused".to_string());
    }

    let mut error_count = 0usize;
    let mut warning_count = 0usize;
    let mut info_count = 0usize;
    for f in &findings {
        match f.severity {
            WfsAuditSeverity::Error => error_count += 1,
            WfsAuditSeverity::Warning => warning_count += 1,
            WfsAuditSeverity::Info => info_count += 1,
        }
    }

    Ok(WfsAuditReport {
        passed: error_count == 0,
        error_count,
        warning_count,
        info_count,
        findings,
        metrics,
        tags,
    })
}

pub fn recommended_linear_array_for_bandwidth(
    name: impl Into<String>,
    aperture_m: f64,
    target_upper_freq_hz: f64,
    medium: AcousticMediumConfig,
) -> WfsResult<LinearArrayConfig> {
    let ap = ensure_positive_finite(aperture_m, "aperture_m")?;
    let freq = ensure_positive_finite(target_upper_freq_hz, "target_upper_freq_hz")?;
    medium.validate()?;
    let clamped_spacing = clamp_f64(medium.speed_of_sound_mps / (2.0 * freq), 0.01, 5.0);
    let count =
        ((ap / clamped_spacing).ceil() as usize + 1).clamp(MIN_LINEAR_ELEMENTS, MAX_ELEMENT_COUNT);
    let cfg = LinearArrayConfig {
        name: name.into(),
        element_count: count,
        element_spacing_m: ap / (count - 1) as f64,
        center: Vec2::zero(),
        normal_azimuth_rad: PI * 0.5,
        listener_reference_distance_m: DEFAULT_REF_DISTANCE_M,
        directivity: DirectivityModel::Cardioid,
        default_max_spl_db: DEFAULT_MAX_SPL_DB,
    };
    cfg.validate()?;
    Ok(cfg)
}

#[derive(Debug, Clone, PartialEq)]
pub struct TaperComparisonRow {
    pub kind: TaperWindowKind,
    pub energy_loss_db: f64,
    pub side_lobe_suppression_db: f64,
    pub main_lobe_factor: f64,
    pub edge_weight: f64,
    pub center_weight: f64,
}

pub fn compare_taper_windows(
    element_count: usize,
    edge_fraction: f64,
) -> WfsResult<Vec<TaperComparisonRow>> {
    if element_count == 0 {
        return Err(WfsSpecError::empty(
            "element_count",
            "比较渐隐窗时单元数量必须大于零",
        ));
    }
    let kinds = [
        TaperWindowKind::Rectangular,
        TaperWindowKind::Linear,
        TaperWindowKind::Cosine,
        TaperWindowKind::Hann,
        TaperWindowKind::Hamming,
        TaperWindowKind::Blackman,
        TaperWindowKind::Tukey,
        TaperWindowKind::RaisedCosine,
    ];
    let mut rows = Vec::with_capacity(kinds.len());
    for kind in kinds {
        let cfg = TaperConfig {
            kind,
            edge_fraction,
            floor_gain: 0.0,
        };
        let weights = cfg.compute_window_vector(element_count)?;
        rows.push(TaperComparisonRow {
            kind,
            energy_loss_db: cfg.energy_loss_db(element_count)?,
            side_lobe_suppression_db: kind.side_lobe_suppression_db(),
            main_lobe_factor: kind.main_lobe_factor(),
            edge_weight: weights[0],
            center_weight: weights[element_count / 2],
        });
    }
    Ok(rows)
}

pub fn format_summary_report(snapshot: &WfsSceneSnapshot) -> String {
    let mut out = format!(
        "波场合成场景评估：{}\n阵列名称：{}\n激活链路总数：{}\n通道峰值增益：{:.4}\n混叠状态：{}\n",
        snapshot.scene_name,
        snapshot.array_name,
        snapshot.total_active_links,
        snapshot.peak_channel_gain,
        snapshot.aliasing_report.summary_zh
    );
    if !snapshot.overload_channels.is_empty() {
        out.push_str(&format!(
            "过载通道：{}\n",
            snapshot.overload_channels.join(", ")
        ));
    }
    out
}

#[cfg(test)]
mod tests;
