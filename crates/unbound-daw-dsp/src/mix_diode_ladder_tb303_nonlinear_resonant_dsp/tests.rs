use super::{
    DiodeFilterMode, OversamplingFactor, Tb303DiodeLadderDsp, Tb303DiodeLadderStereoDsp,
    Tb303FilterError, Tb303FilterParams, db_to_linear_f64, exp_f64, rms_f32, sin_cos_f64, sqrt_f64,
    tan_f64, tanh_f64,
};

fn build_sine(freq_hz: f32, sample_rate_hz: f32, len: usize, amp: f32) -> [f32; 2048] {
    let mut buf = [0.0f32; 2048];
    let n = len.min(buf.len());
    let two_pi = 2.0 * core::f64::consts::PI;
    let mut i = 0usize;
    while i < n {
        let phase = two_pi * (freq_hz as f64) * (i as f64) / (sample_rate_hz as f64);
        let (s, _) = sin_cos_f64(phase);
        buf[i] = (s as f32) * amp;
        i += 1;
    }
    buf
}

fn contains_cjk(text: &str) -> bool {
    text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
}

#[test]
fn math_helpers_are_accurate() {
    assert!((sqrt_f64(9.0) - 3.0).abs() < 1.0e-10);
    assert!((sqrt_f64(2.0) - core::f64::consts::SQRT_2).abs() < 1.0e-10);
    assert!((exp_f64(0.0) - 1.0).abs() < 1.0e-12);
    assert!((exp_f64(1.0) - core::f64::consts::E).abs() < 1.0e-10);
    assert!((tanh_f64(0.0)).abs() < 1.0e-12);
    assert!((tanh_f64(1.0) - 0.761_594_155_955_764_9).abs() < 1.0e-9);
    assert!((tanh_f64(-20.0) + 1.0).abs() < 1.0e-12);
    let (s, c) = sin_cos_f64(core::f64::consts::PI * 0.25);
    assert!((s - 0.707_106_781_186_547_6).abs() < 1.0e-8);
    assert!((c - 0.707_106_781_186_547_6).abs() < 1.0e-8);
    assert!((tan_f64(core::f64::consts::PI * 0.25) - 1.0).abs() < 1.0e-8);
    assert!((db_to_linear_f64(6.020_599_9) - 2.0).abs() < 1.0e-5);
}

#[test]
fn validation_errors_use_simplified_chinese() {
    let all = [
        Tb303FilterError::InvalidSampleRate,
        Tb303FilterError::InvalidBlockSize,
        Tb303FilterError::InvalidCutoff,
        Tb303FilterError::InvalidResonance,
        Tb303FilterError::InvalidDrive,
        Tb303FilterError::InvalidEnvMod,
        Tb303FilterError::InvalidAccent,
        Tb303FilterError::InvalidDecayMs,
        Tb303FilterError::InvalidFeedbackHpf,
        Tb303FilterError::InvalidDryWet,
        Tb303FilterError::InvalidOutputGain,
        Tb303FilterError::BufferLengthMismatch,
        Tb303FilterError::InvalidStereoSpread,
    ];
    for err in all {
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert!(contains_cjk(msg));
    }

    assert_eq!(
        Tb303DiodeLadderDsp::new(1000.0, Tb303FilterParams::default()).err(),
        Some(Tb303FilterError::InvalidSampleRate)
    );
    let mut bad = Tb303FilterParams::default();
    bad.cutoff_hz = 5.0;
    assert_eq!(bad.validate(), Err(Tb303FilterError::InvalidCutoff));
    bad = Tb303FilterParams::default();
    bad.resonance = 1.5;
    assert_eq!(bad.validate(), Err(Tb303FilterError::InvalidResonance));
    bad = Tb303FilterParams::default();
    bad.drive = 0.01;
    assert_eq!(bad.validate(), Err(Tb303FilterError::InvalidDrive));
    bad = Tb303FilterParams::default();
    bad.env_mod = -0.1;
    assert_eq!(bad.validate(), Err(Tb303FilterError::InvalidEnvMod));
    bad = Tb303FilterParams::default();
    bad.accent = 2.0;
    assert_eq!(bad.validate(), Err(Tb303FilterError::InvalidAccent));
    bad = Tb303FilterParams::default();
    bad.decay_ms = 5.0;
    assert_eq!(bad.validate(), Err(Tb303FilterError::InvalidDecayMs));
    bad = Tb303FilterParams::default();
    bad.feedback_hpf_hz = 1000.0;
    assert_eq!(bad.validate(), Err(Tb303FilterError::InvalidFeedbackHpf));
    bad = Tb303FilterParams::default();
    bad.dry_wet = -0.2;
    assert_eq!(bad.validate(), Err(Tb303FilterError::InvalidDryWet));
    bad = Tb303FilterParams::default();
    bad.output_gain_db = 30.0;
    assert_eq!(bad.validate(), Err(Tb303FilterError::InvalidOutputGain));
}

