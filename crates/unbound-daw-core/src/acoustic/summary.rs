use serde::{Deserialize, Serialize};

use crate::acoustic::policy::AcousticGatePolicy;
use crate::acoustic::types::{
    AcousticGateVerdict, DetailedAcousticReport, GateVerdictStatus, SILENCE_DBFS,
};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BandEnergyDeltas {
    pub low_dbfs: f64,
    pub mid_dbfs: f64,
    pub high_dbfs: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AcousticDelta {
    pub delta_integrated_lufs: f64,
    pub delta_true_peak_dbtp: f64,
    pub delta_rms_dbfs: f64,
    pub delta_clip_sample_count: i64,
    pub delta_band_energies: BandEnergyDeltas,
}

pub fn compute_acoustic_delta(
    baseline: &DetailedAcousticReport,
    candidate: &DetailedAcousticReport,
) -> AcousticDelta {
    let delta_clip =
        (candidate.core.clip_sample_count as i128) - (baseline.core.clip_sample_count as i128);
    let delta_clip_i64 = delta_clip.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64;
    AcousticDelta {
        delta_integrated_lufs: candidate.integrated_lufs - baseline.integrated_lufs,
        delta_true_peak_dbtp: candidate.true_peak_dbtp - baseline.true_peak_dbtp,
        delta_rms_dbfs: candidate.core.rms_dbfs - baseline.core.rms_dbfs,
        delta_clip_sample_count: delta_clip_i64,
        delta_band_energies: BandEnergyDeltas {
            low_dbfs: candidate.core.band_energies.low_dbfs - baseline.core.band_energies.low_dbfs,
            mid_dbfs: candidate.core.band_energies.mid_dbfs - baseline.core.band_energies.mid_dbfs,
            high_dbfs: candidate.core.band_energies.high_dbfs
                - baseline.core.band_energies.high_dbfs,
        },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ExportAcousticSummary {
    pub sample_rate_hz: u32,
    pub frame_count: usize,
    pub integrated_lufs: f64,
    pub lufs_gated: bool,
    pub true_peak_dbtp: f64,
    pub sample_peak_dbfs: f64,
    pub rms_dbfs: f64,
    pub clip_sample_count: u64,
    pub nan_inf_count: u64,
    pub gate_status: GateVerdictStatus,
}

impl ExportAcousticSummary {
    pub fn from_detailed_report(
        report: &DetailedAcousticReport,
        verdict: &AcousticGateVerdict,
    ) -> Self {
        Self {
            sample_rate_hz: report.sample_rate_hz,
            frame_count: report.core.frame_count,
            integrated_lufs: report.integrated_lufs,
            lufs_gated: report.lufs_gated,
            true_peak_dbtp: report.true_peak_dbtp,
            sample_peak_dbfs: report.core.peak_dbfs,
            rms_dbfs: report.core.rms_dbfs,
            clip_sample_count: report.core.clip_sample_count,
            nan_inf_count: report.core.nan_inf_count,
            gate_status: verdict.status,
        }
    }

    pub fn from_detailed_report_with_policy(
        report: &DetailedAcousticReport,
        policy: &AcousticGatePolicy,
    ) -> Self {
        let verdict = policy.evaluate(report);
        Self::from_detailed_report(report, &verdict)
    }

    pub fn format_compact_loudness(&self) -> String {
        if !self.lufs_gated || self.integrated_lufs <= SILENCE_DBFS + 0.5 {
            format!("-∞ LUFS · {:.1} dBTP", self.true_peak_dbtp)
        } else {
            format!(
                "{:.1} LUFS · {:.1} dBTP",
                self.integrated_lufs, self.true_peak_dbtp
            )
        }
    }
}
