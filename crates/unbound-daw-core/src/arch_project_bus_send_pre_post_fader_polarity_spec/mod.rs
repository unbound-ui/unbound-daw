use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

fn min_gain_db() -> f64 {
    -144.0
}

fn max_gain_db() -> f64 {
    24.0
}

fn silence_linear_threshold() -> f64 {
    1.0e-9
}

fn default_max_fanout_per_track() -> usize {
    64
}

fn default_max_bus_depth() -> usize {
    16
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        if db.is_sign_negative() {
            return 0.0;
        }
        return 0.0;
    }
    if db <= min_gain_db() {
        return 0.0;
    }
    10.0_f64.powf(db / 20.0)
}

pub fn linear_to_db(linear: f64) -> f64 {
    let mag = linear.abs();
    if !mag.is_finite() || mag <= silence_linear_threshold() {
        return f64::NEG_INFINITY;
    }
    20.0 * mag.log10()
}

fn safe_db_string(db: f64) -> f64 {
    if db.is_finite() { db } else { min_gain_db() }
}

fn validate_finite(value: f64, field: &'static str) -> Result<(), SendSpecError> {
    if !value.is_finite() {
        return Err(SendSpecError::NonFiniteValue { field });
    }
    Ok(())
}

fn validate_gain_db(db: f64, field: &'static str) -> Result<(), SendSpecError> {
    if db == f64::NEG_INFINITY {
        return Ok(());
    }
    validate_finite(db, field)?;
    if db < min_gain_db() || db > max_gain_db() {
        return Err(SendSpecError::GainOutOfRange {
            field,
            value: db,
            min_db: min_gain_db(),
            max_db: max_gain_db(),
        });
    }
    Ok(())
}

fn validate_pan(pan: f64, field: &'static str) -> Result<(), SendSpecError> {
    validate_finite(pan, field)?;
    if !(-1.0..=1.0).contains(&pan) {
        return Err(SendSpecError::PanOutOfRange { field, value: pan });
    }
    Ok(())
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    let prime = 0x0000_0100_0000_01b3_u64;
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(prime);
    }
}

fn fnv1a_f64(hash: &mut u64, value: f64) {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv1a_update(hash, &normalized.to_le_bytes());
}

#[derive(Debug, Clone, PartialEq)]
pub enum SendSpecError {
    EmptyId {
        kind: &'static str,
    },
    MissingTrack {
        track_id: String,
    },
    MissingBus {
        bus_id: String,
    },
    MissingSend {
        send_id: String,
    },
    NonFiniteValue {
        field: &'static str,
    },
    GainOutOfRange {
        field: &'static str,
        value: f64,
        min_db: f64,
        max_db: f64,
    },
    PanOutOfRange {
        field: &'static str,
        value: f64,
    },
    InvalidHeadroomCeiling {
        bus_id: String,
        value: f64,
    },
    InvalidWarningMargin {
        bus_id: String,
        value: f64,
    },
    FeedbackCycleDetected {
        bus_id: String,
    },
    MaxFanoutExceeded {
        track_id: String,
        count: usize,
        limit: usize,
    },
    MaxBusDepthExceeded {
        bus_id: String,
        depth: usize,
        limit: usize,
    },
    InvalidCorrelationFactor {
        value: f64,
    },
    EmptyParallelGroup {
        group_name: String,
    },
    InvalidLimit {
        field: &'static str,
    },
}

impl fmt::Display for SendSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyId { kind } => write!(f, "标识符不能为空：{kind}"),
            Self::MissingTrack { track_id } => write!(f, "未找到源轨道：{track_id}"),
            Self::MissingBus { bus_id } => write!(f, "未找到目标总线：{bus_id}"),
            Self::MissingSend { send_id } => write!(f, "未找到发送条目：{send_id}"),
            Self::NonFiniteValue { field } => write!(f, "数值必须为有限实数：{field}"),
            Self::GainOutOfRange {
                field,
                value,
                min_db,
                max_db,
            } => write!(
                f,
                "增益参数越界：{field}={value:.2} dB，允许范围 [{min_db:.1}, {max_db:.1}] dB"
            ),
            Self::PanOutOfRange { field, value } => {
                write!(f, "声像参数越界：{field}={value:.3}，允许范围 [-1.0, 1.0]")
            }
            Self::InvalidHeadroomCeiling { bus_id, value } => {
                write!(f, "总线 {bus_id} 的峰值上限无效：{value:.2} dB")
            }
            Self::InvalidWarningMargin { bus_id, value } => {
                write!(f, "总线 {bus_id} 的预警余量必须非负且有限：{value:.2} dB")
            }
            Self::FeedbackCycleDetected { bus_id } => {
                write!(f, "检测到总线路由反馈环路，涉及总线：{bus_id}")
            }
            Self::MaxFanoutExceeded {
                track_id,
                count,
                limit,
            } => write!(f, "轨道 {track_id} 的发送数量超出上限：{count} > {limit}"),
            Self::MaxBusDepthExceeded {
                bus_id,
                depth,
                limit,
            } => write!(f, "总线 {bus_id} 的嵌套深度超出上限：{depth} > {limit}"),
            Self::InvalidCorrelationFactor { value } => {
                write!(f, "相关系数越界：{value:.3}，允许范围 [-1.0, 1.0]")
            }
            Self::EmptyParallelGroup { group_name } => {
                write!(f, "并联分组中无匹配发送：{group_name}")
            }
            Self::InvalidLimit { field } => write!(f, "容量上限参数必须大于 0：{field}"),
        }
    }
}

impl std::error::Error for SendSpecError {}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub String);

