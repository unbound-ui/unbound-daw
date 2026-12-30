use std::collections::BTreeMap;

use crate::release_stress_harness::report::{CertGateVerdict, ReleaseCertReport};
use crate::release_stress_harness::sla::{
    CERT_ACTIVE_STUDIOS_COUNT, CERT_MIN_AUTOMATION_POINTS, CERT_TARGET_TRACK_COUNT,
    ReleaseSlaThresholds, StressScenarioProfile, StressTelemetrySample,
};

const WARNING_HIGH_RATIO_F32: f32 = 0.90;
const WARNING_FPS_MARGIN_F32: f32 = 1.05;

fn evaluate_single_sample(
    thresholds: &ReleaseSlaThresholds,
    sample: &StressTelemetrySample,
    failed_reasons_zh: &mut Vec<String>,
) -> CertGateVerdict {
    let profile_zh = sample.profile.display_name_zh();
    let mut blocked = false;

    if !sample.rt_cpu_percent_p99.is_finite()
        || !sample.ui_fps_p01.is_finite()
        || !sample.rt_offline_max_abs_diff.is_finite()
    {
        blocked = true;
        failed_reasons_zh.push(format!(
            "[{profile_zh}] P0 阻断：遥测指标包含非有限数值（NaN/Inf），拒绝签核"
        ));
    }

    if sample.xrun_count > thresholds.max_xrun_count {
        blocked = true;
        failed_reasons_zh.push(format!(
            "[{profile_zh}] P0 阻断：实时音频欠载丢帧 {} 次，超过允许上限 {} 次",
            sample.xrun_count, thresholds.max_xrun_count
        ));
    }

    if sample.nan_inf_count > thresholds.max_nan_inf_count {
        blocked = true;
        failed_reasons_zh.push(format!(
            "[{profile_zh}] P0 阻断：音频链路检出 {} 处 NaN/Inf 异常采样，超过允许上限 {}",
            sample.nan_inf_count, thresholds.max_nan_inf_count
        ));
    }

    if sample.rt_offline_max_abs_diff.is_finite()
        && sample.rt_offline_max_abs_diff > thresholds.max_rt_offline_abs_diff
    {
        blocked = true;
        failed_reasons_zh.push(format!(
            "[{profile_zh}] P0 阻断：实时与离线渲染最大绝对误差 {:.2e}，超过门禁阈值 {:.2e}",
            sample.rt_offline_max_abs_diff, thresholds.max_rt_offline_abs_diff
        ));
    }

    if sample.peak_frame_primitives > thresholds.max_frame_primitives {
        blocked = true;
        failed_reasons_zh.push(format!(
            "[{profile_zh}] P0 阻断：单帧图元峰值 {} 超过硬顶预算 {}",
            sample.peak_frame_primitives, thresholds.max_frame_primitives
        ));
    }

    if sample.rt_cpu_percent_p99.is_finite()
        && sample.rt_cpu_percent_p99 > thresholds.max_rt_cpu_percent
    {
        blocked = true;
        failed_reasons_zh.push(format!(
            "[{profile_zh}] P0 阻断：实时音频 CPU P99 占比 {:.1}%，超过门禁上限 {:.1}%",
            sample.rt_cpu_percent_p99, thresholds.max_rt_cpu_percent
        ));
    }

    if sample.peak_rss_mib > thresholds.max_rss_mib {
        blocked = true;
        failed_reasons_zh.push(format!(
            "[{profile_zh}] P0 阻断：峰值内存占用 {} MiB，超过门禁上限 {} MiB",
            sample.peak_rss_mib, thresholds.max_rss_mib
        ));
    }

    if sample.ui_fps_p01.is_finite() && sample.ui_fps_p01 < thresholds.min_ui_fps {
        blocked = true;
        failed_reasons_zh.push(format!(
            "[{profile_zh}] P0 阻断：界面最低帧率 P01 为 {:.1} FPS，低于最低门禁 {:.1} FPS",
            sample.ui_fps_p01, thresholds.min_ui_fps
        ));
    }

    if sample.recovery_rto_ms > thresholds.max_recovery_rto_ms {
        blocked = true;
        failed_reasons_zh.push(format!(
            "[{profile_zh}] P0 阻断：异常恢复耗时 RTO 为 {} ms，超过上限 {} ms",
            sample.recovery_rto_ms, thresholds.max_recovery_rto_ms
        ));
    }

    if sample.golden_checksum_u64 == 0 {
        blocked = true;
        failed_reasons_zh.push(format!(
            "[{profile_zh}] P0 阻断：黄金校验和缺失（为 0），无法验证确定性回放一致"
        ));
    }

    if sample.profile == StressScenarioProfile::Commercial128TrackFullStudio {
        if usize::from(sample.track_count) < CERT_TARGET_TRACK_COUNT {
            blocked = true;
            failed_reasons_zh.push(format!(
                "[{profile_zh}] P0 阻断：压测轨道数 {} 低于商业认证基线 {} 轨",
                sample.track_count, CERT_TARGET_TRACK_COUNT
            ));
        }
        if (sample.automation_points_total as usize) < CERT_MIN_AUTOMATION_POINTS {
            blocked = true;
            failed_reasons_zh.push(format!(
                "[{profile_zh}] P0 阻断：自动化关键点数 {} 低于商业认证基线 {}",
                sample.automation_points_total, CERT_MIN_AUTOMATION_POINTS
            ));
        }
        if usize::from(sample.active_studios_count) < CERT_ACTIVE_STUDIOS_COUNT {
            blocked = true;
            failed_reasons_zh.push(format!(
                "[{profile_zh}] P0 阻断：激活工作台数 {} 低于商业认证基线 {} 组",
                sample.active_studios_count, CERT_ACTIVE_STUDIOS_COUNT
            ));
        }
    }

    if blocked {
        return CertGateVerdict::FailedBlocking;
    }

    let cpu_near_cap =
        sample.rt_cpu_percent_p99 >= thresholds.max_rt_cpu_percent * WARNING_HIGH_RATIO_F32;
    let rss_near_cap =
        (sample.peak_rss_mib as f32) >= (thresholds.max_rss_mib as f32) * WARNING_HIGH_RATIO_F32;
    let primitives_near_cap = (sample.peak_frame_primitives as f32)
        >= (thresholds.max_frame_primitives as f32) * WARNING_HIGH_RATIO_F32;
    let rto_near_cap = (sample.recovery_rto_ms as f32)
        >= (thresholds.max_recovery_rto_ms as f32) * WARNING_HIGH_RATIO_F32;
    let fps_near_floor = sample.ui_fps_p01 < thresholds.min_ui_fps * WARNING_FPS_MARGIN_F32;

    if cpu_near_cap || rss_near_cap || primitives_near_cap || rto_near_cap || fps_near_floor {
        return CertGateVerdict::WarningDegraded;
    }

    CertGateVerdict::CertifiedPass
}

