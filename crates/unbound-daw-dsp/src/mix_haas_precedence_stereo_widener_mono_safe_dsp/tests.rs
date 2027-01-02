use super::{
    BassAnchorMode, ChannelPolarity, HaasConfig, HaasError, HaasErrorKind, HaasMode,
    HaasPrecedenceWidener, MonoGuardMode, WidenerPreset, cos_f64, db_to_gain_f32, db_to_gain_f64,
    exp_f64, gain_to_db_f32, gain_to_db_f64, ln_f64, log10_f64, measure_mono_loss_db,
    measure_stereo_correlation, pow2_f64, pow10_f64, sin_cos_f64, sin_f64, sqrt_f64, tan_f64,
    tanh_f64,
};

fn assert_approx(actual: f64, expected: f64, tol: f64) {
    let diff = if actual > expected {
        actual - expected
    } else {
        expected - actual
    };
    assert!(
        diff <= tol,
        "数值偏差超限：实际={actual:.8}，期望={expected:.8}，偏差={diff:.8}，容差={tol:.8}"
    );
}

fn fill_sine(buf: &mut [f32], sample_rate: f64, freq_hz: f64, amp: f32) {
    let mut i = 0;
    while i < buf.len() {
        let phase = core::f64::consts::TAU * freq_hz * (i as f64) / sample_rate;
        buf[i] = amp * (sin_f64(phase) as f32);
        i += 1;
    }
}

fn rms_f32(buf: &[f32]) -> f64 {
    if buf.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0;
    let mut i = 0;
    while i < buf.len() {
        let x = buf[i] as f64;
        sum += x * x;
        i += 1;
    }
    sqrt_f64(sum / (buf.len() as f64))
}

