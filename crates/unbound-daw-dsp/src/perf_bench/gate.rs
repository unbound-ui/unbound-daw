use serde::{Deserialize, Serialize};
use unbound_daw_core::acoustic::CLEAN_MIX_MAX_TRUE_PEAK_DBTP;
use unbound_daw_core::arrangement::MAX_MASTERING_TRUE_PEAK_CEILING_DBTP;

use crate::telemetry::{AcousticGatePolicy, AcousticGateVerdict, DetailedAcousticReport};

use super::PerfBenchError;
use super::fixtures::StressProfile;
use super::report::{BlockTimingStats, PerfBenchReport};

pub const DEFAULT_PARITY_MAX_ABS_DIFF: f64 = 1e-6;
pub const DEFAULT_PARITY_MAX_RMS_DIFF: f64 = 1e-7;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParityMetrics {
    pub max_abs_diff: f64,
    pub rms_diff: f64,
    pub compared_frames: usize,
    pub passed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BenchGateViolation {
    pub code: String,
    pub metric: String,
    pub actual: f64,
    pub limit: f64,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BenchGateVerdict {
    pub passed: bool,
    pub violations: Vec<BenchGateViolation>,
    pub acoustic_verdict: AcousticGateVerdict,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PerfBenchBudget {
    pub max_rtf: f64,
    pub max_block_p99_us: f64,
    pub max_block_max_us: f64,
    pub max_parity_abs_diff: f64,
    pub max_parity_rms_diff: f64,
    pub acoustic_policy: AcousticGatePolicy,
}

impl PerfBenchBudget {
    pub fn default_for_profile(profile: StressProfile) -> Self {
        let (max_rtf, max_block_p99_us, max_block_max_us) = match profile {
            StressProfile::Smoke16Mixed => (12.0, 120_000.0, 250_000.0),
            StressProfile::Tracks64Mixed => (24.0, 250_000.0, 500_000.0),
            StressProfile::Tracks128Heavy => (48.0, 500_000.0, 1_000_000.0),
        };
        Self {
            max_rtf,
            max_block_p99_us,
            max_block_max_us,
            max_parity_abs_diff: DEFAULT_PARITY_MAX_ABS_DIFF,
            max_parity_rms_diff: DEFAULT_PARITY_MAX_RMS_DIFF,
            acoustic_policy: default_perf_acoustic_policy(),
        }
    }

    pub fn validate(&self) -> Result<(), PerfBenchError> {
        if !self.max_rtf.is_finite() || self.max_rtf <= 0.0 {
            return Err(PerfBenchError::InvalidBudget {
                field: "max_rtf",
                value: self.max_rtf,
            });
        }
        if !self.max_block_p99_us.is_finite() || self.max_block_p99_us <= 0.0 {
            return Err(PerfBenchError::InvalidBudget {
                field: "max_block_p99_us",
                value: self.max_block_p99_us,
            });
        }
        if !self.max_block_max_us.is_finite() || self.max_block_max_us <= 0.0 {
            return Err(PerfBenchError::InvalidBudget {
                field: "max_block_max_us",
                value: self.max_block_max_us,
            });
        }
        if !self.max_parity_abs_diff.is_finite() || self.max_parity_abs_diff < 0.0 {
            return Err(PerfBenchError::InvalidBudget {
                field: "max_parity_abs_diff",
                value: self.max_parity_abs_diff,
            });
        }
        if !self.max_parity_rms_diff.is_finite() || self.max_parity_rms_diff < 0.0 {
            return Err(PerfBenchError::InvalidBudget {
                field: "max_parity_rms_diff",
                value: self.max_parity_rms_diff,
            });
        }
        Ok(())
    }
}

pub fn default_perf_acoustic_policy() -> AcousticGatePolicy {
    let mut policy = AcousticGatePolicy::clean_mix();
    policy.min_rms_dbfs = Some(-48.0);
    policy.max_dc_offset = Some(0.02);
    policy.max_nan_inf = Some(0);
    policy.max_clip_sample_count = Some(0);
    policy.max_true_peak_dbtp =
        Some(CLEAN_MIX_MAX_TRUE_PEAK_DBTP.min(MAX_MASTERING_TRUE_PEAK_CEILING_DBTP) + 0.25);
    policy
}

pub fn compute_stereo_parity(
    ref_left: &[f32],
    ref_right: &[f32],
    test_left: &[f32],
    test_right: &[f32],
    max_abs_limit: f64,
    max_rms_limit: f64,
) -> ParityMetrics {
    let compared_frames = ref_left
        .len()
        .min(ref_right.len())
        .min(test_left.len())
        .min(test_right.len());
    if compared_frames == 0 {
        return ParityMetrics {
            max_abs_diff: 0.0,
            rms_diff: 0.0,
            compared_frames: 0,
            passed: false,
        };
    }

    let mut max_abs_diff = 0.0_f64;
    let mut sum_sq = 0.0_f64;
    for i in 0..compared_frames {
        let dl = (f64::from(ref_left[i]) - f64::from(test_left[i])).abs();
        let dr = (f64::from(ref_right[i]) - f64::from(test_right[i])).abs();
        if dl > max_abs_diff {
            max_abs_diff = dl;
        }
        if dr > max_abs_diff {
            max_abs_diff = dr;
        }
        sum_sq += dl * dl + dr * dr;
    }
    let rms_diff = (sum_sq / ((compared_frames * 2) as f64)).sqrt();
    let length_match = ref_left.len() == test_left.len() && ref_right.len() == test_right.len();
    let passed = length_match
        && max_abs_diff.is_finite()
        && rms_diff.is_finite()
        && max_abs_diff <= max_abs_limit
        && rms_diff <= max_rms_limit;

    ParityMetrics {
        max_abs_diff,
        rms_diff,
        compared_frames,
        passed,
    }
}

pub fn evaluate_perf_gate(
    timings: &BlockTimingStats,
    parity: &ParityMetrics,
    acoustic_report: &DetailedAcousticReport,
    budget: &PerfBenchBudget,
) -> BenchGateVerdict {
    let mut violations = Vec::new();

    if !timings.rtf.is_finite() || timings.rtf > budget.max_rtf {
        violations.push(BenchGateViolation {
            code: "rtf_budget_exceeded".to_string(),
            metric: "rtf".to_string(),
            actual: timings.rtf,
            limit: budget.max_rtf,
            message: format!(
                "real-time factor {:.4} exceeds budget {:.4}",
                timings.rtf, budget.max_rtf
            ),
        });
    }

    if !timings.p99_us.is_finite() || timings.p99_us > budget.max_block_p99_us {
        violations.push(BenchGateViolation {
            code: "block_p99_exceeded".to_string(),
            metric: "block_p99_us".to_string(),
            actual: timings.p99_us,
            limit: budget.max_block_p99_us,
            message: format!(
                "p99 block time {:.2} us exceeds budget {:.2} us",
                timings.p99_us, budget.max_block_p99_us
            ),
        });
    }

    if !timings.max_us.is_finite() || timings.max_us > budget.max_block_max_us {
        violations.push(BenchGateViolation {
            code: "block_max_exceeded".to_string(),
            metric: "block_max_us".to_string(),
            actual: timings.max_us,
            limit: budget.max_block_max_us,
            message: format!(
                "max block time {:.2} us exceeds budget {:.2} us",
                timings.max_us, budget.max_block_max_us
            ),
        });
    }

    if !parity.max_abs_diff.is_finite() || parity.max_abs_diff > budget.max_parity_abs_diff {
        violations.push(BenchGateViolation {
            code: "parity_max_abs_diff_exceeded".to_string(),
            metric: "parity_max_abs_diff".to_string(),
            actual: parity.max_abs_diff,
            limit: budget.max_parity_abs_diff,
            message: format!(
                "offline/realtime max_abs_diff {:.3e} exceeds limit {:.3e}",
                parity.max_abs_diff, budget.max_parity_abs_diff
            ),
        });
    }

    if !parity.rms_diff.is_finite() || parity.rms_diff > budget.max_parity_rms_diff {
        violations.push(BenchGateViolation {
            code: "parity_rms_diff_exceeded".to_string(),
            metric: "parity_rms_diff".to_string(),
            actual: parity.rms_diff,
            limit: budget.max_parity_rms_diff,
            message: format!(
                "offline/realtime rms_diff {:.3e} exceeds limit {:.3e}",
                parity.rms_diff, budget.max_parity_rms_diff
            ),
        });
    }

    let acoustic_verdict = budget.acoustic_policy.evaluate(acoustic_report);
    if !acoustic_verdict.passed() {
        for finding in &acoustic_verdict.findings {
            violations.push(BenchGateViolation {
                code: format!("acoustic_{}", finding.code),
                metric: finding.metric.clone(),
                actual: finding.actual,
                limit: finding.limit,
                message: finding.message.clone(),
            });
        }
    }

    let passed = violations.is_empty() && acoustic_verdict.passed() && parity.passed;
    BenchGateVerdict {
        passed,
        violations,
        acoustic_verdict,
    }
}

pub fn enforce_perf_gate(report: &PerfBenchReport) -> Result<(), PerfBenchError> {
    if report.gate.passed {
        return Ok(());
    }
    let summary = report
        .gate
        .violations
        .iter()
        .map(|v| format!("{}({})", v.code, v.message))
        .collect::<Vec<_>>()
        .join("; ");
    Err(PerfBenchError::GateFailed {
        count: report.gate.violations.len(),
        summary,
        violations: report.gate.violations.clone(),
    })
}
