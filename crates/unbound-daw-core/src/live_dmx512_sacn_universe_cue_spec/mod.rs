use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_UNIVERSE: u16 = 1;
const MAX_UNIVERSE: u16 = 63_999;
const DMX_SLOT_COUNT: usize = 512;
const MAX_PRIORITY: u8 = 200;
const DEFAULT_PRIORITY: u8 = 100;
const SEQ_DROP_LOWER_BOUND: i8 = -20;
const DEFAULT_SOURCE_TIMEOUT_MS: u64 = 2_500;
const GRAND_MASTER_MAX: u8 = 255;

pub fn min_universe() -> u16 {
    MIN_UNIVERSE
}

pub fn max_universe() -> u16 {
    MAX_UNIVERSE
}

pub fn dmx_slot_count() -> usize {
    DMX_SLOT_COUNT
}

pub fn max_priority() -> u8 {
    MAX_PRIORITY
}

pub fn default_priority() -> u8 {
    DEFAULT_PRIORITY
}

pub fn default_source_timeout_ms() -> u64 {
    DEFAULT_SOURCE_TIMEOUT_MS
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DmxSacnError {
    InvalidUniverse {
        universe: u16,
    },
    InvalidChannel {
        channel: u16,
    },
    InvalidPriority {
        priority: u8,
    },
    UnsupportedStartCode {
        start_code: u8,
    },
    EmptySourceName,
    InvalidFrameRate {
        fps: u8,
    },
    InvalidTimecodeComponent {
        field: &'static str,
        value: u8,
        max: u8,
    },
    EmptyCueId,
    DuplicateCueId {
        cue_id: String,
    },
    CueNotFound {
        cue_id: String,
    },
    EmptyCueTargets {
        cue_id: String,
    },
    BlackoutInterlockLocked,
    InvalidInterlockKey,
    InterlockKeyMismatch,
}

impl fmt::Display for DmxSacnError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidUniverse { universe } => {
                write!(
                    f,
                    "无效的 sACN 宇宙编号：{}，合法范围为 {}..={}",
                    universe, MIN_UNIVERSE, MAX_UNIVERSE
                )
            }
            Self::InvalidChannel { channel } => {
                write!(
                    f,
                    "无效的 DMX512 通道编号：{}，合法范围为 1..={}",
                    channel, DMX_SLOT_COUNT
                )
            }
            Self::InvalidPriority { priority } => {
                write!(
                    f,
                    "无效的 sACN 源优先级：{}，合法范围为 0..={}",
                    priority, MAX_PRIORITY
                )
            }
            Self::UnsupportedStartCode { start_code } => {
                write!(
                    f,
                    "不支持的 DMX512 起始码：0x{:02X}，仅支持标准空起始码 0x00",
                    start_code
                )
            }
            Self::EmptySourceName => write!(f, "sACN 源名称不能为空"),
            Self::InvalidFrameRate { fps } => {
                write!(f, "无效的时间码帧率：{}，仅支持 24、25 或 30 帧每秒", fps)
            }
            Self::InvalidTimecodeComponent { field, value, max } => {
                write!(
                    f,
                    "无效的时间码分量 {}：{}，合法上限为 {}",
                    field, value, max
                )
            }
            Self::EmptyCueId => write!(f, "灯光 Cue 标识不能为空"),
            Self::DuplicateCueId { cue_id } => {
                write!(f, "灯光 Cue 标识已存在：{}", cue_id)
            }
            Self::CueNotFound { cue_id } => {
                write!(f, "未找到指定的灯光 Cue：{}", cue_id)
            }
            Self::EmptyCueTargets { cue_id } => {
                write!(f, "灯光 Cue '{}' 至少需要包含一个有效通道目标", cue_id)
            }
            Self::BlackoutInterlockLocked => {
                write!(f, "黑场互锁处于锁定状态，请先解锁后再解除黑场")
            }
            Self::InvalidInterlockKey => write!(f, "黑场互锁密钥不能为空"),
            Self::InterlockKeyMismatch => write!(f, "黑场互锁解锁密钥不匹配"),
        }
    }
}

impl Error for DmxSacnError {}

pub fn validate_universe(universe: u16) -> Result<(), DmxSacnError> {
    if (MIN_UNIVERSE..=MAX_UNIVERSE).contains(&universe) {
        Ok(())
    } else {
        Err(DmxSacnError::InvalidUniverse { universe })
    }
}

