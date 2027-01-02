use super::*;

fn build_standard_project() -> Result<TimelineJumpProjectSpec, JumpQuantizeSpecError> {
    let mut spec = TimelineJumpProjectSpec::default();
    spec.add_marker(TimelineMarker {
        id: MarkerId(1),
        name_zh: String::from("前奏起点"),
        tick: 0,
        kind: MarkerKind::SectionStart,
        color_token_index: 1,
    })?;
    spec.add_marker(TimelineMarker {
        id: MarkerId(2),
        name_zh: String::from("副歌爆发"),
        tick: 15_360,
        kind: MarkerKind::LiveTrigger,
        color_token_index: 3,
    })?;
    spec.add_marker(TimelineMarker {
        id: MarkerId(3),
        name_zh: String::from("桥段过渡"),
        tick: 30_720,
        kind: MarkerKind::Rehearsal,
        color_token_index: 5,
    })?;
    spec.add_region(TimelineRegion {
        id: RegionId(10),
        name_zh: String::from("主歌甲"),
        start_tick: 0,
        end_tick: 15_360,
        preferred_loop: false,
        entry_quantize_override: None,
    })?;
    spec.add_region(TimelineRegion {
        id: RegionId(20),
        name_zh: String::from("副歌甲"),
        start_tick: 15_360,
        end_tick: 30_720,
        preferred_loop: true,
        entry_quantize_override: None,
    })?;
    spec.add_region(TimelineRegion {
        id: RegionId(30),
        name_zh: String::from("尾声段"),
        start_tick: 30_720,
        end_tick: 38_400,
        preferred_loop: false,
        entry_quantize_override: None,
    })?;
    Ok(spec)
}

#[test]
fn test_quantize_boundaries_and_time_signature_changes() -> Result<(), String> {
    let grid = MusicalGridSpec {
        ppq: 960,
        sample_rate_hz: 48_000,
        tempo_bpm: 120.0,
        base_signature: TimeSignature {
            numerator: 4,
            denominator: 4,
        },
        signature_changes: vec![TimeSignatureChange {
            at_tick: 7_680,
            signature: TimeSignature {
                numerator: 3,
                denominator: 4,
            },
        }],
    };
    grid.validate().map_err(|e| e.to_string())?;

    assert_eq!(
        grid.next_beat_boundary(100).map_err(|e| e.to_string())?,
        960
    );
    assert_eq!(
        grid.next_bar_boundary(100).map_err(|e| e.to_string())?,
        3_840
    );
    assert_eq!(
        grid.next_subdivision_boundary(100, 4)
            .map_err(|e| e.to_string())?,
        240
    );
    assert_eq!(
        grid.next_bar_boundary(7_700).map_err(|e| e.to_string())?,
        10_560
    );
    assert_eq!(
        grid.next_multi_bar_boundary(7_700, 2)
            .map_err(|e| e.to_string())?,
        13_440
    );
    assert!((grid.ticks_to_ms(960) - 500.0).abs() < 1e-6);
    assert_eq!(grid.ms_to_samples(10.0), 480);
    Ok(())
}