#[test]
fn lowpass_attenuates_high_frequencies() {
    let sr = 48_000.0;
    let params = Tb303FilterParams {
        cutoff_hz: 450.0,
        resonance: 0.25,
        drive: 1.0,
        env_mod: 0.0,
        oversampling: OversamplingFactor::X2,
        ..Tb303FilterParams::default()
    };
    let low_in = build_sine(110.0, sr, 2048, 0.35);
    let high_in = build_sine(6_500.0, sr, 2048, 0.35);
    let mut low_out = [0.0f32; 2048];
    let mut high_out = [0.0f32; 2048];

    let mut dsp_low = match Tb303DiodeLadderDsp::new(sr, params) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{}", e.message_zh()),
    };
    let mut dsp_high = match Tb303DiodeLadderDsp::new(sr, params) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{}", e.message_zh()),
    };
    assert!(dsp_low.process_block(&low_in, &mut low_out).is_ok());
    assert!(dsp_high.process_block(&high_in, &mut high_out).is_ok());

    let rms_low = rms_f32(&low_out[512..]);
    let rms_high = rms_f32(&high_out[512..]);
    assert!(rms_low > 0.05);
    assert!(rms_low > rms_high * 8.0);
}

#[test]
fn resonance_boosts_near_cutoff_and_stays_bounded_at_max() {
    let sr = 48_000.0;
    let sig = build_sine(900.0, sr, 2048, 0.15);
    let mut out_flat = [0.0f32; 2048];
    let mut out_res = [0.0f32; 2048];
    let mut out_max = [0.0f32; 2048];

    let p_flat = Tb303FilterParams {
        cutoff_hz: 900.0,
        resonance: 0.0,
        drive: 1.0,
        env_mod: 0.0,
        oversampling: OversamplingFactor::X2,
        ..Tb303FilterParams::default()
    };
    let p_res = Tb303FilterParams {
        resonance: 0.85,
        ..p_flat
    };
    let p_max = Tb303FilterParams {
        resonance: 1.0,
        drive: 12.0,
        ..p_flat
    };

    let mut d_flat = match Tb303DiodeLadderDsp::new(sr, p_flat) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{}", e.message_zh()),
    };
    let mut d_res = match Tb303DiodeLadderDsp::new(sr, p_res) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{}", e.message_zh()),
    };
    let mut d_max = match Tb303DiodeLadderDsp::new(sr, p_max) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{}", e.message_zh()),
    };

    assert!(d_flat.process_block(&sig, &mut out_flat).is_ok());
    assert!(d_res.process_block(&sig, &mut out_res).is_ok());
    let t_max = match d_max.process_block(&sig, &mut out_max) {
        Ok(t) => t,
        Err(e) => return assert!(false, "{}", e.message_zh()),
    };

    let rms_flat = rms_f32(&out_flat[512..]);
    let rms_res = rms_f32(&out_res[512..]);
    assert!(rms_res > rms_flat * 1.4);
    assert!(t_max.peak_out.is_finite());
    assert!(t_max.peak_out <= 4.0);
}

#[test]
fn impulse_decays_stably_across_oversampling_modes() {
    let modes = [
        OversamplingFactor::X1,
        OversamplingFactor::X2,
        OversamplingFactor::X4,
    ];
    for os in modes {
        let mut inp = [0.0f32; 2048];
        inp[0] = 1.0;
        let mut out = [0.0f32; 2048];
        let params = Tb303FilterParams {
            cutoff_hz: 1_000.0,
            resonance: 0.35,
            oversampling: os,
            env_mod: 0.0,
            ..Tb303FilterParams::default()
        };
        let mut dsp = match Tb303DiodeLadderDsp::new(48_000.0, params) {
            Ok(v) => v,
            Err(e) => return assert!(false, "{}", e.message_zh()),
        };
        assert_eq!(dsp.effective_sample_rate(), 48_000.0 * (os.factor() as f32));
        assert!(dsp.process_block(&inp, &mut out).is_ok());
        assert!(out.iter().all(|s| s.is_finite()));
        let head = rms_f32(&out[..256]);
        let tail = rms_f32(&out[1536..]);
        assert!(head > tail);
        assert!(contains_cjk(os.label_zh()));
    }
}

#[test]
fn envelope_and_accent_sweep_cutoff_and_decay() {
    let params = Tb303FilterParams {
        cutoff_hz: 300.0,
        resonance: 0.5,
        env_mod: 0.85,
        accent: 0.9,
        decay_ms: 80.0,
        ..Tb303FilterParams::default()
    };
    let mut dsp = match Tb303DiodeLadderDsp::new(48_000.0, params) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{}", e.message_zh()),
    };
    dsp.trigger_env();
    let mut i = 0usize;
    while i < 200 {
        let _ = dsp.process_sample(0.1);
        i += 1;
    }
    let fc_normal = dsp.last_telemetry().effective_cutoff_hz;
    assert!(fc_normal > 600.0);

    dsp.reset();
    dsp.trigger_accent_env();
    let mut j = 0usize;
    while j < 200 {
        let _ = dsp.process_sample(0.1);
        j += 1;
    }
    let fc_accent = dsp.last_telemetry().effective_cutoff_hz;
    assert!(fc_accent > fc_normal);

    let mut k = 0usize;
    while k < 12_000 {
        let _ = dsp.process_sample(0.0);
        k += 1;
    }
    let fc_rest = dsp.last_telemetry().effective_cutoff_hz;
    assert!(fc_rest < 350.0);
}

