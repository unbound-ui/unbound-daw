use std::collections::BTreeSet;

use super::*;

fn build_standard_coordinator(initial_rate_hz: u32) -> Result<LiveSwitchCoordinator, String> {
    let mut coord = LiveSwitchCoordinator::new(initial_rate_hz, BarrierBudget::default())
        .map_err(|e| e.to_string())?;
    let nodes = vec![
        DspNodeRegistration {
            node_id: "master_lpf".to_string(),
            spec: DspNodeSpec::BiquadLowPass {
                cutoff_hz: 12_000.0,
                q_factor: 0.707,
            },
            nyquist_policy: NyquistClampPolicy::ClampToSafeRatio,
        },
        DspNodeRegistration {
            node_id: "rumble_hpf".to_string(),
            spec: DspNodeSpec::BiquadHighPass {
                cutoff_hz: 40.0,
                q_factor: 0.707,
            },
            nyquist_policy: NyquistClampPolicy::RejectSwitch,
        },
        DspNodeRegistration {
            node_id: "presence_eq".to_string(),
            spec: DspNodeSpec::BiquadPeakingEq {
                center_hz: 3_200.0,
                q_factor: 1.2,
                gain_db: 3.0,
            },
            nyquist_policy: NyquistClampPolicy::ClampToSafeRatio,
        },
        DspNodeRegistration {
            node_id: "gain_smoother".to_string(),
            spec: DspNodeSpec::OnePoleSmoother {
                time_constant_ms: 5.0,
            },
            nyquist_policy: NyquistClampPolicy::RejectSwitch,
        },
        DspNodeRegistration {
            node_id: "slap_delay".to_string(),
            spec: DspNodeSpec::DelayLine {
                delay_ms: 25.0,
                max_capacity_frames: 8_192,
            },
            nyquist_policy: NyquistClampPolicy::RejectSwitch,
        },
        DspNodeRegistration {
            node_id: "bus_comp_env".to_string(),
            spec: DspNodeSpec::DynamicsEnvelope {
                attack_ms: 10.0,
                release_ms: 120.0,
            },
            nyquist_policy: NyquistClampPolicy::RejectSwitch,
        },
        DspNodeRegistration {
            node_id: "disk_resampler".to_string(),
            spec: DspNodeSpec::ResamplerBridge {
                source_stream_rate_hz: 48_000,
                sinc_taps: 32,
            },
            nyquist_policy: NyquistClampPolicy::RejectSwitch,
        },
    ];
    for node in nodes {
        coord.register_dsp_node(node).map_err(|e| e.to_string())?;
    }

    let buffers = vec![
        AudioBufferRegistration {
            buffer_id: "main_ring".to_string(),
            kind: AudioBufferKind::RingBuffer,
            channels: 2,
            bytes_per_sample: 4,
            capacity_frames: 1_024,
            pending_frames: 256,
            drain_policy: BufferDrainPolicy::DrainToEmpty,
            requires_dc_clear: true,
        },
        AudioBufferRegistration {
            buffer_id: "reverb_conv".to_string(),
            kind: AudioBufferKind::ConvolutionPartition,
            channels: 2,
            bytes_per_sample: 4,
            capacity_frames: 2_048,
            pending_frames: 512,
            drain_policy: BufferDrainPolicy::ReallocateAndZero,
            requires_dc_clear: true,
        },
        AudioBufferRegistration {
            buffer_id: "limiter_lookahead".to_string(),
            kind: AudioBufferKind::LookaheadQueue,
            channels: 2,
            bytes_per_sample: 4,
            capacity_frames: 512,
            pending_frames: 128,
            drain_policy: BufferDrainPolicy::ZeroFill,
            requires_dc_clear: true,
        },
        AudioBufferRegistration {
            buffer_id: "delay_hist".to_string(),
            kind: AudioBufferKind::DelayHistory,
            channels: 2,
            bytes_per_sample: 4,
            capacity_frames: 4_096,
            pending_frames: 64,
            drain_policy: BufferDrainPolicy::ResampleCarryover,
            requires_dc_clear: false,
        },
        AudioBufferRegistration {
            buffer_id: "fft_window".to_string(),
            kind: AudioBufferKind::FftOverlapWindow,
            channels: 2,
            bytes_per_sample: 4,
            capacity_frames: 1_024,
            pending_frames: 0,
            drain_policy: BufferDrainPolicy::ZeroFill,
            requires_dc_clear: true,
        },
        AudioBufferRegistration {
            buffer_id: "sidechain_bus".to_string(),
            kind: AudioBufferKind::PluginSidechain,
            channels: 2,
            bytes_per_sample: 4,
            capacity_frames: 512,
            pending_frames: 32,
            drain_policy: BufferDrainPolicy::ZeroFill,
            requires_dc_clear: true,
        },
    ];
    for buffer in buffers {
        coord.register_buffer(buffer).map_err(|e| e.to_string())?;
    }
    Ok(coord)
}

