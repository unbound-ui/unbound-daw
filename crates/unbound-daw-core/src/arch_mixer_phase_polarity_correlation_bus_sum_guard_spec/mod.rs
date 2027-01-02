use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PolarityGuardError {
    EmptyBusId,
    DuplicateBusId(String),
    BusNotFound(String),
    InvalidThreshold(String),
    SampleLengthMismatch { left: usize, right: usize },
    InvalidSampleValue,
    InvalidFrameCount,
}

impl fmt::Display for PolarityGuardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyBusId => write!(f, "母线标识不能为空"),
            Self::DuplicateBusId(id) => write!(f, "母线标识重复：{}", id),
            Self::BusNotFound(id) => write!(f, "未找到指定母线：{}", id),
            Self::InvalidThreshold(msg) => write!(f, "阈值参数非法：{}", msg),
            Self::SampleLengthMismatch { left, right } => {
                write!(f, "左右声道采样长度不一致：左 {}，右 {}", left, right)
            }
            Self::InvalidSampleValue => write!(f, "采样缓冲包含非有限浮点数"),
            Self::InvalidFrameCount => write!(f, "采样帧数必须大于零"),
        }
    }
}

impl Error for PolarityGuardError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelPolarity {
    Normal,
    Inverted,
}

impl ChannelPolarity {
    pub fn multiplier(self) -> f64 {
        match self {
            Self::Normal => 1.0,
            Self::Inverted => -1.0,
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            Self::Normal => Self::Inverted,
            Self::Inverted => Self::Normal,
        }
    }

