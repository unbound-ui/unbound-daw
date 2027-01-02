use super::*;

fn sample_six_string_em_chord(
    chord_id: u64,
    start_tick: u64,
    duration_ticks: u64,
    vel: u8,
) -> StrumChordEvent {
    let pitches = [40_u8, 47, 52, 55, 59, 64];
    let notes = pitches
        .iter()
        .enumerate()
        .map(|(i, p)| StrumChordNote {
            note_id: chord_id * 100 + i as u64 + 1,
            pitch: *p,
            channel: 0,
            start_tick,
            duration_ticks,
            velocity: vel,
            string_index: None,
        })
        .collect();
    StrumChordEvent {
        chord_id,
        anchor_tick: start_tick,
        direction_override: None,
        notes,
    }
}

#[test]
fn ppq_scaling_and_ms_conversion_are_accurate() {
    assert_eq!(base_ppq(), 960);
    let scaled = scale_tick_to_ppq960(480, 480);
    assert_eq!(scaled, Ok(960));
    let neg_scaled = scale_tick_to_ppq960(-240, 480);
    assert_eq!(neg_scaled, Ok(-480));
    assert!(matches!(
        scale_tick_to_ppq960(100, 0),
        Err(StrumSpecError::InvalidSourcePpq { actual: 0 })
    ));

    let ticks = ms_to_ticks_ppq960(500, 120_000);
    assert_eq!(ticks, Ok(960));
    let ms = ticks_to_ms_ppq960(960, 120_000);
    assert_eq!(ms, Ok(500));
}

#[test]
fn down_and_up_strum_order_reverses_string_arrival() {
    let mut spec = acoustic_pop_strum_spec();
    spec.humanize = HumanizeSpec::none();
    spec.upstroke_max_strings = None;
    spec.spread = SpreadUnit::Ticks(100);
    spec.timing_curve = TimingCurve::Linear;
    spec.upstroke_spread_ratio_bp = 10_000;

    let events = vec![
        sample_six_string_em_chord(1, 0, 960, 96),
        sample_six_string_em_chord(2, 960, 960, 96),
    ];

    let report = match plan_strum_sequence(&events, &spec, 120_000) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let c1: Vec<&PlannedStrumNote> = report
        .planned_notes
        .iter()
        .filter(|n| n.chord_id == 1)
        .collect();
    let c2: Vec<&PlannedStrumNote> = report
        .planned_notes
        .iter()
        .filter(|n| n.chord_id == 2)
        .collect();

    assert_eq!(c1.len(), 6);
    assert_eq!(c2.len(), 6);
    assert_eq!(c1[0].direction, StrumDirection::Down);
    assert_eq!(c2[0].direction, StrumDirection::Up);
    assert!(c1[0].pitch < c1[5].pitch);
    assert!(c2[0].pitch > c2[5].pitch);
    assert_eq!(c1[0].start_tick, 0);
    assert_eq!(c1[5].start_tick, 100);
    assert_eq!(c2[0].start_tick, 960);
    assert_eq!(c2[5].start_tick, 1060);

    let audit = audit_strum_plan(&report, &spec);
    assert!(audit.passed, "{:?}", audit.issues_zh);
}

#[test]
fn anchor_modes_shift_spread_window_deterministically() {
    let mut spec = acoustic_pop_strum_spec();
    spec.humanize = HumanizeSpec::none();
    spec.alternation = AlternationMode::DownOnly;
    spec.spread = SpreadUnit::Ticks(60);
    spec.timing_curve = TimingCurve::Linear;

    let events = vec![sample_six_string_em_chord(10, 480, 960, 90)];

    spec.anchor = StrumSpreadAnchor::FirstNote;
    let r_first = plan_strum_sequence(&events, &spec, 120_000);
    assert!(r_first.is_ok());
    if let Ok(r) = r_first {
        assert_eq!(
            r.chord_summaries.get(&10).map(|s| s.first_start_tick),
            Some(480)
        );
        assert_eq!(
            r.chord_summaries.get(&10).map(|s| s.last_start_tick),
            Some(540)
        );
    }

    spec.anchor = StrumSpreadAnchor::Center;
    let r_center = plan_strum_sequence(&events, &spec, 120_000);
    assert!(r_center.is_ok());
    if let Ok(r) = r_center {
        assert_eq!(
            r.chord_summaries.get(&10).map(|s| s.first_start_tick),
            Some(450)
        );
        assert_eq!(
            r.chord_summaries.get(&10).map(|s| s.last_start_tick),
            Some(510)
        );
    }

    spec.anchor = StrumSpreadAnchor::LastNote;
    let r_last = plan_strum_sequence(&events, &spec, 120_000);
    assert!(r_last.is_ok());
    if let Ok(r) = r_last {
        assert_eq!(
            r.chord_summaries.get(&10).map(|s| s.first_start_tick),
            Some(420)
        );
        assert_eq!(
            r.chord_summaries.get(&10).map(|s| s.last_start_tick),
            Some(480)
        );
    }
}

#[test]
fn velocity_ramp_and_accent_respect_bounds() {
    let mut spec = acoustic_pop_strum_spec();
    spec.humanize = HumanizeSpec::none();
    spec.alternation = AlternationMode::DownOnly;
    spec.velocity_ramp.curve = VelocityRampCurve::Linear;
    spec.velocity_ramp.start_factor_bp = 12_000;
    spec.velocity_ramp.end_factor_bp = 7_000;
    spec.velocity_ramp.accent_boost = 10;
    spec.velocity_ramp.min_velocity = 30;
    spec.velocity_ramp.max_velocity = 115;

    let events = vec![sample_six_string_em_chord(3, 0, 960, 100)];
    let report = match plan_strum_sequence(&events, &spec, 120_000) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    assert_eq!(report.planned_notes[0].velocity, 115);
    assert_eq!(report.planned_notes[5].velocity, 70);
    assert!(report.planned_notes[0].velocity > report.planned_notes[5].velocity);
    let audit = audit_strum_plan(&report, &spec);
    assert!(audit.passed);
}

