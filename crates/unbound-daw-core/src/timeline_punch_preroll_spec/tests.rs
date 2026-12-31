use super::*;

#[test]
fn chinese_labels_cover_all_variants() {
    assert_eq!(MonitorMode::Off.label_zh(), "关闭监听");
    assert_eq!(MonitorMode::Auto.label_zh(), "自动监听");
    assert_eq!(MonitorMode::InputOnly.label_zh(), "仅输入监听");
    assert_eq!(MonitorMode::PlaybackOnly.label_zh(), "仅回放监听");

    assert_eq!(PunchMode::AutoPunch.label_zh(), "自动穿插录音");
    assert_eq!(PunchMode::ManualQuickPunch.label_zh(), "手动快速穿插");
    assert_eq!(PunchMode::DestructiveDisabled.label_zh(), "禁用穿插");

    assert_eq!(MonitorSignalSource::ExistingPlayback.label_zh(), "现有回放");
    assert_eq!(MonitorSignalSource::LiveInput.label_zh(), "实时输入");
    assert_eq!(MonitorSignalSource::BlendedMonitor.label_zh(), "混合监听");
    assert_eq!(MonitorSignalSource::Muted.label_zh(), "静音");

    assert_eq!(
        MonitorEventKind::SwitchToPlayback.label_zh(),
        "切至现有回放"
    );
    assert_eq!(
        MonitorEventKind::SwitchToLiveInput.label_zh(),
        "切至实时输入"
    );
    assert_eq!(MonitorEventKind::SwitchToBlended.label_zh(), "切至混合监听");
    assert_eq!(MonitorEventKind::MuteOutput.label_zh(), "静音输出");
    assert_eq!(MonitorEventKind::BeginCapture.label_zh(), "开始采集");
    assert_eq!(MonitorEventKind::EndCapture.label_zh(), "结束采集");
    assert_eq!(MonitorEventKind::ArmTrack.label_zh(), "轨道预备录音");
    assert_eq!(MonitorEventKind::DisarmTrack.label_zh(), "取消轨道预备");
}

#[test]
fn time_signature_and_tempo_conversions() -> Result<(), PunchPrerollError> {
    let tempo = PunchTempoSpec {
        bpm: 120.0,
        ppq: 960,
        time_signature: TimeSignature {
            numerator: 4,
            denominator: 4,
        },
    };
    assert_eq!(tempo.ticks_per_bar()?, 3840);
    assert_eq!(tempo.time_signature.ticks_per_beat(960)?, 960);
    let ticks = tempo.ms_to_ticks(500.0)?;
    assert_eq!(ticks, 960);
    let ms = tempo.ticks_to_ms(960)?;
    assert!((ms - 500.0).abs() < 1e-6);

    let odd_meter = TimeSignature {
        numerator: 7,
        denominator: 8,
    };
    assert_eq!(odd_meter.ticks_per_bar(960)?, 3360);
    assert_eq!(odd_meter.ticks_per_beat(960)?, 480);
    Ok(())
}

#[test]
fn spec_validation_rejects_invalid_inputs_with_chinese_messages() {
    let bad_range = PunchPrerollSpec {
        punch_in_tick: 1000,
        punch_out_tick: 1000,
        ..PunchPrerollSpec::default()
    };
    let err = bad_range.validate().err();
    assert!(err.is_some());
    if let Some(e) = err {
        assert!(e.to_string().contains("穿插区间无效"));
    }

    let bad_preroll = PunchPrerollSpec {
        preroll_bars: 17,
        ..PunchPrerollSpec::default()
    };
    assert_eq!(
        bad_preroll.validate().err(),
        Some(PunchPrerollError::PrerollBarsOutOfRange { bars: 17 })
    );

    let bad_crossfade = PunchPrerollSpec {
        crossfade_ms: 1.0,
        ..PunchPrerollSpec::default()
    };
    assert_eq!(
        bad_crossfade.validate().err(),
        Some(PunchPrerollError::InvalidCrossfadeMs { crossfade_ms: 1.0 })
    );

    let bad_bpm = PunchPrerollSpec {
        tempo: PunchTempoSpec {
            bpm: f64::NAN,
            ..PunchTempoSpec::default()
        },
        ..PunchPrerollSpec::default()
    };
    assert!(bad_bpm.validate().is_err());

    let bad_sig = PunchPrerollSpec {
        tempo: PunchTempoSpec {
            time_signature: TimeSignature {
                numerator: 4,
                denominator: 3,
            },
            ..PunchTempoSpec::default()
        },
        ..PunchPrerollSpec::default()
    };
    assert_eq!(
        bad_sig.validate().err(),
        Some(PunchPrerollError::InvalidTimeSignature {
            numerator: 4,
            denominator: 3,
        })
    );
}

