use super::*;

fn sine_buffer(freq_hz: f64, sample_rate: f64, len: usize, amp: f32) -> Vec<f32> {
    let mut out = Vec::with_capacity(len);
    let mut i = 0;
    while i < len {
        let t = (i as f64) / sample_rate;
        out.push((amp as f64 * sin_f64(TAU_F64 * freq_hz * t)) as f32);
        i += 1;
    }
    out
}

fn impulse_buffer(len: usize) -> Vec<f32> {
    let mut out = vec![0.0_f32; len];
    if !out.is_empty() {
        out[0] = 1.0;
    }
    out
}

fn rms_f32(buf: &[f32]) -> f64 {
    if buf.is_empty() {
        return 0.0;
    }
    let mut acc = 0.0_f64;
    let mut i = 0;
    while i < buf.len() {
        let v = buf[i] as f64;
        acc += v * v;
        i += 1;
    }
    sqrt_f64(acc / (buf.len() as f64))
}

fn peak_abs_f32(buf: &[f32]) -> f32 {
    let mut peak = 0.0_f32;
    let mut i = 0;
    while i < buf.len() {
        let a = buf[i].abs();
        if a > peak {
            peak = a;
        }
        i += 1;
    }
    peak
}

fn all_finite(buf: &[f32]) -> bool {
    let mut i = 0;
    while i < buf.len() {
        if !buf[i].is_finite() {
            return false;
        }
        i += 1;
    }
    true
}

#[test]
fn pure_math_primitives_accuracy() {
    assert!((sqrt_f64(4.0) - 2.0).abs() < 1.0e-10);
    assert!((sqrt_f64(2.0) - core::f64::consts::SQRT_2).abs() < 1.0e-10);
    assert_eq!(sqrt_f64(-1.0), 0.0);
    assert!(sin_f64(0.0).abs() < 1.0e-12);
    assert!((sin_f64(HALF_PI_F64) - 1.0).abs() < 1.0e-10);
    assert!((cos_f64(0.0) - 1.0).abs() < 1.0e-12);
    assert!(cos_f64(HALF_PI_F64).abs() < 1.0e-10);
    assert!((tan_f64(QUARTER_PI_F64) - 1.0).abs() < 1.0e-9);
    assert!((exp_f64(0.0) - 1.0).abs() < 1.0e-12);
    assert!((exp_f64(LN2_F64) - 2.0).abs() < 1.0e-9);
    assert!((ln_f64(1.0)).abs() < 1.0e-12);
    assert!((ln_f64(2.0) - LN2_F64).abs() < 1.0e-9);
    assert!((pow10_f64(1.0) - 10.0).abs() < 1.0e-8);
    assert!((log10_f64(100.0) - 2.0).abs() < 1.0e-8);
    assert!((tanh_f64(0.0)).abs() < 1.0e-12);
    assert!((tanh_f64(20.0) - 1.0).abs() < 1.0e-9);
    assert!((db_to_linear(0.0) - 1.0).abs() < 1.0e-9);
    assert!((db_to_linear(6.0) - 1.995_262).abs() < 1.0e-3);
    assert!((linear_to_db(1.0)).abs() < 1.0e-9);
    assert!((semitones_to_ratio(12.0) - 2.0).abs() < 1.0e-8);
    assert!((semitones_to_ratio(-12.0) - 0.5).abs() < 1.0e-8);
}

#[test]
fn perceptual_scales_monotonic() {
    let freqs = [100.0, 300.0, 700.0, 1500.0, 3000.0, 6000.0];
    let mut prev_bark = -1.0;
    let mut prev_mel = -1.0;
    let mut i = 0;
    while i < freqs.len() {
        let b = hz_to_bark(freqs[i]);
        let m = hz_to_mel(freqs[i]);
        assert!(b > prev_bark);
        assert!(m > prev_mel);
        prev_bark = b;
        prev_mel = m;
        i += 1;
    }
}

