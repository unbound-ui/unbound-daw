use super::{
    AllpassStage, DampingSlope, FixedRingBuffer, FourStageAllpassDiffuser, LowDecayFilter, PI_F32,
    PlateConfig, PlatePreset, PlateReverbError, PlateReverbProcessor, PreDelayLine, StereoMode,
    TapMatrixConfig, TapPolarity, TapReadout, TwoPoleDampingFilter, abs_f32, cos_approx,
    db_to_linear, default_plate_48k, exp_approx, linear_to_db, ln_approx, pow10_approx,
    rt60_to_feedback_gain, sin_approx, soft_clip_tanh, sqrt_approx, tan_approx,
};

fn assert_near(actual: f32, target: f32, tol: f32) {
    assert!(
        abs_f32(actual - target) <= tol,
        "actual={} target={} tol={}",
        actual,
        target,
        tol
    );
}

#[test]
fn math_trig_identities_hold() {
    let angles = [-3.0_f32, -1.5, -0.7, 0.0, 0.4, 1.1, 2.2, 3.0, 9.42];
    for &a in &angles {
        let s = sin_approx(a);
        let c = cos_approx(a);
        assert_near(s * s + c * c, 1.0, 0.005);
    }
    assert_near(sin_approx(0.0), 0.0, 1.0e-5);
    assert_near(cos_approx(0.0), 1.0, 1.0e-4);
    assert_near(sin_approx(PI_F32 * 0.5), 1.0, 1.0e-4);
    assert_near(tan_approx(PI_F32 * 0.25), 1.0, 0.005);
}

#[test]
fn math_exp_ln_sqrt_db_roundtrip() {
    assert_near(sqrt_approx(0.0), 0.0, 1.0e-6);
    assert_near(sqrt_approx(9.0), 3.0, 1.0e-4);
    assert_near(sqrt_approx(2.0), 1.414_213_5, 1.0e-4);
    assert_near(exp_approx(0.0), 1.0, 1.0e-4);
    assert_near(ln_approx(1.0), 0.0, 1.0e-5);
    assert_near(ln_approx(exp_approx(1.25)), 1.25, 0.01);
    assert_near(pow10_approx(0.0), 1.0, 1.0e-4);
    assert_near(pow10_approx(-1.0), 0.1, 0.005);
    assert_near(db_to_linear(0.0), 1.0, 0.002);
    assert_near(db_to_linear(-6.020_6), 0.5, 0.01);
    assert_near(linear_to_db(1.0), 0.0, 0.01);
    assert_near(linear_to_db(0.5), -6.020_6, 0.08);
    assert_near(linear_to_db(0.0), -120.0, 0.01);
}

#[test]
fn soft_clip_and_rt60_bounds() {
    assert_near(soft_clip_tanh(0.0), 0.0, 1.0e-6);
    assert!(soft_clip_tanh(10.0) <= 1.0);
    assert!(soft_clip_tanh(-10.0) >= -1.0);
    assert_near(soft_clip_tanh(1.0), -soft_clip_tanh(-1.0), 1.0e-6);
    assert_near(soft_clip_tanh(f32::NAN), 0.0, 1.0e-6);

    let g_short = rt60_to_feedback_gain(4_800.0, 48_000.0, 0.5);
    let g_long = rt60_to_feedback_gain(4_800.0, 48_000.0, 5.0);
    assert!(g_short > 0.0 && g_short < g_long && g_long < 1.0);
}

#[test]
fn error_display_messages_are_non_empty_chinese() {
    let errors = [
        PlateReverbError::InvalidSampleRate,
        PlateReverbError::InvalidPreDelay,
        PlateReverbError::InvalidDecayTime,
        PlateReverbError::InvalidDiffusionGain,
        PlateReverbError::InvalidDampingFrequency,
        PlateReverbError::InvalidDampingQ,
        PlateReverbError::InvalidLowCutFrequency,
        PlateReverbError::InvalidModulationRate,
        PlateReverbError::InvalidModulationDepth,
        PlateReverbError::InvalidStereoWidth,
        PlateReverbError::InvalidWetDryMix,
        PlateReverbError::InvalidGainDb,
        PlateReverbError::InvalidTapDelay,
        PlateReverbError::InvalidTapGain,
        PlateReverbError::InvalidTapIndex,
        PlateReverbError::InvalidStageIndex,
        PlateReverbError::InvalidBufferLength,
        PlateReverbError::InvalidPresetIndex,
        PlateReverbError::InvalidDriveAmount,
        PlateReverbError::NonFiniteParameter,
    ];
    for err in errors {
        let text = format!("{}", err);
        assert!(!text.is_empty());
        assert!(text.chars().any(|c| c as u32 >= 0x4e00));
    }
}