#[test]
fn bounds_clamp_preroll_and_count_in_at_timeline_zero() -> Result<(), PunchPrerollError> {
    let spec = PunchPrerollSpec {
        punch_in_tick: 2000,
        punch_out_tick: 9600,
        preroll_bars: 2,
        postroll_bars: 1,
        count_in_bars: 1,
        pre_handle_ms: 0.0,
        post_handle_ms: 0.0,
        ..PunchPrerollSpec::default()
    };
    let bounds = spec.compute_bounds()?;
    assert_eq!(bounds.preroll_start_tick, 0);
    assert_eq!(bounds.count_in_start_tick, 0);
    assert!(bounds.preroll_clamped_to_zero);
    assert!(bounds.count_in_clamped_to_zero);
    assert_eq!(bounds.postroll_end_tick, 13440);
    assert_eq!(bounds.punch_duration_ticks, 7600);
    Ok(())
}

#[test]
fn build_plan_switches_auto_monitoring_and_skips_unarmed_tracks() -> Result<(), PunchPrerollError> {
    let spec = PunchPrerollSpec {
        punch_in_tick: 15360,
        punch_out_tick: 23040,
        preroll_bars: 2,
        postroll_bars: 1,
        count_in_bars: 0,
        pre_handle_ms: 50.0,
        post_handle_ms: 50.0,
        monitor_mode: MonitorMode::Auto,
        monitor_preroll_live: false,
        monitor_postroll_live: false,
        ..PunchPrerollSpec::default()
    };
    let mut armed = BTreeSet::new();
    armed.insert(1);
    armed.insert(3);
    let plan = build_punch_preroll_plan(&spec, &[3, 2, 1], &armed)?;

    assert_eq!(
        plan.track_sources_during_preroll.get(&1),
        Some(&MonitorSignalSource::ExistingPlayback)
    );
    assert_eq!(
        plan.track_sources_during_punch.get(&1),
        Some(&MonitorSignalSource::LiveInput)
    );
    assert_eq!(
        plan.track_sources_during_postroll.get(&1),
        Some(&MonitorSignalSource::ExistingPlayback)
    );
    assert_eq!(
        plan.track_sources_during_punch.get(&2),
        Some(&MonitorSignalSource::ExistingPlayback)
    );
    assert!(plan.skipped_unarmed_tracks.contains(&2));
    assert!(!plan.skipped_unarmed_tracks.contains(&1));
    assert!(
        plan.events
            .windows(2)
            .all(|pair| (pair[0].tick, pair[0].track_id) <= (pair[1].tick, pair[1].track_id))
    );
    assert!(
        plan.events
            .iter()
            .any(|ev| ev.track_id == 1 && ev.kind == MonitorEventKind::SwitchToLiveInput)
    );
    assert!(
        plan.events
            .iter()
            .any(|ev| ev.track_id == 1 && ev.kind == MonitorEventKind::SwitchToPlayback)
    );
    Ok(())
}

#[test]
fn blended_monitor_sources_during_preroll_and_postroll() {
    assert_eq!(
        resolve_monitor_source(MonitorMode::Auto, PunchPhase::PreRoll, true, true, false),
        MonitorSignalSource::BlendedMonitor
    );
    assert_eq!(
        resolve_monitor_source(MonitorMode::Auto, PunchPhase::PostRoll, true, false, true),
        MonitorSignalSource::BlendedMonitor
    );
    assert_eq!(
        resolve_monitor_source(
            MonitorMode::InputOnly,
            PunchPhase::PreRoll,
            true,
            false,
            false
        ),
        MonitorSignalSource::LiveInput
    );
    assert_eq!(
        resolve_monitor_source(MonitorMode::Off, PunchPhase::Recording, true, false, false),
        MonitorSignalSource::Muted
    );
    assert_eq!(
        resolve_monitor_source(
            MonitorMode::PlaybackOnly,
            PunchPhase::Recording,
            true,
            false,
            false
        ),
        MonitorSignalSource::ExistingPlayback
    );
}

