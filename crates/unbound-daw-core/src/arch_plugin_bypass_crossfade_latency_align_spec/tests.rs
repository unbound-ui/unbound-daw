use super::*;

fn make_standard_config(latency_samples: usize, tail_enabled: bool) -> SoftBypassSpecConfig {
    SoftBypassSpecConfig {
        sample_rate_hz: 48_000,
        channel_count: 2,
        crossfade: CrossfadeConfig {
            curve: CrossfadeCurve::EqualPowerCosine,
            fade_to_bypass_samples: 64,
            fade_to_active_samples: 64,
            click_step_limit: 0.15,
        },
        tail_drain: TailDrainConfig {
            enabled: tail_enabled,
            threshold_db: -60.0,
            min_quiet_samples: 32,
            max_drain_samples: 128,
            rms_window_samples: 16,
        },
        latency_align: LatencyAlignConfig {
            initial_latency_samples: latency_samples,
            max_latency_samples: 256,
            transition_mode: LatencyTransitionMode::DualTapCrossfade,
            morph_samples: 32,
        },
    }
}

fn make_sine_stereo(
    start_frame: usize,
    len: usize,
    freq_hz: f64,
    sample_rate: f64,
) -> Vec<Vec<f64>> {
    let mut left = Vec::with_capacity(len);
    let mut right = Vec::with_capacity(len);
    for i in 0..len {
        let t = ((start_frame + i) as f64) / sample_rate;
        let v = 0.5 * (2.0 * PI * freq_hz * t).sin();
        left.push(v);
        right.push(v * 0.8);
    }
    vec![left, right]
}

fn delay_signal(signal: &[Vec<f64>], latency: usize) -> Vec<Vec<f64>> {
    let mut out = Vec::with_capacity(signal.len());
    for ch in signal {
        let mut buf = vec![0.0; ch.len()];
        for i in 0..ch.len() {
            if i >= latency {
                buf[i] = ch[i - latency];
            }
        }
        out.push(buf);
    }
    out
}

#[test]
fn crossfade_gain_laws_satisfy_power_and_amplitude_invariants() {
    let samples = [0.0, 0.125, 0.25, 0.5, 0.75, 0.875, 1.0];
    for &p in &samples {
        let cos_g = compute_crossfade_gains(CrossfadeCurve::EqualPowerCosine, p);
        assert!((cos_g.power_sum - 1.0).abs() < 1.0e-12);

        let sqrt_g = compute_crossfade_gains(CrossfadeCurve::EqualPowerSqrt, p);
        assert!((sqrt_g.power_sum - 1.0).abs() < 1.0e-12);

        let lin_g = compute_crossfade_gains(CrossfadeCurve::Linear, p);
        assert!((lin_g.amplitude_sum - 1.0).abs() < 1.0e-12);

        let rc_g = compute_crossfade_gains(CrossfadeCurve::RaisedCosine, p);
        assert!((rc_g.amplitude_sum - 1.0).abs() < 1.0e-12);
    }

    let mid_cos = compute_crossfade_gains(CrossfadeCurve::EqualPowerCosine, 0.5);
    assert!((mid_cos.wet_gain - std::f64::consts::FRAC_1_SQRT_2).abs() < 1.0e-12);
    assert!((mid_cos.dry_gain - std::f64::consts::FRAC_1_SQRT_2).abs() < 1.0e-12);
    assert!(CrossfadeCurve::EqualPowerCosine.is_equal_power());
    assert!(!CrossfadeCurve::Linear.is_equal_power());
}

#[test]
fn dry_delay_line_aligns_precisely_with_pdc_latency() -> Result<(), BypassSpecError> {
    let latency = 12_usize;
    let total = 48_usize;
    let mut line = DryDelayLine::new(2, latency, 64)?;
    let mut out = vec![0.0; 2];

    for frame in 0..total {
        let x0 = (frame as f64 + 1.0) * 0.01;
        let x1 = -x0;
        line.push_and_read_frame(&[x0, x1], &mut out);
        if frame < latency {
            assert_eq!(out[0], 0.0);
            assert_eq!(out[1], 0.0);
        } else {
            let ref0 = ((frame - latency) as f64 + 1.0) * 0.01;
            assert!((out[0] - ref0).abs() < 1.0e-12);
            assert!((out[1] + ref0).abs() < 1.0e-12);
        }
    }

    line.reset();
    line.push_and_read_frame(&[0.5, 0.5], &mut out);
    assert_eq!(out[0], 0.0);
    assert_eq!(out[1], 0.0);
    Ok(())
}

