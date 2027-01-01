use super::*;

#[test]
fn five_vowels_peak_at_f1_and_f2_frequencies() {
    let vowels = [Vowel::A, Vowel::E, Vowel::I, Vowel::O, Vowel::U];
    for (idx, vowel) in vowels.iter().enumerate() {
        let mut cfg = FormantBankConfig::default_with_sample_rate(48_000.0);
        cfg.voice_profile = VoiceProfile::Male;
        cfg.morph_mode = MorphMode::Linear1D {
            position: idx as f64,
        };
        cfg.smoothing_time_ms = 0.0;
        let Ok(bank) = VocalFormantBank::new(cfg) else {
            assert!(false);
            return;
        };
        let table = vowel_formant_table(VoiceProfile::Male, *vowel);
        let f1 = table[0].frequency_hz;
        let f2 = table[1].frequency_hz;

        let Ok(mag_f1) = bank.magnitude_response_at(f1) else {
            assert!(false);
            return;
        };
        let Ok(mag_f1_low) = bank.magnitude_response_at((f1 * 0.72).max(50.0)) else {
            assert!(false);
            return;
        };
        let Ok(mag_f1_high) = bank.magnitude_response_at(f1 * 1.28) else {
            assert!(false);
            return;
        };
        assert!(mag_f1 > mag_f1_low);
        assert!(mag_f1 > mag_f1_high);

        let Ok(mag_f2) = bank.magnitude_response_at(f2) else {
            assert!(false);
            return;
        };
        let Ok(mag_f2_low) = bank.magnitude_response_at(f2 * 0.80) else {
            assert!(false);
            return;
        };
        let Ok(mag_f2_high) = bank.magnitude_response_at(f2 * 1.22) else {
            assert!(false);
            return;
        };
        assert!(mag_f2 > mag_f2_low);
        assert!(mag_f2 > mag_f2_high);

        let Ok(db_f1) = bank.magnitude_response_db_at(f1) else {
            assert!(false);
            return;
        };
        assert!(db_f1 > -1.5 && db_f1 < 2.5);
    }
}

#[test]
fn vowel_morph_1d_and_2d_smooth_monotonic_transition() {
    let mut prev_f1 = f64::INFINITY;
    let mut prev_f2 = 0.0_f64;
    for step in 0..=20 {
        let pos = (step as f64) * 0.1;
        let Ok(specs) =
            interpolate_formants(VoiceProfile::Male, MorphMode::Linear1D { position: pos })
        else {
            assert!(false);
            return;
        };
        assert!(specs[0].frequency_hz <= prev_f1 + 1.0e-9);
        assert!(specs[1].frequency_hz >= prev_f2 - 1.0e-9);
        prev_f1 = specs[0].frequency_hz;
        prev_f2 = specs[1].frequency_hz;
    }

    let Ok(mid_ae) =
        interpolate_formants(VoiceProfile::Male, MorphMode::Linear1D { position: 0.5 })
    else {
        assert!(false);
        return;
    };
    let table_a = vowel_formant_table(VoiceProfile::Male, Vowel::A);
    let table_e = vowel_formant_table(VoiceProfile::Male, Vowel::E);
    let expected_geom_f1 = (table_a[0].frequency_hz * table_e[0].frequency_hz).sqrt();
    assert!((mid_ae[0].frequency_hz - expected_geom_f1).abs() < 0.25);

    let corners = default_planar_corners();
    let mut prev_2d_f2 = 0.0_f64;
    for step in 0..=10 {
        let x = (step as f64) * 0.1;
        let Ok(specs) = interpolate_formants(
            VoiceProfile::Female,
            MorphMode::Planar2D { x, y: 0.0, corners },
        ) else {
            assert!(false);
            return;
        };
        assert!(specs[1].frequency_hz >= prev_2d_f2 - 1.0e-9);
        prev_2d_f2 = specs[1].frequency_hz;
    }
}

