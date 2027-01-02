use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const NOMINAL_IMPEDANCE_OHM: f64 = 75.0;
const HIGH_Z_IMPEDANCE_OHM: f64 = 10_000.0;
const COAX_DELAY_NS_PER_METER: f64 = 5.05;
const MAX_IMPEDANCE_TOLERANCE_OHM: f64 = 5.0;
const DEFAULT_MAX_CABLE_LENGTH_M: f64 = 30.0;
const DEFAULT_JITTER_WARNING_PS: f64 = 500.0;
const DEFAULT_JITTER_ERROR_PS: f64 = 1_000.0;
const DEFAULT_CABLE_JITTER_PS_PER_METER: f64 = 4.5;
const REFLECTION_JITTER_SCALE_PS: f64 = 650.0;
const MAX_ALLOWED_VSWR: f64 = 1.25;
const SUPERCLOCK_MULTIPLIER: u32 = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClockTopologyKind {
    StarDistributor,
    DaisyChain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClockNodeRole {
    Master,
    Distributor,
    Follower,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TerminationState {
    HighZ,
    Internal75Ohm,
    External75OhmStub,
    Double75Ohm,
}

impl TerminationState {
    pub fn effective_impedance_ohm(self) -> f64 {
        match self {
            Self::HighZ => HIGH_Z_IMPEDANCE_OHM,
            Self::Internal75Ohm | Self::External75OhmStub => NOMINAL_IMPEDANCE_OHM,
            Self::Double75Ohm => NOMINAL_IMPEDANCE_OHM * 0.5,
        }
    }

    pub fn is_terminated(self) -> bool {
        !matches!(self, Self::HighZ)
    }

    pub fn is_double_terminated(self) -> bool {
        matches!(self, Self::Double75Ohm)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SampleRateFamily {
    Family44k1,
    Family48k,
}

impl SampleRateFamily {
    pub fn base_rate_hz(self) -> u32 {
        match self {
            Self::Family44k1 => 44_100,
            Self::Family48k => 48_000,
        }
    }

    pub fn from_sample_rate_hz(rate_hz: u32) -> Option<(Self, u32)> {
        match rate_hz {
            44_100 => Some((Self::Family44k1, 1)),
            88_200 => Some((Self::Family44k1, 2)),
            176_400 => Some((Self::Family44k1, 4)),
            352_800 => Some((Self::Family44k1, 8)),
            48_000 => Some((Self::Family48k, 1)),
            96_000 => Some((Self::Family48k, 2)),
            192_000 => Some((Self::Family48k, 4)),
            384_000 => Some((Self::Family48k, 8)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WordClockMode {
    WordClock1x,
    BaseRate,
    Superclock256x,
}

impl WordClockMode {
    pub fn wire_frequency_hz(self, target_rate_hz: u32) -> Result<u32, WordClockError> {
        let (family, _factor) = SampleRateFamily::from_sample_rate_hz(target_rate_hz).ok_or(
            WordClockError::UnsupportedSampleRate {
                rate_hz: target_rate_hz,
            },
        )?;
        match self {
            Self::WordClock1x => Ok(target_rate_hz),
            Self::BaseRate => Ok(family.base_rate_hz()),
            Self::Superclock256x => family
                .base_rate_hz()
                .checked_mul(SUPERCLOCK_MULTIPLIER)
                .ok_or(WordClockError::FrequencyOverflow {
                    rate_hz: target_rate_hz,
                }),
        }
    }

    pub fn ratio_to_sample_rate(self, target_rate_hz: u32) -> Result<(u32, u32), WordClockError> {
        let (family, factor) = SampleRateFamily::from_sample_rate_hz(target_rate_hz).ok_or(
            WordClockError::UnsupportedSampleRate {
                rate_hz: target_rate_hz,
            },
        )?;
        let _ = family;
        match self {
            Self::WordClock1x => Ok((1, 1)),
            Self::BaseRate => Ok((1, factor)),
            Self::Superclock256x => Ok((SUPERCLOCK_MULTIPLIER, factor)),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockDeviceSpec {
    pub id: String,
    pub label: String,
    pub role: ClockNodeRole,
    pub termination: TerminationState,
    pub input_mode: WordClockMode,
    pub output_mode: WordClockMode,
    pub target_rate_hz: u32,
    pub intrinsic_jitter_ps: f64,
    pub pll_lock_range_ppm: f64,
    pub accepts_base_rate_sync: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockLinkSpec {
    pub from_id: String,
    pub to_id: String,
    pub cable_length_m: f64,
    pub cable_impedance_ohm: f64,
    pub mode: WordClockMode,
}

#[derive(Debug, Clone, PartialEq)]
pub struct JitterBudgetConfig {
    pub warning_rms_ps: f64,
    pub error_rms_ps: f64,
    pub cable_jitter_ps_per_m: f64,
    pub max_cable_length_m: f64,
    pub max_vswr: f64,
    pub impedance_tolerance_ohm: f64,
}

impl Default for JitterBudgetConfig {
    fn default() -> Self {
        Self {
            warning_rms_ps: DEFAULT_JITTER_WARNING_PS,
            error_rms_ps: DEFAULT_JITTER_ERROR_PS,
            cable_jitter_ps_per_m: DEFAULT_CABLE_JITTER_PS_PER_METER,
            max_cable_length_m: DEFAULT_MAX_CABLE_LENGTH_M,
            max_vswr: MAX_ALLOWED_VSWR,
            impedance_tolerance_ohm: MAX_IMPEDANCE_TOLERANCE_OHM,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockTopologySpec {
    pub topology_kind: ClockTopologyKind,
    pub target_sample_rate_hz: u32,
    pub devices: Vec<ClockDeviceSpec>,
    pub links: Vec<ClockLinkSpec>,
    pub budget: JitterBudgetConfig,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticSeverity {
    Warning,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticCode {
    MissingMaster,
    MultipleMasters,
    ClockLoopDetected,
    MissingTermination,
    DoubleTermination,
    IntermediateTermination,
    CableImpedanceMismatch,
    VswrExceeded,
    CableTooLong,
    ClockModeMismatch,
    ClockFamilyMismatch,
    UnsupportedBaseRateSync,
    OrphanDevice,
    MultipleClockInputs,
    JitterWarning,
    JitterBudgetExceeded,
    StarBranchTopologyViolation,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockDiagnostic {
    pub severity: DiagnosticSeverity,
    pub code: DiagnosticCode,
    pub device_ids: Vec<String>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinkSignalReport {
    pub from_id: String,
    pub to_id: String,
    pub wire_frequency_hz: u32,
    pub load_impedance_ohm: f64,
    pub reflection_coeff: f64,
    pub vswr: f64,
    pub propagation_delay_ns: f64,
    pub added_jitter_ps: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockValidationReport {
    pub is_valid: bool,
    pub master_id: Option<String>,
    pub target_sample_rate_hz: u32,
    pub total_rms_jitter_ps: f64,
    pub max_propagation_delay_ns: f64,
    pub detected_cycles: Vec<Vec<String>>,
    pub link_reports: Vec<LinkSignalReport>,
    pub diagnostics: Vec<ClockDiagnostic>,
}

impl ClockValidationReport {
    pub fn error_count(&self) -> usize {
        self.diagnostics
            .iter()
            .filter(|d| d.severity == DiagnosticSeverity::Error)
            .count()
    }

    pub fn warning_count(&self) -> usize {
        self.diagnostics
            .iter()
            .filter(|d| d.severity == DiagnosticSeverity::Warning)
            .count()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum WordClockError {
    UnsupportedSampleRate { rate_hz: u32 },
    FrequencyOverflow { rate_hz: u32 },
    EmptyDeviceList,
    EmptyDeviceId,
    DuplicateDeviceId { id: String },
    UnknownDeviceReference { id: String },
    InvalidNumericValue { field: String },
    InvalidBudgetConfig { reason: String },
}

impl fmt::Display for WordClockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSampleRate { rate_hz } => {
                write!(f, "不支持的字时钟目标采样率：{} Hz", rate_hz)
            }
            Self::FrequencyOverflow { rate_hz } => {
                write!(f, "计算 256x Superclock 频率时发生整数溢出：{} Hz", rate_hz)
            }
            Self::EmptyDeviceList => write!(f, "字时钟拓扑设备列表不能为空"),
            Self::EmptyDeviceId => write!(f, "字时钟设备标识不能为空"),
            Self::DuplicateDeviceId { id } => {
                write!(f, "检测到重复的字时钟设备标识：{}", id)
            }
            Self::UnknownDeviceReference { id } => {
                write!(f, "连线引用了不存在的字时钟设备标识：{}", id)
            }
            Self::InvalidNumericValue { field } => {
                write!(f, "字段数值非法或超出有效范围：{}", field)
            }
            Self::InvalidBudgetConfig { reason } => {
                write!(f, "抖动预算配置非法：{}", reason)
            }
        }
    }
}

impl std::error::Error for WordClockError {}

pub fn calculate_reflection_coeff(load_ohm: f64, cable_ohm: f64) -> f64 {
    let denom = load_ohm + cable_ohm;
    if denom <= 0.0 || !denom.is_finite() {
        return 1.0;
    }
    (load_ohm - cable_ohm) / denom
}

pub fn calculate_vswr(reflection_coeff: f64) -> f64 {
    let abs_gamma = reflection_coeff.abs();
    if abs_gamma >= 0.999_999 {
        return f64::INFINITY;
    }
    (1.0 + abs_gamma) / (1.0 - abs_gamma)
}

pub fn validate_clock_topology(
    spec: &ClockTopologySpec,
) -> Result<ClockValidationReport, WordClockError> {
    let (target_family, target_factor) = SampleRateFamily::from_sample_rate_hz(
        spec.target_sample_rate_hz,
    )
    .ok_or(WordClockError::UnsupportedSampleRate {
        rate_hz: spec.target_sample_rate_hz,
    })?;

    if spec.devices.is_empty() {
        return Err(WordClockError::EmptyDeviceList);
    }

    validate_budget_config(&spec.budget)?;

    let mut device_map: BTreeMap<String, &ClockDeviceSpec> = BTreeMap::new();
    let mut masters: Vec<String> = Vec::new();

    for device in &spec.devices {
        if device.id.trim().is_empty() {
            return Err(WordClockError::EmptyDeviceId);
        }
        if !device.intrinsic_jitter_ps.is_finite() || device.intrinsic_jitter_ps < 0.0 {
            return Err(WordClockError::InvalidNumericValue {
                field: format!("设备 {} 的 intrinsic_jitter_ps", device.id),
            });
        }
        if !device.pll_lock_range_ppm.is_finite() || device.pll_lock_range_ppm <= 0.0 {
            return Err(WordClockError::InvalidNumericValue {
                field: format!("设备 {} 的 pll_lock_range_ppm", device.id),
            });
        }
        if device_map.contains_key(&device.id) {
            return Err(WordClockError::DuplicateDeviceId {
                id: device.id.clone(),
            });
        }
        if device.role == ClockNodeRole::Master {
            masters.push(device.id.clone());
        }
        device_map.insert(device.id.clone(), device);
    }

    let mut outgoing: BTreeMap<String, Vec<&ClockLinkSpec>> = BTreeMap::new();
    let mut incoming: BTreeMap<String, Vec<&ClockLinkSpec>> = BTreeMap::new();

    for id in device_map.keys() {
        outgoing.insert(id.clone(), Vec::new());
        incoming.insert(id.clone(), Vec::new());
    }

    for link in &spec.links {
        if !device_map.contains_key(&link.from_id) {
            return Err(WordClockError::UnknownDeviceReference {
                id: link.from_id.clone(),
            });
        }
        if !device_map.contains_key(&link.to_id) {
            return Err(WordClockError::UnknownDeviceReference {
                id: link.to_id.clone(),
            });
        }
        if !link.cable_length_m.is_finite() || link.cable_length_m <= 0.0 {
            return Err(WordClockError::InvalidNumericValue {
                field: format!("连线 {} -> {} 的 cable_length_m", link.from_id, link.to_id),
            });
        }
        if !link.cable_impedance_ohm.is_finite() || link.cable_impedance_ohm <= 0.0 {
            return Err(WordClockError::InvalidNumericValue {
                field: format!(
                    "连线 {} -> {} 的 cable_impedance_ohm",
                    link.from_id, link.to_id
                ),
            });
        }
        if let Some(list) = outgoing.get_mut(&link.from_id) {
            list.push(link);
        }
        if let Some(list) = incoming.get_mut(&link.to_id) {
            list.push(link);
        }
    }

    let mut diagnostics: Vec<ClockDiagnostic> = Vec::new();
    let master_id = match masters.len() {
        0 => {
            diagnostics.push(ClockDiagnostic {
                severity: DiagnosticSeverity::Error,
                code: DiagnosticCode::MissingMaster,
                device_ids: Vec::new(),
                message: String::from("拓扑中缺少字时钟主节点（Master），无法建立锁相基准"),
            });
            None
        }
        1 => Some(masters[0].clone()),
        _ => {
            diagnostics.push(ClockDiagnostic {
                severity: DiagnosticSeverity::Error,
                code: DiagnosticCode::MultipleMasters,
                device_ids: masters.clone(),
                message: format!(
                    "拓扑中存在多个字时钟主节点（{}），同一时钟域必须唯一主控",
                    masters.join("、")
                ),
            });
            Some(masters[0].clone())
        }
    };

    for (id, in_links) in &incoming {
        if in_links.len() > 1 {
            diagnostics.push(ClockDiagnostic {
                severity: DiagnosticSeverity::Error,
                code: DiagnosticCode::MultipleClockInputs,
                device_ids: vec![id.clone()],
                message: format!(
                    "设备 {} 存在 {} 条入向字时钟连接，禁止多源同时锁相",
                    id,
                    in_links.len()
                ),
            });
        }
    }

    let detected_cycles = detect_clock_cycles(&device_map, &outgoing);
    for cycle in &detected_cycles {
        diagnostics.push(ClockDiagnostic {
            severity: DiagnosticSeverity::Error,
            code: DiagnosticCode::ClockLoopDetected,
            device_ids: cycle.clone(),
            message: format!(
                "检测到字时钟环路（Clock Loop）：{}，会导致锁相环发散与爆音",
                cycle.join(" -> ")
            ),
        });
    }

    check_device_rates_and_modes(
        &device_map,
        target_family,
        target_factor,
        spec.target_sample_rate_hz,
        &mut diagnostics,
    );

    check_topology_termination(
        spec.topology_kind,
        &device_map,
        &outgoing,
        &incoming,
        &mut diagnostics,
    );

    let mut link_reports: Vec<LinkSignalReport> = Vec::with_capacity(spec.links.len());
    let mut jitter_variance_sum = 0.0;

    for device in &spec.devices {
        jitter_variance_sum += device.intrinsic_jitter_ps * device.intrinsic_jitter_ps;
    }

    for link in &spec.links {
        let (Some(src), Some(dst)) = (device_map.get(&link.from_id), device_map.get(&link.to_id))
        else {
            continue;
        };

        if src.output_mode != link.mode || dst.input_mode != link.mode {
            diagnostics.push(ClockDiagnostic {
                severity: DiagnosticSeverity::Error,
                code: DiagnosticCode::ClockModeMismatch,
                device_ids: vec![src.id.clone(), dst.id.clone()],
                message: format!(
                    "连线 {} -> {} 时钟模式不匹配：发送端输出 {:?}，连线 {:?}，接收端输入 {:?}",
                    src.id, dst.id, src.output_mode, link.mode, dst.input_mode
                ),
            });
        }

        if link.mode == WordClockMode::BaseRate && target_factor > 1 && !dst.accepts_base_rate_sync
        {
            diagnostics.push(ClockDiagnostic {
                severity: DiagnosticSeverity::Error,
                code: DiagnosticCode::UnsupportedBaseRateSync,
                device_ids: vec![src.id.clone(), dst.id.clone()],
                message: format!(
                    "设备 {} 在 {} Hz（{}x 倍率）下不支持 Base-Rate 字时钟同步",
                    dst.id, spec.target_sample_rate_hz, target_factor
                ),
            });
        }

        let wire_frequency_hz = link.mode.wire_frequency_hz(spec.target_sample_rate_hz)?;
        let load_impedance_ohm = dst.termination.effective_impedance_ohm();
        let reflection_coeff =
            calculate_reflection_coeff(load_impedance_ohm, link.cable_impedance_ohm);
        let vswr = calculate_vswr(reflection_coeff);
        let propagation_delay_ns = link.cable_length_m * COAX_DELAY_NS_PER_METER;

        if (link.cable_impedance_ohm - NOMINAL_IMPEDANCE_OHM).abs()
            > spec.budget.impedance_tolerance_ohm
        {
            diagnostics.push(ClockDiagnostic {
                severity: DiagnosticSeverity::Warning,
                code: DiagnosticCode::CableImpedanceMismatch,
                device_ids: vec![src.id.clone(), dst.id.clone()],
                message: format!(
                    "连线 {} -> {} 同轴电缆特征阻抗为 {:.1}Ω，偏离 75Ω 标准超过 {:.1}Ω",
                    src.id, dst.id, link.cable_impedance_ohm, spec.budget.impedance_tolerance_ohm
                ),
            });
        }

        if link.cable_length_m > spec.budget.max_cable_length_m {
            diagnostics.push(ClockDiagnostic {
                severity: DiagnosticSeverity::Warning,
                code: DiagnosticCode::CableTooLong,
                device_ids: vec![src.id.clone(), dst.id.clone()],
                message: format!(
                    "连线 {} -> {} 线长 {:.1}m 超过建议上限 {:.1}m，上升沿衰减风险升高",
                    src.id, dst.id, link.cable_length_m, spec.budget.max_cable_length_m
                ),
            });
        }

        let effective_reflection = if matches!(spec.topology_kind, ClockTopologyKind::DaisyChain)
            && outgoing.get(&dst.id).is_some_and(|outs| !outs.is_empty())
            && dst.termination == TerminationState::HighZ
        {
            ((link.cable_impedance_ohm - NOMINAL_IMPEDANCE_OHM) / NOMINAL_IMPEDANCE_OHM).abs()
        } else {
            reflection_coeff.abs()
        };

        if vswr > spec.budget.max_vswr
            && !(matches!(spec.topology_kind, ClockTopologyKind::DaisyChain)
                && outgoing.get(&dst.id).is_some_and(|outs| !outs.is_empty())
                && dst.termination == TerminationState::HighZ)
        {
            diagnostics.push(ClockDiagnostic {
                severity: DiagnosticSeverity::Warning,
                code: DiagnosticCode::VswrExceeded,
                device_ids: vec![src.id.clone(), dst.id.clone()],
                message: format!(
                    "连线 {} -> {} 驻波比 VSWR={} 超出阈值 {:.2}",
                    src.id,
                    dst.id,
                    format_vswr(vswr),
                    spec.budget.max_vswr
                ),
            });
        }

        let cable_jitter_ps = link.cable_length_m * spec.budget.cable_jitter_ps_per_m;
        let reflection_jitter_ps = effective_reflection * REFLECTION_JITTER_SCALE_PS;
        let added_jitter_ps = (cable_jitter_ps * cable_jitter_ps
            + reflection_jitter_ps * reflection_jitter_ps)
            .sqrt();
        jitter_variance_sum += added_jitter_ps * added_jitter_ps;

        link_reports.push(LinkSignalReport {
            from_id: link.from_id.clone(),
            to_id: link.to_id.clone(),
            wire_frequency_hz,
            load_impedance_ohm,
            reflection_coeff,
            vswr,
            propagation_delay_ns,
            added_jitter_ps,
        });
    }

    let max_propagation_delay_ns = if let Some(root) = &master_id {
        let reachable = check_reachability(root, &device_map, &outgoing, &mut diagnostics);
        compute_max_delay(root, &reachable, &outgoing)
    } else {
        0.0
    };

    let total_rms_jitter_ps = jitter_variance_sum.sqrt();
    if total_rms_jitter_ps > spec.budget.error_rms_ps {
        diagnostics.push(ClockDiagnostic {
            severity: DiagnosticSeverity::Error,
            code: DiagnosticCode::JitterBudgetExceeded,
            device_ids: Vec::new(),
            message: format!(
                "全链路累计 RMS 抖动 {:.1} ps 超出硬上限 {:.1} ps",
                total_rms_jitter_ps, spec.budget.error_rms_ps
            ),
        });
    } else if total_rms_jitter_ps > spec.budget.warning_rms_ps {
        diagnostics.push(ClockDiagnostic {
            severity: DiagnosticSeverity::Warning,
            code: DiagnosticCode::JitterWarning,
            device_ids: Vec::new(),
            message: format!(
                "全链路累计 RMS 抖动 {:.1} ps 超出告警阈值 {:.1} ps",
                total_rms_jitter_ps, spec.budget.warning_rms_ps
            ),
        });
    }

    let is_valid = !diagnostics
        .iter()
        .any(|d| d.severity == DiagnosticSeverity::Error);

    Ok(ClockValidationReport {
        is_valid,
        master_id,
        target_sample_rate_hz: spec.target_sample_rate_hz,
        total_rms_jitter_ps,
        max_propagation_delay_ns,
        detected_cycles,
        link_reports,
        diagnostics,
    })
}

fn validate_budget_config(budget: &JitterBudgetConfig) -> Result<(), WordClockError> {
    if !budget.warning_rms_ps.is_finite() || budget.warning_rms_ps <= 0.0 {
        return Err(WordClockError::InvalidBudgetConfig {
            reason: String::from("告警阈值必须为有限正数"),
        });
    }
    if !budget.error_rms_ps.is_finite() || budget.error_rms_ps < budget.warning_rms_ps {
        return Err(WordClockError::InvalidBudgetConfig {
            reason: String::from("硬上限必须为有限数且不小于告警阈值"),
        });
    }
    if !budget.cable_jitter_ps_per_m.is_finite() || budget.cable_jitter_ps_per_m < 0.0 {
        return Err(WordClockError::InvalidBudgetConfig {
            reason: String::from("单位线长抖动系数不能为负数"),
        });
    }
    if !budget.max_cable_length_m.is_finite() || budget.max_cable_length_m <= 0.0 {
        return Err(WordClockError::InvalidBudgetConfig {
            reason: String::from("最大允许线长必须为正数"),
        });
    }
    if !budget.max_vswr.is_finite() || budget.max_vswr < 1.0 {
        return Err(WordClockError::InvalidBudgetConfig {
            reason: String::from("驻波比上限必须大于等于 1.0"),
        });
    }
    if !budget.impedance_tolerance_ohm.is_finite() || budget.impedance_tolerance_ohm < 0.0 {
        return Err(WordClockError::InvalidBudgetConfig {
            reason: String::from("阻抗容差不能为负数"),
        });
    }
    Ok(())
}

fn format_vswr(vswr: f64) -> String {
    if vswr.is_finite() {
        format!("{:.2}", vswr)
    } else {
        String::from("无穷大")
    }
}

fn check_device_rates_and_modes(
    device_map: &BTreeMap<String, &ClockDeviceSpec>,
    target_family: SampleRateFamily,
    target_factor: u32,
    target_sample_rate_hz: u32,
    diagnostics: &mut Vec<ClockDiagnostic>,
) {
    for device in device_map.values() {
        match SampleRateFamily::from_sample_rate_hz(device.target_rate_hz) {
            None => {
                diagnostics.push(ClockDiagnostic {
                    severity: DiagnosticSeverity::Error,
                    code: DiagnosticCode::ClockFamilyMismatch,
                    device_ids: vec![device.id.clone()],
                    message: format!(
                        "设备 {} 目标采样率 {} Hz 不属于标准 44.1/48kHz 时钟族",
                        device.id, device.target_rate_hz
                    ),
                });
            }
            Some((family, dev_factor)) => {
                if family != target_family {
                    diagnostics.push(ClockDiagnostic {
                        severity: DiagnosticSeverity::Error,
                        code: DiagnosticCode::ClockFamilyMismatch,
                        device_ids: vec![device.id.clone()],
                        message: format!(
                            "设备 {} 采样率 {} Hz 与系统时钟域 {} Hz 分属不同倍频族（44.1kHz vs 48kHz）",
                            device.id, device.target_rate_hz, target_sample_rate_hz
                        ),
                    });
                } else if dev_factor != target_factor
                    && device.input_mode == WordClockMode::WordClock1x
                {
                    diagnostics.push(ClockDiagnostic {
                        severity: DiagnosticSeverity::Warning,
                        code: DiagnosticCode::ClockModeMismatch,
                        device_ids: vec![device.id.clone()],
                        message: format!(
                            "设备 {} 处于 1x 字时钟模式但目标采样率（{} Hz）与主时钟（{} Hz）倍频不一致",
                            device.id, device.target_rate_hz, target_sample_rate_hz
                        ),
                    });
                }
            }
        }
    }
}

fn check_topology_termination(
    topology_kind: ClockTopologyKind,
    device_map: &BTreeMap<String, &ClockDeviceSpec>,
    outgoing: &BTreeMap<String, Vec<&ClockLinkSpec>>,
    incoming: &BTreeMap<String, Vec<&ClockLinkSpec>>,
    diagnostics: &mut Vec<ClockDiagnostic>,
) {
    for (id, device) in device_map {
        let out_count = outgoing.get(id).map_or(0, Vec::len);
        let in_count = incoming.get(id).map_or(0, Vec::len);

        if device.role == ClockNodeRole::Master && in_count == 0 {
            continue;
        }

        match topology_kind {
            ClockTopologyKind::StarDistributor => {
                if device.role == ClockNodeRole::Follower && out_count > 0 {
                    diagnostics.push(ClockDiagnostic {
                        severity: DiagnosticSeverity::Warning,
                        code: DiagnosticCode::StarBranchTopologyViolation,
                        device_ids: vec![id.clone()],
                        message: format!(
                            "星型分配拓扑下从设备 {} 不应继续向下级联 {} 条分支",
                            id, out_count
                        ),
                    });
                }

                if in_count > 0 && device.termination.is_double_terminated() {
                    diagnostics.push(ClockDiagnostic {
                        severity: DiagnosticSeverity::Error,
                        code: DiagnosticCode::DoubleTermination,
                        device_ids: vec![id.clone()],
                        message: format!(
                            "设备 {} 存在双 75Ω 终端并联（等效阻抗 37.5Ω），会导致时钟幅值减半与失锁",
                            id
                        ),
                    });
                } else if in_count > 0 && !device.termination.is_terminated() {
                    diagnostics.push(ClockDiagnostic {
                        severity: DiagnosticSeverity::Error,
                        code: DiagnosticCode::MissingTermination,
                        device_ids: vec![id.clone()],
                        message: format!(
                            "星型分配分支接收端 {} 缺少 75Ω 终端电阻（当前 High-Z），会引发信号反射",
                            id
                        ),
                    });
                }
            }
            ClockTopologyKind::DaisyChain => {
                if in_count > 0 && device.termination.is_double_terminated() {
                    diagnostics.push(ClockDiagnostic {
                        severity: DiagnosticSeverity::Error,
                        code: DiagnosticCode::DoubleTermination,
                        device_ids: vec![id.clone()],
                        message: format!(
                            "菊花链设备 {} 存在双 75Ω 终端并联（等效阻抗 37.5Ω），信号将严重衰减",
                            id
                        ),
                    });
                } else if out_count > 0 && in_count > 0 && device.termination.is_terminated() {
                    diagnostics.push(ClockDiagnostic {
                        severity: DiagnosticSeverity::Error,
                        code: DiagnosticCode::IntermediateTermination,
                        device_ids: vec![id.clone()],
                        message: format!(
                            "菊花链中间直通节点 {} 错误启用了 75Ω 终端（应设为 High-Z），形成多余终端负载",
                            id
                        ),
                    });
                } else if out_count == 0 && in_count > 0 && !device.termination.is_terminated() {
                    diagnostics.push(ClockDiagnostic {
                        severity: DiagnosticSeverity::Error,
                        code: DiagnosticCode::MissingTermination,
                        device_ids: vec![id.clone()],
                        message: format!(
                            "菊花链末端设备 {} 缺少 75Ω 终端电阻（当前 High-Z），将引发全链驻波反射",
                            id
                        ),
                    });
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VisitState {
    Unvisited,
    Visiting,
    Visited,
}

fn detect_clock_cycles(
    device_map: &BTreeMap<String, &ClockDeviceSpec>,
    outgoing: &BTreeMap<String, Vec<&ClockLinkSpec>>,
) -> Vec<Vec<String>> {
    let mut state: BTreeMap<String, VisitState> = device_map
        .keys()
        .map(|k| (k.clone(), VisitState::Unvisited))
        .collect();
    let mut stack: Vec<String> = Vec::new();
    let mut cycles: Vec<Vec<String>> = Vec::new();
    let mut seen_signatures: BTreeSet<String> = BTreeSet::new();

    for start in device_map.keys() {
        if state.get(start).copied() == Some(VisitState::Unvisited) {
            dfs_cycles(
                start,
                outgoing,
                &mut state,
                &mut stack,
                &mut cycles,
                &mut seen_signatures,
            );
        }
    }

    cycles
}

fn dfs_cycles(
    node: &str,
    outgoing: &BTreeMap<String, Vec<&ClockLinkSpec>>,
    state: &mut BTreeMap<String, VisitState>,
    stack: &mut Vec<String>,
    cycles: &mut Vec<Vec<String>>,
    seen_signatures: &mut BTreeSet<String>,
) {
    state.insert(node.to_string(), VisitState::Visiting);
    stack.push(node.to_string());

    if let Some(links) = outgoing.get(node) {
        for link in links {
            let next = link.to_id.as_str();
            match state.get(next).copied() {
                Some(VisitState::Unvisited) => {
                    dfs_cycles(next, outgoing, state, stack, cycles, seen_signatures);
                }
                Some(VisitState::Visiting) => {
                    if let Some(pos) = stack.iter().position(|id| id == next) {
                        let mut cycle: Vec<String> = stack[pos..].to_vec();
                        cycle.push(next.to_string());
                        let sig = cycle.join("->");
                        if seen_signatures.insert(sig) {
                            cycles.push(cycle);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    stack.pop();
    state.insert(node.to_string(), VisitState::Visited);
}

fn check_reachability(
    root: &str,
    device_map: &BTreeMap<String, &ClockDeviceSpec>,
    outgoing: &BTreeMap<String, Vec<&ClockLinkSpec>>,
    diagnostics: &mut Vec<ClockDiagnostic>,
) -> BTreeSet<String> {
    let mut visited: BTreeSet<String> = BTreeSet::new();
    let mut queue: Vec<String> = vec![root.to_string()];
    visited.insert(root.to_string());

    while let Some(curr) = queue.pop() {
        if let Some(links) = outgoing.get(&curr) {
            for link in links {
                if visited.insert(link.to_id.clone()) {
                    queue.push(link.to_id.clone());
                }
            }
        }
    }

    for id in device_map.keys() {
        if !visited.contains(id) {
            diagnostics.push(ClockDiagnostic {
                severity: DiagnosticSeverity::Warning,
                code: DiagnosticCode::OrphanDevice,
                device_ids: vec![id.clone()],
                message: format!(
                    "设备 {} 未连接到主字时钟 {} 的分配路径，处于孤立状态",
                    id, root
                ),
            });
        }
    }

    visited
}

fn compute_max_delay(
    root: &str,
    reachable: &BTreeSet<String>,
    outgoing: &BTreeMap<String, Vec<&ClockLinkSpec>>,
) -> f64 {
    let mut best: BTreeMap<String, f64> = BTreeMap::new();
    let mut visiting: BTreeSet<String> = BTreeSet::new();
    best.insert(root.to_string(), 0.0);

    fn walk(
        node: &str,
        current_delay: f64,
        reachable: &BTreeSet<String>,
        outgoing: &BTreeMap<String, Vec<&ClockLinkSpec>>,
        best: &mut BTreeMap<String, f64>,
        visiting: &mut BTreeSet<String>,
    ) {
        if !visiting.insert(node.to_string()) {
            return;
        }
        if let Some(links) = outgoing.get(node) {
            for link in links {
                if !reachable.contains(&link.to_id) {
                    continue;
                }
                let next_delay = current_delay + link.cable_length_m * COAX_DELAY_NS_PER_METER;
                let existing = best.get(&link.to_id).copied().unwrap_or(0.0);
                if next_delay > existing {
                    best.insert(link.to_id.clone(), next_delay);
                }
                if !visiting.contains(&link.to_id) {
                    walk(&link.to_id, next_delay, reachable, outgoing, best, visiting);
                }
            }
        }
        visiting.remove(node);
    }

    walk(root, 0.0, reachable, outgoing, &mut best, &mut visiting);

    best.values().copied().fold(0.0_f64, f64::max)
}

#[cfg(test)]
mod tests;
