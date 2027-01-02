use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_CHANNELS: u16 = 1;
const MAX_CHANNELS: u16 = 64;
const MAX_TAIL_MS: u32 = 60_000;
const MAX_HOLD_MS: u32 = 10_000;
const MIN_THRESHOLD_MDBFS: i32 = -120_000;
const MAX_THRESHOLD_MDBFS: i32 = 0;
const MAX_TRACKS: usize = 512;
const MAX_PLUGINS_PER_TRACK: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct FreezeTrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct FreezeAssetId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PluginInstanceId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct FreezeSnapshotId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TailRenderPolicy {
    FixedTailSeconds {
        tail_ms: u32,
    },
    AutoSilenceThreshold {
        threshold_mdbfs: i32,
        max_tail_ms: u32,
        hold_ms: u32,
    },
    LoopWrappedTail,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FreezeScope {
    #[default]
    PreFaderInserts,
    PostFaderIncludeSends,
    InstrumentOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FreezeLifecyclePhase {
    #[default]
    Unfrozen,
    PreparingRender,
    RenderingTail,
    VerifyingChecksum,
    Frozen,
    Unfreezing,
    RolledBack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PluginBypassState {
    #[default]
    Active,
    BypassedByUser,
    OfflineByFreeze,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UnfreezeConflictResolution {
    #[default]
    AbortUnfreeze,
    RestoreOriginalChain,
    KeepFrozenRenderAsClip,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FreezeSpecError {
    EmptyTrackName,
    TrackAlreadyRegistered(FreezeTrackId),
    TrackNotFound(FreezeTrackId),
    InvalidSampleRate(u32),
    InvalidChannelCount(u16),
    InvalidContentFrames,
    InvalidTailDuration {
        tail_ms: u32,
        max_ms: u32,
    },
    InvalidHoldDuration {
        hold_ms: u32,
        max_ms: u32,
    },
    InvalidThresholdMdbfs(i32),
    InvalidPluginOrder {
        plugin_id: PluginInstanceId,
    },
    DuplicatePluginInstance(PluginInstanceId),
    EmptyPluginCode(PluginInstanceId),
    PluginLimitExceeded(usize),
    InvalidSha256Hex,
    ChecksumMismatch {
        expected: String,
        actual: String,
    },
    TrackAlreadyFrozen(FreezeTrackId),
    TrackNotFrozen(FreezeTrackId),
    InvalidPhaseTransition {
        from: FreezeLifecyclePhase,
        to: FreezeLifecyclePhase,
    },
    SnapshotMissing(FreezeSnapshotId),
    PluginChainCountMismatch {
        expected: usize,
        actual: usize,
    },
    PluginParameterMismatch {
        plugin_id: PluginInstanceId,
    },
    PluginBypassMismatch {
        plugin_id: PluginInstanceId,
    },
    RevisionConflict {
        expected: u64,
        actual: u64,
    },
    TrackLimitExceeded,
    FrameOverflow,
    NonFiniteParameter,
    UnfreezeBlockedByModifiedFrozenAudio(FreezeTrackId),
}

impl fmt::Display for FreezeSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTrackName => write!(f, "音轨名称不能为空"),
            Self::TrackAlreadyRegistered(id) => write!(f, "音轨已注册：{}", id.0),
            Self::TrackNotFound(id) => write!(f, "找不到指定音轨：{}", id.0),
            Self::InvalidSampleRate(sr) => {
                write!(
                    f,
                    "采样率超出允许范围（{} 至 {} 赫兹）：{}",
                    MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ, sr
                )
            }
            Self::InvalidChannelCount(ch) => {
                write!(
                    f,
                    "声道数超出允许范围（{} 至 {}）：{}",
                    MIN_CHANNELS, MAX_CHANNELS, ch
                )
            }
            Self::InvalidContentFrames => write!(f, "音轨主体帧数必须大于零"),
            Self::InvalidTailDuration { tail_ms, max_ms } => {
                write!(
                    f,
                    "尾音时长超出上限：{} 毫秒（上限 {} 毫秒）",
                    tail_ms, max_ms
                )
            }
            Self::InvalidHoldDuration { hold_ms, max_ms } => {
                write!(
                    f,
                    "静音保持时长超出上限：{} 毫秒（上限 {} 毫秒）",
                    hold_ms, max_ms
                )
            }
            Self::InvalidThresholdMdbfs(th) => {
                write!(
                    f,
                    "静音检测阈值超出范围（{} 至 {} 毫分贝）：{}",
                    MIN_THRESHOLD_MDBFS, MAX_THRESHOLD_MDBFS, th
                )
            }
            Self::InvalidPluginOrder { plugin_id } => {
                write!(f, "插件槽位顺序与实例不一致：{}", plugin_id.0)
            }
            Self::DuplicatePluginInstance(id) => write!(f, "存在重复的插件实例编号：{}", id.0),
            Self::EmptyPluginCode(id) => write!(f, "插件标识符不能为空：{}", id.0),
            Self::PluginLimitExceeded(count) => {
                write!(
                    f,
                    "单轨插件数量超出上限（{}）：{}",
                    MAX_PLUGINS_PER_TRACK, count
                )
            }
            Self::InvalidSha256Hex => write!(f, "冻结音频校验和必须为 64 位小写十六进制字符串"),
            Self::ChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "冻结音频校验和不匹配：预期 {}，实际 {}",
                    expected, actual
                )
            }
            Self::TrackAlreadyFrozen(id) => write!(f, "音轨处于已冻结或冻结处理中状态：{}", id.0),
            Self::TrackNotFrozen(id) => write!(f, "音轨尚未冻结，无法执行解冻还原：{}", id.0),
            Self::InvalidPhaseTransition { from, to } => {
                write!(
                    f,
                    "非法的冻结状态转移：{} -> {}",
                    phase_label_zh(*from),
                    phase_label_zh(*to)
                )
            }
            Self::SnapshotMissing(id) => write!(f, "缺少原始插件链快照：{}", id.0),
            Self::PluginChainCountMismatch { expected, actual } => {
                write!(
                    f,
                    "还原后的插件数量不一致：预期 {}，实际 {}",
                    expected, actual
                )
            }
            Self::PluginParameterMismatch { plugin_id } => {
                write!(f, "插件参数还原不一致：{}", plugin_id.0)
            }
            Self::PluginBypassMismatch { plugin_id } => {
                write!(f, "插件旁通状态还原不一致：{}", plugin_id.0)
            }
            Self::RevisionConflict { expected, actual } => {
                write!(f, "音轨修订号冲突：预期 {}，实际 {}", expected, actual)
            }
            Self::TrackLimitExceeded => write!(f, "登记音轨数量超出上限（{}）", MAX_TRACKS),
            Self::FrameOverflow => write!(f, "渲染总帧数发生整数溢出"),
            Self::NonFiniteParameter => write!(f, "插件参数包含非有限浮点数"),
            Self::UnfreezeBlockedByModifiedFrozenAudio(id) => {
                write!(f, "冻结音频已被修改，已阻止自动解冻覆盖：{}", id.0)
            }
        }
    }
}

