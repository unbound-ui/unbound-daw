use super::{TurntableSpeed, VinylConfig, VinylCrackleWowDsp, VinylError, VinylWearPreset};

fn contains_cjk(text: &str) -> bool {
    text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
}

#[test]
fn config_validation_and_chinese_errors() {
    let base = VinylConfig::default();

    assert_eq!(
        VinylCrackleWowDsp::new(4000.0, base).err(),
        Some(VinylError::InvalidSampleRate)
    );
    assert_eq!(
        VinylCrackleWowDsp::new(f32::NAN, base).err(),
        Some(VinylError::NonFiniteParameter)
    );

    let mut bad = base;
    bad.wow_depth = 1.5;
    assert_eq!(bad.validate(), Err(VinylError::InvalidEccentricity));

    bad = base;
    bad.flutter_rate_hz = 0.2;
    assert_eq!(bad.validate(), Err(VinylError::InvalidFlutterRate));

    bad = base;
    bad.surface_noise_db = 3.0;
    assert_eq!(bad.validate(), Err(VinylError::InvalidGainDb));

    bad = base;
    bad.hf_rolloff_hz = 25_000.0;
    assert_eq!(bad.validate(), Err(VinylError::InvalidRolloffHz));

    bad = base;
    bad.dry_wet = -0.1;
    assert_eq!(bad.validate(), Err(VinylError::InvalidRatio));

    bad = base;
    bad.groove_warmth = f32::INFINITY;
    assert_eq!(bad.validate(), Err(VinylError::NonFiniteParameter));

    let all_errors = [
        VinylError::InvalidSampleRate,
        VinylError::InvalidGainDb,
        VinylError::InvalidRatio,
        VinylError::InvalidEccentricity,
        VinylError::InvalidFlutterRate,
        VinylError::InvalidRolloffHz,
        VinylError::InvalidBufferLength,
        VinylError::NonFiniteParameter,
    ];
    for err in all_errors {
        let s = err.to_string();
        assert!(!s.is_empty());
        assert!(contains_cjk(&s));
    }
}

#[test]
fn presets_and_speed_metadata() {
    let presets = [
        VinylWearPreset::Mint,
        VinylWearPreset::LightWear,
        VinylWearPreset::Vintage,
        VinylWearPreset::Worn78,
    ];
    for preset in presets {
        assert_eq!(preset.config().validate(), Ok(()));
    }

    let speeds = [
        TurntableSpeed::Rpm33,
        TurntableSpeed::Rpm45,
        TurntableSpeed::Rpm78,
    ];
    for speed in speeds {
        assert!(speed.hz() > 0.0);
        assert!(contains_cjk(speed.label()));
    }
}

#[test]
fn bypass_is_transparent_and_sanitizes() {
    let mut cfg = VinylConfig::default();
    cfg.bypass = true;
    let Ok(mut dsp) = VinylCrackleWowDsp::new(48_000.0, cfg) else {
        assert!(false);
        return;
    };

    let (l, r) = dsp.process_sample(0.25, -0.5);
    assert_eq!(l, 0.25);
    assert_eq!(r, -0.5);

    let (nl, nr) = dsp.process_sample(f32::NAN, f32::INFINITY);
    assert_eq!(nl, 0.0);
    assert_eq!(nr, 0.0);

    let (sl, sr) = dsp.process_sample(1.0e-30, -1.0e-30);
    assert_eq!(sl, 0.0);
    assert_eq!(sr, 0.0);

    assert_eq!(dsp.telemetry().sanitized_samples, 4);
}

#[test]
fn deterministic_output_same_seed() {
    let cfg = VinylWearPreset::Vintage.config();
    let Ok(mut a) = VinylCrackleWowDsp::new(48_000.0, cfg) else {
        assert!(false);
        return;
    };
    let Ok(mut b) = VinylCrackleWowDsp::new(48_000.0, cfg) else {
        assert!(false);
        return;
    };

    for i in 0..1024 {
        let phase = (i as f32) * 0.03;
        let s = (phase * core::f32::consts::TAU).sin() * 0.2;
        assert_eq!(a.process_sample(s, -s), b.process_sample(s, -s));
    }
}

