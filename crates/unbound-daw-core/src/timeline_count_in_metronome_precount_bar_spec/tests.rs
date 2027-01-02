use super::{
    AccentRulePreset, AccentToneConfig, BarAlignmentPolicy, ClickAccentLevel, CountInMode,
    MetronomeLeadInBehavior, PrecountBarConfig, PrecountBarSpecError, TimeSignature,
    build_count_in_schedule, compute_aligned_precount_start_tick, preset_config_by_name,
    resolve_accent_pattern, verify_bar_alignment_report,
};
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn standard_4_4_two_bar_schedule_and_accents() {
    let config = PrecountBarConfig::default();
    let schedule = build_count_in_schedule(config);
    assert!(schedule.is_ok());
    let Ok(schedule) = schedule else {
        return;
    };

    assert_eq!(schedule.summary.total_events, 8);
    assert_eq!(schedule.summary.audible_events, 8);
    assert_eq!(schedule.summary.muted_events, 0);
    assert_eq!(schedule.summary.total_precount_ticks, 7680);
    assert_eq!(schedule.summary.bar_boundaries_ticks, vec![-7680, -3840]);
    assert!(schedule.is_aligned_to_bar());
    assert_eq!(schedule.downbeats().len(), 2);
    assert_eq!(schedule.events_in_bar(-2).len(), 4);
    assert_eq!(schedule.events_in_bar(-1).len(), 4);

    assert_eq!(schedule.events[0].accent, ClickAccentLevel::PrimaryDownbeat);
    assert_eq!(schedule.events[1].accent, ClickAccentLevel::NormalBeat);
    assert_eq!(schedule.events[2].accent, ClickAccentLevel::SecondaryAccent);
    assert_eq!(schedule.events[3].accent, ClickAccentLevel::NormalBeat);
    assert_eq!(schedule.events[0].tick_position, -7680);
    assert_eq!(schedule.events[7].tick_position, -960);
    assert_eq!(schedule.summary.total_duration_ms, 4000.0);
    assert_eq!(schedule.summary.total_samples, 192_000);
}

#[test]
fn compound_6_8_and_odd_meter_accents() {
    let sig_6_8 = TimeSignature::new(6, 8);
    assert!(sig_6_8.is_ok());
    let Ok(sig_6_8) = sig_6_8 else {
        return;
    };
    assert!(sig_6_8.is_compound());
    let pat = resolve_accent_pattern(&sig_6_8, AccentRulePreset::Compound, &BTreeMap::new());
    assert_eq!(
        pat,
        Ok(vec![
            ClickAccentLevel::PrimaryDownbeat,
            ClickAccentLevel::NormalBeat,
            ClickAccentLevel::NormalBeat,
            ClickAccentLevel::SecondaryAccent,
            ClickAccentLevel::NormalBeat,
            ClickAccentLevel::NormalBeat,
        ])
    );

    let sig_7_8 = TimeSignature::new(7, 8);
    assert!(sig_7_8.is_ok());
    let Ok(sig_7_8) = sig_7_8 else {
        return;
    };
    let pat7 = resolve_accent_pattern(
        &sig_7_8,
        AccentRulePreset::OddMeterStrongWeak,
        &BTreeMap::new(),
    );
    assert_eq!(
        pat7,
        Ok(vec![
            ClickAccentLevel::PrimaryDownbeat,
            ClickAccentLevel::NormalBeat,
            ClickAccentLevel::SecondaryAccent,
            ClickAccentLevel::NormalBeat,
            ClickAccentLevel::SecondaryAccent,
            ClickAccentLevel::NormalBeat,
            ClickAccentLevel::NormalBeat,
        ])
    );
}