impl std::error::Error for FreezeSpecError {}

pub fn phase_label_zh(phase: FreezeLifecyclePhase) -> &'static str {
    match phase {
        FreezeLifecyclePhase::Unfrozen => "未冻结",
        FreezeLifecyclePhase::PreparingRender => "准备冻结渲染",
        FreezeLifecyclePhase::RenderingTail => "渲染尾音",
        FreezeLifecyclePhase::VerifyingChecksum => "校验冻结摘要",
        FreezeLifecyclePhase::Frozen => "已冻结",
        FreezeLifecyclePhase::Unfreezing => "正在解冻还原",
        FreezeLifecyclePhase::RolledBack => "已回滚",
    }
}

pub fn scope_label_zh(scope: FreezeScope) -> &'static str {
    match scope {
        FreezeScope::PreFaderInserts => "推子前插入链",
        FreezeScope::PostFaderIncludeSends => "推子后含发送路由",
        FreezeScope::InstrumentOnly => "仅乐器音源",
    }
}

pub fn bypass_label_zh(state: PluginBypassState) -> &'static str {
    match state {
        PluginBypassState::Active => "启用",
        PluginBypassState::BypassedByUser => "用户旁通",
        PluginBypassState::OfflineByFreeze => "冻结离线",
    }
}

pub fn is_valid_sha256_hex(hex: &str) -> bool {
    hex.len() == 64 && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

pub fn canonical_f64_bits(value: f64) -> Result<u64, FreezeSpecError> {
    if !value.is_finite() {
        return Err(FreezeSpecError::NonFiniteParameter);
    }
    if value == 0.0 {
        Ok(0.0_f64.to_bits())
    } else {
        Ok(value.to_bits())
    }
}

pub fn ms_to_frames(ms: u32, sample_rate_hz: u32) -> Result<u64, FreezeSpecError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(FreezeSpecError::InvalidSampleRate(sample_rate_hz));
    }
    let numerator = u128::from(ms)
        .checked_mul(u128::from(sample_rate_hz))
        .ok_or(FreezeSpecError::FrameOverflow)?;
    let frames = numerator
        .checked_add(999)
        .ok_or(FreezeSpecError::FrameOverflow)?
        / 1000;
    u64::try_from(frames).map_err(|_| FreezeSpecError::FrameOverflow)
}