#[test]
fn noise_crackle_pop_and_telemetry() {
    let mut cfg = VinylWearPreset::Worn78.config();
    cfg.crackle_density = 1.0;
    cfg.pop_density = 1.0;
    let Ok(mut dsp) = VinylCrackleWowDsp::new(48_000.0, cfg) else {
        assert!(false);
        return;
    };

    let mut energy = 0.0_f32;
    for _ in 0..48_000 {
        let (l, r) = dsp.process_sample(0.0, 0.0);
        assert!(l.is_finite());
        assert!(r.is_finite());
        energy += l * l + r * r;
    }

    let tel = dsp.telemetry();
    assert!(energy > 0.01);
    assert!(tel.noise_rms > 0.0);
    assert!(tel.crackle_count > 0);
    assert!(tel.pop_count > 0);
    assert!(tel.peak_left > 0.0);
    assert!(tel.peak_right > 0.0);
}

#[test]
fn wow_modulation_varies_delay_offset() {
    let mut cfg = VinylWearPreset::Mint.config();
    cfg.wow_depth = 0.8;
    cfg.flutter_depth = 0.0;
    cfg.surface_noise_db = -96.0;
    cfg.rumble_db = -96.0;
    cfg.crackle_density = 0.0;
    cfg.pop_density = 0.0;
    cfg.groove_warmth = 0.0;

    let Ok(mut dsp) = VinylCrackleWowDsp::new(48_000.0, cfg) else {
        assert!(false);
        return;
    };

    let mut min_off = f32::MAX;
    let mut max_off = f32::MIN;
    for i in 0..96_000 {
        let x = ((i as f32) * (440.0 / 48_000.0) * core::f32::consts::TAU).sin() * 0.4;
        let (l, r) = dsp.process_sample(x, x);
        assert!(l.is_finite() && r.is_finite());
        let off = dsp.telemetry().wow_offset_samples;
        if off < min_off {
            min_off = off;
        }
        if off > max_off {
            max_off = off;
        }
    }

    assert!(max_off - min_off > 100.0);
}

#[test]
fn block_processing_matches_sample_by_sample() {
    let cfg = VinylWearPreset::LightWear.config();
    let Ok(mut single) = VinylCrackleWowDsp::new(44_100.0, cfg) else {
        assert!(false);
        return;
    };
    let Ok(mut block) = VinylCrackleWowDsp::new(44_100.0, cfg) else {
        assert!(false);
        return;
    };
    let Ok(mut inplace) = VinylCrackleWowDsp::new(44_100.0, cfg) else {
        assert!(false);
        return;
    };

    let mut in_l = [0.0_f32; 128];
    let mut in_r = [0.0_f32; 128];
    for i in 0..128 {
        in_l[i] = ((i as f32) * 0.1).sin() * 0.3;
        in_r[i] = ((i as f32) * 0.1).cos() * 0.3;
    }

    let mut out_l = [0.0_f32; 128];
    let mut out_r = [0.0_f32; 128];
    assert_eq!(
        block.process_block(&in_l, &in_r, &mut out_l, &mut out_r),
        Ok(())
    );
    assert_eq!(
        block.process_block(&in_l[..64], &in_r, &mut out_l, &mut out_r),
        Err(VinylError::InvalidBufferLength)
    );

    let mut ip_l = in_l;
    let mut ip_r = in_r;
    assert_eq!(inplace.process_block_in_place(&mut ip_l, &mut ip_r), Ok(()));
    assert_eq!(
        inplace.process_block_in_place(&mut ip_l[..32], &mut ip_r),
        Err(VinylError::InvalidBufferLength)
    );

    for i in 0..128 {
        let (sl, sr) = single.process_sample(in_l[i], in_r[i]);
        assert_eq!(out_l[i], sl);
        assert_eq!(out_r[i], sr);
        assert_eq!(ip_l[i], sl);
        assert_eq!(ip_r[i], sr);
    }
}

#[test]
fn reset_restores_initial_state() {
    let cfg = VinylWearPreset::Vintage.config();
    let Ok(mut dsp) = VinylCrackleWowDsp::new(48_000.0, cfg) else {
        assert!(false);
        return;
    };

    let mut first = [(0.0_f32, 0.0_f32); 256];
    for (i, slot) in first.iter_mut().enumerate() {
        let x = ((i as f32) * 0.05).sin() * 0.3;
        *slot = dsp.process_sample(x, -x);
    }

    dsp.reset();
    for (i, slot) in first.iter().enumerate() {
        let x = ((i as f32) * 0.05).sin() * 0.3;
        assert_eq!(dsp.process_sample(x, -x), *slot);
    }
}
