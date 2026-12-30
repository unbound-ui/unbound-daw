use std::fmt::Write;

use serde::{Deserialize, Serialize};

use super::fixtures::{StressProfile, SubsystemTrackCounts};
use super::gate::{BenchGateVerdict, BudgetTier, ParityMetrics};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HotspotCategory {
    SynthAndGroupBus,
    SamplerMatrix,
    ElasticStretch,
    MasteringChain,
}

impl HotspotCategory {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SynthAndGroupBus => "synth_and_group_bus",
            Self::SamplerMatrix => "sampler_matrix",
            Self::ElasticStretch => "elastic_stretch",
            Self::MasteringChain => "mastering_chain",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HotspotEntry {
    pub name: String,
    pub category: HotspotCategory,
    pub track_or_instance_count: usize,
    pub total_us: f64,
    pub per_block_avg_us: f64,
    pub per_track_est_us: f64,
    pub share_percent: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BlockTimingStats {
    pub block_count: usize,
    pub block_frames: usize,
    pub min_us: f64,
    pub p50_us: f64,
    pub p95_us: f64,
    pub p99_us: f64,
    pub max_us: f64,
    pub mean_us: f64,
    pub total_render_us: f64,
    pub audio_duration_us: f64,
    pub rtf: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AcousticSummary {
    pub frame_count: usize,
    pub rms_dbfs: f64,
    pub peak_dbfs: f64,
    pub true_peak_dbtp: f64,
    pub integrated_lufs: f64,
    pub dc_offset_l: f64,
    pub dc_offset_r: f64,
    pub nan_inf_count: u64,
    pub clip_sample_count: u64,
    pub passed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PerfBenchReport {
    pub schema_version: u32,
    pub profile: StressProfile,
    pub sample_rate_hz: u32,
    pub block_frames: usize,
    pub block_count: usize,
    pub seed: u64,
    pub track_count: usize,
    pub subsystem_counts: SubsystemTrackCounts,
    pub timings: BlockTimingStats,
    pub hotspots: Vec<HotspotEntry>,
    pub parity: ParityMetrics,
    pub acoustic: AcousticSummary,
    pub gate: BenchGateVerdict,
}

impl PerfBenchReport {
    pub fn to_deterministic_json(&self) -> String {
        let mut out = String::with_capacity(2048);
        out.push('{');
        let _ = write!(
            out,
            "\"schema_version\":{},\"profile\":\"{}\",\"sample_rate_hz\":{},\"block_frames\":{},\"block_count\":{},\"seed\":{},\"track_count\":{},",
            self.schema_version,
            self.profile.as_str(),
            self.sample_rate_hz,
            self.block_frames,
            self.block_count,
            self.seed,
            self.track_count
        );
        let _ = write!(
            out,
            "\"subsystem_counts\":{{\"synth_tracks\":{},\"audio_stretch_tracks\":{},\"group_buses\":{},\"return_buses\":{},\"sampler_matrices\":{},\"elastic_stretch_engines\":{}}},",
            self.subsystem_counts.synth_tracks,
            self.subsystem_counts.audio_stretch_tracks,
            self.subsystem_counts.group_buses,
            self.subsystem_counts.return_buses,
            self.subsystem_counts.sampler_matrices,
            self.subsystem_counts.elastic_stretch_engines
        );
        out.push_str("\"timings\":{");
        let _ = write!(
            out,
            "\"block_count\":{},\"block_frames\":{},\"min_us\":{},\"p50_us\":{},\"p95_us\":{},\"p99_us\":{},\"max_us\":{},\"mean_us\":{},\"total_render_us\":{},\"audio_duration_us\":{},\"rtf\":{}",
            self.timings.block_count,
            self.timings.block_frames,
            fmt_f64(self.timings.min_us),
            fmt_f64(self.timings.p50_us),
            fmt_f64(self.timings.p95_us),
            fmt_f64(self.timings.p99_us),
            fmt_f64(self.timings.max_us),
            fmt_f64(self.timings.mean_us),
            fmt_f64(self.timings.total_render_us),
            fmt_f64(self.timings.audio_duration_us),
            fmt_f64(self.timings.rtf)
        );
        out.push_str("},\"hotspots\":[");
        for (idx, h) in self.hotspots.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            out.push('{');
            out.push_str("\"name\":");
            push_json_string(&mut out, &h.name);
            let _ = write!(
                out,
                ",\"category\":\"{}\",\"track_or_instance_count\":{},\"total_us\":{},\"per_block_avg_us\":{},\"per_track_est_us\":{},\"share_percent\":{}",
                h.category.as_str(),
                h.track_or_instance_count,
                fmt_f64(h.total_us),
                fmt_f64(h.per_block_avg_us),
                fmt_f64(h.per_track_est_us),
                fmt_f64(h.share_percent)
            );
            out.push('}');
        }
        out.push_str("],\"parity\":{");
        let _ = write!(
            out,
            "\"max_abs_diff\":{},\"rms_diff\":{},\"compared_frames\":{},\"passed\":{}",
            fmt_f64_scientific_or_fixed(self.parity.max_abs_diff),
            fmt_f64_scientific_or_fixed(self.parity.rms_diff),
            self.parity.compared_frames,
            self.parity.passed
        );
        out.push_str("},\"acoustic\":{");
        let _ = write!(
            out,
            "\"frame_count\":{},\"rms_dbfs\":{},\"peak_dbfs\":{},\"true_peak_dbtp\":{},\"integrated_lufs\":{},\"dc_offset_l\":{},\"dc_offset_r\":{},\"nan_inf_count\":{},\"clip_sample_count\":{},\"passed\":{}",
            self.acoustic.frame_count,
            fmt_f64(self.acoustic.rms_dbfs),
            fmt_f64(self.acoustic.peak_dbfs),
            fmt_f64(self.acoustic.true_peak_dbtp),
            fmt_f64(self.acoustic.integrated_lufs),
            fmt_f64(self.acoustic.dc_offset_l),
            fmt_f64(self.acoustic.dc_offset_r),
            self.acoustic.nan_inf_count,
            self.acoustic.clip_sample_count,
            self.acoustic.passed
        );
        out.push_str("},\"gate\":{");
        let _ = write!(out, "\"passed\":{},\"violations\":[", self.gate.passed);
        for (idx, v) in self.gate.violations.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            out.push('{');
            out.push_str("\"code\":");
            push_json_string(&mut out, &v.code);
            out.push_str(",\"metric\":");
            push_json_string(&mut out, &v.metric);
            let _ = write!(
                out,
                ",\"actual\":{},\"limit\":{},\"message\":",
                fmt_f64(v.actual),
                fmt_f64(v.limit)
            );
            push_json_string(&mut out, &v.message);
            out.push('}');
        }
        out.push_str("]}}");
        out
    }

    pub fn to_markdown(&self) -> String {
        let mut out = String::with_capacity(512);
        let status = if self.gate.passed { "PASS" } else { "FAIL" };
        let _ = writeln!(
            out,
            "### PerfBench `{}` ({} tracks, {} Hz / {}f x {} blocks)",
            self.profile.as_str(),
            self.track_count,
            self.sample_rate_hz,
            self.block_frames,
            self.block_count
        );
        let _ = writeln!(out);
        let _ = writeln!(
            out,
            "| Metric | Value |\n| --- | --- |\n| Status | {} |\n| p50 / p95 / p99 / max (us) | {:.2} / {:.2} / {:.2} / {:.2} |\n| RTF | {:.4} |\n| Peak / True Peak (dBFS / dBTP) | {:.2} / {:.2} |\n| NaN / Inf / Clips | {} / {} |\n| Parity max_abs / rms | {:.3e} / {:.3e} |",
            status,
            self.timings.p50_us,
            self.timings.p95_us,
            self.timings.p99_us,
            self.timings.max_us,
            self.timings.rtf,
            self.acoustic.peak_dbfs,
            self.acoustic.true_peak_dbtp,
            self.acoustic.nan_inf_count,
            self.acoustic.clip_sample_count,
            self.parity.max_abs_diff,
            self.parity.rms_diff,
        );
        out
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MatrixScenarioEntry {
    pub scenario_id: String,
    pub title: String,
    pub tier: BudgetTier,
    pub report: PerfBenchReport,
    pub kernel_offline_parity: Option<ParityMetrics>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PerfBenchMatrixReport {
    pub schema_version: u32,
    pub seed: u64,
    pub all_passed: bool,
    pub entries: Vec<MatrixScenarioEntry>,
}

impl PerfBenchMatrixReport {
    pub fn from_entries(seed: u64, entries: Vec<MatrixScenarioEntry>) -> Self {
        let all_passed = !entries.is_empty()
            && entries.iter().all(|e| {
                e.report.gate.passed && e.kernel_offline_parity.as_ref().is_none_or(|p| p.passed)
            });
        Self {
            schema_version: 1,
            seed,
            all_passed,
            entries,
        }
    }

    pub fn to_deterministic_json(&self) -> String {
        let mut out = String::with_capacity(4096);
        let _ = write!(
            out,
            "{{\"schema_version\":{},\"seed\":{},\"all_passed\":{},\"entries\":[",
            self.schema_version, self.seed, self.all_passed
        );
        for (idx, entry) in self.entries.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            out.push_str("{\"scenario_id\":");
            push_json_string(&mut out, &entry.scenario_id);
            out.push_str(",\"title\":");
            push_json_string(&mut out, &entry.title);
            let _ = write!(
                out,
                ",\"tier\":\"{}\",\"kernel_offline_parity\":",
                entry.tier.as_str()
            );
            if let Some(p) = &entry.kernel_offline_parity {
                let _ = write!(
                    out,
                    "{{\"max_abs_diff\":{},\"rms_diff\":{},\"compared_frames\":{},\"passed\":{}}}",
                    fmt_f64_scientific_or_fixed(p.max_abs_diff),
                    fmt_f64_scientific_or_fixed(p.rms_diff),
                    p.compared_frames,
                    p.passed,
                );
            } else {
                out.push_str("null");
            }
            let _ = write!(
                out,
                ",\"report\":{}}}",
                entry.report.to_deterministic_json()
            );
        }
        out.push_str("]}");
        out
    }

    pub fn to_markdown(&self) -> String {
        let mut out = String::with_capacity(1024);
        let overall = if self.all_passed { "PASS" } else { "FAIL" };
        let _ = writeln!(
            out,
            "## PerfBench Matrix Report (seed={}, status={})",
            self.seed, overall
        );
        let _ = writeln!(out);
        let _ = writeln!(
            out,
            "| Scenario | Tracks | SR / Block | p50 (us) | p95 (us) | p99 (us) | RTF | Peak (dBFS) | Parity max_abs | Status |"
        );
        let _ = writeln!(
            out,
            "| --- | ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |"
        );
        for entry in &self.entries {
            let r = &entry.report;
            let row_ok = r.gate.passed
                && entry
                    .kernel_offline_parity
                    .as_ref()
                    .is_none_or(|p| p.passed);
            let status = if row_ok { "PASS" } else { "FAIL" };
            let _ = writeln!(
                out,
                "| {} | {} | {} Hz / {}f | {:.2} | {:.2} | {:.2} | {:.4} | {:.2} | {:.3e} | {} |",
                entry.scenario_id,
                r.track_count,
                r.sample_rate_hz,
                r.block_frames,
                r.timings.p50_us,
                r.timings.p95_us,
                r.timings.p99_us,
                r.timings.rtf,
                r.acoustic.peak_dbfs,
                r.parity.max_abs_diff,
                status,
            );
        }
        out
    }
}

fn fmt_f64(value: f64) -> String {
    if !value.is_finite() {
        return "0.000000".to_string();
    }
    let normalized = if value == 0.0 { 0.0 } else { value };
    format!("{normalized:.6}")
}

fn fmt_f64_scientific_or_fixed(value: f64) -> String {
    if !value.is_finite() {
        return "0.000000000".to_string();
    }
    let normalized = if value == 0.0 { 0.0 } else { value };
    format!("{normalized:.9}")
}

fn push_json_string(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}
