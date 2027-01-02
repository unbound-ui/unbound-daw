use super::{
    ClusterDetectionSpec, DurationProtectPolicy, SpreadCurveMode, StrokePolarity, StrumAnchorMode,
    StrumDiagnosticKind, StrumDirection, StrumEngineConfig, StrumNoteInput, StrumPresetKind,
    StrumSpecError, StrumSpreadSpec, VelocityRampMode, VelocityRampSpec, apply_strum_spec,
    default_cluster_tolerance_ticks, default_min_duration_ticks, detect_chord_clusters,
    evaluate_spread_curve, evaluate_velocity_for_string, reference_ppq, resolve_stroke_polarity,
};

fn make_note(
    note_id: u64,
    pitch: u8,
    start_tick: u64,
    duration_ticks: u64,
    velocity: u8,
    channel: u8,
) -> StrumNoteInput {
    StrumNoteInput {
        note_id,
        pitch,
        start_tick,
        duration_ticks,
        velocity,
        channel,
    }
}

fn find_note<'a>(
    notes: &'a [super::StrummedNote],
    note_id: u64,
) -> Option<&'a super::StrummedNote> {
    notes.iter().find(|n| n.note_id == note_id)
}

#[test]
fn reference_defaults_match_ppq_960_contract() {
    assert_eq!(reference_ppq(), 960);
    assert_eq!(default_cluster_tolerance_ticks(), 30);
    assert_eq!(default_min_duration_ticks(), 15);
}

#[test]
fn detects_chord_clusters_with_tolerance_and_keeps_solo_notes_untouched() {
    let notes = vec![
        make_note(1, 60, 960, 480, 100, 0),
        make_note(2, 64, 972, 480, 100, 0),
        make_note(3, 67, 985, 480, 100, 0),
        make_note(4, 72, 1920, 480, 95, 0),
        make_note(5, 55, 2880, 480, 90, 0),
        make_note(6, 59, 2890, 480, 90, 0),
    ];
    let spec = ClusterDetectionSpec {
        tolerance_ticks: 30,
        min_cluster_size: 2,
        group_by_channel: true,
    };
    let clusters = match detect_chord_clusters(&notes, &spec) {
        Ok(list) => list,
        Err(err) => {
            assert!(false, "和弦聚类失败：{}", err);
            return;
        }
    };
    assert_eq!(clusters.len(), 2);
    assert_eq!(clusters[0].len(), 3);
    assert_eq!(clusters[1].len(), 2);

    let cfg = StrumEngineConfig::from_preset(StrumPresetKind::AcousticGuitarDown);
    let report = match apply_strum_spec(&notes, &cfg) {
        Ok(rep) => rep,
        Err(err) => {
            assert!(false, "扫弦应用失败：{}", err);
            return;
        }
    };
    assert_eq!(report.clusters.len(), 2);
    assert_eq!(report.untouched_solo_count, 1);
    let Some(solo) = find_note(&report.notes, 4) else {
        assert!(false, "未找到独立单音 4");
        return;
    };
    assert_eq!(solo.start_tick, 1920);
    assert_eq!(solo.duration_ticks, 480);
    assert_eq!(solo.velocity, 95);
    assert_eq!(solo.cluster_index, None);
}

#[test]
fn channel_grouping_separates_or_merges_clusters_deterministically() {
    let notes = vec![
        make_note(10, 60, 480, 480, 100, 0),
        make_note(11, 64, 485, 480, 100, 1),
    ];
    let separated = ClusterDetectionSpec {
        tolerance_ticks: 20,
        min_cluster_size: 2,
        group_by_channel: true,
    };
    let merged = ClusterDetectionSpec {
        tolerance_ticks: 20,
        min_cluster_size: 2,
        group_by_channel: false,
    };
    let sep_res = detect_chord_clusters(&notes, &separated);
    let mrg_res = detect_chord_clusters(&notes, &merged);
    assert_eq!(sep_res.map(|v| v.len()), Ok(0));
    assert_eq!(mrg_res.map(|v| v.len()), Ok(1));
}

