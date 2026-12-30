use crate::id::IdAllocator;
use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

use super::{
    BandSoloMode, CONTROL_ROOM_EXTENSION_KEY, CONTROL_ROOM_SCHEMA_VERSION, ChannelCheckMode,
    ChannelMapping, ControlRoomAction, ControlRoomError, CrossfeedPreset, CueBusId, CueSendRoute,
    CueSendTap, KScaleMode, LR4_HIGH_MID_AIR_HZ, LR4_LOW_MID_HIGH_MID_HZ, LR4_SUB_LOW_MID_HZ,
    MAX_CUE_LEVEL_DB, MAX_DIM_AMOUNT_DB, MAX_MASTER_LEVEL_DB, MAX_OUTPUT_PAIR_INDEX,
    MAX_SLOT_DELAY_MS, MAX_SLOT_TRIM_DB, MIN_DIM_AMOUNT_DB, MIN_MASTER_LEVEL_DB, MIN_SLOT_TRIM_DB,
    MonitorChannelLayout, MonitorControllerState, MonitorSlotId, SpeakerSimProfile, TalkbackMode,
    decode_control_room_json, decode_control_room_json_lenient, encode_control_room_json,
    load_project_control_room, store_project_control_room,
};

#[test]
fn monitor_slots_switching_calibration_and_boundaries() {
    let mut state = MonitorControllerState::default();
    assert_eq!(state.active_slot, MonitorSlotId::SpeakerA);

    for slot in MonitorSlotId::ALL {
        state
            .apply(ControlRoomAction::SelectMonitorSlot(slot))
            .unwrap();
        assert_eq!(state.active_slot, slot);
        assert_eq!(MonitorSlotId::from_index(slot.index()).unwrap(), slot);
    }
    assert!(matches!(
        MonitorSlotId::from_index(4),
        Err(ControlRoomError::InvalidMonitorSlot { index: 4 })
    ));

    state
        .apply(ControlRoomAction::SetSlotTrimDb {
            slot: MonitorSlotId::SpeakerB,
            trim_db: -6.5,
        })
        .unwrap();
    state
        .apply(ControlRoomAction::SetSlotDelayOffsetMs {
            slot: MonitorSlotId::SpeakerB,
            delay_offset_ms: 12.25,
        })
        .unwrap();
    state
        .apply(ControlRoomAction::SetSlotOutputPair {
            slot: MonitorSlotId::SpeakerB,
            output_pair: 4,
        })
        .unwrap();
    state
        .apply(ControlRoomAction::SetSlotChannelLayout {
            slot: MonitorSlotId::SpeakerB,
            layout: MonitorChannelLayout::Mono,
        })
        .unwrap();

    let slot_b = state.topology.slot(MonitorSlotId::SpeakerB);
    assert!((slot_b.trim_db - (-6.5)).abs() < 1e-6);
    assert!((slot_b.delay_offset_ms - 12.25).abs() < 1e-6);
    assert_eq!(slot_b.output_pair, 4);
    assert_eq!(
        slot_b.channel_mapping,
        ChannelMapping {
            left_channel: 8,
            right_channel: 9,
        }
    );
    assert_eq!(slot_b.channel_layout, MonitorChannelLayout::Mono);

    state
        .apply(ControlRoomAction::SelectMonitorSlot(
            MonitorSlotId::SpeakerB,
        ))
        .unwrap();
    let out_b = state.evaluate_output();
    assert_eq!(out_b.effective_channel_check, ChannelCheckMode::MonoSum);
    assert!(!out_b.headphone_suite_active);
    assert!((out_b.effective_gain_db - (-6.5)).abs() < 1e-6);
    assert!((out_b.delay_offset_ms - 12.25).abs() < 1e-6);

    assert!(matches!(
        state.apply(ControlRoomAction::SetSlotTrimDb {
            slot: MonitorSlotId::SpeakerA,
            trim_db: MAX_SLOT_TRIM_DB + 0.1,
        }),
        Err(ControlRoomError::InvalidValue {
            field: "trim_db",
            ..
        })
    ));
    assert!(matches!(
        state.apply(ControlRoomAction::SetSlotTrimDb {
            slot: MonitorSlotId::SpeakerA,
            trim_db: f32::NAN,
        }),
        Err(ControlRoomError::InvalidValue {
            field: "trim_db",
            ..
        })
    ));
    assert!(matches!(
        state.apply(ControlRoomAction::SetSlotDelayOffsetMs {
            slot: MonitorSlotId::SpeakerA,
            delay_offset_ms: MAX_SLOT_DELAY_MS + 1.0,
        }),
        Err(ControlRoomError::InvalidValue {
            field: "delay_offset_ms",
            ..
        })
    ));
    assert!(matches!(
        state.apply(ControlRoomAction::SetSlotOutputPair {
            slot: MonitorSlotId::SpeakerA,
            output_pair: MAX_OUTPUT_PAIR_INDEX + 1,
        }),
        Err(ControlRoomError::InvalidOutputPair { .. })
    ));
    assert!(matches!(
        state.apply(ControlRoomAction::SetSlotChannelMapping {
            slot: MonitorSlotId::SpeakerA,
            mapping: ChannelMapping {
                left_channel: 64,
                right_channel: 1,
            },
        }),
        Err(ControlRoomError::InvalidChannelMapping { .. })
    ));

    state
        .apply(ControlRoomAction::SetSlotEnabled {
            slot: MonitorSlotId::SpeakerB,
            enabled: false,
        })
        .unwrap();
    assert_eq!(state.active_slot, MonitorSlotId::SpeakerA);
    assert!(matches!(
        state.apply(ControlRoomAction::SelectMonitorSlot(
            MonitorSlotId::SpeakerB
        )),
        Err(ControlRoomError::SlotDisabled {
            slot: MonitorSlotId::SpeakerB
        })
    ));

    state
        .apply(ControlRoomAction::SetSlotEnabled {
            slot: MonitorSlotId::SpeakerC,
            enabled: false,
        })
        .unwrap();
    state
        .apply(ControlRoomAction::SetSlotEnabled {
            slot: MonitorSlotId::Headphones,
            enabled: false,
        })
        .unwrap();
    assert!(matches!(
        state.apply(ControlRoomAction::SetSlotEnabled {
            slot: MonitorSlotId::SpeakerA,
            enabled: false,
        }),
        Err(ControlRoomError::CannotDisableLastSlot {
            slot: MonitorSlotId::SpeakerA
        })
    ));
}

