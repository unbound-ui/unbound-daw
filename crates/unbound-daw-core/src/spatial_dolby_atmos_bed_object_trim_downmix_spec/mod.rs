use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_BED_CHANNELS: usize = 10;
const MAX_OBJECTS: usize = 118;
const MAX_TOTAL_ATMOS_CHANNELS: usize = 128;
const MIN_TRIM_DB: f64 = -12.0;
const MAX_TRIM_DB: f64 = 12.0;
const MIN_MATRIX_GAIN_DB: f64 = -24.0;
const MAX_MATRIX_GAIN_DB: f64 = 6.0;
const DEFAULT_LOUDNESS_TOLERANCE_DB: f64 = 0.5;
const MIN_LINEAR_ENERGY: f64 = 1e-12;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

pub fn max_bed_channels() -> usize {
    MAX_BED_CHANNELS
}

pub fn max_object_count() -> usize {
    MAX_OBJECTS
}

pub fn max_total_atmos_channels() -> usize {
    MAX_TOTAL_ATMOS_CHANNELS
}

pub fn default_loudness_tolerance_db() -> f64 {
    DEFAULT_LOUDNESS_TOLERANCE_DB
}

pub fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

pub fn linear_to_db(linear: f64) -> f64 {
    20.0 * linear.max(MIN_LINEAR_ENERGY).log10()
}

pub fn clamp_trim_db(db: f64) -> f64 {
    db.clamp(MIN_TRIM_DB, MAX_TRIM_DB)
}

pub fn clamp_matrix_gain_db(db: f64) -> f64 {
    db.clamp(MIN_MATRIX_GAIN_DB, MAX_MATRIX_GAIN_DB)
}

#[derive(Debug, Clone, PartialEq)]
pub enum AtmosSpecError {
    InvalidBedChannelCount {
        count: usize,
        max: usize,
    },
    ObjectQuotaExceeded {
        count: usize,
        max: usize,
    },
    TotalChannelQuotaExceeded {
        total: usize,
        max: usize,
    },
    DuplicateObjectId {
        object_id: u16,
    },
    InvalidObjectId {
        object_id: u16,
    },
    EmptyObjectLabel {
        object_id: u16,
    },
    ObjectAzimuthOutOfRange {
        object_id: u16,
        azimuth_deg: f64,
    },
    ObjectElevationOutOfRange {
        object_id: u16,
        elevation_deg: f64,
    },
    TrimOutOfRange {
        value_db: f64,
        min_db: f64,
        max_db: f64,
    },
    MatrixGainOutOfRange {
        value_db: f64,
        min_db: f64,
        max_db: f64,
    },
    NonFiniteParameter {
        field: &'static str,
    },
    InvalidTolerance {
        tolerance_db: f64,
    },
    EmptyInputSignal,
    ZeroReferenceEnergy,
    LoudnessConservationViolated {
        delta_db: f64,
        tolerance_db: f64,
    },
}

impl fmt::Display for AtmosSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBedChannelCount { count, max } => {
                write!(f, "声床声道数量无效：当前为 {count}，上限为 {max}")
            }
            Self::ObjectQuotaExceeded { count, max } => {
                write!(f, "对象路由配额超限：当前为 {count}，上限为 {max}")
            }
            Self::TotalChannelQuotaExceeded { total, max } => {
                write!(f, "全景声总声道配额超限：当前为 {total}，上限为 {max}")
            }
            Self::DuplicateObjectId { object_id } => {
                write!(f, "存在重复的对象编号：{object_id}")
            }
            Self::InvalidObjectId { object_id } => {
                write!(f, "对象编号超出有效范围：{object_id}（有效范围为 1..=118）")
            }
            Self::EmptyObjectLabel { object_id } => {
                write!(f, "对象 {object_id} 的名称不能为空")
            }
            Self::ObjectAzimuthOutOfRange {
                object_id,
                azimuth_deg,
            } => {
                write!(
                    f,
                    "对象 {object_id} 的方位角超出范围：{azimuth_deg}（有效范围为 -180..=180）"
                )
            }
            Self::ObjectElevationOutOfRange {
                object_id,
                elevation_deg,
            } => {
                write!(
                    f,
                    "对象 {object_id} 的仰角超出范围：{elevation_deg}（有效范围为 0..=90）"
                )
            }
            Self::TrimOutOfRange {
                value_db,
                min_db,
                max_db,
            } => {
                write!(
                    f,
                    "微调增益超出允许范围：{value_db} dB（有效范围为 {min_db}..={max_db} dB）"
                )
            }
            Self::MatrixGainOutOfRange {
                value_db,
                min_db,
                max_db,
            } => {
                write!(
                    f,
                    "下混矩阵增益超出允许范围：{value_db} dB（有效范围为 {min_db}..={max_db} dB）"
                )
            }
            Self::NonFiniteParameter { field } => {
                write!(f, "参数包含非有限数值：{field}")
            }
            Self::InvalidTolerance { tolerance_db } => {
                write!(f, "响度守恒容差必须为非负有限数值：{tolerance_db}")
            }
            Self::EmptyInputSignal => write!(f, "输入声床帧不能为空"),
            Self::ZeroReferenceEnergy => write!(f, "参考输入能量为零，无法校验响度守恒"),
            Self::LoudnessConservationViolated {
                delta_db,
                tolerance_db,
            } => {
                write!(
                    f,
                    "下混响度守恒校验失败：偏差 {delta_db:.4} dB 超出容差 {tolerance_db:.4} dB"
                )
            }
        }
    }
}

