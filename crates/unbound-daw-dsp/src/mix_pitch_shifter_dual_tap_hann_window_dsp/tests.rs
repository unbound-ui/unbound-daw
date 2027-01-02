use super::{
    DualTapPitchShifter, InterpolationMode, PitchShifterConfig, PitchShifterError,
    PitchShifterPreset, TAU, WindowBlendMode, audit_config, db_to_linear, eval_window,
    linear_to_db, pow2_f64, sin_f64,
};

fn zero_crossing_freq(samples: &[f32], sample_rate: f64) -> f64 {
    let mut crossings = 0usize;
    let mut first = None::<usize>;
    let mut last = 0usize;
    let mut i = 1usize;
    while i < samples.len() {
        if samples[i - 1] <= 0.0 && samples[i] > 0.0 {
            if first.is_none() {
                first = Some(i);
            }
            last = i;
            crossings += 1;
        }
        i += 1;
    }
    match first {
        Some(f) if crossings > 2 && last > f => {
            ((crossings - 1) as f64) * sample_rate / ((last - f) as f64)
        }
        _ => 0.0,
    }
}

#[test]
fn math_primitives_accuracy() {
    let r_oct = pow2_f64(1.0);
    assert!((r_oct - 2.0).abs() < 1.0e-10);
    let r_down = pow2_f64(-1.0);
    assert!((r_down - 0.5).abs() < 1.0e-10);
    let lin = db_to_linear(6.020_599_913_279_624);
    assert!((lin - 2.0).abs() < 1.0e-7);
    let db = linear_to_db(2.0);
    assert!((db - 6.020_599_913_279_624).abs() < 1.0e-6);
    assert!(sin_f64(0.0).abs() < 1.0e-12);
    assert!((sin_f64(TAU * 0.25) - 1.0).abs() < 1.0e-12);
}

#[test]
fn hann_cola_and_power_invariants() {
    let mut cfg = PitchShifterConfig::default();
    cfg.window_blend = WindowBlendMode::HannAmplitudeCola;
    let audit_amp = match audit_config(&cfg) {
        Ok(a) => a,
        Err(e) => {
            assert!(false, "{}", e.message());
            return;
        }
    };
    assert!(audit_amp.cola_max_error < 1.0e-12);
    assert!(audit_amp.feedback_stable);

    cfg.window_blend = WindowBlendMode::HannSqrtPower;
    let audit_pwr = match audit_config(&cfg) {
        Ok(a) => a,
        Err(e) => {
            assert!(false, "{}", e.message());
            return;
        }
    };
    assert!(audit_pwr.cola_max_error < 1.0e-12);

    assert!(eval_window(0.0, WindowBlendMode::HannAmplitudeCola).abs() < 1.0e-12);
    assert!((eval_window(0.5, WindowBlendMode::HannAmplitudeCola) - 1.0).abs() < 1.0e-12);
}

#[test]
fn validation_rejects_out_of_range_and_uses_chinese_messages() {
    let mut cfg = PitchShifterConfig::default();
    cfg.sample_rate = 100.0;
    assert_eq!(cfg.validate(), Err(PitchShifterError::InvalidSampleRate));
    assert!(
        PitchShifterError::InvalidSampleRate
            .message()
            .contains("采样率")
    );

    cfg = PitchShifterConfig::default();
    cfg.window_samples = 16;
    assert_eq!(cfg.validate(), Err(PitchShifterError::InvalidWindowSize));
    assert!(
        PitchShifterError::InvalidWindowSize
            .message()
            .contains("窗口长度")
    );

    cfg = PitchShifterConfig::default();
    cfg.semitones = 48.0;
    assert_eq!(cfg.validate(), Err(PitchShifterError::InvalidSemitones));
    assert!(
        PitchShifterError::InvalidSemitones
            .message()
            .contains("移调半音数")
    );

    cfg = PitchShifterConfig::default();
    cfg.cents = f64::NAN;
    assert_eq!(cfg.validate(), Err(PitchShifterError::InvalidCents));

    cfg = PitchShifterConfig::default();
    cfg.mix = 1.5;
    assert_eq!(cfg.validate(), Err(PitchShifterError::InvalidMix));

    cfg = PitchShifterConfig::default();
    cfg.feedback = 0.99;
    assert_eq!(cfg.validate(), Err(PitchShifterError::InvalidFeedback));

    cfg = PitchShifterConfig::default();
    cfg.high_cut_hz = 24_000.0;
    assert_eq!(cfg.validate(), Err(PitchShifterError::InvalidHighCutHz));

    cfg = PitchShifterConfig::default();
    cfg.stereo_phase_offset = 0.9;
    assert_eq!(cfg.validate(), Err(PitchShifterError::InvalidStereoOffset));
}

#[test]
fn unison_preserves_unity_amplitude_and_frequency() {
    let mut cfg = PitchShifterConfig::default();
    cfg.sample_rate = 48_000.0;
    cfg.window_samples = 1024;
    cfg.semitones = 0.0;
    cfg.cents = 0.0;
    cfg.mix = 1.0;
    cfg.smoothing_ms = 0.0;
    cfg.interpolation = InterpolationMode::CubicHermite;

    let mut shifter = match DualTapPitchShifter::new(cfg) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{}", e.message());
            return;
        }
    };

    let freq = 440.0;
    let total = 8192usize;
    let mut out = [0.0f32; 8192];
    let mut i = 0usize;
    while i < total {
        let x = (0.5 * sin_f64(TAU * freq * (i as f64) / 48_000.0)) as f32;
        out[i] = shifter.process_mono_sample(x);
        i += 1;
    }

    let measured = zero_crossing_freq(&out[2048..], 48_000.0);
    assert!((measured - freq).abs() < 3.0);
    let tel = shifter.telemetry_left();
    assert!((tel.window_gain_sum - 1.0).abs() < 1.0e-12);
    assert!(tel.peak_out > 0.45 && tel.peak_out < 0.55);
}