#[test]
fn cue_buses_routing_matrix_solo_mute_and_bounds() {
    let mut state = MonitorControllerState::default();
    let mut ids = IdAllocator::new();
    let track_1 = ids.allocate_track().unwrap();
    let track_2 = ids.allocate_track().unwrap();

    assert!(matches!(
        CueBusId::new(4),
        Err(ControlRoomError::InvalidCueBusId { raw: 4 })
    ));

    state
        .apply(ControlRoomAction::SetCueLevelDb {
            bus: CueBusId::CUE_1,
            level_db: -3.0,
        })
        .unwrap();
    state
        .apply(ControlRoomAction::SetCueWetMix {
            bus: CueBusId::CUE_1,
            wet_mix: 0.75,
        })
        .unwrap();
    state
        .apply(ControlRoomAction::SetCueClick {
            bus: CueBusId::CUE_1,
            enabled: true,
            level_db: -9.0,
        })
        .unwrap();

    state
        .apply(ControlRoomAction::UpsertCueSend {
            bus: CueBusId::CUE_1,
            track_id: track_1,
            route: CueSendRoute {
                enabled: true,
                level_db: -4.0,
                pan: -0.5,
                tap: CueSendTap::PreFader,
                muted: false,
                solo: false,
            },
        })
        .unwrap();
    state
        .apply(ControlRoomAction::UpsertCueSend {
            bus: CueBusId::CUE_1,
            track_id: track_2,
            route: CueSendRoute {
                enabled: true,
                level_db: 0.0,
                pan: 0.5,
                tap: CueSendTap::PostFader,
                muted: false,
                solo: true,
            },
        })
        .unwrap();

    assert!(
        !state
            .topology
            .is_cue_send_effectively_audible(CueBusId::CUE_1, track_1)
            .unwrap()
    );
    assert!(
        state
            .topology
            .is_cue_send_effectively_audible(CueBusId::CUE_1, track_2)
            .unwrap()
    );

    state
        .apply(ControlRoomAction::SetCueSolo {
            bus: CueBusId::CUE_2,
            solo: true,
        })
        .unwrap();
    assert_eq!(
        state.topology.effective_cue_audibility(),
        [false, true, false, false]
    );
    assert!(
        !state
            .topology
            .is_cue_send_effectively_audible(CueBusId::CUE_1, track_2)
            .unwrap()
    );

    state
        .apply(ControlRoomAction::SetCueSolo {
            bus: CueBusId::CUE_2,
            solo: false,
        })
        .unwrap();
    state
        .apply(ControlRoomAction::SetCueMute {
            bus: CueBusId::CUE_3,
            muted: true,
        })
        .unwrap();
    assert_eq!(
        state.topology.effective_cue_audibility(),
        [true, true, false, true]
    );

    assert!(matches!(
        state.apply(ControlRoomAction::SetCueLevelDb {
            bus: CueBusId::CUE_1,
            level_db: MAX_CUE_LEVEL_DB + 0.5,
        }),
        Err(ControlRoomError::InvalidValue {
            field: "cue.level_db",
            ..
        })
    ));
    assert!(matches!(
        state.apply(ControlRoomAction::SetCueWetMix {
            bus: CueBusId::CUE_1,
            wet_mix: 1.5,
        }),
        Err(ControlRoomError::InvalidValue {
            field: "cue.wet_mix",
            ..
        })
    ));
    assert!(matches!(
        state.apply(ControlRoomAction::UpsertCueSend {
            bus: CueBusId::CUE_1,
            track_id: track_1,
            route: CueSendRoute {
                pan: 1.2,
                ..CueSendRoute::default()
            },
        }),
        Err(ControlRoomError::InvalidValue {
            field: "cue_send.pan",
            ..
        })
    ));

    let routed: Vec<_> = state.topology.routed_track_ids().into_iter().collect();
    assert_eq!(routed, vec![track_1, track_2]);

    state
        .apply(ControlRoomAction::RemoveCueSend {
            bus: CueBusId::CUE_1,
            track_id: track_1,
        })
        .unwrap();
    assert_eq!(state.topology.cue(CueBusId::CUE_1).unwrap().sends.len(), 1);
}

