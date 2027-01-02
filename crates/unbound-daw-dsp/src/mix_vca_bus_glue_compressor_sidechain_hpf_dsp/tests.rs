use super::*;

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    abs_f64(a - b) <= tol
}

fn fill_sine(buf: &mut [f32], freq_hz: f64, sample_rate_hz: f64, amp: f64) {
    let mut i = 0usize;
    while i < buf.len() {
        let phase = TWO_PI_F64 * freq_hz * (i as f64) / sample_rate_hz;
        let (s, _) = sin_cos_f64(phase);
        buf[i] = (s * amp) as f32;
        i += 1;
    }
}

#[test]
fn pure_math_primitives_accuracy() {
    assert!(approx_eq(sqrt_f64(0.0), 0.0, 1.0e-12));
    assert!(approx_eq(sqrt_f64(2.0), SQRT2_F64, 1.0e-12));
    assert!(approx_eq(sqrt_f64(9.0), 3.0, 1.0e-12));
    assert!(approx_eq(sqrt_f64(-1.0), 0.0, 1.0e-12));

    assert!(approx_eq(exp_f64(0.0), 1.0, 1.0e-12));
    assert!(approx_eq(ln_f64(1.0), 0.0, 1.0e-12));
    assert!(approx_eq(ln_f64(exp_f64(2.5)), 2.5, 1.0e-7));
    assert!(approx_eq(exp_f64(ln_f64(0.25)), 0.25, 1.0e-7));

    assert!(approx_eq(db_to_lin(0.0), 1.0, 1.0e-9));
    assert!(approx_eq(lin_to_db(1.0), 0.0, 1.0e-6));
    assert!(approx_eq(db_to_lin(-6.020_599_913), 0.5, 1.0e-5));
    assert!(approx_eq(lin_to_db(0.5), -6.020_6, 1.0e-3));
    assert!(approx_eq(db_to_lin(-20.0), 0.1, 1.0e-6));
    assert!(approx_eq(lin_to_db(0.1), -20.0, 1.0e-5));

    let (s0, c0) = sin_cos_f64(0.0);
    assert!(approx_eq(s0, 0.0, 1.0e-12));
    assert!(approx_eq(c0, 1.0, 1.0e-12));
    let (sh, ch) = sin_cos_f64(HALF_PI_F64);
    assert!(approx_eq(sh, 1.0, 1.0e-9));
    assert!(approx_eq(ch, 0.0, 1.0e-9));
    assert!(approx_eq(tanh_f64(0.0), 0.0, 1.0e-12));
    assert!(tanh_f64(4.0) > 0.999);
    assert!(tanh_f64(-4.0) < -0.999);
}

#[test]
fn config_validation_covers_all_bounds_and_chinese_messages() {
    let base = VcaBusGlueConfig::default();
    assert!(base.validate().is_ok());

    let mut bad = base;
    bad.sample_rate_hz = 1_000.0;
    assert_eq!(bad.validate(), Err(VcaBusGlueError::InvalidSampleRateHz));
    assert!(!VcaBusGlueError::InvalidSampleRateHz.message_zh().is_empty());

    bad = base;
    bad.threshold_db = -80.0;
    assert_eq!(bad.validate(), Err(VcaBusGlueError::InvalidThresholdDb));

    bad = base;
    bad.ratio = 0.5;
    assert_eq!(bad.validate(), Err(VcaBusGlueError::InvalidRatio));

    bad = base;
    bad.knee_db = 30.0;
    assert_eq!(bad.validate(), Err(VcaBusGlueError::InvalidKneeDb));

    bad = base;
    bad.attack_ms = 0.01;
    assert_eq!(bad.validate(), Err(VcaBusGlueError::InvalidAttackMs));

    bad = base;
    bad.release_ms = 2.0;
    assert_eq!(bad.validate(), Err(VcaBusGlueError::InvalidReleaseMs));

    bad = base;
    bad.hold_ms = 300.0;
    assert_eq!(bad.validate(), Err(VcaBusGlueError::InvalidHoldMs));

    bad = base;
    bad.makeup_db = 30.0;
    assert_eq!(bad.validate(), Err(VcaBusGlueError::InvalidMakeupDb));

    bad = base;
    bad.range_db = 90.0;
    assert_eq!(bad.validate(), Err(VcaBusGlueError::InvalidRangeDb));

    bad = base;
    bad.headroom_db = -20.0;
    assert_eq!(bad.validate(), Err(VcaBusGlueError::InvalidHeadroomDb));

    bad = base;
    bad.mix = 1.2;
    assert_eq!(bad.validate(), Err(VcaBusGlueError::InvalidMix));

    bad = base;
    bad.stereo_link = -0.1;
    assert_eq!(bad.validate(), Err(VcaBusGlueError::InvalidStereoLink));

    bad = base;
    bad.sidechain_hpf_hz = 2_000.0;
    assert_eq!(bad.validate(), Err(VcaBusGlueError::InvalidSidechainHpfHz));

    bad = base;
    bad.sidechain_hpf_q = 0.1;
    assert_eq!(bad.validate(), Err(VcaBusGlueError::InvalidSidechainHpfQ));

    bad = base;
    bad.sidechain_trim_db = 24.0;
    assert_eq!(bad.validate(), Err(VcaBusGlueError::InvalidSidechainTrimDb));

    bad = base;
    bad.rms_window_ms = 0.2;
    assert_eq!(bad.validate(), Err(VcaBusGlueError::InvalidRmsWindowMs));

    bad = base;
    bad.auto_release_fast_ms = 300.0;
    bad.auto_release_slow_ms = 200.0;
    assert_eq!(
        bad.validate(),
        Err(VcaBusGlueError::InvalidAutoReleaseTimes)
    );

    let fixed = bad.sanitized();
    assert!(fixed.validate().is_ok());
    assert!(fixed.auto_release_fast_ms < fixed.auto_release_slow_ms);
}

