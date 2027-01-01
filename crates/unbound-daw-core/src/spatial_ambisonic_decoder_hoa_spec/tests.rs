use super::*;

#[test]
fn test_acn_lm_roundtrip_and_channel_counts() -> Result<(), HoaDecoderError> {
    assert_eq!(AmbisonicOrder::from_order(1)?.channel_count(), 4);
    assert_eq!(AmbisonicOrder::from_order(2)?.channel_count(), 9);
    assert_eq!(AmbisonicOrder::from_order(3)?.channel_count(), 16);
    assert!(AmbisonicOrder::from_order(0).is_err());
    assert!(AmbisonicOrder::from_order(4).is_err());

    let indices = list_acn_indices(AmbisonicOrder::Third);
    assert_eq!(indices.len(), 16);
    for item in indices {
        assert_eq!(lm_to_acn(item.degree, item.harmonic_order)?, item.acn);
    }
    assert!(lm_to_acn(2, 3).is_err());
    assert!(lm_to_acn(4, 0).is_err());
    Ok(())
}

#[test]
fn test_sn3d_spherical_harmonics_cardinal_axes() -> Result<(), HoaDecoderError> {
    let front = evaluate_sh_vector(AmbisonicOrder::First, 0.0, 0.0)?;
    assert!((front[0] - 1.0).abs() < 1e-12);
    assert!(front[1].abs() < 1e-12);
    assert!(front[2].abs() < 1e-12);
    assert!((front[3] - 1.0).abs() < 1e-12);

    let left = evaluate_sh_vector(AmbisonicOrder::First, 90.0, 0.0)?;
    assert!((left[0] - 1.0).abs() < 1e-12);
    assert!((left[1] - 1.0).abs() < 1e-12);
    assert!(left[2].abs() < 1e-12);
    assert!(left[3].abs() < 1e-12);

    let zenith = evaluate_sh_vector(AmbisonicOrder::Third, 0.0, 90.0)?;
    assert!((zenith[0] - 1.0).abs() < 1e-12);
    assert!((zenith[2] - 1.0).abs() < 1e-12);
    assert!((zenith[6] - 1.0).abs() < 1e-12);
    assert!((zenith[12] - 1.0).abs() < 1e-12);
    assert!((sn3d_normalization(0, 0)? - 1.0).abs() < 1e-12);
    assert!((sn3d_normalization(1, 1)? - 1.0).abs() < 1e-12);
    assert!(evaluate_sh_acn(AmbisonicOrder::First, 4, 0.0, 0.0).is_err());
    assert!(evaluate_sh_vector(AmbisonicOrder::First, 0.0, 95.0).is_err());
    Ok(())
}

