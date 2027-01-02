use super::*;

fn make_sine_sample(freq_hz: f32, sample_rate: f32, idx: usize) -> f32 {
    let phase = TAU_F64 * (freq_hz as f64) * (idx as f64) / (sample_rate as f64);
    sin_cos_f64(phase).0 as f32
}

#[test]
fn config_validation_rejects_invalid_inputs_in_chinese() {
    let mut cfg = TransientSplitConfig::default();
    cfg.sample_rate = 1_000.0;
    assert_eq!(
        TransientSplitError::InvalidSampleRate.to_string(),
        "采样率超出允许范围（8000 至 384000 赫兹）"
    );
    assert!(matches!(
        MultibandTransientSplitDsp::new(cfg),
        Err(TransientSplitError::InvalidSampleRate)
    ));

    let mut cfg2 = TransientSplitConfig::default();
    cfg2.band_count = BandCountMode::FourBand;
    cfg2.crossover_hz = [1_000.0, 500.0, 5_000.0];
    assert!(matches!(
        cfg2.validate(),
        Err(TransientSplitError::InvalidCrossoverOrder)
    ));

    let mut cfg3 = TransientSplitConfig::default();
    cfg3.crossover_hz[0] = 30_000.0;
    assert!(matches!(
        cfg3.validate(),
        Err(TransientSplitError::InvalidCrossoverFrequency)
    ));

    let mut cfg4 = TransientSplitConfig::default();
    cfg4.bands[0].attack_gain_db = 30.0;
    assert!(matches!(
        cfg4.validate(),
        Err(TransientSplitError::InvalidGainDb)
    ));

    let mut cfg5 = TransientSplitConfig::default();
    cfg5.bands[0].attack_speed_ms = 50.0;
    cfg5.bands[0].sustain_speed_ms = 20.0;
    assert!(matches!(
        cfg5.validate(),
        Err(TransientSplitError::InvalidEnvelopeTiming)
    ));

    let mut cfg6 = TransientSplitConfig::default();
    cfg6.stereo_link = 1.5;
    assert!(matches!(
        cfg6.validate(),
        Err(TransientSplitError::InvalidStereoLink)
    ));

    let mut cfg7 = TransientSplitConfig::default();
    cfg7.lookahead_samples = 900;
    assert!(matches!(
        cfg7.validate(),
        Err(TransientSplitError::InvalidLookahead)
    ));

    let mut cfg8 = TransientSplitConfig::default();
    cfg8.dry_wet_mix = f32::NAN;
    assert!(matches!(
        cfg8.validate(),
        Err(TransientSplitError::NonFiniteParameter)
    ));
}

#[test]
fn single_band_neutral_is_transparent() {
    let mut cfg = TransientSplitConfig::default();
    cfg.band_count = BandCountMode::Single;
    cfg.soft_clip = false;
    let mut dsp = match MultibandTransientSplitDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => return,
    };
    let mut max_err = 0.0f32;
    for i in 0..512 {
        let x = 0.4 * make_sine_sample(440.0, cfg.sample_rate, i);
        let (out_l, out_r) = dsp.process_sample(x, -x);
        let err = max_f32(abs_f32(out_l - x), abs_f32(out_r + x));
        if err > max_err {
            max_err = err;
        }
    }
    assert!(max_err < 1.0e-5, "max_err={}", max_err);
}

#[test]
fn split_components_sum_to_combined_signal() {
    let mut cfg = TransientSplitConfig::default();
    cfg.band_count = BandCountMode::ThreeBand;
    cfg.soft_clip = false;
    cfg.bands[0].attack_gain_db = 6.0;
    cfg.bands[1].sustain_gain_db = -3.0;
    cfg.bands[2].attack_gain_db = 4.0;
    let mut dsp = match MultibandTransientSplitDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => return,
    };
    let mut max_err = 0.0f32;
    for i in 0..1_024 {
        let env = if i % 256 < 8 { 0.8 } else { 0.15 };
        let x = env
            * (0.4 * make_sine_sample(100.0, cfg.sample_rate, i)
                + 0.3 * make_sine_sample(1_000.0, cfg.sample_rate, i)
                + 0.3 * make_sine_sample(6_000.0, cfg.sample_rate, i));
        let frame = dsp.process_split_frame(x, x * 0.9);
        let el = abs_f32(frame.output.0 - (frame.transient.0 + frame.sustain.0));
        let er = abs_f32(frame.output.1 - (frame.transient.1 + frame.sustain.1));
        max_err = max_f32(max_err, max_f32(el, er));
    }
    assert!(max_err < 1.0e-5, "max_err={}", max_err);
}

#[test]
fn attack_boost_increases_burst_energy_over_sustain() {
    let mut cfg_boost = TransientSplitConfig::default();
    cfg_boost.band_count = BandCountMode::Single;
    cfg_boost.soft_clip = false;
    cfg_boost.bands[0].attack_gain_db = 12.0;
    cfg_boost.bands[0].sustain_gain_db = 0.0;
    cfg_boost.bands[0].attack_speed_ms = 0.5;
    cfg_boost.bands[0].sustain_speed_ms = 40.0;
    cfg_boost.bands[0].sensitivity = 2.0;

    let mut cfg_cut = cfg_boost;
    cfg_cut.bands[0].attack_gain_db = -12.0;

    let mut dsp_boost = match MultibandTransientSplitDsp::new(cfg_boost) {
        Ok(d) => d,
        Err(_) => return,
    };
    let mut dsp_cut = match MultibandTransientSplitDsp::new(cfg_cut) {
        Ok(d) => d,
        Err(_) => return,
    };

    let mut boost_attack_energy = 0.0f32;
    let mut cut_attack_energy = 0.0f32;
    for i in 0..1_000 {
        let env = if i < 200 { 0.05 } else { 0.7 };
        let x = env * make_sine_sample(500.0, cfg_boost.sample_rate, i);
        let (bl, _) = dsp_boost.process_sample(x, x);
        let (cl, _) = dsp_cut.process_sample(x, x);
        if (205..260).contains(&i) {
            boost_attack_energy += bl * bl;
            cut_attack_energy += cl * cl;
        }
    }
    assert!(
        boost_attack_energy > cut_attack_energy * 2.0,
        "boost={}, cut={}",
        boost_attack_energy,
        cut_attack_energy
    );
}