#[test]
fn presets_are_all_valid_and_distinct() {
    let presets = [
        GluePreset::MasterGlueSubtle,
        GluePreset::DrumBusPunch,
        GluePreset::VocalBusSmooth,
        GluePreset::MixBusAutoGlue,
        GluePreset::ParallelCrush,
        GluePreset::BroadcastControl,
    ];
    let mut prev_checksum = 0u64;
    let mut idx = 0usize;
    while idx < presets.len() {
        let preset = presets[idx];
        assert!(!preset.label_zh().is_empty());
        let cfg = VcaBusGlueConfig::from_preset(preset, 48_000.0);
        assert!(cfg.validate().is_ok());
        let cs = cfg.snapshot_checksum();
        assert_ne!(cs, prev_checksum);
        prev_checksum = cs;
        let dsp = VcaBusGlueCompressorDsp::with_preset(preset, 48_000.0);
        assert!(dsp.is_ok());
        idx += 1;
    }
}

#[test]
fn feedforward_gain_computer_hard_and_soft_knee() {
    let mut cfg = VcaBusGlueConfig::new(48_000.0);
    cfg.threshold_db = -12.0;
    cfg.ratio = 4.0;
    cfg.knee_db = 0.0;
    cfg.range_db = 20.0;
    let hard = VcaGainComputer::new(&cfg);

    assert!(approx_eq(
        hard.compute_gain_reduction_db(-24.0),
        0.0,
        1.0e-9
    ));
    assert!(approx_eq(
        hard.compute_gain_reduction_db(-12.0),
        0.0,
        1.0e-9
    ));
    assert!(approx_eq(hard.compute_gain_reduction_db(0.0), 9.0, 1.0e-6));
    assert!(approx_eq(hard.transfer_output_db(0.0), -9.0, 1.0e-6));
    assert!(approx_eq(
        hard.compute_gain_reduction_db(40.0),
        20.0,
        1.0e-6
    ));

    cfg.knee_db = 8.0;
    let soft = VcaGainComputer::new(&cfg);
    let gr_at_thresh = soft.compute_gain_reduction_db(-12.0);
    assert!(gr_at_thresh > 0.0);
    assert!(gr_at_thresh < 3.0);
    assert!(approx_eq(
        soft.compute_gain_reduction_db(-16.1),
        0.0,
        1.0e-9
    ));
    assert!(approx_eq(soft.compute_gain_reduction_db(0.0), 9.0, 1.0e-6));

    cfg.ratio = 1.0;
    let unity = VcaGainComputer::new(&cfg);
    assert!(approx_eq(unity.compute_gain_reduction_db(6.0), 0.0, 1.0e-9));
}