#[test]
fn filter_modes_produce_distinct_outputs() {
    let sig = build_sine(1_200.0, 48_000.0, 512, 0.3);
    let modes = [
        DiodeFilterMode::AcidLowpass,
        DiodeFilterMode::BandpassResonant,
        DiodeFilterMode::NotchCharacter,
        DiodeFilterMode::HighpassDrain,
    ];
    let mut rms_vals = [0.0f32; 4];
    let mut idx = 0usize;
    while idx < modes.len() {
        let p = Tb303FilterParams {
            cutoff_hz: 600.0,
            resonance: 0.6,
            env_mod: 0.0,
            mode: modes[idx],
            ..Tb303FilterParams::default()
        };
        let mut d = match Tb303DiodeLadderDsp::new(48_000.0, p) {
            Ok(v) => v,
            Err(e) => return assert!(false, "{}", e.message_zh()),
        };
        let mut out = [0.0f32; 512];
        assert!(d.process_block(&sig[..512], &mut out).is_ok());
        rms_vals[idx] = rms_f32(&out[128..]);
        assert!(rms_vals[idx].is_finite());
        assert!(contains_cjk(modes[idx].label_zh()));
        idx += 1;
    }
    assert!((rms_vals[0] - rms_vals[3]).abs() > 0.01);
}

#[test]
fn sanitizes_non_finite_inputs_and_handles_buffer_errors() {
    let mut dsp = match Tb303DiodeLadderDsp::new(48_000.0, Tb303FilterParams::default()) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{}", e.message_zh()),
    };
    let inp = [0.2, f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -0.2, 0.1];
    let mut out = [0.0f32; 6];
    let t = match dsp.process_block(&inp, &mut out) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{}", e.message_zh()),
    };
    assert_eq!(t.non_finite_sanitized_count, 3);
    assert!(out.iter().all(|s| s.is_finite()));

    let mut short = [0.0f32; 4];
    assert_eq!(
        dsp.process_block(&inp, &mut short),
        Err(Tb303FilterError::BufferLengthMismatch)
    );
    let empty: [f32; 0] = [];
    let mut empty_out: [f32; 0] = [];
    assert_eq!(
        dsp.process_block(&empty, &mut empty_out),
        Err(Tb303FilterError::InvalidBlockSize)
    );
}

#[test]
fn stereo_spread_and_determinism_hash_work() {
    let params = Tb303FilterParams {
        cutoff_hz: 700.0,
        resonance: 0.65,
        env_mod: 0.0,
        ..Tb303FilterParams::default()
    };
    let mut st = match Tb303DiodeLadderStereoDsp::new(48_000.0, params, 0.12) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{}", e.message_zh()),
    };
    assert_eq!(st.cutoff_spread(), 0.12);
    let sig = build_sine(700.0, 48_000.0, 512, 0.25);
    let mut out_l = [0.0f32; 512];
    let mut out_r = [0.0f32; 512];
    assert!(
        st.process_stereo_block(&sig[..512], &sig[..512], &mut out_l, &mut out_r)
            .is_ok()
    );
    let mut diff_sum = 0.0f32;
    let mut i = 128usize;
    while i < 512 {
        diff_sum += (out_l[i] - out_r[i]).abs();
        i += 1;
    }
    assert!(diff_sum > 0.05);

    let mut a = match Tb303DiodeLadderDsp::new(48_000.0, params) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{}", e.message_zh()),
    };
    let mut b = match Tb303DiodeLadderDsp::new(48_000.0, params) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{}", e.message_zh()),
    };
    let mut oa = [0.0f32; 512];
    let mut ob = [0.0f32; 512];
    assert!(a.process_block(&sig[..512], &mut oa).is_ok());
    assert!(b.process_block(&sig[..512], &mut ob).is_ok());
    assert_eq!(a.state_hash_fnv1a64(), b.state_hash_fnv1a64());
    a.reset();
    let mut oa2 = [0.0f32; 512];
    assert!(a.process_block(&sig[..512], &mut oa2).is_ok());
    assert_eq!(oa, oa2);
}

#[test]
fn stereo_spread_rejects_out_of_range() {
    assert_eq!(
        Tb303DiodeLadderStereoDsp::new(48_000.0, Tb303FilterParams::default(), 0.5).err(),
        Some(Tb303FilterError::InvalidStereoSpread)
    );
}
