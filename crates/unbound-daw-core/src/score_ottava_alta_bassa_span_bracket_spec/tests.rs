use super::{
    NoteAnchor, OttavaContinuationMode, OttavaHookDirection, OttavaKind, OttavaLabelStyle,
    OttavaLineStyle, OttavaPlacement, OttavaSpanRegistry, OttavaSpanSpec, SystemGeometry,
    detect_span_conflicts, estimate_label_width_sp, format_ottava_label, layout_ottava_spans,
    minimal_lead_sheet_config, orchestral_score_config, resolve_effective_placement,
    resolve_note_pitch_offset, studio_piano_config, verify_layout_fingerprint,
};

fn sample_system(
    system_index: u16,
    staff_index: u16,
    tick_start: u64,
    tick_end: u64,
    x_left: f64,
    x_right: f64,
) -> SystemGeometry {
    SystemGeometry {
        system_index,
        staff_index,
        x_left_sp: x_left,
        x_right_sp: x_right,
        staff_top_y_sp: 10.0,
        staff_bottom_y_sp: 14.0,
        tick_start,
        tick_end,
    }
}

fn sample_note(
    note_id: u64,
    staff_index: u16,
    voice_index: u8,
    tick_start: u64,
    tick_end: u64,
    sounding_midi: u8,
    written_step: i16,
    system_index: u16,
    x_start: f64,
    x_end: f64,
) -> NoteAnchor {
    NoteAnchor {
        note_id,
        staff_index,
        voice_index,
        tick_start,
        tick_end,
        sounding_midi,
        written_step,
        top_extent_sp: 9.0,
        bottom_extent_sp: 15.0,
        system_index,
        x_start_sp: x_start,
        x_end_sp: x_end,
    }
}

fn sample_span(
    span_id: u64,
    staff_index: u16,
    kind: OttavaKind,
    tick_start: u64,
    tick_end: u64,
) -> OttavaSpanSpec {
    OttavaSpanSpec {
        span_id,
        staff_index,
        voice_filter: None,
        kind,
        placement: OttavaPlacement::AutoByKind,
        label_style: OttavaLabelStyle::Standard,
        line_style: OttavaLineStyle::Dashed,
        tick_start,
        tick_end,
        show_end_hook: true,
        show_loco_after: false,
        priority: 10,
    }
}

#[test]
fn kind_offsets_and_labels_are_consistent() {
    assert_eq!(OttavaKind::OttavaAlta.semitone_offset(), 12);
    assert_eq!(OttavaKind::OttavaAlta.diatonic_step_offset(), 7);
    assert_eq!(OttavaKind::OttavaAlta.octave_count(), 1);
    assert!(OttavaKind::OttavaAlta.is_alta());
    assert!(!OttavaKind::OttavaAlta.is_bassa());

    assert_eq!(OttavaKind::OttavaBassa.semitone_offset(), -12);
    assert_eq!(OttavaKind::OttavaBassa.diatonic_step_offset(), -7);
    assert!(OttavaKind::OttavaBassa.is_bassa());

    assert_eq!(OttavaKind::QuindicesimaAlta.semitone_offset(), 24);
    assert_eq!(OttavaKind::QuindicesimaAlta.diatonic_step_offset(), 14);
    assert_eq!(OttavaKind::QuindicesimaAlta.octave_count(), 2);

    assert_eq!(OttavaKind::QuindicesimaBassa.semitone_offset(), -24);
    assert_eq!(OttavaKind::QuindicesimaBassa.diatonic_step_offset(), -14);

    assert_eq!(OttavaKind::VentiduesimaAlta.semitone_offset(), 36);
    assert_eq!(OttavaKind::VentiduesimaBassa.semitone_offset(), -36);
    assert_eq!(OttavaKind::VentiduesimaAlta.octave_count(), 3);

    assert!(OttavaKind::Loco.is_canceling());
    assert_eq!(OttavaKind::Loco.semitone_offset(), 0);
    assert_eq!(OttavaKind::Loco.label_standard(), "loco");

    assert_eq!(
        resolve_effective_placement(OttavaKind::OttavaAlta, OttavaPlacement::AutoByKind),
        OttavaPlacement::AboveStaff
    );
    assert_eq!(
        resolve_effective_placement(OttavaKind::OttavaBassa, OttavaPlacement::AutoByKind),
        OttavaPlacement::BelowStaff
    );
}

