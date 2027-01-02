use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PhaseWindowError {
    InvalidSampleRate {
        hz: u32,
    },
    InvalidWindowDurationMs {
        ms: u32,
    },
    InvalidReleaseMs {
        ms: u32,
    },
    ThresholdOutOfRange {
        name: String,
        value: String,
    },
    InvalidThresholdOrder {
        critical: String,
        warning: String,
        healthy: String,
    },
    InvalidSilenceFloor {
        db: String,
    },
    InvalidMaxSustainMs {
        ms: u32,
    },
    InvalidMonoDropThreshold {
        name: String,
        value: String,
    },
    InvalidMonoDropOrder {
        caution_db: String,
        fail_db: String,
    },
    EmptyChannelName,
    DuplicateChannel {
        name: String,
    },
    EmptyAudioBlock {
        channel: String,
    },
    ChannelLengthMismatch {
        channel: String,
        left_len: usize,
        right_len: usize,
    },
    NonFiniteSample {
        channel: String,
        frame_index: usize,
    },
}

impl fmt::Display for PhaseWindowError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { hz } => {
                write!(f, "采样率必须大于 0 Hz，当前值：{hz}")
            }
            Self::InvalidWindowDurationMs { ms } => {
                write!(f, "滑动窗口时长必须大于 0 毫秒，当前值：{ms}")
            }
            Self::InvalidReleaseMs { ms } => {
                write!(f, "释放时间常数必须大于 0 毫秒，当前值：{ms}")
            }
            Self::ThresholdOutOfRange { name, value } => {
                write!(f, "阈值 {name} 必须在 [-1.0, 1.0] 范围内，当前值：{value}")
            }
            Self::InvalidThresholdOrder {
                critical,
                warning,
                healthy,
            } => {
                write!(
                    f,
                    "相位相关阈值必须满足 严重反相 < 告警 < 健康，当前值：{critical} / {warning} / {healthy}"
                )
            }
            Self::InvalidSilenceFloor { db } => {
                write!(f, "静音门限分贝值必须为有限数且小于 0 dBFS，当前值：{db}")
            }
            Self::InvalidMaxSustainMs { ms } => {
                write!(f, "反相持续告警上限必须大于 0 毫秒，当前值：{ms}")
            }
            Self::InvalidMonoDropThreshold { name, value } => {
                write!(f, "单声道衰减阈值 {name} 必须为非负有限数，当前值：{value}")
            }
            Self::InvalidMonoDropOrder {
                caution_db,
                fail_db,
            } => {
                write!(
                    f,
                    "单声道衰减阈值必须满足 警示 < 失败，当前值：{caution_db} / {fail_db}"
                )
            }
            Self::EmptyChannelName => write!(f, "通道名称不能为空"),
            Self::DuplicateChannel { name } => write!(f, "检测到重复通道名称：{name}"),
            Self::EmptyAudioBlock { channel } => {
                write!(f, "通道 {channel} 的音频采样块不能为空")
            }
            Self::ChannelLengthMismatch {
                channel,
                left_len,
                right_len,
            } => {
                write!(
                    f,
                    "通道 {channel} 左右声道长度不一致：左声道 {left_len}，右声道 {right_len}"
                )
            }
            Self::NonFiniteSample {
                channel,
                frame_index,
            } => {
                write!(f, "通道 {channel} 第 {frame_index} 帧存在非有限音频采样值")
            }
        }
    }
}

impl std::error::Error for PhaseWindowError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CorrelationZone {
    CriticalOutOfPhase,
    WarningLowCorrelation,
    WideStereoAcceptable,
    InPhaseHealthy,
    Silent,
}

impl CorrelationZone {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::CriticalOutOfPhase => "严重反相",
            Self::WarningLowCorrelation => "低相关告警",
            Self::WideStereoAcceptable => "宽立体声可用",
            Self::InPhaseHealthy => "同相健康",
            Self::Silent => "静音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CompatibilityVerdict {
    Compatible,
    Caution,
    Incompatible,
}

