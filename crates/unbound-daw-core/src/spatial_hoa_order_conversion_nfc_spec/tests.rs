use super::{
    AmbisonicsOrder, HoaNormalization, HoaSpecError, NfcModelParams, OrderConversionMode,
    acn_to_degree_order, acn_to_fuma_index, build_nfc_filter_bank, conversion_factor,
    convert_channel_vector, convert_order, degree_order_to_acn, flush_denormal, fuma_to_acn_index,
    order_channel_range, transition_frequency_hz,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn assert_close(actual: f64, target: f64, tol: f64) {
    assert!(
        (actual - target).abs() <= tol,
        "actual={actual:.12}, target={target:.12}, tol={tol:.12}"
    );
}

#[test]
fn acn_degree_order_roundtrip_all_orders() -> TestResult {
    let order = AmbisonicsOrder::new(7)?;
    assert_eq!(order.channel_count(), 64);
    for acn in 0..64_usize {
        let deg_ord = acn_to_degree_order(acn)?;
        let back = degree_order_to_acn(deg_ord.degree, deg_ord.order)?;
        assert_eq!(back, acn);
    }
    assert_eq!(order_channel_range(0)?, (0, 1));
    assert_eq!(order_channel_range(1)?, (1, 4));
    assert_eq!(order_channel_range(3)?, (9, 16));
    assert_eq!(order_channel_range(7)?, (49, 64));
    assert!(AmbisonicsOrder::new(8).is_err());
    assert!(AmbisonicsOrder::from_channel_count(5).is_err());
    assert!(acn_to_degree_order(64).is_err());
    assert!(degree_order_to_acn(2, 3).is_err());
    Ok(())
}

#[test]
fn fuma_acn_permutation_is_bijective() -> TestResult {
    for idx in 0..16_usize {
        let acn = fuma_to_acn_index(idx)?;
        let back = acn_to_fuma_index(acn)?;
        assert_eq!(back, idx);
    }
    assert!(fuma_to_acn_index(16).is_err());
    assert!(acn_to_fuma_index(16).is_err());
    Ok(())
}

#[test]
fn normalization_conversions_roundtrip_sn3d_n3d_fuma() -> TestResult {
    let sn3d_input: Vec<f64> = (0..16_usize)
        .map(|i| 0.1 * ((i as f64) + 1.0) * if i % 2 == 0 { 1.0 } else { -1.0 })
        .collect();

    let n3d = convert_channel_vector(HoaNormalization::Sn3d, HoaNormalization::N3d, &sn3d_input)?;
    let back_from_n3d =
        convert_channel_vector(HoaNormalization::N3d, HoaNormalization::Sn3d, &n3d)?;
    for (a, b) in sn3d_input.iter().zip(back_from_n3d.iter()) {
        assert_close(*a, *b, 1.0e-12);
    }

    let fuma = convert_channel_vector(HoaNormalization::Sn3d, HoaNormalization::FuMa, &sn3d_input)?;
    assert_close(fuma[0], sn3d_input[0] / 2.0_f64.sqrt(), 1.0e-12);
    assert_close(fuma[1], sn3d_input[3], 1.0e-12);
    assert_close(fuma[2], sn3d_input[1], 1.0e-12);
    assert_close(fuma[3], sn3d_input[2], 1.0e-12);

    let back_from_fuma =
        convert_channel_vector(HoaNormalization::FuMa, HoaNormalization::Sn3d, &fuma)?;
    for (a, b) in sn3d_input.iter().zip(back_from_fuma.iter()) {
        assert_close(*a, *b, 1.0e-12);
    }

    let n3d_to_fuma = convert_channel_vector(HoaNormalization::N3d, HoaNormalization::FuMa, &n3d)?;
    for (a, b) in fuma.iter().zip(n3d_to_fuma.iter()) {
        assert_close(*a, *b, 1.0e-12);
    }

    let high_order_input = vec![0.0_f64; 25];
    let err = convert_channel_vector(
        HoaNormalization::Sn3d,
        HoaNormalization::FuMa,
        &high_order_input,
    );
    assert!(matches!(
        err,
        Err(HoaSpecError::FuMaOrderOutOfRange { order: 4 })
    ));
    assert!(conversion_factor(HoaNormalization::FuMa, HoaNormalization::N3d, 4, 0).is_err());
    Ok(())
}

#[test]
fn order_conversion_truncate_zeropad_and_energy_compensation() -> TestResult {
    let input: Vec<f64> = (0..16_usize).map(|i| 0.25 * ((i as f64) + 1.0)).collect();
    let trunc = convert_order(&input, 1, OrderConversionMode::Truncate)?;
    assert_eq!(trunc.input_order, 3);
    assert_eq!(trunc.output_order, 1);
    assert_eq!(trunc.output_channels, 4);
    assert_close(trunc.scalar_gain, 1.0, 1.0e-12);
    assert!(trunc.energy_after < trunc.energy_before);

    let comp = convert_order(&input, 1, OrderConversionMode::EnergyCompensated)?;
    assert_close(comp.energy_after, comp.energy_before, 1.0e-9);
    assert_close(comp.energy_ratio, 1.0, 1.0e-9);
    assert!(comp.scalar_gain > 1.0);

    let up = convert_order(&input[..4], 3, OrderConversionMode::ZeroPad)?;
    assert_eq!(up.output_channels, 16);
    assert_close(up.energy_after, up.energy_before, 1.0e-12);
    for val in &up.channels[4..] {
        assert_eq!(*val, 0.0);
    }

    let comp_repeat = convert_order(&input, 1, OrderConversionMode::EnergyCompensated)?;
    assert_eq!(comp.digest_fnv1a64, comp_repeat.digest_fnv1a64);
    Ok(())
}

#[test]
fn nfc_filter_bank_stability_and_frequency_response() -> TestResult {
    let params = NfcModelParams {
        max_order: 7,
        sample_rate_hz: 48_000.0,
        speed_of_sound_mps: 343.0,
        speaker_radius_m: 1.5,
        source_distance_m: 0.75,
        min_distance_m: 0.1,
        max_boost_db: 18.0,
        plane_wave_source: false,
    };
    let bank = build_nfc_filter_bank(params)?;
    assert_eq!(bank.degree_plans.len(), 8);
    bank.verify_stability()?;

    let f1 = transition_frequency_hz(1, 1.5, 343.0)?;
    assert_close(f1, 343.0 / (2.0 * std::f64::consts::PI * 1.5), 1.0e-9);

    assert_close(bank.magnitude_response(0, 100.0)?, 1.0, 1.0e-12);
    assert_close(bank.magnitude_response(0, 12_000.0)?, 1.0, 1.0e-12);

    let deg1_low = bank.magnitude_response(1, 5.0)?;
    let deg1_high = bank.magnitude_response(1, 20_000.0)?;
    assert!(deg1_low > 1.8 && deg1_low <= 2.05);
    assert_close(deg1_high, 1.0, 0.02);

    let deg3_low = bank.magnitude_response(3, 5.0)?;
    assert!(deg3_low > deg1_low);

    let bank_repeat = build_nfc_filter_bank(params)?;
    assert_eq!(bank.digest_fnv1a64, bank_repeat.digest_fnv1a64);
    Ok(())
}

#[test]
fn nfc_plane_wave_cut_and_boost_clamp() -> TestResult {
    let plane_params = NfcModelParams {
        max_order: 3,
        sample_rate_hz: 48_000.0,
        speed_of_sound_mps: 343.0,
        speaker_radius_m: 2.0,
        source_distance_m: 1.0,
        min_distance_m: 0.1,
        max_boost_db: 12.0,
        plane_wave_source: true,
    };
    let plane_bank = build_nfc_filter_bank(plane_params)?;
    plane_bank.verify_stability()?;
    let low = plane_bank.magnitude_response(1, 5.0)?;
    let high = plane_bank.magnitude_response(1, 20_000.0)?;
    assert!(low < 0.25);
    assert_close(high, 1.0, 0.02);

    let clamped_params = NfcModelParams {
        max_order: 1,
        sample_rate_hz: 48_000.0,
        speed_of_sound_mps: 343.0,
        speaker_radius_m: 2.0,
        source_distance_m: 0.05,
        min_distance_m: 0.1,
        max_boost_db: 6.0,
        plane_wave_source: false,
    };
    let clamped_bank = build_nfc_filter_bank(clamped_params)?;
    let db = clamped_bank.magnitude_db(1, 1.0)?;
    assert!(db <= 6.05);
    assert!(clamped_bank.effective_source_distance_m >= 1.0);
    Ok(())
}

#[test]
fn errors_are_simplified_chinese_and_non_finite_rejected() {
    let bad_vec = [1.0, f64::NAN, 0.0, 0.0];
    let err_vec = convert_channel_vector(HoaNormalization::Sn3d, HoaNormalization::N3d, &bad_vec);
    assert!(err_vec.is_err());
    if let Err(e) = err_vec {
        assert!(e.message_zh().contains("非有限"));
        assert_eq!(e.to_string(), e.message_zh());
    }

    let bad_params = NfcModelParams {
        max_order: 2,
        sample_rate_hz: 1_000.0,
        speed_of_sound_mps: 343.0,
        speaker_radius_m: 1.0,
        source_distance_m: 1.0,
        min_distance_m: 0.1,
        max_boost_db: 12.0,
        plane_wave_source: false,
    };
    let err_params = build_nfc_filter_bank(bad_params);
    assert!(err_params.is_err());
    if let Err(e) = err_params {
        assert!(e.message_zh().contains("采样率"));
    }

    assert_eq!(flush_denormal(1.0e-30), 0.0);
    assert_eq!(flush_denormal(-0.0), 0.0);
}
