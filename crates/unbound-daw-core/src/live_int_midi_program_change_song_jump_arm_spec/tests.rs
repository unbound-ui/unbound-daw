use super::{
    ArmConfirmationPolicy, BankSelectMode, ChannelFilter, DebounceStrategy, IncomingMidiMessage,
    JumpArmConfig, JumpArmPhase, JumpOutcome, JumpTransitionMode, MidiBankProgram, MidiMessageKind,
    MidiProgramChangeSongJumpArmEngine, PreloadSlotState, SongJumpArmError, SongJumpTargetSpec,
    TransportSnapshot, crossfade_ms_to_samples,
};

fn sample_song(
    id: &str,
    title: &str,
    channel: u8,
    msb: u8,
    lsb: u8,
    program: u8,
    mode: JumpTransitionMode,
) -> SongJumpTargetSpec {
    SongJumpTargetSpec {
        song_id: id.to_string(),
        title: title.to_string(),
        binding: MidiBankProgram {
            channel,
            bank_msb: msb,
            bank_lsb: lsb,
            program,
        },
        transition_mode: mode,
        crossfade_ms: 250,
        bpm_centi: 12_000,
        time_sig_numerator: 4,
        time_sig_denominator: 4,
        preload_priority: 50,
        preload_estimated_ms: 600,
        safe_reentry_locked: false,
    }
}

fn playing_transport(bar_index: u64, beat_in_bar: u8) -> TransportSnapshot {
    TransportSnapshot {
        playing: true,
        bar_index,
        beat_in_bar,
        tick_in_beat: 0,
        ppq: 480,
        bpm_centi: 12_000,
        section_remaining_beats: 4,
        song_remaining_beats: 32,
    }
}

#[test]
fn register_and_reject_duplicates_with_zh_errors() {
    let mut runner = match MidiProgramChangeSongJumpArmEngine::new(JumpArmConfig::default_config())
    {
        Ok(val) => val,
        Err(err) => {
            assert!(err.message_zh().is_empty());
            return;
        }
    };
    let s1 = sample_song(
        "song-a",
        "序章",
        0,
        1,
        2,
        10,
        JumpTransitionMode::BarQuantized,
    );
    assert!(runner.register_song(s1.clone()).is_ok());

    let dup_id = runner.register_song(s1);
    assert!(matches!(
        dup_id,
        Err(SongJumpArmError::DuplicateSongId { .. })
    ));
    if let Err(err) = dup_id {
        assert!(err.message_zh().contains("重复"));
    }

    let dup_pc = sample_song("song-b", "副歌", 0, 1, 2, 10, JumpTransitionMode::Immediate);
    let dup_res = runner.register_song(dup_pc);
    assert!(matches!(
        dup_res,
        Err(SongJumpArmError::DuplicateProgramBinding { .. })
    ));
}

