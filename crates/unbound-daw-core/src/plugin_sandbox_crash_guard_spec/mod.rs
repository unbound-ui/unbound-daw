#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, VecDeque};
use std::error::Error;
use std::fmt;

const DENORMAL_THRESHOLD: f32 = 1.175_494_35e-38_f32;
const MAX_POLICY_WINDOW_BLOCKS: u64 = 1_048_576;
const MAX_FADE_FRAMES: u32 = 65_536;
const MAX_BLOCK_BUDGET_US: u64 = 1_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SandboxFaultKind {
    NonFiniteOutput,
    DenormalStorm,
    BudgetOverrun,
    PanicTrap,
    MemoryQuotaExceeded,
    InvalidChannelLayout,
    WatchdogTimeout,
}

impl SandboxFaultKind {
    pub fn severity(self) -> u8 {
        match self {
            Self::DenormalStorm => 1,
            Self::BudgetOverrun => 2,
            Self::NonFiniteOutput => 3,
            Self::InvalidChannelLayout => 3,
            Self::WatchdogTimeout => 4,
            Self::MemoryQuotaExceeded => 4,
            Self::PanicTrap => 5,
        }
    }

    pub fn is_critical(self) -> bool {
        self.severity() >= 4
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NonFiniteOutput => "非有限浮点输出",
            Self::DenormalStorm => "次正规数风暴",
            Self::BudgetOverrun => "实时预算超时",
            Self::PanicTrap => "插件异常中断",
            Self::MemoryQuotaExceeded => "内存配额超限",
            Self::InvalidChannelLayout => "声道布局异常",
            Self::WatchdogTimeout => "看门狗心跳超时",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SandboxHealthState {
    Healthy,
    Degraded,
    SafeBypass,
    MutedFallback,
    FaultIsolated,
    Recovering,
}

impl SandboxHealthState {
    pub fn allows_plugin_audio(self) -> bool {
        matches!(self, Self::Healthy | Self::Degraded | Self::Recovering)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Healthy => "健康运行",
            Self::Degraded => "降级观察",
            Self::SafeBypass => "安全旁通",
            Self::MutedFallback => "静音回退",
            Self::FaultIsolated => "故障隔离",
            Self::Recovering => "自动恢复中",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FallbackMode {
    DryBypass,
    HardMute,
    FadeToMute,
    HoldLastSafeGain,
}

impl FallbackMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DryBypass => "干声安全旁通",
            Self::HardMute => "立即静音",
            Self::FadeToMute => "平滑淡出至静音",
            Self::HoldLastSafeGain => "安全增益衰减",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrashGuardPolicy {
    pub max_faults_before_bypass: u32,
    pub max_faults_before_isolate: u32,
    pub fault_window_blocks: u64,
    pub cooldown_blocks: u64,
    pub recovery_probe_blocks: u64,
    pub max_auto_recoveries: u32,
    pub fallback_mode: FallbackMode,
    pub fade_out_frames: u32,
    pub fade_in_frames: u32,
    pub max_denormal_samples_per_block: u32,
    pub max_block_budget_us: u64,
}

impl Default for CrashGuardPolicy {
    fn default() -> Self {
        Self {
            max_faults_before_bypass: 2,
            max_faults_before_isolate: 5,
            fault_window_blocks: 64,
            cooldown_blocks: 256,
            recovery_probe_blocks: 32,
            max_auto_recoveries: 3,
            fallback_mode: FallbackMode::FadeToMute,
            fade_out_frames: 128,
            fade_in_frames: 128,
            max_denormal_samples_per_block: 16,
            max_block_budget_us: 2_000,
        }
    }
}

impl CrashGuardPolicy {
    pub fn validate(&self) -> Result<(), CrashGuardError> {
        if self.max_faults_before_bypass == 0 {
            return Err(CrashGuardError::InvalidPolicyThreshold);
        }
        if self.max_faults_before_isolate < self.max_faults_before_bypass {
            return Err(CrashGuardError::InvalidPolicyThreshold);
        }
        if self.fault_window_blocks == 0 || self.fault_window_blocks > MAX_POLICY_WINDOW_BLOCKS {
            return Err(CrashGuardError::InvalidWindowConfig);
        }
        if self.recovery_probe_blocks == 0 {
            return Err(CrashGuardError::InvalidWindowConfig);
        }
        if self.fade_out_frames > MAX_FADE_FRAMES || self.fade_in_frames > MAX_FADE_FRAMES {
            return Err(CrashGuardError::InvalidFadeFrames);
        }
        if self.max_block_budget_us == 0 || self.max_block_budget_us > MAX_BLOCK_BUDGET_US {
            return Err(CrashGuardError::InvalidBudget);
        }
        Ok(())
    }
}

pub fn default_policy() -> CrashGuardPolicy {
    CrashGuardPolicy::default()
}

pub fn strict_live_policy() -> CrashGuardPolicy {
    CrashGuardPolicy {
        max_faults_before_bypass: 1,
        max_faults_before_isolate: 2,
        fault_window_blocks: 32,
        cooldown_blocks: 512,
        recovery_probe_blocks: 64,
        max_auto_recoveries: 1,
        fallback_mode: FallbackMode::HardMute,
        fade_out_frames: 64,
        fade_in_frames: 128,
        max_denormal_samples_per_block: 4,
        max_block_budget_us: 1_000,
    }
}

pub fn offline_render_policy() -> CrashGuardPolicy {
    CrashGuardPolicy {
        max_faults_before_bypass: 3,
        max_faults_before_isolate: 8,
        fault_window_blocks: 128,
        cooldown_blocks: 64,
        recovery_probe_blocks: 16,
        max_auto_recoveries: 5,
        fallback_mode: FallbackMode::DryBypass,
        fade_out_frames: 256,
        fade_in_frames: 256,
        max_denormal_samples_per_block: 64,
        max_block_budget_us: 20_000,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CrashGuardError {
    InvalidPolicyThreshold,
    InvalidWindowConfig,
    InvalidFadeFrames,
    InvalidBudget,
    EmptyPluginId,
    DuplicatePluginId,
    BufferLengthMismatch,
    AlreadyIsolated,
    AutoRecoveryExhausted,
    CooldownNotElapsed,
    InvalidStateTransition,
}

impl fmt::Display for CrashGuardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidPolicyThreshold => "熔断阈值配置无效：须为正整数且隔离阈值不低于旁通阈值",
            Self::InvalidWindowConfig => "统计窗口或恢复探测块数配置超出允许范围",
            Self::InvalidFadeFrames => "淡入淡出采样帧数超出允许上限",
            Self::InvalidBudget => "实时处理预算微秒上限配置无效",
            Self::EmptyPluginId => "插件标识符不能为空或仅包含空白字符",
            Self::DuplicatePluginId => "插件标识符已存在，不能重复注册",
            Self::BufferLengthMismatch => "干声与湿声缓冲区长度不一致",
            Self::AlreadyIsolated => "插件已处于故障隔离状态，无法继续执行自动操作",
            Self::AutoRecoveryExhausted => "自动恢复次数已达上限，请手动重置沙箱",
            Self::CooldownNotElapsed => "冷却观察期尚未结束，暂不允许启动恢复探测",
            Self::InvalidStateTransition => "当前沙箱状态不支持请求的恢复或切换操作",
        };
        f.write_str(message)
    }
}

impl Error for CrashGuardError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FaultEvent {
    pub block_index: u64,
    pub kind: SandboxFaultKind,
    pub detail_count: u32,
    pub elapsed_us: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AudioSanitizeReport {
    pub total_samples: usize,
    pub non_finite_replaced: usize,
    pub denormal_flushed: usize,
    pub fallback_applied: Option<FallbackMode>,
    pub triggered_fault: Option<SandboxFaultKind>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GuardTransition {
    pub from: SandboxHealthState,
    pub to: SandboxHealthState,
    pub block_index: u64,
    pub fallback: Option<FallbackMode>,
    pub gain_ramp_frames: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuardTelemetrySnapshot {
    pub plugin_id: String,
    pub state: SandboxHealthState,
    pub total_faults: u64,
    pub recent_fault_count: usize,
    pub auto_recovery_attempts: u32,
    pub cooldown_remaining: u64,
    pub probe_remaining: u64,
    pub last_fallback: Option<FallbackMode>,
    pub fault_breakdown: BTreeMap<SandboxFaultKind, u64>,
}

pub fn sanitize_sample(sample: f32) -> (f32, bool, bool) {
    if !sample.is_finite() {
        return (0.0_f32, true, false);
    }
    if sample != 0.0_f32 && sample.abs() < DENORMAL_THRESHOLD {
        return (0.0_f32, false, true);
    }
    (sample, false, false)
}

pub fn compute_fade_gain(frame_index: u32, total_frames: u32, fade_in: bool) -> f32 {
    if total_frames == 0 {
        return if fade_in { 1.0_f32 } else { 0.0_f32 };
    }
    let clamped = frame_index.min(total_frames) as f32 / total_frames as f32;
    if fade_in { clamped } else { 1.0_f32 - clamped }
}

#[derive(Clone, Debug)]
pub struct PluginCrashGuard {
    plugin_id: String,
    policy: CrashGuardPolicy,
    state: SandboxHealthState,
    recent_fault_blocks: VecDeque<u64>,
    fault_counts: BTreeMap<SandboxFaultKind, u64>,
    total_faults: u64,
    cooldown_remaining: u64,
    probe_remaining: u64,
    auto_recovery_attempts: u32,
    last_fallback: Option<FallbackMode>,
    last_transition: Option<GuardTransition>,
}

impl PluginCrashGuard {
    pub fn new(
        plugin_id: impl Into<String>,
        policy: CrashGuardPolicy,
    ) -> Result<Self, CrashGuardError> {
        let id = plugin_id.into();
        if id.trim().is_empty() {
            return Err(CrashGuardError::EmptyPluginId);
        }
        policy.validate()?;
        Ok(Self {
            plugin_id: id,
            policy,
            state: SandboxHealthState::Healthy,
            recent_fault_blocks: VecDeque::new(),
            fault_counts: BTreeMap::new(),
            total_faults: 0,
            cooldown_remaining: 0,
            probe_remaining: 0,
            auto_recovery_attempts: 0,
            last_fallback: None,
            last_transition: None,
        })
    }

    pub fn plugin_id(&self) -> &str {
        &self.plugin_id
    }

    pub fn policy(&self) -> &CrashGuardPolicy {
        &self.policy
    }

    pub fn state(&self) -> SandboxHealthState {
        self.state
    }

    pub fn total_faults(&self) -> u64 {
        self.total_faults
    }

    pub fn recent_fault_count(&self) -> usize {
        self.recent_fault_blocks.len()
    }

    pub fn auto_recovery_attempts(&self) -> u32 {
        self.auto_recovery_attempts
    }

    pub fn cooldown_remaining(&self) -> u64 {
        self.cooldown_remaining
    }

    pub fn probe_remaining(&self) -> u64 {
        self.probe_remaining
    }

    pub fn fault_count_of(&self, kind: SandboxFaultKind) -> u64 {
        self.fault_counts.get(&kind).copied().unwrap_or(0)
    }

    pub fn last_transition(&self) -> Option<GuardTransition> {
        self.last_transition
    }

    fn prune_window(&mut self, current_block: u64) {
        while let Some(&front) = self.recent_fault_blocks.front() {
            if current_block.saturating_sub(front) >= self.policy.fault_window_blocks {
                self.recent_fault_blocks.pop_front();
            } else {
                break;
            }
        }
    }

    fn apply_transition(
        &mut self,
        to: SandboxHealthState,
        block_index: u64,
        fallback: Option<FallbackMode>,
        gain_ramp_frames: u32,
    ) -> GuardTransition {
        let transition = GuardTransition {
            from: self.state,
            to,
            block_index,
            fallback,
            gain_ramp_frames,
        };
        self.state = to;
        if let Some(mode) = fallback {
            self.last_fallback = Some(mode);
        }
        self.last_transition = Some(transition);
        transition
    }

    pub fn record_fault(&mut self, event: FaultEvent) -> Result<GuardTransition, CrashGuardError> {
        self.prune_window(event.block_index);
        self.recent_fault_blocks.push_back(event.block_index);
        self.total_faults = self.total_faults.saturating_add(1);
        let counter = self.fault_counts.entry(event.kind).or_insert(0);
        *counter = counter.saturating_add(1);

        let window_count = self.recent_fault_blocks.len() as u32;
        let should_isolate = self.state == SandboxHealthState::FaultIsolated
            || window_count >= self.policy.max_faults_before_isolate
            || (event.kind.is_critical() && self.state == SandboxHealthState::Recovering);

        if should_isolate {
            self.cooldown_remaining = self.policy.cooldown_blocks;
            self.probe_remaining = 0;
            let mode = match self.policy.fallback_mode {
                FallbackMode::DryBypass => FallbackMode::HardMute,
                other => other,
            };
            return Ok(self.apply_transition(
                SandboxHealthState::FaultIsolated,
                event.block_index,
                Some(mode),
                self.policy.fade_out_frames,
            ));
        }

        if self.state == SandboxHealthState::Recovering
            || window_count >= self.policy.max_faults_before_bypass
            || event.kind.is_critical()
        {
            self.cooldown_remaining = self.policy.cooldown_blocks;
            self.probe_remaining = 0;
            let (target_state, mode) = match self.policy.fallback_mode {
                FallbackMode::DryBypass => {
                    (SandboxHealthState::SafeBypass, FallbackMode::DryBypass)
                }
                other => (SandboxHealthState::MutedFallback, other),
            };
            return Ok(self.apply_transition(
                target_state,
                event.block_index,
                Some(mode),
                self.policy.fade_out_frames,
            ));
        }

        Ok(self.apply_transition(SandboxHealthState::Degraded, event.block_index, None, 0))
    }

    pub fn record_clean_block(&mut self, block_index: u64) -> Option<GuardTransition> {
        self.prune_window(block_index);
        match self.state {
            SandboxHealthState::Healthy => None,
            SandboxHealthState::Degraded => {
                if self.recent_fault_blocks.is_empty() {
                    Some(self.apply_transition(
                        SandboxHealthState::Healthy,
                        block_index,
                        None,
                        self.policy.fade_in_frames,
                    ))
                } else {
                    None
                }
            }
            SandboxHealthState::SafeBypass | SandboxHealthState::MutedFallback => {
                if self.cooldown_remaining > 0 {
                    self.cooldown_remaining -= 1;
                }
                None
            }
            SandboxHealthState::FaultIsolated => {
                if self.cooldown_remaining > 0 {
                    self.cooldown_remaining -= 1;
                }
                None
            }
            SandboxHealthState::Recovering => {
                if self.probe_remaining > 1 {
                    self.probe_remaining -= 1;
                    None
                } else {
                    self.probe_remaining = 0;
                    Some(self.apply_transition(
                        SandboxHealthState::Healthy,
                        block_index,
                        None,
                        self.policy.fade_in_frames,
                    ))
                }
            }
        }
    }

    pub fn request_auto_recovery(
        &mut self,
        block_index: u64,
    ) -> Result<GuardTransition, CrashGuardError> {
        if self.state == SandboxHealthState::FaultIsolated {
            return Err(CrashGuardError::AlreadyIsolated);
        }
        if !matches!(
            self.state,
            SandboxHealthState::SafeBypass | SandboxHealthState::MutedFallback
        ) {
            return Err(CrashGuardError::InvalidStateTransition);
        }
        if self.cooldown_remaining > 0 {
            return Err(CrashGuardError::CooldownNotElapsed);
        }
        if self.auto_recovery_attempts >= self.policy.max_auto_recoveries {
            return Err(CrashGuardError::AutoRecoveryExhausted);
        }
        self.auto_recovery_attempts = self.auto_recovery_attempts.saturating_add(1);
        self.probe_remaining = self.policy.recovery_probe_blocks;
        Ok(self.apply_transition(
            SandboxHealthState::Recovering,
            block_index,
            None,
            self.policy.fade_in_frames,
        ))
    }

    pub fn force_manual_reset(&mut self, block_index: u64) -> GuardTransition {
        self.recent_fault_blocks.clear();
        self.cooldown_remaining = 0;
        self.probe_remaining = 0;
        self.auto_recovery_attempts = 0;
        self.last_fallback = None;
        self.apply_transition(
            SandboxHealthState::Healthy,
            block_index,
            None,
            self.policy.fade_in_frames,
        )
    }

    fn apply_fallback_buffer(&self, dry: &[f32], wet: &mut [f32], mode: FallbackMode) {
        let len = wet.len();
        match mode {
            FallbackMode::DryBypass => {
                wet.copy_from_slice(dry);
            }
            FallbackMode::HardMute => {
                wet.fill(0.0_f32);
            }
            FallbackMode::FadeToMute => {
                let ramp = self.policy.fade_out_frames.max(1);
                for (idx, sample) in wet.iter_mut().enumerate() {
                    let gain = compute_fade_gain(idx as u32, ramp, false);
                    *sample *= gain;
                }
                if len > ramp as usize {
                    wet[ramp as usize..].fill(0.0_f32);
                }
            }
            FallbackMode::HoldLastSafeGain => {
                for sample in wet.iter_mut() {
                    *sample *= 0.25_f32;
                }
            }
        }
    }

    pub fn sanitize_and_apply_fallback(
        &mut self,
        dry: &[f32],
        wet: &mut [f32],
        block_index: u64,
        elapsed_us: u64,
    ) -> Result<AudioSanitizeReport, CrashGuardError> {
        if dry.len() != wet.len() {
            return Err(CrashGuardError::BufferLengthMismatch);
        }

        if !self.state.allows_plugin_audio() {
            let mode = match self.state {
                SandboxHealthState::SafeBypass => FallbackMode::DryBypass,
                SandboxHealthState::FaultIsolated => match self.policy.fallback_mode {
                    FallbackMode::DryBypass => FallbackMode::HardMute,
                    other => other,
                },
                _ => self.policy.fallback_mode,
            };
            self.apply_fallback_buffer(dry, wet, mode);
            return Ok(AudioSanitizeReport {
                total_samples: wet.len(),
                non_finite_replaced: 0,
                denormal_flushed: 0,
                fallback_applied: Some(mode),
                triggered_fault: None,
            });
        }

        let mut non_finite_replaced = 0_usize;
        let mut denormal_flushed = 0_usize;
        for sample in wet.iter_mut() {
            let (cleaned, was_non_finite, was_denormal) = sanitize_sample(*sample);
            *sample = cleaned;
            if was_non_finite {
                non_finite_replaced += 1;
            }
            if was_denormal {
                denormal_flushed += 1;
            }
        }

        let triggered_fault = if non_finite_replaced > 0 {
            Some(SandboxFaultKind::NonFiniteOutput)
        } else if elapsed_us > self.policy.max_block_budget_us {
            Some(SandboxFaultKind::BudgetOverrun)
        } else if denormal_flushed as u32 > self.policy.max_denormal_samples_per_block {
            Some(SandboxFaultKind::DenormalStorm)
        } else {
            None
        };

        let mut fallback_applied = None;
        if let Some(kind) = triggered_fault {
            let detail_count = if kind == SandboxFaultKind::NonFiniteOutput {
                non_finite_replaced as u32
            } else if kind == SandboxFaultKind::DenormalStorm {
                denormal_flushed as u32
            } else {
                0
            };
            let transition = self.record_fault(FaultEvent {
                block_index,
                kind,
                detail_count,
                elapsed_us,
            })?;
            if let Some(mode) = transition.fallback {
                self.apply_fallback_buffer(dry, wet, mode);
                fallback_applied = Some(mode);
            }
        } else {
            let _ = self.record_clean_block(block_index);
        }

        Ok(AudioSanitizeReport {
            total_samples: wet.len(),
            non_finite_replaced,
            denormal_flushed,
            fallback_applied,
            triggered_fault,
        })
    }

    pub fn snapshot(&self) -> GuardTelemetrySnapshot {
        GuardTelemetrySnapshot {
            plugin_id: self.plugin_id.clone(),
            state: self.state,
            total_faults: self.total_faults,
            recent_fault_count: self.recent_fault_blocks.len(),
            auto_recovery_attempts: self.auto_recovery_attempts,
            cooldown_remaining: self.cooldown_remaining,
            probe_remaining: self.probe_remaining,
            last_fallback: self.last_fallback,
            fault_breakdown: self.fault_counts.clone(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct SandboxCrashGuardRegistry {
    guards: BTreeMap<String, PluginCrashGuard>,
}

impl SandboxCrashGuardRegistry {
    pub fn new() -> Self {
        Self {
            guards: BTreeMap::new(),
        }
    }

    pub fn register(
        &mut self,
        plugin_id: impl Into<String>,
        policy: CrashGuardPolicy,
    ) -> Result<(), CrashGuardError> {
        let id = plugin_id.into();
        if id.trim().is_empty() {
            return Err(CrashGuardError::EmptyPluginId);
        }
        if self.guards.contains_key(&id) {
            return Err(CrashGuardError::DuplicatePluginId);
        }
        let guard = PluginCrashGuard::new(id.clone(), policy)?;
        self.guards.insert(id, guard);
        Ok(())
    }

    pub fn get(&self, plugin_id: &str) -> Option<&PluginCrashGuard> {
        self.guards.get(plugin_id)
    }

    pub fn get_mut(&mut self, plugin_id: &str) -> Option<&mut PluginCrashGuard> {
        self.guards.get_mut(plugin_id)
    }

    pub fn remove(&mut self, plugin_id: &str) -> Option<PluginCrashGuard> {
        self.guards.remove(plugin_id)
    }

    pub fn len(&self) -> usize {
        self.guards.len()
    }

    pub fn is_empty(&self) -> bool {
        self.guards.is_empty()
    }

    pub fn isolated_plugins(&self) -> Vec<String> {
        self.guards
            .iter()
            .filter(|(_, guard)| guard.state() == SandboxHealthState::FaultIsolated)
            .map(|(id, _)| id.clone())
            .collect()
    }

    pub fn snapshots(&self) -> Vec<GuardTelemetrySnapshot> {
        self.guards
            .values()
            .map(PluginCrashGuard::snapshot)
            .collect()
    }

    pub fn reset_all(&mut self, block_index: u64) -> usize {
        let mut count = 0_usize;
        for guard in self.guards.values_mut() {
            let _ = guard.force_manual_reset(block_index);
            count += 1;
        }
        count
    }
}