#[test]
fn test_immediate_beat_bar_and_region_end_jump_scheduling() -> Result<(), String> {
    let spec = build_standard_project().map_err(|e| e.to_string())?;
    let mut scheduler = TimelineJumpScheduler::new(spec).map_err(|e| e.to_string())?;

    scheduler.set_playhead(1_000);
    let decision = scheduler
        .submit_jump(JumpRequest {
            request_id: JumpRequestId(1),
            submitted_at_tick: 1_000,
            target: JumpTarget::Marker(MarkerId(2)),
            quantize: JumpQuantizeMode::Bar,
            override_policy: JumpQueueOverridePolicy::ReplacePending,
            preserve_phase_offset: false,
        })
        .map_err(|e| e.to_string())?;

    match decision {
        QueueDecision::Accepted(scheduled) => {
            assert_eq!(scheduled.trigger_tick, 3_840);
            assert_eq!(scheduled.resolved_destination_tick, 15_360);
        }
        other => return Err(format!("预期返回已接受调度，实际为 {:?}", other)),
    }

    let events = scheduler.advance_by(3_000).map_err(|e| e.to_string())?;
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].from_tick, 3_840);
    assert_eq!(events[0].to_tick, 15_360);
    assert_eq!(scheduler.playhead_tick(), 15_520);

    let region_end_decision = scheduler
        .submit_jump(JumpRequest {
            request_id: JumpRequestId(2),
            submitted_at_tick: 15_520,
            target: JumpTarget::RegionStart(RegionId(30)),
            quantize: JumpQuantizeMode::RegionEnd,
            override_policy: JumpQueueOverridePolicy::ReplacePending,
            preserve_phase_offset: false,
        })
        .map_err(|e| e.to_string())?;

    match region_end_decision {
        QueueDecision::Accepted(scheduled) => {
            assert_eq!(scheduled.trigger_tick, 30_720);
            assert_eq!(scheduled.resolved_destination_tick, 30_720);
        }
        other => return Err(format!("预期返回区间末尾调度，实际为 {:?}", other)),
    }

    let imm = scheduler
        .submit_jump(JumpRequest {
            request_id: JumpRequestId(3),
            submitted_at_tick: 15_520,
            target: JumpTarget::Marker(MarkerId(1)),
            quantize: JumpQuantizeMode::Immediate,
            override_policy: JumpQueueOverridePolicy::ImmediatePreempt,
            preserve_phase_offset: false,
        })
        .map_err(|e| e.to_string())?;
    match imm {
        QueueDecision::Accepted(scheduled) => {
            assert!(scheduled.replaced_previous);
            assert_eq!(scheduled.trigger_tick, 15_520);
        }
        other => return Err(format!("预期返回立即抢占调度，实际为 {:?}", other)),
    }

    let imm_events = scheduler.advance_by(0).map_err(|e| e.to_string())?;
    assert_eq!(imm_events.len(), 1);
    assert_eq!(scheduler.playhead_tick(), 0);
    Ok(())
}

