use std::collections::{BTreeMap, BTreeSet};

use super::{
    AnchorTargetKind, BreathMark, BreathMarkStyle, CaesuraMark, CaesuraStyle, FermataMark,
    FermataPlacement, FermataStyle, HoldAnchor, HoldSpecError, LayoutRectSp, ScoreEventSpan,
    ScoreTimingContext, StaffGeometryConfig, align_caesura_marks, build_hold_playback_plan,
    compute_breath_mark_trim, resolve_fermata_layout,
};

fn default_staves() -> BTreeSet<u16> {
    let mut set = BTreeSet::new();
    set.insert(0);
    set.insert(1);
    set.insert(2);
    set
}

#[test]
fn fermata_styles_have_ordered_multipliers_and_chinese_names() {
    assert!(
        FermataStyle::ShortTriangular.default_multiplier()
            < FermataStyle::Normal.default_multiplier()
    );
    assert!(
        FermataStyle::Normal.default_multiplier()
            < FermataStyle::LongRectangular.default_multiplier()
    );
    assert!(
        FermataStyle::LongRectangular.default_multiplier()
            < FermataStyle::VeryLong.default_multiplier()
    );
    assert!(FermataStyle::Normal.display_name().contains("延长记号"));
    assert!(
        FermataStyle::ShortTriangular
            .display_name()
            .contains("短三角")
    );
    assert!(
        FermataStyle::LongRectangular
            .display_name()
            .contains("长方形")
    );
    assert!(FermataStyle::VeryLong.display_name().contains("极长"));
}

#[test]
fn fermata_layout_stays_outside_staff_and_avoids_obstacles() -> Result<(), HoldSpecError> {
    let geometry = StaffGeometryConfig::default();
    let mark_above = FermataMark {
        id: 1,
        staff_id: 0,
        tick: 960,
        style: FermataStyle::Normal,
        placement: FermataPlacement::Above,
        anchor: HoldAnchor::Note {
            event_id: 10,
            center_x_sp: 5.0,
            note_bottom_sp: 1.0,
            note_top_sp: 5.5,
            stem_tip_sp: Some(7.0),
        },
        override_multiplier: None,
        extra_hold_ms: 0.0,
    };
    let obstacle = LayoutRectSp {
        left_sp: 4.0,
        right_sp: 6.0,
        bottom_sp: 7.2,
        top_sp: 8.6,
    };
    let laid_above = resolve_fermata_layout(&mark_above, &geometry, &[obstacle])?;
    assert!(laid_above.rect_sp.bottom_sp >= geometry.staff_top_sp);
    assert!(!laid_above.rect_sp.intersects(obstacle, 1e-6));
    assert!(laid_above.collision_shifts > 0);
    assert_eq!(laid_above.anchor_kind, AnchorTargetKind::Note);

    let mark_below = FermataMark {
        id: 2,
        staff_id: 0,
        tick: 1920,
        style: FermataStyle::LongRectangular,
        placement: FermataPlacement::Below,
        anchor: HoldAnchor::Rest {
            event_id: 11,
            center_x_sp: 10.0,
            rest_bottom_sp: -0.5,
            rest_top_sp: 3.0,
        },
        override_multiplier: Some(2.5),
        extra_hold_ms: 100.0,
    };
    let laid_below = resolve_fermata_layout(&mark_below, &geometry, &[])?;
    assert!(laid_below.rect_sp.top_sp <= geometry.staff_bottom_sp);
    assert_eq!(laid_below.anchor_kind, AnchorTargetKind::Rest);
    assert!((laid_below.effective_multiplier - 2.5).abs() < 1e-9);
    Ok(())
}

