use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_MIN_TAIL_MS: u32 = 250;
const DEFAULT_MAX_TAIL_MS: u32 = 30_000;
const DEFAULT_FALLBACK_TAIL_MS: u32 = 2_000;
const DEFAULT_SAFETY_PADDING_MS: u32 = 150;
const DEFAULT_SILENCE_THRESHOLD_MILLIDB: i32 = -72_000;
const DEFAULT_RT60_MULTIPLIER_PERCENT: u32 = 125;
const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
const MAX_SUPPORTED_SAMPLE_RATE_HZ: u32 = 384_000;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum FreezeState {
    #[default]
    Unfrozen,
    BouncePending,
    FrozenLocked,
    Unfreezing,
    RollbackPending,
    Faulted,
}

impl FreezeState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Unfrozen => "未冻结",
            Self::BouncePending => "尾音渲染冻结中",
            Self::FrozenLocked => "已冻结并锁定",
            Self::Unfreezing => "解冻还原中",
            Self::RollbackPending => "冻结回滚中",
            Self::Faulted => "异常待恢复",
        }
    }

    pub fn is_protected(self) -> bool {
        matches!(
            self,
            Self::BouncePending | Self::FrozenLocked | Self::Unfreezing | Self::RollbackPending
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TrackEditAction {
    MoveClip,
    TrimClip,
    SplitClip,
    DeleteClip,
    InsertClip,
    EditAutomation,
    ModifyPluginChain,
    AddInsertFx,
    RemoveInsertFx,
    BypassInsertFx,
    ChangeRouting,
    AdjustFader,
    AdjustPan,
    ToggleMute,
    ToggleSolo,
    RenameTrack,
    AdjustPostFreezeSend,
}

impl TrackEditAction {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MoveClip => "移动片段",
            Self::TrimClip => "裁剪片段",
            Self::SplitClip => "切分片段",
            Self::DeleteClip => "删除片段",
            Self::InsertClip => "插入片段",
            Self::EditAutomation => "编辑自动化",
            Self::ModifyPluginChain => "调整插件链",
            Self::AddInsertFx => "添加插入效果器",
            Self::RemoveInsertFx => "移除插入效果器",
            Self::BypassInsertFx => "旁通插入效果器",
            Self::ChangeRouting => "修改路由",
            Self::AdjustFader => "调整推子音量",
            Self::AdjustPan => "调整声像",
            Self::ToggleMute => "切换静音",
            Self::ToggleSolo => "切换独奏",
            Self::RenameTrack => "重命名轨道",
            Self::AdjustPostFreezeSend => "调整冻结后发送量",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LockPolicyPreset {
    StrictReadOnly,
    #[default]
    MixReady,
    PostFreezeTrim,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EditLockPolicy {
    pub allow_mixer_fader_pan: bool,
    pub allow_mute_solo: bool,
    pub allow_rename: bool,
    pub allow_post_freeze_send: bool,
}

impl Default for EditLockPolicy {
    fn default() -> Self {
        Self::from_preset(LockPolicyPreset::MixReady)
    }
}

impl EditLockPolicy {
    pub fn from_preset(preset: LockPolicyPreset) -> Self {
        match preset {
            LockPolicyPreset::StrictReadOnly => Self {
                allow_mixer_fader_pan: false,
                allow_mute_solo: false,
                allow_rename: false,
                allow_post_freeze_send: false,
            },
            LockPolicyPreset::MixReady => Self {
                allow_mixer_fader_pan: true,
                allow_mute_solo: true,
                allow_rename: true,
                allow_post_freeze_send: false,
            },
            LockPolicyPreset::PostFreezeTrim => Self {
                allow_mixer_fader_pan: true,
                allow_mute_solo: true,
                allow_rename: true,
                allow_post_freeze_send: true,
            },
        }
    }

    pub fn allows(self, action: TrackEditAction) -> bool {
        match action {
            TrackEditAction::AdjustFader | TrackEditAction::AdjustPan => self.allow_mixer_fader_pan,
            TrackEditAction::ToggleMute | TrackEditAction::ToggleSolo => self.allow_mute_solo,
            TrackEditAction::RenameTrack => self.allow_rename,
            TrackEditAction::AdjustPostFreezeSend => self.allow_post_freeze_send,
            TrackEditAction::MoveClip
            | TrackEditAction::TrimClip
            | TrackEditAction::SplitClip
            | TrackEditAction::DeleteClip
            | TrackEditAction::InsertClip
            | TrackEditAction::EditAutomation
            | TrackEditAction::ModifyPluginChain
            | TrackEditAction::AddInsertFx
            | TrackEditAction::RemoveInsertFx
            | TrackEditAction::BypassInsertFx
            | TrackEditAction::ChangeRouting => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TailPluginKind {
    Reverb,
    Delay,
    Modulation,
    Convolution,
    Synthesizer,
    Dynamics,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TailPluginDescriptor {
    pub plugin_id: u64,
    pub plugin_name: String,
    pub kind: TailPluginKind,
    pub rt60_ms: u32,
    pub feedback_delay_ms: u32,
    pub max_decay_ms: u32,
    pub lookahead_ms: u32,
    pub bypassed: bool,
}

impl TailPluginDescriptor {
    pub fn estimated_tail_ms(&self, rt60_multiplier_percent: u32) -> u32 {
        if self.bypassed {
            return 0;
        }
        let scaled_rt60 = u64::from(self.rt60_ms)
            .saturating_mul(u64::from(rt60_multiplier_percent))
            .div_ceil(100);
        let base_tail = scaled_rt60
            .max(u64::from(self.feedback_delay_ms))
            .max(u64::from(self.max_decay_ms));
        let with_lookahead = base_tail.saturating_add(u64::from(self.lookahead_ms));
        let capped = with_lookahead.min(u64::from(u32::MAX));
        capped as u32
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TailBounceConfig {
    pub sample_rate_hz: u32,
    pub min_tail_ms: u32,
    pub max_tail_ms: u32,
    pub default_tail_ms: u32,
    pub safety_padding_ms: u32,
    pub silence_threshold_millidb: i32,
    pub rt60_multiplier_percent: u32,
}

impl Default for TailBounceConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            min_tail_ms: DEFAULT_MIN_TAIL_MS,
            max_tail_ms: DEFAULT_MAX_TAIL_MS,
            default_tail_ms: DEFAULT_FALLBACK_TAIL_MS,
            safety_padding_ms: DEFAULT_SAFETY_PADDING_MS,
            silence_threshold_millidb: DEFAULT_SILENCE_THRESHOLD_MILLIDB,
            rt60_multiplier_percent: DEFAULT_RT60_MULTIPLIER_PERCENT,
        }
    }
}

impl TailBounceConfig {
    pub fn validate(&self) -> Result<(), FreezeError> {
        if self.sample_rate_hz == 0 || self.sample_rate_hz > MAX_SUPPORTED_SAMPLE_RATE_HZ {
            return Err(FreezeError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.min_tail_ms > self.max_tail_ms {
            return Err(FreezeError::InvalidTailBounds {
                min_tail_ms: self.min_tail_ms,
                max_tail_ms: self.max_tail_ms,
            });
        }
        if self.rt60_multiplier_percent == 0 {
            return Err(FreezeError::InvalidTailMultiplier {
                multiplier_percent: self.rt60_multiplier_percent,
            });
        }
        if self.silence_threshold_millidb >= 0 {
            return Err(FreezeError::InvalidSilenceThreshold {
                threshold_millidb: self.silence_threshold_millidb,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TailDurationPlan {
    pub content_start_sample: u64,
    pub content_end_sample: u64,
    pub raw_tail_ms: u32,
    pub tail_extension_ms: u32,
    pub tail_extension_samples: u64,
    pub bounce_end_sample: u64,
    pub contributing_plugins: BTreeSet<u64>,
    pub clamped_to_min: bool,
    pub clamped_to_max: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotPluginState {
    pub plugin_id: u64,
    pub slot_index: u16,
    pub bypassed: bool,
    pub params_checksum: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrozenTrackSnapshot {
    pub track_id: u64,
    pub snapshot_seq: u64,
    pub content_start_sample: u64,
    pub content_end_sample: u64,
    pub bounce_end_sample: u64,
    pub tail_extension_ms: u32,
    pub sample_rate_hz: u32,
    pub stem_asset_id: u64,
    pub stem_checksum: u64,
    pub original_plugin_states: BTreeMap<u64, SnapshotPluginState>,
    pub original_clip_ids: BTreeSet<u64>,
    pub original_automation_lane_ids: BTreeSet<u64>,
    pub original_checksum: u64,
    pub lock_policy: EditLockPolicy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackFreezeAuditRecord {
    pub seq: u64,
    pub track_id: u64,
    pub from_state: FreezeState,
    pub to_state: FreezeState,
    pub detail_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FreezeError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidTailBounds {
        min_tail_ms: u32,
        max_tail_ms: u32,
    },
    InvalidTailMultiplier {
        multiplier_percent: u32,
    },
    InvalidSilenceThreshold {
        threshold_millidb: i32,
    },
    InvalidContentRange {
        start_sample: u64,
        end_sample: u64,
    },
    SampleOverflow,
    TrackAlreadyRegistered {
        track_id: u64,
    },
    UnknownTrack {
        track_id: u64,
    },
    EmptyTrackContent {
        track_id: u64,
    },
    TrackAlreadyFrozen {
        track_id: u64,
    },
    TrackNotFrozen {
        track_id: u64,
    },
    InvalidStateTransition {
        track_id: u64,
        from: FreezeState,
        expected: FreezeState,
    },
    EditBlockedByFreezeLock {
        track_id: u64,
        state: FreezeState,
        action: TrackEditAction,
    },
    BounceAssetInvalid {
        track_id: u64,
    },
    BounceRangeTooShort {
        track_id: u64,
        expected_min_end: u64,
        actual_end: u64,
    },
    SnapshotMissing {
        track_id: u64,
    },
    StemChecksumMismatch {
        track_id: u64,
        expected: u64,
        actual: u64,
    },
    SnapshotChecksumMismatch {
        track_id: u64,
        expected: u64,
        actual: u64,
    },
    UnfreezeRestoreMismatch {
        track_id: u64,
        reason_zh: String,
    },
}

impl fmt::Display for FreezeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率无效：{sample_rate_hz} Hz")
            }
            Self::InvalidTailBounds {
                min_tail_ms,
                max_tail_ms,
            } => write!(
                f,
                "尾音时长范围无效：下限 {min_tail_ms} 毫秒大于上限 {max_tail_ms} 毫秒"
            ),
            Self::InvalidTailMultiplier { multiplier_percent } => {
                write!(f, "混响尾音倍率无效：{multiplier_percent}%")
            }
            Self::InvalidSilenceThreshold { threshold_millidb } => {
                write!(f, "静音截断阈值必须为负值：{threshold_millidb} 毫分贝")
            }
            Self::InvalidContentRange {
                start_sample,
                end_sample,
            } => write!(
                f,
                "轨道内容区间无效：起始采样 {start_sample} 不小于结束采样 {end_sample}"
            ),
            Self::SampleOverflow => write!(f, "尾音延展采样计算发生整数溢出"),
            Self::TrackAlreadyRegistered { track_id } => {
                write!(f, "轨道 {track_id} 已在冻结状态机中注册")
            }
            Self::UnknownTrack { track_id } => {
                write!(f, "找不到轨道 {track_id} 的冻结状态记录")
            }
            Self::EmptyTrackContent { track_id } => {
                write!(f, "轨道 {track_id} 不包含可冻结的片段或内容")
            }
            Self::TrackAlreadyFrozen { track_id } => {
                write!(f, "轨道 {track_id} 已处于冻结锁定状态")
            }
            Self::TrackNotFrozen { track_id } => {
                write!(f, "轨道 {track_id} 当前未处于冻结状态")
            }
            Self::InvalidStateTransition {
                track_id,
                from,
                expected,
            } => write!(
                f,
                "轨道 {track_id} 状态转移非法：当前为 {}，期望为 {}",
                from.label_zh(),
                expected.label_zh()
            ),
            Self::EditBlockedByFreezeLock {
                track_id,
                state,
                action,
            } => write!(
                f,
                "轨道 {track_id} 处于{}状态，已拦截编辑操作：{}",
                state.label_zh(),
                action.label_zh()
            ),
            Self::BounceAssetInvalid { track_id } => {
                write!(f, "轨道 {track_id} 的冻结音频分轨标识或校验和无效")
            }
            Self::BounceRangeTooShort {
                track_id,
                expected_min_end,
                actual_end,
            } => write!(
                f,
                "轨道 {track_id} 渲染结束采样 {actual_end} 短于含尾音目标采样 {expected_min_end}"
            ),
            Self::SnapshotMissing { track_id } => {
                write!(f, "轨道 {track_id} 缺少冻结快照，无法安全解冻")
            }
            Self::StemChecksumMismatch {
                track_id,
                expected,
                actual,
            } => write!(
                f,
                "轨道 {track_id} 冻结音频校验和不一致：期望 {expected:#x}，实际 {actual:#x}"
            ),
            Self::SnapshotChecksumMismatch {
                track_id,
                expected,
                actual,
            } => write!(
                f,
                "轨道 {track_id} 原始快照校验和不一致：期望 {expected:#x}，实际 {actual:#x}"
            ),
            Self::UnfreezeRestoreMismatch {
                track_id,
                reason_zh,
            } => write!(f, "轨道 {track_id} 解冻还原校验失败：{reason_zh}"),
        }
    }
}

impl std::error::Error for FreezeError {}

pub fn ms_to_samples_ceil(duration_ms: u32, sample_rate_hz: u32) -> Result<u64, FreezeError> {
    if sample_rate_hz == 0 || sample_rate_hz > MAX_SUPPORTED_SAMPLE_RATE_HZ {
        return Err(FreezeError::InvalidSampleRate { sample_rate_hz });
    }
    let numerator = u64::from(duration_ms)
        .checked_mul(u64::from(sample_rate_hz))
        .ok_or(FreezeError::SampleOverflow)?;
    Ok(numerator.div_ceil(1000))
}

pub fn compute_tail_duration_plan(
    content_start_sample: u64,
    content_end_sample: u64,
    plugins: &[TailPluginDescriptor],
    config: &TailBounceConfig,
) -> Result<TailDurationPlan, FreezeError> {
    config.validate()?;
    if content_start_sample >= content_end_sample {
        return Err(FreezeError::InvalidContentRange {
            start_sample: content_start_sample,
            end_sample: content_end_sample,
        });
    }

    let mut contributing_plugins = BTreeSet::new();
    let mut max_plugin_tail_ms: u32 = 0;

    for plugin in plugins {
        let est = plugin.estimated_tail_ms(config.rt60_multiplier_percent);
        if est > 0 {
            contributing_plugins.insert(plugin.plugin_id);
            if est > max_plugin_tail_ms {
                max_plugin_tail_ms = est;
            }
        }
    }

    let raw_tail_ms = if contributing_plugins.is_empty() {
        config.default_tail_ms
    } else {
        max_plugin_tail_ms.saturating_add(config.safety_padding_ms)
    };

    let mut clamped_to_min = false;
    let mut clamped_to_max = false;
    let tail_extension_ms = if raw_tail_ms < config.min_tail_ms {
        clamped_to_min = true;
        config.min_tail_ms
    } else if raw_tail_ms > config.max_tail_ms {
        clamped_to_max = true;
        config.max_tail_ms
    } else {
        raw_tail_ms
    };

    let tail_extension_samples = ms_to_samples_ceil(tail_extension_ms, config.sample_rate_hz)?;
    let bounce_end_sample = content_end_sample
        .checked_add(tail_extension_samples)
        .ok_or(FreezeError::SampleOverflow)?;

    Ok(TailDurationPlan {
        content_start_sample,
        content_end_sample,
        raw_tail_ms,
        tail_extension_ms,
        tail_extension_samples,
        bounce_end_sample,
        contributing_plugins,
        clamped_to_min,
        clamped_to_max,
    })
}

fn fnv1a_update_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn fnv1a_update_u16(hash: &mut u64, value: u16) {
    for byte in value.to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn fnv1a_update_bool(hash: &mut u64, value: bool) {
    *hash ^= u64::from(u8::from(value));
    *hash = hash.wrapping_mul(FNV_PRIME);
}

pub fn compute_snapshot_checksum(
    plugin_states: &BTreeMap<u64, SnapshotPluginState>,
    clip_ids: &BTreeSet<u64>,
    automation_lane_ids: &BTreeSet<u64>,
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    fnv1a_update_u64(&mut hash, plugin_states.len() as u64);
    for (id, st) in plugin_states {
        fnv1a_update_u64(&mut hash, *id);
        fnv1a_update_u64(&mut hash, st.plugin_id);
        fnv1a_update_u16(&mut hash, st.slot_index);
        fnv1a_update_bool(&mut hash, st.bypassed);
        fnv1a_update_u64(&mut hash, st.params_checksum);
    }
    fnv1a_update_u64(&mut hash, clip_ids.len() as u64);
    for clip_id in clip_ids {
        fnv1a_update_u64(&mut hash, *clip_id);
    }
    fnv1a_update_u64(&mut hash, automation_lane_ids.len() as u64);
    for lane_id in automation_lane_ids {
        fnv1a_update_u64(&mut hash, *lane_id);
    }
    hash
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackFreezeEntry {
    pub track_id: u64,
    pub state: FreezeState,
    pub plugins: Vec<TailPluginDescriptor>,
    pub plugin_states: BTreeMap<u64, SnapshotPluginState>,
    pub clip_ids: BTreeSet<u64>,
    pub automation_lane_ids: BTreeSet<u64>,
    pub active_plan: Option<TailDurationPlan>,
    pub pending_lock_policy: Option<EditLockPolicy>,
    pub pending_sample_rate_hz: Option<u32>,
    pub snapshot: Option<FrozenTrackSnapshot>,
    pub last_error_zh: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct TrackFreezeRegistry {
    tracks: BTreeMap<u64, TrackFreezeEntry>,
    next_snapshot_seq: u64,
    next_audit_seq: u64,
    audit_log: Vec<TrackFreezeAuditRecord>,
}

impl TrackFreezeRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_track(
        &mut self,
        track_id: u64,
        clip_ids: BTreeSet<u64>,
        automation_lane_ids: BTreeSet<u64>,
        plugins: Vec<TailPluginDescriptor>,
        plugin_states: BTreeMap<u64, SnapshotPluginState>,
    ) -> Result<(), FreezeError> {
        if self.tracks.contains_key(&track_id) {
            return Err(FreezeError::TrackAlreadyRegistered { track_id });
        }
        let entry = TrackFreezeEntry {
            track_id,
            state: FreezeState::Unfrozen,
            plugins,
            plugin_states,
            clip_ids,
            automation_lane_ids,
            active_plan: None,
            pending_lock_policy: None,
            pending_sample_rate_hz: None,
            snapshot: None,
            last_error_zh: None,
        };
        self.tracks.insert(track_id, entry);
        Ok(())
    }

    pub fn track(&self, track_id: u64) -> Option<&TrackFreezeEntry> {
        self.tracks.get(&track_id)
    }

    pub fn audit_log(&self) -> &[TrackFreezeAuditRecord] {
        &self.audit_log
    }

    fn record_transition(
        &mut self,
        track_id: u64,
        from_state: FreezeState,
        to_state: FreezeState,
        detail_zh: impl Into<String>,
    ) {
        self.next_audit_seq = self.next_audit_seq.saturating_add(1);
        self.audit_log.push(TrackFreezeAuditRecord {
            seq: self.next_audit_seq,
            track_id,
            from_state,
            to_state,
            detail_zh: detail_zh.into(),
        });
    }

    pub fn begin_freeze(
        &mut self,
        track_id: u64,
        content_start_sample: u64,
        content_end_sample: u64,
        config: &TailBounceConfig,
        lock_policy: EditLockPolicy,
    ) -> Result<TailDurationPlan, FreezeError> {
        let entry = self
            .tracks
            .get(&track_id)
            .ok_or(FreezeError::UnknownTrack { track_id })?;
        if entry.state == FreezeState::FrozenLocked {
            return Err(FreezeError::TrackAlreadyFrozen { track_id });
        }
        if entry.state != FreezeState::Unfrozen {
            return Err(FreezeError::InvalidStateTransition {
                track_id,
                from: entry.state,
                expected: FreezeState::Unfrozen,
            });
        }
        if entry.clip_ids.is_empty() {
            return Err(FreezeError::EmptyTrackContent { track_id });
        }

        let plan = compute_tail_duration_plan(
            content_start_sample,
            content_end_sample,
            &entry.plugins,
            config,
        )?;
        let from_state = entry.state;

        if let Some(target) = self.tracks.get_mut(&track_id) {
            target.state = FreezeState::BouncePending;
            target.active_plan = Some(plan.clone());
            target.pending_lock_policy = Some(lock_policy);
            target.pending_sample_rate_hz = Some(config.sample_rate_hz);
            target.last_error_zh = None;
        }
        self.record_transition(
            track_id,
            from_state,
            FreezeState::BouncePending,
            format!("开始冻结渲染，尾音延展 {} 毫秒", plan.tail_extension_ms),
        );
        Ok(plan)
    }

    pub fn commit_freeze(
        &mut self,
        track_id: u64,
        stem_asset_id: u64,
        stem_checksum: u64,
        rendered_end_sample: u64,
    ) -> Result<FrozenTrackSnapshot, FreezeError> {
        let entry = self
            .tracks
            .get(&track_id)
            .ok_or(FreezeError::UnknownTrack { track_id })?;
        if entry.state != FreezeState::BouncePending {
            return Err(FreezeError::InvalidStateTransition {
                track_id,
                from: entry.state,
                expected: FreezeState::BouncePending,
            });
        }
        if stem_asset_id == 0 || stem_checksum == 0 {
            return Err(FreezeError::BounceAssetInvalid { track_id });
        }
        let plan = entry
            .active_plan
            .clone()
            .ok_or(FreezeError::InvalidStateTransition {
                track_id,
                from: entry.state,
                expected: FreezeState::BouncePending,
            })?;
        if rendered_end_sample < plan.bounce_end_sample {
            return Err(FreezeError::BounceRangeTooShort {
                track_id,
                expected_min_end: plan.bounce_end_sample,
                actual_end: rendered_end_sample,
            });
        }

        let lock_policy = entry.pending_lock_policy.unwrap_or_default();
        let sample_rate_hz = entry
            .pending_sample_rate_hz
            .unwrap_or(DEFAULT_SAMPLE_RATE_HZ);
        let original_checksum = compute_snapshot_checksum(
            &entry.plugin_states,
            &entry.clip_ids,
            &entry.automation_lane_ids,
        );
        self.next_snapshot_seq = self.next_snapshot_seq.saturating_add(1);
        let snapshot = FrozenTrackSnapshot {
            track_id,
            snapshot_seq: self.next_snapshot_seq,
            content_start_sample: plan.content_start_sample,
            content_end_sample: plan.content_end_sample,
            bounce_end_sample: rendered_end_sample,
            tail_extension_ms: plan.tail_extension_ms,
            sample_rate_hz,
            stem_asset_id,
            stem_checksum,
            original_plugin_states: entry.plugin_states.clone(),
            original_clip_ids: entry.clip_ids.clone(),
            original_automation_lane_ids: entry.automation_lane_ids.clone(),
            original_checksum,
            lock_policy,
        };
        let from_state = entry.state;

        if let Some(target) = self.tracks.get_mut(&track_id) {
            target.state = FreezeState::FrozenLocked;
            target.snapshot = Some(snapshot.clone());
            target.active_plan = None;
            target.pending_lock_policy = None;
            target.pending_sample_rate_hz = None;
            target.last_error_zh = None;
        }
        self.record_transition(
            track_id,
            from_state,
            FreezeState::FrozenLocked,
            format!(
                "冻结完成并启用编辑锁，分轨资产 {}，快照序号 {}",
                stem_asset_id, snapshot.snapshot_seq
            ),
        );
        Ok(snapshot)
    }

    pub fn fail_freeze_and_rollback(
        &mut self,
        track_id: u64,
        reason_zh: &str,
    ) -> Result<FreezeState, FreezeError> {
        let entry = self
            .tracks
            .get(&track_id)
            .ok_or(FreezeError::UnknownTrack { track_id })?;
        if entry.state != FreezeState::BouncePending {
            return Err(FreezeError::InvalidStateTransition {
                track_id,
                from: entry.state,
                expected: FreezeState::BouncePending,
            });
        }
        let from_state = entry.state;
        if let Some(target) = self.tracks.get_mut(&track_id) {
            target.state = FreezeState::RollbackPending;
            target.last_error_zh = Some(reason_zh.to_string());
        }
        self.record_transition(
            track_id,
            from_state,
            FreezeState::RollbackPending,
            format!("冻结渲染失败，开始回滚：{reason_zh}"),
        );
        if let Some(target) = self.tracks.get_mut(&track_id) {
            target.state = FreezeState::Unfrozen;
            target.active_plan = None;
            target.pending_lock_policy = None;
            target.pending_sample_rate_hz = None;
        }
        self.record_transition(
            track_id,
            FreezeState::RollbackPending,
            FreezeState::Unfrozen,
            "已安全回滚至未冻结状态",
        );
        Ok(FreezeState::Unfrozen)
    }

    pub fn check_edit_allowed(
        &self,
        track_id: u64,
        action: TrackEditAction,
    ) -> Result<(), FreezeError> {
        let entry = self
            .tracks
            .get(&track_id)
            .ok_or(FreezeError::UnknownTrack { track_id })?;
        match entry.state {
            FreezeState::Unfrozen => Ok(()),
            FreezeState::FrozenLocked => {
                let policy = entry
                    .snapshot
                    .as_ref()
                    .map(|snap| snap.lock_policy)
                    .unwrap_or_default();
                if policy.allows(action) {
                    Ok(())
                } else {
                    Err(FreezeError::EditBlockedByFreezeLock {
                        track_id,
                        state: entry.state,
                        action,
                    })
                }
            }
            FreezeState::BouncePending
            | FreezeState::Unfreezing
            | FreezeState::RollbackPending
            | FreezeState::Faulted => Err(FreezeError::EditBlockedByFreezeLock {
                track_id,
                state: entry.state,
                action,
            }),
        }
    }

    pub fn begin_unfreeze(
        &mut self,
        track_id: u64,
        current_stem_checksum: u64,
    ) -> Result<FrozenTrackSnapshot, FreezeError> {
        let entry = self
            .tracks
            .get(&track_id)
            .ok_or(FreezeError::UnknownTrack { track_id })?;
        if entry.state == FreezeState::Unfrozen {
            return Err(FreezeError::TrackNotFrozen { track_id });
        }
        if entry.state != FreezeState::FrozenLocked {
            return Err(FreezeError::InvalidStateTransition {
                track_id,
                from: entry.state,
                expected: FreezeState::FrozenLocked,
            });
        }
        let snapshot = entry
            .snapshot
            .clone()
            .ok_or(FreezeError::SnapshotMissing { track_id })?;
        if current_stem_checksum != snapshot.stem_checksum {
            return Err(FreezeError::StemChecksumMismatch {
                track_id,
                expected: snapshot.stem_checksum,
                actual: current_stem_checksum,
            });
        }
        let recomputed = compute_snapshot_checksum(
            &snapshot.original_plugin_states,
            &snapshot.original_clip_ids,
            &snapshot.original_automation_lane_ids,
        );
        if recomputed != snapshot.original_checksum {
            return Err(FreezeError::SnapshotChecksumMismatch {
                track_id,
                expected: snapshot.original_checksum,
                actual: recomputed,
            });
        }

        let from_state = entry.state;
        if let Some(target) = self.tracks.get_mut(&track_id) {
            target.state = FreezeState::Unfreezing;
            target.last_error_zh = None;
        }
        self.record_transition(
            track_id,
            from_state,
            FreezeState::Unfreezing,
            format!("开始解冻还原，目标快照序号 {}", snapshot.snapshot_seq),
        );
        Ok(snapshot)
    }

    pub fn commit_unfreeze(
        &mut self,
        track_id: u64,
        restored_plugin_states: &BTreeMap<u64, SnapshotPluginState>,
        restored_clip_ids: &BTreeSet<u64>,
        restored_automation_lane_ids: &BTreeSet<u64>,
    ) -> Result<(), FreezeError> {
        let entry = self
            .tracks
            .get(&track_id)
            .ok_or(FreezeError::UnknownTrack { track_id })?;
        if entry.state != FreezeState::Unfreezing {
            return Err(FreezeError::InvalidStateTransition {
                track_id,
                from: entry.state,
                expected: FreezeState::Unfreezing,
            });
        }
        let snapshot = entry
            .snapshot
            .as_ref()
            .ok_or(FreezeError::SnapshotMissing { track_id })?;

        let restored_checksum = compute_snapshot_checksum(
            restored_plugin_states,
            restored_clip_ids,
            restored_automation_lane_ids,
        );
        if restored_checksum != snapshot.original_checksum {
            return Err(FreezeError::UnfreezeRestoreMismatch {
                track_id,
                reason_zh: "还原后的插件链、片段集合或自动化轨道与原始快照校验和不一致".to_string(),
            });
        }
        if restored_plugin_states != &snapshot.original_plugin_states {
            return Err(FreezeError::UnfreezeRestoreMismatch {
                track_id,
                reason_zh: "还原后的插件状态表与原始快照不一致".to_string(),
            });
        }
        if restored_clip_ids != &snapshot.original_clip_ids {
            return Err(FreezeError::UnfreezeRestoreMismatch {
                track_id,
                reason_zh: "还原后的片段集合与原始快照不一致".to_string(),
            });
        }
        if restored_automation_lane_ids != &snapshot.original_automation_lane_ids {
            return Err(FreezeError::UnfreezeRestoreMismatch {
                track_id,
                reason_zh: "还原后的自动化轨道集合与原始快照不一致".to_string(),
            });
        }

        let from_state = entry.state;
        if let Some(target) = self.tracks.get_mut(&track_id) {
            target.plugin_states = restored_plugin_states.clone();
            target.clip_ids = restored_clip_ids.clone();
            target.automation_lane_ids = restored_automation_lane_ids.clone();
            target.state = FreezeState::Unfrozen;
            target.snapshot = None;
            target.active_plan = None;
            target.last_error_zh = None;
        }
        self.record_transition(
            track_id,
            from_state,
            FreezeState::Unfrozen,
            "解冻还原完成，已释放编辑锁",
        );
        Ok(())
    }

    pub fn abort_unfreeze_to_locked(
        &mut self,
        track_id: u64,
        reason_zh: &str,
    ) -> Result<FreezeState, FreezeError> {
        let entry = self
            .tracks
            .get(&track_id)
            .ok_or(FreezeError::UnknownTrack { track_id })?;
        if entry.state != FreezeState::Unfreezing {
            return Err(FreezeError::InvalidStateTransition {
                track_id,
                from: entry.state,
                expected: FreezeState::Unfreezing,
            });
        }
        if entry.snapshot.is_none() {
            let from_state = entry.state;
            if let Some(target) = self.tracks.get_mut(&track_id) {
                target.state = FreezeState::Faulted;
                target.last_error_zh = Some(reason_zh.to_string());
            }
            self.record_transition(
                track_id,
                from_state,
                FreezeState::Faulted,
                format!("解冻中止且快照丢失，进入异常待恢复：{reason_zh}"),
            );
            return Ok(FreezeState::Faulted);
        }

        let from_state = entry.state;
        if let Some(target) = self.tracks.get_mut(&track_id) {
            target.state = FreezeState::FrozenLocked;
            target.last_error_zh = Some(reason_zh.to_string());
        }
        self.record_transition(
            track_id,
            from_state,
            FreezeState::FrozenLocked,
            format!("解冻中止，已保持冻结锁定：{reason_zh}"),
        );
        Ok(FreezeState::FrozenLocked)
    }

    pub fn mark_faulted(&mut self, track_id: u64, reason_zh: &str) -> Result<(), FreezeError> {
        let entry = self
            .tracks
            .get(&track_id)
            .ok_or(FreezeError::UnknownTrack { track_id })?;
        let from_state = entry.state;
        if let Some(target) = self.tracks.get_mut(&track_id) {
            target.state = FreezeState::Faulted;
            target.last_error_zh = Some(reason_zh.to_string());
        }
        self.record_transition(
            track_id,
            from_state,
            FreezeState::Faulted,
            format!("进入异常待恢复状态：{reason_zh}"),
        );
        Ok(())
    }

    pub fn recover_from_fault(&mut self, track_id: u64) -> Result<FreezeState, FreezeError> {
        let entry = self
            .tracks
            .get(&track_id)
            .ok_or(FreezeError::UnknownTrack { track_id })?;
        if entry.state != FreezeState::Faulted {
            return Err(FreezeError::InvalidStateTransition {
                track_id,
                from: entry.state,
                expected: FreezeState::Faulted,
            });
        }
        let target_state = if entry.snapshot.is_some() {
            FreezeState::FrozenLocked
        } else {
            FreezeState::Unfrozen
        };
        if let Some(target) = self.tracks.get_mut(&track_id) {
            target.state = target_state;
            target.active_plan = None;
            target.pending_lock_policy = None;
            target.pending_sample_rate_hz = None;
            target.last_error_zh = None;
        }
        self.record_transition(
            track_id,
            FreezeState::Faulted,
            target_state,
            format!("已从异常状态恢复至{}", target_state.label_zh()),
        );
        Ok(target_state)
    }
}

#[cfg(test)]
mod tests;
