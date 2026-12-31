use std::collections::BTreeMap;
use std::fmt::Write;

use super::types::{
    ComplianceChecklistItem, ComplianceSeverity, CutComplianceThresholds, TrackCutTelemetry,
    VinylCutComplianceReport, VinylHazardFinding, VinylHazardKind,
};

fn max_severity(a: ComplianceSeverity, b: ComplianceSeverity) -> ComplianceSeverity {
    if a >= b { a } else { b }
}

fn sanitize_non_negative(value: f64) -> f64 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        0.0
    }
}

fn severity_label_zh(severity: ComplianceSeverity) -> &'static str {
    match severity {
        ComplianceSeverity::Pass => "通过",
        ComplianceSeverity::Warning => "警告",
        ComplianceSeverity::Critical => "阻塞",
    }
}

fn hazard_label_zh(hazard: VinylHazardKind) -> &'static str {
    match hazard {
        VinylHazardKind::SibilanceAcceleration => "齿音高频加速度",
        VinylHazardKind::CurvatureTracingDistortion => "曲率追踪失真",
        VinylHazardKind::OutOfPhaseLowEnd => "低频逆相风险",
        VinylHazardKind::VerticalExcursionOverload => "垂直位移过载",
        VinylHazardKind::SideDurationImbalance => "A/B 面时长失衡",
        VinylHazardKind::MissingDeEssMargin => "内圈去嘶余量不足",
    }
}

fn format_duration_mmss(total_sec: f64) -> String {
    let clamped = sanitize_non_negative(total_sec).round() as u64;
    let mins = clamped / 60;
    let secs = clamped % 60;
    format!("{mins:02}:{secs:02}")
}

