use std::fmt::Write;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeliveryFileEntry {
    pub file_name: String,
    pub kind: String,
    pub track_id: Option<u64>,
    pub track_name: Option<String>,
    pub format: String,
    pub sample_rate_hz: u32,
    pub bits_per_sample: u16,
    pub frame_count: usize,
    pub byte_size: u64,
    pub sha256_hex: String,
    pub pre_lufs: f64,
    pub post_lufs: f64,
    pub pre_true_peak_dbtp: f64,
    pub post_true_peak_dbtp: f64,
    pub applied_gain_db: f64,
    pub clip_sample_count: u64,
    pub nan_inf_count: u64,
    pub passed: bool,
    pub gate_reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeliveryExportReport {
    pub project_name: String,
    pub mode: String,
    pub target_lufs: Option<f64>,
    pub true_peak_ceiling_dbtp: f64,
    pub all_passed: bool,
    pub manifest_path: Option<PathBuf>,
    pub files: Vec<DeliveryFileEntry>,
}

fn push_json_string(out: &mut String, value: &str) {
    out.push('"');
    for ch in value.chars() {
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

fn push_json_f64(out: &mut String, value: f64) {
    if value.is_finite() {
        let _ = write!(out, "{value:.6}");
    } else {
        out.push_str("null");
    }
}

fn push_json_opt_u64(out: &mut String, value: Option<u64>) {
    match value {
        Some(v) => {
            let _ = write!(out, "{v}");
        }
        None => out.push_str("null"),
    }
}

fn push_json_opt_str(out: &mut String, value: Option<&str>) {
    match value {
        Some(v) => push_json_string(out, v),
        None => out.push_str("null"),
    }
}

fn push_json_opt_f64(out: &mut String, value: Option<f64>) {
    match value {
        Some(v) => push_json_f64(out, v),
        None => out.push_str("null"),
    }
}

impl DeliveryExportReport {
    pub fn to_json_string(&self) -> String {
        let mut out = String::with_capacity(512 + self.files.len() * 320);
        out.push_str("{\n  \"project_name\": ");
        push_json_string(&mut out, &self.project_name);
        out.push_str(",\n  \"mode\": ");
        push_json_string(&mut out, &self.mode);
        out.push_str(",\n  \"target_lufs\": ");
        push_json_opt_f64(&mut out, self.target_lufs);
        out.push_str(",\n  \"true_peak_ceiling_dbtp\": ");
        push_json_f64(&mut out, self.true_peak_ceiling_dbtp);
        let _ = write!(out, ",\n  \"all_passed\": {}", self.all_passed);
        out.push_str(",\n  \"files\": [");
        for (idx, file) in self.files.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            out.push_str("\n    {\n      \"file_name\": ");
            push_json_string(&mut out, &file.file_name);
            out.push_str(",\n      \"kind\": ");
            push_json_string(&mut out, &file.kind);
            out.push_str(",\n      \"track_id\": ");
            push_json_opt_u64(&mut out, file.track_id);
            out.push_str(",\n      \"track_name\": ");
            push_json_opt_str(&mut out, file.track_name.as_deref());
            out.push_str(",\n      \"format\": ");
            push_json_string(&mut out, &file.format);
            let _ = write!(out, ",\n      \"sample_rate_hz\": {}", file.sample_rate_hz);
            let _ = write!(
                out,
                ",\n      \"bits_per_sample\": {}",
                file.bits_per_sample
            );
            let _ = write!(out, ",\n      \"frame_count\": {}", file.frame_count);
            let _ = write!(out, ",\n      \"byte_size\": {}", file.byte_size);
            out.push_str(",\n      \"sha256_hex\": ");
            push_json_string(&mut out, &file.sha256_hex);
            out.push_str(",\n      \"pre_lufs\": ");
            push_json_f64(&mut out, file.pre_lufs);
            out.push_str(",\n      \"post_lufs\": ");
            push_json_f64(&mut out, file.post_lufs);
            out.push_str(",\n      \"pre_true_peak_dbtp\": ");
            push_json_f64(&mut out, file.pre_true_peak_dbtp);
            out.push_str(",\n      \"post_true_peak_dbtp\": ");
            push_json_f64(&mut out, file.post_true_peak_dbtp);
            out.push_str(",\n      \"applied_gain_db\": ");
            push_json_f64(&mut out, file.applied_gain_db);
            let _ = write!(
                out,
                ",\n      \"clip_sample_count\": {}",
                file.clip_sample_count
            );
            let _ = write!(out, ",\n      \"nan_inf_count\": {}", file.nan_inf_count);
            let _ = write!(out, ",\n      \"passed\": {}", file.passed);
            out.push_str(",\n      \"gate_reason\": ");
            push_json_string(&mut out, &file.gate_reason);
            out.push_str("\n    }");
        }
        if !self.files.is_empty() {
            out.push_str("\n  ");
        }
        out.push_str("]\n}\n");
        out
    }
}
