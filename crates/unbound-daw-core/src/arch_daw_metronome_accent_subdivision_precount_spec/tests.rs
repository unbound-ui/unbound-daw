use std::collections::BTreeMap;

use super::{
    AccentLevel, AccentPattern, AccentVoiceProfile, ClickRole, MetronomeClickEvent,
    MetronomeRunMode, MetronomeScheduler, MetronomeSessionConfig, MetronomeSpecError,
    MetronomeTimeSignature, PrecountConfig, PrecountPhase, PrecountUnit, SubdivisionMode,
    SubdivisionPolicy, SwingSpec, TempoMeterSegment, TempoMeterTimeline,
};

fn build_default_scheduler(
    sig: MetronomeTimeSignature,
    bpm_milli: u32,
    run_mode: MetronomeRunMode,
    subdivision: SubdivisionPolicy,
    precount: PrecountConfig,
) -> Result<MetronomeScheduler, MetronomeSpecError> {
    let pattern = AccentPattern::from_time_signature(sig)?;
    let segment = TempoMeterSegment::new(0, bpm_milli, pattern)?;
    let timeline = TempoMeterTimeline::from_segments(vec![segment])?;
    let config = MetronomeSessionConfig {
        ppq: 960,
        sample_rate_hz: 48_000,
        run_mode,
        subdivision,
        precount,
        voice_profiles: AccentVoiceProfile::default_voice_bank(),
        master_gain_db_milli: 0,
        output_bus_id: String::from("bus_metronome_main"),
    };
    MetronomeScheduler::new(config, timeline)
}

fn straight_subdivision(mode: SubdivisionMode) -> SubdivisionPolicy {
    SubdivisionPolicy {
        mode,
        swing: SwingSpec::straight(),
        audible_during_precount: false,
        audible_during_playback: true,
        audible_during_recording: true,
        subdivision_gain_offset_db_milli: -3_000,
    }
}

fn default_precount() -> PrecountConfig {
    PrecountConfig {
        enabled: true,
        unit: PrecountUnit::Bars(2),
        wait_for_midi_note: false,
        auto_punch_in: true,
        preroll_audio_monitoring: true,
        distinct_precount_pitch_shift_cents: 200,
    }
}

#[test]
fn time_signature_and_compound_grouping_defaults() -> Result<(), MetronomeSpecError> {
    let four_four = MetronomeTimeSignature::new(4, 4)?;
    assert!(!four_four.is_compound());
    assert_eq!(four_four.ticks_per_beat(960)?, 960);
    assert_eq!(four_four.ticks_per_bar(960)?, 3_840);
    assert_eq!(four_four.default_grouping(), vec![4]);

    let six_eight = MetronomeTimeSignature::new(6, 8)?;
    assert!(six_eight.is_compound());
    assert_eq!(six_eight.ticks_per_beat(960)?, 480);
    assert_eq!(six_eight.ticks_per_bar(960)?, 2_880);
    assert_eq!(six_eight.default_grouping(), vec![3, 3]);

    let seven_eight = MetronomeTimeSignature::new(7, 8)?;
    let pattern = AccentPattern::from_time_signature(seven_eight)?;
    assert_eq!(pattern.grouping, vec![3, 2, 2]);
    assert_eq!(
        pattern.beat_levels,
        vec![
            AccentLevel::PrimaryAccent,
            AccentLevel::Normal,
            AccentLevel::Normal,
            AccentLevel::SecondaryAccent,
            AccentLevel::Normal,
            AccentLevel::SecondaryAccent,
            AccentLevel::Normal,
        ]
    );
    assert_eq!(pattern.level_for_beat(0), AccentLevel::PrimaryAccent);
    assert_eq!(pattern.level_for_beat(3), AccentLevel::SecondaryAccent);
    assert_eq!(pattern.level_for_beat(99), AccentLevel::Normal);

    let custom_grouping = AccentPattern::from_grouping(seven_eight, vec![2, 2, 3])?;
    assert_eq!(
        custom_grouping.level_for_beat(4),
        AccentLevel::SecondaryAccent
    );
    Ok(())
}