#[test]
fn presets_validate_and_labels_format() {
    assert!(studio_piano_config().validate().is_ok());
    assert!(orchestral_score_config().validate().is_ok());
    assert!(minimal_lead_sheet_config().validate().is_ok());

    let mut bad = studio_piano_config();
    bad.vertical_stack_gap_sp = 0.0;
    let err = bad.validate().err();
    assert!(err.is_some());
    if let Some(e) = err {
        assert!(e.message_zh().contains("有限正数"));
    }

    assert_eq!(
        format_ottava_label(
            OttavaKind::OttavaAlta,
            OttavaLabelStyle::Standard,
            false,
            OttavaContinuationMode::ShowParenReminder
        ),
        "8va"
    );
    assert_eq!(
        format_ottava_label(
            OttavaKind::OttavaAlta,
            OttavaLabelStyle::Standard,
            true,
            OttavaContinuationMode::ShowParenReminder
        ),
        "(8va)"
    );
    assert_eq!(
        format_ottava_label(
            OttavaKind::OttavaBassa,
            OttavaLabelStyle::ItalianStrict,
            false,
            OttavaContinuationMode::ShowFullLabel
        ),
        "8va bassa"
    );
    assert_eq!(
        format_ottava_label(
            OttavaKind::QuindicesimaAlta,
            OttavaLabelStyle::NumericOnly,
            true,
            OttavaContinuationMode::LineOnly
        ),
        ""
    );
    assert!(estimate_label_width_sp("8va") > estimate_label_width_sp("8"));
    assert_eq!(estimate_label_width_sp(""), 0.0);
}

#[test]
fn pitch_offset_and_out_of_range_detection() {
    let note_high = sample_note(1, 0, 0, 480, 960, 96, 49, 0, 5.0, 6.0);
    let span_8va = sample_span(10, 0, OttavaKind::OttavaAlta, 0, 1920);
    let res = resolve_note_pitch_offset(&note_high, &[span_8va]);
    assert!(res.is_ok());
    if let Ok(r) = res {
        assert_eq!(r.written_midi, 84);
        assert_eq!(r.written_step, 42);
        assert_eq!(r.semitone_shift, 12);
        assert_eq!(r.diatonic_shift, 7);
        assert_eq!(r.active_span_id, Some(10));
        assert!(!r.out_of_midi_range);
    }

    let note_extreme = sample_note(2, 0, 0, 100, 300, 120, 60, 0, 2.0, 3.0);
    let span_15mb = sample_span(11, 0, OttavaKind::QuindicesimaBassa, 0, 1000);
    let res_oor = resolve_note_pitch_offset(&note_extreme, &[span_15mb]);
    assert!(res_oor.is_ok());
    if let Ok(r) = res_oor {
        assert_eq!(r.written_midi, 144);
        assert!(r.out_of_midi_range);
    }
}

#[test]
fn priority_and_voice_filter_select_winning_span() {
    let note_v1 = sample_note(1, 0, 1, 200, 400, 84, 42, 0, 3.0, 4.0);
    let mut sp_low = sample_span(1, 0, OttavaKind::OttavaAlta, 0, 1000);
    sp_low.priority = 5;
    let mut sp_high = sample_span(2, 0, OttavaKind::QuindicesimaAlta, 100, 900);
    sp_high.priority = 20;
    sp_high.voice_filter = Some(1);

    let res = resolve_note_pitch_offset(&note_v1, &[sp_low.clone(), sp_high.clone()]);
    assert!(res.is_ok());
    if let Ok(r) = res {
        assert_eq!(r.active_span_id, Some(2));
        assert_eq!(r.written_midi, 60);
    }

    let note_v2 = sample_note(2, 0, 2, 200, 400, 84, 42, 0, 3.0, 4.0);
    let res2 = resolve_note_pitch_offset(&note_v2, &[sp_low, sp_high]);
    assert!(res2.is_ok());
    if let Ok(r) = res2 {
        assert_eq!(r.active_span_id, Some(1));
        assert_eq!(r.written_midi, 72);
    }
}

#[test]
fn registry_and_conflict_detection() {
    let mut reg = OttavaSpanRegistry::new();
    let sp1 = sample_span(1, 0, OttavaKind::OttavaAlta, 0, 1000);
    let sp2 = sample_span(2, 0, OttavaKind::QuindicesimaAlta, 200, 800);
    let sp3 = sample_span(3, 0, OttavaKind::OttavaBassa, 0, 1000);
    assert!(reg.insert(sp1.clone()).is_ok());
    assert!(reg.insert(sp1).is_err());
    assert!(reg.insert(sp2).is_ok());
    assert!(reg.insert(sp3).is_ok());
    assert_eq!(reg.len(), 3);
    assert_eq!(reg.list_by_staff(0).len(), 3);

    let conflicts_piano = detect_span_conflicts(&reg.list_all(), &studio_piano_config());
    assert_eq!(conflicts_piano.len(), 1);
    assert!(conflicts_piano[0].reason_zh.contains("嵌套"));

    let conflicts_orch = detect_span_conflicts(&reg.list_all(), &orchestral_score_config());
    assert_eq!(conflicts_orch.len(), 0);

    assert!(reg.remove(2).is_ok());
    assert!(reg.remove(999).is_err());
    assert_eq!(reg.len(), 2);
}