impl TrackId {
    pub fn new(raw: impl Into<String>) -> Result<Self, SendSpecError> {
        let value = raw.into();
        if value.trim().is_empty() {
            return Err(SendSpecError::EmptyId {
                kind: "轨道标识"
            });
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BusId(pub String);

impl BusId {
    pub fn new(raw: impl Into<String>) -> Result<Self, SendSpecError> {
        let value = raw.into();
        if value.trim().is_empty() {
            return Err(SendSpecError::EmptyId {
                kind: "总线标识"
            });
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SendId(pub String);

impl SendId {
    pub fn new(raw: impl Into<String>) -> Result<Self, SendSpecError> {
        let value = raw.into();
        if value.trim().is_empty() {
            return Err(SendSpecError::EmptyId {
                kind: "发送标识"
            });
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SendTapPoint {
    PreFx,
    PreFader,
    PostFader,
    PostPan,
}

impl SendTapPoint {
    pub fn follows_fx_chain(self) -> bool {
        !matches!(self, Self::PreFx)
    }

    pub fn follows_track_fader(self) -> bool {
        matches!(self, Self::PostFader | Self::PostPan)
    }

    pub fn follows_track_pan(self) -> bool {
        matches!(self, Self::PostPan)
    }

    pub fn default_follows_track_mute(self) -> bool {
        matches!(self, Self::PostFader | Self::PostPan)
    }

    pub fn sort_order(self) -> u8 {
        match self {
            Self::PreFx => 0,
            Self::PreFader => 1,
            Self::PostFader => 2,
            Self::PostPan => 3,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PreFx => "效果前",
            Self::PreFader => "推子前",
            Self::PostFader => "推子后",
            Self::PostPan => "声像后",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MuteFollowMode {
    FollowTapPoint,
    AlwaysFollowTrackMute,
    IgnoreTrackMute,
}

impl MuteFollowMode {
    pub fn resolves_track_mute(self, tap_point: SendTapPoint, track_muted: bool) -> bool {
        if !track_muted {
            return false;
        }
        match self {
            Self::FollowTapPoint => tap_point.default_follows_track_mute(),
            Self::AlwaysFollowTrackMute => true,
            Self::IgnoreTrackMute => false,
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::FollowTapPoint => 0,
            Self::AlwaysFollowTrackMute => 1,
            Self::IgnoreTrackMute => 2,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FollowTapPoint => "随取点默认规则",
            Self::AlwaysFollowTrackMute => "始终跟随主轨静音",
            Self::IgnoreTrackMute => "忽略主轨静音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SoloBehavior {
    Normal,
    SoloSafe,
    FollowSourceSolo,
}

impl SoloBehavior {
    pub fn code(self) -> u8 {
        match self {
            Self::Normal => 0,
            Self::SoloSafe => 1,
            Self::FollowSourceSolo => 2,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Normal => "普通独奏",
            Self::SoloSafe => "独奏保护",
            Self::FollowSourceSolo => "跟随源轨独奏",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PolarityMode {
    Normal,
    InvertBoth,
    InvertLeftOnly,
    InvertRightOnly,
}

impl PolarityMode {
    pub fn from_channel_flags(invert_left: bool, invert_right: bool) -> Self {
        match (invert_left, invert_right) {
            (false, false) => Self::Normal,
            (true, true) => Self::InvertBoth,
            (true, false) => Self::InvertLeftOnly,
            (false, true) => Self::InvertRightOnly,
        }
    }

    pub fn channel_flags(self) -> (bool, bool) {
        match self {
            Self::Normal => (false, false),
            Self::InvertBoth => (true, true),
            Self::InvertLeftOnly => (true, false),
            Self::InvertRightOnly => (false, true),
        }
    }

    pub fn channel_multipliers(self) -> (f64, f64) {
        let (inv_l, inv_r) = self.channel_flags();
        (
            if inv_l { -1.0 } else { 1.0 },
            if inv_r { -1.0 } else { 1.0 },
        )
    }

    pub fn combine(self, other: Self) -> Self {
        let (l1, r1) = self.channel_flags();
        let (l2, r2) = other.channel_flags();
        Self::from_channel_flags(l1 ^ l2, r1 ^ r2)
    }

    pub fn is_inverted(self) -> bool {
        !matches!(self, Self::Normal)
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Normal => 0,
            Self::InvertBoth => 1,
            Self::InvertLeftOnly => 2,
            Self::InvertRightOnly => 3,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Normal => "正相",
            Self::InvertBoth => "双声道反相",
            Self::InvertLeftOnly => "左声道反相",
            Self::InvertRightOnly => "右声道反相",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PanFollowMode {
    FollowTrackPan,
    IndependentPan,
    OffsetFromTrackPan,
}

impl PanFollowMode {
    pub fn resolve_pan(self, tap_point: SendTapPoint, track_pan: f64, send_pan: f64) -> f64 {
        match self {
            Self::FollowTrackPan => track_pan.clamp(-1.0, 1.0),
            Self::IndependentPan => {
                if tap_point.follows_track_pan() {
                    track_pan.clamp(-1.0, 1.0)
                } else {
                    send_pan.clamp(-1.0, 1.0)
                }
            }
            Self::OffsetFromTrackPan => (track_pan + send_pan).clamp(-1.0, 1.0),
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::FollowTrackPan => 0,
            Self::IndependentPan => 1,
            Self::OffsetFromTrackPan => 2,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FollowTrackPan => "跟随主轨声像",
            Self::IndependentPan => "独立发送声像",
            Self::OffsetFromTrackPan => "相对主轨声像偏移",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PanLaw {
    Linear,
    EqualPowerMinus3Db,
    ConstantGainMinus6Db,
    CompensatedMinus4p5Db,
}

impl PanLaw {
    pub fn gains(self, pan: f64) -> (f64, f64) {
        let clamped = pan.clamp(-1.0, 1.0);
        let norm = 0.5 * (clamped + 1.0);
        match self {
            Self::Linear => (1.0 - norm, norm),
            Self::EqualPowerMinus3Db => {
                let angle = norm * core::f64::consts::FRAC_PI_2;
                (angle.cos(), angle.sin())
            }
            Self::ConstantGainMinus6Db => {
                let left = (1.0 - norm).max(0.0);
                let right = norm.max(0.0);
                (left, right)
            }
            Self::CompensatedMinus4p5Db => {
                let angle = norm * core::f64::consts::FRAC_PI_2;
                let left = angle.cos().powf(1.5);
                let right = angle.sin().powf(1.5);
                (left, right)
            }
        }
    }

    pub fn center_attenuation_db(self) -> f64 {
        let (left, _) = self.gains(0.0);
        linear_to_db(left)
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Linear => 0,
            Self::EqualPowerMinus3Db => 1,
            Self::ConstantGainMinus6Db => 2,
            Self::CompensatedMinus4p5Db => 3,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性声像律",
            Self::EqualPowerMinus3Db => "等功率 -3 dB 声像律",
            Self::ConstantGainMinus6Db => "等增益 -6 dB 声像律",
            Self::CompensatedMinus4p5Db => "折中补偿 -4.5 dB 声像律",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SummingCorrelation {
    Coherent,
    Uncorrelated,
    WorstCaseOutOfPhase,
    Custom(f64),
}

impl SummingCorrelation {
    pub fn rho(self) -> Result<f64, SendSpecError> {
        match self {
            Self::Coherent => Ok(1.0),
            Self::Uncorrelated => Ok(0.0),
            Self::WorstCaseOutOfPhase => Ok(-1.0),
            Self::Custom(value) => {
                validate_finite(value, "SummingCorrelation")?;
                if !(-1.0..=1.0).contains(&value) {
                    return Err(SendSpecError::InvalidCorrelationFactor { value });
                }
                Ok(value)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HeadroomSeverity {
    Nominal,
    Warning,
    ClipRisk,
}

impl HeadroomSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Nominal => "余量正常",
            Self::Warning => "接近上限预警",
            Self::ClipRisk => "存在削波风险",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoFrame {
    pub left: f64,
    pub right: f64,
}

impl StereoFrame {
    pub fn zero() -> Self {
        Self {
            left: 0.0,
            right: 0.0,
        }
    }

    pub fn new(left: f64, right: f64) -> Self {
        Self { left, right }
    }

    pub fn peak(self) -> f64 {
        self.left.abs().max(self.right.abs())
    }

    pub fn add_assign(&mut self, other: Self) {
        self.left += other.left;
        self.right += other.right;
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackStripConfig {
    pub id: TrackId,
    pub label: String,
    pub fx_gain_db: f64,
    pub fx_polarity: PolarityMode,
    pub fader_db: f64,
    pub pan: f64,
    pub track_polarity: PolarityMode,
    pub muted: bool,
    pub soloed: bool,
    pub solo_safe: bool,
    pub pan_law: PanLaw,
    pub input_level_db: f64,
    pub destination_bus: Option<BusId>,
}

impl TrackStripConfig {
    pub fn new(id: TrackId, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
            fx_gain_db: 0.0,
            fx_polarity: PolarityMode::Normal,
            fader_db: 0.0,
            pan: 0.0,
            track_polarity: PolarityMode::Normal,
            muted: false,
            soloed: false,
            solo_safe: false,
            pan_law: PanLaw::EqualPowerMinus3Db,
            input_level_db: -18.0,
            destination_bus: None,
        }
    }

    pub fn validate(&self) -> Result<(), SendSpecError> {
        if self.id.as_str().trim().is_empty() {
            return Err(SendSpecError::EmptyId {
                kind: "轨道标识"
            });
        }
        validate_gain_db(self.fx_gain_db, "track.fx_gain_db")?;
        validate_gain_db(self.fader_db, "track.fader_db")?;
        validate_gain_db(self.input_level_db, "track.input_level_db")?;
        validate_pan(self.pan, "track.pan")?;
        Ok(())
    }

    pub fn effective_polarity_at(&self, tap_point: SendTapPoint) -> PolarityMode {
        let base = if tap_point.follows_fx_chain() {
            self.fx_polarity
        } else {
            PolarityMode::Normal
        };
        if tap_point.follows_track_fader() {
            base.combine(self.track_polarity)
        } else {
            base
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BusConfig {
    pub id: BusId,
    pub label: String,
    pub fader_db: f64,
    pub pan: f64,
    pub polarity: PolarityMode,
    pub muted: bool,
    pub soloed: bool,
    pub solo_behavior: SoloBehavior,
    pub pan_law: PanLaw,
    pub headroom_ceiling_db: f64,
    pub warning_margin_db: f64,
    pub parent_bus: Option<BusId>,
}

impl BusConfig {
    pub fn new(id: BusId, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
            fader_db: 0.0,
            pan: 0.0,
            polarity: PolarityMode::Normal,
            muted: false,
            soloed: false,
            solo_behavior: SoloBehavior::Normal,
            pan_law: PanLaw::EqualPowerMinus3Db,
            headroom_ceiling_db: 0.0,
            warning_margin_db: 3.0,
            parent_bus: None,
        }
    }

    pub fn validate(&self) -> Result<(), SendSpecError> {
        if self.id.as_str().trim().is_empty() {
            return Err(SendSpecError::EmptyId {
                kind: "总线标识"
            });
        }
        validate_gain_db(self.fader_db, "bus.fader_db")?;
        validate_pan(self.pan, "bus.pan")?;
        if !self.headroom_ceiling_db.is_finite()
            || self.headroom_ceiling_db < min_gain_db()
            || self.headroom_ceiling_db > max_gain_db()
        {
            return Err(SendSpecError::InvalidHeadroomCeiling {
                bus_id: self.id.0.clone(),
                value: self.headroom_ceiling_db,
            });
        }
        if !self.warning_margin_db.is_finite() || self.warning_margin_db < 0.0 {
            return Err(SendSpecError::InvalidWarningMargin {
                bus_id: self.id.0.clone(),
                value: self.warning_margin_db,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BusSendConfig {
    pub id: SendId,
    pub source_track: TrackId,
    pub target_bus: BusId,
    pub tap_point: SendTapPoint,
    pub level_db: f64,
    pub pan: f64,
    pub pan_follow_mode: PanFollowMode,
    pub pan_law: PanLaw,
    pub polarity: PolarityMode,
    pub mute_follow_mode: MuteFollowMode,
    pub muted: bool,
    pub enabled: bool,
    pub parallel_group: Option<String>,
    pub compensation_trim_db: f64,
    pub sample_delay_offset: u32,
}

impl BusSendConfig {
    pub fn new(id: SendId, source_track: TrackId, target_bus: BusId) -> Self {
        Self {
            id,
            source_track,
            target_bus,
            tap_point: SendTapPoint::PostFader,
            level_db: 0.0,
            pan: 0.0,
            pan_follow_mode: PanFollowMode::FollowTrackPan,
            pan_law: PanLaw::EqualPowerMinus3Db,
            polarity: PolarityMode::Normal,
            mute_follow_mode: MuteFollowMode::FollowTapPoint,
            muted: false,
            enabled: true,
            parallel_group: None,
            compensation_trim_db: 0.0,
            sample_delay_offset: 0,
        }
    }

    pub fn validate(&self) -> Result<(), SendSpecError> {
        if self.id.as_str().trim().is_empty() {
            return Err(SendSpecError::EmptyId {
                kind: "发送标识"
            });
        }
        validate_gain_db(self.level_db, "send.level_db")?;
        validate_gain_db(self.compensation_trim_db, "send.compensation_trim_db")?;
        validate_pan(self.pan, "send.pan")?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EffectiveSendSignal {
    pub send_id: SendId,
    pub source_track: TrackId,
    pub target_bus: BusId,
    pub tap_point: SendTapPoint,
    pub enabled: bool,
    pub audibly_active: bool,
    pub suppressed_by_track_mute: bool,
    pub suppressed_by_send_mute: bool,
    pub suppressed_by_bus_mute: bool,
    pub suppressed_by_solo_state: bool,
    pub effective_pan: f64,
    pub effective_polarity: PolarityMode,
    pub left_gain_linear: f64,
    pub right_gain_linear: f64,
    pub left_magnitude_linear: f64,
    pub right_magnitude_linear: f64,
    pub mono_sum_gain_linear: f64,
    pub nominal_left_level_linear: f64,
    pub nominal_right_level_linear: f64,
    pub effective_level_db: f64,
    pub effective_db_left: f64,
    pub effective_db_right: f64,
    pub sample_delay_offset: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParallelCancellationReport {
    pub bus_id: BusId,
    pub correlated_left_sum: f64,
    pub correlated_right_sum: f64,
    pub power_left_sum: f64,
    pub power_right_sum: f64,
    pub has_opposite_polarity_pair: bool,
    pub opposite_polarity_pairs: Vec<(SendId, SendId)>,
    pub cancellation_loss_db_left: f64,
    pub cancellation_loss_db_right: f64,
    pub has_delay_mismatch_risk: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BusGainAccounting {
    pub bus_id: BusId,
    pub active_send_count: usize,
    pub muted_send_count: usize,
    pub direct_track_count: usize,
    pub coherent_peak_left_linear: f64,
    pub coherent_peak_right_linear: f64,
    pub coherent_peak_db: f64,
    pub uncorrelated_rms_left_linear: f64,
    pub uncorrelated_rms_right_linear: f64,
    pub uncorrelated_rms_db: f64,
    pub post_fader_peak_db: f64,
    pub post_fader_rms_db: f64,
    pub headroom_margin_db: f64,
    pub recommended_trim_db: f64,
    pub severity: HeadroomSeverity,
    pub cancellation: ParallelCancellationReport,
    pub contributions: Vec<EffectiveSendSignal>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParallelGroupAccounting {
    pub group_name: String,
    pub send_count: usize,
    pub active_count: usize,
    pub total_linear_left: f64,
    pub total_linear_right: f64,
    pub total_rms_left: f64,
    pub total_rms_right: f64,
    pub combined_coherent_db: f64,
    pub combined_rms_db: f64,
    pub unity_makeup_trim_db: f64,
    pub has_polarity_conflict: bool,
    pub has_delay_mismatch_risk: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SendMatrixSpec {
    tracks: BTreeMap<TrackId, TrackStripConfig>,
    buses: BTreeMap<BusId, BusConfig>,
    sends: BTreeMap<SendId, BusSendConfig>,
    max_fanout_per_track: usize,
    max_bus_depth: usize,
}

impl Default for SendMatrixSpec {
    fn default() -> Self {
        Self::new()
    }
}

impl SendMatrixSpec {
    pub fn new() -> Self {
        Self {
            tracks: BTreeMap::new(),
            buses: BTreeMap::new(),
            sends: BTreeMap::new(),
            max_fanout_per_track: default_max_fanout_per_track(),
            max_bus_depth: default_max_bus_depth(),
        }
    }

    pub fn with_limits(
        max_fanout_per_track: usize,
        max_bus_depth: usize,
    ) -> Result<Self, SendSpecError> {
        if max_fanout_per_track == 0 {
            return Err(SendSpecError::InvalidLimit {
                field: "max_fanout_per_track",
            });
        }
        if max_bus_depth == 0 {
            return Err(SendSpecError::InvalidLimit {
                field: "max_bus_depth",
            });
        }
        Ok(Self {
            tracks: BTreeMap::new(),
            buses: BTreeMap::new(),
            sends: BTreeMap::new(),
            max_fanout_per_track,
            max_bus_depth,
        })
    }

    pub fn upsert_track(&mut self, track: TrackStripConfig) -> Result<(), SendSpecError> {
        track.validate()?;
        if let Some(bus_id) = &track.destination_bus
            && !self.buses.contains_key(bus_id)
        {
            return Err(SendSpecError::MissingBus {
                bus_id: bus_id.0.clone(),
            });
        }
        self.tracks.insert(track.id.clone(), track);
        Ok(())
    }

    pub fn upsert_bus(&mut self, bus: BusConfig) -> Result<(), SendSpecError> {
        bus.validate()?;
        if let Some(parent_id) = &bus.parent_bus
            && parent_id == &bus.id
        {
            return Err(SendSpecError::FeedbackCycleDetected {
                bus_id: bus.id.0.clone(),
            });
        }
        self.buses.insert(bus.id.clone(), bus);
        Ok(())
    }

    pub fn upsert_send(&mut self, send: BusSendConfig) -> Result<(), SendSpecError> {
        send.validate()?;
        if !self.tracks.contains_key(&send.source_track) {
            return Err(SendSpecError::MissingTrack {
                track_id: send.source_track.0.clone(),
            });
        }
        if !self.buses.contains_key(&send.target_bus) {
            return Err(SendSpecError::MissingBus {
                bus_id: send.target_bus.0.clone(),
            });
        }
        let existing_for_track = self
            .sends
            .values()
            .filter(|entry| entry.source_track == send.source_track && entry.id != send.id)
            .count();
        let next_count = existing_for_track.saturating_add(1);
        if next_count > self.max_fanout_per_track {
            return Err(SendSpecError::MaxFanoutExceeded {
                track_id: send.source_track.0.clone(),
                count: next_count,
                limit: self.max_fanout_per_track,
            });
        }
        self.sends.insert(send.id.clone(), send);
        Ok(())
    }

    pub fn remove_send(&mut self, id: &SendId) -> Result<BusSendConfig, SendSpecError> {
        self.sends
            .remove(id)
            .ok_or_else(|| SendSpecError::MissingSend {
                send_id: id.0.clone(),
            })
    }

    pub fn track(&self, id: &TrackId) -> Option<&TrackStripConfig> {
        self.tracks.get(id)
    }

    pub fn bus(&self, id: &BusId) -> Option<&BusConfig> {
        self.buses.get(id)
    }

    pub fn send(&self, id: &SendId) -> Option<&BusSendConfig> {
        self.sends.get(id)
    }

    pub fn track_count(&self) -> usize {
        self.tracks.len()
    }

    pub fn bus_count(&self) -> usize {
        self.buses.len()
    }

    pub fn send_count(&self) -> usize {
        self.sends.len()
    }

    pub fn sends_for_track(&self, track_id: &TrackId) -> Vec<&BusSendConfig> {
        self.sends
            .values()
            .filter(|send| &send.source_track == track_id)
            .collect()
    }

    pub fn sends_for_bus(&self, bus_id: &BusId) -> Vec<&BusSendConfig> {
        self.sends
            .values()
            .filter(|send| &send.target_bus == bus_id)
            .collect()
    }

    pub fn any_solo_active(&self) -> bool {
        self.tracks.values().any(|track| track.soloed) || self.buses.values().any(|bus| bus.soloed)
    }

    pub fn validate(&self) -> Result<(), SendSpecError> {
        let mut fanout_counts: BTreeMap<&TrackId, usize> = BTreeMap::new();
        for track in self.tracks.values() {
            track.validate()?;
            if let Some(bus_id) = &track.destination_bus
                && !self.buses.contains_key(bus_id)
            {
                return Err(SendSpecError::MissingBus {
                    bus_id: bus_id.0.clone(),
                });
            }
        }
        for bus in self.buses.values() {
            bus.validate()?;
            if let Some(parent_id) = &bus.parent_bus
                && !self.buses.contains_key(parent_id)
            {
                return Err(SendSpecError::MissingBus {
                    bus_id: parent_id.0.clone(),
                });
            }
        }
        for send in self.sends.values() {
            send.validate()?;
            if !self.tracks.contains_key(&send.source_track) {
                return Err(SendSpecError::MissingTrack {
                    track_id: send.source_track.0.clone(),
                });
            }
            if !self.buses.contains_key(&send.target_bus) {
                return Err(SendSpecError::MissingBus {
                    bus_id: send.target_bus.0.clone(),
                });
            }
            let counter = fanout_counts.entry(&send.source_track).or_insert(0);
            *counter = counter.saturating_add(1);
            if *counter > self.max_fanout_per_track {
                return Err(SendSpecError::MaxFanoutExceeded {
                    track_id: send.source_track.0.clone(),
                    count: *counter,
                    limit: self.max_fanout_per_track,
                });
            }
        }
        self.check_bus_hierarchy_cycles()?;
        Ok(())
    }

    fn check_bus_hierarchy_cycles(&self) -> Result<(), SendSpecError> {
        for start_id in self.buses.keys() {
            let mut visited: BTreeSet<&BusId> = BTreeSet::new();
            let mut current = Some(start_id);
            let mut depth = 0usize;
            while let Some(bus_id) = current {
                if !visited.insert(bus_id) {
                    return Err(SendSpecError::FeedbackCycleDetected {
                        bus_id: bus_id.0.clone(),
                    });
                }
                depth = depth.saturating_add(1);
                if depth > self.max_bus_depth {
                    return Err(SendSpecError::MaxBusDepthExceeded {
                        bus_id: start_id.0.clone(),
                        depth,
                        limit: self.max_bus_depth,
                    });
                }
                current = self
                    .buses
                    .get(bus_id)
                    .and_then(|bus| bus.parent_bus.as_ref());
            }
        }
        Ok(())
    }

    pub fn evaluate_send(&self, send_id: &SendId) -> Result<EffectiveSendSignal, SendSpecError> {
        let send = self
            .sends
            .get(send_id)
            .ok_or_else(|| SendSpecError::MissingSend {
                send_id: send_id.0.clone(),
            })?;
        let track =
            self.tracks
                .get(&send.source_track)
                .ok_or_else(|| SendSpecError::MissingTrack {
                    track_id: send.source_track.0.clone(),
                })?;
        let bus = self
            .buses
            .get(&send.target_bus)
            .ok_or_else(|| SendSpecError::MissingBus {
                bus_id: send.target_bus.0.clone(),
            })?;
        Ok(self.compute_effective_send(track, bus, send, self.any_solo_active()))
    }

    fn compute_effective_send(
        &self,
        track: &TrackStripConfig,
        bus: &BusConfig,
        send: &BusSendConfig,
        any_solo: bool,
    ) -> EffectiveSendSignal {
        let suppressed_by_track_mute = send
            .mute_follow_mode
            .resolves_track_mute(send.tap_point, track.muted);
        let suppressed_by_send_mute = send.muted;
        let suppressed_by_bus_mute = bus.muted;
        let suppressed_by_solo_state = if any_solo {
            let source_allowed = track.soloed || track.solo_safe;
            let bus_allowed = match bus.solo_behavior {
                SoloBehavior::Normal => bus.soloed || source_allowed,
                SoloBehavior::SoloSafe => true,
                SoloBehavior::FollowSourceSolo => source_allowed,
            };
            !(source_allowed && bus_allowed)
        } else {
            false
        };

        let audibly_active = send.enabled
            && !suppressed_by_track_mute
            && !suppressed_by_send_mute
            && !suppressed_by_bus_mute
            && !suppressed_by_solo_state;

        let effective_pan = send
            .pan_follow_mode
            .resolve_pan(send.tap_point, track.pan, send.pan);
        let track_pol = track.effective_polarity_at(send.tap_point);
        let effective_polarity = track_pol.combine(send.polarity);
        let (pol_l, pol_r) = effective_polarity.channel_multipliers();

        let fx_gain = if send.tap_point.follows_fx_chain() {
            db_to_linear(track.fx_gain_db)
        } else {
            1.0
        };
        let fader_gain = if send.tap_point.follows_track_fader() {
            db_to_linear(track.fader_db)
        } else {
            1.0
        };
        let (track_pan_l, track_pan_r) = if send.tap_point.follows_track_pan() {
            track.pan_law.gains(track.pan)
        } else {
            (1.0, 1.0)
        };
        let send_gain = db_to_linear(send.level_db) * db_to_linear(send.compensation_trim_db);
        let (send_pan_l, send_pan_r) = send.pan_law.gains(effective_pan);

        let left_mag = if audibly_active {
            fx_gain * fader_gain * track_pan_l * send_gain * send_pan_l
        } else {
            0.0
        };
        let right_mag = if audibly_active {
            fx_gain * fader_gain * track_pan_r * send_gain * send_pan_r
        } else {
            0.0
        };
        let left_signed = left_mag * pol_l;
        let right_signed = right_mag * pol_r;

        let input_lin = db_to_linear(track.input_level_db);
        let nom_l = left_signed * input_lin;
        let nom_r = right_signed * input_lin;
        let effective_level_db = linear_to_db(nom_l.abs().max(nom_r.abs()));

        EffectiveSendSignal {
            send_id: send.id.clone(),
            source_track: send.source_track.clone(),
            target_bus: send.target_bus.clone(),
            tap_point: send.tap_point,
            enabled: send.enabled,
            audibly_active,
            suppressed_by_track_mute,
            suppressed_by_send_mute,
            suppressed_by_bus_mute,
            suppressed_by_solo_state,
            effective_pan,
            effective_polarity,
            left_gain_linear: left_signed,
            right_gain_linear: right_signed,
            left_magnitude_linear: left_mag,
            right_magnitude_linear: right_mag,
            mono_sum_gain_linear: left_signed + right_signed,
            nominal_left_level_linear: nom_l,
            nominal_right_level_linear: nom_r,
            effective_level_db,
            effective_db_left: linear_to_db(left_mag),
            effective_db_right: linear_to_db(right_mag),
            sample_delay_offset: send.sample_delay_offset,
        }
    }

    pub fn evaluate_bus_accounting(
        &self,
        bus_id: &BusId,
    ) -> Result<BusGainAccounting, SendSpecError> {
        let bus = self
            .buses
            .get(bus_id)
            .ok_or_else(|| SendSpecError::MissingBus {
                bus_id: bus_id.0.clone(),
            })?;
        let any_solo = self.any_solo_active();
        let mut contributions = Vec::new();
        let mut active_send_count = 0usize;
        let mut muted_send_count = 0usize;

        let mut coherent_signed_l = 0.0;
        let mut coherent_signed_r = 0.0;
        let mut coherent_abs_l = 0.0;
        let mut coherent_abs_r = 0.0;
        let mut power_l = 0.0;
        let mut power_r = 0.0;

        for send in self.sends.values() {
            if &send.target_bus != bus_id {
                continue;
            }
            let track =
                self.tracks
                    .get(&send.source_track)
                    .ok_or_else(|| SendSpecError::MissingTrack {
                        track_id: send.source_track.0.clone(),
                    })?;
            let eval = self.compute_effective_send(track, bus, send, any_solo);
            if eval.audibly_active {
                active_send_count = active_send_count.saturating_add(1);
                coherent_signed_l += eval.nominal_left_level_linear;
                coherent_signed_r += eval.nominal_right_level_linear;
                coherent_abs_l += eval.nominal_left_level_linear.abs();
                coherent_abs_r += eval.nominal_right_level_linear.abs();
                power_l += eval.nominal_left_level_linear * eval.nominal_left_level_linear;
                power_r += eval.nominal_right_level_linear * eval.nominal_right_level_linear;
            } else {
                muted_send_count = muted_send_count.saturating_add(1);
            }
            contributions.push(eval);
        }

        let mut direct_track_count = 0usize;
        for track in self.tracks.values() {
            if track.destination_bus.as_ref() != Some(bus_id) {
                continue;
            }
            let solo_ok = !any_solo || track.soloed || track.solo_safe;
            if !track.muted && !bus.muted && solo_ok {
                direct_track_count = direct_track_count.saturating_add(1);
                let gain = db_to_linear(track.fx_gain_db)
                    * db_to_linear(track.fader_db)
                    * db_to_linear(track.input_level_db);
                let (pan_l, pan_r) = track.pan_law.gains(track.pan);
                let pol = track.fx_polarity.combine(track.track_polarity);
                let (pol_l, pol_r) = pol.channel_multipliers();
                let sig_l = gain * pan_l * pol_l;
                let sig_r = gain * pan_r * pol_r;
                coherent_signed_l += sig_l;
                coherent_signed_r += sig_r;
                coherent_abs_l += sig_l.abs();
                coherent_abs_r += sig_r.abs();
                power_l += sig_l * sig_l;
                power_r += sig_r * sig_r;
            }
        }

        let mut opposite_polarity_pairs = Vec::new();
        let mut delay_offsets: BTreeSet<u32> = BTreeSet::new();
        for (idx_a, first) in contributions.iter().enumerate() {
            if !first.audibly_active {
                continue;
            }
            delay_offsets.insert(first.sample_delay_offset);
            for second in contributions.iter().skip(idx_a + 1) {
                if !second.audibly_active {
                    continue;
                }
                let (l1, r1) = first.effective_polarity.channel_flags();
                let (l2, r2) = second.effective_polarity.channel_flags();
                if l1 != l2 || r1 != r2 {
                    opposite_polarity_pairs.push((first.send_id.clone(), second.send_id.clone()));
                }
            }
        }

        let cancellation_loss_db_left = if coherent_abs_l > silence_linear_threshold() {
            linear_to_db(coherent_signed_l.abs() / coherent_abs_l)
        } else {
            0.0
        };
        let cancellation_loss_db_right = if coherent_abs_r > silence_linear_threshold() {
            linear_to_db(coherent_signed_r.abs() / coherent_abs_r)
        } else {
            0.0
        };

        let coherent_peak_left_linear = coherent_abs_l;
        let coherent_peak_right_linear = coherent_abs_r;
        let rms_left = power_l.sqrt();
        let rms_right = power_r.sqrt();
        let coherent_peak_db =
            linear_to_db(coherent_peak_left_linear.max(coherent_peak_right_linear));
        let uncorrelated_rms_db = linear_to_db(rms_left.max(rms_right));

        let bus_gain = if bus.muted {
            0.0
        } else {
            db_to_linear(bus.fader_db)
        };
        let (bus_pan_l, bus_pan_r) = bus.pan_law.gains(bus.pan);
        let post_peak_lin = (coherent_peak_left_linear * bus_gain * bus_pan_l)
            .max(coherent_peak_right_linear * bus_gain * bus_pan_r);
        let post_rms_lin = (rms_left * bus_gain * bus_pan_l).max(rms_right * bus_gain * bus_pan_r);
        let post_fader_peak_db = linear_to_db(post_peak_lin);
        let post_fader_rms_db = linear_to_db(post_rms_lin);

        let headroom_margin_db = if post_fader_peak_db.is_finite() {
            bus.headroom_ceiling_db - post_fader_peak_db
        } else {
            f64::INFINITY
        };
        let recommended_trim_db = if headroom_margin_db < 0.0 {
            headroom_margin_db
        } else {
            0.0
        };
        let severity = if headroom_margin_db < 0.0 {
            HeadroomSeverity::ClipRisk
        } else if headroom_margin_db <= bus.warning_margin_db {
            HeadroomSeverity::Warning
        } else {
            HeadroomSeverity::Nominal
        };

        let cancellation = ParallelCancellationReport {
            bus_id: bus_id.clone(),
            correlated_left_sum: coherent_signed_l,
            correlated_right_sum: coherent_signed_r,
            power_left_sum: power_l,
            power_right_sum: power_r,
            has_opposite_polarity_pair: !opposite_polarity_pairs.is_empty(),
            opposite_polarity_pairs,
            cancellation_loss_db_left,
            cancellation_loss_db_right,
            has_delay_mismatch_risk: delay_offsets.len() > 1,
        };

        Ok(BusGainAccounting {
            bus_id: bus_id.clone(),
            active_send_count,
            muted_send_count,
            direct_track_count,
            coherent_peak_left_linear,
            coherent_peak_right_linear,
            coherent_peak_db,
            uncorrelated_rms_left_linear: rms_left,
            uncorrelated_rms_right_linear: rms_right,
            uncorrelated_rms_db,
            post_fader_peak_db,
            post_fader_rms_db,
            headroom_margin_db,
            recommended_trim_db,
            severity,
            cancellation,
            contributions,
        })
    }

    pub fn evaluate_all_buses(&self) -> Result<BTreeMap<BusId, BusGainAccounting>, SendSpecError> {
        let mut results = BTreeMap::new();
        for bus_id in self.buses.keys() {
            results.insert(bus_id.clone(), self.evaluate_bus_accounting(bus_id)?);
        }
        Ok(results)
    }

    pub fn evaluate_parallel_group(
        &self,
        group_name: &str,
    ) -> Result<ParallelGroupAccounting, SendSpecError> {
        let any_solo = self.any_solo_active();
        let mut send_count = 0usize;
        let mut active_count = 0usize;
        let mut total_l = 0.0;
        let mut total_r = 0.0;
        let mut pow_l = 0.0;
        let mut pow_r = 0.0;
        let mut polarities: BTreeSet<PolarityMode> = BTreeSet::new();
        let mut delays: BTreeSet<u32> = BTreeSet::new();

        for send in self.sends.values() {
            if send.parallel_group.as_deref() != Some(group_name) {
                continue;
            }
            send_count = send_count.saturating_add(1);
            let track =
                self.tracks
                    .get(&send.source_track)
                    .ok_or_else(|| SendSpecError::MissingTrack {
                        track_id: send.source_track.0.clone(),
                    })?;
            let bus =
                self.buses
                    .get(&send.target_bus)
                    .ok_or_else(|| SendSpecError::MissingBus {
                        bus_id: send.target_bus.0.clone(),
                    })?;
            let eval = self.compute_effective_send(track, bus, send, any_solo);
            if eval.audibly_active {
                active_count = active_count.saturating_add(1);
                total_l += eval.left_gain_linear;
                total_r += eval.right_gain_linear;
                pow_l += eval.left_gain_linear * eval.left_gain_linear;
                pow_r += eval.right_gain_linear * eval.right_gain_linear;
                polarities.insert(eval.effective_polarity);
                delays.insert(eval.sample_delay_offset);
            }
        }

        if send_count == 0 {
            return Err(SendSpecError::EmptyParallelGroup {
                group_name: group_name.to_string(),
            });
        }

        let rms_l = pow_l.sqrt();
        let rms_r = pow_r.sqrt();
        let combined_coherent_db = linear_to_db(total_l.abs().max(total_r.abs()));
        let combined_rms_db = linear_to_db(rms_l.max(rms_r));
        let unity_makeup_trim_db = if combined_coherent_db.is_finite() {
            -combined_coherent_db
        } else {
            0.0
        };

        Ok(ParallelGroupAccounting {
            group_name: group_name.to_string(),
            send_count,
            active_count,
            total_linear_left: total_l,
            total_linear_right: total_r,
            total_rms_left: rms_l,
            total_rms_right: rms_r,
            combined_coherent_db,
            combined_rms_db,
            unity_makeup_trim_db,
            has_polarity_conflict: polarities.len() > 1,
            has_delay_mismatch_risk: delays.len() > 1,
        })
    }

    pub fn process_stereo_frame(
        &self,
        track_inputs: &BTreeMap<TrackId, StereoFrame>,
    ) -> Result<BTreeMap<BusId, StereoFrame>, SendSpecError> {
        self.validate()?;
        let any_solo = self.any_solo_active();
        let mut bus_sums: BTreeMap<BusId, StereoFrame> = self
            .buses
            .keys()
            .map(|id| (id.clone(), StereoFrame::zero()))
            .collect();

        for send in self.sends.values() {
            let Some(frame) = track_inputs.get(&send.source_track) else {
                continue;
            };
            let track =
                self.tracks
                    .get(&send.source_track)
                    .ok_or_else(|| SendSpecError::MissingTrack {
                        track_id: send.source_track.0.clone(),
                    })?;
            let bus =
                self.buses
                    .get(&send.target_bus)
                    .ok_or_else(|| SendSpecError::MissingBus {
                        bus_id: send.target_bus.0.clone(),
                    })?;
            let eval = self.compute_effective_send(track, bus, send, any_solo);
            if !eval.audibly_active {
                continue;
            }
            if let Some(acc) = bus_sums.get_mut(&send.target_bus) {
                acc.add_assign(StereoFrame::new(
                    frame.left * eval.left_gain_linear,
                    frame.right * eval.right_gain_linear,
                ));
            }
        }

        for (track_id, track) in &self.tracks {
            let Some(dest_bus_id) = &track.destination_bus else {
                continue;
            };
            let Some(frame) = track_inputs.get(track_id) else {
                continue;
            };
            let solo_ok = !any_solo || track.soloed || track.solo_safe;
            if track.muted || !solo_ok {
                continue;
            }
            let bus = self
                .buses
                .get(dest_bus_id)
                .ok_or_else(|| SendSpecError::MissingBus {
                    bus_id: dest_bus_id.0.clone(),
                })?;
            if bus.muted {
                continue;
            }
            let gain = db_to_linear(track.fx_gain_db) * db_to_linear(track.fader_db);
            let (pan_l, pan_r) = track.pan_law.gains(track.pan);
            let pol = track.fx_polarity.combine(track.track_polarity);
            let (pol_l, pol_r) = pol.channel_multipliers();
            if let Some(acc) = bus_sums.get_mut(dest_bus_id) {
                acc.add_assign(StereoFrame::new(
                    frame.left * gain * pan_l * pol_l,
                    frame.right * gain * pan_r * pol_r,
                ));
            }
        }

        let mut bus_outputs = BTreeMap::new();
        for (bus_id, bus) in &self.buses {
            let raw = bus_sums
                .get(bus_id)
                .copied()
                .unwrap_or_else(StereoFrame::zero);
            if bus.muted {
                bus_outputs.insert(bus_id.clone(), StereoFrame::zero());
                continue;
            }
            let gain = db_to_linear(bus.fader_db);
            let (pan_l, pan_r) = bus.pan_law.gains(bus.pan);
            let (pol_l, pol_r) = bus.polarity.channel_multipliers();
            bus_outputs.insert(
                bus_id.clone(),
                StereoFrame::new(
                    raw.left * gain * pan_l * pol_l,
                    raw.right * gain * pan_r * pol_r,
                ),
            );
        }

        Ok(bus_outputs)
    }

    pub fn fingerprint_fnv1a(&self) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        for (id, track) in &self.tracks {
            fnv1a_update(&mut hash, b"T");
            fnv1a_update(&mut hash, id.as_str().as_bytes());
            fnv1a_f64(&mut hash, safe_db_string(track.fx_gain_db));
            fnv1a_update(&mut hash, &[track.fx_polarity.code()]);
            fnv1a_f64(&mut hash, safe_db_string(track.fader_db));
            fnv1a_f64(&mut hash, track.pan);
            fnv1a_update(&mut hash, &[track.track_polarity.code()]);
            fnv1a_update(&mut hash, &[u8::from(track.muted), u8::from(track.soloed)]);
            fnv1a_update(&mut hash, &[track.pan_law.code()]);
        }
        for (id, bus) in &self.buses {
            fnv1a_update(&mut hash, b"B");
            fnv1a_update(&mut hash, id.as_str().as_bytes());
            fnv1a_f64(&mut hash, safe_db_string(bus.fader_db));
            fnv1a_f64(&mut hash, bus.pan);
            fnv1a_update(&mut hash, &[bus.polarity.code()]);
            fnv1a_update(&mut hash, &[u8::from(bus.muted), u8::from(bus.soloed)]);
            fnv1a_update(&mut hash, &[bus.solo_behavior.code()]);
            fnv1a_f64(&mut hash, bus.headroom_ceiling_db);
        }
        for (id, send) in &self.sends {
            fnv1a_update(&mut hash, b"S");
            fnv1a_update(&mut hash, id.as_str().as_bytes());
            fnv1a_update(&mut hash, send.source_track.as_str().as_bytes());
            fnv1a_update(&mut hash, send.target_bus.as_str().as_bytes());
            fnv1a_update(&mut hash, &[send.tap_point.sort_order()]);
            fnv1a_f64(&mut hash, safe_db_string(send.level_db));
            fnv1a_f64(&mut hash, send.pan);
            fnv1a_update(&mut hash, &[send.pan_follow_mode.code()]);
            fnv1a_update(&mut hash, &[send.pan_law.code()]);
            fnv1a_update(&mut hash, &[send.polarity.code()]);
            fnv1a_update(&mut hash, &[send.mute_follow_mode.code()]);
            fnv1a_update(&mut hash, &[u8::from(send.muted), u8::from(send.enabled)]);
            fnv1a_update(&mut hash, &send.sample_delay_offset.to_le_bytes());
        }
        hash
    }
}

pub fn correlated_pair_gain_db(
    level_a_db: f64,
    level_b_db: f64,
    correlation: SummingCorrelation,
) -> Result<f64, SendSpecError> {
    validate_gain_db(level_a_db, "level_a_db")?;
    validate_gain_db(level_b_db, "level_b_db")?;
    let rho = correlation.rho()?;
    let a = db_to_linear(level_a_db);
    let b = db_to_linear(level_b_db);
    let sum_sq = (a * a + b * b + 2.0 * rho * a * b).max(0.0);
    Ok(linear_to_db(sum_sq.sqrt()))
}

#[cfg(test)]
mod tests;
