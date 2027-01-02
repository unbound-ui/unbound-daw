use std::f64::consts::PI;

use super::{
    ChannelLinkMode, DetectionMode, EnvelopeBallisticsConfig, EnvelopeStage, GateState,
    MappingCurve, ModulationDirection, SidechainEnvelopeFollowerModulator, SidechainFilterConfig,
    SidechainFollowerConfig, SidechainFollowerError, StereoSample, TargetModulationRoute,
    ThresholdGateConfig, ZipperAuditThresholds,
};

fn make_route(
    route_id: &str,
    target_param_id: &str,
    direction: ModulationDirection,
    curve: MappingCurve,
) -> TargetModulationRoute {
    TargetModulationRoute {
        route_id: route_id.to_string(),
        target_param_id: target_param_id.to_string(),
        base_value: match direction {
            ModulationDirection::Forward => 0.2,
            ModulationDirection::InvertedDucking => 0.85,
        },
        min_value: 0.0,
        max_value: 1.0,
        depth: 0.7,
        direction,
        curve,
        smooth_ms: 8.0,
        max_slew_per_sample: 0.015,
        enabled: true,
    }
}

#[test]
fn config_and_route_validation_return_chinese_errors() {
    let mut bad_sr = SidechainFollowerConfig::default();
    bad_sr.sample_rate_hz = 1_000.0;
    let err = SidechainEnvelopeFollowerModulator::new(bad_sr);
    assert!(matches!(
        err,
        Err(SidechainFollowerError::InvalidSampleRate { .. })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("采样率无效"));
    }

    let mut bad_hybrid = SidechainFollowerConfig::default();
    bad_hybrid.detection_mode = DetectionMode::Hybrid { rms_weight: 1.5 };
    let err = SidechainEnvelopeFollowerModulator::new(bad_hybrid);
    assert!(matches!(
        err,
        Err(SidechainFollowerError::InvalidHybridWeight { .. })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("混合检波均方根权重无效"));
    }

    let mut bad_rms = SidechainFollowerConfig::default();
    bad_rms.rms_window_ms = 0.05;
    assert!(matches!(
        SidechainEnvelopeFollowerModulator::new(bad_rms),
        Err(SidechainFollowerError::InvalidRmsWindowMs { .. })
    ));

    let mut bad_attack = SidechainFollowerConfig::default();
    bad_attack.ballistics.attack_ms = 0.0;
    assert!(matches!(
        SidechainEnvelopeFollowerModulator::new(bad_attack),
        Err(SidechainFollowerError::InvalidBallistics { .. })
    ));

    let mut bad_hold = SidechainFollowerConfig::default();
    bad_hold.ballistics.hold_ms = -1.0;
    assert!(matches!(
        SidechainEnvelopeFollowerModulator::new(bad_hold),
        Err(SidechainFollowerError::InvalidBallistics { .. })
    ));

    let mut bad_release = SidechainFollowerConfig::default();
    bad_release.ballistics.release_ms = 0.2;
    assert!(matches!(
        SidechainEnvelopeFollowerModulator::new(bad_release),
        Err(SidechainFollowerError::InvalidBallistics { .. })
    ));

    let mut bad_bp = SidechainFollowerConfig::default();
    bad_bp.filter = SidechainFilterConfig::BandPass {
        low_cut_hz: 1_200.0,
        high_cut_hz: 600.0,
        q: 1.0,
    };
    let err = SidechainEnvelopeFollowerModulator::new(bad_bp);
    assert!(matches!(
        err,
        Err(SidechainFollowerError::InvalidBandPassRange { .. })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("带通频率范围无效"));
    }

    let mut bad_cutoff = SidechainFollowerConfig::default();
    bad_cutoff.filter = SidechainFilterConfig::LowPass {
        cutoff_hz: 24_000.0,
        q: 0.707,
    };
    assert!(matches!(
        SidechainEnvelopeFollowerModulator::new(bad_cutoff),
        Err(SidechainFollowerError::InvalidFilterCutoff { .. })
    ));

    let mut bad_q = SidechainFollowerConfig::default();
    bad_q.filter = SidechainFilterConfig::HighPass {
        cutoff_hz: 120.0,
        q: 30.0,
    };
    assert!(matches!(
        SidechainEnvelopeFollowerModulator::new(bad_q),
        Err(SidechainFollowerError::InvalidFilterQ { .. })
    ));

    let mut bad_gate = SidechainFollowerConfig::default();
    bad_gate.gate.close_threshold_db = -10.0;
    bad_gate.gate.open_threshold_db = -20.0;
    assert!(matches!(
        SidechainEnvelopeFollowerModulator::new(bad_gate),
        Err(SidechainFollowerError::InvalidThresholdRange { .. })
    ));

    let mut bad_knee = SidechainFollowerConfig::default();
    bad_knee.gate.knee_width_db = 48.0;
    assert!(matches!(
        SidechainEnvelopeFollowerModulator::new(bad_knee),
        Err(SidechainFollowerError::InvalidKneeWidth { .. })
    ));

    let mut bad_audit = SidechainFollowerConfig::default();
    bad_audit.audit.max_step_delta = 0.0;
    assert!(matches!(
        SidechainEnvelopeFollowerModulator::new(bad_audit),
        Err(SidechainFollowerError::InvalidAuditThresholds { .. })
    ));

    let mut modulator =
        match SidechainEnvelopeFollowerModulator::new(SidechainFollowerConfig::default()) {
            Ok(m) => m,
            Err(e) => {
                assert!(e.to_string().is_empty());
                return;
            }
        };

    let empty_id_route = make_route(
        "",
        "filter.cutoff",
        ModulationDirection::Forward,
        MappingCurve::Linear,
    );
    assert!(matches!(
        modulator.add_route(empty_id_route),
        Err(SidechainFollowerError::InvalidRouteId)
    ));

    let mut bad_range = make_route(
        "r1",
        "filter.cutoff",
        ModulationDirection::Forward,
        MappingCurve::Linear,
    );
    bad_range.base_value = 1.5;
    assert!(matches!(
        modulator.add_route(bad_range),
        Err(SidechainFollowerError::InvalidTargetRange { .. })
    ));

    let mut bad_depth = make_route(
        "r1",
        "filter.cutoff",
        ModulationDirection::Forward,
        MappingCurve::Linear,
    );
    bad_depth.depth = 1.4;
    assert!(matches!(
        modulator.add_route(bad_depth),
        Err(SidechainFollowerError::InvalidRouteParameter { .. })
    ));

    let bad_curve = make_route(
        "r1",
        "filter.cutoff",
        ModulationDirection::Forward,
        MappingCurve::Stepped { levels: 1 },
    );
    assert!(matches!(
        modulator.add_route(bad_curve),
        Err(SidechainFollowerError::InvalidCurveParameter { .. })
    ));

    let good_route = make_route(
        "r1",
        "filter.cutoff",
        ModulationDirection::Forward,
        MappingCurve::Linear,
    );
    assert!(modulator.add_route(good_route.clone()).is_ok());
    assert!(matches!(
        modulator.add_route(good_route),
        Err(SidechainFollowerError::DuplicateRouteId { .. })
    ));
    assert!(matches!(
        modulator.remove_route("missing"),
        Err(SidechainFollowerError::RouteNotFound { .. })
    ));
    assert!(matches!(
        modulator.set_route_enabled("missing", false),
        Err(SidechainFollowerError::RouteNotFound { .. })
    ));
}

