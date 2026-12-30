#[path = "../src/wavetable_bank_model/mod.rs"]
mod wavetable_bank_model;

use std::collections::BTreeMap;

use wavetable_bank_model::{
    FrameInterpolationMode, WAVETABLE_BANK_EXTENSION_KEY, WAVETABLE_BANK_SCHEMA_VERSION,
    WAVETABLE_DEFAULT_FRAME_COUNT, WAVETABLE_DEFAULT_FRAME_SAMPLES, WAVETABLE_FRAME_COUNT_MAX,
    WAVETABLE_FRAME_COUNT_MIN, WAVETABLE_FRAME_SAMPLES_MAX, WAVETABLE_FRAME_SAMPLES_MIN,
    WAVETABLE_MORPH_MAX, WAVETABLE_MORPH_MIN, WAVETABLE_PHASE_MAX, WAVETABLE_PHASE_MIN,
    WAVETABLE_SAMPLE_MAX, WAVETABLE_SAMPLE_MIN, WavetableBankError, WavetableBankModel,
    WavetableBankSpec, WavetableFrame, WavetableMorphParams, clamp_morph_position,
    decode_bank_json, encode_bank_canonical_json, fnv1a_64, hash_bank_fnv1a64,
};

fn build_constant_bank(
    bank_id: &str,
    name: &str,
    values: &[f64],
    samples_per_frame: usize,
) -> Result<WavetableBankModel, WavetableBankError> {
    let mut frames = Vec::with_capacity(values.len());
    for (idx, value) in values.iter().copied().enumerate() {
        let label = format!("帧-{idx:03}");
        let frame = WavetableFrame::new(idx, label, vec![value; samples_per_frame])?;
        frames.push(frame);
    }
    WavetableBankModel::new(
        bank_id,
        name,
        WavetableBankSpec::new(values.len(), samples_per_frame),
        frames,
        WavetableMorphParams::default_params(),
    )
}

#[test]
fn constants_and_defaults_match_specification() {
    assert_eq!(WAVETABLE_BANK_EXTENSION_KEY, "wavetable_bank_v1");
    assert_eq!(WAVETABLE_BANK_SCHEMA_VERSION, 1);
    assert_eq!(WAVETABLE_FRAME_COUNT_MIN, 1);
    assert_eq!(WAVETABLE_FRAME_COUNT_MAX, 256);
    assert_eq!(WAVETABLE_DEFAULT_FRAME_COUNT, 16);
    assert_eq!(WAVETABLE_FRAME_SAMPLES_MIN, 64);
    assert_eq!(WAVETABLE_FRAME_SAMPLES_MAX, 4096);
    assert_eq!(WAVETABLE_DEFAULT_FRAME_SAMPLES, 2048);
    assert_eq!(WAVETABLE_MORPH_MIN, 0.0);
    assert_eq!(WAVETABLE_MORPH_MAX, 1.0);
    assert_eq!(WAVETABLE_SAMPLE_MIN, -1.0);
    assert_eq!(WAVETABLE_SAMPLE_MAX, 1.0);
    assert_eq!(WAVETABLE_PHASE_MIN, 0.0);
    assert_eq!(WAVETABLE_PHASE_MAX, 1.0);

    assert_eq!(
        FrameInterpolationMode::default(),
        FrameInterpolationMode::Linear
    );
    assert_eq!(FrameInterpolationMode::Step.label_zh(), "阶跃保持");
    assert_eq!(FrameInterpolationMode::Linear.label_zh(), "线性插值");
    assert_eq!(FrameInterpolationMode::Cubic.label_zh(), "三次插值");

    let defaults = WavetableMorphParams::default();
    assert_eq!(defaults, WavetableMorphParams::default_params());
    assert_eq!(defaults.morph_position, 0.0);
    assert_eq!(defaults.phase_offset, 0.0);
    assert_eq!(defaults.interpolation, FrameInterpolationMode::Linear);
}

