use super::{
    CueBusConfig, CueBusId, CueMatrixError, CueMatrixSpec, CueSendRoute, HeadphoneSensitivitySpec,
    MetronomeInjection, MoreMeProfile, SafetyLimiterConfig, SafetyLimiterState, SendTapPoint,
    SourceChannelId, SourceChannelSpec, TalkbackInjection, TalkbackMode, constant_power_pan,
    db_to_linear, linear_to_db,
};
use std::collections::{BTreeMap, BTreeSet};

fn build_studio_spec() -> CueMatrixSpec {
    let mut buses = BTreeMap::new();
    buses.insert(
        CueBusId(1),
        CueBusConfig {
            id: CueBusId(1),
            name: String::from("主唱耳机返送"),
            output_left_channel: 2,
            output_right_channel: 3,
            master_gain_db: 0.0,
            pan_balance: 0.0,
            mute: false,
            dsp_insert_latency_samples: 0,
            target_latency_ms: 4.0,
            safety_limiter: SafetyLimiterConfig::default(),
        },
    );
    buses.insert(
        CueBusId(2),
        CueBusConfig {
            id: CueBusId(2),
            name: String::from("鼓手耳机返送"),
            output_left_channel: 4,
            output_right_channel: 5,
            master_gain_db: 0.0,
            pan_balance: 0.0,
            mute: false,
            dsp_insert_latency_samples: 256,
            target_latency_ms: 4.0,
            safety_limiter: SafetyLimiterConfig {
                peak_limit_db_spl: 98.0,
                ..SafetyLimiterConfig::default()
            },
        },
    );

    let mut sources = BTreeMap::new();
    sources.insert(
        SourceChannelId(10),
        SourceChannelSpec {
            id: SourceChannelId(10),
            name: String::from("主唱麦克风"),
            main_fader_db: -6.0,
            main_pan: 0.0,
            main_mute: false,
            insert_bypass: false,
            insert_gain_db: 2.0,
            is_vocal_or_instrument_anchor: true,
        },
    );
    sources.insert(
        SourceChannelId(20),
        SourceChannelSpec {
            id: SourceChannelId(20),
            name: String::from("立体声伴奏"),
            main_fader_db: -3.0,
            main_pan: 0.25,
            main_mute: false,
            insert_bypass: false,
            insert_gain_db: 0.0,
            is_vocal_or_instrument_anchor: false,
        },
    );

    let mut sends = BTreeMap::new();
    sends.insert(
        (SourceChannelId(10), CueBusId(1)),
        CueSendRoute {
            source_id: SourceChannelId(10),
            bus_id: CueBusId(1),
            tap_point: SendTapPoint::PreFader,
            send_level_db: 0.0,
            pan: 0.0,
            follow_main_pan: false,
            mute: false,
            phase_invert: false,
        },
    );
    sends.insert(
        (SourceChannelId(20), CueBusId(1)),
        CueSendRoute {
            source_id: SourceChannelId(20),
            bus_id: CueBusId(1),
            tap_point: SendTapPoint::PostFader,
            send_level_db: -2.0,
            pan: -0.5,
            follow_main_pan: true,
            mute: false,
            phase_invert: false,
        },
    );
    sends.insert(
        (SourceChannelId(10), CueBusId(2)),
        CueSendRoute {
            source_id: SourceChannelId(10),
            bus_id: CueBusId(2),
            tap_point: SendTapPoint::PreInsert,
            send_level_db: -4.0,
            pan: 0.0,
            follow_main_pan: false,
            mute: false,
            phase_invert: false,
        },
    );

    let mut metro_buses = BTreeSet::new();
    metro_buses.insert(CueBusId(2));

    CueMatrixSpec {
        sample_rate_hz: 48_000,
        buffer_frames: 64,
        hardware_roundtrip_samples: 96,
        buses,
        sources,
        sends,
        more_me_profiles: BTreeMap::new(),
        metronome: MetronomeInjection {
            enabled: true,
            click_level_db: -12.0,
            accent_level_db: -9.0,
            pan: 0.0,
            count_in_only: false,
            mute_during_playback: false,
            target_buses: metro_buses,
        },
        talkback: TalkbackInjection::default(),
    }
}

#[test]
fn validates_baseline_studio_matrix_and_routing_plan() -> Result<(), CueMatrixError> {
    let spec = build_studio_spec();
    let plan = spec.plan_routing()?;
    assert_eq!(plan.bus_count, 2);
    assert_eq!(plan.total_active_sends, 3);
    assert_eq!(
        plan.physical_output_assignments.get(&CueBusId(1)),
        Some(&(2, 3))
    );
    assert_eq!(
        plan.physical_output_assignments.get(&CueBusId(2)),
        Some(&(4, 5))
    );
    assert!(plan.safety_protected_buses.contains(&CueBusId(1)));
    assert!(plan.safety_protected_buses.contains(&CueBusId(2)));
    assert!(!plan.direct_monitor_bypass_buses.contains(&CueBusId(1)));
    assert!(plan.direct_monitor_bypass_buses.contains(&CueBusId(2)));
    Ok(())
}

#[test]
fn rejects_duplicate_physical_outputs_and_bad_sample_rate() {
    let mut spec = build_studio_spec();
    spec.sample_rate_hz = 22_050;
    assert!(matches!(
        spec.validate(),
        Err(CueMatrixError::InvalidSampleRate(22_050))
    ));

    let mut dup = build_studio_spec();
    if let Some(bus2) = dup.buses.get_mut(&CueBusId(2)) {
        bus2.output_left_channel = 3;
    }
    assert!(matches!(
        dup.validate(),
        Err(CueMatrixError::DuplicateOutputChannel(3))
    ));
}

