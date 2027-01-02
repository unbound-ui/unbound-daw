use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_SUPPORTED_VOICES: u32 = 4096;
const FLAG_SUPPORTS_OVERLAPPING_NOTES: u64 = 1;
const KNOWN_VOICE_INFO_FLAGS: u64 = FLAG_SUPPORTS_OVERLAPPING_NOTES;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const EPSILON_LEVEL: f64 = 1e-6;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoiceInfoSpecError {
    InvalidVoiceCount { count: u32, max_allowed: u32 },
    InvalidVoiceCapacity { count: u32, capacity: u32 },
    InvalidFlags { flags: u64, allowed_mask: u64 },
    InvalidParameterBounds { param_id: u32 },
    InvalidModulationDepth { param_id: u32 },
    MonoParamDeclaredPolyMod { param_id: u32 },
    DuplicateParameter { param_id: u32 },
    UnknownParameter { param_id: u32 },
    NonFiniteValue { label: String },
    InvalidRatioRange { label: String },
    InvalidPolicyBudget { label: String },
    VoiceInfoUpdateBlocked { reason: String },
    MonoParamPolyModRejected { param_id: u32 },
    ModulationValueOutOfRange { param_id: u32, amount: i64 },
    ModulationBudgetExceeded { limit: usize },
    VoicePoolExhausted { capacity: u32 },
    OverlappingNoteDisallowed { key: i16 },
    CannotStealPinnedVoice { voice_id: u32 },
    DuplicateVoiceId { voice_id: u32 },
    VoiceNotFound { voice_id: u32 },
    InvalidVoiceStateTransition { from: VoiceState, to: VoiceState },
    StealBudgetExceeded { limit: u32 },
    InvariantViolation { detail: String },
}

impl fmt::Display for VoiceInfoSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidVoiceCount { count, max_allowed } => {
                write!(f, "复音数 {count} 非法，必须位于 1 至 {max_allowed} 之间")
            }
            Self::InvalidVoiceCapacity { count, capacity } => {
                write!(f, "复音容量 {capacity} 不能小于声明的复音数 {count}")
            }
            Self::InvalidFlags {
                flags,
                allowed_mask,
            } => {
                write!(
                    f,
                    "voice-info 标志位 0x{flags:x} 包含未定义位，允许掩码为 0x{allowed_mask:x}"
                )
            }
            Self::InvalidParameterBounds { param_id } => {
                write!(f, "参数 {param_id} 的取值范围或默认值非法")
            }
            Self::InvalidModulationDepth { param_id } => {
                write!(f, "参数 {param_id} 的最大调制深度必须为有限非负数")
            }
            Self::MonoParamDeclaredPolyMod { param_id } => {
                write!(f, "单音全局参数 {param_id} 不允许声明复音调制能力")
            }
            Self::DuplicateParameter { param_id } => {
                write!(f, "参数 {param_id} 重复注册")
            }
            Self::UnknownParameter { param_id } => {
                write!(f, "未找到参数 {param_id} 的调制能力定义")
            }
            Self::NonFiniteValue { label } => {
                write!(f, "字段 {label} 必须为有限数值")
            }
            Self::InvalidRatioRange { label } => {
                write!(f, "阈值比例 {label} 必须满足有效区间约束")
            }
            Self::InvalidPolicyBudget { label } => {
                write!(f, "策略预算参数 {label} 非法")
            }
            Self::VoiceInfoUpdateBlocked { reason } => {
                write!(f, "拒绝更新 voice-info：{reason}")
            }
            Self::MonoParamPolyModRejected { param_id } => {
                write!(f, "单音参数 {param_id} 拒绝接收逐音符复音调制事件")
            }
            Self::ModulationValueOutOfRange { param_id, amount } => {
                write!(f, "参数 {param_id} 的调制量（千分比 {amount}）超出允许深度")
            }
            Self::ModulationBudgetExceeded { limit } => {
                write!(f, "当前音频块调制事件数量超出上限 {limit}")
            }
            Self::VoicePoolExhausted { capacity } => {
                write!(f, "复音池已耗尽（容量 {capacity}），无法分配新声部")
            }
            Self::OverlappingNoteDisallowed { key } => {
                write!(f, "当前扩展未启用重叠音符支持，拒绝音高 {key} 的重叠触发")
            }
            Self::CannotStealPinnedVoice { voice_id } => {
                write!(f, "声部 {voice_id} 已锁定保护，禁止抢占")
            }
            Self::DuplicateVoiceId { voice_id } => {
                write!(f, "声部编号 {voice_id} 已存在")
            }
            Self::VoiceNotFound { voice_id } => {
                write!(f, "未找到活跃声部 {voice_id}")
            }
            Self::InvalidVoiceStateTransition { from, to } => {
                write!(
                    f,
                    "非法的声部状态迁移：从 {} 到 {}",
                    from.label_zh(),
                    to.label_zh()
                )
            }
            Self::StealBudgetExceeded { limit } => {
                write!(f, "当前音频块声部抢占次数超出上限 {limit}")
            }
            Self::InvariantViolation { detail } => {
                write!(f, "复音状态不变量校验失败：{detail}")
            }
        }
    }
}

impl Error for VoiceInfoSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClapVoiceInfoFlag {
    SupportsOverlappingNotes,
}