pub fn validate_channel(channel: u16) -> Result<usize, DmxSacnError> {
    if channel >= 1 && usize::from(channel) <= DMX_SLOT_COUNT {
        Ok(usize::from(channel - 1))
    } else {
        Err(DmxSacnError::InvalidChannel { channel })
    }
}

pub fn validate_priority(priority: u8) -> Result<(), DmxSacnError> {
    if priority <= MAX_PRIORITY {
        Ok(())
    } else {
        Err(DmxSacnError::InvalidPriority { priority })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DmxUniverseData {
    slots: [u8; DMX_SLOT_COUNT],
}

impl Default for DmxUniverseData {
    fn default() -> Self {
        Self::zeroed()
    }
}

impl DmxUniverseData {
    pub fn zeroed() -> Self {
        Self {
            slots: [0u8; DMX_SLOT_COUNT],
        }
    }

    pub fn from_array(slots: [u8; DMX_SLOT_COUNT]) -> Self {
        Self { slots }
    }

    pub fn as_slice(&self) -> &[u8; DMX_SLOT_COUNT] {
        &self.slots
    }

    pub fn get_channel(&self, channel: u16) -> Result<u8, DmxSacnError> {
        let index = validate_channel(channel)?;
        Ok(self.slots[index])
    }

    pub fn set_channel(&mut self, channel: u16, value: u8) -> Result<(), DmxSacnError> {
        let index = validate_channel(channel)?;
        self.slots[index] = value;
        Ok(())
    }

    pub fn active_channel_count(&self) -> usize {
        self.slots.iter().filter(|&&v| v > 0).count()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SourceCid([u8; 16]);

impl SourceCid {
    pub fn new(bytes: [u8; 16]) -> Self {
        Self(bytes)
    }

    pub fn as_bytes(&self) -> &[u8; 16] {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SacnPacket {
    pub cid: SourceCid,
    pub source_name: String,
    pub universe: u16,
    pub priority: u8,
    pub sequence: u8,
    pub start_code: u8,
    pub preview_data: bool,
    pub stream_terminated: bool,
    pub force_synchronization: bool,
    pub sync_address: u16,
    pub timestamp_ms: u64,
    pub slots: DmxUniverseData,
}

impl SacnPacket {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        cid: SourceCid,
        source_name: String,
        universe: u16,
        priority: u8,
        sequence: u8,
        timestamp_ms: u64,
        slots: DmxUniverseData,
    ) -> Result<Self, DmxSacnError> {
        let packet = Self {
            cid,
            source_name,
            universe,
            priority,
            sequence,
            start_code: 0x00,
            preview_data: false,
            stream_terminated: false,
            force_synchronization: false,
            sync_address: 0,
            timestamp_ms,
            slots,
        };
        packet.validate()?;
        Ok(packet)
    }

    pub fn validate(&self) -> Result<(), DmxSacnError> {
        validate_universe(self.universe)?;
        validate_priority(self.priority)?;
        if self.start_code != 0x00 {
            return Err(DmxSacnError::UnsupportedStartCode {
                start_code: self.start_code,
            });
        }
        if self.source_name.trim().is_empty() {
            return Err(DmxSacnError::EmptySourceName);
        }
        Ok(())
    }
}

pub fn is_sequence_in_order(previous: u8, incoming: u8) -> bool {
    let diff = incoming.wrapping_sub(previous) as i8;
    diff > 0 || diff <= SEQ_DROP_LOWER_BOUND
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergePolicy {
    Htp,
    Ltp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PacketIngestOutcome {
    Accepted,
    DroppedOutOfOrder,
    IgnoredPreview,
    StreamTerminated,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UniverseMergeResult {
    pub universe: u16,
    pub output: DmxUniverseData,
    pub winning_priority: Option<u8>,
    pub active_source_count: usize,
    pub participating_source_count: usize,
}

#[derive(Debug, Clone)]
struct SourceRecord {
    cid: SourceCid,
    priority: u8,
    last_sequence: u8,
    last_timestamp_ms: u64,
    ingestion_order: u64,
    slots: DmxUniverseData,
}

#[derive(Debug, Clone, Default)]
struct UniverseState {
    policy_override: Option<MergePolicy>,
    channel_policies: BTreeMap<u16, MergePolicy>,
    sources: BTreeMap<SourceCid, SourceRecord>,
}

#[derive(Debug, Clone)]
pub struct SacnMergeEngine {
    default_policy: MergePolicy,
    ignore_preview_data: bool,
    source_timeout_ms: u64,
    next_ingestion_order: u64,
    dropped_out_of_order_count: u64,
    universes: BTreeMap<u16, UniverseState>,
}

impl SacnMergeEngine {
    pub fn new(default_policy: MergePolicy) -> Self {
        Self {
            default_policy,
            ignore_preview_data: true,
            source_timeout_ms: DEFAULT_SOURCE_TIMEOUT_MS,
            next_ingestion_order: 0,
            dropped_out_of_order_count: 0,
            universes: BTreeMap::new(),
        }
    }

    pub fn set_ignore_preview_data(&mut self, ignore: bool) {
        self.ignore_preview_data = ignore;
    }

    pub fn set_source_timeout_ms(&mut self, timeout_ms: u64) {
        self.source_timeout_ms = timeout_ms;
    }

    pub fn set_universe_policy(
        &mut self,
        universe: u16,
        policy: MergePolicy,
    ) -> Result<(), DmxSacnError> {
        validate_universe(universe)?;
        let state = self.universes.entry(universe).or_default();
        state.policy_override = Some(policy);
        Ok(())
    }

    pub fn set_channel_policy(
        &mut self,
        universe: u16,
        channel: u16,
        policy: MergePolicy,
    ) -> Result<(), DmxSacnError> {
        validate_universe(universe)?;
        let _ = validate_channel(channel)?;
        let state = self.universes.entry(universe).or_default();
        state.channel_policies.insert(channel, policy);
        Ok(())
    }

    pub fn ingest_packet(
        &mut self,
        packet: SacnPacket,
    ) -> Result<PacketIngestOutcome, DmxSacnError> {
        packet.validate()?;

        if self.ignore_preview_data && packet.preview_data {
            return Ok(PacketIngestOutcome::IgnoredPreview);
        }

        let state = self.universes.entry(packet.universe).or_default();

        if packet.stream_terminated {
            state.sources.remove(&packet.cid);
            return Ok(PacketIngestOutcome::StreamTerminated);
        }

        if let Some(existing) = state.sources.get(&packet.cid) {
            if !is_sequence_in_order(existing.last_sequence, packet.sequence) {
                self.dropped_out_of_order_count = self.dropped_out_of_order_count.saturating_add(1);
                return Ok(PacketIngestOutcome::DroppedOutOfOrder);
            }
        }

        self.next_ingestion_order = self.next_ingestion_order.saturating_add(1);
        let record = SourceRecord {
            cid: packet.cid,
            priority: packet.priority,
            last_sequence: packet.sequence,
            last_timestamp_ms: packet.timestamp_ms,
            ingestion_order: self.next_ingestion_order,
            slots: packet.slots,
        };
        state.sources.insert(packet.cid, record);
        Ok(PacketIngestOutcome::Accepted)
    }

    pub fn prune_expired_sources(&mut self, now_ms: u64) -> usize {
        let mut removed = 0usize;
        let timeout = self.source_timeout_ms;
        for state in self.universes.values_mut() {
            let before = state.sources.len();
            state
                .sources
                .retain(|_, rec| now_ms.saturating_sub(rec.last_timestamp_ms) <= timeout);
            removed += before.saturating_sub(state.sources.len());
        }
        removed
    }

    pub fn merge_universe(&self, universe: u16) -> Result<UniverseMergeResult, DmxSacnError> {
        validate_universe(universe)?;
        let Some(state) = self.universes.get(&universe) else {
            return Ok(UniverseMergeResult {
                universe,
                output: DmxUniverseData::zeroed(),
                winning_priority: None,
                active_source_count: 0,
                participating_source_count: 0,
            });
        };

        if state.sources.is_empty() {
            return Ok(UniverseMergeResult {
                universe,
                output: DmxUniverseData::zeroed(),
                winning_priority: None,
                active_source_count: 0,
                participating_source_count: 0,
            });
        }

        let mut max_prio = 0u8;
        for rec in state.sources.values() {
            if rec.priority > max_prio {
                max_prio = rec.priority;
            }
        }

        let contenders: Vec<&SourceRecord> = state
            .sources
            .values()
            .filter(|rec| rec.priority == max_prio)
            .collect();

        let base_policy = state.policy_override.unwrap_or(self.default_policy);
        let mut merged = [0u8; DMX_SLOT_COUNT];

        for (idx, slot) in merged.iter_mut().enumerate() {
            let channel_num = (idx + 1) as u16;
            let policy = state
                .channel_policies
                .get(&channel_num)
                .copied()
                .unwrap_or(base_policy);

            match policy {
                MergePolicy::Htp => {
                    let mut best = 0u8;
                    for rec in &contenders {
                        let val = rec.slots.as_slice()[idx];
                        if val > best {
                            best = val;
                        }
                    }
                    *slot = best;
                }
                MergePolicy::Ltp => {
                    let mut latest_key: Option<(u64, u64, SourceCid)> = None;
                    let mut latest_val = 0u8;
                    for rec in &contenders {
                        let candidate_key = (rec.last_timestamp_ms, rec.ingestion_order, rec.cid);
                        let is_newer = match latest_key {
                            None => true,
                            Some(current) => candidate_key > current,
                        };
                        if is_newer {
                            latest_key = Some(candidate_key);
                            latest_val = rec.slots.as_slice()[idx];
                        }
                    }
                    *slot = latest_val;
                }
            }
        }

        Ok(UniverseMergeResult {
            universe,
            output: DmxUniverseData::from_array(merged),
            winning_priority: Some(max_prio),
            active_source_count: state.sources.len(),
            participating_source_count: contenders.len(),
        })
    }

    pub fn merge_all_universes(&self) -> BTreeMap<u16, UniverseMergeResult> {
        let mut results = BTreeMap::new();
        for &universe in self.universes.keys() {
            if let Ok(result) = self.merge_universe(universe) {
                results.insert(universe, result);
            }
        }
        results
    }

    pub fn dropped_out_of_order_count(&self) -> u64 {
        self.dropped_out_of_order_count
    }

    pub fn active_universes(&self) -> BTreeSet<u16> {
        self.universes
            .iter()
            .filter(|(_, state)| !state.sources.is_empty())
            .map(|(&u, _)| u)
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub fps: u8,
}

impl Timecode {
    pub fn new(
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        fps: u8,
    ) -> Result<Self, DmxSacnError> {
        if fps != 24 && fps != 25 && fps != 30 {
            return Err(DmxSacnError::InvalidFrameRate { fps });
        }
        if hours > 23 {
            return Err(DmxSacnError::InvalidTimecodeComponent {
                field: "小时",
                value: hours,
                max: 23,
            });
        }
        if minutes > 59 {
            return Err(DmxSacnError::InvalidTimecodeComponent {
                field: "分钟",
                value: minutes,
                max: 59,
            });
        }
        if seconds > 59 {
            return Err(DmxSacnError::InvalidTimecodeComponent {
                field: "秒",
                value: seconds,
                max: 59,
            });
        }
        if frames >= fps {
            return Err(DmxSacnError::InvalidTimecodeComponent {
                field: "帧",
                value: frames,
                max: fps - 1,
            });
        }
        Ok(Self {
            hours,
            minutes,
            seconds,
            frames,
            fps,
        })
    }

    pub fn to_total_frames(&self) -> u64 {
        let total_seconds =
            u64::from(self.hours) * 3600 + u64::from(self.minutes) * 60 + u64::from(self.seconds);
        total_seconds * u64::from(self.fps) + u64::from(self.frames)
    }

    pub fn to_millis(&self) -> u64 {
        let total_frames = self.to_total_frames();
        (total_frames * 1000) / u64::from(self.fps)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FadeCurve {
    Linear,
    SCurve,
}

impl FadeCurve {
    pub fn evaluate(&self, progress: f64) -> f64 {
        let t = progress.clamp(0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::SCurve => t * t * (3.0 - 2.0 * t),
        }
    }

    pub fn interpolate_u8(&self, from: u8, to: u8, progress: f64) -> u8 {
        let factor = self.evaluate(progress);
        let start = f64::from(from);
        let end = f64::from(to);
        let blended = start + (end - start) * factor;
        blended.round().clamp(0.0, 255.0) as u8
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CuePhase {
    Idle,
    FadingIn,
    Holding,
    FadingOut,
    Completed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LightingCue {
    pub cue_id: String,
    pub trigger_time_ms: u64,
    pub fade_in_ms: u64,
    pub hold_ms: Option<u64>,
    pub fade_out_ms: u64,
    pub curve: FadeCurve,
    pub priority: u8,
    pub merge_policy: MergePolicy,
    pub targets: BTreeMap<u16, BTreeMap<u16, u8>>,
}

impl LightingCue {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        cue_id: String,
        trigger_time_ms: u64,
        fade_in_ms: u64,
        hold_ms: Option<u64>,
        fade_out_ms: u64,
        curve: FadeCurve,
        priority: u8,
        merge_policy: MergePolicy,
        targets: BTreeMap<u16, BTreeMap<u16, u8>>,
    ) -> Result<Self, DmxSacnError> {
        if cue_id.trim().is_empty() {
            return Err(DmxSacnError::EmptyCueId);
        }
        validate_priority(priority)?;
        let mut total_channels = 0usize;
        for (&universe, channels) in &targets {
            validate_universe(universe)?;
            for &ch in channels.keys() {
                let _ = validate_channel(ch)?;
                total_channels += 1;
            }
        }
        if total_channels == 0 {
            return Err(DmxSacnError::EmptyCueTargets { cue_id });
        }
        Ok(Self {
            cue_id,
            trigger_time_ms,
            fade_in_ms,
            hold_ms,
            fade_out_ms,
            curve,
            priority,
            merge_policy,
            targets,
        })
    }

    pub fn phase_at(&self, now_ms: u64) -> CuePhase {
        if now_ms < self.trigger_time_ms {
            return CuePhase::Idle;
        }
        let elapsed = now_ms - self.trigger_time_ms;
        if self.fade_in_ms > 0 && elapsed < self.fade_in_ms {
            return CuePhase::FadingIn;
        }
        let Some(hold) = self.hold_ms else {
            return CuePhase::Holding;
        };
        let fade_out_start = self.fade_in_ms.saturating_add(hold);
        if elapsed < fade_out_start {
            return CuePhase::Holding;
        }
        let fade_out_end = fade_out_start.saturating_add(self.fade_out_ms);
        if self.fade_out_ms > 0 && elapsed < fade_out_end {
            return CuePhase::FadingOut;
        }
        CuePhase::Completed
    }

    pub fn intensity_factor_at(&self, now_ms: u64) -> f64 {
        match self.phase_at(now_ms) {
            CuePhase::Idle | CuePhase::Completed => 0.0,
            CuePhase::Holding => 1.0,
            CuePhase::FadingIn => {
                let elapsed = now_ms - self.trigger_time_ms;
                let progress = elapsed as f64 / self.fade_in_ms as f64;
                self.curve.evaluate(progress)
            }
            CuePhase::FadingOut => {
                let elapsed = now_ms - self.trigger_time_ms;
                let hold = self.hold_ms.unwrap_or(0);
                let fade_out_start = self.fade_in_ms.saturating_add(hold);
                let out_elapsed = elapsed.saturating_sub(fade_out_start);
                let progress = out_elapsed as f64 / self.fade_out_ms as f64;
                1.0 - self.curve.evaluate(progress)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueEvaluationSummary {
    pub time_ms: u64,
    pub cue_phases: BTreeMap<String, CuePhase>,
    pub universe_frames: BTreeMap<u16, DmxUniverseData>,
}

#[derive(Debug, Clone, Default)]
pub struct TimecodeCueEngine {
    cues: BTreeMap<String, LightingCue>,
}

impl TimecodeCueEngine {
    pub fn new() -> Self {
        Self {
            cues: BTreeMap::new(),
        }
    }

    pub fn add_cue(&mut self, cue: LightingCue) -> Result<(), DmxSacnError> {
        if self.cues.contains_key(&cue.cue_id) {
            return Err(DmxSacnError::DuplicateCueId { cue_id: cue.cue_id });
        }
        self.cues.insert(cue.cue_id.clone(), cue);
        Ok(())
    }

    pub fn remove_cue(&mut self, cue_id: &str) -> Result<LightingCue, DmxSacnError> {
        self.cues
            .remove(cue_id)
            .ok_or_else(|| DmxSacnError::CueNotFound {
                cue_id: cue_id.to_string(),
            })
    }

    pub fn cue_count(&self) -> usize {
        self.cues.len()
    }

    pub fn evaluate_at_timecode(&self, timecode: Timecode) -> CueEvaluationSummary {
        self.evaluate_at_ms(timecode.to_millis())
    }

    pub fn evaluate_at_ms(&self, now_ms: u64) -> CueEvaluationSummary {
        let mut cue_phases = BTreeMap::new();
        let mut per_universe_active: BTreeMap<u16, Vec<(&LightingCue, f64)>> = BTreeMap::new();

        for cue in self.cues.values() {
            let phase = cue.phase_at(now_ms);
            cue_phases.insert(cue.cue_id.clone(), phase);
            let factor = cue.intensity_factor_at(now_ms);
            if factor > 0.0 {
                for &universe in cue.targets.keys() {
                    per_universe_active
                        .entry(universe)
                        .or_default()
                        .push((cue, factor));
                }
            }
        }

        let mut universe_frames = BTreeMap::new();
        for (universe, active_cues) in per_universe_active {
            let mut max_prio = 0u8;
            for (cue, _) in &active_cues {
                if cue.priority > max_prio {
                    max_prio = cue.priority;
                }
            }

            let mut frame = DmxUniverseData::zeroed();
            let mut ltp_winners: BTreeMap<u16, (u64, &str, u8)> = BTreeMap::new();

            for (cue, factor) in &active_cues {
                if cue.priority != max_prio {
                    continue;
                }
                if let Some(channels) = cue.targets.get(&universe) {
                    for (&ch, &target_val) in channels {
                        let scaled =
                            (f64::from(target_val) * *factor).round().clamp(0.0, 255.0) as u8;
                        match cue.merge_policy {
                            MergePolicy::Htp => {
                                if let Ok(current) = frame.get_channel(ch) {
                                    if scaled > current {
                                        let _ = frame.set_channel(ch, scaled);
                                    }
                                }
                            }
                            MergePolicy::Ltp => {
                                let candidate = (cue.trigger_time_ms, cue.cue_id.as_str(), scaled);
                                let replace = match ltp_winners.get(&ch) {
                                    None => true,
                                    Some(existing) => {
                                        (candidate.0, candidate.1) > (existing.0, existing.1)
                                    }
                                };
                                if replace {
                                    ltp_winners.insert(ch, candidate);
                                    let _ = frame.set_channel(ch, scaled);
                                }
                            }
                        }
                    }
                }
            }

            universe_frames.insert(universe, frame);
        }

        CueEvaluationSummary {
            time_ms: now_ms,
            cue_phases,
            universe_frames,
        }
    }
}

#[derive(Debug, Clone)]
pub struct BlackoutInterlock {
    engaged: bool,
    locked_key: Option<String>,
    reason: Option<String>,
    grand_master: u8,
    exempt_channels: BTreeMap<u16, BTreeSet<u16>>,
}

impl Default for BlackoutInterlock {
    fn default() -> Self {
        Self::new()
    }
}

impl BlackoutInterlock {
    pub fn new() -> Self {
        Self {
            engaged: false,
            locked_key: None,
            reason: None,
            grand_master: GRAND_MASTER_MAX,
            exempt_channels: BTreeMap::new(),
        }
    }

    pub fn is_engaged(&self) -> bool {
        self.engaged
    }

    pub fn is_locked(&self) -> bool {
        self.locked_key.is_some()
    }

    pub fn reason(&self) -> Option<&str> {
        self.reason.as_deref()
    }

    pub fn grand_master(&self) -> u8 {
        self.grand_master
    }

    pub fn set_grand_master(&mut self, level: u8) {
        self.grand_master = level;
    }

    pub fn add_exempt_channel(&mut self, universe: u16, channel: u16) -> Result<(), DmxSacnError> {
        validate_universe(universe)?;
        let _ = validate_channel(channel)?;
        self.exempt_channels
            .entry(universe)
            .or_default()
            .insert(channel);
        Ok(())
    }

    pub fn remove_exempt_channel(
        &mut self,
        universe: u16,
        channel: u16,
    ) -> Result<(), DmxSacnError> {
        validate_universe(universe)?;
        let _ = validate_channel(channel)?;
        if let Some(channels) = self.exempt_channels.get_mut(&universe) {
            channels.remove(&channel);
        }
        Ok(())
    }

    pub fn engage(&mut self, reason: Option<String>) {
        self.engaged = true;
        self.reason = reason;
    }

    pub fn lock(&mut self, key: String) -> Result<(), DmxSacnError> {
        if key.trim().is_empty() {
            return Err(DmxSacnError::InvalidInterlockKey);
        }
        self.engaged = true;
        self.locked_key = Some(key);
        Ok(())
    }

    pub fn unlock(&mut self, key: &str) -> Result<(), DmxSacnError> {
        match self.locked_key.as_deref() {
            Some(expected) if expected == key => {
                self.locked_key = None;
                Ok(())
            }
            Some(_) => Err(DmxSacnError::InterlockKeyMismatch),
            None => Ok(()),
        }
    }

    pub fn release(&mut self) -> Result<(), DmxSacnError> {
        if self.locked_key.is_some() {
            return Err(DmxSacnError::BlackoutInterlockLocked);
        }
        self.engaged = false;
        self.reason = None;
        Ok(())
    }

    pub fn apply(
        &self,
        universe: u16,
        frame: &DmxUniverseData,
    ) -> Result<DmxUniverseData, DmxSacnError> {
        validate_universe(universe)?;
        let exempt_set = self.exempt_channels.get(&universe);
        let mut out = [0u8; DMX_SLOT_COUNT];

        for (idx, dst) in out.iter_mut().enumerate() {
            let ch = (idx + 1) as u16;
            let raw = frame.as_slice()[idx];
            let is_exempt = exempt_set.is_some_and(|set| set.contains(&ch));
            if self.engaged && !is_exempt {
                *dst = 0;
            } else if is_exempt {
                *dst = raw;
            } else {
                let scaled = (u16::from(raw) * u16::from(self.grand_master) + 127) / 255;
                *dst = scaled.min(255) as u8;
            }
        }

        Ok(DmxUniverseData::from_array(out))
    }
}

#[derive(Debug, Clone)]
pub struct LightingShowController {
    sacn: SacnMergeEngine,
    cues: TimecodeCueEngine,
    blackout: BlackoutInterlock,
    cue_merge_policy: MergePolicy,
}

impl LightingShowController {
    pub fn new(default_policy: MergePolicy) -> Self {
        Self {
            sacn: SacnMergeEngine::new(default_policy),
            cues: TimecodeCueEngine::new(),
            blackout: BlackoutInterlock::new(),
            cue_merge_policy: default_policy,
        }
    }

    pub fn sacn(&self) -> &SacnMergeEngine {
        &self.sacn
    }

    pub fn sacn_mut(&mut self) -> &mut SacnMergeEngine {
        &mut self.sacn
    }

    pub fn cues(&self) -> &TimecodeCueEngine {
        &self.cues
    }

    pub fn cues_mut(&mut self) -> &mut TimecodeCueEngine {
        &mut self.cues
    }

    pub fn blackout(&self) -> &BlackoutInterlock {
        &self.blackout
    }

    pub fn blackout_mut(&mut self) -> &mut BlackoutInterlock {
        &mut self.blackout
    }

    pub fn render_universe_at_ms(
        &self,
        universe: u16,
        now_ms: u64,
    ) -> Result<DmxUniverseData, DmxSacnError> {
        validate_universe(universe)?;
        let sacn_res = self.sacn.merge_universe(universe)?;
        let cue_summary = self.cues.evaluate_at_ms(now_ms);
        let combined = match cue_summary.universe_frames.get(&universe) {
            None => sacn_res.output,
            Some(cue_frame) => {
                let mut slots = [0u8; DMX_SLOT_COUNT];
                for (idx, dst) in slots.iter_mut().enumerate() {
                    let s_val = sacn_res.output.as_slice()[idx];
                    let c_val = cue_frame.as_slice()[idx];
                    *dst = match self.cue_merge_policy {
                        MergePolicy::Htp => s_val.max(c_val),
                        MergePolicy::Ltp => {
                            if c_val > 0 {
                                c_val
                            } else {
                                s_val
                            }
                        }
                    };
                }
                DmxUniverseData::from_array(slots)
            }
        };
        self.blackout.apply(universe, &combined)
    }
}

#[cfg(test)]
mod tests;
