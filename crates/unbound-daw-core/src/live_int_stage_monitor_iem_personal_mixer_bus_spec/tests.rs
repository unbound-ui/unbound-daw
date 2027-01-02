use super::*;
use std::collections::BTreeMap;

fn make_system() -> IemPersonalMixerSystem {
    let mut sys = match IemPersonalMixerSystem::new("stage-main", 48_000) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "{err}");
            loop {}
        }
    };
    let r = sys.register_bus(
        "bus-vocal",
        "林默",
        MusicianRole::Vocalist,
        OutputMode::StereoIem,
    );
    assert!(r.is_ok());
    let stem_v = match IemStemChannel::new("vox-lead", "主唱人声", StemCategory::LeadVocal) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "{err}");
            loop {}
        }
    };
    let stem_click = match IemStemChannel::new("click", "节拍器", StemCategory::ClickTrack) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "{err}");
            loop {}
        }
    };
    assert!(sys.add_stem("bus-vocal", stem_v).is_ok());
    assert!(sys.add_stem("bus-vocal", stem_click).is_ok());
    sys
}

#[test]
fn register_bus_and_reject_duplicate_and_invalid_sample_rate() {
    let bad_rate = IemPersonalMixerSystem::new("bad", 22_050);
    assert!(matches!(bad_rate, Err(IemError::InvalidAudioParam(_))));

    let mut sys = make_system();
    let dup = sys.register_bus(
        "bus-vocal",
        "重复",
        MusicianRole::Drummer,
        OutputMode::DualMono,
    );
    assert!(matches!(dup, Err(IemError::BusAlreadyExists(_))));
}

#[test]
fn safety_limiter_rejects_unsafe_ceiling_and_global_lock() {
    let mut sys = make_system();
    let unsafe_cfg = HearingSafetyLimiterConfig {
        ceiling_dbfs: -0.2,
        ..HearingSafetyLimiterConfig::default()
    };
    assert!(matches!(
        sys.update_limiter_config("bus-vocal", unsafe_cfg),
        Err(IemError::SafetyPolicyViolation(_))
    ));

    let hot_cfg = HearingSafetyLimiterConfig {
        ceiling_dbfs: -1.5,
        ..HearingSafetyLimiterConfig::default()
    };
    assert!(matches!(
        sys.update_limiter_config("bus-vocal", hot_cfg.clone()),
        Err(IemError::SafetyPolicyViolation(_))
    ));

    sys.set_global_safety_lock(false);
    assert!(sys.update_limiter_config("bus-vocal", hot_cfg).is_ok());
}

#[test]
fn sanitize_sample_clears_nan_inf_and_denormals() {
    assert_eq!(sanitize_sample(f64::NAN), (0.0, true));
    assert_eq!(sanitize_sample(f64::INFINITY), (0.0, true));
    assert_eq!(sanitize_sample(f64::NEG_INFINITY), (0.0, true));
    assert_eq!(sanitize_sample(1.0e-35), (0.0, true));
    assert_eq!(sanitize_sample(0.0), (0.0, false));
    assert_eq!(sanitize_sample(0.25), (0.25, false));
}

#[test]
fn process_bus_frame_enforces_ceiling_and_triggers_emergency_mute() {
    let mut sys = make_system();
    let mut frames = BTreeMap::new();
    frames.insert(
        "vox-lead".to_string(),
        StereoFrame {
            left: 0.75,
            right: 0.75,
        },
    );
    let input = IemMixBatchInput {
        stem_frames: frames,
        ambient_mic_frame: StereoFrame::silence(),
        talkback_active: false,
        between_songs_mode: false,
        frame_duration_ms: 5.0,
    };
    let res = match sys.process_bus_frame("bus-vocal", &input) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let ceiling_lin = db_to_linear(-6.0);
    assert!(res.output_frame.left.abs() <= ceiling_lin + 1.0e-9);
    assert!(res.output_frame.right.abs() <= ceiling_lin + 1.0e-9);
    assert!(res.limiter_reduction_db < 0.0);
    assert!(!res.emergency_triggered);

    let mut spike_frames = BTreeMap::new();
    spike_frames.insert(
        "vox-lead".to_string(),
        StereoFrame {
            left: 2.5,
            right: 2.5,
        },
    );
    let spike_input = IemMixBatchInput {
        stem_frames: spike_frames,
        ambient_mic_frame: StereoFrame::silence(),
        talkback_active: false,
        between_songs_mode: false,
        frame_duration_ms: 5.0,
    };
    let spike_res = match sys.process_bus_frame("bus-vocal", &spike_input) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(spike_res.emergency_triggered);
    assert_eq!(spike_res.output_frame, StereoFrame::silence());
    assert!(matches!(
        sys.clear_emergency_mute("bus-vocal", false),
        Err(IemError::SafetyPolicyViolation(_))
    ));
    assert!(sys.clear_emergency_mute("bus-vocal", true).is_ok());
}

