use super::{
    ClampAction, EnergyCompensationMode, MsNormalization, MsWidthConfig, MsWidthProfileRegistry,
    MsWidthSpecError, StereoSample, analyze_stereo, decode_ms, encode_ms, process_coupled_ms_width,
    solve_max_width_for_correlation,
};
use core::f64::consts::PI;

fn build_sine_pair(
    len: usize,
    sample_rate_hz: f64,
    freq_hz: f64,
    mid_amp: f64,
    side_amp: f64,
    side_phase: f64,
) -> Vec<StereoSample> {
    let mut out = Vec::with_capacity(len);
    for n in 0..len {
        let t = (n as f64) / sample_rate_hz;
        let mid = mid_amp * (2.0 * PI * freq_hz * t).sin();
        let side = side_amp * (2.0 * PI * freq_hz * t + side_phase).sin();
        out.push(StereoSample {
            left: mid + side,
            right: mid - side,
        });
    }
    out
}

#[test]
fn ms_roundtrip_both_normalizations() {
    let sample = StereoSample {
        left: 0.73,
        right: -0.41,
    };
    for norm in [MsNormalization::HalfSum, MsNormalization::EqualPower] {
        let ms = encode_ms(sample, norm);
        let decoded = decode_ms(ms, norm);
        assert!((decoded.left - sample.left).abs() < 1.0e-12);
        assert!((decoded.right - sample.right).abs() < 1.0e-12);
    }
}

#[test]
fn correlation_clamp_prevents_phase_inversion() {
    let samples = build_sine_pair(2_048, 48_000.0, 1_500.0, 0.5, 0.6, 0.0);
    let config = MsWidthConfig {
        normalization: MsNormalization::EqualPower,
        target_width: 2.5,
        min_correlation: 0.2,
        max_side_gain: 3.0,
        correlation_knee_width: 0.1,
        low_band_mono_hz: 120.0,
        low_band_side_retain: 0.0,
        coupling_strength: 0.4,
        sample_rate_hz: 48_000.0,
        compensation_mode: EnergyCompensationMode::PreserveTotalRms,
    };
    let result = process_coupled_ms_width(&samples, &config);
    assert!(result.is_ok());
    if let Ok(output) = result {
        assert!(output.report.post_metrics.correlation >= 0.2 - 1.0e-6);
        assert!(matches!(
            output.report.clamp_action,
            ClampAction::HardClampedToFloor
                | ClampAction::MonoCollapsed
                | ClampAction::SoftKneeReduced
        ));
    }
}

#[test]
fn low_band_mono_folding_reduces_sub_bass_side_energy() {
    let sr = 48_000.0;
    let sub_samples = build_sine_pair(8_192, sr, 50.0, 0.4, 0.35, PI * 0.5);
    let pre = analyze_stereo(&sub_samples, MsNormalization::EqualPower);
    assert!(pre.is_ok());
    let config = MsWidthConfig {
        target_width: 1.0,
        min_correlation: -0.5,
        low_band_mono_hz: 180.0,
        low_band_side_retain: 0.0,
        coupling_strength: 0.0,
        sample_rate_hz: sr,
        compensation_mode: EnergyCompensationMode::None,
        ..MsWidthConfig::default()
    };
    let processed = process_coupled_ms_width(&sub_samples, &config);
    assert!(processed.is_ok());
    if let (Ok(pre_m), Ok(out)) = (pre, processed) {
        assert!(out.report.folded_low_energy > 0.0);
        assert!(out.report.post_metrics.side_energy < pre_m.side_energy * 0.25);
        assert!(out.report.post_metrics.correlation > pre_m.correlation);
    }
}

#[test]
fn coupling_preserves_total_rms_energy_when_enabled() {
    let sr = 48_000.0;
    let mut mixed = build_sine_pair(4_096, sr, 80.0, 0.35, 0.25, 0.0);
    let highs = build_sine_pair(4_096, sr, 4_000.0, 0.35, 0.15, 0.0);
    for (m, h) in mixed.iter_mut().zip(highs.iter()) {
        m.left += h.left;
        m.right += h.right;
    }
    let config = MsWidthConfig {
        target_width: 1.3,
        min_correlation: 0.1,
        low_band_mono_hz: 150.0,
        low_band_side_retain: 0.0,
        coupling_strength: 0.8,
        sample_rate_hz: sr,
        compensation_mode: EnergyCompensationMode::PreserveTotalRms,
        ..MsWidthConfig::default()
    };
    let output = process_coupled_ms_width(&mixed, &config);
    assert!(output.is_ok());
    if let Ok(out) = output {
        let ratio = out.report.post_metrics.total_energy / out.report.pre_metrics.total_energy;
        assert!((ratio - 1.0).abs() < 1.0e-6);
        assert!(out.report.post_metrics.correlation >= 0.1 - 1.0e-6);
    }
}