pub fn evaluate_release_sla(
    thresholds: &ReleaseSlaThresholds,
    samples: &[StressTelemetrySample],
) -> ReleaseCertReport {
    let mut scenario_verdicts: BTreeMap<StressScenarioProfile, CertGateVerdict> = BTreeMap::new();
    let mut failed_reasons_zh: Vec<String> = Vec::new();

    if let Err(err) = thresholds.validate() {
        failed_reasons_zh.push(format!("P0 阻断：{err}"));
        return ReleaseCertReport::build(
            CertGateVerdict::FailedBlocking,
            scenario_verdicts,
            failed_reasons_zh,
        );
    }

    if samples.is_empty() {
        failed_reasons_zh.push("P0 阻断：未提供任何压力遥测样本，无法完成发布 SLA 认证".to_owned());
        return ReleaseCertReport::build(
            CertGateVerdict::FailedBlocking,
            scenario_verdicts,
            failed_reasons_zh,
        );
    }

    let mut ordered_indices: Vec<usize> = (0..samples.len()).collect();
    ordered_indices.sort_by_key(|&idx| samples[idx].profile);

    let mut overall_verdict = CertGateVerdict::CertifiedPass;
    for idx in ordered_indices {
        let sample = &samples[idx];
        let sample_verdict = evaluate_single_sample(thresholds, sample, &mut failed_reasons_zh);
        let entry = scenario_verdicts
            .entry(sample.profile)
            .or_insert(CertGateVerdict::CertifiedPass);
        if sample_verdict > *entry {
            *entry = sample_verdict;
        }
        if sample_verdict > overall_verdict {
            overall_verdict = sample_verdict;
        }
    }

    ReleaseCertReport::build(overall_verdict, scenario_verdicts, failed_reasons_zh)
}