#[test]
fn multiband_crossover_recombines_flat_in_neutral_lr24() {
    for mode in [
        BandCountMode::TwoBand,
        BandCountMode::ThreeBand,
        BandCountMode::FourBand,
    ] {
        let mut cfg = TransientSplitConfig::default();
        cfg.band_count = mode;
        cfg.crossover_slope = CrossoverSlope::Lr24;
        cfg.soft_clip = false;
        let mut dsp = match MultibandTransientSplitDsp::new(cfg) {
            Ok(d) => d,
            Err(_) => return,
        };
        let mut in_rms = 0.0f64;
        let mut out_rms = 0.0f64;
        for i in 0..4_096 {
            let x = 0.25 * make_sine_sample(1_000.0, cfg.sample_rate, i);
            let (ol, _) = dsp.process_sample(x, x);
            if i >= 1_024 {
                in_rms += (x as f64) * (x as f64);
                out_rms += (ol as f64) * (ol as f64);
            }
        }
        let ratio = sqrt_f64(out_rms / in_rms);
        assert!(
            ratio > 0.96 && ratio < 1.04,
            "mode={:?}, ratio={}",
            mode,
            ratio
        );
    }
}

#[test]
fn presets_validate_and_process_without_nan_or_inf() {
    let presets = [
        TransientSplitConfig::default(),
        TransientSplitConfig::drum_bus_punch(48_000.0),
        TransientSplitConfig::vocal_de_harsh(44_100.0),
        TransientSplitConfig::master_glue_polish(96_000.0),
        TransientSplitConfig::transient_extractor(48_000.0),
    ];
    for cfg in presets {
        assert!(cfg.validate().is_ok());
        let mut dsp = match MultibandTransientSplitDsp::new(cfg) {
            Ok(d) => d,
            Err(_) => return,
        };
        let mut left = [0.0f32; 256];
        let mut right = [0.0f32; 256];
        for i in 0..256 {
            let s = if i == 64 {
                1.0
            } else {
                0.2 * make_sine_sample(330.0, cfg.sample_rate, i)
            };
            left[i] = s;
            right[i] = s * 0.8;
        }
        assert!(dsp.process_block(&mut left, &mut right).is_ok());
        for i in 0..256 {
            assert!(left[i].is_finite());
            assert!(right[i].is_finite());
        }
        let tel = dsp.telemetry();
        assert_eq!(tel.processed_samples, 256);
    }
}

#[test]
fn lookahead_delay_matches_reported_latency() {
    let mut cfg = TransientSplitConfig::default();
    cfg.band_count = BandCountMode::Single;
    cfg.lookahead_samples = 16;
    cfg.dry_wet_mix = 0.0;
    cfg.soft_clip = false;
    let mut dsp = match MultibandTransientSplitDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => return,
    };
    assert_eq!(dsp.latency_samples(), 16);
    let mut peak_idx = 0usize;
    let mut peak_val = 0.0f32;
    for i in 0..64 {
        let inp = if i == 5 { 0.8 } else { 0.0 };
        let (out_l, _) = dsp.process_sample(inp, inp);
        if abs_f32(out_l) > peak_val {
            peak_val = abs_f32(out_l);
            peak_idx = i;
        }
    }
    assert_eq!(peak_idx, 21);
    assert!(abs_f32(peak_val - 0.8) < 1.0e-5);
}

#[test]
fn solo_and_mute_isolate_target_band() {
    let mut cfg = TransientSplitConfig::default();
    cfg.band_count = BandCountMode::ThreeBand;
    cfg.soft_clip = false;
    cfg.bands[0].solo = true;
    let mut dsp = match MultibandTransientSplitDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => return,
    };
    let mut low_energy = 0.0f64;
    for i in 0..2_048 {
        let x = 0.3 * make_sine_sample(60.0, cfg.sample_rate, i);
        let (ol, _) = dsp.process_sample(x, x);
        if i >= 512 {
            low_energy += (ol as f64) * (ol as f64);
        }
    }
    dsp.reset();
    let mut high_energy = 0.0f64;
    for i in 0..2_048 {
        let x = 0.3 * make_sine_sample(10_000.0, cfg.sample_rate, i);
        let (ol, _) = dsp.process_sample(x, x);
        if i >= 512 {
            high_energy += (ol as f64) * (ol as f64);
        }
    }
    assert!(low_energy > high_energy * 100.0);
}

#[test]
fn buffer_length_mismatch_and_non_finite_input_are_safe() {
    let cfg = TransientSplitConfig::default();
    let mut dsp = match MultibandTransientSplitDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => return,
    };
    let mut l = [0.0f32; 8];
    let mut r = [0.0f32; 7];
    assert!(matches!(
        dsp.process_block(&mut l, &mut r),
        Err(TransientSplitError::BufferLengthMismatch)
    ));
    assert!(matches!(
        dsp.set_band_config(9, BandConfig::default()),
        Err(TransientSplitError::BandIndexOutOfRange)
    ));
    let (ol, or) = dsp.process_sample(f32::NAN, f32::INFINITY);
    assert!(ol.is_finite());
    assert!(or.is_finite());
    assert_eq!(ol, 0.0);
    assert_eq!(or, 0.0);
}