#[test]
fn accent_pattern_custom_and_silent_filtering() -> Result<(), MetronomeSpecError> {
    let sig = MetronomeTimeSignature::new(4, 4)?;
    let custom = AccentPattern::custom(
        sig,
        vec![
            AccentLevel::PrimaryAccent,
            AccentLevel::Silent,
            AccentLevel::SecondaryAccent,
            AccentLevel::Silent,
        ],
    )?;
    let seg = TempoMeterSegment::new(0, 120_000, custom)?;
    let timeline = TempoMeterTimeline::from_segments(vec![seg])?;
    let config = MetronomeSessionConfig {
        ppq: 960,
        sample_rate_hz: 48_000,
        run_mode: MetronomeRunMode::PlayAndRecord,
        subdivision: straight_subdivision(SubdivisionMode::None),
        precount: PrecountConfig {
            enabled: false,
            ..default_precount()
        },
        voice_profiles: AccentVoiceProfile::default_voice_bank(),
        master_gain_db_milli: 0,
        output_bus_id: String::from("bus_click"),
    };
    let scheduler = MetronomeScheduler::new(config, timeline)?;
    let events = scheduler.plan_window(0, 3_840, 0, false)?;
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].beat_number_1based, 1);
    assert_eq!(events[0].accent, AccentLevel::PrimaryAccent);
    assert_eq!(events[1].beat_number_1based, 3);
    assert_eq!(events[1].accent, AccentLevel::SecondaryAccent);
    Ok(())
}

#[test]
fn subdivision_offsets_straight_and_swing() -> Result<(), MetronomeSpecError> {
    let duplet_straight = straight_subdivision(SubdivisionMode::Duplet);
    assert_eq!(
        duplet_straight.compute_beat_subdivision_offsets(960)?,
        vec![0, 480]
    );

    let triplet_straight = straight_subdivision(SubdivisionMode::Triplet);
    assert_eq!(
        triplet_straight.compute_beat_subdivision_offsets(960)?,
        vec![0, 320, 640]
    );

    let quad_straight = straight_subdivision(SubdivisionMode::Quadruplet);
    assert_eq!(
        quad_straight.compute_beat_subdivision_offsets(960)?,
        vec![0, 240, 480, 720]
    );

    let quint = straight_subdivision(SubdivisionMode::Quintuplet);
    assert_eq!(
        quint.compute_beat_subdivision_offsets(960)?,
        vec![0, 192, 384, 576, 768]
    );

    let sext = straight_subdivision(SubdivisionMode::Sextuplet);
    assert_eq!(
        sext.compute_beat_subdivision_offsets(960)?,
        vec![0, 160, 320, 480, 640, 800]
    );

    let compound = straight_subdivision(SubdivisionMode::CompoundPulse);
    assert_eq!(
        compound.compute_beat_subdivision_offsets(960)?,
        vec![0, 320, 640]
    );

    let swung_duplet = SubdivisionPolicy {
        mode: SubdivisionMode::Duplet,
        swing: SwingSpec::new(667)?,
        audible_during_precount: true,
        audible_during_playback: true,
        audible_during_recording: true,
        subdivision_gain_offset_db_milli: -4_000,
    };
    assert_eq!(
        swung_duplet.compute_beat_subdivision_offsets(960)?,
        vec![0, 640]
    );

    let swung_quad = SubdivisionPolicy {
        mode: SubdivisionMode::Quadruplet,
        swing: SwingSpec::new(625)?,
        ..swung_duplet
    };
    assert_eq!(
        swung_quad.compute_beat_subdivision_offsets(960)?,
        vec![0, 300, 480, 780]
    );

    let bad_swing_triplet = SubdivisionPolicy {
        mode: SubdivisionMode::Triplet,
        swing: SwingSpec::new(600)?,
        ..swung_duplet
    };
    let err = bad_swing_triplet.compute_beat_subdivision_offsets(960);
    assert!(matches!(
        err,
        Err(MetronomeSpecError::SwingUnsupportedForSubdivision {
            mode: SubdivisionMode::Triplet
        })
    ));
    Ok(())
}