#[test]
fn interpolation_helpers_bounds() {
    assert!((lerp_f64(10.0, 20.0, 0.5) - 15.0).abs() < 1.0e-12);
    assert!((log_lerp_f64(100.0, 400.0, 0.5) - 200.0).abs() < 1.0e-6);
    assert_eq!(smoothstep_f64(-0.5), 0.0);
    assert_eq!(smoothstep_f64(1.5), 1.0);
    assert!((smoothstep_f64(0.5) - 0.5).abs() < 1.0e-12);
    assert_eq!(s_curve_f64(0.0), 0.0);
    assert_eq!(s_curve_f64(1.0), 1.0);
    let (dry, wet) = equal_power_gains(0.5);
    assert!((dry * dry + wet * wet - 1.0).abs() < 1.0e-9);
    let ch = cubic_hermite_f64(0.0, 1.0, 2.0, 3.0, 0.5);
    assert!((ch - 1.5).abs() < 1.0e-9);
}

#[test]
fn vowel_classes_and_registers_metadata() {
    let mut idx = 0;
    while idx < MAX_VOWEL_SLOTS {
        let vc = VowelClass::from_index(idx);
        assert!(vc.is_some());
        if let Some(v) = vc {
            assert_eq!(v.as_index(), idx);
            assert!(!v.label_zh().is_empty());
            assert!(!v.ipa_label().is_empty());
        }
        idx += 1;
    }
    assert!(VowelClass::from_index(99).is_none());
    let registers = [
        VoiceRegister::Bass,
        VoiceRegister::Baritone,
        VoiceRegister::Tenor,
        VoiceRegister::Alto,
        VoiceRegister::Soprano,
        VoiceRegister::Child,
        VoiceRegister::Synthetic,
    ];
    let mut i = 0;
    while i < registers.len() {
        assert!(registers[i].frequency_scale() > 0.5);
        assert!(registers[i].bandwidth_scale() > 0.5);
        assert!(!registers[i].label_zh().is_empty());
        i += 1;
    }
}

#[test]
fn vowel_table_validation_and_scaling() {
    let mut table = VowelTable::for_register(VoiceRegister::Tenor, 48_000.0);
    assert_eq!(table.slot_count(), MAX_VOWEL_SLOTS);
    assert!(table.get(0).is_ok());
    assert!(table.get(99).is_err());

    let mut invalid = VowelDefinition::from_acoustic_preset(VowelClass::Ah);
    invalid.bands[0].freq_hz = 10.0;
    assert!(matches!(
        table.set(0, invalid, 48_000.0),
        Err(FormantVowelError::InvalidFormantFrequency { band: 0, .. })
    ));

    let soprano = VowelTable::for_register(VoiceRegister::Soprano, 48_000.0);
    let bass = VowelTable::for_register(VoiceRegister::Bass, 48_000.0);
    if let (Ok(s), Ok(b)) = (soprano.get(0), bass.get(0)) {
        assert!(s.bands[0].freq_hz > b.bands[0].freq_hz);
    }
}

#[test]
fn config_validation_chinese_errors() {
    let err_sr = FormantVowelConfig::new(1000.0, 2);
    assert!(matches!(
        err_sr,
        Err(FormantVowelError::InvalidSampleRate { .. })
    ));
    if let Err(e) = err_sr {
        assert!(!e.message_zh().is_empty());
        assert_eq!(format!("{}", e), e.message_zh());
    }
    let err_ch = FormantVowelConfig::new(48_000.0, 0);
    assert!(matches!(
        err_ch,
        Err(FormantVowelError::InvalidChannelCount { .. })
    ));
    let mut cfg = FormantVowelConfig::default();
    cfg.active_bands = 0;
    assert!(matches!(
        cfg.validate(),
        Err(FormantVowelError::InvalidBandCount { .. })
    ));
    cfg.active_bands = 5;
    cfg.smooth_ms = f64::NAN;
    assert!(matches!(
        cfg.validate(),
        Err(FormantVowelError::InvalidSmoothingTime { .. })
    ));
}

