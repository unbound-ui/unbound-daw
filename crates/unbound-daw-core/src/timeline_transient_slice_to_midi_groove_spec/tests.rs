use super::{
    GrooveApplyParams, GrooveSpecError, GrooveTemplateRegistry, QuantizeGridDivision,
    SliceBandHint, SliceToMidiConfig, TargetMidiEvent, TimeSignature, TransientSlice,
    VelocityMappingCurve, apply_groove_template, blend_two_templates, estimate_slice_band_hint,
    extract_midi_groove_template, map_energy_to_midi_velocity, sample_to_tick, tick_to_ms,
};

fn build_slice(
    slice_id: u32,
    onset_sample: u64,
    duration_samples: u64,
    peak_linear: f64,
    rms_energy: f64,
    confidence: f64,
    band_hint: SliceBandHint,
) -> TransientSlice {
    TransientSlice {
        slice_id,
        onset_sample,
        peak_sample: onset_sample + duration_samples / 4,
        end_sample: onset_sample + duration_samples,
        peak_linear,
        rms_energy,
        confidence,
        band_hint,
        spectral_centroid_hz: match band_hint {
            SliceBandHint::LowPercussive => 120.0,
            SliceBandHint::MidSnare => 1_200.0,
            SliceBandHint::HighHat => 6_500.0,
            SliceBandHint::FullBand => 900.0,
            SliceBandHint::Custom(_) => 1_800.0,
        },
    }
}

#[test]
fn time_signature_and_grid_math_match_expected() {
    let sig = TimeSignature::new(4, 4);
    assert!(sig.is_ok());
    if let Ok(ts) = sig {
        assert_eq!(ts.steps_per_bar(QuantizeGridDivision::Sixteenth), Ok(16));
        assert_eq!(ts.ticks_per_bar(480), Ok(1920));
        let bar_ms = ts.bar_duration_ms(120.0);
        assert!(bar_ms.is_ok());
        if let Ok(ms) = bar_ms {
            assert!((ms - 2_000.0).abs() < 1e-6);
        }
    }
    assert!(matches!(
        TimeSignature::new(4, 3),
        Err(GrooveSpecError::InvalidTimeSignature {
            numerator: 4,
            denominator: 3
        })
    ));
}

#[test]
fn sample_tick_and_ms_conversions_roundtrip() {
    let tick = sample_to_tick(24_000, 48_000, 120.0, 480);
    assert!(tick.is_ok());
    if let Ok(t) = tick {
        assert!((t - 480.0).abs() < 1e-6);
        let ms = tick_to_ms(t, 120.0, 480);
        assert!(ms.is_ok());
        if let Ok(m) = ms {
            assert!((m - 500.0).abs() < 1e-6);
        }
    }
}

#[test]
fn velocity_curves_stay_within_bounds_and_differ() {
    let linear = map_energy_to_midi_velocity(0.5, VelocityMappingCurve::Linear, 20, 127);
    let power =
        map_energy_to_midi_velocity(0.5, VelocityMappingCurve::Power { exponent: 2.0 }, 20, 127);
    let log_v = map_energy_to_midi_velocity(
        0.5,
        VelocityMappingCurve::Logarithmic { boost: 9.0 },
        20,
        127,
    );
    assert!(linear.is_ok() && power.is_ok() && log_v.is_ok());
    if let (Ok(l), Ok(p), Ok(g)) = (linear, power, log_v) {
        assert!(p < l);
        assert!(g > l);
        assert!((20..=127).contains(&l));
    }
}

#[test]
fn band_hint_estimation_classifies_spectrum() {
    assert_eq!(estimate_slice_band_hint(80.0), SliceBandHint::LowPercussive);
    assert_eq!(estimate_slice_band_hint(900.0), SliceBandHint::MidSnare);
    assert_eq!(estimate_slice_band_hint(7_200.0), SliceBandHint::HighHat);
    assert_eq!(estimate_slice_band_hint(-1.0), SliceBandHint::FullBand);
}

#[test]
fn extract_filters_merges_and_builds_swing_template() {
    let config = SliceToMidiConfig::default();
    let slices = vec![
        build_slice(1, 0, 6_000, 0.92, 0.78, 0.95, SliceBandHint::LowPercussive),
        build_slice(2, 200, 4_000, 0.40, 0.30, 0.90, SliceBandHint::HighHat),
        build_slice(3, 6_960, 5_000, 0.55, 0.42, 0.88, SliceBandHint::HighHat),
        build_slice(4, 12_000, 6_000, 0.80, 0.60, 0.10, SliceBandHint::MidSnare),
        build_slice(5, 24_000, 6_000, 0.02, 0.01, 0.90, SliceBandHint::HighHat),
        build_slice(6, 24_000, 6_000, 0.86, 0.70, 0.92, SliceBandHint::MidSnare),
    ];

    let result = extract_midi_groove_template("swing_demo_01", "摇摆鼓组测试", &slices, &config);
    assert!(result.is_ok());
    if let Ok(res) = result {
        assert_eq!(res.report.input_slice_count, 6);
        assert_eq!(res.report.merged_slice_count, 1);
        assert_eq!(res.report.filtered_low_confidence_count, 1);
        assert_eq!(res.report.filtered_low_peak_count, 1);
        assert_eq!(res.report.accepted_slice_count, 3);
        assert_eq!(res.template.active_step_count(), 3);
        assert!(res.template.swing_estimate_ratio > 0.54);
        assert!(res.template.tags.contains("摇摆律动"));
        assert!(res.template.density_ratio() > 0.1);
        assert!(res.template.max_abs_offset_ticks() > 0);
    }
}