fn audit_track(
    track: &TrackCutTelemetry,
    thresholds: &CutComplianceThresholds,
    findings: &mut Vec<VinylHazardFinding>,
) {
    let accel_thresh = f64::from(thresholds.max_hf_acceleration_norm);
    let accel_val = f64::from(track.peak_hf_acceleration_norm);
    if accel_val.is_finite() && accel_val > accel_thresh {
        let critical_limit = accel_thresh * 1.15;
        let severity = if accel_val > critical_limit || accel_val > 1.0 {
            ComplianceSeverity::Critical
        } else {
            ComplianceSeverity::Warning
        };
        findings.push(VinylHazardFinding {
            hazard: VinylHazardKind::SibilanceAcceleration,
            severity,
            track_id: Some(track.track_id.clone()),
            measured_value: accel_val,
            threshold_value: accel_thresh,
            remediation_zh: format!(
                "曲目 {} 高频齿音加速度超限（{:.2} > {:.2}），建议启用去嘶器并在 6-12 kHz 频段施加动态衰减。",
                track.track_id, accel_val, accel_thresh
            ),
        });
    }

    let dist_thresh = f64::from(thresholds.max_tracing_distortion_pct);
    let dist_val = f64::from(track.estimated_tracing_distortion_pct);
    if dist_val.is_finite() && dist_val > dist_thresh {
        let severity = if dist_val > dist_thresh * 1.5 {
            ComplianceSeverity::Critical
        } else {
            ComplianceSeverity::Warning
        };
        findings.push(VinylHazardFinding {
            hazard: VinylHazardKind::CurvatureTracingDistortion,
            severity,
            track_id: Some(track.track_id.clone()),
            measured_value: dist_val,
            threshold_value: dist_thresh,
            remediation_zh: format!(
                "曲目 {} 估算曲率追踪失真偏高（{:.2}% > {:.2}%），建议将高能高频曲目移至外圈或适度降低刻录电平。",
                track.track_id, dist_val, dist_thresh
            ),
        });
    }

    let corr_thresh = f64::from(thresholds.min_low_end_correlation);
    let corr_val = f64::from(track.sub_bass_correlation);
    if corr_val.is_finite() && corr_val < corr_thresh {
        let severity = if corr_val < 0.0 {
            ComplianceSeverity::Critical
        } else {
            ComplianceSeverity::Warning
        };
        findings.push(VinylHazardFinding {
            hazard: VinylHazardKind::OutOfPhaseLowEnd,
            severity,
            track_id: Some(track.track_id.clone()),
            measured_value: corr_val,
            threshold_value: corr_thresh,
            remediation_zh: format!(
                "曲目 {} 低频相位相关性过低（{:.2} < {:.2}），建议开启 {:.0} Hz 椭圆 EQ 将低频 Side 声道单声道收敛。",
                track.track_id, corr_val, corr_thresh, thresholds.elliptical_crossover_hz
            ),
        });
    }

    let vert_val = f64::from(track.vertical_excursion_db);
    if vert_val.is_finite() && vert_val > -3.0 {
        let severity = if vert_val > 0.0 {
            ComplianceSeverity::Critical
        } else {
            ComplianceSeverity::Warning
        };
        let threshold_value = if vert_val > 0.0 { 0.0 } else { -3.0 };
        findings.push(VinylHazardFinding {
            hazard: VinylHazardKind::VerticalExcursionOverload,
            severity,
            track_id: Some(track.track_id.clone()),
            measured_value: vert_val,
            threshold_value,
            remediation_zh: format!(
                "曲目 {} 垂直刻录位移过高（{:.2} dB），存在跳针或切槽过浅风险，建议收敛反相低频能量并限制瞬态峰值。",
                track.track_id, vert_val
            ),
        });
    }

    let inner_vel = track.inner_linear_velocity_mm_s;
    let vel_warn = thresholds.max_inner_velocity_warn_mm_s;
    if inner_vel.is_finite() && inner_vel > 0.0 && vel_warn.is_finite() && inner_vel < vel_warn {
        let hf_high = accel_val.is_finite() && accel_val >= accel_thresh * 0.75;
        let vel_critical_low = inner_vel < vel_warn * 0.8;
        if hf_high || vel_critical_low {
            let severity = if hf_high && accel_val > accel_thresh {
                ComplianceSeverity::Critical
            } else {
                ComplianceSeverity::Warning
            };
            findings.push(VinylHazardFinding {
                hazard: VinylHazardKind::MissingDeEssMargin,
                severity,
                track_id: Some(track.track_id.clone()),
                measured_value: inner_vel,
                threshold_value: vel_warn,
                remediation_zh: format!(
                    "曲目 {} 内圈线速度偏低（{:.1} mm/s < {:.1} mm/s），高频余量不足，建议增加去嘶余量或调整至更外圈位置。",
                    track.track_id, inner_vel, vel_warn
                ),
            });
        }
    }
}

