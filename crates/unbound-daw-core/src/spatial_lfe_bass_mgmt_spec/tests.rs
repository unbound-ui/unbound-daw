use super::*;

#[test]
fn default_51_config_validates_and_routes() {
    let cfg = default_config(SpeakerLayout::Surround51, 48_000.0).ok();
    assert!(cfg.is_some());
    let Some(cfg) = cfg else { return };
    assert!(validate_config(&cfg).is_ok());
    let routing = build_routing_matrix(&cfg).ok();
    assert!(routing.is_some());
    let Some(routing) = routing else { return };
    assert_eq!(routing.redirected_count, 5);
    assert_eq!(routing.entries.len(), 6);
    assert_eq!(routing.lfe_lowpass_hz, 120.0);
}

#[test]
fn rejects_layout_without_lfe() {
    let err = default_config(SpeakerLayout::Stereo20, 48_000.0).err();
    assert_eq!(err, Some(BassMgmtError::MissingLfeChannel));
    if let Some(e) = err {
        assert!(e.message_zh().contains("LFE"));
    }
}

#[test]
fn rejects_lfe_redirect_and_invalid_boundaries() {
    let Some(mut cfg) = default_config(SpeakerLayout::Surround51, 48_000.0).ok() else {
        return;
    };
    cfg.routes[3].redirect_to_lfe = true;
    assert_eq!(
        validate_config(&cfg).err(),
        Some(BassMgmtError::LfeChannelCannotRedirect)
    );

    cfg.routes[3].redirect_to_lfe = false;
    cfg.lfe_lowpass_hz = 70.0;
    assert!(matches!(
        validate_config(&cfg).err(),
        Some(BassMgmtError::InvalidLfeLowpassFrequency(_))
    ));

    cfg.lfe_lowpass_hz = 90.0;
    cfg.crossover_hz = 100.0;
    assert!(matches!(
        validate_config(&cfg).err(),
        Some(BassMgmtError::LfeLowpassBelowCrossover { .. })
    ));
}

#[test]
fn checks_plus_10db_lfe_gain_compensation() {
    let Some(mut cfg) = default_config(SpeakerLayout::Surround71, 48_000.0).ok() else {
        return;
    };
    let ok_res = check_lfe_gain_compensation(&cfg).ok();
    assert!(ok_res.is_some());
    let Some(ok_res) = ok_res else { return };
    assert!(ok_res.compliant);
    assert!((ok_res.actual_total_db - 10.0).abs() < 1.0e-9);
    assert!((ok_res.linear_multiplier - 3.162_277_660_168_379_5).abs() < 1.0e-6);

    cfg.lfe_trim_db = -1.5;
    let bad_res = check_lfe_gain_compensation(&cfg).ok();
    assert!(bad_res.is_some());
    let Some(bad_res) = bad_res else { return };
    assert!(!bad_res.compliant);
    assert!((bad_res.deviation_db + 1.5).abs() < 1.0e-9);
}

#[test]
fn computes_allpass_phase_alignment_and_samples() {
    let Some(mut cfg) = default_config(SpeakerLayout::Atmos714, 96_000.0).ok() else {
        return;
    };
    cfg.slope = CrossoverSlope::Lr24;
    cfg.manual_delay_ms = 2.5;
    let plan = compute_phase_alignment_plan(&cfg).ok();
    assert!(plan.is_some());
    let Some(plan) = plan else { return };
    assert_eq!(plan.allpass_sections, 2);
    assert_eq!(plan.phase_shift_deg, 360.0);
    assert!(plan.group_delay_ms > 5.0 && plan.group_delay_ms < 6.0);
    assert!(plan.total_delay_ms > 7.5 && plan.total_delay_ms < 8.5);
    assert!(plan.delay_samples > 700 && plan.delay_samples < 850);

    cfg.phase_align_enabled = false;
    cfg.manual_delay_ms = 1.0;
    let off = compute_phase_alignment_plan(&cfg).ok();
    assert!(off.is_some());
    let Some(off) = off else { return };
    assert_eq!(off.allpass_sections, 0);
    assert_eq!(off.group_delay_ms, 0.0);
    assert_eq!(off.delay_samples, 96);
}

#[test]
fn db_linear_roundtrip_and_nan_rejection() {
    let lin = db_to_linear(6.020_599_913_279_624).ok();
    assert!(lin.is_some());
    let Some(lin) = lin else { return };
    assert!((lin - 2.0).abs() < 1.0e-9);
    let back = linear_to_db(lin).ok();
    assert!(back.is_some());
    let Some(back) = back else { return };
    assert!((back - 6.020_599_913_279_624).abs() < 1.0e-9);
    assert!(matches!(
        db_to_linear(f64::NAN).err(),
        Some(BassMgmtError::NonFiniteValue(_))
    ));
    assert!(matches!(
        linear_to_db(0.0).err(),
        Some(BassMgmtError::InvalidLinearAmplitude(_))
    ));
}

#[test]
fn formats_summary_in_simplified_chinese() {
    let Some(cfg) = default_config(SpeakerLayout::Atmos514, 48_000.0).ok() else {
        return;
    };
    let Some(routing) = build_routing_matrix(&cfg).ok() else {
        return;
    };
    let Some(gain) = check_lfe_gain_compensation(&cfg).ok() else {
        return;
    };
    let Some(phase) = compute_phase_alignment_plan(&cfg).ok() else {
        return;
    };
    let summary = format_plan_summary_zh(&routing, &gain, &phase);
    assert!(summary.contains("5.1.4 全景声"));
    assert!(summary.contains("合规"));
    assert!(summary.contains("正相"));
}