#[test]
fn silence_buffer_bypasses_cleanly() {
    let samples = vec![
        StereoSample {
            left: 0.0,
            right: 0.0,
        };
        64
    ];
    let config = MsWidthConfig::default();
    let result = process_coupled_ms_width(&samples, &config);
    assert!(result.is_ok());
    if let Ok(out) = result {
        assert_eq!(out.report.clamp_action, ClampAction::SilenceBypass);
        assert!((out.report.compensation_gain - 1.0).abs() < 1.0e-12);
    }
}

#[test]
fn solve_max_width_matches_analytic_balanced_case() {
    let mid_e: f64 = 10.0;
    let side_e: f64 = 2.5;
    let min_corr: f64 = 0.25;
    let analytic = ((mid_e * (1.0 - min_corr)) / (side_e * (1.0 + min_corr))).sqrt();
    let solved = solve_max_width_for_correlation(mid_e, side_e, 0.0, min_corr, 4.0);
    assert!((solved - analytic).abs() < 1.0e-6);
}

#[test]
fn width_ellipse_reports_tilt_and_phase_inversion() {
    let mono = vec![
        StereoSample {
            left: 0.5,
            right: 0.5,
        };
        128
    ];
    let anti = vec![
        StereoSample {
            left: 0.5,
            right: -0.5,
        };
        128
    ];
    let mono_m = analyze_stereo(&mono, MsNormalization::EqualPower);
    let anti_m = analyze_stereo(&anti, MsNormalization::EqualPower);
    assert!(mono_m.is_ok() && anti_m.is_ok());
    if let (Ok(m), Ok(a)) = (mono_m, anti_m) {
        assert!((m.ellipse.tilt_degrees - 45.0).abs() < 1.0e-6);
        assert!(!m.ellipse.phase_inverted_dominant);
        assert!((a.ellipse.tilt_degrees + 45.0).abs() < 1.0e-6);
        assert!(a.ellipse.phase_inverted_dominant);
        assert!((m.ellipse.minor_axis).abs() < 1.0e-9);
    }
}

#[test]
fn validation_errors_are_simplified_chinese() {
    let bad = MsWidthConfig {
        target_width: 9.0,
        ..MsWidthConfig::default()
    };
    let err = bad.validate();
    assert!(err.is_err());
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("目标声场宽度"));
        assert!(msg.contains("超出允许范围"));
    }

    let bad_floor = MsWidthConfig {
        min_correlation: -1.5,
        ..MsWidthConfig::default()
    };
    let floor_err = bad_floor.validate();
    assert!(matches!(
        floor_err,
        Err(MsWidthSpecError::InvalidCorrelationFloor { .. })
    ));

    let empty = analyze_stereo(&[], MsNormalization::HalfSum);
    assert!(matches!(empty, Err(MsWidthSpecError::EmptyBuffer)));
}

#[test]
fn registry_supports_crud_lock_and_audit() {
    let mut reg = MsWidthProfileRegistry::new();
    let cfg = MsWidthConfig::default();
    assert!(
        reg.register("master-safe", cfg.clone(), &["母带", "兼容"])
            .is_ok()
    );
    assert!(matches!(
        reg.register("master-safe", cfg.clone(), &[]),
        Err(MsWidthSpecError::DuplicateProfileId { .. })
    ));
    assert!(reg.lock("master-safe").is_ok());
    assert!(matches!(
        reg.update("master-safe", cfg.clone()),
        Err(MsWidthSpecError::ProfileLocked { .. })
    ));
    assert!(matches!(
        reg.remove("master-safe"),
        Err(MsWidthSpecError::ProfileLocked { .. })
    ));

    let wide = MsWidthConfig {
        target_width: 1.8,
        min_correlation: -0.2,
        low_band_side_retain: 0.3,
        ..MsWidthConfig::default()
    };
    assert!(reg.register("fx-wide", wide, &["氛围"]).is_ok());
    let summary = reg.audit_summary();
    assert_eq!(summary.total_profiles, 2);
    assert_eq!(summary.locked_profiles, 1);
    assert_eq!(summary.mono_safe_profiles, 1);
    assert_eq!(summary.strict_bass_mono_profiles, 1);
    assert!(reg.remove("fx-wide").is_ok());
    assert!(reg.get("fx-wide").is_none());
}
