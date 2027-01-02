use super::*;

fn sample_matrix() -> MonitorMatrixSpec {
    let spk_near = SpeakerSetId(1);
    let spk_far = SpeakerSetId(2);
    let spk_surround = SpeakerSetId(3);
    let src_main = MonitorSourceId(10);
    let src_cue = MonitorSourceId(20);
    let src_ref = MonitorSourceId(30);

    let mut speakers = BTreeMap::new();
    speakers.insert(
        spk_near,
        SpeakerSetSpec {
            id: spk_near,
            name: "近场监听".to_string(),
            layout: SpeakerLayout::Stereo,
            trim_db: 0.0,
            delay_ms: 0.0,
            enabled: true,
            output_bus_start: 0,
            subwoofer_enabled: true,
        },
    );
    speakers.insert(
        spk_far,
        SpeakerSetSpec {
            id: spk_far,
            name: "远场监听".to_string(),
            layout: SpeakerLayout::Stereo,
            trim_db: -3.0,
            delay_ms: 2.5,
            enabled: true,
            output_bus_start: 2,
            subwoofer_enabled: false,
        },
    );
    speakers.insert(
        spk_surround,
        SpeakerSetSpec {
            id: spk_surround,
            name: "5.1 环绕监听".to_string(),
            layout: SpeakerLayout::Surround51,
            trim_db: -1.5,
            delay_ms: 1.0,
            enabled: true,
            output_bus_start: 4,
            subwoofer_enabled: true,
        },
    );

    let mut sources = BTreeMap::new();
    sources.insert(
        src_main,
        MonitorSourceSpec {
            id: src_main,
            name: "主混音".to_string(),
            kind: MonitorSourceKind::MainMix,
            trim_db: 0.0,
            mono_sum_allowed: true,
            enabled: true,
        },
    );
    sources.insert(
        src_cue,
        MonitorSourceSpec {
            id: src_cue,
            name: "棚内返听".to_string(),
            kind: MonitorSourceKind::CueMix,
            trim_db: 0.0,
            mono_sum_allowed: true,
            enabled: true,
        },
    );
    sources.insert(
        src_ref,
        MonitorSourceSpec {
            id: src_ref,
            name: "母带参考".to_string(),
            kind: MonitorSourceKind::ReferenceTrack,
            trim_db: -2.0,
            mono_sum_allowed: true,
            enabled: true,
        },
    );

    let mut routes = BTreeMap::new();
    routes.insert(
        (src_main, spk_near),
        MatrixRouteEntry {
            source_id: src_main,
            speaker_set_id: spk_near,
            gain_db: 0.0,
            active: true,
            crossfeed_allowed: false,
        },
    );
    routes.insert(
        (src_main, spk_far),
        MatrixRouteEntry {
            source_id: src_main,
            speaker_set_id: spk_far,
            gain_db: 0.0,
            active: true,
            crossfeed_allowed: false,
        },
    );
    routes.insert(
        (src_ref, spk_near),
        MatrixRouteEntry {
            source_id: src_ref,
            speaker_set_id: spk_near,
            gain_db: -1.0,
            active: false,
            crossfeed_allowed: false,
        },
    );

    let mut talkback = TalkbackSpec::default();
    talkback.targets.insert(TalkbackTarget::CueBus(1));
    talkback.targets.insert(TalkbackTarget::SpeakerSet(spk_far));

    MonitorMatrixSpec {
        speakers,
        sources,
        routes,
        talkback,
        dim: DimSpec::default(),
        routing_policy: RoutingPolicy::ExclusiveSpeakerSet,
        max_active_speakers: 2,
        max_active_sources: 2,
        snapshots: BTreeMap::new(),
    }
}

#[test]
fn validate_sample_matrix_succeeds() {
    let spec = sample_matrix();
    assert!(spec.validate().is_ok());
    let summary = spec.canonical_summary();
    assert_eq!(summary.speaker_count, 3);
    assert_eq!(summary.enabled_speaker_count, 3);
    assert_eq!(summary.source_count, 3);
    assert_eq!(summary.route_count, 3);
    assert_eq!(summary.active_route_count, 2);
    assert_eq!(summary.talkback_target_count, 2);
    assert_eq!(summary.bus_overlap_count, 0);
}

#[test]
fn detect_output_bus_overlap_reports_chinese_error() {
    let mut spec = sample_matrix();
    if let Some(far) = spec.speakers.get_mut(&SpeakerSetId(2)) {
        far.output_bus_start = 1;
    }
    let err = spec.validate();
    assert!(matches!(
        err,
        Err(MonitorMatrixError::OutputBusOverlap {
            first: SpeakerSetId(1),
            second: SpeakerSetId(2),
            start: 1,
            end: 2
        })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("输出总线存在重叠"));
    }
}

#[test]
fn talkback_and_manual_dim_take_stronger_attenuation() {
    let mut spec = sample_matrix();
    spec.dim.dim_db = -18.0;
    spec.talkback.dim_amount_db = -24.0;
    spec.talkback.mode = TalkbackMode::Momentary;

    let mut state = MonitorMatrixState::default();
    state.active_speakers.insert(SpeakerSetId(1));
    state.master_level_db = -6.0;
    state.manual_dim = true;
    state.talkback_engaged = true;

    let eval = spec.evaluate_control_room_gain(&state);
    assert!(eval.is_ok());
    if let Ok(g) = eval {
        assert!(g.talkback_active);
        assert!(g.dim_applied);
        assert!((g.dim_attenuation_db - (-24.0)).abs() < 1e-9);
        let spk = g.speaker_gains.get(&SpeakerSetId(1));
        assert!(spk.is_some());
        if let Some(s) = spk {
            assert!((s.effective_gain_db - (-30.0)).abs() < 1e-9);
            assert!(s.subwoofer_active);
        }
    }
}