#[test]
fn custom_accent_override_and_muted_bar() {
    let mut custom = BTreeMap::new();
    custom.insert(1, ClickAccentLevel::SecondaryAccent);
    custom.insert(3, ClickAccentLevel::Muted);
    let mut muted_bars = BTreeSet::new();
    muted_bars.insert(0);

    let config = PrecountBarConfig {
        precount_bars: 2,
        custom_accents: custom,
        muted_bars,
        ..PrecountBarConfig::default()
    };

    let schedule = build_count_in_schedule(config);
    assert!(schedule.is_ok());
    let Ok(schedule) = schedule else {
        return;
    };

    assert_eq!(schedule.events_in_bar(-2).len(), 4);
    assert!(schedule.events_in_bar(-2).iter().all(|e| e.is_muted));
    let bar_last = schedule.events_in_bar(-1);
    assert_eq!(bar_last[0].accent, ClickAccentLevel::PrimaryDownbeat);
    assert_eq!(bar_last[1].accent, ClickAccentLevel::SecondaryAccent);
    assert_eq!(bar_last[2].accent, ClickAccentLevel::SecondaryAccent);
    assert_eq!(bar_last[3].accent, ClickAccentLevel::Muted);
    assert_eq!(schedule.summary.muted_events, 5);
    assert_eq!(schedule.summary.audible_events, 3);
}

#[test]
fn mute_last_beat_cue_and_subdivision_ticks() {
    let config = PrecountBarConfig {
        precount_bars: 1,
        subdivision: 2,
        lead_in_behavior: MetronomeLeadInBehavior::MuteLastBeatCue,
        ..PrecountBarConfig::default()
    };
    let schedule = build_count_in_schedule(config);
    assert!(schedule.is_ok());
    let Ok(schedule) = schedule else {
        return;
    };

    assert_eq!(schedule.events.len(), 8);
    assert_eq!(schedule.events[0].accent, ClickAccentLevel::PrimaryDownbeat);
    assert_eq!(schedule.events[1].accent, ClickAccentLevel::SubdivisionTick);
    assert_eq!(schedule.events[6].accent, ClickAccentLevel::Muted);
    assert_eq!(schedule.events[7].accent, ClickAccentLevel::Muted);
    assert_eq!(schedule.summary.muted_events, 2);
}

#[test]
fn pickup_and_beat_phase_alignment() {
    let pickup_cfg = PrecountBarConfig {
        precount_bars: 1,
        punch_in_bar: 5,
        mode: CountInMode::PickupAligned,
        alignment_policy: BarAlignmentPolicy::LeadInFromPickup,
        pickup_beats: 1,
        ..PrecountBarConfig::default()
    };
    let start_tick = compute_aligned_precount_start_tick(&pickup_cfg);
    assert_eq!(start_tick, Ok(4 * 3840 - 960 - 3840));

    let phase_cfg = PrecountBarConfig {
        precount_bars: 1,
        punch_in_bar: 3,
        punch_in_beat_offset_ticks: 1920,
        alignment_policy: BarAlignmentPolicy::PreserveBeatPhase,
        ..PrecountBarConfig::default()
    };
    let phase_schedule = build_count_in_schedule(phase_cfg);
    assert!(phase_schedule.is_ok());
    let Ok(phase_schedule) = phase_schedule else {
        return;
    };
    assert_eq!(
        phase_schedule.summary.effective_punch_in_tick,
        2 * 3840 + 1920
    );
    assert!(phase_schedule.is_aligned_to_bar());
}

