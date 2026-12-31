pub const MID_SIDE_BAND_MATRIX_EXTRA_FIELD_KEY: &str = "mid_side_band_matrix_v1";
pub const MID_SIDE_BAND_MATRIX_SCHEMA_VERSION: u16 = 1;
pub const MAX_BAND_COUNT: usize = 16;
pub const DEFAULT_BAND_COUNT: usize = 4;
pub const MAX_STEM_ROUTES: usize = 32;
pub const MAX_ROUTING_SNAPSHOTS: usize = 32;

pub const MIN_FREQ_HZ: f32 = 20.0;
pub const MAX_FREQ_HZ: f32 = 24_000.0;
pub const MIN_GAIN_DB: f32 = -60.0;
pub const MAX_GAIN_DB: f32 = 12.0;
pub const MIN_PAN: f32 = -1.0;
pub const MAX_PAN: f32 = 1.0;
pub const MIN_STEREO_WIDTH: f32 = 0.0;
pub const MAX_STEREO_WIDTH: f32 = 2.0;
pub const MIN_PHASE_OFFSET_DEG: f32 = -180.0;
pub const MAX_PHASE_OFFSET_DEG: f32 = 180.0;

pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("title", "中侧频段矩阵与分轨路由"),
    (
        "subtitle",
        "按频段独立调节中置与侧边增益、声像、宽度及分轨去向",
    ),
    ("slot_bypass", "原始干声"),
    ("slot_a", "矩阵方案 A"),
    ("slot_b", "矩阵方案 B"),
    ("channel_mid", "中置通道"),
    ("channel_side", "侧边通道"),
    ("lane_harmonic_mid", "谐波 · 中置"),
    ("lane_harmonic_side", "谐波 · 侧边"),
    ("lane_percussive_mid", "瞬态 · 中置"),
    ("lane_percussive_side", "瞬态 · 侧边"),
    ("lane_residual_mid", "残余 · 中置"),
    ("lane_residual_side", "残余 · 侧边"),
    ("band_sub", "超低频段"),
    ("band_low_mid", "中低频段"),
    ("band_high_mid", "中高频段"),
    ("band_air", "空气频段"),
    ("dest_master", "主输出总线"),
    ("dest_sub_bus", "子总线"),
    ("dest_direct_out", "分轨直出"),
    ("dest_sidechain", "侧链发送"),
    ("btn_undo", "撤销"),
    ("btn_redo", "重做"),
    ("btn_rollback", "回滚快照"),
    ("btn_copy_a_to_b", "复制到方案 B"),
    ("btn_swap_ab", "交换 A/B"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum StemLane {
    HarmonicMid,
    HarmonicSide,
    PercussiveMid,
    PercussiveSide,
    ResidualMid,
    ResidualSide,
}

impl StemLane {
    pub const ALL: [Self; 6] = [
        Self::HarmonicMid,
        Self::HarmonicSide,
        Self::PercussiveMid,
        Self::PercussiveSide,
        Self::ResidualMid,
        Self::ResidualSide,
    ];

    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Self::HarmonicMid => 0,
            Self::HarmonicSide => 1,
            Self::PercussiveMid => 2,
            Self::PercussiveSide => 3,
            Self::ResidualMid => 4,
            Self::ResidualSide => 5,
        }
    }

    #[must_use]
    pub const fn from_code(code: u8) -> Option<Self> {
        match code {
            0 => Some(Self::HarmonicMid),
            1 => Some(Self::HarmonicSide),
            2 => Some(Self::PercussiveMid),
            3 => Some(Self::PercussiveSide),
            4 => Some(Self::ResidualMid),
            5 => Some(Self::ResidualSide),
            _ => None,
        }
    }

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::HarmonicMid => "谐波 · 中置",
            Self::HarmonicSide => "谐波 · 侧边",
            Self::PercussiveMid => "瞬态 · 中置",
            Self::PercussiveSide => "瞬态 · 侧边",
            Self::ResidualMid => "残余 · 中置",
            Self::ResidualSide => "残余 · 侧边",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MsChannel {
    Mid,
    Side,
}

impl MsChannel {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Mid => "中置通道",
            Self::Side => "侧边通道",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditionSlot {
    BypassDry,
    SlotA,
    SlotB,
}

impl AuditionSlot {
    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Self::BypassDry => 0,
            Self::SlotA => 1,
            Self::SlotB => 2,
        }
    }

    #[must_use]
    pub const fn from_code(code: u8) -> Option<Self> {
        match code {
            0 => Some(Self::BypassDry),
            1 => Some(Self::SlotA),
            2 => Some(Self::SlotB),
            _ => None,
        }
    }

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::BypassDry => "原始干声",
            Self::SlotA => "矩阵方案 A",
            Self::SlotB => "矩阵方案 B",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RouteDestination {
    Master,
    SubBus(u16),
    DirectStemOut(u16),
    SidechainSend(u16),
}

impl RouteDestination {
    #[must_use]
    pub fn label_zh(self) -> String {
        match self {
            Self::Master => "主输出总线".to_string(),
            Self::SubBus(idx) => format!("子总线 #{idx}"),
            Self::DirectStemOut(idx) => format!("分轨直出 #{idx}"),
            Self::SidechainSend(idx) => format!("侧链发送 #{idx}"),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MatrixBandConfig {
    pub band_id: u32,
    pub label: String,
    pub low_hz: f32,
    pub high_hz: f32,
    pub mid_gain_db: f32,
    pub side_gain_db: f32,
    pub stereo_width: f32,
    pub mid_pan: f32,
    pub side_pan: f32,
    pub side_phase_deg: f32,
    pub side_phase_invert: bool,
    pub mid_muted: bool,
    pub side_muted: bool,
    pub mid_solo: bool,
    pub side_solo: bool,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StemRouteRule {
    pub route_id: u32,
    pub source_lane: StemLane,
    pub band_id: Option<u32>,
    pub destination: RouteDestination,
    pub send_gain_db: f32,
    pub pan: f32,
    pub muted: bool,
    pub solo: bool,
    pub phase_invert: bool,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MatrixSnapshot {
    pub snapshot_id: u64,
    pub label: String,
    pub active_slot: AuditionSlot,
    pub slot_a_bands: Vec<MatrixBandConfig>,
    pub slot_b_bands: Vec<MatrixBandConfig>,
    pub slot_a_routes: Vec<StemRouteRule>,
    pub slot_b_routes: Vec<StemRouteRule>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MidSideBandMatrixState {
    pub schema_version: u16,
    pub matrix_id: u64,
    pub active_slot: AuditionSlot,
    pub slot_a_bands: Vec<MatrixBandConfig>,
    pub slot_b_bands: Vec<MatrixBandConfig>,
    pub slot_a_routes: Vec<StemRouteRule>,
    pub slot_b_routes: Vec<StemRouteRule>,
    pub undo_stack: Vec<MatrixSnapshot>,
    pub redo_stack: Vec<MatrixSnapshot>,
    pub next_snapshot_id: u64,
}