#[test]
fn hybrid_peak_rms_detection_blends_transient_and_energy() {
    let make_mod = |mode: DetectionMode| -> Result<SidechainEnvelopeFollowerModulator, SidechainFollowerError> {
        let cfg = SidechainFollowerConfig {
            sample_rate_hz: 48_000.0,
            detection_mode: mode,
            rms_window_ms: 10.0,
            channel_link: ChannelLinkMode::MonoSum,
            filter: SidechainFilterConfig::Bypass,
            ballistics: EnvelopeBallisticsConfig {
                attack_ms: 0.1,
                hold_ms: 0.0,
                release_ms: 50.0,
                retrigger_on_peak: true,
            },
            gate: ThresholdGateConfig {
                open_threshold_db: -60.0,
                close_threshold_db: -66.0,
                knee_width_db: 0.0,
                ceiling_db: 0.0,
            },
            audit: ZipperAuditThresholds::default(),
        };
        SidechainEnvelopeFollowerModulator::new(cfg)
    };

    let (mut peak_m, mut rms_m, mut hybrid_m) = match (
        make_mod(DetectionMode::Peak),
        make_mod(DetectionMode::Rms),
        make_mod(DetectionMode::Hybrid { rms_weight: 0.5 }),
    ) {
        (Ok(a), Ok(b), Ok(c)) => (a, b, c),
        _ => {
            assert!(false);
            return;
        }
    };

    let mut impulse_train = vec![StereoSample::mono(0.0); 480];
    impulse_train[100] = StereoSample::mono(1.0);
    let mut peak_at_hit = 0.0;
    let mut rms_at_hit = 0.0;
    let mut hybrid_at_hit = 0.0;
    for (idx, s) in impulse_train.into_iter().enumerate() {
        let po = peak_m.process_sample(s.clone());
        let ro = rms_m.process_sample(s.clone());
        let ho = hybrid_m.process_sample(s);
        if idx == 100 {
            peak_at_hit = po.detector_level;
            rms_at_hit = ro.detector_level;
            hybrid_at_hit = ho.detector_level;
        }
    }

    assert!((peak_at_hit - 1.0).abs() < 1.0e-6);
    assert!(rms_at_hit < 0.25);
    let expected_hybrid = 0.5 * peak_at_hit + 0.5 * rms_at_hit;
    assert!((hybrid_at_hit - expected_hybrid).abs() < 1.0e-9);
    assert!(peak_at_hit > hybrid_at_hit && hybrid_at_hit > rms_at_hit);
}

