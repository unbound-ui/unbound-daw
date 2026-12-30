use std::collections::BTreeMap;

use crate::release_stress_harness::RELEASE_CERT_SCHEMA_V1;
use crate::release_stress_harness::report::{CertGateVerdict, ReleaseCertReport};
use crate::release_stress_harness::sla::{
    ReleaseSlaThresholds, StressScenarioProfile, StressTelemetrySample,
};

const WARNING_HIGH_UTILIZATION_RATIO_F32: f32 = 0.90;
const WARNING_LOW_FPS_HEADROOM_RATIO_F32: f32 = 1.05;

fn evaluate_single_sample(
    thresholds: &ReleaseSlaThresholds,
    sample: &StressTelemetrySample,
    failed_reasons_zh: &mut Vec<String>,
) -> CertGateVerdict {
    let scenario_name = sample.profile.display_name_zh();
    let mut verdict = CertGateVerdict::CertifiedPass;

    if sample.xrun_count > thresholds.max_xrun_count {
        verdict = CertGateVerdict::FailedBlocking;
        failed_reasons_zh.push(format!(
            "【{scenario_name}】实时音频发生欠载丢帧：实测 {} 次，超过门禁上限 {} 次",
            sample.xrun_count, thresholds.max_xrun_count
        ));
    }

    if sample.nan_inf_count > thresholds.max_nan_inf_count {
        verdict = CertGateVerdict::FailedBlocking;
        failed_reasons_zh.push(format!(
            "【{scenario_name}】音频链路出现非数值或无穷大样本：实测 {} 个，超过门禁上限 {} 个",
            sample.nan_inf_count, thresholds.max_nan_inf_count
        ));
    }

    if !sample.rt_offline_max_abs_diff.is_finite()
        || sample.rt_offline_max_abs_diff < 0.0
        || sample.rt_offline_max_abs_diff > thresholds.max_rt_offline_abs_diff
    {
        verdict = CertGateVerdict::FailedBlocking;
        failed_reasons_zh.push(format!(
            "【{scenario_name}】实时与离线回放误差超标：实测 {:.3e}，超过门禁上限 {:.3e}",
            sample.rt_offline_max_abs_diff, thresholds.max_rt_offline_abs_diff
        ));
    }

    if sample.peak_frame_primitives > thresholds.max_frame_primitives {
        verdict = CertGateVerdict::FailedBlocking;
        failed_reasons_zh.push(format!(
            "【{scenario_name}】单帧界面图元数量超限：实测 {} 个，超过硬顶 {} 个",
            sample.peak_frame_primitives, thresholds.max_frame_primitives
        ));
    }

    if !sample.rt_cpu_percent_p99.is_finite()
        || sample.rt_cpu_percent_p99 < 0.0
        || sample.rt_cpu_percent_p99 > thresholds.max_rt_cpu_percent
    {
        verdict = CertGateVerdict::FailedBlocking;
        failed_reasons_zh.push(format!(
            "【{scenario_name}】实时音频处理器负载 P99 超标：实测 {:.1}%，超过门禁上限 {:.1}%",
            sample.rt_cpu_percent_p99, thresholds.max_rt_cpu_percent
        ));
    }

    if sample.peak_rss_mib > thresholds.max_rss_mib {
        verdict = CertGateVerdict::FailedBlocking;
        failed_reasons_zh.push(format!(
            "【{scenario_name}】峰值内存占用超标：实测 {} MiB，超过门禁上限 {} MiB",
            sample.peak_rss_mib, thresholds.max_rss_mib
        ));
    }

    if !sample.ui_fps_p01.is_finite() || sample.ui_fps_p01 < thresholds.min_ui_fps {
        verdict = CertGateVerdict::FailedBlocking;
        failed_reasons_zh.push(format!(
            "【{scenario_name}】界面最低帧率 P01 不达标：实测 {:.1} FPS，低于门禁下限 {:.1} FPS",
            sample.ui_fps_p01, thresholds.min_ui_fps
        ));
    }

    if sample.recovery_rto_ms > thresholds.max_recovery_rto_ms {
        verdict = CertGateVerdict::FailedBlocking;
        failed_reasons_zh.push(format!(
            "【{scenario_name}】异常崩溃恢复耗时超标：实测 {} ms，超过门禁上限 {} ms",
            sample.recovery_rto_ms, thresholds.max_recovery_rto_ms
        ));
    }

    if verdict == CertGateVerdict::FailedBlocking {
        return verdict;
    }

    let cpu_warning = sample.rt_cpu_percent_p99
        >= thresholds.max_rt_cpu_percent * WARNING_HIGH_UTILIZATION_RATIO_F32;
    let rss_warning = u64::from(sample.peak_rss_mib).saturating_mul(10)
        >= u64::from(thresholds.max_rss_mib).saturating_mul(9);
    let fps_warning =
        sample.ui_fps_p01 < thresholds.min_ui_fps * WARNING_LOW_FPS_HEADROOM_RATIO_F32;
    let primitives_warning = u64::from(sample.peak_frame_primitives).saturating_mul(10)
        >= u64::from(thresholds.max_frame_primitives).saturating_mul(9);
    let rto_warning = u64::from(sample.recovery_rto_ms).saturating_mul(10)
        >= u64::from(thresholds.max_recovery_rto_ms).saturating_mul(9);

    if cpu_warning || rss_warning || fps_warning || primitives_warning || rto_warning {
        CertGateVerdict::WarningDegraded
    } else {
        CertGateVerdict::CertifiedPass
    }
}