#[test]
fn biquad_svf_resonator_impulse_stability() {
    let sr = 48_000.0;
    let imp = impulse_buffer(2048);

    let bq_g = BiquadCoeffs::bandpass_constant_gain(730.0, 8.0, sr);
    let mut bq_s = BiquadState::default();
    let mut out_bq = Vec::with_capacity(imp.len());
    for &x in &imp {
        out_bq.push(bq_s.process(x as f64, &bq_g) as f32);
    }
    assert!(all_finite(&out_bq));
    assert!(peak_abs_f32(&out_bq) > 0.01);
    assert!(out_bq[out_bq.len() - 1].abs() < 0.01);

    let svf_c = SvfCoeffs::bandpass(1090.0, 10.0, sr);
    let mut svf_s = SvfState::default();
    let mut out_svf = Vec::with_capacity(imp.len());
    for &x in &imp {
        out_svf.push(svf_s.process_bp(x as f64, &svf_c) as f32);
    }
    assert!(all_finite(&out_svf));
    assert!(peak_abs_f32(&out_svf) > 0.01);
    assert!(out_svf[out_svf.len() - 1].abs() < 0.01);

    let res_c = ResonatorCoeffs::new(2440.0, 170.0, sr);
    let mut res_s = ResonatorState::default();
    let mut out_res = Vec::with_capacity(imp.len());
    for &x in &imp {
        out_res.push(res_s.process(x as f64, &res_c) as f32);
    }
    assert!(all_finite(&out_res));
    assert!(peak_abs_f32(&out_res) > 0.01);
    assert!(out_res[out_res.len() - 1].abs() < 0.01);
}

#[test]
fn parallel_bank_frequency_response_peaks_near_f1() {
    let sr = 48_000.0;
    let topologies = [
        FilterTopology::ConstantGainBiquad,
        FilterTopology::ConstantPeakBiquad,
        FilterTopology::StateVariableBandpass,
        FilterTopology::ParallelResonator,
    ];
    let table = VowelTable::default_table();
    let ah = match table.get(0) {
        Ok(v) => v,
        Err(_) => return,
    };
    for &topo in &topologies {
        let mut bank = ParallelBandBank::new(sr, topo);
        bank.update_from_specs(&ah.bands);
        let at_f1 = bank.composite_response_db(730.0);
        let far_low = bank.composite_response_db(100.0);
        assert!(at_f1 > far_low, "topology {:?}", topo);
        assert!(bank.composite_phase_rad(730.0).is_finite());
    }
}

#[test]
fn parallel_bank_mute_and_solo() {
    let sr = 48_000.0;
    let mut bank = ParallelBandBank::new(sr, FilterTopology::StateVariableBandpass);
    assert!(bank.set_band_mute(0, true).is_ok());
    assert!(bank.set_band_mute(9, true).is_err());
    assert!(bank.set_band_solo(1, true).is_ok());
    assert!(bank.set_band_solo(9, true).is_err());

    let y = bank.process(0.5);
    assert!(y.is_finite());
    let m0 = bank.band_meter(0);
    assert!(m0.is_some());
    if let Some(m) = m0 {
        assert!(m.muted);
    }
    let m1 = bank.band_meter(1);
    assert!(m1.is_some());
    if let Some(m) = m1 {
        assert!(m.solo);
    }
    assert!(bank.band_meter(9).is_none());
}

#[test]
fn morpher_1d_2d_radial_and_trajectory() {
    let table = VowelTable::default_table();
    let mut morpher = VowelMorpher::new();
    let s0 = morpher.evaluate_1d(&table, 0.0);
    let s1 = morpher.evaluate_1d(&table, 1.0);
    let smid = morpher.evaluate_1d(&table, 0.5);
    assert!(smid[0].freq_hz < s0[0].freq_hz);
    assert!(smid[0].freq_hz > s1[0].freq_hz);

    morpher.set_mode(MorphMode::CubicSpline1D);
    let scub = morpher.evaluate_1d(&table, 0.5);
    assert!(scub[0].freq_hz >= MIN_FORMANT_HZ);
    assert!(scub[0].freq_hz <= MAX_FORMANT_HZ);

    morpher.set_mode(MorphMode::Bilinear2D);
    let s2d = morpher.evaluate_2d(&table, 0.5, 0.5);
    assert!(s2d[0].freq_hz.is_finite());

    morpher.set_mode(MorphMode::RadialWeight);
    let srad = morpher.evaluate_2d(&table, 0.2, 0.8);
    assert!(srad[0].freq_hz.is_finite());

    let (traj_specs, shift, q) = morpher.evaluate_trajectory(&table, 0.5);
    assert!(traj_specs[0].freq_hz.is_finite());
    assert!(shift.is_finite());
    assert!(q > 0.0);
    assert!(
        morpher
            .set_pad_point(4, MorphPoint2D::new(0.0, 0.0, 0, 1.0))
            .is_err()
    );
}

