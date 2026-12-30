use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::id::{BusId, TrackId};

pub const MIN_SIDECHAIN_SOURCE_GAIN_DB: f64 = -24.0;
pub const MAX_SIDECHAIN_SOURCE_GAIN_DB: f64 = 24.0;
pub const MIN_SIDECHAIN_FILTER_HZ: f64 = 20.0;
pub const MAX_SIDECHAIN_FILTER_HZ: f64 = 18_000.0;
pub const MIN_SIDECHAIN_FILTER_Q: f64 = 0.3;
pub const MAX_SIDECHAIN_FILTER_Q: f64 = 12.0;
pub const MIN_PARALLEL_DRY_WET: f64 = 0.0;
pub const MAX_PARALLEL_DRY_WET: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case")]
pub enum SidechainNodeId {
    Track(TrackId),
    Bus(BusId),
}

impl SidechainNodeId {
    pub fn display_label_zh(self) -> String {
        match self {
            Self::Track(id) => format!("轨道 {}", id.get()),
            Self::Bus(id) => format!("总线 {}", id.get()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SidechainTapPoint {
    PreFader,
    #[default]
    PostFader,
    PostFx,
}

impl SidechainTapPoint {
    pub const ALL: [Self; 3] = [Self::PreFader, Self::PostFader, Self::PostFx];

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::PreFader => "推子前",
            Self::PostFader => "推子后",
            Self::PostFx => "效果器后",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SidechainFilterMode {
    #[default]
    Off,
    HighPass,
    BandPass,
}

impl SidechainFilterMode {
    pub const ALL: [Self; 3] = [Self::Off, Self::HighPass, Self::BandPass];

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "直通",
            Self::HighPass => "高通滤波",
            Self::BandPass => "带通滤波",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SidechainFilterSpec {
    pub mode: SidechainFilterMode,
    pub cutoff_hz: f64,
    pub q: f64,
}

impl Default for SidechainFilterSpec {
    fn default() -> Self {
        Self {
            mode: SidechainFilterMode::HighPass,
            cutoff_hz: 120.0,
            q: 0.707,
        }
    }
}

impl SidechainFilterSpec {
    pub fn validate(&self) -> Result<(), SidechainRoutingError> {
        if !self.cutoff_hz.is_finite()
            || !(MIN_SIDECHAIN_FILTER_HZ..=MAX_SIDECHAIN_FILTER_HZ).contains(&self.cutoff_hz)
        {
            return Err(SidechainRoutingError::InvalidParam {
                field: "侧链滤波频率",
                detail: format!(
                    "频率 {:.1} Hz 超出有效范围（{:.0}–{:.0} Hz）",
                    self.cutoff_hz, MIN_SIDECHAIN_FILTER_HZ, MAX_SIDECHAIN_FILTER_HZ
                ),
            });
        }
        if !self.q.is_finite()
            || !(MIN_SIDECHAIN_FILTER_Q..=MAX_SIDECHAIN_FILTER_Q).contains(&self.q)
        {
            return Err(SidechainRoutingError::InvalidParam {
                field: "侧链滤波带宽",
                detail: format!(
                    "带宽值 {:.2} 超出有效范围（{:.1}–{:.1}）",
                    self.q, MIN_SIDECHAIN_FILTER_Q, MAX_SIDECHAIN_FILTER_Q
                ),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SidechainKeyRoute {
    pub id: u64,
    pub source: SidechainNodeId,
    pub target: SidechainNodeId,
    pub target_fx_slot: usize,
    pub tap_point: SidechainTapPoint,
    pub source_gain_db: f64,
    pub filter: SidechainFilterSpec,
    pub key_listen: bool,
    pub enabled: bool,
}

impl SidechainKeyRoute {
    pub fn validate(&self) -> Result<(), SidechainRoutingError> {
        if self.source == self.target {
            return Err(SidechainRoutingError::SelfLoop { node: self.source });
        }
        if !self.source_gain_db.is_finite()
            || !(MIN_SIDECHAIN_SOURCE_GAIN_DB..=MAX_SIDECHAIN_SOURCE_GAIN_DB)
                .contains(&self.source_gain_db)
        {
            return Err(SidechainRoutingError::InvalidParam {
                field: "侧链源增益",
                detail: format!(
                    "增益 {:.1} dB 超出有效范围（{:.0} 至 +{:.0} dB）",
                    self.source_gain_db, MIN_SIDECHAIN_SOURCE_GAIN_DB, MAX_SIDECHAIN_SOURCE_GAIN_DB
                ),
            });
        }
        self.filter.validate()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParallelBusPresetKind {
    DrumParallelCompression,
    VocalParallelExcitement,
    BassHighFreqDrive,
}

impl ParallelBusPresetKind {
    pub const ALL: [Self; 3] = [
        Self::DrumParallelCompression,
        Self::VocalParallelExcitement,
        Self::BassHighFreqDrive,
    ];

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::DrumParallelCompression => "鼓组并行压缩",
            Self::VocalParallelExcitement => "人声并行激励",
            Self::BassHighFreqDrive => "贝斯高频失真",
        }
    }

    pub const fn summary_zh(self) -> &'static str {
        match self {
            Self::DrumParallelCompression => "纽约风格重压缩并行总线，增强鼓组冲击力与密度",
            Self::VocalParallelExcitement => "高频激励与轻度压缩并行总线，提升人声通透度与靠前感",
            Self::BassHighFreqDrive => "低频直通与中高频染色分流，增强贝斯穿透力而不损下潜",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParallelBusRoute {
    pub bus_id: BusId,
    pub name: String,
    pub preset: ParallelBusPresetKind,
    pub source_tracks: Vec<TrackId>,
    pub tap_point: SidechainTapPoint,
    pub dry_wet_mix: f64,
    pub solo_safe: bool,
    pub phase_invert: bool,
    pub send_gain_db: f64,
    pub filter: SidechainFilterSpec,
    pub expected_latency_samples: usize,
}

impl ParallelBusRoute {
    pub fn validate(&self) -> Result<(), SidechainRoutingError> {
        if self.source_tracks.is_empty() {
            return Err(SidechainRoutingError::EmptySourceTracks);
        }
        if !self.dry_wet_mix.is_finite()
            || !(MIN_PARALLEL_DRY_WET..=MAX_PARALLEL_DRY_WET).contains(&self.dry_wet_mix)
        {
            return Err(SidechainRoutingError::InvalidParam {
                field: "干湿混合比",
                detail: format!(
                    "混合比 {:.2} 超出有效范围（{:.1}–{:.1}）",
                    self.dry_wet_mix, MIN_PARALLEL_DRY_WET, MAX_PARALLEL_DRY_WET
                ),
            });
        }
        if !self.send_gain_db.is_finite()
            || !(MIN_SIDECHAIN_SOURCE_GAIN_DB..=MAX_SIDECHAIN_SOURCE_GAIN_DB)
                .contains(&self.send_gain_db)
        {
            return Err(SidechainRoutingError::InvalidParam {
                field: "并行发送增益",
                detail: format!(
                    "发送增益 {:.1} dB 超出有效范围（{:.0} 至 +{:.0} dB）",
                    self.send_gain_db, MIN_SIDECHAIN_SOURCE_GAIN_DB, MAX_SIDECHAIN_SOURCE_GAIN_DB
                ),
            });
        }
        self.filter.validate()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SidechainRoutingError {
    #[error("检测到侧链直接自环：{} 不能将自身设为侧链键控源", node.display_label_zh())]
    SelfLoop { node: SidechainNodeId },
    #[error("检测到多跳侧链环路，已拦截闭环路由：{summary}")]
    CycleDetected {
        path: Vec<SidechainNodeId>,
        summary: String,
    },
    #[error(
        "目标 {} 的第 {} 号效果器槽位已存在相同侧链源 {}",
        target.display_label_zh(),
        target_fx_slot + 1,
        source_node.display_label_zh()
    )]
    DuplicateRoute {
        source_node: SidechainNodeId,
        target: SidechainNodeId,
        target_fx_slot: usize,
    },
    #[error("未找到编号为 {0} 的侧链路由")]
    RouteNotFound(u64),
    #[error("未找到编号为 {} 的并行总线", .0.get())]
    ParallelBusNotFound(BusId),
    #[error("请至少选择一个源轨道后再创建并行总线")]
    EmptySourceTracks,
    #[error("{field}无效：{detail}")]
    InvalidParam { field: &'static str, detail: String },
}