#[test]
fn sidechain_hpf_response_and_low_end_rejection() {
    let sr = 48_000.0;
    let mut hpf12 =
        SidechainBiquadHpf::new(120.0, INV_SQRT2_F64, SidechainHpfSlope::Slope12DbOct, sr);
    let mut hpf24 =
        SidechainBiquadHpf::new(120.0, INV_SQRT2_F64, SidechainHpfSlope::Slope24DbOct, sr);
    let hpf_off = SidechainBiquadHpf::new(120.0, INV_SQRT2_F64, SidechainHpfSlope::Off, sr);

    assert!(approx_eq(hpf_off.magnitude_response_db(30.0), 0.0, 1.0e-6));
    assert!(hpf12.magnitude_response_db(30.0) < -20.0);
    assert!(hpf24.magnitude_response_db(30.0) < hpf12.magnitude_response_db(30.0) - 10.0);
    assert!(approx_eq(hpf12.magnitude_response_db(120.0), -3.01, 0.3));
    assert!(hpf12.magnitude_response_db(2_000.0) > -0.2);
    assert!(hpf24.magnitude_response_db(2_000.0) > -0.3);

    let mut cfg = VcaBusGlueConfig::new(sr);
    cfg.threshold_db = -18.0;
    cfg.ratio = 4.0;
    cfg.attack_ms = 1.0;
    cfg.release_ms = 60.0;
    cfg.release_mode = ReleaseMode::Fixed;
    cfg.sidechain_hpf_hz = 180.0;
    cfg.sidechain_hpf_slope = SidechainHpfSlope::Slope24DbOct;

    let mut dsp_hpf = VcaBusGlueCompressorDsp::new(cfg).ok();
    cfg.sidechain_hpf_slope = SidechainHpfSlope::Off;
    let mut dsp_flat = VcaBusGlueCompressorDsp::new(cfg).ok();

    let mut l_a = [0.0f32; 2048];
    let mut r_a = [0.0f32; 2048];
    let mut l_b = [0.0f32; 2048];
    let mut r_b = [0.0f32; 2048];
    fill_sine(&mut l_a, 40.0, sr, 0.8);
    fill_sine(&mut r_a, 40.0, sr, 0.8);
    fill_sine(&mut l_b, 40.0, sr, 0.8);
    fill_sine(&mut r_b, 40.0, sr, 0.8);

    if let (Some(a), Some(b)) = (dsp_hpf.as_mut(), dsp_flat.as_mut()) {
        let tel_hpf = a.process_block_stereo(&mut l_a, &mut r_a).ok();
        let tel_flat = b.process_block_stereo(&mut l_b, &mut r_b).ok();
        assert!(tel_hpf.is_some() && tel_flat.is_some());
        if let (Some(th), Some(tf)) = (tel_hpf, tel_flat) {
            assert!(th.gr_max_hold_db + 3.0 < tf.gr_max_hold_db);
            assert!(th.sidechain_peak_l_db + 6.0 < tf.sidechain_peak_l_db);
        }
    } else {
        assert!(false);
    }

    assert!(hpf12.process_sample(0.5).is_finite());
    assert!(hpf24.process_sample(0.5).is_finite());
    hpf12.reset();
    hpf24.reset();
}

#[test]
fn auto_release_dual_time_constant_adapts_to_sustain() {
    let mut cfg = VcaBusGlueConfig::new(48_000.0);
    cfg.attack_ms = 1.0;
    cfg.release_mode = ReleaseMode::AutoDualTimeConstant;
    cfg.auto_release_fast_ms = 60.0;
    cfg.auto_release_slow_ms = 900.0;
    cfg.hold_ms = 0.0;

    let mut short_env = AutoReleaseEnvelope::new(&cfg);
    let mut i = 0usize;
    while i < 200 {
        short_env.step(10.0);
        i += 1;
    }
    let short_slow_w = short_env.slow_weight();
    let short_rel_ms = short_env.effective_release_ms();

    let mut long_env = AutoReleaseEnvelope::new(&cfg);
    i = 0;
    while i < 12_000 {
        long_env.step(10.0);
        i += 1;
    }
    let long_slow_w = long_env.slow_weight();
    let long_rel_ms = long_env.effective_release_ms();

    assert!(long_slow_w > short_slow_w + 0.35);
    assert!(long_rel_ms > short_rel_ms + 250.0);

    i = 0;
    while i < 4_800 {
        short_env.step(0.0);
        long_env.step(0.0);
        i += 1;
    }
    assert!(short_env.current_gr_db() < long_env.current_gr_db());
}