#[test]
fn precount_bars_and_beats_span_and_countdown_state_machine() -> Result<(), MetronomeSpecError> {
    let sig = MetronomeTimeSignature::new(4, 4)?;
    let scheduler = build_default_scheduler(
        sig,
        120_000,
        MetronomeRunMode::PlayAndRecord,
        straight_subdivision(SubdivisionMode::Duplet),
        default_precount(),
    )?;

    let span = scheduler.compute_precount_span(0)?;
    assert_eq!(span.precount_start_tick, -7_680);
    assert_eq!(span.record_start_tick, 0);
    assert_eq!(span.total_precount_beats, 8);
    assert_eq!(span.total_precount_ticks, 7_680);

    let idle = scheduler.evaluate_precount_state(-8_000, 0, true, false)?;
    assert_eq!(idle.phase, PrecountPhase::Idle);
    assert_eq!(idle.remaining_bars, 2);
    assert_eq!(idle.remaining_beats, 8);

    let bar_neg2_beat1 = scheduler.evaluate_precount_state(-7_680, 0, true, false)?;
    assert_eq!(bar_neg2_beat1.phase, PrecountPhase::CountingIn);
    assert_eq!(bar_neg2_beat1.remaining_bars, 2);
    assert_eq!(bar_neg2_beat1.remaining_beats, 8);
    assert_eq!(bar_neg2_beat1.current_bar_index, -2);
    assert_eq!(bar_neg2_beat1.current_beat_number_1based, 1);
    assert_eq!(bar_neg2_beat1.progress_permille, 0);

    let bar_neg1_beat2 = scheduler.evaluate_precount_state(-2_880, 0, true, false)?;
    assert_eq!(bar_neg1_beat2.phase, PrecountPhase::CountingIn);
    assert_eq!(bar_neg1_beat2.remaining_bars, 1);
    assert_eq!(bar_neg1_beat2.remaining_beats, 3);
    assert_eq!(bar_neg1_beat2.current_bar_index, -1);
    assert_eq!(bar_neg1_beat2.current_beat_number_1based, 2);
    assert_eq!(bar_neg1_beat2.progress_permille, 625);

    let punched_in = scheduler.evaluate_precount_state(960, 0, true, false)?;
    assert_eq!(punched_in.phase, PrecountPhase::RecordingActive);
    assert_eq!(punched_in.remaining_bars, 0);
    assert_eq!(punched_in.remaining_beats, 0);
    assert_eq!(punched_in.current_bar_index, 1);
    assert_eq!(punched_in.current_beat_number_1based, 2);

    let playback = scheduler.evaluate_precount_state(1_920, 0, false, false)?;
    assert_eq!(playback.phase, PrecountPhase::PlaybackActive);
    assert_eq!(playback.current_bar_index, 1);
    assert_eq!(playback.current_beat_number_1based, 3);

    let beats_scheduler = build_default_scheduler(
        sig,
        120_000,
        MetronomeRunMode::PrecountOnly,
        straight_subdivision(SubdivisionMode::None),
        PrecountConfig {
            enabled: true,
            unit: PrecountUnit::Beats(3),
            wait_for_midi_note: true,
            auto_punch_in: false,
            preroll_audio_monitoring: false,
            distinct_precount_pitch_shift_cents: 0,
        },
    )?;
    let beat_span = beats_scheduler.compute_precount_span(3_840)?;
    assert_eq!(beat_span.precount_start_tick, 960);
    assert_eq!(beat_span.total_precount_beats, 3);
    assert_eq!(beat_span.total_precount_ticks, 2_880);

    let waiting = beats_scheduler.evaluate_precount_state(960, 3_840, true, false)?;
    assert_eq!(waiting.phase, PrecountPhase::WaitingForTrigger);

    let triggered = beats_scheduler.evaluate_precount_state(960, 3_840, true, true)?;
    assert_eq!(triggered.phase, PrecountPhase::CountingIn);

    let post_no_punch = beats_scheduler.evaluate_precount_state(3_840, 3_840, true, true)?;
    assert_eq!(post_no_punch.phase, PrecountPhase::PlaybackActive);
    Ok(())
}

