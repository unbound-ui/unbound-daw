use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

fn format_milli(value: i32) -> String {
    let sign = if value < 0 { "-" } else { "" };
    let abs = value.unsigned_abs();
    let whole = abs / 1000;
    let frac = abs % 1000;
    format!("{sign}{whole}.{frac:03}")
}

fn format_milli_signed(value: i32) -> String {
    let sign = if value < 0 {
        "-"
    } else if value > 0 {
        "+"
    } else {
        ""
    };
    let abs = value.unsigned_abs();
    let whole = abs / 1000;
    let frac = abs % 1000;
    format!("{sign}{whole}.{frac:03}")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LoudnessStandard {
    EbuR128,
    AtscA85,
    ItuBs1770,
    Spotify,
    AppleMusic,
    PodcastStereo,
    PodcastMono,
    Custom,
}

impl LoudnessStandard {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EbuR128 => "EBU R128 广播标准",
            Self::AtscA85 => "ATSC A/85 北美广播标准",
            Self::ItuBs1770 => "ITU-R BS.1770 基准标准",
            Self::Spotify => "Spotify 流媒体目标",
            Self::AppleMusic => "Apple Music 流媒体目标",
            Self::PodcastStereo => "立体声播客标准",
            Self::PodcastMono => "单声道播客标准",
            Self::Custom => "自定义响度目标",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoudnessGuardError {
    EmptyProjectId,
    EmptyBusId,
    EmptyBusName,
    DuplicateBusId { bus_id: String },
    BusNotFound { bus_id: String },
    InvalidTargetLufs { value_milli_lufs: i32 },
    InvalidToleranceLu { value_milli_lu: i32 },
    InvalidMaxTruePeak { value_milli_dbtp: i32 },
    InvalidMaxLra { value_milli_lu: i32 },
    InvalidShortTermLimit { value_milli_lufs: i32 },
    InvalidMomentaryLimit { value_milli_lufs: i32 },
    InvalidSampleRate { sample_rate_hz: u32 },
    InvalidOversamplingFactor { factor: u8 },
    InvalidMeasurement { field: String, value_milli: i32 },
    InvalidPolicyCombination { reason: String },
}

impl fmt::Display for LoudnessGuardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyProjectId => write!(f, "工程标识不能为空"),
            Self::EmptyBusId => write!(f, "总线标识不能为空"),
            Self::EmptyBusName => write!(f, "总线名称不能为空"),
            Self::DuplicateBusId { bus_id } => write!(f, "总线标识已存在：{bus_id}"),
            Self::BusNotFound { bus_id } => write!(f, "未找到指定总线：{bus_id}"),
            Self::InvalidTargetLufs { value_milli_lufs } => write!(
                f,
                "目标积分响度超出有效范围 [-70.000, 0.000] LUFS：{}",
                format_milli(*value_milli_lufs)
            ),
            Self::InvalidToleranceLu { value_milli_lu } => write!(
                f,
                "响度容差超出有效范围 [0.000, 10.000] LU：{}",
                format_milli(*value_milli_lu)
            ),
            Self::InvalidMaxTruePeak { value_milli_dbtp } => write!(
                f,
                "真峰值上限超出有效范围 [-24.000, 0.000] dBTP：{}",
                format_milli(*value_milli_dbtp)
            ),
            Self::InvalidMaxLra { value_milli_lu } => write!(
                f,
                "响度范围上限超出有效范围 [1.000, 40.000] LU：{}",
                format_milli(*value_milli_lu)
            ),
            Self::InvalidShortTermLimit { value_milli_lufs } => write!(
                f,
                "短期响度上限超出有效范围 [-60.000, 0.000] LUFS：{}",
                format_milli(*value_milli_lufs)
            ),
            Self::InvalidMomentaryLimit { value_milli_lufs } => write!(
                f,
                "瞬时响度上限超出有效范围 [-60.000, 0.000] LUFS：{}",
                format_milli(*value_milli_lufs)
            ),
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率超出有效范围 [8000, 384000] Hz：{sample_rate_hz}")
            }
            Self::InvalidOversamplingFactor { factor } => {
                write!(f, "过采样倍率必须大于等于 1，当前值：{factor}")
            }
            Self::InvalidMeasurement { field, value_milli } => write!(
                f,
                "测量字段 {field} 数值无效：{}",
                format_milli(*value_milli)
            ),
            Self::InvalidPolicyCombination { reason } => {
                write!(f, "响度合规策略组合无效：{reason}")
            }
        }
    }
}

