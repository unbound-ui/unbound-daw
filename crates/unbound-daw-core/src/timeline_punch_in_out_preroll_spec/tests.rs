use super::{
    AutoPunchConfig, CycleConfig, CycleMode, FadeDirection, MonitorState, MonitoringMode,
    PreRollConfig, PunchEvent, PunchSpecError, PunchStateMachine, TimeSignature,
    TransportRecordPhase, can_transition, compute_preroll_window, evaluate_punch_sample,
    validate_monitor_switch, validate_trigger_plan,
};

fn assert_ok<T, E: std::fmt::Debug>(res: Result<T, E>) -> T {
    match res {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "预期成功但返回错误: {:?}", err);
            loop {}
        }
    }
}

fn assert_err<T: std::fmt::Debug, E: PartialEq + std::fmt::Debug>(res: Result<T, E>, expected: E) {
    match res {
        Ok(val) => assert!(false, "预期错误 {:?} 但返回成功 {:?}", expected, val),
        Err(actual) => assert_eq!(actual, expected),
    }
}

#[test]
fn time_signature_and_samples_calculation() {
    let sig = assert_ok(TimeSignature::new(4, 4));
    let spb = assert_ok(sig.samples_per_beat(48_000, 120.0));
    assert_eq!(spb, 24_000);
    let bar = assert_ok(sig.samples_per_bar(48_000, 120.0));
    assert_eq!(bar, 96_000);

    let sig_68 = assert_ok(TimeSignature::new(6, 8));
    let beat_68 = assert_ok(sig_68.samples_per_beat(48_000, 120.0));
    assert_eq!(beat_68, 12_000);
    assert_eq!(assert_ok(sig_68.samples_per_bar(48_000, 120.0)), 72_000);

    assert_err(
        TimeSignature::new(0, 4),
        PunchSpecError::InvalidTimeSignature,
    );
    assert_err(
        TimeSignature::new(4, 3),
        PunchSpecError::InvalidTimeSignature,
    );
    assert_err(
        sig.samples_per_beat(0, 120.0),
        PunchSpecError::InvalidSampleRate,
    );
    assert_err(
        sig.samples_per_beat(48_000, 0.0),
        PunchSpecError::InvalidTempo,
    );
    assert_err(
        sig.samples_per_beat(48_000, f64::NAN),
        PunchSpecError::InvalidTempo,
    );
}

#[test]
fn preroll_window_negative_bar_clamping_and_song_start() {
    let sig = assert_ok(TimeSignature::new(4, 4));
    let cfg_negative = PreRollConfig {
        pre_roll_bars: 2,
        post_roll_bars: 1,
        count_in_bars: 2,
        count_in_enabled: true,
        min_negative_bars: 2,
        clamp_to_song_start: false,
    };
    let win = assert_ok(compute_preroll_window(
        96_000,
        288_000,
        48_000,
        120.0,
        sig,
        &cfg_negative,
    ));
    assert_eq!(win.effective_start_sample, -96_000);
    assert_eq!(win.count_in_start_sample, -192_000);
    assert_eq!(win.count_in_duration_samples, 192_000);
    assert_eq!(win.effective_end_sample, 384_000);
    assert!(!win.clamped_at_song_start);
    assert!(win.clamped_at_negative_floor);

    let cfg_clamp = PreRollConfig {
        clamp_to_song_start: true,
        ..cfg_negative
    };
    let win_clamped = assert_ok(compute_preroll_window(
        48_000, 240_000, 48_000, 120.0, sig, &cfg_clamp,
    ));
    assert_eq!(win_clamped.effective_start_sample, 0);
    assert_eq!(win_clamped.count_in_start_sample, 0);
    assert!(win_clamped.clamped_at_song_start);
    assert!(!win_clamped.clamped_at_negative_floor);

    let bad_floor = PreRollConfig {
        min_negative_bars: 99,
        ..cfg_negative
    };
    assert_err(
        compute_preroll_window(96_000, 192_000, 48_000, 120.0, sig, &bad_floor),
        PunchSpecError::NegativeBarFloorExceeded,
    );

    let bad_count = PreRollConfig {
        count_in_bars: 99,
        ..cfg_negative
    };
    assert_err(
        compute_preroll_window(96_000, 192_000, 48_000, 120.0, sig, &bad_count),
        PunchSpecError::InvalidCountInBars,
    );
}