#[test]
fn vocal_tract_shift_and_voice_profile_scaling() {
    let mut cfg = FormantBankConfig::default_with_sample_rate(48_000.0);
    cfg.voice_profile = VoiceProfile::Male;
    cfg.smoothing_time_ms = 0.0;
    let Ok(mut bank) = VocalFormantBank::new(cfg) else {
        assert!(false);
        return;
    };
    let snap_base = bank.telemetry_snapshot();

    if bank.set_formant_shift_semitones(12.0).is_err() {
        assert!(false);
        return;
    }
    let snap_up = bank.telemetry_snapshot();
    for i in 0..formant_band_count() {
        let ratio = snap_up.center_frequencies_hz[i] / snap_base.center_frequencies_hz[i];
        assert!((ratio - 2.0).abs() < 1.0e-3);
    }

    if bank.set_formant_shift_semitones(-12.0).is_err() {
        assert!(false);
        return;
    }
    let snap_down = bank.telemetry_snapshot();
    for i in 0..formant_band_count() {
        let ratio = snap_down.center_frequencies_hz[i] / snap_base.center_frequencies_hz[i];
        assert!((ratio - 0.5).abs() < 1.0e-3);
    }

    let male_a = vowel_formant_table(VoiceProfile::Male, Vowel::A);
    let female_a = vowel_formant_table(VoiceProfile::Female, Vowel::A);
    let child_a = vowel_formant_table(VoiceProfile::Child, Vowel::A);
    let synth_a = vowel_formant_table(VoiceProfile::Synth, Vowel::A);
    for i in 0..formant_band_count() {
        assert!(male_a[i].frequency_hz < female_a[i].frequency_hz);
        assert!(female_a[i].frequency_hz < child_a[i].frequency_hz);
        assert!(synth_a[i].bandwidth_hz < male_a[i].bandwidth_hz);
    }
}

#[test]
fn stereo_spread_width_mode_air_shelf_and_saturation() {
    let mut cfg = FormantBankConfig::default_with_sample_rate(48_000.0);
    cfg.smoothing_time_ms = 0.0;
    cfg.stereo_spread_cents = 60.0;
    cfg.width_mode = FormantWidthMode::ConstantQ;
    cfg.width_scale = 0.8;
    cfg.air_shelf_gain_db = 6.0;
    cfg.drive_db = 8.0;
    let Ok(mut bank) = VocalFormantBank::new(cfg) else {
        assert!(false);
        return;
    };

    let snap = bank.telemetry_snapshot();
    for i in 0..formant_band_count() {
        assert!(
            (snap.left_center_frequencies_hz[i] - snap.right_center_frequencies_hz[i]).abs() > 5.0
        );
    }

    let mut left_buf = [0.0; 256];
    let mut right_buf = [0.0; 256];
    for (idx, (l, r)) in left_buf.iter_mut().zip(right_buf.iter_mut()).enumerate() {
        let phase = (idx as f64) * 2.0 * core::f64::consts::PI * 730.0 / 48_000.0;
        let sample = 0.4 * phase.sin();
        *l = sample;
        *r = sample;
    }
    if bank
        .process_stereo_buffer(&mut left_buf, &mut right_buf)
        .is_err()
    {
        assert!(false);
        return;
    }

    let mut diff_energy = 0.0;
    for i in 0..256 {
        assert!(left_buf[i].is_finite());
        assert!(right_buf[i].is_finite());
        let d = left_buf[i] - right_buf[i];
        diff_energy += d * d;
    }
    assert!(diff_energy > 1.0e-4);

    let after_snap = bank.telemetry_snapshot();
    assert_eq!(after_snap.processed_frames, 256);
    assert!(after_snap.peak_output > 0.0);

    bank.reset();
    let reset_snap = bank.telemetry_snapshot();
    assert_eq!(reset_snap.processed_frames, 0);
    assert_eq!(reset_snap.peak_output, 0.0);
}

#[test]
fn smoothing_non_finite_sanitization_and_reset_determinism() {
    let mut cfg = FormantBankConfig::default_with_sample_rate(48_000.0);
    cfg.smoothing_time_ms = 10.0;
    let Ok(mut bank) = VocalFormantBank::new(cfg) else {
        assert!(false);
        return;
    };

    if bank
        .set_morph_mode(MorphMode::Linear1D { position: 2.0 })
        .is_err()
    {
        assert!(false);
        return;
    }
    let start_f1 = bank.telemetry_snapshot().center_frequencies_hz[0];
    let _ = bank.process_mono_sample(0.25);
    let step1_f1 = bank.telemetry_snapshot().center_frequencies_hz[0];
    for _ in 0..4000 {
        let _ = bank.process_mono_sample(0.0);
    }
    let settled_f1 = bank.telemetry_snapshot().center_frequencies_hz[0];
    assert!(step1_f1 < start_f1);
    assert!(settled_f1 < step1_f1);

    let out_nan = bank.process_mono_sample(f64::NAN);
    let out_inf = bank.process_mono_sample(f64::INFINITY);
    let out_sub = bank.process_mono_sample(1.0e-310);
    assert!(out_nan.is_finite());
    assert!(out_inf.is_finite());
    assert!(out_sub.is_finite());

    bank.reset();
    let mut run_a = [0.0; 64];
    let mut run_b = [0.0; 64];
    for i in 0..64 {
        let s = if i == 0 { 1.0 } else { 0.0 };
        run_a[i] = s;
        run_b[i] = s;
    }
    bank.process_mono_buffer(&mut run_a);
    bank.reset();
    bank.process_mono_buffer(&mut run_b);
    for i in 0..64 {
        assert!((run_a[i] - run_b[i]).abs() < 1.0e-12);
    }
}

