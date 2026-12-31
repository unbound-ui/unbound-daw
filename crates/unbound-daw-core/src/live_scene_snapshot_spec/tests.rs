use super::*;

fn base_env() -> RuntimeEnvironment {
    let mut resources = BTreeSet::new();
    resources.insert("res:drums".to_string());
    resources.insert("res:bass".to_string());
    resources.insert("res:synth".to_string());
    RuntimeEnvironment {
        available_resources: resources,
        active_sample_rate_hz: 48_000,
        max_peak_budget_dbfs: -1.0,
    }
}

fn make_track(
    track_id: &str,
    name: &str,
    gain_db: f64,
    muted: bool,
    soloed: bool,
    output_bus: &str,
    estimated_peak_dbfs: f64,
    resource: &str,
) -> TrackSnapshot {
    let mut sends = BTreeMap::new();
    sends.insert("bus:reverb".to_string(), -12.0);
    let mut required_resources = BTreeSet::new();
    required_resources.insert(resource.to_string());
    TrackSnapshot {
        track_id: track_id.to_string(),
        name: name.to_string(),
        gain_db,
        muted,
        soloed,
        output_bus: output_bus.to_string(),
        sends,
        required_resources,
        estimated_peak_dbfs,
    }
}

fn make_scene(scene_id: &str, title: &str, tempo_bpm: f64) -> LiveSceneSnapshot {
    let mut required_buses = BTreeSet::new();
    required_buses.insert("bus:main".to_string());
    required_buses.insert("bus:reverb".to_string());

    let mut tracks = BTreeMap::new();
    tracks.insert(
        "t1".to_string(),
        make_track(
            "t1",
            "底鼓组",
            -3.0,
            false,
            false,
            "bus:main",
            -8.0,
            "res:drums",
        ),
    );
    tracks.insert(
        "t2".to_string(),
        make_track(
            "t2",
            "贝斯线",
            -2.0,
            false,
            false,
            "bus:main",
            -9.0,
            "res:bass",
        ),
    );

    LiveSceneSnapshot {
        scene_id: scene_id.to_string(),
        title: title.to_string(),
        revision: 1,
        transport: TransportSpec {
            tempo_bpm,
            time_signature: TimeSignature {
                numerator: 4,
                denominator: 4,
            },
            sample_rate_hz: 48_000,
            peak_budget_dbfs: -1.0,
        },
        tracks,
        required_buses,
        fingerprint: 0,
    }
    .with_fingerprint()
}

#[test]
fn valid_scene_passes_integrity_and_fingerprint() -> Result<(), SnapshotError> {
    let scene = make_scene("scn-intro", "开场段落", 120.0);
    scene.validate()?;
    assert_ne!(scene.fingerprint, 0);
    Ok(())
}

#[test]
fn deterministic_fingerprint_independent_of_insertion_order() {
    let mut buses = BTreeSet::new();
    buses.insert("bus:reverb".to_string());
    buses.insert("bus:main".to_string());

    let mut tracks_a = BTreeMap::new();
    tracks_a.insert(
        "t1".to_string(),
        make_track(
            "t1",
            "底鼓组",
            0.0,
            false,
            false,
            "bus:main",
            -12.0,
            "res:drums",
        ),
    );
    tracks_a.insert(
        "t2".to_string(),
        make_track(
            "t2",
            "贝斯线",
            -1.5,
            false,
            false,
            "bus:main",
            -10.0,
            "res:bass",
        ),
    );

    let mut tracks_b = BTreeMap::new();
    tracks_b.insert(
        "t2".to_string(),
        make_track(
            "t2",
            "贝斯线",
            -1.5,
            false,
            false,
            "bus:main",
            -10.0,
            "res:bass",
        ),
    );
    tracks_b.insert(
        "t1".to_string(),
        make_track(
            "t1",
            "底鼓组",
            -0.0,
            false,
            false,
            "bus:main",
            -12.0,
            "res:drums",
        ),
    );

    let scene_a = LiveSceneSnapshot {
        scene_id: "scn-order".to_string(),
        title: "顺序验证".to_string(),
        revision: 2,
        transport: TransportSpec {
            tempo_bpm: 128.0,
            time_signature: TimeSignature {
                numerator: 4,
                denominator: 4,
            },
            sample_rate_hz: 48_000,
            peak_budget_dbfs: -1.0,
        },
        tracks: tracks_a,
        required_buses: buses.clone(),
        fingerprint: 0,
    }
    .with_fingerprint();

    let scene_b = LiveSceneSnapshot {
        scene_id: "scn-order".to_string(),
        title: "顺序验证".to_string(),
        revision: 2,
        transport: TransportSpec {
            tempo_bpm: 128.0,
            time_signature: TimeSignature {
                numerator: 4,
                denominator: 4,
            },
            sample_rate_hz: 48_000,
            peak_budget_dbfs: -1.0,
        },
        tracks: tracks_b,
        required_buses: buses,
        fingerprint: 0,
    }
    .with_fingerprint();

    assert_eq!(scene_a.fingerprint, scene_b.fingerprint);
}