#[test]
fn capacity_limits_frame_count_and_sample_sizes() -> Result<(), WavetableBankError> {
    assert!(WavetableBankSpec::new(WAVETABLE_FRAME_COUNT_MIN, WAVETABLE_FRAME_SAMPLES_MIN).validate().is_ok());
    assert!(WavetableBankSpec::new(WAVETABLE_FRAME_COUNT_MAX, WAVETABLE_FRAME_SAMPLES_MIN).validate().is_ok());
    assert!(WavetableBankSpec::new(WAVETABLE_FRAME_COUNT_MIN, WAVETABLE_FRAME_SAMPLES_MAX).validate().is_ok());

    for samples in [64usize, 128, 256, 512, 1024, 2048, 4096] {
        assert!(WavetableBankSpec::new(4, samples).validate().is_ok());
    }

    for bad_frames in [0usize, 257, 512, usize::MAX] {
        let res = WavetableBankSpec::new(bad_frames, 64).validate();
        assert!(matches!(
            res,
            Err(WavetableBankError::InvalidFrameCount {
                found,
                min: WAVETABLE_FRAME_COUNT_MIN,
                max: WAVETABLE_FRAME_COUNT_MAX,
            }) if found == bad_frames
        ));
    }

    for bad_samples in [0usize, 32, 63, 65, 100, 192, 1000, 3000, 4095, 4097, 8192] {
        let res = WavetableBankSpec::new(4, bad_samples).validate();
        assert!(matches!(
            res,
            Err(WavetableBankError::InvalidFrameSamplesSpec {
                found,
                min: WAVETABLE_FRAME_SAMPLES_MIN,
                max: WAVETABLE_FRAME_SAMPLES_MAX,
            }) if found == bad_samples
        ));
    }

    let max_frame_bank = WavetableBankModel::basic_sine_to_saw(
        "wt-max-frames",
        "最大帧数波表库",
        WAVETABLE_FRAME_COUNT_MAX,
        WAVETABLE_FRAME_SAMPLES_MIN,
    )?;
    assert_eq!(max_frame_bank.frames.len(), WAVETABLE_FRAME_COUNT_MAX);
    max_frame_bank.validate()?;

    let max_sample_bank = WavetableBankModel::basic_sine_to_saw(
        "wt-max-samples",
        "最大采样点数波表库",
        WAVETABLE_FRAME_COUNT_MIN,
        WAVETABLE_FRAME_SAMPLES_MAX,
    )?;
    assert_eq!(
        max_sample_bank.frame(0)?.samples.len(),
        WAVETABLE_FRAME_SAMPLES_MAX
    );
    max_sample_bank.validate()?;

    let default_bank = WavetableBankModel::basic_sine_to_saw(
        "wt-default",
        "默认规格波表库",
        WAVETABLE_DEFAULT_FRAME_COUNT,
        WAVETABLE_DEFAULT_FRAME_SAMPLES,
    )?;
    assert_eq!(default_bank.frames.len(), WAVETABLE_DEFAULT_FRAME_COUNT);
    assert_eq!(
        default_bank.spec.samples_per_frame,
        WAVETABLE_DEFAULT_FRAME_SAMPLES
    );
    default_bank.validate()?;

    Ok(())
}

#[test]
fn frame_management_access_and_spec_mismatch() -> Result<(), WavetableBankError> {
    let bank = WavetableBankModel::basic_sine_to_saw("wt-access", "帧访问测试", 4, 64)?;
    for idx in 0..4 {
        let frame = bank.frame(idx)?;
        assert_eq!(frame.index, idx);
        assert_eq!(frame.label, format!("帧-{idx:03}"));
        assert_eq!(frame.samples.len(), 64);
        assert!(frame.peak_abs() <= 1.0);
        assert!(frame.peak_abs() > 0.0);
    }

    let oob_eq = bank.frame(4);
    assert!(matches!(
        oob_eq,
        Err(WavetableBankError::FrameIndexOutOfBounds { index: 4, count: 4 })
    ));
    let oob_far = bank.frame(99);
    assert!(matches!(
        oob_far,
        Err(WavetableBankError::FrameIndexOutOfBounds { index: 99, count: 4 })
    ));

    let mut fewer_frames = bank.clone();
    fewer_frames.frames.pop();
    assert!(matches!(
        fewer_frames.validate(),
        Err(WavetableBankError::InvalidFrameCount {
            found: 3,
            min: 4,
            max: 4,
        })
    ));

    let mut extra_frames = bank;
    extra_frames
        .frames
        .push(WavetableFrame::new(4, "帧-004", vec![0.0; 64])?);
    assert!(matches!(
        extra_frames.validate(),
        Err(WavetableBankError::InvalidFrameCount {
            found: 5,
            min: 4,
            max: 4,
        })
    ));

    Ok(())
}

