use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const MANIFEST_HEADER: &str = "BT_SAFETY_LATCH_MANIFEST_V1";
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_HOLD_MS: u32 = 100;
const MAX_HOLD_MS: u32 = 10_000;
const MIN_DOUBLE_TAP_MS: u32 = 120;
const MAX_DOUBLE_TAP_MS: u32 = 5_000;
const MIN_CONFIRM_TIMEOUT_MS: u32 = 500;
const MAX_CONFIRM_TIMEOUT_MS: u32 = 60_000;
const MIN_OVERRIDE_TTL_MS: u32 = 1_000;
const MAX_OVERRIDE_TTL_MS: u32 = 600_000;
const MIN_CLICK_FREE_FADE_MS: u32 = 2;
const MAX_FADE_DURATION_MS: u32 = 30_000;
const MAX_TAIL_SILENCE_MS: u32 = 5_000;
const SILENCE_GAIN_EPSILON: f64 = 1e-6;
const MIN_DB_FLOOR: f64 = -120.0;
const MAX_NOMINAL_DB: f64 = 12.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SafetyLatchError {
    InvalidParameter(String),
    EmptyIdentifier(String),
    DuplicateStem(String),
    StemNotFound(String),
    DuplicateGroup(String),
    GroupNotFound(String),
    ClockRegressed { previous_ms: u64, supplied_ms: u64 },
    UnauthorizedRole { required: String, actual: String },
    LatchBlocked(String),
    PendingNotFound(String),
    TokenMismatch { expected: u64, actual: u64 },
    SameRoleSecondApproval(String),
    EmergencyLocked(String),
    ManifestCorrupted(String),
    ChecksumMismatch { expected: String, actual: String },
    InvariantViolation(String),
}

impl fmt::Display for SafetyLatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidParameter(msg) => write!(f, "参数无效：{msg}"),
            Self::EmptyIdentifier(field) => write!(f, "标识字段不能为空：{field}"),
            Self::DuplicateStem(id) => write!(f, "伴奏分轨已存在，禁止重复注册：{id}"),
            Self::StemNotFound(id) => write!(f, "未找到指定的伴奏分轨：{id}"),
            Self::DuplicateGroup(id) => write!(f, "伴奏分组已存在，禁止重复创建：{id}"),
            Self::GroupNotFound(id) => write!(f, "未找到指定的伴奏分组：{id}"),
            Self::ClockRegressed {
                previous_ms,
                supplied_ms,
            } => write!(
                f,
                "演出时钟不允许倒退：当前 {previous_ms} 毫秒，输入 {supplied_ms} 毫秒"
            ),
            Self::UnauthorizedRole { required, actual } => {
                write!(f, "操作角色权限不足：至少需要 {required}，当前为 {actual}")
            }
            Self::LatchBlocked(msg) => write!(f, "防误触安全锁已拦截静音请求：{msg}"),
            Self::PendingNotFound(id) => write!(f, "分轨当前没有待确认的静音请求：{id}"),
            Self::TokenMismatch { expected, actual } => {
                write!(f, "确认令牌不匹配：期望 {expected}，实际 {actual}")
            }
            Self::SameRoleSecondApproval(role) => {
                write!(f, "双人复核必须由不同角色完成，当前重复角色为：{role}")
            }
            Self::EmergencyLocked(msg) => write!(f, "紧急锁定保护生效，已拒绝操作：{msg}"),
            Self::ManifestCorrupted(msg) => write!(f, "清单格式损坏，无法解析：{msg}"),
            Self::ChecksumMismatch { expected, actual } => {
                write!(f, "清单校验和不一致：期望 {expected}，实际 {actual}")
            }
            Self::InvariantViolation(msg) => write!(f, "状态不变量校验失败：{msg}"),
        }
    }
}

impl Error for SafetyLatchError {}

pub type SafetyLatchResult<T> = Result<T, SafetyLatchError>;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StemId(String);