impl ClapVoiceInfoFlag {
    pub fn bit(self) -> u64 {
        match self {
            Self::SupportsOverlappingNotes => FLAG_SUPPORTS_OVERLAPPING_NOTES,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::SupportsOverlappingNotes => "允许重叠音符",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClapVoiceInfo {
    pub voice_count: u32,
    pub voice_capacity: u32,
    pub flags: u64,
}

impl ClapVoiceInfo {
    pub fn new(
        voice_count: u32,
        voice_capacity: u32,
        flags: u64,
    ) -> Result<Self, VoiceInfoSpecError> {
        let info = Self {
            voice_count,
            voice_capacity,
            flags,
        };
        info.validate()?;
        Ok(info)
    }

    pub fn validate(&self) -> Result<(), VoiceInfoSpecError> {
        if self.voice_count == 0 || self.voice_count > MAX_SUPPORTED_VOICES {
            return Err(VoiceInfoSpecError::InvalidVoiceCount {
                count: self.voice_count,
                max_allowed: MAX_SUPPORTED_VOICES,
            });
        }
        if self.voice_capacity < self.voice_count || self.voice_capacity > MAX_SUPPORTED_VOICES {
            return Err(VoiceInfoSpecError::InvalidVoiceCapacity {
                count: self.voice_count,
                capacity: self.voice_capacity,
            });
        }
        if (self.flags & !KNOWN_VOICE_INFO_FLAGS) != 0 {
            return Err(VoiceInfoSpecError::InvalidFlags {
                flags: self.flags,
                allowed_mask: KNOWN_VOICE_INFO_FLAGS,
            });
        }
        Ok(())
    }

    pub fn supports_overlapping_notes(&self) -> bool {
        (self.flags & FLAG_SUPPORTS_OVERLAPPING_NOTES) != 0
    }

    pub fn is_monophonic(&self) -> bool {
        self.voice_count == 1
    }

    pub fn is_polyphonic(&self) -> bool {
        self.voice_count > 1
    }

    pub fn headroom_voices(&self) -> u32 {
        self.voice_capacity.saturating_sub(self.voice_count)
    }

    pub fn utilization_ratio(&self, active_voices: u32) -> f64 {
        if self.voice_capacity == 0 {
            return 1.0;
        }
        let ratio = f64::from(active_voices) / f64::from(self.voice_capacity);
        ratio.clamp(0.0, 2.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceInfoUpdatePolicy {
    RequireAudioDeactivate,
    AllowHotSwapWhenIdle,
    DynamicResizeWithDegradation,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceInfoUpdateResult {
    pub accepted: ClapVoiceInfo,
    pub requires_reclaim_count: u32,
    pub summary_zh: String,
}

pub fn validate_voice_info_update(
    current: ClapVoiceInfo,
    next: ClapVoiceInfo,
    active_voices: u32,
    audio_active: bool,
    policy: VoiceInfoUpdatePolicy,
) -> Result<VoiceInfoUpdateResult, VoiceInfoSpecError> {
    current.validate()?;
    next.validate()?;
    match policy {
        VoiceInfoUpdatePolicy::RequireAudioDeactivate => {
            if audio_active {
                return Err(VoiceInfoSpecError::VoiceInfoUpdateBlocked {
                    reason: String::from("音频处理处于激活状态，需先停用后再切换声部信息"),
                });
            }
            if active_voices > next.voice_capacity {
                return Err(VoiceInfoSpecError::VoiceInfoUpdateBlocked {
                    reason: String::from("当前活跃声部数超过新容量"),
                });
            }
            Ok(VoiceInfoUpdateResult {
                accepted: next,
                requires_reclaim_count: 0,
                summary_zh: String::from("已在停用状态下安全更新 voice-info"),
            })
        }
        VoiceInfoUpdatePolicy::AllowHotSwapWhenIdle => {
            if active_voices > 0 {
                return Err(VoiceInfoSpecError::VoiceInfoUpdateBlocked {
                    reason: String::from("仍有活跃声部，拒绝热切换声部配置"),
                });
            }
            Ok(VoiceInfoUpdateResult {
                accepted: next,
                requires_reclaim_count: 0,
                summary_zh: String::from("声部池空闲，已完成热切换"),
            })
        }
        VoiceInfoUpdatePolicy::DynamicResizeWithDegradation => {
            let reclaim = active_voices.saturating_sub(next.voice_capacity);
            let summary_zh = if reclaim > 0 {
                format!("已动态调整容量，需回收 {reclaim} 个溢出声部")
            } else {
                String::from("已动态调整容量，无需回收声部")
            };
            Ok(VoiceInfoUpdateResult {
                accepted: next,
                requires_reclaim_count: reclaim,
                summary_zh,
            })
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ModulationDomain {
    MonophonicGlobal,
    PolyphonicPerVoice,
    DualScoped,
}

impl ModulationDomain {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MonophonicGlobal => "单音全局",
            Self::PolyphonicPerVoice => "复音逐声部",
            Self::DualScoped => "双域兼容",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterModCapability {
    pub param_id: u32,
    pub name: String,
    pub domain: ModulationDomain,
    pub min_value: f64,
    pub max_value: f64,
    pub default_value: f64,
    pub max_mod_depth: f64,
    pub supports_poly_mod: bool,
    pub supports_note_expression: bool,
    pub is_stepped: bool,
}

impl ParameterModCapability {
    pub fn validate(&self) -> Result<(), VoiceInfoSpecError> {
        if !self.min_value.is_finite()
            || !self.max_value.is_finite()
            || !self.default_value.is_finite()
        {
            return Err(VoiceInfoSpecError::NonFiniteValue {
                label: format!("参数 {} 的边界或默认值", self.param_id),
            });
        }
        if self.min_value > self.max_value
            || self.default_value < self.min_value
            || self.default_value > self.max_value
        {
            return Err(VoiceInfoSpecError::InvalidParameterBounds {
                param_id: self.param_id,
            });
        }
        if !self.max_mod_depth.is_finite() || self.max_mod_depth < 0.0 {
            return Err(VoiceInfoSpecError::InvalidModulationDepth {
                param_id: self.param_id,
            });
        }
        if self.domain == ModulationDomain::MonophonicGlobal && self.supports_poly_mod {
            return Err(VoiceInfoSpecError::MonoParamDeclaredPolyMod {
                param_id: self.param_id,
            });
        }
        Ok(())
    }

    pub fn permits_poly_modulation(&self) -> bool {
        self.supports_poly_mod && self.domain != ModulationDomain::MonophonicGlobal
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VoiceTarget {
    Global,
    NoteId {
        note_id: u32,
    },
    NoteKey {
        port_index: i16,
        channel: i16,
        key: i16,
    },
    Wildcard,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModulationEvent {
    pub param_id: u32,
    pub target: VoiceTarget,
    pub amount: f64,
    pub offset_frames: u32,
    pub is_poly_offset: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ModulationBoundaryDecision {
    AcceptGlobal { amount: f64 },
    AcceptPerVoice { voice_id: u32, amount: f64 },
    DowngradeToGlobal { amount: f64, reason_zh: String },
    ClampAndAcceptGlobal { clamped_amount: f64 },
    ClampAndAcceptPerVoice { voice_id: u32, clamped_amount: f64 },
    Reject { reason_zh: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModulationBoundaryRule {
    pub reject_poly_on_mono_param: bool,
    pub clamp_out_of_range: bool,
    pub allow_wildcard_downgrade: bool,
    pub max_mod_events_per_block: usize,
}

impl Default for ModulationBoundaryRule {
    fn default() -> Self {
        Self {
            reject_poly_on_mono_param: true,
            clamp_out_of_range: true,
            allow_wildcard_downgrade: true,
            max_mod_events_per_block: 1024,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModulationBoundaryEvaluator {
    rule: ModulationBoundaryRule,
    params: BTreeMap<u32, ParameterModCapability>,
    block_event_count: usize,
}

impl ModulationBoundaryEvaluator {
    pub fn new(rule: ModulationBoundaryRule) -> Result<Self, VoiceInfoSpecError> {
        if rule.max_mod_events_per_block == 0 {
            return Err(VoiceInfoSpecError::InvalidPolicyBudget {
                label: String::from("每块最大调制事件数"),
            });
        }
        Ok(Self {
            rule,
            params: BTreeMap::new(),
            block_event_count: 0,
        })
    }

    pub fn register_parameter(
        &mut self,
        cap: ParameterModCapability,
    ) -> Result<(), VoiceInfoSpecError> {
        cap.validate()?;
        if self.params.contains_key(&cap.param_id) {
            return Err(VoiceInfoSpecError::DuplicateParameter {
                param_id: cap.param_id,
            });
        }
        self.params.insert(cap.param_id, cap);
        Ok(())
    }

    pub fn parameter(&self, param_id: u32) -> Option<&ParameterModCapability> {
        self.params.get(&param_id)
    }

    pub fn reset_block_counter(&mut self) {
        self.block_event_count = 0;
    }

    pub fn evaluate_event(
        &mut self,
        event: &ModulationEvent,
        resolved_voice_id: Option<u32>,
    ) -> Result<ModulationBoundaryDecision, VoiceInfoSpecError> {
        if self.block_event_count >= self.rule.max_mod_events_per_block {
            return Err(VoiceInfoSpecError::ModulationBudgetExceeded {
                limit: self.rule.max_mod_events_per_block,
            });
        }
        if !event.amount.is_finite() {
            return Err(VoiceInfoSpecError::NonFiniteValue {
                label: format!("参数 {} 的调制量", event.param_id),
            });
        }
        let Some(cap) = self.params.get(&event.param_id) else {
            return Err(VoiceInfoSpecError::UnknownParameter {
                param_id: event.param_id,
            });
        };
        self.block_event_count += 1;

        let clamped = event.amount.clamp(-cap.max_mod_depth, cap.max_mod_depth);
        let was_clamped = (clamped - event.amount).abs() > EPSILON_LEVEL;
        if was_clamped && !self.rule.clamp_out_of_range {
            let scaled = (event.amount * 1000.0).round() as i64;
            return Err(VoiceInfoSpecError::ModulationValueOutOfRange {
                param_id: event.param_id,
                amount: scaled,
            });
        }

        let is_targeted_poly = matches!(
            event.target,
            VoiceTarget::NoteId { .. } | VoiceTarget::NoteKey { .. }
        ) || event.is_poly_offset;

        if !cap.permits_poly_modulation() && is_targeted_poly {
            if self.rule.reject_poly_on_mono_param {
                return Err(VoiceInfoSpecError::MonoParamPolyModRejected {
                    param_id: event.param_id,
                });
            }
            return Ok(ModulationBoundaryDecision::DowngradeToGlobal {
                amount: clamped,
                reason_zh: String::from("单音参数自动降级为全局调制"),
            });
        }

        match event.target {
            VoiceTarget::Global => {
                if was_clamped {
                    Ok(ModulationBoundaryDecision::ClampAndAcceptGlobal {
                        clamped_amount: clamped,
                    })
                } else {
                    Ok(ModulationBoundaryDecision::AcceptGlobal { amount: clamped })
                }
            }
            VoiceTarget::Wildcard => {
                if cap.permits_poly_modulation() {
                    if let Some(voice_id) = resolved_voice_id {
                        if was_clamped {
                            Ok(ModulationBoundaryDecision::ClampAndAcceptPerVoice {
                                voice_id,
                                clamped_amount: clamped,
                            })
                        } else {
                            Ok(ModulationBoundaryDecision::AcceptPerVoice {
                                voice_id,
                                amount: clamped,
                            })
                        }
                    } else if self.rule.allow_wildcard_downgrade {
                        Ok(ModulationBoundaryDecision::DowngradeToGlobal {
                            amount: clamped,
                            reason_zh: String::from("未解析到目标声部，通配调制降级为全局"),
                        })
                    } else {
                        Ok(ModulationBoundaryDecision::Reject {
                            reason_zh: String::from("通配调制未匹配活跃声部且禁止降级"),
                        })
                    }
                } else if self.rule.allow_wildcard_downgrade {
                    Ok(ModulationBoundaryDecision::DowngradeToGlobal {
                        amount: clamped,
                        reason_zh: String::from("单音参数通配调制降级为全局"),
                    })
                } else {
                    Ok(ModulationBoundaryDecision::Reject {
                        reason_zh: String::from("单音参数禁止通配调制降级"),
                    })
                }
            }
            VoiceTarget::NoteId { .. } | VoiceTarget::NoteKey { .. } => {
                if let Some(voice_id) = resolved_voice_id {
                    if was_clamped {
                        Ok(ModulationBoundaryDecision::ClampAndAcceptPerVoice {
                            voice_id,
                            clamped_amount: clamped,
                        })
                    } else {
                        Ok(ModulationBoundaryDecision::AcceptPerVoice {
                            voice_id,
                            amount: clamped,
                        })
                    }
                } else {
                    Ok(ModulationBoundaryDecision::Reject {
                        reason_zh: String::from("逐音符调制未命中活跃声部"),
                    })
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VoiceState {
    Idle,
    Attack,
    Sustain,
    Release,
    StealingFadeOut,
    Retired,
}

impl VoiceState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::Attack => "起音",
            Self::Sustain => "保持",
            Self::Release => "释音",
            Self::StealingFadeOut => "抢占淡出",
            Self::Retired => "已回收",
        }
    }

    pub fn can_transition_to(self, next: Self) -> bool {
        match (self, next) {
            (Self::Idle, Self::Attack) => true,
            (
                Self::Attack,
                Self::Sustain | Self::Release | Self::StealingFadeOut | Self::Retired,
            ) => true,
            (Self::Sustain, Self::Release | Self::StealingFadeOut | Self::Retired) => true,
            (Self::Release, Self::StealingFadeOut | Self::Retired | Self::Attack) => true,
            (Self::StealingFadeOut, Self::Retired) => true,
            (Self::Retired, Self::Idle) => true,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VoicePriorityClass {
    Normal,
    SustainedPedal,
    LeadMelodic,
    Pinned,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActiveVoice {
    pub voice_id: u32,
    pub note_id: u32,
    pub port_index: i16,
    pub channel: i16,
    pub key: i16,
    pub velocity: f64,
    pub state: VoiceState,
    pub priority: VoicePriorityClass,
    pub age_samples: u64,
    pub envelope_level: f64,
    pub active_mod_offsets: BTreeMap<u32, f64>,
    pub overlapping_with: BTreeSet<u32>,
}

impl ActiveVoice {
    pub fn transition_to(&mut self, next: VoiceState) -> Result<(), VoiceInfoSpecError> {
        if !self.state.can_transition_to(next) {
            return Err(VoiceInfoSpecError::InvalidVoiceStateTransition {
                from: self.state,
                to: next,
            });
        }
        self.state = next;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverflowDegradationMode {
    RejectNewNote,
    StealOldest,
    StealQuietest,
    StealOldestReleasing,
    StealSameNoteFirst,
    SoftFoldMonoFallback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DegradationLevel {
    Nominal,
    Elevated,
    HighPressure,
    CriticalOverflow,
    EmergencyMonoFold,
}

impl DegradationLevel {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Nominal => "正常",
            Self::Elevated => "负载上升",
            Self::HighPressure => "高压预警",
            Self::CriticalOverflow => "临界溢出",
            Self::EmergencyMonoFold => "紧急单音折叠",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OverflowPolicy {
    pub high_watermark_ratio: f64,
    pub critical_watermark_ratio: f64,
    pub steal_fade_out_samples: u32,
    pub mode: OverflowDegradationMode,
    pub fallback_to_mono_on_critical: bool,
    pub max_stolen_per_block: u32,
}

impl OverflowPolicy {
    pub fn validate(&self) -> Result<(), VoiceInfoSpecError> {
        if !self.high_watermark_ratio.is_finite()
            || !self.critical_watermark_ratio.is_finite()
            || self.high_watermark_ratio <= 0.0
            || self.critical_watermark_ratio > 1.0
            || self.high_watermark_ratio >= self.critical_watermark_ratio
        {
            return Err(VoiceInfoSpecError::InvalidRatioRange {
                label: String::from("高水位与临界水位比例"),
            });
        }
        if self.max_stolen_per_block == 0 {
            return Err(VoiceInfoSpecError::InvalidPolicyBudget {
                label: String::from("每块最大抢占声部数"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DegradationAction {
    AllocatedDirectly {
        voice_id: u32,
    },
    StolenVoice {
        victim_voice_id: u32,
        new_voice_id: u32,
        fade_out_samples: u32,
        reason_zh: String,
    },
    FoldedToMonophonic {
        target_voice_id: u32,
        reason_zh: String,
    },
    RejectedNewNote {
        reason_zh: String,
    },
    DroppedPolyModulation {
        param_id: u32,
        voice_id: u32,
        reason_zh: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DegradationAuditEntry {
    pub seq: u64,
    pub frame_offset: u32,
    pub level: DegradationLevel,
    pub action: DegradationAction,
    pub active_before: u32,
    pub active_after: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VoicePoolCoordinator {
    voice_info: ClapVoiceInfo,
    overflow_policy: OverflowPolicy,
    mod_evaluator: ModulationBoundaryEvaluator,
    active_voices: BTreeMap<u32, ActiveVoice>,
    note_index: BTreeMap<u32, u32>,
    global_mod_values: BTreeMap<u32, f64>,
    audit_log: Vec<DegradationAuditEntry>,
    next_voice_id: u32,
    next_seq: u64,
    stolen_in_block: u32,
}

impl VoicePoolCoordinator {
    pub fn new(
        voice_info: ClapVoiceInfo,
        overflow_policy: OverflowPolicy,
        mod_rule: ModulationBoundaryRule,
    ) -> Result<Self, VoiceInfoSpecError> {
        voice_info.validate()?;
        overflow_policy.validate()?;
        let mod_evaluator = ModulationBoundaryEvaluator::new(mod_rule)?;
        Ok(Self {
            voice_info,
            overflow_policy,
            mod_evaluator,
            active_voices: BTreeMap::new(),
            note_index: BTreeMap::new(),
            global_mod_values: BTreeMap::new(),
            audit_log: Vec::new(),
            next_voice_id: 1,
            next_seq: 1,
            stolen_in_block: 0,
        })
    }

    pub fn voice_info(&self) -> ClapVoiceInfo {
        self.voice_info
    }

    pub fn active_count(&self) -> u32 {
        self.active_voices.len() as u32
    }

    pub fn active_voice(&self, voice_id: u32) -> Option<&ActiveVoice> {
        self.active_voices.get(&voice_id)
    }

    pub fn audit_log(&self) -> &[DegradationAuditEntry] {
        &self.audit_log
    }

    pub fn global_mod_value(&self, param_id: u32) -> Option<f64> {
        self.global_mod_values.get(&param_id).copied()
    }

    pub fn begin_audio_block(&mut self) {
        self.stolen_in_block = 0;
        self.mod_evaluator.reset_block_counter();
    }

    pub fn register_parameter(
        &mut self,
        cap: ParameterModCapability,
    ) -> Result<(), VoiceInfoSpecError> {
        self.mod_evaluator.register_parameter(cap)
    }

    pub fn current_degradation_level(&self) -> DegradationLevel {
        let count = self.active_count();
        if count >= self.voice_info.voice_capacity {
            if self.overflow_policy.fallback_to_mono_on_critical {
                return DegradationLevel::EmergencyMonoFold;
            }
            return DegradationLevel::CriticalOverflow;
        }
        let ratio = self.voice_info.utilization_ratio(count);
        if ratio >= self.overflow_policy.critical_watermark_ratio {
            DegradationLevel::CriticalOverflow
        } else if ratio >= self.overflow_policy.high_watermark_ratio {
            DegradationLevel::HighPressure
        } else if ratio >= self.overflow_policy.high_watermark_ratio * 0.7 {
            DegradationLevel::Elevated
        } else {
            DegradationLevel::Nominal
        }
    }

    pub fn trigger_note_on(
        &mut self,
        note_id: u32,
        port_index: i16,
        channel: i16,
        key: i16,
        velocity: f64,
        priority: VoicePriorityClass,
        frame_offset: u32,
    ) -> Result<DegradationAction, VoiceInfoSpecError> {
        if !velocity.is_finite() || !(0.0..=1.0).contains(&velocity) {
            return Err(VoiceInfoSpecError::InvalidRatioRange {
                label: String::from("音符力度"),
            });
        }
        let active_before = self.active_count();
        let overlapping_ids: BTreeSet<u32> = self
            .active_voices
            .iter()
            .filter(|(_, v)| v.port_index == port_index && v.channel == channel && v.key == key)
            .map(|(id, _)| *id)
            .collect();

        if !overlapping_ids.is_empty() && !self.voice_info.supports_overlapping_notes() {
            if self.overflow_policy.mode != OverflowDegradationMode::StealSameNoteFirst {
                return Err(VoiceInfoSpecError::OverlappingNoteDisallowed { key });
            }
        }

        if self.active_count() < self.voice_info.voice_capacity {
            let voice_id = self.allocate_voice_id()?;
            let mut voice = ActiveVoice {
                voice_id,
                note_id,
                port_index,
                channel,
                key,
                velocity,
                state: VoiceState::Attack,
                priority,
                age_samples: 0,
                envelope_level: velocity.max(0.05),
                active_mod_offsets: BTreeMap::new(),
                overlapping_with: overlapping_ids.clone(),
            };
            if self.voice_info.supports_overlapping_notes() {
                for other_id in &overlapping_ids {
                    if let Some(other) = self.active_voices.get_mut(other_id) {
                        other.overlapping_with.insert(voice_id);
                    }
                }
            } else {
                voice.overlapping_with.clear();
            }
            self.active_voices.insert(voice_id, voice);
            self.note_index.insert(note_id, voice_id);
            let action = DegradationAction::AllocatedDirectly { voice_id };
            self.record_audit(frame_offset, action.clone(), active_before);
            return Ok(action);
        }

        if self.stolen_in_block >= self.overflow_policy.max_stolen_per_block {
            return Err(VoiceInfoSpecError::StealBudgetExceeded {
                limit: self.overflow_policy.max_stolen_per_block,
            });
        }

        match self.overflow_policy.mode {
            OverflowDegradationMode::RejectNewNote => {
                let action = DegradationAction::RejectedNewNote {
                    reason_zh: String::from("策略为拒绝新音符且复音池已满"),
                };
                self.record_audit(frame_offset, action.clone(), active_before);
                Err(VoiceInfoSpecError::VoicePoolExhausted {
                    capacity: self.voice_info.voice_capacity,
                })
            }
            OverflowDegradationMode::SoftFoldMonoFallback => {
                let victim_id = self.select_victim(port_index, channel, key)?;
                let victim = self.active_voices.get_mut(&victim_id).ok_or(
                    VoiceInfoSpecError::VoiceNotFound {
                        voice_id: victim_id,
                    },
                )?;
                if victim.priority == VoicePriorityClass::Pinned {
                    return Err(VoiceInfoSpecError::CannotStealPinnedVoice {
                        voice_id: victim_id,
                    });
                }
                let old_note_id = victim.note_id;
                self.note_index.remove(&old_note_id);
                victim.note_id = note_id;
                victim.port_index = port_index;
                victim.channel = channel;
                victim.key = key;
                victim.velocity = velocity;
                victim.priority = priority;
                victim.state = VoiceState::Attack;
                victim.envelope_level = velocity.max(0.05);
                victim.active_mod_offsets.clear();
                self.note_index.insert(note_id, victim_id);
                self.stolen_in_block += 1;
                let action = DegradationAction::FoldedToMonophonic {
                    target_voice_id: victim_id,
                    reason_zh: String::from("复音临界溢出，已软折叠复用单音主声部"),
                };
                self.record_audit(frame_offset, action.clone(), active_before);
                Ok(action)
            }
            _ => {
                let victim_id = self.select_victim(port_index, channel, key)?;
                let removed = self.remove_voice_internal(victim_id)?;
                if removed.priority == VoicePriorityClass::Pinned {
                    let removed_note_id = removed.note_id;
                    self.active_voices.insert(victim_id, removed);
                    self.note_index.insert(removed_note_id, victim_id);
                    return Err(VoiceInfoSpecError::CannotStealPinnedVoice {
                        voice_id: victim_id,
                    });
                }
                let new_voice_id = self.allocate_voice_id()?;
                let new_voice = ActiveVoice {
                    voice_id: new_voice_id,
                    note_id,
                    port_index,
                    channel,
                    key,
                    velocity,
                    state: VoiceState::Attack,
                    priority,
                    age_samples: 0,
                    envelope_level: velocity.max(0.05),
                    active_mod_offsets: BTreeMap::new(),
                    overlapping_with: BTreeSet::new(),
                };
                self.active_voices.insert(new_voice_id, new_voice);
                self.note_index.insert(note_id, new_voice_id);
                self.stolen_in_block += 1;
                let action = DegradationAction::StolenVoice {
                    victim_voice_id: victim_id,
                    new_voice_id,
                    fade_out_samples: self.overflow_policy.steal_fade_out_samples,
                    reason_zh: String::from("复音溢出，按策略抢占目标声部"),
                };
                self.record_audit(frame_offset, action.clone(), active_before);
                Ok(action)
            }
        }
    }

    pub fn trigger_note_off(&mut self, note_id: u32) -> Result<(), VoiceInfoSpecError> {
        let Some(&voice_id) = self.note_index.get(&note_id) else {
            return Err(VoiceInfoSpecError::VoiceNotFound { voice_id: note_id });
        };
        let voice = self
            .active_voices
            .get_mut(&voice_id)
            .ok_or(VoiceInfoSpecError::VoiceNotFound { voice_id })?;
        if voice.state == VoiceState::Attack || voice.state == VoiceState::Sustain {
            voice.transition_to(VoiceState::Release)?;
        }
        Ok(())
    }

    pub fn retire_voice(&mut self, voice_id: u32) -> Result<(), VoiceInfoSpecError> {
        let _ = self.remove_voice_internal(voice_id)?;
        Ok(())
    }

    pub fn advance_samples(&mut self, samples: u64) {
        for voice in self.active_voices.values_mut() {
            voice.age_samples = voice.age_samples.saturating_add(samples);
            if voice.state == VoiceState::Attack {
                voice.state = VoiceState::Sustain;
            }
            if voice.state == VoiceState::Release {
                voice.envelope_level = (voice.envelope_level * 0.5).max(0.0);
            }
        }
    }

    pub fn apply_modulation(
        &mut self,
        event: &ModulationEvent,
    ) -> Result<ModulationBoundaryDecision, VoiceInfoSpecError> {
        let resolved_voice = self.resolve_voice_target(event.target);
        let decision = self.mod_evaluator.evaluate_event(event, resolved_voice)?;
        match &decision {
            ModulationBoundaryDecision::AcceptGlobal { amount }
            | ModulationBoundaryDecision::DowngradeToGlobal { amount, .. }
            | ModulationBoundaryDecision::ClampAndAcceptGlobal {
                clamped_amount: amount,
            } => {
                self.global_mod_values.insert(event.param_id, *amount);
            }
            ModulationBoundaryDecision::AcceptPerVoice { voice_id, amount }
            | ModulationBoundaryDecision::ClampAndAcceptPerVoice {
                voice_id,
                clamped_amount: amount,
            } => {
                if let Some(voice) = self.active_voices.get_mut(voice_id) {
                    voice.active_mod_offsets.insert(event.param_id, *amount);
                }
            }
            ModulationBoundaryDecision::Reject { .. } => {}
        }
        Ok(decision)
    }

    pub fn apply_voice_info_update(
        &mut self,
        next: ClapVoiceInfo,
        audio_active: bool,
        policy: VoiceInfoUpdatePolicy,
        frame_offset: u32,
    ) -> Result<VoiceInfoUpdateResult, VoiceInfoSpecError> {
        let result = validate_voice_info_update(
            self.voice_info,
            next,
            self.active_count(),
            audio_active,
            policy,
        )?;
        self.voice_info = result.accepted;
        for _ in 0..result.requires_reclaim_count {
            let active_before = self.active_count();
            let victim_id = self.select_victim(-1, -1, -1)?;
            let removed = self.remove_voice_internal(victim_id)?;
            for (param_id, _) in removed.active_mod_offsets {
                let action = DegradationAction::DroppedPolyModulation {
                    param_id,
                    voice_id: victim_id,
                    reason_zh: String::from("容量收缩回收声部，丢弃逐声部调制偏移"),
                };
                self.record_audit(frame_offset, action, active_before);
            }
        }
        Ok(result)
    }

    pub fn verify_invariants(&self) -> Result<(), VoiceInfoSpecError> {
        self.voice_info.validate()?;
        self.overflow_policy.validate()?;
        if self.active_count() > self.voice_info.voice_capacity {
            return Err(VoiceInfoSpecError::InvariantViolation {
                detail: format!(
                    "活跃声部数 {} 超过容量 {}",
                    self.active_count(),
                    self.voice_info.voice_capacity
                ),
            });
        }
        for (&note_id, &voice_id) in &self.note_index {
            let Some(voice) = self.active_voices.get(&voice_id) else {
                return Err(VoiceInfoSpecError::InvariantViolation {
                    detail: format!("音符索引 {note_id} 指向不存在的声部 {voice_id}"),
                });
            };
            if voice.note_id != note_id {
                return Err(VoiceInfoSpecError::InvariantViolation {
                    detail: format!(
                        "声部 {voice_id} 的 note_id ({}) 与索引 ({note_id}) 不一致",
                        voice.note_id
                    ),
                });
            }
        }
        for (&voice_id, voice) in &self.active_voices {
            for &param_id in voice.active_mod_offsets.keys() {
                let Some(cap) = self.mod_evaluator.parameter(param_id) else {
                    return Err(VoiceInfoSpecError::InvariantViolation {
                        detail: format!("声部 {voice_id} 持有未注册参数 {param_id} 的调制偏移"),
                    });
                };
                if !cap.permits_poly_modulation() {
                    return Err(VoiceInfoSpecError::InvariantViolation {
                        detail: format!("声部 {voice_id} 非法持有单音参数 {param_id} 的逐声部调制"),
                    });
                }
            }
            for &other_id in &voice.overlapping_with {
                if !self.active_voices.contains_key(&other_id) {
                    return Err(VoiceInfoSpecError::InvariantViolation {
                        detail: format!("声部 {voice_id} 的重叠集合包含无效声部 {other_id}"),
                    });
                }
            }
        }
        Ok(())
    }

    pub fn deterministic_fingerprint(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        h = fnv_u32(h, self.voice_info.voice_count);
        h = fnv_u32(h, self.voice_info.voice_capacity);
        h = fnv_u64(h, self.voice_info.flags);
        for (&voice_id, voice) in &self.active_voices {
            h = fnv_u32(h, voice_id);
            h = fnv_u32(h, voice.note_id);
            h = fnv_u32(h, voice.key as u32);
            h = fnv_u64(h, voice.age_samples);
            for (&param_id, &val) in &voice.active_mod_offsets {
                h = fnv_u32(h, param_id);
                h = fnv_u64(h, val.to_bits());
            }
        }
        for (&param_id, &val) in &self.global_mod_values {
            h = fnv_u32(h, param_id);
            h = fnv_u64(h, val.to_bits());
        }
        h
    }

    fn allocate_voice_id(&mut self) -> Result<u32, VoiceInfoSpecError> {
        let id = self.next_voice_id;
        if self.active_voices.contains_key(&id) {
            return Err(VoiceInfoSpecError::DuplicateVoiceId { voice_id: id });
        }
        self.next_voice_id = self.next_voice_id.saturating_add(1);
        Ok(id)
    }

    fn remove_voice_internal(&mut self, voice_id: u32) -> Result<ActiveVoice, VoiceInfoSpecError> {
        let removed = self
            .active_voices
            .remove(&voice_id)
            .ok_or(VoiceInfoSpecError::VoiceNotFound { voice_id })?;
        self.note_index.remove(&removed.note_id);
        for other_id in &removed.overlapping_with {
            if let Some(other) = self.active_voices.get_mut(other_id) {
                other.overlapping_with.remove(&voice_id);
            }
        }
        Ok(removed)
    }

    fn resolve_voice_target(&self, target: VoiceTarget) -> Option<u32> {
        match target {
            VoiceTarget::Global => None,
            VoiceTarget::NoteId { note_id } => self.note_index.get(&note_id).copied(),
            VoiceTarget::NoteKey {
                port_index,
                channel,
                key,
            } => self
                .active_voices
                .iter()
                .find(|(_, v)| v.port_index == port_index && v.channel == channel && v.key == key)
                .map(|(id, _)| *id),
            VoiceTarget::Wildcard => self.active_voices.keys().next().copied(),
        }
    }

    fn select_victim(
        &self,
        port_index: i16,
        channel: i16,
        key: i16,
    ) -> Result<u32, VoiceInfoSpecError> {
        if self.overflow_policy.mode == OverflowDegradationMode::StealSameNoteFirst
            && let Some((&id, _)) = self.active_voices.iter().find(|(_, v)| {
                v.priority != VoicePriorityClass::Pinned
                    && v.port_index == port_index
                    && v.channel == channel
                    && v.key == key
            })
        {
            return Ok(id);
        }

        let candidates: Vec<&ActiveVoice> = self
            .active_voices
            .values()
            .filter(|v| v.priority != VoicePriorityClass::Pinned)
            .collect();

        if candidates.is_empty() {
            let pinned_id = self.active_voices.keys().next().copied().ok_or(
                VoiceInfoSpecError::VoicePoolExhausted {
                    capacity: self.voice_info.voice_capacity,
                },
            )?;
            return Err(VoiceInfoSpecError::CannotStealPinnedVoice {
                voice_id: pinned_id,
            });
        }

        let chosen = match self.overflow_policy.mode {
            OverflowDegradationMode::StealQuietest => candidates
                .iter()
                .min_by(|a, b| {
                    a.envelope_level
                        .total_cmp(&b.envelope_level)
                        .then_with(|| b.age_samples.cmp(&a.age_samples))
                        .then_with(|| a.voice_id.cmp(&b.voice_id))
                })
                .copied(),
            OverflowDegradationMode::StealOldestReleasing => candidates
                .iter()
                .min_by(|a, b| {
                    let ra = a.state != VoiceState::Release;
                    let rb = b.state != VoiceState::Release;
                    ra.cmp(&rb)
                        .then_with(|| a.priority.cmp(&b.priority))
                        .then_with(|| b.age_samples.cmp(&a.age_samples))
                        .then_with(|| a.voice_id.cmp(&b.voice_id))
                })
                .copied(),
            OverflowDegradationMode::StealOldest
            | OverflowDegradationMode::StealSameNoteFirst
            | OverflowDegradationMode::SoftFoldMonoFallback
            | OverflowDegradationMode::RejectNewNote => candidates
                .iter()
                .min_by(|a, b| {
                    a.priority
                        .cmp(&b.priority)
                        .then_with(|| b.age_samples.cmp(&a.age_samples))
                        .then_with(|| a.voice_id.cmp(&b.voice_id))
                })
                .copied(),
        };

        chosen
            .map(|v| v.voice_id)
            .ok_or(VoiceInfoSpecError::VoicePoolExhausted {
                capacity: self.voice_info.voice_capacity,
            })
    }

    fn record_audit(&mut self, frame_offset: u32, action: DegradationAction, active_before: u32) {
        let entry = DegradationAuditEntry {
            seq: self.next_seq,
            frame_offset,
            level: self.current_degradation_level(),
            action,
            active_before,
            active_after: self.active_count(),
        };
        self.next_seq = self.next_seq.saturating_add(1);
        self.audit_log.push(entry);
    }
}

fn fnv_u32(mut hash: u64, value: u32) -> u64 {
    for b in value.to_le_bytes() {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv_u64(mut hash: u64, value: u64) -> u64 {
    for b in value.to_le_bytes() {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests;
