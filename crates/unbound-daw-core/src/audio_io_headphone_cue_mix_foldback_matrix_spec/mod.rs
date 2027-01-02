use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const MIN_SAMPLE_RATE_HZ: u32 = 44_100;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_BUFFER_FRAMES: u32 = 16;
const MAX_BUFFER_FRAMES: u32 = 4_096;
const MIN_GAIN_DB: f64 = -120.0;
const MAX_GAIN_DB: f64 = 24.0;
const MAX_MORE_ME_BOOST_DB: f64 = 12.0;
const MAX_MORE_ME_DUCK_DB: f64 = 24.0;
const MAX_TALKBACK_DIM_DB: f64 = 40.0;
const MIN_SILENCE_LINEAR: f64 = 1.0e-12;
const QUARTER_TURN_RAD: f64 = core::f64::consts::FRAC_PI_4;
const MAX_SAFETY_SPL_DB: f64 = 115.0;
const MIN_SAFETY_SPL_DB: f64 = 60.0;
const DEFAULT_CEILING_DBFS: f64 = -1.0;
const DEFAULT_HEADPHONE_REFERENCE_MW: f64 = 1.0;
const REFERENCE_FULL_SCALE_VOLTS_RMS: f64 = 1.0;
const DENORMAL_FLOOR: f64 = 1.0e-24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CueBusId(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SourceChannelId(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendTapPoint {
    PreInsert,
    PreFader,
    PostFader,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TalkbackMode {
    Momentary,
    Latching,
    AutoDimOnStop,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CueMatrixError {
    InvalidSampleRate(u32),
    InvalidBufferSize(u32),
    EmptyCueMatrix,
    DuplicateOutputChannel(u16),
    InvalidOutputPair {
        bus_id: CueBusId,
        left: u16,
        right: u16,
    },
    UnknownCueBus(CueBusId),
    UnknownSourceChannel(SourceChannelId),
    InvalidGainDb {
        field: &'static str,
        value_bits: u64,
    },
    InvalidPan {
        field: &'static str,
        value_bits: u64,
    },
    InvalidLatencyBudget(u64),
    InvalidHeadphoneSpec(&'static str),
    InvalidSafetyLimiter(&'static str),
    InvalidMoreMeProfile(&'static str),
    TalkbackLockedDuringRecording(CueBusId),
    NonFiniteAudioSample,
}

impl fmt::Display for CueMatrixError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(rate) => {
                write!(
                    f,
                    "不支持的采样率 {} Hz，允许范围为 44100 至 384000 Hz",
                    rate
                )
            }
            Self::InvalidBufferSize(frames) => {
                write!(f, "不支持的缓冲帧数 {}，允许范围为 16 至 4096 帧", frames)
            }
            Self::EmptyCueMatrix => write!(f, "耳机返送混音矩阵至少需要配置一路独立 Cue 总线"),
            Self::DuplicateOutputChannel(ch) => {
                write!(f, "物理输出通道 {} 被多路返送总线重复占用", ch)
            }
            Self::InvalidOutputPair {
                bus_id,
                left,
                right,
            } => {
                write!(
                    f,
                    "返送总线 {} 的立体声输出通道对 ({}, {}) 无效或左右声道相同",
                    bus_id.0, left, right
                )
            }
            Self::UnknownCueBus(id) => write!(f, "未找到编号为 {} 的耳机返送总线", id.0),
            Self::UnknownSourceChannel(id) => write!(f, "未找到编号为 {} 的输入源通道", id.0),
            Self::InvalidGainDb { field, value_bits } => {
                write!(
                    f,
                    "字段「{}」的增益值 {} dB 超出允许范围或为非有限值",
                    field,
                    f64::from_bits(*value_bits)
                )
            }
            Self::InvalidPan { field, value_bits } => {
                write!(
                    f,
                    "字段「{}」的声像值 {} 超出 [-1.0, 1.0] 范围或为非有限值",
                    field,
                    f64::from_bits(*value_bits)
                )
            }
            Self::InvalidLatencyBudget(bits) => {
                write!(
                    f,
                    "低延迟预算值 {} ms 无效，必须为正的有限值",
                    f64::from_bits(*bits)
                )
            }
            Self::InvalidHeadphoneSpec(reason) => {
                write!(f, "耳机声学规格无效：{}", reason)
            }
            Self::InvalidSafetyLimiter(reason) => {
                write!(f, "耳机声压安全限幅器配置无效：{}", reason)
            }
            Self::InvalidMoreMeProfile(reason) => {
                write!(f, "More-Me 个人人声提升配置无效：{}", reason)
            }
            Self::TalkbackLockedDuringRecording(id) => {
                write!(
                    f,
                    "录音进行中已启用防误触锁定，拒绝切换总线 {} 的对讲状态",
                    id.0
                )
            }
            Self::NonFiniteAudioSample => write!(f, "输入音频采样包含 NaN 或无穷大值"),
        }
    }
}

impl Error for CueMatrixError {}

#[derive(Debug, Clone, PartialEq)]
pub struct HeadphoneSensitivitySpec {
    pub impedance_ohms: f64,
    pub sensitivity_db_spl_per_mw: f64,
    pub max_rated_power_mw: f64,
    pub output_stage_full_scale_vrms: f64,
}

impl Default for HeadphoneSensitivitySpec {
    fn default() -> Self {
        Self {
            impedance_ohms: 250.0,
            sensitivity_db_spl_per_mw: 96.0,
            max_rated_power_mw: 100.0,
            output_stage_full_scale_vrms: REFERENCE_FULL_SCALE_VOLTS_RMS,
        }
    }
}

impl HeadphoneSensitivitySpec {
    pub fn validate(&self) -> Result<(), CueMatrixError> {
        if !self.impedance_ohms.is_finite()
            || self.impedance_ohms < 8.0
            || self.impedance_ohms > 1_000.0
        {
            return Err(CueMatrixError::InvalidHeadphoneSpec(
                "阻抗必须介于 8 Ω 至 1000 Ω",
            ));
        }
        if !self.sensitivity_db_spl_per_mw.is_finite()
            || self.sensitivity_db_spl_per_mw < 70.0
            || self.sensitivity_db_spl_per_mw > 130.0
        {
            return Err(CueMatrixError::InvalidHeadphoneSpec(
                "灵敏度必须介于 70 至 130 dB SPL/mW",
            ));
        }
        if !self.max_rated_power_mw.is_finite() || self.max_rated_power_mw <= 0.0 {
            return Err(CueMatrixError::InvalidHeadphoneSpec(
                "最大额定功率必须为正数",
            ));
        }
        if !self.output_stage_full_scale_vrms.is_finite()
            || self.output_stage_full_scale_vrms <= 0.0
        {
            return Err(CueMatrixError::InvalidHeadphoneSpec(
                "耳放满刻度输出电压必须为正数",
            ));
        }
        Ok(())
    }

    pub fn estimate_spl_db(&self, level_dbfs: f64) -> f64 {
        if !level_dbfs.is_finite() || level_dbfs <= MIN_GAIN_DB {
            return 0.0;
        }
        let linear = db_to_linear(level_dbfs);
        let vrms = self.output_stage_full_scale_vrms * linear;
        let power_mw = (vrms * vrms / self.impedance_ohms) * 1_000.0;
        if power_mw <= MIN_SILENCE_LINEAR {
            return 0.0;
        }
        let clamped_mw = power_mw.min(self.max_rated_power_mw * 10.0);
        self.sensitivity_db_spl_per_mw
            + 10.0 * (clamped_mw / DEFAULT_HEADPHONE_REFERENCE_MW).log10()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SafetyLimiterConfig {
    pub enabled: bool,
    pub ceiling_dbfs: f64,
    pub peak_limit_db_spl: f64,
    pub continuous_exposure_limit_db_spl: f64,
    pub soft_knee_db: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub headphone_spec: HeadphoneSensitivitySpec,
}

impl Default for SafetyLimiterConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            ceiling_dbfs: DEFAULT_CEILING_DBFS,
            peak_limit_db_spl: 100.0,
            continuous_exposure_limit_db_spl: 85.0,
            soft_knee_db: 3.0,
            attack_ms: 0.5,
            release_ms: 80.0,
            headphone_spec: HeadphoneSensitivitySpec::default(),
        }
    }
}

impl SafetyLimiterConfig {
    pub fn validate(&self) -> Result<(), CueMatrixError> {
        self.headphone_spec.validate()?;
        if !self.ceiling_dbfs.is_finite() || self.ceiling_dbfs < -36.0 || self.ceiling_dbfs > 0.0 {
            return Err(CueMatrixError::InvalidSafetyLimiter(
                "限幅峰值上限必须介于 -36.0 至 0.0 dBFS",
            ));
        }
        if !self.peak_limit_db_spl.is_finite()
            || self.peak_limit_db_spl < MIN_SAFETY_SPL_DB
            || self.peak_limit_db_spl > MAX_SAFETY_SPL_DB
        {
            return Err(CueMatrixError::InvalidSafetyLimiter(
                "峰值声压保护阈值必须介于 60.0 至 115.0 dB SPL",
            ));
        }
        if !self.continuous_exposure_limit_db_spl.is_finite()
            || self.continuous_exposure_limit_db_spl < MIN_SAFETY_SPL_DB
            || self.continuous_exposure_limit_db_spl > self.peak_limit_db_spl
        {
            return Err(CueMatrixError::InvalidSafetyLimiter(
                "持续暴露声压阈值不得高于峰值声压保护阈值",
            ));
        }
        if !self.soft_knee_db.is_finite() || self.soft_knee_db < 0.0 || self.soft_knee_db > 12.0 {
            return Err(CueMatrixError::InvalidSafetyLimiter(
                "软拐点宽度必须介于 0.0 至 12.0 dB",
            ));
        }
        if !self.attack_ms.is_finite() || self.attack_ms <= 0.0 || self.attack_ms > 50.0 {
            return Err(CueMatrixError::InvalidSafetyLimiter(
                "启动时间必须介于 0.0 至 50.0 ms",
            ));
        }
        if !self.release_ms.is_finite() || self.release_ms < 5.0 || self.release_ms > 2_000.0 {
            return Err(CueMatrixError::InvalidSafetyLimiter(
                "释放时间必须介于 5.0 至 2000.0 ms",
            ));
        }
        Ok(())
    }

    pub fn effective_ceiling_dbfs(&self) -> f64 {
        let power_mw_limit = 10.0_f64
            .powf((self.peak_limit_db_spl - self.headphone_spec.sensitivity_db_spl_per_mw) / 10.0)
            * DEFAULT_HEADPHONE_REFERENCE_MW;
        let vrms_limit = (power_mw_limit / 1_000.0 * self.headphone_spec.impedance_ohms).sqrt();
        let spl_ceiling_linear = vrms_limit / self.headphone_spec.output_stage_full_scale_vrms;
        let spl_ceiling_dbfs = linear_to_db(spl_ceiling_linear);
        self.ceiling_dbfs.min(spl_ceiling_dbfs)
    }

    pub fn compute_gain_reduction_db(&self, peak_dbfs: f64) -> f64 {
        if !self.enabled || !peak_dbfs.is_finite() {
            return 0.0;
        }
        let threshold = self.effective_ceiling_dbfs();
        let knee = self.soft_knee_db;
        if knee <= 0.0 {
            if peak_dbfs > threshold {
                peak_dbfs - threshold
            } else {
                0.0
            }
        } else {
            let half_knee = knee * 0.5;
            if peak_dbfs <= threshold - half_knee {
                0.0
            } else if peak_dbfs >= threshold + half_knee {
                peak_dbfs - threshold
            } else {
                let delta = peak_dbfs - (threshold - half_knee);
                (delta * delta) / (2.0 * knee)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SafetyLimiterState {
    pub current_gain_reduction_db: f64,
    pub last_peak_input_dbfs: f64,
    pub last_peak_output_dbfs: f64,
    pub last_estimated_spl_db: f64,
    pub tripped_count: u64,
    pub active: bool,
}

impl Default for SafetyLimiterState {
    fn default() -> Self {
        Self {
            current_gain_reduction_db: 0.0,
            last_peak_input_dbfs: MIN_GAIN_DB,
            last_peak_output_dbfs: MIN_GAIN_DB,
            last_estimated_spl_db: 0.0,
            tripped_count: 0,
            active: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SourceChannelSpec {
    pub id: SourceChannelId,
    pub name: String,
    pub main_fader_db: f64,
    pub main_pan: f64,
    pub main_mute: bool,
    pub insert_bypass: bool,
    pub insert_gain_db: f64,
    pub is_vocal_or_instrument_anchor: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CueSendRoute {
    pub source_id: SourceChannelId,
    pub bus_id: CueBusId,
    pub tap_point: SendTapPoint,
    pub send_level_db: f64,
    pub pan: f64,
    pub follow_main_pan: bool,
    pub mute: bool,
    pub phase_invert: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MoreMeProfile {
    pub bus_id: CueBusId,
    pub owner_source_id: SourceChannelId,
    pub enabled: bool,
    pub boost_db: f64,
    pub duck_other_db: f64,
    pub solo_in_cue: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MetronomeInjection {
    pub enabled: bool,
    pub click_level_db: f64,
    pub accent_level_db: f64,
    pub pan: f64,
    pub count_in_only: bool,
    pub mute_during_playback: bool,
    pub target_buses: BTreeSet<CueBusId>,
}

impl Default for MetronomeInjection {
    fn default() -> Self {
        Self {
            enabled: false,
            click_level_db: -12.0,
            accent_level_db: -9.0,
            pan: 0.0,
            count_in_only: false,
            mute_during_playback: false,
            target_buses: BTreeSet::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TalkbackInjection {
    pub active: bool,
    pub mode: TalkbackMode,
    pub level_db: f64,
    pub dim_amount_db: f64,
    pub record_latch_lock: bool,
    pub target_buses: BTreeSet<CueBusId>,
}

impl Default for TalkbackInjection {
    fn default() -> Self {
        Self {
            active: false,
            mode: TalkbackMode::Momentary,
            level_db: -6.0,
            dim_amount_db: 18.0,
            record_latch_lock: true,
            target_buses: BTreeSet::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CueBusConfig {
    pub id: CueBusId,
    pub name: String,
    pub output_left_channel: u16,
    pub output_right_channel: u16,
    pub master_gain_db: f64,
    pub pan_balance: f64,
    pub mute: bool,
    pub dsp_insert_latency_samples: u32,
    pub target_latency_ms: f64,
    pub safety_limiter: SafetyLimiterConfig,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EffectiveSendGain {
    pub source_id: SourceChannelId,
    pub tap_point: SendTapPoint,
    pub effective_db: f64,
    pub left_linear: f64,
    pub right_linear: f64,
    pub phase_invert: bool,
    pub more_me_boosted: bool,
    pub more_me_ducked: bool,
    pub talkback_dimmed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LatencyBudgetReport {
    pub buffer_latency_ms: f64,
    pub hardware_roundtrip_ms: f64,
    pub dsp_insert_latency_ms: f64,
    pub total_foldback_latency_ms: f64,
    pub target_latency_ms: f64,
    pub exceeds_target: bool,
    pub recommend_direct_monitor_bypass: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CueBusMixEvaluation {
    pub bus_id: CueBusId,
    pub bus_name: String,
    pub muted: bool,
    pub more_me_active: bool,
    pub talkback_active: bool,
    pub metronome_active: bool,
    pub metronome_gain_db: f64,
    pub talkback_gain_db: f64,
    pub effective_sends: BTreeMap<SourceChannelId, EffectiveSendGain>,
    pub pre_limiter_peak_dbfs: f64,
    pub safety_gain_reduction_db: f64,
    pub post_limiter_peak_dbfs: f64,
    pub estimated_spl_db: f64,
    pub continuous_exposure_warning: bool,
    pub latency_report: LatencyBudgetReport,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FoldbackRoutingPlan {
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub bus_count: usize,
    pub total_active_sends: usize,
    pub physical_output_assignments: BTreeMap<CueBusId, (u16, u16)>,
    pub safety_protected_buses: BTreeSet<CueBusId>,
    pub direct_monitor_bypass_buses: BTreeSet<CueBusId>,
    pub talkback_target_buses: BTreeSet<CueBusId>,
    pub metronome_target_buses: BTreeSet<CueBusId>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CueMatrixSpec {
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub hardware_roundtrip_samples: u32,
    pub buses: BTreeMap<CueBusId, CueBusConfig>,
    pub sources: BTreeMap<SourceChannelId, SourceChannelSpec>,
    pub sends: BTreeMap<(SourceChannelId, CueBusId), CueSendRoute>,
    pub more_me_profiles: BTreeMap<CueBusId, MoreMeProfile>,
    pub metronome: MetronomeInjection,
    pub talkback: TalkbackInjection,
}

impl CueMatrixSpec {
    pub fn validate(&self) -> Result<(), CueMatrixError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(CueMatrixError::InvalidSampleRate(self.sample_rate_hz));
        }
        if self.buffer_frames < MIN_BUFFER_FRAMES || self.buffer_frames > MAX_BUFFER_FRAMES {
            return Err(CueMatrixError::InvalidBufferSize(self.buffer_frames));
        }
        if self.buses.is_empty() {
            return Err(CueMatrixError::EmptyCueMatrix);
        }

        let mut used_outputs = BTreeSet::new();
        for (bus_id, bus) in &self.buses {
            if bus.output_left_channel == bus.output_right_channel {
                return Err(CueMatrixError::InvalidOutputPair {
                    bus_id: *bus_id,
                    left: bus.output_left_channel,
                    right: bus.output_right_channel,
                });
            }
            if !used_outputs.insert(bus.output_left_channel) {
                return Err(CueMatrixError::DuplicateOutputChannel(
                    bus.output_left_channel,
                ));
            }
            if !used_outputs.insert(bus.output_right_channel) {
                return Err(CueMatrixError::DuplicateOutputChannel(
                    bus.output_right_channel,
                ));
            }
            validate_gain_db("总线主增益", bus.master_gain_db)?;
            validate_pan("总线声像平衡", bus.pan_balance)?;
            if !bus.target_latency_ms.is_finite() || bus.target_latency_ms <= 0.0 {
                return Err(CueMatrixError::InvalidLatencyBudget(
                    bus.target_latency_ms.to_bits(),
                ));
            }
            bus.safety_limiter.validate()?;
        }

        for source in self.sources.values() {
            validate_gain_db("通道主推子", source.main_fader_db)?;
            validate_pan("通道主声像", source.main_pan)?;
            validate_gain_db("插入效果增益", source.insert_gain_db)?;
        }

        for route in self.sends.values() {
            if !self.sources.contains_key(&route.source_id) {
                return Err(CueMatrixError::UnknownSourceChannel(route.source_id));
            }
            if !self.buses.contains_key(&route.bus_id) {
                return Err(CueMatrixError::UnknownCueBus(route.bus_id));
            }
            validate_gain_db("发送电平", route.send_level_db)?;
            validate_pan("发送声像", route.pan)?;
        }

        for (bus_id, profile) in &self.more_me_profiles {
            if !self.buses.contains_key(bus_id) {
                return Err(CueMatrixError::UnknownCueBus(*bus_id));
            }
            if !self.sources.contains_key(&profile.owner_source_id) {
                return Err(CueMatrixError::UnknownSourceChannel(
                    profile.owner_source_id,
                ));
            }
            if !profile.boost_db.is_finite()
                || profile.boost_db < 0.0
                || profile.boost_db > MAX_MORE_ME_BOOST_DB
            {
                return Err(CueMatrixError::InvalidMoreMeProfile(
                    "提升量必须介于 0.0 至 12.0 dB",
                ));
            }
            if !profile.duck_other_db.is_finite()
                || profile.duck_other_db < 0.0
                || profile.duck_other_db > MAX_MORE_ME_DUCK_DB
            {
                return Err(CueMatrixError::InvalidMoreMeProfile(
                    "其他通道闪避量必须介于 0.0 至 24.0 dB",
                ));
            }
        }

        validate_gain_db("节拍器常规电平", self.metronome.click_level_db)?;
        validate_gain_db("节拍器重音电平", self.metronome.accent_level_db)?;
        validate_pan("节拍器声像", self.metronome.pan)?;
        for bus_id in &self.metronome.target_buses {
            if !self.buses.contains_key(bus_id) {
                return Err(CueMatrixError::UnknownCueBus(*bus_id));
            }
        }

        validate_gain_db("对讲电平", self.talkback.level_db)?;
        validate_pan(
            "对讲闪避量",
            (self.talkback.dim_amount_db / MAX_TALKBACK_DIM_DB).clamp(-1.0, 1.0),
        )?;
        if !self.talkback.dim_amount_db.is_finite()
            || self.talkback.dim_amount_db < 0.0
            || self.talkback.dim_amount_db > MAX_TALKBACK_DIM_DB
        {
            return Err(CueMatrixError::InvalidGainDb {
                field: "对讲闪避量",
                value_bits: self.talkback.dim_amount_db.to_bits(),
            });
        }
        for bus_id in &self.talkback.target_buses {
            if !self.buses.contains_key(bus_id) {
                return Err(CueMatrixError::UnknownCueBus(*bus_id));
            }
        }

        Ok(())
    }

    pub fn set_talkback_active(
        &mut self,
        bus_id: CueBusId,
        active: bool,
        is_recording: bool,
    ) -> Result<(), CueMatrixError> {
        if !self.buses.contains_key(&bus_id) {
            return Err(CueMatrixError::UnknownCueBus(bus_id));
        }
        if is_recording
            && self.talkback.record_latch_lock
            && self.talkback.mode == TalkbackMode::Latching
        {
            return Err(CueMatrixError::TalkbackLockedDuringRecording(bus_id));
        }
        if active {
            self.talkback.target_buses.insert(bus_id);
        } else {
            self.talkback.target_buses.remove(&bus_id);
        }
        self.talkback.active = !self.talkback.target_buses.is_empty();
        Ok(())
    }

    pub fn evaluate_latency(&self, bus: &CueBusConfig) -> LatencyBudgetReport {
        let sr = f64::from(self.sample_rate_hz);
        let buffer_latency_ms = (f64::from(self.buffer_frames) / sr) * 1_000.0;
        let hardware_roundtrip_ms = (f64::from(self.hardware_roundtrip_samples) / sr) * 1_000.0;
        let dsp_insert_latency_ms = (f64::from(bus.dsp_insert_latency_samples) / sr) * 1_000.0;
        let total_foldback_latency_ms =
            buffer_latency_ms + hardware_roundtrip_ms + dsp_insert_latency_ms;
        let exceeds_target = total_foldback_latency_ms > bus.target_latency_ms;
        LatencyBudgetReport {
            buffer_latency_ms,
            hardware_roundtrip_ms,
            dsp_insert_latency_ms,
            total_foldback_latency_ms,
            target_latency_ms: bus.target_latency_ms,
            exceeds_target,
            recommend_direct_monitor_bypass: exceeds_target,
        }
    }

    pub fn evaluate_bus(
        &self,
        bus_id: CueBusId,
        source_peaks_dbfs: &BTreeMap<SourceChannelId, f64>,
        is_recording: bool,
        is_playing: bool,
    ) -> Result<CueBusMixEvaluation, CueMatrixError> {
        self.validate()?;
        let bus = self
            .buses
            .get(&bus_id)
            .ok_or(CueMatrixError::UnknownCueBus(bus_id))?;

        let more_me = self.more_me_profiles.get(&bus_id).filter(|p| p.enabled);

        let talkback_active = self.talkback.active
            && self.talkback.target_buses.contains(&bus_id)
            && !(self.talkback.mode == TalkbackMode::AutoDimOnStop && is_playing);

        let metronome_active = self.metronome.enabled
            && self.metronome.target_buses.contains(&bus_id)
            && (!self.metronome.count_in_only || is_recording)
            && !(self.metronome.mute_during_playback && is_playing);

        let mut effective_sends = BTreeMap::new();
        let mut linear_power_sum = 0.0_f64;

        for ((src_id, route_bus_id), route) in &self.sends {
            if *route_bus_id != bus_id {
                continue;
            }
            let source = self
                .sources
                .get(src_id)
                .ok_or(CueMatrixError::UnknownSourceChannel(*src_id))?;

            let mut silenced = bus.mute || route.mute;
            if route.tap_point == SendTapPoint::PostFader && source.main_mute {
                silenced = true;
            }

            let mut more_me_boosted = false;
            let mut more_me_ducked = false;
            if let Some(profile) = more_me {
                if profile.solo_in_cue && *src_id != profile.owner_source_id {
                    silenced = true;
                }
            }

            let effective_db = if silenced {
                MIN_GAIN_DB
            } else {
                let mut db = match route.tap_point {
                    SendTapPoint::PreInsert => route.send_level_db,
                    SendTapPoint::PreFader => {
                        let insert_db = if source.insert_bypass {
                            0.0
                        } else {
                            source.insert_gain_db
                        };
                        route.send_level_db + insert_db
                    }
                    SendTapPoint::PostFader => {
                        let insert_db = if source.insert_bypass {
                            0.0
                        } else {
                            source.insert_gain_db
                        };
                        route.send_level_db + source.main_fader_db + insert_db
                    }
                };
                if let Some(profile) = more_me {
                    if *src_id == profile.owner_source_id {
                        db += profile.boost_db;
                        more_me_boosted = true;
                    } else {
                        db -= profile.duck_other_db;
                        more_me_ducked = true;
                    }
                }
                if talkback_active {
                    db -= self.talkback.dim_amount_db;
                }
                (db + bus.master_gain_db).clamp(MIN_GAIN_DB, MAX_GAIN_DB)
            };

            let pan = if route.follow_main_pan {
                source.main_pan
            } else {
                route.pan
            };
            let (pan_l, pan_r) = constant_power_pan(pan);
            let linear_gain = if effective_db <= MIN_GAIN_DB {
                0.0
            } else {
                db_to_linear(effective_db)
            };
            let sign = if route.phase_invert { -1.0 } else { 1.0 };
            let left_linear = linear_gain * pan_l * sign;
            let right_linear = linear_gain * pan_r * sign;

            if let Some(peak_dbfs) = source_peaks_dbfs.get(src_id) {
                if peak_dbfs.is_finite() && linear_gain > 0.0 {
                    let src_lin = db_to_linear(*peak_dbfs);
                    let contrib = src_lin * linear_gain;
                    linear_power_sum += contrib * contrib;
                }
            }

            effective_sends.insert(
                *src_id,
                EffectiveSendGain {
                    source_id: *src_id,
                    tap_point: route.tap_point,
                    effective_db,
                    left_linear,
                    right_linear,
                    phase_invert: route.phase_invert,
                    more_me_boosted,
                    more_me_ducked,
                    talkback_dimmed: talkback_active && !silenced,
                },
            );
        }

        let metronome_gain_db = if metronome_active && !bus.mute {
            (self.metronome.accent_level_db + bus.master_gain_db).clamp(MIN_GAIN_DB, MAX_GAIN_DB)
        } else {
            MIN_GAIN_DB
        };
        if metronome_gain_db > MIN_GAIN_DB {
            let m_lin = db_to_linear(metronome_gain_db);
            linear_power_sum += m_lin * m_lin;
        }

        let talkback_gain_db = if talkback_active && !bus.mute {
            (self.talkback.level_db + bus.master_gain_db).clamp(MIN_GAIN_DB, MAX_GAIN_DB)
        } else {
            MIN_GAIN_DB
        };
        if talkback_gain_db > MIN_GAIN_DB {
            let t_lin = db_to_linear(talkback_gain_db);
            linear_power_sum += t_lin * t_lin;
        }

        let pre_limiter_peak_dbfs = if linear_power_sum <= MIN_SILENCE_LINEAR {
            MIN_GAIN_DB
        } else {
            linear_to_db(linear_power_sum.sqrt())
        };
        let safety_gain_reduction_db = bus
            .safety_limiter
            .compute_gain_reduction_db(pre_limiter_peak_dbfs);
        let post_limiter_peak_dbfs = if pre_limiter_peak_dbfs <= MIN_GAIN_DB {
            MIN_GAIN_DB
        } else {
            (pre_limiter_peak_dbfs - safety_gain_reduction_db)
                .min(bus.safety_limiter.effective_ceiling_dbfs())
        };
        let estimated_spl_db = bus
            .safety_limiter
            .headphone_spec
            .estimate_spl_db(post_limiter_peak_dbfs);
        let continuous_exposure_warning =
            estimated_spl_db >= bus.safety_limiter.continuous_exposure_limit_db_spl;

        let latency_report = self.evaluate_latency(bus);

        Ok(CueBusMixEvaluation {
            bus_id,
            bus_name: bus.name.clone(),
            muted: bus.mute,
            more_me_active: more_me.is_some(),
            talkback_active,
            metronome_active,
            metronome_gain_db,
            talkback_gain_db,
            effective_sends,
            pre_limiter_peak_dbfs,
            safety_gain_reduction_db,
            post_limiter_peak_dbfs,
            estimated_spl_db,
            continuous_exposure_warning,
            latency_report,
        })
    }

    pub fn evaluate_all(
        &self,
        source_peaks_dbfs: &BTreeMap<SourceChannelId, f64>,
        is_recording: bool,
        is_playing: bool,
    ) -> Result<BTreeMap<CueBusId, CueBusMixEvaluation>, CueMatrixError> {
        self.validate()?;
        let mut results = BTreeMap::new();
        for bus_id in self.buses.keys() {
            let eval = self.evaluate_bus(*bus_id, source_peaks_dbfs, is_recording, is_playing)?;
            results.insert(*bus_id, eval);
        }
        Ok(results)
    }

    pub fn process_stereo_frame(
        &self,
        bus_id: CueBusId,
        input_l: f64,
        input_r: f64,
        state: &mut SafetyLimiterState,
    ) -> Result<(f64, f64), CueMatrixError> {
        if !input_l.is_finite() || !input_r.is_finite() {
            return Err(CueMatrixError::NonFiniteAudioSample);
        }
        let bus = self
            .buses
            .get(&bus_id)
            .ok_or(CueMatrixError::UnknownCueBus(bus_id))?;

        let (bal_l, bal_r) = constant_power_pan(bus.pan_balance);
        let gain = if bus.mute {
            0.0
        } else {
            db_to_linear(bus.master_gain_db)
        };
        let mut out_l = flush_denormal(input_l * gain * bal_l);
        let mut out_r = flush_denormal(input_r * gain * bal_r);

        let peak_lin = out_l.abs().max(out_r.abs());
        let peak_dbfs = linear_to_db(peak_lin);
        let gr_db = bus.safety_limiter.compute_gain_reduction_db(peak_dbfs);

        let (final_l, final_r) = if bus.safety_limiter.enabled && gr_db > 0.0 {
            let gr_lin = db_to_linear(-gr_db);
            let ceiling_lin = db_to_linear(bus.safety_limiter.effective_ceiling_dbfs());
            let l = flush_denormal((out_l * gr_lin).clamp(-ceiling_lin, ceiling_lin));
            let r = flush_denormal((out_r * gr_lin).clamp(-ceiling_lin, ceiling_lin));
            state.tripped_count = state.tripped_count.saturating_add(1);
            state.active = true;
            (l, r)
        } else {
            state.active = false;
            out_l = flush_denormal(out_l);
            out_r = flush_denormal(out_r);
            (out_l, out_r)
        };

        let out_peak_dbfs = linear_to_db(final_l.abs().max(final_r.abs()));
        state.current_gain_reduction_db = gr_db;
        state.last_peak_input_dbfs = peak_dbfs;
        state.last_peak_output_dbfs = out_peak_dbfs;
        state.last_estimated_spl_db = bus
            .safety_limiter
            .headphone_spec
            .estimate_spl_db(out_peak_dbfs);

        Ok((final_l, final_r))
    }

    pub fn plan_routing(&self) -> Result<FoldbackRoutingPlan, CueMatrixError> {
        self.validate()?;
        let mut physical_output_assignments = BTreeMap::new();
        let mut safety_protected_buses = BTreeSet::new();
        let mut direct_monitor_bypass_buses = BTreeSet::new();

        for (bus_id, bus) in &self.buses {
            physical_output_assignments
                .insert(*bus_id, (bus.output_left_channel, bus.output_right_channel));
            if bus.safety_limiter.enabled {
                safety_protected_buses.insert(*bus_id);
            }
            if self.evaluate_latency(bus).recommend_direct_monitor_bypass {
                direct_monitor_bypass_buses.insert(*bus_id);
            }
        }

        let total_active_sends = self.sends.values().filter(|s| !s.mute).count();

        Ok(FoldbackRoutingPlan {
            sample_rate_hz: self.sample_rate_hz,
            buffer_frames: self.buffer_frames,
            bus_count: self.buses.len(),
            total_active_sends,
            physical_output_assignments,
            safety_protected_buses,
            direct_monitor_bypass_buses,
            talkback_target_buses: self.talkback.target_buses.clone(),
            metronome_target_buses: self.metronome.target_buses.clone(),
        })
    }
}

fn validate_gain_db(field: &'static str, value: f64) -> Result<(), CueMatrixError> {
    if !value.is_finite() || value < MIN_GAIN_DB || value > MAX_GAIN_DB {
        return Err(CueMatrixError::InvalidGainDb {
            field,
            value_bits: value.to_bits(),
        });
    }
    Ok(())
}

fn validate_pan(field: &'static str, value: f64) -> Result<(), CueMatrixError> {
    if !value.is_finite() || value < -1.0 || value > 1.0 {
        return Err(CueMatrixError::InvalidPan {
            field,
            value_bits: value.to_bits(),
        });
    }
    Ok(())
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() || db <= MIN_GAIN_DB {
        0.0
    } else {
        10.0_f64.powf(db / 20.0)
    }
}

pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= MIN_SILENCE_LINEAR {
        MIN_GAIN_DB
    } else {
        20.0 * linear.log10()
    }
}

pub fn constant_power_pan(pan: f64) -> (f64, f64) {
    let clamped = pan.clamp(-1.0, 1.0);
    let angle = (clamped + 1.0) * QUARTER_TURN_RAD;
    (angle.cos(), angle.sin())
}

fn flush_denormal(value: f64) -> f64 {
    if value.abs() < DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

#[cfg(test)]
mod tests;
