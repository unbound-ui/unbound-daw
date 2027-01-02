use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_SPEAKER_SETS: usize = 16;
const MAX_INPUT_SOURCES: usize = 24;
const MAX_SNAPSHOTS: usize = 64;
const MIN_SAMPLE_RATE_HZ: u32 = 44_100;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_TRIM_DB: f64 = -48.0;
const MAX_TRIM_DB: f64 = 24.0;
const MIN_DELAY_MS: f64 = 0.0;
const MAX_DELAY_MS: f64 = 250.0;
const MIN_DISTANCE_M: f64 = 0.2;
const MAX_DISTANCE_M: f64 = 30.0;
const DEFAULT_SPEED_OF_SOUND_MPS: f64 = 343.0;
const MIN_VOLUME_DB: f64 = -120.0;
const MAX_VOLUME_DB: f64 = 12.0;
const MIN_DIM_DB: f64 = -60.0;
const MAX_DIM_DB: f64 = -3.0;
const MIN_FADE_MS: f64 = 0.0;
const MAX_FADE_MS: f64 = 500.0;
const MIN_SPL_TARGET_DB: f64 = 60.0;
const MAX_SPL_TARGET_DB: f64 = 95.0;
const MIN_MONO_LAW_DB: f64 = -6.0;
const MAX_MONO_LAW_DB: f64 = 0.0;
const MIN_CROSSOVER_HZ: f64 = 40.0;
const MAX_CROSSOVER_HZ: f64 = 200.0;
const SILENCE_LINEAR_FLOOR: f64 = 1e-6;
const SILENCE_DB_FLOOR: f64 = -120.0;
const DEFAULT_MAX_SWITCH_DELTA_SPL_DB: f64 = 3.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MonitorControllerError {
    InvalidValue {
        field: String,
        detail: String,
    },
    DuplicateId {
        entity: String,
        id: String,
    },
    NotFound {
        entity: String,
        id: String,
    },
    LimitExceeded {
        entity: String,
        max: usize,
        actual: usize,
    },
    SafetyViolation {
        detail: String,
    },
    StateConflict {
        detail: String,
    },
    EmptyCollection {
        entity: String,
    },
}

impl fmt::Display for MonitorControllerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidValue { field, detail } => write!(f, "字段“{field}”取值无效：{detail}"),
            Self::DuplicateId { entity, id } => write!(f, "{entity}标识重复：{id}"),
            Self::NotFound { entity, id } => write!(f, "未找到{entity}：{id}"),
            Self::LimitExceeded {
                entity,
                max,
                actual,
            } => {
                write!(f, "{entity}数量超出上限：最多 {max} 项，实际 {actual} 项")
            }
            Self::SafetyViolation { detail } => write!(f, "监听安全保护拦截：{detail}"),
            Self::StateConflict { detail } => write!(f, "监听控制器状态冲突：{detail}"),
            Self::EmptyCollection { entity } => write!(f, "{entity}不能为空"),
        }
    }
}

impl std::error::Error for MonitorControllerError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpeakerLayout {
    MonoCube,
    Stereo,
    StereoPlusSub,
    Lcr,
    Surround51,
    Surround71,
}

impl SpeakerLayout {
    pub fn code(self) -> &'static str {
        match self {
            Self::MonoCube => "1.0",
            Self::Stereo => "2.0",
            Self::StereoPlusSub => "2.1",
            Self::Lcr => "3.0",
            Self::Surround51 => "5.1",
            Self::Surround71 => "7.1",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MonoCube => "单声道参考箱 1.0",
            Self::Stereo => "立体声 2.0",
            Self::StereoPlusSub => "立体声加低音炮 2.1",
            Self::Lcr => "左中右 3.0",
            Self::Surround51 => "环绕声 5.1",
            Self::Surround71 => "环绕声 7.1",
        }
    }

    pub fn required_channels(self) -> &'static [SpeakerChannel] {
        use SpeakerChannel::{C, L, Lfe, Lrs, Ls, R, Rrs, Rs};
        match self {
            Self::MonoCube => &[C],
            Self::Stereo => &[L, R],
            Self::StereoPlusSub => &[L, R, Lfe],
            Self::Lcr => &[L, R, C],
            Self::Surround51 => &[L, R, C, Lfe, Ls, Rs],
            Self::Surround71 => &[L, R, C, Lfe, Ls, Rs, Lrs, Rrs],
        }
    }

    pub fn has_lfe(self) -> bool {
        self.required_channels().contains(&SpeakerChannel::Lfe)
    }

    pub fn all() -> &'static [Self] {
        &[
            Self::MonoCube,
            Self::Stereo,
            Self::StereoPlusSub,
            Self::Lcr,
            Self::Surround51,
            Self::Surround71,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpeakerRole {
    Main,
    Nearfield,
    Midfield,
    AltA,
    AltB,
    SmallReference,
}

impl SpeakerRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Main => "主监听",
            Self::Nearfield => "近场监听",
            Self::Midfield => "中场监听",
            Self::AltA => "备选监听 A",
            Self::AltB => "备选监听 B",
            Self::SmallReference => "小型参考箱",
        }
    }

    pub fn is_alt(self) -> bool {
        matches!(self, Self::AltA | Self::AltB | Self::SmallReference)
    }

    pub fn all() -> &'static [Self] {
        &[
            Self::Main,
            Self::Nearfield,
            Self::Midfield,
            Self::AltA,
            Self::AltB,
            Self::SmallReference,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpeakerChannel {
    L,
    R,
    C,
    Lfe,
    Ls,
    Rs,
    Lrs,
    Rrs,
}

impl SpeakerChannel {
    pub fn code(self) -> &'static str {
        match self {
            Self::L => "L",
            Self::R => "R",
            Self::C => "C",
            Self::Lfe => "LFE",
            Self::Ls => "Ls",
            Self::Rs => "Rs",
            Self::Lrs => "Lrs",
            Self::Rrs => "Rrs",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::L => "左声道",
            Self::R => "右声道",
            Self::C => "中置声道",
            Self::Lfe => "低频效果声道",
            Self::Ls => "左环绕",
            Self::Rs => "右环绕",
            Self::Lrs => "左后环绕",
            Self::Rrs => "右后环绕",
        }
    }

    pub fn is_left_side(self) -> bool {
        matches!(self, Self::L | Self::Ls | Self::Lrs)
    }

    pub fn is_right_side(self) -> bool {
        matches!(self, Self::R | Self::Rs | Self::Rrs)
    }

    pub fn is_lfe(self) -> bool {
        matches!(self, Self::Lfe)
    }

    pub fn all() -> &'static [Self] {
        &[
            Self::L,
            Self::R,
            Self::C,
            Self::Lfe,
            Self::Ls,
            Self::Rs,
            Self::Lrs,
            Self::Rrs,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MonitorInputSource {
    MainMix,
    CueA,
    CueB,
    ExternalLine,
    ReferenceTrack,
    Loopback,
}

impl MonitorInputSource {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MainMix => "主混音输出",
            Self::CueA => "返听母线 A",
            Self::CueB => "返听母线 B",
            Self::ExternalLine => "外部线路输入",
            Self::ReferenceTrack => "参考曲目",
            Self::Loopback => "系统回环",
        }
    }

    pub fn all() -> &'static [Self] {
        &[
            Self::MainMix,
            Self::CueA,
            Self::CueB,
            Self::ExternalLine,
            Self::ReferenceTrack,
            Self::Loopback,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DownmixMode {
    StereoDirect,
    MonoSum,
    MonoLeftOnly,
    MonoRightOnly,
    MidOnly,
    SideOnly,
    PolarityInvertLeft,
    PolarityInvertRight,
}

impl DownmixMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StereoDirect => "立体声直通",
            Self::MonoSum => "单声道合并",
            Self::MonoLeftOnly => "仅左声道",
            Self::MonoRightOnly => "仅右声道",
            Self::MidOnly => "仅中间信号(M)",
            Self::SideOnly => "仅侧边信号(S)",
            Self::PolarityInvertLeft => "左声道反相",
            Self::PolarityInvertRight => "右声道反相",
        }
    }

    pub fn is_mono_fold(self) -> bool {
        matches!(
            self,
            Self::MonoSum | Self::MonoLeftOnly | Self::MonoRightOnly | Self::MidOnly
        )
    }

    pub fn all() -> &'static [Self] {
        &[
            Self::StereoDirect,
            Self::MonoSum,
            Self::MonoLeftOnly,
            Self::MonoRightOnly,
            Self::MidOnly,
            Self::SideOnly,
            Self::PolarityInvertLeft,
            Self::PolarityInvertRight,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SoloMuteMode {
    Normal,
    Dimmed,
    Cut,
    SafeLocked,
}

impl SoloMuteMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Normal => "正常监听",
            Self::Dimmed => "已衰减",
            Self::Cut => "已静音切断",
            Self::SafeLocked => "安全锁定",
        }
    }

    pub fn is_muted(self) -> bool {
        matches!(self, Self::Cut | Self::SafeLocked)
    }

    pub fn all() -> &'static [Self] {
        &[Self::Normal, Self::Dimmed, Self::Cut, Self::SafeLocked]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CalibrationStandard {
    K20,
    K14,
    K12,
    DolbyAtmos79,
    Film85,
    Nearfield74,
}