#[test]
fn four_state_cycle_with_pdc_alignment_and_tail_drain_suspension() -> Result<(), BypassSpecError> {
    let latency = 16_usize;
    let cfg = make_standard_config(latency, true);
    let mut proc = PluginSoftBypassProcessor::new(cfg)?;

    let full_dry = make_sine_stereo(0, 512, 220.0, 48_000.0);
    let full_wet = delay_signal(&full_dry, latency);

    let dry_a = vec![full_dry[0][0..64].to_vec(), full_dry[1][0..64].to_vec()];
    let wet_a = vec![full_wet[0][0..64].to_vec(), full_wet[1][0..64].to_vec()];
    let res_a = proc.process_block(&dry_a, &wet_a)?;
    assert_eq!(res_a.ending_state, BypassState::Active);
    assert!(res_a.should_run_plugin_dsp);
    assert_eq!(res_a.block_click_violations, 0);

    proc.request_bypass();
    assert_eq!(proc.state(), BypassState::FadingToBypass);

    let dry_b = vec![full_dry[0][64..128].to_vec(), full_dry[1][64..128].to_vec()];
    let wet_b = vec![full_wet[0][64..128].to_vec(), full_wet[1][64..128].to_vec()];
    let res_b = proc.process_block(&dry_b, &wet_b)?;
    assert_eq!(res_b.ending_state, BypassState::FadingToBypass);
    assert!(res_b.tail_drain_active);
    assert!(res_b.should_run_plugin_dsp);
    assert_eq!(res_b.block_click_violations, 0);

    let dry_c = vec![
        full_dry[0][128..192].to_vec(),
        full_dry[1][128..192].to_vec(),
    ];
    let silent_wet = vec![vec![1.0e-5; 64], vec![1.0e-5; 64]];
    let res_c = proc.process_block(&dry_c, &silent_wet)?;
    assert_eq!(res_c.ending_state, BypassState::SuspendedBypass);
    assert!(!res_c.tail_drain_active);
    assert!(!res_c.should_run_plugin_dsp);
    assert_eq!(res_c.block_click_violations, 0);

    for i in 0..64 {
        let aligned_ref = full_dry[0][128 + i - latency];
        assert!((res_c.output_channels[0][i] - aligned_ref).abs() < 1.0e-12);
    }

    let dry_d = vec![
        full_dry[0][192..256].to_vec(),
        full_dry[1][192..256].to_vec(),
    ];
    let res_d = proc.process_block(&dry_d, &silent_wet)?;
    assert_eq!(res_d.ending_state, BypassState::SuspendedBypass);
    assert!(!res_d.should_run_plugin_dsp);

    proc.request_active();
    assert_eq!(proc.state(), BypassState::FadingToActive);

    let dry_e = vec![
        full_dry[0][256..320].to_vec(),
        full_dry[1][256..320].to_vec(),
    ];
    let wet_e = vec![
        full_wet[0][256..320].to_vec(),
        full_wet[1][256..320].to_vec(),
    ];
    let res_e = proc.process_block(&dry_e, &wet_e)?;
    assert_eq!(res_e.ending_state, BypassState::Active);
    assert!(res_e.should_run_plugin_dsp);
    assert_eq!(res_e.block_click_violations, 0);

    let audit = proc.audit_snapshot();
    assert_eq!(audit.state, BypassState::Active);
    assert_eq!(
        audit.tail_drain.outcome,
        TailDrainOutcome::DrainedBelowThreshold
    );
    assert!(audit.dsp_suspended_frames >= 64);
    assert!(audit.dsp_sleep_ratio > 0.0);
    assert!(audit.click_free_verified);
    assert_ne!(audit.digest_fnv1a64, 0);
    Ok(())
}

