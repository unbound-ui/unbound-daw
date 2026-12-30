use super::{
    FrameInterpolationMode, WAVETABLE_BANK_SCHEMA_VERSION, WAVETABLE_FRAME_SAMPLES_MIN,
    WavetableBankError, WavetableBankModel, WavetableBankSpec, WavetableFrame,
    WavetableMorphParams, clamp_morph_position, decode_bank_json, encode_bank_canonical_json,
    fnv1a_64, hash_bank_fnv1a64,
};

#[test]
fn basic_bank_builds_and_validates() -> Result<(), WavetableBankError> {
    let bank = WavetableBankModel::basic_sine_to_saw(
        "wt-basic-01",
        "正弦至锯齿测试库",
        4,
        WAVETABLE_FRAME_SAMPLES_MIN,
    )?;
    bank.validate()?;
    assert_eq!(bank.frames.len(), 4);
    assert_eq!(bank.spec.samples_per_frame, WAVETABLE_FRAME_SAMPLES_MIN);
    assert_eq!(bank.schema_version, WAVETABLE_BANK_SCHEMA_VERSION);
    Ok(())
}

#[test]
fn rejects_invalid_frame_count_and_sample_spec() {
    let zero_frames = WavetableBankSpec::new(0, 64).validate();
    assert!(matches!(
        zero_frames,
        Err(WavetableBankError::InvalidFrameCount { found: 0, .. })
    ));

    let too_many_frames = WavetableBankSpec::new(257, 64).validate();
    assert!(matches!(
        too_many_frames,
        Err(WavetableBankError::InvalidFrameCount { found: 257, .. })
    ));

    let non_pow2 = WavetableBankSpec::new(4, 100).validate();
    assert!(matches!(
        non_pow2,
        Err(WavetableBankError::InvalidFrameSamplesSpec { found: 100, .. })
    ));

    let too_small = WavetableBankSpec::new(4, 32).validate();
    assert!(matches!(
        too_small,
        Err(WavetableBankError::InvalidFrameSamplesSpec { found: 32, .. })
    ));
}

#[test]
fn rejects_mismatched_frame_samples_and_non_finite_values() -> Result<(), WavetableBankError> {
    let bad_frame = WavetableFrame::new(0, "帧-000", vec![0.0; 32])?;
    let err = bad_frame.validate(0, 64);
    assert!(matches!(
        err,
        Err(WavetableBankError::InvalidSampleCount {
            frame_index: 0,
            found: 32,
            expected: 64
        })
    ));

    let mut samples = vec![0.0; 64];
    samples[5] = f64::NAN;
    let nan_frame = WavetableFrame::new(0, "帧-000", samples)?;
    let nan_err = nan_frame.validate(0, 64);
    assert!(matches!(
        nan_err,
        Err(WavetableBankError::NonFiniteValue { .. })
    ));

    let mut out_samples = vec![0.0; 64];
    out_samples[2] = 1.5;
    let out_frame = WavetableFrame::new(0, "帧-000", out_samples)?;
    let out_err = out_frame.validate(0, 64);
    assert!(matches!(out_err, Err(WavetableBankError::OutOfRange { .. })));

    let wrong_idx = WavetableFrame::new(2, "帧-002", vec![0.0; 64])?;
    let idx_err = wrong_idx.validate(1, 64);
    assert!(matches!(
        idx_err,
        Err(WavetableBankError::NonContiguousFrameIndex {
            expected: 1,
            found: 2
        })
    ));

    Ok(())
}

#[test]
fn rejects_empty_fields_and_bad_schema() -> Result<(), WavetableBankError> {
    let mut bank = WavetableBankModel::basic_sine_to_saw("wt-02", "测试库", 2, 64)?;
    bank.schema_version = 99;
    assert!(matches!(
        bank.validate(),
        Err(WavetableBankError::UnsupportedSchemaVersion {
            found: 99,
            expected: 1
        })
    ));

    bank.schema_version = WAVETABLE_BANK_SCHEMA_VERSION;
    bank.bank_id = "   ".to_owned();
    assert!(matches!(
        bank.validate(),
        Err(WavetableBankError::EmptyField { field: "bank_id" })
    ));

    bank.bank_id = "wt-02".to_owned();
    bank.name.clear();
    assert!(matches!(
        bank.validate(),
        Err(WavetableBankError::EmptyField { field: "name" })
    ));

    Ok(())
}