#[test]
fn fermata_barline_anchor_produces_barline_pause() -> Result<(), HoldSpecError> {
    let geometry = StaffGeometryConfig::default();
    let mark = FermataMark {
        id: 3,
        staff_id: 0,
        tick: 3840,
        style: FermataStyle::VeryLong,
        placement: FermataPlacement::Above,
        anchor: HoldAnchor::Barline {
            bar_index: 1,
            center_x_sp: 18.0,
            is_double_bar: true,
        },
        override_multiplier: None,
        extra_hold_ms: 180.0,
    };
    let laid = resolve_fermata_layout(&mark, &geometry, &[])?;
    assert_eq!(laid.anchor_kind, AnchorTargetKind::Barline);
    assert!((laid.barline_pause_ms - 900.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn caesura_aligns_ensemble_pause_across_all_staves() -> Result<(), HoldSpecError> {
    let staves = default_staves();
    let geometry = StaffGeometryConfig::default();
    let marks = vec![
        CaesuraMark {
            id: 100,
            bar_index: 2,
            tick: 7680,
            style: CaesuraStyle::ShortSlash,
            pause_duration_ms: Some(400.0),
            anchor_x_sp: 24.0,
            align_all_staves: true,
            target_staff_ids: BTreeSet::new(),
        },
        CaesuraMark {
            id: 101,
            bar_index: 2,
            tick: 7680,
            style: CaesuraStyle::ThickDoubleSlash,
            pause_duration_ms: Some(1200.0),
            anchor_x_sp: 24.5,
            align_all_staves: true,
            target_staff_ids: BTreeSet::new(),
        },
    ];
    let aligned = align_caesura_marks(&marks, &staves, &geometry)?;
    assert_eq!(aligned.len(), 1);
    let item = &aligned[0];
    assert_eq!(item.affected_staff_ids, staves);
    assert!((item.aligned_pause_ms - 1200.0).abs() < 1e-9);
    assert_eq!(item.style, CaesuraStyle::ThickDoubleSlash);
    assert_eq!(item.source_mark_ids, vec![100, 101]);
    assert_eq!(item.staff_rects_sp.len(), 3);
    Ok(())
}

#[test]
fn breath_mark_trims_preceding_note_and_respects_floor() -> Result<(), HoldSpecError> {
    let timing = ScoreTimingContext::new(960, 120.0, default_staves())?;
    let geometry = StaffGeometryConfig::default();
    let mark = BreathMark {
        id: 200,
        staff_id: 0,
        voice_id: 0,
        tick: 960,
        preceding_note_id: 10,
        style: BreathMarkStyle::Comma,
        shorten_percent: Some(25.0),
        min_remaining_ticks: 120,
        anchor_x_sp: 8.0,
    };
    let trim = compute_breath_mark_trim(&mark, 960, &timing, &geometry)?;
    assert_eq!(trim.gap_ticks, 240);
    assert_eq!(trim.trimmed_duration_ticks, 720);
    assert_eq!(trim.trimmed_duration_ticks + trim.gap_ticks, 960);
    assert!((trim.applied_percent - 25.0).abs() < 1e-9);
    assert!((trim.gap_ms - 125.0).abs() < 1e-9);

    let short_trim = compute_breath_mark_trim(&mark, 150, &timing, &geometry)?;
    assert_eq!(short_trim.trimmed_duration_ticks, 120);
    assert_eq!(short_trim.gap_ticks, 30);
    Ok(())
}

#[test]
fn build_plan_combines_fermata_caesura_and_breath_mark() -> Result<(), HoldSpecError> {
    let timing = ScoreTimingContext::new(960, 120.0, default_staves())?;
    let geometry = StaffGeometryConfig::default();
    let events = vec![
        ScoreEventSpan {
            event_id: 1,
            staff_id: 0,
            voice_id: 0,
            start_tick: 0,
            duration_ticks: 960,
            is_rest: false,
        },
        ScoreEventSpan {
            event_id: 2,
            staff_id: 0,
            voice_id: 0,
            start_tick: 960,
            duration_ticks: 960,
            is_rest: false,
        },
        ScoreEventSpan {
            event_id: 3,
            staff_id: 1,
            voice_id: 0,
            start_tick: 1920,
            duration_ticks: 960,
            is_rest: false,
        },
    ];
    let fermatas = vec![FermataMark {
        id: 10,
        staff_id: 0,
        tick: 960,
        style: FermataStyle::Normal,
        placement: FermataPlacement::Above,
        anchor: HoldAnchor::Note {
            event_id: 2,
            center_x_sp: 6.0,
            note_bottom_sp: 1.0,
            note_top_sp: 3.5,
            stem_tip_sp: Some(5.0),
        },
        override_multiplier: None,
        extra_hold_ms: 0.0,
    }];
    let caesuras = vec![CaesuraMark {
        id: 20,
        bar_index: 0,
        tick: 1920,
        style: CaesuraStyle::StandardDoubleSlash,
        pause_duration_ms: Some(500.0),
        anchor_x_sp: 10.0,
        align_all_staves: true,
        target_staff_ids: BTreeSet::new(),
    }];
    let breaths = vec![BreathMark {
        id: 30,
        staff_id: 0,
        voice_id: 0,
        tick: 960,
        preceding_note_id: 1,
        style: BreathMarkStyle::Comma,
        shorten_percent: Some(20.0),
        min_remaining_ticks: 60,
        anchor_x_sp: 4.0,
    }];
    let plan = build_hold_playback_plan(
        &timing,
        &geometry,
        &events,
        &fermatas,
        &caesuras,
        &breaths,
        &BTreeMap::new(),
    )?;

    assert_eq!(plan.fermata_layouts.len(), 1);
    assert_eq!(plan.caesura_alignments.len(), 1);
    assert_eq!(plan.breath_trims.len(), 1);
    assert_eq!(plan.playback_events.len(), 3);
    assert!((plan.playback_events[0].trimmed_duration_ticks as f64 - 768.0).abs() < 1e-9);
    assert!((plan.playback_events[1].playback_duration_ms - 875.0).abs() < 1e-9);
    assert!((plan.playback_events[2].caesura_pause_before_ms - 500.0).abs() < 1e-9);
    assert!(plan.total_stretched_duration_ms > plan.total_original_duration_ms);
    assert!(plan.total_added_hold_ms > 0.0);
    Ok(())
}

#[test]
fn invalid_inputs_return_simplified_chinese_errors() {
    let timing = ScoreTimingContext::new(0, 120.0, default_staves());
    assert!(matches!(timing, Err(HoldSpecError::InvalidTiming { .. })));
    if let Err(err) = timing {
        assert!(err.to_string().contains("时间基准无效"));
    }

    let ok_timing = ScoreTimingContext::new(960, 120.0, default_staves());
    assert!(ok_timing.is_ok());
    if let Ok(t) = ok_timing {
        let geometry = StaffGeometryConfig::default();
        let bad_breath = BreathMark {
            id: 99,
            staff_id: 0,
            voice_id: 0,
            tick: 960,
            preceding_note_id: 1,
            style: BreathMarkStyle::Comma,
            shorten_percent: Some(75.0),
            min_remaining_ticks: 30,
            anchor_x_sp: 2.0,
        };
        let err = compute_breath_mark_trim(&bad_breath, 960, &t, &geometry);
        assert!(matches!(
            err,
            Err(HoldSpecError::InvalidShortenPercent { .. })
        ));
        if let Err(e) = err {
            assert!(e.to_string().contains("缩短百分比无效"));
        }
    }
}
