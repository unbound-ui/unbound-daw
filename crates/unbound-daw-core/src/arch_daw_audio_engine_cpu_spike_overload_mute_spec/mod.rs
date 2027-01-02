use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OverloadMuteError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidBufferFrames {
        buffer_frames: u32,
    },
    InvalidWindowSize {
        window_size: usize,
    },
    InvalidThresholdOrder {
        detail: String,
    },
    InvalidThresholdRange {
        field: String,
        value: u32,
        max: u32,
    },
    InvalidCounter {
        field: String,
        value: u32,
    },
    InvalidCallbackOrder {
        previous_seq: u64,
        incoming_seq: u64,
    },
    InvalidTrackId {
        track_id: u64,
    },
    DuplicateTrackId {
        track_id: u64,
    },
    TrackNotFound {
        track_id: u64,
    },
    InvalidTrackLoadBps {
        track_id: u64,
        load_bps: u32,
    },
    InvalidTrackName {
        track_id: u64,
    },
    InvalidMaxAuditEvents {
        max_events: usize,
    },
    InvalidRecoveryStep {
        tracks_per_step: usize,
    },
    NotLatched,
    InvalidFadeDuration {
        fade_ms: u32,
    },
}

impl OverloadMuteError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                format!("采样率无效：{sample_rate_hz} Hz，允许范围为 8000 至 384000 Hz")
            }
            Self::InvalidBufferFrames { buffer_frames } => {
                format!("缓冲区帧数无效：{buffer_frames}，允许范围为 16 至 8192 帧")
            }
            Self::InvalidWindowSize { window_size } => {
                format!("滑动窗口大小无效：{window_size}，允许范围为 4 至 1024 个回调")
            }
            Self::InvalidThresholdOrder { detail } => {
                format!("阈值顺序无效：{detail}")
            }
            Self::InvalidThresholdRange { field, value, max } => {
                format!("阈值字段“{field}”超出允许范围：当前值为 {value}，上限为 {max}")
            }
            Self::InvalidCounter { field, value } => {
                format!("计数字段“{field}”必须大于 0，当前值为 {value}")
            }
            Self::InvalidCallbackOrder {
                previous_seq,
                incoming_seq,
            } => {
                format!("回调序号未严格递增：上一序号为 {previous_seq}，当前序号为 {incoming_seq}")
            }
            Self::InvalidTrackId { track_id } => {
                format!("音轨编号无效：{track_id}，必须大于 0")
            }
            Self::DuplicateTrackId { track_id } => {
                format!("音轨编号重复：{track_id} 已存在于保护注册表中")
            }
            Self::TrackNotFound { track_id } => {
                format!("未找到音轨编号：{track_id}")
            }
            Self::InvalidTrackLoadBps { track_id, load_bps } => {
                format!("音轨 {track_id} 的预估负载无效：{load_bps} bps，上限为 10000 bps")
            }
            Self::InvalidTrackName { track_id } => {
                format!("音轨 {track_id} 的名称不能为空或仅包含空白字符")
            }
            Self::InvalidMaxAuditEvents { max_events } => {
                format!("审计事件容量无效：{max_events}，允许范围为 8 至 4096")
            }
            Self::InvalidRecoveryStep { tracks_per_step } => {
                format!("单步恢复音轨数量无效：{tracks_per_step}，必须至少为 1")
            }
            Self::NotLatched => "当前保护状态未处于锁定静音，无需执行手动解除".to_string(),
            Self::InvalidFadeDuration { fade_ms } => {
                format!("淡入淡出时长无效：{fade_ms} 毫秒，允许范围为 1 至 2000 毫秒")
            }
        }
    }
}

impl fmt::Display for OverloadMuteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for OverloadMuteError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProtectionState {
    Normal,
    Warning,
    LoadShedding,
    MutedCooldown,
    MutedLatched,
    Recovering,
}