#[test]
fn test_queue_override_policies_and_fifo_chain() -> Result<(), String> {
    let spec = build_standard_project().map_err(|e| e.to_string())?;
    let mut scheduler = TimelineJumpScheduler::new(spec).map_err(|e| e.to_string())?;
    scheduler.set_playhead(500);

    let first = scheduler
        .submit_jump(JumpRequest {
            request_id: JumpRequestId(10),
            submitted_at_tick: 500,
            target: JumpTarget::Marker(MarkerId(2)),
            quantize: JumpQuantizeMode::Bar,
            override_policy: JumpQueueOverridePolicy::ReplacePending,
            preserve_phase_offset: false,
        })
        .map_err(|e| e.to_string())?;
    assert!(matches!(first, QueueDecision::Accepted(_)));

    let kept = scheduler
        .submit_jump(JumpRequest {
            request_id: JumpRequestId(11),
            submitted_at_tick: 600,
            target: JumpTarget::Marker(MarkerId(3)),
            quantize: JumpQuantizeMode::Bar,
            override_policy: JumpQueueOverridePolicy::KeepExisting,
            preserve_phase_offset: false,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(
        kept,
        QueueDecision::KeptExisting {
            existing_request_id: JumpRequestId(10),
            ignored_request_id: JumpRequestId(11),
        }
    );

    let cancelled = scheduler
        .submit_jump(JumpRequest {
            request_id: JumpRequestId(12),
            submitted_at_tick: 700,
            target: JumpTarget::Marker(MarkerId(2)),
            quantize: JumpQuantizeMode::Bar,
            override_policy: JumpQueueOverridePolicy::CancelIfSameTarget,
            preserve_phase_offset: false,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(
        cancelled,
        QueueDecision::CancelledSameTarget {
            cancelled_request_id: JumpRequestId(10),
        }
    );
    assert!(scheduler.pending_jump().is_none());

    let q1 = scheduler
        .submit_jump(JumpRequest {
            request_id: JumpRequestId(20),
            submitted_at_tick: 800,
            target: JumpTarget::Marker(MarkerId(2)),
            quantize: JumpQuantizeMode::Beat,
            override_policy: JumpQueueOverridePolicy::QueueFifo,
            preserve_phase_offset: false,
        })
        .map_err(|e| e.to_string())?;
    assert!(matches!(q1, QueueDecision::Accepted(_)));

    let q2 = scheduler
        .submit_jump(JumpRequest {
            request_id: JumpRequestId(21),
            submitted_at_tick: 800,
            target: JumpTarget::Marker(MarkerId(3)),
            quantize: JumpQuantizeMode::Beat,
            override_policy: JumpQueueOverridePolicy::QueueFifo,
            preserve_phase_offset: false,
        })
        .map_err(|e| e.to_string())?;
    assert!(matches!(q2, QueueDecision::QueuedFifo { position: 1, .. }));

    let events = scheduler.advance_by(500).map_err(|e| e.to_string())?;
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].to_tick, 15_360);
    assert_eq!(events[1].to_tick, 30_720);
    Ok(())
}

#[test]
fn test_arranger_chain_expansion_and_playback_progression() -> Result<(), String> {
    let mut spec = build_standard_project().map_err(|e| e.to_string())?;
    spec.arranger_chain = Some(ArrangerChainSpec {
        entries: vec![
            ArrangerEntry {
                id: ArrangerEntryId(1),
                region_id: RegionId(10),
                repeat_count: 1,
                enabled: true,
                transition_quantize: JumpQuantizeMode::RegionEnd,
            },
            ArrangerEntry {
                id: ArrangerEntryId(2),
                region_id: RegionId(20),
                repeat_count: 2,
                enabled: true,
                transition_quantize: JumpQuantizeMode::RegionEnd,
            },
            ArrangerEntry {
                id: ArrangerEntryId(3),
                region_id: RegionId(30),
                repeat_count: 1,
                enabled: false,
                transition_quantize: JumpQuantizeMode::RegionEnd,
            },
        ],
        loop_chain: true,
        max_expansion_steps: 32,
    });

    let report = expand_arranger_chain(
        spec.arranger_chain
            .as_ref()
            .ok_or_else(|| String::from("缺少播放列表配置"))?,
        &spec.regions,
        &spec.grid,
    )
    .map_err(|e| e.to_string())?;

    assert_eq!(report.steps.len(), 3);
    assert_eq!(report.skipped_entries, vec![ArrangerEntryId(3)]);
    assert_eq!(report.total_duration_ticks, 46_080);
    assert_eq!(report.steps[1].repeat_iteration, 1);
    assert_eq!(report.steps[2].repeat_iteration, 2);

    let mut scheduler = TimelineJumpScheduler::new(spec).map_err(|e| e.to_string())?;
    let events = scheduler.advance_by(46_500).map_err(|e| e.to_string())?;
    assert_eq!(events.len(), 3);
    assert_eq!(events[0].reason, JumpExecutionReason::ArrangerChainAdvance);
    assert_eq!(events[0].to_tick, 15_360);
    assert_eq!(events[1].reason, JumpExecutionReason::ArrangerChainAdvance);
    assert_eq!(events[1].to_tick, 15_360);
    assert_eq!(events[2].reason, JumpExecutionReason::ArrangerChainLoopWrap);
    assert_eq!(events[2].to_tick, 0);
    assert_eq!(scheduler.playhead_tick(), 420);
    Ok(())
}

#[test]
fn test_loop_region_boundary_seamless_wrap_and_policies() -> Result<(), String> {
    let mut spec = build_standard_project().map_err(|e| e.to_string())?;
    spec.loop_region = Some(LoopRegionSpec {
        enabled: true,
        start_tick: 15_360,
        end_tick: 19_200,
        boundary_policy: LoopBoundaryPolicy::BreakLoopOnExternalJump,
    });

    let mut scheduler = TimelineJumpScheduler::new(spec).map_err(|e| e.to_string())?;
    scheduler.set_playhead(15_360);
    let wrap_events = scheduler.advance_by(8_000).map_err(|e| e.to_string())?;
    assert_eq!(wrap_events.len(), 2);
    assert_eq!(wrap_events[0].reason, JumpExecutionReason::LoopBoundaryWrap);
    assert_eq!(wrap_events[0].from_tick, 19_200);
    assert_eq!(wrap_events[0].to_tick, 15_360);
    assert_eq!(scheduler.playhead_tick(), 15_680);

    let _ = scheduler
        .submit_jump(JumpRequest {
            request_id: JumpRequestId(99),
            submitted_at_tick: 15_680,
            target: JumpTarget::Marker(MarkerId(3)),
            quantize: JumpQuantizeMode::Beat,
            override_policy: JumpQueueOverridePolicy::ReplacePending,
            preserve_phase_offset: false,
        })
        .map_err(|e| e.to_string())?;

    let break_events = scheduler.advance_by(1_000).map_err(|e| e.to_string())?;
    assert_eq!(break_events.len(), 1);
    assert!(break_events[0].loop_unlocked);
    assert!(!scheduler.is_loop_enabled());
    assert_eq!(break_events[0].to_tick, 30_720);

    let mut finish_spec = build_standard_project().map_err(|e| e.to_string())?;
    finish_spec.loop_region = Some(LoopRegionSpec {
        enabled: true,
        start_tick: 15_360,
        end_tick: 19_200,
        boundary_policy: LoopBoundaryPolicy::FinishCurrentLoopThenJump,
    });
    let mut finish_sched = TimelineJumpScheduler::new(finish_spec).map_err(|e| e.to_string())?;
    finish_sched.set_playhead(16_000);
    let decision = finish_sched
        .submit_jump(JumpRequest {
            request_id: JumpRequestId(100),
            submitted_at_tick: 16_000,
            target: JumpTarget::Marker(MarkerId(3)),
            quantize: JumpQuantizeMode::Beat,
            override_policy: JumpQueueOverridePolicy::ReplacePending,
            preserve_phase_offset: false,
        })
        .map_err(|e| e.to_string())?;
    match decision {
        QueueDecision::Accepted(s) => assert_eq!(s.trigger_tick, 19_200),
        other => return Err(format!("预期延后至循环末尾触发，实际为 {:?}", other)),
    }
    Ok(())
}

#[test]
fn test_midi_note_off_guard_and_channel_resets() -> Result<(), String> {
    let notes = vec![
        ActiveMidiNote {
            track_id: TrackId(2),
            channel: 0,
            pitch: 64,
            velocity: 100,
            start_tick: 1_000,
            sustain_held: true,
        },
        ActiveMidiNote {
            track_id: TrackId(1),
            channel: 0,
            pitch: 60,
            velocity: 96,
            start_tick: 900,
            sustain_held: false,
        },
        ActiveMidiNote {
            track_id: TrackId(1),
            channel: 0,
            pitch: 60,
            velocity: 80,
            start_tick: 950,
            sustain_held: false,
        },
        ActiveMidiNote {
            track_id: TrackId(1),
            channel: 0,
            pitch: 72,
            velocity: 90,
            start_tick: 5_000,
            sustain_held: false,
        },
    ];

    let policy = MidiJumpGuardPolicy {
        pre_jump_margin_ticks: 8,
        emit_sustain_pedal_reset: true,
        emit_pitch_bend_center: true,
        emit_all_notes_off_fallback: true,
        release_velocity: 64,
    };

    let report = build_midi_jump_guard_plan(&notes, policy, 960, 3_840, 15_360)
        .map_err(|e| e.to_string())?;
    assert_eq!(report.closed_note_count, 2);
    assert_eq!(report.reset_channel_count, 2);
    assert!(report.events.iter().all(|e| e.emit_at_tick == 3_832));
    assert_eq!(report.events[0].track_id, TrackId(1));
    assert!(report.events.iter().any(|e| {
        e.track_id == TrackId(2)
            && e.kind
                == MidiProtectionEventKind::ControlChange {
                    controller: 64,
                    value: 0,
                }
    }));
    Ok(())
}

#[test]
fn test_micro_crossfade_validation_clamping_and_equal_power() -> Result<(), String> {
    let grid = MusicalGridSpec::default();
    let spec = MicroCrossfadeSpec {
        duration_ms: 12.0,
        curve: MicroCrossfadeCurve::EqualPower,
        pre_roll_ratio: 0.5,
        zero_crossing_snap: true,
        clamp_to_half_segment: true,
    };

    let valid = validate_micro_crossfade(spec, &grid, Some(1_920), Some(1_920))
        .map_err(|e| e.to_string())?;
    assert!(!valid.clamped);
    assert_eq!(valid.duration_samples, 576);
    assert_eq!(valid.pre_roll_samples, 288);
    assert_eq!(valid.post_roll_samples, 288);
    assert!(valid.max_energy_deviation < 1e-12);

    let clamped =
        validate_micro_crossfade(spec, &grid, Some(16), Some(1_920)).map_err(|e| e.to_string())?;
    assert!(clamped.clamped);
    assert!(clamped.effective_ms < 12.0);

    let strict_spec = MicroCrossfadeSpec {
        clamp_to_half_segment: false,
        ..spec
    };
    let err = validate_micro_crossfade(strict_spec, &grid, Some(16), Some(1_920));
    assert!(matches!(
        err,
        Err(JumpQuantizeSpecError::CrossfadeExceedsHalfSegment { .. })
    ));

    let bad_nan = validate_micro_crossfade(
        MicroCrossfadeSpec {
            duration_ms: f64::NAN,
            ..spec
        },
        &grid,
        None,
        None,
    );
    assert!(matches!(
        bad_nan,
        Err(JumpQuantizeSpecError::NonFiniteCrossfadeParameter(_))
    ));
    Ok(())
}

#[test]
fn test_scheduler_audit_report_determinism_and_chinese_errors() -> Result<(), String> {
    let spec_a = build_standard_project().map_err(|e| e.to_string())?;
    let spec_b = spec_a.clone();
    let mut sched_a = TimelineJumpScheduler::new(spec_a).map_err(|e| e.to_string())?;
    let mut sched_b = TimelineJumpScheduler::new(spec_b).map_err(|e| e.to_string())?;

    let note = ActiveMidiNote {
        track_id: TrackId(7),
        channel: 1,
        pitch: 67,
        velocity: 110,
        start_tick: 120,
        sustain_held: true,
    };
    sched_a
        .register_active_note(note)
        .map_err(|e| e.to_string())?;
    sched_b
        .register_active_note(note)
        .map_err(|e| e.to_string())?;

    let req = JumpRequest {
        request_id: JumpRequestId(77),
        submitted_at_tick: 480,
        target: JumpTarget::Marker(MarkerId(2)),
        quantize: JumpQuantizeMode::Bar,
        override_policy: JumpQueueOverridePolicy::ReplacePending,
        preserve_phase_offset: true,
    };
    let _ = sched_a.submit_jump(req).map_err(|e| e.to_string())?;
    let _ = sched_b.submit_jump(req).map_err(|e| e.to_string())?;

    let _ = sched_a.advance_to(4_000).map_err(|e| e.to_string())?;
    let _ = sched_b.advance_to(4_000).map_err(|e| e.to_string())?;

    let report_a = sched_a.audit_report();
    let report_b = sched_b.audit_report();
    assert_eq!(report_a.digest_fnv1a, report_b.digest_fnv1a);
    assert_eq!(report_a.executed_jump_count, 1);
    assert_eq!(report_a.total_closed_midi_notes, 1);
    assert!(report_a.summary_zh.contains("当前播放头"));

    let missing_err = sched_a.submit_jump(JumpRequest {
        request_id: JumpRequestId(88),
        submitted_at_tick: 4_000,
        target: JumpTarget::Marker(MarkerId(999)),
        quantize: JumpQuantizeMode::Bar,
        override_policy: JumpQueueOverridePolicy::ReplacePending,
        preserve_phase_offset: false,
    });
    match missing_err {
        Err(err) => {
            let msg = err.to_string();
            assert!(msg.contains("找不到目标标记点编号"));
        }
        Ok(_) => return Err(String::from("预期返回缺失标记点错误")),
    }
    Ok(())
}