pub fn evaluate_vinyl_cut_compliance(
    telemetry: &[TrackCutTelemetry],
    thresholds: &CutComplianceThresholds,
) -> VinylCutComplianceReport {
    let mut side_durations_sec: BTreeMap<String, f64> = BTreeMap::new();
    let mut findings: Vec<VinylHazardFinding> = Vec::new();

    for track in telemetry {
        let entry = side_durations_sec
            .entry(track.side_label.clone())
            .or_insert(0.0);
        *entry += sanitize_non_negative(track.duration_sec);
        audit_track(track, thresholds, &mut findings);
    }

    if side_durations_sec.len() >= 2 {
        let mut min_dur = f64::INFINITY;
        let mut max_dur = 0.0_f64;
        for &dur in side_durations_sec.values() {
            if dur < min_dur {
                min_dur = dur;
            }
            if dur > max_dur {
                max_dur = dur;
            }
        }
        let delta = max_dur - min_dur;
        let limit = sanitize_non_negative(thresholds.max_side_duration_delta_sec);
        if delta > limit {
            let severity = if delta > limit * 2.0 {
                ComplianceSeverity::Critical
            } else {
                ComplianceSeverity::Warning
            };
            findings.push(VinylHazardFinding {
                hazard: VinylHazardKind::SideDurationImbalance,
                severity,
                track_id: None,
                measured_value: delta,
                threshold_value: limit,
                remediation_zh: format!(
                    "A/B 面时长差达到 {:.1} 秒（超过阈值 {:.1} 秒），建议重新分配曲目以平衡双面沟槽密度与内圈失真。",
                    delta, limit
                ),
            });
        }
    }

    let mut hazard_status: BTreeMap<VinylHazardKind, ComplianceSeverity> = BTreeMap::new();
    let mut overall_severity = ComplianceSeverity::Pass;
    for finding in &findings {
        overall_severity = max_severity(overall_severity, finding.severity);
        let slot = hazard_status
            .entry(finding.hazard)
            .or_insert(ComplianceSeverity::Pass);
        *slot = max_severity(*slot, finding.severity);
    }

    let checklist_spec = [
        ("VM-01", "高频齿音加速度余量", VinylHazardKind::SibilanceAcceleration),
        ("VM-02", "沟槽曲率追踪失真", VinylHazardKind::CurvatureTracingDistortion),
        ("VM-03", "低频相位相关性与椭圆收敛", VinylHazardKind::OutOfPhaseLowEnd),
        ("VM-04", "垂直刻录位移安全裕度", VinylHazardKind::VerticalExcursionOverload),
        ("VM-05", "内圈去嘶与线速度余量", VinylHazardKind::MissingDeEssMargin),
        ("VM-06", "A/B 面时长平衡度", VinylHazardKind::SideDurationImbalance),
    ];

    let checklist_items = checklist_spec
        .into_iter()
        .map(|(code, label, kind)| {
            let status = match hazard_status.get(&kind) {
                Some(&value) => value,
                None => ComplianceSeverity::Pass,
            };
            ComplianceChecklistItem {
                code: code.to_string(),
                label_zh: label.to_string(),
                status,
            }
        })
        .collect();

    let ready_for_lacquer_cut = overall_severity != ComplianceSeverity::Critical;

    VinylCutComplianceReport {
        overall_severity,
        side_durations_sec,
        findings,
        ready_for_lacquer_cut,
        checklist_items,
    }
}

pub fn format_work_order_checklist_zh(report: &VinylCutComplianceReport) -> String {
    let mut out = String::new();
    let verdict = if report.ready_for_lacquer_cut {
        match report.overall_severity {
            ComplianceSeverity::Pass => "可送漆盘刻录（全部通过）",
            ComplianceSeverity::Warning => "可送漆盘刻录（存在警告项，建议复核）",
            ComplianceSeverity::Critical => "禁止刻录（存在阻塞项）",
        }
    } else {
        "禁止刻录（存在阻塞项）"
    };

    let _ = writeln!(out, "黑胶漆盘刻录物理合规工单清单");
    let _ = writeln!(out, "总体结论：{}", verdict);
    let _ = writeln!(
        out,
        "风险等级：{}",
        severity_label_zh(report.overall_severity)
    );

    if !report.side_durations_sec.is_empty() {
        let _ = writeln!(out, "面时长统计：");
        for (side, dur) in &report.side_durations_sec {
            let _ = writeln!(
                out,
                "- {}：{} ({:.1}s)",
                side,
                format_duration_mmss(*dur),
                dur
            );
        }
    }

    let _ = writeln!(out, "质检条目：");
    for item in &report.checklist_items {
        let _ = writeln!(
            out,
            "- [{}][{}] {}",
            item.code,
            severity_label_zh(item.status),
            item.label_zh
        );
    }

    if report.findings.is_empty() {
        let _ = writeln!(out, "告警明细：无");
    } else {
        let _ = writeln!(out, "告警明细与修复建议：");
        for finding in &report.findings {
            let target = match finding.track_id.as_deref() {
                Some(id) => id,
                None => "整盘",
            };
            let _ = writeln!(
                out,
                "- [{}][{}] 目标={} 实测={:.3} 阈值={:.3}｜{}",
                severity_label_zh(finding.severity),
                hazard_label_zh(finding.hazard),
                target,
                finding.measured_value,
                finding.threshold_value,
                finding.remediation_zh
            );
        }
    }

    out
}