#[test]
fn frame_phase_sampling_and_peak_abs_behavior() -> Result<(), WavetableBankError> {
    let mut ramp = Vec::with_capacity(64);
    for idx in 0..64 {
        ramp.push((idx as f64) / 64.0);
    }
    let frame = WavetableFrame::new(0, "斜坡帧", ramp)?;
    assert!((frame.sample_at_phase_linear(0.0) - 0.0).abs() < 1e-12);
    assert!((frame.sample_at_phase_linear(1.0) - 0.0).abs() < 1e-12);
    assert!((frame.sample_at_phase_linear(2.0) - 0.0).abs() < 1e-12);
    assert!((frame.sample_at_phase_linear(0.5) - 0.5).abs() < 1e-12);
    assert!((frame.sample_at_phase_linear(-0.5) - 0.5).abs() < 1e-12);
    assert!((frame.sample_at_phase_linear(f64::NAN) - 0.0).abs() < 1e-12);
    assert!((frame.sample_at_phase_linear(f64::INFINITY) - 0.0).abs() < 1e-12);
    assert!((frame.sample_at_phase_linear(f64::NEG_INFINITY) - 0.0).abs() < 1e-12);

    let half_step = 0.5 / 64.0;
    assert!((frame.sample_at_phase_linear(half_step) - (0.5 / 64.0)).abs() < 1e-12);

    let wrap_mid = (63.5) / 64.0;
    let expected_wrap = (63.0 / 64.0) * 0.5 + 0.0 * 0.5;
    assert!((frame.sample_at_phase_linear(wrap_mid) - expected_wrap).abs() < 1e-12);

    assert!((frame.peak_abs() - (63.0 / 64.0)).abs() < 1e-12);

    let empty = WavetableFrame {
        index: 0,
        label: "空帧".to_owned(),
        samples: Vec::new(),
    };
    assert_eq!(empty.sample_at_phase_linear(0.3).to_bits(), 0.0_f64.to_bits());
    assert_eq!(empty.peak_abs(), 0.0);

    let noisy = WavetableFrame {
        index: 0,
        label: "异常值帧".to_owned(),
        samples: vec![f64::NAN, -0.75, f64::INFINITY, 0.25, f64::NEG_INFINITY],
    };
    assert!((noisy.peak_abs() - 0.75).abs() < 1e-12);

    Ok(())
}