pub fn frames_to_ms(frames: u64, sample_rate_hz: u32) -> Result<u32, FreezeSpecError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(FreezeSpecError::InvalidSampleRate(sample_rate_hz));
    }
    let numerator = u128::from(frames)
        .checked_mul(1000)
        .ok_or(FreezeSpecError::FrameOverflow)?;
    let ms = numerator / u128::from(sample_rate_hz);
    u32::try_from(ms).map_err(|_| FreezeSpecError::FrameOverflow)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginSlotSnapshot {
    pub instance_id: PluginInstanceId,
    pub slot_index: u32,
    pub plugin_code: String,
    pub state_checksum_hex: String,
    pub bypass_state: PluginBypassState,
    pub latency_samples: u32,
    pub parameters: BTreeMap<u32, u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendRouteSnapshot {
    pub send_id: u64,
    pub destination_bus_id: u64,
    pub gain_mdbfs: i32,
    pub pre_fader: bool,
    pub muted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreezeChainSnapshot {
    pub snapshot_id: FreezeSnapshotId,
    pub track_id: FreezeTrackId,
    pub source_revision: u64,
    pub scope: FreezeScope,
    pub plugins: BTreeMap<u32, PluginSlotSnapshot>,
    pub sends: BTreeMap<u64, SendRouteSnapshot>,
    pub original_pdc_samples: u32,
}

impl FreezeChainSnapshot {
    pub fn validate(&self) -> Result<(), FreezeSpecError> {
        if self.plugins.len() > MAX_PLUGINS_PER_TRACK {
            return Err(FreezeSpecError::PluginLimitExceeded(self.plugins.len()));
        }
        let mut seen_ids = BTreeSet::new();
        for (slot_key, plugin) in &self.plugins {
            if *slot_key != plugin.slot_index {
                return Err(FreezeSpecError::InvalidPluginOrder {
                    plugin_id: plugin.instance_id,
                });
            }
            if !seen_ids.insert(plugin.instance_id) {
                return Err(FreezeSpecError::DuplicatePluginInstance(plugin.instance_id));
            }
            if plugin.plugin_code.trim().is_empty() {
                return Err(FreezeSpecError::EmptyPluginCode(plugin.instance_id));
            }
            if !is_valid_sha256_hex(&plugin.state_checksum_hex) {
                return Err(FreezeSpecError::InvalidSha256Hex);
            }
        }
        Ok(())
    }

    pub fn compute_total_pdc(&self) -> u32 {
        self.plugins
            .values()
            .filter(|p| p.bypass_state == PluginBypassState::Active)
            .fold(0_u32, |acc, p| acc.saturating_add(p.latency_samples))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreezeTailRenderPlan {
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub content_frames: u64,
    pub tail_frames: u64,
    pub total_frames: u64,
    pub policy: TailRenderPolicy,
    pub effective_tail_ms: u32,
}

pub fn compute_tail_render_plan(
    sample_rate_hz: u32,
    channels: u16,
    content_frames: u64,
    policy: TailRenderPolicy,
    detected_tail_ms: u32,
) -> Result<FreezeTailRenderPlan, FreezeSpecError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(FreezeSpecError::InvalidSampleRate(sample_rate_hz));
    }
    if !(MIN_CHANNELS..=MAX_CHANNELS).contains(&channels) {
        return Err(FreezeSpecError::InvalidChannelCount(channels));
    }
    if content_frames == 0 {
        return Err(FreezeSpecError::InvalidContentFrames);
    }

    let (effective_tail_ms, tail_frames) = match policy {
        TailRenderPolicy::FixedTailSeconds { tail_ms } => {
            if tail_ms > MAX_TAIL_MS {
                return Err(FreezeSpecError::InvalidTailDuration {
                    tail_ms,
                    max_ms: MAX_TAIL_MS,
                });
            }
            (tail_ms, ms_to_frames(tail_ms, sample_rate_hz)?)
        }
        TailRenderPolicy::AutoSilenceThreshold {
            threshold_mdbfs,
            max_tail_ms,
            hold_ms,
        } => {
            if !(MIN_THRESHOLD_MDBFS..=MAX_THRESHOLD_MDBFS).contains(&threshold_mdbfs) {
                return Err(FreezeSpecError::InvalidThresholdMdbfs(threshold_mdbfs));
            }
            if max_tail_ms > MAX_TAIL_MS {
                return Err(FreezeSpecError::InvalidTailDuration {
                    tail_ms: max_tail_ms,
                    max_ms: MAX_TAIL_MS,
                });
            }
            if hold_ms > MAX_HOLD_MS {
                return Err(FreezeSpecError::InvalidHoldDuration {
                    hold_ms,
                    max_ms: MAX_HOLD_MS,
                });
            }
            let clamped = detected_tail_ms.min(max_tail_ms);
            let with_hold = clamped.saturating_add(hold_ms).min(max_tail_ms);
            (with_hold, ms_to_frames(with_hold, sample_rate_hz)?)
        }
        TailRenderPolicy::LoopWrappedTail => (0, 0),
    };

    let total_frames = content_frames
        .checked_add(tail_frames)
        .ok_or(FreezeSpecError::FrameOverflow)?;

    Ok(FreezeTailRenderPlan {
        sample_rate_hz,
        channels,
        content_frames,
        tail_frames,
        total_frames,
        policy,
        effective_tail_ms,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrozenAssetManifest {
    pub asset_id: FreezeAssetId,
    pub track_id: FreezeTrackId,
    pub snapshot_id: FreezeSnapshotId,
    pub sha256_hex: String,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub content_frames: u64,
    pub tail_frames: u64,
    pub total_frames: u64,
    pub peak_mdbfs: i32,
    pub source_revision: u64,
}

impl FrozenAssetManifest {
    pub fn validate(&self) -> Result<(), FreezeSpecError> {
        if !is_valid_sha256_hex(&self.sha256_hex) {
            return Err(FreezeSpecError::InvalidSha256Hex);
        }
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(FreezeSpecError::InvalidSampleRate(self.sample_rate_hz));
        }
        if !(MIN_CHANNELS..=MAX_CHANNELS).contains(&self.channels) {
            return Err(FreezeSpecError::InvalidChannelCount(self.channels));
        }
        if self.content_frames == 0 {
            return Err(FreezeSpecError::InvalidContentFrames);
        }
        let expected_total = self
            .content_frames
            .checked_add(self.tail_frames)
            .ok_or(FreezeSpecError::FrameOverflow)?;
        if self.total_frames != expected_total {
            return Err(FreezeSpecError::FrameOverflow);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackFreezeRecord {
    pub track_id: FreezeTrackId,
    pub track_name: String,
    pub phase: FreezeLifecyclePhase,
    pub current_revision: u64,
    pub frozen_audio_modified: bool,
    pub active_snapshot: Option<FreezeChainSnapshot>,
    pub active_plan: Option<FreezeTailRenderPlan>,
    pub active_manifest: Option<FrozenAssetManifest>,
    pub live_plugins: BTreeMap<u32, PluginSlotSnapshot>,
    pub live_sends: BTreeMap<u64, SendRouteSnapshot>,
    pub live_pdc_samples: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreezeTransitionEvent {
    pub track_id: FreezeTrackId,
    pub from: FreezeLifecyclePhase,
    pub to: FreezeLifecyclePhase,
    pub revision: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnfreezeVerificationReport {
    pub track_id: FreezeTrackId,
    pub restored_plugin_count: usize,
    pub restored_send_count: usize,
    pub restored_pdc_samples: u32,
    pub exact_param_match: bool,
    pub exact_bypass_match: bool,
    pub sha256_verified: bool,
    pub kept_frozen_render_copy: bool,
}

#[derive(Debug, Clone, Default)]
pub struct FreezeAuditLedger {
    pub tracks: BTreeMap<FreezeTrackId, TrackFreezeRecord>,
    pub history: Vec<FreezeTransitionEvent>,
    next_snapshot_id: u64,
    next_asset_id: u64,
}

impl FreezeAuditLedger {
    pub fn new() -> Self {
        Self {
            tracks: BTreeMap::new(),
            history: Vec::new(),
            next_snapshot_id: 1,
            next_asset_id: 1,
        }
    }

    pub fn register_track(
        &mut self,
        track_id: FreezeTrackId,
        track_name: String,
        plugins: BTreeMap<u32, PluginSlotSnapshot>,
        sends: BTreeMap<u64, SendRouteSnapshot>,
    ) -> Result<(), FreezeSpecError> {
        if self.tracks.len() >= MAX_TRACKS {
            return Err(FreezeSpecError::TrackLimitExceeded);
        }
        if track_name.trim().is_empty() {
            return Err(FreezeSpecError::EmptyTrackName);
        }
        if self.tracks.contains_key(&track_id) {
            return Err(FreezeSpecError::TrackAlreadyRegistered(track_id));
        }
        let temp_snapshot = FreezeChainSnapshot {
            snapshot_id: FreezeSnapshotId(0),
            track_id,
            source_revision: 1,
            scope: FreezeScope::PreFaderInserts,
            plugins: plugins.clone(),
            sends: sends.clone(),
            original_pdc_samples: 0,
        };
        temp_snapshot.validate()?;
        let live_pdc_samples = temp_snapshot.compute_total_pdc();

        self.tracks.insert(
            track_id,
            TrackFreezeRecord {
                track_id,
                track_name,
                phase: FreezeLifecyclePhase::Unfrozen,
                current_revision: 1,
                frozen_audio_modified: false,
                active_snapshot: None,
                active_plan: None,
                active_manifest: None,
                live_plugins: plugins,
                live_sends: sends,
                live_pdc_samples,
            },
        );
        Ok(())
    }

    pub fn begin_freeze(
        &mut self,
        track_id: FreezeTrackId,
        expected_revision: u64,
        scope: FreezeScope,
    ) -> Result<FreezeSnapshotId, FreezeSpecError> {
        let record = self
            .tracks
            .get_mut(&track_id)
            .ok_or(FreezeSpecError::TrackNotFound(track_id))?;
        if record.phase != FreezeLifecyclePhase::Unfrozen {
            return Err(FreezeSpecError::TrackAlreadyFrozen(track_id));
        }
        if record.current_revision != expected_revision {
            return Err(FreezeSpecError::RevisionConflict {
                expected: expected_revision,
                actual: record.current_revision,
            });
        }

        let snapshot_id = FreezeSnapshotId(self.next_snapshot_id);
        let original_pdc = record
            .live_plugins
            .values()
            .filter(|p| p.bypass_state == PluginBypassState::Active)
            .fold(0_u32, |acc, p| acc.saturating_add(p.latency_samples));

        let snapshot = FreezeChainSnapshot {
            snapshot_id,
            track_id,
            source_revision: record.current_revision,
            scope,
            plugins: record.live_plugins.clone(),
            sends: record.live_sends.clone(),
            original_pdc_samples: original_pdc,
        };
        snapshot.validate()?;

        self.next_snapshot_id = self.next_snapshot_id.saturating_add(1);
        record.active_snapshot = Some(snapshot);
        record.phase = FreezeLifecyclePhase::PreparingRender;
        self.history.push(FreezeTransitionEvent {
            track_id,
            from: FreezeLifecyclePhase::Unfrozen,
            to: FreezeLifecyclePhase::PreparingRender,
            revision: record.current_revision,
        });
        Ok(snapshot_id)
    }

    pub fn schedule_tail_render(
        &mut self,
        track_id: FreezeTrackId,
        sample_rate_hz: u32,
        channels: u16,
        content_frames: u64,
        policy: TailRenderPolicy,
        detected_tail_ms: u32,
    ) -> Result<FreezeTailRenderPlan, FreezeSpecError> {
        let record = self
            .tracks
            .get_mut(&track_id)
            .ok_or(FreezeSpecError::TrackNotFound(track_id))?;
        if record.phase != FreezeLifecyclePhase::PreparingRender {
            return Err(FreezeSpecError::InvalidPhaseTransition {
                from: record.phase,
                to: FreezeLifecyclePhase::RenderingTail,
            });
        }
        let plan = compute_tail_render_plan(
            sample_rate_hz,
            channels,
            content_frames,
            policy,
            detected_tail_ms,
        )?;
        record.active_plan = Some(plan.clone());
        record.phase = FreezeLifecyclePhase::RenderingTail;
        self.history.push(FreezeTransitionEvent {
            track_id,
            from: FreezeLifecyclePhase::PreparingRender,
            to: FreezeLifecyclePhase::RenderingTail,
            revision: record.current_revision,
        });
        Ok(plan)
    }

    pub fn commit_freeze(
        &mut self,
        track_id: FreezeTrackId,
        sha256_hex: String,
        peak_mdbfs: i32,
    ) -> Result<FrozenAssetManifest, FreezeSpecError> {
        let record = self
            .tracks
            .get_mut(&track_id)
            .ok_or(FreezeSpecError::TrackNotFound(track_id))?;
        if record.phase != FreezeLifecyclePhase::RenderingTail {
            return Err(FreezeSpecError::InvalidPhaseTransition {
                from: record.phase,
                to: FreezeLifecyclePhase::VerifyingChecksum,
            });
        }
        let snapshot = record
            .active_snapshot
            .clone()
            .ok_or(FreezeSpecError::SnapshotMissing(FreezeSnapshotId(0)))?;
        let plan = record
            .active_plan
            .clone()
            .ok_or(FreezeSpecError::InvalidContentFrames)?;

        record.phase = FreezeLifecyclePhase::VerifyingChecksum;
        self.history.push(FreezeTransitionEvent {
            track_id,
            from: FreezeLifecyclePhase::RenderingTail,
            to: FreezeLifecyclePhase::VerifyingChecksum,
            revision: record.current_revision,
        });

        let asset_id = FreezeAssetId(self.next_asset_id);
        let manifest = FrozenAssetManifest {
            asset_id,
            track_id,
            snapshot_id: snapshot.snapshot_id,
            sha256_hex,
            sample_rate_hz: plan.sample_rate_hz,
            channels: plan.channels,
            content_frames: plan.content_frames,
            tail_frames: plan.tail_frames,
            total_frames: plan.total_frames,
            peak_mdbfs,
            source_revision: snapshot.source_revision,
        };
        manifest.validate()?;
        self.next_asset_id = self.next_asset_id.saturating_add(1);

        for plugin in record.live_plugins.values_mut() {
            plugin.bypass_state = PluginBypassState::OfflineByFreeze;
        }
        if snapshot.scope == FreezeScope::PostFaderIncludeSends {
            for send in record.live_sends.values_mut() {
                send.muted = true;
            }
        }
        record.live_pdc_samples = 0;
        record.frozen_audio_modified = false;
        record.current_revision = record.current_revision.saturating_add(1);
        record.active_manifest = Some(manifest.clone());
        record.phase = FreezeLifecyclePhase::Frozen;
        self.history.push(FreezeTransitionEvent {
            track_id,
            from: FreezeLifecyclePhase::VerifyingChecksum,
            to: FreezeLifecyclePhase::Frozen,
            revision: record.current_revision,
        });
        Ok(manifest)
    }

    pub fn rollback_freeze(&mut self, track_id: FreezeTrackId) -> Result<(), FreezeSpecError> {
        let record = self
            .tracks
            .get_mut(&track_id)
            .ok_or(FreezeSpecError::TrackNotFound(track_id))?;
        let from_phase = record.phase;
        if !matches!(
            from_phase,
            FreezeLifecyclePhase::PreparingRender
                | FreezeLifecyclePhase::RenderingTail
                | FreezeLifecyclePhase::VerifyingChecksum
        ) {
            return Err(FreezeSpecError::InvalidPhaseTransition {
                from: from_phase,
                to: FreezeLifecyclePhase::RolledBack,
            });
        }
        if let Some(snapshot) = record.active_snapshot.take() {
            record.live_plugins = snapshot.plugins;
            record.live_sends = snapshot.sends;
            record.live_pdc_samples = snapshot.original_pdc_samples;
        }
        record.active_plan = None;
        record.active_manifest = None;
        record.frozen_audio_modified = false;
        record.phase = FreezeLifecyclePhase::RolledBack;
        self.history.push(FreezeTransitionEvent {
            track_id,
            from: from_phase,
            to: FreezeLifecyclePhase::RolledBack,
            revision: record.current_revision,
        });
        record.phase = FreezeLifecyclePhase::Unfrozen;
        self.history.push(FreezeTransitionEvent {
            track_id,
            from: FreezeLifecyclePhase::RolledBack,
            to: FreezeLifecyclePhase::Unfrozen,
            revision: record.current_revision,
        });
        Ok(())
    }

    pub fn mark_frozen_audio_modified(
        &mut self,
        track_id: FreezeTrackId,
    ) -> Result<(), FreezeSpecError> {
        let record = self
            .tracks
            .get_mut(&track_id)
            .ok_or(FreezeSpecError::TrackNotFound(track_id))?;
        if record.phase != FreezeLifecyclePhase::Frozen {
            return Err(FreezeSpecError::TrackNotFrozen(track_id));
        }
        record.frozen_audio_modified = true;
        Ok(())
    }

    pub fn unfreeze_track(
        &mut self,
        track_id: FreezeTrackId,
        expected_sha256_hex: Option<&str>,
        resolution: UnfreezeConflictResolution,
    ) -> Result<UnfreezeVerificationReport, FreezeSpecError> {
        let record = self
            .tracks
            .get_mut(&track_id)
            .ok_or(FreezeSpecError::TrackNotFound(track_id))?;
        if record.phase != FreezeLifecyclePhase::Frozen {
            return Err(FreezeSpecError::TrackNotFrozen(track_id));
        }
        let snapshot = record
            .active_snapshot
            .clone()
            .ok_or(FreezeSpecError::SnapshotMissing(FreezeSnapshotId(0)))?;
        let manifest = record
            .active_manifest
            .clone()
            .ok_or(FreezeSpecError::SnapshotMissing(snapshot.snapshot_id))?;

        let mut sha256_verified = false;
        if let Some(actual_hex) = expected_sha256_hex {
            if !is_valid_sha256_hex(actual_hex) {
                return Err(FreezeSpecError::InvalidSha256Hex);
            }
            if actual_hex != manifest.sha256_hex {
                return Err(FreezeSpecError::ChecksumMismatch {
                    expected: manifest.sha256_hex,
                    actual: actual_hex.to_string(),
                });
            }
            sha256_verified = true;
        }

        if record.frozen_audio_modified && resolution == UnfreezeConflictResolution::AbortUnfreeze {
            return Err(FreezeSpecError::UnfreezeBlockedByModifiedFrozenAudio(
                track_id,
            ));
        }

        let kept_frozen_render_copy =
            resolution == UnfreezeConflictResolution::KeepFrozenRenderAsClip;

        record.phase = FreezeLifecyclePhase::Unfreezing;
        self.history.push(FreezeTransitionEvent {
            track_id,
            from: FreezeLifecyclePhase::Frozen,
            to: FreezeLifecyclePhase::Unfreezing,
            revision: record.current_revision,
        });

        record.live_plugins = snapshot.plugins.clone();
        record.live_sends = snapshot.sends.clone();
        record.live_pdc_samples = snapshot.original_pdc_samples;
        record.frozen_audio_modified = false;
        record.active_snapshot = None;
        record.active_plan = None;
        record.active_manifest = None;
        record.current_revision = record.current_revision.saturating_add(1);
        record.phase = FreezeLifecyclePhase::Unfrozen;
        self.history.push(FreezeTransitionEvent {
            track_id,
            from: FreezeLifecyclePhase::Unfreezing,
            to: FreezeLifecyclePhase::Unfrozen,
            revision: record.current_revision,
        });

        let report = verify_restored_chain_against_snapshot(
            track_id,
            &record.live_plugins,
            &record.live_sends,
            record.live_pdc_samples,
            &snapshot,
            sha256_verified,
            kept_frozen_render_copy,
        )?;
        Ok(report)
    }
}

pub fn verify_restored_chain_against_snapshot(
    track_id: FreezeTrackId,
    restored_plugins: &BTreeMap<u32, PluginSlotSnapshot>,
    restored_sends: &BTreeMap<u64, SendRouteSnapshot>,
    restored_pdc_samples: u32,
    snapshot: &FreezeChainSnapshot,
    sha256_verified: bool,
    kept_frozen_render_copy: bool,
) -> Result<UnfreezeVerificationReport, FreezeSpecError> {
    if restored_plugins.len() != snapshot.plugins.len() {
        return Err(FreezeSpecError::PluginChainCountMismatch {
            expected: snapshot.plugins.len(),
            actual: restored_plugins.len(),
        });
    }
    for (slot, expected_plugin) in &snapshot.plugins {
        let actual_plugin =
            restored_plugins
                .get(slot)
                .ok_or(FreezeSpecError::PluginChainCountMismatch {
                    expected: snapshot.plugins.len(),
                    actual: restored_plugins.len(),
                })?;
        if actual_plugin.parameters != expected_plugin.parameters {
            return Err(FreezeSpecError::PluginParameterMismatch {
                plugin_id: expected_plugin.instance_id,
            });
        }
        if actual_plugin.bypass_state != expected_plugin.bypass_state {
            return Err(FreezeSpecError::PluginBypassMismatch {
                plugin_id: expected_plugin.instance_id,
            });
        }
    }
    Ok(UnfreezeVerificationReport {
        track_id,
        restored_plugin_count: restored_plugins.len(),
        restored_send_count: restored_sends.len(),
        restored_pdc_samples,
        exact_param_match: true,
        exact_bypass_match: true,
        sha256_verified,
        kept_frozen_render_copy,
    })
}

#[cfg(test)]
mod tests;
