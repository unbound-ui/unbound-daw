use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_PPQ: u32 = 960;
const DEFAULT_SAMPLE_RATE: u32 = 48_000;
const DEFAULT_TEMPO_BPM_MILLI: u32 = 120_000;
const MAX_MARKERS: usize = 4_096;
const MAX_REGIONS: usize = 2_048;
const MAX_NAME_BYTES: usize = 128;
const MAX_NOTE_BYTES: usize = 512;
const MIN_LOOP_TICKS: u64 = 60;
const MIN_PUNCH_TICKS: u64 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MarkerId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RegionId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum TagColor {
    #[default]
    Cobalt,
    Coral,
    Amber,
    Emerald,
    Cyan,
    Violet,
    Slate,
}

impl TagColor {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Cobalt => "钴蓝",
            Self::Coral => "珊瑚红",
            Self::Amber => "琥珀黄",
            Self::Emerald => "翡翠绿",
            Self::Cyan => "青色",
            Self::Violet => "紫罗兰",
            Self::Slate => "石板灰",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Cobalt => 0,
            Self::Coral => 1,
            Self::Amber => 2,
            Self::Emerald => 3,
            Self::Cyan => 4,
            Self::Violet => 5,
            Self::Slate => 6,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum MarkerCategory {
    #[default]
    Arrangement,
    Cue,
    HitPoint,
    Punch,
    MixNote,
    Mastering,
}

impl MarkerCategory {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Arrangement => "编曲段落",
            Self::Cue => "提示点",
            Self::HitPoint => "卡点对齐",
            Self::Punch => "插录点",
            Self::MixNote => "混音备注",
            Self::Mastering => "母带标记",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Arrangement => 0,
            Self::Cue => 1,
            Self::HitPoint => 2,
            Self::Punch => 3,
            Self::MixNote => 4,
            Self::Mastering => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum OverlapPolicy {
    #[default]
    Allow,
    Reject,
    Clamp,
}

impl OverlapPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Allow => "允许重叠",
            Self::Reject => "拒绝重叠",
            Self::Clamp => "自动钳位",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum FrameRateSpec {
    Fps24,
    Fps25,
    Fps2997Drop,
    #[default]
    Fps30,
    Fps50,
    Fps60,
}

impl FrameRateSpec {
    pub fn rational(self) -> (u64, u64) {
        match self {
            Self::Fps24 => (24, 1),
            Self::Fps25 => (25, 1),
            Self::Fps2997Drop => (30_000, 1_001),
            Self::Fps30 => (30, 1),
            Self::Fps50 => (50, 1),
            Self::Fps60 => (60, 1),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Fps24 => "24 帧/秒",
            Self::Fps25 => "25 帧/秒",
            Self::Fps2997Drop => "29.97 丢帧",
            Self::Fps30 => "30 帧/秒",
            Self::Fps50 => "50 帧/秒",
            Self::Fps60 => "60 帧/秒",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Fps24 => 0,
            Self::Fps25 => 1,
            Self::Fps2997Drop => 2,
            Self::Fps30 => 3,
            Self::Fps50 => 4,
            Self::Fps60 => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u16,
    pub denominator: u16,
    pub start_bar: u32,
    pub start_tick: u64,
}

impl TimeSignature {
    pub fn ticks_per_beat(self, ppq: u32) -> u64 {
        let base = u64::from(ppq);
        match self.denominator {
            1 => base.saturating_mul(4),
            2 => base.saturating_mul(2),
            4 => base,
            8 => (base / 2).max(1),
            16 => (base / 4).max(1),
            32 => (base / 8).max(1),
            _ => base,
        }
    }

    pub fn ticks_per_bar(self, ppq: u32) -> u64 {
        self.ticks_per_beat(ppq)
            .saturating_mul(u64::from(self.numerator.max(1)))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarBeatPosition {
    pub bar: u32,
    pub beat: u16,
    pub tick_in_beat: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineMeterMap {
    ppq: u32,
    sample_rate: u32,
    tempo_bpm_milli: u32,
    frame_rate: FrameRateSpec,
    changes: BTreeMap<u64, TimeSignature>,
}

impl Default for TimelineMeterMap {
    fn default() -> Self {
        Self::new(
            DEFAULT_PPQ,
            DEFAULT_SAMPLE_RATE,
            DEFAULT_TEMPO_BPM_MILLI,
            FrameRateSpec::Fps30,
        )
    }
}

impl TimelineMeterMap {
    pub fn new(
        ppq: u32,
        sample_rate: u32,
        tempo_bpm_milli: u32,
        frame_rate: FrameRateSpec,
    ) -> Self {
        let safe_ppq = ppq.max(24);
        let safe_sr = sample_rate.max(8_000);
        let safe_tempo = tempo_bpm_milli.max(10_000);
        let mut changes = BTreeMap::new();
        changes.insert(
            0,
            TimeSignature {
                numerator: 4,
                denominator: 4,
                start_bar: 1,
                start_tick: 0,
            },
        );
        Self {
            ppq: safe_ppq,
            sample_rate: safe_sr,
            tempo_bpm_milli: safe_tempo,
            frame_rate,
            changes,
        }
    }

    pub fn ppq(&self) -> u32 {
        self.ppq
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn tempo_bpm_milli(&self) -> u32 {
        self.tempo_bpm_milli
    }

    pub fn frame_rate(&self) -> FrameRateSpec {
        self.frame_rate
    }

    pub fn set_frame_rate(&mut self, frame_rate: FrameRateSpec) {
        self.frame_rate = frame_rate;
    }

    pub fn set_tempo_bpm_milli(&mut self, tempo_bpm_milli: u32) -> Result<(), TimelineSpecError> {
        if !(10_000..=600_000).contains(&tempo_bpm_milli) {
            return Err(TimelineSpecError::InvalidTempo(tempo_bpm_milli));
        }
        self.tempo_bpm_milli = tempo_bpm_milli;
        Ok(())
    }

    pub fn set_time_signature_at_bar(
        &mut self,
        bar: u32,
        numerator: u16,
        denominator: u16,
    ) -> Result<TimeSignature, TimelineSpecError> {
        if bar == 0 {
            return Err(TimelineSpecError::InvalidBarNumber(bar));
        }
        if numerator == 0 || numerator > 32 {
            return Err(TimelineSpecError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        if !matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32) {
            return Err(TimelineSpecError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        let start_tick = self.bar_to_tick(bar);
        let sig = TimeSignature {
            numerator,
            denominator,
            start_bar: bar,
            start_tick,
        };
        self.changes.insert(start_tick, sig);
        self.recompute_change_bars();
        Ok(sig)
    }

    pub fn active_signature_at_tick(&self, tick: u64) -> TimeSignature {
        match self.changes.range(..=tick).next_back() {
            Some((_, sig)) => *sig,
            None => TimeSignature {
                numerator: 4,
                denominator: 4,
                start_bar: 1,
                start_tick: 0,
            },
        }
    }

    pub fn changes(&self) -> &BTreeMap<u64, TimeSignature> {
        &self.changes
    }

    pub fn bar_to_tick(&self, target_bar: u32) -> u64 {
        let clamped_bar = target_bar.max(1);
        let mut current_bar = 1u32;
        let mut current_tick = 0u64;
        let entries: Vec<TimeSignature> = self.changes.values().copied().collect();
        for idx in 0..entries.len() {
            let sig = entries[idx];
            let bar_ticks = sig.ticks_per_bar(self.ppq).max(1);
            if let Some(next_sig) = entries.get(idx + 1) {
                if next_sig.start_tick <= current_tick {
                    continue;
                }
                let span_ticks = next_sig.start_tick.saturating_sub(current_tick);
                let bars_in_span = span_ticks / bar_ticks;
                let end_bar =
                    current_bar.saturating_add(bars_in_span.min(u64::from(u32::MAX)) as u32);
                if clamped_bar < end_bar {
                    let offset_bars = u64::from(clamped_bar.saturating_sub(current_bar));
                    return current_tick.saturating_add(offset_bars.saturating_mul(bar_ticks));
                }
                current_bar = end_bar;
                current_tick = next_sig.start_tick;
            } else {
                let offset_bars = u64::from(clamped_bar.saturating_sub(current_bar));
                return current_tick.saturating_add(offset_bars.saturating_mul(bar_ticks));
            }
        }
        0
    }

    pub fn tick_to_bar_beat(&self, tick: u64) -> BarBeatPosition {
        let sig = self.active_signature_at_tick(tick);
        let beat_ticks = sig.ticks_per_beat(self.ppq).max(1);
        let bar_ticks = sig.ticks_per_bar(self.ppq).max(1);
        let rel = tick.saturating_sub(sig.start_tick);
        let bar_offset = (rel / bar_ticks).min(u64::from(u32::MAX)) as u32;
        let in_bar = rel % bar_ticks;
        let beat_offset = (in_bar / beat_ticks).min(u64::from(u16::MAX)) as u16;
        let tick_in_beat = in_bar % beat_ticks;
        BarBeatPosition {
            bar: sig.start_bar.saturating_add(bar_offset),
            beat: beat_offset.saturating_add(1),
            tick_in_beat,
        }
    }

    pub fn nearest_bar_tick(&self, tick: u64) -> u64 {
        let sig = self.active_signature_at_tick(tick);
        let bar_ticks = sig.ticks_per_bar(self.ppq).max(1);
        let rel = tick.saturating_sub(sig.start_tick);
        let prev = sig.start_tick.saturating_add((rel / bar_ticks) * bar_ticks);
        let next = if let Some((&next_change_tick, _)) = self.changes.range((tick + 1)..).next() {
            prev.saturating_add(bar_ticks).min(next_change_tick)
        } else {
            prev.saturating_add(bar_ticks)
        };
        pick_nearest(tick, prev, next)
    }

    pub fn nearest_beat_tick(&self, tick: u64) -> u64 {
        let sig = self.active_signature_at_tick(tick);
        let beat_ticks = sig.ticks_per_beat(self.ppq).max(1);
        let rel = tick.saturating_sub(sig.start_tick);
        let prev = sig
            .start_tick
            .saturating_add((rel / beat_ticks) * beat_ticks);
        let next = if let Some((&next_change_tick, _)) = self.changes.range((tick + 1)..).next() {
            prev.saturating_add(beat_ticks).min(next_change_tick)
        } else {
            prev.saturating_add(beat_ticks)
        };
        pick_nearest(tick, prev, next)
    }

    pub fn nearest_sub_beat_tick(&self, tick: u64, division: u32) -> u64 {
        let sig = self.active_signature_at_tick(tick);
        let beat_ticks = sig.ticks_per_beat(self.ppq).max(1);
        let step = (beat_ticks / u64::from(division.max(1))).max(1);
        let rel = tick.saturating_sub(sig.start_tick);
        let prev = sig.start_tick.saturating_add((rel / step) * step);
        let next = if let Some((&next_change_tick, _)) = self.changes.range((tick + 1)..).next() {
            prev.saturating_add(step).min(next_change_tick)
        } else {
            prev.saturating_add(step)
        };
        pick_nearest(tick, prev, next)
    }

    pub fn ticks_per_frame_q16(&self) -> u128 {
        let (fps_num, fps_den) = self.frame_rate.rational();
        let numerator = u128::from(self.ppq)
            .saturating_mul(u128::from(self.tempo_bpm_milli))
            .saturating_mul(u128::from(fps_den))
            .saturating_mul(65_536u128);
        let denominator = 60_000u128.saturating_mul(u128::from(fps_num.max(1)));
        (numerator / denominator).max(1)
    }

    pub fn nearest_frame_tick(&self, tick: u64) -> u64 {
        let step_q16 = self.ticks_per_frame_q16();
        let tick_q16 = u128::from(tick).saturating_mul(65_536u128);
        let frame_idx = tick_q16 / step_q16;
        let prev_tick = ((frame_idx.saturating_mul(step_q16) + 32_768u128) / 65_536u128) as u64;
        let next_tick = (((frame_idx.saturating_add(1)).saturating_mul(step_q16) + 32_768u128)
            / 65_536u128) as u64;
        pick_nearest(tick, prev_tick, next_tick)
    }

    fn recompute_change_bars(&mut self) {
        let keys: Vec<u64> = self.changes.keys().copied().collect();
        let mut current_bar = 1u32;
        let mut prev_tick = 0u64;
        let mut prev_bar_ticks = 1u64;
        for (idx, key) in keys.into_iter().enumerate() {
            if let Some(sig) = self.changes.get_mut(&key) {
                if idx == 0 {
                    sig.start_bar = 1;
                    sig.start_tick = 0;
                    current_bar = 1;
                    prev_tick = 0;
                    prev_bar_ticks = sig.ticks_per_bar(self.ppq).max(1);
                } else {
                    let span = key.saturating_sub(prev_tick);
                    let bars = (span / prev_bar_ticks).min(u64::from(u32::MAX)) as u32;
                    current_bar = current_bar.saturating_add(bars);
                    sig.start_bar = current_bar;
                    sig.start_tick = key;
                    prev_tick = key;
                    prev_bar_ticks = sig.ticks_per_bar(self.ppq).max(1);
                }
            }
        }
    }
}

fn pick_nearest(target: u64, prev: u64, next: u64) -> u64 {
    let dist_prev = target.abs_diff(prev);
    let dist_next = target.abs_diff(next);
    if dist_prev <= dist_next { prev } else { next }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkerRecord {
    pub id: MarkerId,
    pub name: String,
    pub tick: u64,
    pub order_index: usize,
    pub color: TagColor,
    pub category: MarkerCategory,
    pub locked: bool,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegionRecord {
    pub id: RegionId,
    pub name: String,
    pub start_tick: u64,
    pub end_tick: u64,
    pub order_index: usize,
    pub color: TagColor,
    pub category: MarkerCategory,
    pub locked: bool,
    pub note: String,
}

impl RegionRecord {
    pub fn duration_ticks(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }

    pub fn overlaps(&self, start_tick: u64, end_tick: u64) -> bool {
        self.start_tick < end_tick && start_tick < self.end_tick
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopBrace {
    pub enabled: bool,
    pub start_tick: u64,
    pub end_tick: u64,
    pub linked_region: Option<RegionId>,
    pub pre_roll_ticks: u64,
    pub post_roll_ticks: u64,
}

impl Default for LoopBrace {
    fn default() -> Self {
        Self {
            enabled: false,
            start_tick: 0,
            end_tick: u64::from(DEFAULT_PPQ) * 16,
            linked_region: None,
            pre_roll_ticks: 0,
            post_roll_ticks: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PunchRange {
    pub enabled: bool,
    pub in_tick: u64,
    pub out_tick: u64,
    pub auto_punch: bool,
}

impl Default for PunchRange {
    fn default() -> Self {
        Self {
            enabled: false,
            in_tick: u64::from(DEFAULT_PPQ) * 4,
            out_tick: u64::from(DEFAULT_PPQ) * 8,
            auto_punch: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SnapTargetKind {
    MarkerEdge,
    ZeroCrossing,
    Bar,
    Beat,
    SubBeat,
    Frame,
}

impl SnapTargetKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MarkerEdge => "标记边缘",
            Self::ZeroCrossing => "过零点",
            Self::Bar => "小节线",
            Self::Beat => "拍点",
            Self::SubBeat => "细分拍",
            Self::Frame => "视频帧",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::MarkerEdge => 0,
            Self::ZeroCrossing => 1,
            Self::Bar => 2,
            Self::Beat => 3,
            Self::SubBeat => 4,
            Self::Frame => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SnapResolveOrder {
    #[default]
    PriorityThenDistance,
    DistanceThenPriority,
}

impl SnapResolveOrder {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PriorityThenDistance => "优先级优先再比距离",
            Self::DistanceThenPriority => "距离优先再比优先级",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::PriorityThenDistance => 0,
            Self::DistanceThenPriority => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnapTierConfig {
    pub enabled: bool,
    pub priority: u16,
    pub magnet_threshold_ticks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapConfig {
    pub global_enabled: bool,
    pub relative_mode: bool,
    pub sub_beat_division: u32,
    pub resolve_order: SnapResolveOrder,
    pub tiers: BTreeMap<SnapTargetKind, SnapTierConfig>,
}

impl Default for SnapConfig {
    fn default() -> Self {
        let mut tiers = BTreeMap::new();
        tiers.insert(
            SnapTargetKind::MarkerEdge,
            SnapTierConfig {
                enabled: true,
                priority: 10,
                magnet_threshold_ticks: 180,
            },
        );
        tiers.insert(
            SnapTargetKind::ZeroCrossing,
            SnapTierConfig {
                enabled: true,
                priority: 20,
                magnet_threshold_ticks: 96,
            },
        );
        tiers.insert(
            SnapTargetKind::Bar,
            SnapTierConfig {
                enabled: true,
                priority: 30,
                magnet_threshold_ticks: 240,
            },
        );
        tiers.insert(
            SnapTargetKind::Beat,
            SnapTierConfig {
                enabled: true,
                priority: 40,
                magnet_threshold_ticks: 160,
            },
        );
        tiers.insert(
            SnapTargetKind::SubBeat,
            SnapTierConfig {
                enabled: true,
                priority: 50,
                magnet_threshold_ticks: 80,
            },
        );
        tiers.insert(
            SnapTargetKind::Frame,
            SnapTierConfig {
                enabled: false,
                priority: 60,
                magnet_threshold_ticks: 60,
            },
        );
        Self {
            global_enabled: true,
            relative_mode: false,
            sub_beat_division: 4,
            resolve_order: SnapResolveOrder::PriorityThenDistance,
            tiers,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapCandidate {
    pub target_kind: SnapTargetKind,
    pub snapped_tick: u64,
    pub distance_ticks: u64,
    pub priority: u16,
    pub label_zh: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapDecision {
    pub original_tick: u64,
    pub resolved_tick: u64,
    pub signed_delta_ticks: i128,
    pub matched_kind: Option<SnapTargetKind>,
    pub matched_label_zh: &'static str,
    pub candidates_considered: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

impl DiagnosticSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Error => "错误",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagnosticIssue {
    pub code: String,
    pub severity: DiagnosticSeverity,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineDiagnosticReport {
    pub marker_count: usize,
    pub region_count: usize,
    pub overlapping_region_pairs: usize,
    pub loop_active: bool,
    pub punch_active: bool,
    pub snap_active_tiers: usize,
    pub digest_hex: String,
    pub issues: Vec<DiagnosticIssue>,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineStateSnapshot {
    pub rev: u64,
    pub meter_map: TimelineMeterMap,
    pub markers: Vec<MarkerRecord>,
    pub regions: Vec<RegionRecord>,
    pub loop_brace: LoopBrace,
    pub punch_range: PunchRange,
    pub snap_config: SnapConfig,
    pub digest_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimelineSpecError {
    EmptyName,
    NameTooLong(usize),
    NoteTooLong(usize),
    MarkerNotFound(u64),
    RegionNotFound(u64),
    MarkerLimitReached(usize),
    RegionLimitReached(usize),
    ItemLocked,
    InvalidRegionBounds { start_tick: u64, end_tick: u64 },
    RegionOverlapRejected { existing_id: u64 },
    RegionFullyOccluded { start_tick: u64, end_tick: u64 },
    ReorderMismatch,
    InvalidLoopRange { start_tick: u64, end_tick: u64 },
    InvalidPunchRange { in_tick: u64, out_tick: u64 },
    InvalidTempo(u32),
    InvalidBarNumber(u32),
    InvalidTimeSignature { numerator: u16, denominator: u16 },
    InvalidSubBeatDivision(u32),
}

impl fmt::Display for TimelineSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyName => write!(f, "名称不能为空"),
            Self::NameTooLong(len) => write!(f, "名称长度超出上限：{len} 字节"),
            Self::NoteTooLong(len) => write!(f, "备注长度超出上限：{len} 字节"),
            Self::MarkerNotFound(id) => write!(f, "找不到指定的标记编号：{id}"),
            Self::RegionNotFound(id) => write!(f, "找不到指定的区间编号：{id}"),
            Self::MarkerLimitReached(limit) => write!(f, "标记数量已达上限：{limit}"),
            Self::RegionLimitReached(limit) => write!(f, "区间数量已达上限：{limit}"),
            Self::ItemLocked => write!(f, "目标项目已锁定，无法执行修改"),
            Self::InvalidRegionBounds {
                start_tick,
                end_tick,
            } => write!(f, "区间起止边界无效：{start_tick} 至 {end_tick}"),
            Self::RegionOverlapRejected { existing_id } => {
                write!(f, "区间与已有区间编号 {existing_id} 发生重叠，已拒绝")
            }
            Self::RegionFullyOccluded {
                start_tick,
                end_tick,
            } => write!(
                f,
                "区间 {start_tick} 至 {end_tick} 被已有区间完全覆盖，钳位后无可用长度"
            ),
            Self::ReorderMismatch => write!(f, "重排列表与当前项目集合不一致"),
            Self::InvalidLoopRange {
                start_tick,
                end_tick,
            } => write!(f, "循环区间边界无效：{start_tick} 至 {end_tick}"),
            Self::InvalidPunchRange { in_tick, out_tick } => {
                write!(f, "插录区间边界无效：{in_tick} 至 {out_tick}")
            }
            Self::InvalidTempo(tempo) => write!(f, "速度值超出允许范围：{tempo} 毫拍/分"),
            Self::InvalidBarNumber(bar) => write!(f, "小节号无效：{bar}"),
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => write!(f, "拍号无效：{numerator}/{denominator}"),
            Self::InvalidSubBeatDivision(div) => write!(f, "细分拍精度无效：{div}"),
        }
    }
}

impl std::error::Error for TimelineSpecError {}

#[derive(Debug, Clone)]
pub struct TimelineMarkerRegionLoopSnapModel {
    next_marker_id: u64,
    next_region_id: u64,
    rev: u64,
    pub meter_map: TimelineMeterMap,
    markers: BTreeMap<MarkerId, MarkerRecord>,
    regions: BTreeMap<RegionId, RegionRecord>,
    pub loop_brace: LoopBrace,
    pub punch_range: PunchRange,
    pub snap_config: SnapConfig,
    zero_crossings: BTreeSet<u64>,
}

impl Default for TimelineMarkerRegionLoopSnapModel {
    fn default() -> Self {
        Self::new(TimelineMeterMap::default())
    }
}

impl TimelineMarkerRegionLoopSnapModel {
    pub fn new(meter_map: TimelineMeterMap) -> Self {
        Self {
            next_marker_id: 1,
            next_region_id: 1,
            rev: 0,
            meter_map,
            markers: BTreeMap::new(),
            regions: BTreeMap::new(),
            loop_brace: LoopBrace::default(),
            punch_range: PunchRange::default(),
            snap_config: SnapConfig::default(),
            zero_crossings: BTreeSet::new(),
        }
    }

    pub fn rev(&self) -> u64 {
        self.rev
    }

    pub fn marker(&self, id: MarkerId) -> Option<&MarkerRecord> {
        self.markers.get(&id)
    }

    pub fn region(&self, id: RegionId) -> Option<&RegionRecord> {
        self.regions.get(&id)
    }

    pub fn markers_ordered(&self) -> Vec<MarkerRecord> {
        let mut items: Vec<MarkerRecord> = self.markers.values().cloned().collect();
        items.sort_by_key(|item| (item.order_index, item.tick, item.id));
        items
    }

    pub fn regions_ordered(&self) -> Vec<RegionRecord> {
        let mut items: Vec<RegionRecord> = self.regions.values().cloned().collect();
        items.sort_by_key(|item| (item.order_index, item.start_tick, item.end_tick, item.id));
        items
    }

    pub fn register_zero_crossing(&mut self, tick: u64) {
        self.zero_crossings.insert(tick);
        self.bump_rev();
    }

    pub fn clear_zero_crossings(&mut self) {
        self.zero_crossings.clear();
        self.bump_rev();
    }

    pub fn add_marker(
        &mut self,
        name: &str,
        tick: u64,
        color: TagColor,
        category: MarkerCategory,
        note: &str,
    ) -> Result<MarkerId, TimelineSpecError> {
        validate_name(name)?;
        validate_note(note)?;
        if self.markers.len() >= MAX_MARKERS {
            return Err(TimelineSpecError::MarkerLimitReached(MAX_MARKERS));
        }
        let id = MarkerId(self.next_marker_id);
        self.next_marker_id = self.next_marker_id.saturating_add(1);
        let order_index = self.markers.len();
        let record = MarkerRecord {
            id,
            name: name.trim().to_string(),
            tick,
            order_index,
            color,
            category,
            locked: false,
            note: note.trim().to_string(),
        };
        self.markers.insert(id, record);
        self.bump_rev();
        Ok(id)
    }

    pub fn rename_marker(&mut self, id: MarkerId, name: &str) -> Result<(), TimelineSpecError> {
        validate_name(name)?;
        let item = self
            .markers
            .get_mut(&id)
            .ok_or(TimelineSpecError::MarkerNotFound(id.0))?;
        if item.locked {
            return Err(TimelineSpecError::ItemLocked);
        }
        item.name = name.trim().to_string();
        self.bump_rev();
        Ok(())
    }

    pub fn recolor_marker(
        &mut self,
        id: MarkerId,
        color: TagColor,
        category: MarkerCategory,
    ) -> Result<(), TimelineSpecError> {
        let item = self
            .markers
            .get_mut(&id)
            .ok_or(TimelineSpecError::MarkerNotFound(id.0))?;
        if item.locked {
            return Err(TimelineSpecError::ItemLocked);
        }
        item.color = color;
        item.category = category;
        self.bump_rev();
        Ok(())
    }

    pub fn set_marker_locked(
        &mut self,
        id: MarkerId,
        locked: bool,
    ) -> Result<(), TimelineSpecError> {
        let item = self
            .markers
            .get_mut(&id)
            .ok_or(TimelineSpecError::MarkerNotFound(id.0))?;
        item.locked = locked;
        self.bump_rev();
        Ok(())
    }

    pub fn move_marker(&mut self, id: MarkerId, new_tick: u64) -> Result<(), TimelineSpecError> {
        let item = self
            .markers
            .get_mut(&id)
            .ok_or(TimelineSpecError::MarkerNotFound(id.0))?;
        if item.locked {
            return Err(TimelineSpecError::ItemLocked);
        }
        item.tick = new_tick;
        self.bump_rev();
        Ok(())
    }

    pub fn remove_marker(&mut self, id: MarkerId) -> Result<MarkerRecord, TimelineSpecError> {
        if let Some(existing) = self.markers.get(&id)
            && existing.locked
        {
            return Err(TimelineSpecError::ItemLocked);
        }
        let removed = self
            .markers
            .remove(&id)
            .ok_or(TimelineSpecError::MarkerNotFound(id.0))?;
        self.reindex_markers();
        self.bump_rev();
        Ok(removed)
    }

    pub fn reorder_markers(&mut self, new_order: &[MarkerId]) -> Result<(), TimelineSpecError> {
        if new_order.len() != self.markers.len() {
            return Err(TimelineSpecError::ReorderMismatch);
        }
        let mut seen = BTreeSet::new();
        for id in new_order {
            if !self.markers.contains_key(id) || !seen.insert(*id) {
                return Err(TimelineSpecError::ReorderMismatch);
            }
        }
        for (idx, id) in new_order.iter().enumerate() {
            if let Some(item) = self.markers.get_mut(id) {
                item.order_index = idx;
            }
        }
        self.bump_rev();
        Ok(())
    }

    pub fn add_region(
        &mut self,
        name: &str,
        start_tick: u64,
        end_tick: u64,
        color: TagColor,
        category: MarkerCategory,
        note: &str,
        policy: OverlapPolicy,
    ) -> Result<RegionId, TimelineSpecError> {
        validate_name(name)?;
        validate_note(note)?;
        if start_tick >= end_tick {
            return Err(TimelineSpecError::InvalidRegionBounds {
                start_tick,
                end_tick,
            });
        }
        if self.regions.len() >= MAX_REGIONS {
            return Err(TimelineSpecError::RegionLimitReached(MAX_REGIONS));
        }
        let (final_start, final_end) =
            self.resolve_region_bounds(start_tick, end_tick, None, policy)?;
        let id = RegionId(self.next_region_id);
        self.next_region_id = self.next_region_id.saturating_add(1);
        let order_index = self.regions.len();
        let record = RegionRecord {
            id,
            name: name.trim().to_string(),
            start_tick: final_start,
            end_tick: final_end,
            order_index,
            color,
            category,
            locked: false,
            note: note.trim().to_string(),
        };
        self.regions.insert(id, record);
        self.bump_rev();
        Ok(id)
    }

    pub fn rename_region(&mut self, id: RegionId, name: &str) -> Result<(), TimelineSpecError> {
        validate_name(name)?;
        let item = self
            .regions
            .get_mut(&id)
            .ok_or(TimelineSpecError::RegionNotFound(id.0))?;
        if item.locked {
            return Err(TimelineSpecError::ItemLocked);
        }
        item.name = name.trim().to_string();
        self.bump_rev();
        Ok(())
    }

    pub fn recolor_region(
        &mut self,
        id: RegionId,
        color: TagColor,
        category: MarkerCategory,
    ) -> Result<(), TimelineSpecError> {
        let item = self
            .regions
            .get_mut(&id)
            .ok_or(TimelineSpecError::RegionNotFound(id.0))?;
        if item.locked {
            return Err(TimelineSpecError::ItemLocked);
        }
        item.color = color;
        item.category = category;
        self.bump_rev();
        Ok(())
    }

    pub fn set_region_locked(
        &mut self,
        id: RegionId,
        locked: bool,
    ) -> Result<(), TimelineSpecError> {
        let item = self
            .regions
            .get_mut(&id)
            .ok_or(TimelineSpecError::RegionNotFound(id.0))?;
        item.locked = locked;
        self.bump_rev();
        Ok(())
    }

    pub fn set_region_bounds(
        &mut self,
        id: RegionId,
        start_tick: u64,
        end_tick: u64,
        policy: OverlapPolicy,
    ) -> Result<(u64, u64), TimelineSpecError> {
        if start_tick >= end_tick {
            return Err(TimelineSpecError::InvalidRegionBounds {
                start_tick,
                end_tick,
            });
        }
        match self.regions.get(&id) {
            Some(existing) if existing.locked => return Err(TimelineSpecError::ItemLocked),
            Some(_) => {}
            None => return Err(TimelineSpecError::RegionNotFound(id.0)),
        }
        let (final_start, final_end) =
            self.resolve_region_bounds(start_tick, end_tick, Some(id), policy)?;
        if let Some(item) = self.regions.get_mut(&id) {
            item.start_tick = final_start;
            item.end_tick = final_end;
        }
        if self.loop_brace.linked_region == Some(id) {
            self.loop_brace.start_tick = final_start;
            self.loop_brace.end_tick = final_end;
        }
        self.bump_rev();
        Ok((final_start, final_end))
    }

    pub fn remove_region(&mut self, id: RegionId) -> Result<RegionRecord, TimelineSpecError> {
        if let Some(existing) = self.regions.get(&id)
            && existing.locked
        {
            return Err(TimelineSpecError::ItemLocked);
        }
        let removed = self
            .regions
            .remove(&id)
            .ok_or(TimelineSpecError::RegionNotFound(id.0))?;
        if self.loop_brace.linked_region == Some(id) {
            self.loop_brace.linked_region = None;
        }
        self.reindex_regions();
        self.bump_rev();
        Ok(removed)
    }

    pub fn reorder_regions(&mut self, new_order: &[RegionId]) -> Result<(), TimelineSpecError> {
        if new_order.len() != self.regions.len() {
            return Err(TimelineSpecError::ReorderMismatch);
        }
        let mut seen = BTreeSet::new();
        for id in new_order {
            if !self.regions.contains_key(id) || !seen.insert(*id) {
                return Err(TimelineSpecError::ReorderMismatch);
            }
        }
        for (idx, id) in new_order.iter().enumerate() {
            if let Some(item) = self.regions.get_mut(id) {
                item.order_index = idx;
            }
        }
        self.bump_rev();
        Ok(())
    }

    pub fn set_loop_range(
        &mut self,
        start_tick: u64,
        end_tick: u64,
        enabled: bool,
    ) -> Result<(), TimelineSpecError> {
        if start_tick >= end_tick || end_tick.saturating_sub(start_tick) < MIN_LOOP_TICKS {
            return Err(TimelineSpecError::InvalidLoopRange {
                start_tick,
                end_tick,
            });
        }
        self.loop_brace.start_tick = start_tick;
        self.loop_brace.end_tick = end_tick;
        self.loop_brace.enabled = enabled;
        self.loop_brace.linked_region = None;
        self.bump_rev();
        Ok(())
    }

    pub fn set_loop_enabled(&mut self, enabled: bool) -> Result<(), TimelineSpecError> {
        if enabled
            && (self.loop_brace.start_tick >= self.loop_brace.end_tick
                || self
                    .loop_brace
                    .end_tick
                    .saturating_sub(self.loop_brace.start_tick)
                    < MIN_LOOP_TICKS)
        {
            return Err(TimelineSpecError::InvalidLoopRange {
                start_tick: self.loop_brace.start_tick,
                end_tick: self.loop_brace.end_tick,
            });
        }
        self.loop_brace.enabled = enabled;
        self.bump_rev();
        Ok(())
    }

    pub fn link_loop_to_region(
        &mut self,
        region_id: RegionId,
        enabled: bool,
    ) -> Result<(), TimelineSpecError> {
        let region = self
            .regions
            .get(&region_id)
            .ok_or(TimelineSpecError::RegionNotFound(region_id.0))?;
        if region.duration_ticks() < MIN_LOOP_TICKS {
            return Err(TimelineSpecError::InvalidLoopRange {
                start_tick: region.start_tick,
                end_tick: region.end_tick,
            });
        }
        self.loop_brace.start_tick = region.start_tick;
        self.loop_brace.end_tick = region.end_tick;
        self.loop_brace.enabled = enabled;
        self.loop_brace.linked_region = Some(region_id);
        self.bump_rev();
        Ok(())
    }

    pub fn set_punch_range(
        &mut self,
        in_tick: u64,
        out_tick: u64,
        enabled: bool,
        auto_punch: bool,
    ) -> Result<(), TimelineSpecError> {
        if in_tick >= out_tick || out_tick.saturating_sub(in_tick) < MIN_PUNCH_TICKS {
            return Err(TimelineSpecError::InvalidPunchRange { in_tick, out_tick });
        }
        self.punch_range = PunchRange {
            enabled,
            in_tick,
            out_tick,
            auto_punch,
        };
        self.bump_rev();
        Ok(())
    }

    pub fn set_punch_enabled(&mut self, enabled: bool) -> Result<(), TimelineSpecError> {
        if enabled
            && (self.punch_range.in_tick >= self.punch_range.out_tick
                || self
                    .punch_range
                    .out_tick
                    .saturating_sub(self.punch_range.in_tick)
                    < MIN_PUNCH_TICKS)
        {
            return Err(TimelineSpecError::InvalidPunchRange {
                in_tick: self.punch_range.in_tick,
                out_tick: self.punch_range.out_tick,
            });
        }
        self.punch_range.enabled = enabled;
        self.bump_rev();
        Ok(())
    }

    pub fn set_sub_beat_division(&mut self, division: u32) -> Result<(), TimelineSpecError> {
        if division == 0 || division > 64 {
            return Err(TimelineSpecError::InvalidSubBeatDivision(division));
        }
        self.snap_config.sub_beat_division = division;
        self.bump_rev();
        Ok(())
    }

    pub fn set_snap_tier(
        &mut self,
        kind: SnapTargetKind,
        enabled: bool,
        priority: u16,
        magnet_threshold_ticks: u64,
    ) {
        self.snap_config.tiers.insert(
            kind,
            SnapTierConfig {
                enabled,
                priority,
                magnet_threshold_ticks,
            },
        );
        self.bump_rev();
    }

    pub fn resolve_snap(&self, original_tick: u64) -> SnapDecision {
        if !self.snap_config.global_enabled {
            return SnapDecision {
                original_tick,
                resolved_tick: original_tick,
                signed_delta_ticks: 0,
                matched_kind: None,
                matched_label_zh: "未启用吸附",
                candidates_considered: 0,
            };
        }

        let mut candidates = Vec::new();
        for (&kind, cfg) in &self.snap_config.tiers {
            if !cfg.enabled {
                continue;
            }
            if let Some(snapped_tick) = self.nearest_tick_for_kind(kind, original_tick) {
                let distance_ticks = original_tick.abs_diff(snapped_tick);
                if distance_ticks <= cfg.magnet_threshold_ticks {
                    candidates.push(SnapCandidate {
                        target_kind: kind,
                        snapped_tick,
                        distance_ticks,
                        priority: cfg.priority,
                        label_zh: kind.label_zh(),
                    });
                }
            }
        }

        let count = candidates.len();
        if candidates.is_empty() {
            return SnapDecision {
                original_tick,
                resolved_tick: original_tick,
                signed_delta_ticks: 0,
                matched_kind: None,
                matched_label_zh: "超出磁力阈值",
                candidates_considered: 0,
            };
        }

        match self.snap_config.resolve_order {
            SnapResolveOrder::PriorityThenDistance => {
                candidates
                    .sort_by_key(|c| (c.priority, c.distance_ticks, c.target_kind, c.snapped_tick));
            }
            SnapResolveOrder::DistanceThenPriority => {
                candidates
                    .sort_by_key(|c| (c.distance_ticks, c.priority, c.target_kind, c.snapped_tick));
            }
        }

        let winner = &candidates[0];
        let signed_delta_ticks = i128::from(winner.snapped_tick) - i128::from(original_tick);
        SnapDecision {
            original_tick,
            resolved_tick: winner.snapped_tick,
            signed_delta_ticks,
            matched_kind: Some(winner.target_kind),
            matched_label_zh: winner.label_zh,
            candidates_considered: count,
        }
    }

    pub fn resolve_snap_relative(&self, anchor_tick: u64, drag_delta: i128) -> SnapDecision {
        let raw_target = (i128::from(anchor_tick) + drag_delta).max(0) as u64;
        if !self.snap_config.relative_mode {
            return self.resolve_snap(raw_target);
        }
        let anchor_sig = self.meter_map.active_signature_at_tick(anchor_tick);
        let beat_ticks = anchor_sig.ticks_per_beat(self.meter_map.ppq()).max(1);
        let step = (beat_ticks / u64::from(self.snap_config.sub_beat_division.max(1))).max(1);
        let abs_delta = drag_delta.unsigned_abs() as u64;
        let snapped_mag = ((abs_delta + step / 2) / step).saturating_mul(step);
        let resolved_tick = if drag_delta >= 0 {
            anchor_tick.saturating_add(snapped_mag)
        } else {
            anchor_tick.saturating_sub(snapped_mag)
        };
        let signed_delta_ticks = i128::from(resolved_tick) - i128::from(raw_target);
        SnapDecision {
            original_tick: raw_target,
            resolved_tick,
            signed_delta_ticks,
            matched_kind: Some(SnapTargetKind::SubBeat),
            matched_label_zh: "相对网格步长",
            candidates_considered: 1,
        }
    }

    pub fn snapshot(&self) -> TimelineStateSnapshot {
        let markers = self.markers_ordered();
        let regions = self.regions_ordered();
        let digest_hex = self.compute_digest(&markers, &regions);
        TimelineStateSnapshot {
            rev: self.rev,
            meter_map: self.meter_map.clone(),
            markers,
            regions,
            loop_brace: self.loop_brace.clone(),
            punch_range: self.punch_range.clone(),
            snap_config: self.snap_config.clone(),
            digest_hex,
        }
    }

    pub fn diagnostic_report(&self) -> TimelineDiagnosticReport {
        let markers = self.markers_ordered();
        let regions = self.regions_ordered();
        let digest_hex = self.compute_digest(&markers, &regions);
        let mut issues = Vec::new();

        let mut marker_ticks: BTreeMap<u64, usize> = BTreeMap::new();
        for m in &markers {
            *marker_ticks.entry(m.tick).or_insert(0) += 1;
        }
        for (tick, count) in marker_ticks {
            if count > 1 {
                issues.push(DiagnosticIssue {
                    code: "DUPLICATE_MARKER_TICK".to_string(),
                    severity: DiagnosticSeverity::Warning,
                    message_zh: format!("时刻 {tick} 存在 {count} 个重叠标记"),
                });
            }
        }

        let mut overlapping_pairs = 0usize;
        for i in 0..regions.len() {
            for j in (i + 1)..regions.len() {
                if regions[i].overlaps(regions[j].start_tick, regions[j].end_tick) {
                    overlapping_pairs += 1;
                    issues.push(DiagnosticIssue {
                        code: "OVERLAPPING_REGION".to_string(),
                        severity: DiagnosticSeverity::Warning,
                        message_zh: format!(
                            "区间「{}」与「{}」存在时间重叠",
                            regions[i].name, regions[j].name
                        ),
                    });
                }
            }
        }

        if self.loop_brace.enabled && self.loop_brace.start_tick >= self.loop_brace.end_tick {
            issues.push(DiagnosticIssue {
                code: "INVALID_LOOP_BRACE".to_string(),
                severity: DiagnosticSeverity::Error,
                message_zh: "循环区间已启用但起止边界非法".to_string(),
            });
        }

        if self.punch_range.enabled && self.punch_range.in_tick >= self.punch_range.out_tick {
            issues.push(DiagnosticIssue {
                code: "INVALID_PUNCH_RANGE".to_string(),
                severity: DiagnosticSeverity::Error,
                message_zh: "插录区间已启用但起止边界非法".to_string(),
            });
        }

        if self.loop_brace.enabled
            && self.punch_range.enabled
            && (self.punch_range.in_tick < self.loop_brace.start_tick
                || self.punch_range.out_tick > self.loop_brace.end_tick)
        {
            issues.push(DiagnosticIssue {
                code: "PUNCH_OUTSIDE_LOOP".to_string(),
                severity: DiagnosticSeverity::Warning,
                message_zh: "插录区间超出当前循环边界范围".to_string(),
            });
        }

        let snap_active_tiers = self
            .snap_config
            .tiers
            .values()
            .filter(|cfg| cfg.enabled)
            .count();
        if self.snap_config.global_enabled && snap_active_tiers == 0 {
            issues.push(DiagnosticIssue {
                code: "SNAP_NO_ACTIVE_TIER".to_string(),
                severity: DiagnosticSeverity::Info,
                message_zh: "已开启全局吸附，但未启用任何吸附层级".to_string(),
            });
        }

        let summary_zh = format!(
            "标记 {} 个，区间 {} 个（重叠 {} 对），循环{}，插录{}，启用吸附层级 {} 个，摘要 {}",
            markers.len(),
            regions.len(),
            overlapping_pairs,
            if self.loop_brace.enabled {
                "已启用"
            } else {
                "未启用"
            },
            if self.punch_range.enabled {
                "已启用"
            } else {
                "未启用"
            },
            snap_active_tiers,
            digest_hex
        );

        TimelineDiagnosticReport {
            marker_count: markers.len(),
            region_count: regions.len(),
            overlapping_region_pairs: overlapping_pairs,
            loop_active: self.loop_brace.enabled,
            punch_active: self.punch_range.enabled,
            snap_active_tiers,
            digest_hex,
            issues,
            summary_zh,
        }
    }

    fn nearest_tick_for_kind(&self, kind: SnapTargetKind, tick: u64) -> Option<u64> {
        match kind {
            SnapTargetKind::Bar => Some(self.meter_map.nearest_bar_tick(tick)),
            SnapTargetKind::Beat => Some(self.meter_map.nearest_beat_tick(tick)),
            SnapTargetKind::SubBeat => Some(
                self.meter_map
                    .nearest_sub_beat_tick(tick, self.snap_config.sub_beat_division),
            ),
            SnapTargetKind::Frame => Some(self.meter_map.nearest_frame_tick(tick)),
            SnapTargetKind::ZeroCrossing => nearest_in_set(&self.zero_crossings, tick),
            SnapTargetKind::MarkerEdge => {
                let mut edges = BTreeSet::new();
                for m in self.markers.values() {
                    edges.insert(m.tick);
                }
                for r in self.regions.values() {
                    edges.insert(r.start_tick);
                    edges.insert(r.end_tick);
                }
                nearest_in_set(&edges, tick)
            }
        }
    }

    fn resolve_region_bounds(
        &self,
        start_tick: u64,
        end_tick: u64,
        exclude_id: Option<RegionId>,
        policy: OverlapPolicy,
    ) -> Result<(u64, u64), TimelineSpecError> {
        match policy {
            OverlapPolicy::Allow => Ok((start_tick, end_tick)),
            OverlapPolicy::Reject => {
                for r in self.regions.values() {
                    if Some(r.id) == exclude_id {
                        continue;
                    }
                    if r.overlaps(start_tick, end_tick) {
                        return Err(TimelineSpecError::RegionOverlapRejected {
                            existing_id: r.id.0,
                        });
                    }
                }
                Ok((start_tick, end_tick))
            }
            OverlapPolicy::Clamp => {
                let mut cur_start = start_tick;
                let mut cur_end = end_tick;
                let mut others: Vec<&RegionRecord> = self
                    .regions
                    .values()
                    .filter(|r| Some(r.id) != exclude_id)
                    .collect();
                others.sort_by_key(|r| (r.start_tick, r.end_tick, r.id));
                for r in others {
                    if !r.overlaps(cur_start, cur_end) {
                        continue;
                    }
                    if r.start_tick <= cur_start && r.end_tick >= cur_end {
                        return Err(TimelineSpecError::RegionFullyOccluded {
                            start_tick,
                            end_tick,
                        });
                    }
                    if r.start_tick <= cur_start {
                        cur_start = r.end_tick;
                    } else if r.end_tick >= cur_end {
                        cur_end = r.start_tick;
                    } else {
                        cur_end = r.start_tick;
                    }
                    if cur_start >= cur_end {
                        return Err(TimelineSpecError::RegionFullyOccluded {
                            start_tick,
                            end_tick,
                        });
                    }
                }
                Ok((cur_start, cur_end))
            }
        }
    }

    fn reindex_markers(&mut self) {
        let ids: Vec<MarkerId> = self.markers_ordered().into_iter().map(|m| m.id).collect();
        for (idx, id) in ids.into_iter().enumerate() {
            if let Some(item) = self.markers.get_mut(&id) {
                item.order_index = idx;
            }
        }
    }

    fn reindex_regions(&mut self) {
        let ids: Vec<RegionId> = self.regions_ordered().into_iter().map(|r| r.id).collect();
        for (idx, id) in ids.into_iter().enumerate() {
            if let Some(item) = self.regions.get_mut(&id) {
                item.order_index = idx;
            }
        }
    }

    fn bump_rev(&mut self) {
        self.rev = self.rev.saturating_add(1);
    }

    fn compute_digest(&self, markers: &[MarkerRecord], regions: &[RegionRecord]) -> String {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        fn mix_byte(state: &mut u64, b: u8) {
            *state ^= u64::from(b);
            *state = state.wrapping_mul(0x0100_0000_01b3u64);
        }
        fn mix_u64(state: &mut u64, v: u64) {
            for b in v.to_le_bytes() {
                mix_byte(state, b);
            }
        }
        fn mix_str(state: &mut u64, s: &str) {
            mix_u64(state, s.len() as u64);
            for b in s.as_bytes() {
                mix_byte(state, *b);
            }
        }

        mix_u64(&mut h, u64::from(self.meter_map.ppq()));
        mix_u64(&mut h, u64::from(self.meter_map.sample_rate()));
        mix_u64(&mut h, u64::from(self.meter_map.tempo_bpm_milli()));
        mix_byte(&mut h, self.meter_map.frame_rate().code());
        for (&tick, sig) in self.meter_map.changes() {
            mix_u64(&mut h, tick);
            mix_u64(&mut h, u64::from(sig.numerator));
            mix_u64(&mut h, u64::from(sig.denominator));
        }
        mix_u64(&mut h, markers.len() as u64);
        for m in markers {
            mix_u64(&mut h, m.id.0);
            mix_str(&mut h, &m.name);
            mix_u64(&mut h, m.tick);
            mix_u64(&mut h, m.order_index as u64);
            mix_byte(&mut h, m.color.code());
            mix_byte(&mut h, m.category.code());
            mix_byte(&mut h, u8::from(m.locked));
            mix_str(&mut h, &m.note);
        }
        mix_u64(&mut h, regions.len() as u64);
        for r in regions {
            mix_u64(&mut h, r.id.0);
            mix_str(&mut h, &r.name);
            mix_u64(&mut h, r.start_tick);
            mix_u64(&mut h, r.end_tick);
            mix_u64(&mut h, r.order_index as u64);
            mix_byte(&mut h, r.color.code());
            mix_byte(&mut h, r.category.code());
            mix_byte(&mut h, u8::from(r.locked));
            mix_str(&mut h, &r.note);
        }
        mix_byte(&mut h, u8::from(self.loop_brace.enabled));
        mix_u64(&mut h, self.loop_brace.start_tick);
        mix_u64(&mut h, self.loop_brace.end_tick);
        mix_byte(&mut h, u8::from(self.punch_range.enabled));
        mix_u64(&mut h, self.punch_range.in_tick);
        mix_u64(&mut h, self.punch_range.out_tick);
        mix_byte(&mut h, u8::from(self.punch_range.auto_punch));
        mix_byte(&mut h, u8::from(self.snap_config.global_enabled));
        mix_byte(&mut h, u8::from(self.snap_config.relative_mode));
        mix_u64(&mut h, u64::from(self.snap_config.sub_beat_division));
        mix_byte(&mut h, self.snap_config.resolve_order.code());
        for (&kind, cfg) in &self.snap_config.tiers {
            mix_byte(&mut h, kind.code());
            mix_byte(&mut h, u8::from(cfg.enabled));
            mix_u64(&mut h, u64::from(cfg.priority));
            mix_u64(&mut h, cfg.magnet_threshold_ticks);
        }
        format!("{h:016x}")
    }
}

fn nearest_in_set(set: &BTreeSet<u64>, tick: u64) -> Option<u64> {
    let prev = set.range(..=tick).next_back().copied();
    let next = set.range((tick + 1)..).next().copied();
    match (prev, next) {
        (Some(p), Some(n)) => Some(pick_nearest(tick, p, n)),
        (Some(p), None) => Some(p),
        (None, Some(n)) => Some(n),
        (None, None) => None,
    }
}

fn validate_name(name: &str) -> Result<(), TimelineSpecError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(TimelineSpecError::EmptyName);
    }
    if trimmed.len() > MAX_NAME_BYTES {
        return Err(TimelineSpecError::NameTooLong(trimmed.len()));
    }
    Ok(())
}

fn validate_note(note: &str) -> Result<(), TimelineSpecError> {
    let trimmed = note.trim();
    if trimmed.len() > MAX_NOTE_BYTES {
        return Err(TimelineSpecError::NoteTooLong(trimmed.len()));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