fn ack_all_default_participants(
    coord: &mut LiveSwitchCoordinator,
    epoch: u64,
) -> Result<(), String> {
    let all = [
        BarrierParticipantKind::AudioCallbackThread,
        BarrierParticipantKind::DspWorkerPool,
        BarrierParticipantKind::DiskStreamReader,
        BarrierParticipantKind::MidiClockSync,
        BarrierParticipantKind::PluginHostBridge,
    ];
    for (idx, participant) in all.into_iter().enumerate() {
        coord
            .acknowledge_barrier(BarrierAckRecord {
                participant,
                epoch,
                quiescent_frame: 48_000 + idx as u64,
                pending_frames_after_quiesce: 0,
            })
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[test]
fn test_full_live_switch_48k_to_96k_lifecycle_and_audit() -> Result<(), String> {
    let mut coord = build_standard_coordinator(StandardSampleRate::Hz48000.as_hz())?;
    assert_eq!(
        StandardSampleRate::from_hz(48_000),
        Some(StandardSampleRate::Hz48000)
    );
    assert_eq!(
        StandardSampleRate::from_hz(44_100),
        Some(StandardSampleRate::Hz44100)
    );
    assert_eq!(
        StandardSampleRate::from_hz(88_200),
        Some(StandardSampleRate::Hz88200)
    );
    assert_eq!(
        StandardSampleRate::from_hz(96_000),
        Some(StandardSampleRate::Hz96000)
    );
    assert_eq!(
        StandardSampleRate::from_hz(176_400),
        Some(StandardSampleRate::Hz176400)
    );
    assert_eq!(
        StandardSampleRate::from_hz(192_000),
        Some(StandardSampleRate::Hz192000)
    );
    assert_eq!(StandardSampleRate::from_hz(12_345), None);
    assert_eq!(coord.active_rate_hz(), 48_000);
    assert_eq!(coord.phase(), LiveSwitchPhase::Idle);

    let epoch = coord
        .begin_switch(
            StandardSampleRate::Hz96000.as_hz(),
            FadeCurveKind::EqualPowerCosine,
            true,
        )
        .map_err(|e| e.to_string())?;
    assert_eq!(epoch, 1);
    assert_eq!(coord.epoch(), 1);
    assert_eq!(coord.pending_target_rate_hz(), Some(96_000));
    assert_eq!(coord.phase(), LiveSwitchPhase::FadeOutPending);

    let fade_spec = coord
        .active_fade_spec()
        .cloned()
        .ok_or_else(|| "缺少淡变规格".to_string())?;
    assert_eq!(fade_spec.fade_out_frames, 384);
    assert_eq!(fade_spec.fade_in_frames, 768);
    assert!(fade_spec.zero_crossing_aligned);
    assert!((fade_spec.gain_at_step(0, 384, true) - 1.0).abs() < 1.0e-9);
    assert!(fade_spec.gain_at_step(384, 384, true).abs() < 1.0e-9);
    assert!(fade_spec.gain_at_step(0, 768, false).abs() < 1.0e-9);
    assert!((fade_spec.gain_at_step(768, 768, false) - 1.0).abs() < 1.0e-9);

    coord.complete_fade_out(epoch).map_err(|e| e.to_string())?;
    assert_eq!(coord.phase(), LiveSwitchPhase::BarrierQuiescing);
    assert!(!coord.is_barrier_sealed());

    ack_all_default_participants(&mut coord, epoch)?;
    assert!(coord.is_barrier_sealed());
    coord.advance_to_drain(epoch).map_err(|e| e.to_string())?;
    assert_eq!(coord.phase(), LiveSwitchPhase::DrainingBuffers);

    let drain = coord
        .execute_buffer_drain(epoch, None)
        .map_err(|e| e.to_string())?;
    assert_eq!(drain.total_drained_frames, 256 + 512 + 128 + 64 + 32);
    assert_eq!(drain.outcomes.len(), 6);
    assert!(drain.total_memory_delta_bytes > 0);
    assert!(coord.last_drain_summary().is_some());
    assert_eq!(coord.phase(), LiveSwitchPhase::RecalculatingDsp);

    let bank = coord
        .recalculate_dsp_coefficients(epoch)
        .map_err(|e| e.to_string())?;
    assert_eq!(bank.sample_rate_hz, 96_000);
    assert_eq!(bank.entries.len(), 7);
    assert!(bank.clamped_nodes.is_empty());
    assert!(bank.bypassed_nodes.is_empty());
    assert!(coord.staged_bank().is_some());

    match bank.entries.get("slap_delay") {
        Some(ComputedDspCoefficients::Delay { delay_frames, .. }) => {
            assert_eq!(*delay_frames, 2_400);
        }
        _ => return Err("延迟线系数类型不匹配".to_string()),
    }
    match bank.entries.get("disk_resampler") {
        Some(ComputedDspCoefficients::Resampler {
            ratio,
            phase_step,
            sinc_taps,
        }) => {
            assert!((*ratio - 0.5).abs() < 1.0e-9);
            assert!((*phase_step - 0.5).abs() < 1.0e-9);
            assert_eq!(*sinc_taps, 32);
        }
        _ => return Err("重采样系数类型不匹配".to_string()),
    }

    coord.commit_switch(epoch).map_err(|e| e.to_string())?;
    assert_eq!(coord.active_rate_hz(), 96_000);
    assert_eq!(coord.active_bank().sample_rate_hz, 96_000);
    assert!(coord.staged_bank().is_none());
    assert_eq!(coord.phase(), LiveSwitchPhase::FadeInPending);

    let report = coord.complete_fade_in(epoch).map_err(|e| e.to_string())?;
    assert_eq!(report.final_phase, LiveSwitchPhase::Idle);
    assert_eq!(report.source_rate_hz, 48_000);
    assert_eq!(report.target_rate_hz, 96_000);
    assert_eq!(report.barrier_participants_acked, 5);
    assert_eq!(report.recalculated_nodes, 7);
    assert_eq!(report.drained_buffers, 6);
    assert!(report.summary_zh.contains("48000赫兹至96000赫兹"));
    assert!(!coord.diagnostics().is_empty());
    Ok(())
}

#[test]
fn test_barrier_quorum_incomplete_and_timeout_rollback() -> Result<(), String> {
    let budget = BarrierBudget {
        max_fade_out_ms: 4,
        max_fade_in_ms: 4,
        max_quiesce_cycles: 2,
        max_total_latency_us: 20_000,
        max_allowed_xruns: 0,
    };
    let mut coord = LiveSwitchCoordinator::new(48_000, budget).map_err(|e| e.to_string())?;
    let epoch = coord
        .begin_switch(44_100, FadeCurveKind::Linear, false)
        .map_err(|e| e.to_string())?;
    coord.complete_fade_out(epoch).map_err(|e| e.to_string())?;

    coord
        .acknowledge_barrier(BarrierAckRecord {
            participant: BarrierParticipantKind::AudioCallbackThread,
            epoch,
            quiescent_frame: 1_024,
            pending_frames_after_quiesce: 0,
        })
        .map_err(|e| e.to_string())?;

    match coord.advance_to_drain(epoch) {
        Err(LiveSwitchError::BarrierIncomplete { missing }) => {
            assert_eq!(missing.len(), 4);
            assert!(missing.contains(&BarrierParticipantKind::PluginHostBridge));
        }
        other => return Err(format!("未触发屏障缺失错误：{:?}", other)),
    }

    coord.tick_quiesce_cycle(epoch).map_err(|e| e.to_string())?;
    coord.tick_quiesce_cycle(epoch).map_err(|e| e.to_string())?;
    match coord.tick_quiesce_cycle(epoch) {
        Err(LiveSwitchError::BarrierQuiesceTimeout {
            cycles_elapsed,
            limit,
        }) => {
            assert_eq!(cycles_elapsed, 3);
            assert_eq!(limit, 2);
        }
        other => return Err(format!("未触发静默超时错误：{:?}", other)),
    }

    coord
        .rollback_switch(epoch, "插件宿主未在预算周期内确认静默")
        .map_err(|e| e.to_string())?;
    assert_eq!(coord.phase(), LiveSwitchPhase::RolledBack);
    assert_eq!(coord.active_rate_hz(), 48_000);
    assert_eq!(coord.pending_target_rate_hz(), None);

    let next_epoch = coord
        .begin_switch(96_000, FadeCurveKind::RaisedCosineHann, true)
        .map_err(|e| e.to_string())?;
    assert_eq!(next_epoch, 2);
    Ok(())
}

#[test]
fn test_stale_epoch_and_illegal_phase_transitions_rejected() -> Result<(), String> {
    let mut coord = build_standard_coordinator(48_000)?;
    assert!(matches!(
        coord.rollback_switch(0, "空闲态不可回滚"),
        Err(LiveSwitchError::InvalidPhaseTransition { .. })
    ));

    let epoch = coord
        .begin_switch(96_000, FadeCurveKind::Linear, false)
        .map_err(|e| e.to_string())?;
    assert!(matches!(
        coord.complete_fade_out(epoch + 1),
        Err(LiveSwitchError::StaleEpoch {
            current_epoch: 1,
            provided_epoch: 2
        })
    ));
    assert!(matches!(
        coord.advance_to_drain(epoch),
        Err(LiveSwitchError::InvalidPhaseTransition {
            current: LiveSwitchPhase::FadeOutPending,
            required: LiveSwitchPhase::BarrierQuiescing
        })
    ));
    assert!(matches!(
        coord.begin_switch(44_100, FadeCurveKind::Linear, false),
        Err(LiveSwitchError::InvalidPhaseTransition { .. })
    ));
    Ok(())
}

#[test]
fn test_downsampling_nyquist_policies_reject_clamp_and_bypass() -> Result<(), String> {
    let mut reject_coord =
        LiveSwitchCoordinator::new(96_000, BarrierBudget::default()).map_err(|e| e.to_string())?;
    reject_coord
        .register_dsp_node(DspNodeRegistration {
            node_id: "ultra_air_lpf".to_string(),
            spec: DspNodeSpec::BiquadLowPass {
                cutoff_hz: 24_000.0,
                q_factor: 0.707,
            },
            nyquist_policy: NyquistClampPolicy::RejectSwitch,
        })
        .map_err(|e| e.to_string())?;

    let epoch = reject_coord
        .begin_switch(44_100, FadeCurveKind::EqualPowerCosine, true)
        .map_err(|e| e.to_string())?;
    reject_coord
        .complete_fade_out(epoch)
        .map_err(|e| e.to_string())?;
    ack_all_default_participants(&mut reject_coord, epoch)?;
    reject_coord
        .advance_to_drain(epoch)
        .map_err(|e| e.to_string())?;
    reject_coord
        .execute_buffer_drain(epoch, None)
        .map_err(|e| e.to_string())?;
    match reject_coord.recalculate_dsp_coefficients(epoch) {
        Err(LiveSwitchError::NyquistViolation {
            node_id,
            requested_hz,
            nyquist_hz,
        }) => {
            assert_eq!(node_id, "ultra_air_lpf");
            assert_eq!(requested_hz, 24_000);
            assert_eq!(nyquist_hz, 19_845);
        }
        other => return Err(format!("未触发奈奎斯特拒绝错误：{:?}", other)),
    }

    let mut adaptive_coord =
        LiveSwitchCoordinator::new(96_000, BarrierBudget::default()).map_err(|e| e.to_string())?;
    adaptive_coord
        .register_dsp_node(DspNodeRegistration {
            node_id: "air_eq".to_string(),
            spec: DspNodeSpec::BiquadPeakingEq {
                center_hz: 26_000.0,
                q_factor: 1.0,
                gain_db: 2.0,
            },
            nyquist_policy: NyquistClampPolicy::ClampToSafeRatio,
        })
        .map_err(|e| e.to_string())?;
    adaptive_coord
        .register_dsp_node(DspNodeRegistration {
            node_id: "ultrasonic_hpf".to_string(),
            spec: DspNodeSpec::BiquadHighPass {
                cutoff_hz: 25_000.0,
                q_factor: 0.707,
            },
            nyquist_policy: NyquistClampPolicy::BypassNode,
        })
        .map_err(|e| e.to_string())?;

    let epoch2 = adaptive_coord
        .begin_switch(44_100, FadeCurveKind::EqualPowerCosine, true)
        .map_err(|e| e.to_string())?;
    adaptive_coord
        .complete_fade_out(epoch2)
        .map_err(|e| e.to_string())?;
    ack_all_default_participants(&mut adaptive_coord, epoch2)?;
    adaptive_coord
        .advance_to_drain(epoch2)
        .map_err(|e| e.to_string())?;
    adaptive_coord
        .execute_buffer_drain(epoch2, None)
        .map_err(|e| e.to_string())?;
    let bank = adaptive_coord
        .recalculate_dsp_coefficients(epoch2)
        .map_err(|e| e.to_string())?;
    assert!(bank.clamped_nodes.contains("air_eq"));
    assert!(bank.bypassed_nodes.contains("ultrasonic_hpf"));
    assert!(matches!(
        bank.entries.get("ultrasonic_hpf"),
        Some(ComputedDspCoefficients::Bypassed { .. })
    ));
    Ok(())
}

#[test]
fn test_buffer_drain_incomplete_blocks_dsp_recalculation() -> Result<(), String> {
    let mut coord = build_standard_coordinator(48_000)?;
    let epoch = coord
        .begin_switch(96_000, FadeCurveKind::EqualPowerCosine, true)
        .map_err(|e| e.to_string())?;
    coord.complete_fade_out(epoch).map_err(|e| e.to_string())?;
    ack_all_default_participants(&mut coord, epoch)?;
    coord.advance_to_drain(epoch).map_err(|e| e.to_string())?;

    match coord.execute_buffer_drain(epoch, Some(64)) {
        Err(LiveSwitchError::BufferDrainIncomplete {
            buffer_id,
            residual_frames,
        }) => {
            assert_eq!(buffer_id, "main_ring");
            assert_eq!(residual_frames, 192);
        }
        other => return Err(format!("未触发缓存残留错误：{:?}", other)),
    }
    assert_eq!(coord.phase(), LiveSwitchPhase::DrainingBuffers);
    Ok(())
}

#[test]
fn test_delay_line_capacity_exceeded_on_upsampling() -> Result<(), String> {
    let mut coord =
        LiveSwitchCoordinator::new(44_100, BarrierBudget::default()).map_err(|e| e.to_string())?;
    coord
        .register_dsp_node(DspNodeRegistration {
            node_id: "tight_delay".to_string(),
            spec: DspNodeSpec::DelayLine {
                delay_ms: 100.0,
                max_capacity_frames: 5_000,
            },
            nyquist_policy: NyquistClampPolicy::RejectSwitch,
        })
        .map_err(|e| e.to_string())?;

    let epoch = coord
        .begin_switch(96_000, FadeCurveKind::EqualPowerCosine, true)
        .map_err(|e| e.to_string())?;
    coord.complete_fade_out(epoch).map_err(|e| e.to_string())?;
    ack_all_default_participants(&mut coord, epoch)?;
    coord.advance_to_drain(epoch).map_err(|e| e.to_string())?;
    coord
        .execute_buffer_drain(epoch, None)
        .map_err(|e| e.to_string())?;

    match coord.recalculate_dsp_coefficients(epoch) {
        Err(LiveSwitchError::DelayCapacityExceeded {
            node_id,
            required_frames,
            max_capacity_frames,
        }) => {
            assert_eq!(node_id, "tight_delay");
            assert_eq!(required_frames, 9_600);
            assert_eq!(max_capacity_frames, 5_000);
        }
        other => return Err(format!("未触发延迟线超容错误：{:?}", other)),
    }
    Ok(())
}

#[test]
fn test_custom_participant_set_and_unregistered_participant_error() -> Result<(), String> {
    let mut coord =
        LiveSwitchCoordinator::new(48_000, BarrierBudget::default()).map_err(|e| e.to_string())?;
    let mut subset = BTreeSet::new();
    subset.insert(BarrierParticipantKind::AudioCallbackThread);
    subset.insert(BarrierParticipantKind::DspWorkerPool);
    coord
        .set_required_participants(subset)
        .map_err(|e| e.to_string())?;

    let epoch = coord
        .begin_switch(88_200, FadeCurveKind::RaisedCosineHann, false)
        .map_err(|e| e.to_string())?;
    coord.complete_fade_out(epoch).map_err(|e| e.to_string())?;

    let unregistered = coord.acknowledge_barrier(BarrierAckRecord {
        participant: BarrierParticipantKind::MidiClockSync,
        epoch,
        quiescent_frame: 100,
        pending_frames_after_quiesce: 0,
    });
    assert!(matches!(
        unregistered,
        Err(LiveSwitchError::ParticipantNotRegistered(
            BarrierParticipantKind::MidiClockSync
        ))
    ));
    Ok(())
}

#[test]
fn test_validation_and_chinese_error_display_coverage() -> Result<(), String> {
    assert!(matches!(
        LiveSwitchCoordinator::new(4_000, BarrierBudget::default()),
        Err(LiveSwitchError::InvalidSampleRate(4_000))
    ));
    let mut coord = build_standard_coordinator(48_000)?;
    assert!(matches!(
        coord.begin_switch(48_000, FadeCurveKind::Linear, false),
        Err(LiveSwitchError::IdenticalSampleRate(48_000))
    ));

    let tight_budget = BarrierBudget {
        max_fade_out_ms: 20,
        max_fade_in_ms: 20,
        max_quiesce_cycles: 4,
        max_total_latency_us: 10_000,
        max_allowed_xruns: 0,
    };
    let mut tight_coord =
        LiveSwitchCoordinator::new(48_000, tight_budget).map_err(|e| e.to_string())?;
    assert!(matches!(
        tight_coord.begin_switch(96_000, FadeCurveKind::Linear, false),
        Err(LiveSwitchError::LatencyBudgetExceeded { .. })
    ));

    let samples = [
        LiveSwitchError::InvalidSampleRate(1_000).to_string(),
        LiveSwitchError::IdenticalSampleRate(48_000).to_string(),
        LiveSwitchError::InvalidBudget("预算为零".to_string()).to_string(),
        LiveSwitchError::InvalidPhaseTransition {
            current: LiveSwitchPhase::Idle,
            required: LiveSwitchPhase::DrainingBuffers,
        }
        .to_string(),
        LiveSwitchError::StaleEpoch {
            current_epoch: 2,
            provided_epoch: 1,
        }
        .to_string(),
        LiveSwitchError::ParticipantNotRegistered(BarrierParticipantKind::DiskStreamReader)
            .to_string(),
        LiveSwitchError::BarrierQuiesceTimeout {
            cycles_elapsed: 5,
            limit: 4,
        }
        .to_string(),
        LiveSwitchError::BufferDrainIncomplete {
            buffer_id: "ring".to_string(),
            residual_frames: 16,
        }
        .to_string(),
        LiveSwitchError::InvalidDspParameter {
            node_id: "eq".to_string(),
            detail_zh: "参数非正".to_string(),
        }
        .to_string(),
        LiveSwitchError::NyquistViolation {
            node_id: "eq".to_string(),
            requested_hz: 24_000,
            nyquist_hz: 19_845,
        }
        .to_string(),
        LiveSwitchError::UnstableBiquadFilter {
            node_id: "eq".to_string(),
        }
        .to_string(),
        LiveSwitchError::DelayCapacityExceeded {
            node_id: "dly".to_string(),
            required_frames: 9_600,
            max_capacity_frames: 4_096,
        }
        .to_string(),
        LiveSwitchError::DuplicateIdentifier("dup".to_string()).to_string(),
        LiveSwitchError::InvalidBufferSpec {
            buffer_id: "buf".to_string(),
            detail_zh: "声道为零".to_string(),
        }
        .to_string(),
        LiveSwitchError::LatencyBudgetExceeded {
            estimated_us: 40_000,
            budget_us: 10_000,
        }
        .to_string(),
    ];
    for text in samples {
        assert!(!text.is_empty());
        assert!(text.chars().any(|ch| ch >= '\u{4e00}' && ch <= '\u{9fff}'));
    }
    Ok(())
}

#[test]
fn test_fade_ramp_curves_and_zero_length_boundary() -> Result<(), String> {
    let budget = BarrierBudget::default();
    let hann = FadeRampSpec::compute(
        48_000,
        96_000,
        &budget,
        FadeCurveKind::RaisedCosineHann,
        true,
    )
    .map_err(|e| e.to_string())?;
    assert!((hann.gain_at_step(0, 0, true) - 0.0).abs() < 1.0e-9);
    assert!((hann.gain_at_step(0, 0, false) - 1.0).abs() < 1.0e-9);
    let mid = hann.gain_at_step(50, 100, false);
    assert!((mid - 0.5).abs() < 1.0e-9);

    let linear = FadeRampSpec::compute(48_000, 96_000, &budget, FadeCurveKind::Linear, false)
        .map_err(|e| e.to_string())?;
    assert!((linear.gain_at_step(25, 100, false) - 0.25).abs() < 1.0e-9);
    assert!((linear.gain_at_step(25, 100, true) - 0.75).abs() < 1.0e-9);
    Ok(())
}