#[test]
fn plan_window_covers_precount_transition_and_run_modes() -> Result<(), MetronomeSpecError> {
    let sig = MetronomeTimeSignature::new(4, 4)?;
    let precount_1bar = PrecountConfig {
        enabled: true,
        unit: PrecountUnit::Bars(1),
        wait_for_midi_note: false,
        auto_punch_in: true,
        preroll_audio_monitoring: true,
        distinct_precount_pitch_shift_cents: 1_200,
    };
    let scheduler = build_default_scheduler(
        sig,
        120_000,
        MetronomeRunMode::PlayAndRecord,
        straight_subdivision(SubdivisionMode::Duplet),
        precount_1bar,
    )?;

    let events = scheduler.plan_window(-3_840, 3_840, 0, true)?;
    let summary = MetronomeScheduler::summarize_schedule(&events);
    assert_eq!(summary.counts_by_role.get(&ClickRole::Precount), Some(&4));
    assert_eq!(summary.counts_by_role.get(&ClickRole::Transport), Some(&8));
    assert_eq!(summary.total_events, 12);
    assert!(summary.active_bars.contains(&-1));
    assert!(summary.active_bars.contains(&1));
    assert_eq!(summary.first_sample_frame, Some(0));
    assert_eq!(summary.last_sample_frame, Some(180_000));

    assert_eq!(events[0].role, ClickRole::Precount);
    assert_eq!(events[0].pitch_hz, 3_520);
    assert_eq!(events[4].role, ClickRole::Transport);
    assert_eq!(events[4].pitch_hz, 1_760);
    assert_eq!(events[4].sample_frame, 96_000);

    let precount_only = build_default_scheduler(
        sig,
        120_000,
        MetronomeRunMode::PrecountOnly,
        straight_subdivision(SubdivisionMode::Duplet),
        precount_1bar,
    )?;
    let pre_only_events = precount_only.plan_window(-3_840, 3_840, 0, true)?;
    assert_eq!(pre_only_events.len(), 4);
    assert!(
        pre_only_events
            .iter()
            .all(|e| e.role == ClickRole::Precount)
    );

    let record_only = build_default_scheduler(
        sig,
        120_000,
        MetronomeRunMode::RecordOnly,
        straight_subdivision(SubdivisionMode::None),
        precount_1bar,
    )?;
    assert!(record_only.plan_window(0, 3_840, 0, false)?.is_empty());
    assert_eq!(record_only.plan_window(0, 3_840, 0, true)?.len(), 4);

    let off_mode = build_default_scheduler(
        sig,
        120_000,
        MetronomeRunMode::Off,
        straight_subdivision(SubdivisionMode::None),
        precount_1bar,
    )?;
    assert!(off_mode.plan_window(-3_840, 3_840, 0, true)?.is_empty());
    Ok(())
}

#[test]
fn multi_segment_tempo_and_meter_change_sample_accuracy() -> Result<(), MetronomeSpecError> {
    let seg1 = TempoMeterSegment::new(
        0,
        120_000,
        AccentPattern::from_time_signature(MetronomeTimeSignature::new(4, 4)?)?,
    )?;
    let seg2 = TempoMeterSegment::new(
        3_840,
        60_000,
        AccentPattern::from_time_signature(MetronomeTimeSignature::new(3, 4)?)?,
    )?;
    let timeline = TempoMeterTimeline::from_segments(vec![seg1, seg2])?;
    assert_eq!(timeline.segment_count(), 2);

    let config = MetronomeSessionConfig {
        ppq: 960,
        sample_rate_hz: 48_000,
        run_mode: MetronomeRunMode::PlayAndRecord,
        subdivision: straight_subdivision(SubdivisionMode::None),
        precount: PrecountConfig {
            enabled: false,
            ..default_precount()
        },
        voice_profiles: AccentVoiceProfile::default_voice_bank(),
        master_gain_db_milli: -1_000,
        output_bus_id: String::from("bus_metronome"),
    };
    let scheduler = MetronomeScheduler::new(config, timeline)?;
    let events = scheduler.plan_window(0, 6_720, 0, false)?;
    assert_eq!(events.len(), 7);
    assert_eq!(events[0].sample_frame, 0);
    assert_eq!(events[1].sample_frame, 24_000);
    assert_eq!(events[4].tick, 3_840);
    assert_eq!(events[4].sample_frame, 96_000);
    assert_eq!(events[4].accent, AccentLevel::PrimaryAccent);
    assert_eq!(events[5].tick, 4_800);
    assert_eq!(events[5].sample_frame, 144_000);
    assert_eq!(events[6].tick, 5_760);
    assert_eq!(events[6].sample_frame, 192_000);
    assert_eq!(events[0].gain_db_milli, -1_000);
    Ok(())
}