#[test]
fn all_presets_are_valid_and_indexed() {
    for (idx, preset) in PlatePreset::all().iter().copied().enumerate() {
        let parsed = PlatePreset::from_index(idx);
        assert_eq!(parsed, Ok(preset));
        assert!(!preset.name_zh().is_empty());
        let cfg = PlateConfig::from_preset(48_000.0, preset);
        assert!(cfg.validate().is_ok());
        let proc_res = PlateReverbProcessor::from_preset(48_000.0, preset);
        assert!(proc_res.is_ok());
    }
    assert_eq!(
        PlatePreset::from_index(99),
        Err(PlateReverbError::InvalidPresetIndex)
    );
}

#[test]
fn config_validation_rejects_bad_parameters() {
    let base = PlateConfig::default();

    let mut bad = base;
    bad.sample_rate = 1_000.0;
    assert_eq!(bad.validate(), Err(PlateReverbError::InvalidSampleRate));

    bad = base;
    bad.pre_delay_ms = 250.0;
    assert_eq!(bad.validate(), Err(PlateReverbError::InvalidPreDelay));

    bad = base;
    bad.decay_seconds = 0.01;
    assert_eq!(bad.validate(), Err(PlateReverbError::InvalidDecayTime));

    bad = base;
    bad.input_diffusion = 0.99;
    assert_eq!(bad.validate(), Err(PlateReverbError::InvalidDiffusionGain));

    bad = base;
    bad.damping_hz = 200.0;
    assert_eq!(
        bad.validate(),
        Err(PlateReverbError::InvalidDampingFrequency)
    );

    bad = base;
    bad.damping_q = 3.0;
    assert_eq!(bad.validate(), Err(PlateReverbError::InvalidDampingQ));

    bad = base;
    bad.low_cut_hz = 1_800.0;
    assert_eq!(
        bad.validate(),
        Err(PlateReverbError::InvalidLowCutFrequency)
    );

    bad = base;
    bad.mod_rate_hz = 20.0;
    assert_eq!(bad.validate(), Err(PlateReverbError::InvalidModulationRate));

    bad = base;
    bad.mod_depth = 1.5;
    assert_eq!(
        bad.validate(),
        Err(PlateReverbError::InvalidModulationDepth)
    );

    bad = base;
    bad.stereo_width = 2.5;
    assert_eq!(bad.validate(), Err(PlateReverbError::InvalidStereoWidth));

    bad = base;
    bad.wet_dry = -0.1;
    assert_eq!(bad.validate(), Err(PlateReverbError::InvalidWetDryMix));

    bad = base;
    bad.output_gain_db = 24.0;
    assert_eq!(bad.validate(), Err(PlateReverbError::InvalidGainDb));

    bad = base;
    bad.drive = 1.2;
    assert_eq!(bad.validate(), Err(PlateReverbError::InvalidDriveAmount));

    bad = base;
    bad.damping_hz = f32::NAN;
    assert_eq!(bad.validate(), Err(PlateReverbError::NonFiniteParameter));
}