#[test]
fn upstroke_max_strings_skips_lowest_strings() {
    let mut spec = electric_funk_tight_spec();
    spec.alternation = AlternationMode::UpOnly;
    spec.upstroke_max_strings = Some(4);
    let events = vec![sample_six_string_em_chord(7, 480, 480, 95)];
    let report = match plan_strum_sequence(&events, &spec, 120_000) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(report.planned_notes.len(), 4);
    assert_eq!(report.skipped_note_ids.len(), 2);
    assert_eq!(
        report.chord_summaries.get(&7).map(|s| s.skipped_note_count),
        Some(2)
    );
}

#[test]
fn trim_to_next_chord_and_common_end_duration_policies() {
    let mut spec = electric_funk_tight_spec();
    spec.spread = SpreadUnit::Ticks(40);
    spec.anchor = StrumSpreadAnchor::FirstNote;
    spec.duration_policy = DurationPolicy::TrimToNextChord { gap_ticks: 20 };

    let events = vec![
        sample_six_string_em_chord(1, 0, 960, 90),
        sample_six_string_em_chord(2, 480, 480, 90),
    ];

    let report = match plan_strum_sequence(&events, &spec, 120_000) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let c1_notes: Vec<&PlannedStrumNote> = report
        .planned_notes
        .iter()
        .filter(|n| n.chord_id == 1)
        .collect();
    for note in c1_notes {
        assert_eq!(note.start_tick + note.duration_ticks, 460);
    }
}

#[test]
fn deterministic_humanize_produces_identical_fingerprints() {
    let spec = acoustic_pop_strum_spec();
    let events = vec![
        sample_six_string_em_chord(1, 0, 960, 90),
        sample_six_string_em_chord(2, 960, 960, 88),
        sample_six_string_em_chord(3, 1920, 960, 94),
    ];
    let r1 = plan_strum_sequence(&events, &spec, 118_000);
    let r2 = plan_strum_sequence(&events, &spec, 118_000);
    assert!(r1.is_ok() && r2.is_ok());
    if let (Ok(a), Ok(b)) = (r1, r2) {
        assert_eq!(a.fingerprint, b.fingerprint);
        assert_eq!(a.planned_notes, b.planned_notes);
    }
}

#[test]
fn clip_boundary_reject_and_clamp_modes() {
    let mut spec = acoustic_pop_strum_spec();
    spec.humanize = HumanizeSpec::none();
    spec.alternation = AlternationMode::DownOnly;
    spec.anchor = StrumSpreadAnchor::LastNote;
    spec.spread = SpreadUnit::Ticks(80);
    spec.clip_window = Some(ClipWindow {
        start_tick: 100,
        end_tick: 500,
    });
    spec.clip_boundary_policy = ClipBoundaryPolicy::RejectOverflow;

    let events = vec![sample_six_string_em_chord(1, 120, 300, 90)];
    let rejected = plan_strum_sequence(&events, &spec, 120_000);
    assert!(matches!(
        rejected,
        Err(StrumSpecError::ClipBoundaryViolation { .. })
    ));

    spec.clip_boundary_policy = ClipBoundaryPolicy::ClampStartAndDuration;
    let clamped = plan_strum_sequence(&events, &spec, 120_000);
    assert!(clamped.is_ok());
    if let Ok(r) = clamped {
        assert!(
            r.planned_notes
                .iter()
                .all(|n| n.start_tick >= 100 && n.start_tick < 500)
        );
        let audit = audit_strum_plan(&r, &spec);
        assert!(audit.passed, "{:?}", audit.issues_zh);
    }
}

#[test]
fn presets_and_validation_errors_report_chinese_messages() {
    let presets = [
        acoustic_pop_strum_spec(),
        electric_funk_tight_spec(),
        ballad_wide_arpeggio_strum_spec(),
        palm_mute_rock_spec(),
        twelve_string_shimmer_spec(),
    ];
    for preset in presets {
        assert!(preset.validate().is_ok(), "预设校验失败：{}", preset.name);
    }

    let mut bad = acoustic_pop_strum_spec();
    bad.alternation = AlternationMode::PatternSequence(Vec::new());
    let err = bad.validate();
    assert!(matches!(err, Err(StrumSpecError::EmptyPatternSequence)));
    if let Err(e) = err {
        assert!(e.to_string().contains("不能为空"));
    }

    let mut bad_vel = acoustic_pop_strum_spec();
    bad_vel.velocity_ramp.min_velocity = 120;
    bad_vel.velocity_ramp.max_velocity = 80;
    let err_vel = bad_vel.validate();
    assert!(matches!(
        err_vel,
        Err(StrumSpecError::InvalidVelocityRange { .. })
    ));

    let mut dup_event = sample_six_string_em_chord(1, 0, 960, 90);
    dup_event.notes[1].note_id = dup_event.notes[0].note_id;
    let err_dup = plan_strum_sequence(&[dup_event], &acoustic_pop_strum_spec(), 120_000);
    assert!(matches!(
        err_dup,
        Err(StrumSpecError::DuplicateNoteId { .. })
    ));
}