#[test]
fn morph_weights_and_interpolation_modes_across_boundaries() -> Result<(), WavetableBankError> {
    let single = build_constant_bank("wt-single", "单帧库", &[0.42], 64)?;
    assert_eq!(single.morph_frame_weights(0.0), (0, 0, 0.0));
    assert_eq!(single.morph_frame_weights(0.73), (0, 0, 0.0));
    assert_eq!(single.morph_frame_weights(f64::NAN), (0, 0, 0.0));
    for mode in [
        FrameInterpolationMode::Step,
        FrameInterpolationMode::Linear,
        FrameInterpolationMode::Cubic,
    ] {
        let s = single.sample_morphed(0.3, 0.6, mode)?;
        assert!((s - 0.42).abs() < 1e-12);
    }

    let mut empty_bank = single;
    empty_bank.frames.clear();
    assert_eq!(empty_bank.morph_frame_weights(0.5), (0, 0, 0.0));
    assert!(matches!(
        empty_bank.sample_morphed(0.0, 0.5, FrameInterpolationMode::Linear),
        Err(WavetableBankError::InvalidFrameCount { found: 0, .. })
    ));
    assert!(matches!(
        empty_bank.interpolate_frame(0.5, FrameInterpolationMode::Linear),
        Err(WavetableBankError::InvalidFrameCount { found: 0, .. })
    ));

    let bank = build_constant_bank("wt-4f", "四帧插值库", &[-1.0, -0.2, 0.4, 1.0], 64)?;
    assert_eq!(bank.morph_frame_weights(-5.0), (0, 1, 0.0));
    assert_eq!(bank.morph_frame_weights(0.0), (0, 1, 0.0));
    assert_eq!(bank.morph_frame_weights(1.0), (3, 3, 0.0));
    assert_eq!(bank.morph_frame_weights(9.0), (3, 3, 0.0));
    assert_eq!(bank.morph_frame_weights(f64::NAN), (0, 1, 0.0));
    assert_eq!(bank.morph_frame_weights(f64::INFINITY), (0, 1, 0.0));

    let (idx_a, idx_b, frac) = bank.morph_frame_weights(1.0 / 3.0);
    assert_eq!(idx_a, 1);
    assert_eq!(idx_b, 2);
    assert!(frac.abs() < 1e-12);

    let step_below = bank.sample_morphed(0.2, 0.1, FrameInterpolationMode::Step)?;
    let step_above = bank.sample_morphed(0.2, 0.2, FrameInterpolationMode::Step)?;
    assert!((step_below - (-1.0)).abs() < 1e-12);
    assert!((step_above - (-0.2)).abs() < 1e-12);

    let lin_mid = bank.sample_morphed(0.2, 0.5, FrameInterpolationMode::Linear)?;
    assert!((lin_mid - 0.1).abs() < 1e-12);

    let cub_start = bank.sample_morphed(0.2, 0.0, FrameInterpolationMode::Cubic)?;
    let cub_end = bank.sample_morphed(0.2, 1.0, FrameInterpolationMode::Cubic)?;
    assert!((cub_start - (-1.0)).abs() < 1e-12);
    assert!((cub_end - 1.0).abs() < 1e-12);

    let overshoot_bank = build_constant_bank("wt-over", "过冲钳位库", &[-1.0, 1.0, 1.0, -1.0], 64)?;
    for step in 0..=20 {
        let morph = (step as f64) / 20.0;
        let sample = overshoot_bank.sample_morphed(0.0, morph, FrameInterpolationMode::Cubic)?;
        assert!((WAVETABLE_SAMPLE_MIN..=WAVETABLE_SAMPLE_MAX).contains(&sample));
        assert!(sample.is_finite());
    }

    let mut phase_bank = WavetableBankModel::basic_sine_to_saw("wt-phase", "相位偏移库", 2, 64)?;
    phase_bank.morph.phase_offset = 0.25;
    let shifted = phase_bank.sample_morphed(0.0, 0.0, FrameInterpolationMode::Linear)?;
    let direct = phase_bank.frame(0)?.sample_at_phase_linear(0.25);
    assert!((shifted - direct).abs() < 1e-12);

    let rendered = phase_bank.interpolate_frame(0.5, FrameInterpolationMode::Linear)?;
    assert_eq!(rendered.len(), 64);
    for (idx, val) in rendered.iter().copied().enumerate() {
        let expected = phase_bank.sample_morphed(
            (idx as f64) / 64.0,
            0.5,
            FrameInterpolationMode::Linear,
        )?;
        assert!((val - expected).abs() < 1e-12);
    }

    Ok(())
}