#[test]
fn crossfade_trigger_plan_and_equal_power_gains() {
    let cfg = AutoPunchConfig {
        enabled: true,
        punch_in_sample: 10_000,
        punch_out_sample: 20_000,
        crossfade_in_samples: 500,
        crossfade_out_samples: 500,
    };
    let plan = assert_ok(validate_trigger_plan(&cfg, 2_000, 2_000));
    assert_eq!(plan.pre_fade_arm_sample, 9_500);
    assert_eq!(plan.post_fade_release_sample, 20_500);
    assert_eq!(plan.record_duration_samples, 10_000);
    assert_eq!(plan.crossfade_in.direction, FadeDirection::In);
    assert_eq!(plan.crossfade_out.direction, FadeDirection::Out);

    let before = evaluate_punch_sample(&plan, 9_000);
    assert!(!before.is_recording);
    assert_eq!(before.incoming_gain, 0.0);
    assert_eq!(before.existing_gain, 1.0);

    let mid_in = evaluate_punch_sample(&plan, 9_750);
    assert!(mid_in.is_recording);
    assert!(mid_in.in_crossfade);
    let power_in =
        mid_in.incoming_gain * mid_in.incoming_gain + mid_in.existing_gain * mid_in.existing_gain;
    assert!((power_in - 1.0).abs() < 1e-9);

    let core = evaluate_punch_sample(&plan, 15_000);
    assert!(core.is_recording);
    assert!(!core.in_crossfade);
    assert_eq!(core.incoming_gain, 1.0);
    assert_eq!(core.existing_gain, 0.0);

    let mid_out = evaluate_punch_sample(&plan, 20_250);
    assert!(mid_out.is_recording);
    assert!(mid_out.in_crossfade);
    let power_out = mid_out.incoming_gain * mid_out.incoming_gain
        + mid_out.existing_gain * mid_out.existing_gain;
    assert!((power_out - 1.0).abs() < 1e-9);

    let after = evaluate_punch_sample(&plan, 20_600);
    assert!(!after.is_recording);

    assert_err(
        validate_trigger_plan(&cfg, 100, 2_000),
        PunchSpecError::InvalidCrossfadeWindow,
    );
    let bad_range = AutoPunchConfig {
        punch_out_sample: 10_000,
        ..cfg
    };
    assert_err(
        validate_trigger_plan(&bad_range, 2_000, 2_000),
        PunchSpecError::InvalidPunchRange,
    );
}

#[test]
fn monitor_switching_modes_and_preroll_budget() {
    let cfg = AutoPunchConfig {
        enabled: true,
        punch_in_sample: 10_000,
        punch_out_sample: 20_000,
        crossfade_in_samples: 500,
        crossfade_out_samples: 500,
    };
    let plan = assert_ok(validate_trigger_plan(&cfg, 5_000, 5_000));

    let tape = assert_ok(validate_monitor_switch(
        MonitoringMode::AutoTape,
        &plan,
        5_000,
        1_000,
    ));
    assert!(tape.within_preroll_budget);
    assert_eq!(tape.switch_to_input_sample, Some(8_500));
    assert_eq!(tape.switch_to_playback_sample, Some(20_500));
    assert_eq!(
        tape.state_at(6_000, false, true, &plan),
        MonitorState::PlaybackOnly
    );
    assert_eq!(
        tape.state_at(9_000, false, true, &plan),
        MonitorState::CrossfadeToInput
    );
    assert_eq!(
        tape.state_at(12_000, false, true, &plan),
        MonitorState::LiveInput
    );
    assert_eq!(
        tape.state_at(20_200, false, true, &plan),
        MonitorState::CrossfadeToPlayback
    );
    assert_eq!(
        tape.state_at(6_000, true, true, &plan),
        MonitorState::LiveInput
    );
    assert_eq!(
        tape.state_at(12_000, false, false, &plan),
        MonitorState::PlaybackOnly
    );

    let input = assert_ok(validate_monitor_switch(
        MonitoringMode::Input,
        &plan,
        5_000,
        0,
    ));
    assert_eq!(
        input.state_at(0, false, true, &plan),
        MonitorState::LiveInput
    );

    let off = assert_ok(validate_monitor_switch(
        MonitoringMode::Off,
        &plan,
        5_000,
        0,
    ));
    assert_eq!(
        off.state_at(12_000, false, true, &plan),
        MonitorState::PlaybackOnly
    );

    let auto_punch = assert_ok(validate_monitor_switch(
        MonitoringMode::AutoPunch,
        &plan,
        5_000,
        0,
    ));
    assert_eq!(
        auto_punch.state_at(9_000, false, true, &plan),
        MonitorState::PlaybackOnly
    );
    assert_eq!(
        auto_punch.state_at(9_600, false, true, &plan),
        MonitorState::CrossfadeToInput
    );
    assert_eq!(
        auto_punch.state_at(12_000, false, true, &plan),
        MonitorState::LiveInput
    );

    assert_err(
        validate_monitor_switch(MonitoringMode::AutoTape, &plan, 9_500, 1_000),
        PunchSpecError::InvalidMonitorSwitchLatency,
    );
}

