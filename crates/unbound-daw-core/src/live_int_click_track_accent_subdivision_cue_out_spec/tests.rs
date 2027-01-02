use super::{
    AccentLevel, AccentPattern, ClickCueEngine, ClickCueSnapshotDiff, ClickRenderConfig,
    ClickSoundSource, ClickSpecError, ClickTimelinePlanner, ClickToneProfile, CountInMode,
    CountInSpec, CueBusConfig, CueRouteSafetyLock, CueRoutingEdge, DeterministicClickSynth,
    OutputRole, PhysicalOutputPair, SnapshotDiffKind, SongClickPreset, SubdivisionMode, TempoPoint,
    TimeSignature,
};
use std::collections::{BTreeMap, BTreeSet};

fn setup_basic_engine() -> Result<ClickCueEngine, ClickSpecError> {
    let mut engine = ClickCueEngine::new("LIVE-SAFE-2027")?;
    let foh = PhysicalOutputPair::new(
        "out_foh",
        "主扩声输出",
        1,
        2,
        OutputRole::FrontOfHouse,
        false,
    )?;
    let drum = PhysicalOutputPair::new(
        "out_drum",
        "鼓手返听输出",
        3,
        4,
        OutputRole::DrummerCue,
        false,
    )?;
    let iem = PhysicalOutputPair::new(
        "out_iem",
        "主唱耳返输出",
        5,
        6,
        OutputRole::InEarMonitor,
        false,
    )?;
    let bcast = PhysicalOutputPair::new(
        "out_bcast",
        "播出干声输出",
        7,
        8,
        OutputRole::BroadcastStem,
        false,
    )?;
    engine.register_physical_pair(foh)?;
    engine.register_physical_pair(drum)?;
    engine.register_physical_pair(iem)?;
    engine.register_physical_pair(bcast)?;

    let tone = ClickToneProfile::default_live_woodblock("wood_live", "现场木鱼节拍")?;
    engine.register_tone_profile(tone)?;

    let drum_bus = CueBusConfig::new(
        "cue_drum",
        "鼓手节拍母线",
        "out_drum",
        OutputRole::DrummerCue,
    )?;
    let iem_bus = CueBusConfig::new(
        "cue_iem",
        "耳返节拍母线",
        "out_iem",
        OutputRole::InEarMonitor,
    )?;
    engine.add_cue_bus(drum_bus, None)?;
    engine.add_cue_bus(iem_bus, None)?;
    Ok(engine)
}

#[test]
fn time_signature_and_accent_presets_cover_live_meters() -> Result<(), ClickSpecError> {
    let s44 = TimeSignature::new(4, 4)?;
    let p44 = AccentPattern::preset_for(s44);
    assert_eq!(p44.accent_for(1, 0), AccentLevel::Primary);
    assert_eq!(p44.accent_for(2, 0), AccentLevel::Normal);
    assert_eq!(p44.accent_for(3, 0), AccentLevel::Secondary);
    assert_eq!(p44.accent_for(1, 1), AccentLevel::Ghost);
    assert!(p44.has_audible_downbeat());

    let s68 = TimeSignature::new(6, 8)?;
    assert!(s68.is_compound());
    let p68 = AccentPattern::preset_for(s68);
    assert_eq!(p68.accent_for(1, 0), AccentLevel::Primary);
    assert_eq!(p68.accent_for(4, 0), AccentLevel::Secondary);
    assert_eq!(p68.accent_for(2, 0), AccentLevel::Normal);

    let s78 = TimeSignature::new(7, 8)?;
    let p78 = AccentPattern::preset_for(s78);
    assert_eq!(p78.accent_for(4, 0), AccentLevel::Secondary);
    assert_eq!(p78.accent_for(6, 0), AccentLevel::Secondary);

    let bad = TimeSignature::new(4, 3);
    assert!(matches!(
        bad,
        Err(ClickSpecError::InvalidTimeSignature { .. })
    ));
    Ok(())
}

