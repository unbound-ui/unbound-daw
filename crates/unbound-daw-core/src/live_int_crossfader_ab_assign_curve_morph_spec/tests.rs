use super::{
    CrossfaderBus, CrossfaderCurveKind, CrossfaderMorphConfig, CrossfaderSpecError, HotSwitchMode,
    HotSwitchRequest, LiveCrossfaderRegistry, evaluate_crossfader_gains, evaluate_single_curve,
    validate_config,
};

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn equal_power_preserves_energy_across_positions() {
    let mut cfg = CrossfaderMorphConfig::default_live();
    cfg.primary_curve = CrossfaderCurveKind::EqualPower;
    for step in 0..=20 {
        cfg.position = (step as f64) / 20.0;
        let gains = evaluate_crossfader_gains(&cfg);
        assert!(gains.is_ok());
        if let Ok(g) = gains {
            assert!(approx_eq(g.energy_sum, 1.0, 1e-9));
            assert!(g.peak_gain <= 1.0 + 1e-9);
        }
    }
}

#[test]
fn linear_curve_preserves_sum_across_positions() {
    let mut cfg = CrossfaderMorphConfig::default_live();
    cfg.primary_curve = CrossfaderCurveKind::Linear;
    cfg.position = 0.3;
    let gains = evaluate_crossfader_gains(&cfg);
    assert!(gains.is_ok());
    if let Ok(g) = gains {
        assert!(approx_eq(g.gain_a, 0.7, 1e-9));
        assert!(approx_eq(g.gain_b, 0.3, 1e-9));
        assert!(approx_eq(g.linear_sum, 1.0, 1e-9));
    }
}

#[test]
fn sharp_cut_keeps_full_gain_in_center_zone() {
    let center = evaluate_single_curve(0.5, CrossfaderCurveKind::SharpCut, 0.1, 6.0, 2.0);
    assert!(center.is_ok());
    if let Ok((ga, gb)) = center {
        assert!(approx_eq(ga, 1.0, 1e-9));
        assert!(approx_eq(gb, 1.0, 1e-9));
    }

    let edge = evaluate_single_curve(0.0, CrossfaderCurveKind::SharpCut, 0.1, 6.0, 2.0);
    assert!(edge.is_ok());
    if let Ok((ga, gb)) = edge {
        assert!(approx_eq(ga, 1.0, 1e-9));
        assert!(approx_eq(gb, 0.0, 1e-9));
    }
}

#[test]
fn smooth_dip_attenuates_center_gain() {
    let dip = evaluate_single_curve(0.5, CrossfaderCurveKind::SmoothDip, 0.1, 6.0, 1.0);
    let ep = evaluate_single_curve(0.5, CrossfaderCurveKind::EqualPower, 0.1, 6.0, 1.0);
    assert!(dip.is_ok() && ep.is_ok());
    if let (Ok((da, db)), Ok((ea, eb))) = (dip, ep) {
        assert!(da < ea);
        assert!(db < eb);
        assert!(approx_eq(da, db, 1e-9));
    }
}

#[test]
fn constant_power_s_curve_endpoints_and_center() {
    let left = evaluate_single_curve(0.0, CrossfaderCurveKind::ConstantPowerS, 0.1, 6.0, 1.0);
    let mid = evaluate_single_curve(0.5, CrossfaderCurveKind::ConstantPowerS, 0.1, 6.0, 1.0);
    let right = evaluate_single_curve(1.0, CrossfaderCurveKind::ConstantPowerS, 0.1, 6.0, 1.0);
    assert!(left.is_ok() && mid.is_ok() && right.is_ok());
    if let (Ok((la, lb)), Ok((ma, mb)), Ok((ra, rb))) = (left, mid, right) {
        assert!(approx_eq(la, 1.0, 1e-9) && approx_eq(lb, 0.0, 1e-9));
        assert!(approx_eq(ma * ma + mb * mb, 1.0, 1e-9));
        assert!(approx_eq(ra, 0.0, 1e-9) && approx_eq(rb, 1.0, 1e-9));
    }
}