#[test]
fn deterministic_fingerprint_vectors_and_sensitivity() -> Result<(), WavetableBankError> {
    assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(fnv1a_64(b"a"), 0xaf63_dc4c_8601_ec8c);
    assert_eq!(fnv1a_64(b"foobar"), 0x8594_4171_f739_67e8);

    let mut bank_a = build_constant_bank("  wt-fp  ", "  指纹库  ", &[0.0, -0.0], 64)?;
    bank_a.metadata.insert("z_key ".to_owned(), " 值二 ".to_owned());
    bank_a.metadata.insert(" a_key".to_owned(), "值一".to_owned());

    let mut bank_b = build_constant_bank("wt-fp", "指纹库", &[0.0, 0.0], 64)?;
    bank_b.metadata.insert("a_key".to_owned(), "值一".to_owned());
    bank_b.metadata.insert("z_key".to_owned(), "值二".to_owned());

    let json_a = encode_bank_canonical_json(&bank_a)?;
    let json_b = encode_bank_canonical_json(&bank_b)?;
    assert_eq!(json_a, json_b);

    let hash_a = hash_bank_fnv1a64(&bank_a)?;
    let hash_b = hash_bank_fnv1a64(&bank_b)?;
    assert_eq!(hash_a, hash_b);
    assert_eq!(hash_a, bank_a.checksum_fnv1a64()?);
    assert_eq!(hash_a, fnv1a_64(json_a.as_bytes()));
    assert_eq!(bank_a.checksum_hex()?, format!("{hash_a:016x}"));
    assert_eq!(bank_a.checksum_hex()?.len(), 16);

    let base_hash = bank_b.checksum_fnv1a64()?;

    let mut diff_id = bank_b.clone();
    diff_id.bank_id = "wt-fp-2".to_owned();
    assert_ne!(diff_id.checksum_fnv1a64()?, base_hash);

    let mut diff_name = bank_b.clone();
    diff_name.name = "另一个指纹库".to_owned();
    assert_ne!(diff_name.checksum_fnv1a64()?, base_hash);

    let mut diff_morph = bank_b.clone();
    diff_morph.set_morph_position(0.5);
    assert_ne!(diff_morph.checksum_fnv1a64()?, base_hash);

    let mut diff_mode = bank_b.clone();
    diff_mode.morph.interpolation = FrameInterpolationMode::Cubic;
    assert_ne!(diff_mode.checksum_fnv1a64()?, base_hash);

    let mut diff_phase = bank_b.clone();
    diff_phase.morph.phase_offset = 0.125;
    assert_ne!(diff_phase.checksum_fnv1a64()?, base_hash);

    let mut diff_label = bank_b.clone();
    diff_label.frames[0].label = "重命名帧".to_owned();
    assert_ne!(diff_label.checksum_fnv1a64()?, base_hash);

    let mut diff_sample = bank_b.clone();
    diff_sample.frames[0].samples[0] = 0.01;
    assert_ne!(diff_sample.checksum_fnv1a64()?, base_hash);

    let mut diff_meta = bank_b;
    diff_meta.metadata.insert("extra".to_owned(), "1".to_owned());
    assert_ne!(diff_meta.checksum_fnv1a64()?, base_hash);

    Ok(())
}