#[test]
fn test_weighting_modes_properties() -> Result<(), HoaDecoderError> {
    let basic = compute_degree_weights(AmbisonicOrder::Third, &DecoderWeighting::Basic)?;
    assert_eq!(basic, vec![1.0, 1.0, 1.0, 1.0]);

    let max_re_1 = compute_degree_weights(AmbisonicOrder::First, &DecoderWeighting::MaxRe)?;
    assert!((max_re_1[0] - 1.0).abs() < 1e-12);
    assert!((max_re_1[1] - (1.0_f64 / 3.0_f64).sqrt()).abs() < 1e-12);

    let max_re_3 = compute_degree_weights(AmbisonicOrder::Third, &DecoderWeighting::MaxRe)?;
    assert!(max_re_3[0] > max_re_3[1]);
    assert!(max_re_3[1] > max_re_3[2]);
    assert!(max_re_3[2] > max_re_3[3]);
    assert!(max_re_3[3] > 0.0);

    let in_phase_1 = compute_degree_weights(AmbisonicOrder::First, &DecoderWeighting::InPhase)?;
    assert!((in_phase_1[0] - 1.0).abs() < 1e-12);
    assert!((in_phase_1[1] - (1.0_f64 / 3.0_f64)).abs() < 1e-12);

    let in_phase_3 = compute_degree_weights(AmbisonicOrder::Third, &DecoderWeighting::InPhase)?;
    assert!(in_phase_3[0] > in_phase_3[1]);
    assert!(in_phase_3[1] > in_phase_3[2]);
    assert!(in_phase_3[2] > in_phase_3[3]);
    assert!(in_phase_3[3] > 0.0);

    assert!(
        compute_degree_weights(
            AmbisonicOrder::Second,
            &DecoderWeighting::Custom(vec![1.0, 0.5])
        )
        .is_err()
    );
    assert!(
        compute_degree_weights(
            AmbisonicOrder::First,
            &DecoderWeighting::Custom(vec![0.0, 0.5])
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn test_speaker_layout_presets_and_validation() -> Result<(), HoaDecoderError> {
    let stereo = SpeakerLayout::from_preset(SpeakerLayoutPreset::Stereo)?;
    assert_eq!(stereo.speaker_count(), 2);

    let s51 = SpeakerLayout::from_preset(SpeakerLayoutPreset::Surround51)?;
    assert_eq!(s51.speaker_count(), 5);

    let s714 = SpeakerLayout::from_preset(SpeakerLayoutPreset::Surround714)?;
    assert_eq!(s714.speaker_count(), 11);

    let ico = SpeakerLayout::from_preset(SpeakerLayoutPreset::SphericalIcosahedron)?;
    assert_eq!(ico.speaker_count(), 12);

    let dodec = SpeakerLayout::from_preset(SpeakerLayoutPreset::SphericalDodecahedron)?;
    assert_eq!(dodec.speaker_count(), 20);

    let dup_a = SpeakerPosition::new("SPK1", 0.0, 0.0, 1.0)?;
    let dup_b = SpeakerPosition::new("SPK1", 90.0, 0.0, 1.0)?;
    assert!(SpeakerLayout::custom("重复测试", vec![dup_a, dup_b]).is_err());

    let stereo_checked = HoaDecoderMatrix::build_sampling_checked(
        AmbisonicOrder::First,
        stereo,
        DecoderWeighting::MaxRe,
        true,
    );
    assert!(stereo_checked.is_err());
    Ok(())
}

#[test]
fn test_spherical_decoder_energy_conservation_and_checksum() -> Result<(), HoaDecoderError> {
    let dodec = SpeakerLayout::from_preset(SpeakerLayoutPreset::SphericalDodecahedron)?;
    let decoder = HoaDecoderMatrix::build_sampling_checked(
        AmbisonicOrder::Third,
        dodec.clone(),
        DecoderWeighting::MaxRe,
        true,
    )?;
    assert!(decoder.is_energy_normalized());
    assert_eq!(decoder.rows(), 20);
    assert_eq!(decoder.cols(), 16);

    let samples = generate_fibonacci_sphere_samples(256)?;
    let report = decoder.assert_energy_conservation(&samples, 0.15)?;
    assert!(report.passed);
    assert!((report.mean_energy - 1.0).abs() < 0.05);
    assert!(report.energy_ripple_db < 1.0);

    let decoder_repeat = HoaDecoderMatrix::build_sampling_checked(
        AmbisonicOrder::Third,
        dodec,
        DecoderWeighting::MaxRe,
        true,
    )?;
    assert_eq!(
        decoder.checksum_fnv1a64(),
        decoder_repeat.checksum_fnv1a64()
    );

    let pressure = decoder.pressure_gain_for_direction(35.0, 20.0)?;
    assert!(pressure.is_finite());
    Ok(())
}

#[test]
fn test_decode_frame_validation_and_chinese_errors() -> Result<(), HoaDecoderError> {
    let s714 = SpeakerLayout::from_preset(SpeakerLayoutPreset::Surround714)?;
    let decoder = HoaDecoderMatrix::build_sampling(
        AmbisonicOrder::Second,
        s714,
        DecoderWeighting::InPhase,
        true,
    )?;

    let mut out = vec![0.0_f64; 11];
    let err_in = decoder.decode_frame(&[1.0; 4], &mut out);
    assert!(err_in.is_err());
    if let Err(err) = err_in {
        assert!(err.message_zh().contains("输入声道长度不匹配"));
    }

    let mut bad_input = vec![0.0_f64; 9];
    bad_input[3] = f64::NAN;
    let err_nan = decoder.decode_frame(&bad_input, &mut out);
    assert!(err_nan.is_err());
    if let Err(err) = err_nan {
        assert!(err.message_zh().contains("非有限采样值"));
    }

    let mut short_out = vec![0.0_f64; 3];
    let valid_input = evaluate_sh_vector(AmbisonicOrder::Second, 0.0, 0.0)?;
    let err_out = decoder.decode_frame(&valid_input, &mut short_out);
    assert!(err_out.is_err());
    if let Err(err) = err_out {
        assert!(err.message_zh().contains("输出扬声器长度不匹配"));
    }

    decoder.decode_frame(&valid_input, &mut out)?;
    assert!(out[2] > out[0]);
    assert!(out[0] > out[5]);
    Ok(())
}