impl ProtectionState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Normal => "正常",
            Self::Warning => "负载预警",
            Self::LoadShedding => "旁路降载",
            Self::MutedCooldown => "静音冷却",
            Self::MutedLatched => "锁定静音",
            Self::Recovering => "稳定恢复中",
        }
    }

    pub fn is_muted(self) -> bool {
        matches!(self, Self::MutedCooldown | Self::MutedLatched)
    }

    pub fn is_degraded(self) -> bool {
        !matches!(self, Self::Normal)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MuteRecoveryMode {
    AutoAfterCooldown,
    LatchUntilManualReset,
}

impl MuteRecoveryMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AutoAfterCooldown => "冷却期满自动恢复",
            Self::LatchUntilManualReset => "锁定直至手动解除",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TrackPriorityTier {
    BackgroundAmbient,
    EffectReturn,
    OfflineBounce,
    HarmonicPad,
    RhythmFoundation,
    LeadVocal,
    LiveInputMonitor,
    MasterBus,
}

impl TrackPriorityTier {
    pub fn bypass_rank(self) -> u8 {
        match self {
            Self::OfflineBounce => 0,
            Self::BackgroundAmbient => 1,
            Self::EffectReturn => 2,
            Self::HarmonicPad => 3,
            Self::RhythmFoundation => 4,
            Self::LeadVocal => 5,
            Self::LiveInputMonitor => 6,
            Self::MasterBus => 7,
        }
    }

    pub fn can_auto_bypass(self) -> bool {
        !matches!(self, Self::LiveInputMonitor | Self::MasterBus)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::BackgroundAmbient => "背景氛围",
            Self::EffectReturn => "效果返回",
            Self::OfflineBounce => "离线并轨预渲染",
            Self::HarmonicPad => "和声铺底",
            Self::RhythmFoundation => "节奏基底",
            Self::LeadVocal => "主唱声部",
            Self::LiveInputMonitor => "实时监听输入",
            Self::MasterBus => "主输出总线",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProtectionAction {
    None,
    EmitWarning,
    BypassTracks,
    EnterMuteFadeOut,
    HoldMuteCooldown,
    LatchMute,
    RestoreTracksStep,
    RestoreComplete,
}

impl ProtectionAction {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "无动作",
            Self::EmitWarning => "发出预警",
            Self::BypassTracks => "旁路低优先级音轨",
            Self::EnterMuteFadeOut => "启动保护静音淡出",
            Self::HoldMuteCooldown => "维持静音冷却",
            Self::LatchMute => "锁定保护静音",
            Self::RestoreTracksStep => "分步恢复已旁路音轨",
            Self::RestoreComplete => "完成恢复并解除降载",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TriggerReason {
    LoadBelowRecovery,
    LoadAboveWarning,
    LoadAboveShedding,
    SpikeRateExceeded,
    ConsecutiveSpikesExceeded,
    ConsecutiveUnderrunsExceeded,
    CatastrophicOverrun,
    CooldownElapsed,
    RecoveryStabilityReached,
    ManualReset,
    ManualMute,
}

impl TriggerReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LoadBelowRecovery => "负载低于恢复阈值",
            Self::LoadAboveWarning => "负载超过预警阈值",
            Self::LoadAboveShedding => "负载超过降载阈值",
            Self::SpikeRateExceeded => "窗口尖峰占比超限",
            Self::ConsecutiveSpikesExceeded => "连续尖峰次数超限",
            Self::ConsecutiveUnderrunsExceeded => "连续欠载次数超限",
            Self::CatastrophicOverrun => "单次回调严重超时",
            Self::CooldownElapsed => "静音冷却期已满",
            Self::RecoveryStabilityReached => "恢复稳定观察期达标",
            Self::ManualReset => "手动解除锁定静音",
            Self::ManualMute => "手动触发保护静音",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioEngineBudget {
    sample_rate_hz: u32,
    buffer_frames: u32,
    deadline_us: u64,
}

impl AudioEngineBudget {
    pub fn new(sample_rate_hz: u32, buffer_frames: u32) -> Result<Self, OverloadMuteError> {
        if !(8_000..=384_000).contains(&sample_rate_hz) {
            return Err(OverloadMuteError::InvalidSampleRate { sample_rate_hz });
        }
        if !(16..=8_192).contains(&buffer_frames) {
            return Err(OverloadMuteError::InvalidBufferFrames { buffer_frames });
        }
        let deadline_us = (u64::from(buffer_frames) * 1_000_000) / u64::from(sample_rate_hz);
        let safe_deadline_us = deadline_us.max(1);
        Ok(Self {
            sample_rate_hz,
            buffer_frames,
            deadline_us: safe_deadline_us,
        })
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn buffer_frames(&self) -> u32 {
        self.buffer_frames
    }

    pub fn deadline_us(&self) -> u64 {
        self.deadline_us
    }

    pub fn load_bps_for_duration(&self, elapsed_us: u64) -> u32 {
        let raw = elapsed_us.saturating_mul(10_000) / self.deadline_us;
        raw.min(u64::from(u32::MAX)) as u32
    }

    pub fn is_timeout(&self, elapsed_us: u64) -> bool {
        elapsed_us > self.deadline_us
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThresholdConfig {
    pub recover_load_bps: u32,
    pub warn_load_bps: u32,
    pub shed_load_bps: u32,
    pub mute_load_bps: u32,
    pub spike_threshold_bps: u32,
    pub catastrophic_load_bps: u32,
    pub window_spike_rate_bps: u32,
    pub consecutive_spikes_to_shed: u32,
    pub consecutive_underruns_to_mute: u32,
    pub cooldown_callbacks: u32,
    pub recovery_stable_callbacks: u32,
    pub fade_out_ms: u32,
    pub fade_in_ms: u32,
    pub tracks_restored_per_step: usize,
    pub max_shed_tracks_per_event: usize,
    pub recovery_mode: MuteRecoveryMode,
}

impl ThresholdConfig {
    pub fn validate(&self) -> Result<(), OverloadMuteError> {
        if self.recover_load_bps > 10_000 {
            return Err(OverloadMuteError::InvalidThresholdRange {
                field: "recover_load_bps".to_string(),
                value: self.recover_load_bps,
                max: 10_000,
            });
        }
        if self.warn_load_bps > 10_000 {
            return Err(OverloadMuteError::InvalidThresholdRange {
                field: "warn_load_bps".to_string(),
                value: self.warn_load_bps,
                max: 10_000,
            });
        }
        if self.shed_load_bps > 10_000 {
            return Err(OverloadMuteError::InvalidThresholdRange {
                field: "shed_load_bps".to_string(),
                value: self.shed_load_bps,
                max: 10_000,
            });
        }
        if self.mute_load_bps > 20_000 {
            return Err(OverloadMuteError::InvalidThresholdRange {
                field: "mute_load_bps".to_string(),
                value: self.mute_load_bps,
                max: 20_000,
            });
        }
        if self.window_spike_rate_bps == 0 || self.window_spike_rate_bps > 10_000 {
            return Err(OverloadMuteError::InvalidThresholdRange {
                field: "window_spike_rate_bps".to_string(),
                value: self.window_spike_rate_bps,
                max: 10_000,
            });
        }
        if self.spike_threshold_bps == 0 || self.spike_threshold_bps > 20_000 {
            return Err(OverloadMuteError::InvalidThresholdRange {
                field: "spike_threshold_bps".to_string(),
                value: self.spike_threshold_bps,
                max: 20_000,
            });
        }
        if self.catastrophic_load_bps > 100_000 {
            return Err(OverloadMuteError::InvalidThresholdRange {
                field: "catastrophic_load_bps".to_string(),
                value: self.catastrophic_load_bps,
                max: 100_000,
            });
        }
        if !(self.recover_load_bps < self.warn_load_bps
            && self.warn_load_bps < self.shed_load_bps
            && self.shed_load_bps < self.mute_load_bps)
        {
            return Err(OverloadMuteError::InvalidThresholdOrder {
                detail: "必须满足 恢复阈值 < 预警阈值 < 降载阈值 < 静音阈值".to_string(),
            });
        }
        if self.spike_threshold_bps < self.warn_load_bps {
            return Err(OverloadMuteError::InvalidThresholdOrder {
                detail: "尖峰阈值不得低于预警阈值".to_string(),
            });
        }
        if self.catastrophic_load_bps <= self.mute_load_bps {
            return Err(OverloadMuteError::InvalidThresholdOrder {
                detail: "严重超时阈值必须高于静音阈值".to_string(),
            });
        }
        if self.consecutive_spikes_to_shed == 0 {
            return Err(OverloadMuteError::InvalidCounter {
                field: "consecutive_spikes_to_shed".to_string(),
                value: 0,
            });
        }
        if self.consecutive_underruns_to_mute == 0 {
            return Err(OverloadMuteError::InvalidCounter {
                field: "consecutive_underruns_to_mute".to_string(),
                value: 0,
            });
        }
        if self.cooldown_callbacks == 0 {
            return Err(OverloadMuteError::InvalidCounter {
                field: "cooldown_callbacks".to_string(),
                value: 0,
            });
        }
        if self.recovery_stable_callbacks == 0 {
            return Err(OverloadMuteError::InvalidCounter {
                field: "recovery_stable_callbacks".to_string(),
                value: 0,
            });
        }
        if !(1..=2_000).contains(&self.fade_out_ms) {
            return Err(OverloadMuteError::InvalidFadeDuration {
                fade_ms: self.fade_out_ms,
            });
        }
        if !(1..=2_000).contains(&self.fade_in_ms) {
            return Err(OverloadMuteError::InvalidFadeDuration {
                fade_ms: self.fade_in_ms,
            });
        }
        if self.tracks_restored_per_step == 0 {
            return Err(OverloadMuteError::InvalidRecoveryStep { tracks_per_step: 0 });
        }
        if self.max_shed_tracks_per_event == 0 {
            return Err(OverloadMuteError::InvalidRecoveryStep { tracks_per_step: 0 });
        }
        Ok(())
    }

    pub fn studio_default() -> Self {
        Self {
            recover_load_bps: 5_500,
            warn_load_bps: 7_000,
            shed_load_bps: 8_500,
            mute_load_bps: 10_000,
            spike_threshold_bps: 9_000,
            catastrophic_load_bps: 15_000,
            window_spike_rate_bps: 2_500,
            consecutive_spikes_to_shed: 3,
            consecutive_underruns_to_mute: 3,
            cooldown_callbacks: 16,
            recovery_stable_callbacks: 12,
            fade_out_ms: 15,
            fade_in_ms: 40,
            tracks_restored_per_step: 1,
            max_shed_tracks_per_event: 2,
            recovery_mode: MuteRecoveryMode::AutoAfterCooldown,
        }
    }

    pub fn live_performance() -> Self {
        Self {
            recover_load_bps: 5_000,
            warn_load_bps: 6_500,
            shed_load_bps: 7_800,
            mute_load_bps: 9_800,
            spike_threshold_bps: 8_200,
            catastrophic_load_bps: 13_000,
            window_spike_rate_bps: 2_000,
            consecutive_spikes_to_shed: 2,
            consecutive_underruns_to_mute: 2,
            cooldown_callbacks: 24,
            recovery_stable_callbacks: 16,
            fade_out_ms: 10,
            fade_in_ms: 60,
            tracks_restored_per_step: 1,
            max_shed_tracks_per_event: 3,
            recovery_mode: MuteRecoveryMode::LatchUntilManualReset,
        }
    }

    pub fn heavy_mixing() -> Self {
        Self {
            recover_load_bps: 6_500,
            warn_load_bps: 7_800,
            shed_load_bps: 9_000,
            mute_load_bps: 10_500,
            spike_threshold_bps: 9_400,
            catastrophic_load_bps: 18_000,
            window_spike_rate_bps: 3_000,
            consecutive_spikes_to_shed: 4,
            consecutive_underruns_to_mute: 4,
            cooldown_callbacks: 12,
            recovery_stable_callbacks: 10,
            fade_out_ms: 20,
            fade_in_ms: 50,
            tracks_restored_per_step: 2,
            max_shed_tracks_per_event: 2,
            recovery_mode: MuteRecoveryMode::AutoAfterCooldown,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuardConfig {
    pub budget: AudioEngineBudget,
    pub thresholds: ThresholdConfig,
    pub window_size: usize,
    pub max_audit_events: usize,
}

impl GuardConfig {
    pub fn new(
        budget: AudioEngineBudget,
        thresholds: ThresholdConfig,
        window_size: usize,
        max_audit_events: usize,
    ) -> Result<Self, OverloadMuteError> {
        thresholds.validate()?;
        if !(4..=1_024).contains(&window_size) {
            return Err(OverloadMuteError::InvalidWindowSize { window_size });
        }
        if !(8..=4_096).contains(&max_audit_events) {
            return Err(OverloadMuteError::InvalidMaxAuditEvents {
                max_events: max_audit_events,
            });
        }
        Ok(Self {
            budget,
            thresholds,
            window_size,
            max_audit_events,
        })
    }

    pub fn studio_default(
        sample_rate_hz: u32,
        buffer_frames: u32,
    ) -> Result<Self, OverloadMuteError> {
        let budget = AudioEngineBudget::new(sample_rate_hz, buffer_frames)?;
        Self::new(budget, ThresholdConfig::studio_default(), 32, 256)
    }

    pub fn live_performance(
        sample_rate_hz: u32,
        buffer_frames: u32,
    ) -> Result<Self, OverloadMuteError> {
        let budget = AudioEngineBudget::new(sample_rate_hz, buffer_frames)?;
        Self::new(budget, ThresholdConfig::live_performance(), 32, 512)
    }

    pub fn heavy_mixing(
        sample_rate_hz: u32,
        buffer_frames: u32,
    ) -> Result<Self, OverloadMuteError> {
        let budget = AudioEngineBudget::new(sample_rate_hz, buffer_frames)?;
        Self::new(budget, ThresholdConfig::heavy_mixing(), 64, 256)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallbackSample {
    pub seq: u64,
    pub elapsed_us: u64,
    pub underrun_reported: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowRecord {
    pub seq: u64,
    pub elapsed_us: u64,
    pub load_bps: u32,
    pub is_spike: bool,
    pub is_timeout: bool,
    pub is_underrun: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowStats {
    pub sample_count: usize,
    pub window_capacity: usize,
    pub avg_load_bps: u32,
    pub peak_load_bps: u32,
    pub p95_load_bps: u32,
    pub p99_load_bps: u32,
    pub spike_count: usize,
    pub timeout_count: usize,
    pub underrun_count: usize,
    pub spike_rate_bps: u32,
    pub underrun_rate_bps: u32,
}

#[derive(Debug, Clone)]
pub struct SpikeSlidingWindow {
    capacity: usize,
    records: VecDeque<WindowRecord>,
}

impl SpikeSlidingWindow {
    pub fn new(capacity: usize) -> Result<Self, OverloadMuteError> {
        if !(4..=1_024).contains(&capacity) {
            return Err(OverloadMuteError::InvalidWindowSize {
                window_size: capacity,
            });
        }
        Ok(Self {
            capacity,
            records: VecDeque::with_capacity(capacity),
        })
    }

    pub fn push(&mut self, record: WindowRecord) {
        if self.records.len() == self.capacity {
            self.records.pop_front();
        }
        self.records.push_back(record);
    }

    pub fn clear(&mut self) {
        self.records.clear();
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    pub fn latest(&self) -> Option<&WindowRecord> {
        self.records.back()
    }

    pub fn stats(&self) -> WindowStats {
        let count = self.records.len();
        if count == 0 {
            return WindowStats {
                sample_count: 0,
                window_capacity: self.capacity,
                avg_load_bps: 0,
                peak_load_bps: 0,
                p95_load_bps: 0,
                p99_load_bps: 0,
                spike_count: 0,
                timeout_count: 0,
                underrun_count: 0,
                spike_rate_bps: 0,
                underrun_rate_bps: 0,
            };
        }

        let mut sum: u128 = 0;
        let mut peak: u32 = 0;
        let mut spike_count: usize = 0;
        let mut timeout_count: usize = 0;
        let mut underrun_count: usize = 0;
        let mut sorted: Vec<u32> = Vec::with_capacity(count);

        for rec in &self.records {
            sum += u128::from(rec.load_bps);
            if rec.load_bps > peak {
                peak = rec.load_bps;
            }
            if rec.is_spike {
                spike_count += 1;
            }
            if rec.is_timeout {
                timeout_count += 1;
            }
            if rec.is_underrun {
                underrun_count += 1;
            }
            sorted.push(rec.load_bps);
        }

        sorted.sort_unstable();
        let p95_idx = percentile_index(count, 95);
        let p99_idx = percentile_index(count, 99);
        let avg_load_bps = (sum / (count as u128)).min(u128::from(u32::MAX)) as u32;
        let spike_rate_bps = ((spike_count as u64) * 10_000 / (count as u64)) as u32;
        let underrun_rate_bps = ((underrun_count as u64) * 10_000 / (count as u64)) as u32;

        WindowStats {
            sample_count: count,
            window_capacity: self.capacity,
            avg_load_bps,
            peak_load_bps: peak,
            p95_load_bps: sorted[p95_idx],
            p99_load_bps: sorted[p99_idx],
            spike_count,
            timeout_count,
            underrun_count,
            spike_rate_bps,
            underrun_rate_bps,
        }
    }
}

fn percentile_index(len: usize, pct: usize) -> usize {
    if len <= 1 {
        return 0;
    }
    let rank = (len.saturating_mul(pct)).div_ceil(100);
    rank.saturating_sub(1).min(len - 1)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackLoadProfile {
    pub track_id: u64,
    pub name: String,
    pub tier: TrackPriorityTier,
    pub estimated_load_bps: u32,
    pub is_armed: bool,
    pub is_solo: bool,
    pub pinned_protected: bool,
    pub user_bypassed: bool,
    pub auto_bypassed_by_guard: bool,
}

impl TrackLoadProfile {
    pub fn new(
        track_id: u64,
        name: String,
        tier: TrackPriorityTier,
        estimated_load_bps: u32,
    ) -> Result<Self, OverloadMuteError> {
        if track_id == 0 {
            return Err(OverloadMuteError::InvalidTrackId { track_id });
        }
        if name.trim().is_empty() {
            return Err(OverloadMuteError::InvalidTrackName { track_id });
        }
        if estimated_load_bps > 10_000 {
            return Err(OverloadMuteError::InvalidTrackLoadBps {
                track_id,
                load_bps: estimated_load_bps,
            });
        }
        Ok(Self {
            track_id,
            name,
            tier,
            estimated_load_bps,
            is_armed: false,
            is_solo: false,
            pinned_protected: false,
            user_bypassed: false,
            auto_bypassed_by_guard: false,
        })
    }

    pub fn is_protected(&self) -> bool {
        self.pinned_protected || self.is_armed || self.is_solo || !self.tier.can_auto_bypass()
    }

    pub fn is_eligible_for_shedding(&self) -> bool {
        !self.is_protected() && !self.user_bypassed && !self.auto_bypassed_by_guard
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadShedPlan {
    pub target_shed_bps: u32,
    pub selected_track_ids: Vec<u64>,
    pub estimated_saved_bps: u32,
    pub protected_skipped_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEvent {
    pub seq: u64,
    pub from_state: ProtectionState,
    pub to_state: ProtectionState,
    pub action: ProtectionAction,
    pub reason: TriggerReason,
    pub observed_load_bps: u32,
    pub affected_tracks: Vec<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepOutcome {
    pub seq: u64,
    pub previous_state: ProtectionState,
    pub current_state: ProtectionState,
    pub action: ProtectionAction,
    pub reason: TriggerReason,
    pub observed_load_bps: u32,
    pub fade_ms: Option<u32>,
    pub bypassed_now: Vec<u64>,
    pub restored_now: Vec<u64>,
    pub cooldown_remaining: u32,
    pub recovery_stable_progress: u32,
    pub window_stats: WindowStats,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuardSnapshot {
    pub state: ProtectionState,
    pub last_seq: Option<u64>,
    pub consecutive_spikes: u32,
    pub consecutive_underruns: u32,
    pub cooldown_remaining: u32,
    pub recovery_stable_count: u32,
    pub total_callbacks: u64,
    pub total_underruns: u64,
    pub total_mute_triggers: u64,
    pub total_shed_events: u64,
    pub auto_bypassed_track_ids: Vec<u64>,
    pub active_estimated_load_bps: u32,
    pub bypassed_estimated_load_bps: u32,
    pub window_stats: WindowStats,
}

#[derive(Debug, Clone)]
pub struct OverloadMuteGuard {
    config: GuardConfig,
    window: SpikeSlidingWindow,
    tracks: BTreeMap<u64, TrackLoadProfile>,
    bypass_stack: Vec<u64>,
    auto_bypassed_set: BTreeSet<u64>,
    audit_log: VecDeque<AuditEvent>,
    state: ProtectionState,
    last_seq: Option<u64>,
    consecutive_spikes: u32,
    consecutive_underruns: u32,
    cooldown_remaining: u32,
    recovery_stable_count: u32,
    total_callbacks: u64,
    total_underruns: u64,
    total_mute_triggers: u64,
    total_shed_events: u64,
}

impl OverloadMuteGuard {
    pub fn new(config: GuardConfig) -> Result<Self, OverloadMuteError> {
        config.thresholds.validate()?;
        let window = SpikeSlidingWindow::new(config.window_size)?;
        Ok(Self {
            window,
            tracks: BTreeMap::new(),
            bypass_stack: Vec::new(),
            auto_bypassed_set: BTreeSet::new(),
            audit_log: VecDeque::with_capacity(config.max_audit_events),
            state: ProtectionState::Normal,
            last_seq: None,
            consecutive_spikes: 0,
            consecutive_underruns: 0,
            cooldown_remaining: 0,
            recovery_stable_count: 0,
            total_callbacks: 0,
            total_underruns: 0,
            total_mute_triggers: 0,
            total_shed_events: 0,
            config,
        })
    }

    pub fn config(&self) -> &GuardConfig {
        &self.config
    }

    pub fn state(&self) -> ProtectionState {
        self.state
    }

    pub fn audit_log(&self) -> Vec<AuditEvent> {
        self.audit_log.iter().cloned().collect()
    }

    pub fn register_track(&mut self, profile: TrackLoadProfile) -> Result<(), OverloadMuteError> {
        if self.tracks.contains_key(&profile.track_id) {
            return Err(OverloadMuteError::DuplicateTrackId {
                track_id: profile.track_id,
            });
        }
        let track_id = profile.track_id;
        if profile.auto_bypassed_by_guard {
            self.auto_bypassed_set.insert(track_id);
            self.bypass_stack.push(track_id);
        }
        self.tracks.insert(track_id, profile);
        Ok(())
    }

    pub fn update_track_flags(
        &mut self,
        track_id: u64,
        is_armed: bool,
        is_solo: bool,
        pinned_protected: bool,
        user_bypassed: bool,
    ) -> Result<(), OverloadMuteError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(OverloadMuteError::TrackNotFound { track_id })?;
        track.is_armed = is_armed;
        track.is_solo = is_solo;
        track.pinned_protected = pinned_protected;
        track.user_bypassed = user_bypassed;
        Ok(())
    }

    pub fn update_track_load(
        &mut self,
        track_id: u64,
        estimated_load_bps: u32,
    ) -> Result<(), OverloadMuteError> {
        if estimated_load_bps > 10_000 {
            return Err(OverloadMuteError::InvalidTrackLoadBps {
                track_id,
                load_bps: estimated_load_bps,
            });
        }
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(OverloadMuteError::TrackNotFound { track_id })?;
        track.estimated_load_bps = estimated_load_bps;
        Ok(())
    }

    pub fn remove_track(&mut self, track_id: u64) -> Result<TrackLoadProfile, OverloadMuteError> {
        let removed = self
            .tracks
            .remove(&track_id)
            .ok_or(OverloadMuteError::TrackNotFound { track_id })?;
        self.auto_bypassed_set.remove(&track_id);
        self.bypass_stack.retain(|id| *id != track_id);
        Ok(removed)
    }

    pub fn track(&self, track_id: u64) -> Option<&TrackLoadProfile> {
        self.tracks.get(&track_id)
    }

    pub fn plan_load_shed(&self, target_shed_bps: u32, max_tracks: usize) -> LoadShedPlan {
        let mut candidates: Vec<&TrackLoadProfile> = Vec::new();
        let mut protected_skipped_count: usize = 0;

        for track in self.tracks.values() {
            if track.auto_bypassed_by_guard || track.user_bypassed {
                continue;
            }
            if track.is_protected() {
                protected_skipped_count += 1;
                continue;
            }
            candidates.push(track);
        }

        candidates.sort_by(|a, b| {
            a.tier
                .bypass_rank()
                .cmp(&b.tier.bypass_rank())
                .then_with(|| b.estimated_load_bps.cmp(&a.estimated_load_bps))
                .then_with(|| a.track_id.cmp(&b.track_id))
        });

        let mut selected_track_ids: Vec<u64> = Vec::new();
        let mut estimated_saved_bps: u32 = 0;

        for track in candidates {
            if selected_track_ids.len() >= max_tracks {
                break;
            }
            if target_shed_bps > 0 && estimated_saved_bps >= target_shed_bps {
                break;
            }
            selected_track_ids.push(track.track_id);
            estimated_saved_bps = estimated_saved_bps.saturating_add(track.estimated_load_bps);
        }

        LoadShedPlan {
            target_shed_bps,
            selected_track_ids,
            estimated_saved_bps,
            protected_skipped_count,
        }
    }

    fn execute_shed_plan(&mut self, target_shed_bps: u32) -> Vec<u64> {
        let max_tracks = self.config.thresholds.max_shed_tracks_per_event;
        let plan = self.plan_load_shed(target_shed_bps, max_tracks);
        let mut bypassed = Vec::with_capacity(plan.selected_track_ids.len());
        for track_id in plan.selected_track_ids {
            if let Some(track) = self.tracks.get_mut(&track_id)
                && !track.auto_bypassed_by_guard
            {
                track.auto_bypassed_by_guard = true;
                self.auto_bypassed_set.insert(track_id);
                self.bypass_stack.push(track_id);
                bypassed.push(track_id);
            }
        }
        if !bypassed.is_empty() {
            self.total_shed_events = self.total_shed_events.saturating_add(1);
        }
        bypassed
    }

    fn restore_tracks_step(&mut self) -> Vec<u64> {
        let count = self.config.thresholds.tracks_restored_per_step;
        let mut restored = Vec::new();
        for _ in 0..count {
            let Some(track_id) = self.bypass_stack.pop() else {
                break;
            };
            self.auto_bypassed_set.remove(&track_id);
            if let Some(track) = self.tracks.get_mut(&track_id) {
                track.auto_bypassed_by_guard = false;
                restored.push(track_id);
            }
        }
        restored
    }

    fn record_audit(
        &mut self,
        seq: u64,
        from_state: ProtectionState,
        to_state: ProtectionState,
        action: ProtectionAction,
        reason: TriggerReason,
        observed_load_bps: u32,
        affected_tracks: Vec<u64>,
    ) {
        if self.audit_log.len() == self.config.max_audit_events {
            self.audit_log.pop_front();
        }
        self.audit_log.push_back(AuditEvent {
            seq,
            from_state,
            to_state,
            action,
            reason,
            observed_load_bps,
            affected_tracks,
        });
    }

    pub fn manual_mute(&mut self, seq: u64) -> Result<StepOutcome, OverloadMuteError> {
        if let Some(prev) = self.last_seq
            && seq <= prev
        {
            return Err(OverloadMuteError::InvalidCallbackOrder {
                previous_seq: prev,
                incoming_seq: seq,
            });
        }
        self.last_seq = Some(seq);
        let prev_state = self.state;
        self.state = ProtectionState::MutedLatched;
        self.cooldown_remaining = 0;
        self.recovery_stable_count = 0;
        self.total_mute_triggers = self.total_mute_triggers.saturating_add(1);
        let fade_ms = self.config.thresholds.fade_out_ms;
        self.record_audit(
            seq,
            prev_state,
            self.state,
            ProtectionAction::LatchMute,
            TriggerReason::ManualMute,
            0,
            Vec::new(),
        );
        Ok(StepOutcome {
            seq,
            previous_state: prev_state,
            current_state: self.state,
            action: ProtectionAction::LatchMute,
            reason: TriggerReason::ManualMute,
            observed_load_bps: 0,
            fade_ms: Some(fade_ms),
            bypassed_now: Vec::new(),
            restored_now: Vec::new(),
            cooldown_remaining: 0,
            recovery_stable_progress: 0,
            window_stats: self.window.stats(),
        })
    }

    pub fn reset_latch(&mut self, seq: u64) -> Result<StepOutcome, OverloadMuteError> {
        if self.state != ProtectionState::MutedLatched {
            return Err(OverloadMuteError::NotLatched);
        }
        if let Some(prev) = self.last_seq
            && seq <= prev
        {
            return Err(OverloadMuteError::InvalidCallbackOrder {
                previous_seq: prev,
                incoming_seq: seq,
            });
        }
        self.last_seq = Some(seq);
        let prev_state = self.state;
        self.consecutive_spikes = 0;
        self.consecutive_underruns = 0;
        self.cooldown_remaining = 0;
        self.recovery_stable_count = 0;
        self.state = if self.bypass_stack.is_empty() {
            ProtectionState::Recovering
        } else {
            ProtectionState::LoadShedding
        };
        let fade_ms = self.config.thresholds.fade_in_ms;
        self.record_audit(
            seq,
            prev_state,
            self.state,
            ProtectionAction::RestoreComplete,
            TriggerReason::ManualReset,
            0,
            Vec::new(),
        );
        Ok(StepOutcome {
            seq,
            previous_state: prev_state,
            current_state: self.state,
            action: ProtectionAction::RestoreComplete,
            reason: TriggerReason::ManualReset,
            observed_load_bps: 0,
            fade_ms: Some(fade_ms),
            bypassed_now: Vec::new(),
            restored_now: Vec::new(),
            cooldown_remaining: 0,
            recovery_stable_progress: 0,
            window_stats: self.window.stats(),
        })
    }

    pub fn ingest_callback(
        &mut self,
        sample: CallbackSample,
    ) -> Result<StepOutcome, OverloadMuteError> {
        if let Some(prev) = self.last_seq
            && sample.seq <= prev
        {
            return Err(OverloadMuteError::InvalidCallbackOrder {
                previous_seq: prev,
                incoming_seq: sample.seq,
            });
        }
        self.last_seq = Some(sample.seq);
        self.total_callbacks = self.total_callbacks.saturating_add(1);

        let load_bps = self.config.budget.load_bps_for_duration(sample.elapsed_us);
        let is_timeout = self.config.budget.is_timeout(sample.elapsed_us);
        let is_underrun = sample.underrun_reported || is_timeout;
        let is_spike = load_bps >= self.config.thresholds.spike_threshold_bps || is_timeout;

        self.window.push(WindowRecord {
            seq: sample.seq,
            elapsed_us: sample.elapsed_us,
            load_bps,
            is_spike,
            is_timeout,
            is_underrun,
        });

        if is_spike {
            self.consecutive_spikes = self.consecutive_spikes.saturating_add(1);
        } else {
            self.consecutive_spikes = 0;
        }

        if is_underrun {
            self.consecutive_underruns = self.consecutive_underruns.saturating_add(1);
            self.total_underruns = self.total_underruns.saturating_add(1);
        } else {
            self.consecutive_underruns = 0;
        }

        let stats = self.window.stats();
        let prev_state = self.state;
        let mut action = ProtectionAction::None;
        let mut reason = TriggerReason::LoadBelowRecovery;
        let mut fade_ms = None;
        let mut bypassed_now = Vec::new();
        let mut restored_now = Vec::new();

        let th = self.config.thresholds.clone();
        let catastrophic = load_bps >= th.catastrophic_load_bps;
        let underrun_trip = self.consecutive_underruns >= th.consecutive_underruns_to_mute;
        let spike_rate_trip = stats.sample_count >= 4
            && stats.spike_rate_bps >= th.window_spike_rate_bps
            && load_bps >= th.warn_load_bps;
        let consecutive_spike_trip = self.consecutive_spikes >= th.consecutive_spikes_to_shed;
        let load_shed_trip = load_bps >= th.shed_load_bps;
        let load_warn_trip = load_bps >= th.warn_load_bps;
        let load_mute_trip = load_bps >= th.mute_load_bps && is_underrun;
        let healthy_for_recovery = load_bps <= th.recover_load_bps && !is_underrun && !is_spike;

        if self.state == ProtectionState::MutedLatched {
            action = ProtectionAction::LatchMute;
            reason = if catastrophic {
                TriggerReason::CatastrophicOverrun
            } else {
                TriggerReason::ConsecutiveUnderrunsExceeded
            };
            self.recovery_stable_count = 0;
            self.cooldown_remaining = 0;
        } else if catastrophic
            || underrun_trip
            || (prev_state != ProtectionState::MutedCooldown
                && load_mute_trip
                && self.consecutive_underruns >= th.consecutive_underruns_to_mute)
        {
            let mute_reason = if catastrophic {
                TriggerReason::CatastrophicOverrun
            } else {
                TriggerReason::ConsecutiveUnderrunsExceeded
            };
            self.recovery_stable_count = 0;
            self.total_mute_triggers = self.total_mute_triggers.saturating_add(1);
            fade_ms = Some(th.fade_out_ms);
            match th.recovery_mode {
                MuteRecoveryMode::LatchUntilManualReset => {
                    self.state = ProtectionState::MutedLatched;
                    self.cooldown_remaining = 0;
                    action = ProtectionAction::LatchMute;
                }
                MuteRecoveryMode::AutoAfterCooldown => {
                    self.state = ProtectionState::MutedCooldown;
                    self.cooldown_remaining = th.cooldown_callbacks;
                    action = ProtectionAction::EnterMuteFadeOut;
                }
            }
            reason = mute_reason;
            let affected = self.execute_shed_plan(load_bps.saturating_sub(th.recover_load_bps));
            bypassed_now = affected;
        } else {
            match self.state {
                ProtectionState::MutedCooldown => {
                    if load_warn_trip || is_spike || is_underrun {
                        self.cooldown_remaining = th.cooldown_callbacks;
                        action = ProtectionAction::HoldMuteCooldown;
                        reason = if is_underrun {
                            TriggerReason::ConsecutiveUnderrunsExceeded
                        } else {
                            TriggerReason::LoadAboveWarning
                        };
                    } else if self.cooldown_remaining > 1 {
                        self.cooldown_remaining -= 1;
                        action = ProtectionAction::HoldMuteCooldown;
                        reason = TriggerReason::LoadBelowRecovery;
                    } else {
                        self.cooldown_remaining = 0;
                        self.recovery_stable_count = 0;
                        self.state = ProtectionState::Recovering;
                        action = ProtectionAction::RestoreTracksStep;
                        reason = TriggerReason::CooldownElapsed;
                        fade_ms = Some(th.fade_in_ms);
                        restored_now = self.restore_tracks_step();
                    }
                }
                ProtectionState::Normal => {
                    if load_shed_trip || consecutive_spike_trip || spike_rate_trip {
                        self.state = ProtectionState::LoadShedding;
                        self.recovery_stable_count = 0;
                        reason = if consecutive_spike_trip {
                            TriggerReason::ConsecutiveSpikesExceeded
                        } else if spike_rate_trip {
                            TriggerReason::SpikeRateExceeded
                        } else {
                            TriggerReason::LoadAboveShedding
                        };
                        bypassed_now =
                            self.execute_shed_plan(load_bps.saturating_sub(th.recover_load_bps));
                        action = ProtectionAction::BypassTracks;
                    } else if load_warn_trip {
                        self.state = ProtectionState::Warning;
                        self.recovery_stable_count = 0;
                        action = ProtectionAction::EmitWarning;
                        reason = TriggerReason::LoadAboveWarning;
                    }
                }
                ProtectionState::Warning => {
                    if load_shed_trip || consecutive_spike_trip || spike_rate_trip {
                        self.state = ProtectionState::LoadShedding;
                        self.recovery_stable_count = 0;
                        reason = if consecutive_spike_trip {
                            TriggerReason::ConsecutiveSpikesExceeded
                        } else if spike_rate_trip {
                            TriggerReason::SpikeRateExceeded
                        } else {
                            TriggerReason::LoadAboveShedding
                        };
                        bypassed_now =
                            self.execute_shed_plan(load_bps.saturating_sub(th.recover_load_bps));
                        action = ProtectionAction::BypassTracks;
                    } else if healthy_for_recovery {
                        self.recovery_stable_count = self.recovery_stable_count.saturating_add(1);
                        if self.recovery_stable_count >= th.recovery_stable_callbacks {
                            self.state = ProtectionState::Normal;
                            self.recovery_stable_count = 0;
                            action = ProtectionAction::RestoreComplete;
                            reason = TriggerReason::RecoveryStabilityReached;
                        } else {
                            reason = TriggerReason::LoadBelowRecovery;
                        }
                    } else {
                        self.recovery_stable_count = 0;
                        action = ProtectionAction::EmitWarning;
                        reason = TriggerReason::LoadAboveWarning;
                    }
                }
                ProtectionState::LoadShedding => {
                    if load_shed_trip || consecutive_spike_trip || spike_rate_trip {
                        self.recovery_stable_count = 0;
                        reason = if consecutive_spike_trip {
                            TriggerReason::ConsecutiveSpikesExceeded
                        } else if spike_rate_trip {
                            TriggerReason::SpikeRateExceeded
                        } else {
                            TriggerReason::LoadAboveShedding
                        };
                        bypassed_now =
                            self.execute_shed_plan(load_bps.saturating_sub(th.recover_load_bps));
                        action = if bypassed_now.is_empty() {
                            ProtectionAction::EmitWarning
                        } else {
                            ProtectionAction::BypassTracks
                        };
                    } else if healthy_for_recovery {
                        self.recovery_stable_count = self.recovery_stable_count.saturating_add(1);
                        if self.recovery_stable_count >= th.recovery_stable_callbacks {
                            self.recovery_stable_count = 0;
                            if self.bypass_stack.is_empty() {
                                self.state = ProtectionState::Normal;
                                action = ProtectionAction::RestoreComplete;
                                reason = TriggerReason::RecoveryStabilityReached;
                            } else {
                                self.state = ProtectionState::Recovering;
                                restored_now = self.restore_tracks_step();
                                action = ProtectionAction::RestoreTracksStep;
                                reason = TriggerReason::RecoveryStabilityReached;
                            }
                        } else {
                            reason = TriggerReason::LoadBelowRecovery;
                        }
                    } else {
                        self.recovery_stable_count = 0;
                        reason = TriggerReason::LoadAboveWarning;
                    }
                }
                ProtectionState::Recovering => {
                    if load_shed_trip || consecutive_spike_trip || spike_rate_trip {
                        self.state = ProtectionState::LoadShedding;
                        self.recovery_stable_count = 0;
                        reason = if consecutive_spike_trip {
                            TriggerReason::ConsecutiveSpikesExceeded
                        } else if spike_rate_trip {
                            TriggerReason::SpikeRateExceeded
                        } else {
                            TriggerReason::LoadAboveShedding
                        };
                        bypassed_now =
                            self.execute_shed_plan(load_bps.saturating_sub(th.recover_load_bps));
                        action = ProtectionAction::BypassTracks;
                    } else if load_warn_trip {
                        self.state = ProtectionState::Warning;
                        self.recovery_stable_count = 0;
                        action = ProtectionAction::EmitWarning;
                        reason = TriggerReason::LoadAboveWarning;
                    } else if healthy_for_recovery {
                        self.recovery_stable_count = self.recovery_stable_count.saturating_add(1);
                        if self.recovery_stable_count >= th.recovery_stable_callbacks {
                            self.recovery_stable_count = 0;
                            if self.bypass_stack.is_empty() {
                                self.state = ProtectionState::Normal;
                                action = ProtectionAction::RestoreComplete;
                                reason = TriggerReason::RecoveryStabilityReached;
                            } else {
                                restored_now = self.restore_tracks_step();
                                action = ProtectionAction::RestoreTracksStep;
                                reason = TriggerReason::RecoveryStabilityReached;
                            }
                        } else {
                            reason = TriggerReason::LoadBelowRecovery;
                        }
                    } else {
                        self.recovery_stable_count = 0;
                        reason = TriggerReason::LoadAboveWarning;
                    }
                }
                ProtectionState::MutedLatched => {}
            }
        }

        if prev_state != self.state || !bypassed_now.is_empty() || !restored_now.is_empty() {
            let mut affected = bypassed_now.clone();
            affected.extend(restored_now.iter().copied());
            self.record_audit(
                sample.seq, prev_state, self.state, action, reason, load_bps, affected,
            );
        }

        Ok(StepOutcome {
            seq: sample.seq,
            previous_state: prev_state,
            current_state: self.state,
            action,
            reason,
            observed_load_bps: load_bps,
            fade_ms,
            bypassed_now,
            restored_now,
            cooldown_remaining: self.cooldown_remaining,
            recovery_stable_progress: self.recovery_stable_count,
            window_stats: stats,
        })
    }

    pub fn snapshot(&self) -> GuardSnapshot {
        let mut active_load: u32 = 0;
        let mut bypassed_load: u32 = 0;
        for track in self.tracks.values() {
            if track.auto_bypassed_by_guard || track.user_bypassed {
                if track.auto_bypassed_by_guard {
                    bypassed_load = bypassed_load.saturating_add(track.estimated_load_bps);
                }
            } else {
                active_load = active_load.saturating_add(track.estimated_load_bps);
            }
        }
        GuardSnapshot {
            state: self.state,
            last_seq: self.last_seq,
            consecutive_spikes: self.consecutive_spikes,
            consecutive_underruns: self.consecutive_underruns,
            cooldown_remaining: self.cooldown_remaining,
            recovery_stable_count: self.recovery_stable_count,
            total_callbacks: self.total_callbacks,
            total_underruns: self.total_underruns,
            total_mute_triggers: self.total_mute_triggers,
            total_shed_events: self.total_shed_events,
            auto_bypassed_track_ids: self.auto_bypassed_set.iter().copied().collect(),
            active_estimated_load_bps: active_load,
            bypassed_estimated_load_bps: bypassed_load,
            window_stats: self.window.stats(),
        }
    }

    pub fn render_status_summary_zh(&self) -> String {
        let snap = self.snapshot();
        format!(
            "状态：{} | 回调总数：{} | 欠载总数：{} | 窗口均值：{} bps | 窗口峰值：{} bps | P95：{} bps | P99：{} bps | 自动旁路音轨数：{} | 冷却剩余：{}",
            snap.state.label_zh(),
            snap.total_callbacks,
            snap.total_underruns,
            snap.window_stats.avg_load_bps,
            snap.window_stats.peak_load_bps,
            snap.window_stats.p95_load_bps,
            snap.window_stats.p99_load_bps,
            snap.auto_bypassed_track_ids.len(),
            snap.cooldown_remaining,
        )
    }
}

#[cfg(test)]
mod tests;