#[test]
fn bank_select_cc0_cc32_drives_14bit_program_jump() {
    let mut runner = match MidiProgramChangeSongJumpArmEngine::new(JumpArmConfig::default_config())
    {
        Ok(val) => val,
        Err(_) => return,
    };
    assert!(
        runner
            .register_song(sample_song(
                "song-01",
                "第一首",
                0,
                2,
                5,
                12,
                JumpTransitionMode::BarQuantized
            ))
            .is_ok()
    );
    assert!(
        runner
            .update_preload_state("song-01", PreloadSlotState::Ready)
            .is_ok()
    );

    let t = playing_transport(4, 2);
    let cc0 = IncomingMidiMessage {
        timestamp_ms: 100,
        channel: 0,
        kind: MidiMessageKind::ControlChange {
            controller: 0,
            value: 2,
        },
    };
    let cc32 = IncomingMidiMessage {
        timestamp_ms: 105,
        channel: 0,
        kind: MidiMessageKind::ControlChange {
            controller: 32,
            value: 5,
        },
    };
    let pc = IncomingMidiMessage {
        timestamp_ms: 110,
        channel: 0,
        kind: MidiMessageKind::ProgramChange { program: 12 },
    };

    assert_eq!(
        runner.process_midi_message(cc0, &t),
        Ok(JumpOutcome::BankUpdated)
    );
    assert_eq!(
        runner.process_midi_message(cc32, &t),
        Ok(JumpOutcome::BankUpdated)
    );
    assert_eq!(
        runner.process_midi_message(pc, &t),
        Ok(JumpOutcome::ArmedReady)
    );
    assert_eq!(runner.armed_state().phase, JumpArmPhase::ArmedReady);
    assert_eq!(runner.armed_state().scheduled_bar, Some(5));

    let before = runner.tick(200, &playing_transport(4, 3));
    assert_eq!(before, Ok(None));

    let committed = runner.tick(300, &playing_transport(5, 0));
    assert!(matches!(committed, Ok(Some(_))));
    if let Ok(Some(intent)) = committed {
        assert_eq!(intent.song_id, "song-01");
        assert_eq!(
            intent.crossfade_samples,
            crossfade_ms_to_samples(250, 48_000)
        );
    }
    assert_eq!(runner.active_song_id(), Some("song-01"));
}

#[test]
fn unready_target_starts_preload_then_transitions_to_armed() {
    let mut runner = match MidiProgramChangeSongJumpArmEngine::new(JumpArmConfig::default_config())
    {
        Ok(val) => val,
        Err(_) => return,
    };
    assert!(
        runner
            .register_song(sample_song(
                "song-lazy",
                "延迟加载曲",
                0,
                0,
                0,
                3,
                JumpTransitionMode::Immediate
            ))
            .is_ok()
    );

    let pc = IncomingMidiMessage {
        timestamp_ms: 500,
        channel: 0,
        kind: MidiMessageKind::ProgramChange { program: 3 },
    };
    assert_eq!(
        runner.process_midi_message(pc, &playing_transport(1, 0)),
        Ok(JumpOutcome::PreloadingStarted)
    );
    assert_eq!(runner.armed_state().phase, JumpArmPhase::PreloadingTarget);
    assert_eq!(
        runner.preload_slot_state("song-lazy"),
        PreloadSlotState::Preloading {
            progress_permille: 0
        }
    );

    assert!(
        runner
            .update_preload_state(
                "song-lazy",
                PreloadSlotState::Preloading {
                    progress_permille: 650
                }
            )
            .is_ok()
    );
    assert_eq!(runner.armed_state().phase, JumpArmPhase::PreloadingTarget);

    assert!(
        runner
            .update_preload_state("song-lazy", PreloadSlotState::Ready)
            .is_ok()
    );
    assert_eq!(runner.armed_state().phase, JumpArmPhase::ArmedReady);

    let res = runner.tick(700, &playing_transport(1, 1));
    assert!(matches!(res, Ok(Some(_))));
}