#[test]
fn tail_drain_forces_suspension_on_timeout_and_emits_warning() -> Result<(), BypassSpecError> {
    let cfg = make_standard_config(0, true);
    let mut proc = PluginSoftBypassProcessor::new(cfg)?;
    proc.request_bypass();

    let dry = vec![vec![0.0; 64], vec![0.0; 64]];
    let loud_tail = vec![vec![0.1; 64], vec![0.1; 64]];

    let r1 = proc.process_block(&dry, &loud_tail)?;
    assert_eq!(r1.ending_state, BypassState::FadingToBypass);
    assert!(r1.tail_drain_active);

    let r2 = proc.process_block(&dry, &loud_tail)?;
    assert_eq!(r2.ending_state, BypassState::FadingToBypass);
    assert!(r2.tail_drain_active);

    let r3 = proc.process_block(&dry, &loud_tail)?;
    assert_eq!(r3.ending_state, BypassState::SuspendedBypass);
    assert!(!r3.tail_drain_active);

    let audit = proc.audit_snapshot();
    assert_eq!(audit.tail_drain.outcome, TailDrainOutcome::ForcedByTimeout);
    assert!(audit.tail_drain.forced_timeout);
    assert_eq!(audit.tail_drain.drained_samples, 128);
    assert!(
        proc.diagnostics()
            .iter()
            .any(|d| d.severity == DiagnosticSeverity::Warning)
    );
    Ok(())
}

#[test]
fn mid_fade_reversal_preserves_gain_continuity_without_clicks() -> Result<(), BypassSpecError> {
    let cfg = make_standard_config(0, true);
    let mut proc = PluginSoftBypassProcessor::new(cfg)?;
    let full = make_sine_stereo(0, 128, 300.0, 48_000.0);

    proc.request_bypass();
    let dry1 = vec![full[0][0..32].to_vec(), full[1][0..32].to_vec()];
    let r1 = proc.process_block(&dry1, &dry1)?;
    assert_eq!(r1.ending_state, BypassState::FadingToBypass);
    assert!((r1.ending_progress - 0.5).abs() < 1.0e-12);

    proc.request_active();
    assert_eq!(proc.state(), BypassState::FadingToActive);
    assert!((proc.crossfade_progress() - 0.5).abs() < 1.0e-12);

    let dry2 = vec![full[0][32..64].to_vec(), full[1][32..64].to_vec()];
    let r2 = proc.process_block(&dry2, &dry2)?;
    assert_eq!(r2.ending_state, BypassState::Active);
    assert_eq!(r2.block_click_violations, 0);
    assert!(proc.audit_snapshot().click_free_verified);
    Ok(())
}

#[test]
fn latency_change_dual_tap_morph_and_deferred_mode() -> Result<(), BypassSpecError> {
    let cfg_morph = make_standard_config(8, false);
    let mut proc_morph = PluginSoftBypassProcessor::new(cfg_morph)?;
    proc_morph.request_bypass();

    let sine = make_sine_stereo(0, 128, 150.0, 48_000.0);
    let d1 = vec![sine[0][0..64].to_vec(), sine[1][0..64].to_vec()];
    let r1 = proc_morph.process_block(&d1, &d1)?;
    assert_eq!(r1.ending_state, BypassState::SuspendedBypass);

    let rec = proc_morph.report_plugin_latency(24)?;
    assert!(!rec.deferred);
    assert_eq!(rec.previous_latency_samples, 8);
    assert_eq!(rec.target_latency_samples, 24);
    assert_eq!(rec.morph_samples, 32);

    let d2 = vec![sine[0][64..128].to_vec(), sine[1][64..128].to_vec()];
    let r2 = proc_morph.process_block(&d2, &d2)?;
    assert!(!r2.latency_morphing_active);
    assert_eq!(r2.active_latency_samples, 24);
    assert_eq!(r2.block_click_violations, 0);

    let mut cfg_defer = make_standard_config(8, false);
    cfg_defer.latency_align.transition_mode = LatencyTransitionMode::DeferUntilStable;
    let mut proc_defer = PluginSoftBypassProcessor::new(cfg_defer)?;
    proc_defer.request_bypass();

    let rec_defer = proc_defer.report_plugin_latency(32)?;
    assert!(rec_defer.deferred);
    assert_eq!(proc_defer.active_latency_samples(), 8);
    assert_eq!(proc_defer.pending_latency_samples(), Some(32));

    let _ = proc_defer.process_block(&d1, &d1)?;
    assert_eq!(proc_defer.state(), BypassState::SuspendedBypass);
    assert_eq!(proc_defer.active_latency_samples(), 32);
    assert_eq!(proc_defer.pending_latency_samples(), None);
    Ok(())
}

