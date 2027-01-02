use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

const MAX_PHYSICAL_CHANNELS: u16 = 256;
const MAX_BUS_COUNT: usize = 128;
const MAX_ROUTE_COUNT: usize = 512;
const MAX_CUE_EVENTS: usize = 2048;
const MAX_DUCKING_RULES: usize = 128;
const MIN_BPM_PERMILLE: u32 = 20_000;
const MAX_BPM_PERMILLE: u32 = 360_000;
const MIN_GAIN_DB_CENTI: i32 = -12_000;
const MAX_GAIN_DB_CENTI: i32 = 2_400;
const DEFAULT_HEARING_CEILING_DB_CENTI: i32 = -100;
const MAX_DUCK_ATTENUATION_DB_CENTI: i32 = 3_600;
const TICKS_PER_BEAT: u32 = 960;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CueBusError {
    EmptyIdentifier {
        field_zh: &'static str,
    },
    DuplicateBusId {
        bus_id: String,
    },
    DuplicateRouteId {
        route_id: String,
    },
    DuplicateCueId {
        cue_id: String,
    },
    DuplicateRuleId {
        rule_id: String,
    },
    BusNotFound {
        bus_id: String,
    },
    RouteNotFound {
        route_id: String,
    },
    CapacityExceeded {
        resource_zh: &'static str,
        limit: usize,
    },
    InvalidChannelRange {
        channel: u16,
        max: u16,
    },
    IdenticalStereoChannels {
        channel: u16,
    },
    InvalidGainRange {
        gain_db_centi: i32,
    },
    InvalidBpm {
        bpm_permille: u32,
    },
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidSubdivision {
        subdivision: u8,
    },
    InvalidBarOrBeat {
        bar: u32,
        beat: u8,
        numerator: u8,
    },
    InvalidTick {
        tick: u32,
    },
    InvalidDuration {
        duration_ms: u32,
    },
    InvalidPan {
        pan_permille: i16,
    },
    InvalidDuckAttenuation {
        attenuation_db_centi: i32,
    },
    SelfRouteForbidden {
        bus_id: String,
    },
    InvalidCueBusRole {
        bus_id: String,
        role: BusRole,
    },
    InvalidHearingCeiling {
        ceiling_db_centi: i32,
    },
    EmptyCuePhrase {
        cue_id: String,
    },
    AuditBlocked {
        critical_count: usize,
    },
}

impl fmt::Display for CueBusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field_zh } => {
                write!(f, "字段「{field_zh}」不能为空")
            }
            Self::DuplicateBusId { bus_id } => {
                write!(f, "总线标识重复：{bus_id}")
            }
            Self::DuplicateRouteId { route_id } => {
                write!(f, "路由标识重复：{route_id}")
            }
            Self::DuplicateCueId { cue_id } => {
                write!(f, "语音提示标识重复：{cue_id}")
            }
            Self::DuplicateRuleId { rule_id } => {
                write!(f, "闪避规则标识重复：{rule_id}")
            }
            Self::BusNotFound { bus_id } => {
                write!(f, "未找到指定总线：{bus_id}")
            }
            Self::RouteNotFound { route_id } => {
                write!(f, "未找到指定路由：{route_id}")
            }
            Self::CapacityExceeded { resource_zh, limit } => {
                write!(f, "{resource_zh}数量超出上限：{limit}")
            }
            Self::InvalidChannelRange { channel, max } => {
                write!(f, "物理输出通道编号 {channel} 越界，允许范围 1..={max}")
            }
            Self::IdenticalStereoChannels { channel } => {
                write!(f, "立体声输出左右声道不能复用同一物理通道：{channel}")
            }
            Self::InvalidGainRange { gain_db_centi } => {
                write!(
                    f,
                    "增益值 {gain_db_centi} 超出允许范围（-120.00 dB 至 +24.00 dB）"
                )
            }
            Self::InvalidBpm { bpm_permille } => {
                write!(
                    f,
                    "速度值 {bpm_permille}（千分拍每分）超出允许范围（20.000 至 360.000 BPM）"
                )
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(f, "非法拍号：{numerator}/{denominator}")
            }
            Self::InvalidSubdivision { subdivision } => {
                write!(f, "非法细分拍数：{subdivision}（允许范围 1..=16）")
            }
            Self::InvalidBarOrBeat {
                bar,
                beat,
                numerator,
            } => {
                write!(
                    f,
                    "非法小节或拍位置：第 {bar} 小节第 {beat} 拍（拍号分子 {numerator}）"
                )
            }
            Self::InvalidTick { tick } => {
                write!(f, "非法 Tick 偏移：{tick}（允许范围 0..=959）")
            }
            Self::InvalidDuration { duration_ms } => {
                write!(f, "非法提示时长：{duration_ms} 毫秒（必须大于 0）")
            }
            Self::InvalidPan { pan_permille } => {
                write!(f, "声像值 {pan_permille} 越界，允许范围 -1000..=1000")
            }
            Self::InvalidDuckAttenuation {
                attenuation_db_centi,
            } => {
                write!(
                    f,
                    "闪避衰减量 {attenuation_db_centi} 越界（允许范围 0 至 36.00 dB）"
                )
            }
            Self::SelfRouteForbidden { bus_id } => {
                write!(f, "禁止总线自环路由：{bus_id}")
            }
            Self::InvalidCueBusRole { bus_id, role } => {
                write!(
                    f,
                    "总线 {bus_id} 的角色（{}）不支持挂载节拍器或语音提示",
                    role.label_zh()
                )
            }
            Self::InvalidHearingCeiling { ceiling_db_centi } => {
                write!(
                    f,
                    "听力保护峰值上限 {ceiling_db_centi} 非法（允许范围 -60.00 dBFS 至 0.00 dBFS）"
                )
            }
            Self::EmptyCuePhrase { cue_id } => {
                write!(f, "语音提示 {cue_id} 的播报文案不能为空")
            }
            Self::AuditBlocked { critical_count } => {
                write!(
                    f,
                    "隔离审计未通过，存在 {critical_count} 项严重泄漏或冲突问题"
                )
            }
        }
    }
}

impl std::error::Error for CueBusError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum IsolationClass {
    AudienceFacing,
    PerformerOnly,
    SyncOnly,
}