fn first_peak_index(buf: &[f32], threshold: f32) -> Option<usize> {
    let mut i = 0;
    while i < buf.len() {
        let v = if buf[i] < 0.0 { -buf[i] } else { buf[i] };
        if v >= threshold {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn contains_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
}

#[test]
fn pure_math_primitives_accuracy() {
    assert_approx(sqrt_f64(0.0), 0.0, 1.0e-12);
    assert_approx(sqrt_f64(-4.0), 0.0, 1.0e-12);
    assert_approx(sqrt_f64(2.0), core::f64::consts::SQRT_2, 1.0e-11);
    assert_approx(sqrt_f64(144.0), 12.0, 1.0e-11);

    let (s0, c0) = sin_cos_f64(0.0);
    assert_approx(s0, 0.0, 1.0e-11);
    assert_approx(c0, 1.0, 1.0e-11);

    let (sp, cp) = sin_cos_f64(core::f64::consts::FRAC_PI_6);
    assert_approx(sp, 0.5, 1.0e-10);
    assert_approx(cp, sqrt_f64(3.0) * 0.5, 1.0e-10);
    assert_approx(cos_f64(core::f64::consts::PI), -1.0, 1.0e-10);
    assert_approx(tan_f64(core::f64::consts::FRAC_PI_4), 1.0, 1.0e-9);

    assert_approx(exp_f64(0.0), 1.0, 1.0e-11);
    assert_approx(exp_f64(1.0), core::f64::consts::E, 1.0e-8);
    assert_approx(ln_f64(core::f64::consts::E), 1.0, 1.0e-8);
    assert_approx(log10_f64(1000.0), 3.0, 1.0e-8);
    assert_approx(pow10_f64(2.0), 100.0, 1.0e-7);
    assert_approx(pow2_f64(8.0), 256.0, 1.0e-7);

    assert_approx(tanh_f64(0.0), 0.0, 1.0e-10);
    assert_approx(tanh_f64(50.0), 1.0, 1.0e-10);
    assert_approx(tanh_f64(-50.0), -1.0, 1.0e-10);

    assert_approx(db_to_gain_f64(0.0), 1.0, 1.0e-9);
    assert_approx(db_to_gain_f64(-20.0), 0.1, 1.0e-7);
    assert_approx(gain_to_db_f64(db_to_gain_f64(-6.0)), -6.0, 1.0e-5);
    assert_approx(db_to_gain_f32(6.0) as f64, 1.995_262_3, 1.0e-4);
    assert_approx(gain_to_db_f32(0.5) as f64, -6.020_6, 1.0e-3);
}

#[test]
fn error_messages_and_enum_labels_are_simplified_chinese() {
    let kinds = [
        HaasErrorKind::InvalidSampleRate,
        HaasErrorKind::InvalidDelayMs,
        HaasErrorKind::InvalidCrossoverHz,
        HaasErrorKind::InvalidWidth,
        HaasErrorKind::InvalidStereoBalance,
        HaasErrorKind::InvalidDampingHz,
        HaasErrorKind::InvalidMonoProtection,
        HaasErrorKind::InvalidTiltDb,
        HaasErrorKind::InvalidMix,
        HaasErrorKind::InvalidOutputGainDb,
        HaasErrorKind::InvalidAllpassDepth,
        HaasErrorKind::InvalidAllpassStages,
        HaasErrorKind::InvalidCorrelationThreshold,
        HaasErrorKind::BufferLengthMismatch,
        HaasErrorKind::NonFiniteInput,
        HaasErrorKind::InvalidPresetIndex,
    ];
    let mut i = 0;
    while i < kinds.len() {
        let err = HaasError::new(kinds[i], 999.0);
        assert!(contains_cjk(err.message()));
        assert_eq!(err.kind(), kinds[i]);
        assert_approx(err.value(), 999.0, 1.0e-9);
        i += 1;
    }

    assert!(contains_cjk(HaasMode::LeftLeads.label_zh()));
    assert!(contains_cjk(HaasMode::RightLeads.label_zh()));
    assert!(contains_cjk(HaasMode::DualOffset.label_zh()));
    assert!(contains_cjk(HaasMode::MidSideDecorrelate.label_zh()));

    assert!(contains_cjk(MonoGuardMode::Off.label_zh()));
    assert!(contains_cjk(MonoGuardMode::DynamicSideCut.label_zh()));
    assert!(contains_cjk(MonoGuardMode::AllpassDecorrelate.label_zh()));
    assert!(contains_cjk(MonoGuardMode::CombNotchBalance.label_zh()));
    assert!(contains_cjk(MonoGuardMode::HybridSafe.label_zh()));

    assert!(contains_cjk(BassAnchorMode::Bypass.label_zh()));
    assert!(contains_cjk(BassAnchorMode::Lr12.label_zh()));
    assert!(contains_cjk(BassAnchorMode::Lr24.label_zh()));
}

#[test]
fn presets_load_and_validate_cleanly() {
    let mut engine = HaasPrecedenceWidener::new(48000.0).err().is_none();
    assert!(engine);
    engine = false;
    let _ = engine;

    let mut idx = 0;
    while idx < 5 {
        let preset_res = WidenerPreset::from_index(idx);
        assert!(preset_res.is_ok());
        if let Ok(preset) = preset_res {
            assert!(contains_cjk(preset.label_zh()));
            let cfg_res = HaasConfig::from_preset(preset, 48000.0);
            assert!(cfg_res.is_ok());
            if let Ok(cfg) = cfg_res {
                assert!(cfg.validate().is_ok());
                let widener_res = HaasPrecedenceWidener::with_config(cfg);
                assert!(widener_res.is_ok());
            }
        }
        idx += 1;
    }

    let bad = WidenerPreset::from_index(5);
    assert_eq!(
        bad.err().map(|e| e.kind()),
        Some(HaasErrorKind::InvalidPresetIndex)
    );
}

#[test]
fn config_validation_rejects_out_of_range_parameters() {
    let base = HaasConfig::default();

    let mut c = base;
    c.sample_rate = 1000.0;
    assert_eq!(
        c.validate().err().map(|e| e.kind()),
        Some(HaasErrorKind::InvalidSampleRate)
    );

    c = base;
    c.delay_ms = 55.0;
    assert_eq!(
        c.validate().err().map(|e| e.kind()),
        Some(HaasErrorKind::InvalidDelayMs)
    );

    c = base;
    c.secondary_delay_ms = -1.0;
    assert_eq!(
        c.validate().err().map(|e| e.kind()),
        Some(HaasErrorKind::InvalidDelayMs)
    );

    c = base;
    c.bass_crossover_hz = 10.0;
    assert_eq!(
        c.validate().err().map(|e| e.kind()),
        Some(HaasErrorKind::InvalidCrossoverHz)
    );

    c = base;
    c.damping_hz = 200.0;
    assert_eq!(
        c.validate().err().map(|e| e.kind()),
        Some(HaasErrorKind::InvalidDampingHz)
    );

    c = base;
    c.width = 2.5;
    assert_eq!(
        c.validate().err().map(|e| e.kind()),
        Some(HaasErrorKind::InvalidWidth)
    );

    c = base;
    c.balance_trim = -1.5;
    assert_eq!(
        c.validate().err().map(|e| e.kind()),
        Some(HaasErrorKind::InvalidStereoBalance)
    );

    c = base;
    c.mono_protection = 1.2;
    assert_eq!(
        c.validate().err().map(|e| e.kind()),
        Some(HaasErrorKind::InvalidMonoProtection)
    );

    c = base;
    c.correlation_threshold = 0.99;
    assert_eq!(
        c.validate().err().map(|e| e.kind()),
        Some(HaasErrorKind::InvalidCorrelationThreshold)
    );

    c = base;
    c.allpass_depth = -0.1;
    assert_eq!(
        c.validate().err().map(|e| e.kind()),
        Some(HaasErrorKind::InvalidAllpassDepth)
    );

    c = base;
    c.allpass_stages = 9;
    assert_eq!(
        c.validate().err().map(|e| e.kind()),
        Some(HaasErrorKind::InvalidAllpassStages)
    );

    c = base;
    c.tilt_db = 9.0;
    assert_eq!(
        c.validate().err().map(|e| e.kind()),
        Some(HaasErrorKind::InvalidTiltDb)
    );

    c = base;
    c.mix = f64::NAN;
    assert_eq!(
        c.validate().err().map(|e| e.kind()),
        Some(HaasErrorKind::InvalidMix)
    );

    c = base;
    c.output_gain_db = 30.0;
    assert_eq!(
        c.validate().err().map(|e| e.kind()),
        Some(HaasErrorKind::InvalidOutputGainDb)
    );
}

#[test]
fn bypass_mode_passes_signal_unchanged() {
    let cfg = HaasConfig {
        bypass: true,
        ..HaasConfig::default()
    };
    let widener_res = HaasPrecedenceWidener::with_config(cfg);
    assert!(widener_res.is_ok());
    if let Ok(mut widener) = widener_res {
        let mut left = [0.0f32; 256];
        let mut right = [0.0f32; 256];
        fill_sine(&mut left, 48000.0, 440.0, 0.5);
        fill_sine(&mut right, 48000.0, 660.0, 0.3);
        let orig_l = left;
        let orig_r = right;
        assert!(widener.process_block(&mut left, &mut right).is_ok());
        let mut i = 0;
        while i < left.len() {
            assert_approx(left[i] as f64, orig_l[i] as f64, 1.0e-6);
            assert_approx(right[i] as f64, orig_r[i] as f64, 1.0e-6);
            i += 1;
        }
    }
}

#[test]
fn left_and_right_leads_create_expected_haas_offset() {
    let make_engine = |mode: HaasMode| HaasConfig {
        sample_rate: 48000.0,
        mode,
        mono_guard: MonoGuardMode::Off,
        bass_anchor: BassAnchorMode::Bypass,
        delay_ms: 10.0,
        damping_hz: 18000.0,
        width: 1.0,
        auto_gain_comp: false,
        mix: 1.0,
        ..HaasConfig::default()
    };

    let cfg_l = make_engine(HaasMode::LeftLeads);
    let cfg_r = make_engine(HaasMode::RightLeads);
    let res_l = HaasPrecedenceWidener::with_config(cfg_l);
    let res_r = HaasPrecedenceWidener::with_config(cfg_r);
    assert!(res_l.is_ok() && res_r.is_ok());

    if let (Ok(mut wl), Ok(mut wr)) = (res_l, res_r) {
        let mut mono = [0.0f32; 1024];
        mono[0] = 0.9;
        let mut ll = [0.0f32; 1024];
        let mut lr = [0.0f32; 1024];
        let mut rl = [0.0f32; 1024];
        let mut rr = [0.0f32; 1024];
        assert!(wl.process_mono_to_stereo(&mono, &mut ll, &mut lr).is_ok());
        assert!(wr.process_mono_to_stereo(&mono, &mut rl, &mut rr).is_ok());

        let peak_ll = first_peak_index(&ll, 0.25);
        let peak_lr = first_peak_index(&lr, 0.08);
        assert!(peak_ll.is_some() && peak_lr.is_some());
        if let (Some(i_l), Some(i_r)) = (peak_ll, peak_lr) {
            assert!(i_l < 10);
            assert!(i_r > 400);
        }

        let peak_rl = first_peak_index(&rl, 0.08);
        let peak_rr = first_peak_index(&rr, 0.25);
        assert!(peak_rl.is_some() && peak_rr.is_some());
        if let (Some(i_l), Some(i_r)) = (peak_rl, peak_rr) {
            assert!(i_r < 10);
            assert!(i_l > 400);
        }
    }
}

#[test]
fn comb_guard_reduces_mono_cancellation_notch_depth() {
    let raw_cfg = HaasConfig {
        sample_rate: 48000.0,
        mode: HaasMode::LeftLeads,
        mono_guard: MonoGuardMode::Off,
        bass_anchor: BassAnchorMode::Bypass,
        delay_ms: 5.0,
        mono_protection: 0.9,
        allpass_depth: 0.7,
        allpass_stages: 4,
        mix: 1.0,
        ..HaasConfig::default()
    };
    let safe_cfg = HaasConfig {
        mono_guard: MonoGuardMode::HybridSafe,
        ..raw_cfg
    };

    let raw_res = HaasPrecedenceWidener::with_config(raw_cfg);
    let safe_res = HaasPrecedenceWidener::with_config(safe_cfg);
    assert!(raw_res.is_ok() && safe_res.is_ok());

    if let (Ok(raw), Ok(safe)) = (raw_res, safe_res) {
        let rep_raw = raw.analyze_comb_spectrum();
        let rep_safe = safe.analyze_comb_spectrum();
        assert!(
            rep_safe.worst_notch_db > rep_raw.worst_notch_db + 3.0,
            "单声道保护应显著抬高最差梳状陷波：无保护={:.2} dB，混合保护={:.2} dB",
            rep_raw.worst_notch_db,
            rep_safe.worst_notch_db
        );
        assert!(rep_safe.ripple_db < rep_raw.ripple_db);

        let mut i = 1;
        while i < rep_safe.probe_freqs_hz.len() {
            assert!(rep_safe.probe_freqs_hz[i] > rep_safe.probe_freqs_hz[i - 1]);
            i += 1;
        }
    }
}

#[test]
fn bass_anchor_keeps_low_frequencies_mono_coherent() {
    let cfg = HaasConfig {
        sample_rate: 48000.0,
        mode: HaasMode::LeftLeads,
        mono_guard: MonoGuardMode::Off,
        bass_anchor: BassAnchorMode::Lr24,
        bass_crossover_hz: 180.0,
        delay_ms: 14.0,
        width: 1.5,
        auto_gain_comp: false,
        mix: 1.0,
        ..HaasConfig::default()
    };
    let res = HaasPrecedenceWidener::with_config(cfg);
    assert!(res.is_ok());
    if let Ok(mut widener) = res {
        let mut mono = [0.0f32; 4096];
        fill_sine(&mut mono, 48000.0, 55.0, 0.6);
        let mut left = [0.0f32; 4096];
        let mut right = [0.0f32; 4096];
        assert!(
            widener
                .process_mono_to_stereo(&mono, &mut left, &mut right)
                .is_ok()
        );
        let corr_res = measure_stereo_correlation(&left[1024..], &right[1024..]);
        assert!(corr_res.is_ok());
        if let Ok(corr) = corr_res {
            assert!(
                corr > 0.92,
                "低频锚定后 55 Hz 相关性应保持高值，实际={corr:.4}"
            );
        }
    }
}

#[test]
fn dynamic_mono_guard_attenuates_antiphase_side_energy() {
    let off_cfg = HaasConfig {
        sample_rate: 48000.0,
        mode: HaasMode::LeftLeads,
        mono_guard: MonoGuardMode::Off,
        bass_anchor: BassAnchorMode::Bypass,
        delay_ms: 0.0,
        polarity: ChannelPolarity::InvertDelayed,
        width: 1.4,
        mono_protection: 0.95,
        correlation_threshold: 0.3,
        auto_gain_comp: false,
        mix: 1.0,
        ..HaasConfig::default()
    };
    let guard_cfg = HaasConfig {
        mono_guard: MonoGuardMode::DynamicSideCut,
        ..off_cfg
    };

    let res_off = HaasPrecedenceWidener::with_config(off_cfg);
    let res_guard = HaasPrecedenceWidener::with_config(guard_cfg);
    assert!(res_off.is_ok() && res_guard.is_ok());

    if let (Ok(mut w_off), Ok(mut w_guard)) = (res_off, res_guard) {
        let mut mono = [0.0f32; 4096];
        fill_sine(&mut mono, 48000.0, 1000.0, 0.5);
        let mut off_l = [0.0f32; 4096];
        let mut off_r = [0.0f32; 4096];
        let mut g_l = [0.0f32; 4096];
        let mut g_r = [0.0f32; 4096];
        assert!(
            w_off
                .process_mono_to_stereo(&mono, &mut off_l, &mut off_r)
                .is_ok()
        );
        assert!(
            w_guard
                .process_mono_to_stereo(&mono, &mut g_l, &mut g_r)
                .is_ok()
        );

        let tele_guard = w_guard.telemetry();
        assert!(tele_guard.guard_attenuation_db < -3.0);
        let side_off = rms_f32(&off_l[2048..]);
        let side_guard = rms_f32(&g_l[2048..]);
        assert!(side_guard < side_off * 0.5);
    }
}

#[test]
fn block_interleaved_and_mono_to_stereo_match_and_validate_inputs() {
    let cfg = HaasConfig::from_preset(WidenerPreset::MasterSafeWide, 48000.0);
    assert!(cfg.is_ok());
    if let Ok(c) = cfg {
        let r1 = HaasPrecedenceWidener::with_config(c);
        let r2 = HaasPrecedenceWidener::with_config(c);
        let r3 = HaasPrecedenceWidener::with_config(c);
        assert!(r1.is_ok() && r2.is_ok() && r3.is_ok());
        if let (Ok(mut w1), Ok(mut w2), Ok(mut w3)) = (r1, r2, r3) {
            let mut mono = [0.0f32; 128];
            fill_sine(&mut mono, 48000.0, 880.0, 0.4);
            let mut bl = mono;
            let mut br = mono;
            let mut inter = [0.0f32; 256];
            let mut i = 0;
            while i < 128 {
                inter[i * 2] = mono[i];
                inter[i * 2 + 1] = mono[i];
                i += 1;
            }
            let mut ml = [0.0f32; 128];
            let mut mr = [0.0f32; 128];

            assert!(w1.process_block(&mut bl, &mut br).is_ok());
            assert!(w2.process_interleaved(&mut inter).is_ok());
            assert!(w3.process_mono_to_stereo(&mono, &mut ml, &mut mr).is_ok());

            let mut j = 0;
            while j < 128 {
                assert_approx(bl[j] as f64, inter[j * 2] as f64, 1.0e-6);
                assert_approx(br[j] as f64, inter[j * 2 + 1] as f64, 1.0e-6);
                assert_approx(bl[j] as f64, ml[j] as f64, 1.0e-6);
                assert_approx(br[j] as f64, mr[j] as f64, 1.0e-6);
                j += 1;
            }

            let mut short_r = [0.0f32; 64];
            assert_eq!(
                w1.process_block(&mut bl, &mut short_r)
                    .err()
                    .map(|e| e.kind()),
                Some(HaasErrorKind::BufferLengthMismatch)
            );
            let mut odd = [0.0f32; 3];
            assert_eq!(
                w1.process_interleaved(&mut odd).err().map(|e| e.kind()),
                Some(HaasErrorKind::BufferLengthMismatch)
            );
            let mut nan_l = [f32::NAN; 4];
            let mut ok_r = [0.0f32; 4];
            assert_eq!(
                w1.process_block(&mut nan_l, &mut ok_r)
                    .err()
                    .map(|e| e.kind()),
                Some(HaasErrorKind::NonFiniteInput)
            );
        }
    }
}

#[test]
fn telemetry_tracks_overdrive_protection_and_reset_clears_state() {
    let cfg = HaasConfig {
        output_gain_db: 18.0,
        auto_gain_comp: false,
        ..HaasConfig::default()
    };
    let res = HaasPrecedenceWidener::with_config(cfg);
    assert!(res.is_ok());
    if let Ok(mut widener) = res {
        let mut mono = [0.0f32; 512];
        fill_sine(&mut mono, 48000.0, 440.0, 0.8);
        let mut left = [0.0f32; 512];
        let mut right = [0.0f32; 512];
        assert!(
            widener
                .process_mono_to_stereo(&mono, &mut left, &mut right)
                .is_ok()
        );

        let mut i = 0;
        while i < left.len() {
            assert!(left[i].is_finite() && left[i] >= -1.0 && left[i] <= 1.0);
            assert!(right[i].is_finite() && right[i] >= -1.0 && right[i] <= 1.0);
            i += 1;
        }

        let tele = widener.telemetry();
        assert_eq!(tele.processed_frames, 512);
        assert!(tele.clipped_samples > 0);
        assert!(tele.input_rms_db > -20.0);
        assert!(tele.output_rms_db > -20.0);

        let loss_res = measure_mono_loss_db(&left, &right);
        assert!(loss_res.is_ok());
        if let Ok(loss) = loss_res {
            assert!(loss >= 0.0);
        }

        widener.reset();
        let after = widener.telemetry();
        assert_eq!(after.processed_frames, 0);
        assert_eq!(after.clipped_samples, 0);
        assert_approx(after.correlation, 1.0, 1.0e-9);
    }
}

#[test]
fn recommended_gain_compensation_and_allpass_decorrelation() {
    let narrow = HaasConfig {
        width: 0.8,
        delay_ms: 0.0,
        mix: 1.0,
        ..HaasConfig::default()
    };
    let wide = HaasConfig {
        width: 1.8,
        delay_ms: 25.0,
        mix: 1.0,
        mono_guard: MonoGuardMode::AllpassDecorrelate,
        allpass_depth: 0.9,
        allpass_stages: 6,
        ..HaasConfig::default()
    };
    let rn = HaasPrecedenceWidener::with_config(narrow);
    let rw = HaasPrecedenceWidener::with_config(wide);
    assert!(rn.is_ok() && rw.is_ok());
    if let (Ok(wn), Ok(mut ww)) = (rn, rw) {
        assert_approx(wn.recommended_gain_compensation_db(), 0.0, 1.0e-6);
        assert!(ww.recommended_gain_compensation_db() < -0.5);

        let mut mono = [0.0f32; 2048];
        fill_sine(&mut mono, 48000.0, 1200.0, 0.5);
        let mut left = [0.0f32; 2048];
        let mut right = [0.0f32; 2048];
        assert!(
            ww.process_mono_to_stereo(&mono, &mut left, &mut right)
                .is_ok()
        );
        let corr = measure_stereo_correlation(&left[512..], &right[512..]);
        assert!(corr.is_ok());
        if let Ok(r) = corr {
            assert!(r < 0.99);
        }
    }
}
