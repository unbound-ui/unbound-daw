use core::error::Error;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const REFERENCE_DBU_VRMS: f64 = 0.7745966692414834;
const SPEED_OF_SOUND_CM_PER_SEC: f64 = 34300.0;
const MIN_OPTIMAL_BRIDGING_RATIO: f64 = 10.0;
const MIN_ACCEPTABLE_BRIDGING_RATIO: f64 = 5.0;
const MIN_SAFE_HEADROOM_DB: f64 = 6.0;
const MAX_SAFE_UNBALANCED_RUN_M: f64 = 5.0;
const MAX_SEND_TRIM_DB: f64 = 24.0;
const MIN_SEND_TRIM_DB: f64 = -48.0;
const MAX_RETURN_GAIN_DB: f64 = 72.0;
const MIN_RETURN_GAIN_DB: f64 = -24.0;
const MAX_CUSTOM_PAD_ABS_DB: f64 = 60.0;
const MIN_IMPEDANCE_OHM: f64 = 1.0;
const MAX_IMPEDANCE_OHM: f64 = 10_000_000.0;
const MAX_CABLE_LENGTH_M: f64 = 200.0;
const MAX_MIC_DISTANCE_CM: f64 = 1000.0;
const DEFAULT_TARGET_HEADROOM_DB: f64 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SignalNominalLevel {
    ConsumerMinus10Dbu,
    ProPlus4Dbu,
    InstrumentHiZ,
    MicLevel,
}