impl IsolationClass {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AudienceFacing => "面向观众",
            Self::PerformerOnly => "仅乐手监听",
            Self::SyncOnly => "仅同步信号",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BusRole {
    FrontOfHouseMain,
    SubwooferLfe,
    BroadcastStream,
    BackingTrackStem,
    StageMonitor,
    ClickTrack,
    VoiceGuideCue,
    TimecodeSync,
}

impl BusRole {
    pub fn isolation_class(self) -> IsolationClass {
        match self {
            Self::FrontOfHouseMain | Self::SubwooferLfe | Self::BroadcastStream => {
                IsolationClass::AudienceFacing
            }
            Self::BackingTrackStem
            | Self::StageMonitor
            | Self::ClickTrack
            | Self::VoiceGuideCue => IsolationClass::PerformerOnly,
            Self::TimecodeSync => IsolationClass::SyncOnly,
        }
    }

    pub fn is_restricted_cue_source(self) -> bool {
        matches!(
            self,
            Self::ClickTrack | Self::VoiceGuideCue | Self::TimecodeSync
        )
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FrontOfHouseMain => "主扩声总线",
            Self::SubwooferLfe => "超低频总线",
            Self::BroadcastStream => "转播流总线",
            Self::BackingTrackStem => "伴奏分轨总线",
            Self::StageMonitor => "舞台监听总线",
            Self::ClickTrack => "节拍器总线",
            Self::VoiceGuideCue => "语音提示总线",
            Self::TimecodeSync => "时间码同步总线",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OutputAssignment {
    Unassigned,
    Mono { channel: u16 },
    StereoPair { left: u16, right: u16 },
}

impl OutputAssignment {
    pub fn channels(self) -> Vec<u16> {
        match self {
            Self::Unassigned => Vec::new(),
            Self::Mono { channel } => vec![channel],
            Self::StereoPair { left, right } => vec![left, right],
        }
    }

    pub fn validate(self) -> Result<(), CueBusError> {
        match self {
            Self::Unassigned => Ok(()),
            Self::Mono { channel } => validate_channel(channel),
            Self::StereoPair { left, right } => {
                validate_channel(left)?;
                validate_channel(right)?;
                if left == right {
                    return Err(CueBusError::IdenticalStereoChannels { channel: left });
                }
                Ok(())
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BusEndpoint {
    pub bus_id: String,
    pub label: String,
    pub role: BusRole,
    pub output: OutputAssignment,
    pub gain_db_centi: i32,
    pub pan_permille: i16,
    pub muted: bool,
    pub solo: bool,
}

impl BusEndpoint {
    pub fn new(
        bus_id: impl Into<String>,
        label: impl Into<String>,
        role: BusRole,
        output: OutputAssignment,
    ) -> Result<Self, CueBusError> {
        let bus_id = bus_id.into();
        let label = label.into();
        validate_non_empty(&bus_id, "总线标识")?;
        validate_non_empty(&label, "总线名称")?;
        output.validate()?;
        Ok(Self {
            bus_id,
            label,
            role,
            output,
            gain_db_centi: 0,
            pan_permille: 0,
            muted: false,
            solo: false,
        })
    }

    pub fn with_gain_and_pan(
        mut self,
        gain_db_centi: i32,
        pan_permille: i16,
    ) -> Result<Self, CueBusError> {
        validate_gain(gain_db_centi)?;
        validate_pan(pan_permille)?;
        self.gain_db_centi = gain_db_centi;
        self.pan_permille = pan_permille;
        Ok(self)
    }

    pub fn isolation_class(&self) -> IsolationClass {
        self.role.isolation_class()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RouteTapPoint {
    PreInsert,
    PreFader,
    PostFader,
    PostPan,
}

impl RouteTapPoint {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PreInsert => "插入前",
            Self::PreFader => "推子前",
            Self::PostFader => "推子后",
            Self::PostPan => "声像后",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteEdge {
    pub route_id: String,
    pub source_bus_id: String,
    pub target_bus_id: String,
    pub tap_point: RouteTapPoint,
    pub gain_db_centi: i32,
    pub enabled: bool,
}

impl RouteEdge {
    pub fn new(
        route_id: impl Into<String>,
        source_bus_id: impl Into<String>,
        target_bus_id: impl Into<String>,
        tap_point: RouteTapPoint,
        gain_db_centi: i32,
    ) -> Result<Self, CueBusError> {
        let route_id = route_id.into();
        let source_bus_id = source_bus_id.into();
        let target_bus_id = target_bus_id.into();
        validate_non_empty(&route_id, "路由标识")?;
        validate_non_empty(&source_bus_id, "源总线标识")?;
        validate_non_empty(&target_bus_id, "目标总线标识")?;
        validate_gain(gain_db_centi)?;
        if source_bus_id == target_bus_id {
            return Err(CueBusError::SelfRouteForbidden {
                bus_id: source_bus_id,
            });
        }
        Ok(Self {
            route_id,
            source_bus_id,
            target_bus_id,
            tap_point,
            gain_db_centi,
            enabled: true,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClickTonePreset {
    Woodblock,
    DigitalBeep,
    Rimshot,
    Shaker,
    LowThump,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClickTrackSpec {
    pub bus_id: String,
    pub bpm_permille: u32,
    pub numerator: u8,
    pub denominator: u8,
    pub subdivision_per_beat: u8,
    pub count_in_bars: u8,
    pub accent_gain_db_centi: i32,
    pub normal_gain_db_centi: i32,
    pub subdivision_gain_db_centi: i32,
    pub tone_preset: ClickTonePreset,
    pub auto_mute_on_stop: bool,
    pub ducking_exempt: bool,
}

impl ClickTrackSpec {
    pub fn new(
        bus_id: impl Into<String>,
        bpm_permille: u32,
        numerator: u8,
        denominator: u8,
        subdivision_per_beat: u8,
        count_in_bars: u8,
        tone_preset: ClickTonePreset,
    ) -> Result<Self, CueBusError> {
        let bus_id = bus_id.into();
        validate_non_empty(&bus_id, "节拍器总线标识")?;
        if !(MIN_BPM_PERMILLE..=MAX_BPM_PERMILLE).contains(&bpm_permille) {
            return Err(CueBusError::InvalidBpm { bpm_permille });
        }
        if !is_valid_time_signature(numerator, denominator) {
            return Err(CueBusError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        if !(1..=16).contains(&subdivision_per_beat) {
            return Err(CueBusError::InvalidSubdivision {
                subdivision: subdivision_per_beat,
            });
        }
        Ok(Self {
            bus_id,
            bpm_permille,
            numerator,
            denominator,
            subdivision_per_beat,
            count_in_bars,
            accent_gain_db_centi: -300,
            normal_gain_db_centi: -600,
            subdivision_gain_db_centi: -1200,
            tone_preset,
            auto_mute_on_stop: true,
            ducking_exempt: true,
        })
    }

    pub fn beat_duration_ms(&self) -> u64 {
        let quarter_ms = 60_000_000u64 / u64::from(self.bpm_permille);
        quarter_ms * 4 / u64::from(self.denominator)
    }

    pub fn bar_duration_ms(&self) -> u64 {
        self.beat_duration_ms() * u64::from(self.numerator)
    }

    pub fn count_in_duration_ms(&self) -> u64 {
        self.bar_duration_ms() * u64::from(self.count_in_bars)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CueCategory {
    SectionIntro,
    CountInSpeech,
    TempoChange,
    KeyChange,
    EndingWarning,
    LoopExit,
    EmergencyNote,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CueLanguage {
    SimplifiedChinese,
    English,
    Bilingual,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceGuideCueEvent {
    pub cue_id: String,
    pub target_bus_id: String,
    pub bar: u32,
    pub beat: u8,
    pub tick: u32,
    pub lead_beats: u8,
    pub duration_ms: u32,
    pub priority: u8,
    pub category: CueCategory,
    pub language: CueLanguage,
    pub phrase: String,
}

impl VoiceGuideCueEvent {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        cue_id: impl Into<String>,
        target_bus_id: impl Into<String>,
        bar: u32,
        beat: u8,
        tick: u32,
        lead_beats: u8,
        duration_ms: u32,
        priority: u8,
        category: CueCategory,
        language: CueLanguage,
        phrase: impl Into<String>,
        numerator: u8,
    ) -> Result<Self, CueBusError> {
        let cue_id = cue_id.into();
        let target_bus_id = target_bus_id.into();
        let phrase = phrase.into();
        validate_non_empty(&cue_id, "语音提示标识")?;
        validate_non_empty(&target_bus_id, "提示目标总线")?;
        if phrase.trim().is_empty() {
            return Err(CueBusError::EmptyCuePhrase { cue_id });
        }
        if bar == 0 || beat == 0 || beat > numerator {
            return Err(CueBusError::InvalidBarOrBeat {
                bar,
                beat,
                numerator,
            });
        }
        if tick >= TICKS_PER_BEAT {
            return Err(CueBusError::InvalidTick { tick });
        }
        if duration_ms == 0 {
            return Err(CueBusError::InvalidDuration { duration_ms });
        }
        Ok(Self {
            cue_id,
            target_bus_id,
            bar,
            beat,
            tick,
            lead_beats,
            duration_ms,
            priority,
            category,
            language,
            phrase,
        })
    }

    pub fn trigger_position_ms(&self, click: &ClickTrackSpec) -> u64 {
        let beat_ms = click.beat_duration_ms();
        let bar_offset = u64::from(self.bar.saturating_sub(1)) * u64::from(click.numerator);
        let beat_offset = bar_offset + u64::from(self.beat.saturating_sub(1));
        let raw_ms =
            beat_offset * beat_ms + (u64::from(self.tick) * beat_ms) / u64::from(TICKS_PER_BEAT);
        let lead_ms = u64::from(self.lead_beats) * beat_ms;
        raw_ms.saturating_sub(lead_ms)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedCueTiming {
    pub cue_id: String,
    pub target_bus_id: String,
    pub start_ms: u64,
    pub end_ms: u64,
    pub priority: u8,
    pub category: CueCategory,
    pub phrase: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueOverlapConflict {
    pub bus_id: String,
    pub first_cue_id: String,
    pub second_cue_id: String,
    pub overlap_ms: u64,
    pub winner_cue_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueTimelinePlan {
    pub events: Vec<ResolvedCueTiming>,
    pub overlaps: Vec<CueOverlapConflict>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CueSeparationMode {
    SplitClickLeftGuideRight,
    DualMonoSeparated,
    DiscreteMultiOut,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueDuckingRule {
    pub rule_id: String,
    pub trigger_bus_id: String,
    pub target_bus_id: String,
    pub attenuation_db_centi: i32,
    pub attack_ms: u32,
    pub release_ms: u32,
    pub enabled: bool,
}

impl CueDuckingRule {
    pub fn new(
        rule_id: impl Into<String>,
        trigger_bus_id: impl Into<String>,
        target_bus_id: impl Into<String>,
        attenuation_db_centi: i32,
        attack_ms: u32,
        release_ms: u32,
    ) -> Result<Self, CueBusError> {
        let rule_id = rule_id.into();
        let trigger_bus_id = trigger_bus_id.into();
        let target_bus_id = target_bus_id.into();
        validate_non_empty(&rule_id, "闪避规则标识")?;
        validate_non_empty(&trigger_bus_id, "闪避触发总线")?;
        validate_non_empty(&target_bus_id, "闪避目标总线")?;
        if !(0..=MAX_DUCK_ATTENUATION_DB_CENTI).contains(&attenuation_db_centi) {
            return Err(CueBusError::InvalidDuckAttenuation {
                attenuation_db_centi,
            });
        }
        Ok(Self {
            rule_id,
            trigger_bus_id,
            target_bus_id,
            attenuation_db_centi,
            attack_ms,
            release_ms,
            enabled: true,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PerformerSafetyPolicy {
    pub hearing_ceiling_db_centi: i32,
    pub separation_mode: CueSeparationMode,
    pub require_physical_output_for_cue: bool,
    pub max_click_guide_delta_db_centi: i32,
}

impl PerformerSafetyPolicy {
    pub fn new(
        hearing_ceiling_db_centi: i32,
        separation_mode: CueSeparationMode,
        require_physical_output_for_cue: bool,
        max_click_guide_delta_db_centi: i32,
    ) -> Result<Self, CueBusError> {
        if !(-6_000..=0).contains(&hearing_ceiling_db_centi) {
            return Err(CueBusError::InvalidHearingCeiling {
                ceiling_db_centi: hearing_ceiling_db_centi,
            });
        }
        Ok(Self {
            hearing_ceiling_db_centi,
            separation_mode,
            require_physical_output_for_cue,
            max_click_guide_delta_db_centi: max_click_guide_delta_db_centi.abs(),
        })
    }

    pub fn stage_default() -> Self {
        Self {
            hearing_ceiling_db_centi: DEFAULT_HEARING_CEILING_DB_CENTI,
            separation_mode: CueSeparationMode::DiscreteMultiOut,
            require_physical_output_for_cue: true,
            max_click_guide_delta_db_centi: 1_200,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditSeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditFindingCode {
    DirectLeakToAudience,
    TransitiveLeakToAudience,
    PhysicalChannelOverlap,
    RoutingCycleDetected,
    CueDuckingHitsAudienceBus,
    HearingCeilingExceeded,
    ClickGuidePanCollision,
    ClickGuideGainImbalance,
    MissingCuePhysicalOutput,
    CueOverlapConflict,
    MissingClickSpec,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditFinding {
    pub code: AuditFindingCode,
    pub severity: AuditSeverity,
    pub message_zh: String,
    pub related_bus_ids: Vec<String>,
    pub route_chain: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemediationAction {
    DisableRoute {
        route_id: String,
        reason_zh: String,
    },
    ReassignPhysicalOutput {
        bus_id: String,
        suggested: OutputAssignment,
        reason_zh: String,
    },
    DisableDuckingRule {
        rule_id: String,
        reason_zh: String,
    },
    ClampBusGain {
        bus_id: String,
        target_gain_db_centi: i32,
        reason_zh: String,
    },
    ApplySplitPan {
        click_bus_id: String,
        guide_bus_id: String,
        reason_zh: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IsolationAuditReport {
    pub passed: bool,
    pub critical_count: usize,
    pub warning_count: usize,
    pub info_count: usize,
    pub findings: Vec<AuditFinding>,
    pub remediation_actions: Vec<RemediationAction>,
    pub restricted_bus_ids: BTreeSet<String>,
    pub audience_bus_ids: BTreeSet<String>,
    pub isolated_cue_bus_ids: BTreeSet<String>,
    pub leaked_cue_bus_ids: BTreeSet<String>,
    pub fingerprint: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputIsolationMatrix {
    pub channel_owners: BTreeMap<u16, BTreeSet<String>>,
    pub conflicted_channels: BTreeSet<u16>,
    pub audience_channels: BTreeSet<u16>,
    pub cue_channels: BTreeSet<u16>,
}

#[derive(Debug, Clone)]
pub struct CueBusIsolationEngine {
    buses: BTreeMap<String, BusEndpoint>,
    routes: BTreeMap<String, RouteEdge>,
    click_specs: BTreeMap<String, ClickTrackSpec>,
    cues: BTreeMap<String, VoiceGuideCueEvent>,
    ducking_rules: BTreeMap<String, CueDuckingRule>,
    safety_policy: PerformerSafetyPolicy,
}

impl Default for CueBusIsolationEngine {
    fn default() -> Self {
        Self::new(PerformerSafetyPolicy::stage_default())
    }
}

impl CueBusIsolationEngine {
    pub fn new(safety_policy: PerformerSafetyPolicy) -> Self {
        Self {
            buses: BTreeMap::new(),
            routes: BTreeMap::new(),
            click_specs: BTreeMap::new(),
            cues: BTreeMap::new(),
            ducking_rules: BTreeMap::new(),
            safety_policy,
        }
    }

    pub fn register_bus(&mut self, bus: BusEndpoint) -> Result<(), CueBusError> {
        if self.buses.contains_key(&bus.bus_id) {
            return Err(CueBusError::DuplicateBusId { bus_id: bus.bus_id });
        }
        if self.buses.len() >= MAX_BUS_COUNT {
            return Err(CueBusError::CapacityExceeded {
                resource_zh: "总线",
                limit: MAX_BUS_COUNT,
            });
        }
        self.buses.insert(bus.bus_id.clone(), bus);
        Ok(())
    }

    pub fn get_bus(&self, bus_id: &str) -> Option<&BusEndpoint> {
        self.buses.get(bus_id)
    }

    pub fn add_route(&mut self, route: RouteEdge) -> Result<(), CueBusError> {
        if self.routes.contains_key(&route.route_id) {
            return Err(CueBusError::DuplicateRouteId {
                route_id: route.route_id,
            });
        }
        if self.routes.len() >= MAX_ROUTE_COUNT {
            return Err(CueBusError::CapacityExceeded {
                resource_zh: "路由",
                limit: MAX_ROUTE_COUNT,
            });
        }
        if !self.buses.contains_key(&route.source_bus_id) {
            return Err(CueBusError::BusNotFound {
                bus_id: route.source_bus_id,
            });
        }
        if !self.buses.contains_key(&route.target_bus_id) {
            return Err(CueBusError::BusNotFound {
                bus_id: route.target_bus_id,
            });
        }
        self.routes.insert(route.route_id.clone(), route);
        Ok(())
    }

    pub fn set_route_enabled(&mut self, route_id: &str, enabled: bool) -> Result<(), CueBusError> {
        let Some(route) = self.routes.get_mut(route_id) else {
            return Err(CueBusError::RouteNotFound {
                route_id: route_id.to_owned(),
            });
        };
        route.enabled = enabled;
        Ok(())
    }

    pub fn set_click_spec(&mut self, spec: ClickTrackSpec) -> Result<(), CueBusError> {
        let Some(bus) = self.buses.get(&spec.bus_id) else {
            return Err(CueBusError::BusNotFound {
                bus_id: spec.bus_id,
            });
        };
        if bus.role != BusRole::ClickTrack {
            return Err(CueBusError::InvalidCueBusRole {
                bus_id: spec.bus_id,
                role: bus.role,
            });
        }
        self.click_specs.insert(spec.bus_id.clone(), spec);
        Ok(())
    }

    pub fn schedule_cue(&mut self, cue: VoiceGuideCueEvent) -> Result<(), CueBusError> {
        if self.cues.contains_key(&cue.cue_id) {
            return Err(CueBusError::DuplicateCueId { cue_id: cue.cue_id });
        }
        if self.cues.len() >= MAX_CUE_EVENTS {
            return Err(CueBusError::CapacityExceeded {
                resource_zh: "语音提示事件",
                limit: MAX_CUE_EVENTS,
            });
        }
        let Some(bus) = self.buses.get(&cue.target_bus_id) else {
            return Err(CueBusError::BusNotFound {
                bus_id: cue.target_bus_id,
            });
        };
        if bus.role != BusRole::VoiceGuideCue {
            return Err(CueBusError::InvalidCueBusRole {
                bus_id: cue.target_bus_id,
                role: bus.role,
            });
        }
        self.cues.insert(cue.cue_id.clone(), cue);
        Ok(())
    }

    pub fn add_ducking_rule(&mut self, rule: CueDuckingRule) -> Result<(), CueBusError> {
        if self.ducking_rules.contains_key(&rule.rule_id) {
            return Err(CueBusError::DuplicateRuleId {
                rule_id: rule.rule_id,
            });
        }
        if self.ducking_rules.len() >= MAX_DUCKING_RULES {
            return Err(CueBusError::CapacityExceeded {
                resource_zh: "闪避规则",
                limit: MAX_DUCKING_RULES,
            });
        }
        if !self.buses.contains_key(&rule.trigger_bus_id) {
            return Err(CueBusError::BusNotFound {
                bus_id: rule.trigger_bus_id,
            });
        }
        if !self.buses.contains_key(&rule.target_bus_id) {
            return Err(CueBusError::BusNotFound {
                bus_id: rule.target_bus_id,
            });
        }
        self.ducking_rules.insert(rule.rule_id.clone(), rule);
        Ok(())
    }

    pub fn resolve_output_isolation_matrix(&self) -> OutputIsolationMatrix {
        let mut channel_owners: BTreeMap<u16, BTreeSet<String>> = BTreeMap::new();
        let mut audience_channels = BTreeSet::new();
        let mut cue_channels = BTreeSet::new();

        for bus in self.buses.values() {
            for ch in bus.output.channels() {
                channel_owners
                    .entry(ch)
                    .or_default()
                    .insert(bus.bus_id.clone());
                match bus.role.isolation_class() {
                    IsolationClass::AudienceFacing => {
                        audience_channels.insert(ch);
                    }
                    IsolationClass::PerformerOnly | IsolationClass::SyncOnly => {
                        if bus.role.is_restricted_cue_source() {
                            cue_channels.insert(ch);
                        }
                    }
                }
            }
        }

        let conflicted_channels = audience_channels
            .intersection(&cue_channels)
            .copied()
            .collect();

        OutputIsolationMatrix {
            channel_owners,
            conflicted_channels,
            audience_channels,
            cue_channels,
        }
    }

    pub fn plan_cue_timeline(&self, click_bus_id: &str) -> Result<CueTimelinePlan, CueBusError> {
        let Some(click) = self.click_specs.get(click_bus_id) else {
            return Err(CueBusError::BusNotFound {
                bus_id: click_bus_id.to_owned(),
            });
        };
        let mut events: Vec<ResolvedCueTiming> = self
            .cues
            .values()
            .map(|cue| {
                let start_ms = cue.trigger_position_ms(click);
                let end_ms = start_ms.saturating_add(u64::from(cue.duration_ms));
                ResolvedCueTiming {
                    cue_id: cue.cue_id.clone(),
                    target_bus_id: cue.target_bus_id.clone(),
                    start_ms,
                    end_ms,
                    priority: cue.priority,
                    category: cue.category,
                    phrase: cue.phrase.clone(),
                }
            })
            .collect();

        events.sort_by(|a, b| {
            a.target_bus_id
                .cmp(&b.target_bus_id)
                .then_with(|| a.start_ms.cmp(&b.start_ms))
                .then_with(|| b.priority.cmp(&a.priority))
                .then_with(|| a.cue_id.cmp(&b.cue_id))
        });

        let mut overlaps = Vec::new();
        for i in 0..events.len() {
            for j in (i + 1)..events.len() {
                if events[j].target_bus_id != events[i].target_bus_id {
                    break;
                }
                if events[j].start_ms >= events[i].end_ms {
                    break;
                }
                let overlap_end = events[i].end_ms.min(events[j].end_ms);
                let overlap_ms = overlap_end.saturating_sub(events[j].start_ms);
                let winner = if events[j].priority > events[i].priority {
                    events[j].cue_id.clone()
                } else {
                    events[i].cue_id.clone()
                };
                overlaps.push(CueOverlapConflict {
                    bus_id: events[i].target_bus_id.clone(),
                    first_cue_id: events[i].cue_id.clone(),
                    second_cue_id: events[j].cue_id.clone(),
                    overlap_ms,
                    winner_cue_id: winner,
                });
            }
        }

        Ok(CueTimelinePlan { events, overlaps })
    }

    pub fn audit(&self) -> IsolationAuditReport {
        let mut findings = Vec::new();
        let mut remediation_actions = Vec::new();
        let mut restricted_bus_ids = BTreeSet::new();
        let mut audience_bus_ids = BTreeSet::new();
        let mut leaked_cue_bus_ids = BTreeSet::new();

        for bus in self.buses.values() {
            if bus.role.is_restricted_cue_source() {
                restricted_bus_ids.insert(bus.bus_id.clone());
            }
            if bus.role.isolation_class() == IsolationClass::AudienceFacing {
                audience_bus_ids.insert(bus.bus_id.clone());
            }
        }

        let adjacency = self.build_enabled_adjacency();

        for cue_id in &restricted_bus_ids {
            let paths = self.find_leak_paths(cue_id, &audience_bus_ids, &adjacency);
            for (route_chain, bus_chain) in paths {
                leaked_cue_bus_ids.insert(cue_id.clone());
                let is_direct = route_chain.len() == 1;
                let code = if is_direct {
                    AuditFindingCode::DirectLeakToAudience
                } else {
                    AuditFindingCode::TransitiveLeakToAudience
                };
                let target_bus = bus_chain.last().cloned().unwrap_or_default();
                let message_zh = if is_direct {
                    format!("受限提示总线「{cue_id}」直接路由至观众总线「{target_bus}」")
                } else {
                    format!("受限提示总线「{cue_id}」经中继链条间接泄漏至观众总线「{target_bus}」")
                };
                if let Some(first_route) = route_chain.first() {
                    remediation_actions.push(RemediationAction::DisableRoute {
                        route_id: first_route.clone(),
                        reason_zh: format!(
                            "切断从「{cue_id}」到观众总线「{target_bus}」的泄漏路径"
                        ),
                    });
                }
                findings.push(AuditFinding {
                    code,
                    severity: AuditSeverity::Critical,
                    message_zh,
                    related_bus_ids: bus_chain,
                    route_chain,
                });
            }
        }

        let matrix = self.resolve_output_isolation_matrix();
        let mut next_free_channel = self.find_next_free_channel(&matrix.channel_owners);
        for ch in &matrix.conflicted_channels {
            let owners: Vec<String> = matrix
                .channel_owners
                .get(ch)
                .map(|set| set.iter().cloned().collect())
                .unwrap_or_default();
            findings.push(AuditFinding {
                code: AuditFindingCode::PhysicalChannelOverlap,
                severity: AuditSeverity::Critical,
                message_zh: format!("物理输出通道 {ch} 同时被观众总线与节拍/提示总线占用"),
                related_bus_ids: owners.clone(),
                route_chain: Vec::new(),
            });
            for owner in owners {
                if let Some(bus) = self.buses.get(&owner)
                    && bus.role.is_restricted_cue_source()
                {
                    let suggested = match bus.output {
                        OutputAssignment::Mono { .. } => {
                            let assigned = next_free_channel;
                            next_free_channel = next_free_channel.saturating_add(1);
                            OutputAssignment::Mono { channel: assigned }
                        }
                        OutputAssignment::StereoPair { .. } => {
                            let left = next_free_channel;
                            let right = next_free_channel.saturating_add(1);
                            next_free_channel = next_free_channel.saturating_add(2);
                            OutputAssignment::StereoPair { left, right }
                        }
                        OutputAssignment::Unassigned => OutputAssignment::Unassigned,
                    };
                    if suggested != OutputAssignment::Unassigned && suggested.validate().is_ok() {
                        remediation_actions.push(RemediationAction::ReassignPhysicalOutput {
                            bus_id: owner,
                            suggested,
                            reason_zh: format!("避开与观众总线冲突的物理输出通道 {ch}"),
                        });
                    }
                }
            }
        }

        for cycle in self.detect_cycles(&adjacency) {
            if let Some(last_route) = cycle.last() {
                remediation_actions.push(RemediationAction::DisableRoute {
                    route_id: last_route.clone(),
                    reason_zh: "打断路由反馈环路".to_owned(),
                });
            }
            findings.push(AuditFinding {
                code: AuditFindingCode::RoutingCycleDetected,
                severity: AuditSeverity::Critical,
                message_zh: format!("检测到路由反馈环路（包含 {} 条路由）", cycle.len()),
                related_bus_ids: Vec::new(),
                route_chain: cycle,
            });
        }

        for rule in self.ducking_rules.values() {
            if !rule.enabled {
                continue;
            }
            let trigger_is_cue = self
                .buses
                .get(&rule.trigger_bus_id)
                .is_some_and(|b| b.role.is_restricted_cue_source());
            let target_is_audience = self
                .buses
                .get(&rule.target_bus_id)
                .is_some_and(|b| b.role.isolation_class() == IsolationClass::AudienceFacing);
            if trigger_is_cue && target_is_audience {
                findings.push(AuditFinding {
                    code: AuditFindingCode::CueDuckingHitsAudienceBus,
                    severity: AuditSeverity::Critical,
                    message_zh: format!(
                        "闪避规则「{}」允许提示总线「{}」压低观众总线「{}」电平",
                        rule.rule_id, rule.trigger_bus_id, rule.target_bus_id
                    ),
                    related_bus_ids: vec![rule.trigger_bus_id.clone(), rule.target_bus_id.clone()],
                    route_chain: Vec::new(),
                });
                remediation_actions.push(RemediationAction::DisableDuckingRule {
                    rule_id: rule.rule_id.clone(),
                    reason_zh: "禁止乐手提示信号对观众总线触发侧链闪避".to_owned(),
                });
            }
        }

        self.audit_performer_safety(&mut findings, &mut remediation_actions);
        self.audit_cue_schedule(&mut findings);

        let isolated_cue_bus_ids: BTreeSet<String> = restricted_bus_ids
            .difference(&leaked_cue_bus_ids)
            .cloned()
            .collect();

        let mut critical_count = 0usize;
        let mut warning_count = 0usize;
        let mut info_count = 0usize;
        for f in &findings {
            match f.severity {
                AuditSeverity::Critical => critical_count += 1,
                AuditSeverity::Warning => warning_count += 1,
                AuditSeverity::Info => info_count += 1,
            }
        }

        let fingerprint = self.compute_fingerprint(critical_count, warning_count, info_count);

        IsolationAuditReport {
            passed: critical_count == 0,
            critical_count,
            warning_count,
            info_count,
            findings,
            remediation_actions,
            restricted_bus_ids,
            audience_bus_ids,
            isolated_cue_bus_ids,
            leaked_cue_bus_ids,
            fingerprint,
        }
    }

    pub fn apply_safe_remediation(&mut self) -> IsolationAuditReport {
        let initial = self.audit();
        for action in initial.remediation_actions {
            match action {
                RemediationAction::DisableRoute { route_id, .. } => {
                    if let Some(route) = self.routes.get_mut(&route_id) {
                        route.enabled = false;
                    }
                }
                RemediationAction::ReassignPhysicalOutput {
                    bus_id, suggested, ..
                } => {
                    if let Some(bus) = self.buses.get_mut(&bus_id)
                        && suggested.validate().is_ok()
                    {
                        bus.output = suggested;
                    }
                }
                RemediationAction::DisableDuckingRule { rule_id, .. } => {
                    if let Some(rule) = self.ducking_rules.get_mut(&rule_id) {
                        rule.enabled = false;
                    }
                }
                RemediationAction::ClampBusGain {
                    bus_id,
                    target_gain_db_centi,
                    ..
                } => {
                    if let Some(bus) = self.buses.get_mut(&bus_id) {
                        bus.gain_db_centi = target_gain_db_centi;
                    }
                }
                RemediationAction::ApplySplitPan {
                    click_bus_id,
                    guide_bus_id,
                    ..
                } => {
                    if let Some(click_bus) = self.buses.get_mut(&click_bus_id) {
                        click_bus.pan_permille = -1000;
                    }
                    if let Some(guide_bus) = self.buses.get_mut(&guide_bus_id) {
                        guide_bus.pan_permille = 1000;
                    }
                }
            }
        }
        self.audit()
    }

    pub fn ensure_isolated(&self) -> Result<IsolationAuditReport, CueBusError> {
        let report = self.audit();
        if report.critical_count > 0 {
            return Err(CueBusError::AuditBlocked {
                critical_count: report.critical_count,
            });
        }
        Ok(report)
    }

    pub fn emergency_mute_all_cue_buses(&mut self) -> Vec<String> {
        let mut muted_ids = Vec::new();
        for bus in self.buses.values_mut() {
            if bus.role.is_restricted_cue_source() && !bus.muted {
                bus.muted = true;
                muted_ids.push(bus.bus_id.clone());
            }
        }
        muted_ids
    }

    fn audit_performer_safety(
        &self,
        findings: &mut Vec<AuditFinding>,
        remediation_actions: &mut Vec<RemediationAction>,
    ) {
        let mut click_buses = Vec::new();
        let mut guide_buses = Vec::new();

        for bus in self.buses.values() {
            if bus.role.is_restricted_cue_source() {
                if self.safety_policy.require_physical_output_for_cue
                    && bus.output == OutputAssignment::Unassigned
                {
                    findings.push(AuditFinding {
                        code: AuditFindingCode::MissingCuePhysicalOutput,
                        severity: AuditSeverity::Warning,
                        message_zh: format!("受限总线「{}」尚未分配独立物理输出通道", bus.bus_id),
                        related_bus_ids: vec![bus.bus_id.clone()],
                        route_chain: Vec::new(),
                    });
                }
                if bus.gain_db_centi > self.safety_policy.hearing_ceiling_db_centi {
                    findings.push(AuditFinding {
                        code: AuditFindingCode::HearingCeilingExceeded,
                        severity: AuditSeverity::Warning,
                        message_zh: format!(
                            "总线「{}」增益 {} 超过乐手听力保护上限 {}",
                            bus.bus_id,
                            bus.gain_db_centi,
                            self.safety_policy.hearing_ceiling_db_centi
                        ),
                        related_bus_ids: vec![bus.bus_id.clone()],
                        route_chain: Vec::new(),
                    });
                    remediation_actions.push(RemediationAction::ClampBusGain {
                        bus_id: bus.bus_id.clone(),
                        target_gain_db_centi: self.safety_policy.hearing_ceiling_db_centi,
                        reason_zh: "限制监听总线增益至安全上限".to_owned(),
                    });
                }
            }
            if bus.role == BusRole::ClickTrack {
                click_buses.push(bus);
                if !self.click_specs.contains_key(&bus.bus_id) {
                    findings.push(AuditFinding {
                        code: AuditFindingCode::MissingClickSpec,
                        severity: AuditSeverity::Info,
                        message_zh: format!("节拍器总线「{}」尚未绑定速度与拍号规范", bus.bus_id),
                        related_bus_ids: vec![bus.bus_id.clone()],
                        route_chain: Vec::new(),
                    });
                }
            }
            if bus.role == BusRole::VoiceGuideCue {
                guide_buses.push(bus);
            }
        }

        for click_bus in &click_buses {
            for guide_bus in &guide_buses {
                let delta = (click_bus.gain_db_centi - guide_bus.gain_db_centi).abs();
                if delta > self.safety_policy.max_click_guide_delta_db_centi {
                    findings.push(AuditFinding {
                        code: AuditFindingCode::ClickGuideGainImbalance,
                        severity: AuditSeverity::Warning,
                        message_zh: format!(
                            "节拍器「{}」与语音提示「{}」增益差 {} 超过阈值 {}",
                            click_bus.bus_id,
                            guide_bus.bus_id,
                            delta,
                            self.safety_policy.max_click_guide_delta_db_centi
                        ),
                        related_bus_ids: vec![click_bus.bus_id.clone(), guide_bus.bus_id.clone()],
                        route_chain: Vec::new(),
                    });
                }
                if self.safety_policy.separation_mode == CueSeparationMode::SplitClickLeftGuideRight
                    && click_bus.output == guide_bus.output
                    && click_bus.output != OutputAssignment::Unassigned
                    && (click_bus.pan_permille > -900 || guide_bus.pan_permille < 900)
                {
                    findings.push(AuditFinding {
                        code: AuditFindingCode::ClickGuidePanCollision,
                        severity: AuditSeverity::Warning,
                        message_zh: format!(
                            "同对立体声输出下节拍器「{}」与语音提示「{}」未严格执行极左/极右声像分离",
                            click_bus.bus_id, guide_bus.bus_id
                        ),
                        related_bus_ids: vec![click_bus.bus_id.clone(), guide_bus.bus_id.clone()],
                        route_chain: Vec::new(),
                    });
                    remediation_actions.push(RemediationAction::ApplySplitPan {
                        click_bus_id: click_bus.bus_id.clone(),
                        guide_bus_id: guide_bus.bus_id.clone(),
                        reason_zh: "自动将节拍器置于极左、语音提示置于极右".to_owned(),
                    });
                }
            }
        }
    }

    fn audit_cue_schedule(&self, findings: &mut Vec<AuditFinding>) {
        if self.cues.is_empty() {
            return;
        }
        let Some((first_click_id, _)) = self.click_specs.iter().next() else {
            return;
        };
        if let Ok(plan) = self.plan_cue_timeline(first_click_id) {
            for overlap in plan.overlaps {
                findings.push(AuditFinding {
                    code: AuditFindingCode::CueOverlapConflict,
                    severity: AuditSeverity::Warning,
                    message_zh: format!(
                        "语音提示「{}」与「{}」在总线「{}」上重叠 {} 毫秒，保留优先项「{}」",
                        overlap.first_cue_id,
                        overlap.second_cue_id,
                        overlap.bus_id,
                        overlap.overlap_ms,
                        overlap.winner_cue_id
                    ),
                    related_bus_ids: vec![overlap.bus_id],
                    route_chain: Vec::new(),
                });
            }
        }
    }

    fn build_enabled_adjacency(&self) -> BTreeMap<String, Vec<(String, String)>> {
        let mut adj: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
        for route in self.routes.values() {
            if !route.enabled {
                continue;
            }
            adj.entry(route.source_bus_id.clone())
                .or_default()
                .push((route.route_id.clone(), route.target_bus_id.clone()));
        }
        adj
    }

    fn find_leak_paths(
        &self,
        start_bus: &str,
        audience_buses: &BTreeSet<String>,
        adjacency: &BTreeMap<String, Vec<(String, String)>>,
    ) -> Vec<(Vec<String>, Vec<String>)> {
        let mut results = Vec::new();
        let mut queue: VecDeque<(String, Vec<String>, Vec<String>)> = VecDeque::new();
        queue.push_back((start_bus.to_owned(), Vec::new(), vec![start_bus.to_owned()]));
        let mut visited_edges: BTreeSet<String> = BTreeSet::new();

        while let Some((curr, route_chain, bus_chain)) = queue.pop_front() {
            let Some(edges) = adjacency.get(&curr) else {
                continue;
            };
            for (route_id, next_bus) in edges {
                let mut next_routes = route_chain.clone();
                next_routes.push(route_id.clone());
                let mut next_buses = bus_chain.clone();
                next_buses.push(next_bus.clone());

                if audience_buses.contains(next_bus) {
                    results.push((next_routes, next_buses));
                    continue;
                }
                if bus_chain.contains(next_bus) {
                    continue;
                }
                if visited_edges.insert(route_id.clone()) {
                    queue.push_back((next_bus.clone(), next_routes, next_buses));
                }
            }
        }
        results
    }

    fn detect_cycles(
        &self,
        adjacency: &BTreeMap<String, Vec<(String, String)>>,
    ) -> Vec<Vec<String>> {
        let mut color: BTreeMap<String, u8> = BTreeMap::new();
        let mut route_stack: Vec<String> = Vec::new();
        let mut node_stack: Vec<String> = Vec::new();
        let mut cycles = Vec::new();

        let nodes: Vec<String> = self.buses.keys().cloned().collect();
        for node in nodes {
            if color.get(&node).copied().unwrap_or(0) == 0 {
                dfs_cycle(
                    &node,
                    adjacency,
                    &mut color,
                    &mut node_stack,
                    &mut route_stack,
                    &mut cycles,
                );
            }
        }
        cycles
    }

    fn find_next_free_channel(&self, owners: &BTreeMap<u16, BTreeSet<String>>) -> u16 {
        let mut ch = 1u16;
        while ch <= MAX_PHYSICAL_CHANNELS {
            if !owners.contains_key(&ch) && !owners.contains_key(&(ch.saturating_add(1))) {
                return ch;
            }
            ch = ch.saturating_add(1);
        }
        MAX_PHYSICAL_CHANNELS
    }

    fn compute_fingerprint(&self, critical: usize, warning: usize, info: usize) -> String {
        let mut hash = FNV_OFFSET_BASIS;
        for bus in self.buses.values() {
            hash = fnv_update(hash, bus.bus_id.as_bytes());
            hash = fnv_update(hash, &[bus.role as u8, u8::from(bus.muted)]);
            for ch in bus.output.channels() {
                hash = fnv_update(hash, &ch.to_le_bytes());
            }
        }
        for route in self.routes.values() {
            hash = fnv_update(hash, route.route_id.as_bytes());
            hash = fnv_update(hash, route.source_bus_id.as_bytes());
            hash = fnv_update(hash, route.target_bus_id.as_bytes());
            hash = fnv_update(hash, &[u8::from(route.enabled)]);
        }
        hash = fnv_update(hash, &critical.to_le_bytes());
        hash = fnv_update(hash, &warning.to_le_bytes());
        hash = fnv_update(hash, &info.to_le_bytes());
        format!("cue-bus-v1:{hash:016x}")
    }
}

fn dfs_cycle(
    node: &str,
    adjacency: &BTreeMap<String, Vec<(String, String)>>,
    color: &mut BTreeMap<String, u8>,
    node_stack: &mut Vec<String>,
    route_stack: &mut Vec<String>,
    cycles: &mut Vec<Vec<String>>,
) {
    color.insert(node.to_owned(), 1);
    node_stack.push(node.to_owned());

    if let Some(edges) = adjacency.get(node) {
        for (route_id, next) in edges {
            let next_color = color.get(next).copied().unwrap_or(0);
            if next_color == 0 {
                route_stack.push(route_id.clone());
                dfs_cycle(next, adjacency, color, node_stack, route_stack, cycles);
                route_stack.pop();
            } else if next_color == 1
                && let Some(pos) = node_stack.iter().position(|n| n == next)
            {
                let mut cycle_routes = route_stack[pos..].to_vec();
                cycle_routes.push(route_id.clone());
                cycles.push(cycle_routes);
            }
        }
    }

    node_stack.pop();
    color.insert(node.to_owned(), 2);
}

fn fnv_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn validate_non_empty(value: &str, field_zh: &'static str) -> Result<(), CueBusError> {
    if value.trim().is_empty() {
        return Err(CueBusError::EmptyIdentifier { field_zh });
    }
    Ok(())
}

fn validate_channel(channel: u16) -> Result<(), CueBusError> {
    if channel == 0 || channel > MAX_PHYSICAL_CHANNELS {
        return Err(CueBusError::InvalidChannelRange {
            channel,
            max: MAX_PHYSICAL_CHANNELS,
        });
    }
    Ok(())
}

fn validate_gain(gain_db_centi: i32) -> Result<(), CueBusError> {
    if !(MIN_GAIN_DB_CENTI..=MAX_GAIN_DB_CENTI).contains(&gain_db_centi) {
        return Err(CueBusError::InvalidGainRange { gain_db_centi });
    }
    Ok(())
}

fn validate_pan(pan_permille: i16) -> Result<(), CueBusError> {
    if !(-1000..=1000).contains(&pan_permille) {
        return Err(CueBusError::InvalidPan { pan_permille });
    }
    Ok(())
}

fn is_valid_time_signature(numerator: u8, denominator: u8) -> bool {
    if numerator == 0 || numerator > 32 {
        return false;
    }
    matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32)
}

#[cfg(test)]
mod tests;