#[test]
fn state_machine_count_in_preroll_punch_and_cycle_takes() {
    let sig = assert_ok(TimeSignature::new(4, 4));
    let preroll_cfg = PreRollConfig {
        pre_roll_bars: 1,
        post_roll_bars: 1,
        count_in_bars: 1,
        count_in_enabled: true,
        min_negative_bars: 2,
        clamp_to_song_start: false,
    };
    let preroll = assert_ok(compute_preroll_window(
        96_000,
        192_000,
        48_000,
        120.0,
        sig,
        &preroll_cfg,
    ));
    let punch_cfg = AutoPunchConfig {
        enabled: true,
        punch_in_sample: 96_000,
        punch_out_sample: 192_000,
        crossfade_in_samples: 256,
        crossfade_out_samples: 256,
    };
    let plan = assert_ok(validate_trigger_plan(&punch_cfg, 10_000, 10_000));
    let cycle = CycleConfig {
        mode: CycleMode::StackedTakes,
        loop_start_sample: 96_000,
        loop_end_sample: 192_500,
        max_takes: 4,
    };
    let monitor = assert_ok(validate_monitor_switch(
        MonitoringMode::AutoTape,
        &plan,
        preroll.effective_start_sample,
        512,
    ));

    let mut sm = assert_ok(PunchStateMachine::new(preroll, plan, cycle, monitor));
    assert_eq!(sm.phase(), TransportRecordPhase::Stopped);
    assert_eq!(sm.current_cycle_index(), 0);
    assert_eq!(sm.current_monitor_state(), MonitorState::PlaybackOnly);

    let start_ev = assert_ok(sm.start_recording());
    assert_eq!(sm.phase(), TransportRecordPhase::CountIn);
    assert_eq!(start_ev.len(), 1);

    let ev_preroll = assert_ok(sm.advance_to(0));
    assert_eq!(sm.phase(), TransportRecordPhase::PreRoll);
    assert!(!ev_preroll.is_empty());

    assert_err(sm.advance_to(-1), PunchSpecError::NonMonotonicCursor);

    let ev_in = assert_ok(sm.advance_to(96_000));
    assert_eq!(sm.phase(), TransportRecordPhase::Recording);
    assert!(
        ev_in
            .iter()
            .any(|e| matches!(e, PunchEvent::PunchInTriggered { at_sample: 96_000 }))
    );

    let ev_out = assert_ok(sm.advance_to(192_000));
    assert_eq!(sm.phase(), TransportRecordPhase::PunchOutFade);
    assert!(ev_out.iter().any(|e| matches!(
        e,
        PunchEvent::TakeCommitted {
            take_index: 0,
            cycle_index: 0,
            ..
        }
    )));

    let ev_wrap = assert_ok(sm.advance_to(192_600));
    assert_eq!(sm.phase(), TransportRecordPhase::Recording);
    assert_eq!(sm.current_cycle_index(), 1);
    assert!(ev_wrap.iter().any(|e| matches!(
        e,
        PunchEvent::CycleWrapped {
            next_cycle_index: 1,
            wrapped_to_sample: 96_000
        }
    )));

    let ev_stop = assert_ok(sm.stop(120_000));
    assert_eq!(sm.phase(), TransportRecordPhase::Stopped);
    assert_eq!(sm.takes().len(), 2);
    assert!(
        ev_stop
            .iter()
            .any(|e| matches!(e, PunchEvent::TransportStopped { at_sample: 120_000 }))
    );
    assert!(!sm.events().is_empty());
}

#[test]
fn transition_matrix_and_chinese_error_messages() {
    assert!(can_transition(
        TransportRecordPhase::Stopped,
        TransportRecordPhase::CountIn
    ));
    assert!(!can_transition(
        TransportRecordPhase::Stopped,
        TransportRecordPhase::PostRoll
    ));
    assert_eq!(TransportRecordPhase::PreRoll.label_zh(), "预卷");
    assert_eq!(
        format!("{}", PunchSpecError::InvalidPunchRange),
        "插录切出点必须严格大于切入点"
    );
    assert_eq!(
        format!(
            "{}",
            PunchSpecError::InvalidStateTransition {
                from: TransportRecordPhase::Stopped,
                to: TransportRecordPhase::PostRoll,
            }
        ),
        "非法的录音状态转移：从「已停止」到「后卷」"
    );
}
