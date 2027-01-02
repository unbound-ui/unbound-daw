use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_BUS_COUNT: usize = 32;
const MAX_STEMS_PER_BUS: usize = 64;
const MAX_AUDIT_EVENTS: usize = 256;
const MIN_SAMPLE_RATE_HZ: u32 = 44_100;
const MAX_SAMPLE_RATE_HZ: u32 = 192_000;
const MIN_TRIM_DB: f64 = -60.0;
const MAX_TRIM_DB: f64 = 12.0;
const SAFETY_CEILING_HARD_MAX_DBFS: f64 = -1.0;
const SAFETY_CEILING_MIN_DBFS: f64 = -36.0;
const DEFAULT_SAFETY_CEILING_DBFS: f64 = -6.0;
const DEFAULT_LIMITER_THRESHOLD_DBFS: f64 = -12.0;
const MIN_EXPOSURE_LIMIT_DB: f64 = 75.0;
const MAX_EXPOSURE_LIMIT_DB: f64 = 105.0;
const DEFAULT_EXPOSURE_LIMIT_DB: f64 = 95.0;
const MIN_ATTACK_MS: f64 = 0.5;
const MAX_ATTACK_MS: f64 = 500.0;
const MIN_RELEASE_MS: f64 = 10.0;
const MAX_RELEASE_MS: f64 = 5_000.0;
const MIN_HOLD_MS: f64 = 0.0;
const MAX_HOLD_MS: f64 = 5_000.0;
const MIN_LOOKAHEAD_MS: f64 = 0.0;
const MAX_LOOKAHEAD_MS: f64 = 10.0;
const MIN_DUCK_ATTENUATION_DB: f64 = -48.0;
const MAX_DUCK_ATTENUATION_DB: f64 = 0.0;
const MIN_LOW_CUT_HZ: f64 = 0.0;
const MAX_LOW_CUT_HZ: f64 = 400.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-30;
const SILENCE_FLOOR_DBFS: f64 = -120.0;
const SUSTAINED_HOT_LIMIT_MS: f64 = 1_500.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IemError {
    InvalidBusConfig(String),
    BusAlreadyExists(String),
    BusNotFound(String),
    StemAlreadyExists { bus_id: String, stem_id: String },
    StemNotFound { bus_id: String, stem_id: String },
    CapacityExceeded(String),
    InvalidAudioParam(String),
    SafetyPolicyViolation(String),
    NonFiniteSampleDetected(String),
}

impl fmt::Display for IemError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBusConfig(msg) => write!(f, "返听母线配置无效：{msg}"),
            Self::BusAlreadyExists(id) => write!(f, "返听母线已存在：{id}"),
            Self::BusNotFound(id) => write!(f, "未找到返听母线：{id}"),
            Self::StemAlreadyExists { bus_id, stem_id } => {
                write!(f, "母线 {bus_id} 中已存在分轨：{stem_id}")
            }
            Self::StemNotFound { bus_id, stem_id } => {
                write!(f, "母线 {bus_id} 中未找到分轨：{stem_id}")
            }
            Self::CapacityExceeded(msg) => write!(f, "超出返听系统容量上限：{msg}"),
            Self::InvalidAudioParam(msg) => write!(f, "音频参数越界或非法：{msg}"),
            Self::SafetyPolicyViolation(msg) => write!(f, "违反防听损安全策略：{msg}"),
            Self::NonFiniteSampleDetected(msg) => write!(f, "检测到非有限采样值：{msg}"),
        }
    }
}

impl std::error::Error for IemError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MusicianRole {
    Vocalist,
    Guitarist,
    Bassist,
    Drummer,
    Keyboardist,
    BackingVocal,
    MusicDirector,
    Technician,
}

impl MusicianRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Vocalist => "主唱",
            Self::Guitarist => "吉他手",
            Self::Bassist => "贝斯手",
            Self::Drummer => "鼓手",
            Self::Keyboardist => "键盘手",
            Self::BackingVocal => "和声",
            Self::MusicDirector => "音乐总监",
            Self::Technician => "舞台技师",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OutputMode {
    StereoIem,
    DualMono,
    MonoFloorWedge,
}