#[test]
fn stereo_link_modes_and_weights() {
    let sr = 48_000.0;
    let mut cfg = VcaBusGlueConfig::new(sr);
    cfg.threshold_db = -20.0;
    cfg.ratio = 4.0;
    cfg.attack_ms = 1.0;
    cfg.release_ms = 80.0;
    cfg.release_mode = ReleaseMode::Fixed;
    cfg.sidechain_hpf_slope = SidechainHpfSlope::Off;
    cfg.stereo_link = 1.0;
    cfg.stereo_link_mode = StereoLinkMode::MaxPeak;

    let mut linked = VcaBusGlueCompressorDsp::new(cfg).ok();
    cfg.stereo_link = 0.0;
    cfg.stereo_link_mode = StereoLinkMode::Independent;
    let mut indep = VcaBusGlueCompressorDsp::new(cfg).ok();

    let mut l_link = [0.0f32; 1024];
    let mut r_link = [0.0f32; 1024];
    let mut l_ind = [0.0f32; 1024];
    let mut r_ind = [0.0f32; 1024];
    fill_sine(&mut l_link, 1_000.0, sr, 0.9);
    fill_sine(&mut l_ind, 1_000.0, sr, 0.9);

    if let (Some(a), Some(b)) = (linked.as_mut(), indep.as_mut()) {
        let tl = a.process_block_stereo(&mut l_link, &mut r_link).ok();
        let ti = b.process_block_stereo(&mut l_ind, &mut r_ind).ok();
        if let (Some(tel_l), Some(tel_i)) = (tl, ti) {
            assert!(approx_eq(
                tel_l.gr_instant_l_db,
                tel_l.gr_instant_r_db,
                1.0e-5
            ));
            assert!(tel_i.gr_instant_l_db > tel_i.gr_instant_r_db + 3.0);
        } else {
            assert!(false);
        }
    } else {
        assert!(false);
    }

    cfg.stereo_link = 0.5;
    cfg.stereo_link_mode = StereoLinkMode::WeightedBlend;
    let mut half_link = VcaBusGlueCompressorDsp::new(cfg).ok();
    let mut lh = [0.0f32; 1024];
    let mut rh = [0.0f32; 1024];
    fill_sine(&mut lh, 1_000.0, sr, 0.9);
    if let Some(h) = half_link.as_mut() {
        let th = h.process_block_stereo(&mut lh, &mut rh).ok();
        if let Some(tel_h) = th {
            assert!(tel_h.gr_instant_r_db > 0.5);
            assert!(tel_h.gr_instant_l_db > tel_h.gr_instant_r_db);
        } else {
            assert!(false);
        }
    } else {
        assert!(false);
    }
}

#[test]
fn external_sidechain_and_mid_side_sources() {
    let sr = 48_000.0;
    let mut cfg = VcaBusGlueConfig::new(sr);
    cfg.threshold_db = -20.0;
    cfg.ratio = 6.0;
    cfg.attack_ms = 0.5;
    cfg.release_ms = 50.0;
    cfg.release_mode = ReleaseMode::Fixed;
    cfg.sidechain_hpf_slope = SidechainHpfSlope::Off;
    cfg.sidechain_source = SidechainSource::External;

    let mut dsp = VcaBusGlueCompressorDsp::new(cfg).ok();
    let mut main_l = [0.1f32; 512];
    let mut main_r = [0.1f32; 512];
    let mut ext_l = [0.0f32; 512];
    let mut ext_r = [0.0f32; 512];
    fill_sine(&mut ext_l, 1_000.0, sr, 0.9);
    fill_sine(&mut ext_r, 1_000.0, sr, 0.9);

    if let Some(d) = dsp.as_mut() {
        let tel = d
            .process_block_stereo_ext(&mut main_l, &mut main_r, &ext_l, &ext_r)
            .ok();
        assert!(tel.is_some());
        if let Some(t) = tel {
            assert!(t.gr_max_hold_db > 6.0);
        }
        d.set_sidechain_source(SidechainSource::SideOnly);
        d.reset();
        let mut mono_l = [0.8f32; 256];
        let mut mono_r = [0.8f32; 256];
        let tel_side = d.process_block_stereo(&mut mono_l, &mut mono_r).ok();
        if let Some(ts) = tel_side {
            assert!(approx_eq(ts.gr_max_hold_db, 0.0, 1.0e-6));
        }
    } else {
        assert!(false);
    }
}