#[test]
fn serialization_roundtrip_all_modes_and_utf8_metadata() -> Result<(), WavetableBankError> {
    for (mode, expected_token) in [
        (FrameInterpolationMode::Step, "\"step\""),
        (FrameInterpolationMode::Linear, "\"linear\""),
        (FrameInterpolationMode::Cubic, "\"cubic\""),
    ] {
        let mut exact_bank = build_constant_bank("wt-rt-exact", "往返测试库", &[-1.0, -0.25, 0.5, 1.0], 64)?;
        exact_bank.morph = WavetableMorphParams::new(0.375, mode, 0.125);
        exact_bank.metadata = BTreeMap::from([
            ("作者".to_owned(), "合成器模块".to_owned()),
            ("类别".to_owned(), "模拟波形".to_owned()),
        ]);

        let json = exact_bank.to_canonical_json()?;
        assert!(json.contains(expected_token));
        let decoded = WavetableBankModel::from_json(&json)?;
        assert_eq!(decoded, exact_bank);
        let re_encoded = decoded.to_canonical_json()?;
        assert_eq!(re_encoded, json);
        assert_eq!(decoded.checksum_hex()?, exact_bank.checksum_hex()?);

        let mut sine_bank = WavetableBankModel::basic_sine_to_saw("wt-rt-sine", "正弦往返测试库", 4, 64)?;
        sine_bank.morph = WavetableMorphParams::new(0.375, mode, 0.125);
        let sine_json = sine_bank.to_canonical_json()?;
        let sine_decoded = WavetableBankModel::from_json(&sine_json)?;
        assert_eq!(sine_decoded.schema_version, sine_bank.schema_version);
        assert_eq!(sine_decoded.bank_id, sine_bank.bank_id);
        assert_eq!(sine_decoded.name, sine_bank.name);
        assert_eq!(sine_decoded.spec, sine_bank.spec);
        assert_eq!(sine_decoded.morph, sine_bank.morph);
        assert_eq!(sine_decoded.metadata, sine_bank.metadata);
        assert_eq!(sine_decoded.frames.len(), sine_bank.frames.len());
        for (a, b) in sine_decoded.frames.iter().zip(sine_bank.frames.iter()) {
            assert_eq!(a.index, b.index);
            assert_eq!(a.label, b.label);
            assert_eq!(a.samples.len(), b.samples.len());
            for (sa, sb) in a.samples.iter().zip(b.samples.iter()) {
                assert!((sa - sb).abs() <= 1e-15);
            }
        }
    }

    Ok(())
}

