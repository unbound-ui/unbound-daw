use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ExecutionContext {
    RealtimePlayback,
    OfflineRender,
}

impl ExecutionContext {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::RealtimePlayback => "实时回放",
            Self::OfflineRender => "离线渲染",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum QualityTier {
    Draft,
    Balanced,
    Studio,
    Mastering,
}

impl QualityTier {
    pub fn rank(self) -> u8 {
        match self {
            Self::Draft => 0,
            Self::Balanced => 1,
            Self::Studio => 2,
            Self::Mastering => 3,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Draft => "草稿档位",
            Self::Balanced => "均衡档位",
            Self::Studio => "录音室档位",
            Self::Mastering => "母带级档位",
        }
    }

    pub fn all_descending() -> [Self; 4] {
        [Self::Mastering, Self::Studio, Self::Balanced, Self::Draft]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MaterialProfile {
    MonophonicVocal,
    PolyphonicMix,
    PercussiveTransient,
    BassLowEnd,
    AmbientTexture,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AlgorithmFamily {
    TimeDomainWsola,
    PhaseVocoder,
    HarmonicPercussiveSplit,
    SpectralFormant,
    GranularTransient,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CapabilityFlag {
    FormantPreservation,
    TransientPreservation,
    PhaseCoherentStereo,
    MultiChannelLinked,
    ZeroLatencyMonitor,
    SubSemitoneMicrotuning,
    AutomationRateStretch,
    OfflineLookaheadLinearPhase,
}

impl CapabilityFlag {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FormantPreservation => "共振峰保持",
            Self::TransientPreservation => "瞬态保持",
            Self::PhaseCoherentStereo => "立体声相位一致",
            Self::MultiChannelLinked => "多通道联动",
            Self::ZeroLatencyMonitor => "零延迟监听",
            Self::SubSemitoneMicrotuning => "音分级微调",
            Self::AutomationRateStretch => "自动化速率拉伸",
            Self::OfflineLookaheadLinearPhase => "离线前瞻线性相位",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NegotiationPolicy {
    Strict,
    PreferQuality,
    PreferLowLatency,
    GracefulFallback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Rejection,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NegotiationDiagnostic {
    pub engine_id: String,
    pub severity: DiagnosticSeverity,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QualityTierProfile {
    pub tier: QualityTier,
    pub supported_contexts: BTreeSet<ExecutionContext>,
    pub lookahead_samples: u32,
    pub latency_samples: u32,
    pub cpu_cost_permille: u16,
    pub memory_kib: u32,
    pub min_stretch_ratio_ppm: u32,
    pub max_stretch_ratio_ppm: u32,
    pub min_pitch_cents: i32,
    pub max_pitch_cents: i32,
    pub capabilities: BTreeSet<CapabilityFlag>,
    pub fidelity_score: u16,
}

impl QualityTierProfile {
    pub fn supports_ratio_and_pitch(&self, stretch_ratio_ppm: u32, pitch_cents: i32) -> bool {
        stretch_ratio_ppm >= self.min_stretch_ratio_ppm
            && stretch_ratio_ppm <= self.max_stretch_ratio_ppm
            && pitch_cents >= self.min_pitch_cents
            && pitch_cents <= self.max_pitch_cents
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineDescriptor {
    pub engine_id: String,
    pub display_name: String,
    pub version: (u16, u16, u16),
    pub family: AlgorithmFamily,
    pub supported_sample_rates_hz: BTreeSet<u32>,
    pub max_channels: u16,
    pub preferred_materials: BTreeSet<MaterialProfile>,
    pub tier_profiles: BTreeMap<QualityTier, QualityTierProfile>,
    pub realtime_default_tier: QualityTier,
    pub offline_default_tier: QualityTier,
    pub priority_weight: u16,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipNegotiationRequest {
    pub clip_id: String,
    pub context: ExecutionContext,
    pub material: MaterialProfile,
    pub sample_rate_hz: u32,
    pub channel_count: u16,
    pub stretch_ratio_ppm: u32,
    pub pitch_shift_cents: i32,
    pub requested_tier: QualityTier,
    pub preferred_engine_id: Option<String>,
    pub required_capabilities: BTreeSet<CapabilityFlag>,
    pub preferred_capabilities: BTreeSet<CapabilityFlag>,
    pub max_latency_samples: Option<u32>,
    pub max_cpu_cost_permille: Option<u16>,
    pub policy: NegotiationPolicy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NegotiationDecision {
    pub selected_engine_id: String,
    pub selected_tier: QualityTier,
    pub context: ExecutionContext,
    pub effective_latency_samples: u32,
    pub effective_lookahead_samples: u32,
    pub effective_cpu_cost_permille: u16,
    pub matched_capabilities: BTreeSet<CapabilityFlag>,
    pub missing_preferred_capabilities: BTreeSet<CapabilityFlag>,
    pub downgraded_from_tier: Option<QualityTier>,
    pub fallback_from_engine_id: Option<String>,
    pub score: i64,
    pub diagnostics: Vec<NegotiationDiagnostic>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TierSwitchTrigger {
    ManualOverride,
    TransportBounceToOffline,
    ReturnToRealtimePlayback,
    CpuPressureThrottle,
    SampleRateReconfigure,
}

impl TierSwitchTrigger {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ManualOverride => "手动切换质量档位",
            Self::TransportBounceToOffline => "离线并轨自动升档",
            Self::ReturnToRealtimePlayback => "恢复实时回放档位",
            Self::CpuPressureThrottle => "实时负载保护降档",
            Self::SampleRateReconfigure => "采样率重配置切换",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TierSwitchTransition {
    pub clip_id: String,
    pub from_context: ExecutionContext,
    pub to_context: ExecutionContext,
    pub from_engine_id: String,
    pub to_engine_id: String,
    pub from_tier: QualityTier,
    pub to_tier: QualityTier,
    pub latency_delta_samples: i64,
    pub requires_buffer_flush: bool,
    pub requires_pdc_recompute: bool,
    pub trigger: TierSwitchTrigger,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipEngineBinding {
    pub clip_id: String,
    pub realtime_engine_id: String,
    pub realtime_tier: QualityTier,
    pub realtime_latency_samples: u32,
    pub offline_engine_id: String,
    pub offline_tier: QualityTier,
    pub offline_latency_samples: u32,
    pub active_context: ExecutionContext,
    pub active_engine_id: String,
    pub active_tier: QualityTier,
    pub active_latency_samples: u32,
    pub switch_count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistryError {
    EmptyEngineId,
    EmptyDisplayName,
    DuplicateEngineId(String),
    EngineNotFound(String),
    InvalidChannelLimit(u16),
    EmptySampleRates,
    EmptyTierProfiles,
    InvalidDefaultTier {
        context: ExecutionContext,
        tier: QualityTier,
    },
    InvalidTierProfile {
        tier: QualityTier,
        reason_zh: String,
    },
    InvalidRequest {
        reason_zh: String,
    },
    NoEligibleEngine {
        clip_id: String,
        diagnostics: Vec<NegotiationDiagnostic>,
    },
    ClipBindingNotFound(String),
}

impl fmt::Display for RegistryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyEngineId => write!(f, "引擎标识不能为空"),
            Self::EmptyDisplayName => write!(f, "引擎显示名称不能为空"),
            Self::DuplicateEngineId(id) => write!(f, "引擎标识已存在：{}", id),
            Self::EngineNotFound(id) => write!(f, "未找到指定引擎：{}", id),
            Self::InvalidChannelLimit(ch) => {
                write!(f, "引擎最大通道数无效：{}，必须大于 0", ch)
            }
            Self::EmptySampleRates => write!(f, "引擎必须至少声明一个支持的采样率"),
            Self::EmptyTierProfiles => write!(f, "引擎必须至少配置一个质量档位档案"),
            Self::InvalidDefaultTier { context, tier } => write!(
                f,
                "{}默认质量档位无效：{}未在档位档案中配置或不支持该上下文",
                context.label_zh(),
                tier.label_zh()
            ),
            Self::InvalidTierProfile { tier, reason_zh } => {
                write!(f, "{}配置无效：{}", tier.label_zh(), reason_zh)
            }
            Self::InvalidRequest { reason_zh } => write!(f, "能力协商请求无效：{}", reason_zh),
            Self::NoEligibleEngine {
                clip_id,
                diagnostics,
            } => write!(
                f,
                "音频片段 {} 未协商到可用引擎（共 {} 条诊断记录）",
                clip_id,
                diagnostics.len()
            ),
            Self::ClipBindingNotFound(clip_id) => {
                write!(f, "未找到音频片段的引擎绑定记录：{}", clip_id)
            }
        }
    }
}

impl Error for RegistryError {}

#[derive(Debug, Clone)]
struct CandidateEvaluation {
    engine_id: String,
    tier: QualityTier,
    profile: QualityTierProfile,
    matched_capabilities: BTreeSet<CapabilityFlag>,
    missing_preferred_capabilities: BTreeSet<CapabilityFlag>,
    downgraded_from_tier: Option<QualityTier>,
    fallback_from_engine_id: Option<String>,
    score: i64,
}

#[derive(Debug, Clone, Default)]
pub struct PitchStretchEngineRegistry {
    engines: BTreeMap<String, EngineDescriptor>,
    bindings: BTreeMap<String, ClipEngineBinding>,
}

impl PitchStretchEngineRegistry {
    pub fn new() -> Self {
        Self {
            engines: BTreeMap::new(),
            bindings: BTreeMap::new(),
        }
    }

    pub fn with_builtin_engines() -> Result<Self, RegistryError> {
        let mut registry = Self::new();
        for descriptor in builtin_engine_descriptors() {
            registry.register_engine(descriptor)?;
        }
        Ok(registry)
    }

    pub fn register_engine(&mut self, descriptor: EngineDescriptor) -> Result<(), RegistryError> {
        validate_engine_descriptor(&descriptor)?;
        if self.engines.contains_key(&descriptor.engine_id) {
            return Err(RegistryError::DuplicateEngineId(descriptor.engine_id));
        }
        self.engines
            .insert(descriptor.engine_id.clone(), descriptor);
        Ok(())
    }

    pub fn unregister_engine(
        &mut self,
        engine_id: &str,
    ) -> Result<EngineDescriptor, RegistryError> {
        self.engines
            .remove(engine_id)
            .ok_or_else(|| RegistryError::EngineNotFound(engine_id.to_string()))
    }

    pub fn set_engine_enabled(
        &mut self,
        engine_id: &str,
        enabled: bool,
    ) -> Result<(), RegistryError> {
        let engine = self
            .engines
            .get_mut(engine_id)
            .ok_or_else(|| RegistryError::EngineNotFound(engine_id.to_string()))?;
        engine.enabled = enabled;
        Ok(())
    }

    pub fn get_engine(&self, engine_id: &str) -> Option<&EngineDescriptor> {
        self.engines.get(engine_id)
    }

    pub fn list_engines(&self) -> Vec<&EngineDescriptor> {
        self.engines.values().collect()
    }

    pub fn capability_matrix(
        &self,
    ) -> BTreeMap<String, BTreeMap<QualityTier, BTreeSet<CapabilityFlag>>> {
        let mut matrix = BTreeMap::new();
        for (engine_id, descriptor) in &self.engines {
            let mut per_tier = BTreeMap::new();
            for (tier, profile) in &descriptor.tier_profiles {
                per_tier.insert(*tier, profile.capabilities.clone());
            }
            matrix.insert(engine_id.clone(), per_tier);
        }
        matrix
    }

    pub fn negotiate(
        &self,
        request: &ClipNegotiationRequest,
    ) -> Result<NegotiationDecision, RegistryError> {
        validate_negotiation_request(request)?;

        let mut diagnostics = Vec::new();
        let mut candidates = Vec::new();

        for descriptor in self.engines.values() {
            if !descriptor.enabled {
                diagnostics.push(NegotiationDiagnostic {
                    engine_id: descriptor.engine_id.clone(),
                    severity: DiagnosticSeverity::Rejection,
                    message_zh: "引擎当前处于禁用状态，已跳过".to_string(),
                });
                continue;
            }
            if !descriptor
                .supported_sample_rates_hz
                .contains(&request.sample_rate_hz)
            {
                diagnostics.push(NegotiationDiagnostic {
                    engine_id: descriptor.engine_id.clone(),
                    severity: DiagnosticSeverity::Rejection,
                    message_zh: format!("不支持目标采样率 {} Hz", request.sample_rate_hz),
                });
                continue;
            }
            if request.channel_count > descriptor.max_channels {
                diagnostics.push(NegotiationDiagnostic {
                    engine_id: descriptor.engine_id.clone(),
                    severity: DiagnosticSeverity::Rejection,
                    message_zh: format!(
                        "请求通道数 {} 超出引擎上限 {}",
                        request.channel_count, descriptor.max_channels
                    ),
                });
                continue;
            }

            let candidate_tiers = candidate_tier_order(request.requested_tier, request.policy);
            let mut matched_for_engine = false;

            for tier in candidate_tiers {
                let Some(profile) = descriptor.tier_profiles.get(&tier) else {
                    continue;
                };
                if !profile.supported_contexts.contains(&request.context) {
                    diagnostics.push(NegotiationDiagnostic {
                        engine_id: descriptor.engine_id.clone(),
                        severity: DiagnosticSeverity::Rejection,
                        message_zh: format!(
                            "{}不支持{}上下文",
                            tier.label_zh(),
                            request.context.label_zh()
                        ),
                    });
                    continue;
                }
                if !profile
                    .supports_ratio_and_pitch(request.stretch_ratio_ppm, request.pitch_shift_cents)
                {
                    diagnostics.push(NegotiationDiagnostic {
                        engine_id: descriptor.engine_id.clone(),
                        severity: DiagnosticSeverity::Rejection,
                        message_zh: format!(
                            "{}不支持拉伸倍率 {} ppm 或变调 {} 音分",
                            tier.label_zh(),
                            request.stretch_ratio_ppm,
                            request.pitch_shift_cents
                        ),
                    });
                    continue;
                }
                if let Some(max_latency) = request.max_latency_samples {
                    if profile.latency_samples > max_latency {
                        diagnostics.push(NegotiationDiagnostic {
                            engine_id: descriptor.engine_id.clone(),
                            severity: DiagnosticSeverity::Rejection,
                            message_zh: format!(
                                "{}延迟 {} 采样点超出上限 {} 采样点",
                                tier.label_zh(),
                                profile.latency_samples,
                                max_latency
                            ),
                        });
                        continue;
                    }
                }
                if let Some(max_cpu) = request.max_cpu_cost_permille {
                    if profile.cpu_cost_permille > max_cpu {
                        diagnostics.push(NegotiationDiagnostic {
                            engine_id: descriptor.engine_id.clone(),
                            severity: DiagnosticSeverity::Rejection,
                            message_zh: format!(
                                "{}算力开销 {}‰ 超出预算上限 {}‰",
                                tier.label_zh(),
                                profile.cpu_cost_permille,
                                max_cpu
                            ),
                        });
                        continue;
                    }
                }
                if !request
                    .required_capabilities
                    .is_subset(&profile.capabilities)
                {
                    let missing: Vec<&'static str> = request
                        .required_capabilities
                        .difference(&profile.capabilities)
                        .map(|flag| flag.label_zh())
                        .collect();
                    diagnostics.push(NegotiationDiagnostic {
                        engine_id: descriptor.engine_id.clone(),
                        severity: DiagnosticSeverity::Rejection,
                        message_zh: format!(
                            "{}缺少必需能力：{}",
                            tier.label_zh(),
                            missing.join("、")
                        ),
                    });
                    continue;
                }

                let missing_preferred: BTreeSet<CapabilityFlag> = request
                    .preferred_capabilities
                    .difference(&profile.capabilities)
                    .copied()
                    .collect();
                let downgraded_from_tier = if tier.rank() < request.requested_tier.rank() {
                    Some(request.requested_tier)
                } else {
                    None
                };
                let fallback_from_engine_id = match &request.preferred_engine_id {
                    Some(preferred) if preferred != &descriptor.engine_id => {
                        Some(preferred.clone())
                    }
                    _ => None,
                };

                let score = compute_candidate_score(
                    descriptor,
                    profile,
                    request,
                    &missing_preferred,
                    downgraded_from_tier.is_some(),
                    fallback_from_engine_id.is_some(),
                );

                candidates.push(CandidateEvaluation {
                    engine_id: descriptor.engine_id.clone(),
                    tier,
                    profile: profile.clone(),
                    matched_capabilities: profile.capabilities.clone(),
                    missing_preferred_capabilities: missing_preferred,
                    downgraded_from_tier,
                    fallback_from_engine_id,
                    score,
                });
                matched_for_engine = true;
                break;
            }

            if !matched_for_engine && request.policy == NegotiationPolicy::Strict {
                diagnostics.push(NegotiationDiagnostic {
                    engine_id: descriptor.engine_id.clone(),
                    severity: DiagnosticSeverity::Rejection,
                    message_zh: format!(
                        "严格模式下未命中请求档位 {}",
                        request.requested_tier.label_zh()
                    ),
                });
            }
        }

        if let Some(preferred_id) = &request.preferred_engine_id {
            if request.policy == NegotiationPolicy::Strict {
                candidates.retain(|c| &c.engine_id == preferred_id);
                if candidates.is_empty() {
                    diagnostics.push(NegotiationDiagnostic {
                        engine_id: preferred_id.clone(),
                        severity: DiagnosticSeverity::Rejection,
                        message_zh: "严格模式下首选引擎未满足约束，禁止回退至其他引擎".to_string(),
                    });
                }
            }
        }

        candidates.sort_by(|a, b| {
            b.score
                .cmp(&a.score)
                .then_with(|| a.profile.latency_samples.cmp(&b.profile.latency_samples))
                .then_with(|| a.engine_id.cmp(&b.engine_id))
        });

        let Some(best) = candidates.into_iter().next() else {
            return Err(RegistryError::NoEligibleEngine {
                clip_id: request.clip_id.clone(),
                diagnostics,
            });
        };

        if let Some(from_tier) = best.downgraded_from_tier {
            diagnostics.push(NegotiationDiagnostic {
                engine_id: best.engine_id.clone(),
                severity: DiagnosticSeverity::Warning,
                message_zh: format!(
                    "已从{}平滑降档至{}",
                    from_tier.label_zh(),
                    best.tier.label_zh()
                ),
            });
        }
        if let Some(from_engine) = &best.fallback_from_engine_id {
            diagnostics.push(NegotiationDiagnostic {
                engine_id: best.engine_id.clone(),
                severity: DiagnosticSeverity::Warning,
                message_zh: format!(
                    "首选引擎 {} 不可用，已回退至 {}",
                    from_engine, best.engine_id
                ),
            });
        }
        diagnostics.push(NegotiationDiagnostic {
            engine_id: best.engine_id.clone(),
            severity: DiagnosticSeverity::Info,
            message_zh: format!(
                "已为音频片段 {} 选定 {}（{}，{}）",
                request.clip_id,
                best.engine_id,
                best.tier.label_zh(),
                request.context.label_zh()
            ),
        });

        Ok(NegotiationDecision {
            selected_engine_id: best.engine_id,
            selected_tier: best.tier,
            context: request.context,
            effective_latency_samples: best.profile.latency_samples,
            effective_lookahead_samples: best.profile.lookahead_samples,
            effective_cpu_cost_permille: best.profile.cpu_cost_permille,
            matched_capabilities: best.matched_capabilities,
            missing_preferred_capabilities: best.missing_preferred_capabilities,
            downgraded_from_tier: best.downgraded_from_tier,
            fallback_from_engine_id: best.fallback_from_engine_id,
            score: best.score,
            diagnostics,
        })
    }

    pub fn bind_clip(
        &mut self,
        realtime_request: &ClipNegotiationRequest,
        offline_request: &ClipNegotiationRequest,
    ) -> Result<ClipEngineBinding, RegistryError> {
        if realtime_request.clip_id != offline_request.clip_id {
            return Err(RegistryError::InvalidRequest {
                reason_zh: "实时与离线协商请求必须指向同一音频片段标识".to_string(),
            });
        }
        if realtime_request.context != ExecutionContext::RealtimePlayback {
            return Err(RegistryError::InvalidRequest {
                reason_zh: "实时绑定请求的上下文必须为实时回放".to_string(),
            });
        }
        if offline_request.context != ExecutionContext::OfflineRender {
            return Err(RegistryError::InvalidRequest {
                reason_zh: "离线绑定请求的上下文必须为离线渲染".to_string(),
            });
        }

        let rt_decision = self.negotiate(realtime_request)?;
        let off_decision = self.negotiate(offline_request)?;

        let binding = ClipEngineBinding {
            clip_id: realtime_request.clip_id.clone(),
            realtime_engine_id: rt_decision.selected_engine_id.clone(),
            realtime_tier: rt_decision.selected_tier,
            realtime_latency_samples: rt_decision.effective_latency_samples,
            offline_engine_id: off_decision.selected_engine_id,
            offline_tier: off_decision.selected_tier,
            offline_latency_samples: off_decision.effective_latency_samples,
            active_context: ExecutionContext::RealtimePlayback,
            active_engine_id: rt_decision.selected_engine_id,
            active_tier: rt_decision.selected_tier,
            active_latency_samples: rt_decision.effective_latency_samples,
            switch_count: 0,
        };
        self.bindings
            .insert(binding.clip_id.clone(), binding.clone());
        Ok(binding)
    }

    pub fn get_binding(&self, clip_id: &str) -> Option<&ClipEngineBinding> {
        self.bindings.get(clip_id)
    }

    pub fn switch_clip_context(
        &mut self,
        clip_id: &str,
        target_context: ExecutionContext,
        trigger: TierSwitchTrigger,
    ) -> Result<TierSwitchTransition, RegistryError> {
        let binding = self
            .bindings
            .get_mut(clip_id)
            .ok_or_else(|| RegistryError::ClipBindingNotFound(clip_id.to_string()))?;

        let from_context = binding.active_context;
        let from_engine_id = binding.active_engine_id.clone();
        let from_tier = binding.active_tier;
        let from_latency = binding.active_latency_samples;

        let (to_engine_id, to_tier, to_latency) = match target_context {
            ExecutionContext::RealtimePlayback => (
                binding.realtime_engine_id.clone(),
                binding.realtime_tier,
                binding.realtime_latency_samples,
            ),
            ExecutionContext::OfflineRender => (
                binding.offline_engine_id.clone(),
                binding.offline_tier,
                binding.offline_latency_samples,
            ),
        };

        let latency_delta_samples = i64::from(to_latency) - i64::from(from_latency);
        let engine_changed = from_engine_id != to_engine_id;
        let tier_changed = from_tier != to_tier;
        let requires_buffer_flush =
            engine_changed || tier_changed || from_context != target_context;
        let requires_pdc_recompute = latency_delta_samples != 0;

        binding.active_context = target_context;
        binding.active_engine_id = to_engine_id.clone();
        binding.active_tier = to_tier;
        binding.active_latency_samples = to_latency;
        if requires_buffer_flush {
            binding.switch_count = binding.switch_count.saturating_add(1);
        }

        let reason_zh = format!(
            "{}：上下文由{}切换至{}，引擎由 {}({}) 切换至 {}({})",
            trigger.label_zh(),
            from_context.label_zh(),
            target_context.label_zh(),
            from_engine_id,
            from_tier.label_zh(),
            to_engine_id,
            to_tier.label_zh()
        );

        Ok(TierSwitchTransition {
            clip_id: clip_id.to_string(),
            from_context,
            to_context: target_context,
            from_engine_id,
            to_engine_id,
            from_tier,
            to_tier,
            latency_delta_samples,
            requires_buffer_flush,
            requires_pdc_recompute,
            trigger,
            reason_zh,
        })
    }

    pub fn switch_all_clips_context(
        &mut self,
        target_context: ExecutionContext,
        trigger: TierSwitchTrigger,
    ) -> Result<Vec<TierSwitchTransition>, RegistryError> {
        let clip_ids: Vec<String> = self.bindings.keys().cloned().collect();
        let mut transitions = Vec::with_capacity(clip_ids.len());
        for clip_id in clip_ids {
            let transition = self.switch_clip_context(&clip_id, target_context, trigger)?;
            transitions.push(transition);
        }
        Ok(transitions)
    }

    pub fn total_active_latency_samples(&self) -> u64 {
        self.bindings
            .values()
            .map(|b| u64::from(b.active_latency_samples))
            .sum()
    }
}

fn validate_engine_descriptor(descriptor: &EngineDescriptor) -> Result<(), RegistryError> {
    if descriptor.engine_id.trim().is_empty() {
        return Err(RegistryError::EmptyEngineId);
    }
    if descriptor.display_name.trim().is_empty() {
        return Err(RegistryError::EmptyDisplayName);
    }
    if descriptor.max_channels == 0 {
        return Err(RegistryError::InvalidChannelLimit(descriptor.max_channels));
    }
    if descriptor.supported_sample_rates_hz.is_empty() {
        return Err(RegistryError::EmptySampleRates);
    }
    if descriptor.tier_profiles.is_empty() {
        return Err(RegistryError::EmptyTierProfiles);
    }

    for (tier, profile) in &descriptor.tier_profiles {
        if profile.tier != *tier {
            return Err(RegistryError::InvalidTierProfile {
                tier: *tier,
                reason_zh: "档位键与档案内部档位字段不一致".to_string(),
            });
        }
        if profile.supported_contexts.is_empty() {
            return Err(RegistryError::InvalidTierProfile {
                tier: *tier,
                reason_zh: "档位档案必须至少支持一种执行上下文".to_string(),
            });
        }
        if profile.min_stretch_ratio_ppm == 0
            || profile.min_stretch_ratio_ppm > profile.max_stretch_ratio_ppm
        {
            return Err(RegistryError::InvalidTierProfile {
                tier: *tier,
                reason_zh: "拉伸倍率上下限无效".to_string(),
            });
        }
        if profile.min_pitch_cents > profile.max_pitch_cents {
            return Err(RegistryError::InvalidTierProfile {
                tier: *tier,
                reason_zh: "变调音分上下限无效".to_string(),
            });
        }
        if profile.cpu_cost_permille > 1000 || profile.fidelity_score > 1000 {
            return Err(RegistryError::InvalidTierProfile {
                tier: *tier,
                reason_zh: "算力开销与保真评分不得超过 1000".to_string(),
            });
        }
    }

    let rt_ok = descriptor
        .tier_profiles
        .get(&descriptor.realtime_default_tier)
        .is_some_and(|p| {
            p.supported_contexts
                .contains(&ExecutionContext::RealtimePlayback)
        });
    if !rt_ok {
        return Err(RegistryError::InvalidDefaultTier {
            context: ExecutionContext::RealtimePlayback,
            tier: descriptor.realtime_default_tier,
        });
    }

    let off_ok = descriptor
        .tier_profiles
        .get(&descriptor.offline_default_tier)
        .is_some_and(|p| {
            p.supported_contexts
                .contains(&ExecutionContext::OfflineRender)
        });
    if !off_ok {
        return Err(RegistryError::InvalidDefaultTier {
            context: ExecutionContext::OfflineRender,
            tier: descriptor.offline_default_tier,
        });
    }

    Ok(())
}

fn validate_negotiation_request(request: &ClipNegotiationRequest) -> Result<(), RegistryError> {
    if request.clip_id.trim().is_empty() {
        return Err(RegistryError::InvalidRequest {
            reason_zh: "音频片段标识不能为空".to_string(),
        });
    }
    if request.sample_rate_hz == 0 {
        return Err(RegistryError::InvalidRequest {
            reason_zh: "采样率必须大于 0".to_string(),
        });
    }
    if request.channel_count == 0 {
        return Err(RegistryError::InvalidRequest {
            reason_zh: "通道数必须大于 0".to_string(),
        });
    }
    if request.stretch_ratio_ppm == 0 {
        return Err(RegistryError::InvalidRequest {
            reason_zh: "拉伸倍率必须大于 0 ppm".to_string(),
        });
    }
    Ok(())
}

fn candidate_tier_order(requested: QualityTier, policy: NegotiationPolicy) -> Vec<QualityTier> {
    match policy {
        NegotiationPolicy::Strict => vec![requested],
        NegotiationPolicy::PreferQuality => {
            let mut order = Vec::new();
            order.push(requested);
            for tier in QualityTier::all_descending() {
                if tier != requested {
                    order.push(tier);
                }
            }
            order
        }
        NegotiationPolicy::PreferLowLatency | NegotiationPolicy::GracefulFallback => {
            let mut order = Vec::new();
            for tier in QualityTier::all_descending() {
                if tier.rank() <= requested.rank() {
                    order.push(tier);
                }
            }
            if policy == NegotiationPolicy::GracefulFallback {
                for tier in QualityTier::all_descending() {
                    if tier.rank() > requested.rank() {
                        order.push(tier);
                    }
                }
            }
            order
        }
    }
}

fn compute_candidate_score(
    descriptor: &EngineDescriptor,
    profile: &QualityTierProfile,
    request: &ClipNegotiationRequest,
    missing_preferred: &BTreeSet<CapabilityFlag>,
    downgraded: bool,
    fallback_engine: bool,
) -> i64 {
    let mut score = i64::from(descriptor.priority_weight) * 10;
    if descriptor.preferred_materials.contains(&request.material) {
        score += 400;
    }
    if let Some(pref) = &request.preferred_engine_id {
        if pref == &descriptor.engine_id {
            score += 500;
        }
    }

    let matched_preferred_count = request
        .preferred_capabilities
        .len()
        .saturating_sub(missing_preferred.len()) as i64;
    score += matched_preferred_count * 120;
    score -= (missing_preferred.len() as i64) * 60;

    if downgraded {
        let diff = i64::from(
            request
                .requested_tier
                .rank()
                .saturating_sub(profile.tier.rank()),
        );
        score -= diff * 180;
    }
    if fallback_engine {
        score -= 150;
    }

    match request.policy {
        NegotiationPolicy::PreferQuality => {
            score += i64::from(profile.fidelity_score) * 3;
            score -= i64::from(profile.cpu_cost_permille) / 2;
        }
        NegotiationPolicy::PreferLowLatency => {
            score += i64::from(profile.fidelity_score);
            score -= i64::from(profile.latency_samples) / 4;
            score -= i64::from(profile.cpu_cost_permille) * 2;
        }
        NegotiationPolicy::Strict | NegotiationPolicy::GracefulFallback => {
            score += i64::from(profile.fidelity_score) * 2;
            score -= i64::from(profile.latency_samples) / 16;
            score -= i64::from(profile.cpu_cost_permille);
        }
    }

    score
}

fn standard_sample_rates() -> BTreeSet<u32> {
    BTreeSet::from([44_100, 48_000, 88_200, 96_000, 192_000])
}

fn builtin_engine_descriptors() -> Vec<EngineDescriptor> {
    let mut wsola_tiers = BTreeMap::new();
    wsola_tiers.insert(
        QualityTier::Draft,
        QualityTierProfile {
            tier: QualityTier::Draft,
            supported_contexts: BTreeSet::from([
                ExecutionContext::RealtimePlayback,
                ExecutionContext::OfflineRender,
            ]),
            lookahead_samples: 64,
            latency_samples: 128,
            cpu_cost_permille: 80,
            memory_kib: 256,
            min_stretch_ratio_ppm: 500_000,
            max_stretch_ratio_ppm: 2_000_000,
            min_pitch_cents: -1200,
            max_pitch_cents: 1200,
            capabilities: BTreeSet::from([
                CapabilityFlag::TransientPreservation,
                CapabilityFlag::ZeroLatencyMonitor,
                CapabilityFlag::AutomationRateStretch,
            ]),
            fidelity_score: 620,
        },
    );
    wsola_tiers.insert(
        QualityTier::Balanced,
        QualityTierProfile {
            tier: QualityTier::Balanced,
            supported_contexts: BTreeSet::from([
                ExecutionContext::RealtimePlayback,
                ExecutionContext::OfflineRender,
            ]),
            lookahead_samples: 128,
            latency_samples: 256,
            cpu_cost_permille: 140,
            memory_kib: 512,
            min_stretch_ratio_ppm: 350_000,
            max_stretch_ratio_ppm: 3_000_000,
            min_pitch_cents: -2400,
            max_pitch_cents: 2400,
            capabilities: BTreeSet::from([
                CapabilityFlag::TransientPreservation,
                CapabilityFlag::PhaseCoherentStereo,
                CapabilityFlag::AutomationRateStretch,
                CapabilityFlag::SubSemitoneMicrotuning,
            ]),
            fidelity_score: 760,
        },
    );

    let mut pv_tiers = BTreeMap::new();
    pv_tiers.insert(
        QualityTier::Balanced,
        QualityTierProfile {
            tier: QualityTier::Balanced,
            supported_contexts: BTreeSet::from([
                ExecutionContext::RealtimePlayback,
                ExecutionContext::OfflineRender,
            ]),
            lookahead_samples: 512,
            latency_samples: 1024,
            cpu_cost_permille: 260,
            memory_kib: 2048,
            min_stretch_ratio_ppm: 250_000,
            max_stretch_ratio_ppm: 4_000_000,
            min_pitch_cents: -2400,
            max_pitch_cents: 2400,
            capabilities: BTreeSet::from([
                CapabilityFlag::PhaseCoherentStereo,
                CapabilityFlag::MultiChannelLinked,
                CapabilityFlag::SubSemitoneMicrotuning,
                CapabilityFlag::AutomationRateStretch,
            ]),
            fidelity_score: 840,
        },
    );
    pv_tiers.insert(
        QualityTier::Studio,
        QualityTierProfile {
            tier: QualityTier::Studio,
            supported_contexts: BTreeSet::from([
                ExecutionContext::RealtimePlayback,
                ExecutionContext::OfflineRender,
            ]),
            lookahead_samples: 1024,
            latency_samples: 2048,
            cpu_cost_permille: 420,
            memory_kib: 4096,
            min_stretch_ratio_ppm: 200_000,
            max_stretch_ratio_ppm: 6_000_000,
            min_pitch_cents: -3600,
            max_pitch_cents: 3600,
            capabilities: BTreeSet::from([
                CapabilityFlag::FormantPreservation,
                CapabilityFlag::TransientPreservation,
                CapabilityFlag::PhaseCoherentStereo,
                CapabilityFlag::MultiChannelLinked,
                CapabilityFlag::SubSemitoneMicrotuning,
                CapabilityFlag::AutomationRateStretch,
            ]),
            fidelity_score: 920,
        },
    );
    pv_tiers.insert(
        QualityTier::Mastering,
        QualityTierProfile {
            tier: QualityTier::Mastering,
            supported_contexts: BTreeSet::from([ExecutionContext::OfflineRender]),
            lookahead_samples: 4096,
            latency_samples: 8192,
            cpu_cost_permille: 780,
            memory_kib: 16_384,
            min_stretch_ratio_ppm: 125_000,
            max_stretch_ratio_ppm: 8_000_000,
            min_pitch_cents: -4800,
            max_pitch_cents: 4800,
            capabilities: BTreeSet::from([
                CapabilityFlag::FormantPreservation,
                CapabilityFlag::TransientPreservation,
                CapabilityFlag::PhaseCoherentStereo,
                CapabilityFlag::MultiChannelLinked,
                CapabilityFlag::SubSemitoneMicrotuning,
                CapabilityFlag::AutomationRateStretch,
                CapabilityFlag::OfflineLookaheadLinearPhase,
            ]),
            fidelity_score: 990,
        },
    );

    let mut formant_tiers = BTreeMap::new();
    formant_tiers.insert(
        QualityTier::Balanced,
        QualityTierProfile {
            tier: QualityTier::Balanced,
            supported_contexts: BTreeSet::from([
                ExecutionContext::RealtimePlayback,
                ExecutionContext::OfflineRender,
            ]),
            lookahead_samples: 384,
            latency_samples: 768,
            cpu_cost_permille: 240,
            memory_kib: 1536,
            min_stretch_ratio_ppm: 400_000,
            max_stretch_ratio_ppm: 2_500_000,
            min_pitch_cents: -2400,
            max_pitch_cents: 2400,
            capabilities: BTreeSet::from([
                CapabilityFlag::FormantPreservation,
                CapabilityFlag::SubSemitoneMicrotuning,
                CapabilityFlag::PhaseCoherentStereo,
            ]),
            fidelity_score: 880,
        },
    );
    formant_tiers.insert(
        QualityTier::Mastering,
        QualityTierProfile {
            tier: QualityTier::Mastering,
            supported_contexts: BTreeSet::from([ExecutionContext::OfflineRender]),
            lookahead_samples: 2048,
            latency_samples: 4096,
            cpu_cost_permille: 650,
            memory_kib: 8192,
            min_stretch_ratio_ppm: 250_000,
            max_stretch_ratio_ppm: 4_000_000,
            min_pitch_cents: -3600,
            max_pitch_cents: 3600,
            capabilities: BTreeSet::from([
                CapabilityFlag::FormantPreservation,
                CapabilityFlag::PhaseCoherentStereo,
                CapabilityFlag::SubSemitoneMicrotuning,
                CapabilityFlag::OfflineLookaheadLinearPhase,
            ]),
            fidelity_score: 970,
        },
    );

    vec![
        EngineDescriptor {
            engine_id: "unbound.wsola.transient".to_string(),
            display_name: "无界时域瞬态引擎".to_string(),
            version: (1, 2, 0),
            family: AlgorithmFamily::TimeDomainWsola,
            supported_sample_rates_hz: standard_sample_rates(),
            max_channels: 8,
            preferred_materials: BTreeSet::from([
                MaterialProfile::PercussiveTransient,
                MaterialProfile::BassLowEnd,
            ]),
            tier_profiles: wsola_tiers,
            realtime_default_tier: QualityTier::Draft,
            offline_default_tier: QualityTier::Balanced,
            priority_weight: 60,
            enabled: true,
        },
        EngineDescriptor {
            engine_id: "unbound.hps.polyphonic".to_string(),
            display_name: "无界谐波瞬态复音引擎".to_string(),
            version: (2, 0, 0),
            family: AlgorithmFamily::HarmonicPercussiveSplit,
            supported_sample_rates_hz: standard_sample_rates(),
            max_channels: 16,
            preferred_materials: BTreeSet::from([
                MaterialProfile::PolyphonicMix,
                MaterialProfile::AmbientTexture,
            ]),
            tier_profiles: pv_tiers,
            realtime_default_tier: QualityTier::Balanced,
            offline_default_tier: QualityTier::Mastering,
            priority_weight: 85,
            enabled: true,
        },
        EngineDescriptor {
            engine_id: "unbound.spectral.formant".to_string(),
            display_name: "无界人声共振峰引擎".to_string(),
            version: (1, 5, 0),
            family: AlgorithmFamily::SpectralFormant,
            supported_sample_rates_hz: standard_sample_rates(),
            max_channels: 2,
            preferred_materials: BTreeSet::from([MaterialProfile::MonophonicVocal]),
            tier_profiles: formant_tiers,
            realtime_default_tier: QualityTier::Balanced,
            offline_default_tier: QualityTier::Mastering,
            priority_weight: 80,
            enabled: true,
        },
    ]
}

#[cfg(test)]
mod tests;