#[test]
fn direction_rules_cover_down_up_alternate_beat_and_pattern() {
    assert_eq!(
        resolve_stroke_polarity(&StrumDirection::Down, 3, 960),
        Ok(StrokePolarity::Down)
    );
    assert_eq!(
        resolve_stroke_polarity(&StrumDirection::Up, 0, 0),
        Ok(StrokePolarity::Up)
    );
    assert_eq!(
        resolve_stroke_polarity(&StrumDirection::AlternateDownFirst, 0, 0),
        Ok(StrokePolarity::Down)
    );
    assert_eq!(
        resolve_stroke_polarity(&StrumDirection::AlternateDownFirst, 1, 960),
        Ok(StrokePolarity::Up)
    );
    assert_eq!(
        resolve_stroke_polarity(&StrumDirection::AlternateUpFirst, 0, 0),
        Ok(StrokePolarity::Up)
    );
    assert_eq!(
        resolve_stroke_polarity(&StrumDirection::AlternateUpFirst, 1, 960),
        Ok(StrokePolarity::Down)
    );

    let beat_dir = StrumDirection::BeatAlternate {
        beats_per_bar: 4,
        subdivision_ticks: 480,
    };
    assert_eq!(
        resolve_stroke_polarity(&beat_dir, 0, 0),
        Ok(StrokePolarity::Down)
    );
    assert_eq!(
        resolve_stroke_polarity(&beat_dir, 1, 480),
        Ok(StrokePolarity::Up)
    );
    assert_eq!(
        resolve_stroke_polarity(&beat_dir, 2, 960),
        Ok(StrokePolarity::Down)
    );

    let pattern = StrumDirection::Pattern(vec![
        StrokePolarity::Down,
        StrokePolarity::Down,
        StrokePolarity::Up,
    ]);
    assert_eq!(
        resolve_stroke_polarity(&pattern, 0, 0),
        Ok(StrokePolarity::Down)
    );
    assert_eq!(
        resolve_stroke_polarity(&pattern, 1, 480),
        Ok(StrokePolarity::Down)
    );
    assert_eq!(
        resolve_stroke_polarity(&pattern, 2, 960),
        Ok(StrokePolarity::Up)
    );
    assert_eq!(
        resolve_stroke_polarity(&pattern, 3, 1440),
        Ok(StrokePolarity::Down)
    );
}

#[test]
fn down_and_up_strum_order_pitches_oppositely() {
    let chord = vec![
        make_note(1, 67, 960, 480, 100, 0),
        make_note(2, 60, 960, 480, 100, 0),
        make_note(3, 64, 960, 480, 100, 0),
    ];

    let mut down_cfg = StrumEngineConfig::from_preset(StrumPresetKind::AcousticGuitarDown);
    down_cfg.spread.curve_mode = SpreadCurveMode::Linear;
    down_cfg.spread.total_spread_ticks = 100;

    let down_rep = match apply_strum_spec(&chord, &down_cfg) {
        Ok(rep) => rep,
        Err(err) => {
            assert!(false, "下扫失败：{}", err);
            return;
        }
    };
    assert_eq!(down_rep.clusters[0].note_ids_in_stroke_order, vec![2, 3, 1]);
    let Some(low_d) = find_note(&down_rep.notes, 2) else {
        assert!(false, "缺少低音 2");
        return;
    };
    let Some(mid_d) = find_note(&down_rep.notes, 3) else {
        assert!(false, "缺少中音 3");
        return;
    };
    let Some(high_d) = find_note(&down_rep.notes, 1) else {
        assert!(false, "缺少高音 1");
        return;
    };
    assert_eq!(low_d.start_tick, 960);
    assert_eq!(mid_d.start_tick, 1010);
    assert_eq!(high_d.start_tick, 1060);

    let mut up_cfg = down_cfg;
    up_cfg.direction = StrumDirection::Up;
    let up_rep = match apply_strum_spec(&chord, &up_cfg) {
        Ok(rep) => rep,
        Err(err) => {
            assert!(false, "上扫失败：{}", err);
            return;
        }
    };
    assert_eq!(up_rep.clusters[0].note_ids_in_stroke_order, vec![1, 3, 2]);
    let Some(high_u) = find_note(&up_rep.notes, 1) else {
        assert!(false, "缺少高音 1");
        return;
    };
    let Some(low_u) = find_note(&up_rep.notes, 2) else {
        assert!(false, "缺少低音 2");
        return;
    };
    assert_eq!(high_u.start_tick, 960);
    assert_eq!(low_u.start_tick, 1060);
}