#[test]
fn invalid_input_interception_and_error_diagnostics() -> Result<(), WavetableBankError> {
    let base = build_constant_bank("wt-valid", "合法库", &[0.0, 0.5], 64)?;

    for bad_version in [0u32, 2, u32::MAX] {
        let mut bank = base.clone();
        bank.schema_version = bad_version;
        let err = bank.validate();
        assert!(matches!(
            err,
            Err(WavetableBankError::UnsupportedSchemaVersion { found, expected: 1 })
                if found == bad_version
        ));
        assert!(encode_bank_canonical_json(&bank).is_err());
        assert!(hash_bank_fnv1a64(&bank).is_err());
    }

    assert!(matches!(
        WavetableFrame::new(0, "   ", vec![0.0; 64]),
        Err(WavetableBankError::EmptyField { field: "frame.label" })
    ));

    let mut empty_id = base.clone();
    empty_id.bank_id = "\t  ".to_owned();
    assert!(matches!(
        empty_id.validate(),
        Err(WavetableBankError::EmptyField { field: "bank_id" })
    ));

    let mut empty_name = base.clone();
    empty_name.name = "  ".to_owned();
    assert!(matches!(
        empty_name.validate(),
        Err(WavetableBankError::EmptyField { field: "name" })
    ));

    let mut empty_meta_key = base.clone();
    empty_meta_key
        .metadata
        .insert("   ".to_owned(), "value".to_owned());
    assert!(matches!(
        empty_meta_key.validate(),
        Err(WavetableBankError::EmptyField {
            field: "metadata.key"
        })
    ));

    let mut empty_label = base.clone();
    empty_label.frames[1].label = "   ".to_owned();
    assert!(matches!(
        empty_label.validate(),
        Err(WavetableBankError::EmptyField { field: "frame.label" })
    ));

    let mut wrong_order = base.clone();
    wrong_order.frames[0].index = 1;
    wrong_order.frames[1].index = 0;
    assert!(matches!(
        wrong_order.validate(),
        Err(WavetableBankError::NonContiguousFrameIndex {
            expected: 0,
            found: 1,
        })
    ));

    let mut bad_sample_len = base.clone();
    bad_sample_len.frames[1].samples.push(0.0);
    assert!(matches!(
        bad_sample_len.validate(),
        Err(WavetableBankError::InvalidSampleCount {
            frame_index: 1,
            found: 65,
            expected: 64,
        })
    ));

    for non_finite in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut bad_morph = base.clone();
        bad_morph.morph.morph_position = non_finite;
        assert!(matches!(
            bad_morph.validate(),
            Err(WavetableBankError::NonFiniteValue { ref field })
                if field == "morph.morph_position"
        ));

        let mut bad_phase = base.clone();
        bad_phase.morph.phase_offset = non_finite;
        assert!(matches!(
            bad_phase.validate(),
            Err(WavetableBankError::NonFiniteValue { ref field })
                if field == "morph.phase_offset"
        ));

        let mut bad_sample = base.clone();
        bad_sample.frames[0].samples[7] = non_finite;
        assert!(matches!(
            bad_sample.validate(),
            Err(WavetableBankError::NonFiniteValue { ref field })
                if field == "frames[0].samples[7]"
        ));
    }

    for out_of_range_morph in [-0.01, 1.01] {
        let mut bad_morph = base.clone();
        bad_morph.morph.morph_position = out_of_range_morph;
        assert!(matches!(
            bad_morph.validate(),
            Err(WavetableBankError::OutOfRange { ref field, .. })
                if field == "morph.morph_position"
        ));

        let mut bad_phase = base.clone();
        bad_phase.morph.phase_offset = out_of_range_morph;
        assert!(matches!(
            bad_phase.validate(),
            Err(WavetableBankError::OutOfRange { ref field, .. })
                if field == "morph.phase_offset"
        ));
    }

    for out_of_range_sample in [-1.01, 1.01] {
        let mut bad_sample = base.clone();
        bad_sample.frames[1].samples[3] = out_of_range_sample;
        assert!(matches!(
            bad_sample.validate(),
            Err(WavetableBankError::OutOfRange { ref field, .. })
                if field == "frames[1].samples[3]"
        ));
    }

    assert!(matches!(
        decode_bank_json("not-json"),
        Err(WavetableBankError::Deserialization(_))
    ));
    assert!(matches!(
        decode_bank_json("{}"),
        Err(WavetableBankError::Deserialization(_))
    ));

    let mut wrong_schema_json = base.clone();
    wrong_schema_json.schema_version = 42;
    let raw_bad_schema = match serde_json::to_string(&wrong_schema_json) {
        Ok(s) => s,
        Err(err) => return Err(WavetableBankError::Serialization(err.to_string())),
    };
    assert!(matches!(
        decode_bank_json(&raw_bad_schema),
        Err(WavetableBankError::UnsupportedSchemaVersion {
            found: 42,
            expected: 1,
        })
    ));

    let dirty_frame = WavetableFrame {
        index: 0,
        label: "  待净化帧  ".to_owned(),
        samples: vec![f64::NAN, -2.5, -0.0, 0.5, 3.0, f64::INFINITY],
    };
    let clean_frame = dirty_frame.sanitized();
    assert_eq!(clean_frame.label, "待净化帧");
    assert_eq!(clean_frame.samples[0].to_bits(), 0.0_f64.to_bits());
    assert_eq!(clean_frame.samples[1], -1.0);
    assert_eq!(clean_frame.samples[2].to_bits(), 0.0_f64.to_bits());
    assert_eq!(clean_frame.samples[3], 0.5);
    assert_eq!(clean_frame.samples[4], 1.0);
    assert_eq!(clean_frame.samples[5].to_bits(), 0.0_f64.to_bits());

    let dirty_morph = WavetableMorphParams::new(f64::INFINITY, FrameInterpolationMode::Cubic, -0.8);
    let clean_morph = dirty_morph.sanitized();
    assert_eq!(clean_morph.morph_position, 0.0);
    assert_eq!(clean_morph.phase_offset, 0.0);
    assert_eq!(clean_morph.interpolation, FrameInterpolationMode::Cubic);

    assert_eq!(clamp_morph_position(-0.0).to_bits(), 0.0_f64.to_bits());
    assert_eq!(clamp_morph_position(1.5), 1.0);
    assert_eq!(clamp_morph_position(-0.5), 0.0);

    let msg = WavetableBankError::UnsupportedSchemaVersion {
        found: 9,
        expected: 1,
    }
    .to_string();
    assert!(msg.contains("波表库"));
    assert!(msg.contains('9'));

    Ok(())
}