#[test]
fn talkback_three_modes_debounce_mutual_exclusion_and_anti_howling() {
    let mut state = MonitorControllerState::default();
    state
        .apply(ControlRoomAction::SetTalkbackDebounceMs(50))
        .unwrap();
    state
        .apply(ControlRoomAction::SetTalkbackCueTargetMask(0b0101))
        .unwrap();
    state
        .apply(ControlRoomAction::SetCueReceiveTalkback {
            bus: CueBusId::CUE_3,
            receive: false,
        })
        .unwrap();

    state
        .apply(ControlRoomAction::TalkbackPress { timestamp_ms: 100 })
        .unwrap();
    assert!(state.talkback_state.effective_active);
    assert_eq!(
        state.evaluate_output().cue_talkback_targets,
        [true, false, false, false]
    );
    state
        .apply(ControlRoomAction::TalkbackRelease { timestamp_ms: 110 })
        .unwrap();
    assert!(!state.talkback_state.effective_active);

    state
        .apply(ControlRoomAction::SetTalkbackMode(TalkbackMode::Latch))
        .unwrap();
    state
        .apply(ControlRoomAction::TalkbackPress { timestamp_ms: 200 })
        .unwrap();
    assert!(state.talkback_state.effective_active);
    assert!(matches!(
        state.apply(ControlRoomAction::TalkbackPress { timestamp_ms: 220 }),
        Err(ControlRoomError::TalkbackDebounceRejected {
            elapsed_ms: 20,
            debounce_ms: 50
        })
    ));
    assert!(state.talkback_state.effective_active);
    state
        .apply(ControlRoomAction::TalkbackPress { timestamp_ms: 260 })
        .unwrap();
    assert!(!state.talkback_state.effective_active);

    state
        .apply(ControlRoomAction::TalkbackPress { timestamp_ms: 400 })
        .unwrap();
    assert!(state.talkback_state.effective_active);
    state
        .apply(ControlRoomAction::SetTalkbackMode(TalkbackMode::Momentary))
        .unwrap();
    assert!(!state.talkback_state.effective_active);
    assert!(!state.talkback_state.latched_active);

    state
        .apply(ControlRoomAction::SetTalkbackMode(TalkbackMode::AutoOnStop))
        .unwrap();
    assert!(state.talkback_state.effective_active);
    state.on_transport_state_changed(true, false);
    assert!(!state.talkback_state.effective_active);
    state
        .apply(ControlRoomAction::TalkbackPress { timestamp_ms: 500 })
        .unwrap();
    assert!(!state.talkback_state.effective_active);
    state.on_transport_state_changed(false, true);
    assert!(!state.talkback_state.effective_active);
    state.on_transport_state_changed(false, false);
    assert!(state.talkback_state.effective_active);

    state
        .apply(ControlRoomAction::SetTalkbackMuteMainSpeakers(true))
        .unwrap();
    state
        .apply(ControlRoomAction::SelectMonitorSlot(
            MonitorSlotId::SpeakerA,
        ))
        .unwrap();
    let out_speaker = state.evaluate_output();
    assert!(out_speaker.is_muted);
    assert!(out_speaker.effective_dim_db.is_infinite());

    state
        .apply(ControlRoomAction::SelectMonitorSlot(
            MonitorSlotId::Headphones,
        ))
        .unwrap();
    let out_hp = state.evaluate_output();
    assert!(!out_hp.is_muted);
    assert!(out_hp.headphone_suite_active);
    assert!((out_hp.effective_dim_db - (-20.0)).abs() < 1e-6);

    assert!(matches!(
        state.apply(ControlRoomAction::SetTalkbackCueTargetMask(0b1_0000)),
        Err(ControlRoomError::InvalidCueTargetMask { mask: 0b1_0000 })
    ));
}