impl Error for LoudnessGuardError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoudnessTargetProfile {
    pub standard: LoudnessStandard,
    pub target_milli_lufs: i32,
    pub tolerance_milli_lu: i32,
    pub max_true_peak_milli_dbtp: i32,
    pub max_lra_milli_lu: i32,
    pub max_short_term_milli_lufs: i32,
    pub max_momentary_milli_lufs: i32,
    pub required_oversampling: u8,
    pub strict_export_gate: bool,
}

impl LoudnessTargetProfile {
    pub fn from_standard(standard: LoudnessStandard) -> Self {
        match standard {
            LoudnessStandard::EbuR128 => Self {
                standard,
                target_milli_lufs: -23_000,
                tolerance_milli_lu: 1_000,
                max_true_peak_milli_dbtp: -1_000,
                max_lra_milli_lu: 18_000,
                max_short_term_milli_lufs: -18_000,
                max_momentary_milli_lufs: -12_000,
                required_oversampling: 4,
                strict_export_gate: true,
            },
            LoudnessStandard::AtscA85 => Self {
                standard,
                target_milli_lufs: -24_000,
                tolerance_milli_lu: 2_000,
                max_true_peak_milli_dbtp: -2_000,
                max_lra_milli_lu: 20_000,
                max_short_term_milli_lufs: -18_000,
                max_momentary_milli_lufs: -12_000,
                required_oversampling: 4,
                strict_export_gate: true,
            },
            LoudnessStandard::ItuBs1770 => Self {
                standard,
                target_milli_lufs: -23_000,
                tolerance_milli_lu: 1_000,
                max_true_peak_milli_dbtp: -1_000,
                max_lra_milli_lu: 20_000,
                max_short_term_milli_lufs: -17_000,
                max_momentary_milli_lufs: -11_000,
                required_oversampling: 4,
                strict_export_gate: true,
            },
            LoudnessStandard::Spotify => Self {
                standard,
                target_milli_lufs: -14_000,
                tolerance_milli_lu: 1_000,
                max_true_peak_milli_dbtp: -1_000,
                max_lra_milli_lu: 16_000,
                max_short_term_milli_lufs: -10_000,
                max_momentary_milli_lufs: -6_000,
                required_oversampling: 4,
                strict_export_gate: true,
            },
            LoudnessStandard::AppleMusic => Self {
                standard,
                target_milli_lufs: -16_000,
                tolerance_milli_lu: 1_000,
                max_true_peak_milli_dbtp: -1_000,
                max_lra_milli_lu: 16_000,
                max_short_term_milli_lufs: -12_000,
                max_momentary_milli_lufs: -8_000,
                required_oversampling: 4,
                strict_export_gate: true,
            },
            LoudnessStandard::PodcastStereo => Self {
                standard,
                target_milli_lufs: -16_000,
                tolerance_milli_lu: 1_000,
                max_true_peak_milli_dbtp: -1_000,
                max_lra_milli_lu: 14_000,
                max_short_term_milli_lufs: -12_000,
                max_momentary_milli_lufs: -8_000,
                required_oversampling: 4,
                strict_export_gate: true,
            },
            LoudnessStandard::PodcastMono => Self {
                standard,
                target_milli_lufs: -19_000,
                tolerance_milli_lu: 1_000,
                max_true_peak_milli_dbtp: -1_000,
                max_lra_milli_lu: 14_000,
                max_short_term_milli_lufs: -15_000,
                max_momentary_milli_lufs: -11_000,
                required_oversampling: 4,
                strict_export_gate: true,
            },
            LoudnessStandard::Custom => Self {
                standard,
                target_milli_lufs: -14_000,
                tolerance_milli_lu: 1_000,
                max_true_peak_milli_dbtp: -1_000,
                max_lra_milli_lu: 18_000,
                max_short_term_milli_lufs: -10_000,
                max_momentary_milli_lufs: -6_000,
                required_oversampling: 4,
                strict_export_gate: true,
            },
        }
    }