#[test]
fn debounce_lockout_and_duplicate_drop_behave_accurately() {
    let mut cfg = JumpArmConfig::live_stage_strict();
    cfg.confirmation_policy = ArmConfirmationPolicy::DirectJump;
    cfg.debounce_strategy = DebounceStrategy::LockoutWindow;
    cfg.debounce_window_ms = 200;

    let mut runner = match MidiProgramChangeSongJumpArmEngine::new(cfg) {
        Ok(val) => val,
        Err(_) => return,
    };
    assert!(
        runner
            .register_song(sample_song(
                "s1",
                "曲目一",
                0,
                0,
                0,
                1,
                JumpTransitionMode::BarQuantized
            ))
            .is_ok()
    );
    assert!(
        runner
            .register_song(sample_song(
                "s2",
                "曲目二",
                0,
                0,
                0,
                2,
                JumpTransitionMode::BarQuantized
            ))
            .is_ok()
    );
    assert!(
        runner
            .update_preload_state("s1", PreloadSlotState::Ready)
            .is_ok()
    );
    assert!(
        runner
            .update_preload_state("s2", PreloadSlotState::Ready)
            .is_ok()
    );

    let t = playing_transport(2, 0);
    let pc1 = IncomingMidiMessage {
        timestamp_ms: 1_000,
        channel: 0,
        kind: MidiMessageKind::ProgramChange { program: 1 },
    };
    let pc2_too_soon = IncomingMidiMessage {
        timestamp_ms: 1_100,
        channel: 0,
        kind: MidiMessageKind::ProgramChange { program: 2 },
    };
    let pc2_after = IncomingMidiMessage {
        timestamp_ms: 1_250,
        channel: 0,
        kind: MidiMessageKind::ProgramChange { program: 2 },
    };

    assert_eq!(
        runner.process_midi_message(pc1, &t),
        Ok(JumpOutcome::ArmedReady)
    );
    assert_eq!(
        runner.process_midi_message(pc2_too_soon, &t),
        Ok(JumpOutcome::Debounced)
    );
    assert_eq!(
        runner.process_midi_message(pc2_after, &t),
        Ok(JumpOutcome::ArmedReady)
    );
    assert_eq!(runner.armed_state().target_song_id.as_deref(), Some("s2"));
}

#[test]
fn manual_confirm_and_timeout_expiration() {
    let mut cfg = JumpArmConfig::default_config();
    cfg.confirmation_policy = ArmConfirmationPolicy::ConfirmWithinWindow;
    cfg.arm_timeout_ms = 1_000;

    let mut runner = match MidiProgramChangeSongJumpArmEngine::new(cfg) {
        Ok(val) => val,
        Err(_) => return,
    };
    assert!(
        runner
            .register_song(sample_song(
                "s1",
                "主歌",
                0,
                0,
                0,
                4,
                JumpTransitionMode::Immediate
            ))
            .is_ok()
    );
    assert!(
        runner
            .update_preload_state("s1", PreloadSlotState::Ready)
            .is_ok()
    );

    let t = playing_transport(1, 0);
    let pc = IncomingMidiMessage {
        timestamp_ms: 100,
        channel: 0,
        kind: MidiMessageKind::ProgramChange { program: 4 },
    };
    assert_eq!(
        runner.process_midi_message(pc, &t),
        Ok(JumpOutcome::ArmedPendingConfirm)
    );
    assert_eq!(runner.tick(500, &t), Ok(None));

    assert_eq!(runner.tick(1_200, &t), Ok(None));
    assert_eq!(runner.armed_state().phase, JumpArmPhase::Disarmed);
    assert!(matches!(
        runner.confirm_armed_jump(1_210, &t),
        Err(SongJumpArmError::NoArmedTarget)
    ));

    let pc_again = IncomingMidiMessage {
        timestamp_ms: 2_000,
        channel: 0,
        kind: MidiMessageKind::ProgramChange { program: 4 },
    };
    assert_eq!(
        runner.process_midi_message(pc_again, &t),
        Ok(JumpOutcome::ArmedPendingConfirm)
    );
    let confirmed = runner.confirm_armed_jump(2_300, &t);
    assert!(matches!(confirmed, Ok(_)));
    assert_eq!(runner.active_song_id(), Some("s1"));
}