#[must_use]
pub fn evaluate_release_sla(
    thresholds: &ReleaseSlaThresholds,
    samples: &[StressTelemetrySample],
) -> ReleaseCertReport {
    let mut scenario_verdicts: BTreeMap<StressScenarioProfile, CertGateVerdict> = BTreeMap::new();
    let mut failed_reasons_zh: Vec<String> = Vec::new();

    if let Err(err) = thresholds.validate() {
        failed_reasons_zh.push(format!("发布门禁阈值配置无效：{err}"));
        let verdict = CertGateVerdict::FailedBlocking;
        let summary_fingerprint_u64 = ReleaseCertReport::compute_summary_fingerprint(
            RELEASE_CERT_SCHEMA_V1,
            verdict,
            &scenario_verdicts,
            &failed_reasons_zh,
        );
        return ReleaseCertReport {
            schema_version: RELEASE_CERT_SCHEMA_V1,
            verdict,
            scenario_verdicts,
            failed_reasons_zh,
            summary_fingerprint_u64,
        };
    }

    if samples.is_empty() {
        failed_reasons_zh.push("缺少压力测试遥测样本，无法签核发布门禁".to_owned());
        let verdict = CertGateVerdict::FailedBlocking;
        let summary_fingerprint_u64 = ReleaseCertReport::compute_summary_fingerprint(
            RELEASE_CERT_SCHEMA_V1,
            verdict,
            &scenario_verdicts,
            &failed_reasons_zh,
        );
        return ReleaseCertReport {
            schema_version: RELEASE_CERT_SCHEMA_V1,
            verdict,
            scenario_verdicts,
            failed_reasons_zh,
            summary_fingerprint_u64,
        };
    }

    let mut overall_verdict = CertGateVerdict::CertifiedPass;
    for sample in samples {
        let sample_verdict = evaluate_single_sample(thresholds, sample, &mut failed_reasons_zh);
        overall_verdict = overall_verdict.merge_worst(sample_verdict);
        scenario_verdicts
            .entry(sample.profile)
            .and_modify(|existing| *existing = existing.merge_worst(sample_verdict))
            .or_insert(sample_verdict);
    }

    let summary_fingerprint_u64 = ReleaseCertReport::compute_summary_fingerprint(
        RELEASE_CERT_SCHEMA_V1,
        overall_verdict,
        &scenario_verdicts,
        &failed_reasons_zh,
    );

    ReleaseCertReport {
        schema_version: RELEASE_CERT_SCHEMA_V1,
        verdict: overall_verdict,
        scenario_verdicts,
        failed_reasons_zh,
        summary_fingerprint_u64,
    }
}