#[test]
fn accent_pattern_mutation_and_primary_subdivision_mute() -> Result<(), ClickSpecError> {
    let sig = TimeSignature::new(4, 4)?;
    let mut pattern = AccentPattern::preset_for(sig);
    pattern.set_beat_accent(2, AccentLevel::Silent)?;
    pattern.set_subdivision_accent(AccentLevel::Normal);
    pattern.set_mute_subdivision_on_primary(true);

    assert_eq!(pattern.accent_for(2, 0), AccentLevel::Silent);
    assert_eq!(pattern.accent_for(1, 1), AccentLevel::Silent);
    assert_eq!(pattern.accent_for(3, 1), AccentLevel::Normal);

    let out_of_range = pattern.set_beat_accent(5, AccentLevel::Primary);
    assert!(matches!(
        out_of_range,
        Err(ClickSpecError::InvariantViolation { .. })
    ));
    Ok(())
}

#[test]
fn tone_profile_validation_and_pitch_scaling() -> Result<(), ClickSpecError> {
    let mut tone = ClickToneProfile::default_live_woodblock("wood_1", "木鱼")?;
    assert!(
        tone.resolved_frequency_hz(AccentLevel::Primary)
            > tone.resolved_frequency_hz(AccentLevel::Normal)
    );
    assert!(
        tone.resolved_frequency_hz(AccentLevel::Ghost)
            < tone.resolved_frequency_hz(AccentLevel::Normal)
    );
    assert_eq!(tone.resolved_gain_mdb(AccentLevel::Primary), 0);

    tone.high_pass_hz = 4_000;
    tone.low_pass_hz = 2_000;
    assert!(matches!(
        tone.validate(),
        Err(ClickSpecError::InvalidCutoffRange { .. })
    ));

    let bad_src = ClickSoundSource::CustomSampleRef {
        sample_id: "   ".to_owned(),
        gain_mdb: 0,
    };
    assert!(matches!(
        bad_src.validate(),
        Err(ClickSpecError::EmptyIdentifier { .. })
    ));
    Ok(())
}

#[test]
fn timeline_planner_handles_count_in_swing_and_tempo_ramp() -> Result<(), ClickSpecError> {
    let sig = TimeSignature::new(4, 4)?;
    let mut planner = ClickTimelinePlanner::new(48_000, 12_000, sig)?;
    planner.add_tempo_point(TempoPoint::new(1, 1, 12_000, true)?)?;
    planner.add_tempo_point(TempoPoint::new(3, 1, 14_000, false)?)?;
    assert_eq!(planner.bpm_centi_at(2, 1)?, 13_000);
    assert_eq!(planner.bpm_centi_at(3, 1)?, 14_000);

    let pattern = AccentPattern::preset_for(sig);
    let tone = ClickToneProfile::default_live_woodblock("wood_live", "现场木鱼")?;
    let count_in = CountInSpec::default_one_bar_cue_only();
    let mut buses = BTreeSet::new();
    buses.insert("cue_drum".to_owned());

    let events = planner.plan_schedule(
        1,
        2,
        SubdivisionMode::SwingEighth,
        &pattern,
        &tone,
        &count_in,
        &buses,
    )?;

    let count_in_events: Vec<_> = events.iter().filter(|e| e.is_count_in).collect();
    let music_events: Vec<_> = events.iter().filter(|e| !e.is_count_in).collect();
    assert_eq!(count_in_events.len(), 4);
    assert_eq!(music_events.len(), 16);

    for pair in events.windows(2) {
        assert!(pair[0].sample_offset < pair[1].sample_offset);
    }

    let first_beat_dur = music_events[2].sample_offset - music_events[0].sample_offset;
    let swing_off = music_events[1].sample_offset - music_events[0].sample_offset;
    assert!(swing_off * 10 > first_beat_dur * 6);
    Ok(())
}

#[test]
fn timeline_planner_handles_meter_change_and_rejects_bad_order() -> Result<(), ClickSpecError> {
    let s44 = TimeSignature::new(4, 4)?;
    let s34 = TimeSignature::new(3, 4)?;
    let mut planner = ClickTimelinePlanner::new(48_000, 10_000, s44)?;
    planner.add_meter_change(2, s34)?;
    assert_eq!(planner.signature_at_bar(1), s44);
    assert_eq!(planner.signature_at_bar(2), s34);

    let bad_order = planner.add_tempo_point(TempoPoint::new(1, 1, 11_000, false)?);
    assert!(bad_order.is_ok());
    planner.add_tempo_point(TempoPoint::new(3, 1, 12_000, false)?)?;
    let reversed = planner.add_tempo_point(TempoPoint::new(2, 1, 11_500, false)?);
    assert!(matches!(
        reversed,
        Err(ClickSpecError::InvalidTempoOrdering { .. })
    ));

    let pattern = AccentPattern::preset_for(s44);
    let tone = ClickToneProfile::default_live_woodblock("wood_live", "木鱼")?;
    let count_in = CountInSpec {
        mode: CountInMode::Disabled,
        mute_program_during_count_in: false,
        cue_only_routing: true,
        accent_override: None,
    };
    let buses = BTreeSet::new();
    let events = planner.plan_schedule(
        1,
        2,
        SubdivisionMode::Quarter,
        &pattern,
        &tone,
        &count_in,
        &buses,
    )?;
    assert_eq!(events.len(), 7);
    Ok(())
}