    pub fn validate(&self) -> Result<(), LoudnessGuardError> {
        if !(-70_000..=0).contains(&self.target_milli_lufs) {
            return Err(LoudnessGuardError::InvalidTargetLufs {
                value_milli_lufs: self.target_milli_lufs,
            });
        }
        if !(0..=10_000).contains(&self.tolerance_milli_lu) {
            return Err(LoudnessGuardError::InvalidToleranceLu {
                value_milli_lu: self.tolerance_milli_lu,
            });
        }
        if !(-24_000..=0).contains(&self.max_true_peak_milli_dbtp) {
            return Err(LoudnessGuardError::InvalidMaxTruePeak {
                value_milli_dbtp: self.max_true_peak_milli_dbtp,
            });
        }
        if !(1_000..=40_000).contains(&self.max_lra_milli_lu) {
            return Err(LoudnessGuardError::InvalidMaxLra {
                value_milli_lu: self.max_lra_milli_lu,
            });
        }
        if !(-60_000..=0).contains(&self.max_short_term_milli_lufs) {
            return Err(LoudnessGuardError::InvalidShortTermLimit {
                value_milli_lufs: self.max_short_term_milli_lufs,
            });
        }
        if !(-60_000..=0).contains(&self.max_momentary_milli_lufs) {
            return Err(LoudnessGuardError::InvalidMomentaryLimit {
                value_milli_lufs: self.max_momentary_milli_lufs,
            });
        }
        if self.required_oversampling < 1 {
            return Err(LoudnessGuardError::InvalidOversamplingFactor {
                factor: self.required_oversampling,
            });
        }
        if self.max_short_term_milli_lufs < self.target_milli_lufs {
            return Err(LoudnessGuardError::InvalidPolicyCombination {
                reason: "短期响度上限不得低于目标积分响度".to_owned(),
            });
        }
        if self.max_momentary_milli_lufs < self.max_short_term_milli_lufs {
            return Err(LoudnessGuardError::InvalidPolicyCombination {
                reason: "瞬时响度上限不得低于短期响度上限".to_owned(),
            });
        }
        Ok(())
    }

    pub fn lower_bound_milli_lufs(&self) -> i32 {
        self.target_milli_lufs
            .saturating_sub(self.tolerance_milli_lu)
    }