#[test]
fn locked_song_and_failed_preload_block_transition() {
    let mut runner = match MidiProgramChangeSongJumpArmEngine::new(JumpArmConfig::default_config())
    {
        Ok(val) => val,
        Err(_) => return,
    };
    let mut locked = sample_song(
        "s-lock",
        "锁定曲",
        0,
        0,
        0,
        7,
        JumpTransitionMode::Immediate,
    );
    locked.safe_reentry_locked = true;
    assert!(runner.register_song(locked).is_ok());
    assert!(
        runner
            .register_song(sample_song(
                "s-fail",
                "坏曲",
                0,
                0,
                0,
                8,
                JumpTransitionMode::Immediate
            ))
            .is_ok()
    );
    assert!(
        runner
            .update_preload_state("s-fail", PreloadSlotState::Failed { code: 404 })
            .is_ok()
    );

    let t = playing_transport(1, 0);
    let lock_res = runner.process_midi_message(
        IncomingMidiMessage {
            timestamp_ms: 10,
            channel: 0,
            kind: MidiMessageKind::ProgramChange { program: 7 },
        },
        &t,
    );
    assert!(matches!(
        lock_res,
        Err(SongJumpArmError::TransitionRejectedLocked { .. })
    ));

    let fail_res = runner.process_midi_message(
        IncomingMidiMessage {
            timestamp_ms: 20,
            channel: 0,
            kind: MidiMessageKind::ProgramChange { program: 8 },
        },
        &t,
    );
    assert_eq!(fail_res, Ok(JumpOutcome::Rejected));
    assert_eq!(runner.armed_state().phase, JumpArmPhase::Blocked);
}

#[test]
fn channel_filter_ignore_bank_and_preload_window_recommendations() {
    let mut cfg = JumpArmConfig::rehearsal_relaxed();
    cfg.bank_mode = BankSelectMode::IgnoreBank;
    cfg.channel_filter = ChannelFilter::Mask {
        bits: 0b0000_0000_0000_0101,
    };
    cfg.preload_window_ahead = 2;

    let mut runner = match MidiProgramChangeSongJumpArmEngine::new(cfg) {
        Ok(val) => val,
        Err(_) => return,
    };
    let mut a = sample_song("a", "甲", 0, 0, 0, 1, JumpTransitionMode::Immediate);
    a.preload_priority = 10;
    let mut b = sample_song("b", "乙", 2, 0, 0, 2, JumpTransitionMode::Immediate);
    b.preload_priority = 90;
    let mut c = sample_song("c", "丙", 0, 0, 0, 3, JumpTransitionMode::Immediate);
    c.preload_priority = 70;
    assert!(runner.register_song(a).is_ok());
    assert!(runner.register_song(b).is_ok());
    assert!(runner.register_song(c).is_ok());
    assert!(runner.set_active_song("a").is_ok());

    let ignored = runner.process_midi_message(
        IncomingMidiMessage {
            timestamp_ms: 100,
            channel: 1,
            kind: MidiMessageKind::ProgramChange { program: 1 },
        },
        &playing_transport(0, 0),
    );
    assert_eq!(ignored, Ok(JumpOutcome::Ignored));

    let window = runner.recommend_preload_window();
    assert_eq!(window, vec!["b".to_string(), "c".to_string()]);
    assert!(!runner.export_binding_table_lines().is_empty());
    assert_ne!(runner.checksum_fnv1a64(), 0);
    assert!(runner.summary_report_zh().contains("曲目总数=3"));
}

#[test]
fn timestamp_monotonicity_and_cancel_work_properly() {
    let mut runner = match MidiProgramChangeSongJumpArmEngine::new(JumpArmConfig::default_config())
    {
        Ok(val) => val,
        Err(_) => return,
    };
    assert!(
        runner
            .register_song(sample_song(
                "s1",
                "尾奏",
                0,
                0,
                0,
                9,
                JumpTransitionMode::EndOfSection
            ))
            .is_ok()
    );
    assert!(
        runner
            .update_preload_state("s1", PreloadSlotState::Ready)
            .is_ok()
    );

    let t = playing_transport(3, 1);
    assert_eq!(
        runner.process_midi_message(
            IncomingMidiMessage {
                timestamp_ms: 500,
                channel: 0,
                kind: MidiMessageKind::ProgramChange { program: 9 },
            },
            &t
        ),
        Ok(JumpOutcome::ArmedReady)
    );
    let back_ts = runner.tick(400, &t);
    assert!(matches!(
        back_ts,
        Err(SongJumpArmError::TimestampMonotonicityViolation { .. })
    ));
    assert!(runner.cancel_armed_jump(600, "乐手手动取消").is_ok());
    assert_eq!(runner.armed_state().phase, JumpArmPhase::Disarmed);
}