#[test]
fn physical_channel_overlap_and_foh_bleed_interlock() -> Result<(), ClickSpecError> {
    let mut engine = setup_basic_engine()?;
    let dup_pair =
        PhysicalOutputPair::new("out_bad", "冲突输出", 4, 9, OutputRole::BandCue, false)?;
    let overlap_err = engine.register_physical_pair(dup_pair);
    assert!(matches!(
        overlap_err,
        Err(ClickSpecError::PhysicalChannelOverlap { .. })
    ));

    let foh_bus = CueBusConfig::new(
        "cue_foh_leak",
        "误路由主扩声",
        "out_foh",
        OutputRole::FrontOfHouse,
    )?;
    let blocked = engine.add_cue_bus(foh_bus.clone(), None);
    assert!(matches!(
        blocked,
        Err(ClickSpecError::FohBleedBlocked { .. })
    ));
    assert!(engine.inspect_foh_isolation().is_clean);

    let wrong_tok = engine.add_cue_bus(foh_bus.clone(), Some("WRONG-TOKEN"));
    assert!(matches!(
        wrong_tok,
        Err(ClickSpecError::FohBleedBlocked { .. })
    ));

    engine.add_cue_bus(foh_bus, Some("LIVE-SAFE-2027"))?;
    let report = engine.inspect_foh_isolation();
    assert!(!report.is_clean);
    assert_eq!(report.offending_buses, vec!["cue_foh_leak".to_owned()]);
    Ok(())
}

#[test]
fn full_lock_requires_override_token_and_blocks_route_changes() -> Result<(), ClickSpecError> {
    let mut engine = setup_basic_engine()?;
    engine.set_cue_bus_safety_lock("cue_drum", CueRouteSafetyLock::FullLocked, None)?;

    let gain_err = engine.set_cue_bus_gain("cue_drum", -3_000);
    assert!(matches!(gain_err, Err(ClickSpecError::CueBusLocked { .. })));

    let reroute_err = engine.set_cue_bus_output_pair("cue_drum", "out_iem", None);
    assert!(matches!(
        reroute_err,
        Err(ClickSpecError::CueBusLocked { .. })
    ));

    let unlock_err =
        engine.set_cue_bus_safety_lock("cue_drum", CueRouteSafetyLock::FohBleedBlocked, None);
    assert!(matches!(
        unlock_err,
        Err(ClickSpecError::SafetyConfirmationRequired { .. })
    ));

    engine.set_cue_bus_safety_lock(
        "cue_drum",
        CueRouteSafetyLock::FohBleedBlocked,
        Some("LIVE-SAFE-2027"),
    )?;
    engine.set_cue_bus_gain("cue_drum", -3_000)?;
    assert_eq!(
        engine.cue_bus("cue_drum").map(|b| b.trim_gain_mdb),
        Some(-3_000)
    );
    Ok(())
}

#[test]
fn deterministic_synth_applies_iem_limiter_mute_and_fade() -> Result<(), ClickSpecError> {
    let config = ClickRenderConfig::new(48_000, 256, 8, -6_000, 32)?;
    let synth = DeterministicClickSynth::new(config);
    let sig = TimeSignature::new(4, 4)?;
    let planner = ClickTimelinePlanner::new(48_000, 12_000, sig)?;
    let pattern = AccentPattern::preset_for(sig);
    let tone = ClickToneProfile::default_live_woodblock("wood_live", "木鱼")?;
    let count_in = CountInSpec {
        mode: CountInMode::Disabled,
        mute_program_during_count_in: false,
        cue_only_routing: true,
        accent_override: None,
    };
    let mut target = BTreeSet::new();
    target.insert("cue_iem".to_owned());

    let events = planner.plan_schedule(
        1,
        1,
        SubdivisionMode::Quarter,
        &pattern,
        &tone,
        &count_in,
        &target,
    )?;
    let mut bus = CueBusConfig::new("cue_iem", "耳返", "out_iem", OutputRole::InEarMonitor)?;
    bus.trim_gain_mdb = 12_000;
    bus.peak_limit_mdb = -6_000;

    let rendered = synth.render_bus_stereo(&events, &bus, 48_000, false);
    assert_eq!(rendered.left.len(), 48_000);
    assert_eq!(rendered.metrics.clipped_samples, 0);
    assert!(rendered.metrics.limiter_engaged_frames > 0);
    assert!(rendered.metrics.peak_mdb <= -5_950);

    bus.muted = true;
    let muted = synth.render_bus_stereo(&events, &bus, 48_000, false);
    assert_eq!(muted.metrics.limiter_engaged_frames, 0);
    assert!(muted.left.iter().all(|s| *s == 0.0));
    Ok(())
}

