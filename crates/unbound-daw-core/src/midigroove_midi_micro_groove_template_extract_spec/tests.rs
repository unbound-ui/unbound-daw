use super::*;

fn sample_grid() -> GridSpec {
    GridSpec {
        ppq: 480,
        grid_step_ticks: 120,
        cycle_steps: 4,
    }
}

fn make_note(
    id: u64,
    pitch: u8,
    start_tick: u64,
    duration_ticks: u64,
    velocity: u8,
) -> MidiGrooveNote {
    MidiGrooveNote {
        id,
        channel: 0,
        pitch,
        start_tick,
        duration_ticks,
        velocity,
    }
}

#[test]
fn extract_basic_swing_template() {
    let notes = vec![
        make_note(1, 36, 0, 120, 100),
        make_note(2, 42, 144, 90, 60),
        make_note(3, 38, 240, 150, 120),
        make_note(4, 42, 384, 90, 80),
        make_note(5, 36, 480, 120, 100),
        make_note(6, 42, 624, 90, 60),
    ];
    let config = ExtractConfig {
        grid: sample_grid(),
        velocity_baseline: VelocityBaselineMode::Fixed(100.0),
        ..ExtractConfig::default()
    };
    let tpl = extract_groove_template("swing_a", &notes, &config).ok();
    assert!(tpl.is_some());
    let Some(tpl) = tpl else {
        return;
    };
    assert_eq!(tpl.matched_note_count, 6);
    assert_eq!(tpl.ignored_note_count, 0);
    assert_eq!(tpl.source_cycle_count, 2);

    let s0 = tpl.step_or_neutral(0);
    assert!((s0.timing_offset_ticks - 0.0).abs() < 1e-9);
    assert!((s0.velocity_ratio - 1.0).abs() < 1e-9);
    assert!((s0.gate_factor - 1.0).abs() < 1e-9);
    assert_eq!(s0.hit_count, 2);

    let s1 = tpl.step_or_neutral(1);
    assert!((s1.timing_offset_ticks - 24.0).abs() < 1e-9);
    assert!((s1.timing_offset_ratio - 0.2).abs() < 1e-9);
    assert!((s1.velocity_ratio - 0.6).abs() < 1e-9);
    assert!((s1.gate_factor - 0.75).abs() < 1e-9);
    assert!((s1.confidence - 0.5).abs() < 1e-9);
}

#[test]
fn extract_filters_outliers_and_respects_min_hits() {
    let notes = vec![
        make_note(1, 36, 0, 120, 100),
        make_note(2, 36, 480, 120, 100),
        make_note(3, 42, 178, 120, 90),
        make_note(4, 38, 240, 120, 100),
    ];
    let config = ExtractConfig {
        grid: sample_grid(),
        max_timing_offset_ratio: 0.4,
        min_hits_per_step: 2,
        fill_missing_neutral: false,
        ..ExtractConfig::default()
    };
    let tpl = extract_groove_template("filtered", &notes, &config).ok();
    assert!(tpl.is_some());
    let Some(tpl) = tpl else {
        return;
    };
    assert_eq!(tpl.ignored_note_count, 1);
    assert_eq!(tpl.matched_note_count, 3);
    assert_eq!(tpl.steps.len(), 1);
    assert!(tpl.steps.contains_key(&0));
}

#[test]
fn extract_median_and_fill_missing_neutral() {
    let notes = vec![
        make_note(1, 36, 10, 120, 100),
        make_note(2, 36, 492, 120, 100),
        make_note(3, 36, 1008, 120, 100),
    ];
    let config = ExtractConfig {
        grid: sample_grid(),
        aggregation: AggregationMode::Median,
        fill_missing_neutral: true,
        velocity_baseline: VelocityBaselineMode::PatternMedian,
        ..ExtractConfig::default()
    };
    let tpl = extract_groove_template("median_fill", &notes, &config).ok();
    assert!(tpl.is_some());
    let Some(tpl) = tpl else {
        return;
    };
    assert_eq!(tpl.steps.len(), 4);
    assert!((tpl.step_or_neutral(0).timing_offset_ticks - 12.0).abs() < 1e-9);
    assert_eq!(tpl.step_or_neutral(2).hit_count, 0);
    assert!((tpl.step_or_neutral(2).velocity_ratio - 1.0).abs() < 1e-9);
}