impl CalibrationStandard {
    pub fn target_spl_db(self) -> f64 {
        match self {
            Self::K20 => 83.0,
            Self::K14 => 77.0,
            Self::K12 => 75.0,
            Self::DolbyAtmos79 => 79.0,
            Self::Film85 => 85.0,
            Self::Nearfield74 => 74.0,
        }
    }

    pub fn pink_noise_dbfs(self) -> f64 {
        match self {
            Self::K14 => -14.0,
            Self::K12 => -12.0,
            _ => -20.0,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::K20 => "K-20 参考标准",
            Self::K14 => "K-14 参考标准",
            Self::K12 => "K-12 参考标准",
            Self::DolbyAtmos79 => "Dolby Atmos 79 dBC",
            Self::Film85 => "电影混音 85 dBC",
            Self::Nearfield74 => "近场监听 74 dBC",
        }
    }

    pub fn all() -> &'static [Self] {
        &[
            Self::K20,
            Self::K14,
            Self::K12,
            Self::DolbyAtmos79,
            Self::Film85,
            Self::Nearfield74,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SwitchingFadeShape {
    Linear,
    EqualPower,
    SCurve,
    Cosine,
}

impl SwitchingFadeShape {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性淡变",
            Self::EqualPower => "等功率淡变",
            Self::SCurve => "S 型平滑淡变",
            Self::Cosine => "余弦淡变",
        }
    }

    pub fn all() -> &'static [Self] {
        &[Self::Linear, Self::EqualPower, Self::SCurve, Self::Cosine]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OutputProtectionLevel {
    Standard,
    Strict,
    BypassWarned,
}

impl OutputProtectionLevel {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Standard => "标准保护",
            Self::Strict => "严格保护",
            Self::BypassWarned => "旁路警示",
        }
    }

    pub fn all() -> &'static [Self] {
        &[Self::Standard, Self::Strict, Self::BypassWarned]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MonitorAuditSeverity {
    Info,
    Warning,
    Critical,
}

impl MonitorAuditSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Critical => "严重",
        }
    }

    pub fn all() -> &'static [Self] {
        &[Self::Info, Self::Warning, Self::Critical]
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() || db <= SILENCE_DB_FLOOR {
        return 0.0;
    }
    10.0_f64.powf(db / 20.0)
}

pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= SILENCE_LINEAR_FLOOR {
        return SILENCE_DB_FLOOR;
    }
    20.0 * linear.log10()
}

pub fn evaluate_crossfade(progress: f64, shape: SwitchingFadeShape) -> (f64, f64) {
    if !progress.is_finite() {
        return (1.0, 0.0);
    }
    let t = progress.clamp(0.0, 1.0);
    match shape {
        SwitchingFadeShape::Linear => (1.0 - t, t),
        SwitchingFadeShape::EqualPower => {
            let a = t * core::f64::consts::FRAC_PI_2;
            (a.cos(), a.sin())
        }
        SwitchingFadeShape::SCurve => {
            let s = t * t * (3.0 - 2.0 * t);
            (1.0 - s, s)
        }
        SwitchingFadeShape::Cosine => {
            let c = 0.5 - 0.5 * (t * core::f64::consts::PI).cos();
            (1.0 - c, c)
        }
    }
}

pub fn ms_to_samples(ms: f64, sample_rate_hz: u32) -> u64 {
    if !ms.is_finite() || ms <= 0.0 || sample_rate_hz == 0 {
        return 0;
    }
    ((ms / 1000.0) * f64::from(sample_rate_hz)).round() as u64
}

pub fn meters_to_ms(distance_m: f64, speed_of_sound_mps: f64) -> f64 {
    if !distance_m.is_finite()
        || !speed_of_sound_mps.is_finite()
        || distance_m <= 0.0
        || speed_of_sound_mps <= 0.0
    {
        return 0.0;
    }
    (distance_m / speed_of_sound_mps) * 1000.0
}

pub fn validate_range(
    field: &str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), MonitorControllerError> {
    if !value.is_finite() {
        return Err(MonitorControllerError::InvalidValue {
            field: field.to_owned(),
            detail: "数值必须为有限实数".to_owned(),
        });
    }
    if value < min || value > max {
        return Err(MonitorControllerError::InvalidValue {
            field: field.to_owned(),
            detail: format!("数值 {value:.3} 超出允许范围 [{min:.3}, {max:.3}]"),
        });
    }
    Ok(())
}