#[test]
fn morph_blend_interpolates_primary_and_secondary_curves() {
    let mut cfg = CrossfaderMorphConfig::default_live();
    cfg.position = 0.5;
    cfg.primary_curve = CrossfaderCurveKind::EqualPower;
    cfg.secondary_curve = CrossfaderCurveKind::SharpCut;
    cfg.morph_alpha = 0.0;
    let g0 = evaluate_crossfader_gains(&cfg);
    cfg.morph_alpha = 1.0;
    let g1 = evaluate_crossfader_gains(&cfg);
    cfg.morph_alpha = 0.5;
    let g_mid = evaluate_crossfader_gains(&cfg);

    assert!(g0.is_ok() && g1.is_ok() && g_mid.is_ok());
    if let (Ok(a), Ok(b), Ok(m)) = (g0, g1, g_mid) {
        assert!(approx_eq(m.gain_a, (a.gain_a + b.gain_a) * 0.5, 1e-9));
        assert!(approx_eq(m.gain_b, (a.gain_b + b.gain_b) * 0.5, 1e-9));
    }
}

#[test]
fn reverse_polarity_swaps_a_and_b() {
    let mut cfg = CrossfaderMorphConfig::default_live();
    cfg.position = 0.25;
    cfg.reverse_polarity = false;
    let normal = evaluate_crossfader_gains(&cfg);
    cfg.reverse_polarity = true;
    let rev = evaluate_crossfader_gains(&cfg);
    assert!(normal.is_ok() && rev.is_ok());
    if let (Ok(n), Ok(r)) = (normal, rev) {
        assert!(approx_eq(n.gain_a, r.gain_b, 1e-9));
        assert!(approx_eq(n.gain_b, r.gain_a, 1e-9));
    }
}

#[test]
fn validation_rejects_invalid_config_and_uses_chinese_errors() {
    let mut cfg = CrossfaderMorphConfig::default_live();
    cfg.position = 1.5;
    let err = validate_config(&cfg);
    assert!(matches!(err, Err(CrossfaderSpecError::InvalidPosition(_))));
    if let Err(e) = err {
        let msg = format!("{}", e);
        assert!(msg.contains("交叉推子位置"));
    }

    let mut cfg2 = CrossfaderMorphConfig::default_live();
    cfg2.sample_rate_hz = 0;
    let err2 = validate_config(&cfg2);
    assert!(matches!(
        err2,
        Err(CrossfaderSpecError::InvalidSampleRate(0))
    ));
    if let Err(e) = err2 {
        let msg = format!("{}", e);
        assert!(msg.contains("采样率"));
    }

    let mut cfg3 = CrossfaderMorphConfig::default_live();
    cfg3.morph_alpha = f64::NAN;
    assert!(matches!(
        validate_config(&cfg3),
        Err(CrossfaderSpecError::NonFiniteParameter("morph_alpha"))
    ));
}

#[test]
fn registry_immediate_and_locked_hot_switch() {
    let cfg = CrossfaderMorphConfig::default_live();
    let reg_res = LiveCrossfaderRegistry::new(cfg);
    assert!(reg_res.is_ok());
    if let Ok(mut reg) = reg_res {
        assert!(reg.register_channel(10, CrossfaderBus::BusA).is_ok());
        assert!(matches!(
            reg.register_channel(10, CrossfaderBus::BusB),
            Err(CrossfaderSpecError::DuplicateChannel(10))
        ));
        assert!(reg.set_channel_lock(10, true).is_ok());

        let req = HotSwitchRequest {
            channel_id: 10,
            target_bus: CrossfaderBus::BusB,
            mode: HotSwitchMode::Immediate,
            ramp_ms: 0.0,
            quantize_samples: 0,
            force_unlock: false,
        };
        assert!(matches!(
            reg.apply_hot_switch(&req),
            Err(CrossfaderSpecError::ChannelLocked(10))
        ));

        let mut forced = req;
        forced.force_unlock = true;
        let plan = reg.apply_hot_switch(&forced);
        assert!(plan.is_ok());
        if let Some(rec) = reg.channel(10) {
            assert_eq!(rec.assigned_bus, CrossfaderBus::BusB);
            assert!(!rec.locked);
        }
        assert_eq!(reg.audit_log().len(), 1);
    }
}