#[test]
fn octave_up_and_down_shift_pitch_accurately() {
    let sr = 48_000.0;
    let in_freq = 440.0;

    let mut cfg_up = PitchShifterConfig::default();
    cfg_up.sample_rate = sr;
    cfg_up.window_samples = 1024;
    cfg_up.semitones = 12.0;
    cfg_up.mix = 1.0;
    cfg_up.smoothing_ms = 0.0;
    cfg_up.interpolation = InterpolationMode::Lagrange4;

    let mut up = match DualTapPitchShifter::new(cfg_up) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{}", e.message());
            return;
        }
    };

    let mut out_up = [0.0f32; 12288];
    let mut i = 0usize;
    while i < out_up.len() {
        let x = (0.5 * sin_f64(TAU * in_freq * (i as f64) / sr)) as f32;
        out_up[i] = up.process_mono_sample(x);
        i += 1;
    }
    let f_up = zero_crossing_freq(&out_up[4096..], sr);
    assert!(f_up > 840.0 && f_up < 920.0);

    let mut cfg_dn = cfg_up;
    cfg_dn.window_samples = 2048;
    cfg_dn.semitones = -12.0;
    cfg_dn.interpolation = InterpolationMode::Linear;

    let mut dn = match DualTapPitchShifter::new(cfg_dn) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{}", e.message());
            return;
        }
    };

    let mut out_dn = [0.0f32; 16384];
    let mut j = 0usize;
    while j < out_dn.len() {
        let x = (0.5 * sin_f64(TAU * in_freq * (j as f64) / sr)) as f32;
        out_dn[j] = dn.process_mono_sample(x);
        j += 1;
    }
    let f_dn = zero_crossing_freq(&out_dn[6144..], sr);
    assert!(f_dn > 200.0 && f_dn < 245.0);
}

#[test]
fn stereo_offset_bypass_and_sanitization() {
    let cfg = PitchShifterConfig::default().with_preset(PitchShifterPreset::ShimmerFeedback);
    assert!(cfg.validate().is_ok());
    assert!(
        PitchShifterPreset::ShimmerFeedback
            .label_zh()
            .contains("泛音")
    );

    let mut shifter = match DualTapPitchShifter::new(cfg) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{}", e.message());
            return;
        }
    };

    let mut in_l = [0.0f32; 256];
    let mut in_r = [0.0f32; 256];
    let mut out_l = [0.0f32; 256];
    let mut out_r = [0.0f32; 256];
    in_l[0] = f32::NAN;
    in_l[1] = f32::INFINITY;
    in_l[2] = 0.25;
    in_r[2] = -0.25;

    assert!(
        shifter
            .process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r)
            .is_ok()
    );
    let mut k = 0usize;
    while k < out_l.len() {
        assert!(out_l[k].is_finite());
        assert!(out_r[k].is_finite());
        k += 1;
    }
    assert!(shifter.telemetry_left().non_finite_sanitized_count >= 2);
    assert_ne!(
        shifter.telemetry_left().tap0_phase,
        shifter.telemetry_right().tap0_phase
    );

    shifter.set_bypass(true);
    let (bl, br) = shifter.process_stereo_frame(0.35, -0.45);
    assert!((bl - 0.35).abs() < 1.0e-6);
    assert!((br + 0.45).abs() < 1.0e-6);
}

#[test]
fn interleaved_and_buffer_length_checks() {
    let cfg = PitchShifterConfig::default().with_preset(PitchShifterPreset::VocalDoubler);
    let mut shifter = match DualTapPitchShifter::new(cfg) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{}", e.message());
            return;
        }
    };

    let inp = [0.1f32; 8];
    let mut out_bad = [0.0f32; 6];
    assert_eq!(
        shifter.process_interleaved(2, &inp, &mut out_bad),
        Err(PitchShifterError::BufferLengthMismatch)
    );
    assert_eq!(
        shifter.process_interleaved(3, &inp, &mut [0.0f32; 8]),
        Err(PitchShifterError::InvalidChannelCount)
    );
    let mut out_ok = [0.0f32; 8];
    assert!(shifter.process_interleaved(2, &inp, &mut out_ok).is_ok());
    assert_eq!(shifter.telemetry_left().processed_frames, 4);
    assert_eq!(shifter.telemetry_right().processed_frames, 4);
}

#[test]
fn feedback_stays_bounded_with_soft_limiter() {
    let mut cfg = PitchShifterConfig::default();
    cfg.sample_rate = 48_000.0;
    cfg.window_samples = 512;
    cfg.semitones = 7.0;
    cfg.mix = 1.0;
    cfg.feedback = 0.9;
    cfg.soft_clip_feedback = true;
    cfg.smoothing_ms = 0.0;

    let mut shifter = match DualTapPitchShifter::new(cfg) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{}", e.message());
            return;
        }
    };

    let mut i = 0usize;
    while i < 16_384 {
        let x = if i < 64 { 0.8f32 } else { 0.0f32 };
        let y = shifter.process_mono_sample(x);
        assert!(y.is_finite());
        assert!(y.abs() < 2.5);
        i += 1;
    }
    assert!(shifter.telemetry_left().peak_out > 0.1);
}