#[test]
fn tension_curves_are_monotonic_and_distinguish_accel_vs_decel() {
    let modes = [
        SpreadCurveMode::Linear,
        SpreadCurveMode::TensionPower,
        SpreadCurveMode::SCurve,
        SpreadCurveMode::HarpGlissando,
    ];
    for mode in modes {
        for tension in [-0.75, 0.0, 0.75] {
            let mut prev = -1.0_f64;
            for step in 0..=10 {
                let u = step as f64 / 10.0;
                let val = match evaluate_spread_curve(mode, u, tension) {
                    Ok(v) => v,
                    Err(err) => {
                        assert!(false, "曲线求值失败：{}", err);
                        return;
                    }
                };
                assert!(val >= prev, "曲线应单调非递减");
                prev = val;
            }
            assert_eq!(evaluate_spread_curve(mode, 0.0, tension), Ok(0.0));
            assert_eq!(evaluate_spread_curve(mode, 1.0, tension), Ok(1.0));
        }
    }

    let linear_mid = evaluate_spread_curve(SpreadCurveMode::Linear, 0.5, 0.0);
    let accel_mid = evaluate_spread_curve(SpreadCurveMode::TensionPower, 0.5, 0.8);
    let decel_mid = evaluate_spread_curve(SpreadCurveMode::TensionPower, 0.5, -0.8);
    if let (Ok(lin), Ok(acc), Ok(dec)) = (linear_mid, accel_mid, decel_mid) {
        assert!((lin - 0.5).abs() < 1e-9);
        assert!(acc < lin);
        assert!(dec > lin);
    } else {
        assert!(false, "中点张力比较失败");
    }
}

#[test]
fn last_note_on_beat_and_centered_anchors_shift_with_zero_clamp_diagnostic() {
    let chord = vec![
        make_note(1, 48, 960, 480, 100, 0),
        make_note(2, 52, 960, 480, 100, 0),
        make_note(3, 55, 960, 480, 100, 0),
    ];

    let mut last_cfg = StrumEngineConfig::from_preset(StrumPresetKind::PreBeatLeadIn);
    last_cfg.spread.curve_mode = SpreadCurveMode::Linear;
    last_cfg.spread.total_spread_ticks = 120;
    let last_rep = match apply_strum_spec(&chord, &last_cfg) {
        Ok(rep) => rep,
        Err(err) => {
            assert!(false, "末音对齐失败：{}", err);
            return;
        }
    };
    let Some(n1) = find_note(&last_rep.notes, 1) else {
        assert!(false, "缺少音符 1");
        return;
    };
    let Some(n2) = find_note(&last_rep.notes, 2) else {
        assert!(false, "缺少音符 2");
        return;
    };
    let Some(n3) = find_note(&last_rep.notes, 3) else {
        assert!(false, "缺少音符 3");
        return;
    };
    assert_eq!(n1.start_tick, 840);
    assert_eq!(n2.start_tick, 900);
    assert_eq!(n3.start_tick, 960);
    assert_eq!(n1.start_tick + n1.duration_ticks, 1440);
    assert_eq!(n3.start_tick + n3.duration_ticks, 1440);

    let early_chord = vec![
        make_note(11, 48, 40, 480, 100, 0),
        make_note(12, 55, 40, 480, 100, 0),
    ];
    let clamp_rep = match apply_strum_spec(&early_chord, &last_cfg) {
        Ok(rep) => rep,
        Err(err) => {
            assert!(false, "零点钳位测试失败：{}", err);
            return;
        }
    };
    assert_eq!(clamp_rep.zero_tick_clamp_hits, 1);
    assert!(
        clamp_rep
            .diagnostics
            .iter()
            .any(|d| d.kind == StrumDiagnosticKind::ZeroTickClamped && d.note_id == 11)
    );
    let Some(clamped_note) = find_note(&clamp_rep.notes, 11) else {
        assert!(false, "缺少钳位音符 11");
        return;
    };
    assert_eq!(clamped_note.start_tick, 0);
    assert!(clamped_note.zero_tick_clamped);

    let mut centered_cfg = last_cfg;
    centered_cfg.spread.anchor_mode = StrumAnchorMode::CenteredOnBeat;
    let centered_rep = match apply_strum_spec(&chord, &centered_cfg) {
        Ok(rep) => rep,
        Err(err) => {
            assert!(false, "居中锚点测试失败：{}", err);
            return;
        }
    };
    let Some(c1) = find_note(&centered_rep.notes, 1) else {
        assert!(false, "缺少音符 1");
        return;
    };
    let Some(c2) = find_note(&centered_rep.notes, 2) else {
        assert!(false, "缺少音符 2");
        return;
    };
    let Some(c3) = find_note(&centered_rep.notes, 3) else {
        assert!(false, "缺少音符 3");
        return;
    };
    assert_eq!(c1.start_tick, 900);
    assert_eq!(c2.start_tick, 960);
    assert_eq!(c3.start_tick, 1020);
}