#[test]
fn lfo_all_shapes_bounded_and_resettable() {
    let shapes = [
        LfoShape::Sine,
        LfoShape::Triangle,
        LfoShape::SawUp,
        LfoShape::SawDown,
        LfoShape::Square,
        LfoShape::SmoothRandom,
    ];
    for &shape in &shapes {
        let mut lfo = MorphLfo::new(48_000.0);
        assert!(lfo.set_rate_hz(5.0).is_ok());
        assert!(lfo.set_rate_hz(100.0).is_err());
        lfo.set_depth(1.0);
        lfo.set_shape(shape);
        let mut i = 0;
        while i < 10_000 {
            let v = lfo.next();
            assert!(v.is_finite());
            assert!(v >= -1.01 && v <= 1.01);
            i += 1;
        }
        lfo.reset();
        let v_after = lfo.next();
        assert!(v_after.is_finite());
    }
}

#[test]
fn param_smoother_converges_and_snaps() {
    let mut s = ParamSmoother::new(0.0, 5.0, 48_000.0);
    s.set_target(1.0);
    assert!(!s.is_settled());
    let mut i = 0;
    while i < 4000 {
        let _ = s.next();
        i += 1;
    }
    assert!(s.is_settled());
    assert!((s.current() - 1.0).abs() < 1.0e-5);
    s.snap(0.25);
    assert!((s.current() - 0.25).abs() < 1.0e-12);
    assert!(s.is_settled());
}

#[test]
fn tilt_filter_and_soft_clip() {
    let mut tilt = TiltFilter::new(48_000.0, 1000.0);
    tilt.set_tilt_db(6.0);
    let low = sine_buffer(200.0, 48_000.0, 2048, 0.5);
    let high = sine_buffer(4000.0, 48_000.0, 2048, 0.5);
    let mut out_low = Vec::with_capacity(low.len());
    let mut out_high = Vec::with_capacity(high.len());
    for &x in &low {
        out_low.push(tilt.process(x as f64) as f32);
    }
    tilt.reset();
    for &x in &high {
        out_high.push(tilt.process(x as f64) as f32);
    }
    assert!(rms_f32(&out_high[256..]) > rms_f32(&out_low[256..]));

    assert_eq!(soft_clip_sample(0.5, 0.0, SoftClipMode::Tanh), 0.5);
    assert!(soft_clip_sample(2.0, 0.8, SoftClipMode::Tanh).abs() <= 1.05);
    assert!(soft_clip_sample(2.0, 0.8, SoftClipMode::CubicSoft).abs() <= 1.05);
    assert!(soft_clip_sample(2.0, 0.8, SoftClipMode::AsymmetricWarm).abs() <= 1.2);
}

#[test]
fn automation_queue_sorts_and_validates() {
    let mut q = AutomationQueue::new();
    assert!(q.is_empty());
    let e_late = AutomationEvent {
        frame_offset: 200,
        param: AutomationParam::Morph1D,
        value: 2.0,
    };
    let e_early = AutomationEvent {
        frame_offset: 32,
        param: AutomationParam::FormantShift,
        value: 3.0,
    };
    assert!(q.push(e_late, 512).is_ok());
    assert!(q.push(e_early, 512).is_ok());
    assert_eq!(q.len(), 2);
    assert_eq!(q.event_at(0).map(|e| e.frame_offset), Some(32));
    assert_eq!(q.event_at(1).map(|e| e.frame_offset), Some(200));

    let e_oob = AutomationEvent {
        frame_offset: 512,
        param: AutomationParam::DryWet,
        value: 0.5,
    };
    assert!(matches!(
        q.push(e_oob, 512),
        Err(FormantVowelError::InvalidAutomationTimestamp { .. })
    ));
    let e_nan = AutomationEvent {
        frame_offset: 10,
        param: AutomationParam::DryWet,
        value: f64::NAN,
    };
    assert!(matches!(
        q.push(e_nan, 512),
        Err(FormantVowelError::NonFiniteParameter { .. })
    ));
}