#[test]
fn apply_strength_mix_scales_all_dimensions() {
    let ref_notes = vec![
        make_note(1, 36, 0, 120, 100),
        make_note(2, 42, 140, 180, 60),
    ];
    let extract_cfg = ExtractConfig {
        grid: sample_grid(),
        velocity_baseline: VelocityBaselineMode::Fixed(100.0),
        ..ExtractConfig::default()
    };
    let tpl = extract_groove_template("swing_mix", &ref_notes, &extract_cfg).ok();
    assert!(tpl.is_some());
    let Some(tpl) = tpl else {
        return;
    };

    let target = vec![make_note(10, 42, 120, 100, 100)];
    let apply_cfg = GrooveApplyConfig {
        mix: GrooveStrengthMix {
            timing_strength: 0.5,
            velocity_strength: 0.5,
            gate_strength: 0.5,
            quantize_strength: 1.0,
            global_amount: 1.0,
            accent_boost: 1.0,
        },
        ..GrooveApplyConfig::default()
    };
    let report = apply_groove_template(&target, &tpl, &apply_cfg).ok();
    assert!(report.is_some());
    let Some(report) = report else {
        return;
    };
    assert_eq!(report.notes.len(), 1);
    let n = report.notes[0];
    assert_eq!(n.note.start_tick, 130);
    assert_eq!(n.applied_timing_delta_ticks, 10);
    assert_eq!(n.note.velocity, 80);
    assert_eq!(n.note.duration_ticks, 125);
    assert_eq!(report.step_usage.get(&1).copied(), Some(1));
}

#[test]
fn apply_jitter_is_deterministic_and_bounded() {
    let ref_notes = vec![
        make_note(1, 36, 0, 120, 100),
        make_note(2, 42, 120, 120, 100),
        make_note(3, 38, 240, 120, 100),
    ];
    let extract_cfg = ExtractConfig {
        grid: sample_grid(),
        velocity_baseline: VelocityBaselineMode::Fixed(100.0),
        ..ExtractConfig::default()
    };
    let tpl = extract_groove_template("flat", &ref_notes, &extract_cfg).ok();
    assert!(tpl.is_some());
    let Some(tpl) = tpl else {
        return;
    };

    let target = vec![
        make_note(1, 36, 0, 120, 100),
        make_note(2, 42, 120, 120, 100),
        make_note(3, 38, 240, 120, 100),
        make_note(4, 42, 360, 120, 100),
    ];
    let apply_cfg = GrooveApplyConfig {
        jitter: JitterConfig {
            seed: 42,
            timing_jitter_ticks: 8.0,
            velocity_jitter_ratio: 0.15,
            gate_jitter_factor: 0.2,
            scale_by_step_variance: false,
            variance_blend: 0.5,
            distribution: JitterDistribution::Triangular,
        },
        preserve_note_order: true,
        ..GrooveApplyConfig::default()
    };

    let r1 = apply_groove_template(&target, &tpl, &apply_cfg).ok();
    let r2 = apply_groove_template(&target, &tpl, &apply_cfg).ok();
    assert_eq!(r1, r2);
    let Some(r1) = r1 else {
        return;
    };
    for item in &r1.notes {
        assert!(item.jitter_timing_ticks.abs() <= 8.0);
        assert!(item.jitter_velocity_ratio.abs() <= 0.15);
        assert!(item.jitter_gate_factor.abs() <= 0.2);
    }
}