#[test]
fn monitor_controls_dim_arbitration_band_solo_k_system_and_headphone_suite() {
    let mut state = MonitorControllerState::default();
    state
        .apply(ControlRoomAction::SetDimAmountDb(-15.0))
        .unwrap();
    state
        .apply(ControlRoomAction::SetTalkbackDimDb(-24.0))
        .unwrap();
    state.apply(ControlRoomAction::SetDimActive(true)).unwrap();
    assert!((state.effective_dim_db() - (-15.0)).abs() < 1e-6);

    state
        .apply(ControlRoomAction::SetTalkbackMode(TalkbackMode::Latch))
        .unwrap();
    state
        .apply(ControlRoomAction::TalkbackPress { timestamp_ms: 100 })
        .unwrap();
    assert!((state.effective_dim_db() - (-24.0)).abs() < 1e-6);

    state
        .apply(ControlRoomAction::SetDimAmountDb(-28.0))
        .unwrap();
    assert!((state.effective_dim_db() - (-28.0)).abs() < 1e-6);

    state.apply(ControlRoomAction::ToggleMute).unwrap();
    assert!(state.effective_dim_db().is_infinite());
    assert!(state.evaluate_output().is_muted);
    state.apply(ControlRoomAction::ToggleMute).unwrap();
    assert!(!state.evaluate_output().is_muted);

    state
        .apply(ControlRoomAction::SetMasterLevelDb(MIN_MASTER_LEVEL_DB))
        .unwrap();
    assert!(state.evaluate_output().is_muted);
    state
        .apply(ControlRoomAction::SetMasterLevelDb(-6.0))
        .unwrap();
    assert!(!state.evaluate_output().is_muted);

    let channel_modes = [
        ChannelCheckMode::Stereo,
        ChannelCheckMode::MonoSum,
        ChannelCheckMode::LeftOnly,
        ChannelCheckMode::RightOnly,
        ChannelCheckMode::SideDiff,
        ChannelCheckMode::PolarityInvertLeft,
        ChannelCheckMode::PolarityInvertRight,
        ChannelCheckMode::SwapLR,
    ];
    for mode in channel_modes {
        state
            .apply(ControlRoomAction::SetChannelCheck(mode))
            .unwrap();
        assert_eq!(state.evaluate_output().effective_channel_check, mode);
    }

    assert_eq!(BandSoloMode::FullRange.crossover_bounds_hz(), (None, None));
    assert_eq!(
        BandSoloMode::Sub.crossover_bounds_hz(),
        (None, Some(LR4_SUB_LOW_MID_HZ))
    );
    assert_eq!(
        BandSoloMode::LowMid.crossover_bounds_hz(),
        (Some(LR4_SUB_LOW_MID_HZ), Some(LR4_LOW_MID_HIGH_MID_HZ))
    );
    assert_eq!(
        BandSoloMode::HighMid.crossover_bounds_hz(),
        (Some(LR4_LOW_MID_HIGH_MID_HZ), Some(LR4_HIGH_MID_AIR_HZ))
    );
    assert_eq!(
        BandSoloMode::Air.crossover_bounds_hz(),
        (Some(LR4_HIGH_MID_AIR_HZ), None)
    );
    for band in [
        BandSoloMode::FullRange,
        BandSoloMode::Sub,
        BandSoloMode::LowMid,
        BandSoloMode::HighMid,
        BandSoloMode::Air,
    ] {
        state.apply(ControlRoomAction::SetBandSolo(band)).unwrap();
        assert_eq!(state.evaluate_output().band_solo, band);
    }

    for (scale, headroom, reference) in [
        (KScaleMode::K12, 12.0_f32, -12.0_f32),
        (KScaleMode::K14, 14.0_f32, -14.0_f32),
        (KScaleMode::K20, 20.0_f32, -20.0_f32),
    ] {
        state.apply(ControlRoomAction::SetKScale(scale)).unwrap();
        assert_eq!(state.evaluate_output().k_scale, scale);
        assert!((scale.headroom_db() - headroom).abs() < 1e-6);
        assert!((scale.reference_dbfs() - reference).abs() < 1e-6);
    }

    state
        .apply(ControlRoomAction::SetCrossfeedPreset(
            CrossfeedPreset::StandardStudio,
        ))
        .unwrap();
    assert!((state.headphone_suite.itd_us - 280.0).abs() < 1e-6);
    state
        .apply(ControlRoomAction::SetCrossfeedParams {
            amount: 0.65,
            itd_us: 320.0,
            shadow_hz: 720.0,
        })
        .unwrap();
    assert_eq!(
        state.headphone_suite.crossfeed_preset,
        CrossfeedPreset::Custom
    );
    state
        .apply(ControlRoomAction::SetSpeakerSimProfile(
            SpeakerSimProfile::CarCabin,
        ))
        .unwrap();
    assert_eq!(
        state.headphone_suite.speaker_sim,
        SpeakerSimProfile::CarCabin
    );
}

