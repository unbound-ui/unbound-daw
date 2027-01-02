use super::{
    AntiAliasFilter, BucketVibratoChorus, DriftParams, EnvelopeCurve, EnvelopeParams,
    HermiteDelayLine, LfoWaveform, ModulationMode, PolyphaseLfo, PresetKind, ThermalDriftGenerator,
    VibratoEnvelope, VibratoError, VibratoParams, abs_f64, hermite_4pt, sin_turns,
};

#[test]
fn presets_and_validation_work() {
    let presets = [
        PresetKind::ClassicVibrato,
        PresetKind::WarmTapeChorus,
        PresetKind::VintageBbdEnsemble,
        PresetKind::VocalDrift,
        PresetKind::DeepRotaryLush,
        PresetKind::SubtleStereoWiden,
    ];
    let mut i = 0;
    while i < presets.len() {
        let res = BucketVibratoChorus::from_preset(presets[i], 48000.0);
        assert!(res.is_ok());
        i += 1;
    }

    let mut bad_sr = match VibratoParams::from_preset(PresetKind::ClassicVibrato, 48000.0) {
        Ok(p) => p,
        Err(_) => return,
    };
    bad_sr.sample_rate = 1000.0;
    assert_eq!(bad_sr.validate(), Err(VibratoError::InvalidSampleRate));

    let mut bad_rate = match VibratoParams::from_preset(PresetKind::ClassicVibrato, 48000.0) {
        Ok(p) => p,
        Err(_) => return,
    };
    bad_rate.lfo_rate_hz = 100.0;
    assert_eq!(bad_rate.validate(), Err(VibratoError::InvalidLfoRate));

    let mut bad_fb = match VibratoParams::from_preset(PresetKind::ClassicVibrato, 48000.0) {
        Ok(p) => p,
        Err(_) => return,
    };
    bad_fb.feedback = 0.99;
    assert_eq!(bad_fb.validate(), Err(VibratoError::InvalidFeedback));

    let mut bad_mix = match VibratoParams::from_preset(PresetKind::ClassicVibrato, 48000.0) {
        Ok(p) => p,
        Err(_) => return,
    };
    bad_mix.mix = 1.5;
    assert_eq!(bad_mix.validate(), Err(VibratoError::InvalidMix));

    let mut bad_fc = match VibratoParams::from_preset(PresetKind::ClassicVibrato, 48000.0) {
        Ok(p) => p,
        Err(_) => return,
    };
    bad_fc.post_lpf_hz = 25000.0;
    assert_eq!(bad_fc.validate(), Err(VibratoError::InvalidFilterCutoff));
}

#[test]
fn hermite_interpolation_tracks_polynomial() {
    let f = |x: f64| 0.2 * x * x - 0.5 * x + 1.3;
    let y = hermite_4pt(f(-1.0), f(0.0), f(1.0), f(2.0), 0.37);
    let expected = f(0.37);
    assert!(abs_f64(y - expected) < 1e-6);

    let mut dl = HermiteDelayLine::new();
    let mut n = 0;
    while n < 64 {
        dl.write(n as f64);
        n += 1;
    }
    let val = dl.read_hermite(10.5);
    assert!(abs_f64(val - 52.5) < 1e-5);
}

#[test]
fn quadrature_lfo_orthogonality() {
    let mut lfo = PolyphaseLfo::new(48000.0, 2.0, 90.0, LfoWaveform::Sine);
    let mut dot = 0.0;
    let mut n = 0;
    while n < 24000 {
        let q = lfo.next_quadrature();
        dot += q[0] * q[1];
        assert!(abs_f64(q[0] + q[2]) < 1e-6);
        assert!(abs_f64(q[1] + q[3]) < 1e-6);
        assert!(abs_f64(q[0] * q[0] + q[1] * q[1] - 1.0) < 1e-5);
        n += 1;
    }
    assert!(abs_f64(dot / 24000.0) < 1e-4);
}