#[test]
fn song_presets_snapshots_diff_and_undo_redo() -> Result<(), ClickSpecError> {
    let mut engine = setup_basic_engine()?;
    let mut overrides = BTreeMap::new();
    overrides.insert("cue_drum".to_owned(), -2_000);
    overrides.insert("cue_iem".to_owned(), -5_000);

    let sig = TimeSignature::new(4, 4)?;
    let preset = SongClickPreset {
        song_id: "song_01".to_owned(),
        title: "开场曲".to_owned(),
        bpm_centi: 12_800,
        signature: sig,
        subdivision: SubdivisionMode::Eighth,
        accent_pattern: AccentPattern::preset_for(sig),
        count_in: CountInSpec::default_one_bar_cue_only(),
        tone_profile_id: "wood_live".to_owned(),
        bus_send_overrides_mdb: overrides,
    };

    let snap_before = engine.save_snapshot_audit("切换前");
    engine.register_song_preset(preset)?;
    engine.activate_song_preset("song_01")?;
    engine.upsert_routing_edge(CueRoutingEdge {
        source_id: "click_main".to_owned(),
        cue_bus_id: "cue_drum".to_owned(),
        send_gain_mdb: 0,
        pre_fader: true,
        enabled: true,
    })?;

    let snap_after = engine.capture_snapshot("切换后");
    let diff = ClickCueSnapshotDiff::between(&snap_before, &snap_after);
    assert!(!diff.is_empty());
    assert!(
        diff.entries
            .iter()
            .any(|e| e.kind == SnapshotDiffKind::Added)
    );
    assert!(
        diff.entries
            .iter()
            .any(|e| e.kind == SnapshotDiffKind::Modified)
    );

    engine.undo()?;
    engine.undo()?;
    assert_eq!(engine.diagnostic_summary().active_song_id, None);
    engine.redo()?;
    assert_eq!(
        engine.diagnostic_summary().active_song_id.as_deref(),
        Some("song_01")
    );

    let mut tampered = snap_after.clone();
    tampered.checksum = tampered.checksum.wrapping_add(1);
    let restore_err = engine.restore_snapshot(&tampered);
    assert!(matches!(
        restore_err,
        Err(ClickSpecError::SnapshotChecksumMismatch { .. })
    ));

    engine.restore_snapshot(&snap_before)?;
    engine.verify_invariants()?;
    assert_eq!(engine.diagnostic_summary().song_preset_count, 0);
    assert!(engine.diagnostic_summary().foh_isolated);
    Ok(())
}

#[test]
fn error_messages_and_boundary_checks_use_chinese() -> Result<(), ClickSpecError> {
    let engine_err = ClickCueEngine::new("");
    assert!(matches!(
        engine_err,
        Err(ClickSpecError::EmptyIdentifier { .. })
    ));
    if let Err(err) = engine_err {
        assert!(err.to_string().contains("不能为空"));
    }

    let bad_bpm = TempoPoint::new(1, 1, 500, false);
    assert!(matches!(bad_bpm, Err(ClickSpecError::InvalidBpm { .. })));
    if let Err(err) = bad_bpm {
        assert!(err.to_string().contains("无效速度"));
    }

    let bad_cfg = ClickRenderConfig::new(8_000, 256, 8, -6_000, 16);
    assert!(matches!(
        bad_cfg,
        Err(ClickSpecError::InvalidSampleRate { .. })
    ));
    if let Err(err) = bad_cfg {
        assert!(err.to_string().contains("采样率"));
    }
    Ok(())
}