impl std::error::Error for AtmosSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BedChannel {
    Left,
    Right,
    Center,
    Lfe,
    LeftSideSurround,
    RightSideSurround,
    LeftRearSurround,
    RightRearSurround,
    LeftTopSurround,
    RightTopSurround,
}

impl BedChannel {
    pub fn all() -> [Self; MAX_BED_CHANNELS] {
        [
            Self::Left,
            Self::Right,
            Self::Center,
            Self::Lfe,
            Self::LeftSideSurround,
            Self::RightSideSurround,
            Self::LeftRearSurround,
            Self::RightRearSurround,
            Self::LeftTopSurround,
            Self::RightTopSurround,
        ]
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Left => "L",
            Self::Right => "R",
            Self::Center => "C",
            Self::Lfe => "LFE",
            Self::LeftSideSurround => "LSS",
            Self::RightSideSurround => "RSS",
            Self::LeftRearSurround => "LRS",
            Self::RightRearSurround => "RRS",
            Self::LeftTopSurround => "LTS",
            Self::RightTopSurround => "RTS",
        }
    }

    pub fn is_surround(self) -> bool {
        matches!(
            self,
            Self::LeftSideSurround
                | Self::RightSideSurround
                | Self::LeftRearSurround
                | Self::RightRearSurround
        )
    }

    pub fn is_height(self) -> bool {
        matches!(self, Self::LeftTopSurround | Self::RightTopSurround)
    }

    pub fn is_lfe(self) -> bool {
        matches!(self, Self::Lfe)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OutputChannel {
    Left,
    Right,
    Center,
    Lfe,
    LeftSurround,
    RightSurround,
    LeftTotal,
    RightTotal,
}

impl OutputChannel {
    pub fn code(self) -> &'static str {
        match self {
            Self::Left => "L",
            Self::Right => "R",
            Self::Center => "C",
            Self::Lfe => "LFE",
            Self::LeftSurround => "LS",
            Self::RightSurround => "RS",
            Self::LeftTotal => "LT",
            Self::RightTotal => "RT",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DownmixFormat {
    Surround51,
    Stereo20,
    LoRo,
    LtRt,
}

impl DownmixFormat {
    pub fn code(self) -> &'static str {
        match self {
            Self::Surround51 => "5.1",
            Self::Stereo20 => "2.0",
            Self::LoRo => "LoRo",
            Self::LtRt => "LtRt",
        }
    }

    pub fn output_channels(self) -> &'static [OutputChannel] {
        match self {
            Self::Surround51 => &[
                OutputChannel::Left,
                OutputChannel::Right,
                OutputChannel::Center,
                OutputChannel::Lfe,
                OutputChannel::LeftSurround,
                OutputChannel::RightSurround,
            ],
            Self::Stereo20 | Self::LoRo => &[OutputChannel::Left, OutputChannel::Right],
            Self::LtRt => &[OutputChannel::LeftTotal, OutputChannel::RightTotal],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrimMode {
    Automatic,
    Manual,
    Bypass,
}

impl TrimMode {
    pub fn code(self) -> &'static str {
        match self {
            Self::Automatic => "auto",
            Self::Manual => "manual",
            Self::Bypass => "bypass",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ObjectRoute {
    pub object_id: u16,
    pub label: String,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub trim_db: f64,
    pub dynamic: bool,
}

impl ObjectRoute {
    pub fn new(
        object_id: u16,
        label: impl Into<String>,
        azimuth_deg: f64,
        elevation_deg: f64,
        trim_db: f64,
        dynamic: bool,
    ) -> Result<Self, AtmosSpecError> {
        let route = Self {
            object_id,
            label: label.into(),
            azimuth_deg,
            elevation_deg,
            trim_db,
            dynamic,
        };
        route.validate()?;
        Ok(route)
    }

    pub fn validate(&self) -> Result<(), AtmosSpecError> {
        if self.object_id == 0 || usize::from(self.object_id) > MAX_OBJECTS {
            return Err(AtmosSpecError::InvalidObjectId {
                object_id: self.object_id,
            });
        }
        if self.label.trim().is_empty() {
            return Err(AtmosSpecError::EmptyObjectLabel {
                object_id: self.object_id,
            });
        }
        if !self.azimuth_deg.is_finite() {
            return Err(AtmosSpecError::NonFiniteParameter {
                field: "azimuth_deg",
            });
        }
        if !(-180.0..=180.0).contains(&self.azimuth_deg) {
            return Err(AtmosSpecError::ObjectAzimuthOutOfRange {
                object_id: self.object_id,
                azimuth_deg: self.azimuth_deg,
            });
        }
        if !self.elevation_deg.is_finite() {
            return Err(AtmosSpecError::NonFiniteParameter {
                field: "elevation_deg",
            });
        }
        if !(0.0..=90.0).contains(&self.elevation_deg) {
            return Err(AtmosSpecError::ObjectElevationOutOfRange {
                object_id: self.object_id,
                elevation_deg: self.elevation_deg,
            });
        }
        validate_trim_db(self.trim_db, "object.trim_db")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutingQuotaSummary {
    pub bed_count: usize,
    pub object_count: usize,
    pub total_count: usize,
    pub remaining_objects: usize,
    pub surround_bed_count: usize,
    pub height_bed_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BedObjectRoutingSpec {
    pub active_beds: BTreeSet<BedChannel>,
    pub objects: BTreeMap<u16, ObjectRoute>,
}

impl BedObjectRoutingSpec {
    pub fn new_standard_7_1_2() -> Self {
        let mut active_beds = BTreeSet::new();
        for channel in BedChannel::all() {
            active_beds.insert(channel);
        }
        Self {
            active_beds,
            objects: BTreeMap::new(),
        }
    }

    pub fn with_beds(active_beds: BTreeSet<BedChannel>) -> Result<Self, AtmosSpecError> {
        let spec = Self {
            active_beds,
            objects: BTreeMap::new(),
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn add_object(&mut self, route: ObjectRoute) -> Result<(), AtmosSpecError> {
        route.validate()?;
        if self.objects.contains_key(&route.object_id) {
            return Err(AtmosSpecError::DuplicateObjectId {
                object_id: route.object_id,
            });
        }
        let next_objects = self.objects.len() + 1;
        if next_objects > MAX_OBJECTS {
            return Err(AtmosSpecError::ObjectQuotaExceeded {
                count: next_objects,
                max: MAX_OBJECTS,
            });
        }
        let next_total = self.active_beds.len() + next_objects;
        if next_total > MAX_TOTAL_ATMOS_CHANNELS {
            return Err(AtmosSpecError::TotalChannelQuotaExceeded {
                total: next_total,
                max: MAX_TOTAL_ATMOS_CHANNELS,
            });
        }
        self.objects.insert(route.object_id, route);
        Ok(())
    }

    pub fn remove_object(&mut self, object_id: u16) -> Option<ObjectRoute> {
        self.objects.remove(&object_id)
    }

    pub fn total_channel_count(&self) -> usize {
        self.active_beds.len() + self.objects.len()
    }

    pub fn remaining_object_quota(&self) -> usize {
        MAX_OBJECTS.saturating_sub(self.objects.len())
    }

    pub fn validate(&self) -> Result<(), AtmosSpecError> {
        let bed_count = self.active_beds.len();
        if bed_count == 0 || bed_count > MAX_BED_CHANNELS {
            return Err(AtmosSpecError::InvalidBedChannelCount {
                count: bed_count,
                max: MAX_BED_CHANNELS,
            });
        }
        let object_count = self.objects.len();
        if object_count > MAX_OBJECTS {
            return Err(AtmosSpecError::ObjectQuotaExceeded {
                count: object_count,
                max: MAX_OBJECTS,
            });
        }
        let total = bed_count + object_count;
        if total > MAX_TOTAL_ATMOS_CHANNELS {
            return Err(AtmosSpecError::TotalChannelQuotaExceeded {
                total,
                max: MAX_TOTAL_ATMOS_CHANNELS,
            });
        }
        for (&id, route) in &self.objects {
            if id != route.object_id {
                return Err(AtmosSpecError::InvalidObjectId { object_id: id });
            }
            route.validate()?;
        }
        Ok(())
    }

    pub fn summary(&self) -> RoutingQuotaSummary {
        let surround_bed_count = self
            .active_beds
            .iter()
            .filter(|ch| ch.is_surround())
            .count();
        let height_bed_count = self.active_beds.iter().filter(|ch| ch.is_height()).count();
        RoutingQuotaSummary {
            bed_count: self.active_beds.len(),
            object_count: self.objects.len(),
            total_count: self.total_channel_count(),
            remaining_objects: self.remaining_object_quota(),
            surround_bed_count,
            height_bed_count,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrimOffsets {
    pub mode: TrimMode,
    pub center_trim_db: f64,
    pub surround_trim_db: f64,
    pub height_trim_db: f64,
    pub lfe_trim_db: f64,
    pub per_bed_offset_db: BTreeMap<BedChannel, f64>,
}

impl TrimOffsets {
    pub fn neutral(mode: TrimMode) -> Self {
        Self {
            mode,
            center_trim_db: 0.0,
            surround_trim_db: 0.0,
            height_trim_db: 0.0,
            lfe_trim_db: 0.0,
            per_bed_offset_db: BTreeMap::new(),
        }
    }

    pub fn default_for_format(format: DownmixFormat) -> Self {
        match format {
            DownmixFormat::Surround51 => Self {
                mode: TrimMode::Automatic,
                center_trim_db: 0.0,
                surround_trim_db: -1.5,
                height_trim_db: -3.0,
                lfe_trim_db: 0.0,
                per_bed_offset_db: BTreeMap::new(),
            },
            DownmixFormat::Stereo20 => Self {
                mode: TrimMode::Automatic,
                center_trim_db: -3.0,
                surround_trim_db: -3.0,
                height_trim_db: -4.5,
                lfe_trim_db: -6.0,
                per_bed_offset_db: BTreeMap::new(),
            },
            DownmixFormat::LoRo => Self {
                mode: TrimMode::Automatic,
                center_trim_db: -3.0,
                surround_trim_db: -3.0,
                height_trim_db: -6.0,
                lfe_trim_db: -9.0,
                per_bed_offset_db: BTreeMap::new(),
            },
            DownmixFormat::LtRt => Self {
                mode: TrimMode::Automatic,
                center_trim_db: -3.0,
                surround_trim_db: -3.0,
                height_trim_db: -6.0,
                lfe_trim_db: -12.0,
                per_bed_offset_db: BTreeMap::new(),
            },
        }
    }

    pub fn set_bed_offset(&mut self, channel: BedChannel, db: f64) -> Result<(), AtmosSpecError> {
        validate_trim_db(db, "per_bed_offset_db")?;
        self.per_bed_offset_db.insert(channel, db);
        Ok(())
    }

    pub fn validate(&self) -> Result<(), AtmosSpecError> {
        validate_trim_db(self.center_trim_db, "center_trim_db")?;
        validate_trim_db(self.surround_trim_db, "surround_trim_db")?;
        validate_trim_db(self.height_trim_db, "height_trim_db")?;
        validate_trim_db(self.lfe_trim_db, "lfe_trim_db")?;
        for &offset_db in self.per_bed_offset_db.values() {
            validate_trim_db(offset_db, "per_bed_offset_db")?;
        }
        Ok(())
    }

    pub fn effective_trim_db(&self, channel: BedChannel) -> f64 {
        if self.mode == TrimMode::Bypass {
            return 0.0;
        }
        let base = match channel {
            BedChannel::Center => self.center_trim_db,
            BedChannel::Lfe => self.lfe_trim_db,
            BedChannel::LeftSideSurround
            | BedChannel::RightSideSurround
            | BedChannel::LeftRearSurround
            | BedChannel::RightRearSurround => self.surround_trim_db,
            BedChannel::LeftTopSurround | BedChannel::RightTopSurround => self.height_trim_db,
            BedChannel::Left | BedChannel::Right => 0.0,
        };
        let extra = self.per_bed_offset_db.get(&channel).copied().unwrap_or(0.0);
        base + extra
    }

    pub fn clamped_effective_trim_db(&self, channel: BedChannel) -> f64 {
        clamp_trim_db(self.effective_trim_db(channel))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DownmixMatrixCell {
    pub gain_db: f64,
    pub phase_invert: bool,
}

impl DownmixMatrixCell {
    pub fn linear_gain(&self) -> f64 {
        let magnitude = db_to_linear(self.gain_db);
        if self.phase_invert {
            -magnitude
        } else {
            magnitude
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DownmixMatrixSpec {
    pub format: DownmixFormat,
    pub cells: BTreeMap<(BedChannel, OutputChannel), DownmixMatrixCell>,
    pub trim_offsets: TrimOffsets,
    pub normalize_energy: bool,
}

impl DownmixMatrixSpec {
    pub fn standard(format: DownmixFormat) -> Self {
        let mut cells = BTreeMap::new();
        match format {
            DownmixFormat::Surround51 => {
                insert_cell(
                    &mut cells,
                    BedChannel::Left,
                    OutputChannel::Left,
                    0.0,
                    false,
                );
                insert_cell(
                    &mut cells,
                    BedChannel::Right,
                    OutputChannel::Right,
                    0.0,
                    false,
                );
                insert_cell(
                    &mut cells,
                    BedChannel::Center,
                    OutputChannel::Center,
                    0.0,
                    false,
                );
                insert_cell(&mut cells, BedChannel::Lfe, OutputChannel::Lfe, 0.0, false);
                insert_cell(
                    &mut cells,
                    BedChannel::LeftSideSurround,
                    OutputChannel::LeftSurround,
                    0.0,
                    false,
                );
                insert_cell(
                    &mut cells,
                    BedChannel::RightSideSurround,
                    OutputChannel::RightSurround,
                    0.0,
                    false,
                );
                insert_cell(
                    &mut cells,
                    BedChannel::LeftRearSurround,
                    OutputChannel::LeftSurround,
                    -3.0,
                    false,
                );
                insert_cell(
                    &mut cells,
                    BedChannel::RightRearSurround,
                    OutputChannel::RightSurround,
                    -3.0,
                    false,
                );
                insert_cell(
                    &mut cells,
                    BedChannel::LeftTopSurround,
                    OutputChannel::Left,
                    -4.5,
                    false,
                );
                insert_cell(
                    &mut cells,
                    BedChannel::LeftTopSurround,
                    OutputChannel::LeftSurround,
                    -4.5,
                    false,
                );
                insert_cell(
                    &mut cells,
                    BedChannel::RightTopSurround,
                    OutputChannel::Right,
                    -4.5,
                    false,
                );
                insert_cell(
                    &mut cells,
                    BedChannel::RightTopSurround,
                    OutputChannel::RightSurround,
                    -4.5,
                    false,
                );
            }
            DownmixFormat::Stereo20 | DownmixFormat::LoRo => {
                insert_cell(
                    &mut cells,
                    BedChannel::Left,
                    OutputChannel::Left,
                    0.0,
                    false,
                );
                insert_cell(
                    &mut cells,
                    BedChannel::Right,
                    OutputChannel::Right,
                    0.0,
                    false,
                );
                insert_cell(
                    &mut cells,
                    BedChannel::Center,
                    OutputChannel::Left,
                    -3.0,
                    false,
                );
                insert_cell(
                    &mut cells,
                    BedChannel::Center,
                    OutputChannel::Right,
                    -3.0,
                    false,
                );
                insert_cell(
                    &mut cells,
                    BedChannel::LeftSideSurround,
                    OutputChannel::Left,
                    -3.0,
                    false,
                );
                insert_cell(
                    &mut cells,
                    BedChannel::RightSideSurround,
                    OutputChannel::Right,
                    -3.0,
                    false,
                );
                insert_cell(
                    &mut cells,
                    BedChannel::LeftRearSurround,
                    OutputChannel::Left,
                    -4.5,
                    false,
                );
                insert_cell(
                    &mut cells,
                    BedChannel::RightRearSurround,
                    OutputChannel::Right,
                    -4.5,
                    false,
                );
                insert_cell(
                    &mut cells,
                    BedChannel::LeftTopSurround,
                    OutputChannel::Left,
                    -6.0,
                    false,
                );
                insert_cell(
                    &mut cells,
                    BedChannel::RightTopSurround,
                    OutputChannel::Right,
                    -6.0,
                    false,
                );
            }
            DownmixFormat::LtRt => {
                insert_cell(
                    &mut cells,
                    BedChannel::Left,
                    OutputChannel::LeftTotal,
                    0.0,
                    false,
                );
                insert_cell(
                    &mut cells,
                    BedChannel::Right,
                    OutputChannel::RightTotal,
                    0.0,
                    false,
                );
                insert_cell(
                    &mut cells,
                    BedChannel::Center,
                    OutputChannel::LeftTotal,
                    -3.0,
                    false,
                );
                insert_cell(
                    &mut cells,
                    BedChannel::Center,
                    OutputChannel::RightTotal,
                    -3.0,
                    false,
                );
                insert_cell(
                    &mut cells,
                    BedChannel::LeftSideSurround,
                    OutputChannel::LeftTotal,
                    -3.0,
                    true,
                );
                insert_cell(
                    &mut cells,
                    BedChannel::LeftSideSurround,
                    OutputChannel::RightTotal,
                    -3.0,
                    false,
                );
                insert_cell(
                    &mut cells,
                    BedChannel::RightSideSurround,
                    OutputChannel::LeftTotal,
                    -3.0,
                    true,
                );
                insert_cell(
                    &mut cells,
                    BedChannel::RightSideSurround,
                    OutputChannel::RightTotal,
                    -3.0,
                    false,
                );
                insert_cell(
                    &mut cells,
                    BedChannel::LeftRearSurround,
                    OutputChannel::LeftTotal,
                    -4.5,
                    true,
                );
                insert_cell(
                    &mut cells,
                    BedChannel::RightRearSurround,
                    OutputChannel::RightTotal,
                    -4.5,
                    false,
                );
                insert_cell(
                    &mut cells,
                    BedChannel::LeftTopSurround,
                    OutputChannel::LeftTotal,
                    -6.0,
                    false,
                );
                insert_cell(
                    &mut cells,
                    BedChannel::RightTopSurround,
                    OutputChannel::RightTotal,
                    -6.0,
                    false,
                );
            }
        }
        Self {
            format,
            cells,
            trim_offsets: TrimOffsets::default_for_format(format),
            normalize_energy: true,
        }
    }

    pub fn set_cell(
        &mut self,
        input: BedChannel,
        output: OutputChannel,
        gain_db: f64,
        phase_invert: bool,
    ) -> Result<(), AtmosSpecError> {
        validate_matrix_gain_db(gain_db)?;
        insert_cell(&mut self.cells, input, output, gain_db, phase_invert);
        Ok(())
    }

    pub fn set_cell_clamped(
        &mut self,
        input: BedChannel,
        output: OutputChannel,
        gain_db: f64,
        phase_invert: bool,
    ) -> Result<f64, AtmosSpecError> {
        if !gain_db.is_finite() {
            return Err(AtmosSpecError::NonFiniteParameter { field: "gain_db" });
        }
        let clamped = clamp_matrix_gain_db(gain_db);
        insert_cell(&mut self.cells, input, output, clamped, phase_invert);
        Ok(clamped)
    }

    pub fn effective_linear_gain(&self, input: BedChannel, output: OutputChannel) -> f64 {
        let Some(cell) = self.cells.get(&(input, output)) else {
            return 0.0;
        };
        let trim_db = self.trim_offsets.clamped_effective_trim_db(input);
        let combined_db = clamp_matrix_gain_db(cell.gain_db + trim_db);
        let magnitude = db_to_linear(combined_db);
        if cell.phase_invert {
            -magnitude
        } else {
            magnitude
        }
    }

    pub fn validate(&self) -> Result<(), AtmosSpecError> {
        self.trim_offsets.validate()?;
        for cell in self.cells.values() {
            validate_matrix_gain_db(cell.gain_db)?;
        }
        Ok(())
    }

    pub fn downmix_frame(
        &self,
        input_frame: &BTreeMap<BedChannel, f64>,
    ) -> Result<BTreeMap<OutputChannel, f64>, AtmosSpecError> {
        self.validate()?;
        if input_frame.is_empty() {
            return Err(AtmosSpecError::EmptyInputSignal);
        }
        for &sample in input_frame.values() {
            if !sample.is_finite() {
                return Err(AtmosSpecError::NonFiniteParameter {
                    field: "input_sample",
                });
            }
        }
        let mut output_frame = BTreeMap::new();
        for &out_ch in self.format.output_channels() {
            output_frame.insert(out_ch, 0.0);
        }
        for (&(in_ch, out_ch), _) in &self.cells {
            if let Some(&sample) = input_frame.get(&in_ch)
                && let Some(acc) = output_frame.get_mut(&out_ch)
            {
                *acc += sample * self.effective_linear_gain(in_ch, out_ch);
            }
        }
        if self.normalize_energy {
            let in_energy = frame_energy(input_frame.values().copied());
            let out_energy = frame_energy(output_frame.values().copied());
            if in_energy > MIN_LINEAR_ENERGY && out_energy > MIN_LINEAR_ENERGY {
                let scale = (in_energy / out_energy).sqrt();
                for value in output_frame.values_mut() {
                    *value *= scale;
                }
            }
        }
        Ok(output_frame)
    }

    pub fn total_matrix_energy(&self) -> f64 {
        let mut sum = 0.0;
        for &(in_ch, out_ch) in self.cells.keys() {
            let gain = self.effective_linear_gain(in_ch, out_ch);
            sum += gain * gain;
        }
        sum
    }

    pub fn loudness_conservation_report(
        &self,
        input_frame: &BTreeMap<BedChannel, f64>,
        tolerance_db: f64,
    ) -> Result<LoudnessReport, AtmosSpecError> {
        if !tolerance_db.is_finite() || tolerance_db < 0.0 {
            return Err(AtmosSpecError::InvalidTolerance { tolerance_db });
        }
        let output_frame = self.downmix_frame(input_frame)?;
        let input_energy = frame_energy(input_frame.values().copied());
        if input_energy <= MIN_LINEAR_ENERGY {
            return Err(AtmosSpecError::ZeroReferenceEnergy);
        }
        let output_energy = frame_energy(output_frame.values().copied());
        let input_loudness_db = power_to_db(input_energy);
        let output_loudness_db = power_to_db(output_energy);
        let delta_db = output_loudness_db - input_loudness_db;
        let conserved = delta_db.abs() <= tolerance_db;
        Ok(LoudnessReport {
            input_energy,
            output_energy,
            input_loudness_db,
            output_loudness_db,
            delta_db,
            tolerance_db,
            conserved,
        })
    }

    pub fn fingerprint(&self, routing: &BedObjectRoutingSpec) -> String {
        let mut hash = FNV_OFFSET_BASIS;
        hash_str(&mut hash, self.format.code());
        hash_str(&mut hash, self.trim_offsets.mode.code());
        hash_bool(&mut hash, self.normalize_energy);
        hash_f64(&mut hash, self.trim_offsets.center_trim_db);
        hash_f64(&mut hash, self.trim_offsets.surround_trim_db);
        hash_f64(&mut hash, self.trim_offsets.height_trim_db);
        hash_f64(&mut hash, self.trim_offsets.lfe_trim_db);
        for (&ch, &offset) in &self.trim_offsets.per_bed_offset_db {
            hash_str(&mut hash, ch.code());
            hash_f64(&mut hash, offset);
        }
        for (&(in_ch, out_ch), cell) in &self.cells {
            hash_str(&mut hash, in_ch.code());
            hash_str(&mut hash, out_ch.code());
            hash_f64(&mut hash, cell.gain_db);
            hash_bool(&mut hash, cell.phase_invert);
        }
        for &bed in &routing.active_beds {
            hash_str(&mut hash, bed.code());
        }
        for (&id, route) in &routing.objects {
            hash_bytes(&mut hash, &id.to_le_bytes());
            hash_str(&mut hash, &route.label);
            hash_f64(&mut hash, route.azimuth_deg);
            hash_f64(&mut hash, route.elevation_deg);
            hash_f64(&mut hash, route.trim_db);
            hash_bool(&mut hash, route.dynamic);
        }
        format!("atmos-spec:{hash:016x}")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoudnessReport {
    pub input_energy: f64,
    pub output_energy: f64,
    pub input_loudness_db: f64,
    pub output_loudness_db: f64,
    pub delta_db: f64,
    pub tolerance_db: f64,
    pub conserved: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpatialTrimDownmixEvaluation {
    pub format: DownmixFormat,
    pub quota: RoutingQuotaSummary,
    pub output_frame: BTreeMap<OutputChannel, f64>,
    pub loudness: LoudnessReport,
    pub fingerprint: String,
}

pub fn evaluate_spec(
    routing: &BedObjectRoutingSpec,
    matrix: &DownmixMatrixSpec,
    input_frame: &BTreeMap<BedChannel, f64>,
    tolerance_db: f64,
) -> Result<SpatialTrimDownmixEvaluation, AtmosSpecError> {
    routing.validate()?;
    let output_frame = matrix.downmix_frame(input_frame)?;
    let loudness = matrix.loudness_conservation_report(input_frame, tolerance_db)?;
    if !loudness.conserved {
        return Err(AtmosSpecError::LoudnessConservationViolated {
            delta_db: loudness.delta_db,
            tolerance_db: loudness.tolerance_db,
        });
    }
    let fingerprint = matrix.fingerprint(routing);
    Ok(SpatialTrimDownmixEvaluation {
        format: matrix.format,
        quota: routing.summary(),
        output_frame,
        loudness,
        fingerprint,
    })
}

fn insert_cell(
    cells: &mut BTreeMap<(BedChannel, OutputChannel), DownmixMatrixCell>,
    input: BedChannel,
    output: OutputChannel,
    gain_db: f64,
    phase_invert: bool,
) {
    cells.insert(
        (input, output),
        DownmixMatrixCell {
            gain_db,
            phase_invert,
        },
    );
}

fn validate_trim_db(value_db: f64, field: &'static str) -> Result<(), AtmosSpecError> {
    if !value_db.is_finite() {
        return Err(AtmosSpecError::NonFiniteParameter { field });
    }
    if !(MIN_TRIM_DB..=MAX_TRIM_DB).contains(&value_db) {
        return Err(AtmosSpecError::TrimOutOfRange {
            value_db,
            min_db: MIN_TRIM_DB,
            max_db: MAX_TRIM_DB,
        });
    }
    Ok(())
}

fn validate_matrix_gain_db(value_db: f64) -> Result<(), AtmosSpecError> {
    if !value_db.is_finite() {
        return Err(AtmosSpecError::NonFiniteParameter { field: "gain_db" });
    }
    if !(MIN_MATRIX_GAIN_DB..=MAX_MATRIX_GAIN_DB).contains(&value_db) {
        return Err(AtmosSpecError::MatrixGainOutOfRange {
            value_db,
            min_db: MIN_MATRIX_GAIN_DB,
            max_db: MAX_MATRIX_GAIN_DB,
        });
    }
    Ok(())
}

fn frame_energy(samples: impl Iterator<Item = f64>) -> f64 {
    samples.map(|s| s * s).sum()
}

fn power_to_db(power: f64) -> f64 {
    10.0 * power.max(MIN_LINEAR_ENERGY).log10()
}

fn hash_bytes(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn hash_str(hash: &mut u64, value: &str) {
    hash_bytes(hash, value.as_bytes());
    hash_bytes(hash, &[0xff]);
}

fn hash_bool(hash: &mut u64, value: bool) {
    hash_bytes(hash, &[u8::from(value)]);
}

fn hash_f64(hash: &mut u64, value: f64) {
    let normalized = if value == 0.0 { 0.0 } else { value };
    hash_bytes(hash, &normalized.to_bits().to_le_bytes());
}

#[cfg(test)]
mod tests;