#[test]
fn pre_insert_pre_fader_and_post_fader_taps_behave_independently() -> Result<(), CueMatrixError> {
    let mut spec = build_studio_spec();
    if let Some(vocal) = spec.sources.get_mut(&SourceChannelId(10)) {
        vocal.main_mute = true;
    }
    if let Some(backing) = spec.sources.get_mut(&SourceChannelId(20)) {
        backing.main_mute = true;
    }
    let peaks = BTreeMap::new();
    let eval1 = spec.evaluate_bus(CueBusId(1), &peaks, true, true)?;
    let vocal_send = eval1
        .effective_sends
        .get(&SourceChannelId(10))
        .ok_or(CueMatrixError::UnknownSourceChannel(SourceChannelId(10)))?;
    assert!((vocal_send.effective_db - 2.0).abs() < 1.0e-9);

    let backing_send = eval1
        .effective_sends
        .get(&SourceChannelId(20))
        .ok_or(CueMatrixError::UnknownSourceChannel(SourceChannelId(20)))?;
    assert_eq!(backing_send.left_linear, 0.0);
    assert_eq!(backing_send.right_linear, 0.0);

    let eval2 = spec.evaluate_bus(CueBusId(2), &peaks, true, true)?;
    let pre_insert_send = eval2
        .effective_sends
        .get(&SourceChannelId(10))
        .ok_or(CueMatrixError::UnknownSourceChannel(SourceChannelId(10)))?;
    assert!((pre_insert_send.effective_db - (-4.0)).abs() < 1.0e-9);
    Ok(())
}

#[test]
fn more_me_boosts_owner_and_ducks_other_sources() -> Result<(), CueMatrixError> {
    let mut spec = build_studio_spec();
    spec.more_me_profiles.insert(
        CueBusId(1),
        MoreMeProfile {
            bus_id: CueBusId(1),
            owner_source_id: SourceChannelId(10),
            enabled: true,
            boost_db: 4.5,
            duck_other_db: 3.0,
            solo_in_cue: false,
        },
    );
    let eval = spec.evaluate_bus(CueBusId(1), &BTreeMap::new(), false, true)?;
    assert!(eval.more_me_active);
    let vocal = eval
        .effective_sends
        .get(&SourceChannelId(10))
        .ok_or(CueMatrixError::UnknownSourceChannel(SourceChannelId(10)))?;
    let backing = eval
        .effective_sends
        .get(&SourceChannelId(20))
        .ok_or(CueMatrixError::UnknownSourceChannel(SourceChannelId(20)))?;
    assert!(vocal.more_me_boosted);
    assert!((vocal.effective_db - 6.5).abs() < 1.0e-9);
    assert!(backing.more_me_ducked);
    assert!((backing.effective_db - (-8.0)).abs() < 1.0e-9);
    Ok(())
}

#[test]
fn talkback_dims_music_and_enforces_recording_latch_lock() -> Result<(), CueMatrixError> {
    let mut spec = build_studio_spec();
    spec.talkback.mode = TalkbackMode::Latching;
    spec.talkback.record_latch_lock = true;
    assert!(matches!(
        spec.set_talkback_active(CueBusId(1), true, true),
        Err(CueMatrixError::TalkbackLockedDuringRecording(CueBusId(1)))
    ));

    spec.talkback.mode = TalkbackMode::Momentary;
    spec.set_talkback_active(CueBusId(1), true, true)?;
    let eval = spec.evaluate_bus(CueBusId(1), &BTreeMap::new(), true, false)?;
    assert!(eval.talkback_active);
    assert!((eval.talkback_gain_db - (-6.0)).abs() < 1.0e-9);
    let vocal = eval
        .effective_sends
        .get(&SourceChannelId(10))
        .ok_or(CueMatrixError::UnknownSourceChannel(SourceChannelId(10)))?;
    assert!(vocal.talkback_dimmed);
    assert!((vocal.effective_db - (-16.0)).abs() < 1.0e-9);
    Ok(())
}

#[test]
fn safety_limiter_caps_loud_stereo_frame_and_tracks_state() -> Result<(), CueMatrixError> {
    let spec = build_studio_spec();
    let mut state = SafetyLimiterState::default();
    let (out_l, out_r) = spec.process_stereo_frame(CueBusId(1), 2.5, -2.5, &mut state)?;
    assert!(state.active);
    assert_eq!(state.tripped_count, 1);
    assert!(state.current_gain_reduction_db > 0.0);
    let ceiling = db_to_linear(-1.0);
    assert!(out_l.abs() <= ceiling + 1.0e-9);
    assert!(out_r.abs() <= ceiling + 1.0e-9);
    assert!(state.last_estimated_spl_db <= 100.5);
    assert!(matches!(
        spec.process_stereo_frame(CueBusId(1), f64::NAN, 0.0, &mut state),
        Err(CueMatrixError::NonFiniteAudioSample)
    ));
    Ok(())
}

#[test]
fn headphone_spec_and_pan_helpers_stay_numerically_consistent() -> Result<(), CueMatrixError> {
    let hp = HeadphoneSensitivitySpec::default();
    hp.validate()?;
    assert!(hp.estimate_spl_db(0.0) > hp.estimate_spl_db(-12.0));
    assert_eq!(hp.estimate_spl_db(-120.0), 0.0);
    let (l, r) = constant_power_pan(0.0);
    assert!((l * l + r * r - 1.0).abs() < 1.0e-12);
    assert!((linear_to_db(db_to_linear(-9.5)) - (-9.5)).abs() < 1.0e-9);
    Ok(())
}

#[test]
fn error_messages_are_simplified_chinese_and_non_empty() {
    let err = CueMatrixError::UnknownCueBus(CueBusId(9));
    let msg = err.to_string();
    assert!(msg.contains("耳机返送总线"));
    assert!(msg.contains('9'));
}