#[test]
fn lfo_waveforms_are_bounded() {
    let waves = [
        LfoWaveform::Sine,
        LfoWaveform::Cosine,
        LfoWaveform::Triangle,
        LfoWaveform::VintageRoundedTri,
        LfoWaveform::SoftSaw,
    ];
    let mut w = 0;
    while w < waves.len() {
        let mut lfo = PolyphaseLfo::new(48000.0, 4.0, 90.0, waves[w]);
        let mut n = 0;
        while n < 12000 {
            let q = lfo.next_quadrature();
            let mut k = 0;
            while k < 4 {
                assert!(q[k].is_finite());
                assert!(abs_f64(q[k]) <= 1.0001);
                k += 1;
            }
            n += 1;
        }
        w += 1;
    }
}

#[test]
fn envelope_delay_and_fade_in() {
    let params = EnvelopeParams {
        enabled: true,
        threshold_db: -36.0,
        delay_ms: 20.0,
        fade_in_ms: 50.0,
        release_ms: 40.0,
        curve: EnvelopeCurve::SmoothStep,
    };
    let mut env = VibratoEnvelope::new(48000.0, params);
    let mut n = 0;
    while n < 400 {
        let v = env.process(0.0, 0.0);
        assert!(v == 0.0);
        n += 1;
    }
    let mut early_val = 0.0;
    let mut m = 0;
    while m < 600 {
        early_val = env.process(0.5, 0.5);
        m += 1;
    }
    assert!(early_val < 0.05);
    let mut late_val = 0.0;
    let mut k = 0;
    while k < 4800 {
        late_val = env.process(0.5, 0.5);
        k += 1;
    }
    assert!(late_val > 0.99);
    let mut rel_val = late_val;
    let mut r = 0;
    while r < 9000 {
        rel_val = env.process(0.0, 0.0);
        r += 1;
    }
    assert!(rel_val < 0.25);
}

#[test]
fn thermal_drift_bounded_and_deterministic() {
    let params = DriftParams {
        enabled: true,
        amount_ms: 0.4,
        wander_rate_hz: 0.3,
        thermal_bias_ms: 0.15,
        seed: 0x1234_5678_9abc_def0,
    };
    let limit = params.amount_ms + params.thermal_bias_ms + 1e-9;
    let mut g1 = ThermalDriftGenerator::new(48000.0, params);
    let mut g2 = ThermalDriftGenerator::new(48000.0, params);
    let mut diff_lr = 0.0;
    let mut n = 0;
    while n < 16000 {
        let (l1, r1) = g1.next_pair_ms();
        let (l2, r2) = g2.next_pair_ms();
        assert!(l1 == l2 && r1 == r2);
        assert!(abs_f64(l1) <= limit && abs_f64(r1) <= limit);
        diff_lr += abs_f64(l1 - r1);
        n += 1;
    }
    assert!(diff_lr > 1.0);
}

#[test]
fn anti_alias_filter_attenuates_high_freq() {
    let mut flt_low = AntiAliasFilter::new(48000.0, 3000.0);
    let mut flt_high = AntiAliasFilter::new(48000.0, 3000.0);
    let mut rms_low = 0.0;
    let mut rms_high = 0.0;
    let mut n = 0;
    while n < 4096 {
        let low = sin_turns((n as f64) * 300.0 / 48000.0);
        let high = sin_turns((n as f64) * 14000.0 / 48000.0);
        let yl = flt_low.process(low);
        let yh = flt_high.process(high);
        if n >= 1024 {
            rms_low += yl * yl;
            rms_high += yh * yh;
        }
        n += 1;
    }
    assert!(rms_low > rms_high * 100.0);
}

#[test]
fn dry_mix_passes_signal_verbatim() {
    let mut p = match VibratoParams::from_preset(PresetKind::WarmTapeChorus, 48000.0) {
        Ok(v) => v,
        Err(_) => return,
    };
    p.mix = 0.0;
    p.output_gain_db = 0.0;
    let mut dsp = match BucketVibratoChorus::new(p) {
        Ok(d) => d,
        Err(_) => return,
    };
    let mut n = 0;
    while n < 512 {
        let s = sin_turns((n as f64) * 440.0 / 48000.0) * 0.5;
        let out = dsp.process_frame(s, -s);
        assert!(out.is_ok());
        if let Ok((ol, or)) = out {
            assert!(abs_f64(ol - s) < 1e-12);
            assert!(abs_f64(or + s) < 1e-12);
        }
        n += 1;
    }
}