#[test]
fn lookup_helpers_and_alignment_audit_report() {
    let schedule = build_count_in_schedule(PrecountBarConfig {
        bpm: 100.0,
        sample_rate_hz: 44_100,
        precount_bars: 2,
        ..PrecountBarConfig::default()
    });
    assert!(schedule.is_ok());
    let Ok(schedule) = schedule else {
        return;
    };

    let report = verify_bar_alignment_report(&schedule);
    assert!(report.is_ok());
    let Ok(report) = report else {
        return;
    };
    assert!(report.is_bar_aligned);
    assert!(report.has_monotonic_ticks);
    assert!(report.has_monotonic_samples);
    assert!(report.downbeat_interval_consistent);
    assert!(report.max_drift_samples <= 1);
    assert!((report.min_click_gap_ms - 600.0).abs() < 1e-6);

    let at_zero = schedule.find_event_at_sample(0);
    assert_eq!(at_zero.map(|e| e.event_index), Some(0));
    let next = schedule.next_click_after_ms(600.0);
    assert_eq!(next.map(|e| e.event_index), Some(2));
    assert_eq!(schedule.audible_events().len(), 8);
}

#[test]
fn validation_rejects_invalid_inputs_with_chinese_errors() {
    let bad_sig = TimeSignature::new(4, 3);
    assert!(matches!(
        bad_sig,
        Err(PrecountBarSpecError::InvalidTimeSignature { .. })
    ));
    if let Err(err) = bad_sig {
        assert!(err.to_string().contains("无效拍号"));
    }

    let bad_bpm = PrecountBarConfig {
        bpm: 10.0,
        ..PrecountBarConfig::default()
    };
    let err = build_count_in_schedule(bad_bpm);
    assert!(matches!(err, Err(PrecountBarSpecError::InvalidBpm { .. })));

    let bad_sub = PrecountBarConfig {
        subdivision: 5,
        ..PrecountBarConfig::default()
    };
    assert!(matches!(
        bad_sub.validate(),
        Err(PrecountBarSpecError::InvalidSubdivision { subdivision: 5 })
    ));

    let bad_tone = PrecountBarConfig {
        tone: AccentToneConfig {
            primary_velocity: 0,
            ..AccentToneConfig::default()
        },
        ..PrecountBarConfig::default()
    };
    assert!(matches!(
        bad_tone.validate(),
        Err(PrecountBarSpecError::InvalidVelocity { .. })
    ));

    let bad_pickup = PrecountBarConfig {
        pickup_beats: 4,
        ..PrecountBarConfig::default()
    };
    assert!(matches!(
        bad_pickup.validate(),
        Err(PrecountBarSpecError::InvalidPickupBeat { .. })
    ));

    let unknown = preset_config_by_name("nonexistent_preset");
    assert!(matches!(
        unknown,
        Err(PrecountBarSpecError::UnknownPreset { .. })
    ));
}

#[test]
fn presets_all_build_clean_schedules() {
    let names = [
        "standard_4_4",
        "waltz_3_4",
        "compound_6_8",
        "odd_5_4",
        "odd_7_8",
        "pickup_4_4",
    ];
    for name in names {
        let cfg = preset_config_by_name(name);
        assert!(cfg.is_ok());
        let Ok(cfg) = cfg else {
            return;
        };
        let schedule = build_count_in_schedule(cfg);
        assert!(schedule.is_ok());
        let Ok(schedule) = schedule else {
            return;
        };
        assert!(schedule.validate_monotonic().is_ok());
        assert!(schedule.is_aligned_to_bar());
    }
}

#[test]
fn accent_level_metadata_and_zero_precount() {
    assert_eq!(ClickAccentLevel::PrimaryDownbeat.priority_rank(), 4);
    assert_eq!(ClickAccentLevel::PrimaryDownbeat.label_zh(), "强拍重音");
    assert_eq!(ClickAccentLevel::Muted.default_velocity(), 0);

    let zero_cfg = PrecountBarConfig {
        precount_bars: 0,
        ..PrecountBarConfig::default()
    };
    let schedule = build_count_in_schedule(zero_cfg);
    assert!(schedule.is_ok());
    let Ok(schedule) = schedule else {
        return;
    };
    assert!(schedule.events.is_empty());
    assert_eq!(schedule.summary.total_duration_ms, 0.0);
    assert_eq!(schedule.summary.first_downbeat_ms, None);
    assert!(schedule.is_aligned_to_bar());
}