impl CompatibilityVerdict {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Compatible => "单声道兼容",
            Self::Caution => "需关注",
            Self::Incompatible => "单声道不兼容",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhaseWindowSpec {
    pub sample_rate_hz: u32,
    pub window_duration_ms: u32,
    pub release_ms: u32,
    pub critical_threshold: f64,
    pub warning_threshold: f64,
    pub healthy_threshold: f64,
    pub silence_floor_dbfs: f64,
    pub max_out_of_phase_sustain_ms: u32,
    pub mono_drop_caution_db: f64,
    pub mono_drop_fail_db: f64,
}

impl PhaseWindowSpec {
    pub fn default_spec(sample_rate_hz: u32) -> Result<Self, PhaseWindowError> {
        let spec = Self {
            sample_rate_hz,
            window_duration_ms: 50,
            release_ms: 150,
            critical_threshold: -0.5,
            warning_threshold: 0.0,
            healthy_threshold: 0.3,
            silence_floor_dbfs: -70.0,
            max_out_of_phase_sustain_ms: 20,
            mono_drop_caution_db: 3.0,
            mono_drop_fail_db: 6.0,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), PhaseWindowError> {
        if self.sample_rate_hz == 0 {
            return Err(PhaseWindowError::InvalidSampleRate {
                hz: self.sample_rate_hz,
            });
        }
        if self.window_duration_ms == 0 {
            return Err(PhaseWindowError::InvalidWindowDurationMs {
                ms: self.window_duration_ms,
            });
        }
        if self.release_ms == 0 {
            return Err(PhaseWindowError::InvalidReleaseMs {
                ms: self.release_ms,
            });
        }
        validate_unit_threshold("严重反相阈值", self.critical_threshold)?;
        validate_unit_threshold("低相关告警阈值", self.warning_threshold)?;
        validate_unit_threshold("同相健康阈值", self.healthy_threshold)?;
        if !(self.critical_threshold < self.warning_threshold
            && self.warning_threshold < self.healthy_threshold)
        {
            return Err(PhaseWindowError::InvalidThresholdOrder {
                critical: format!("{:.4}", self.critical_threshold),
                warning: format!("{:.4}", self.warning_threshold),
                healthy: format!("{:.4}", self.healthy_threshold),
            });
        }
        if !self.silence_floor_dbfs.is_finite() || self.silence_floor_dbfs >= 0.0 {
            return Err(PhaseWindowError::InvalidSilenceFloor {
                db: format!("{:.2}", self.silence_floor_dbfs),
            });
        }
        if self.max_out_of_phase_sustain_ms == 0 {
            return Err(PhaseWindowError::InvalidMaxSustainMs {
                ms: self.max_out_of_phase_sustain_ms,
            });
        }
        if !self.mono_drop_caution_db.is_finite() || self.mono_drop_caution_db < 0.0 {
            return Err(PhaseWindowError::InvalidMonoDropThreshold {
                name: "警示阈值".to_string(),
                value: format!("{:.2}", self.mono_drop_caution_db),
            });
        }
        if !self.mono_drop_fail_db.is_finite() || self.mono_drop_fail_db < 0.0 {
            return Err(PhaseWindowError::InvalidMonoDropThreshold {
                name: "失败阈值".to_string(),
                value: format!("{:.2}", self.mono_drop_fail_db),
            });
        }
        if self.mono_drop_caution_db >= self.mono_drop_fail_db {
            return Err(PhaseWindowError::InvalidMonoDropOrder {
                caution_db: format!("{:.2}", self.mono_drop_caution_db),
                fail_db: format!("{:.2}", self.mono_drop_fail_db),
            });
        }
        Ok(())
    }

    pub fn window_samples(&self) -> usize {
        let count =
            (f64::from(self.sample_rate_hz) * f64::from(self.window_duration_ms) / 1000.0).round();
        if count < 1.0 { 1 } else { count as usize }
    }

    pub fn release_coeff(&self) -> f64 {
        let tau_samples = f64::from(self.sample_rate_hz) * f64::from(self.release_ms) / 1000.0;
        if tau_samples <= 0.0 {
            0.0
        } else {
            (-1.0 / tau_samples).exp()
        }
    }

    pub fn classify(&self, correlation: f64, rms_stereo_dbfs: f64) -> CorrelationZone {
        if rms_stereo_dbfs < self.silence_floor_dbfs {
            CorrelationZone::Silent
        } else if correlation < self.critical_threshold {
            CorrelationZone::CriticalOutOfPhase
        } else if correlation < self.warning_threshold {
            CorrelationZone::WarningLowCorrelation
        } else if correlation < self.healthy_threshold {
            CorrelationZone::WideStereoAcceptable
        } else {
            CorrelationZone::InPhaseHealthy
        }
    }
}

fn validate_unit_threshold(name: &str, value: f64) -> Result<(), PhaseWindowError> {
    if !value.is_finite() || !(-1.0..=1.0).contains(&value) {
        return Err(PhaseWindowError::ThresholdOutOfRange {
            name: name.to_string(),
            value: format!("{value:.4}"),
        });
    }
    Ok(())
}

fn power_to_dbfs(power: f64) -> f64 {
    if power <= 1.0e-12 {
        -120.0
    } else {
        10.0 * power.log10()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CorrelationSamplePoint {
    pub frame_index: usize,
    pub raw_correlation: f64,
    pub smoothed_correlation: f64,
    pub rms_stereo_dbfs: f64,
    pub rms_mono_sum_dbfs: f64,
    pub mono_drop_db: f64,
    pub zone: CorrelationZone,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OutOfPhaseIncident {
    pub start_frame: usize,
    pub end_frame: usize,
    pub duration_ms: f64,
    pub min_correlation: f64,
    pub peak_mono_drop_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelPhaseReport {
    pub channel_name: String,
    pub total_frames: usize,
    pub active_frames: usize,
    pub min_correlation: f64,
    pub max_correlation: f64,
    pub mean_correlation: f64,
    pub max_mono_drop_db: f64,
    pub longest_out_of_phase_ms: f64,
    pub zone_counts: BTreeMap<CorrelationZone, usize>,
    pub incidents: Vec<OutOfPhaseIncident>,
    pub verdict: CompatibilityVerdict,
    pub samples: Vec<CorrelationSamplePoint>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchAuditSummary {
    pub reports: BTreeMap<String, ChannelPhaseReport>,
    pub verdict_counts: BTreeMap<CompatibilityVerdict, usize>,
    pub flagged_channels: BTreeSet<String>,
    pub overall_verdict: CompatibilityVerdict,
}

pub struct SlidingCorrelationMeter {
    spec: PhaseWindowSpec,
    ring: Vec<(f64, f64, f64, f64)>,
    cursor: usize,
    filled: usize,
    sum_lr: f64,
    sum_ll: f64,
    sum_rr: f64,
    sum_mm: f64,
    smoothed: f64,
    has_smoothed: bool,
    release_coeff: f64,
}

impl SlidingCorrelationMeter {
    pub fn new(spec: PhaseWindowSpec) -> Result<Self, PhaseWindowError> {
        spec.validate()?;
        let cap = spec.window_samples();
        let release_coeff = spec.release_coeff();
        Ok(Self {
            spec,
            ring: vec![(0.0, 0.0, 0.0, 0.0); cap],
            cursor: 0,
            filled: 0,
            sum_lr: 0.0,
            sum_ll: 0.0,
            sum_rr: 0.0,
            sum_mm: 0.0,
            smoothed: 0.0,
            has_smoothed: false,
            release_coeff,
        })
    }

    pub fn reset(&mut self) {
        for slot in &mut self.ring {
            *slot = (0.0, 0.0, 0.0, 0.0);
        }
        self.cursor = 0;
        self.filled = 0;
        self.sum_lr = 0.0;
        self.sum_ll = 0.0;
        self.sum_rr = 0.0;
        self.sum_mm = 0.0;
        self.smoothed = 0.0;
        self.has_smoothed = false;
    }

    pub fn window_capacity(&self) -> usize {
        self.ring.len()
    }

    pub fn process_frame(
        &mut self,
        frame_index: usize,
        left: f64,
        right: f64,
    ) -> CorrelationSamplePoint {
        let lr = left * right;
        let ll = left * left;
        let rr = right * right;
        let mono = 0.5 * (left + right);
        let mm = mono * mono;

        if self.filled == self.ring.len() {
            let (old_lr, old_ll, old_rr, old_mm) = self.ring[self.cursor];
            self.sum_lr -= old_lr;
            self.sum_ll -= old_ll;
            self.sum_rr -= old_rr;
            self.sum_mm -= old_mm;
        } else {
            self.filled += 1;
        }

        self.ring[self.cursor] = (lr, ll, rr, mm);
        self.sum_lr += lr;
        self.sum_ll += ll;
        self.sum_rr += rr;
        self.sum_mm += mm;
        self.cursor = (self.cursor + 1) % self.ring.len();

        let count = self.filled as f64;
        let safe_ll = if self.sum_ll < 0.0 { 0.0 } else { self.sum_ll };
        let safe_rr = if self.sum_rr < 0.0 { 0.0 } else { self.sum_rr };
        let denom = (safe_ll * safe_rr).sqrt();

        let raw_correlation = if denom <= 1.0e-12 {
            0.0
        } else {
            (self.sum_lr / denom).clamp(-1.0, 1.0)
        };

        let smoothed_correlation = if !self.has_smoothed {
            self.has_smoothed = true;
            raw_correlation
        } else if raw_correlation < self.smoothed {
            raw_correlation
        } else {
            self.release_coeff * self.smoothed + (1.0 - self.release_coeff) * raw_correlation
        };
        self.smoothed = smoothed_correlation.clamp(-1.0, 1.0);

        let stereo_power = 0.5 * (safe_ll + safe_rr) / count;
        let mono_power = (if self.sum_mm < 0.0 { 0.0 } else { self.sum_mm }) / count;
        let rms_stereo_dbfs = power_to_dbfs(stereo_power);
        let rms_mono_sum_dbfs = power_to_dbfs(mono_power);

        let mono_drop_db = if rms_stereo_dbfs < self.spec.silence_floor_dbfs {
            0.0
        } else {
            let drop = rms_stereo_dbfs - rms_mono_sum_dbfs;
            if drop < 0.0 { 0.0 } else { drop.min(120.0) }
        };

        let zone = self.spec.classify(raw_correlation, rms_stereo_dbfs);

        CorrelationSamplePoint {
            frame_index,
            raw_correlation,
            smoothed_correlation: self.smoothed,
            rms_stereo_dbfs,
            rms_mono_sum_dbfs,
            mono_drop_db,
            zone,
        }
    }
}

pub fn audit_channel(
    spec: &PhaseWindowSpec,
    channel_name: &str,
    left: &[f64],
    right: &[f64],
) -> Result<ChannelPhaseReport, PhaseWindowError> {
    spec.validate()?;
    if channel_name.trim().is_empty() {
        return Err(PhaseWindowError::EmptyChannelName);
    }
    if left.len() != right.len() {
        return Err(PhaseWindowError::ChannelLengthMismatch {
            channel: channel_name.to_string(),
            left_len: left.len(),
            right_len: right.len(),
        });
    }
    if left.is_empty() {
        return Err(PhaseWindowError::EmptyAudioBlock {
            channel: channel_name.to_string(),
        });
    }

    let mut meter = SlidingCorrelationMeter::new(spec.clone())?;
    let mut samples = Vec::with_capacity(left.len());
    let mut zone_counts: BTreeMap<CorrelationZone, usize> = BTreeMap::new();
    let mut incidents = Vec::new();

    let mut active_frames: usize = 0;
    let mut sum_corr = 0.0;
    let mut min_corr = 1.0_f64;
    let mut max_corr = -1.0_f64;
    let mut max_mono_drop_db = 0.0_f64;
    let mut warn_or_crit_frames: usize = 0;

    let mut current_incident: Option<(usize, usize, f64, f64)> = None;

    for (idx, (&l, &r)) in left.iter().zip(right.iter()).enumerate() {
        if !l.is_finite() || !r.is_finite() {
            return Err(PhaseWindowError::NonFiniteSample {
                channel: channel_name.to_string(),
                frame_index: idx,
            });
        }
        let point = meter.process_frame(idx, l, r);
        *zone_counts.entry(point.zone).or_insert(0) += 1;

        if point.zone != CorrelationZone::Silent {
            active_frames += 1;
            sum_corr += point.raw_correlation;
            if point.raw_correlation < min_corr {
                min_corr = point.raw_correlation;
            }
            if point.raw_correlation > max_corr {
                max_corr = point.raw_correlation;
            }
            if point.mono_drop_db > max_mono_drop_db {
                max_mono_drop_db = point.mono_drop_db;
            }
            if point.zone == CorrelationZone::WarningLowCorrelation
                || point.zone == CorrelationZone::CriticalOutOfPhase
            {
                warn_or_crit_frames += 1;
            }
        }

        if point.zone == CorrelationZone::CriticalOutOfPhase {
            match &mut current_incident {
                Some((_, end_frame, inc_min, inc_drop)) => {
                    *end_frame = idx;
                    if point.raw_correlation < *inc_min {
                        *inc_min = point.raw_correlation;
                    }
                    if point.mono_drop_db > *inc_drop {
                        *inc_drop = point.mono_drop_db;
                    }
                }
                None => {
                    current_incident = Some((idx, idx, point.raw_correlation, point.mono_drop_db));
                }
            }
        } else if let Some((start_frame, end_frame, inc_min, inc_drop)) = current_incident.take() {
            let duration_ms =
                ((end_frame - start_frame + 1) as f64) * 1000.0 / f64::from(spec.sample_rate_hz);
            incidents.push(OutOfPhaseIncident {
                start_frame,
                end_frame,
                duration_ms,
                min_correlation: inc_min,
                peak_mono_drop_db: inc_drop,
            });
        }

        samples.push(point);
    }

    if let Some((start_frame, end_frame, inc_min, inc_drop)) = current_incident.take() {
        let duration_ms =
            ((end_frame - start_frame + 1) as f64) * 1000.0 / f64::from(spec.sample_rate_hz);
        incidents.push(OutOfPhaseIncident {
            start_frame,
            end_frame,
            duration_ms,
            min_correlation: inc_min,
            peak_mono_drop_db: inc_drop,
        });
    }

    let (final_min, final_max, mean_corr) = if active_frames == 0 {
        (0.0, 0.0, 0.0)
    } else {
        (min_corr, max_corr, sum_corr / active_frames as f64)
    };

    let mut longest_out_of_phase_ms = 0.0_f64;
    for inc in &incidents {
        if inc.duration_ms > longest_out_of_phase_ms {
            longest_out_of_phase_ms = inc.duration_ms;
        }
    }

    let verdict = if active_frames == 0 {
        CompatibilityVerdict::Compatible
    } else if longest_out_of_phase_ms >= f64::from(spec.max_out_of_phase_sustain_ms)
        || max_mono_drop_db >= spec.mono_drop_fail_db
    {
        CompatibilityVerdict::Incompatible
    } else if warn_or_crit_frames > 0 || max_mono_drop_db >= spec.mono_drop_caution_db {
        CompatibilityVerdict::Caution
    } else {
        CompatibilityVerdict::Compatible
    };

    Ok(ChannelPhaseReport {
        channel_name: channel_name.to_string(),
        total_frames: left.len(),
        active_frames,
        min_correlation: final_min,
        max_correlation: final_max,
        mean_correlation: mean_corr,
        max_mono_drop_db,
        longest_out_of_phase_ms,
        zone_counts,
        incidents,
        verdict,
        samples,
    })
}

pub fn audit_channels(
    spec: &PhaseWindowSpec,
    channels: &[(String, Vec<f64>, Vec<f64>)],
) -> Result<BatchAuditSummary, PhaseWindowError> {
    spec.validate()?;
    let mut reports = BTreeMap::new();
    let mut verdict_counts = BTreeMap::new();
    let mut flagged_channels = BTreeSet::new();
    let mut overall_verdict = CompatibilityVerdict::Compatible;

    for (name, left, right) in channels {
        if reports.contains_key(name) {
            return Err(PhaseWindowError::DuplicateChannel { name: name.clone() });
        }
        let report = audit_channel(spec, name, left, right)?;
        *verdict_counts.entry(report.verdict).or_insert(0) += 1;
        if report.verdict != CompatibilityVerdict::Compatible {
            flagged_channels.insert(name.clone());
        }
        if report.verdict > overall_verdict {
            overall_verdict = report.verdict;
        }
        reports.insert(name.clone(), report);
    }

    Ok(BatchAuditSummary {
        reports,
        verdict_counts,
        flagged_channels,
        overall_verdict,
    })
}

pub fn format_audit_report(summary: &BatchAuditSummary) -> String {
    let mut lines = Vec::new();
    lines.push(format!(
        "立体声相位相关与单声道兼容审计报告（总评：{}，通道数：{}，告警通道数：{}）",
        summary.overall_verdict.label_zh(),
        summary.reports.len(),
        summary.flagged_channels.len()
    ));
    for (name, report) in &summary.reports {
        lines.push(format!(
            "- {name}：[{}] 均值={:.3} 最低={:.3} 最大单声道衰减={:.2}dB 最长反相={:.1}ms 事件数={}",
            report.verdict.label_zh(),
            report.mean_correlation,
            report.min_correlation,
            report.max_mono_drop_db,
            report.longest_out_of_phase_ms,
            report.incidents.len()
        ));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests;