    pub fn upper_bound_milli_lufs(&self) -> i32 {
        self.target_milli_lufs
            .saturating_add(self.tolerance_milli_lu)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BusLoudnessMeasurement {
    pub bus_id: String,
    pub bus_name: String,
    pub sample_rate_hz: u32,
    pub oversampling_factor: u8,
    pub integrated_milli_lufs: i32,
    pub short_term_max_milli_lufs: i32,
    pub momentary_max_milli_lufs: i32,
    pub true_peak_milli_dbtp: i32,
    pub lra_milli_lu: i32,
    pub is_master: bool,
    pub is_muted: bool,
}

impl BusLoudnessMeasurement {
    pub fn validate(&self) -> Result<(), LoudnessGuardError> {
        if self.bus_id.trim().is_empty() {
            return Err(LoudnessGuardError::EmptyBusId);
        }
        if self.bus_name.trim().is_empty() {
            return Err(LoudnessGuardError::EmptyBusName);
        }
        if !(8_000..=384_000).contains(&self.sample_rate_hz) {
            return Err(LoudnessGuardError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.oversampling_factor < 1 {
            return Err(LoudnessGuardError::InvalidOversamplingFactor {
                factor: self.oversampling_factor,
            });
        }
        if !(-120_000..=12_000).contains(&self.integrated_milli_lufs) {
            return Err(LoudnessGuardError::InvalidMeasurement {
                field: "积分响度".to_owned(),
                value_milli: self.integrated_milli_lufs,
            });
        }
        if !(-120_000..=18_000).contains(&self.short_term_max_milli_lufs) {
            return Err(LoudnessGuardError::InvalidMeasurement {
                field: "短期最大响度".to_owned(),
                value_milli: self.short_term_max_milli_lufs,
            });
        }
        if !(-120_000..=24_000).contains(&self.momentary_max_milli_lufs) {
            return Err(LoudnessGuardError::InvalidMeasurement {
                field: "瞬时最大响度".to_owned(),
                value_milli: self.momentary_max_milli_lufs,
            });
        }
        if !(-120_000..=24_000).contains(&self.true_peak_milli_dbtp) {
            return Err(LoudnessGuardError::InvalidMeasurement {
                field: "真峰值".to_owned(),
                value_milli: self.true_peak_milli_dbtp,
            });
        }
        if !(0..=60_000).contains(&self.lra_milli_lu) {
            return Err(LoudnessGuardError::InvalidMeasurement {
                field: "响度范围".to_owned(),
                value_milli: self.lra_milli_lu,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ViolationSeverity {
    Info,
    Warning,
    Blocking,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ViolationCode {
    IntegratedBelowTarget,
    IntegratedAboveTarget,
    TruePeakExceeded,
    ShortTermExceeded,
    MomentaryExceeded,
    LoudnessRangeExceeded,
    InsufficientOversampling,
    MasterBusMissing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoudnessViolation {
    pub bus_id: String,
    pub code: ViolationCode,
    pub severity: ViolationSeverity,
    pub measured_milli: i32,
    pub limit_milli: i32,
    pub delta_milli: i32,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GainAdjustmentRecommendation {
    pub bus_id: String,
    pub recommended_gain_milli_db: i32,
    pub limiter_ceiling_milli_dbtp: i32,
    pub requires_true_peak_limiting: bool,
    pub summary: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ComplianceVerdict {
    Compliant,
    CompliantWithWarnings,
    Blocked,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BusEvaluationReport {
    pub bus_id: String,
    pub bus_name: String,
    pub verdict: ComplianceVerdict,
    pub violations: Vec<LoudnessViolation>,
    pub recommendation: GainAdjustmentRecommendation,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectComplianceReport {
    pub project_id: String,
    pub standard: LoudnessStandard,
    pub verdict: ComplianceVerdict,
    pub evaluated_buses: usize,
    pub skipped_muted_buses: usize,
    pub blocking_count: usize,
    pub warning_count: usize,
    pub bus_reports: BTreeMap<String, BusEvaluationReport>,
    pub exempt_buses: BTreeSet<String>,
    pub global_violations: Vec<LoudnessViolation>,
}

impl ProjectComplianceReport {
    pub fn export_allowed(&self) -> bool {
        self.verdict != ComplianceVerdict::Blocked
    }

    pub fn summary_zh(&self) -> String {
        let state = match self.verdict {
            ComplianceVerdict::Compliant => "合规通过",
            ComplianceVerdict::CompliantWithWarnings => "附带警告通过",
            ComplianceVerdict::Blocked => "阻断导出",
        };
        format!(
            "工程 {}（{}）：{}；已评估总线 {} 条，跳过静音 {} 条，阻断项 {} 条，警告项 {} 条",
            self.project_id,
            self.standard.label_zh(),
            state,
            self.evaluated_buses,
            self.skipped_muted_buses,
            self.blocking_count,
            self.warning_count
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectLoudnessGuard {
    project_id: String,
    profile: LoudnessTargetProfile,
    buses: BTreeMap<String, BusLoudnessMeasurement>,
    exempt_bus_ids: BTreeSet<String>,
}

impl ProjectLoudnessGuard {
    pub fn new(
        project_id: impl Into<String>,
        profile: LoudnessTargetProfile,
    ) -> Result<Self, LoudnessGuardError> {
        let project_id = project_id.into();
        if project_id.trim().is_empty() {
            return Err(LoudnessGuardError::EmptyProjectId);
        }
        profile.validate()?;
        Ok(Self {
            project_id,
            profile,
            buses: BTreeMap::new(),
            exempt_bus_ids: BTreeSet::new(),
        })
    }

    pub fn project_id(&self) -> &str {
        &self.project_id
    }

    pub fn profile(&self) -> &LoudnessTargetProfile {
        &self.profile
    }

    pub fn set_profile(
        &mut self,
        profile: LoudnessTargetProfile,
    ) -> Result<(), LoudnessGuardError> {
        profile.validate()?;
        self.profile = profile;
        Ok(())
    }

    pub fn record_bus(
        &mut self,
        measurement: BusLoudnessMeasurement,
    ) -> Result<(), LoudnessGuardError> {
        measurement.validate()?;
        if self.buses.contains_key(&measurement.bus_id) {
            return Err(LoudnessGuardError::DuplicateBusId {
                bus_id: measurement.bus_id,
            });
        }
        self.buses.insert(measurement.bus_id.clone(), measurement);
        Ok(())
    }

    pub fn update_bus(
        &mut self,
        measurement: BusLoudnessMeasurement,
    ) -> Result<(), LoudnessGuardError> {
        measurement.validate()?;
        if !self.buses.contains_key(&measurement.bus_id) {
            return Err(LoudnessGuardError::BusNotFound {
                bus_id: measurement.bus_id,
            });
        }
        self.buses.insert(measurement.bus_id.clone(), measurement);
        Ok(())
    }

    pub fn remove_bus(
        &mut self,
        bus_id: &str,
    ) -> Result<BusLoudnessMeasurement, LoudnessGuardError> {
        self.exempt_bus_ids.remove(bus_id);
        self.buses
            .remove(bus_id)
            .ok_or_else(|| LoudnessGuardError::BusNotFound {
                bus_id: bus_id.to_owned(),
            })
    }

    pub fn set_exempt(&mut self, bus_id: &str, exempt: bool) -> Result<(), LoudnessGuardError> {
        if !self.buses.contains_key(bus_id) {
            return Err(LoudnessGuardError::BusNotFound {
                bus_id: bus_id.to_owned(),
            });
        }
        if exempt {
            self.exempt_bus_ids.insert(bus_id.to_owned());
        } else {
            self.exempt_bus_ids.remove(bus_id);
        }
        Ok(())
    }

    pub fn bus_count(&self) -> usize {
        self.buses.len()
    }

    pub fn evaluate_bus(&self, bus_id: &str) -> Result<BusEvaluationReport, LoudnessGuardError> {
        let measurement =
            self.buses
                .get(bus_id)
                .ok_or_else(|| LoudnessGuardError::BusNotFound {
                    bus_id: bus_id.to_owned(),
                })?;
        Ok(self.evaluate_measurement(measurement))
    }

    fn evaluate_measurement(&self, bus: &BusLoudnessMeasurement) -> BusEvaluationReport {
        let is_exempt = self.exempt_bus_ids.contains(&bus.bus_id);
        let mut violations = Vec::new();
        let lower = self.profile.lower_bound_milli_lufs();
        let upper = self.profile.upper_bound_milli_lufs();

        let loud_severity = if is_exempt {
            ViolationSeverity::Info
        } else if self.profile.strict_export_gate && bus.is_master {
            ViolationSeverity::Blocking
        } else {
            ViolationSeverity::Warning
        };

        if bus.integrated_milli_lufs < lower {
            let delta = bus.integrated_milli_lufs.saturating_sub(lower);
            violations.push(LoudnessViolation {
                bus_id: bus.bus_id.clone(),
                code: ViolationCode::IntegratedBelowTarget,
                severity: loud_severity,
                measured_milli: bus.integrated_milli_lufs,
                limit_milli: lower,
                delta_milli: delta,
                message: format!(
                    "总线 {} 积分响度 {} LUFS 低于下限 {} LUFS（偏差 {} LU）",
                    bus.bus_name,
                    format_milli(bus.integrated_milli_lufs),
                    format_milli(lower),
                    format_milli_signed(delta)
                ),
            });
        } else if bus.integrated_milli_lufs > upper {
            let delta = bus.integrated_milli_lufs.saturating_sub(upper);
            violations.push(LoudnessViolation {
                bus_id: bus.bus_id.clone(),
                code: ViolationCode::IntegratedAboveTarget,
                severity: loud_severity,
                measured_milli: bus.integrated_milli_lufs,
                limit_milli: upper,
                delta_milli: delta,
                message: format!(
                    "总线 {} 积分响度 {} LUFS 高于上限 {} LUFS（偏差 {} LU）",
                    bus.bus_name,
                    format_milli(bus.integrated_milli_lufs),
                    format_milli(upper),
                    format_milli_signed(delta)
                ),
            });
        }

        if bus.true_peak_milli_dbtp > self.profile.max_true_peak_milli_dbtp {
            let delta = bus
                .true_peak_milli_dbtp
                .saturating_sub(self.profile.max_true_peak_milli_dbtp);
            let peak_severity = if is_exempt {
                ViolationSeverity::Info
            } else {
                ViolationSeverity::Blocking
            };
            violations.push(LoudnessViolation {
                bus_id: bus.bus_id.clone(),
                code: ViolationCode::TruePeakExceeded,
                severity: peak_severity,
                measured_milli: bus.true_peak_milli_dbtp,
                limit_milli: self.profile.max_true_peak_milli_dbtp,
                delta_milli: delta,
                message: format!(
                    "总线 {} 真峰值 {} dBTP 超过上限 {} dBTP（超出 {} dB）",
                    bus.bus_name,
                    format_milli(bus.true_peak_milli_dbtp),
                    format_milli(self.profile.max_true_peak_milli_dbtp),
                    format_milli_signed(delta)
                ),
            });
        }

        if bus.short_term_max_milli_lufs > self.profile.max_short_term_milli_lufs {
            let delta = bus
                .short_term_max_milli_lufs
                .saturating_sub(self.profile.max_short_term_milli_lufs);
            violations.push(LoudnessViolation {
                bus_id: bus.bus_id.clone(),
                code: ViolationCode::ShortTermExceeded,
                severity: if is_exempt {
                    ViolationSeverity::Info
                } else {
                    ViolationSeverity::Warning
                },
                measured_milli: bus.short_term_max_milli_lufs,
                limit_milli: self.profile.max_short_term_milli_lufs,
                delta_milli: delta,
                message: format!(
                    "总线 {} 短期最大响度 {} LUFS 超过建议上限 {} LUFS（超出 {} LU）",
                    bus.bus_name,
                    format_milli(bus.short_term_max_milli_lufs),
                    format_milli(self.profile.max_short_term_milli_lufs),
                    format_milli_signed(delta)
                ),
            });
        }

        if bus.momentary_max_milli_lufs > self.profile.max_momentary_milli_lufs {
            let delta = bus
                .momentary_max_milli_lufs
                .saturating_sub(self.profile.max_momentary_milli_lufs);
            violations.push(LoudnessViolation {
                bus_id: bus.bus_id.clone(),
                code: ViolationCode::MomentaryExceeded,
                severity: if is_exempt {
                    ViolationSeverity::Info
                } else {
                    ViolationSeverity::Warning
                },
                measured_milli: bus.momentary_max_milli_lufs,
                limit_milli: self.profile.max_momentary_milli_lufs,
                delta_milli: delta,
                message: format!(
                    "总线 {} 瞬时最大响度 {} LUFS 超过建议上限 {} LUFS（超出 {} LU）",
                    bus.bus_name,
                    format_milli(bus.momentary_max_milli_lufs),
                    format_milli(self.profile.max_momentary_milli_lufs),
                    format_milli_signed(delta)
                ),
            });
        }

        if bus.lra_milli_lu > self.profile.max_lra_milli_lu {
            let delta = bus
                .lra_milli_lu
                .saturating_sub(self.profile.max_lra_milli_lu);
            violations.push(LoudnessViolation {
                bus_id: bus.bus_id.clone(),
                code: ViolationCode::LoudnessRangeExceeded,
                severity: if is_exempt {
                    ViolationSeverity::Info
                } else {
                    ViolationSeverity::Warning
                },
                measured_milli: bus.lra_milli_lu,
                limit_milli: self.profile.max_lra_milli_lu,
                delta_milli: delta,
                message: format!(
                    "总线 {} 响度范围 {} LU 超过上限 {} LU（超出 {} LU）",
                    bus.bus_name,
                    format_milli(bus.lra_milli_lu),
                    format_milli(self.profile.max_lra_milli_lu),
                    format_milli_signed(delta)
                ),
            });
        }

        if bus.oversampling_factor < self.profile.required_oversampling {
            let delta = i32::from(bus.oversampling_factor)
                .saturating_sub(i32::from(self.profile.required_oversampling));
            violations.push(LoudnessViolation {
                bus_id: bus.bus_id.clone(),
                code: ViolationCode::InsufficientOversampling,
                severity: if is_exempt {
                    ViolationSeverity::Info
                } else {
                    ViolationSeverity::Blocking
                },
                measured_milli: i32::from(bus.oversampling_factor).saturating_mul(1000),
                limit_milli: i32::from(self.profile.required_oversampling).saturating_mul(1000),
                delta_milli: delta.saturating_mul(1000),
                message: format!(
                    "总线 {} 真峰值检测过采样倍率 {}x 低于要求 {}x",
                    bus.bus_name, bus.oversampling_factor, self.profile.required_oversampling
                ),
            });
        }

        let gain_delta = self
            .profile
            .target_milli_lufs
            .saturating_sub(bus.integrated_milli_lufs);
        let projected_peak = bus.true_peak_milli_dbtp.saturating_add(gain_delta);
        let requires_limiting = projected_peak > self.profile.max_true_peak_milli_dbtp;
        let summary = if requires_limiting {
            format!(
                "建议增益调整 {} dB，并启用真峰值限幅器（上限 {} dBTP）",
                format_milli_signed(gain_delta),
                format_milli(self.profile.max_true_peak_milli_dbtp)
            )
        } else {
            format!(
                "建议增益调整 {} dB，预计真峰值 {} dBTP 未超限",
                format_milli_signed(gain_delta),
                format_milli(projected_peak)
            )
        };

        let recommendation = GainAdjustmentRecommendation {
            bus_id: bus.bus_id.clone(),
            recommended_gain_milli_db: gain_delta,
            limiter_ceiling_milli_dbtp: self.profile.max_true_peak_milli_dbtp,
            requires_true_peak_limiting: requires_limiting,
            summary,
        };

        let verdict = if violations
            .iter()
            .any(|v| v.severity == ViolationSeverity::Blocking)
        {
            ComplianceVerdict::Blocked
        } else if violations
            .iter()
            .any(|v| v.severity == ViolationSeverity::Warning)
        {
            ComplianceVerdict::CompliantWithWarnings
        } else {
            ComplianceVerdict::Compliant
        };

        BusEvaluationReport {
            bus_id: bus.bus_id.clone(),
            bus_name: bus.bus_name.clone(),
            verdict,
            violations,
            recommendation,
        }
    }

    pub fn evaluate_project(&self) -> ProjectComplianceReport {
        let mut bus_reports = BTreeMap::new();
        let mut global_violations = Vec::new();
        let mut evaluated_buses = 0usize;
        let mut skipped_muted_buses = 0usize;
        let mut blocking_count = 0usize;
        let mut warning_count = 0usize;
        let mut has_active_master = false;

        for (bus_id, bus) in &self.buses {
            if bus.is_muted {
                skipped_muted_buses = skipped_muted_buses.saturating_add(1);
                continue;
            }
            if bus.is_master {
                has_active_master = true;
            }
            let report = self.evaluate_measurement(bus);
            for v in &report.violations {
                match v.severity {
                    ViolationSeverity::Blocking => {
                        blocking_count = blocking_count.saturating_add(1);
                    }
                    ViolationSeverity::Warning => {
                        warning_count = warning_count.saturating_add(1);
                    }
                    ViolationSeverity::Info => {}
                }
            }
            evaluated_buses = evaluated_buses.saturating_add(1);
            bus_reports.insert(bus_id.clone(), report);
        }

        if !has_active_master {
            global_violations.push(LoudnessViolation {
                bus_id: "project".to_owned(),
                code: ViolationCode::MasterBusMissing,
                severity: ViolationSeverity::Blocking,
                measured_milli: 0,
                limit_milli: 1_000,
                delta_milli: -1_000,
                message: "工程缺少未静音的主输出总线，无法通过响度合规守卫".to_owned(),
            });
            blocking_count = blocking_count.saturating_add(1);
        }

        let verdict = if blocking_count > 0 {
            ComplianceVerdict::Blocked
        } else if warning_count > 0 {
            ComplianceVerdict::CompliantWithWarnings
        } else {
            ComplianceVerdict::Compliant
        };

        ProjectComplianceReport {
            project_id: self.project_id.clone(),
            standard: self.profile.standard,
            verdict,
            evaluated_buses,
            skipped_muted_buses,
            blocking_count,
            warning_count,
            bus_reports,
            exempt_buses: self.exempt_bus_ids.clone(),
            global_violations,
        }
    }

    pub fn check_export_gate(&self) -> Result<ProjectComplianceReport, Vec<LoudnessViolation>> {
        let report = self.evaluate_project();
        if report.export_allowed() {
            Ok(report)
        } else {
            let mut blockers = Vec::new();
            for v in &report.global_violations {
                if v.severity == ViolationSeverity::Blocking {
                    blockers.push(v.clone());
                }
            }
            for bus_report in report.bus_reports.values() {
                for v in &bus_report.violations {
                    if v.severity == ViolationSeverity::Blocking {
                        blockers.push(v.clone());
                    }
                }
            }
            Err(blockers)
        }
    }
}

#[cfg(test)]
mod tests;