#[test]
fn auto_punch_machine_lifecycle_and_backward_guard() -> Result<(), PunchPrerollError> {
    let spec = PunchPrerollSpec {
        punch_mode: PunchMode::AutoPunch,
        punch_in_tick: 15360,
        punch_out_tick: 23040,
        preroll_bars: 2,
        postroll_bars: 1,
        count_in_bars: 1,
        monitor_mode: MonitorMode::Auto,
        ..PunchPrerollSpec::default()
    };
    let mut machine = PunchPrerollMachine::new(spec)?;
    machine.set_track_armed(10, true)?;
    assert_eq!(machine.start()?, PunchPhase::CountIn);

    let ev_preroll = machine.advance_to(7680)?;
    assert_eq!(machine.phase(), PunchPhase::PreRoll);
    assert!(ev_preroll.is_empty());

    let ev_rec = machine.advance_to(15360)?;
    assert_eq!(machine.phase(), PunchPhase::Recording);
    assert!(
        ev_rec
            .iter()
            .any(|ev| ev.kind == MonitorEventKind::SwitchToLiveInput)
    );
    assert_eq!(
        machine.track_states().get(&10).map(|s| s.active_source),
        Some(MonitorSignalSource::LiveInput)
    );

    let backward = machine.advance_to(15000);
    assert_eq!(
        backward.err(),
        Some(PunchPrerollError::PlayheadMovedBackward {
            current_tick: 15360,
            requested_tick: 15000,
        })
    );

    let ev_post = machine.advance_to(23040)?;
    assert_eq!(machine.phase(), PunchPhase::PostRoll);
    assert!(
        ev_post
            .iter()
            .any(|ev| ev.kind == MonitorEventKind::SwitchToPlayback)
    );

    let _ = machine.advance_to(26880)?;
    assert_eq!(machine.phase(), PunchPhase::Completed);
    assert_eq!(
        machine.transition_log(),
        &[
            PunchPhase::Idle,
            PunchPhase::CountIn,
            PunchPhase::PreRoll,
            PunchPhase::Recording,
            PunchPhase::PostRoll,
            PunchPhase::Completed,
        ]
    );
    Ok(())
}

#[test]
fn manual_quick_punch_and_cancel_reset() -> Result<(), PunchPrerollError> {
    let spec = PunchPrerollSpec {
        punch_mode: PunchMode::ManualQuickPunch,
        punch_in_tick: 7680,
        punch_out_tick: 15360,
        preroll_bars: 1,
        postroll_bars: 1,
        count_in_bars: 0,
        monitor_mode: MonitorMode::Auto,
        ..PunchPrerollSpec::default()
    };
    let mut machine = PunchPrerollMachine::new(spec)?;
    machine.set_track_armed(7, true)?;
    assert_eq!(machine.start()?, PunchPhase::PreRoll);

    let _ = machine.advance_to(7680)?;
    assert_eq!(machine.phase(), PunchPhase::ArmedWaitingPunch);

    let punch_in_events = machine.manual_punch_in(8000)?;
    assert_eq!(machine.phase(), PunchPhase::Recording);
    assert!(
        punch_in_events
            .iter()
            .any(|ev| ev.kind == MonitorEventKind::BeginCapture)
    );

    let punch_out_events = machine.manual_punch_out(12000)?;
    assert_eq!(machine.phase(), PunchPhase::PostRoll);
    assert!(
        punch_out_events
            .iter()
            .any(|ev| ev.kind == MonitorEventKind::EndCapture)
    );

    let _ = machine.cancel();
    assert_eq!(machine.phase(), PunchPhase::Cancelled);

    machine.reset();
    assert_eq!(machine.phase(), PunchPhase::Idle);
    assert_eq!(
        machine.playhead_tick(),
        machine.bounds().count_in_start_tick
    );
    Ok(())
}

#[test]
fn disabled_punch_mode_is_rejected() {
    let spec = PunchPrerollSpec {
        punch_mode: PunchMode::DestructiveDisabled,
        ..PunchPrerollSpec::default()
    };
    assert_eq!(
        PunchPrerollMachine::new(spec).err(),
        Some(PunchPrerollError::PunchDisabled)
    );
    let armed = BTreeSet::new();
    assert_eq!(
        build_punch_preroll_plan(&spec, &[1], &armed).err(),
        Some(PunchPrerollError::PunchDisabled)
    );
}