#[test]
fn ambient_ducking_state_machine_and_between_songs_open() {
    let mut sys = make_system();
    let mut loud = BTreeMap::new();
    loud.insert(
        "vox-lead".to_string(),
        StereoFrame {
            left: 0.4,
            right: 0.4,
        },
    );
    let input_attack = IemMixBatchInput {
        stem_frames: loud,
        ambient_mic_frame: StereoFrame {
            left: 0.1,
            right: 0.1,
        },
        talkback_active: false,
        between_songs_mode: false,
        frame_duration_ms: 10.0,
    };
    let r1 = match sys.process_bus_frame("bus-vocal", &input_attack) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(r1.ambient_gain_applied_db < 0.0);
    assert!(matches!(
        r1.ducking_state,
        DuckingState::Ducking | DuckingState::Attacking
    ));

    let input_between = IemMixBatchInput {
        stem_frames: BTreeMap::new(),
        ambient_mic_frame: StereoFrame {
            left: 0.1,
            right: 0.1,
        },
        talkback_active: false,
        between_songs_mode: true,
        frame_duration_ms: 50.0,
    };
    let mut last_state = r1.ducking_state;
    let mut last_gain = r1.ambient_gain_applied_db;
    for _ in 0..80 {
        let r2 = match sys.process_bus_frame("bus-vocal", &input_between) {
            Ok(r) => r,
            Err(err) => {
                assert!(false, "{err}");
                return;
            }
        };
        last_state = r2.ducking_state;
        last_gain = r2.ambient_gain_applied_db;
    }
    assert_eq!(last_state, DuckingState::Open);
    assert!(last_gain.abs() < 0.05);
}

#[test]
fn solo_isolation_and_output_modes_and_nan_counting() {
    let mut sys = make_system();
    assert!(
        sys.update_stem_mix("bus-vocal", "click", 0.0, 0.0, false, true)
            .is_ok()
    );

    let mut frames = BTreeMap::new();
    frames.insert(
        "vox-lead".to_string(),
        StereoFrame {
            left: f64::NAN,
            right: 0.3,
        },
    );
    frames.insert(
        "click".to_string(),
        StereoFrame {
            left: 0.1,
            right: 0.1,
        },
    );
    let input = IemMixBatchInput {
        stem_frames: frames,
        ambient_mic_frame: StereoFrame {
            left: f64::INFINITY,
            right: 0.0,
        },
        talkback_active: true,
        between_songs_mode: false,
        frame_duration_ms: 5.0,
    };
    let r = match sys.process_bus_frame("bus-vocal", &input) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(r.sanitized_samples, 2);
    assert!(r.output_frame.left.is_finite());
    assert!(r.output_frame.right.is_finite());

    assert!(
        sys.register_bus(
            "bus-wedge",
            "陈晨",
            MusicianRole::Guitarist,
            OutputMode::MonoFloorWedge
        )
        .is_ok()
    );
    let g_stem = match IemStemChannel::new("gtr", "电吉他", StemCategory::Guitar) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(sys.add_stem("bus-wedge", g_stem).is_ok());
    let mut g_frames = BTreeMap::new();
    g_frames.insert(
        "gtr".to_string(),
        StereoFrame {
            left: 0.2,
            right: 0.2,
        },
    );
    let g_res = match sys.process_bus_frame(
        "bus-wedge",
        &IemMixBatchInput {
            stem_frames: g_frames,
            ambient_mic_frame: StereoFrame::silence(),
            talkback_active: false,
            between_songs_mode: false,
            frame_duration_ms: 5.0,
        },
    ) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(g_res.output_frame.right, 0.0);
    assert!(g_res.output_frame.left.abs() > 0.0);
}

#[test]
fn snapshot_and_spec_summary_and_capacity_bounds() {
    let mut sys = make_system();
    let snap = sys.snapshot();
    assert_eq!(snap.bus_count, 1);
    assert!(snap.global_safety_lock);
    assert!(snap.emergency_muted_buses.is_empty());
    let summary = sys.encode_spec_summary();
    assert!(summary.contains("system_id=stage-main"));
    assert!(summary.contains("bus=bus-vocal"));
    assert_eq!(
        IemPersonalMixerSystem::safety_ceiling_bounds_dbfs(),
        (-36.0, -1.0)
    );
    assert_eq!(IemPersonalMixerSystem::max_bus_capacity(), 32);

    let bypass = AmbientMicDuckingConfig {
        enabled: false,
        ..AmbientMicDuckingConfig::default()
    };
    assert!(sys.update_ducking_config("bus-vocal", bypass).is_ok());
    let snap2 = sys.snapshot();
    assert_eq!(snap2.buses[0].ducking_state, DuckingState::ForcedBypass);
}