#[test]
fn ring_buffer_reads_and_wraps() {
    let mut ring: FixedRingBuffer<8> = FixedRingBuffer::new();
    assert!(ring.is_empty());
    assert_eq!(ring.capacity(), 8);
    ring.push(1.0);
    ring.push(2.0);
    ring.push(3.0);
    ring.push(4.0);
    assert_eq!(ring.len(), 4);
    assert_near(ring.read_integer(1), 4.0, 1.0e-6);
    assert_near(ring.read_integer(2), 3.0, 1.0e-6);
    assert_near(ring.read_linear(1.5), 3.5, 1.0e-5);
    let cubic = ring.read_cubic(2.0);
    assert_near(cubic, 3.0, 1.0e-5);

    for i in 5..=12 {
        ring.push(i as f32);
    }
    assert_eq!(ring.len(), 8);
    assert_near(ring.read_integer(1), 12.0, 1.0e-6);
    ring.reset();
    assert!(ring.is_empty());
    assert_near(ring.read_integer(1), 0.0, 1.0e-6);
}

#[test]
fn pre_delay_accuracy_and_zero_bypass() {
    let zero_res = PreDelayLine::new(48_000.0, 0.0);
    assert!(zero_res.is_ok());
    if let Ok(mut pd) = zero_res {
        let (l, r) = pd.process_stereo(0.75, -0.5);
        assert_near(l, 0.75, 1.0e-5);
        assert_near(r, -0.5, 1.0e-5);
    }

    let delay_res = PreDelayLine::new(48_000.0, 10.0);
    assert!(delay_res.is_ok());
    if let Ok(mut pd) = delay_res {
        assert_near(pd.current_delay_samples(), 480.0, 1.0);
        let mut peak_idx = 0usize;
        let mut peak_val = 0.0_f32;
        for i in 0..600usize {
            let inp = if i == 0 { 1.0 } else { 0.0 };
            let (ol, _) = pd.process_stereo(inp, inp);
            if abs_f32(ol) > peak_val {
                peak_val = abs_f32(ol);
                peak_idx = i;
            }
        }
        assert!(peak_idx >= 477 && peak_idx <= 483);
        assert!(peak_val > 0.7);
    }
}

#[test]
fn allpass_stage_preserves_impulse_energy() {
    let mut stage: AllpassStage<128> = AllpassStage::new(23.0, 0.65);
    let mut denorm = 0u64;
    let mut energy = 0.0_f32;
    for i in 0..512usize {
        let x = if i == 0 { 1.0 } else { 0.0 };
        let y = stage.process(x, &mut denorm);
        assert!(y.is_finite());
        energy += y * y;
    }
    assert_near(energy, 1.0, 0.08);

    stage.reset();
    let mut mod_energy = 0.0_f32;
    for i in 0..512usize {
        let x = if i == 0 { 1.0 } else { 0.0 };
        let offset = sin_approx(i as f32 * 0.05) * 1.5;
        let y = stage.process_modulated(x, offset, &mut denorm);
        assert!(y.is_finite());
        mod_energy += y * y;
    }
    assert!(mod_energy > 0.4 && mod_energy < 1.5);
}

#[test]
fn four_stage_diffuser_spreads_impulse_and_decorrelates() {
    let mut diff_l = FourStageAllpassDiffuser::new(48_000.0, 0.75, false);
    let mut diff_r = FourStageAllpassDiffuser::new(48_000.0, 0.75, true);
    let mut denorm = 0u64;
    let mut active_l = 0usize;
    let mut diff_energy = 0.0_f32;

    for i in 0..4_000usize {
        let x = if i == 0 { 1.0 } else { 0.0 };
        let yl = diff_l.process(x, &mut denorm);
        let yr = diff_r.process(x, &mut denorm);
        assert!(yl.is_finite() && yr.is_finite());
        if abs_f32(yl) > 1.0e-3 {
            active_l += 1;
        }
        diff_energy += (yl - yr) * (yl - yr);
    }
    assert!(active_l > 40);
    assert!(diff_energy > 0.1);
    assert!(diff_l.set_stage_enabled(4, false).is_err());
    assert!(diff_l.stage_delay_samples(3).is_ok());
    assert!(diff_l.stage_feedback(3).is_ok());
}

