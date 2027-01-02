use std::collections::BTreeSet;

use super::{
    MmcCommand, MmcCommandKind, MmcError, MmcFrameRate, MmcResponse, MmcSpecConfig, MmcTimecode,
    MmcTransportState, MmcTransportStateMachine, decode_command_sysex, decode_response_sysex,
    encode_command_sysex, encode_response_sysex,
};

fn default_machine() -> Result<MmcTransportStateMachine, MmcError> {
    MmcTransportStateMachine::new(MmcSpecConfig::default())
}

#[test]
fn timecode_roundtrip_all_frame_rates() -> Result<(), MmcError> {
    let cases = [
        (MmcFrameRate::Fps24, 1, 23, 45, 19, 42),
        (MmcFrameRate::Fps25, 2, 10, 59, 24, 99),
        (MmcFrameRate::Fps2997Drop, 0, 1, 0, 2, 15),
        (MmcFrameRate::Fps30, 12, 0, 0, 29, 0),
    ];
    for (rate, h, m, s, f, sf) in cases {
        let tc = MmcTimecode::new(h, m, s, f, sf, rate)?;
        let bytes = tc.to_bytes()?;
        let decoded = MmcTimecode::from_bytes(&bytes)?;
        assert_eq!(decoded, tc);
        let total = tc.to_total_subframes()?;
        let rebuilt = MmcTimecode::from_total_subframes(total, rate);
        assert_eq!(rebuilt, tc);
    }
    Ok(())
}

#[test]
fn drop_frame_rejects_skipped_frames() {
    let err = MmcTimecode::new(0, 1, 0, 0, 0, MmcFrameRate::Fps2997Drop);
    assert!(matches!(err, Err(MmcError::InvalidTimecode(_))));
    let err2 = MmcTimecode::new(0, 1, 0, 1, 0, MmcFrameRate::Fps2997Drop);
    assert!(matches!(err2, Err(MmcError::InvalidTimecode(_))));
    let ok_tenth = MmcTimecode::new(0, 10, 0, 0, 0, MmcFrameRate::Fps2997Drop);
    assert!(ok_tenth.is_ok());
}

#[test]
fn sysex_command_roundtrip_simple_and_locate() -> Result<(), MmcError> {
    let simple = [
        MmcCommand::Stop,
        MmcCommand::Play,
        MmcCommand::DeferredPlay,
        MmcCommand::FastForward,
        MmcCommand::Rewind,
        MmcCommand::RecordStrobe,
        MmcCommand::RecordExit,
        MmcCommand::RecordPause,
        MmcCommand::Pause,
        MmcCommand::Eject,
        MmcCommand::Chase,
        MmcCommand::CommandErrorReset,
        MmcCommand::MmcReset,
    ];
    for cmd in simple {
        let encoded = encode_command_sysex(0x05, &cmd)?;
        let (dev, decoded) = decode_command_sysex(&encoded)?;
        assert_eq!(dev, 0x05);
        assert_eq!(decoded, cmd);
    }

    let target = MmcTimecode::new(3, 14, 15, 12, 50, MmcFrameRate::Fps25)?;
    let locate = MmcCommand::Locate { target };
    let encoded = encode_command_sysex(0x7F, &locate)?;
    let (dev, decoded) = decode_command_sysex(&encoded)?;
    assert_eq!(dev, 0x7F);
    assert_eq!(decoded, locate);
    Ok(())
}

#[test]
fn sysex_write_shuttle_and_step_roundtrip() -> Result<(), MmcError> {
    let mut armed = BTreeSet::new();
    armed.insert(1);
    armed.insert(7);
    armed.insert(8);
    armed.insert(16);
    let write_cmd = MmcCommand::WriteRecordReady {
        armed_tracks: armed.clone(),
    };
    let encoded = encode_command_sysex(0x02, &write_cmd)?;
    let (dev, decoded) = decode_command_sysex(&encoded)?;
    assert_eq!(dev, 0x02);
    assert_eq!(decoded, write_cmd);

    let shuttle_pos = MmcCommand::Shuttle {
        speed_permille: 1250,
    };
    let (_, d1) = decode_command_sysex(&encode_command_sysex(0x00, &shuttle_pos)?)?;
    assert_eq!(d1, shuttle_pos);

    let shuttle_neg = MmcCommand::Shuttle {
        speed_permille: -2000,
    };
    let (_, d2) = decode_command_sysex(&encode_command_sysex(0x00, &shuttle_neg)?)?;
    assert_eq!(d2, shuttle_neg);

    let step_fwd = MmcCommand::Step { steps: 12 };
    let (_, s1) = decode_command_sysex(&encode_command_sysex(0x00, &step_fwd)?)?;
    assert_eq!(s1, step_fwd);

    let step_back = MmcCommand::Step { steps: -5 };
    let (_, s2) = decode_command_sysex(&encode_command_sysex(0x00, &step_back)?)?;
    assert_eq!(s2, step_back);
    Ok(())
}