#[test]
fn blend_invert_and_diff_templates() {
    let grid = sample_grid();
    let cfg = ExtractConfig {
        grid,
        velocity_baseline: VelocityBaselineMode::Fixed(100.0),
        ..ExtractConfig::default()
    };
    let a = extract_groove_template("a", &[make_note(1, 36, 140, 150, 120)], &cfg).ok();
    let b = extract_groove_template("b", &[make_note(2, 36, 100, 90, 80)], &cfg).ok();
    assert!(a.is_some() && b.is_some());
    let (Some(a), Some(b)) = (a, b) else {
        return;
    };

    let blended = blend_groove_templates(
        "ab",
        &[
            TemplateBlendInput {
                template: a.clone(),
                weight: 1.0,
            },
            TemplateBlendInput {
                template: b.clone(),
                weight: 1.0,
            },
        ],
    )
    .ok();
    assert!(blended.is_some());
    let Some(blended) = blended else {
        return;
    };
    let s1 = blended.step_or_neutral(1);
    assert!((s1.timing_offset_ticks - 0.0).abs() < 1e-9);
    assert!((s1.velocity_ratio - 1.0).abs() < 1e-9);
    assert!((s1.gate_factor - 1.0).abs() < 1e-9);

    let inv = invert_groove_template("a_inv", &a).ok();
    assert!(inv.is_some());
    let Some(inv) = inv else {
        return;
    };
    assert!((inv.step_or_neutral(1).timing_offset_ticks + 20.0).abs() < 1e-9);

    let diff = compute_groove_diff(&a, &b).ok();
    assert!(diff.is_some());
    let Some(diff) = diff else {
        return;
    };
    assert_eq!(diff.compared_steps, 1);
    assert!(diff.max_timing_offset_ratio > 0.3);
}

#[test]
fn error_messages_are_chinese_and_reject_invalid_inputs() {
    let bad_grid = GridSpec {
        ppq: 0,
        grid_step_ticks: 120,
        cycle_steps: 4,
    };
    let cfg = ExtractConfig {
        grid: bad_grid,
        ..ExtractConfig::default()
    };
    let err = extract_groove_template("bad", &[make_note(1, 36, 0, 120, 100)], &cfg)
        .err()
        .map(|e| e.to_string());
    assert!(err.is_some());
    let Some(msg) = err else {
        return;
    };
    assert!(msg.contains("网格规格无效"));

    let bad_mix = GrooveApplyConfig {
        mix: GrooveStrengthMix {
            timing_strength: 1.5,
            ..GrooveStrengthMix::default()
        },
        ..GrooveApplyConfig::default()
    };
    assert!(bad_mix.validate().is_err());

    let bad_note = make_note(9, 128, 0, 120, 100);
    assert!(bad_note.validate().is_err());
}

#[test]
fn variance_scaled_jitter_and_duration_clamping() {
    let ref_notes = vec![
        make_note(1, 36, 0, 120, 100),
        make_note(2, 36, 496, 120, 100),
    ];
    let extract_cfg = ExtractConfig {
        grid: sample_grid(),
        velocity_baseline: VelocityBaselineMode::Fixed(100.0),
        ..ExtractConfig::default()
    };
    let tpl = extract_groove_template("var_tpl", &ref_notes, &extract_cfg).ok();
    assert!(tpl.is_some());
    let Some(tpl) = tpl else {
        return;
    };
    assert!(tpl.step_or_neutral(0).timing_std_dev_ticks > 0.0);

    let target = vec![make_note(1, 36, 0, 120, 100)];
    let apply_cfg = GrooveApplyConfig {
        jitter: JitterConfig {
            seed: 7,
            timing_jitter_ticks: 2.0,
            velocity_jitter_ratio: 0.05,
            gate_jitter_factor: 0.05,
            scale_by_step_variance: true,
            variance_blend: 0.5,
            distribution: JitterDistribution::Uniform,
        },
        min_velocity: 40,
        max_velocity: 110,
        min_duration_ticks: 60,
        max_duration_ticks: Some(130),
        ..GrooveApplyConfig::default()
    };
    let report = apply_groove_template(&target, &tpl, &apply_cfg).ok();
    assert!(report.is_some());
    let Some(report) = report else {
        return;
    };
    let out = report.notes[0].note;
    assert!((40..=110).contains(&out.velocity));
    assert!((60..=130).contains(&out.duration_ticks));
}