#[test]
fn damping_and_low_cut_filter_responses() {
    let damp_gentle = TwoPoleDampingFilter::new(48_000.0, 4_000.0, DampingSlope::Gentle.q_factor());
    let damp_steep = TwoPoleDampingFilter::new(48_000.0, 4_000.0, DampingSlope::Steep.q_factor());

    let db_low = damp_gentle.magnitude_db_at(200.0);
    let db_mid = damp_gentle.magnitude_db_at(4_000.0);
    let db_high = damp_gentle.magnitude_db_at(16_000.0);
    assert!(db_low > db_mid && db_mid > db_high);
    assert!(db_low > -1.0);
    assert!(db_high < -12.0);
    assert!(damp_steep.magnitude_db_at(4_000.0) > damp_gentle.magnitude_db_at(4_000.0));

    let lc = LowDecayFilter::new(48_000.0, 220.0);
    let lc_sub = lc.magnitude_db_at(40.0);
    let lc_high = lc.magnitude_db_at(2_000.0);
    assert!(lc_sub < -10.0);
    assert!(lc_high > -1.0);
}

#[test]
fn plate_tail_scales_with_decay_time() {
    let short_res = PlateReverbProcessor::new(PlateConfig {
        decay_seconds: 0.35,
        wet_dry: 1.0,
        pre_delay_ms: 0.0,
        ..PlateConfig::default()
    });
    let long_res = PlateReverbProcessor::new(PlateConfig {
        decay_seconds: 4.5,
        wet_dry: 1.0,
        pre_delay_ms: 0.0,
        ..PlateConfig::default()
    });
    assert!(short_res.is_ok() && long_res.is_ok());

    if let (Ok(mut short_p), Ok(mut long_p)) = (short_res, long_res) {
        let mut short_tail = 0.0_f32;
        let mut long_tail = 0.0_f32;
        for i in 0..24_000usize {
            let inp = if i == 0 { 1.0 } else { 0.0 };
            let (sl, sr) = short_p.process_sample(inp, inp);
            let (ll, lr) = long_p.process_sample(inp, inp);
            if i >= 12_000 {
                short_tail += sl * sl + sr * sr;
                long_tail += ll * ll + lr * lr;
            }
        }
        assert!(long_tail > short_tail * 2.0);
        assert!(long_p.tank_feedback_gain() > short_p.tank_feedback_gain());
    }
}

#[test]
fn freeze_mode_sustains_energy_and_reset_clears() {
    let res = default_plate_48k();
    assert!(res.is_ok());
    if let Ok(mut proc_unit) = res {
        assert!(proc_unit.set_wet_dry(1.0).is_ok());
        assert!(proc_unit.set_pre_delay_ms(0.0).is_ok());
        proc_unit.snap_smoothers();

        for i in 0..6_000usize {
            let inp = if i < 64 {
                sin_approx(i as f32 * 0.25) * 0.6
            } else {
                0.0
            };
            let _ = proc_unit.process_sample(inp, inp);
        }

        proc_unit.set_freeze(true);
        let mut early = 0.0_f32;
        let mut late = 0.0_f32;
        for i in 0..24_000usize {
            let (ol, or) = proc_unit.process_sample(0.0, 0.0);
            let e = ol * ol + or * or;
            if i < 4_000 {
                early += e;
            } else if i >= 20_000 {
                late += e;
            }
        }
        assert!(early > 0.05);
        assert!(late > early * 0.45);

        proc_unit.reset();
        let (zl, zr) = proc_unit.process_sample(0.0, 0.0);
        assert_near(zl, 0.0, 1.0e-6);
        assert_near(zr, 0.0, 1.0e-6);
        assert_eq!(proc_unit.metering().processed_frames, 1);
    }
}