#[test]
fn sysex_response_roundtrip() -> Result<(), MmcError> {
    let tc = MmcTimecode::new(0, 5, 30, 10, 0, MmcFrameRate::Fps25)?;
    let mut tracks = BTreeSet::new();
    tracks.insert(2);
    tracks.insert(9);

    let responses = [
        MmcResponse::TargetTimecode { timecode: tc },
        MmcResponse::TrackRecordReady {
            armed_tracks: tracks.clone(),
        },
        MmcResponse::TrackRecordStatus {
            recording_tracks: tracks,
        },
        MmcResponse::MotionControlTally {
            state: MmcTransportState::Playing,
        },
        MmcResponse::CommandError {
            code: 0x0B,
            message: String::from("测试错误"),
        },
    ];
    for resp in responses {
        let encoded = encode_response_sysex(0x01, &resp)?;
        let (dev, decoded) = decode_response_sysex(&encoded)?;
        assert_eq!(dev, 0x01);
        match (&resp, &decoded) {
            (
                MmcResponse::CommandError { code: c1, .. },
                MmcResponse::CommandError { code: c2, .. },
            ) => assert_eq!(c1, c2),
            _ => assert_eq!(decoded, resp),
        }
    }
    Ok(())
}

#[test]
fn punch_in_requires_armed_track_and_exits_to_playing() -> Result<(), MmcError> {
    let mut sm = default_machine()?;
    let denied = sm.apply_command(MmcCommand::RecordStrobe);
    assert!(matches!(denied, Err(MmcError::NoArmedTracks)));
    assert!(sm.last_error().is_some());

    sm.apply_command(MmcCommand::CommandErrorReset)?;
    assert!(sm.last_error().is_none());

    let mut tracks = BTreeSet::new();
    tracks.insert(1);
    tracks.insert(3);
    sm.apply_command(MmcCommand::WriteRecordReady {
        armed_tracks: tracks.clone(),
    })?;
    let outcome = sm.apply_command(MmcCommand::RecordStrobe)?;
    assert_eq!(outcome.current_state, MmcTransportState::Recording);
    assert!(outcome.current_state.is_recording());
    assert_eq!(sm.recording_tracks(), &tracks);

    let exit_out = sm.apply_command(MmcCommand::RecordExit)?;
    assert_eq!(exit_out.current_state, MmcTransportState::Playing);
    assert!(sm.recording_tracks().is_empty());
    assert_eq!(sm.armed_tracks(), &tracks);
    Ok(())
}

#[test]
fn locate_complete_and_step_positioning() -> Result<(), MmcError> {
    let mut sm = default_machine()?;
    let target = MmcTimecode::new(0, 1, 0, 10, 0, MmcFrameRate::Fps25)?;
    let out = sm.apply_command(MmcCommand::Locate { target })?;
    assert_eq!(out.current_state, MmcTransportState::Locating { target });

    let settled = sm.complete_locate()?;
    assert_eq!(settled, target);
    assert_eq!(sm.position(), target);
    assert_eq!(sm.state(), MmcTransportState::Stopped);

    let stepped = sm.apply_command(MmcCommand::Step { steps: 20 })?;
    assert_eq!(stepped.current_state, MmcTransportState::Paused);
    assert_eq!(stepped.position.second, 1);
    assert_eq!(stepped.position.frame, 5);
    Ok(())
}

#[test]
fn device_id_filtering_and_all_call() -> Result<(), MmcError> {
    let cfg = MmcSpecConfig {
        device_id: 0x07,
        accept_all_call: true,
        ..MmcSpecConfig::default()
    };
    let mut sm = MmcTransportStateMachine::new(cfg)?;
    let other_play = encode_command_sysex(0x03, &MmcCommand::Play)?;
    let ignored = sm.apply_sysex(&other_play)?;
    assert!(ignored.is_none());
    assert_eq!(sm.state(), MmcTransportState::Stopped);

    let all_call_play = encode_command_sysex(0x7F, &MmcCommand::Play)?;
    let accepted = sm.apply_sysex(&all_call_play)?;
    assert!(accepted.is_some());
    assert_eq!(sm.state(), MmcTransportState::Playing);
    Ok(())
}

#[test]
fn ejected_state_blocks_rolling_until_reset() -> Result<(), MmcError> {
    let mut sm = default_machine()?;
    sm.apply_command(MmcCommand::Eject)?;
    assert_eq!(sm.state(), MmcTransportState::Ejected);
    assert!(matches!(
        sm.apply_command(MmcCommand::Play),
        Err(MmcError::InvalidStateTransition { .. })
    ));
    assert!(matches!(
        sm.apply_command(MmcCommand::Shuttle {
            speed_permille: 500
        }),
        Err(MmcError::InvalidStateTransition { .. })
    ));

    sm.apply_command(MmcCommand::MmcReset)?;
    assert_eq!(sm.state(), MmcTransportState::Stopped);
    assert_eq!(
        sm.command_counts().get(&MmcCommandKind::MmcReset).copied(),
        Some(1)
    );
    Ok(())
}

#[test]
fn record_pause_and_exit_to_stopped() -> Result<(), MmcError> {
    let mut sm = default_machine()?;
    let mut tracks = BTreeSet::new();
    tracks.insert(4);
    sm.apply_command(MmcCommand::WriteRecordReady {
        armed_tracks: tracks,
    })?;
    sm.apply_command(MmcCommand::RecordStrobe)?;
    sm.apply_command(MmcCommand::RecordPause)?;
    assert_eq!(sm.state(), MmcTransportState::RecordPaused);

    sm.apply_command(MmcCommand::RecordExit)?;
    assert_eq!(sm.state(), MmcTransportState::Stopped);
    assert!(sm.recording_tracks().is_empty());
    Ok(())
}