    pub fn is_inverted(self) -> bool {
        matches!(self, Self::Inverted)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum StereoSwapMode {
    Normal,
    Swapped,
    MonoLeftOnly,
    MonoRightOnly,
}

impl StereoSwapMode {
    pub fn is_swapped(self) -> bool {
        matches!(self, Self::Swapped)
    }

    pub fn route(self, left: f64, right: f64) -> (f64, f64) {
        match self {
            Self::Normal => (left, right),
            Self::Swapped => (right, left),
            Self::MonoLeftOnly => (left, left),
            Self::MonoRightOnly => (right, right),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct BusPhaseControl {
    pub bus_id: String,
    pub left_polarity: ChannelPolarity,
    pub right_polarity: ChannelPolarity,
    pub swap_mode: StereoSwapMode,
    pub mono_sum_monitor: bool,
    pub mono_collapse_trim_db: f64,
}

impl BusPhaseControl {
    pub fn new(bus_id: impl Into<String>) -> Result<Self, PolarityGuardError> {
        let id = bus_id.into();
        if id.trim().is_empty() {
            return Err(PolarityGuardError::EmptyBusId);
        }
        Ok(Self {
            bus_id: id,
            left_polarity: ChannelPolarity::Normal,
            right_polarity: ChannelPolarity::Normal,
            swap_mode: StereoSwapMode::Normal,
            mono_sum_monitor: false,
            mono_collapse_trim_db: 0.0,
        })
    }

    pub fn has_asymmetric_polarity(&self) -> bool {
        self.left_polarity != self.right_polarity
    }

    pub fn apply_frame(&self, left: f64, right: f64) -> (f64, f64) {
        let (routed_l, routed_r) = self.swap_mode.route(left, right);
        let out_l = routed_l * self.left_polarity.multiplier();
        let out_r = routed_r * self.right_polarity.multiplier();
        if self.mono_sum_monitor {
            let trim = db_to_linear(self.mono_collapse_trim_db);
            let mono = (out_l + out_r) * 0.5 * trim;
            (mono, mono)
        } else {
            (out_l, out_r)
        }
    }

    pub fn apply_stereo_buffer(
        &self,
        left: &[f64],
        right: &[f64],
    ) -> Result<(Vec<f64>, Vec<f64>), PolarityGuardError> {
        validate_stereo_buffers(left, right)?;
        let mut out_l = Vec::with_capacity(left.len());
        let mut out_r = Vec::with_capacity(right.len());
        for (&l, &r) in left.iter().zip(right.iter()) {
            let (pl, pr) = self.apply_frame(l, r);
            out_l.push(pl);
            out_r.push(pr);
        }
        Ok((out_l, out_r))
    }

    pub fn mono_sum_buffer(
        &self,
        left: &[f64],
        right: &[f64],
    ) -> Result<Vec<f64>, PolarityGuardError> {
        validate_stereo_buffers(left, right)?;
        let mut out = Vec::with_capacity(left.len());
        let trim = db_to_linear(self.mono_collapse_trim_db);
        for (&l, &r) in left.iter().zip(right.iter()) {
            let (routed_l, routed_r) = self.swap_mode.route(l, r);
            let pl = routed_l * self.left_polarity.multiplier();
            let pr = routed_r * self.right_polarity.multiplier();
            out.push((pl + pr) * 0.5 * trim);
        }
        Ok(out)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CancellationSeverity {
    Safe,
    Caution,
    Warning,
    Critical,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CancellationAlertKind {
    NegativeCorrelation,
    MonoSumEnergyLoss,
    AsymmetricPolarityInversion,
    PhaseCancellationComplete,
    SwapWithAsymmetricPolarity,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CancellationAlert {
    pub kind: CancellationAlertKind,
    pub severity: CancellationSeverity,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GuardThresholds {
    pub correlation_caution: f64,
    pub correlation_warning: f64,
    pub correlation_critical: f64,
    pub sum_drop_warning_db: f64,
    pub sum_drop_critical_db: f64,
    pub min_rms_floor: f64,
}

impl Default for GuardThresholds {
    fn default() -> Self {
        Self {
            correlation_caution: 0.0,
            correlation_warning: -0.35,
            correlation_critical: -0.70,
            sum_drop_warning_db: -3.0,
            sum_drop_critical_db: -6.0,
            min_rms_floor: 1e-6,
        }
    }
}

impl GuardThresholds {
    pub fn validate(&self) -> Result<(), PolarityGuardError> {
        let all_finite = self.correlation_caution.is_finite()
            && self.correlation_warning.is_finite()
            && self.correlation_critical.is_finite()
            && self.sum_drop_warning_db.is_finite()
            && self.sum_drop_critical_db.is_finite()
            && self.min_rms_floor.is_finite();
        if !all_finite {
            return Err(PolarityGuardError::InvalidThreshold(
                "所有阈值必须为有限浮点数".to_string(),
            ));
        }
        if self.correlation_critical < -1.0 || self.correlation_caution > 1.0 {
            return Err(PolarityGuardError::InvalidThreshold(
                "相关性阈值必须位于 [-1.0, 1.0] 范围内".to_string(),
            ));
        }
        if !(self.correlation_critical < self.correlation_warning
            && self.correlation_warning < self.correlation_caution)
        {
            return Err(PolarityGuardError::InvalidThreshold(
                "相关性阈值必须严格递增：严重 < 警告 < 注意".to_string(),
            ));
        }
        if !(self.sum_drop_critical_db < self.sum_drop_warning_db && self.sum_drop_warning_db < 0.0)
        {
            return Err(PolarityGuardError::InvalidThreshold(
                "能量衰减阈值必须为负值且严重 < 警告 < 0".to_string(),
            ));
        }
        if !(self.min_rms_floor > 0.0 && self.min_rms_floor < 1.0) {
            return Err(PolarityGuardError::InvalidThreshold(
                "静音判定底噪阈值必须位于 (0.0, 1.0) 范围内".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PhaseCorrelationReport {
    pub bus_id: String,
    pub frame_count: usize,
    pub correlation: f64,
    pub left_rms: f64,
    pub right_rms: f64,
    pub stereo_rms: f64,
    pub mono_sum_rms: f64,
    pub mono_diff_rms: f64,
    pub sum_loss_db: f64,
    pub is_silent: bool,
    pub asymmetric_polarity: bool,
    pub swap_active: bool,
    pub severity: CancellationSeverity,
    pub alerts: Vec<CancellationAlert>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuardSummary {
    pub total_buses: usize,
    pub safe_count: usize,
    pub caution_count: usize,
    pub warning_count: usize,
    pub critical_count: usize,
    pub acknowledged_count: usize,
}

#[derive(Clone, Debug)]
pub struct MixerBusSumGuard {
    thresholds: GuardThresholds,
    buses: BTreeMap<String, BusPhaseControl>,
    last_reports: BTreeMap<String, PhaseCorrelationReport>,
    acknowledged_buses: BTreeSet<String>,
}

impl MixerBusSumGuard {
    pub fn new(thresholds: GuardThresholds) -> Result<Self, PolarityGuardError> {
        thresholds.validate()?;
        Ok(Self {
            thresholds,
            buses: BTreeMap::new(),
            last_reports: BTreeMap::new(),
            acknowledged_buses: BTreeSet::new(),
        })
    }

    pub fn with_defaults() -> Self {
        Self {
            thresholds: GuardThresholds::default(),
            buses: BTreeMap::new(),
            last_reports: BTreeMap::new(),
            acknowledged_buses: BTreeSet::new(),
        }
    }

    pub fn thresholds(&self) -> &GuardThresholds {
        &self.thresholds
    }

    pub fn register_bus(&mut self, control: BusPhaseControl) -> Result<(), PolarityGuardError> {
        if control.bus_id.trim().is_empty() {
            return Err(PolarityGuardError::EmptyBusId);
        }
        if !control.mono_collapse_trim_db.is_finite() {
            return Err(PolarityGuardError::InvalidThreshold(
                "单声道衰减增益必须为有限浮点数".to_string(),
            ));
        }
        if self.buses.contains_key(&control.bus_id) {
            return Err(PolarityGuardError::DuplicateBusId(control.bus_id));
        }
        self.buses.insert(control.bus_id.clone(), control);
        Ok(())
    }

    pub fn bus(&self, bus_id: &str) -> Result<&BusPhaseControl, PolarityGuardError> {
        self.buses
            .get(bus_id)
            .ok_or_else(|| PolarityGuardError::BusNotFound(bus_id.to_string()))
    }

    pub fn set_polarity(
        &mut self,
        bus_id: &str,
        left: ChannelPolarity,
        right: ChannelPolarity,
    ) -> Result<(), PolarityGuardError> {
        let bus = self
            .buses
            .get_mut(bus_id)
            .ok_or_else(|| PolarityGuardError::BusNotFound(bus_id.to_string()))?;
        bus.left_polarity = left;
        bus.right_polarity = right;
        self.acknowledged_buses.remove(bus_id);
        Ok(())
    }

    pub fn toggle_left_polarity(
        &mut self,
        bus_id: &str,
    ) -> Result<ChannelPolarity, PolarityGuardError> {
        let bus = self
            .buses
            .get_mut(bus_id)
            .ok_or_else(|| PolarityGuardError::BusNotFound(bus_id.to_string()))?;
        bus.left_polarity = bus.left_polarity.toggle();
        let next = bus.left_polarity;
        self.acknowledged_buses.remove(bus_id);
        Ok(next)
    }

    pub fn toggle_right_polarity(
        &mut self,
        bus_id: &str,
    ) -> Result<ChannelPolarity, PolarityGuardError> {
        let bus = self
            .buses
            .get_mut(bus_id)
            .ok_or_else(|| PolarityGuardError::BusNotFound(bus_id.to_string()))?;
        bus.right_polarity = bus.right_polarity.toggle();
        let next = bus.right_polarity;
        self.acknowledged_buses.remove(bus_id);
        Ok(next)
    }

    pub fn set_swap_mode(
        &mut self,
        bus_id: &str,
        mode: StereoSwapMode,
    ) -> Result<(), PolarityGuardError> {
        let bus = self
            .buses
            .get_mut(bus_id)
            .ok_or_else(|| PolarityGuardError::BusNotFound(bus_id.to_string()))?;
        bus.swap_mode = mode;
        self.acknowledged_buses.remove(bus_id);
        Ok(())
    }

    pub fn set_mono_sum_monitor(
        &mut self,
        bus_id: &str,
        enabled: bool,
    ) -> Result<(), PolarityGuardError> {
        let bus = self
            .buses
            .get_mut(bus_id)
            .ok_or_else(|| PolarityGuardError::BusNotFound(bus_id.to_string()))?;
        bus.mono_sum_monitor = enabled;
        Ok(())
    }

    pub fn acknowledge_bus_alert(&mut self, bus_id: &str) -> Result<(), PolarityGuardError> {
        if !self.buses.contains_key(bus_id) {
            return Err(PolarityGuardError::BusNotFound(bus_id.to_string()));
        }
        self.acknowledged_buses.insert(bus_id.to_string());
        Ok(())
    }

    pub fn clear_bus_acknowledgement(&mut self, bus_id: &str) -> Result<(), PolarityGuardError> {
        if !self.buses.contains_key(bus_id) {
            return Err(PolarityGuardError::BusNotFound(bus_id.to_string()));
        }
        self.acknowledged_buses.remove(bus_id);
        Ok(())
    }

    pub fn process_and_evaluate(
        &mut self,
        bus_id: &str,
        left: &[f64],
        right: &[f64],
    ) -> Result<PhaseCorrelationReport, PolarityGuardError> {
        let control = self.bus(bus_id)?.clone();
        validate_stereo_buffers(left, right)?;

        let frame_count = left.len();
        let mut proc_l = Vec::with_capacity(frame_count);
        let mut proc_r = Vec::with_capacity(frame_count);
        let mut mono_sum = Vec::with_capacity(frame_count);
        let mut mono_diff = Vec::with_capacity(frame_count);

        for (&l, &r) in left.iter().zip(right.iter()) {
            let (routed_l, routed_r) = control.swap_mode.route(l, r);
            let pl = routed_l * control.left_polarity.multiplier();
            let pr = routed_r * control.right_polarity.multiplier();
            proc_l.push(pl);
            proc_r.push(pr);
            mono_sum.push((pl + pr) * 0.5);
            mono_diff.push((pl - pr) * 0.5);
        }

        let left_rms = compute_rms(&proc_l);
        let right_rms = compute_rms(&proc_r);
        let stereo_rms = ((left_rms * left_rms + right_rms * right_rms) * 0.5).sqrt();
        let mono_sum_rms = compute_rms(&mono_sum);
        let mono_diff_rms = compute_rms(&mono_diff);
        let (correlation, is_silent) =
            compute_correlation(&proc_l, &proc_r, self.thresholds.min_rms_floor);

        let sum_loss_db = if is_silent || stereo_rms <= self.thresholds.min_rms_floor {
            0.0
        } else {
            linear_ratio_to_db(mono_sum_rms / stereo_rms)
        };

        let asymmetric_polarity = control.has_asymmetric_polarity();
        let swap_active = control.swap_mode.is_swapped();
        let mut alerts = Vec::new();
        let mut severity = CancellationSeverity::Safe;

        if !is_silent {
            if correlation <= self.thresholds.correlation_critical {
                severity = max_severity(severity, CancellationSeverity::Critical);
                alerts.push(CancellationAlert {
                    kind: CancellationAlertKind::PhaseCancellationComplete,
                    severity: CancellationSeverity::Critical,
                    message: format!(
                        "母线 {} 检测到严重反相抵消，相关性 {:.3}",
                        bus_id, correlation
                    ),
                });
            } else if correlation <= self.thresholds.correlation_warning {
                severity = max_severity(severity, CancellationSeverity::Warning);
                alerts.push(CancellationAlert {
                    kind: CancellationAlertKind::NegativeCorrelation,
                    severity: CancellationSeverity::Warning,
                    message: format!(
                        "母线 {} 检测到负相关性风险，相关性 {:.3}",
                        bus_id, correlation
                    ),
                });
            } else if correlation < self.thresholds.correlation_caution {
                severity = max_severity(severity, CancellationSeverity::Caution);
                alerts.push(CancellationAlert {
                    kind: CancellationAlertKind::NegativeCorrelation,
                    severity: CancellationSeverity::Caution,
                    message: format!("母线 {} 相关性低于零点，相关性 {:.3}", bus_id, correlation),
                });
            }

            if sum_loss_db <= self.thresholds.sum_drop_critical_db {
                severity = max_severity(severity, CancellationSeverity::Critical);
                alerts.push(CancellationAlert {
                    kind: CancellationAlertKind::MonoSumEnergyLoss,
                    severity: CancellationSeverity::Critical,
                    message: format!(
                        "母线 {} 单声道求和能量严重衰减 {:.2} dB",
                        bus_id, sum_loss_db
                    ),
                });
            } else if sum_loss_db <= self.thresholds.sum_drop_warning_db {
                severity = max_severity(severity, CancellationSeverity::Warning);
                alerts.push(CancellationAlert {
                    kind: CancellationAlertKind::MonoSumEnergyLoss,
                    severity: CancellationSeverity::Warning,
                    message: format!(
                        "母线 {} 单声道求和能量出现衰减 {:.2} dB",
                        bus_id, sum_loss_db
                    ),
                });
            }

            if asymmetric_polarity {
                let pol_severity = if correlation < self.thresholds.correlation_caution {
                    CancellationSeverity::Warning
                } else {
                    CancellationSeverity::Caution
                };
                severity = max_severity(severity, pol_severity);
                alerts.push(CancellationAlert {
                    kind: CancellationAlertKind::AsymmetricPolarityInversion,
                    severity: pol_severity,
                    message: format!("母线 {} 处于单侧极性反相状态", bus_id),
                });
            }

            if swap_active && asymmetric_polarity {
                severity = max_severity(severity, CancellationSeverity::Warning);
                alerts.push(CancellationAlert {
                    kind: CancellationAlertKind::SwapWithAsymmetricPolarity,
                    severity: CancellationSeverity::Warning,
                    message: format!("母线 {} 同时启用声道互换与单侧极性反相", bus_id),
                });
            }
        }

        let report = PhaseCorrelationReport {
            bus_id: bus_id.to_string(),
            frame_count,
            correlation,
            left_rms,
            right_rms,
            stereo_rms,
            mono_sum_rms,
            mono_diff_rms,
            sum_loss_db,
            is_silent,
            asymmetric_polarity,
            swap_active,
            severity,
            alerts,
        };
        self.last_reports.insert(bus_id.to_string(), report.clone());
        Ok(report)
    }

    pub fn suggest_polarity_fix(
        &self,
        bus_id: &str,
        left: &[f64],
        right: &[f64],
    ) -> Result<(ChannelPolarity, ChannelPolarity, f64), PolarityGuardError> {
        let control = self.bus(bus_id)?;
        validate_stereo_buffers(left, right)?;

        let mut routed_l = Vec::with_capacity(left.len());
        let mut routed_r = Vec::with_capacity(right.len());
        for (&l, &r) in left.iter().zip(right.iter()) {
            let (rl, rr) = control.swap_mode.route(l, r);
            routed_l.push(rl);
            routed_r.push(rr);
        }

        let (normal_corr, is_silent) =
            compute_correlation(&routed_l, &routed_r, self.thresholds.min_rms_floor);
        if is_silent {
            return Ok((ChannelPolarity::Normal, ChannelPolarity::Normal, 1.0));
        }

        if normal_corr >= 0.0 {
            Ok((
                ChannelPolarity::Normal,
                ChannelPolarity::Normal,
                normal_corr,
            ))
        } else {
            Ok((
                ChannelPolarity::Normal,
                ChannelPolarity::Inverted,
                -normal_corr,
            ))
        }
    }

    pub fn critical_buses(&self) -> BTreeSet<String> {
        self.last_reports
            .iter()
            .filter(|(id, report)| {
                report.severity == CancellationSeverity::Critical
                    && !self.acknowledged_buses.contains(*id)
            })
            .map(|(id, _)| id.clone())
            .collect()
    }

    pub fn active_alert_buses(&self) -> BTreeSet<String> {
        self.last_reports
            .iter()
            .filter(|(id, report)| {
                report.severity != CancellationSeverity::Safe
                    && !self.acknowledged_buses.contains(*id)
            })
            .map(|(id, _)| id.clone())
            .collect()
    }

    pub fn summary_report(&self) -> GuardSummary {
        let mut safe_count = 0usize;
        let mut caution_count = 0usize;
        let mut warning_count = 0usize;
        let mut critical_count = 0usize;
        for report in self.last_reports.values() {
            match report.severity {
                CancellationSeverity::Safe => safe_count += 1,
                CancellationSeverity::Caution => caution_count += 1,
                CancellationSeverity::Warning => warning_count += 1,
                CancellationSeverity::Critical => critical_count += 1,
            }
        }
        GuardSummary {
            total_buses: self.buses.len(),
            safe_count,
            caution_count,
            warning_count,
            critical_count,
            acknowledged_count: self.acknowledged_buses.len(),
        }
    }
}

fn validate_stereo_buffers(left: &[f64], right: &[f64]) -> Result<(), PolarityGuardError> {
    if left.len() != right.len() {
        return Err(PolarityGuardError::SampleLengthMismatch {
            left: left.len(),
            right: right.len(),
        });
    }
    if left.is_empty() {
        return Err(PolarityGuardError::InvalidFrameCount);
    }
    if !left.iter().all(|v| v.is_finite()) || !right.iter().all(|v| v.is_finite()) {
        return Err(PolarityGuardError::InvalidSampleValue);
    }
    Ok(())
}

fn compute_rms(samples: &[f64]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_sq: f64 = samples.iter().map(|&v| v * v).sum();
    (sum_sq / samples.len() as f64).sqrt()
}

fn compute_correlation(left: &[f64], right: &[f64], min_rms_floor: f64) -> (f64, bool) {
    let mut dot = 0.0;
    let mut energy_l = 0.0;
    let mut energy_r = 0.0;
    for (&l, &r) in left.iter().zip(right.iter()) {
        dot += l * r;
        energy_l += l * l;
        energy_r += r * r;
    }
    let n = left.len() as f64;
    let rms_l = (energy_l / n).sqrt();
    let rms_r = (energy_r / n).sqrt();
    if rms_l <= min_rms_floor && rms_r <= min_rms_floor {
        return (1.0, true);
    }
    if rms_l <= min_rms_floor || rms_r <= min_rms_floor {
        return (0.0, false);
    }
    let denom = (energy_l * energy_r).sqrt();
    if denom <= 0.0 {
        return (1.0, true);
    }
    let corr = (dot / denom).clamp(-1.0, 1.0);
    (corr, false)
}

fn linear_ratio_to_db(ratio: f64) -> f64 {
    if !ratio.is_finite() || ratio <= 1e-6 {
        return -120.0;
    }
    (20.0 * ratio.log10()).max(-120.0)
}

fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 1.0;
    }
    10.0_f64.powf(db / 20.0)
}

fn max_severity(a: CancellationSeverity, b: CancellationSeverity) -> CancellationSeverity {
    if a >= b { a } else { b }
}

#[cfg(test)]
mod tests;