#[test]
fn extract_rejects_unsorted_and_duplicate_slices() {
    let config = SliceToMidiConfig::default();
    let unsorted = vec![
        build_slice(
            1,
            10_000,
            1_000,
            0.7,
            0.5,
            0.9,
            SliceBandHint::LowPercussive,
        ),
        build_slice(2, 5_000, 1_000, 0.7, 0.5, 0.9, SliceBandHint::MidSnare),
    ];
    assert!(matches!(
        extract_midi_groove_template("bad_order", "乱序测试", &unsorted, &config),
        Err(GrooveSpecError::OutOfOrderTransient { .. })
    ));

    let dup = vec![
        build_slice(7, 0, 1_000, 0.7, 0.5, 0.9, SliceBandHint::LowPercussive),
        build_slice(7, 12_000, 1_000, 0.7, 0.5, 0.9, SliceBandHint::MidSnare),
    ];
    assert!(matches!(
        extract_midi_groove_template("dup_id", "重复编号测试", &dup, &config),
        Err(GrooveSpecError::DuplicateSliceId { slice_id: 7 })
    ));
}

#[test]
fn apply_groove_shifts_timing_velocity_and_humanizes_deterministically() {
    let config = SliceToMidiConfig::default();
    let slices = vec![
        build_slice(1, 0, 6_000, 0.95, 0.85, 0.96, SliceBandHint::LowPercussive),
        build_slice(2, 7_200, 6_000, 0.65, 0.50, 0.90, SliceBandHint::HighHat),
    ];
    let extracted = extract_midi_groove_template("apply_src", "应用源模板", &slices, &config);
    assert!(extracted.is_ok());
    if let Ok(res) = extracted {
        let events = vec![
            TargetMidiEvent {
                event_id: 101,
                channel: 9,
                note: 36,
                start_tick: 0,
                duration_ticks: 120,
                velocity: 80,
            },
            TargetMidiEvent {
                event_id: 102,
                channel: 9,
                note: 42,
                start_tick: 120,
                duration_ticks: 120,
                velocity: 80,
            },
        ];
        let params = GrooveApplyParams {
            timing_strength: 1.0,
            velocity_strength: 0.8,
            duration_strength: 0.5,
            swing_override: None,
            humanize_max_offset_ticks: 4,
            seed: 42,
        };
        let first_run = apply_groove_template(&res.template, &events, &params);
        let second_run = apply_groove_template(&res.template, &events, &params);
        assert!(first_run.is_ok());
        assert_eq!(first_run, second_run);
        if let Ok(out) = first_run {
            assert_eq!(out.len(), 2);
            assert!(out[1].start_tick > 120);
        }
    }
}

#[test]
fn registry_and_blend_templates_work_and_detect_mismatch() {
    let config = SliceToMidiConfig::default();
    let slices_a = vec![
        build_slice(1, 0, 6_000, 0.90, 0.80, 0.95, SliceBandHint::LowPercussive),
        build_slice(2, 6_000, 6_000, 0.50, 0.40, 0.90, SliceBandHint::HighHat),
    ];
    let slices_b = vec![
        build_slice(1, 0, 6_000, 0.70, 0.60, 0.95, SliceBandHint::LowPercussive),
        build_slice(2, 6_960, 6_000, 0.80, 0.70, 0.90, SliceBandHint::MidSnare),
    ];
    let res_a = extract_midi_groove_template("tpl_a", "模板甲", &slices_a, &config);
    let res_b = extract_midi_groove_template("tpl_b", "模板乙", &slices_b, &config);
    assert!(res_a.is_ok() && res_b.is_ok());
    if let (Ok(a), Ok(b)) = (res_a, res_b) {
        let mut reg = GrooveTemplateRegistry::new();
        assert!(reg.register(a.template.clone()).is_ok());
        assert!(matches!(
            reg.register(a.template.clone()),
            Err(GrooveSpecError::DuplicateTemplateId { .. })
        ));
        assert!(reg.register(b.template.clone()).is_ok());
        assert_eq!(reg.len(), 2);
        assert_eq!(reg.list_by_grid(QuantizeGridDivision::Sixteenth).len(), 2);

        let blended = reg.blend_templates("tpl_a", "tpl_b", 0.5, "tpl_mix", "融合模板");
        assert!(blended.is_ok());
        if let Ok(mix) = blended {
            assert!(mix.tags.contains("双模板融合"));
            assert_eq!(mix.active_step_count(), 2);
        }

        let mut other_config = SliceToMidiConfig::default();
        other_config.grid = QuantizeGridDivision::Eighth;
        let res_c = extract_midi_groove_template("tpl_c", "模板丙", &slices_a, &other_config);
        assert!(res_c.is_ok());
        if let Ok(c) = res_c {
            assert!(matches!(
                blend_two_templates(&a.template, &c.template, 0.5, "tpl_err", "失败融合"),
                Err(GrooveSpecError::IncompatibleTemplates { .. })
            ));
        }

        assert!(reg.remove("tpl_a").is_ok());
        assert_eq!(reg.len(), 1);
    }
}

#[test]
fn error_messages_are_chinese_and_empty_inputs_rejected() {
    let config = SliceToMidiConfig::default();
    let err = extract_midi_groove_template("empty_01", "空切片", &[], &config);
    assert!(matches!(err, Err(GrooveSpecError::EmptySliceList)));
    if let Err(e) = err {
        assert!(e.to_string().contains("空"));
    }

    let bad_id = extract_midi_groove_template("bad id", "非法编号", &[], &config);
    assert!(matches!(bad_id, Err(GrooveSpecError::InvalidTemplateId)));
}