pub fn validate_id(entity: &str, id: &str) -> Result<(), MonitorControllerError> {
    let trimmed = id.trim();
    if trimmed.is_empty() {
        return Err(MonitorControllerError::InvalidValue {
            field: format!("{entity}标识"),
            detail: "标识不能为空".to_owned(),
        });
    }
    if trimmed.len() > 64 {
        return Err(MonitorControllerError::InvalidValue {
            field: format!("{entity}标识"),
            detail: format!("长度 {} 超出上限 64", trimmed.len()),
        });
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.')
    {
        return Err(MonitorControllerError::InvalidValue {
            field: format!("{entity}标识"),
            detail: "仅允许 ASCII 字母、数字、下划线、连字符与点号".to_owned(),
        });
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelTrimOffset {
    pub gain_db: f64,
    pub delay_ms: f64,
    pub polarity_inverted: bool,
    pub muted: bool,
    pub distance_m: f64,
}

impl Default for ChannelTrimOffset {
    fn default() -> Self {
        Self {
            gain_db: 0.0,
            delay_ms: 0.0,
            polarity_inverted: false,
            muted: false,
            distance_m: 1.5,
        }
    }
}

impl ChannelTrimOffset {
    pub fn validate(&self, ch: SpeakerChannel) -> Result<(), MonitorControllerError> {
        let p = ch.code();
        validate_range(
            &format!("声道{p}增益(dB)"),
            self.gain_db,
            MIN_TRIM_DB,
            MAX_TRIM_DB,
        )?;
        validate_range(
            &format!("声道{p}延迟(ms)"),
            self.delay_ms,
            MIN_DELAY_MS,
            MAX_DELAY_MS,
        )?;
        validate_range(
            &format!("声道{p}距离(m)"),
            self.distance_m,
            MIN_DISTANCE_M,
            MAX_DISTANCE_M,
        )?;
        Ok(())
    }

    pub fn linear_gain(&self) -> f64 {
        if self.muted {
            return 0.0;
        }
        let mag = db_to_linear(self.gain_db);
        if self.polarity_inverted { -mag } else { mag }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerCalibration {
    pub standard: CalibrationStandard,
    pub target_spl_db: f64,
    pub pink_noise_dbfs: f64,
    pub measured_spl_db: f64,
    pub ambient_noise_dba: f64,
    pub trim_offset_db: f64,
    pub auto_level_match: bool,
    pub verified_timestamp_sec: Option<u64>,
}

impl Default for SpeakerCalibration {
    fn default() -> Self {
        let s = CalibrationStandard::DolbyAtmos79;
        Self {
            standard: s,
            target_spl_db: s.target_spl_db(),
            pink_noise_dbfs: s.pink_noise_dbfs(),
            measured_spl_db: s.target_spl_db(),
            ambient_noise_dba: 24.0,
            trim_offset_db: 0.0,
            auto_level_match: true,
            verified_timestamp_sec: None,
        }
    }
}

impl SpeakerCalibration {
    pub fn validate(&self) -> Result<(), MonitorControllerError> {
        validate_range(
            "目标声压级(dB)",
            self.target_spl_db,
            MIN_SPL_TARGET_DB,
            MAX_SPL_TARGET_DB,
        )?;
        validate_range("粉红噪声电平(dBFS)", self.pink_noise_dbfs, -36.0, -6.0)?;
        validate_range("实测声压级(dB)", self.measured_spl_db, 40.0, 115.0)?;
        validate_range("环境噪声(dBA)", self.ambient_noise_dba, 0.0, 70.0)?;
        validate_range(
            "校准偏移(dB)",
            self.trim_offset_db,
            MIN_TRIM_DB,
            MAX_TRIM_DB,
        )?;
        Ok(())
    }

    pub fn spl_error_db(&self) -> f64 {
        self.measured_spl_db - self.target_spl_db
    }

    pub fn recommended_compensation_db(&self) -> f64 {
        (self.target_spl_db - self.measured_spl_db).clamp(MIN_TRIM_DB, MAX_TRIM_DB)
    }

    pub fn snr_margin_db(&self) -> f64 {
        self.target_spl_db - self.ambient_noise_dba
    }

    pub fn is_within_tolerance(&self, tol_db: f64) -> bool {
        tol_db.is_finite() && tol_db >= 0.0 && self.spl_error_db().abs() <= tol_db
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerSetProfile {
    pub id: String,
    pub name: String,
    pub role: SpeakerRole,
    pub layout: SpeakerLayout,
    pub channel_trims: BTreeMap<SpeakerChannel, ChannelTrimOffset>,
    pub calibration: SpeakerCalibration,
    pub bass_crossover_hz: f64,
    pub sub_trim_db: f64,
    pub sub_delay_ms: f64,
    pub output_pad_db: f64,
    pub max_output_dbu: f64,
    pub physical_bus_start: u16,
    pub enabled: bool,
}

impl SpeakerSetProfile {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        role: SpeakerRole,
        layout: SpeakerLayout,
        physical_bus_start: u16,
    ) -> Self {
        let mut channel_trims = BTreeMap::new();
        for ch in layout.required_channels() {
            channel_trims.insert(*ch, ChannelTrimOffset::default());
        }
        Self {
            id: id.into(),
            name: name.into(),
            role,
            layout,
            channel_trims,
            calibration: SpeakerCalibration::default(),
            bass_crossover_hz: 80.0,
            sub_trim_db: 0.0,
            sub_delay_ms: 0.0,
            output_pad_db: 0.0,
            max_output_dbu: 24.0,
            physical_bus_start,
            enabled: true,
        }
    }

    pub fn validate(&self) -> Result<(), MonitorControllerError> {
        validate_id("音箱组", &self.id)?;
        if self.name.trim().is_empty() {
            return Err(MonitorControllerError::InvalidValue {
                field: "音箱组名称".to_owned(),
                detail: "名称不能为空".to_owned(),
            });
        }
        self.calibration.validate()?;
        validate_range(
            "低音分频点(Hz)",
            self.bass_crossover_hz,
            MIN_CROSSOVER_HZ,
            MAX_CROSSOVER_HZ,
        )?;
        validate_range("低音炮增益(dB)", self.sub_trim_db, MIN_TRIM_DB, MAX_TRIM_DB)?;
        validate_range(
            "低音炮延迟(ms)",
            self.sub_delay_ms,
            MIN_DELAY_MS,
            MAX_DELAY_MS,
        )?;
        validate_range("输出衰减垫(dB)", self.output_pad_db, -30.0, 0.0)?;
        validate_range("最大输出电平(dBu)", self.max_output_dbu, 4.0, 30.0)?;
        for req in self.layout.required_channels() {
            if !self.channel_trims.contains_key(req) {
                return Err(MonitorControllerError::NotFound {
                    entity: "必需声道".to_owned(),
                    id: format!("{} ({})", req.code(), self.layout.code()),
                });
            }
        }
        for (ch, trim) in &self.channel_trims {
            trim.validate(*ch)?;
        }
        Ok(())
    }

    pub fn set_channel_trim(
        &mut self,
        ch: SpeakerChannel,
        trim: ChannelTrimOffset,
    ) -> Result<(), MonitorControllerError> {
        trim.validate(ch)?;
        if !self.layout.required_channels().contains(&ch) {
            return Err(MonitorControllerError::StateConflict {
                detail: format!("声道 {} 不属于布局 {}", ch.code(), self.layout.code()),
            });
        }
        self.channel_trims.insert(ch, trim);
        Ok(())
    }

    pub fn max_channel_delay_ms(&self) -> f64 {
        self.channel_trims
            .values()
            .map(|t| t.delay_ms)
            .fold(0.0_f64, f64::max)
    }

    pub fn alignment_deltas_ms(&self) -> BTreeMap<SpeakerChannel, f64> {
        let max_d = self.max_channel_delay_ms();
        self.channel_trims
            .iter()
            .map(|(ch, t)| (*ch, (max_d - t.delay_ms).max(0.0)))
            .collect()
    }

    pub fn estimate_output_spl_db(&self, signal_dbfs: f64, master_volume_db: f64) -> f64 {
        let match_db = if self.calibration.auto_level_match {
            self.calibration.trim_offset_db
        } else {
            0.0
        };
        self.calibration.measured_spl_db
            + (signal_dbfs - self.calibration.pink_noise_dbfs)
            + master_volume_db
            + self.output_pad_db
            + match_db
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DimSpec {
    pub enabled: bool,
    pub attenuation_db: f64,
    pub fade_ms: f64,
    pub fade_shape: SwitchingFadeShape,
    pub auto_dim_on_talkback: bool,
    pub preserve_lfe_dim: bool,
}

impl Default for DimSpec {
    fn default() -> Self {
        Self {
            enabled: false,
            attenuation_db: -18.0,
            fade_ms: 20.0,
            fade_shape: SwitchingFadeShape::Cosine,
            auto_dim_on_talkback: true,
            preserve_lfe_dim: true,
        }
    }
}

impl DimSpec {
    pub fn validate(&self) -> Result<(), MonitorControllerError> {
        validate_range(
            "Dim 衰减量(dB)",
            self.attenuation_db,
            MIN_DIM_DB,
            MAX_DIM_DB,
        )?;
        validate_range("Dim 淡变时长(ms)", self.fade_ms, MIN_FADE_MS, MAX_FADE_MS)?;
        Ok(())
    }

    pub fn linear_multiplier(&self) -> f64 {
        if self.enabled {
            db_to_linear(self.attenuation_db)
        } else {
            1.0
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VolumeLawSpec {
    pub min_db: f64,
    pub max_db: f64,
    pub step_coarse_db: f64,
    pub step_fine_db: f64,
    pub mute_threshold_db: f64,
    pub taper_exponent: f64,
    pub switch_fade_ms: f64,
    pub switch_fade_shape: SwitchingFadeShape,
    pub safety_ceiling_db: f64,
    pub power_on_safe_db: f64,
}

impl Default for VolumeLawSpec {
    fn default() -> Self {
        Self {
            min_db: -90.0,
            max_db: 6.0,
            step_coarse_db: 1.0,
            step_fine_db: 0.25,
            mute_threshold_db: -89.5,
            taper_exponent: 1.6,
            switch_fade_ms: 15.0,
            switch_fade_shape: SwitchingFadeShape::EqualPower,
            safety_ceiling_db: 0.0,
            power_on_safe_db: -24.0,
        }
    }
}

impl VolumeLawSpec {
    pub fn validate(&self) -> Result<(), MonitorControllerError> {
        validate_range("音量下限(dB)", self.min_db, MIN_VOLUME_DB, 0.0)?;
        validate_range("音量上限(dB)", self.max_db, -12.0, MAX_VOLUME_DB)?;
        if self.min_db >= self.max_db {
            return Err(MonitorControllerError::InvalidValue {
                field: "音量范围".to_owned(),
                detail: "下限必须小于上限".to_owned(),
            });
        }
        validate_range("粗调步进(dB)", self.step_coarse_db, 0.1, 6.0)?;
        validate_range("微调步进(dB)", self.step_fine_db, 0.05, 2.0)?;
        if self.step_fine_db > self.step_coarse_db {
            return Err(MonitorControllerError::InvalidValue {
                field: "微调步进".to_owned(),
                detail: "不得大于粗调步进".to_owned(),
            });
        }
        validate_range("旋钮曲线指数", self.taper_exponent, 0.5, 4.0)?;
        validate_range(
            "切换淡变时长(ms)",
            self.switch_fade_ms,
            MIN_FADE_MS,
            MAX_FADE_MS,
        )?;
        validate_range(
            "安全上限(dB)",
            self.safety_ceiling_db,
            self.min_db,
            self.max_db,
        )?;
        validate_range(
            "开机安全音量(dB)",
            self.power_on_safe_db,
            self.min_db,
            self.safety_ceiling_db,
        )?;
        Ok(())
    }

    pub fn db_to_normalized(&self, db: f64) -> f64 {
        let clamped = if db.is_finite() {
            db.clamp(self.min_db, self.max_db)
        } else {
            self.min_db
        };
        ((clamped - self.min_db) / (self.max_db - self.min_db))
            .clamp(0.0, 1.0)
            .powf(1.0 / self.taper_exponent)
    }

    pub fn normalized_to_db(&self, norm: f64) -> f64 {
        if !norm.is_finite() {
            return self.min_db;
        }
        self.min_db + (self.max_db - self.min_db) * norm.clamp(0.0, 1.0).powf(self.taper_exponent)
    }

    pub fn step_db(&self, current_db: f64, steps: i32, fine: bool) -> f64 {
        let delta = if fine {
            self.step_fine_db
        } else {
            self.step_coarse_db
        };
        (current_db + f64::from(steps) * delta).clamp(self.min_db, self.max_db)
    }

    pub fn is_muted_db(&self, db: f64) -> bool {
        !db.is_finite() || db <= self.mute_threshold_db
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorInputSpec {
    pub id: String,
    pub name: String,
    pub source: MonitorInputSource,
    pub trim_db: f64,
    pub stereo_swap: bool,
    pub polarity_invert_both: bool,
    pub bus_index: u16,
    pub enabled: bool,
    pub allowed_speakers: BTreeSet<String>,
}

impl MonitorInputSpec {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        source: MonitorInputSource,
        bus_index: u16,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            source,
            trim_db: 0.0,
            stereo_swap: false,
            polarity_invert_both: false,
            bus_index,
            enabled: true,
            allowed_speakers: BTreeSet::new(),
        }
    }

    pub fn validate(&self) -> Result<(), MonitorControllerError> {
        validate_id("监听输入源", &self.id)?;
        if self.name.trim().is_empty() {
            return Err(MonitorControllerError::InvalidValue {
                field: "监听输入源名称".to_owned(),
                detail: "名称不能为空".to_owned(),
            });
        }
        validate_range("输入源增益(dB)", self.trim_db, MIN_TRIM_DB, MAX_TRIM_DB)?;
        for s in &self.allowed_speakers {
            validate_id("允许路由音箱", s)?;
        }
        Ok(())
    }

    pub fn is_speaker_allowed(&self, speaker_id: &str) -> bool {
        self.allowed_speakers.is_empty() || self.allowed_speakers.contains(speaker_id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DownmixCoefficients {
    pub ll: f64,
    pub lr: f64,
    pub rl: f64,
    pub rr: f64,
    pub invert_l: bool,
    pub invert_r: bool,
}

impl DownmixCoefficients {
    pub fn from_mode(mode: DownmixMode, mono_sum_law_db: f64, stereo_swap: bool) -> Self {
        let g = db_to_linear(mono_sum_law_db.clamp(MIN_MONO_LAW_DB, MAX_MONO_LAW_DB));
        let b = match mode {
            DownmixMode::StereoDirect => Self {
                ll: 1.0,
                lr: 0.0,
                rl: 0.0,
                rr: 1.0,
                invert_l: false,
                invert_r: false,
            },
            DownmixMode::MonoSum | DownmixMode::MidOnly => Self {
                ll: g,
                lr: g,
                rl: g,
                rr: g,
                invert_l: false,
                invert_r: false,
            },
            DownmixMode::MonoLeftOnly => Self {
                ll: 1.0,
                lr: 0.0,
                rl: 1.0,
                rr: 0.0,
                invert_l: false,
                invert_r: false,
            },
            DownmixMode::MonoRightOnly => Self {
                ll: 0.0,
                lr: 1.0,
                rl: 0.0,
                rr: 1.0,
                invert_l: false,
                invert_r: false,
            },
            DownmixMode::SideOnly => Self {
                ll: g,
                lr: -g,
                rl: -g,
                rr: g,
                invert_l: false,
                invert_r: false,
            },
            DownmixMode::PolarityInvertLeft => Self {
                ll: -1.0,
                lr: 0.0,
                rl: 0.0,
                rr: 1.0,
                invert_l: true,
                invert_r: false,
            },
            DownmixMode::PolarityInvertRight => Self {
                ll: 1.0,
                lr: 0.0,
                rl: 0.0,
                rr: -1.0,
                invert_l: false,
                invert_r: true,
            },
        };
        if stereo_swap {
            Self {
                ll: b.rl,
                lr: b.rr,
                rl: b.ll,
                rr: b.lr,
                invert_l: b.invert_r,
                invert_r: b.invert_l,
            }
        } else {
            b
        }
    }

    pub fn apply_stereo_frame(self, left: f64, right: f64) -> (f64, f64) {
        (
            self.ll * left + self.lr * right,
            self.rl * left + self.rr * right,
        )
    }

    pub fn energy_norm(self) -> f64 {
        (self.ll * self.ll + self.lr * self.lr + self.rl * self.rl + self.rr * self.rr) * 0.5
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorSnapshot {
    pub id: String,
    pub name: String,
    pub active_speaker_id: String,
    pub active_input_id: String,
    pub master_volume_db: f64,
    pub dim_active: bool,
    pub mute_mode: SoloMuteMode,
    pub downmix_mode: DownmixMode,
    pub mono_sum_law_db: f64,
    pub stereo_swap: bool,
    pub sub_bypass: bool,
    pub solo_channels: BTreeSet<SpeakerChannel>,
    pub muted_channels: BTreeSet<SpeakerChannel>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedChannelOutput {
    pub channel: SpeakerChannel,
    pub physical_index: u16,
    pub linear_gain: f64,
    pub gain_db: f64,
    pub delay_ms: f64,
    pub delay_samples: u64,
    pub polarity_inverted: bool,
    pub muted: bool,
    pub estimated_spl_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorAuditFinding {
    pub severity: MonitorAuditSeverity,
    pub code: String,
    pub field: String,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorAuditReport {
    pub valid: bool,
    pub findings: Vec<MonitorAuditFinding>,
    pub critical_count: usize,
    pub warning_count: usize,
    pub info_count: usize,
    pub max_spl_delta_db: f64,
    pub max_delay_spread_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerSwitchTransition {
    pub from_speaker_id: String,
    pub to_speaker_id: String,
    pub fade_ms: f64,
    pub fade_samples: u64,
    pub fade_shape: SwitchingFadeShape,
    pub spl_delta_db: f64,
    pub layout_changed: bool,
    pub requires_safety_attenuation: bool,
    pub recommended_temp_dim_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorGainPlan {
    pub speaker_id: String,
    pub input_id: String,
    pub master_volume_db: f64,
    pub dim_applied_db: f64,
    pub mute_applied: bool,
    pub downmix_mode: DownmixMode,
    pub downmix_coeffs: DownmixCoefficients,
    pub channels: BTreeMap<SpeakerChannel, ResolvedChannelOutput>,
    pub total_spl_estimate_db: f64,
    pub switching_fade_samples: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ControlRoomMonitorControllerSpec {
    pub controller_id: String,
    pub name: String,
    pub sample_rate_hz: u32,
    pub protection_level: OutputProtectionLevel,
    pub volume_law: VolumeLawSpec,
    pub dim: DimSpec,
    pub talkback_active: bool,
    pub talkback_dim_override_db: Option<f64>,
    pub talkback_mute_main: bool,
    pub mono_sum_law_db: f64,
    pub stereo_swap: bool,
    pub sub_bypass: bool,
    pub active_input_id: String,
    pub active_speaker_id: String,
    pub previous_speaker_id: Option<String>,
    pub master_volume_db: f64,
    pub mute_mode: SoloMuteMode,
    pub downmix_mode: DownmixMode,
    pub solo_channels: BTreeSet<SpeakerChannel>,
    pub muted_channels: BTreeSet<SpeakerChannel>,
    pub max_switch_delta_spl_db: f64,
    pub inputs: BTreeMap<String, MonitorInputSpec>,
    pub speakers: BTreeMap<String, SpeakerSetProfile>,
    pub snapshots: BTreeMap<String, MonitorSnapshot>,
    pub event_seq: u64,
}

impl ControlRoomMonitorControllerSpec {
    pub fn new(id: impl Into<String>, name: impl Into<String>, sample_rate_hz: u32) -> Self {
        Self {
            controller_id: id.into(),
            name: name.into(),
            sample_rate_hz,
            protection_level: OutputProtectionLevel::Standard,
            volume_law: VolumeLawSpec::default(),
            dim: DimSpec::default(),
            talkback_active: false,
            talkback_dim_override_db: Some(-20.0),
            talkback_mute_main: false,
            mono_sum_law_db: -3.0,
            stereo_swap: false,
            sub_bypass: false,
            active_input_id: String::new(),
            active_speaker_id: String::new(),
            previous_speaker_id: None,
            master_volume_db: -24.0,
            mute_mode: SoloMuteMode::Normal,
            downmix_mode: DownmixMode::StereoDirect,
            solo_channels: BTreeSet::new(),
            muted_channels: BTreeSet::new(),
            max_switch_delta_spl_db: DEFAULT_MAX_SWITCH_DELTA_SPL_DB,
            inputs: BTreeMap::new(),
            speakers: BTreeMap::new(),
            snapshots: BTreeMap::new(),
            event_seq: 0,
        }
    }

    pub fn with_studio_defaults(
        id: impl Into<String>,
        name: impl Into<String>,
        sample_rate_hz: u32,
    ) -> Result<Self, MonitorControllerError> {
        let mut c = Self::new(id, name, sample_rate_hz);
        c.add_input(MonitorInputSpec::new(
            "main_mix",
            "主混音输出",
            MonitorInputSource::MainMix,
            0,
        ))?;
        c.add_input(MonitorInputSpec::new(
            "ref_track",
            "参考曲目",
            MonitorInputSource::ReferenceTrack,
            2,
        ))?;
        c.add_input(MonitorInputSpec::new(
            "cue_a",
            "返听母线 A",
            MonitorInputSource::CueA,
            4,
        ))?;
        c.add_speaker(SpeakerSetProfile::new(
            "main",
            "主监听音箱",
            SpeakerRole::Main,
            SpeakerLayout::StereoPlusSub,
            0,
        ))?;
        let mut nf = SpeakerSetProfile::new(
            "nearfield",
            "近场监听音箱",
            SpeakerRole::Nearfield,
            SpeakerLayout::Stereo,
            4,
        );
        nf.calibration.standard = CalibrationStandard::Nearfield74;
        nf.calibration.target_spl_db = 74.0;
        nf.calibration.measured_spl_db = 76.0;
        nf.calibration.trim_offset_db = -2.0;
        c.add_speaker(nf)?;
        let mut alt = SpeakerSetProfile::new(
            "alt_cube",
            "小型参考音箱",
            SpeakerRole::SmallReference,
            SpeakerLayout::MonoCube,
            6,
        );
        alt.calibration.standard = CalibrationStandard::Nearfield74;
        alt.calibration.target_spl_db = 74.0;
        alt.calibration.measured_spl_db = 74.5;
        alt.calibration.trim_offset_db = -0.5;
        c.add_speaker(alt)?;
        c.select_input("main_mix")?;
        c.switch_speaker("main")?;
        c.master_volume_db = c.volume_law.power_on_safe_db;
        Ok(c)
    }

    pub fn validate(&self) -> Result<(), MonitorControllerError> {
        validate_id("监听控制器", &self.controller_id)?;
        if self.name.trim().is_empty() {
            return Err(MonitorControllerError::InvalidValue {
                field: "监听控制器名称".to_owned(),
                detail: "不能为空".to_owned(),
            });
        }
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(MonitorControllerError::InvalidValue {
                field: "采样率(Hz)".to_owned(),
                detail: format!(
                    "{} 超出范围 [{MIN_SAMPLE_RATE_HZ}, {MAX_SAMPLE_RATE_HZ}]",
                    self.sample_rate_hz
                ),
            });
        }
        self.volume_law.validate()?;
        self.dim.validate()?;
        validate_range(
            "单声道合并电平(dB)",
            self.mono_sum_law_db,
            MIN_MONO_LAW_DB,
            MAX_MONO_LAW_DB,
        )?;
        validate_range(
            "主监听音量(dB)",
            self.master_volume_db,
            self.volume_law.min_db,
            self.volume_law.max_db,
        )?;
        validate_range(
            "切换最大声压差(dB)",
            self.max_switch_delta_spl_db,
            0.5,
            18.0,
        )?;
        if let Some(ov) = self.talkback_dim_override_db {
            validate_range("对讲覆盖衰减量(dB)", ov, MIN_DIM_DB, MAX_DIM_DB)?;
        }
        if self.inputs.is_empty() {
            return Err(MonitorControllerError::EmptyCollection {
                entity: "监听输入源列表".to_owned(),
            });
        }
        if self.speakers.is_empty() {
            return Err(MonitorControllerError::EmptyCollection {
                entity: "音箱组列表".to_owned(),
            });
        }
        if self.inputs.len() > MAX_INPUT_SOURCES {
            return Err(MonitorControllerError::LimitExceeded {
                entity: "监听输入源".to_owned(),
                max: MAX_INPUT_SOURCES,
                actual: self.inputs.len(),
            });
        }
        if self.speakers.len() > MAX_SPEAKER_SETS {
            return Err(MonitorControllerError::LimitExceeded {
                entity: "音箱组".to_owned(),
                max: MAX_SPEAKER_SETS,
                actual: self.speakers.len(),
            });
        }
        if self.snapshots.len() > MAX_SNAPSHOTS {
            return Err(MonitorControllerError::LimitExceeded {
                entity: "监听快照".to_owned(),
                max: MAX_SNAPSHOTS,
                actual: self.snapshots.len(),
            });
        }
        for i in self.inputs.values() {
            i.validate()?;
        }
        for s in self.speakers.values() {
            s.validate()?;
        }
        if !self.inputs.contains_key(&self.active_input_id) {
            return Err(MonitorControllerError::NotFound {
                entity: "当前输入源".to_owned(),
                id: self.active_input_id.clone(),
            });
        }
        if !self.speakers.contains_key(&self.active_speaker_id) {
            return Err(MonitorControllerError::NotFound {
                entity: "当前音箱组".to_owned(),
                id: self.active_speaker_id.clone(),
            });
        }
        Ok(())
    }

    pub fn add_input(&mut self, input: MonitorInputSpec) -> Result<(), MonitorControllerError> {
        input.validate()?;
        if self.inputs.contains_key(&input.id) {
            return Err(MonitorControllerError::DuplicateId {
                entity: "监听输入源".to_owned(),
                id: input.id,
            });
        }
        if self.inputs.len() >= MAX_INPUT_SOURCES {
            return Err(MonitorControllerError::LimitExceeded {
                entity: "监听输入源".to_owned(),
                max: MAX_INPUT_SOURCES,
                actual: self.inputs.len() + 1,
            });
        }
        if self.active_input_id.is_empty() {
            self.active_input_id = input.id.clone();
        }
        self.inputs.insert(input.id.clone(), input);
        self.event_seq = self.event_seq.saturating_add(1);
        Ok(())
    }

    pub fn select_input(&mut self, id: &str) -> Result<(), MonitorControllerError> {
        let input = self
            .inputs
            .get(id)
            .ok_or_else(|| MonitorControllerError::NotFound {
                entity: "监听输入源".to_owned(),
                id: id.to_owned(),
            })?;
        if !input.enabled {
            return Err(MonitorControllerError::StateConflict {
                detail: format!("输入源“{id}”已禁用"),
            });
        }
        if !self.active_speaker_id.is_empty() && !input.is_speaker_allowed(&self.active_speaker_id)
        {
            return Err(MonitorControllerError::SafetyViolation {
                detail: format!("输入源“{id}”不允许路由至“{}”", self.active_speaker_id),
            });
        }
        self.active_input_id = id.to_owned();
        self.event_seq = self.event_seq.saturating_add(1);
        Ok(())
    }

    pub fn add_speaker(
        &mut self,
        speaker: SpeakerSetProfile,
    ) -> Result<(), MonitorControllerError> {
        speaker.validate()?;
        if self.speakers.contains_key(&speaker.id) {
            return Err(MonitorControllerError::DuplicateId {
                entity: "音箱组".to_owned(),
                id: speaker.id,
            });
        }
        if self.speakers.len() >= MAX_SPEAKER_SETS {
            return Err(MonitorControllerError::LimitExceeded {
                entity: "音箱组".to_owned(),
                max: MAX_SPEAKER_SETS,
                actual: self.speakers.len() + 1,
            });
        }
        if self.active_speaker_id.is_empty() {
            self.active_speaker_id = speaker.id.clone();
        }
        self.speakers.insert(speaker.id.clone(), speaker);
        self.event_seq = self.event_seq.saturating_add(1);
        Ok(())
    }

    pub fn remove_speaker(
        &mut self,
        id: &str,
    ) -> Result<SpeakerSetProfile, MonitorControllerError> {
        if self.active_speaker_id == id {
            return Err(MonitorControllerError::StateConflict {
                detail: format!("不能删除当前激活音箱组“{id}”"),
            });
        }
        let removed = self
            .speakers
            .remove(id)
            .ok_or_else(|| MonitorControllerError::NotFound {
                entity: "音箱组".to_owned(),
                id: id.to_owned(),
            })?;
        if self.previous_speaker_id.as_deref() == Some(id) {
            self.previous_speaker_id = None;
        }
        self.event_seq = self.event_seq.saturating_add(1);
        Ok(removed)
    }

    pub fn switch_speaker(
        &mut self,
        target_id: &str,
    ) -> Result<SpeakerSwitchTransition, MonitorControllerError> {
        let target =
            self.speakers
                .get(target_id)
                .ok_or_else(|| MonitorControllerError::NotFound {
                    entity: "音箱组".to_owned(),
                    id: target_id.to_owned(),
                })?;
        if !target.enabled {
            return Err(MonitorControllerError::StateConflict {
                detail: format!("目标音箱组“{target_id}”已禁用"),
            });
        }
        if let Some(inp) = self.inputs.get(&self.active_input_id)
            && !inp.is_speaker_allowed(target_id)
        {
            return Err(MonitorControllerError::SafetyViolation {
                detail: format!("当前输入源不允许路由至“{target_id}”"),
            });
        }
        let from_id = self.active_speaker_id.clone();
        let trans = self.evaluate_switch(&from_id, target_id)?;
        if self.protection_level == OutputProtectionLevel::Strict
            && trans.requires_safety_attenuation
        {
            self.dim.enabled = true;
            if self.mute_mode == SoloMuteMode::Normal {
                self.mute_mode = SoloMuteMode::Dimmed;
            }
        }
        if from_id != target_id {
            self.previous_speaker_id = Some(from_id);
            self.active_speaker_id = target_id.to_owned();
        }
        self.event_seq = self.event_seq.saturating_add(1);
        Ok(trans)
    }

    pub fn toggle_alt_speaker(
        &mut self,
    ) -> Result<SpeakerSwitchTransition, MonitorControllerError> {
        let target_id = match &self.previous_speaker_id {
            Some(p) if p != &self.active_speaker_id => p.clone(),
            _ => self
                .speakers
                .values()
                .find(|s| s.enabled && s.id != self.active_speaker_id && s.role.is_alt())
                .or_else(|| {
                    self.speakers
                        .values()
                        .find(|s| s.enabled && s.id != self.active_speaker_id)
                })
                .map(|s| s.id.clone())
                .ok_or_else(|| MonitorControllerError::StateConflict {
                    detail: "无可用备选音箱组".to_owned(),
                })?,
        };
        self.switch_speaker(&target_id)
    }

    pub fn evaluate_switch(
        &self,
        from_id: &str,
        to_id: &str,
    ) -> Result<SpeakerSwitchTransition, MonitorControllerError> {
        let from = self
            .speakers
            .get(from_id)
            .ok_or_else(|| MonitorControllerError::NotFound {
                entity: "源音箱组".to_owned(),
                id: from_id.to_owned(),
            })?;
        let to = self
            .speakers
            .get(to_id)
            .ok_or_else(|| MonitorControllerError::NotFound {
                entity: "目标音箱组".to_owned(),
                id: to_id.to_owned(),
            })?;
        let delta = to.estimate_output_spl_db(-20.0, self.master_volume_db)
            - from.estimate_output_spl_db(-20.0, self.master_volume_db);
        let needs_dim = delta > self.max_switch_delta_spl_db;
        Ok(SpeakerSwitchTransition {
            from_speaker_id: from_id.to_owned(),
            to_speaker_id: to_id.to_owned(),
            fade_ms: self.volume_law.switch_fade_ms,
            fade_samples: ms_to_samples(self.volume_law.switch_fade_ms, self.sample_rate_hz),
            fade_shape: self.volume_law.switch_fade_shape,
            spl_delta_db: delta,
            layout_changed: from.layout != to.layout,
            requires_safety_attenuation: needs_dim,
            recommended_temp_dim_db: if needs_dim {
                -(delta.ceil()).clamp(3.0, 24.0)
            } else {
                0.0
            },
        })
    }

    pub fn set_master_volume_db(&mut self, db: f64) -> Result<f64, MonitorControllerError> {
        validate_range(
            "主监听音量(dB)",
            db,
            self.volume_law.min_db,
            self.volume_law.max_db,
        )?;
        if self.protection_level == OutputProtectionLevel::Strict
            && db > self.volume_law.safety_ceiling_db
        {
            return Err(MonitorControllerError::SafetyViolation {
                detail: format!("主音量 {db:.2} dB 超过安全上限"),
            });
        }
        self.master_volume_db = db;
        self.event_seq = self.event_seq.saturating_add(1);
        Ok(db)
    }

    pub fn toggle_dim(&mut self) -> bool {
        self.dim.enabled = !self.dim.enabled;
        if self.mute_mode == SoloMuteMode::Normal && self.dim.enabled {
            self.mute_mode = SoloMuteMode::Dimmed;
        } else if self.mute_mode == SoloMuteMode::Dimmed && !self.dim.enabled {
            self.mute_mode = SoloMuteMode::Normal;
        }
        self.event_seq = self.event_seq.saturating_add(1);
        self.dim.enabled
    }

    pub fn toggle_cut(&mut self) -> bool {
        self.mute_mode = if self.mute_mode == SoloMuteMode::Cut {
            if self.dim.enabled {
                SoloMuteMode::Dimmed
            } else {
                SoloMuteMode::Normal
            }
        } else {
            SoloMuteMode::Cut
        };
        self.event_seq = self.event_seq.saturating_add(1);
        self.mute_mode == SoloMuteMode::Cut
    }

    pub fn toggle_mono(&mut self) -> bool {
        let mono = self.downmix_mode != DownmixMode::MonoSum;
        self.downmix_mode = if mono {
            DownmixMode::MonoSum
        } else {
            DownmixMode::StereoDirect
        };
        self.event_seq = self.event_seq.saturating_add(1);
        mono
    }

    pub fn effective_dim_db(&self) -> f64 {
        if self.talkback_active && self.dim.auto_dim_on_talkback {
            return self
                .talkback_dim_override_db
                .unwrap_or(self.dim.attenuation_db);
        }
        if self.dim.enabled || self.mute_mode == SoloMuteMode::Dimmed {
            return self.dim.attenuation_db;
        }
        0.0
    }

    pub fn calibrate_speaker_spl(
        &mut self,
        speaker_id: &str,
        measured_spl_db: f64,
        timestamp_sec: Option<u64>,
    ) -> Result<f64, MonitorControllerError> {
        validate_range("实测声压级(dB)", measured_spl_db, 40.0, 115.0)?;
        let spk =
            self.speakers
                .get_mut(speaker_id)
                .ok_or_else(|| MonitorControllerError::NotFound {
                    entity: "音箱组".to_owned(),
                    id: speaker_id.to_owned(),
                })?;
        spk.calibration.measured_spl_db = measured_spl_db;
        let comp = spk.calibration.recommended_compensation_db();
        spk.calibration.trim_offset_db = comp;
        spk.calibration.verified_timestamp_sec = timestamp_sec;
        self.event_seq = self.event_seq.saturating_add(1);
        Ok(comp)
    }

    pub fn auto_match_all_speakers(
        &mut self,
        ref_spl_db: f64,
    ) -> Result<BTreeMap<String, f64>, MonitorControllerError> {
        validate_range(
            "参考声压级(dB)",
            ref_spl_db,
            MIN_SPL_TARGET_DB,
            MAX_SPL_TARGET_DB,
        )?;
        let mut out = BTreeMap::new();
        for (id, spk) in &mut self.speakers {
            let offset =
                (ref_spl_db - spk.calibration.measured_spl_db).clamp(MIN_TRIM_DB, MAX_TRIM_DB);
            spk.calibration.target_spl_db = ref_spl_db;
            spk.calibration.trim_offset_db = offset;
            spk.calibration.auto_level_match = true;
            out.insert(id.clone(), offset);
        }
        self.event_seq = self.event_seq.saturating_add(1);
        Ok(out)
    }

    pub fn align_delays_by_distance(
        &mut self,
        speaker_id: &str,
        speed_mps: f64,
    ) -> Result<BTreeMap<SpeakerChannel, f64>, MonitorControllerError> {
        validate_range("声速(m/s)", speed_mps, 300.0, 380.0)?;
        let spk =
            self.speakers
                .get_mut(speaker_id)
                .ok_or_else(|| MonitorControllerError::NotFound {
                    entity: "音箱组".to_owned(),
                    id: speaker_id.to_owned(),
                })?;
        let max_d = spk
            .channel_trims
            .values()
            .map(|t| t.distance_m)
            .fold(0.0_f64, f64::max);
        let mut out = BTreeMap::new();
        for (ch, trim) in &mut spk.channel_trims {
            let d = meters_to_ms((max_d - trim.distance_m).max(0.0), speed_mps)
                .clamp(0.0, MAX_DELAY_MS);
            trim.delay_ms = d;
            out.insert(*ch, d);
        }
        self.event_seq = self.event_seq.saturating_add(1);
        Ok(out)
    }

    pub fn resolve_gain_plan(&self) -> Result<MonitorGainPlan, MonitorControllerError> {
        let spk = self.speakers.get(&self.active_speaker_id).ok_or_else(|| {
            MonitorControllerError::NotFound {
                entity: "音箱组".to_owned(),
                id: self.active_speaker_id.clone(),
            }
        })?;
        let inp = self.inputs.get(&self.active_input_id).ok_or_else(|| {
            MonitorControllerError::NotFound {
                entity: "输入源".to_owned(),
                id: self.active_input_id.clone(),
            }
        })?;
        let dim_db = self.effective_dim_db();
        let global_muted = self.mute_mode.is_muted()
            || self.volume_law.is_muted_db(self.master_volume_db)
            || (self.talkback_active && self.talkback_mute_main && spk.role == SpeakerRole::Main);
        let coeffs = DownmixCoefficients::from_mode(
            self.downmix_mode,
            self.mono_sum_law_db,
            self.stereo_swap ^ inp.stereo_swap,
        );
        let has_solo = !self.solo_channels.is_empty();
        let match_db = if spk.calibration.auto_level_match {
            spk.calibration.trim_offset_db
        } else {
            0.0
        };
        let mut channels = BTreeMap::new();
        for (idx, (ch, trim)) in spk.channel_trims.iter().enumerate() {
            let muted = global_muted
                || trim.muted
                || (ch.is_lfe() && self.sub_bypass)
                || (has_solo && !self.solo_channels.contains(ch))
                || self.muted_channels.contains(ch);
            let ch_dim = if ch.is_lfe() && !self.dim.preserve_lfe_dim {
                0.0
            } else {
                dim_db
            };
            let sub_db = if ch.is_lfe() { spk.sub_trim_db } else { 0.0 };
            let gain_db = self.master_volume_db
                + inp.trim_db
                + spk.output_pad_db
                + match_db
                + trim.gain_db
                + sub_db
                + ch_dim;
            let inv = trim.polarity_inverted
                ^ inp.polarity_invert_both
                ^ (ch.is_left_side() && coeffs.invert_l)
                ^ (ch.is_right_side() && coeffs.invert_r);
            let linear_gain = if muted {
                0.0
            } else {
                let m = db_to_linear(gain_db);
                if inv { -m } else { m }
            };
            let delay_ms = if ch.is_lfe() {
                trim.delay_ms + spk.sub_delay_ms
            } else {
                trim.delay_ms
            };
            channels.insert(
                *ch,
                ResolvedChannelOutput {
                    channel: *ch,
                    physical_index: spk.physical_bus_start.saturating_add(idx as u16),
                    linear_gain,
                    gain_db: if muted { SILENCE_DB_FLOOR } else { gain_db },
                    delay_ms,
                    delay_samples: ms_to_samples(delay_ms, self.sample_rate_hz),
                    polarity_inverted: inv,
                    muted,
                    estimated_spl_db: if muted {
                        0.0
                    } else {
                        spk.calibration.measured_spl_db + gain_db - spk.output_pad_db
                    },
                },
            );
        }
        Ok(MonitorGainPlan {
            speaker_id: spk.id.clone(),
            input_id: inp.id.clone(),
            master_volume_db: self.master_volume_db,
            dim_applied_db: dim_db,
            mute_applied: global_muted,
            downmix_mode: self.downmix_mode,
            downmix_coeffs: coeffs,
            channels,
            total_spl_estimate_db: if global_muted {
                0.0
            } else {
                spk.estimate_output_spl_db(-20.0, self.master_volume_db + dim_db)
            },
            switching_fade_samples: ms_to_samples(
                self.volume_law.switch_fade_ms,
                self.sample_rate_hz,
            ),
        })
    }

    pub fn capture_snapshot(
        &mut self,
        id: impl Into<String>,
        name: impl Into<String>,
    ) -> Result<MonitorSnapshot, MonitorControllerError> {
        let sid = id.into();
        validate_id("监听快照", &sid)?;
        if self.snapshots.contains_key(&sid) {
            return Err(MonitorControllerError::DuplicateId {
                entity: "监听快照".to_owned(),
                id: sid,
            });
        }
        if self.snapshots.len() >= MAX_SNAPSHOTS {
            return Err(MonitorControllerError::LimitExceeded {
                entity: "监听快照".to_owned(),
                max: MAX_SNAPSHOTS,
                actual: self.snapshots.len() + 1,
            });
        }
        let snap = MonitorSnapshot {
            id: sid.clone(),
            name: name.into(),
            active_speaker_id: self.active_speaker_id.clone(),
            active_input_id: self.active_input_id.clone(),
            master_volume_db: self.master_volume_db,
            dim_active: self.dim.enabled,
            mute_mode: self.mute_mode,
            downmix_mode: self.downmix_mode,
            mono_sum_law_db: self.mono_sum_law_db,
            stereo_swap: self.stereo_swap,
            sub_bypass: self.sub_bypass,
            solo_channels: self.solo_channels.clone(),
            muted_channels: self.muted_channels.clone(),
        };
        self.snapshots.insert(sid, snap.clone());
        self.event_seq = self.event_seq.saturating_add(1);
        Ok(snap)
    }

    pub fn apply_snapshot(&mut self, id: &str) -> Result<(), MonitorControllerError> {
        let snap = self
            .snapshots
            .get(id)
            .ok_or_else(|| MonitorControllerError::NotFound {
                entity: "监听快照".to_owned(),
                id: id.to_owned(),
            })?
            .clone();
        self.select_input(&snap.active_input_id)?;
        self.switch_speaker(&snap.active_speaker_id)?;
        self.set_master_volume_db(snap.master_volume_db)?;
        self.dim.enabled = snap.dim_active;
        self.mute_mode = snap.mute_mode;
        self.downmix_mode = snap.downmix_mode;
        self.mono_sum_law_db = snap.mono_sum_law_db;
        self.stereo_swap = snap.stereo_swap;
        self.sub_bypass = snap.sub_bypass;
        self.solo_channels = snap.solo_channels;
        self.muted_channels = snap.muted_channels;
        self.event_seq = self.event_seq.saturating_add(1);
        Ok(())
    }

    pub fn audit(&self) -> MonitorAuditReport {
        let mut findings = Vec::new();
        if let Err(err) = self.validate() {
            findings.push(MonitorAuditFinding {
                severity: MonitorAuditSeverity::Critical,
                code: "VALIDATION_FAILED".to_owned(),
                field: "controller".to_owned(),
                message_zh: err.to_string(),
            });
        }
        let mut min_spl = f64::INFINITY;
        let mut max_spl = f64::NEG_INFINITY;
        let mut max_delay_spread_ms = 0.0_f64;
        for spk in self.speakers.values() {
            let eff = spk.estimate_output_spl_db(-20.0, 0.0);
            min_spl = min_spl.min(eff);
            max_spl = max_spl.max(eff);
            let min_d = spk
                .channel_trims
                .values()
                .map(|t| t.delay_ms)
                .fold(f64::INFINITY, f64::min);
            if min_d.is_finite() {
                max_delay_spread_ms =
                    max_delay_spread_ms.max((spk.max_channel_delay_ms() - min_d).max(0.0));
            }
            if spk.calibration.snr_margin_db() < 40.0 {
                findings.push(MonitorAuditFinding {
                    severity: MonitorAuditSeverity::Warning,
                    code: "LOW_ROOM_SNR".to_owned(),
                    field: spk.id.clone(),
                    message_zh: format!("音箱组“{}”信噪余量偏低", spk.id),
                });
            }
            if spk.calibration.verified_timestamp_sec.is_none() {
                findings.push(MonitorAuditFinding {
                    severity: MonitorAuditSeverity::Info,
                    code: "CALIBRATION_UNVERIFIED".to_owned(),
                    field: spk.id.clone(),
                    message_zh: format!("音箱组“{}”尚未记录实测校准时间戳", spk.id),
                });
            }
        }
        let max_spl_delta_db = if min_spl.is_finite() && max_spl.is_finite() {
            (max_spl - min_spl).max(0.0)
        } else {
            0.0
        };
        if max_spl_delta_db > self.max_switch_delta_spl_db {
            findings.push(MonitorAuditFinding {
                severity: MonitorAuditSeverity::Warning,
                code: "SPEAKER_LEVEL_MISMATCH".to_owned(),
                field: "speakers".to_owned(),
                message_zh: format!("音箱间有效声压差 {max_spl_delta_db:.2} dB 超出阈值"),
            });
        }
        let critical_count = findings
            .iter()
            .filter(|f| f.severity == MonitorAuditSeverity::Critical)
            .count();
        let warning_count = findings
            .iter()
            .filter(|f| f.severity == MonitorAuditSeverity::Warning)
            .count();
        let info_count = findings
            .iter()
            .filter(|f| f.severity == MonitorAuditSeverity::Info)
            .count();
        MonitorAuditReport {
            valid: critical_count == 0,
            findings,
            critical_count,
            warning_count,
            info_count,
            max_spl_delta_db,
            max_delay_spread_ms,
        }
    }

    pub fn summary_zh(&self) -> String {
        format!(
            "控制室监听控制器「{}」({} Hz) | 音箱={} | 输入={} | 音量={:.1} dB | Dim={} | 静音={} | 混缩={} | 音箱数={}",
            self.name,
            self.sample_rate_hz,
            self.active_speaker_id,
            self.active_input_id,
            self.master_volume_db,
            if self.dim.enabled { "开启" } else { "关闭" },
            self.mute_mode.label_zh(),
            self.downmix_mode.label_zh(),
            self.speakers.len(),
        )
    }
}

#[cfg(test)]
mod tests;