impl OutputMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StereoIem => "立体声入耳返听",
            Self::DualMono => "双单声道返听",
            Self::MonoFloorWedge => "单声道地面返听箱",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StemCategory {
    ClickTrack,
    CueGuide,
    LeadVocal,
    BackingVocal,
    Drums,
    Bass,
    Guitar,
    Keys,
    PlaybackTrack,
    Talkback,
    AmbientCrowd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LimiterMode {
    HardPeakSafety,
    SoftKneeBrickwall,
    DualStageAdaptive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HearingRiskLevel {
    Safe,
    Caution,
    Warning,
    Critical,
}

impl HearingRiskLevel {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Safe => "安全",
            Self::Caution => "注意",
            Self::Warning => "告警",
            Self::Critical => "危险",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DuckingState {
    Open,
    Attacking,
    Ducking,
    Releasing,
    ForcedBypass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MuteReason {
    Manual,
    SoloIsolation,
    HearingEmergency,
    TalkbackPriority,
    FeedbackGuard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum IemAuditSeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IemAuditEvent {
    pub seq: u64,
    pub bus_id: String,
    pub severity: IemAuditSeverity,
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoFrame {
    pub left: f64,
    pub right: f64,
}

impl StereoFrame {
    pub fn silence() -> Self {
        Self {
            left: 0.0,
            right: 0.0,
        }
    }

    pub fn peak_abs(self) -> f64 {
        self.left.abs().max(self.right.abs())
    }

    pub fn rms_mono(self) -> f64 {
        ((self.left * self.left + self.right * self.right) * 0.5).sqrt()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct IemStemChannel {
    pub stem_id: String,
    pub label: String,
    pub category: StemCategory,
    pub trim_db: f64,
    pub pan: f64,
    pub muted: bool,
    pub solo: bool,
    pub low_cut_hz: f64,
    pub send_to_ambient_detector: bool,
    pub pre_fader_peak_dbfs: f64,
}

impl IemStemChannel {
    pub fn new(
        stem_id: impl Into<String>,
        label: impl Into<String>,
        category: StemCategory,
    ) -> Result<Self, IemError> {
        let stem_id = stem_id.into();
        let label = label.into();
        if stem_id.trim().is_empty() {
            return Err(IemError::InvalidBusConfig("分轨标识不能为空".to_string()));
        }
        if label.trim().is_empty() {
            return Err(IemError::InvalidBusConfig("分轨名称不能为空".to_string()));
        }
        Ok(Self {
            stem_id,
            label,
            category,
            trim_db: 0.0,
            pan: 0.0,
            muted: false,
            solo: false,
            low_cut_hz: 80.0,
            send_to_ambient_detector: matches!(
                category,
                StemCategory::LeadVocal | StemCategory::Drums
            ),
            pre_fader_peak_dbfs: SILENCE_FLOOR_DBFS,
        })
    }

    pub fn validate(&self) -> Result<(), IemError> {
        if self.stem_id.trim().is_empty() || self.label.trim().is_empty() {
            return Err(IemError::InvalidBusConfig(
                "分轨标识或名称不能为空".to_string(),
            ));
        }
        validate_finite_range("分轨增益(dB)", self.trim_db, MIN_TRIM_DB, MAX_TRIM_DB)?;
        validate_finite_range("分轨声像", self.pan, -1.0, 1.0)?;
        validate_finite_range(
            "低切频率(Hz)",
            self.low_cut_hz,
            MIN_LOW_CUT_HZ,
            MAX_LOW_CUT_HZ,
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HearingSafetyLimiterConfig {
    pub mode: LimiterMode,
    pub ceiling_dbfs: f64,
    pub threshold_dbfs: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub lookahead_ms: f64,
    pub max_continuous_spl_db: f64,
    pub emergency_mute_threshold_dbfs: f64,
    pub auto_attenuate_on_sustained_peak: bool,
}

impl Default for HearingSafetyLimiterConfig {
    fn default() -> Self {
        Self {
            mode: LimiterMode::DualStageAdaptive,
            ceiling_dbfs: DEFAULT_SAFETY_CEILING_DBFS,
            threshold_dbfs: DEFAULT_LIMITER_THRESHOLD_DBFS,
            attack_ms: 1.0,
            release_ms: 120.0,
            lookahead_ms: 2.0,
            max_continuous_spl_db: DEFAULT_EXPOSURE_LIMIT_DB,
            emergency_mute_threshold_dbfs: -0.2,
            auto_attenuate_on_sustained_peak: true,
        }
    }
}

impl HearingSafetyLimiterConfig {
    pub fn validate(&self) -> Result<(), IemError> {
        if !self.ceiling_dbfs.is_finite() {
            return Err(IemError::InvalidAudioParam(
                "限幅上限必须为有限数值".to_string(),
            ));
        }
        if self.ceiling_dbfs > SAFETY_CEILING_HARD_MAX_DBFS {
            return Err(IemError::SafetyPolicyViolation(format!(
                "防听损限幅上限不得高于 {SAFETY_CEILING_HARD_MAX_DBFS:.1} dBFS，当前值：{:.2}",
                self.ceiling_dbfs
            )));
        }
        if self.ceiling_dbfs < SAFETY_CEILING_MIN_DBFS {
            return Err(IemError::InvalidAudioParam(format!(
                "限幅上限不得低于 {SAFETY_CEILING_MIN_DBFS:.1} dBFS"
            )));
        }
        validate_finite_range(
            "限幅阈值(dBFS)",
            self.threshold_dbfs,
            SILENCE_FLOOR_DBFS,
            self.ceiling_dbfs,
        )?;
        validate_finite_range(
            "限幅启动时间(ms)",
            self.attack_ms,
            MIN_ATTACK_MS,
            MAX_ATTACK_MS,
        )?;
        validate_finite_range(
            "限幅释放时间(ms)",
            self.release_ms,
            MIN_RELEASE_MS,
            MAX_RELEASE_MS,
        )?;
        validate_finite_range(
            "限幅前瞻时间(ms)",
            self.lookahead_ms,
            MIN_LOOKAHEAD_MS,
            MAX_LOOKAHEAD_MS,
        )?;
        validate_finite_range(
            "持续声压暴露上限(dB)",
            self.max_continuous_spl_db,
            MIN_EXPOSURE_LIMIT_DB,
            MAX_EXPOSURE_LIMIT_DB,
        )?;
        validate_finite_range(
            "紧急静音阈值(dBFS)",
            self.emergency_mute_threshold_dbfs,
            self.ceiling_dbfs,
            0.0,
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AmbientMicDuckingConfig {
    pub enabled: bool,
    pub ambient_mic_trim_db: f64,
    pub trigger_threshold_dbfs: f64,
    pub duck_attenuation_db: f64,
    pub attack_ms: f64,
    pub hold_ms: f64,
    pub release_ms: f64,
    pub allow_manual_open_between_songs: bool,
    pub talkback_override_db: f64,
}

impl Default for AmbientMicDuckingConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            ambient_mic_trim_db: -6.0,
            trigger_threshold_dbfs: -24.0,
            duck_attenuation_db: -18.0,
            attack_ms: 8.0,
            hold_ms: 250.0,
            release_ms: 420.0,
            allow_manual_open_between_songs: true,
            talkback_override_db: -24.0,
        }
    }
}

impl AmbientMicDuckingConfig {
    pub fn validate(&self) -> Result<(), IemError> {
        validate_finite_range(
            "环境麦增益(dB)",
            self.ambient_mic_trim_db,
            MIN_TRIM_DB,
            MAX_TRIM_DB,
        )?;
        validate_finite_range(
            "避让触发阈值(dBFS)",
            self.trigger_threshold_dbfs,
            SILENCE_FLOOR_DBFS,
            0.0,
        )?;
        validate_finite_range(
            "避让衰减量(dB)",
            self.duck_attenuation_db,
            MIN_DUCK_ATTENUATION_DB,
            MAX_DUCK_ATTENUATION_DB,
        )?;
        validate_finite_range(
            "避让启动时间(ms)",
            self.attack_ms,
            MIN_ATTACK_MS,
            MAX_ATTACK_MS,
        )?;
        validate_finite_range("避让保持时间(ms)", self.hold_ms, MIN_HOLD_MS, MAX_HOLD_MS)?;
        validate_finite_range(
            "避让释放时间(ms)",
            self.release_ms,
            MIN_RELEASE_MS,
            MAX_RELEASE_MS,
        )?;
        validate_finite_range(
            "对讲优先衰减量(dB)",
            self.talkback_override_db,
            MIN_DUCK_ATTENUATION_DB,
            MAX_DUCK_ATTENUATION_DB,
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct IemBusTelemetry {
    pub bus_id: String,
    pub musician_name: String,
    pub role: MusicianRole,
    pub peak_left_dbfs: f64,
    pub peak_right_dbfs: f64,
    pub rms_left_dbfs: f64,
    pub rms_right_dbfs: f64,
    pub limiter_reduction_db: f64,
    pub limiter_engaged_frames: u64,
    pub sanitized_non_finite_count: u64,
    pub estimated_exposure_db: f64,
    pub risk_level: HearingRiskLevel,
    pub emergency_muted: bool,
    pub ducking_state: DuckingState,
    pub current_ambient_gain_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IemMixBatchInput {
    pub stem_frames: BTreeMap<String, StereoFrame>,
    pub ambient_mic_frame: StereoFrame,
    pub talkback_active: bool,
    pub between_songs_mode: bool,
    pub frame_duration_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IemMixBatchResult {
    pub output_frame: StereoFrame,
    pub limiter_reduction_db: f64,
    pub ambient_gain_applied_db: f64,
    pub ducking_state: DuckingState,
    pub sanitized_samples: u64,
    pub emergency_triggered: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IemPersonalBus {
    pub bus_id: String,
    pub musician_name: String,
    pub role: MusicianRole,
    pub output_mode: OutputMode,
    pub sample_rate_hz: u32,
    pub master_trim_db: f64,
    pub master_balance: f64,
    pub master_muted: bool,
    pub stems: BTreeMap<String, IemStemChannel>,
    pub limiter: HearingSafetyLimiterConfig,
    pub ducking: AmbientMicDuckingConfig,
    pub active_mute_reasons: BTreeSet<MuteReason>,
    pub ducking_state: DuckingState,
    pub ducking_hold_remaining_ms: f64,
    pub current_ambient_gain_db: f64,
    pub limiter_engaged_frames: u64,
    pub sanitized_non_finite_count: u64,
    pub last_peak_left_dbfs: f64,
    pub last_peak_right_dbfs: f64,
    pub last_rms_left_dbfs: f64,
    pub last_rms_right_dbfs: f64,
    pub last_limiter_reduction_db: f64,
    pub sustained_hot_ms: f64,
}

impl IemPersonalBus {
    pub fn new(
        bus_id: impl Into<String>,
        musician_name: impl Into<String>,
        role: MusicianRole,
        output_mode: OutputMode,
        sample_rate_hz: u32,
    ) -> Result<Self, IemError> {
        let bus_id = bus_id.into();
        let musician_name = musician_name.into();
        if bus_id.trim().is_empty() {
            return Err(IemError::InvalidBusConfig("母线标识不能为空".to_string()));
        }
        if musician_name.trim().is_empty() {
            return Err(IemError::InvalidBusConfig("乐手名称不能为空".to_string()));
        }
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
            return Err(IemError::InvalidAudioParam(format!(
                "采样率必须在 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz 之间"
            )));
        }
        Ok(Self {
            bus_id,
            musician_name,
            role,
            output_mode,
            sample_rate_hz,
            master_trim_db: 0.0,
            master_balance: 0.0,
            master_muted: false,
            stems: BTreeMap::new(),
            limiter: HearingSafetyLimiterConfig::default(),
            ducking: AmbientMicDuckingConfig::default(),
            active_mute_reasons: BTreeSet::new(),
            ducking_state: DuckingState::Open,
            ducking_hold_remaining_ms: 0.0,
            current_ambient_gain_db: 0.0,
            limiter_engaged_frames: 0,
            sanitized_non_finite_count: 0,
            last_peak_left_dbfs: SILENCE_FLOOR_DBFS,
            last_peak_right_dbfs: SILENCE_FLOOR_DBFS,
            last_rms_left_dbfs: SILENCE_FLOOR_DBFS,
            last_rms_right_dbfs: SILENCE_FLOOR_DBFS,
            last_limiter_reduction_db: 0.0,
            sustained_hot_ms: 0.0,
        })
    }

    pub fn add_stem(&mut self, stem: IemStemChannel) -> Result<(), IemError> {
        stem.validate()?;
        if self.stems.len() >= MAX_STEMS_PER_BUS {
            return Err(IemError::CapacityExceeded(format!(
                "单条返听母线最多支持 {MAX_STEMS_PER_BUS} 个分轨"
            )));
        }
        if self.stems.contains_key(&stem.stem_id) {
            return Err(IemError::StemAlreadyExists {
                bus_id: self.bus_id.clone(),
                stem_id: stem.stem_id,
            });
        }
        self.stems.insert(stem.stem_id.clone(), stem);
        Ok(())
    }

    pub fn telemetry(&self) -> IemBusTelemetry {
        let peak_max = self.last_peak_left_dbfs.max(self.last_peak_right_dbfs);
        let rms_max = self.last_rms_left_dbfs.max(self.last_rms_right_dbfs);
        let estimated_exposure_db = (rms_max + 104.0).clamp(0.0, 130.0);
        let risk_level = classify_hearing_risk(
            estimated_exposure_db,
            self.limiter.max_continuous_spl_db,
            self.active_mute_reasons
                .contains(&MuteReason::HearingEmergency),
            peak_max >= self.limiter.ceiling_dbfs,
        );
        IemBusTelemetry {
            bus_id: self.bus_id.clone(),
            musician_name: self.musician_name.clone(),
            role: self.role,
            peak_left_dbfs: self.last_peak_left_dbfs,
            peak_right_dbfs: self.last_peak_right_dbfs,
            rms_left_dbfs: self.last_rms_left_dbfs,
            rms_right_dbfs: self.last_rms_right_dbfs,
            limiter_reduction_db: self.last_limiter_reduction_db,
            limiter_engaged_frames: self.limiter_engaged_frames,
            sanitized_non_finite_count: self.sanitized_non_finite_count,
            estimated_exposure_db,
            risk_level,
            emergency_muted: self
                .active_mute_reasons
                .contains(&MuteReason::HearingEmergency),
            ducking_state: self.ducking_state,
            current_ambient_gain_db: self.current_ambient_gain_db,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct IemSystemSnapshot {
    pub system_id: String,
    pub sample_rate_hz: u32,
    pub bus_count: usize,
    pub global_talkback_active: bool,
    pub global_between_songs_mode: bool,
    pub global_safety_lock: bool,
    pub emergency_muted_buses: Vec<String>,
    pub buses: Vec<IemBusTelemetry>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IemPersonalMixerSystem {
    pub system_id: String,
    pub sample_rate_hz: u32,
    pub buses: BTreeMap<String, IemPersonalBus>,
    pub global_talkback_active: bool,
    pub global_between_songs_mode: bool,
    pub global_safety_lock: bool,
    pub audit_log: Vec<IemAuditEvent>,
    next_audit_seq: u64,
}

impl IemPersonalMixerSystem {
    pub fn new(system_id: impl Into<String>, sample_rate_hz: u32) -> Result<Self, IemError> {
        let system_id = system_id.into();
        if system_id.trim().is_empty() {
            return Err(IemError::InvalidBusConfig("系统标识不能为空".to_string()));
        }
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
            return Err(IemError::InvalidAudioParam(format!(
                "系统采样率必须在 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz 之间"
            )));
        }
        Ok(Self {
            system_id,
            sample_rate_hz,
            buses: BTreeMap::new(),
            global_talkback_active: false,
            global_between_songs_mode: false,
            global_safety_lock: true,
            audit_log: Vec::new(),
            next_audit_seq: 1,
        })
    }

    pub fn safety_ceiling_bounds_dbfs() -> (f64, f64) {
        (SAFETY_CEILING_MIN_DBFS, SAFETY_CEILING_HARD_MAX_DBFS)
    }

    pub fn max_bus_capacity() -> usize {
        MAX_BUS_COUNT
    }

    pub fn register_bus(
        &mut self,
        bus_id: impl Into<String>,
        musician_name: impl Into<String>,
        role: MusicianRole,
        output_mode: OutputMode,
    ) -> Result<(), IemError> {
        if self.buses.len() >= MAX_BUS_COUNT {
            return Err(IemError::CapacityExceeded(format!(
                "返听系统最多支持 {MAX_BUS_COUNT} 条乐手个人母线"
            )));
        }
        let bus = IemPersonalBus::new(
            bus_id,
            musician_name,
            role,
            output_mode,
            self.sample_rate_hz,
        )?;
        if self.buses.contains_key(&bus.bus_id) {
            return Err(IemError::BusAlreadyExists(bus.bus_id));
        }
        let id = bus.bus_id.clone();
        let name = bus.musician_name.clone();
        self.buses.insert(id.clone(), bus);
        self.push_audit(
            &id,
            IemAuditSeverity::Info,
            "BUS_REGISTERED",
            format!("已注册乐手 {name}（{}）个人返听母线", role.label_zh()),
        );
        Ok(())
    }

    pub fn add_stem(&mut self, bus_id: &str, stem: IemStemChannel) -> Result<(), IemError> {
        let bus = self
            .buses
            .get_mut(bus_id)
            .ok_or_else(|| IemError::BusNotFound(bus_id.to_string()))?;
        bus.add_stem(stem)
    }

    pub fn update_stem_mix(
        &mut self,
        bus_id: &str,
        stem_id: &str,
        trim_db: f64,
        pan: f64,
        muted: bool,
        solo: bool,
    ) -> Result<(), IemError> {
        validate_finite_range("分轨增益(dB)", trim_db, MIN_TRIM_DB, MAX_TRIM_DB)?;
        validate_finite_range("分轨声像", pan, -1.0, 1.0)?;
        let bus = self
            .buses
            .get_mut(bus_id)
            .ok_or_else(|| IemError::BusNotFound(bus_id.to_string()))?;
        let stem = bus
            .stems
            .get_mut(stem_id)
            .ok_or_else(|| IemError::StemNotFound {
                bus_id: bus_id.to_string(),
                stem_id: stem_id.to_string(),
            })?;
        stem.trim_db = trim_db;
        stem.pan = pan;
        stem.muted = muted;
        stem.solo = solo;
        Ok(())
    }

    pub fn update_limiter_config(
        &mut self,
        bus_id: &str,
        config: HearingSafetyLimiterConfig,
    ) -> Result<(), IemError> {
        config.validate()?;
        if self.global_safety_lock && config.ceiling_dbfs > DEFAULT_SAFETY_CEILING_DBFS + 3.0 {
            return Err(IemError::SafetyPolicyViolation(format!(
                "全局安全锁已开启，禁止将限幅上限提升至 {:.2} dBFS 以上",
                DEFAULT_SAFETY_CEILING_DBFS + 3.0
            )));
        }
        let ceiling_dbfs = config.ceiling_dbfs;
        let bus = self
            .buses
            .get_mut(bus_id)
            .ok_or_else(|| IemError::BusNotFound(bus_id.to_string()))?;
        bus.limiter = config;
        self.push_audit(
            bus_id,
            IemAuditSeverity::Info,
            "LIMITER_UPDATED",
            format!("已更新防听损限幅上限至 {ceiling_dbfs:.2} dBFS"),
        );
        Ok(())
    }

    pub fn update_ducking_config(
        &mut self,
        bus_id: &str,
        config: AmbientMicDuckingConfig,
    ) -> Result<(), IemError> {
        config.validate()?;
        let bus = self
            .buses
            .get_mut(bus_id)
            .ok_or_else(|| IemError::BusNotFound(bus_id.to_string()))?;
        bus.ducking = config;
        if !bus.ducking.enabled {
            bus.ducking_state = DuckingState::ForcedBypass;
            bus.current_ambient_gain_db = 0.0;
        } else if bus.ducking_state == DuckingState::ForcedBypass {
            bus.ducking_state = DuckingState::Open;
        }
        Ok(())
    }

    pub fn set_master_controls(
        &mut self,
        bus_id: &str,
        trim_db: f64,
        balance: f64,
        muted: bool,
    ) -> Result<(), IemError> {
        validate_finite_range("母线总增益(dB)", trim_db, MIN_TRIM_DB, MAX_TRIM_DB)?;
        validate_finite_range("母线左右平衡", balance, -1.0, 1.0)?;
        let bus = self
            .buses
            .get_mut(bus_id)
            .ok_or_else(|| IemError::BusNotFound(bus_id.to_string()))?;
        bus.master_trim_db = trim_db;
        bus.master_balance = balance;
        bus.master_muted = muted;
        if muted {
            bus.active_mute_reasons.insert(MuteReason::Manual);
        } else {
            bus.active_mute_reasons.remove(&MuteReason::Manual);
        }
        Ok(())
    }

    pub fn set_global_safety_lock(&mut self, locked: bool) {
        self.global_safety_lock = locked;
        self.push_audit(
            "system",
            IemAuditSeverity::Info,
            "SAFETY_LOCK_CHANGED",
            if locked {
                "已开启全局防听损安全锁".to_string()
            } else {
                "已解除全局防听损安全锁".to_string()
            },
        );
    }

    pub fn clear_emergency_mute(
        &mut self,
        bus_id: &str,
        operator_confirmed: bool,
    ) -> Result<(), IemError> {
        if !operator_confirmed {
            return Err(IemError::SafetyPolicyViolation(
                "解除防听损紧急静音必须经过调音师二次确认".to_string(),
            ));
        }
        let bus = self
            .buses
            .get_mut(bus_id)
            .ok_or_else(|| IemError::BusNotFound(bus_id.to_string()))?;
        bus.active_mute_reasons
            .remove(&MuteReason::HearingEmergency);
        bus.sustained_hot_ms = 0.0;
        self.push_audit(
            bus_id,
            IemAuditSeverity::Info,
            "EMERGENCY_CLEARED",
            "调音师已确认并解除防听损紧急静音".to_string(),
        );
        Ok(())
    }

    pub fn process_bus_frame(
        &mut self,
        bus_id: &str,
        input: &IemMixBatchInput,
    ) -> Result<IemMixBatchResult, IemError> {
        validate_finite_range("帧时长(ms)", input.frame_duration_ms, 0.1, 100.0)?;
        let global_talkback = self.global_talkback_active || input.talkback_active;
        let global_between = self.global_between_songs_mode || input.between_songs_mode;

        let mut sanitized_samples = 0_u64;
        let mut emergency_triggered = false;

        let (result_frame, reduction_db, ambient_gain_db, duck_state) = {
            let bus = self
                .buses
                .get_mut(bus_id)
                .ok_or_else(|| IemError::BusNotFound(bus_id.to_string()))?;

            let any_solo = bus.stems.values().any(|s| s.solo);
            let mut sum_left = 0.0_f64;
            let mut sum_right = 0.0_f64;
            let mut detector_peak_lin = 0.0_f64;

            for (stem_id, stem) in &mut bus.stems {
                let raw = input
                    .stem_frames
                    .get(stem_id)
                    .copied()
                    .unwrap_or_else(StereoFrame::silence);
                let (sl, cleaned_l) = sanitize_sample(raw.left);
                let (sr, cleaned_r) = sanitize_sample(raw.right);
                sanitized_samples += u64::from(cleaned_l) + u64::from(cleaned_r);
                let peak_lin = sl.abs().max(sr.abs());
                stem.pre_fader_peak_dbfs = linear_to_db(peak_lin);

                let audible = !stem.muted && (!any_solo || stem.solo);
                if !audible {
                    continue;
                }
                let gain = db_to_linear(stem.trim_db);
                let (pan_l, pan_r) = constant_power_pan(stem.pan);
                let out_l = sl * gain * pan_l;
                let out_r = sr * gain * pan_r;
                sum_left += out_l;
                sum_right += out_r;
                if stem.send_to_ambient_detector {
                    detector_peak_lin = detector_peak_lin.max(out_l.abs().max(out_r.abs()));
                }
            }

            let detector_dbfs = linear_to_db(detector_peak_lin);
            let duck_result = step_ambient_ducking(
                &bus.ducking,
                bus.ducking_state,
                bus.current_ambient_gain_db,
                bus.ducking_hold_remaining_ms,
                detector_dbfs,
                global_talkback,
                global_between,
                input.frame_duration_ms,
            );
            bus.ducking_state = duck_result.state;
            bus.current_ambient_gain_db = duck_result.applied_gain_db;
            bus.ducking_hold_remaining_ms = duck_result.hold_remaining_ms;

            let (amb_l_raw, amb_cleaned_l) = sanitize_sample(input.ambient_mic_frame.left);
            let (amb_r_raw, amb_cleaned_r) = sanitize_sample(input.ambient_mic_frame.right);
            sanitized_samples += u64::from(amb_cleaned_l) + u64::from(amb_cleaned_r);
            let amb_gain =
                db_to_linear(bus.ducking.ambient_mic_trim_db + bus.current_ambient_gain_db);
            sum_left += amb_l_raw * amb_gain;
            sum_right += amb_r_raw * amb_gain;

            let master_gain = db_to_linear(bus.master_trim_db);
            let (bal_l, bal_r) = constant_power_pan(bus.master_balance);
            let mut out_l = sum_left * master_gain * bal_l;
            let mut out_r = sum_right * master_gain * bal_r;

            match bus.output_mode {
                OutputMode::StereoIem => {}
                OutputMode::DualMono => {
                    let mono = (out_l + out_r) * 0.5;
                    out_l = mono;
                    out_r = mono;
                }
                OutputMode::MonoFloorWedge => {
                    let mono = (out_l + out_r) * 0.5;
                    out_l = mono;
                    out_r = 0.0;
                }
            }

            let pre_lim_peak_dbfs = linear_to_db(out_l.abs().max(out_r.abs()));
            if pre_lim_peak_dbfs >= bus.limiter.emergency_mute_threshold_dbfs {
                bus.active_mute_reasons.insert(MuteReason::HearingEmergency);
                emergency_triggered = true;
            }

            let mut lim_reduction_db = 0.0_f64;
            if bus.master_muted
                || bus
                    .active_mute_reasons
                    .contains(&MuteReason::HearingEmergency)
            {
                out_l = 0.0;
                out_r = 0.0;
            } else {
                let lim_out = apply_safety_limiter(
                    StereoFrame {
                        left: out_l,
                        right: out_r,
                    },
                    &bus.limiter,
                    bus.sustained_hot_ms,
                    input.frame_duration_ms,
                );
                out_l = lim_out.frame.left;
                out_r = lim_out.frame.right;
                lim_reduction_db = lim_out.reduction_db;
                bus.sustained_hot_ms = lim_out.sustained_hot_ms;
                if lim_reduction_db < -0.01 {
                    bus.limiter_engaged_frames = bus.limiter_engaged_frames.saturating_add(1);
                }
            }

            let (final_l, fin_clean_l) = sanitize_sample(out_l);
            let (final_r, fin_clean_r) = sanitize_sample(out_r);
            sanitized_samples += u64::from(fin_clean_l) + u64::from(fin_clean_r);
            bus.sanitized_non_finite_count = bus
                .sanitized_non_finite_count
                .saturating_add(sanitized_samples);

            bus.last_peak_left_dbfs = linear_to_db(final_l.abs());
            bus.last_peak_right_dbfs = linear_to_db(final_r.abs());
            bus.last_rms_left_dbfs = linear_to_db((final_l * final_l).sqrt());
            bus.last_rms_right_dbfs = linear_to_db((final_r * final_r).sqrt());
            bus.last_limiter_reduction_db = lim_reduction_db;

            (
                StereoFrame {
                    left: final_l,
                    right: final_r,
                },
                lim_reduction_db,
                bus.current_ambient_gain_db,
                bus.ducking_state,
            )
        };

        if emergency_triggered {
            self.push_audit(
                bus_id,
                IemAuditSeverity::Critical,
                "HEARING_EMERGENCY_MUTE",
                "检测到超阈值瞬态峰值，已触发防听损紧急静音保护".to_string(),
            );
        }

        Ok(IemMixBatchResult {
            output_frame: result_frame,
            limiter_reduction_db: reduction_db,
            ambient_gain_applied_db: ambient_gain_db,
            ducking_state: duck_state,
            sanitized_samples,
            emergency_triggered,
        })
    }

    pub fn snapshot(&self) -> IemSystemSnapshot {
        let mut buses = Vec::with_capacity(self.buses.len());
        let mut emergency_muted_buses = Vec::new();
        for bus in self.buses.values() {
            let t = bus.telemetry();
            if t.emergency_muted {
                emergency_muted_buses.push(t.bus_id.clone());
            }
            buses.push(t);
        }
        IemSystemSnapshot {
            system_id: self.system_id.clone(),
            sample_rate_hz: self.sample_rate_hz,
            bus_count: buses.len(),
            global_talkback_active: self.global_talkback_active,
            global_between_songs_mode: self.global_between_songs_mode,
            global_safety_lock: self.global_safety_lock,
            emergency_muted_buses,
            buses,
        }
    }

    pub fn encode_spec_summary(&self) -> String {
        let mut out = format!(
            "system_id={}|sample_rate_hz={}|bus_count={}|safety_lock={}\n",
            self.system_id,
            self.sample_rate_hz,
            self.buses.len(),
            self.global_safety_lock
        );
        for bus in self.buses.values() {
            out.push_str(&format!(
                "bus={}|role={}|mode={}|stems={}|ceiling_dbfs={:.2}|duck_state={:?}|emergency={}\n",
                bus.bus_id,
                bus.role.label_zh(),
                bus.output_mode.label_zh(),
                bus.stems.len(),
                bus.limiter.ceiling_dbfs,
                bus.ducking_state,
                bus.active_mute_reasons
                    .contains(&MuteReason::HearingEmergency)
            ));
        }
        out
    }

    fn push_audit(
        &mut self,
        bus_id: &str,
        severity: IemAuditSeverity,
        code: &str,
        message: String,
    ) {
        if self.audit_log.len() >= MAX_AUDIT_EVENTS {
            self.audit_log.remove(0);
        }
        let seq = self.next_audit_seq;
        self.next_audit_seq = self.next_audit_seq.saturating_add(1);
        self.audit_log.push(IemAuditEvent {
            seq,
            bus_id: bus_id.to_string(),
            severity,
            code: code.to_string(),
            message,
        });
    }
}

struct DuckStepResult {
    state: DuckingState,
    applied_gain_db: f64,
    hold_remaining_ms: f64,
}

fn step_ambient_ducking(
    config: &AmbientMicDuckingConfig,
    current_state: DuckingState,
    current_gain_db: f64,
    hold_remaining_ms: f64,
    detector_dbfs: f64,
    talkback_active: bool,
    between_songs_mode: bool,
    dt_ms: f64,
) -> DuckStepResult {
    if !config.enabled {
        return DuckStepResult {
            state: DuckingState::ForcedBypass,
            applied_gain_db: 0.0,
            hold_remaining_ms: 0.0,
        };
    }

    if between_songs_mode && config.allow_manual_open_between_songs && !talkback_active {
        let next_gain = approach_db(current_gain_db, 0.0, config.release_ms, dt_ms);
        let next_state = if (next_gain - 0.0).abs() < 0.05 {
            DuckingState::Open
        } else {
            DuckingState::Releasing
        };
        return DuckStepResult {
            state: next_state,
            applied_gain_db: next_gain,
            hold_remaining_ms: 0.0,
        };
    }

    let triggered = talkback_active || detector_dbfs >= config.trigger_threshold_dbfs;
    let target_db = if talkback_active {
        config.talkback_override_db.min(config.duck_attenuation_db)
    } else {
        config.duck_attenuation_db
    };

    if triggered {
        let next_gain = approach_db(current_gain_db, target_db, config.attack_ms, dt_ms);
        let next_state = if (next_gain - target_db).abs() < 0.1 {
            DuckingState::Ducking
        } else {
            DuckingState::Attacking
        };
        return DuckStepResult {
            state: next_state,
            applied_gain_db: next_gain,
            hold_remaining_ms: config.hold_ms,
        };
    }

    if hold_remaining_ms > 0.0 {
        let remaining = (hold_remaining_ms - dt_ms).max(0.0);
        return DuckStepResult {
            state: DuckingState::Ducking,
            applied_gain_db: current_gain_db,
            hold_remaining_ms: remaining,
        };
    }

    let next_gain = approach_db(current_gain_db, 0.0, config.release_ms, dt_ms);
    let next_state = if (next_gain - 0.0).abs() < 0.05 {
        DuckingState::Open
    } else if current_state == DuckingState::Open {
        DuckingState::Open
    } else {
        DuckingState::Releasing
    };
    DuckStepResult {
        state: next_state,
        applied_gain_db: next_gain,
        hold_remaining_ms: 0.0,
    }
}

struct LimiterStepResult {
    frame: StereoFrame,
    reduction_db: f64,
    sustained_hot_ms: f64,
}

fn apply_safety_limiter(
    frame: StereoFrame,
    config: &HearingSafetyLimiterConfig,
    prev_sustained_hot_ms: f64,
    dt_ms: f64,
) -> LimiterStepResult {
    let peak = frame.peak_abs();
    let peak_dbfs = linear_to_db(peak);
    let ceiling_lin = db_to_linear(config.ceiling_dbfs);

    let mut sustained_hot_ms = if peak_dbfs >= config.threshold_dbfs {
        (prev_sustained_hot_ms + dt_ms).min(SUSTAINED_HOT_LIMIT_MS * 4.0)
    } else {
        (prev_sustained_hot_ms - dt_ms * 2.0).max(0.0)
    };

    let mut target_reduction_db = 0.0_f64;
    if peak_dbfs > config.threshold_dbfs {
        match config.mode {
            LimiterMode::HardPeakSafety => {
                if peak_dbfs > config.ceiling_dbfs {
                    target_reduction_db = config.ceiling_dbfs - peak_dbfs;
                }
            }
            LimiterMode::SoftKneeBrickwall => {
                let range = (config.ceiling_dbfs - config.threshold_dbfs).max(0.5);
                let over = peak_dbfs - config.threshold_dbfs;
                let compressed = config.threshold_dbfs + (over / (1.0 + over / range));
                target_reduction_db = (compressed - peak_dbfs).min(0.0);
                if peak_dbfs + target_reduction_db > config.ceiling_dbfs {
                    target_reduction_db = config.ceiling_dbfs - peak_dbfs;
                }
            }
            LimiterMode::DualStageAdaptive => {
                if peak_dbfs > config.ceiling_dbfs {
                    target_reduction_db = config.ceiling_dbfs - peak_dbfs;
                } else {
                    target_reduction_db = (config.threshold_dbfs - peak_dbfs) * 0.35;
                }
                if config.auto_attenuate_on_sustained_peak
                    && sustained_hot_ms >= SUSTAINED_HOT_LIMIT_MS
                {
                    target_reduction_db -= 3.0;
                    sustained_hot_ms = SUSTAINED_HOT_LIMIT_MS;
                }
            }
        }
    }

    let gain = db_to_linear(target_reduction_db);
    let mut out_l = frame.left * gain;
    let mut out_r = frame.right * gain;

    if out_l.abs() > ceiling_lin {
        out_l = ceiling_lin.copysign(out_l);
    }
    if out_r.abs() > ceiling_lin {
        out_r = ceiling_lin.copysign(out_r);
    }

    LimiterStepResult {
        frame: StereoFrame {
            left: out_l,
            right: out_r,
        },
        reduction_db: target_reduction_db,
        sustained_hot_ms,
    }
}

fn classify_hearing_risk(
    estimated_exposure_db: f64,
    limit_db: f64,
    emergency_muted: bool,
    at_ceiling: bool,
) -> HearingRiskLevel {
    if emergency_muted || estimated_exposure_db >= limit_db + 3.0 {
        HearingRiskLevel::Critical
    } else if estimated_exposure_db >= limit_db || at_ceiling {
        HearingRiskLevel::Warning
    } else if estimated_exposure_db >= limit_db - 6.0 {
        HearingRiskLevel::Caution
    } else {
        HearingRiskLevel::Safe
    }
}

fn approach_db(current_db: f64, target_db: f64, time_constant_ms: f64, dt_ms: f64) -> f64 {
    if (target_db - current_db).abs() < 1.0e-6 {
        return target_db;
    }
    let ratio = (dt_ms / time_constant_ms.max(0.1)).clamp(0.0, 1.0);
    current_db + (target_db - current_db) * ratio
}

pub fn sanitize_sample(sample: f64) -> (f64, bool) {
    if !sample.is_finite() || sample.abs() < DENORMAL_THRESHOLD {
        if sample == 0.0 {
            (0.0, false)
        } else {
            (0.0, true)
        }
    } else {
        (sample, false)
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() || db <= SILENCE_FLOOR_DBFS {
        0.0
    } else {
        10.0_f64.powf(db / 20.0)
    }
}

pub fn linear_to_db(linear: f64) -> f64 {
    let abs = linear.abs();
    if !abs.is_finite() || abs < DENORMAL_THRESHOLD {
        SILENCE_FLOOR_DBFS
    } else {
        (20.0 * abs.log10()).max(SILENCE_FLOOR_DBFS)
    }
}

fn constant_power_pan(pan: f64) -> (f64, f64) {
    let clamped = pan.clamp(-1.0, 1.0);
    let angle = (clamped + 1.0) * 0.25 * core::f64::consts::PI;
    (angle.cos(), angle.sin())
}

fn validate_finite_range(name: &str, value: f64, min: f64, max: f64) -> Result<(), IemError> {
    if !value.is_finite() {
        return Err(IemError::InvalidAudioParam(format!(
            "{name} 必须为有限数值"
        )));
    }
    if value < min || value > max {
        return Err(IemError::InvalidAudioParam(format!(
            "{name} 超出允许范围 [{min:.2}, {max:.2}]，当前值：{value:.2}"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