#[test]
fn non_finite_and_buffer_mismatch_errors() {
    let mut dsp = match BucketVibratoChorus::from_preset(PresetKind::ClassicVibrato, 48000.0) {
        Ok(d) => d,
        Err(_) => return,
    };
    assert_eq!(
        dsp.process_frame(f64::NAN, 0.0),
        Err(VibratoError::NonFiniteInput)
    );
    assert_eq!(
        dsp.process_frame(0.0, f64::INFINITY),
        Err(VibratoError::NonFiniteInput)
    );
    let in_l = [0.0; 8];
    let in_r = [0.0; 8];
    let mut out_l = [0.0; 8];
    let mut out_r = [0.0; 4];
    assert_eq!(
        dsp.process_block(&in_l, &in_r, &mut out_l, &mut out_r),
        Err(VibratoError::InvalidBufferLength)
    );
}

#[test]
fn reset_and_modes_are_deterministic_and_stable() {
    let modes = [
        ModulationMode::Vibrato,
        ModulationMode::Chorus,
        ModulationMode::EnsembleQuad,
        ModulationMode::PitchDrift,
    ];
    let mut m = 0;
    while m < modes.len() {
        let mut p = match VibratoParams::from_preset(PresetKind::VintageBbdEnsemble, 48000.0) {
            Ok(v) => v,
            Err(_) => return,
        };
        p.mode = modes[m];
        let mut dsp = match BucketVibratoChorus::new(p) {
            Ok(d) => d,
            Err(_) => return,
        };
        let mut in_l = [0.0; 256];
        let mut in_r = [0.0; 256];
        let mut out_l1 = [0.0; 256];
        let mut out_r1 = [0.0; 256];
        let mut out_l2 = [0.0; 256];
        let mut out_r2 = [0.0; 256];
        let mut i = 0;
        while i < 256 {
            let s = sin_turns((i as f64) * 220.0 / 48000.0) * 0.4;
            in_l[i] = s;
            in_r[i] = s * 0.85;
            i += 1;
        }
        assert!(
            dsp.process_block(&in_l, &in_r, &mut out_l1, &mut out_r1)
                .is_ok()
        );
        let sum1 = dsp.compute_state_checksum();
        dsp.reset();
        assert!(
            dsp.process_block(&in_l, &in_r, &mut out_l2, &mut out_r2)
                .is_ok()
        );
        let sum2 = dsp.compute_state_checksum();
        assert_eq!(sum1, sum2);
        let mut j = 0;
        while j < 256 {
            assert!(out_l1[j] == out_l2[j]);
            assert!(out_r1[j] == out_r2[j]);
            assert!(out_l1[j].is_finite() && out_r1[j].is_finite());
            j += 1;
        }
        m += 1;
    }
}

#[test]
fn long_run_stability_with_feedback() {
    let mut p = match VibratoParams::from_preset(PresetKind::DeepRotaryLush, 48000.0) {
        Ok(v) => v,
        Err(_) => return,
    };
    p.feedback = 0.78;
    let mut dsp = match BucketVibratoChorus::new(p) {
        Ok(d) => d,
        Err(_) => return,
    };
    let mut n = 0;
    while n < 24000 {
        let s = sin_turns((n as f64) * 330.0 / 48000.0) * 0.35;
        let res = dsp.process_frame(s, s * 0.9);
        assert!(res.is_ok());
        if let Ok((ol, or)) = res {
            assert!(ol.is_finite() && or.is_finite());
            assert!(abs_f64(ol) < 4.0 && abs_f64(or) < 4.0);
        }
        n += 1;
    }
    let tel = dsp.telemetry();
    assert_eq!(tel.processed_frames, 24000);
    assert!(tel.peak_output > 0.05 && tel.peak_output < 4.0);
}