#[test]
fn engine_bypass_and_wet_processing() {
    let cfg = match FormantVowelConfig::new(48_000.0, 2) {
        Ok(c) => c,
        Err(_) => return,
    };
    let mut engine = match FormantVowelEngine::new(cfg) {
        Ok(e) => e,
        Err(_) => return,
    };
    let in_buf = sine_buffer(730.0, 48_000.0, 512, 0.4);
    let mut out_l = vec![0.0_f32; 512];
    let mut out_r = vec![0.0_f32; 512];

    engine.set_bypass(true);
    assert!(engine.is_bypassed());
    assert_eq!(
        engine.process_block_stereo(&in_buf, &in_buf, &mut out_l, &mut out_r),
        Ok(512)
    );
    assert!((out_l[100] - in_buf[100]).abs() < 1.0e-6);

    engine.set_bypass(false);
    engine.reset();
    assert_eq!(
        engine.process_block_stereo(&in_buf, &in_buf, &mut out_l, &mut out_r),
        Ok(512)
    );
    assert!(all_finite(&out_l));
    assert!(all_finite(&out_r));
    assert!(rms_f32(&out_l) > 0.01);
}

#[test]
fn engine_stereo_spread_creates_channel_difference() {
    let cfg = match FormantVowelConfig::new(48_000.0, 2) {
        Ok(c) => c,
        Err(_) => return,
    };
    let mut engine = match FormantVowelEngine::new(cfg) {
        Ok(e) => e,
        Err(_) => return,
    };
    assert!(engine.set_stereo_spread_semitones(6.0).is_ok());
    engine.snap_smoothers();
    let in_buf = sine_buffer(730.0, 48_000.0, 1024, 0.4);
    let mut out_l = vec![0.0_f32; 1024];
    let mut out_r = vec![0.0_f32; 1024];
    assert_eq!(
        engine.process_block_stereo(&in_buf, &in_buf, &mut out_l, &mut out_r),
        Ok(1024)
    );
    let mut diff_energy = 0.0_f64;
    let mut i = 0;
    while i < 1024 {
        let d = (out_l[i] - out_r[i]) as f64;
        diff_energy += d * d;
        i += 1;
    }
    assert!(diff_energy > 1.0e-3);
}

#[test]
fn engine_presets_all_load_and_render_finite() {
    let cfg = match FormantVowelConfig::new(48_000.0, 2) {
        Ok(c) => c,
        Err(_) => return,
    };
    let mut engine = match FormantVowelEngine::new(cfg) {
        Ok(e) => e,
        Err(_) => return,
    };
    let in_buf = sine_buffer(440.0, 48_000.0, 256, 0.35);
    let mut idx = 0;
    while idx < FormantPreset::preset_count() {
        let p = engine.load_preset(idx);
        assert!(p.is_ok());
        if let Ok(pr) = p {
            assert!(!pr.name_zh.is_empty());
        }
        let mut buf_l = in_buf.clone();
        let mut buf_r = in_buf.clone();
        assert_eq!(
            engine.process_block_stereo_inplace(&mut buf_l, &mut buf_r),
            Ok(256)
        );
        assert!(all_finite(&buf_l));
        assert!(all_finite(&buf_r));
        idx += 1;
    }
    assert!(matches!(
        engine.load_preset(99),
        Err(FormantVowelError::InvalidPresetIndex { .. })
    ));
}