#[test]
fn morph_position_clamps_bounds_and_non_finite() -> Result<(), WavetableBankError> {
    assert_eq!(clamp_morph_position(-1.5), 0.0);
    assert_eq!(clamp_morph_position(2.5), 1.0);
    assert_eq!(clamp_morph_position(f64::NAN), 0.0);
    assert_eq!(clamp_morph_position(f64::INFINITY), 0.0);
    assert_eq!(clamp_morph_position(f64::NEG_INFINITY), 0.0);
    assert_eq!(clamp_morph_position(-0.0).to_bits(), 0.0_f64.to_bits());

    let mut bank = WavetableBankModel::basic_sine_to_saw("wt-clamp", "钳位测试", 4, 64)?;
    bank.set_morph_position(1.8);
    assert_eq!(bank.morph.morph_position, 1.0);
    bank.set_morph_position(-0.4);
    assert_eq!(bank.morph.morph_position, 0.0);
    bank.set_morph_position(f64::NAN);
    assert_eq!(bank.morph.morph_position, 0.0);

    let (idx_a, idx_b, frac) = bank.morph_frame_weights(0.5);
    assert_eq!(idx_a, 1);
    assert_eq!(idx_b, 2);
    assert!((frac - 0.5).abs() < 1e-12);
    Ok(())
}

#[test]
fn interpolation_modes_produce_valid_samples() -> Result<(), WavetableBankError> {
    let f0 = WavetableFrame::new(0, "低帧", vec![0.0; 64])?;
    let f1 = WavetableFrame::new(1, "中帧", vec![0.5; 64])?;
    let f2 = WavetableFrame::new(2, "高帧", vec![1.0; 64])?;
    let bank = WavetableBankModel::new(
        "wt-interp",
        "插值测试库",
        WavetableBankSpec::new(3, 64),
        vec![f0, f1, f2],
        WavetableMorphParams::new(0.25, FrameInterpolationMode::Linear, 0.0),
    )?;

    let step_low = bank.sample_morphed(0.1, 0.1, FrameInterpolationMode::Step)?;
    let step_high = bank.sample_morphed(0.1, 0.4, FrameInterpolationMode::Step)?;
    assert!((step_low - 0.0).abs() < 1e-12);
    assert!((step_high - 0.5).abs() < 1e-12);

    let linear_mid = bank.sample_morphed(0.25, 0.25, FrameInterpolationMode::Linear)?;
    assert!((linear_mid - 0.25).abs() < 1e-12);

    let cubic_mid = bank.sample_morphed(0.25, 0.25, FrameInterpolationMode::Cubic)?;
    assert!((-1.0..=1.0).contains(&cubic_mid));
    assert!((cubic_mid - 0.25).abs() < 0.05);

    let frame = bank.interpolate_frame(0.5, FrameInterpolationMode::Linear)?;
    assert_eq!(frame.len(), 64);
    for sample in frame {
        assert!((sample - 0.5).abs() < 1e-12);
    }

    Ok(())
}

#[test]
fn deterministic_checksum_and_json_roundtrip() -> Result<(), WavetableBankError> {
    let mut bank_a = WavetableBankModel::basic_sine_to_saw("wt-json", "序列化测试", 4, 64)?;
    bank_a.metadata.insert("author".to_owned(), "synthmod".to_owned());
    bank_a.metadata.insert("category".to_owned(), "basic".to_owned());

    let mut bank_b = WavetableBankModel::basic_sine_to_saw("wt-json", "序列化测试", 4, 64)?;
    bank_b.metadata.insert("category".to_owned(), "basic".to_owned());
    bank_b.metadata.insert("author".to_owned(), "synthmod".to_owned());

    let json_a = encode_bank_canonical_json(&bank_a)?;
    let json_b = encode_bank_canonical_json(&bank_b)?;
    assert_eq!(json_a, json_b);

    let hash_a = hash_bank_fnv1a64(&bank_a)?;
    let hash_b = hash_bank_fnv1a64(&bank_b)?;
    assert_eq!(hash_a, hash_b);
    assert_eq!(hash_a, fnv1a_64(json_a.as_bytes()));
    assert_eq!(bank_a.checksum_hex()?.len(), 16);

    let decoded = decode_bank_json(&json_a)?;
    assert_eq!(decoded.schema_version, bank_a.schema_version);
    assert_eq!(decoded.bank_id, bank_a.bank_id);
    assert_eq!(decoded.name, bank_a.name);
    assert_eq!(decoded.spec, bank_a.spec);
    assert_eq!(decoded.metadata, bank_a.metadata);
    assert_eq!(decoded.morph.interpolation, bank_a.morph.interpolation);
    assert!((decoded.morph.morph_position - bank_a.morph.morph_position).abs() <= 1e-12);
    assert!((decoded.morph.phase_offset - bank_a.morph.phase_offset).abs() <= 1e-12);
    assert_eq!(decoded.frames.len(), bank_a.frames.len());
    for (decoded_frame, expected_frame) in decoded.frames.iter().zip(&bank_a.frames) {
        assert_eq!(decoded_frame.index, expected_frame.index);
        assert_eq!(decoded_frame.label, expected_frame.label);
        assert_eq!(decoded_frame.samples.len(), expected_frame.samples.len());
        for (actual, expected) in decoded_frame.samples.iter().zip(&expected_frame.samples) {
            assert!((actual - expected).abs() <= 1e-12);
        }
    }

    let bad_json = decode_bank_json("{invalid");
    assert!(matches!(
        bad_json,
        Err(WavetableBankError::Deserialization(_))
    ));

    Ok(())
}