#[test]
fn talkback_auto_modes_follow_transport_state() {
    let mut spec = sample_matrix();
    spec.talkback.mode = TalkbackMode::AutoOnStop;
    let mut state = MonitorMatrixState::default();
    assert!(spec.is_talkback_effective(&state));

    state.transport_playing = true;
    assert!(!spec.is_talkback_effective(&state));

    spec.talkback.mode = TalkbackMode::AutoOnRecordStop;
    state.transport_playing = false;
    state.transport_recording = true;
    assert!(!spec.is_talkback_effective(&state));

    state.transport_recording = false;
    assert!(spec.is_talkback_effective(&state));

    spec.talkback.mode = TalkbackMode::Disabled;
    state.talkback_engaged = true;
    assert!(!spec.is_talkback_effective(&state));
}

#[test]
fn exclusive_vs_additive_speaker_switching() {
    let mut spec = sample_matrix();
    let mut state = MonitorMatrixState::default();
    assert!(spec.select_speaker_set(&mut state, SpeakerSetId(1)).is_ok());
    assert!(spec.select_speaker_set(&mut state, SpeakerSetId(2)).is_ok());
    assert_eq!(state.active_speakers.len(), 1);
    assert!(state.active_speakers.contains(&SpeakerSetId(2)));

    spec.routing_policy = RoutingPolicy::AdditiveSpeakerSets;
    spec.max_active_speakers = 2;
    assert!(spec.select_speaker_set(&mut state, SpeakerSetId(1)).is_ok());
    assert_eq!(state.active_speakers.len(), 2);

    let err = spec.select_speaker_set(&mut state, SpeakerSetId(3));
    assert!(matches!(
        err,
        Err(MonitorMatrixError::MaxActiveSpeakersExceeded { limit: 2 })
    ));
}

#[test]
fn reference_lock_blocks_master_change_and_uses_reference_level() {
    let spec = sample_matrix();
    let mut state = MonitorMatrixState::default();
    state.active_speakers.insert(SpeakerSetId(1));
    state.master_level_db = -3.0;
    state.reference_level_db = -18.0;
    state.reference_locked = true;

    let err = spec.set_master_level_db(&mut state, -10.0);
    assert!(matches!(err, Err(MonitorMatrixError::ReferenceLevelLocked)));

    let eval = spec.evaluate_control_room_gain(&state);
    assert!(eval.is_ok());
    if let Ok(g) = eval {
        assert!((g.base_level_db - (-18.0)).abs() < 1e-9);
        if let Some(s) = g.speaker_gains.get(&SpeakerSetId(1)) {
            assert!((s.effective_gain_db - (-18.0)).abs() < 1e-9);
        }
    }
}

#[test]
fn snapshot_save_and_recall_roundtrip() {
    let mut spec = sample_matrix();
    let mut state = MonitorMatrixState::default();
    state.active_speakers.insert(SpeakerSetId(2));
    state.active_sources.insert(MonitorSourceId(10));
    state.master_level_db = -12.0;
    state.monitor_mode = MonitorMode::MonoSum;
    state.manual_dim = true;

    assert!(spec.save_snapshot("混音核对", &state).is_ok());

    state.active_speakers.clear();
    state.active_sources.clear();
    state.master_level_db = 0.0;
    state.monitor_mode = MonitorMode::Normal;
    state.manual_dim = false;

    assert!(spec.recall_snapshot("混音核对", &mut state).is_ok());
    assert!(state.active_speakers.contains(&SpeakerSetId(2)));
    assert!(state.active_sources.contains(&MonitorSourceId(10)));
    assert!((state.master_level_db - (-12.0)).abs() < 1e-9);
    assert_eq!(state.monitor_mode, MonitorMode::MonoSum);
    assert!(state.manual_dim);
}

#[test]
fn invalid_talkback_target_and_ranges_fail_validation() {
    let mut spec = sample_matrix();
    spec.talkback
        .targets
        .insert(TalkbackTarget::SpeakerSet(SpeakerSetId(99)));
    assert!(matches!(
        spec.validate(),
        Err(MonitorMatrixError::TalkbackTargetSpeakerMissing(
            SpeakerSetId(99)
        ))
    ));

    let mut spec2 = sample_matrix();
    spec2.dim.dim_db = -1.0;
    assert!(matches!(
        spec2.validate(),
        Err(MonitorMatrixError::InvalidGainDb {
            field: "dim.dim_db",
            ..
        })
    ));
}

#[test]
fn db_to_linear_handles_floor_and_unity() {
    assert!((db_to_linear(0.0) - 1.0).abs() < 1e-12);
    assert!((db_to_linear(-20.0) - 0.1).abs() < 1e-12);
    assert_eq!(db_to_linear(-120.0), 0.0);
    assert_eq!(db_to_linear(f64::NAN), 0.0);
}