#[test]
fn invalid_parameters_and_nan_inf_return_chinese_errors() {
    let mut bad_sr = FormantBankConfig::default_with_sample_rate(f64::NAN);
    assert_chinese_error(
        VocalFormantBank::new(bad_sr),
        FormantBankError::InvalidSampleRate,
    );
    bad_sr.sample_rate_hz = 100.0;
    assert_chinese_error(
        VocalFormantBank::new(bad_sr),
        FormantBankError::InvalidSampleRate,
    );

    let mut bad_morph = FormantBankConfig::default_with_sample_rate(48_000.0);
    bad_morph.morph_mode = MorphMode::Linear1D { position: 4.5 };
    assert_chinese_error(
        VocalFormantBank::new(bad_morph),
        FormantBankError::InvalidMorphPosition,
    );
    bad_morph.morph_mode = MorphMode::Linear1D {
        position: f64::INFINITY,
    };
    assert_chinese_error(
        VocalFormantBank::new(bad_morph),
        FormantBankError::InvalidMorphPosition,
    );

    bad_morph.morph_mode = MorphMode::Planar2D {
        x: -0.1,
        y: 0.5,
        corners: default_planar_corners(),
    };
    assert_chinese_error(
        VocalFormantBank::new(bad_morph),
        FormantBankError::InvalidPlanarCoordinates,
    );

    let mut bad_shift = FormantBankConfig::default_with_sample_rate(48_000.0);
    bad_shift.formant_shift_semitones = 36.0;
    assert_chinese_error(
        VocalFormantBank::new(bad_shift),
        FormantBankError::InvalidFormantShift,
    );

    let mut bad_width = FormantBankConfig::default_with_sample_rate(48_000.0);
    bad_width.width_scale = 0.0;
    assert_chinese_error(
        VocalFormantBank::new(bad_width),
        FormantBankError::InvalidWidthScale,
    );

    let mut bad_shelf_f = FormantBankConfig::default_with_sample_rate(48_000.0);
    bad_shelf_f.air_shelf_freq_hz = 25_000.0;
    assert_chinese_error(
        VocalFormantBank::new(bad_shelf_f),
        FormantBankError::InvalidAirShelfFrequency,
    );

    let mut bad_shelf_g = FormantBankConfig::default_with_sample_rate(48_000.0);
    bad_shelf_g.air_shelf_gain_db = f64::NEG_INFINITY;
    assert_chinese_error(
        VocalFormantBank::new(bad_shelf_g),
        FormantBankError::InvalidAirShelfGain,
    );

    let mut bad_drive = FormantBankConfig::default_with_sample_rate(48_000.0);
    bad_drive.drive_db = -1.0;
    assert_chinese_error(
        VocalFormantBank::new(bad_drive),
        FormantBankError::InvalidDrive,
    );

    let mut bad_smooth = FormantBankConfig::default_with_sample_rate(48_000.0);
    bad_smooth.smoothing_time_ms = 500.0;
    assert_chinese_error(
        VocalFormantBank::new(bad_smooth),
        FormantBankError::InvalidSmoothingTime,
    );

    let mut bad_mix = FormantBankConfig::default_with_sample_rate(48_000.0);
    bad_mix.dry_wet_mix = 1.5;
    assert_chinese_error(
        VocalFormantBank::new(bad_mix),
        FormantBankError::InvalidDryWetMix,
    );

    let mut bad_spread = FormantBankConfig::default_with_sample_rate(48_000.0);
    bad_spread.stereo_spread_cents = f64::NAN;
    assert_chinese_error(
        VocalFormantBank::new(bad_spread),
        FormantBankError::InvalidStereoSpread,
    );

    let Ok(mut bank) = VocalFormantBank::new(FormantBankConfig::default_with_sample_rate(48_000.0))
    else {
        assert!(false);
        return;
    };
    assert_chinese_error(
        bank.magnitude_response_at(f64::NAN),
        FormantBankError::InvalidQueryFrequency,
    );
    assert_chinese_error(
        bank.magnitude_response_at(24_000.0),
        FormantBankError::InvalidQueryFrequency,
    );
    let mut left = [0.0; 4];
    let mut right = [0.0; 3];
    assert_chinese_error(
        bank.process_stereo_buffer(&mut left, &mut right),
        FormantBankError::MismatchedStereoBufferLength,
    );
}

fn assert_chinese_error<T>(result: Result<T, FormantBankError>, expected: FormantBankError) {
    match result {
        Ok(_) => assert!(false),
        Err(err) => {
            assert_eq!(err, expected);
            let msg = err.message();
            assert!(!msg.is_empty());
            assert!(
                msg.chars()
                    .all(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
            );
        }
    }
}