#[test]
fn sidechain_highpass_and_lowpass_bandpass_attenuate_out_of_band_energy() {
    let sr = 48_000.0;
    let make_sine = |freq_hz: f64, frames: usize| -> Vec<StereoSample> {
        (0..frames)
            .map(|i| {
                let phase = 2.0 * PI * freq_hz * (i as f64) / sr;
                StereoSample::mono(phase.sin())
            })
            .collect()
    };

    let low_sine = make_sine(50.0, 2_400);
    let mid_sine = make_sine(1_000.0, 2_400);
    let high_sine = make_sine(9_000.0, 2_400);

    let mut hp_cfg = SidechainFollowerConfig::default();
    hp_cfg.filter = SidechainFilterConfig::HighPass {
        cutoff_hz: 400.0,
        q: 0.707,
    };
    let mut hp = match SidechainEnvelopeFollowerModulator::new(hp_cfg) {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let hp_low = hp.process_block(&low_sine).peak_envelope_linear;
    hp.reset();
    let hp_mid = hp.process_block(&mid_sine).peak_envelope_linear;
    assert!(hp_low < hp_mid * 0.25);

    let mut bp_cfg = SidechainFollowerConfig::default();
    bp_cfg.filter = SidechainFilterConfig::BandPass {
        low_cut_hz: 400.0,
        high_cut_hz: 2_500.0,
        q: 0.707,
    };
    let mut bp = match SidechainEnvelopeFollowerModulator::new(bp_cfg) {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let bp_low = bp.process_block(&low_sine).peak_envelope_linear;
    bp.reset();
    let bp_mid = bp.process_block(&mid_sine).peak_envelope_linear;
    bp.reset();
    let bp_high = bp.process_block(&high_sine).peak_envelope_linear;
    assert!(bp_mid > bp_low * 3.0);
    assert!(bp_mid > bp_high * 2.5);
}

#[test]
fn attack_hold_release_stage_transitions_and_retrigger() {
    let cfg = SidechainFollowerConfig {
        sample_rate_hz: 10_000.0,
        detection_mode: DetectionMode::Peak,
        rms_window_ms: 5.0,
        channel_link: ChannelLinkMode::MaxAbs,
        filter: SidechainFilterConfig::Bypass,
        ballistics: EnvelopeBallisticsConfig {
            attack_ms: 1.0,
            hold_ms: 5.0,
            release_ms: 20.0,
            retrigger_on_peak: true,
        },
        gate: ThresholdGateConfig::default(),
        audit: ZipperAuditThresholds::default(),
    };
    let mut m = match SidechainEnvelopeFollowerModulator::new(cfg) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut saw_attack = false;
    let mut saw_hold = false;
    let mut saw_release = false;

    for _ in 0..30 {
        let out = m.process_sample(StereoSample::mono(0.9));
        if out.stage == EnvelopeStage::Attack {
            saw_attack = true;
        }
    }
    let env_after_attack = m.capture_snapshot().envelope_linear;
    assert!(saw_attack);
    assert!(env_after_attack > 0.7);

    for _ in 0..45 {
        let out = m.process_sample(StereoSample::mono(0.0));
        if out.stage == EnvelopeStage::Hold {
            saw_hold = true;
        }
    }
    let env_during_hold = m.capture_snapshot().envelope_linear;
    assert!(saw_hold);
    assert!((env_during_hold - env_after_attack).abs() < 1.0e-9);

    for _ in 0..60 {
        let out = m.process_sample(StereoSample::mono(0.0));
        if out.stage == EnvelopeStage::Release {
            saw_release = true;
        }
    }
    let env_after_release = m.capture_snapshot().envelope_linear;
    assert!(saw_release);
    assert!(env_after_release < env_during_hold);

    let retriggered = m.process_sample(StereoSample::mono(1.0));
    assert_eq!(retriggered.stage, EnvelopeStage::Attack);
    assert!(retriggered.envelope_linear > env_after_release);
}

#[test]
fn hysteresis_threshold_gate_and_forward_vs_ducking_curves() {
    let cfg = SidechainFollowerConfig {
        sample_rate_hz: 48_000.0,
        detection_mode: DetectionMode::Peak,
        rms_window_ms: 5.0,
        channel_link: ChannelLinkMode::LeftOnly,
        filter: SidechainFilterConfig::Bypass,
        ballistics: EnvelopeBallisticsConfig {
            attack_ms: 0.2,
            hold_ms: 0.0,
            release_ms: 10.0,
            retrigger_on_peak: true,
        },
        gate: ThresholdGateConfig {
            open_threshold_db: -20.0,
            close_threshold_db: -26.0,
            knee_width_db: 4.0,
            ceiling_db: 0.0,
        },
        audit: ZipperAuditThresholds::default(),
    };
    let mut m = match SidechainEnvelopeFollowerModulator::new(cfg) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    assert!(
        m.add_route(make_route(
            "fwd_exp",
            "synth.cutoff",
            ModulationDirection::Forward,
            MappingCurve::Exponential { power: 2.0 },
        ))
        .is_ok()
    );
    assert!(
        m.add_route(make_route(
            "duck_log",
            "bass.gain",
            ModulationDirection::InvertedDucking,
            MappingCurve::Logarithmic { steepness: 8.0 },
        ))
        .is_ok()
    );
    assert!(
        m.add_route(make_route(
            "fwd_scurve",
            "fx.mix",
            ModulationDirection::Forward,
            MappingCurve::SCurve { tension: 2.0 },
        ))
        .is_ok()
    );
    assert!(
        m.add_route(make_route(
            "duck_step",
            "pad.level",
            ModulationDirection::InvertedDucking,
            MappingCurve::Stepped { levels: 5 },
        ))
        .is_ok()
    );

    let below_open = 10.0_f64.powf(-23.0 / 20.0);
    for _ in 0..400 {
        let out = m.process_sample(StereoSample::new(below_open, 0.0));
        assert_eq!(out.gate_state, GateState::Closed);
        assert!((out.gated_normalized - 0.0).abs() < 1.0e-12);
    }

    let strong = 0.8;
    let mut opened_out = None;
    for _ in 0..1_200 {
        opened_out = Some(m.process_sample(StereoSample::new(strong, 0.0)));
    }
    let opened = match opened_out {
        Some(v) => v,
        None => {
            assert!(false);
            return;
        }
    };
    assert_eq!(opened.gate_state, GateState::Open);
    assert!(opened.gated_normalized > 0.7);
    if let Some(fwd) = opened.routes.get("fwd_exp") {
        assert!(fwd.smoothed_value > 0.25);
    } else {
        assert!(false);
    }
    if let Some(duck) = opened.routes.get("duck_log") {
        assert!(duck.smoothed_value < 0.75);
    } else {
        assert!(false);
    }

    for _ in 0..400 {
        let out = m.process_sample(StereoSample::new(below_open, 0.0));
        assert_eq!(out.gate_state, GateState::Open);
    }

    for _ in 0..2_000 {
        let _ = m.process_sample(StereoSample::mono(0.0));
    }
    assert_eq!(m.capture_snapshot().gate_state, GateState::Closed);
}

#[test]
fn anti_zipper_audit_detects_step_jump_and_slew_smoothing_eliminates_it() {
    let base_cfg = SidechainFollowerConfig {
        sample_rate_hz: 48_000.0,
        detection_mode: DetectionMode::Peak,
        rms_window_ms: 5.0,
        channel_link: ChannelLinkMode::RightOnly,
        filter: SidechainFilterConfig::Bypass,
        ballistics: EnvelopeBallisticsConfig {
            attack_ms: 0.05,
            hold_ms: 0.0,
            release_ms: 2.0,
            retrigger_on_peak: true,
        },
        gate: ThresholdGateConfig {
            open_threshold_db: -40.0,
            close_threshold_db: -44.0,
            knee_width_db: 0.0,
            ceiling_db: 0.0,
        },
        audit: ZipperAuditThresholds {
            max_step_delta: 0.01,
            reversal_epsilon: 1.0e-4,
            max_reversals_per_block: 4,
        },
    };

    let mut m = match SidechainEnvelopeFollowerModulator::new(base_cfg) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut raw_route = make_route(
        "unsmoothed",
        "gain.raw",
        ModulationDirection::Forward,
        MappingCurve::Linear,
    );
    raw_route.smooth_ms = 0.0;
    raw_route.max_slew_per_sample = 1.0;
    assert!(m.add_route(raw_route).is_ok());

    let mut safe_route = make_route(
        "smoothed",
        "gain.safe",
        ModulationDirection::Forward,
        MappingCurve::Linear,
    );
    safe_route.smooth_ms = 12.0;
    safe_route.max_slew_per_sample = 0.005;
    assert!(m.add_route(safe_route).is_ok());

    let mut samples = Vec::new();
    for i in 0..400 {
        let v = if (i / 20) % 2 == 0 { 0.95 } else { 0.0 };
        samples.push(StereoSample::new(0.0, v));
    }

    let summary = m.process_block(&samples);
    assert_eq!(summary.frames_processed, 400);
    assert!(!summary.all_routes_zipper_free);

    if let Some(bad) = summary.route_audits.get("unsmoothed") {
        assert!(!bad.is_zipper_free);
        assert!(bad.zipper_step_violations > 0);
        assert!(!bad.diagnostics.is_empty());
        assert!(bad.diagnostics[0].contains("超限单步跳变"));
    } else {
        assert!(false);
    }

    if let Some(good) = summary.route_audits.get("smoothed") {
        assert!(good.is_zipper_free);
        assert_eq!(good.zipper_step_violations, 0);
        assert!(good.max_observed_step_delta <= 0.005 + 1.0e-12);
    } else {
        assert!(false);
    }

    let report = m.diagnostics_summary();
    assert!(report.headline.contains("侧链包络跟随调制器运行报告"));
    assert!(report.zipper_summary.contains("触发拉链或抖动告警"));
}

#[test]
fn non_finite_sanitization_channel_links_config_update_and_snapshot_determinism() {
    let mut cfg = SidechainFollowerConfig::default();
    cfg.channel_link = ChannelLinkMode::SideOnly;
    let mut m = match SidechainEnvelopeFollowerModulator::new(cfg) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(m.config(), cfg);

    assert!(
        m.add_route(make_route(
            "duck_main",
            "bus.main.gain",
            ModulationDirection::InvertedDucking,
            MappingCurve::Linear,
        ))
        .is_ok()
    );
    assert!(m.route_ids().contains("duck_main"));

    let s1 = m.process_sample(StereoSample::new(f64::NAN, f64::INFINITY));
    assert!(s1.envelope_linear.is_finite());
    assert_eq!(s1.detector_level, 0.0);

    let s2 = m.process_sample(StereoSample::new(1.0e-35, -1.0e-35));
    assert_eq!(s2.filtered_key_sample, 0.0);

    let s3 = m.process_sample(StereoSample::new(0.5, -0.5));
    assert!(s3.filtered_key_sample.abs() > 0.0);

    let snap = m.capture_snapshot();
    assert!(m.verify_snapshot(&snap));
    assert_eq!(snap.non_finite_sanitized, 2);
    assert!(snap.denormal_flushes >= 2);
    assert!(snap.active_route_ids.contains("duck_main"));

    assert!(m.set_route_enabled("duck_main", false).is_ok());
    let disabled_snap = m.capture_snapshot();
    assert!(!disabled_snap.active_route_ids.contains("duck_main"));
    assert!(!m.verify_snapshot(&snap));

    let mut updated = cfg;
    updated.channel_link = ChannelLinkMode::MidOnly;
    updated.filter = SidechainFilterConfig::LowPass {
        cutoff_hz: 2_000.0,
        q: 0.707,
    };
    assert!(m.update_config(updated).is_ok());
    assert_eq!(m.config(), updated);

    let audits = m.audit_routes();
    assert!(audits.contains_key("duck_main"));
    let diag = m.diagnostics_summary();
    assert!(diag.filter_summary.contains("二阶低通"));
    assert!(diag.warnings.iter().any(|w| w.contains("非有限采样值")));

    let removed = m.remove_route("duck_main");
    assert!(removed.is_ok());
    assert!(m.route_ids().is_empty());
}