#[test]
fn bypass_and_stereo_modes_and_interleaved_equivalence() {
    let res_a = PlateReverbProcessor::from_preset(48_000.0, PlatePreset::BrightVocal);
    let res_b = PlateReverbProcessor::from_preset(48_000.0, PlatePreset::BrightVocal);
    assert!(res_a.is_ok() && res_b.is_ok());

    if let (Ok(mut p_planar), Ok(mut p_inter)) = (res_a, res_b) {
        p_planar.set_bypass(true);
        let (bl, br) = p_planar.process_sample(0.35, -0.45);
        assert_near(bl, 0.35, 1.0e-6);
        assert_near(br, -0.45, 1.0e-6);
        p_planar.set_bypass(false);

        p_planar.set_stereo_mode(StereoMode::PingPong);
        p_inter.set_stereo_mode(StereoMode::PingPong);
        p_planar.reset();
        p_inter.reset();

        let mut left = [0.0_f32; 128];
        let mut right = [0.0_f32; 128];
        let mut interleaved = [0.0_f32; 256];
        left[0] = 0.8;
        right[0] = -0.3;
        interleaved[0] = 0.8;
        interleaved[1] = -0.3;

        assert!(p_planar.process_block(&mut left, &mut right).is_ok());
        assert!(p_inter.process_interleaved(&mut interleaved).is_ok());

        for i in 0..128usize {
            assert_near(left[i], interleaved[i * 2], 1.0e-6);
            assert_near(right[i], interleaved[i * 2 + 1], 1.0e-6);
        }

        let mut odd = [0.0_f32; 3];
        assert_eq!(
            p_inter.process_interleaved(&mut odd),
            Err(PlateReverbError::InvalidBufferLength)
        );
        let mut short_r = [0.0_f32; 10];
        assert_eq!(
            p_planar.process_block(&mut left, &mut short_r),
            Err(PlateReverbError::InvalidBufferLength)
        );
    }
}

#[test]
fn tap_matrix_validation_and_nan_resilience() {
    let mut matrix = TapMatrixConfig::default();
    let custom_tap = TapReadout::new(0.42, 0.65, TapPolarity::Negative, 0.3);
    assert!(custom_tap.is_ok());
    if let Ok(tap) = custom_tap {
        assert!(matrix.set_left_tap(0, tap).is_ok());
        assert!(matrix.set_right_tap(5, tap).is_ok());
        assert_eq!(
            matrix.set_left_tap(6, tap),
            Err(PlateReverbError::InvalidTapIndex)
        );
    }
    assert_eq!(
        TapReadout::new(1.2, 0.5, TapPolarity::Positive, 0.1),
        Err(PlateReverbError::InvalidTapDelay)
    );

    let res = default_plate_48k();
    assert!(res.is_ok());
    if let Ok(mut proc_unit) = res {
        assert!(proc_unit.set_tap_matrix(matrix).is_ok());
        let (nl, nr) = proc_unit.process_sample(f32::NAN, f32::INFINITY);
        assert!(nl.is_finite() && nr.is_finite());
        let (dl, dr) = proc_unit.process_sample(1.0e-25, -1.0e-25);
        assert!(dl.is_finite() && dr.is_finite());
        let meter = proc_unit.metering();
        assert!(meter.processed_frames == 2);
        assert!(meter.denormal_flush_count >= 1);
    }
}

#[test]
fn dynamic_setters_and_impulse_energy_helper() {
    let res = default_plate_48k();
    assert!(res.is_ok());
    if let Ok(mut proc_unit) = res {
        assert!(proc_unit.set_damping_hz(5_200.0).is_ok());
        assert!(proc_unit.set_low_cut_hz(140.0).is_ok());
        proc_unit.set_damping_slope(DampingSlope::Steep);
        assert!(proc_unit.set_input_diffusion(0.68).is_ok());
        assert!(proc_unit.set_tank_diffusion(0.64).is_ok());
        assert!(proc_unit.set_modulation(0.9, 0.4).is_ok());
        assert!(proc_unit.set_drive(0.35).is_ok());
        assert!(proc_unit.set_input_gain_db(-1.5).is_ok());
        assert!(proc_unit.set_output_gain_db(1.0).is_ok());
        assert!(proc_unit.set_stereo_width(1.4).is_ok());
        assert!(proc_unit.set_input_diffuser_stage_enabled(2, false).is_ok());
        assert!(proc_unit.effective_tank_loop_ms() > 50.0);
        assert!(proc_unit.damping_response_db(12_000.0) < proc_unit.damping_response_db(500.0));
        assert!(proc_unit.low_cut_response_db(40.0) < proc_unit.low_cut_response_db(1_000.0));
        let energy = proc_unit.measure_impulse_energy(4_096);
        assert!(energy > 0.05 && energy.is_finite());
        assert!(proc_unit.apply_preset(PlatePreset::DarkChamber).is_ok());
    }
}
