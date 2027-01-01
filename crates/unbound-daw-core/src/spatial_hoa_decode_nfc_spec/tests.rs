use super::{
    HoaChannelOrder, HoaDecodeMatrixSpec, HoaDecoderWeighting, HoaNfcDecodeError, HoaNfcFilterSpec,
    HoaNormalization, apply_order_weighting_to_matrix, build_harmonic_orthonormal_decode_matrix,
    evaluate_nfc_section_magnitude_db, hoa_channel_count, nfc_section_for_degree,
    spherical_harmonic_order_weights, validate_decode_matrix, validate_nfc_filter_spec,
};

fn base_nfc_spec() -> HoaNfcFilterSpec {
    HoaNfcFilterSpec {
        order: 3,
        sample_rate_hz: 48_000.0,
        speaker_radius_m: 1.5,
        source_distance_m: Some(1.0),
        speed_of_sound_mps: 343.0,
        max_bass_boost_db: 12.0,
        cutoff_min_hz: 20.0,
        cutoff_max_hz: 1_000.0,
        normalization: HoaNormalization::Sn3d,
        channel_order: HoaChannelOrder::Acn,
    }
}

#[test]
fn channel_count_matches_hoa_formula() {
    assert_eq!(hoa_channel_count(1), Ok(4));
    assert_eq!(hoa_channel_count(3), Ok(16));
    assert_eq!(hoa_channel_count(7), Ok(64));
    assert!(matches!(
        hoa_channel_count(0),
        Err(HoaNfcDecodeError::InvalidOrder { .. })
    ));
    assert!(matches!(
        hoa_channel_count(8),
        Err(HoaNfcDecodeError::InvalidOrder { .. })
    ));
}

#[test]
fn fuma_order_limit_is_enforced() {
    let mut spec = base_nfc_spec();
    spec.normalization = HoaNormalization::FuMa;
    spec.order = 3;
    assert!(validate_nfc_filter_spec(&spec).is_ok());

    spec.order = 4;
    let err = validate_nfc_filter_spec(&spec).err();
    assert_eq!(
        err,
        Some(HoaNfcDecodeError::UnsupportedFuMaOrder { order: 4 })
    );
    if let Some(e) = err {
        assert!(e.to_string().contains("FuMa"));
    }
}

#[test]
fn valid_nfc_spec_produces_expected_sections() {
    let spec = base_nfc_spec();
    let report = match validate_nfc_filter_spec(&spec) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(report.order, 3);
    assert_eq!(report.channel_count, 16);
    assert_eq!(report.sections.len(), 3);
    assert!((report.nyquist_hz - 24_000.0).abs() < 1.0e-6);
    for section in &report.sections {
        assert!((section.a_coeffs[0] - 1.0).abs() < 1.0e-9);
        assert!(section.low_freq_gain_db > 0.0);
    }
}

#[test]
fn nfc_bass_boost_limit_rejects_excessive_near_field_source() {
    let mut spec = base_nfc_spec();
    spec.speaker_radius_m = 2.0;
    spec.source_distance_m = Some(0.2);
    spec.max_bass_boost_db = 6.0;
    let err = validate_nfc_filter_spec(&spec).err();
    assert!(matches!(
        err,
        Some(HoaNfcDecodeError::NfcGainExceedsLimit { .. })
    ));
    if let Some(e) = err {
        assert!(e.to_string().contains("近场补偿低频增益"));
    }
}

#[test]
fn nfc_magnitude_evaluation_handles_valid_and_invalid_freqs() {
    let sec = match nfc_section_for_degree(1, 3, 48_000.0, 1.5, Some(1.0), 343.0) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let low_db = match evaluate_nfc_section_magnitude_db(&sec, 10.0, 48_000.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let high_db = match evaluate_nfc_section_magnitude_db(&sec, 10_000.0, 48_000.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert!(low_db > high_db);
    assert!(matches!(
        evaluate_nfc_section_magnitude_db(&sec, 30_000.0, 48_000.0),
        Err(HoaNfcDecodeError::InvalidEvaluationFrequency { .. })
    ));
}

#[test]
fn order_weights_follow_expected_monotonic_trend() {
    let basic = match spherical_harmonic_order_weights(3, HoaDecoderWeighting::Basic) {
        Ok(w) => w,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let max_re = match spherical_harmonic_order_weights(3, HoaDecoderWeighting::MaxRe) {
        Ok(w) => w,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let in_phase = match spherical_harmonic_order_weights(3, HoaDecoderWeighting::InPhase) {
        Ok(w) => w,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(basic, vec![1.0, 1.0, 1.0, 1.0]);
    assert!((max_re[0] - 1.0).abs() < 1.0e-9);
    assert!(max_re[1] > max_re[2] && max_re[2] > max_re[3]);
    assert!((in_phase[0] - 1.0).abs() < 1.0e-9);
    assert!(in_phase[1] > in_phase[2] && in_phase[2] > in_phase[3]);
}

#[test]
fn valid_orthonormal_decode_matrix_passes_validation() {
    let spec = match build_harmonic_orthonormal_decode_matrix(
        2,
        12,
        HoaDecoderWeighting::Basic,
        HoaNormalization::Sn3d,
    ) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let report = match validate_decode_matrix(&spec) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(report.order, 2);
    assert_eq!(report.channel_count, 9);
    assert_eq!(report.speaker_count, 12);
    assert!(report.ortho_residual < 1.0e-9);
    assert!(report.row_energy_spread_db < 1.0e-9);
}

#[test]
fn apply_order_weighting_scales_columns_correctly() {
    let c = 4_usize;
    let s = 4_usize;
    let base = vec![1.0_f64; s * c];
    let weighted = match apply_order_weighting_to_matrix(&base, 1, s, HoaDecoderWeighting::InPhase)
    {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert!((weighted[0] - 1.0).abs() < 1.0e-9);
    assert!((weighted[1] - (1.0 / 3.0)).abs() < 1.0e-9);
    assert!((weighted[2] - (1.0 / 3.0)).abs() < 1.0e-9);
    assert!((weighted[3] - (1.0 / 3.0)).abs() < 1.0e-9);
}

#[test]
fn decode_matrix_rejects_bad_dimensions_nan_and_high_residual() {
    let bad_len = HoaDecodeMatrixSpec {
        order: 1,
        speaker_count: 4,
        weighting: HoaDecoderWeighting::Basic,
        normalization: HoaNormalization::Sn3d,
        row_major_weights: vec![0.0; 10],
        max_row_energy_spread_db: 3.0,
        max_ortho_residual: 1.0e-3,
        max_gain_abs: 2.0,
    };
    assert!(matches!(
        validate_decode_matrix(&bad_len),
        Err(HoaNfcDecodeError::MatrixSizeMismatch { .. })
    ));

    let mut bad_nan = bad_len.clone();
    bad_nan.row_major_weights = vec![0.5; 16];
    bad_nan.row_major_weights[3] = f64::NAN;
    assert!(matches!(
        validate_decode_matrix(&bad_nan),
        Err(HoaNfcDecodeError::NonFiniteMatrixValue { row: 0, col: 3 })
    ));

    let mut bad_ortho = bad_len;
    bad_ortho.row_major_weights = vec![0.5; 16];
    assert!(matches!(
        validate_decode_matrix(&bad_ortho),
        Err(HoaNfcDecodeError::OrthoResidualExceeded { .. })
    ));
}
