use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SpeakerSetId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MonitorSourceId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpeakerLayout {
    Mono,
    Stereo,
    Lcr,
    Quad,
    Surround51,
    Surround71,
    Atmos714,
}

impl SpeakerLayout {
    pub fn channel_count(&self) -> usize {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Lcr => 3,
            Self::Quad => 4,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
            Self::Atmos714 => 12,
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Mono => "单声道",
            Self::Stereo => "立体声",
            Self::Lcr => "左中右三声道",
            Self::Quad => "四声道环绕",
            Self::Surround51 => "5.1 环绕声",
            Self::Surround71 => "7.1 环绕声",
            Self::Atmos714 => "7.1.4 全景声",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerSetSpec {
    pub id: SpeakerSetId,
    pub name: String,
    pub layout: SpeakerLayout,
    pub trim_db: f64,
    pub delay_ms: f64,
    pub enabled: bool,
    pub output_bus_start: u16,
    pub subwoofer_enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MonitorSourceKind {
    MainMix,
    CueMix,
    Stem,
    ExternalInput,
    ReferenceTrack,
    ClickTrack,
}

impl MonitorSourceKind {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::MainMix => "主混音总线",
            Self::CueMix => "返听提示总线",
            Self::Stem => "分轨编组",
            Self::ExternalInput => "外部输入",
            Self::ReferenceTrack => "参考曲目",
            Self::ClickTrack => "节拍器轨",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorSourceSpec {
    pub id: MonitorSourceId,
    pub name: String,
    pub kind: MonitorSourceKind,
    pub trim_db: f64,
    pub mono_sum_allowed: bool,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TalkbackMode {
    Disabled,
    Momentary,
    Latch,
    AutoOnStop,
    AutoOnRecordStop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TalkbackTarget {
    SpeakerSet(SpeakerSetId),
    CueBus(u16),
    SlateTrack(u16),
}

#[derive(Debug, Clone, PartialEq)]
pub struct TalkbackSpec {
    pub mode: TalkbackMode,
    pub mic_gain_db: f64,
    pub dim_amount_db: f64,
    pub auto_dim_control_room: bool,
    pub targets: BTreeSet<TalkbackTarget>,
    pub high_pass_hz: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
}

impl Default for TalkbackSpec {
    fn default() -> Self {
        Self {
            mode: TalkbackMode::Momentary,
            mic_gain_db: 0.0,
            dim_amount_db: -20.0,
            auto_dim_control_room: true,
            targets: BTreeSet::new(),
            high_pass_hz: 120.0,
            attack_ms: 5.0,
            release_ms: 120.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DimSpec {
    pub dim_db: f64,
    pub manual_dim_enabled: bool,
    pub talkback_dim_enabled: bool,
    pub cue_talkback_dim_enabled: bool,
    pub fade_ms: f64,
}

impl Default for DimSpec {
    fn default() -> Self {
        Self {
            dim_db: -20.0,
            manual_dim_enabled: true,
            talkback_dim_enabled: true,
            cue_talkback_dim_enabled: true,
            fade_ms: 25.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MonitorMode {
    Normal,
    MonoSum,
    MidOnly,
    SideOnly,
    LeftToBoth,
    RightToBoth,
    PhaseInvertLeft,
    PhaseInvertRight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RoutingPolicy {
    ExclusiveSpeakerSet,
    AdditiveSpeakerSets,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixRouteEntry {
    pub source_id: MonitorSourceId,
    pub speaker_set_id: SpeakerSetId,
    pub gain_db: f64,
    pub active: bool,
    pub crossfeed_allowed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorSnapshot {
    pub name: String,
    pub active_speakers: BTreeSet<SpeakerSetId>,
    pub active_sources: BTreeSet<MonitorSourceId>,
    pub master_level_db: f64,
    pub monitor_mode: MonitorMode,
    pub muted: bool,
    pub manual_dim: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorMatrixState {
    pub active_speakers: BTreeSet<SpeakerSetId>,
    pub active_sources: BTreeSet<MonitorSourceId>,
    pub master_level_db: f64,
    pub reference_level_db: f64,
    pub reference_locked: bool,
    pub monitor_mode: MonitorMode,
    pub muted: bool,
    pub manual_dim: bool,
    pub subwoofer_mute: bool,
    pub talkback_engaged: bool,
    pub slate_active: bool,
    pub transport_playing: bool,
    pub transport_recording: bool,
}

impl Default for MonitorMatrixState {
    fn default() -> Self {
        Self {
            active_speakers: BTreeSet::new(),
            active_sources: BTreeSet::new(),
            master_level_db: 0.0,
            reference_level_db: -18.0,
            reference_locked: false,
            monitor_mode: MonitorMode::Normal,
            muted: false,
            manual_dim: false,
            subwoofer_mute: false,
            talkback_engaged: false,
            slate_active: false,
            transport_playing: false,
            transport_recording: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerGainEvaluation {
    pub speaker_set_id: SpeakerSetId,
    pub effective_gain_db: f64,
    pub effective_gain_linear: f64,
    pub delay_ms: f64,
    pub muted: bool,
    pub subwoofer_active: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GainEvaluation {
    pub talkback_active: bool,
    pub dim_applied: bool,
    pub dim_attenuation_db: f64,
    pub base_level_db: f64,
    pub control_room_muted: bool,
    pub speaker_gains: BTreeMap<SpeakerSetId, SpeakerGainEvaluation>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatrixSummary {
    pub speaker_count: usize,
    pub enabled_speaker_count: usize,
    pub source_count: usize,
    pub enabled_source_count: usize,
    pub route_count: usize,
    pub active_route_count: usize,
    pub talkback_target_count: usize,
    pub snapshot_count: usize,
    pub bus_overlap_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MonitorMatrixError {
    EmptySpeakerName(SpeakerSetId),
    SpeakerIdMismatch(SpeakerSetId, SpeakerSetId),
    SpeakerNotFound(SpeakerSetId),
    SpeakerDisabled(SpeakerSetId),
    EmptySourceName(MonitorSourceId),
    SourceIdMismatch(MonitorSourceId, MonitorSourceId),
    SourceNotFound(MonitorSourceId),
    SourceDisabled(MonitorSourceId),
    RouteKeyMismatch(MonitorSourceId, SpeakerSetId),
    RouteMissingReference,
    InvalidGainDb {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    InvalidDelayMs {
        value: f64,
        min: f64,
        max: f64,
    },
    InvalidFrequencyHz {
        value: f64,
        min: f64,
        max: f64,
    },
    InvalidTimeMs {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    InvalidMaxActiveLimit(&'static str),
    OutputBusOverlap {
        first: SpeakerSetId,
        second: SpeakerSetId,
        start: u16,
        end: u16,
    },
    MaxActiveSpeakersExceeded {
        limit: usize,
    },
    MaxActiveSourcesExceeded {
        limit: usize,
    },
    TalkbackTargetSpeakerMissing(SpeakerSetId),
    EmptySnapshotName,
    SnapshotNotFound(String),
    SnapshotInvalidReference(String),
    ReferenceLevelLocked,
}

impl fmt::Display for MonitorMatrixError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptySpeakerName(id) => {
                write!(f, "音箱组 {} 的名称不能为空", id.0)
            }
            Self::SpeakerIdMismatch(key, inner) => {
                write!(f, "音箱组键 {} 与内部编号 {} 不一致", key.0, inner.0)
            }
            Self::SpeakerNotFound(id) => {
                write!(f, "未找到编号为 {} 的音箱组", id.0)
            }
            Self::SpeakerDisabled(id) => {
                write!(f, "音箱组 {} 处于禁用状态，无法激活", id.0)
            }
            Self::EmptySourceName(id) => {
                write!(f, "监听源 {} 的名称不能为空", id.0)
            }
            Self::SourceIdMismatch(key, inner) => {
                write!(f, "监听源键 {} 与内部编号 {} 不一致", key.0, inner.0)
            }
            Self::SourceNotFound(id) => {
                write!(f, "未找到编号为 {} 的监听源", id.0)
            }
            Self::SourceDisabled(id) => {
                write!(f, "监听源 {} 处于禁用状态，无法激活", id.0)
            }
            Self::RouteKeyMismatch(src, spk) => {
                write!(f, "路由键 ({}, {}) 与内部编号不一致", src.0, spk.0)
            }
            Self::RouteMissingReference => {
                write!(f, "路由条目引用了不存在的监听源或音箱组")
            }
            Self::InvalidGainDb {
                field,
                value,
                min,
                max,
            } => {
                write!(
                    f,
                    "字段 {field} 的增益值 {value} dB 非法，必须在 {min} 到 {max} 之间且为有限数值"
                )
            }
            Self::InvalidDelayMs { value, min, max } => {
                write!(
                    f,
                    "音箱延时 {value} ms 非法，必须在 {min} 到 {max} 之间且为有限数值"
                )
            }
            Self::InvalidFrequencyHz { value, min, max } => {
                write!(
                    f,
                    "高通频率 {value} Hz 非法，必须在 {min} 到 {max} 之间且为有限数值"
                )
            }
            Self::InvalidTimeMs {
                field,
                value,
                min,
                max,
            } => {
                write!(
                    f,
                    "字段 {field} 的时间值 {value} ms 非法，必须在 {min} 到 {max} 之间且为有限数值"
                )
            }
            Self::InvalidMaxActiveLimit(field) => {
                write!(f, "并发激活上限字段 {field} 必须至少为 1")
            }
            Self::OutputBusOverlap {
                first,
                second,
                start,
                end,
            } => {
                write!(
                    f,
                    "音箱组 {} 与 {} 的输出总线存在重叠区间 [{start}, {end})",
                    first.0, second.0
                )
            }
            Self::MaxActiveSpeakersExceeded { limit } => {
                write!(f, "同时激活的音箱组数量超过上限 {limit}")
            }
            Self::MaxActiveSourcesExceeded { limit } => {
                write!(f, "同时激活的监听源数量超过上限 {limit}")
            }
            Self::TalkbackTargetSpeakerMissing(id) => {
                write!(f, "对讲目标引用了不存在的音箱组 {}", id.0)
            }
            Self::EmptySnapshotName => {
                write!(f, "监听快照名称不能为空")
            }
            Self::SnapshotNotFound(name) => {
                write!(f, "未找到名为 {name} 的监听快照")
            }
            Self::SnapshotInvalidReference(name) => {
                write!(f, "监听快照 {name} 引用了不存在的监听源或音箱组")
            }
            Self::ReferenceLevelLocked => {
                write!(f, "当前已锁定参考监听电平，无法直接修改主电平")
            }
        }
    }
}

impl std::error::Error for MonitorMatrixError {}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() || db <= -120.0 {
        return 0.0;
    }
    10.0_f64.powf(db / 20.0)
}

fn check_gain_db(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), MonitorMatrixError> {
    if !value.is_finite() || value < min || value > max {
        return Err(MonitorMatrixError::InvalidGainDb {
            field,
            value,
            min,
            max,
        });
    }
    Ok(())
}

fn check_time_ms(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), MonitorMatrixError> {
    if !value.is_finite() || value < min || value > max {
        return Err(MonitorMatrixError::InvalidTimeMs {
            field,
            value,
            min,
            max,
        });
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorMatrixSpec {
    pub speakers: BTreeMap<SpeakerSetId, SpeakerSetSpec>,
    pub sources: BTreeMap<MonitorSourceId, MonitorSourceSpec>,
    pub routes: BTreeMap<(MonitorSourceId, SpeakerSetId), MatrixRouteEntry>,
    pub talkback: TalkbackSpec,
    pub dim: DimSpec,
    pub routing_policy: RoutingPolicy,
    pub max_active_speakers: usize,
    pub max_active_sources: usize,
    pub snapshots: BTreeMap<String, MonitorSnapshot>,
}

impl Default for MonitorMatrixSpec {
    fn default() -> Self {
        Self {
            speakers: BTreeMap::new(),
            sources: BTreeMap::new(),
            routes: BTreeMap::new(),
            talkback: TalkbackSpec::default(),
            dim: DimSpec::default(),
            routing_policy: RoutingPolicy::ExclusiveSpeakerSet,
            max_active_speakers: 1,
            max_active_sources: 2,
            snapshots: BTreeMap::new(),
        }
    }
}

impl MonitorMatrixSpec {
    pub fn validate(&self) -> Result<(), MonitorMatrixError> {
        if self.max_active_speakers == 0 {
            return Err(MonitorMatrixError::InvalidMaxActiveLimit(
                "max_active_speakers",
            ));
        }
        if self.max_active_sources == 0 {
            return Err(MonitorMatrixError::InvalidMaxActiveLimit(
                "max_active_sources",
            ));
        }

        for (id, spec) in &self.speakers {
            if *id != spec.id {
                return Err(MonitorMatrixError::SpeakerIdMismatch(*id, spec.id));
            }
            if spec.name.trim().is_empty() {
                return Err(MonitorMatrixError::EmptySpeakerName(*id));
            }
            check_gain_db("speaker.trim_db", spec.trim_db, -24.0, 12.0)?;
            if !spec.delay_ms.is_finite() || spec.delay_ms < 0.0 || spec.delay_ms > 100.0 {
                return Err(MonitorMatrixError::InvalidDelayMs {
                    value: spec.delay_ms,
                    min: 0.0,
                    max: 100.0,
                });
            }
        }

        for (id, spec) in &self.sources {
            if *id != spec.id {
                return Err(MonitorMatrixError::SourceIdMismatch(*id, spec.id));
            }
            if spec.name.trim().is_empty() {
                return Err(MonitorMatrixError::EmptySourceName(*id));
            }
            check_gain_db("source.trim_db", spec.trim_db, -24.0, 12.0)?;
        }

        for ((src_key, spk_key), entry) in &self.routes {
            if *src_key != entry.source_id || *spk_key != entry.speaker_set_id {
                return Err(MonitorMatrixError::RouteKeyMismatch(*src_key, *spk_key));
            }
            if !self.sources.contains_key(src_key) || !self.speakers.contains_key(spk_key) {
                return Err(MonitorMatrixError::RouteMissingReference);
            }
            check_gain_db("route.gain_db", entry.gain_db, -96.0, 12.0)?;
        }

        check_gain_db(
            "talkback.mic_gain_db",
            self.talkback.mic_gain_db,
            -24.0,
            36.0,
        )?;
        check_gain_db(
            "talkback.dim_amount_db",
            self.talkback.dim_amount_db,
            -60.0,
            -3.0,
        )?;
        if !self.talkback.high_pass_hz.is_finite()
            || self.talkback.high_pass_hz < 20.0
            || self.talkback.high_pass_hz > 400.0
        {
            return Err(MonitorMatrixError::InvalidFrequencyHz {
                value: self.talkback.high_pass_hz,
                min: 20.0,
                max: 400.0,
            });
        }
        check_time_ms("talkback.attack_ms", self.talkback.attack_ms, 0.5, 200.0)?;
        check_time_ms(
            "talkback.release_ms",
            self.talkback.release_ms,
            10.0,
            2000.0,
        )?;

        for target in &self.talkback.targets {
            if let TalkbackTarget::SpeakerSet(spk_id) = target
                && !self.speakers.contains_key(spk_id)
            {
                return Err(MonitorMatrixError::TalkbackTargetSpeakerMissing(*spk_id));
            }
        }

        check_gain_db("dim.dim_db", self.dim.dim_db, -60.0, -3.0)?;
        check_time_ms("dim.fade_ms", self.dim.fade_ms, 0.0, 500.0)?;

        let overlaps = self.detect_bus_overlaps();
        if let Some((first, second, start, end)) = overlaps.first().copied() {
            return Err(MonitorMatrixError::OutputBusOverlap {
                first,
                second,
                start,
                end,
            });
        }

        for (name, snap) in &self.snapshots {
            if name.trim().is_empty() || snap.name.trim().is_empty() {
                return Err(MonitorMatrixError::EmptySnapshotName);
            }
            check_gain_db(
                "snapshot.master_level_db",
                snap.master_level_db,
                -96.0,
                12.0,
            )?;
            for spk_id in &snap.active_speakers {
                if !self.speakers.contains_key(spk_id) {
                    return Err(MonitorMatrixError::SnapshotInvalidReference(name.clone()));
                }
            }
            for src_id in &snap.active_sources {
                if !self.sources.contains_key(src_id) {
                    return Err(MonitorMatrixError::SnapshotInvalidReference(name.clone()));
                }
            }
        }

        Ok(())
    }

    pub fn detect_bus_overlaps(&self) -> Vec<(SpeakerSetId, SpeakerSetId, u16, u16)> {
        let mut ranges: Vec<(SpeakerSetId, u16, u16)> = self
            .speakers
            .values()
            .filter(|s| s.enabled)
            .map(|s| {
                let count = s.layout.channel_count() as u16;
                let end = s.output_bus_start.saturating_add(count);
                (s.id, s.output_bus_start, end)
            })
            .collect();
        ranges.sort_by_key(|item| (item.1, item.2, item.0));

        let mut overlaps = Vec::new();
        for i in 0..ranges.len() {
            let (id_a, start_a, end_a) = ranges[i];
            for (id_b, start_b, end_b) in ranges.iter().copied().skip(i + 1) {
                if start_b >= end_a {
                    break;
                }
                let overlap_start = start_a.max(start_b);
                let overlap_end = end_a.min(end_b);
                if overlap_start < overlap_end {
                    overlaps.push((id_a, id_b, overlap_start, overlap_end));
                }
            }
        }
        overlaps
    }

    pub fn is_talkback_effective(&self, state: &MonitorMatrixState) -> bool {
        match self.talkback.mode {
            TalkbackMode::Disabled => false,
            TalkbackMode::Momentary | TalkbackMode::Latch => state.talkback_engaged,
            TalkbackMode::AutoOnStop => state.talkback_engaged || !state.transport_playing,
            TalkbackMode::AutoOnRecordStop => {
                state.talkback_engaged || (!state.transport_playing && !state.transport_recording)
            }
        }
    }

    pub fn select_speaker_set(
        &self,
        state: &mut MonitorMatrixState,
        id: SpeakerSetId,
    ) -> Result<(), MonitorMatrixError> {
        let spec = self
            .speakers
            .get(&id)
            .ok_or(MonitorMatrixError::SpeakerNotFound(id))?;
        if !spec.enabled {
            return Err(MonitorMatrixError::SpeakerDisabled(id));
        }
        match self.routing_policy {
            RoutingPolicy::ExclusiveSpeakerSet => {
                state.active_speakers.clear();
                state.active_speakers.insert(id);
            }
            RoutingPolicy::AdditiveSpeakerSets => {
                if !state.active_speakers.contains(&id)
                    && state.active_speakers.len() >= self.max_active_speakers
                {
                    return Err(MonitorMatrixError::MaxActiveSpeakersExceeded {
                        limit: self.max_active_speakers,
                    });
                }
                state.active_speakers.insert(id);
            }
        }
        Ok(())
    }

    pub fn select_source(
        &self,
        state: &mut MonitorMatrixState,
        id: MonitorSourceId,
    ) -> Result<(), MonitorMatrixError> {
        let spec = self
            .sources
            .get(&id)
            .ok_or(MonitorMatrixError::SourceNotFound(id))?;
        if !spec.enabled {
            return Err(MonitorMatrixError::SourceDisabled(id));
        }
        if !state.active_sources.contains(&id)
            && state.active_sources.len() >= self.max_active_sources
        {
            return Err(MonitorMatrixError::MaxActiveSourcesExceeded {
                limit: self.max_active_sources,
            });
        }
        state.active_sources.insert(id);
        Ok(())
    }

    pub fn set_master_level_db(
        &self,
        state: &mut MonitorMatrixState,
        level_db: f64,
    ) -> Result<(), MonitorMatrixError> {
        if state.reference_locked {
            return Err(MonitorMatrixError::ReferenceLevelLocked);
        }
        check_gain_db("state.master_level_db", level_db, -96.0, 12.0)?;
        state.master_level_db = level_db;
        Ok(())
    }

    pub fn evaluate_control_room_gain(
        &self,
        state: &MonitorMatrixState,
    ) -> Result<GainEvaluation, MonitorMatrixError> {
        check_gain_db("state.master_level_db", state.master_level_db, -96.0, 12.0)?;
        check_gain_db(
            "state.reference_level_db",
            state.reference_level_db,
            -48.0,
            12.0,
        )?;

        let talkback_active = self.is_talkback_effective(state);
        let manual_dim_active = state.manual_dim && self.dim.manual_dim_enabled;
        let talkback_dim_active =
            talkback_active && self.talkback.auto_dim_control_room && self.dim.talkback_dim_enabled;

        let dim_attenuation_db = match (manual_dim_active, talkback_dim_active) {
            (false, false) => 0.0,
            (true, false) => self.dim.dim_db,
            (false, true) => self.talkback.dim_amount_db,
            (true, true) => self.dim.dim_db.min(self.talkback.dim_amount_db),
        };
        let dim_applied = manual_dim_active || talkback_dim_active;
        let base_level_db = if state.reference_locked {
            state.reference_level_db
        } else {
            state.master_level_db
        };

        let mut speaker_gains = BTreeMap::new();
        for spk_id in &state.active_speakers {
            let spk = self
                .speakers
                .get(spk_id)
                .ok_or(MonitorMatrixError::SpeakerNotFound(*spk_id))?;
            let muted = state.muted || !spk.enabled;
            let effective_gain_db = if muted {
                -120.0
            } else {
                base_level_db + spk.trim_db + dim_attenuation_db
            };
            let effective_gain_linear = if muted {
                0.0
            } else {
                db_to_linear(effective_gain_db)
            };
            speaker_gains.insert(
                *spk_id,
                SpeakerGainEvaluation {
                    speaker_set_id: *spk_id,
                    effective_gain_db,
                    effective_gain_linear,
                    delay_ms: spk.delay_ms,
                    muted,
                    subwoofer_active: spk.subwoofer_enabled && !state.subwoofer_mute && !muted,
                },
            );
        }

        Ok(GainEvaluation {
            talkback_active,
            dim_applied,
            dim_attenuation_db,
            base_level_db,
            control_room_muted: state.muted,
            speaker_gains,
        })
    }

    pub fn save_snapshot(
        &mut self,
        name: &str,
        state: &MonitorMatrixState,
    ) -> Result<(), MonitorMatrixError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(MonitorMatrixError::EmptySnapshotName);
        }
        check_gain_db("state.master_level_db", state.master_level_db, -96.0, 12.0)?;
        for spk_id in &state.active_speakers {
            if !self.speakers.contains_key(spk_id) {
                return Err(MonitorMatrixError::SpeakerNotFound(*spk_id));
            }
        }
        for src_id in &state.active_sources {
            if !self.sources.contains_key(src_id) {
                return Err(MonitorMatrixError::SourceNotFound(*src_id));
            }
        }
        self.snapshots.insert(
            trimmed.to_string(),
            MonitorSnapshot {
                name: trimmed.to_string(),
                active_speakers: state.active_speakers.clone(),
                active_sources: state.active_sources.clone(),
                master_level_db: state.master_level_db,
                monitor_mode: state.monitor_mode,
                muted: state.muted,
                manual_dim: state.manual_dim,
            },
        );
        Ok(())
    }

    pub fn recall_snapshot(
        &self,
        name: &str,
        state: &mut MonitorMatrixState,
    ) -> Result<(), MonitorMatrixError> {
        let snap = self
            .snapshots
            .get(name.trim())
            .ok_or_else(|| MonitorMatrixError::SnapshotNotFound(name.trim().to_string()))?;
        for spk_id in &snap.active_speakers {
            if !self.speakers.contains_key(spk_id) {
                return Err(MonitorMatrixError::SnapshotInvalidReference(
                    snap.name.clone(),
                ));
            }
        }
        for src_id in &snap.active_sources {
            if !self.sources.contains_key(src_id) {
                return Err(MonitorMatrixError::SnapshotInvalidReference(
                    snap.name.clone(),
                ));
            }
        }
        state.active_speakers = snap.active_speakers.clone();
        state.active_sources = snap.active_sources.clone();
        state.master_level_db = snap.master_level_db;
        state.monitor_mode = snap.monitor_mode;
        state.muted = snap.muted;
        state.manual_dim = snap.manual_dim;
        Ok(())
    }

    pub fn canonical_summary(&self) -> MatrixSummary {
        MatrixSummary {
            speaker_count: self.speakers.len(),
            enabled_speaker_count: self.speakers.values().filter(|s| s.enabled).count(),
            source_count: self.sources.len(),
            enabled_source_count: self.sources.values().filter(|s| s.enabled).count(),
            route_count: self.routes.len(),
            active_route_count: self.routes.values().filter(|r| r.active).count(),
            talkback_target_count: self.talkback.targets.len(),
            snapshot_count: self.snapshots.len(),
            bus_overlap_count: self.detect_bus_overlaps().len(),
        }
    }
}

#[cfg(test)]
mod tests;