#[test]
fn tampered_scene_fails_fingerprint_verification() {
    let mut scene = make_scene("scn-tamper", "篡改检测", 120.0);
    if let Some(track) = scene.tracks.get_mut("t1") {
        track.gain_db = 2.0;
    }
    let err = scene.verify_fingerprint();
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.message.contains("指纹不匹配"));
    }
}

#[test]
fn preflight_rejects_missing_resource_sample_rate_and_peak_budget() {
    let env = base_env();
    let mut scene = make_scene("scn-bad", "异常预检", 140.0);
    scene.transport.sample_rate_hz = 96_000;
    if let Some(track) = scene.tracks.get_mut("t1") {
        track.required_resources.insert("res:missing".to_string());
        track.estimated_peak_dbfs = 0.0;
        track.gain_db = 3.0;
    }
    scene = scene.with_fingerprint();

    let report = preflight_scene(&scene, &env);
    assert!(!report.ready);
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.kind == PreflightIssueKind::MissingResource)
    );
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.kind == PreflightIssueKind::SampleRateMismatch)
    );
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.kind == PreflightIssueKind::PeakBudgetExceeded)
    );
}

#[test]
fn scene_diff_reports_only_changed_parameters() {
    let scene_a = make_scene("scn-a", "主歌", 120.0);
    let mut scene_b = scene_a.clone();
    scene_b.scene_id = "scn-b".to_string();
    scene_b.title = "副歌".to_string();
    scene_b.transport.tempo_bpm = 124.0;
    if let Some(track) = scene_b.tracks.get_mut("t2") {
        track.gain_db = 0.5;
        track.muted = true;
    }
    scene_b = scene_b.with_fingerprint();

    let diff = compute_scene_diff(Some(&scene_a), &scene_b);
    assert!(!diff.is_noop());
    assert_eq!(diff.changed_track_count, 1);
    assert_eq!(diff.unchanged_track_count, 1);
    assert_eq!(diff.total_parameter_changes, 3);
    assert!(
        diff.deltas
            .iter()
            .any(|d| d.kind == ParameterChangeKind::TempoBpm)
    );
    assert!(
        diff.deltas
            .iter()
            .any(|d| d.kind == ParameterChangeKind::TrackGainDb)
    );
    assert!(
        diff.deltas
            .iter()
            .any(|d| d.kind == ParameterChangeKind::TrackMuted)
    );

    let same_diff = compute_scene_diff(Some(&scene_a), &scene_a);
    assert!(same_diff.is_noop());
    assert_eq!(same_diff.unchanged_track_count, 2);
}

#[test]
fn controller_switches_safely_and_rolls_back_last_safe_scene() -> Result<(), SwitchError> {
    let mut controller = LiveSceneController::new(base_env());
    let scene_1 = make_scene("scn-1", "安全场景一", 118.0);
    let out_1 = controller.switch_to(scene_1.clone())?;
    assert_eq!(out_1.active_scene_id, "scn-1");
    assert!(!out_1.rolled_back);

    let mut scene_2 = make_scene("scn-2", "安全场景二", 126.0);
    if let Some(track) = scene_2.tracks.get_mut("t1") {
        track.soloed = true;
    }
    scene_2 = scene_2.with_fingerprint();
    let out_2 = controller.switch_to(scene_2.clone())?;
    assert_eq!(out_2.active_scene_id, "scn-2");
    assert_eq!(out_2.diff.total_parameter_changes, 2);

    let mut bad_scene = make_scene("scn-bad", "超载场景", 130.0);
    bad_scene.transport.sample_rate_hz = 44_100;
    bad_scene = bad_scene.with_fingerprint();
    let rejected = controller.switch_to(bad_scene);
    assert!(rejected.is_err());
    assert_eq!(
        controller.current_scene().map(|s| s.scene_id.as_str()),
        Some("scn-2")
    );

    let rollback = controller.rollback_last_safe()?;
    assert!(rollback.rolled_back);
    assert_eq!(rollback.active_scene_id, "scn-1");
    assert_eq!(rollback.active_fingerprint, scene_1.fingerprint);

    let second_rollback = controller.rollback_last_safe();
    assert!(second_rollback.is_err());
    Ok(())
}

#[test]
fn invalid_time_signature_and_unregistered_bus_rejected() {
    let bad_ts = TimeSignature::new(4, 3);
    assert!(bad_ts.is_err());

    let mut scene = make_scene("scn-bus", "路由校验", 120.0);
    if let Some(track) = scene.tracks.get_mut("t1") {
        track.output_bus = "bus:ghost".to_string();
    }
    scene = scene.with_fingerprint();
    let res = scene.validate();
    assert!(res.is_err());
    if let Err(err) = res {
        assert!(err.message.contains("不在场景总线清单中"));
    }
}