#[test]
fn registry_ramp_crossfade_advances_smoothly_to_completion() {
    let cfg = CrossfaderMorphConfig::default_live();
    let reg_res = LiveCrossfaderRegistry::new(cfg);
    assert!(reg_res.is_ok());
    if let Ok(mut reg) = reg_res {
        assert!(reg.register_channel(1, CrossfaderBus::BusA).is_ok());
        let req = HotSwitchRequest {
            channel_id: 1,
            target_bus: CrossfaderBus::BusB,
            mode: HotSwitchMode::RampCrossfade,
            ramp_ms: 10.0,
            quantize_samples: 0,
            force_unlock: false,
        };
        let plan = reg.apply_hot_switch(&req);
        assert!(plan.is_ok());
        if let Ok(p) = plan {
            assert_eq!(p.ramp_samples, 480);
            assert!(p.estimated_click_risk_db <= -60.0);
        }

        let mid_done = reg.advance_samples(240);
        assert!(mid_done.is_ok());
        if let Ok(done) = mid_done {
            assert!(done.is_empty());
        }
        if let Some(rec) = reg.channel(1) {
            assert!(rec.transition_active);
            assert!(approx_eq(
                rec.gain_a * rec.gain_a + rec.gain_b * rec.gain_b,
                1.0,
                1e-9
            ));
        }

        let final_done = reg.advance_samples(240);
        assert!(final_done.is_ok());
        if let Ok(done) = final_done {
            assert_eq!(done, vec![1]);
        }
        if let Some(rec) = reg.channel(1) {
            assert!(!rec.transition_active);
            assert_eq!(rec.assigned_bus, CrossfaderBus::BusB);
            assert!(approx_eq(rec.gain_a, 0.0, 1e-9));
            assert!(approx_eq(rec.gain_b, 1.0, 1e-9));
        }
    }
}

#[test]
fn registry_quantized_beat_switch_waits_then_ramps() {
    let cfg = CrossfaderMorphConfig::default_live();
    let reg_res = LiveCrossfaderRegistry::new(cfg);
    assert!(reg_res.is_ok());
    if let Ok(mut reg) = reg_res {
        assert!(reg.register_channel(2, CrossfaderBus::Bypass).is_ok());
        let req = HotSwitchRequest {
            channel_id: 2,
            target_bus: CrossfaderBus::BusA,
            mode: HotSwitchMode::QuantizedBeat,
            ramp_ms: 5.0,
            quantize_samples: 1000,
            force_unlock: false,
        };
        assert!(reg.apply_hot_switch(&req).is_ok());
        let wait_step = reg.advance_samples(600);
        assert!(wait_step.is_ok());
        if let Some(rec) = reg.channel(2) {
            assert_eq!(rec.pending_bus, Some(CrossfaderBus::BusA));
            assert_eq!(rec.pending_remaining_samples, 400);
        }

        let enter_ramp = reg.advance_samples(520);
        assert!(enter_ramp.is_ok());
        if let Some(rec) = reg.channel(2) {
            assert!(rec.pending_bus.is_none());
            assert!(rec.transition_active);
            assert_eq!(rec.active_ramp_elapsed_samples, 120);
        }

        let finish = reg.advance_samples(120);
        assert!(finish.is_ok());
        if let Ok(done) = finish {
            assert_eq!(done, vec![2]);
        }
    }
}

#[test]
fn registry_summary_and_reset_skip_locked_channels() {
    let cfg = CrossfaderMorphConfig::default_live();
    let reg_res = LiveCrossfaderRegistry::new(cfg);
    assert!(reg_res.is_ok());
    if let Ok(mut reg) = reg_res {
        assert!(reg.register_channel(1, CrossfaderBus::BusA).is_ok());
        assert!(reg.register_channel(2, CrossfaderBus::BusB).is_ok());
        assert!(reg.register_channel(3, CrossfaderBus::Bypass).is_ok());
        assert!(reg.set_channel_lock(2, true).is_ok());
        assert!(
            reg.set_morph(
                CrossfaderCurveKind::EqualPower,
                CrossfaderCurveKind::Linear,
                0.25
            )
            .is_ok()
        );

        let moved = reg.reset_all_to_bypass(0.0);
        assert!(moved.is_ok());
        if let Ok(n) = moved {
            assert_eq!(n, 1);
        }

        let sum = reg.summary();
        assert!(sum.is_ok());
        if let Ok(s) = sum {
            assert_eq!(s.channel_count, 3);
            assert_eq!(s.bus_a_count, 0);
            assert_eq!(s.bus_b_count, 1);
            assert_eq!(s.bypass_count, 2);
            assert_eq!(s.locked_count, 1);
            assert_eq!(s.active_curve_label, "混合变形曲线");
        }
    }
}