#[test]
fn velocity_ramp_supports_decay_crescendo_and_accent_ends_with_clamping() {
    let decay_spec = VelocityRampSpec {
        mode: VelocityRampMode::LinearSlope {
            start_scale: 1.0,
            end_scale: 0.6,
        },
        min_velocity: 20,
        max_velocity: 120,
    };
    let v0 = evaluate_velocity_for_string(100, 0, 5, &decay_spec);
    let v2 = evaluate_velocity_for_string(100, 2, 5, &decay_spec);
    let v4 = evaluate_velocity_for_string(100, 4, 5, &decay_spec);
    assert_eq!(v0, Ok(100));
    assert_eq!(v2, Ok(80));
    assert_eq!(v4, Ok(60));

    let accent_spec = VelocityRampSpec {
        mode: VelocityRampMode::AccentEnds {
            first_boost: 15,
            last_boost: 10,
            inner_scale: 0.8,
        },
        min_velocity: 1,
        max_velocity: 127,
    };
    assert_eq!(
        evaluate_velocity_for_string(120, 0, 4, &accent_spec),
        Ok(127)
    );
    assert_eq!(
        evaluate_velocity_for_string(100, 1, 4, &accent_spec),
        Ok(80)
    );
    assert_eq!(
        evaluate_velocity_for_string(100, 3, 4, &accent_spec),
        Ok(110)
    );
}

#[test]
fn end_preserve_protects_short_notes_from_truncation_and_trims_next_cluster_overlap() {
    let short_chord = vec![
        make_note(1, 60, 960, 60, 100, 0),
        make_note(2, 64, 960, 60, 100, 0),
        make_note(3, 67, 960, 60, 100, 0),
    ];
    let cfg = StrumEngineConfig {
        clustering: ClusterDetectionSpec::default(),
        direction: StrumDirection::Down,
        spread: StrumSpreadSpec {
            total_spread_ticks: 100,
            per_string_ticks: None,
            curve_mode: SpreadCurveMode::Linear,
            tension: 0.0,
            anchor_mode: StrumAnchorMode::FirstNoteOnBeat,
            clamp_negative_to_zero: true,
        },
        velocity_ramp: VelocityRampSpec {
            mode: VelocityRampMode::Flat,
            min_velocity: 1,
            max_velocity: 127,
        },
        duration_protect: DurationProtectPolicy::PreserveEndTick {
            min_duration_ticks: 20,
        },
    };
    let report = match apply_strum_spec(&short_chord, &cfg) {
        Ok(rep) => rep,
        Err(err) => {
            assert!(false, "防截断保护失败：{}", err);
            return;
        }
    };
    let Some(n1) = find_note(&report.notes, 1) else {
        assert!(false, "缺少音符 1");
        return;
    };
    let Some(n2) = find_note(&report.notes, 2) else {
        assert!(false, "缺少音符 2");
        return;
    };
    let Some(n3) = find_note(&report.notes, 3) else {
        assert!(false, "缺少音符 3");
        return;
    };
    assert_eq!(n1.duration_ticks, 60);
    assert!(!n1.end_preserve_floored);
    assert_eq!(n2.duration_ticks, 20);
    assert!(n2.end_preserve_floored);
    assert_eq!(n3.duration_ticks, 20);
    assert!(n3.end_preserve_floored);
    assert_eq!(report.end_preserve_floor_hits, 2);

    let two_chords = vec![
        make_note(21, 60, 0, 1200, 100, 0),
        make_note(22, 64, 0, 1200, 100, 0),
        make_note(23, 62, 960, 480, 100, 0),
        make_note(24, 65, 960, 480, 100, 0),
    ];
    let mut clamp_cfg = cfg;
    clamp_cfg.spread.total_spread_ticks = 40;
    clamp_cfg.duration_protect = DurationProtectPolicy::ClampToNextCluster {
        min_duration_ticks: 30,
        gap_ticks: 10,
    };
    let trim_rep = match apply_strum_spec(&two_chords, &clamp_cfg) {
        Ok(rep) => rep,
        Err(err) => {
            assert!(false, "下一簇防重叠裁剪失败：{}", err);
            return;
        }
    };
    assert_eq!(trim_rep.overlap_trim_hits, 2);
    let Some(trimmed) = find_note(&trim_rep.notes, 21) else {
        assert!(false, "缺少裁剪音符 21");
        return;
    };
    assert_eq!(trimmed.start_tick + trimmed.duration_ticks, 950);
}