#[test]
fn chain_coordinator_tracks_multi_slot_pdc_and_deterministic_digest() -> Result<(), BypassSpecError>
{
    let mut chain_a = PluginBypassChainCoordinator::new();
    let mut chain_b = PluginBypassChainCoordinator::new();

    chain_a.register_slot("eq-01", make_standard_config(12, false))?;
    chain_a.register_slot("comp-02", make_standard_config(20, true))?;
    chain_b.register_slot("comp-02", make_standard_config(20, true))?;
    chain_b.register_slot("eq-01", make_standard_config(12, false))?;

    assert_eq!(chain_a.total_chain_pdc_samples(), 32);
    assert_eq!(chain_b.total_chain_pdc_samples(), 32);

    chain_a.issue_slot_command("eq-01", BypassTargetCommand::EngageBypass)?;
    chain_b.issue_slot_command("eq-01", BypassTargetCommand::EngageBypass)?;

    let block = make_sine_stereo(0, 64, 200.0, 48_000.0);
    let _ = chain_a.slot_mut("eq-01")?.process_block(&block, &block)?;
    let _ = chain_b.slot_mut("eq-01")?.process_block(&block, &block)?;

    let report_a = chain_a.audit_chain();
    let report_b = chain_b.audit_chain();
    assert_eq!(report_a.chain_digest_fnv1a64, report_b.chain_digest_fnv1a64);
    assert!(report_a.suspended_slots.contains("eq-01"));
    assert!(!report_a.suspended_slots.contains("comp-02"));
    assert_eq!(report_a.total_chain_pdc_samples, 32);
    assert!(report_a.all_click_free);
    Ok(())
}

#[test]
fn validation_and_error_messages_are_strict_and_simplified_chinese() {
    let mut bad_sr = make_standard_config(0, false);
    bad_sr.sample_rate_hz = 1000;
    let err_sr = PluginSoftBypassProcessor::new(bad_sr);
    assert!(err_sr.is_err());
    if let Err(e) = err_sr {
        assert!(e.to_string().contains("采样率非法"));
    }

    let mut bad_lat = make_standard_config(0, false);
    bad_lat.latency_align.initial_latency_samples = 512;
    let err_lat = PluginSoftBypassProcessor::new(bad_lat);
    assert!(err_lat.is_err());
    if let Err(e) = err_lat {
        assert!(e.to_string().contains("超出干路延迟线最大容量"));
    }

    let mut proc = match PluginSoftBypassProcessor::new(make_standard_config(0, false)) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let nan_block = vec![vec![f64::NAN, 0.0], vec![0.0, 0.0]];
    let ok_block = vec![vec![0.0, 0.0], vec![0.0, 0.0]];
    let err_nan = proc.process_block(&nan_block, &ok_block);
    assert!(err_nan.is_err());
    if let Err(e) = err_nan {
        assert!(e.to_string().contains("非有限浮点采样值"));
    }

    let mut chain = PluginBypassChainCoordinator::new();
    let err_empty = chain.register_slot("   ", make_standard_config(0, false));
    assert!(err_empty.is_err());
    if let Err(e) = err_empty {
        assert!(e.to_string().contains("不能为空白"));
    }
    let err_missing = chain.slot("missing");
    assert!(err_missing.is_err());
    if let Err(e) = err_missing {
        assert!(e.to_string().contains("未找到"));
    }
}
