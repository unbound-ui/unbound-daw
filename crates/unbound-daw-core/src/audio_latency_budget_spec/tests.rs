use std::collections::BTreeMap;

use super::{
    AUDIO_LATENCY_BUDGET_SCHEMA_VERSION, AudioLatencyBudgetSpec, CallbackBudgetThresholds,
    DIGEST_PREFIX, DeviceLatencyComponents, LatencyBudgetError, MAX_PLUGIN_STAGES,
    MAX_SAFETY_MARGIN_FRAMES, PdcPluginStage, XRunRiskLevel,
};

fn sample_spec() -> AudioLatencyBudgetSpec {
    let mut metadata = BTreeMap::new();
    metadata.insert("driver".to_string(), "ASIO".to_string());
    metadata.insert("interface".to_string(), "StudioPro-8x8".to_string());

    AudioLatencyBudgetSpec {
        schema_version: AUDIO_LATENCY_BUDGET_SCHEMA_VERSION,
        profile_id: "studio-48k-128".to_string(),
        sample_rate_hz: 48_000,
        buffer_frames: 128,
        device_latency: DeviceLatencyComponents {
            driver_input_frames: 128,
            driver_output_frames: 128,
            adc_conversion_frames: 24,
            dac_conversion_frames: 24,
            safety_margin_frames: 32,
        },
        pdc_stages: vec![
            PdcPluginStage {
                stage_id: "eq-linear".to_string(),
                plugin_name: "线性相位均衡器".to_string(),
                latency_frames: 256,
                enabled: true,
                bypassed: false,
            },
            PdcPluginStage {
                stage_id: "limiter-tp".to_string(),
                plugin_name: "真峰值限幅器".to_string(),
                latency_frames: 64,
                enabled: true,
                bypassed: false,
            },
            PdcPluginStage {
                stage_id: "deesser-bypass".to_string(),
                plugin_name: "齿音消除器".to_string(),
                latency_frames: 48,
                enabled: true,
                bypassed: true,
            },
            PdcPluginStage {
                stage_id: "reverb-disabled".to_string(),
                plugin_name: "卷积混响".to_string(),
                latency_frames: 512,
                enabled: false,
                bypassed: false,
            },
        ],
        observed_callback_work_us: 1_200.0,
        thresholds: CallbackBudgetThresholds::default_commercial(),
        metadata,
    }
}

#[test]
fn evaluates_latency_breakdown_and_pdc_chain() -> Result<(), LatencyBudgetError> {
    let spec = sample_spec();
    let report = spec.evaluate()?;

    assert_eq!(report.input_path_frames, 152);
    assert_eq!(report.output_path_frames, 184);
    assert_eq!(report.pdc_effective_frames, 320);
    assert_eq!(report.total_round_trip_frames, 656);

    assert_eq!(report.active_stage_ids.len(), 2);
    assert!(report.active_stage_ids.contains("eq-linear"));
    assert!(report.active_stage_ids.contains("limiter-tp"));
    assert_eq!(
        report.pdc_stage_contributions_frames.get("deesser-bypass"),
        Some(&0)
    );
    assert_eq!(
        report.pdc_stage_contributions_frames.get("reverb-disabled"),
        Some(&0)
    );

    let expected_period_us = (128.0 * 1_000_000.0) / 48_000.0;
    assert!((report.callback_period_us - expected_period_us).abs() < 1e-6);
    assert_eq!(report.callback_utilization_bps, 4_500);
    assert_eq!(report.risk_level, XRunRiskLevel::Safe);
    assert_eq!(report.risk_level.as_str(), "safe");
    assert_eq!(report.risk_level.display_label_zh(), "安全");
    assert!((report.breakdown_ms.total_round_trip_ms - (656.0 * 1_000.0 / 48_000.0)).abs() < 1e-6);
    assert!(report.digest.starts_with(DIGEST_PREFIX));

    let report_json = report.to_canonical_json()?;
    assert!(report_json.contains("\"risk_level_zh\":\"安全\""));
    assert!(report_json.contains("\"total_round_trip_frames\":656"));
    Ok(())
}

#[test]
fn classifies_xrun_risk_levels_across_thresholds() -> Result<(), LatencyBudgetError> {
    let mut spec = sample_spec();

    spec.observed_callback_work_us = 1_000.0;
    assert_eq!(spec.evaluate()?.risk_level, XRunRiskLevel::Safe);

    spec.observed_callback_work_us = 1_500.0;
    assert_eq!(spec.evaluate()?.risk_level, XRunRiskLevel::Elevated);

    spec.observed_callback_work_us = 2_100.0;
    assert_eq!(spec.evaluate()?.risk_level, XRunRiskLevel::Critical);

    spec.observed_callback_work_us = 2_600.0;
    assert_eq!(spec.evaluate()?.risk_level, XRunRiskLevel::Overload);

    assert_eq!(XRunRiskLevel::from_str_code("safe")?, XRunRiskLevel::Safe);
    assert_eq!(
        XRunRiskLevel::from_str_code("elevated")?,
        XRunRiskLevel::Elevated
    );
    assert_eq!(
        XRunRiskLevel::from_str_code("critical")?,
        XRunRiskLevel::Critical
    );
    assert_eq!(
        XRunRiskLevel::from_str_code("overload")?,
        XRunRiskLevel::Overload
    );
    assert!(XRunRiskLevel::from_str_code("unknown").is_err());

    assert_eq!(XRunRiskLevel::Elevated.display_label_zh(), "偏高");
    assert_eq!(XRunRiskLevel::Critical.display_label_zh(), "危急");
    assert_eq!(XRunRiskLevel::Overload.display_label_zh(), "过载");
    Ok(())
}