#[test]
fn validation_and_chinese_error_messages() -> Result<(), MetronomeSpecError> {
    let cases: Vec<MetronomeSpecError> = vec![
        MetronomeTimeSignature::new(0, 4)
            .err()
            .ok_or(MetronomeSpecError::ArithmeticOverflow)?,
        MetronomeTimeSignature::new(4, 3)
            .err()
            .ok_or(MetronomeSpecError::ArithmeticOverflow)?,
        AccentPattern::from_grouping(MetronomeTimeSignature::new(4, 4)?, vec![])
            .err()
            .ok_or(MetronomeSpecError::ArithmeticOverflow)?,
        AccentPattern::from_grouping(MetronomeTimeSignature::new(4, 4)?, vec![2, 3])
            .err()
            .ok_or(MetronomeSpecError::ArithmeticOverflow)?,
        AccentPattern::custom(
            MetronomeTimeSignature::new(4, 4)?,
            vec![AccentLevel::Normal],
        )
        .err()
        .ok_or(MetronomeSpecError::ArithmeticOverflow)?,
        SwingSpec::new(499)
            .err()
            .ok_or(MetronomeSpecError::ArithmeticOverflow)?,
        AccentVoiceProfile::new(10_000, 1_000, 10, 76, 100)
            .err()
            .ok_or(MetronomeSpecError::ArithmeticOverflow)?,
        AccentVoiceProfile::new(0, 100, 10, 76, 100)
            .err()
            .ok_or(MetronomeSpecError::ArithmeticOverflow)?,
        AccentVoiceProfile::new(0, 1_000, 1, 76, 100)
            .err()
            .ok_or(MetronomeSpecError::ArithmeticOverflow)?,
        AccentVoiceProfile::new(0, 1_000, 10, 128, 100)
            .err()
            .ok_or(MetronomeSpecError::ArithmeticOverflow)?,
        TempoMeterTimeline::from_segments(vec![])
            .err()
            .ok_or(MetronomeSpecError::ArithmeticOverflow)?,
        TempoMeterSegment::new(
            0,
            10_000,
            AccentPattern::from_time_signature(MetronomeTimeSignature::new(4, 4)?)?,
        )
        .err()
        .ok_or(MetronomeSpecError::ArithmeticOverflow)?,
        PrecountConfig {
            enabled: true,
            unit: PrecountUnit::Bars(9),
            ..default_precount()
        }
        .validate()
        .err()
        .ok_or(MetronomeSpecError::ArithmeticOverflow)?,
        PrecountConfig {
            enabled: true,
            unit: PrecountUnit::Beats(0),
            ..default_precount()
        }
        .validate()
        .err()
        .ok_or(MetronomeSpecError::ArithmeticOverflow)?,
        PrecountConfig {
            distinct_precount_pitch_shift_cents: 1_500,
            ..default_precount()
        }
        .validate()
        .err()
        .ok_or(MetronomeSpecError::ArithmeticOverflow)?,
        MetronomeTimeSignature::new(4, 32)?
            .ticks_per_beat(25)
            .err()
            .ok_or(MetronomeSpecError::ArithmeticOverflow)?,
    ];

    for err in cases {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }

    let mut incomplete_bank = BTreeMap::new();
    incomplete_bank.insert(
        AccentLevel::PrimaryAccent,
        AccentVoiceProfile::new(0, 1_760, 15, 76, 110)?,
    );
    let bad_config = MetronomeSessionConfig {
        ppq: 960,
        sample_rate_hz: 48_000,
        run_mode: MetronomeRunMode::PlayAndRecord,
        subdivision: straight_subdivision(SubdivisionMode::None),
        precount: default_precount(),
        voice_profiles: incomplete_bank,
        master_gain_db_milli: 0,
        output_bus_id: String::from("bus_main"),
    };
    assert!(matches!(
        bad_config.validate(),
        Err(MetronomeSpecError::MissingVoiceProfile { .. })
    ));

    let empty_bus = MetronomeSessionConfig {
        output_bus_id: String::from("   "),
        voice_profiles: AccentVoiceProfile::default_voice_bank(),
        ..bad_config
    };
    assert!(matches!(
        empty_bus.validate(),
        Err(MetronomeSpecError::EmptyOutputBusId)
    ));

    let bad_invariant_event = MetronomeClickEvent {
        tick: 0,
        sample_frame: 0,
        bar_index: 1,
        beat_number_1based: 1,
        subdivision_index: 0,
        accent: AccentLevel::Silent,
        role: ClickRole::Transport,
        pitch_hz: 1_000,
        gain_db_milli: 0,
        click_duration_samples: 480,
        midi_note: 76,
        midi_velocity: 100,
    };
    assert!(matches!(
        MetronomeScheduler::validate_invariants(&[bad_invariant_event]),
        Err(MetronomeSpecError::ScheduleInvariantViolation { .. })
    ));
    Ok(())
}