impl StemId {
    pub fn new(raw: &str) -> SafetyLatchResult<Self> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(SafetyLatchError::EmptyIdentifier("分轨标识".to_string()));
        }
        if trimmed.contains('|') || trimmed.contains('\n') || trimmed.contains('\r') {
            return Err(SafetyLatchError::InvalidParameter(
                "分轨标识不能包含竖线或换行符".to_string(),
            ));
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for StemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GroupId(String);

impl GroupId {
    pub fn new(raw: &str) -> SafetyLatchResult<Self> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(SafetyLatchError::EmptyIdentifier("分组标识".to_string()));
        }
        if trimmed.contains('|') || trimmed.contains('\n') || trimmed.contains('\r') {
            return Err(SafetyLatchError::InvalidParameter(
                "分组标识不能包含竖线或换行符".to_string(),
            ));
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for GroupId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OperatorRole {
    AutomatedShowControl,
    StageTech,
    MonitorEngineer,
    FohEngineer,
    MusicDirector,
}

impl OperatorRole {
    pub fn privilege_rank(self) -> u8 {
        match self {
            Self::AutomatedShowControl => 1,
            Self::StageTech => 2,
            Self::MonitorEngineer => 3,
            Self::FohEngineer => 4,
            Self::MusicDirector => 5,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AutomatedShowControl => "自动播控",
            Self::StageTech => "舞台技师",
            Self::MonitorEngineer => "返听工程师",
            Self::FohEngineer => "主扩工程师",
            Self::MusicDirector => "音乐总监",
        }
    }

    pub fn meets(self, required: Self) -> bool {
        self.privilege_rank() >= required.privilege_rank()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StemRole {
    ClickTrack,
    GuideCue,
    TimecodeLtc,
    Drums,
    Bass,
    Keys,
    SynthPad,
    BackingVocal,
    SfxStinger,
    Custom,
}

impl StemRole {
    pub fn is_sync_critical(self) -> bool {
        matches!(self, Self::ClickTrack | Self::GuideCue | Self::TimecodeLtc)
    }

    pub fn is_timecode(self) -> bool {
        matches!(self, Self::TimecodeLtc)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ClickTrack => "节拍器轨",
            Self::GuideCue => "提示音轨",
            Self::TimecodeLtc => "时间码轨",
            Self::Drums => "鼓组伴奏",
            Self::Bass => "贝斯伴奏",
            Self::Keys => "键盘伴奏",
            Self::SynthPad => "合成器铺底",
            Self::BackingVocal => "和声伴唱",
            Self::SfxStinger => "音效转场",
            Self::Custom => "自定义伴奏",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProtectionLevel {
    Standard,
    ShowCritical,
    NeverAutoMute,
}

impl ProtectionLevel {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Standard => "标准保护",
            Self::ShowCritical => "演出关键",
            Self::NeverAutoMute => "禁止自动静音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LatchMode {
    Unlocked,
    PressAndHold,
    DoubleTapConfirm,
    ModifierPlusTap,
    TwoPersonRule,
    HardLocked,
}

impl LatchMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Unlocked => "未锁定",
            Self::PressAndHold => "长按解锁",
            Self::DoubleTapConfirm => "双击确认",
            Self::ModifierPlusTap => "组合键确认",
            Self::TwoPersonRule => "双人复核",
            Self::HardLocked => "硬锁定",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MuteState {
    Active,
    PendingConfirm,
    FadingOut,
    Muted,
    FadingIn,
    EmergencySilenced,
    FaultIsolated,
}

impl MuteState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Active => "播放中",
            Self::PendingConfirm => "待确认静音",
            Self::FadingOut => "淡出中",
            Self::Muted => "已静音",
            Self::FadingIn => "淡入中",
            Self::EmergencySilenced => "紧急静音",
            Self::FaultIsolated => "故障隔离",
        }
    }

    pub fn is_audible(self) -> bool {
        matches!(
            self,
            Self::Active | Self::PendingConfirm | Self::FadingOut | Self::FadingIn
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FadeCurve {
    Linear,
    EqualPowerSine,
    Exponential,
    SCurveSmoothstep,
    CosineRaised,
}

impl FadeCurve {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性",
            Self::EqualPowerSine => "等功率正弦",
            Self::Exponential => "指数衰减",
            Self::SCurveSmoothstep => "平滑 S 曲线",
            Self::CosineRaised => "升余弦",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FadeDirection {
    FadeOut,
    FadeIn,
    EmergencyKill,
}

impl FadeDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FadeOut => "静音淡出",
            Self::FadeIn => "恢复淡入",
            Self::EmergencyKill => "紧急淡出",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TriggerSource {
    UiClick,
    HardwareFader,
    MidiCc,
    OscCommand,
    FootSwitch,
    AutomationLane,
    PanicButton,
}

impl TriggerSource {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::UiClick => "界面点击",
            Self::HardwareFader => "硬件推子",
            Self::MidiCc => "MIDI 控制",
            Self::OscCommand => "OSC 指令",
            Self::FootSwitch => "脚踏开关",
            Self::AutomationLane => "自动化包络",
            Self::PanicButton => "紧急按钮",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScopeSelection {
    SingleStem,
    StemGroup,
    AllMusicStemsKeepClick,
    AllExceptTimecode,
    GlobalPanicAll,
}

impl ScopeSelection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::SingleStem => "单个分轨",
            Self::StemGroup => "指定分组",
            Self::AllMusicStemsKeepClick => "全部音乐分轨（保留节拍与提示）",
            Self::AllExceptTimecode => "除时间码外全部分轨",
            Self::GlobalPanicAll => "全局紧急全静音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClickFreeGrade {
    StudioClean,
    LiveSafe,
    RiskyStep,
}

impl ClickFreeGrade {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StudioClean => "录音室级无爆音",
            Self::LiveSafe => "现场安全无爆音",
            Self::RiskyStep => "存在台阶爆音风险",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditAction {
    RegisterStem,
    CreateGroup,
    AssignGroup,
    SetShowLive,
    SetLatchMode,
    ArmOverride,
    RevokeOverride,
    MuteBlocked,
    MutePending,
    MuteConfirmed,
    UnmuteStarted,
    FadeCompleted,
    EmergencyTriggered,
    EmergencyRecovered,
}

impl AuditAction {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::RegisterStem => "注册分轨",
            Self::CreateGroup => "创建分组",
            Self::AssignGroup => "分配分组",
            Self::SetShowLive => "切换演出状态",
            Self::SetLatchMode => "更新安全锁模式",
            Self::ArmOverride => "启用限时越权",
            Self::RevokeOverride => "撤销限时越权",
            Self::MuteBlocked => "拦截静音请求",
            Self::MutePending => "进入待确认",
            Self::MuteConfirmed => "确认静音淡出",
            Self::UnmuteStarted => "开始恢复淡入",
            Self::FadeCompleted => "淡变完成",
            Self::EmergencyTriggered => "触发紧急淡出",
            Self::EmergencyRecovered => "从紧急静音恢复",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FadeSpec {
    pub curve: FadeCurve,
    pub duration_ms: u32,
    pub tail_silence_ms: u32,
    pub zero_crossing_snap: bool,
    pub min_step_gain_delta: f64,
}

impl FadeSpec {
    pub fn new(
        curve: FadeCurve,
        duration_ms: u32,
        tail_silence_ms: u32,
        zero_crossing_snap: bool,
        min_step_gain_delta: f64,
    ) -> SafetyLatchResult<Self> {
        let spec = Self {
            curve,
            duration_ms,
            tail_silence_ms,
            zero_crossing_snap,
            min_step_gain_delta,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> SafetyLatchResult<()> {
        if self.duration_ms < MIN_CLICK_FREE_FADE_MS || self.duration_ms > MAX_FADE_DURATION_MS {
            return Err(SafetyLatchError::InvalidParameter(format!(
                "淡变时长必须在 {MIN_CLICK_FREE_FADE_MS} 至 {MAX_FADE_DURATION_MS} 毫秒之间，当前为 {}",
                self.duration_ms
            )));
        }
        if self.tail_silence_ms > MAX_TAIL_SILENCE_MS {
            return Err(SafetyLatchError::InvalidParameter(format!(
                "尾音静默保持时长不能超过 {MAX_TAIL_SILENCE_MS} 毫秒，当前为 {}",
                self.tail_silence_ms
            )));
        }
        if !self.min_step_gain_delta.is_finite()
            || self.min_step_gain_delta <= 0.0
            || self.min_step_gain_delta > 1.0
        {
            return Err(SafetyLatchError::InvalidParameter(
                "最小增益步进阈值必须位于 (0.0, 1.0] 区间内".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LatchPolicy {
    pub mode: LatchMode,
    pub hold_required_ms: u32,
    pub double_tap_window_ms: u32,
    pub confirm_timeout_ms: u32,
    pub override_ttl_ms: u32,
    pub allow_hardware_bypass: bool,
    pub allow_panic_bypass: bool,
    pub min_role: OperatorRole,
    pub mute_fade: FadeSpec,
    pub unmute_fade: FadeSpec,
    pub panic_fade: FadeSpec,
}

impl LatchPolicy {
    pub fn standard_music_policy() -> Self {
        Self {
            mode: LatchMode::DoubleTapConfirm,
            hold_required_ms: 800,
            double_tap_window_ms: 1_200,
            confirm_timeout_ms: 5_000,
            override_ttl_ms: 30_000,
            allow_hardware_bypass: false,
            allow_panic_bypass: true,
            min_role: OperatorRole::StageTech,
            mute_fade: FadeSpec {
                curve: FadeCurve::EqualPowerSine,
                duration_ms: 45,
                tail_silence_ms: 10,
                zero_crossing_snap: true,
                min_step_gain_delta: 0.005,
            },
            unmute_fade: FadeSpec {
                curve: FadeCurve::SCurveSmoothstep,
                duration_ms: 60,
                tail_silence_ms: 0,
                zero_crossing_snap: true,
                min_step_gain_delta: 0.005,
            },
            panic_fade: FadeSpec {
                curve: FadeCurve::CosineRaised,
                duration_ms: 18,
                tail_silence_ms: 20,
                zero_crossing_snap: true,
                min_step_gain_delta: 0.02,
            },
        }
    }

    pub fn sync_critical_policy() -> Self {
        Self {
            mode: LatchMode::PressAndHold,
            hold_required_ms: 1_500,
            double_tap_window_ms: 1_000,
            confirm_timeout_ms: 6_000,
            override_ttl_ms: 15_000,
            allow_hardware_bypass: false,
            allow_panic_bypass: true,
            min_role: OperatorRole::MonitorEngineer,
            mute_fade: FadeSpec {
                curve: FadeCurve::SCurveSmoothstep,
                duration_ms: 30,
                tail_silence_ms: 10,
                zero_crossing_snap: true,
                min_step_gain_delta: 0.005,
            },
            unmute_fade: FadeSpec {
                curve: FadeCurve::SCurveSmoothstep,
                duration_ms: 40,
                tail_silence_ms: 0,
                zero_crossing_snap: true,
                min_step_gain_delta: 0.005,
            },
            panic_fade: FadeSpec {
                curve: FadeCurve::EqualPowerSine,
                duration_ms: 12,
                tail_silence_ms: 10,
                zero_crossing_snap: true,
                min_step_gain_delta: 0.02,
            },
        }
    }

    pub fn timecode_hard_locked_policy() -> Self {
        Self {
            mode: LatchMode::HardLocked,
            hold_required_ms: 2_500,
            double_tap_window_ms: 1_000,
            confirm_timeout_ms: 8_000,
            override_ttl_ms: 10_000,
            allow_hardware_bypass: false,
            allow_panic_bypass: false,
            min_role: OperatorRole::FohEngineer,
            mute_fade: FadeSpec {
                curve: FadeCurve::Linear,
                duration_ms: 20,
                tail_silence_ms: 0,
                zero_crossing_snap: true,
                min_step_gain_delta: 0.01,
            },
            unmute_fade: FadeSpec {
                curve: FadeCurve::Linear,
                duration_ms: 20,
                tail_silence_ms: 0,
                zero_crossing_snap: true,
                min_step_gain_delta: 0.01,
            },
            panic_fade: FadeSpec {
                curve: FadeCurve::Linear,
                duration_ms: 10,
                tail_silence_ms: 0,
                zero_crossing_snap: true,
                min_step_gain_delta: 0.02,
            },
        }
    }

    pub fn validate(&self) -> SafetyLatchResult<()> {
        if self.hold_required_ms < MIN_HOLD_MS || self.hold_required_ms > MAX_HOLD_MS {
            return Err(SafetyLatchError::InvalidParameter(format!(
                "长按阈值必须在 {MIN_HOLD_MS} 至 {MAX_HOLD_MS} 毫秒之间，当前为 {}",
                self.hold_required_ms
            )));
        }
        if self.double_tap_window_ms < MIN_DOUBLE_TAP_MS
            || self.double_tap_window_ms > MAX_DOUBLE_TAP_MS
        {
            return Err(SafetyLatchError::InvalidParameter(format!(
                "双击确认窗口必须在 {MIN_DOUBLE_TAP_MS} 至 {MAX_DOUBLE_TAP_MS} 毫秒之间，当前为 {}",
                self.double_tap_window_ms
            )));
        }
        if self.confirm_timeout_ms < MIN_CONFIRM_TIMEOUT_MS
            || self.confirm_timeout_ms > MAX_CONFIRM_TIMEOUT_MS
        {
            return Err(SafetyLatchError::InvalidParameter(format!(
                "确认超时必须在 {MIN_CONFIRM_TIMEOUT_MS} 至 {MAX_CONFIRM_TIMEOUT_MS} 毫秒之间，当前为 {}",
                self.confirm_timeout_ms
            )));
        }
        if self.override_ttl_ms < MIN_OVERRIDE_TTL_MS || self.override_ttl_ms > MAX_OVERRIDE_TTL_MS
        {
            return Err(SafetyLatchError::InvalidParameter(format!(
                "越权有效期必须在 {MIN_OVERRIDE_TTL_MS} 至 {MAX_OVERRIDE_TTL_MS} 毫秒之间，当前为 {}",
                self.override_ttl_ms
            )));
        }
        self.mute_fade.validate()?;
        self.unmute_fade.validate()?;
        self.panic_fade.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActiveFade {
    pub direction: FadeDirection,
    pub curve: FadeCurve,
    pub start_gain: f64,
    pub end_gain: f64,
    pub start_ms: u64,
    pub duration_ms: u32,
    pub elapsed_ms: u32,
    pub zero_crossing_snap: bool,
}

impl ActiveFade {
    pub fn progress(&self) -> f64 {
        if self.duration_ms == 0 {
            return 1.0;
        }
        let ratio = (self.elapsed_ms as f64) / (self.duration_ms as f64);
        ratio.clamp(0.0, 1.0)
    }

    pub fn current_gain(&self) -> f64 {
        evaluate_fade_gain(self.start_gain, self.end_gain, self.curve, self.progress())
    }

    pub fn is_complete(&self) -> bool {
        self.elapsed_ms >= self.duration_ms
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingMuteRequest {
    pub token: u64,
    pub source: TriggerSource,
    pub first_role: OperatorRole,
    pub requested_ms: u64,
    pub expires_ms: u64,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StemRecord {
    pub id: StemId,
    pub label: String,
    pub role: StemRole,
    pub protection: ProtectionLevel,
    pub group_id: Option<GroupId>,
    pub policy: LatchPolicy,
    pub state: MuteState,
    pub nominal_gain_db: f64,
    pub current_gain_linear: f64,
    pub target_gain_linear: f64,
    pub active_fade: Option<ActiveFade>,
    pub pending_request: Option<PendingMuteRequest>,
    pub last_tap_ms: Option<u64>,
    pub override_expires_ms: Option<u64>,
    pub muted_count: u64,
    pub blocked_attempt_count: u64,
    pub panic_count: u64,
    pub pre_panic_state: Option<MuteState>,
    pub pre_panic_gain_linear: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StemGroupRecord {
    pub id: GroupId,
    pub label: String,
    pub member_stems: BTreeSet<StemId>,
    pub linked_mute: bool,
    pub group_policy: Option<LatchPolicy>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MuteInteraction {
    SingleTap,
    Hold { held_ms: u32 },
    ModifierTap { modifier_held: bool },
    ConfirmToken { token: u64 },
    PanicBypass,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MuteDecision {
    StartedFade {
        stem_id: StemId,
        duration_ms: u32,
        curve: FadeCurve,
        start_gain: f64,
    },
    PendingConfirmation {
        stem_id: StemId,
        token: u64,
        expires_ms: u64,
        message: String,
    },
    Blocked {
        stem_id: StemId,
        reason: String,
    },
    AlreadyMuted {
        stem_id: StemId,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct FadePlan {
    pub direction: FadeDirection,
    pub curve: FadeCurve,
    pub total_samples: usize,
    pub duration_ms: u32,
    pub sample_rate_hz: u32,
    pub peak_step_delta: f64,
    pub grade: ClickFreeGrade,
    pub checkpoints: Vec<(f64, f64)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BufferFadeOutcome {
    pub processed_samples: usize,
    pub start_gain: f64,
    pub end_gain: f64,
    pub max_adjacent_delta: f64,
    pub snapped_sample_index: Option<usize>,
    pub zero_crossings_seen: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PanicReport {
    pub scope: ScopeSelection,
    pub affected_stems: Vec<StemId>,
    pub preserved_stems: Vec<StemId>,
    pub fade_duration_ms: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecoveryReport {
    pub recovered_stems: Vec<StemId>,
    pub remained_muted_stems: Vec<StemId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupMuteReport {
    pub group_id: GroupId,
    pub faded_stems: Vec<StemId>,
    pub pending_stems: Vec<StemId>,
    pub blocked_stems: Vec<(StemId, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEntry {
    pub seq: u64,
    pub timestamp_ms: u64,
    pub action: AuditAction,
    pub stem_id: Option<StemId>,
    pub role: OperatorRole,
    pub source: TriggerSource,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafetyMetrics {
    pub total_stems: usize,
    pub active_stems: usize,
    pub pending_stems: usize,
    pub fading_stems: usize,
    pub muted_stems: usize,
    pub panic_silenced_stems: usize,
    pub hard_locked_stems: usize,
    pub total_blocked_attempts: u64,
    pub total_mutes_confirmed: u64,
    pub total_panic_events: u64,
    pub audit_entries: usize,
    pub show_live: bool,
    pub panic_active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestSummary {
    pub header: String,
    pub sample_rate_hz: u32,
    pub show_live: bool,
    pub stem_count: usize,
    pub group_count: usize,
    pub checksum_hex: String,
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() || db <= MIN_DB_FLOOR {
        return 0.0;
    }
    let clamped = db.clamp(MIN_DB_FLOOR, MAX_NOMINAL_DB);
    10.0_f64.powf(clamped / 20.0)
}

pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= SILENCE_GAIN_EPSILON {
        return MIN_DB_FLOOR;
    }
    (20.0 * linear.log10()).clamp(MIN_DB_FLOOR, MAX_NOMINAL_DB)
}

pub fn evaluate_fade_progress(curve: FadeCurve, t: f64) -> f64 {
    let clamped = if t.is_finite() {
        t.clamp(0.0, 1.0)
    } else {
        0.0
    };
    match curve {
        FadeCurve::Linear => clamped,
        FadeCurve::EqualPowerSine => (clamped * std::f64::consts::FRAC_PI_2).sin(),
        FadeCurve::Exponential => {
            let k = 4.0;
            let num = (k * clamped).exp() - 1.0;
            let den = k.exp() - 1.0;
            (num / den).clamp(0.0, 1.0)
        }
        FadeCurve::SCurveSmoothstep => clamped * clamped * (3.0 - 2.0 * clamped),
        FadeCurve::CosineRaised => 0.5 * (1.0 - (std::f64::consts::PI * clamped).cos()),
    }
}

pub fn evaluate_fade_gain(start: f64, end: f64, curve: FadeCurve, t: f64) -> f64 {
    let shaped = evaluate_fade_progress(curve, t);
    let safe_start = if start.is_finite() {
        start.max(0.0)
    } else {
        0.0
    };
    let safe_end = if end.is_finite() { end.max(0.0) } else { 0.0 };
    safe_start + (safe_end - safe_start) * shaped
}

pub fn build_fade_plan(
    spec: &FadeSpec,
    direction: FadeDirection,
    start_gain: f64,
    end_gain: f64,
    sample_rate_hz: u32,
) -> SafetyLatchResult<FadePlan> {
    spec.validate()?;
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(SafetyLatchError::InvalidParameter(format!(
            "采样率必须在 {MIN_SAMPLE_RATE_HZ} 至 {MAX_SAMPLE_RATE_HZ} Hz 之间，当前为 {sample_rate_hz}"
        )));
    }
    let total_samples =
        ((sample_rate_hz as u64) * (spec.duration_ms as u64) / 1_000).max(1) as usize;
    let steps = 8usize;
    let mut checkpoints = Vec::with_capacity(steps + 1);
    let mut prev = start_gain.max(0.0);
    let mut peak_step_delta = 0.0_f64;
    for idx in 0..=steps {
        let t = (idx as f64) / (steps as f64);
        let gain = evaluate_fade_gain(start_gain, end_gain, spec.curve, t);
        if idx > 0 {
            let delta = (gain - prev).abs();
            if delta > peak_step_delta {
                peak_step_delta = delta;
            }
        }
        prev = gain;
        checkpoints.push((t, gain));
    }
    let approx_sample_delta = (start_gain - end_gain).abs() / (total_samples as f64);
    let grade = if spec.duration_ms >= 20 && approx_sample_delta <= 0.002 {
        ClickFreeGrade::StudioClean
    } else if spec.duration_ms >= 8 && approx_sample_delta <= 0.01 {
        ClickFreeGrade::LiveSafe
    } else {
        ClickFreeGrade::RiskyStep
    };
    Ok(FadePlan {
        direction,
        curve: spec.curve,
        total_samples,
        duration_ms: spec.duration_ms,
        sample_rate_hz,
        peak_step_delta,
        grade,
        checkpoints,
    })
}

pub fn apply_fade_to_buffer(
    samples: &mut [f64],
    start_gain: f64,
    end_gain: f64,
    curve: FadeCurve,
    zero_crossing_snap: bool,
) -> BufferFadeOutcome {
    if samples.is_empty() {
        return BufferFadeOutcome {
            processed_samples: 0,
            start_gain,
            end_gain,
            max_adjacent_delta: 0.0,
            snapped_sample_index: None,
            zero_crossings_seen: 0,
        };
    }
    let len = samples.len();
    let mut zero_crossings_seen = 0usize;
    let mut snapped_sample_index: Option<usize> = None;
    let mut prev_raw = samples[0];
    let mut prev_out = prev_raw * start_gain.max(0.0);
    let mut max_adjacent_delta = 0.0_f64;
    let mut snapped = false;
    samples[0] = prev_out;
    for (idx, sample) in samples.iter_mut().enumerate().skip(1) {
        let raw = *sample;
        let crossed = (prev_raw <= 0.0 && raw >= 0.0) || (prev_raw >= 0.0 && raw <= 0.0);
        if crossed {
            zero_crossings_seen += 1;
        }
        prev_raw = raw;
        let t = (idx as f64) / ((len - 1) as f64);
        let gain = if snapped {
            end_gain.max(0.0)
        } else {
            let computed = evaluate_fade_gain(start_gain, end_gain, curve, t);
            if zero_crossing_snap && crossed && end_gain <= SILENCE_GAIN_EPSILON && t >= 0.75 {
                snapped = true;
                snapped_sample_index = Some(idx);
                0.0
            } else {
                computed
            }
        };
        let out = raw * gain;
        let delta = (out - prev_out).abs();
        if delta > max_adjacent_delta {
            max_adjacent_delta = delta;
        }
        prev_out = out;
        *sample = out;
    }
    BufferFadeOutcome {
        processed_samples: len,
        start_gain,
        end_gain,
        max_adjacent_delta,
        snapped_sample_index,
        zero_crossings_seen,
    }
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for byte in bytes {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn sanitize_text(raw: &str) -> String {
    raw.replace('|', "/").replace('\n', " ").replace('\r', " ")
}

pub struct BackingTrackSafetyLatchController {
    sample_rate_hz: u32,
    current_ms: u64,
    show_live: bool,
    panic_active: bool,
    last_panic_scope: Option<ScopeSelection>,
    stems: BTreeMap<StemId, StemRecord>,
    groups: BTreeMap<GroupId, StemGroupRecord>,
    audit_log: Vec<AuditEntry>,
    next_token: u64,
    next_audit_seq: u64,
}

impl BackingTrackSafetyLatchController {
    pub fn new(sample_rate_hz: u32) -> SafetyLatchResult<Self> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
            return Err(SafetyLatchError::InvalidParameter(format!(
                "采样率必须在 {MIN_SAMPLE_RATE_HZ} 至 {MAX_SAMPLE_RATE_HZ} Hz 之间，当前为 {sample_rate_hz}"
            )));
        }
        Ok(Self {
            sample_rate_hz,
            current_ms: 0,
            show_live: false,
            panic_active: false,
            last_panic_scope: None,
            stems: BTreeMap::new(),
            groups: BTreeMap::new(),
            audit_log: Vec::new(),
            next_token: 1,
            next_audit_seq: 1,
        })
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn current_ms(&self) -> u64 {
        self.current_ms
    }

    pub fn is_show_live(&self) -> bool {
        self.show_live
    }

    pub fn is_panic_active(&self) -> bool {
        self.panic_active
    }

    pub fn last_panic_scope(&self) -> Option<ScopeSelection> {
        self.last_panic_scope
    }

    pub fn get_stem(&self, stem_id: &StemId) -> Option<&StemRecord> {
        self.stems.get(stem_id)
    }

    pub fn get_group(&self, group_id: &GroupId) -> Option<&StemGroupRecord> {
        self.groups.get(group_id)
    }

    pub fn audit_log(&self) -> &[AuditEntry] {
        &self.audit_log
    }

    pub fn register_stem(
        &mut self,
        id: StemId,
        label: &str,
        role: StemRole,
        protection: ProtectionLevel,
        nominal_gain_db: f64,
        policy: LatchPolicy,
    ) -> SafetyLatchResult<()> {
        if self.stems.contains_key(&id) {
            return Err(SafetyLatchError::DuplicateStem(id.to_string()));
        }
        if !nominal_gain_db.is_finite()
            || !(MIN_DB_FLOOR..=MAX_NOMINAL_DB).contains(&nominal_gain_db)
        {
            return Err(SafetyLatchError::InvalidParameter(format!(
                "标称增益必须在 {MIN_DB_FLOOR} 至 {MAX_NOMINAL_DB} dB 之间"
            )));
        }
        policy.validate()?;
        let nominal_linear = db_to_linear(nominal_gain_db);
        let record = StemRecord {
            id: id.clone(),
            label: sanitize_text(label.trim()),
            role,
            protection,
            group_id: None,
            policy,
            state: MuteState::Active,
            nominal_gain_db,
            current_gain_linear: nominal_linear,
            target_gain_linear: nominal_linear,
            active_fade: None,
            pending_request: None,
            last_tap_ms: None,
            override_expires_ms: None,
            muted_count: 0,
            blocked_attempt_count: 0,
            panic_count: 0,
            pre_panic_state: None,
            pre_panic_gain_linear: None,
        };
        self.stems.insert(id.clone(), record);
        self.record_audit(
            AuditAction::RegisterStem,
            Some(id),
            OperatorRole::FohEngineer,
            TriggerSource::UiClick,
            format!("注册伴奏分轨：{}", role.label_zh()),
        );
        Ok(())
    }

    pub fn create_group(
        &mut self,
        id: GroupId,
        label: &str,
        linked_mute: bool,
        group_policy: Option<LatchPolicy>,
    ) -> SafetyLatchResult<()> {
        if self.groups.contains_key(&id) {
            return Err(SafetyLatchError::DuplicateGroup(id.to_string()));
        }
        if let Some(policy) = &group_policy {
            policy.validate()?;
        }
        self.groups.insert(
            id.clone(),
            StemGroupRecord {
                id: id.clone(),
                label: sanitize_text(label.trim()),
                member_stems: BTreeSet::new(),
                linked_mute,
                group_policy,
            },
        );
        self.record_audit(
            AuditAction::CreateGroup,
            None,
            OperatorRole::FohEngineer,
            TriggerSource::UiClick,
            format!("创建伴奏分组：{}", id.as_str()),
        );
        Ok(())
    }

    pub fn assign_stem_to_group(
        &mut self,
        stem_id: &StemId,
        group_id: &GroupId,
    ) -> SafetyLatchResult<()> {
        if !self.groups.contains_key(group_id) {
            return Err(SafetyLatchError::GroupNotFound(group_id.to_string()));
        }
        let previous_group = {
            let stem = self
                .stems
                .get_mut(stem_id)
                .ok_or_else(|| SafetyLatchError::StemNotFound(stem_id.to_string()))?;
            stem.group_id.replace(group_id.clone())
        };
        if let Some(old_id) = previous_group
            && let Some(old_group) = self.groups.get_mut(&old_id)
        {
            old_group.member_stems.remove(stem_id);
        }
        if let Some(new_group) = self.groups.get_mut(group_id) {
            new_group.member_stems.insert(stem_id.clone());
        }
        self.record_audit(
            AuditAction::AssignGroup,
            Some(stem_id.clone()),
            OperatorRole::FohEngineer,
            TriggerSource::UiClick,
            format!("加入分组：{}", group_id.as_str()),
        );
        Ok(())
    }

    pub fn set_show_live(&mut self, live: bool, role: OperatorRole) -> SafetyLatchResult<()> {
        if !role.meets(OperatorRole::FohEngineer) {
            return Err(SafetyLatchError::UnauthorizedRole {
                required: OperatorRole::FohEngineer.label_zh().to_string(),
                actual: role.label_zh().to_string(),
            });
        }
        self.show_live = live;
        self.record_audit(
            AuditAction::SetShowLive,
            None,
            role,
            TriggerSource::UiClick,
            if live {
                "进入正式演出模式".to_string()
            } else {
                "退出正式演出模式".to_string()
            },
        );
        Ok(())
    }

    pub fn set_stem_latch_mode(
        &mut self,
        stem_id: &StemId,
        mode: LatchMode,
        role: OperatorRole,
    ) -> SafetyLatchResult<()> {
        let stem = self
            .stems
            .get_mut(stem_id)
            .ok_or_else(|| SafetyLatchError::StemNotFound(stem_id.to_string()))?;
        if !role.meets(stem.policy.min_role) {
            return Err(SafetyLatchError::UnauthorizedRole {
                required: stem.policy.min_role.label_zh().to_string(),
                actual: role.label_zh().to_string(),
            });
        }
        stem.policy.mode = mode;
        stem.pending_request = None;
        stem.last_tap_ms = None;
        self.record_audit(
            AuditAction::SetLatchMode,
            Some(stem_id.clone()),
            role,
            TriggerSource::UiClick,
            format!("安全锁切换为：{}", mode.label_zh()),
        );
        Ok(())
    }

    pub fn arm_override(
        &mut self,
        stem_id: &StemId,
        role: OperatorRole,
        now_ms: u64,
    ) -> SafetyLatchResult<u64> {
        self.sync_clock(now_ms)?;
        let expires_ms = {
            let stem = self
                .stems
                .get_mut(stem_id)
                .ok_or_else(|| SafetyLatchError::StemNotFound(stem_id.to_string()))?;
            if !role.meets(stem.policy.min_role) {
                return Err(SafetyLatchError::UnauthorizedRole {
                    required: stem.policy.min_role.label_zh().to_string(),
                    actual: role.label_zh().to_string(),
                });
            }
            let expires = now_ms.saturating_add(stem.policy.override_ttl_ms as u64);
            stem.override_expires_ms = Some(expires);
            expires
        };
        self.record_audit(
            AuditAction::ArmOverride,
            Some(stem_id.clone()),
            role,
            TriggerSource::UiClick,
            format!("启用限时越权至 {expires_ms} 毫秒"),
        );
        Ok(expires_ms)
    }

    pub fn revoke_override(
        &mut self,
        stem_id: &StemId,
        role: OperatorRole,
    ) -> SafetyLatchResult<()> {
        let stem = self
            .stems
            .get_mut(stem_id)
            .ok_or_else(|| SafetyLatchError::StemNotFound(stem_id.to_string()))?;
        if !role.meets(stem.policy.min_role) {
            return Err(SafetyLatchError::UnauthorizedRole {
                required: stem.policy.min_role.label_zh().to_string(),
                actual: role.label_zh().to_string(),
            });
        }
        stem.override_expires_ms = None;
        self.record_audit(
            AuditAction::RevokeOverride,
            Some(stem_id.clone()),
            role,
            TriggerSource::UiClick,
            "已撤销限时越权".to_string(),
        );
        Ok(())
    }

    pub fn request_mute(
        &mut self,
        stem_id: &StemId,
        interaction: MuteInteraction,
        source: TriggerSource,
        role: OperatorRole,
        now_ms: u64,
        reason: &str,
    ) -> SafetyLatchResult<MuteDecision> {
        self.sync_clock(now_ms)?;
        let token_to_issue = self.next_token;
        let decision = {
            let stem = self
                .stems
                .get_mut(stem_id)
                .ok_or_else(|| SafetyLatchError::StemNotFound(stem_id.to_string()))?;

            if matches!(stem.state, MuteState::Muted | MuteState::EmergencySilenced) {
                return Ok(MuteDecision::AlreadyMuted {
                    stem_id: stem_id.clone(),
                });
            }

            if source == TriggerSource::AutomationLane
                && (stem.protection == ProtectionLevel::NeverAutoMute
                    || stem.role.is_sync_critical())
            {
                stem.blocked_attempt_count += 1;
                let msg = "关键伴奏或同步轨禁止自动静音".to_string();
                return Ok(MuteDecision::Blocked {
                    stem_id: stem_id.clone(),
                    reason: msg,
                });
            }

            let override_active = stem
                .override_expires_ms
                .map(|exp| now_ms <= exp)
                .unwrap_or(false);
            let panic_allowed = matches!(interaction, MuteInteraction::PanicBypass)
                && source == TriggerSource::PanicButton
                && stem.policy.allow_panic_bypass;
            let hw_bypass = source == TriggerSource::HardwareFader
                && stem.policy.allow_hardware_bypass
                && role.meets(stem.policy.min_role);

            if !panic_allowed && !role.meets(stem.policy.min_role) {
                stem.blocked_attempt_count += 1;
                return Err(SafetyLatchError::UnauthorizedRole {
                    required: stem.policy.min_role.label_zh().to_string(),
                    actual: role.label_zh().to_string(),
                });
            }

            if override_active || panic_allowed || hw_bypass {
                let fade = if panic_allowed {
                    &stem.policy.panic_fade
                } else {
                    &stem.policy.mute_fade
                };
                let direction = if panic_allowed {
                    FadeDirection::EmergencyKill
                } else {
                    FadeDirection::FadeOut
                };
                let start_gain = stem.current_gain_linear;
                let duration_ms = fade.duration_ms;
                let curve = fade.curve;
                let zero_crossing_snap = fade.zero_crossing_snap;
                stem.active_fade = Some(ActiveFade {
                    direction,
                    curve,
                    start_gain,
                    end_gain: 0.0,
                    start_ms: now_ms,
                    duration_ms,
                    elapsed_ms: 0,
                    zero_crossing_snap,
                });
                stem.target_gain_linear = 0.0;
                stem.state = MuteState::FadingOut;
                stem.pending_request = None;
                stem.last_tap_ms = None;
                stem.muted_count += 1;
                MuteDecision::StartedFade {
                    stem_id: stem_id.clone(),
                    duration_ms,
                    curve,
                    start_gain,
                }
            } else {
                match stem.policy.mode {
                    LatchMode::Unlocked => start_stem_fade_out(stem, now_ms),
                    LatchMode::PressAndHold => match interaction {
                        MuteInteraction::Hold { held_ms }
                            if held_ms >= stem.policy.hold_required_ms =>
                        {
                            start_stem_fade_out(stem, now_ms)
                        }
                        MuteInteraction::Hold { held_ms } => {
                            stem.blocked_attempt_count += 1;
                            MuteDecision::Blocked {
                                stem_id: stem_id.clone(),
                                reason: format!(
                                    "长按时间不足：需要 {} 毫秒，当前 {} 毫秒",
                                    stem.policy.hold_required_ms, held_ms
                                ),
                            }
                        }
                        _ => {
                            stem.blocked_attempt_count += 1;
                            MuteDecision::Blocked {
                                stem_id: stem_id.clone(),
                                reason: format!(
                                    "当前处于长按解锁模式，必须长按至少 {} 毫秒",
                                    stem.policy.hold_required_ms
                                ),
                            }
                        }
                    },
                    LatchMode::DoubleTapConfirm => {
                        if let Some(first_ms) = stem.last_tap_ms
                            && now_ms.saturating_sub(first_ms)
                                <= (stem.policy.double_tap_window_ms as u64)
                        {
                            start_stem_fade_out(stem, now_ms)
                        } else {
                            let expires_ms =
                                now_ms.saturating_add(stem.policy.double_tap_window_ms as u64);
                            stem.last_tap_ms = Some(now_ms);
                            stem.pending_request = Some(PendingMuteRequest {
                                token: token_to_issue,
                                source,
                                first_role: role,
                                requested_ms: now_ms,
                                expires_ms,
                                reason: sanitize_text(reason),
                            });
                            stem.state = MuteState::PendingConfirm;
                            MuteDecision::PendingConfirmation {
                                stem_id: stem_id.clone(),
                                token: token_to_issue,
                                expires_ms,
                                message: format!(
                                    "请在 {} 毫秒内再次确认静音",
                                    stem.policy.double_tap_window_ms
                                ),
                            }
                        }
                    }
                    LatchMode::ModifierPlusTap => match interaction {
                        MuteInteraction::ModifierTap {
                            modifier_held: true,
                        } => start_stem_fade_out(stem, now_ms),
                        _ => {
                            stem.blocked_attempt_count += 1;
                            MuteDecision::Blocked {
                                stem_id: stem_id.clone(),
                                reason: "必须同时按住安全组合键才能执行静音".to_string(),
                            }
                        }
                    },
                    LatchMode::TwoPersonRule => match interaction {
                        MuteInteraction::ConfirmToken { token } => {
                            let pending = stem.pending_request.clone().ok_or_else(|| {
                                SafetyLatchError::PendingNotFound(stem_id.to_string())
                            })?;
                            if pending.token != token {
                                return Err(SafetyLatchError::TokenMismatch {
                                    expected: pending.token,
                                    actual: token,
                                });
                            }
                            if pending.first_role == role {
                                return Err(SafetyLatchError::SameRoleSecondApproval(
                                    role.label_zh().to_string(),
                                ));
                            }
                            start_stem_fade_out(stem, now_ms)
                        }
                        _ => {
                            let expires_ms =
                                now_ms.saturating_add(stem.policy.confirm_timeout_ms as u64);
                            stem.pending_request = Some(PendingMuteRequest {
                                token: token_to_issue,
                                source,
                                first_role: role,
                                requested_ms: now_ms,
                                expires_ms,
                                reason: sanitize_text(reason),
                            });
                            stem.state = MuteState::PendingConfirm;
                            MuteDecision::PendingConfirmation {
                                stem_id: stem_id.clone(),
                                token: token_to_issue,
                                expires_ms,
                                message: "已发起双人复核静音请求，等待另一角色确认".to_string(),
                            }
                        }
                    },
                    LatchMode::HardLocked => {
                        stem.blocked_attempt_count += 1;
                        MuteDecision::Blocked {
                            stem_id: stem_id.clone(),
                            reason: "分轨处于硬锁定状态，请先启用限时越权".to_string(),
                        }
                    }
                }
            }
        };

        if matches!(decision, MuteDecision::PendingConfirmation { .. }) {
            self.next_token += 1;
            self.record_audit(
                AuditAction::MutePending,
                Some(stem_id.clone()),
                role,
                source,
                "静音请求进入待确认状态".to_string(),
            );
        } else if matches!(decision, MuteDecision::StartedFade { .. }) {
            self.record_audit(
                AuditAction::MuteConfirmed,
                Some(stem_id.clone()),
                role,
                source,
                sanitize_text(reason),
            );
        } else if let MuteDecision::Blocked {
            reason: ref block_reason,
            ..
        } = decision
        {
            self.record_audit(
                AuditAction::MuteBlocked,
                Some(stem_id.clone()),
                role,
                source,
                block_reason.clone(),
            );
        }
        Ok(decision)
    }

    pub fn request_group_mute(
        &mut self,
        group_id: &GroupId,
        interaction: MuteInteraction,
        source: TriggerSource,
        role: OperatorRole,
        now_ms: u64,
        reason: &str,
    ) -> SafetyLatchResult<GroupMuteReport> {
        self.sync_clock(now_ms)?;
        let members: Vec<StemId> = self
            .groups
            .get(group_id)
            .ok_or_else(|| SafetyLatchError::GroupNotFound(group_id.to_string()))?
            .member_stems
            .iter()
            .cloned()
            .collect();
        let mut faded_stems = Vec::new();
        let mut pending_stems = Vec::new();
        let mut blocked_stems = Vec::new();
        for stem_id in members {
            let protect_block = self
                .stems
                .get(&stem_id)
                .map(|s| {
                    s.protection == ProtectionLevel::NeverAutoMute
                        && !matches!(interaction, MuteInteraction::PanicBypass)
                })
                .unwrap_or(false);
            if protect_block {
                if let Some(stem) = self.stems.get_mut(&stem_id) {
                    stem.blocked_attempt_count += 1;
                }
                blocked_stems.push((stem_id, "分轨受禁止自动静音保护".to_string()));
                continue;
            }
            match self.request_mute(&stem_id, interaction.clone(), source, role, now_ms, reason)? {
                MuteDecision::StartedFade { .. } | MuteDecision::AlreadyMuted { .. } => {
                    faded_stems.push(stem_id);
                }
                MuteDecision::PendingConfirmation { .. } => pending_stems.push(stem_id),
                MuteDecision::Blocked { reason: why, .. } => blocked_stems.push((stem_id, why)),
            }
        }
        Ok(GroupMuteReport {
            group_id: group_id.clone(),
            faded_stems,
            pending_stems,
            blocked_stems,
        })
    }

    pub fn request_unmute(
        &mut self,
        stem_id: &StemId,
        source: TriggerSource,
        role: OperatorRole,
        now_ms: u64,
    ) -> SafetyLatchResult<FadePlan> {
        self.sync_clock(now_ms)?;
        let (spec, start_gain, nominal_linear) = {
            let stem = self
                .stems
                .get_mut(stem_id)
                .ok_or_else(|| SafetyLatchError::StemNotFound(stem_id.to_string()))?;
            if !role.meets(stem.policy.min_role) {
                return Err(SafetyLatchError::UnauthorizedRole {
                    required: stem.policy.min_role.label_zh().to_string(),
                    actual: role.label_zh().to_string(),
                });
            }
            let target = db_to_linear(stem.nominal_gain_db);
            let start = stem.current_gain_linear;
            let spec = stem.policy.unmute_fade.clone();
            stem.active_fade = Some(ActiveFade {
                direction: FadeDirection::FadeIn,
                curve: spec.curve,
                start_gain: start,
                end_gain: target,
                start_ms: now_ms,
                duration_ms: spec.duration_ms,
                elapsed_ms: 0,
                zero_crossing_snap: spec.zero_crossing_snap,
            });
            stem.target_gain_linear = target;
            stem.state = MuteState::FadingIn;
            stem.pending_request = None;
            stem.last_tap_ms = None;
            (spec, start, target)
        };
        let plan = build_fade_plan(
            &spec,
            FadeDirection::FadeIn,
            start_gain,
            nominal_linear,
            self.sample_rate_hz,
        )?;
        self.record_audit(
            AuditAction::UnmuteStarted,
            Some(stem_id.clone()),
            role,
            source,
            format!("开始平滑淡入，时长 {} 毫秒", spec.duration_ms),
        );
        Ok(plan)
    }

    pub fn trigger_panic_fade(
        &mut self,
        scope: ScopeSelection,
        target_stem: Option<&StemId>,
        target_group: Option<&GroupId>,
        source: TriggerSource,
        role: OperatorRole,
        now_ms: u64,
        reason: &str,
    ) -> SafetyLatchResult<PanicReport> {
        self.sync_clock(now_ms)?;
        let candidate_ids: Vec<StemId> = match scope {
            ScopeSelection::SingleStem => {
                let id = target_stem.ok_or_else(|| {
                    SafetyLatchError::InvalidParameter("单轨紧急淡出必须提供分轨标识".to_string())
                })?;
                if !self.stems.contains_key(id) {
                    return Err(SafetyLatchError::StemNotFound(id.to_string()));
                }
                vec![id.clone()]
            }
            ScopeSelection::StemGroup => {
                let gid = target_group.ok_or_else(|| {
                    SafetyLatchError::InvalidParameter("分组紧急淡出必须提供分组标识".to_string())
                })?;
                self.groups
                    .get(gid)
                    .ok_or_else(|| SafetyLatchError::GroupNotFound(gid.to_string()))?
                    .member_stems
                    .iter()
                    .cloned()
                    .collect()
            }
            ScopeSelection::AllMusicStemsKeepClick
            | ScopeSelection::AllExceptTimecode
            | ScopeSelection::GlobalPanicAll => self.stems.keys().cloned().collect(),
        };

        let mut affected_stems = Vec::new();
        let mut preserved_stems = Vec::new();
        let mut max_fade_ms = 0u32;

        for stem_id in candidate_ids {
            let should_preserve = match self.stems.get(&stem_id) {
                Some(stem) => match scope {
                    ScopeSelection::AllMusicStemsKeepClick => {
                        stem.role == StemRole::ClickTrack
                            || stem.role == StemRole::GuideCue
                            || stem.role.is_timecode()
                    }
                    ScopeSelection::AllExceptTimecode => stem.role.is_timecode(),
                    ScopeSelection::GlobalPanicAll => !stem.policy.allow_panic_bypass,
                    ScopeSelection::SingleStem | ScopeSelection::StemGroup => {
                        !stem.policy.allow_panic_bypass
                    }
                },
                None => true,
            };

            if should_preserve {
                preserved_stems.push(stem_id);
                continue;
            }

            if let Some(stem) = self.stems.get_mut(&stem_id) {
                if stem.pre_panic_state.is_none() {
                    stem.pre_panic_state = Some(stem.state);
                    stem.pre_panic_gain_linear = Some(stem.current_gain_linear);
                }
                let duration_ms = stem.policy.panic_fade.duration_ms;
                if duration_ms > max_fade_ms {
                    max_fade_ms = duration_ms;
                }
                let start_gain = stem.current_gain_linear;
                stem.active_fade = Some(ActiveFade {
                    direction: FadeDirection::EmergencyKill,
                    curve: stem.policy.panic_fade.curve,
                    start_gain,
                    end_gain: 0.0,
                    start_ms: now_ms,
                    duration_ms,
                    elapsed_ms: 0,
                    zero_crossing_snap: stem.policy.panic_fade.zero_crossing_snap,
                });
                stem.target_gain_linear = 0.0;
                stem.state = MuteState::FadingOut;
                stem.pending_request = None;
                stem.last_tap_ms = None;
                stem.panic_count += 1;
                affected_stems.push(stem_id);
            }
        }

        if !affected_stems.is_empty() {
            self.panic_active = true;
            self.last_panic_scope = Some(scope);
        }

        self.record_audit(
            AuditAction::EmergencyTriggered,
            None,
            role,
            source,
            format!(
                "范围：{}，受影响 {} 轨，保留 {} 轨，原因：{}",
                scope.label_zh(),
                affected_stems.len(),
                preserved_stems.len(),
                sanitize_text(reason)
            ),
        );

        Ok(PanicReport {
            scope,
            affected_stems,
            preserved_stems,
            fade_duration_ms: max_fade_ms,
        })
    }

    pub fn recover_from_panic(
        &mut self,
        role: OperatorRole,
        now_ms: u64,
        subset: Option<&[StemId]>,
    ) -> SafetyLatchResult<RecoveryReport> {
        self.sync_clock(now_ms)?;
        if !role.meets(OperatorRole::FohEngineer) {
            return Err(SafetyLatchError::UnauthorizedRole {
                required: OperatorRole::FohEngineer.label_zh().to_string(),
                actual: role.label_zh().to_string(),
            });
        }
        let target_ids: Vec<StemId> = match subset {
            Some(ids) => ids.to_vec(),
            None => self.stems.keys().cloned().collect(),
        };
        let mut recovered_stems = Vec::new();
        let mut remained_muted_stems = Vec::new();

        for stem_id in target_ids {
            if let Some(stem) = self.stems.get_mut(&stem_id)
                && let Some(prev_state) = stem.pre_panic_state.take()
            {
                let prev_gain = stem.pre_panic_gain_linear.take().unwrap_or(0.0);
                if prev_state.is_audible() && prev_gain > SILENCE_GAIN_EPSILON {
                    let start_gain = stem.current_gain_linear;
                    stem.active_fade = Some(ActiveFade {
                        direction: FadeDirection::FadeIn,
                        curve: stem.policy.unmute_fade.curve,
                        start_gain,
                        end_gain: prev_gain,
                        start_ms: now_ms,
                        duration_ms: stem.policy.unmute_fade.duration_ms,
                        elapsed_ms: 0,
                        zero_crossing_snap: stem.policy.unmute_fade.zero_crossing_snap,
                    });
                    stem.target_gain_linear = prev_gain;
                    stem.state = MuteState::FadingIn;
                    recovered_stems.push(stem_id);
                } else {
                    stem.state = MuteState::Muted;
                    stem.current_gain_linear = 0.0;
                    stem.target_gain_linear = 0.0;
                    stem.active_fade = None;
                    remained_muted_stems.push(stem_id);
                }
            }
        }

        let still_saved = self.stems.values().any(|s| s.pre_panic_state.is_some());
        if !still_saved {
            self.panic_active = false;
        }

        self.record_audit(
            AuditAction::EmergencyRecovered,
            None,
            role,
            TriggerSource::UiClick,
            format!(
                "已恢复淡入 {} 轨，保持静音 {} 轨",
                recovered_stems.len(),
                remained_muted_stems.len()
            ),
        );

        Ok(RecoveryReport {
            recovered_stems,
            remained_muted_stems,
        })
    }

    pub fn advance_clock(&mut self, now_ms: u64) -> SafetyLatchResult<usize> {
        self.sync_clock(now_ms)?;
        let mut completed_fades = Vec::new();
        for (stem_id, stem) in &mut self.stems {
            if let Some(exp) = stem.override_expires_ms
                && now_ms > exp
            {
                stem.override_expires_ms = None;
            }
            if let Some(pending) = &stem.pending_request
                && now_ms > pending.expires_ms
            {
                stem.pending_request = None;
                stem.last_tap_ms = None;
                if stem.state == MuteState::PendingConfirm {
                    stem.state = MuteState::Active;
                }
            }
            if let Some(fade) = &mut stem.active_fade {
                let elapsed = now_ms.saturating_sub(fade.start_ms);
                fade.elapsed_ms = elapsed.min(u32::MAX as u64) as u32;
                stem.current_gain_linear = fade.current_gain();
                if fade.is_complete() {
                    let direction = fade.direction;
                    let end_gain = fade.end_gain;
                    stem.active_fade = None;
                    stem.current_gain_linear = end_gain;
                    stem.state = match direction {
                        FadeDirection::FadeOut => MuteState::Muted,
                        FadeDirection::EmergencyKill => MuteState::EmergencySilenced,
                        FadeDirection::FadeIn => MuteState::Active,
                    };
                    completed_fades.push((stem_id.clone(), direction));
                }
            }
        }
        let count = completed_fades.len();
        for (stem_id, direction) in completed_fades {
            self.record_audit(
                AuditAction::FadeCompleted,
                Some(stem_id),
                OperatorRole::AutomatedShowControl,
                TriggerSource::AutomationLane,
                format!("已完成：{}", direction.label_zh()),
            );
        }
        Ok(count)
    }

    pub fn metrics_snapshot(&self) -> SafetyMetrics {
        let mut active_stems = 0usize;
        let mut pending_stems = 0usize;
        let mut fading_stems = 0usize;
        let mut muted_stems = 0usize;
        let mut panic_silenced_stems = 0usize;
        let mut hard_locked_stems = 0usize;
        let mut total_blocked_attempts = 0u64;
        let mut total_mutes_confirmed = 0u64;
        let mut total_panic_events = 0u64;

        for stem in self.stems.values() {
            match stem.state {
                MuteState::Active => active_stems += 1,
                MuteState::PendingConfirm => pending_stems += 1,
                MuteState::FadingOut | MuteState::FadingIn => fading_stems += 1,
                MuteState::Muted => muted_stems += 1,
                MuteState::EmergencySilenced => panic_silenced_stems += 1,
                MuteState::FaultIsolated => {}
            }
            if stem.policy.mode == LatchMode::HardLocked {
                hard_locked_stems += 1;
            }
            total_blocked_attempts += stem.blocked_attempt_count;
            total_mutes_confirmed += stem.muted_count;
            total_panic_events += stem.panic_count;
        }

        SafetyMetrics {
            total_stems: self.stems.len(),
            active_stems,
            pending_stems,
            fading_stems,
            muted_stems,
            panic_silenced_stems,
            hard_locked_stems,
            total_blocked_attempts,
            total_mutes_confirmed,
            total_panic_events,
            audit_entries: self.audit_log.len(),
            show_live: self.show_live,
            panic_active: self.panic_active,
        }
    }

    pub fn check_invariants(&self) -> Vec<String> {
        let mut issues = Vec::new();
        for (id, stem) in &self.stems {
            if !stem.current_gain_linear.is_finite() || stem.current_gain_linear < 0.0 {
                issues.push(format!("分轨 {id} 当前线性增益非法"));
            }
            if matches!(stem.state, MuteState::Muted | MuteState::EmergencySilenced)
                && stem.current_gain_linear > SILENCE_GAIN_EPSILON
            {
                issues.push(format!("分轨 {id} 已静音但增益未归零"));
            }
            if matches!(stem.state, MuteState::FadingOut | MuteState::FadingIn)
                && stem.active_fade.is_none()
            {
                issues.push(format!("分轨 {id} 处于淡变状态但缺少活动淡变记录"));
            }
            if stem.state == MuteState::PendingConfirm && stem.pending_request.is_none() {
                issues.push(format!("分轨 {id} 处于待确认状态但缺少请求记录"));
            }
            if let Some(gid) = &stem.group_id {
                match self.groups.get(gid) {
                    Some(group) if !group.member_stems.contains(id) => {
                        issues.push(format!("分轨 {id} 与分组 {gid} 的双向索引不一致"));
                    }
                    None => {
                        issues.push(format!("分轨 {id} 引用了不存在的分组 {gid}"));
                    }
                    _ => {}
                }
            }
        }
        issues
    }

    pub fn export_manifest_text(&self) -> String {
        let mut body_lines = Vec::new();
        body_lines.push(format!(
            "META|{}|{}|{}|{}",
            self.sample_rate_hz,
            if self.show_live { 1 } else { 0 },
            self.stems.len(),
            self.groups.len()
        ));
        for group in self.groups.values() {
            body_lines.push(format!(
                "GROUP|{}|{}|{}|{}",
                group.id.as_str(),
                sanitize_text(&group.label),
                if group.linked_mute { 1 } else { 0 },
                group.member_stems.len()
            ));
        }
        for stem in self.stems.values() {
            body_lines.push(format!(
                "STEM|{}|{}|{}|{}|{}|{:.4}",
                stem.id.as_str(),
                sanitize_text(&stem.label),
                stem.role.label_zh(),
                stem.policy.mode.label_zh(),
                stem.state.label_zh(),
                stem.current_gain_linear
            ));
        }
        let payload = body_lines.join("\n");
        let checksum = format!("{:016x}", fnv1a_64(payload.as_bytes()));
        format!("{MANIFEST_HEADER}\n{payload}\nCHECKSUM|{checksum}")
    }

    pub fn verify_manifest_text(text: &str) -> SafetyLatchResult<ManifestSummary> {
        let lines: Vec<&str> = text.lines().collect();
        if lines.len() < 3 {
            return Err(SafetyLatchError::ManifestCorrupted(
                "清单行数不足，缺少头部或校验尾行".to_string(),
            ));
        }
        if lines[0] != MANIFEST_HEADER {
            return Err(SafetyLatchError::ManifestCorrupted(format!(
                "清单头部标识不匹配：{}",
                lines[0]
            )));
        }
        let last = lines[lines.len() - 1];
        let expected_hex = last.strip_prefix("CHECKSUM|").ok_or_else(|| {
            SafetyLatchError::ManifestCorrupted("清单末尾缺少校验和记录".to_string())
        })?;
        let payload = lines[1..lines.len() - 1].join("\n");
        let actual_hex = format!("{:016x}", fnv1a_64(payload.as_bytes()));
        if expected_hex != actual_hex {
            return Err(SafetyLatchError::ChecksumMismatch {
                expected: expected_hex.to_string(),
                actual: actual_hex,
            });
        }
        let meta_parts: Vec<&str> = lines[1].split('|').collect();
        if meta_parts.len() != 5 || meta_parts[0] != "META" {
            return Err(SafetyLatchError::ManifestCorrupted(
                "清单元数据字段格式无效".to_string(),
            ));
        }
        let sample_rate_hz = meta_parts[1]
            .parse::<u32>()
            .map_err(|_| SafetyLatchError::ManifestCorrupted("采样率字段解析失败".to_string()))?;
        let show_live = meta_parts[2] == "1";
        let stem_count = meta_parts[3]
            .parse::<usize>()
            .map_err(|_| SafetyLatchError::ManifestCorrupted("分轨数量字段解析失败".to_string()))?;
        let group_count = meta_parts[4]
            .parse::<usize>()
            .map_err(|_| SafetyLatchError::ManifestCorrupted("分组数量字段解析失败".to_string()))?;
        Ok(ManifestSummary {
            header: MANIFEST_HEADER.to_string(),
            sample_rate_hz,
            show_live,
            stem_count,
            group_count,
            checksum_hex: actual_hex,
        })
    }

    pub fn format_status_summary_zh(&self) -> String {
        let m = self.metrics_snapshot();
        format!(
            "伴奏安全锁状态：共 {} 轨（播放 {} / 待确认 {} / 淡变 {} / 已静音 {} / 紧急静音 {}），硬锁 {} 轨，拦截 {} 次，正式演出={}，紧急态={}",
            m.total_stems,
            m.active_stems,
            m.pending_stems,
            m.fading_stems,
            m.muted_stems,
            m.panic_silenced_stems,
            m.hard_locked_stems,
            m.total_blocked_attempts,
            if m.show_live { "是" } else { "否" },
            if m.panic_active { "是" } else { "否" }
        )
    }

    fn sync_clock(&mut self, now_ms: u64) -> SafetyLatchResult<()> {
        if now_ms < self.current_ms {
            return Err(SafetyLatchError::ClockRegressed {
                previous_ms: self.current_ms,
                supplied_ms: now_ms,
            });
        }
        self.current_ms = now_ms;
        Ok(())
    }

    fn record_audit(
        &mut self,
        action: AuditAction,
        stem_id: Option<StemId>,
        role: OperatorRole,
        source: TriggerSource,
        detail: String,
    ) {
        let seq = self.next_audit_seq;
        self.next_audit_seq += 1;
        self.audit_log.push(AuditEntry {
            seq,
            timestamp_ms: self.current_ms,
            action,
            stem_id,
            role,
            source,
            detail,
        });
    }
}

fn start_stem_fade_out(stem: &mut StemRecord, now_ms: u64) -> MuteDecision {
    let start_gain = stem.current_gain_linear;
    let duration_ms = stem.policy.mute_fade.duration_ms;
    let curve = stem.policy.mute_fade.curve;
    let zero_crossing_snap = stem.policy.mute_fade.zero_crossing_snap;
    stem.active_fade = Some(ActiveFade {
        direction: FadeDirection::FadeOut,
        curve,
        start_gain,
        end_gain: 0.0,
        start_ms: now_ms,
        duration_ms,
        elapsed_ms: 0,
        zero_crossing_snap,
    });
    stem.target_gain_linear = 0.0;
    stem.state = MuteState::FadingOut;
    stem.pending_request = None;
    stem.last_tap_ms = None;
    stem.muted_count += 1;
    MuteDecision::StartedFade {
        stem_id: stem.id.clone(),
        duration_ms,
        curve,
        start_gain,
    }
}