#[test]
fn dry_wet_parallel_blend_curves_and_bypass() {
    let (d0, w0) = equal_power_blend_gains(0.0, BlendCurve::EqualPower);
    assert!(approx_eq(d0, 1.0, 1.0e-9));
    assert!(approx_eq(w0, 0.0, 1.0e-9));

    let (dh, wh) = equal_power_blend_gains(0.5, BlendCurve::EqualPower);
    assert!(approx_eq(dh * dh + wh * wh, 1.0, 1.0e-6));

    let (dl, wl) = equal_power_blend_gains(0.35, BlendCurve::Linear);
    assert!(approx_eq(dl + wl, 1.0, 1.0e-9));

    let (dc, wc) = equal_power_blend_gains(0.5, BlendCurve::ConstantAmplitude);
    assert!(approx_eq(dc + wc, 1.0, 1.0e-6));

    let sr = 48_000.0;
    let mut cfg = VcaBusGlueConfig::new(sr);
    cfg.threshold_db = -30.0;
    cfg.ratio = 10.0;
    cfg.mix = 0.0;
    cfg.saturation_stage = SaturationStage::WarmTransformer;
    let mut dsp = VcaBusGlueCompressorDsp::new(cfg).ok();
    if let Some(d) = dsp.as_mut() {
        let mut l = [0.5f32; 128];
        let mut r = [-0.5f32; 128];
        let orig_l = l;
        let orig_r = r;
        assert!(d.process_block_stereo(&mut l, &mut r).is_ok());
        assert!(approx_eq(l[64] as f64, orig_l[64] as f64, 1.0e-5));
        assert!(approx_eq(r[64] as f64, orig_r[64] as f64, 1.0e-5));

        d.set_bypass(true);
        assert!(d.set_mix(1.0).is_ok());
        d.snap_smoothers();
        let (bl, br) = d.process_sample_stereo(0.42, -0.37);
        assert!(approx_eq(bl as f64, 0.42, 1.0e-6));
        assert!(approx_eq(br as f64, -0.37, 1.0e-6));
    } else {
        assert!(false);
    }
}

#[test]
fn snapshot_integrity_nan_guard_interleaved_and_transfer_table() {
    let mut cfg = VcaBusGlueConfig::from_preset(GluePreset::MixBusAutoGlue, 48_000.0);
    cfg.auto_makeup = true;
    let mut dsp = match VcaBusGlueCompressorDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut snap = dsp.snapshot();
    assert!(snap.verify().is_ok());
    snap.config.threshold_db -= 3.0;
    assert_eq!(
        dsp.restore_snapshot(&snap),
        Err(VcaBusGlueError::SnapshotChecksumMismatch)
    );
    assert!(!VcaBusGlueError::SnapshotChecksumMismatch.is_recoverable());

    let (ol, or) = dsp.process_sample_stereo(f32::NAN, f32::INFINITY);
    assert!(ol.is_finite() && or.is_finite());
    let tel = dsp.telemetry();
    assert!(tel.nan_sanitized_events >= 2);
    assert!(!dsp.audit_health().is_healthy());

    dsp.reset();
    assert!(dsp.audit_health().is_healthy());

    let mut odd = [0.0f32; 3];
    assert_eq!(
        dsp.process_block_interleaved(&mut odd),
        Err(VcaBusGlueError::InterleavedOddLength)
    );

    let mut inter = [0.2f32; 256];
    assert!(dsp.process_block_interleaved(&mut inter).is_ok());

    let inputs = [-40.0, -24.0, -12.0, -6.0, 0.0];
    let mut outputs = [0.0f64; 5];
    assert!(dsp.transfer_curve_table(&inputs, &mut outputs).is_ok());
    let mut idx = 1usize;
    while idx < outputs.len() {
        assert!(outputs[idx] >= outputs[idx - 1]);
        idx += 1;
    }

    let bad_inputs = [-10.0, f64::NAN];
    let mut bad_outputs = [0.0f64; 2];
    assert_eq!(
        dsp.transfer_curve_table(&bad_inputs, &mut bad_outputs),
        Err(VcaBusGlueError::NonFiniteTransferInput)
    );
    assert_eq!(
        dsp.transfer_curve_table(&inputs, &mut bad_outputs),
        Err(VcaBusGlueError::OutputBufferMismatch)
    );
}