#[test]
fn engine_nan_input_sanitized_and_automated_block() {
    let cfg = match FormantVowelConfig::new(48_000.0, 2) {
        Ok(c) => c,
        Err(_) => return,
    };
    let mut engine = match FormantVowelEngine::new(cfg) {
        Ok(e) => e,
        Err(_) => return,
    };
    let mut dirty = sine_buffer(600.0, 48_000.0, 256, 0.3);
    dirty[10] = f32::NAN;
    dirty[20] = f32::INFINITY;
    dirty[30] = f32::NEG_INFINITY;
    let mut out_l = vec![0.0_f32; 256];
    let mut out_r = vec![0.0_f32; 256];
    assert!(
        engine
            .queue_automation(
                AutomationEvent {
                    frame_offset: 64,
                    param: AutomationParam::Morph1D,
                    value: 2.0,
                },
                256,
            )
            .is_ok()
    );
    assert!(
        engine
            .queue_automation(
                AutomationEvent {
                    frame_offset: 128,
                    param: AutomationParam::FormantShift,
                    value: 4.0,
                },
                256,
            )
            .is_ok()
    );
    assert_eq!(
        engine.process_block_stereo_automated(&dirty, &dirty, &mut out_l, &mut out_r),
        Ok(256)
    );
    assert!(all_finite(&out_l));
    assert!(all_finite(&out_r));
    let snap = engine.meter_snapshot();
    assert!(snap.input_rms_db.is_finite());
    assert!(snap.output_rms_db.is_finite());
    assert!(engine.active_formant_hz(0).is_some());
    assert!(engine.active_formant_hz(9).is_none());
    let barks = engine.perceptual_bark_freqs();
    let mels = engine.perceptual_mel_freqs();
    assert!(barks[0] > 0.0 && mels[0] > 0.0);
    engine.clear_overload();
    assert!(!engine.meter_snapshot().overload);
}

#[test]
fn engine_mono_inplace_and_buffer_errors() {
    let cfg = match FormantVowelConfig::new(48_000.0, 1) {
        Ok(c) => c,
        Err(_) => return,
    };
    let mut engine = match FormantVowelEngine::new(cfg) {
        Ok(e) => e,
        Err(_) => return,
    };
    let mut buf = sine_buffer(800.0, 48_000.0, 128, 0.3);
    assert_eq!(engine.process_block_mono_inplace(&mut buf), Ok(128));
    assert!(all_finite(&buf));
    let mut short = vec![0.0_f32; 64];
    assert!(matches!(
        engine.process_block_mono(&buf, &mut short),
        Err(FormantVowelError::InvalidBufferLength { .. })
    ));
    assert!(engine.set_sample_rate(96_000.0).is_ok());
    assert!(engine.set_sample_rate(1_000.0).is_err());
    assert!(engine.set_q_scale(1.5).is_ok());
    assert!(engine.set_q_scale(20.0).is_err());
    assert!(engine.set_dry_wet(0.5).is_ok());
    assert!(engine.set_dry_wet(2.0).is_err());
    assert!(engine.set_drive(0.3).is_ok());
    assert!(engine.set_drive(-0.1).is_err());
    assert!(engine.set_tilt_db(3.0).is_ok());
    assert!(engine.set_tilt_db(40.0).is_err());
    assert!(engine.set_output_gain_db(-3.0).is_ok());
    assert!(engine.set_output_gain_db(60.0).is_err());
    assert!(engine.set_lfo(1.0, 0.2, LfoShape::Triangle).is_ok());
    assert!(engine.set_morph_xy(0.4, 0.6).is_ok());
    assert!(engine.set_morph_xy(-0.1, 0.5).is_err());
    assert!(engine.set_morph_1d(3.0).is_ok());
    assert!(engine.set_morph_1d(99.0).is_err());
    assert!(engine.set_formant_shift_semitones(2.0).is_ok());
    assert!(engine.set_formant_shift_semitones(48.0).is_err());
}

#[test]
fn engine_trajectory_from_slice_validation() {
    let one = [MorphKeyframe::default()];
    assert!(matches!(
        MorphTrajectory::from_slice(&one),
        Err(FormantVowelError::InvalidTrajectoryLength { .. })
    ));
    let two = [
        MorphKeyframe::new(0.0, 0, 1, 0.0, -2.0, 1.0),
        MorphKeyframe::new(1.0, 4, 0, 1.0, 2.0, 2.0),
    ];
    let traj = MorphTrajectory::from_slice(&two);
    assert!(traj.is_ok());
    if let Ok(t) = traj {
        assert_eq!(t.len(), 2);
        assert!(!t.is_empty());
        let mid = t.evaluate(0.5);
        assert!((mid.shift_semitones).abs() < 0.01);
    }
}
