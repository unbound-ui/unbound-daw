use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClapSpecError {
    EmptyPortId,
    DuplicatePortId {
        port_id: String,
    },
    PortNotFound {
        port_id: String,
    },
    InvalidChannelCount {
        port_id: String,
        channel_count: usize,
    },
    InvalidInPlacePair {
        port_id: String,
        pair_id: String,
        reason: String,
    },
    ActivationContextDenied {
        port_id: String,
    },
    SampleSizeNotSupported {
        port_id: String,
        requested: SampleSize,
    },
    CommonSampleSizeMismatch {
        expected: SampleSize,
        actual: SampleSize,
        port_id: String,
    },
    CannotDeactivateLastMainOutput {
        port_id: String,
    },
    InvalidTransition {
        port_id: String,
        from: PortActivationState,
        to: PortActivationState,
    },
    InvalidSleepPolicy {
        reason: String,
    },
    EmptyChannelMap,
    DuplicateSurroundChannel {
        channel: SurroundChannelId,
    },
    ChannelMapLengthMismatch {
        expected: usize,
        actual: usize,
    },
    SurroundNegotiationRejected {
        reason: String,
    },
    InvalidCrossfadeFrames {
        frames: u32,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
}

impl fmt::Display for ClapSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPortId => write!(f, "音频端口标识不能为空"),
            Self::DuplicatePortId { port_id } => write!(f, "音频端口标识重复：{port_id}"),
            Self::PortNotFound { port_id } => write!(f, "未找到指定音频端口：{port_id}"),
            Self::InvalidChannelCount {
                port_id,
                channel_count,
            } => {
                write!(f, "音频端口 {port_id} 声道数无效：{channel_count}")
            }
            Self::InvalidInPlacePair {
                port_id,
                pair_id,
                reason,
            } => {
                write!(
                    f,
                    "音频端口 {port_id} 与原地配对端口 {pair_id} 校验失败：{reason}"
                )
            }
            Self::ActivationContextDenied { port_id } => {
                write!(f, "音频线程处理期间不允许动态切换端口 {port_id}")
            }
            Self::SampleSizeNotSupported { port_id, requested } => {
                write!(f, "音频端口 {port_id} 不支持采样精度：{requested:?}")
            }
            Self::CommonSampleSizeMismatch {
                expected,
                actual,
                port_id,
            } => {
                write!(
                    f,
                    "音频端口 {port_id} 采样精度 {actual:?} 与公共精度要求 {expected:?} 不一致"
                )
            }
            Self::CannotDeactivateLastMainOutput { port_id } => {
                write!(f, "禁止停用最后一个处于激活状态的主输出端口：{port_id}")
            }
            Self::InvalidTransition { port_id, from, to } => {
                write!(
                    f,
                    "音频端口 {port_id} 激活状态迁移非法：从 {from:?} 到 {to:?}"
                )
            }
            Self::InvalidSleepPolicy { reason } => write!(f, "休眠旁通策略配置无效：{reason}"),
            Self::EmptyChannelMap => write!(f, "环绕声道映射表不能为空"),
            Self::DuplicateSurroundChannel { channel } => {
                write!(f, "环绕声道映射表中存在重复声道：{channel:?}")
            }
            Self::ChannelMapLengthMismatch { expected, actual } => {
                write!(
                    f,
                    "环绕声道映射表长度不匹配：需要 {expected}，实际 {actual}"
                )
            }
            Self::SurroundNegotiationRejected { reason } => {
                write!(f, "环绕声道映射协商被拒绝：{reason}")
            }
            Self::InvalidCrossfadeFrames { frames } => {
                write!(f, "旁通淡入淡出帧数无效：{frames}")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率无效：{sample_rate_hz}")
            }
        }
    }
}