impl SignalNominalLevel {
    pub fn nominal_dbu(self) -> f64 {
        match self {
            Self::ConsumerMinus10Dbu => -7.78,
            Self::ProPlus4Dbu => 4.0,
            Self::InstrumentHiZ => -20.0,
            Self::MicLevel => -50.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputDriveMode {
    BalancedLine,
    UnbalancedLine,
    TransformerIsolated,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReampBoxTopology {
    PassiveTransformer,
    ActiveBuffered,
    DirectReampInterface,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PadStage {
    Off,
    Minus10Db,
    Minus20Db,
    Minus30Db,
    CustomDb(f64),
}

impl PadStage {
    pub fn attenuation_db(self) -> f64 {
        match self {
            Self::Off => 0.0,
            Self::Minus10Db => 10.0,
            Self::Minus20Db => 20.0,
            Self::Minus30Db => 30.0,
            Self::CustomDb(val) => val,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroundLiftMode {
    Connected,
    Lifted,
    IsolatedTransformer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhasePolarity {
    Normal,
    Inverted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AmpHeadLoadKind {
    SpeakerCabinet,
    ReactiveLoadBox,
    ResistiveDummyLoad,
    OpenCircuit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapturePathKind {
    MicOnCabinet,
    DirectLoadLineOut,
    PreampSend,
    DualMicAndDi,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImpedanceProfile {
    pub source_ohm: f64,
    pub target_ohm: f64,
    pub capacitance_pf_per_m: f64,
    pub cable_length_m: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImpedanceMatchStatus {
    Optimal,
    Acceptable,
    HighLoading,
    OpenMismatch,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PadRecommendation {
    pub required_attenuation_db: f64,
    pub selected_pad: PadStage,
    pub headroom_margin_db: f64,
    pub post_pad_dbu: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReampWarning {
    FeedbackLoopDetected,
    TubeAmpNoLoadHazard,
    ImpedanceLoadingToneLoss,
    GroundLoopHumRisk,
    OutputClipHeadroomLow,
    ReturnClipHeadroomLow,
    PhaseCancellationRisk,
    LongUnbalancedCableRun,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoopSafetyAssessment {
    pub safe_to_engage: bool,
    pub warnings: Vec<ReampWarning>,
    pub risk_score: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReampRouteConfig {
    pub route_id: String,
    pub send_channel: u16,
    pub return_channel: u16,
    pub monitor_bus_channel: Option<u16>,
    pub nominal_send_level: SignalNominalLevel,
    pub send_trim_db: f64,
    pub send_peak_dbfs: f64,
    pub interface_max_out_dbu: f64,
    pub drive_mode: OutputDriveMode,
    pub box_topology: ReampBoxTopology,
    pub pad_stage: PadStage,
    pub target_amp_input_max_dbu: f64,
    pub impedance: ImpedanceProfile,
    pub ground_lift: GroundLiftMode,
    pub polarity: PhasePolarity,
    pub amp_load: AmpHeadLoadKind,
    pub capture_path: CapturePathKind,
    pub return_gain_db: f64,
    pub return_headroom_target_db: f64,
    pub estimated_return_peak_dbfs: f64,
    pub direct_monitoring_enabled: bool,
    pub sample_rate_hz: u32,
    pub roundtrip_latency_samples: u32,
    pub mic_distance_cm: f64,
    pub di_blend_enabled: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReampRouteReport {
    pub route_id: String,
    pub send_output_dbu: f64,
    pub post_pad_dbu: f64,
    pub amp_input_headroom_db: f64,
    pub impedance_ratio: f64,
    pub impedance_status: ImpedanceMatchStatus,
    pub low_pass_cutoff_hz: f64,
    pub recommended_pad: PadStage,
    pub voltage_divider_loss_db: f64,
    pub acoustic_delay_samples: u32,
    pub total_alignment_samples: u32,
    pub safety: LoopSafetyAssessment,
    pub return_projected_peak_dbfs: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ReampError {
    EmptyRouteId,
    InvalidChannelNumber,
    DuplicateSendReturnChannel,
    InvalidSampleRate,
    NonFiniteParameter { field: &'static str },
    InvalidImpedance { field: &'static str, value_ohm: f64 },
    InvalidCableLength { length_m: f64 },
    InvalidPadAttenuation { pad_db: f64 },
    InvalidMicDistance { distance_cm: f64 },
    InvalidSendTrim { trim_db: f64 },
    InvalidReturnGain { gain_db: f64 },
    UnsafeNoLoadRoute,
    RouteNotFound { route_id: String },
    DuplicateRouteId { route_id: String },
}

impl fmt::Display for ReampError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyRouteId => write!(f, "回录路由标识不能为空"),
            Self::InvalidChannelNumber => write!(f, "音频通道编号必须大于零"),
            Self::DuplicateSendReturnChannel => write!(f, "发送通道与回录通道不能使用同一物理编号"),
            Self::InvalidSampleRate => write!(f, "采样率必须在 44100 至 384000 赫兹之间"),
            Self::NonFiniteParameter { field } => write!(f, "参数 {} 必须是有限数值", field),
            Self::InvalidImpedance { field, value_ohm } => {
                write!(f, "阻抗参数 {} 超出有效范围：{} 欧姆", field, value_ohm)
            }
            Self::InvalidCableLength { length_m } => {
                write!(f, "线缆长度超出有效范围：{} 米", length_m)
            }
            Self::InvalidPadAttenuation { pad_db } => {
                write!(f, "衰减垫档位超出有效范围：{} 分贝", pad_db)
            }
            Self::InvalidMicDistance { distance_cm } => {
                write!(f, "话筒距离超出有效范围：{} 厘米", distance_cm)
            }
            Self::InvalidSendTrim { trim_db } => {
                write!(f, "发送微调增益超出有效范围：{} 分贝", trim_db)
            }
            Self::InvalidReturnGain { gain_db } => {
                write!(f, "回录输入增益超出有效范围：{} 分贝", gain_db)
            }
            Self::UnsafeNoLoadRoute => {
                write!(f, "检测到电子管箱头未接负载或箱体，已阻止启用回录路由")
            }
            Self::RouteNotFound { route_id } => write!(f, "未找到回录路由：{}", route_id),
            Self::DuplicateRouteId { route_id } => write!(f, "回录路由标识已存在：{}", route_id),
        }
    }
}

impl Error for ReampError {}

pub fn dbu_to_vrms(dbu: f64) -> f64 {
    REFERENCE_DBU_VRMS * 10.0_f64.powf(dbu / 20.0)
}

pub fn vrms_to_dbu(vrms: f64) -> f64 {
    if vrms <= 0.0 || !vrms.is_finite() {
        return f64::NEG_INFINITY;
    }
    20.0 * (vrms / REFERENCE_DBU_VRMS).log10()
}

pub fn compute_impedance_bridging_ratio(source_ohm: f64, target_ohm: f64) -> f64 {
    if source_ohm <= 0.0 || target_ohm <= 0.0 || !source_ohm.is_finite() || !target_ohm.is_finite()
    {
        return 0.0;
    }
    target_ohm / source_ohm
}

pub fn compute_voltage_divider_loss_db(source_ohm: f64, target_ohm: f64) -> f64 {
    if source_ohm <= 0.0 || target_ohm <= 0.0 || !source_ohm.is_finite() || !target_ohm.is_finite()
    {
        return f64::NEG_INFINITY;
    }
    let ratio = target_ohm / (source_ohm + target_ohm);
    20.0 * ratio.log10()
}

pub fn classify_impedance_match(source_ohm: f64, target_ohm: f64) -> ImpedanceMatchStatus {
    let ratio = compute_impedance_bridging_ratio(source_ohm, target_ohm);
    if ratio <= 0.0 {
        ImpedanceMatchStatus::OpenMismatch
    } else if ratio >= MIN_OPTIMAL_BRIDGING_RATIO {
        ImpedanceMatchStatus::Optimal
    } else if ratio >= MIN_ACCEPTABLE_BRIDGING_RATIO {
        ImpedanceMatchStatus::Acceptable
    } else {
        ImpedanceMatchStatus::HighLoading
    }
}

pub fn compute_cable_capacitance_cutoff_hz(
    source_ohm: f64,
    capacitance_pf_per_m: f64,
    cable_length_m: f64,
) -> f64 {
    let total_cap_f = capacitance_pf_per_m * cable_length_m * 1e-12;
    if source_ohm <= 0.0
        || total_cap_f <= 0.0
        || !source_ohm.is_finite()
        || !total_cap_f.is_finite()
    {
        return f64::INFINITY;
    }
    1.0 / (2.0 * core::f64::consts::PI * source_ohm * total_cap_f)
}

pub fn recommend_pad_stage(
    send_dbu: f64,
    target_max_dbu: f64,
    target_headroom_db: f64,
) -> PadRecommendation {
    let desired_level = target_max_dbu - target_headroom_db;
    let raw_required = (send_dbu - desired_level).max(0.0);
    let selected_pad = if raw_required <= 0.5 {
        PadStage::Off
    } else if raw_required <= 10.0 {
        PadStage::Minus10Db
    } else if raw_required <= 20.0 {
        PadStage::Minus20Db
    } else if raw_required <= 30.0 {
        PadStage::Minus30Db
    } else {
        PadStage::CustomDb(raw_required.min(MAX_CUSTOM_PAD_ABS_DB))
    };
    let post_pad_dbu = send_dbu - selected_pad.attenuation_db();
    let headroom_margin_db = target_max_dbu - post_pad_dbu;
    PadRecommendation {
        required_attenuation_db: raw_required,
        selected_pad,
        headroom_margin_db,
        post_pad_dbu,
    }
}

pub fn compute_acoustic_delay_samples(mic_distance_cm: f64, sample_rate_hz: u32) -> u32 {
    if mic_distance_cm <= 0.0 || sample_rate_hz == 0 || !mic_distance_cm.is_finite() {
        return 0;
    }
    let delay_sec = mic_distance_cm / SPEED_OF_SOUND_CM_PER_SEC;
    (delay_sec * f64::from(sample_rate_hz)).round() as u32
}

pub fn validate_route_config(cfg: &ReampRouteConfig) -> Result<(), ReampError> {
    if cfg.route_id.trim().is_empty() {
        return Err(ReampError::EmptyRouteId);
    }
    if cfg.send_channel == 0 || cfg.return_channel == 0 {
        return Err(ReampError::InvalidChannelNumber);
    }
    if cfg.send_channel == cfg.return_channel {
        return Err(ReampError::DuplicateSendReturnChannel);
    }
    if cfg.sample_rate_hz < 44_100 || cfg.sample_rate_hz > 384_000 {
        return Err(ReampError::InvalidSampleRate);
    }
    let finite_checks = [
        ("send_trim_db", cfg.send_trim_db),
        ("send_peak_dbfs", cfg.send_peak_dbfs),
        ("interface_max_out_dbu", cfg.interface_max_out_dbu),
        ("target_amp_input_max_dbu", cfg.target_amp_input_max_dbu),
        ("source_ohm", cfg.impedance.source_ohm),
        ("target_ohm", cfg.impedance.target_ohm),
        ("capacitance_pf_per_m", cfg.impedance.capacitance_pf_per_m),
        ("cable_length_m", cfg.impedance.cable_length_m),
        ("return_gain_db", cfg.return_gain_db),
        ("return_headroom_target_db", cfg.return_headroom_target_db),
        ("estimated_return_peak_dbfs", cfg.estimated_return_peak_dbfs),
        ("mic_distance_cm", cfg.mic_distance_cm),
        ("pad_stage", cfg.pad_stage.attenuation_db()),
    ];
    for (field, value) in finite_checks {
        if !value.is_finite() {
            return Err(ReampError::NonFiniteParameter { field });
        }
    }
    if cfg.send_trim_db < MIN_SEND_TRIM_DB || cfg.send_trim_db > MAX_SEND_TRIM_DB {
        return Err(ReampError::InvalidSendTrim {
            trim_db: cfg.send_trim_db,
        });
    }
    if cfg.return_gain_db < MIN_RETURN_GAIN_DB || cfg.return_gain_db > MAX_RETURN_GAIN_DB {
        return Err(ReampError::InvalidReturnGain {
            gain_db: cfg.return_gain_db,
        });
    }
    if cfg.impedance.source_ohm < MIN_IMPEDANCE_OHM || cfg.impedance.source_ohm > MAX_IMPEDANCE_OHM
    {
        return Err(ReampError::InvalidImpedance {
            field: "source_ohm",
            value_ohm: cfg.impedance.source_ohm,
        });
    }
    if cfg.impedance.target_ohm < MIN_IMPEDANCE_OHM || cfg.impedance.target_ohm > MAX_IMPEDANCE_OHM
    {
        return Err(ReampError::InvalidImpedance {
            field: "target_ohm",
            value_ohm: cfg.impedance.target_ohm,
        });
    }
    if cfg.impedance.cable_length_m < 0.0 || cfg.impedance.cable_length_m > MAX_CABLE_LENGTH_M {
        return Err(ReampError::InvalidCableLength {
            length_m: cfg.impedance.cable_length_m,
        });
    }
    let pad_db = cfg.pad_stage.attenuation_db();
    if !(0.0..=MAX_CUSTOM_PAD_ABS_DB).contains(&pad_db) {
        return Err(ReampError::InvalidPadAttenuation { pad_db });
    }
    if cfg.mic_distance_cm < 0.0 || cfg.mic_distance_cm > MAX_MIC_DISTANCE_CM {
        return Err(ReampError::InvalidMicDistance {
            distance_cm: cfg.mic_distance_cm,
        });
    }
    Ok(())
}

pub fn evaluate_reamp_route(cfg: &ReampRouteConfig) -> Result<ReampRouteReport, ReampError> {
    validate_route_config(cfg)?;
    let send_output_dbu = cfg.interface_max_out_dbu + cfg.send_peak_dbfs + cfg.send_trim_db;
    let voltage_divider_loss_db =
        compute_voltage_divider_loss_db(cfg.impedance.source_ohm, cfg.impedance.target_ohm);
    let post_pad_dbu = send_output_dbu - cfg.pad_stage.attenuation_db() + voltage_divider_loss_db;
    let amp_input_headroom_db = cfg.target_amp_input_max_dbu - post_pad_dbu;
    let impedance_ratio =
        compute_impedance_bridging_ratio(cfg.impedance.source_ohm, cfg.impedance.target_ohm);
    let impedance_status =
        classify_impedance_match(cfg.impedance.source_ohm, cfg.impedance.target_ohm);
    let low_pass_cutoff_hz = compute_cable_capacitance_cutoff_hz(
        cfg.impedance.source_ohm,
        cfg.impedance.capacitance_pf_per_m,
        cfg.impedance.cable_length_m,
    );
    let pad_rec = recommend_pad_stage(
        send_output_dbu,
        cfg.target_amp_input_max_dbu,
        DEFAULT_TARGET_HEADROOM_DB,
    );
    let acoustic_delay_samples =
        compute_acoustic_delay_samples(cfg.mic_distance_cm, cfg.sample_rate_hz);
    let total_alignment_samples = cfg
        .roundtrip_latency_samples
        .saturating_add(acoustic_delay_samples);
    let return_projected_peak_dbfs = cfg.estimated_return_peak_dbfs + cfg.return_gain_db;

    let mut warning_set = BTreeSet::new();
    let mut risk_score: u8 = 0;

    if cfg.amp_load == AmpHeadLoadKind::OpenCircuit {
        warning_set.insert(ReampWarning::TubeAmpNoLoadHazard);
        risk_score = risk_score.saturating_add(60);
    }
    if cfg.direct_monitoring_enabled {
        warning_set.insert(ReampWarning::FeedbackLoopDetected);
        risk_score = risk_score.saturating_add(50);
    }
    if matches!(
        impedance_status,
        ImpedanceMatchStatus::HighLoading | ImpedanceMatchStatus::OpenMismatch
    ) {
        warning_set.insert(ReampWarning::ImpedanceLoadingToneLoss);
        risk_score = risk_score.saturating_add(20);
    }
    if cfg.ground_lift == GroundLiftMode::Connected
        && cfg.box_topology == ReampBoxTopology::ActiveBuffered
    {
        warning_set.insert(ReampWarning::GroundLoopHumRisk);
        risk_score = risk_score.saturating_add(15);
    }
    if amp_input_headroom_db < MIN_SAFE_HEADROOM_DB {
        warning_set.insert(ReampWarning::OutputClipHeadroomLow);
        risk_score = risk_score.saturating_add(25);
    }
    if return_projected_peak_dbfs > -cfg.return_headroom_target_db {
        warning_set.insert(ReampWarning::ReturnClipHeadroomLow);
        risk_score = risk_score.saturating_add(20);
    }
    if cfg.di_blend_enabled && cfg.polarity == PhasePolarity::Inverted && acoustic_delay_samples > 0
    {
        warning_set.insert(ReampWarning::PhaseCancellationRisk);
        risk_score = risk_score.saturating_add(10);
    }
    if cfg.drive_mode == OutputDriveMode::UnbalancedLine
        && cfg.impedance.cable_length_m > MAX_SAFE_UNBALANCED_RUN_M
    {
        warning_set.insert(ReampWarning::LongUnbalancedCableRun);
        risk_score = risk_score.saturating_add(15);
    }

    let critical = warning_set.contains(&ReampWarning::TubeAmpNoLoadHazard)
        || warning_set.contains(&ReampWarning::FeedbackLoopDetected);
    let safe_to_engage = !critical && risk_score < 50;

    Ok(ReampRouteReport {
        route_id: cfg.route_id.clone(),
        send_output_dbu,
        post_pad_dbu,
        amp_input_headroom_db,
        impedance_ratio,
        impedance_status,
        low_pass_cutoff_hz,
        recommended_pad: pad_rec.selected_pad,
        voltage_divider_loss_db,
        acoustic_delay_samples,
        total_alignment_samples,
        safety: LoopSafetyAssessment {
            safe_to_engage,
            warnings: warning_set.into_iter().collect(),
            risk_score: risk_score.min(100),
        },
        return_projected_peak_dbfs,
    })
}

#[derive(Default)]
pub struct ReampRouterSpec {
    routes: BTreeMap<String, ReampRouteConfig>,
    send_channels: BTreeSet<u16>,
    return_channels: BTreeSet<u16>,
}

impl ReampRouterSpec {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_route(&mut self, cfg: ReampRouteConfig) -> Result<(), ReampError> {
        validate_route_config(&cfg)?;
        if cfg.amp_load == AmpHeadLoadKind::OpenCircuit {
            return Err(ReampError::UnsafeNoLoadRoute);
        }
        if self.routes.contains_key(&cfg.route_id) {
            return Err(ReampError::DuplicateRouteId {
                route_id: cfg.route_id,
            });
        }
        self.send_channels.insert(cfg.send_channel);
        self.return_channels.insert(cfg.return_channel);
        self.routes.insert(cfg.route_id.clone(), cfg);
        Ok(())
    }

    pub fn remove_route(&mut self, route_id: &str) -> Result<ReampRouteConfig, ReampError> {
        let removed = self
            .routes
            .remove(route_id)
            .ok_or_else(|| ReampError::RouteNotFound {
                route_id: route_id.to_string(),
            })?;
        self.rebuild_channel_sets();
        Ok(removed)
    }

    fn rebuild_channel_sets(&mut self) {
        self.send_channels.clear();
        self.return_channels.clear();
        for route in self.routes.values() {
            self.send_channels.insert(route.send_channel);
            self.return_channels.insert(route.return_channel);
        }
    }

    pub fn route_count(&self) -> usize {
        self.routes.len()
    }

    pub fn active_send_channels(&self) -> &BTreeSet<u16> {
        &self.send_channels
    }

    pub fn active_return_channels(&self) -> &BTreeSet<u16> {
        &self.return_channels
    }

    pub fn evaluate_route(&self, route_id: &str) -> Result<ReampRouteReport, ReampError> {
        let cfg = self
            .routes
            .get(route_id)
            .ok_or_else(|| ReampError::RouteNotFound {
                route_id: route_id.to_string(),
            })?;
        evaluate_reamp_route(cfg)
    }

    pub fn evaluate_all(&self) -> Result<BTreeMap<String, ReampRouteReport>, ReampError> {
        let mut reports = BTreeMap::new();
        for (id, cfg) in &self.routes {
            reports.insert(id.clone(), evaluate_reamp_route(cfg)?);
        }
        Ok(reports)
    }

    pub fn plan_safe_return_gain_db(&self, route_id: &str) -> Result<f64, ReampError> {
        let cfg = self
            .routes
            .get(route_id)
            .ok_or_else(|| ReampError::RouteNotFound {
                route_id: route_id.to_string(),
            })?;
        let desired = -cfg.return_headroom_target_db - cfg.estimated_return_peak_dbfs;
        Ok(desired.clamp(MIN_RETURN_GAIN_DB, MAX_RETURN_GAIN_DB))
    }

    pub fn compute_di_phase_alignment_samples(&self, route_id: &str) -> Result<u32, ReampError> {
        let report = self.evaluate_route(route_id)?;
        Ok(report.total_alignment_samples)
    }
}

#[cfg(test)]
mod tests;