#[test]
fn harp_preset_uses_per_string_ticks_and_validates_all_presets() {
    let presets = [
        StrumPresetKind::AcousticGuitarDown,
        StrumPresetKind::AcousticGuitarAlternate,
        StrumPresetKind::ElectricArpTight,
        StrumPresetKind::ConcertHarpGlissando,
        StrumPresetKind::PreBeatLeadIn,
    ];
    for preset in presets {
        let cfg = StrumEngineConfig::from_preset(preset);
        assert_eq!(cfg.validate(), Ok(()));
    }

    let harp_notes = vec![
        make_note(1, 48, 0, 960, 80, 0),
        make_note(2, 55, 0, 960, 80, 0),
        make_note(3, 60, 0, 960, 80, 0),
        make_note(4, 64, 0, 960, 80, 0),
        make_note(5, 67, 0, 960, 80, 0),
    ];
    let harp_cfg = StrumEngineConfig::from_preset(StrumPresetKind::ConcertHarpGlissando);
    let report = match apply_strum_spec(&harp_notes, &harp_cfg) {
        Ok(rep) => rep,
        Err(err) => {
            assert!(false, "竖琴扫弦预设失败：{}", err);
            return;
        }
    };
    assert_eq!(report.clusters[0].effective_spread_ticks, 180);
    let Some(first) = find_note(&report.notes, 1) else {
        assert!(false, "缺少竖琴首音");
        return;
    };
    let Some(last) = find_note(&report.notes, 5) else {
        assert!(false, "缺少竖琴末音");
        return;
    };
    assert_eq!(first.start_tick, 0);
    assert_eq!(last.start_tick, 180);
    assert!(last.velocity > first.velocity);
}

#[test]
fn validation_errors_emit_chinese_diagnostics() {
    let dup = vec![
        make_note(1, 60, 0, 240, 90, 0),
        make_note(1, 64, 0, 240, 90, 0),
    ];
    let cfg = StrumEngineConfig::from_preset(StrumPresetKind::AcousticGuitarDown);
    let err = apply_strum_spec(&dup, &cfg);
    assert_eq!(err, Err(StrumSpecError::DuplicateNoteId { note_id: 1 }));
    if let Err(e) = err {
        assert!(e.to_string().contains("重复的音符标识"));
    }

    let bad_tension = evaluate_spread_curve(SpreadCurveMode::TensionPower, 0.5, 1.5);
    assert_eq!(
        bad_tension,
        Err(StrumSpecError::InvalidTension { tension: 1.5 })
    );
    if let Err(e) = bad_tension {
        assert!(e.to_string().contains("张力参数"));
    }

    let empty_pat = resolve_stroke_polarity(&StrumDirection::Pattern(Vec::new()), 0, 0);
    assert_eq!(empty_pat, Err(StrumSpecError::EmptyDirectionPattern));
    if let Err(e) = empty_pat {
        assert!(e.to_string().contains("扫弦方向序列不能为空"));
    }
}