impl std::error::Error for ClapSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PortDirection {
    Input,
    Output,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SampleSize {
    F32,
    F64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ActivationContext {
    MainThreadStopped,
    AudioThreadProcessing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PortActivationState {
    Inactive,
    PendingActivate,
    Active,
    PendingDeactivate,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PortFlags {
    pub is_main: bool,
    pub requires_common_sample_size: bool,
    pub supports_64bit: bool,
    pub prefers_64bit: bool,
    pub supports_in_place: bool,
}

impl PortFlags {
    pub fn default_main_stereo() -> Self {
        Self {
            is_main: true,
            requires_common_sample_size: true,
            supports_64bit: true,
            prefers_64bit: false,
            supports_in_place: true,
        }
    }

    pub fn default_aux() -> Self {
        Self {
            is_main: false,
            requires_common_sample_size: false,
            supports_64bit: true,
            prefers_64bit: false,
            supports_in_place: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioPortDescriptor {
    pub port_id: String,
    pub display_name: String,
    pub direction: PortDirection,
    pub channel_count: usize,
    pub flags: PortFlags,
    pub in_place_pair_id: Option<String>,
    pub channel_map: Option<ChannelMapSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioPortRuntimeState {
    pub port_id: String,
    pub direction: PortDirection,
    pub state: PortActivationState,
    pub active_sample_size: Option<SampleSize>,
    pub revision: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivationCapabilities {
    pub can_activate_while_processing: bool,
    pub allow_deactivate_last_main_output: bool,
    pub common_sample_size: Option<SampleSize>,
}

impl Default for ActivationCapabilities {
    fn default() -> Self {
        Self {
            can_activate_while_processing: false,
            allow_deactivate_last_main_output: false,
            common_sample_size: Some(SampleSize::F32),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortActivationRequest {
    pub port_id: String,
    pub target_active: bool,
    pub sample_size: SampleSize,
    pub context: ActivationContext,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortActivationPlan {
    pub port_id: String,
    pub from_state: PortActivationState,
    pub intermediate_state: PortActivationState,
    pub target_state: PortActivationState,
    pub sample_size: SampleSize,
    pub requires_buffer_reallocation: bool,
    pub revision: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SleepPolicy {
    ContinueProcessing,
    CanSleep,
    SleepWhenInactive,
    ForceBypassWhenDormant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DormantReason {
    UserBypassed,
    AllInputsSilent,
    TailExpired,
    PortsDeactivated,
    HostSuspended,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PluginSleepState {
    Awake,
    DrainingTail,
    Sleeping,
    Bypassed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BypassAction {
    ProcessNormal,
    PassThrough,
    DryDelayCompensated,
    ZeroOutput,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SleepBypassConfig {
    pub policy: SleepPolicy,
    pub sample_rate_hz: u32,
    pub tail_frames: u64,
    pub has_infinite_tail: bool,
    pub latency_frames: u64,
    pub crossfade_frames: u32,
    pub silence_threshold_micro: u32,
}

impl SleepBypassConfig {
    pub fn validate(&self) -> Result<(), ClapSpecError> {
        if self.sample_rate_hz == 0 {
            return Err(ClapSpecError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.crossfade_frames > self.sample_rate_hz {
            return Err(ClapSpecError::InvalidCrossfadeFrames {
                frames: self.crossfade_frames,
            });
        }
        if self.policy == SleepPolicy::ContinueProcessing
            && self.has_infinite_tail
            && self.tail_frames > 0
        {
            return Err(ClapSpecError::InvalidSleepPolicy {
                reason: String::from("持续处理模式下不应同时设置有限尾音帧数与无限尾音标记"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SleepEvaluationInput {
    pub user_bypass: bool,
    pub host_suspended: bool,
    pub any_port_active: bool,
    pub input_peak_micro: u32,
    pub parameter_changed: bool,
    pub block_frames: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SleepRuntimeState {
    pub sleep_state: PluginSleepState,
    pub dormant_reason: Option<DormantReason>,
    pub elapsed_silent_frames: u64,
    pub remaining_tail_frames: u64,
    pub transitions: u64,
}

impl Default for SleepRuntimeState {
    fn default() -> Self {
        Self {
            sleep_state: PluginSleepState::Awake,
            dormant_reason: None,
            elapsed_silent_frames: 0,
            remaining_tail_frames: 0,
            transitions: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BypassDecision {
    pub sleep_state: PluginSleepState,
    pub action: BypassAction,
    pub reason: Option<DormantReason>,
    pub latency_compensation_frames: u64,
    pub crossfade_frames: u32,
    pub should_call_process: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SurroundChannelId {
    Fl,
    Fr,
    Fc,
    Lfe,
    Bl,
    Br,
    Flc,
    Frc,
    Bc,
    Sl,
    Sr,
    Tc,
    Tfl,
    Tfc,
    Tfr,
    Tbl,
    Tbc,
    Tbr,
    Tsl,
    Tsr,
    Custom(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SurroundLayoutKind {
    Mono,
    Stereo,
    Lcr,
    Quad,
    Surround4_1,
    Surround5_0,
    Surround5_1,
    Surround6_1,
    Surround7_1,
    Surround7_1_2,
    Surround7_1_4,
    Custom,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelMapSpec {
    pub layout: SurroundLayoutKind,
    pub channels: Vec<SurroundChannelId>,
}

impl ChannelMapSpec {
    pub fn from_layout(layout: SurroundLayoutKind) -> Result<Self, ClapSpecError> {
        let channels = match layout {
            SurroundLayoutKind::Mono => vec![SurroundChannelId::Fc],
            SurroundLayoutKind::Stereo => vec![SurroundChannelId::Fl, SurroundChannelId::Fr],
            SurroundLayoutKind::Lcr => vec![
                SurroundChannelId::Fl,
                SurroundChannelId::Fr,
                SurroundChannelId::Fc,
            ],
            SurroundLayoutKind::Quad => vec![
                SurroundChannelId::Fl,
                SurroundChannelId::Fr,
                SurroundChannelId::Bl,
                SurroundChannelId::Br,
            ],
            SurroundLayoutKind::Surround4_1 => vec![
                SurroundChannelId::Fl,
                SurroundChannelId::Fr,
                SurroundChannelId::Lfe,
                SurroundChannelId::Bl,
                SurroundChannelId::Br,
            ],
            SurroundLayoutKind::Surround5_0 => vec![
                SurroundChannelId::Fl,
                SurroundChannelId::Fr,
                SurroundChannelId::Fc,
                SurroundChannelId::Bl,
                SurroundChannelId::Br,
            ],
            SurroundLayoutKind::Surround5_1 => vec![
                SurroundChannelId::Fl,
                SurroundChannelId::Fr,
                SurroundChannelId::Fc,
                SurroundChannelId::Lfe,
                SurroundChannelId::Bl,
                SurroundChannelId::Br,
            ],
            SurroundLayoutKind::Surround6_1 => vec![
                SurroundChannelId::Fl,
                SurroundChannelId::Fr,
                SurroundChannelId::Fc,
                SurroundChannelId::Lfe,
                SurroundChannelId::Bc,
                SurroundChannelId::Sl,
                SurroundChannelId::Sr,
            ],
            SurroundLayoutKind::Surround7_1 => vec![
                SurroundChannelId::Fl,
                SurroundChannelId::Fr,
                SurroundChannelId::Fc,
                SurroundChannelId::Lfe,
                SurroundChannelId::Bl,
                SurroundChannelId::Br,
                SurroundChannelId::Sl,
                SurroundChannelId::Sr,
            ],
            SurroundLayoutKind::Surround7_1_2 => vec![
                SurroundChannelId::Fl,
                SurroundChannelId::Fr,
                SurroundChannelId::Fc,
                SurroundChannelId::Lfe,
                SurroundChannelId::Bl,
                SurroundChannelId::Br,
                SurroundChannelId::Sl,
                SurroundChannelId::Sr,
                SurroundChannelId::Tsl,
                SurroundChannelId::Tsr,
            ],
            SurroundLayoutKind::Surround7_1_4 => vec![
                SurroundChannelId::Fl,
                SurroundChannelId::Fr,
                SurroundChannelId::Fc,
                SurroundChannelId::Lfe,
                SurroundChannelId::Bl,
                SurroundChannelId::Br,
                SurroundChannelId::Sl,
                SurroundChannelId::Sr,
                SurroundChannelId::Tfl,
                SurroundChannelId::Tfr,
                SurroundChannelId::Tbl,
                SurroundChannelId::Tbr,
            ],
            SurroundLayoutKind::Custom => return Err(ClapSpecError::EmptyChannelMap),
        };
        Ok(Self { layout, channels })
    }

    pub fn custom(channels: Vec<SurroundChannelId>) -> Result<Self, ClapSpecError> {
        let spec = Self {
            layout: SurroundLayoutKind::Custom,
            channels,
        };
        spec.validate(spec.channels.len())?;
        Ok(spec)
    }

    pub fn validate(&self, expected_channel_count: usize) -> Result<(), ClapSpecError> {
        if self.channels.is_empty() {
            return Err(ClapSpecError::EmptyChannelMap);
        }
        if self.channels.len() != expected_channel_count {
            return Err(ClapSpecError::ChannelMapLengthMismatch {
                expected: expected_channel_count,
                actual: self.channels.len(),
            });
        }
        let mut seen = BTreeSet::new();
        for ch in &self.channels {
            if !seen.insert(*ch) {
                return Err(ClapSpecError::DuplicateSurroundChannel { channel: *ch });
            }
        }
        Ok(())
    }

    pub fn channel_set(&self) -> BTreeSet<SurroundChannelId> {
        self.channels.iter().copied().collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelMapMode {
    ExactMatch,
    Permuted,
    Upmix,
    Downmix,
    FallbackStereo,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelRouteEntry {
    pub source_index: usize,
    pub target_index: usize,
    pub source_channel: SurroundChannelId,
    pub target_channel: SurroundChannelId,
    pub gain_milliscale: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurroundNegotiationPolicy {
    pub allow_permutation: bool,
    pub allow_downmix: bool,
    pub allow_upmix: bool,
    pub allow_stereo_fallback: bool,
    pub include_lfe_in_downmix: bool,
    pub center_mix_milliscale: u32,
    pub surround_mix_milliscale: u32,
    pub lfe_mix_milliscale: u32,
}

impl Default for SurroundNegotiationPolicy {
    fn default() -> Self {
        Self {
            allow_permutation: true,
            allow_downmix: true,
            allow_upmix: true,
            allow_stereo_fallback: true,
            include_lfe_in_downmix: false,
            center_mix_milliscale: 707,
            surround_mix_milliscale: 707,
            lfe_mix_milliscale: 500,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurroundNegotiationResult {
    pub mode: ChannelMapMode,
    pub resolved_layout: SurroundLayoutKind,
    pub routes: Vec<ChannelRouteEntry>,
    pub dropped_channels: Vec<SurroundChannelId>,
    pub synthesized_silent_channels: Vec<SurroundChannelId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NegotiationAuditEvent {
    PortRegistered {
        port_id: String,
        direction: PortDirection,
        channel_count: usize,
    },
    PortActivationCommitted {
        port_id: String,
        state: PortActivationState,
        sample_size: Option<SampleSize>,
        revision: u64,
    },
    SleepStateChanged {
        from: PluginSleepState,
        to: PluginSleepState,
        reason: Option<DormantReason>,
    },
    SurroundNegotiated {
        port_id: String,
        mode: ChannelMapMode,
        route_count: usize,
    },
}

pub fn negotiate_surround_map(
    host_map: &ChannelMapSpec,
    plugin_map: &ChannelMapSpec,
    policy: &SurroundNegotiationPolicy,
) -> Result<SurroundNegotiationResult, ClapSpecError> {
    host_map.validate(host_map.channels.len())?;
    plugin_map.validate(plugin_map.channels.len())?;

    if host_map.channels == plugin_map.channels {
        let routes = host_map
            .channels
            .iter()
            .enumerate()
            .map(|(idx, ch)| ChannelRouteEntry {
                source_index: idx,
                target_index: idx,
                source_channel: *ch,
                target_channel: *ch,
                gain_milliscale: 1000,
            })
            .collect();
        return Ok(SurroundNegotiationResult {
            mode: ChannelMapMode::ExactMatch,
            resolved_layout: plugin_map.layout,
            routes,
            dropped_channels: Vec::new(),
            synthesized_silent_channels: Vec::new(),
        });
    }

    let host_set = host_map.channel_set();
    let plugin_set = plugin_map.channel_set();

    if host_set == plugin_set {
        if !policy.allow_permutation {
            return Err(ClapSpecError::SurroundNegotiationRejected {
                reason: String::from("策略禁止环绕声道重排"),
            });
        }
        let mut target_index_by_channel = BTreeMap::new();
        for (idx, ch) in plugin_map.channels.iter().enumerate() {
            target_index_by_channel.insert(*ch, idx);
        }
        let mut routes = Vec::with_capacity(host_map.channels.len());
        for (src_idx, ch) in host_map.channels.iter().enumerate() {
            if let Some(dst_idx) = target_index_by_channel.get(ch) {
                routes.push(ChannelRouteEntry {
                    source_index: src_idx,
                    target_index: *dst_idx,
                    source_channel: *ch,
                    target_channel: *ch,
                    gain_milliscale: 1000,
                });
            }
        }
        return Ok(SurroundNegotiationResult {
            mode: ChannelMapMode::Permuted,
            resolved_layout: plugin_map.layout,
            routes,
            dropped_channels: Vec::new(),
            synthesized_silent_channels: Vec::new(),
        });
    }

    if host_map.channels.len() < plugin_map.channels.len() && policy.allow_upmix {
        return Ok(build_upmix_result(host_map, plugin_map));
    }

    if host_map.channels.len() > plugin_map.channels.len() && policy.allow_downmix {
        return Ok(build_downmix_result(host_map, plugin_map, policy));
    }

    if policy.allow_stereo_fallback {
        let stereo = ChannelMapSpec::from_layout(SurroundLayoutKind::Stereo)?;
        let mut fallback = build_downmix_result(host_map, &stereo, policy);
        fallback.mode = ChannelMapMode::FallbackStereo;
        return Ok(fallback);
    }

    Err(ClapSpecError::SurroundNegotiationRejected {
        reason: String::from("宿主与插件声道布局不兼容且策略不允许降混、升混或立体声回退"),
    })
}

fn build_upmix_result(
    host_map: &ChannelMapSpec,
    plugin_map: &ChannelMapSpec,
) -> SurroundNegotiationResult {
    let mut src_index_by_channel = BTreeMap::new();
    for (idx, ch) in host_map.channels.iter().enumerate() {
        src_index_by_channel.insert(*ch, idx);
    }
    let mut routes = Vec::new();
    let mut synthesized_silent_channels = Vec::new();
    for (dst_idx, target_ch) in plugin_map.channels.iter().enumerate() {
        if let Some(src_idx) = src_index_by_channel.get(target_ch) {
            routes.push(ChannelRouteEntry {
                source_index: *src_idx,
                target_index: dst_idx,
                source_channel: *target_ch,
                target_channel: *target_ch,
                gain_milliscale: 1000,
            });
        } else {
            synthesized_silent_channels.push(*target_ch);
        }
    }
    let plugin_set = plugin_map.channel_set();
    let dropped_channels = host_map
        .channels
        .iter()
        .copied()
        .filter(|ch| !plugin_set.contains(ch))
        .collect();
    SurroundNegotiationResult {
        mode: ChannelMapMode::Upmix,
        resolved_layout: plugin_map.layout,
        routes,
        dropped_channels,
        synthesized_silent_channels,
    }
}

fn build_downmix_result(
    host_map: &ChannelMapSpec,
    plugin_map: &ChannelMapSpec,
    policy: &SurroundNegotiationPolicy,
) -> SurroundNegotiationResult {
    let mut dst_index_by_channel = BTreeMap::new();
    for (idx, ch) in plugin_map.channels.iter().enumerate() {
        dst_index_by_channel.insert(*ch, idx);
    }
    let mut routes = Vec::new();
    let mut dropped_channels = Vec::new();
    let mut matched_targets = BTreeSet::new();

    for (src_idx, src_ch) in host_map.channels.iter().enumerate() {
        if let Some(dst_idx) = dst_index_by_channel.get(src_ch) {
            routes.push(ChannelRouteEntry {
                source_index: src_idx,
                target_index: *dst_idx,
                source_channel: *src_ch,
                target_channel: *src_ch,
                gain_milliscale: 1000,
            });
            matched_targets.insert(*src_ch);
            continue;
        }
        let folded = fold_channel_to_targets(*src_ch, &dst_index_by_channel, policy);
        if folded.is_empty() {
            dropped_channels.push(*src_ch);
        } else {
            for (dst_idx, dst_ch, gain) in folded {
                routes.push(ChannelRouteEntry {
                    source_index: src_idx,
                    target_index: dst_idx,
                    source_channel: *src_ch,
                    target_channel: dst_ch,
                    gain_milliscale: gain,
                });
                matched_targets.insert(dst_ch);
            }
        }
    }

    let synthesized_silent_channels = plugin_map
        .channels
        .iter()
        .copied()
        .filter(|ch| !matched_targets.contains(ch))
        .collect();

    SurroundNegotiationResult {
        mode: ChannelMapMode::Downmix,
        resolved_layout: plugin_map.layout,
        routes,
        dropped_channels,
        synthesized_silent_channels,
    }
}

fn fold_channel_to_targets(
    src_ch: SurroundChannelId,
    dst_index_by_channel: &BTreeMap<SurroundChannelId, usize>,
    policy: &SurroundNegotiationPolicy,
) -> Vec<(usize, SurroundChannelId, u32)> {
    let mut out = Vec::new();
    let left = dst_index_by_channel.get(&SurroundChannelId::Fl).copied();
    let right = dst_index_by_channel.get(&SurroundChannelId::Fr).copied();
    match src_ch {
        SurroundChannelId::Fc
        | SurroundChannelId::Bc
        | SurroundChannelId::Tc
        | SurroundChannelId::Tfc
        | SurroundChannelId::Tbc => {
            if let Some(l) = left {
                out.push((l, SurroundChannelId::Fl, policy.center_mix_milliscale));
            }
            if let Some(r) = right {
                out.push((r, SurroundChannelId::Fr, policy.center_mix_milliscale));
            }
        }
        SurroundChannelId::Lfe => {
            if policy.include_lfe_in_downmix {
                if let Some(l) = left {
                    out.push((l, SurroundChannelId::Fl, policy.lfe_mix_milliscale));
                }
                if let Some(r) = right {
                    out.push((r, SurroundChannelId::Fr, policy.lfe_mix_milliscale));
                }
            }
        }
        SurroundChannelId::Bl
        | SurroundChannelId::Sl
        | SurroundChannelId::Flc
        | SurroundChannelId::Tfl
        | SurroundChannelId::Tbl
        | SurroundChannelId::Tsl => {
            if let Some(l) = left {
                out.push((l, SurroundChannelId::Fl, policy.surround_mix_milliscale));
            }
        }
        SurroundChannelId::Br
        | SurroundChannelId::Sr
        | SurroundChannelId::Frc
        | SurroundChannelId::Tfr
        | SurroundChannelId::Tbr
        | SurroundChannelId::Tsr => {
            if let Some(r) = right {
                out.push((r, SurroundChannelId::Fr, policy.surround_mix_milliscale));
            }
        }
        SurroundChannelId::Fl | SurroundChannelId::Fr | SurroundChannelId::Custom(_) => {}
    }
    out
}

#[derive(Debug, Clone)]
pub struct ClapAudioPortsNegotiator {
    pub capabilities: ActivationCapabilities,
    pub sleep_config: SleepBypassConfig,
    pub sleep_state: SleepRuntimeState,
    pub surround_policy: SurroundNegotiationPolicy,
    descriptors: BTreeMap<String, AudioPortDescriptor>,
    runtime_states: BTreeMap<String, AudioPortRuntimeState>,
    audit_log: Vec<NegotiationAuditEvent>,
}

impl ClapAudioPortsNegotiator {
    pub fn new(
        capabilities: ActivationCapabilities,
        sleep_config: SleepBypassConfig,
        surround_policy: SurroundNegotiationPolicy,
    ) -> Result<Self, ClapSpecError> {
        sleep_config.validate()?;
        Ok(Self {
            capabilities,
            sleep_config,
            sleep_state: SleepRuntimeState::default(),
            surround_policy,
            descriptors: BTreeMap::new(),
            runtime_states: BTreeMap::new(),
            audit_log: Vec::new(),
        })
    }

    pub fn register_port(&mut self, descriptor: AudioPortDescriptor) -> Result<(), ClapSpecError> {
        if descriptor.port_id.trim().is_empty() {
            return Err(ClapSpecError::EmptyPortId);
        }
        if descriptor.channel_count == 0 {
            return Err(ClapSpecError::InvalidChannelCount {
                port_id: descriptor.port_id,
                channel_count: descriptor.channel_count,
            });
        }
        if self.descriptors.contains_key(&descriptor.port_id) {
            return Err(ClapSpecError::DuplicatePortId {
                port_id: descriptor.port_id,
            });
        }
        if let Some(ref map) = descriptor.channel_map {
            map.validate(descriptor.channel_count)?;
        }
        if let Some(ref pair_id) = descriptor.in_place_pair_id {
            if let Some(pair_desc) = self.descriptors.get(pair_id) {
                if pair_desc.direction == descriptor.direction {
                    return Err(ClapSpecError::InvalidInPlacePair {
                        port_id: descriptor.port_id,
                        pair_id: pair_id.clone(),
                        reason: String::from("原地配对端口必须具有相反方向"),
                    });
                }
                if pair_desc.channel_count != descriptor.channel_count {
                    return Err(ClapSpecError::InvalidInPlacePair {
                        port_id: descriptor.port_id,
                        pair_id: pair_id.clone(),
                        reason: String::from("原地配对端口声道数必须一致"),
                    });
                }
            }
        }
        let port_id = descriptor.port_id.clone();
        let direction = descriptor.direction;
        let channel_count = descriptor.channel_count;
        self.runtime_states.insert(
            port_id.clone(),
            AudioPortRuntimeState {
                port_id: port_id.clone(),
                direction,
                state: PortActivationState::Inactive,
                active_sample_size: None,
                revision: 0,
            },
        );
        self.descriptors.insert(port_id.clone(), descriptor);
        self.audit_log.push(NegotiationAuditEvent::PortRegistered {
            port_id,
            direction,
            channel_count,
        });
        Ok(())
    }

    pub fn plan_port_activation(
        &self,
        request: &PortActivationRequest,
    ) -> Result<PortActivationPlan, ClapSpecError> {
        let descriptor =
            self.descriptors
                .get(&request.port_id)
                .ok_or_else(|| ClapSpecError::PortNotFound {
                    port_id: request.port_id.clone(),
                })?;
        let runtime = self.runtime_states.get(&request.port_id).ok_or_else(|| {
            ClapSpecError::PortNotFound {
                port_id: request.port_id.clone(),
            }
        })?;

        if request.context == ActivationContext::AudioThreadProcessing
            && !self.capabilities.can_activate_while_processing
        {
            return Err(ClapSpecError::ActivationContextDenied {
                port_id: request.port_id.clone(),
            });
        }

        if request.target_active {
            if request.sample_size == SampleSize::F64 && !descriptor.flags.supports_64bit {
                return Err(ClapSpecError::SampleSizeNotSupported {
                    port_id: request.port_id.clone(),
                    requested: request.sample_size,
                });
            }
            if descriptor.flags.requires_common_sample_size {
                if let Some(common) = self.capabilities.common_sample_size {
                    if request.sample_size != common {
                        return Err(ClapSpecError::CommonSampleSizeMismatch {
                            expected: common,
                            actual: request.sample_size,
                            port_id: request.port_id.clone(),
                        });
                    }
                }
            }
            let intermediate = PortActivationState::PendingActivate;
            let target = PortActivationState::Active;
            let realloc = runtime.active_sample_size != Some(request.sample_size)
                || runtime.state != PortActivationState::Active;
            Ok(PortActivationPlan {
                port_id: request.port_id.clone(),
                from_state: runtime.state,
                intermediate_state: intermediate,
                target_state: target,
                sample_size: request.sample_size,
                requires_buffer_reallocation: realloc,
                revision: runtime.revision.saturating_add(1),
            })
        } else {
            if descriptor.flags.is_main
                && descriptor.direction == PortDirection::Output
                && !self.capabilities.allow_deactivate_last_main_output
                && runtime.state == PortActivationState::Active
                && self.active_main_output_count() <= 1
            {
                return Err(ClapSpecError::CannotDeactivateLastMainOutput {
                    port_id: request.port_id.clone(),
                });
            }
            Ok(PortActivationPlan {
                port_id: request.port_id.clone(),
                from_state: runtime.state,
                intermediate_state: PortActivationState::PendingDeactivate,
                target_state: PortActivationState::Inactive,
                sample_size: request.sample_size,
                requires_buffer_reallocation: false,
                revision: runtime.revision.saturating_add(1),
            })
        }
    }

    pub fn apply_port_activation(
        &mut self,
        request: &PortActivationRequest,
    ) -> Result<PortActivationPlan, ClapSpecError> {
        let plan = self.plan_port_activation(request)?;
        if let Some(runtime) = self.runtime_states.get_mut(&plan.port_id) {
            runtime.state = plan.intermediate_state;
            runtime.revision = plan.revision;
        }
        if let Some(runtime) = self.runtime_states.get_mut(&plan.port_id) {
            runtime.state = plan.target_state;
            runtime.active_sample_size = if plan.target_state == PortActivationState::Active {
                Some(plan.sample_size)
            } else {
                None
            };
        }
        self.audit_log
            .push(NegotiationAuditEvent::PortActivationCommitted {
                port_id: plan.port_id.clone(),
                state: plan.target_state,
                sample_size: if plan.target_state == PortActivationState::Active {
                    Some(plan.sample_size)
                } else {
                    None
                },
                revision: plan.revision,
            });
        Ok(plan)
    }

    pub fn evaluate_sleep_and_bypass(&mut self, input: &SleepEvaluationInput) -> BypassDecision {
        let previous = self.sleep_state.sleep_state;
        let is_silent = input.input_peak_micro <= self.sleep_config.silence_threshold_micro;

        let (next_state, action, reason, should_process) = if input.host_suspended {
            (
                PluginSleepState::Sleeping,
                BypassAction::ZeroOutput,
                Some(DormantReason::HostSuspended),
                false,
            )
        } else if input.user_bypass {
            (
                PluginSleepState::Bypassed,
                BypassAction::DryDelayCompensated,
                Some(DormantReason::UserBypassed),
                false,
            )
        } else if !input.any_port_active {
            if self.sleep_config.policy == SleepPolicy::ForceBypassWhenDormant {
                (
                    PluginSleepState::Bypassed,
                    BypassAction::PassThrough,
                    Some(DormantReason::PortsDeactivated),
                    false,
                )
            } else {
                (
                    PluginSleepState::Sleeping,
                    BypassAction::ZeroOutput,
                    Some(DormantReason::PortsDeactivated),
                    false,
                )
            }
        } else if self.sleep_config.policy == SleepPolicy::ContinueProcessing {
            self.sleep_state.elapsed_silent_frames = 0;
            self.sleep_state.remaining_tail_frames = self.sleep_config.tail_frames;
            (
                PluginSleepState::Awake,
                BypassAction::ProcessNormal,
                None,
                true,
            )
        } else if !is_silent || input.parameter_changed {
            self.sleep_state.elapsed_silent_frames = 0;
            self.sleep_state.remaining_tail_frames = self.sleep_config.tail_frames;
            (
                PluginSleepState::Awake,
                BypassAction::ProcessNormal,
                None,
                true,
            )
        } else if self.sleep_config.has_infinite_tail {
            self.sleep_state.elapsed_silent_frames = self
                .sleep_state
                .elapsed_silent_frames
                .saturating_add(input.block_frames);
            (
                PluginSleepState::DrainingTail,
                BypassAction::ProcessNormal,
                None,
                true,
            )
        } else {
            self.sleep_state.elapsed_silent_frames = self
                .sleep_state
                .elapsed_silent_frames
                .saturating_add(input.block_frames);
            if self.sleep_state.elapsed_silent_frames >= self.sleep_config.tail_frames {
                self.sleep_state.remaining_tail_frames = 0;
                let dormant_reason = if self.sleep_config.tail_frames > 0 {
                    DormantReason::TailExpired
                } else {
                    DormantReason::AllInputsSilent
                };
                if self.sleep_config.policy == SleepPolicy::ForceBypassWhenDormant {
                    (
                        PluginSleepState::Bypassed,
                        BypassAction::PassThrough,
                        Some(dormant_reason),
                        false,
                    )
                } else {
                    (
                        PluginSleepState::Sleeping,
                        BypassAction::ZeroOutput,
                        Some(dormant_reason),
                        false,
                    )
                }
            } else {
                self.sleep_state.remaining_tail_frames = self
                    .sleep_config
                    .tail_frames
                    .saturating_sub(self.sleep_state.elapsed_silent_frames);
                (
                    PluginSleepState::DrainingTail,
                    BypassAction::ProcessNormal,
                    None,
                    true,
                )
            }
        };

        self.sleep_state.sleep_state = next_state;
        self.sleep_state.dormant_reason = reason;
        if previous != next_state {
            self.sleep_state.transitions = self.sleep_state.transitions.saturating_add(1);
            self.audit_log
                .push(NegotiationAuditEvent::SleepStateChanged {
                    from: previous,
                    to: next_state,
                    reason,
                });
        }

        let crossfade = if previous != next_state {
            self.sleep_config.crossfade_frames
        } else {
            0
        };
        let latency_comp = match action {
            BypassAction::DryDelayCompensated => self.sleep_config.latency_frames,
            BypassAction::ProcessNormal | BypassAction::PassThrough | BypassAction::ZeroOutput => 0,
        };

        BypassDecision {
            sleep_state: next_state,
            action,
            reason,
            latency_compensation_frames: latency_comp,
            crossfade_frames: crossfade,
            should_call_process: should_process,
        }
    }

    pub fn negotiate_port_surround(
        &mut self,
        port_id: &str,
        host_map: &ChannelMapSpec,
    ) -> Result<SurroundNegotiationResult, ClapSpecError> {
        let descriptor =
            self.descriptors
                .get(port_id)
                .ok_or_else(|| ClapSpecError::PortNotFound {
                    port_id: port_id.to_owned(),
                })?;
        let plugin_map = match descriptor.channel_map {
            Some(ref map) => map.clone(),
            None => match descriptor.channel_count {
                1 => ChannelMapSpec::from_layout(SurroundLayoutKind::Mono)?,
                2 => ChannelMapSpec::from_layout(SurroundLayoutKind::Stereo)?,
                6 => ChannelMapSpec::from_layout(SurroundLayoutKind::Surround5_1)?,
                8 => ChannelMapSpec::from_layout(SurroundLayoutKind::Surround7_1)?,
                _ => {
                    return Err(ClapSpecError::SurroundNegotiationRejected {
                        reason: String::from("端口未声明环绕声道映射且声道数无默认布局"),
                    });
                }
            },
        };
        let result = negotiate_surround_map(host_map, &plugin_map, &self.surround_policy)?;
        self.audit_log
            .push(NegotiationAuditEvent::SurroundNegotiated {
                port_id: port_id.to_owned(),
                mode: result.mode,
                route_count: result.routes.len(),
            });
        Ok(result)
    }

    pub fn port_state(&self, port_id: &str) -> Option<&AudioPortRuntimeState> {
        self.runtime_states.get(port_id)
    }

    pub fn active_port_count(&self) -> usize {
        self.runtime_states
            .values()
            .filter(|st| st.state == PortActivationState::Active)
            .count()
    }

    pub fn active_main_output_count(&self) -> usize {
        self.runtime_states
            .values()
            .filter(|st| {
                st.state == PortActivationState::Active
                    && st.direction == PortDirection::Output
                    && self
                        .descriptors
                        .get(&st.port_id)
                        .is_some_and(|d| d.flags.is_main)
            })
            .count()
    }

    pub fn audit_log(&self) -> &[NegotiationAuditEvent] {
        &self.audit_log
    }
}

#[cfg(test)]
mod tests;