#[test]
fn multi_system_layout_produces_continuation_and_loco() {
    let systems = vec![
        sample_system(0, 0, 0, 1920, 0.0, 20.0),
        sample_system(1, 0, 1920, 3840, 0.0, 20.0),
    ];
    let notes = vec![
        sample_note(1, 0, 0, 480, 960, 88, 44, 0, 4.0, 5.0),
        sample_note(2, 0, 0, 960, 1440, 91, 46, 0, 9.0, 10.0),
        sample_note(3, 0, 0, 2100, 2580, 93, 47, 1, 3.0, 4.0),
        sample_note(4, 0, 0, 2600, 3080, 96, 49, 1, 8.0, 9.0),
    ];
    let mut sp = sample_span(100, 0, OttavaKind::OttavaAlta, 480, 3080);
    sp.show_loco_after = true;

    let report = layout_ottava_spans(&[sp], &notes, &systems, &studio_piano_config());
    assert!(report.is_ok());
    if let Ok(rep) = report {
        assert_eq!(rep.segments.len(), 2);
        assert_eq!(rep.continuation_segment_count, 1);
        assert_eq!(rep.affected_note_count, 4);
        assert_eq!(rep.segments[0].label_text, "8va");
        assert!(!rep.segments[0].show_end_hook);
        assert_eq!(rep.segments[0].hook_direction, OttavaHookDirection::None);
        assert_eq!(rep.segments[1].label_text, "(8va)");
        assert!(rep.segments[1].is_continuation);
        assert!(rep.segments[1].show_end_hook);
        assert_eq!(rep.segments[1].hook_direction, OttavaHookDirection::Down);
        assert_eq!(rep.loco_markers.len(), 1);
        assert_eq!(rep.loco_markers[0].text, "loco");
        assert!(verify_layout_fingerprint(&rep));
    }
}

#[test]
fn orchestral_config_rejects_single_note_span() {
    let systems = vec![sample_system(0, 0, 0, 1920, 0.0, 20.0)];
    let notes = vec![sample_note(1, 0, 0, 480, 960, 88, 44, 0, 4.0, 5.0)];
    let sp = sample_span(20, 0, OttavaKind::OttavaAlta, 0, 1000);
    let err = layout_ottava_spans(&[sp], &notes, &systems, &orchestral_score_config()).err();
    assert!(err.is_some());
    if let Some(e) = err {
        assert!(e.message_zh().contains("禁止单音符"));
    }
}

#[test]
fn vertical_stacking_separates_overlapping_same_side_spans() {
    let systems = vec![sample_system(0, 0, 0, 1920, 0.0, 20.0)];
    let notes = vec![
        sample_note(1, 0, 0, 200, 500, 84, 42, 0, 2.0, 3.0),
        sample_note(2, 0, 0, 600, 900, 96, 49, 0, 6.0, 7.0),
    ];
    let sp1 = sample_span(1, 0, OttavaKind::OttavaAlta, 0, 1200);
    let sp2 = sample_span(2, 0, OttavaKind::QuindicesimaAlta, 300, 1000);
    let cfg = studio_piano_config();
    let report = layout_ottava_spans(&[sp1, sp2], &notes, &systems, &cfg);
    assert!(report.is_ok());
    if let Ok(rep) = report {
        assert_eq!(rep.segments.len(), 2);
        let dy = (rep.segments[0].y_baseline_sp - rep.segments[1].y_baseline_sp).abs();
        assert!(dy >= cfg.vertical_stack_gap_sp - 1e-6);
        assert!(verify_layout_fingerprint(&rep));
    }
}

#[test]
fn fingerprint_detects_tampering() {
    let systems = vec![sample_system(0, 0, 0, 1920, 0.0, 20.0)];
    let notes = vec![sample_note(1, 0, 0, 100, 400, 40, 20, 0, 2.0, 3.0)];
    let sp = sample_span(7, 0, OttavaKind::OttavaBassa, 0, 960);
    let report = layout_ottava_spans(&[sp], &notes, &systems, &studio_piano_config());
    assert!(report.is_ok());
    if let Ok(mut rep) = report {
        assert!(verify_layout_fingerprint(&rep));
        rep.segments[0].y_baseline_sp += 1.0;
        assert!(!verify_layout_fingerprint(&rep));
    }
}