#[test]
fn persistence_v1_determinism_clamping_version_check_and_project_roundtrip() {
    let mut ids = IdAllocator::new();
    let track_a = ids.allocate_track().unwrap();
    let track_b = ids.allocate_track().unwrap();
    let track_c = ids.allocate_track().unwrap();

    let mut state_forward = MonitorControllerState::default();
    state_forward
        .apply(ControlRoomAction::SelectMonitorSlot(
            MonitorSlotId::Headphones,
        ))
        .unwrap();
    state_forward
        .apply(ControlRoomAction::SetMasterLevelDb(-9.5))
        .unwrap();
    state_forward
        .apply(ControlRoomAction::SetDimActive(true))
        .unwrap();
    state_forward
        .apply(ControlRoomAction::SetChannelCheck(
            ChannelCheckMode::SideDiff,
        ))
        .unwrap();
    state_forward
        .apply(ControlRoomAction::SetBandSolo(BandSoloMode::HighMid))
        .unwrap();
    state_forward
        .apply(ControlRoomAction::SetKScale(KScaleMode::K20))
        .unwrap();
    for (track, level) in [(track_a, -3.0), (track_b, -6.0), (track_c, 1.5)] {
        state_forward
            .apply(ControlRoomAction::UpsertCueSend {
                bus: CueBusId::CUE_2,
                track_id: track,
                route: CueSendRoute {
                    level_db: level,
                    ..CueSendRoute::default()
                },
            })
            .unwrap();
    }

    let mut state_reverse = state_forward.clone();
    state_reverse.topology.cues[CueBusId::CUE_2.index()]
        .sends
        .clear();
    for (track, level) in [(track_c, 1.5), (track_a, -3.0), (track_b, -6.0)] {
        state_reverse
            .apply(ControlRoomAction::UpsertCueSend {
                bus: CueBusId::CUE_2,
                track_id: track,
                route: CueSendRoute {
                    level_db: level,
                    ..CueSendRoute::default()
                },
            })
            .unwrap();
    }

    let json_forward = encode_control_room_json(&state_forward).unwrap();
    let json_reverse = encode_control_room_json(&state_reverse).unwrap();
    assert_eq!(json_forward, json_reverse);

    let decoded = decode_control_room_json(&json_forward).unwrap();
    assert_eq!(decoded, state_forward);
    assert_eq!(encode_control_room_json(&decoded).unwrap(), json_forward);

    let upgraded = decode_control_room_json("{}").unwrap();
    assert_eq!(upgraded, MonitorControllerState::default());

    let out_of_bounds_json = r#"{
        "schema_version": 1,
        "state": {
            "master_level_db": 999.0,
            "dim_amount_db": 15.0,
            "talkback_config": {
                "talkback_dim_db": -999.0,
                "cue_target_mask": 255,
                "debounce_ms": 99999
            }
        }
    }"#;
    let clamped = decode_control_room_json(out_of_bounds_json).unwrap();
    assert!((clamped.master_level_db - MAX_MASTER_LEVEL_DB).abs() < 1e-6);
    assert!((clamped.dim_amount_db - MAX_DIM_AMOUNT_DB).abs() < 1e-6);
    assert!((clamped.talkback_config.talkback_dim_db - (-40.0)).abs() < 1e-6);
    assert_eq!(clamped.talkback_config.cue_target_mask, 0b0000_1111);
    assert_eq!(clamped.talkback_config.debounce_ms, 500);
    assert!(clamped.validate().is_ok());

    let mut nan_state = MonitorControllerState {
        master_level_db: f32::NAN,
        dim_amount_db: f32::NEG_INFINITY,
        ..MonitorControllerState::default()
    };
    nan_state.topology.slots[0].trim_db = f32::INFINITY;
    nan_state.topology.slots[1].trim_db = -99.0;
    let sanitized = nan_state.sanitized();
    assert!((sanitized.master_level_db - 0.0).abs() < 1e-6);
    assert!((sanitized.dim_amount_db - MIN_DIM_AMOUNT_DB).abs() < 1e-6);
    assert!((sanitized.topology.slots[0].trim_db - MAX_SLOT_TRIM_DB).abs() < 1e-6);
    assert!((sanitized.topology.slots[1].trim_db - MIN_SLOT_TRIM_DB).abs() < 1e-6);
    assert!(sanitized.validate().is_ok());

    let future_version_json = r#"{"schema_version": 99, "state": {}}"#;
    assert!(matches!(
        decode_control_room_json(future_version_json),
        Err(ControlRoomError::UnsupportedSchemaVersion {
            found: 99,
            supported: CONTROL_ROOM_SCHEMA_VERSION,
        })
    ));
    let (fallback_state, fell_back) = decode_control_room_json_lenient(future_version_json);
    assert!(fell_back);
    assert_eq!(fallback_state, MonitorControllerState::default());

    let mut project = Project::new(
        NonEmptyString::new("Control Room Test").unwrap(),
        Timebase::new(
            BpmMilli::new(120_000).unwrap(),
            TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
        ),
    );
    assert_eq!(
        load_project_control_room(&project).unwrap(),
        MonitorControllerState::default()
    );
    store_project_control_room(&mut project, &state_forward).unwrap();
    assert!(
        project
            .extra_fields
            .contains_key(CONTROL_ROOM_EXTENSION_KEY)
    );
    let loaded = load_project_control_room(&project).unwrap();
    assert_eq!(loaded, state_forward);
}