#[test]
fn deterministic_json_roundtrip_and_signed_envelope_verification() -> Result<(), LatencyBudgetError>
{
    let spec = sample_spec();
    let json_a = spec.to_canonical_json()?;
    let decoded = AudioLatencyBudgetSpec::from_json(&json_a)?;
    let json_b = decoded.to_canonical_json()?;

    assert_eq!(spec, decoded);
    assert_eq!(json_a, json_b);
    assert_eq!(spec.compute_digest()?, decoded.compute_digest()?);

    let envelope = spec.to_signed_envelope_json()?;
    let verified = AudioLatencyBudgetSpec::from_signed_envelope_json(&envelope)?;
    assert_eq!(verified, spec);

    let tampered = envelope.replace("1200.000000", "1201.000000");
    let err = match AudioLatencyBudgetSpec::from_signed_envelope_json(&tampered) {
        Ok(_) => {
            return Err(LatencyBudgetError::InvalidJson {
                message: "篡改后的信封未触发摘要校验失败".to_string(),
            });
        }
        Err(e) => e,
    };
    assert!(matches!(err, LatencyBudgetError::DigestMismatch { .. }));
    assert!(err.to_string().contains("摘要校验失败"));
    Ok(())
}

#[test]
fn rejects_invalid_configurations_with_chinese_errors() {
    let mut bad_sr = sample_spec();
    bad_sr.sample_rate_hz = 22_050;
    let err_sr = bad_sr.validate();
    assert!(matches!(
        err_sr,
        Err(LatencyBudgetError::UnsupportedSampleRate {
            sample_rate_hz: 22_050
        })
    ));
    if let Err(e) = err_sr {
        assert!(e.to_string().contains("不支持的采样率"));
    }

    let mut bad_buf = sample_spec();
    bad_buf.buffer_frames = 96;
    assert!(matches!(
        bad_buf.validate(),
        Err(LatencyBudgetError::UnsupportedBufferSize { buffer_frames: 96 })
    ));

    let mut bad_margin = sample_spec();
    bad_margin.device_latency.safety_margin_frames = MAX_SAFETY_MARGIN_FRAMES + 1;
    assert!(matches!(
        bad_margin.validate(),
        Err(LatencyBudgetError::SafetyMarginOutOfRange { .. })
    ));

    let mut bad_work = sample_spec();
    bad_work.observed_callback_work_us = -1.0;
    assert!(matches!(
        bad_work.validate(),
        Err(LatencyBudgetError::NegativeDuration { .. })
    ));

    let mut nan_work = sample_spec();
    nan_work.observed_callback_work_us = f64::NAN;
    assert!(matches!(
        nan_work.validate(),
        Err(LatencyBudgetError::NonFiniteNumber { .. })
    ));

    let mut dup_stage = sample_spec();
    dup_stage.pdc_stages.push(PdcPluginStage {
        stage_id: "eq-linear".to_string(),
        plugin_name: "重复均衡器".to_string(),
        latency_frames: 16,
        enabled: true,
        bypassed: false,
    });
    assert!(matches!(
        dup_stage.validate(),
        Err(LatencyBudgetError::DuplicateStageId { .. })
    ));

    let mut too_many = sample_spec();
    too_many.pdc_stages.clear();
    for i in 0..=MAX_PLUGIN_STAGES {
        too_many.pdc_stages.push(PdcPluginStage {
            stage_id: format!("stage-{i}"),
            plugin_name: "测试插件".to_string(),
            latency_frames: 1,
            enabled: true,
            bypassed: false,
        });
    }
    assert!(matches!(
        too_many.validate(),
        Err(LatencyBudgetError::TooManyStages { .. })
    ));

    let mut bad_th = sample_spec();
    bad_th.thresholds.critical_pct_bps = 4_000;
    assert!(matches!(
        bad_th.validate(),
        Err(LatencyBudgetError::InvalidThresholdOrder { .. })
    ));

    let mut bad_ver = sample_spec();
    bad_ver.schema_version = 99;
    assert!(matches!(
        bad_ver.validate(),
        Err(LatencyBudgetError::UnsupportedSchemaVersion { version: 99 })
    ));
}

#[test]
fn rejects_duplicate_json_keys_and_trailing_tokens() {
    let dup_key = r#"{"schema_version":1,"schema_version":1}"#;
    let err_dup = AudioLatencyBudgetSpec::from_json(dup_key);
    assert!(matches!(
        err_dup,
        Err(LatencyBudgetError::InvalidJson { .. })
    ));
    if let Err(e) = err_dup {
        assert!(e.to_string().contains("重复键"));
    }

    let trailing = r#"{"a":1} trailing"#;
    assert!(matches!(
        AudioLatencyBudgetSpec::from_json(trailing),
        Err(LatencyBudgetError::InvalidJson { .. })
    ));
}
