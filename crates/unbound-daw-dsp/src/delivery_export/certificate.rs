use std::fmt::Write;

use serde::{Deserialize, Serialize};
use unbound_daw_core::acoustic::SILENCE_DBFS;
use unbound_daw_core::timebase::SampleRate;

use crate::telemetry::{KWeightingFilter, analyze_stereo_slices_detailed};

use super::presets::{
    APPLE_MUSIC_CEILING_DBTP, APPLE_MUSIC_TARGET_LUFS, CLUB_CEILING_DBTP, CLUB_TARGET_LUFS,
    SPOTIFY_CEILING_DBTP, SPOTIFY_TARGET_LUFS,
};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LoudnessMetrics {
    pub integrated_lufs: f64,
    pub short_term_max_lufs: f64,
    pub loudness_range_lu: f64,
    pub true_peak_dbtp: f64,
    pub clip_sample_count: u64,
    pub nan_inf_count: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlatformComplianceBadge {
    pub platform_id: String,
    pub target_lufs: f64,
    pub ceiling_dbtp: f64,
    pub loudness_delta_lu: f64,
    pub true_peak_margin_db: f64,
    pub compliant: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CertificateFileChecksum {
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
    pub short_term_max_lufs: f64,
    pub loudness_range_lu: f64,
    pub post_true_peak_dbtp: f64,
    pub applied_gain_db: f64,
    pub max_limiter_reduction_db: f64,
    pub dither_mode: String,
    pub passed: bool,
    pub gate_reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoudnessComplianceCertificate {
    pub project_name: String,
    pub preset_id: String,
    pub target_lufs: f64,
    pub true_peak_ceiling_dbtp: f64,
    pub format: String,
    pub dither_mode: String,
    pub true_peak_limiter_enabled: bool,
    pub master_metrics: LoudnessMetrics,
    pub platform_badges: Vec<PlatformComplianceBadge>,
    pub files: Vec<CertificateFileChecksum>,
    pub all_passed: bool,
}

pub fn compute_loudness_metrics(
    left: &[f32],
    right: &[f32],
    sample_rate: SampleRate,
) -> LoudnessMetrics {
    let frames = left.len().min(right.len());
    if frames == 0 {
        return LoudnessMetrics {
            integrated_lufs: SILENCE_DBFS,
            short_term_max_lufs: SILENCE_DBFS,
            loudness_range_lu: 0.0,
            true_peak_dbtp: SILENCE_DBFS,
            clip_sample_count: 0,
            nan_inf_count: 0,
        };
    }

    let detailed = analyze_stereo_slices_detailed(&left[..frames], &right[..frames], sample_rate);
    let mut kw_l = KWeightingFilter::new(sample_rate);
    let mut kw_r = KWeightingFilter::new(sample_rate);
    let mut prefix = Vec::with_capacity(frames + 1);
    prefix.push(0.0_f64);
    let mut acc = 0.0_f64;
    for i in 0..frames {
        let l = if left[i].is_finite() {
            f64::from(left[i])
        } else {
            0.0
        };
        let r = if right[i].is_finite() {
            f64::from(right[i])
        } else {
            0.0
        };
        let fl = kw_l.process(l);
        let fr = kw_r.process(r);
        acc += fl * fl + fr * fr;
        prefix.push(acc);
    }

    let sr = f64::from(sample_rate.get());
    let win_3s = ((3.0 * sr).round() as usize).max(1);
    let hop = ((0.1 * sr).round() as usize).max(1);

    let (short_term_max_lufs, loudness_range_lu) = if frames < win_3s {
        let mean_p = prefix[frames] / (frames as f64);
        let st = if mean_p > 0.0 && mean_p.is_finite() {
            (-0.691 + 10.0 * mean_p.log10()).max(SILENCE_DBFS)
        } else {
            SILENCE_DBFS
        };
        (st, 0.0)
    } else {
        let mut st_powers = Vec::new();
        let mut start = 0usize;
        while start + win_3s <= frames {
            let p = (prefix[start + win_3s] - prefix[start]) / (win_3s as f64);
            st_powers.push(p);
            start += hop;
        }
        let mut max_st = SILENCE_DBFS;
        let mut abs_sum = 0.0_f64;
        let mut abs_count = 0usize;
        for &p in &st_powers {
            if p > 0.0 {
                let l = -0.691 + 10.0 * p.log10();
                if l > max_st {
                    max_st = l;
                }
                if l > -70.0 {
                    abs_sum += p;
                    abs_count += 1;
                }
            }
        }
        let lra = if abs_count >= 2 {
            let abs_mean = abs_sum / (abs_count as f64);
            let rel_thresh = -0.691 + 10.0 * abs_mean.log10() - 20.0;
            let mut gated: Vec<f64> = st_powers
                .iter()
                .filter_map(|&p| {
                    if p > 0.0 {
                        let l = -0.691 + 10.0 * p.log10();
                        if l > -70.0 && l >= rel_thresh {
                            return Some(l);
                        }
                    }
                    None
                })
                .collect();
            if gated.len() >= 2 {
                gated.sort_by(f64::total_cmp);
                let low_idx = ((gated.len() - 1) as f64 * 0.10).round() as usize;
                let high_idx = ((gated.len() - 1) as f64 * 0.95).round() as usize;
                (gated[high_idx] - gated[low_idx]).max(0.0)
            } else {
                0.0
            }
        } else {
            0.0
        };
        (max_st, lra)
    };

    LoudnessMetrics {
        integrated_lufs: detailed.integrated_lufs,
        short_term_max_lufs,
        loudness_range_lu,
        true_peak_dbtp: detailed.true_peak_dbtp,
        clip_sample_count: detailed.core.clip_sample_count,
        nan_inf_count: detailed.core.nan_inf_count,
    }
}

pub fn evaluate_platform_compliance_badges(
    metrics: LoudnessMetrics,
) -> Vec<PlatformComplianceBadge> {
    let platforms = [
        ("spotify", SPOTIFY_TARGET_LUFS, SPOTIFY_CEILING_DBTP),
        (
            "apple_music",
            APPLE_MUSIC_TARGET_LUFS,
            APPLE_MUSIC_CEILING_DBTP,
        ),
        ("club", CLUB_TARGET_LUFS, CLUB_CEILING_DBTP),
    ];

    platforms
        .into_iter()
        .map(|(platform_id, target_lufs, ceiling_dbtp)| {
            let loudness_delta_lu = metrics.integrated_lufs - target_lufs;
            let true_peak_margin_db = ceiling_dbtp - metrics.true_peak_dbtp;
            let compliant = metrics.nan_inf_count == 0
                && metrics.clip_sample_count == 0
                && metrics.true_peak_dbtp <= ceiling_dbtp + 0.05
                && metrics.integrated_lufs <= target_lufs + 1.5;
            PlatformComplianceBadge {
                platform_id: platform_id.to_string(),
                target_lufs,
                ceiling_dbtp,
                loudness_delta_lu,
                true_peak_margin_db,
                compliant,
            }
        })
        .collect()
}

fn push_json_str(out: &mut String, s: &str) {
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

fn push_json_f64(out: &mut String, val: f64) {
    if val.is_finite() {
        let _ = write!(out, "{val:.6}");
    } else {
        out.push_str("null");
    }
}

impl LoudnessComplianceCertificate {
    pub fn to_json_string(&self) -> String {
        let mut out = String::with_capacity(1024 + self.files.len() * 384);
        out.push_str("{\n  \"project_name\": ");
        push_json_str(&mut out, &self.project_name);
        out.push_str(",\n  \"preset_id\": ");
        push_json_str(&mut out, &self.preset_id);
        out.push_str(",\n  \"target_lufs\": ");
        push_json_f64(&mut out, self.target_lufs);
        out.push_str(",\n  \"true_peak_ceiling_dbtp\": ");
        push_json_f64(&mut out, self.true_peak_ceiling_dbtp);
        out.push_str(",\n  \"format\": ");
        push_json_str(&mut out, &self.format);
        out.push_str(",\n  \"dither_mode\": ");
        push_json_str(&mut out, &self.dither_mode);
        let _ = write!(
            out,
            ",\n  \"true_peak_limiter_enabled\": {}",
            self.true_peak_limiter_enabled
        );
        let _ = write!(out, ",\n  \"all_passed\": {}", self.all_passed);
        out.push_str(",\n  \"master_metrics\": {\n    \"integrated_lufs\": ");
        push_json_f64(&mut out, self.master_metrics.integrated_lufs);
        out.push_str(",\n    \"short_term_max_lufs\": ");
        push_json_f64(&mut out, self.master_metrics.short_term_max_lufs);
        out.push_str(",\n    \"loudness_range_lu\": ");
        push_json_f64(&mut out, self.master_metrics.loudness_range_lu);
        out.push_str(",\n    \"true_peak_dbtp\": ");
        push_json_f64(&mut out, self.master_metrics.true_peak_dbtp);
        let _ = write!(
            out,
            ",\n    \"clip_sample_count\": {}",
            self.master_metrics.clip_sample_count
        );
        let _ = write!(
            out,
            ",\n    \"nan_inf_count\": {}\n  }}",
            self.master_metrics.nan_inf_count
        );

        out.push_str(",\n  \"platform_badges\": [");
        for (idx, badge) in self.platform_badges.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            out.push_str("\n    {\n      \"platform_id\": ");
            push_json_str(&mut out, &badge.platform_id);
            out.push_str(",\n      \"target_lufs\": ");
            push_json_f64(&mut out, badge.target_lufs);
            out.push_str(",\n      \"ceiling_dbtp\": ");
            push_json_f64(&mut out, badge.ceiling_dbtp);
            out.push_str(",\n      \"loudness_delta_lu\": ");
            push_json_f64(&mut out, badge.loudness_delta_lu);
            out.push_str(",\n      \"true_peak_margin_db\": ");
            push_json_f64(&mut out, badge.true_peak_margin_db);
            let _ = write!(out, ",\n      \"compliant\": {}\n    }}", badge.compliant);
        }
        if !self.platform_badges.is_empty() {
            out.push_str("\n  ");
        }
        out.push_str("],\n  \"files\": [");

        for (idx, file) in self.files.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            out.push_str("\n    {\n      \"file_name\": ");
            push_json_str(&mut out, &file.file_name);
            out.push_str(",\n      \"kind\": ");
            push_json_str(&mut out, &file.kind);
            out.push_str(",\n      \"track_id\": ");
            match file.track_id {
                Some(id) => {
                    let _ = write!(out, "{id}");
                }
                None => out.push_str("null"),
            }
            out.push_str(",\n      \"track_name\": ");
            match file.track_name.as_deref() {
                Some(name) => push_json_str(&mut out, name),
                None => out.push_str("null"),
            }
            out.push_str(",\n      \"format\": ");
            push_json_str(&mut out, &file.format);
            let _ = write!(out, ",\n      \"sample_rate_hz\": {}", file.sample_rate_hz);
            let _ = write!(
                out,
                ",\n      \"bits_per_sample\": {}",
                file.bits_per_sample
            );
            let _ = write!(out, ",\n      \"frame_count\": {}", file.frame_count);
            let _ = write!(out, ",\n      \"byte_size\": {}", file.byte_size);
            out.push_str(",\n      \"sha256_hex\": ");
            push_json_str(&mut out, &file.sha256_hex);
            out.push_str(",\n      \"pre_lufs\": ");
            push_json_f64(&mut out, file.pre_lufs);
            out.push_str(",\n      \"post_lufs\": ");
            push_json_f64(&mut out, file.post_lufs);
            out.push_str(",\n      \"short_term_max_lufs\": ");
            push_json_f64(&mut out, file.short_term_max_lufs);
            out.push_str(",\n      \"loudness_range_lu\": ");
            push_json_f64(&mut out, file.loudness_range_lu);
            out.push_str(",\n      \"post_true_peak_dbtp\": ");
            push_json_f64(&mut out, file.post_true_peak_dbtp);
            out.push_str(",\n      \"applied_gain_db\": ");
            push_json_f64(&mut out, file.applied_gain_db);
            out.push_str(",\n      \"max_limiter_reduction_db\": ");
            push_json_f64(&mut out, file.max_limiter_reduction_db);
            out.push_str(",\n      \"dither_mode\": ");
            push_json_str(&mut out, &file.dither_mode);
            let _ = write!(out, ",\n      \"passed\": {}", file.passed);
            out.push_str(",\n      \"gate_reason\": ");
            push_json_str(&mut out, &file.gate_reason);
            out.push_str("\n    }");
        }
        if !self.files.is_empty() {
            out.push_str("\n  ");
        }
        out.push_str("]\n}\n");
        out
    }

    pub fn to_markdown_string(&self) -> String {
        let mut out = String::with_capacity(1024 + self.files.len() * 200);
        let _ = writeln!(out, "# 商业母带与流媒体响度合规证书");
        let _ = writeln!(out);
        let _ = writeln!(out, "- 项目名称：`{}`", self.project_name);
        let _ = writeln!(out, "- 交付预设：`{}`", self.preset_id);
        let _ = writeln!(
            out,
            "- 目标指标：Integrated `{:.2} LUFS` / True Peak `<= {:.2} dBTP`",
            self.target_lufs, self.true_peak_ceiling_dbtp
        );
        let _ = writeln!(
            out,
            "- 编码配置：格式 `{}` / 抖动 `{}` / 4x 过采样前瞻限制器 `{}`",
            self.format,
            self.dither_mode,
            if self.true_peak_limiter_enabled {
                "开启"
            } else {
                "关闭"
            }
        );
        let _ = writeln!(
            out,
            "- 总体门禁：{}",
            if self.all_passed {
                "通过"
            } else {
                "未通过"
            }
        );
        let _ = writeln!(out);
        let _ = writeln!(out, "## 母带实测指标");
        let _ = writeln!(out);
        let _ = writeln!(out, "| 指标 | 实测值 |");
        let _ = writeln!(out, "| --- | --- |");
        let _ = writeln!(
            out,
            "| 积分响度 (Integrated) | {:.2} LUFS |",
            self.master_metrics.integrated_lufs
        );
        let _ = writeln!(
            out,
            "| 最大短时响度 (3s Short-Term Max) | {:.2} LUFS |",
            self.master_metrics.short_term_max_lufs
        );
        let _ = writeln!(
            out,
            "| 响度动态范围 (LRA) | {:.2} LU |",
            self.master_metrics.loudness_range_lu
        );
        let _ = writeln!(
            out,
            "| 4x 过采样真峰值 (True Peak) | {:.2} dBTP |",
            self.master_metrics.true_peak_dbtp
        );
        let _ = writeln!(
            out,
            "| 削波 / 非法采样数 | {} / {} |",
            self.master_metrics.clip_sample_count, self.master_metrics.nan_inf_count
        );
        let _ = writeln!(out);
        let _ = writeln!(out, "## 流媒体平台合规徽章");
        let _ = writeln!(out);
        let _ = writeln!(
            out,
            "| 平台 | 目标响度 | 真峰值上限 | 响度偏差 | 峰值余量 | 状态 |"
        );
        let _ = writeln!(out, "| --- | --- | --- | --- | --- | --- |");
        for badge in &self.platform_badges {
            let _ = writeln!(
                out,
                "| {} | {:.1} LUFS | {:.1} dBTP | {:+.2} LU | {:+.2} dB | {} |",
                badge.platform_id,
                badge.target_lufs,
                badge.ceiling_dbtp,
                badge.loudness_delta_lu,
                badge.true_peak_margin_db,
                if badge.compliant { "合规" } else { "超标" }
            );
        }
        let _ = writeln!(out);
        let _ = writeln!(out, "## 交付文件校验清单 (SHA-256)");
        let _ = writeln!(out);
        let _ = writeln!(
            out,
            "| 文件名 | 角色 | 格式 | 大小(字节) | 响度 | 真峰值 | SHA-256 |"
        );
        let _ = writeln!(out, "| --- | --- | --- | --- | --- | --- | --- |");
        for file in &self.files {
            let _ = writeln!(
                out,
                "| `{}` | {} | {} | {} | {:.2} LUFS | {:.2} dBTP | `{}` |",
                file.file_name,
                file.kind,
                file.format,
                file.byte_size,
                file.post_lufs,
                file.post_true_peak_dbtp,
                file.sha256_hex
            );
        }
        out
    }
}
