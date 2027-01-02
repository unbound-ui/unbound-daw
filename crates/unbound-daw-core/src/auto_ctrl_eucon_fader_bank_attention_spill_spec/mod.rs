use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EuconSpecError {
    pub code: EuconErrorCode,
    pub message: String,
}

impl EuconSpecError {
    pub fn new(code: EuconErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for EuconSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for EuconSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EuconErrorCode {
    InvalidBankWidth,
    InvalidSlotIndex,
    InvalidTrackId,
    TrackNotFound,
    AttentionLocked,
    SpillDepthExceeded,
    SpillStackEmpty,
    DuplicateSpillTarget,
    InvalidRawValue,
    InvalidNormalizedValue,
    InvalidDecibelValue,
    InvalidTouchConfig,
    InvalidChannelBinding,
}

pub type TrackId = u64;
pub type SlotIndex = usize;
pub type TimestampMs = u64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrackKind {
    Audio,
    Instrument,
    Aux,
    Vca,
    Folder,
    Master,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackDescriptor {
    pub id: TrackId,
    pub name: String,
    pub kind: TrackKind,
    pub visible: bool,
    pub parent_folder: Option<TrackId>,
    pub vca_owner: Option<TrackId>,
    pub members: Vec<TrackId>,
}

impl TrackDescriptor {
    pub fn new(
        id: TrackId,
        name: impl Into<String>,
        kind: TrackKind,
    ) -> Result<Self, EuconSpecError> {
        if id == 0 {
            return Err(EuconSpecError::new(
                EuconErrorCode::InvalidTrackId,
                "轨道标识不能为零",
            ));
        }
        Ok(Self {
            id,
            name: name.into(),
            kind,
            visible: true,
            parent_folder: None,
            vca_owner: None,
            members: Vec::new(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SurfaceProfile {
    SingleBank8,
    DualBank16,
    TripleBank24,
    ConsoleBank32,
    Custom(usize),
}

impl SurfaceProfile {
    pub fn slot_count(&self) -> Result<usize, EuconSpecError> {
        let count = match *self {
            Self::SingleBank8 => 8,
            Self::DualBank16 => 16,
            Self::TripleBank24 => 24,
            Self::ConsoleBank32 => 32,
            Self::Custom(width) => width,
        };
        if count == 0 || count > 64 {
            return Err(EuconSpecError::new(
                EuconErrorCode::InvalidBankWidth,
                format!("无效的推子组物理槽位宽度：{count}，允许范围为 1 到 64"),
            ));
        }
        Ok(count)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SlotRole {
    Unassigned,
    BankChannel,
    AttentionDedicated,
    SpillMasterPinned,
    SpillMember,
    UserPinned,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaderSlotAssignment {
    pub slot_index: SlotIndex,
    pub track_id: Option<TrackId>,
    pub role: SlotRole,
    pub locked: bool,
    pub raw_fader: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EuconBankLayoutConfig {
    pub profile: SurfaceProfile,
    pub dedicated_attention_slot: Option<SlotIndex>,
    pub keep_spill_master_on_first_slot: bool,
    pub max_spill_depth: usize,
}

impl Default for EuconBankLayoutConfig {
    fn default() -> Self {
        Self {
            profile: SurfaceProfile::SingleBank8,
            dedicated_attention_slot: None,
            keep_spill_master_on_first_slot: true,
            max_spill_depth: 4,
        }
    }
}

impl EuconBankLayoutConfig {
    pub fn validate(&self) -> Result<usize, EuconSpecError> {
        let width = self.profile.slot_count()?;
        if let Some(slot) = self.dedicated_attention_slot
            && slot >= width
        {
            return Err(EuconSpecError::new(
                EuconErrorCode::InvalidSlotIndex,
                format!("专用焦点槽位索引 {slot} 超出推子组宽度 {width}"),
            ));
        }
        if self.max_spill_depth == 0 || self.max_spill_depth > 16 {
            return Err(EuconSpecError::new(
                EuconErrorCode::SpillDepthExceeded,
                format!(
                    "展开栈最大深度无效：{}，允许范围为 1 到 16",
                    self.max_spill_depth
                ),
            ));
        }
        Ok(width)
    }

    pub fn dynamic_slot_indices(&self) -> Result<Vec<SlotIndex>, EuconSpecError> {
        let width = self.validate()?;
        let mut indices = Vec::with_capacity(width);
        for slot in 0..width {
            if self.dedicated_attention_slot == Some(slot) {
                continue;
            }
            indices.push(slot);
        }
        Ok(indices)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AttentionPolicy {
    FollowSelection,
    FollowLastTouched,
    LockedToTrack(TrackId),
    Disabled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttentionTrigger {
    SelectionChanged,
    TrackTouched,
    ManualFocus,
    SpillRestore,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttentionState {
    pub policy: AttentionPolicy,
    pub active_track: Option<TrackId>,
    pub scroll_into_bank: bool,
    pub history: Vec<TrackId>,
}

impl Default for AttentionState {
    fn default() -> Self {
        Self {
            policy: AttentionPolicy::FollowSelection,
            active_track: None,
            scroll_into_bank: true,
            history: Vec::new(),
        }
    }
}

impl AttentionState {
    pub fn apply_event(
        &mut self,
        track_id: TrackId,
        trigger: AttentionTrigger,
        known_tracks: &BTreeMap<TrackId, TrackDescriptor>,
    ) -> Result<bool, EuconSpecError> {
        if !known_tracks.contains_key(&track_id) {
            return Err(EuconSpecError::new(
                EuconErrorCode::TrackNotFound,
                format!("焦点追踪失败：未找到轨道 {track_id}"),
            ));
        }
        let should_switch = match (self.policy, trigger) {
            (AttentionPolicy::Disabled, AttentionTrigger::ManualFocus) => true,
            (AttentionPolicy::Disabled, _) => false,
            (AttentionPolicy::LockedToTrack(locked_id), AttentionTrigger::ManualFocus) => {
                if locked_id != track_id {
                    return Err(EuconSpecError::new(
                        EuconErrorCode::AttentionLocked,
                        format!("焦点当前已锁定到轨道 {locked_id}，无法切换至轨道 {track_id}"),
                    ));
                }
                true
            }
            (AttentionPolicy::LockedToTrack(_), AttentionTrigger::SpillRestore) => true,
            (AttentionPolicy::LockedToTrack(_), _) => false,
            (AttentionPolicy::FollowSelection, AttentionTrigger::SelectionChanged)
            | (AttentionPolicy::FollowSelection, AttentionTrigger::ManualFocus)
            | (AttentionPolicy::FollowSelection, AttentionTrigger::SpillRestore) => true,
            (AttentionPolicy::FollowSelection, AttentionTrigger::TrackTouched) => false,
            (AttentionPolicy::FollowLastTouched, AttentionTrigger::TrackTouched)
            | (AttentionPolicy::FollowLastTouched, AttentionTrigger::ManualFocus)
            | (AttentionPolicy::FollowLastTouched, AttentionTrigger::SpillRestore) => true,
            (AttentionPolicy::FollowLastTouched, AttentionTrigger::SelectionChanged) => false,
        };
        if !should_switch {
            return Ok(false);
        }
        let target = match self.policy {
            AttentionPolicy::LockedToTrack(locked_id)
                if trigger == AttentionTrigger::SpillRestore =>
            {
                if known_tracks.contains_key(&locked_id) {
                    locked_id
                } else {
                    track_id
                }
            }
            _ => track_id,
        };
        let changed = self.active_track != Some(target);
        self.active_track = Some(target);
        if changed {
            if self.history.len() >= 32 {
                self.history.remove(0);
            }
            self.history.push(target);
        }
        Ok(changed)
    }

    pub fn lock_to(
        &mut self,
        track_id: TrackId,
        known_tracks: &BTreeMap<TrackId, TrackDescriptor>,
    ) -> Result<(), EuconSpecError> {
        if !known_tracks.contains_key(&track_id) {
            return Err(EuconSpecError::new(
                EuconErrorCode::TrackNotFound,
                format!("无法锁定焦点：未找到轨道 {track_id}"),
            ));
        }
        self.policy = AttentionPolicy::LockedToTrack(track_id);
        self.active_track = Some(track_id);
        Ok(())
    }

    pub fn unlock(&mut self, fallback_policy: AttentionPolicy) -> Result<(), EuconSpecError> {
        if matches!(fallback_policy, AttentionPolicy::LockedToTrack(_)) {
            return Err(EuconSpecError::new(
                EuconErrorCode::InvalidChannelBinding,
                "解锁焦点时必须指定非锁定策略",
            ));
        }
        self.policy = fallback_policy;
        Ok(())
    }

    pub fn prune_missing(&mut self, known_tracks: &BTreeMap<TrackId, TrackDescriptor>) {
        if let Some(active) = self.active_track
            && !known_tracks.contains_key(&active)
        {
            self.active_track = None;
        }
        if let AttentionPolicy::LockedToTrack(locked) = self.policy
            && !known_tracks.contains_key(&locked)
        {
            self.policy = AttentionPolicy::FollowSelection;
        }
        self.history.retain(|id| known_tracks.contains_key(id));
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpillKind {
    VcaMembers,
    FolderChildren,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpillSnapshot {
    pub master_track: TrackId,
    pub kind: SpillKind,
    pub previous_bank_offset: usize,
    pub previous_attention: Option<TrackId>,
    pub previous_pinned_slots: BTreeMap<SlotIndex, TrackId>,
    pub previous_slots: Vec<FaderSlotAssignment>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FaderTaperPoint {
    pub raw: u16,
    pub db_tenths: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaderCurve14Bit {
    pub points: Vec<FaderTaperPoint>,
    pub unity_raw: u16,
    pub unity_snap_radius: u16,
}

impl Default for FaderCurve14Bit {
    fn default() -> Self {
        Self {
            points: vec![
                FaderTaperPoint {
                    raw: 0,
                    db_tenths: -900,
                },
                FaderTaperPoint {
                    raw: 1638,
                    db_tenths: -600,
                },
                FaderTaperPoint {
                    raw: 3277,
                    db_tenths: -400,
                },
                FaderTaperPoint {
                    raw: 6554,
                    db_tenths: -200,
                },
                FaderTaperPoint {
                    raw: 9421,
                    db_tenths: -100,
                },
                FaderTaperPoint {
                    raw: 12288,
                    db_tenths: 0,
                },
                FaderTaperPoint {
                    raw: 14336,
                    db_tenths: 60,
                },
                FaderTaperPoint {
                    raw: 16383,
                    db_tenths: 120,
                },
            ],
            unity_raw: 12288,
            unity_snap_radius: 16,
        }
    }
}

impl FaderCurve14Bit {
    pub fn pack_msb_lsb(msb: u8, lsb: u8) -> Result<u16, EuconSpecError> {
        if msb > 127 || lsb > 127 {
            return Err(EuconSpecError::new(
                EuconErrorCode::InvalidRawValue,
                format!("14-bit 推子字节超出 7-bit 范围：高位 {msb}，低位 {lsb}"),
            ));
        }
        Ok((u16::from(msb) << 7) | u16::from(lsb))
    }

    pub fn unpack_msb_lsb(raw: u16) -> Result<(u8, u8), EuconSpecError> {
        if raw > 16383 {
            return Err(EuconSpecError::new(
                EuconErrorCode::InvalidRawValue,
                format!("14-bit 推子原始值超出范围：{raw}，最大允许 16383"),
            ));
        }
        let msb = ((raw >> 7) & 0x7f) as u8;
        let lsb = (raw & 0x7f) as u8;
        Ok((msb, lsb))
    }

    pub fn normalized_to_raw(normalized: f64) -> Result<u16, EuconSpecError> {
        if !normalized.is_finite() {
            return Err(EuconSpecError::new(
                EuconErrorCode::InvalidNormalizedValue,
                "归一化推子位置必须为有限数值",
            ));
        }
        if !(0.0..=1.0).contains(&normalized) {
            return Err(EuconSpecError::new(
                EuconErrorCode::InvalidNormalizedValue,
                format!("归一化推子位置 {normalized} 超出范围 0.0 到 1.0"),
            ));
        }
        let raw = (normalized * 16383.0).round() as u16;
        Ok(raw.min(16383))
    }

    pub fn raw_to_normalized(raw: u16) -> Result<f64, EuconSpecError> {
        if raw > 16383 {
            return Err(EuconSpecError::new(
                EuconErrorCode::InvalidRawValue,
                format!("14-bit 推子原始值超出范围：{raw}，最大允许 16383"),
            ));
        }
        Ok(f64::from(raw) / 16383.0)
    }

    pub fn apply_unity_snap(&self, raw: u16) -> Result<u16, EuconSpecError> {
        if raw > 16383 {
            return Err(EuconSpecError::new(
                EuconErrorCode::InvalidRawValue,
                format!("14-bit 推子原始值超出范围：{raw}，最大允许 16383"),
            ));
        }
        if raw.abs_diff(self.unity_raw) <= self.unity_snap_radius {
            Ok(self.unity_raw)
        } else {
            Ok(raw)
        }
    }

    pub fn raw_to_db(&self, raw: u16) -> Result<f64, EuconSpecError> {
        if raw > 16383 {
            return Err(EuconSpecError::new(
                EuconErrorCode::InvalidRawValue,
                format!("14-bit 推子原始值超出范围：{raw}，最大允许 16383"),
            ));
        }
        if self.points.len() < 2 {
            return Err(EuconSpecError::new(
                EuconErrorCode::InvalidDecibelValue,
                "推子曲线至少需要两个控制点",
            ));
        }
        for pair in self.points.windows(2) {
            let a = pair[0];
            let b = pair[1];
            if raw >= a.raw && raw <= b.raw {
                let span_raw = f64::from(b.raw.saturating_sub(a.raw));
                if span_raw <= 0.0 {
                    return Ok(f64::from(a.db_tenths) / 10.0);
                }
                let ratio = f64::from(raw.saturating_sub(a.raw)) / span_raw;
                let db = f64::from(a.db_tenths) + ratio * f64::from(b.db_tenths - a.db_tenths);
                return Ok(db / 10.0);
            }
        }
        let last = self.points[self.points.len() - 1];
        Ok(f64::from(last.db_tenths) / 10.0)
    }

    pub fn db_to_raw(&self, db: f64) -> Result<u16, EuconSpecError> {
        if !db.is_finite() {
            return Err(EuconSpecError::new(
                EuconErrorCode::InvalidDecibelValue,
                "分贝值必须为有限数值",
            ));
        }
        if self.points.len() < 2 {
            return Err(EuconSpecError::new(
                EuconErrorCode::InvalidDecibelValue,
                "推子曲线至少需要两个控制点",
            ));
        }
        let first_db = f64::from(self.points[0].db_tenths) / 10.0;
        let last_idx = self.points.len() - 1;
        let last_db = f64::from(self.points[last_idx].db_tenths) / 10.0;
        if db <= first_db {
            return Ok(self.points[0].raw);
        }
        if db >= last_db {
            return Ok(self.points[last_idx].raw);
        }
        for pair in self.points.windows(2) {
            let a = pair[0];
            let b = pair[1];
            let a_db = f64::from(a.db_tenths) / 10.0;
            let b_db = f64::from(b.db_tenths) / 10.0;
            if db >= a_db && db <= b_db {
                let span_db = b_db - a_db;
                if span_db <= 0.0 {
                    return Ok(a.raw);
                }
                let ratio = (db - a_db) / span_db;
                let raw = f64::from(a.raw) + ratio * f64::from(b.raw.saturating_sub(a.raw));
                return Ok((raw.round() as u16).min(16383));
            }
        }
        Ok(self.points[last_idx].raw)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TouchDebounceConfig {
    pub touch_sensitivity_delta: u16,
    pub release_debounce_ms: u64,
    pub echo_guard_ms: u64,
    pub echo_tolerance_raw: u16,
    pub min_move_interval_ms: u64,
}

impl Default for TouchDebounceConfig {
    fn default() -> Self {
        Self {
            touch_sensitivity_delta: 8,
            release_debounce_ms: 45,
            echo_guard_ms: 120,
            echo_tolerance_raw: 12,
            min_move_interval_ms: 4,
        }
    }
}

impl TouchDebounceConfig {
    pub fn validate(&self) -> Result<(), EuconSpecError> {
        if self.touch_sensitivity_delta == 0 || self.touch_sensitivity_delta > 2048 {
            return Err(EuconSpecError::new(
                EuconErrorCode::InvalidTouchConfig,
                "触摸灵敏度阈值必须在 1 到 2048 之间",
            ));
        }
        if self.echo_tolerance_raw > 2048 {
            return Err(EuconSpecError::new(
                EuconErrorCode::InvalidTouchConfig,
                "回传去重容差不能超过 2048",
            ));
        }
        if self.release_debounce_ms > 2000 || self.echo_guard_ms > 5000 {
            return Err(EuconSpecError::new(
                EuconErrorCode::InvalidTouchConfig,
                "防抖或回传抑制时间窗口超出合理上限",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MotorTouchState {
    Released,
    Touched,
    Settling { release_at_ms: TimestampMs },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotTouchTracker {
    pub state: MotorTouchState,
    pub last_local_raw: Option<u16>,
    pub last_local_ms: TimestampMs,
    pub last_host_raw: Option<u16>,
    pub suppressed_echo_count: u64,
    pub accepted_local_moves: u64,
    pub accepted_motor_updates: u64,
    pub debounced_releases: u64,
}

impl Default for SlotTouchTracker {
    fn default() -> Self {
        Self {
            state: MotorTouchState::Released,
            last_local_raw: None,
            last_local_ms: 0,
            last_host_raw: None,
            suppressed_echo_count: 0,
            accepted_local_moves: 0,
            accepted_motor_updates: 0,
            debounced_releases: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedbackDecision {
    ApplyMotor(u16),
    SuppressEcho,
    SuppressWhileTouched,
}

impl SlotTouchTracker {
    pub fn on_touch_down(&mut self, now_ms: TimestampMs) {
        self.state = MotorTouchState::Touched;
        self.last_local_ms = now_ms;
    }

    pub fn on_touch_up(&mut self, now_ms: TimestampMs, config: &TouchDebounceConfig) {
        if self.state == MotorTouchState::Touched {
            self.state = MotorTouchState::Settling {
                release_at_ms: now_ms,
            };
            self.debounced_releases = self.debounced_releases.saturating_add(1);
        } else if let MotorTouchState::Settling { release_at_ms } = self.state
            && now_ms.saturating_sub(release_at_ms) >= config.release_debounce_ms
        {
            self.state = MotorTouchState::Released;
        }
    }

    pub fn advance_time(&mut self, now_ms: TimestampMs, config: &TouchDebounceConfig) {
        if let MotorTouchState::Settling { release_at_ms } = self.state
            && now_ms.saturating_sub(release_at_ms) >= config.release_debounce_ms
        {
            self.state = MotorTouchState::Released;
        }
    }

    pub fn on_local_fader_move(
        &mut self,
        raw: u16,
        now_ms: TimestampMs,
        config: &TouchDebounceConfig,
    ) -> Result<bool, EuconSpecError> {
        if raw > 16383 {
            return Err(EuconSpecError::new(
                EuconErrorCode::InvalidRawValue,
                format!("本地推子采样值超出范围：{raw}，最大允许 16383"),
            ));
        }
        if let Some(prev) = self.last_local_raw {
            if raw.abs_diff(prev) < config.touch_sensitivity_delta {
                return Ok(false);
            }
            if now_ms.saturating_sub(self.last_local_ms) < config.min_move_interval_ms {
                return Ok(false);
            }
        }
        self.last_local_raw = Some(raw);
        self.last_local_ms = now_ms;
        self.accepted_local_moves = self.accepted_local_moves.saturating_add(1);
        Ok(true)
    }

    pub fn on_host_feedback(
        &mut self,
        host_raw: u16,
        now_ms: TimestampMs,
        config: &TouchDebounceConfig,
    ) -> Result<FeedbackDecision, EuconSpecError> {
        if host_raw > 16383 {
            return Err(EuconSpecError::new(
                EuconErrorCode::InvalidRawValue,
                format!("宿主回传推子值超出范围：{host_raw}，最大允许 16383"),
            ));
        }
        self.advance_time(now_ms, config);
        if self.state == MotorTouchState::Touched {
            self.suppressed_echo_count = self.suppressed_echo_count.saturating_add(1);
            return Ok(FeedbackDecision::SuppressWhileTouched);
        }
        let within_guard = now_ms.saturating_sub(self.last_local_ms) <= config.echo_guard_ms;
        if within_guard
            && let Some(local_raw) = self.last_local_raw
            && host_raw.abs_diff(local_raw) <= config.echo_tolerance_raw
        {
            self.suppressed_echo_count = self.suppressed_echo_count.saturating_add(1);
            return Ok(FeedbackDecision::SuppressEcho);
        }
        if let Some(prev_host) = self.last_host_raw
            && prev_host == host_raw
        {
            self.suppressed_echo_count = self.suppressed_echo_count.saturating_add(1);
            return Ok(FeedbackDecision::SuppressEcho);
        }
        self.last_host_raw = Some(host_raw);
        self.accepted_motor_updates = self.accepted_motor_updates.saturating_add(1);
        Ok(FeedbackDecision::ApplyMotor(host_raw))
    }
}

#[derive(Debug, Clone)]
pub struct EuconBankController {
    pub config: EuconBankLayoutConfig,
    pub curve: FaderCurve14Bit,
    pub touch_config: TouchDebounceConfig,
    pub attention: AttentionState,
    pub tracks: BTreeMap<TrackId, TrackDescriptor>,
    pub track_order: Vec<TrackId>,
    pub bank_offset: usize,
    pub pinned_slots: BTreeMap<SlotIndex, TrackId>,
    pub spill_stack: Vec<SpillSnapshot>,
    pub slots: Vec<FaderSlotAssignment>,
    pub touch_trackers: BTreeMap<SlotIndex, SlotTouchTracker>,
}

impl EuconBankController {
    pub fn new(
        config: EuconBankLayoutConfig,
        touch_config: TouchDebounceConfig,
    ) -> Result<Self, EuconSpecError> {
        let width = config.validate()?;
        touch_config.validate()?;
        let mut slots = Vec::with_capacity(width);
        let mut touch_trackers = BTreeMap::new();
        for slot_index in 0..width {
            slots.push(FaderSlotAssignment {
                slot_index,
                track_id: None,
                role: SlotRole::Unassigned,
                locked: false,
                raw_fader: 0,
            });
            touch_trackers.insert(slot_index, SlotTouchTracker::default());
        }
        Ok(Self {
            config,
            curve: FaderCurve14Bit::default(),
            touch_config,
            attention: AttentionState::default(),
            tracks: BTreeMap::new(),
            track_order: Vec::new(),
            bank_offset: 0,
            pinned_slots: BTreeMap::new(),
            spill_stack: Vec::new(),
            slots,
            touch_trackers,
        })
    }

    pub fn register_track(&mut self, track: TrackDescriptor) -> Result<(), EuconSpecError> {
        if track.id == 0 {
            return Err(EuconSpecError::new(
                EuconErrorCode::InvalidTrackId,
                "轨道标识不能为零",
            ));
        }
        let id = track.id;
        if !self.tracks.contains_key(&id) {
            self.track_order.push(id);
        }
        self.tracks.insert(id, track);
        self.rebuild_layout()?;
        Ok(())
    }

    pub fn remove_track(&mut self, track_id: TrackId) -> Result<bool, EuconSpecError> {
        if self.tracks.remove(&track_id).is_none() {
            return Ok(false);
        }
        self.track_order.retain(|id| *id != track_id);
        self.pinned_slots.retain(|_, id| *id != track_id);
        self.spill_stack
            .retain(|snap| snap.master_track != track_id);
        self.attention.prune_missing(&self.tracks);
        self.rebuild_layout()?;
        Ok(true)
    }

    pub fn pin_slot(
        &mut self,
        slot_index: SlotIndex,
        track_id: TrackId,
    ) -> Result<(), EuconSpecError> {
        let width = self.config.validate()?;
        if slot_index >= width {
            return Err(EuconSpecError::new(
                EuconErrorCode::InvalidSlotIndex,
                format!("固定槽位索引 {slot_index} 超出推子组宽度 {width}"),
            ));
        }
        if self.config.dedicated_attention_slot == Some(slot_index) {
            return Err(EuconSpecError::new(
                EuconErrorCode::InvalidChannelBinding,
                format!("槽位 {slot_index} 已保留为专用焦点通道，无法固定其他轨道"),
            ));
        }
        if !self.tracks.contains_key(&track_id) {
            return Err(EuconSpecError::new(
                EuconErrorCode::TrackNotFound,
                format!("无法固定轨道：未找到轨道 {track_id}"),
            ));
        }
        self.pinned_slots.insert(slot_index, track_id);
        self.rebuild_layout()?;
        Ok(())
    }

    pub fn unpin_slot(&mut self, slot_index: SlotIndex) -> Result<(), EuconSpecError> {
        self.pinned_slots.remove(&slot_index);
        self.rebuild_layout()?;
        Ok(())
    }

    pub fn shift_bank(&mut self, delta: isize) -> Result<usize, EuconSpecError> {
        let visible = self.active_candidate_tracks();
        let dynamic_cap = self.free_dynamic_slots()?.len();
        let max_offset = visible.len().saturating_sub(dynamic_cap);
        let next = if delta.is_negative() {
            self.bank_offset.saturating_sub(delta.unsigned_abs())
        } else {
            self.bank_offset.saturating_add(delta as usize)
        };
        self.bank_offset = next.min(max_offset);
        self.rebuild_layout()?;
        Ok(self.bank_offset)
    }

    pub fn page_bank(&mut self, forward: bool) -> Result<usize, EuconSpecError> {
        let step = self.free_dynamic_slots()?.len().max(1) as isize;
        let delta = if forward { step } else { -step };
        self.shift_bank(delta)
    }

    pub fn focus_track(
        &mut self,
        track_id: TrackId,
        trigger: AttentionTrigger,
    ) -> Result<bool, EuconSpecError> {
        let changed = self
            .attention
            .apply_event(track_id, trigger, &self.tracks)?;
        if changed
            && self.attention.scroll_into_bank
            && self.config.dedicated_attention_slot.is_none()
        {
            let candidates = self.active_candidate_tracks();
            let cap = self.free_dynamic_slots()?.len().max(1);
            if let Some(pos) = candidates.iter().position(|id| *id == track_id) {
                let end = self.bank_offset.saturating_add(cap);
                if pos < self.bank_offset || pos >= end {
                    let max_offset = candidates.len().saturating_sub(cap);
                    self.bank_offset = pos.min(max_offset);
                }
            }
        }
        self.rebuild_layout()?;
        Ok(changed)
    }

    pub fn push_spill(
        &mut self,
        master_track: TrackId,
        kind: SpillKind,
    ) -> Result<usize, EuconSpecError> {
        if self.spill_stack.len() >= self.config.max_spill_depth {
            return Err(EuconSpecError::new(
                EuconErrorCode::SpillDepthExceeded,
                format!("展开栈已达到最大深度 {}", self.config.max_spill_depth),
            ));
        }
        if self
            .spill_stack
            .iter()
            .any(|snap| snap.master_track == master_track && snap.kind == kind)
        {
            return Err(EuconSpecError::new(
                EuconErrorCode::DuplicateSpillTarget,
                format!("轨道 {master_track} 已处于展开栈中，请勿重复展开"),
            ));
        }
        let descriptor = self.tracks.get(&master_track).ok_or_else(|| {
            EuconSpecError::new(
                EuconErrorCode::TrackNotFound,
                format!("无法展开：未找到主轨道 {master_track}"),
            )
        })?;
        match (kind, descriptor.kind) {
            (SpillKind::VcaMembers, TrackKind::Vca)
            | (SpillKind::FolderChildren, TrackKind::Folder) => {}
            _ => {
                return Err(EuconSpecError::new(
                    EuconErrorCode::InvalidChannelBinding,
                    format!("轨道 {master_track} 的类型与请求展开模式不匹配"),
                ));
            }
        }
        let snapshot = SpillSnapshot {
            master_track,
            kind,
            previous_bank_offset: self.bank_offset,
            previous_attention: self.attention.active_track,
            previous_pinned_slots: self.pinned_slots.clone(),
            previous_slots: self.slots.clone(),
        };
        self.spill_stack.push(snapshot);
        self.bank_offset = 0;
        self.rebuild_layout()?;
        Ok(self.spill_stack.len())
    }

    pub fn pop_spill(&mut self) -> Result<SpillSnapshot, EuconSpecError> {
        let snapshot = self.spill_stack.pop().ok_or_else(|| {
            EuconSpecError::new(
                EuconErrorCode::SpillStackEmpty,
                "展开栈为空，无可还原的推子组",
            )
        })?;
        self.bank_offset = snapshot.previous_bank_offset;
        self.pinned_slots = snapshot.previous_pinned_slots.clone();
        if let Some(prev_attention) = snapshot.previous_attention
            && self.tracks.contains_key(&prev_attention)
        {
            let _ = self.attention.apply_event(
                prev_attention,
                AttentionTrigger::SpillRestore,
                &self.tracks,
            );
        }
        self.rebuild_layout()?;
        Ok(snapshot)
    }

    pub fn pop_all_spills(&mut self) -> usize {
        let mut popped = 0;
        while self.pop_spill().is_ok() {
            popped += 1;
        }
        popped
    }

    pub fn active_candidate_tracks(&self) -> Vec<TrackId> {
        if let Some(top) = self.spill_stack.last()
            && let Some(master) = self.tracks.get(&top.master_track)
        {
            let mut result = Vec::new();
            let mut seen = BTreeSet::new();
            for member_id in &master.members {
                if let Some(member) = self.tracks.get(member_id)
                    && member.visible
                    && seen.insert(*member_id)
                {
                    result.push(*member_id);
                }
            }
            for track_id in &self.track_order {
                if let Some(track) = self.tracks.get(track_id)
                    && track.visible
                {
                    let matches = match top.kind {
                        SpillKind::VcaMembers => track.vca_owner == Some(top.master_track),
                        SpillKind::FolderChildren => track.parent_folder == Some(top.master_track),
                    };
                    if matches && seen.insert(*track_id) {
                        result.push(*track_id);
                    }
                }
            }
            return result;
        }
        let mut visible = Vec::new();
        for track_id in &self.track_order {
            if let Some(track) = self.tracks.get(track_id)
                && track.visible
            {
                visible.push(*track_id);
            }
        }
        visible
    }

    pub fn set_slot_local_fader(
        &mut self,
        slot_index: SlotIndex,
        raw: u16,
        now_ms: TimestampMs,
    ) -> Result<bool, EuconSpecError> {
        let width = self.config.validate()?;
        if slot_index >= width {
            return Err(EuconSpecError::new(
                EuconErrorCode::InvalidSlotIndex,
                format!("槽位索引 {slot_index} 超出推子组宽度 {width}"),
            ));
        }
        let snapped = self.curve.apply_unity_snap(raw)?;
        let tracker = self.touch_trackers.entry(slot_index).or_default();
        let accepted = tracker.on_local_fader_move(snapped, now_ms, &self.touch_config)?;
        if accepted {
            self.slots[slot_index].raw_fader = snapped;
        }
        Ok(accepted)
    }

    pub fn handle_slot_host_feedback(
        &mut self,
        slot_index: SlotIndex,
        host_raw: u16,
        now_ms: TimestampMs,
    ) -> Result<FeedbackDecision, EuconSpecError> {
        let width = self.config.validate()?;
        if slot_index >= width {
            return Err(EuconSpecError::new(
                EuconErrorCode::InvalidSlotIndex,
                format!("槽位索引 {slot_index} 超出推子组宽度 {width}"),
            ));
        }
        let tracker = self.touch_trackers.entry(slot_index).or_default();
        let decision = tracker.on_host_feedback(host_raw, now_ms, &self.touch_config)?;
        if let FeedbackDecision::ApplyMotor(val) = decision {
            self.slots[slot_index].raw_fader = val;
        }
        Ok(decision)
    }

    fn free_dynamic_slots(&self) -> Result<Vec<SlotIndex>, EuconSpecError> {
        let dynamic = self.config.dynamic_slot_indices()?;
        let active_spill = self.spill_stack.last();
        let mut reserved = BTreeSet::new();
        for slot in self.pinned_slots.keys() {
            reserved.insert(*slot);
        }
        let mut free = Vec::new();
        for slot in dynamic {
            if active_spill.is_some()
                && self.config.keep_spill_master_on_first_slot
                && free.is_empty()
                && !reserved.contains(&slot)
            {
                reserved.insert(slot);
                continue;
            }
            if !reserved.contains(&slot) {
                free.push(slot);
            }
        }
        Ok(free)
    }

    fn rebuild_layout(&mut self) -> Result<(), EuconSpecError> {
        let width = self.config.validate()?;
        let mut prev_raw = BTreeMap::new();
        for slot in &self.slots {
            if let Some(track_id) = slot.track_id {
                prev_raw.insert(track_id, slot.raw_fader);
            }
        }

        let mut next_slots = Vec::with_capacity(width);
        for slot_index in 0..width {
            next_slots.push(FaderSlotAssignment {
                slot_index,
                track_id: None,
                role: SlotRole::Unassigned,
                locked: false,
                raw_fader: 0,
            });
        }

        let mut placed = BTreeSet::new();
        if let Some(att_slot) = self.config.dedicated_attention_slot {
            let track_id = self
                .attention
                .active_track
                .filter(|id| self.tracks.contains_key(id));
            let raw_fader = track_id
                .and_then(|id| prev_raw.get(&id).copied())
                .unwrap_or(0);
            next_slots[att_slot] = FaderSlotAssignment {
                slot_index: att_slot,
                track_id,
                role: SlotRole::AttentionDedicated,
                locked: matches!(self.attention.policy, AttentionPolicy::LockedToTrack(_)),
                raw_fader,
            };
        }

        for (&slot_index, &track_id) in &self.pinned_slots {
            if slot_index < width
                && self.config.dedicated_attention_slot != Some(slot_index)
                && self.tracks.contains_key(&track_id)
            {
                let raw_fader = prev_raw.get(&track_id).copied().unwrap_or(0);
                next_slots[slot_index] = FaderSlotAssignment {
                    slot_index,
                    track_id: Some(track_id),
                    role: SlotRole::UserPinned,
                    locked: true,
                    raw_fader,
                };
                placed.insert(track_id);
            }
        }

        let mut remaining_dynamic = Vec::new();
        for slot_index in self.config.dynamic_slot_indices()? {
            if next_slots[slot_index].role == SlotRole::Unassigned {
                remaining_dynamic.push(slot_index);
            }
        }

        if let Some(top) = self.spill_stack.last()
            && self.config.keep_spill_master_on_first_slot
            && !remaining_dynamic.is_empty()
            && self.tracks.contains_key(&top.master_track)
        {
            let master_slot = remaining_dynamic.remove(0);
            let raw_fader = prev_raw.get(&top.master_track).copied().unwrap_or(0);
            next_slots[master_slot] = FaderSlotAssignment {
                slot_index: master_slot,
                track_id: Some(top.master_track),
                role: SlotRole::SpillMasterPinned,
                locked: true,
                raw_fader,
            };
            placed.insert(top.master_track);
        }

        let candidates: Vec<TrackId> = self
            .active_candidate_tracks()
            .into_iter()
            .filter(|id| !placed.contains(id))
            .collect();
        let max_offset = candidates.len().saturating_sub(remaining_dynamic.len());
        if self.bank_offset > max_offset {
            self.bank_offset = max_offset;
        }
        let role = if self.spill_stack.is_empty() {
            SlotRole::BankChannel
        } else {
            SlotRole::SpillMember
        };
        for (idx, slot_index) in remaining_dynamic.into_iter().enumerate() {
            let source_idx = self.bank_offset.saturating_add(idx);
            if let Some(&track_id) = candidates.get(source_idx) {
                let raw_fader = prev_raw.get(&track_id).copied().unwrap_or(0);
                next_slots[slot_index] = FaderSlotAssignment {
                    slot_index,
                    track_id: Some(track_id),
                    role,
                    locked: false,
                    raw_fader,
                };
            }
        }

        self.slots = next_slots;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
