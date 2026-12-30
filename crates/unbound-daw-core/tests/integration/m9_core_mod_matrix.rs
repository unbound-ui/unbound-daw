use std::collections::BTreeMap;

use unbound_daw_core::mod_matrix::{
    MAX_STEP_MOD_STEPS, MAX_TRACK_MOD_ROUTES, MAX_TRACK_MOD_SOURCES, MOD_MATRIX_EXTENSION_KEY,
    MOD_MATRIX_SCHEMA_VERSION_V1, ModCurveKind, ModMatrixCommand, ModMatrixError, ModMatrixHistory,
    ModPolarity, ModScope, MpeAxis, ProjectModMatrixState, SyncDivision, UniversalModRouteSpec,
    UniversalModSource, UniversalModSourceSpec, load_project_mod_matrix, store_project_mod_matrix,
    track_mod_matrix,
};
use unbound_daw_core::{
    AutomationTarget, BeatUnit, BpmMilli, BusId, BusKind, BusSend, BusTarget, FreezeAssetMeta,
    GainDb, LfoWaveform, MixerBus, ModulationRouteId, ModulatorId, NodeKindId, NodeSpec,
    NonEmptyString, Pan, ParamKey, PatchEdge, PatchEdgeId, PatchGraph, PatchNode, PatchNodeId,
    PortDirection, PortKind, PortName, PortRef, PortSpec, Project, SendId, SendTap,
    StaticNodeRegistry, TimeSignature, Timebase, Track, TrackFreezeState, TrackId, TrackRecordArm,
    decode_json, encode_json,
};

struct TestFixture {
    project: Project,
    registry: StaticNodeRegistry,
    track_a: TrackId,
    track_b: TrackId,
    node_a1: PatchNodeId,
    node_a2: PatchNodeId,
    node_b1: PatchNodeId,
    bus_id: BusId,
    bus_node: PatchNodeId,
    master_node: PatchNodeId,
    send_id: SendId,
}

fn build_fixture() -> TestFixture {
    let mut registry = StaticNodeRegistry::new();
    registry.register(NodeSpec {
        kind: NodeKindId::new("audio.pass").expect("kind"),
        ports: vec![
            PortSpec {
                name: PortName::new("in").expect("port"),
                kind: PortKind::Audio,
                direction: PortDirection::Input,
            },
            PortSpec {
                name: PortName::new("out").expect("port"),
                kind: PortKind::Audio,
                direction: PortDirection::Output,
            },
        ],
        params: BTreeMap::new(),
    });

    let timebase = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("ts"),
    );
    let mut project = Project::new(
        NonEmptyString::new("ModMatrixTest").expect("name"),
        timebase,
    );

    let bus_id = project.id_allocator.allocate_bus().expect("bus id");
    let bus_node = project
        .id_allocator
        .allocate_patch_node()
        .expect("bus node");
    let bus = MixerBus {
        id: bus_id,
        name: NonEmptyString::new("FX Bus").expect("bus name"),
        kind: BusKind::Return,
        mute: false,
        solo: false,
        gain_db: GainDb::new(0.0).expect("gain"),
        pan: Pan::new(0.0).expect("pan"),
        output_target: BusTarget::Master,
        fx_chain: PatchGraph::new(PatchNode {
            id: bus_node,
            kind: NodeKindId::new("audio.pass").expect("kind"),
            bypass: false,
            params: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        }),
        extra_fields: BTreeMap::new(),
    };
    project.buses.insert(bus_id, bus);

    let master_node = project
        .id_allocator
        .allocate_patch_node()
        .expect("master node");
    project.master_fx = Some(PatchGraph::new(PatchNode {
        id: master_node,
        kind: NodeKindId::new("audio.pass").expect("kind"),
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    }));

    let track_a = project.id_allocator.allocate_track().expect("track a");
    let node_a1 = project.id_allocator.allocate_patch_node().expect("node a1");
    let node_a2 = project.id_allocator.allocate_patch_node().expect("node a2");
    let edge_a = project.id_allocator.allocate_patch_edge().expect("edge a");
    let send_id = project.id_allocator.allocate_send().expect("send id");

    let mut patch_a = PatchGraph::new(PatchNode {
        id: node_a1,
        kind: NodeKindId::new("audio.pass").expect("kind"),
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    });
    patch_a.nodes.insert(
        node_a2,
        PatchNode {
            id: node_a2,
            kind: NodeKindId::new("audio.pass").expect("kind"),
            bypass: false,
            params: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        },
    );
    patch_a.edges.insert(
        edge_a,
        PatchEdge {
            id: edge_a,
            from: PortRef {
                node_id: node_a1,
                port: PortName::new("out").expect("out"),
            },
            to: PortRef {
                node_id: node_a2,
                port: PortName::new("in").expect("in"),
            },
            extra_fields: BTreeMap::new(),
        },
    );

    let mut sends_a = BTreeMap::new();
    sends_a.insert(
        send_id,
        BusSend {
            id: send_id,
            target_bus: bus_id,
            gain_db: GainDb::new(-6.0).expect("send gain"),
            tap: SendTap::PostFader,
            enabled: true,
            extra_fields: BTreeMap::new(),
        },
    );

    project.tracks.insert(
        track_a,
        Track {
            id: track_a,
            name: NonEmptyString::new("Lead").expect("track a name"),
            mute: false,
            solo: false,
            gain_db: GainDb::new(0.0).expect("gain"),
            pan: Pan::new(0.0).expect("pan"),
            color_index: 0,
            output_target: BusTarget::Master,
            sends: sends_a,
            record_arm: TrackRecordArm::default(),
            patch: patch_a,
            clips: BTreeMap::new(),
            audio_clips: BTreeMap::new(),
            freeze_state: TrackFreezeState::default(),
            extra_fields: BTreeMap::new(),
        },
    );

    let track_b = project.id_allocator.allocate_track().expect("track b");
    let node_b1 = project.id_allocator.allocate_patch_node().expect("node b1");
    project.tracks.insert(
        track_b,
        Track {
            id: track_b,
            name: NonEmptyString::new("Bass").expect("track b name"),
            mute: false,
            solo: false,
            gain_db: GainDb::new(0.0).expect("gain"),
            pan: Pan::new(0.0).expect("pan"),
            color_index: 1,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: TrackRecordArm::default(),
            patch: PatchGraph::new(PatchNode {
                id: node_b1,
                kind: NodeKindId::new("audio.pass").expect("kind"),
                bypass: false,
                params: BTreeMap::new(),
                extra_fields: BTreeMap::new(),
            }),
            clips: BTreeMap::new(),
            audio_clips: BTreeMap::new(),
            freeze_state: TrackFreezeState::default(),
            extra_fields: BTreeMap::new(),
        },
    );

    TestFixture {
        project,
        registry,
        track_a,
        track_b,
        node_a1,
        node_a2,
        node_b1,
        bus_id,
        bus_node,
        master_node,
        send_id,
    }
}

fn make_source(id: u64, name: &str, spec: UniversalModSourceSpec) -> UniversalModSource {
    UniversalModSource {
        id: ModulatorId::new(id),
        name: NonEmptyString::new(name).expect("source name"),
        spec,
        enabled: true,
        extra_fields: BTreeMap::new(),
    }
}

fn make_lfo_spec() -> UniversalModSourceSpec {
    UniversalModSourceSpec::Lfo {
        waveform: LfoWaveform::Sine,
        rate_hz: 2.5,
        sync_bpm: true,
        sync_division: SyncDivision::Eighth,
        phase_offset: 0.25,
        retrigger: true,
        smooth_ms: 5.0,
        polarity: ModPolarity::Bipolar,
    }
}

fn make_route(
    id: u64,
    source_id: u64,
    via_source_id: Option<u64>,
    target: AutomationTarget,
    depth: f64,
    scope: ModScope,
) -> UniversalModRouteSpec {
    UniversalModRouteSpec {
        id: ModulationRouteId::new(id),
        source_id: ModulatorId::new(source_id),
        via_source_id: via_source_id.map(ModulatorId::new),
        target,
        depth,
        polarity: ModPolarity::Bipolar,
        curve: ModCurveKind::SCurve,
        scope,
        enabled: true,
    }
}

#[test]
fn schema_v1_roundtrip_all_sources_and_legacy_compatibility() {
    let mut fixture = build_fixture();
    let legacy = load_project_mod_matrix(&fixture.project).expect("legacy empty load");
    assert_eq!(legacy.schema_version, MOD_MATRIX_SCHEMA_VERSION_V1);
    assert!(legacy.is_empty());
    assert!(
        !fixture
            .project
            .extra_fields
            .contains_key(MOD_MATRIX_EXTENSION_KEY)
    );

    let mut history = ModMatrixHistory::new();
    let steps_32: Vec<f64> = (0..MAX_STEP_MOD_STEPS)
        .map(|i| (i as f64) / (MAX_STEP_MOD_STEPS as f64))
        .collect();

    let sources = vec![
        make_source(101, "LFO 1", make_lfo_spec()),
        make_source(
            102,
            "Env Follow",
            UniversalModSourceSpec::EnvelopeFollower {
                tap_node_id: Some(fixture.node_a1),
                attack_ms: 10.0,
                release_ms: 120.0,
                sensitivity_db: 6.0,
                low_cut_hz: 80.0,
                high_cut_hz: 8_000.0,
            },
        ),
        make_source(
            103,
            "Step 32",
            UniversalModSourceSpec::StepModulator {
                step_count: 32,
                steps: steps_32,
                sync_division: SyncDivision::Sixteenth,
                swing: 0.25,
                smooth_ms: 2.0,
                polarity: ModPolarity::Unipolar,
            },
        ),
        make_source(
            104,
            "MPE Slide",
            UniversalModSourceSpec::Mpe {
                axis: MpeAxis::SlideCc74,
                curve: ModCurveKind::Exponential,
                smooth_ms: 4.0,
            },
        ),
        make_source(
            105,
            "Macro 1",
            UniversalModSourceSpec::Macro { slot_index: 0 },
        ),
        make_source(
            106,
            "Drift",
            UniversalModSourceSpec::RandomWalk {
                rate_hz: 0.8,
                sync_bpm: false,
                slew_ms: 40.0,
                seed: 0xDEAD_BEEF_1234_5678,
            },
        ),
    ];

    for source in &sources {
        history
            .apply(
                &mut fixture.project,
                &ModMatrixCommand::AddSource {
                    track_id: fixture.track_a,
                    source: source.clone(),
                },
            )
            .expect("add source");
    }

    let routes = vec![
        make_route(
            201,
            101,
            Some(105),
            AutomationTarget::TrackNodeParam {
                track_id: fixture.track_a,
                node_id: fixture.node_a2,
                param_key: ParamKey::new("cutoff").expect("key"),
            },
            0.75,
            ModScope::TrackControlRate,
        ),
        make_route(
            202,
            102,
            None,
            AutomationTarget::TrackNodeParam {
                track_id: fixture.track_a,
                node_id: fixture.node_a2,
                param_key: ParamKey::new("mix").expect("key"),
            },
            -0.5,
            ModScope::TrackControlRate,
        ),
        make_route(
            203,
            104,
            None,
            AutomationTarget::TrackNodeParam {
                track_id: fixture.track_a,
                node_id: fixture.node_a1,
                param_key: ParamKey::new("morph").expect("key"),
            },
            1.0,
            ModScope::PolyPerVoice,
        ),
        make_route(
            204,
            103,
            Some(106),
            AutomationTarget::TrackSendGainDb {
                track_id: fixture.track_a,
                send_id: fixture.send_id,
            },
            0.4,
            ModScope::TrackControlRate,
        ),
        make_route(
            205,
            105,
            None,
            AutomationTarget::BusNodeParam {
                bus_id: fixture.bus_id,
                node_id: fixture.bus_node,
                param_key: ParamKey::new("decay").expect("key"),
            },
            0.3,
            ModScope::TrackControlRate,
        ),
        make_route(
            206,
            106,
            None,
            AutomationTarget::MasterNodeParam {
                node_id: fixture.master_node,
                param_key: ParamKey::new("width").expect("key"),
            },
            -0.2,
            ModScope::TrackControlRate,
        ),
    ];

    for route in &routes {
        history
            .apply(
                &mut fixture.project,
                &ModMatrixCommand::AddRoute {
                    track_id: fixture.track_a,
                    route: route.clone(),
                },
            )
            .expect("add route");
    }

    assert!(
        fixture
            .project
            .extra_fields
            .contains_key(MOD_MATRIX_EXTENSION_KEY)
    );

    let encoded = encode_json(&fixture.project).expect("encode json");
    let decoded = decode_json(&encoded, &fixture.registry).expect("decode json");
    let loaded = load_project_mod_matrix(&decoded.project).expect("load decoded matrix");
    assert_eq!(loaded.schema_version, MOD_MATRIX_SCHEMA_VERSION_V1);

    let track_matrix = loaded
        .tracks
        .get(&fixture.track_a)
        .expect("track a matrix present");
    assert_eq!(track_matrix.sources.len(), 6);
    assert_eq!(track_matrix.routes.len(), 6);
    for source in &sources {
        assert_eq!(track_matrix.sources.get(&source.id), Some(source));
    }
    for route in &routes {
        assert_eq!(track_matrix.routes.get(&route.id), Some(route));
    }

    let mut future_state = loaded.clone();
    future_state.extra_fields.insert(
        "future_hint".to_string(),
        serde_json::Value::String("v1_ext".to_string()),
    );
    store_project_mod_matrix(&mut fixture.project, &future_state).expect("store forward ext");
    let reloaded = load_project_mod_matrix(&fixture.project).expect("reload forward ext");
    assert_eq!(
        reloaded.extra_fields.get("future_hint"),
        Some(&serde_json::Value::String("v1_ext".to_string()))
    );

    let mut unsupported_state = ProjectModMatrixState {
        schema_version: 2,
        ..ProjectModMatrixState::default()
    };
    assert!(matches!(
        store_project_mod_matrix(&mut fixture.project, &unsupported_state),
        Err(ModMatrixError::UnsupportedSchemaVersion {
            found: 2,
            expected: 1
        })
    ));

    unsupported_state.schema_version = 99;
    fixture.project.extra_fields.insert(
        MOD_MATRIX_EXTENSION_KEY.to_string(),
        serde_json::to_value(&unsupported_state).expect("serialize bad version"),
    );
    assert!(matches!(
        load_project_mod_matrix(&fixture.project),
        Err(ModMatrixError::UnsupportedSchemaVersion {
            found: 99,
            expected: 1
        })
    ));
}

#[test]
fn cycle_detection_rejects_direct_indirect_and_via_feedback_loops() {
    let mut fixture = build_fixture();
    let mut history = ModMatrixHistory::new();

    let env_on_a1 = make_source(
        1,
        "Env A1",
        UniversalModSourceSpec::EnvelopeFollower {
            tap_node_id: Some(fixture.node_a1),
            attack_ms: 5.0,
            release_ms: 50.0,
            sensitivity_db: 0.0,
            low_cut_hz: 20.0,
            high_cut_hz: 20_000.0,
        },
    );
    let env_on_a2 = make_source(
        2,
        "Env A2",
        UniversalModSourceSpec::EnvelopeFollower {
            tap_node_id: Some(fixture.node_a2),
            attack_ms: 5.0,
            release_ms: 50.0,
            sensitivity_db: 0.0,
            low_cut_hz: 20.0,
            high_cut_hz: 20_000.0,
        },
    );
    let lfo = make_source(3, "LFO", make_lfo_spec());

    for src in [env_on_a1, env_on_a2, lfo] {
        history
            .apply(
                &mut fixture.project,
                &ModMatrixCommand::AddSource {
                    track_id: fixture.track_a,
                    source: src,
                },
            )
            .expect("add source");
    }

    let rev_before = fixture.project.revision;
    let direct_self_loop = make_route(
        10,
        1,
        None,
        AutomationTarget::TrackNodeParam {
            track_id: fixture.track_a,
            node_id: fixture.node_a1,
            param_key: ParamKey::new("gain").expect("key"),
        },
        0.5,
        ModScope::TrackControlRate,
    );
    assert!(matches!(
        history.apply(
            &mut fixture.project,
            &ModMatrixCommand::AddRoute {
                track_id: fixture.track_a,
                route: direct_self_loop,
            },
        ),
        Err(ModMatrixError::ModulationCycleDetected { .. })
    ));
    assert_eq!(fixture.project.revision, rev_before);

    let cross_node_loop = make_route(
        11,
        2,
        None,
        AutomationTarget::TrackNodeParam {
            track_id: fixture.track_a,
            node_id: fixture.node_a1,
            param_key: ParamKey::new("cutoff").expect("key"),
        },
        0.5,
        ModScope::TrackControlRate,
    );
    assert!(matches!(
        history.apply(
            &mut fixture.project,
            &ModMatrixCommand::AddRoute {
                track_id: fixture.track_a,
                route: cross_node_loop,
            },
        ),
        Err(ModMatrixError::ModulationCycleDetected { .. })
    ));

    let via_feedback_loop = make_route(
        12,
        3,
        Some(2),
        AutomationTarget::TrackNodeParam {
            track_id: fixture.track_a,
            node_id: fixture.node_a1,
            param_key: ParamKey::new("resonance").expect("key"),
        },
        0.5,
        ModScope::TrackControlRate,
    );
    assert!(matches!(
        history.apply(
            &mut fixture.project,
            &ModMatrixCommand::AddRoute {
                track_id: fixture.track_a,
                route: via_feedback_loop,
            },
        ),
        Err(ModMatrixError::ModulationCycleDetected { .. })
    ));

    let self_via_route = make_route(
        13,
        3,
        Some(3),
        AutomationTarget::TrackNodeParam {
            track_id: fixture.track_a,
            node_id: fixture.node_a2,
            param_key: ParamKey::new("mix").expect("key"),
        },
        0.5,
        ModScope::TrackControlRate,
    );
    assert!(matches!(
        history.apply(
            &mut fixture.project,
            &ModMatrixCommand::AddRoute {
                track_id: fixture.track_a,
                route: self_via_route,
            },
        ),
        Err(ModMatrixError::SelfViaModulation { .. })
    ));

    let valid_feedforward = make_route(
        14,
        1,
        None,
        AutomationTarget::TrackNodeParam {
            track_id: fixture.track_a,
            node_id: fixture.node_a2,
            param_key: ParamKey::new("mix").expect("key"),
        },
        0.6,
        ModScope::TrackControlRate,
    );
    history
        .apply(
            &mut fixture.project,
            &ModMatrixCommand::AddRoute {
                track_id: fixture.track_a,
                route: valid_feedforward,
            },
        )
        .expect("feedforward modulation is acyclic");

    let node_a3 = fixture
        .project
        .id_allocator
        .allocate_patch_node()
        .expect("node a3");
    let edge_23 = fixture
        .project
        .id_allocator
        .allocate_patch_edge()
        .expect("edge 23");
    let track_a_mut = fixture
        .project
        .tracks
        .get_mut(&fixture.track_a)
        .expect("track a");
    track_a_mut.patch.nodes.insert(
        node_a3,
        PatchNode {
            id: node_a3,
            kind: NodeKindId::new("audio.pass").expect("kind"),
            bypass: false,
            params: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        },
    );
    track_a_mut.patch.edges.insert(
        edge_23,
        PatchEdge {
            id: PatchEdgeId::new(edge_23.get()),
            from: PortRef {
                node_id: fixture.node_a2,
                port: PortName::new("out").expect("out"),
            },
            to: PortRef {
                node_id: node_a3,
                port: PortName::new("in").expect("in"),
            },
            extra_fields: BTreeMap::new(),
        },
    );

    let env_on_a3 = make_source(
        4,
        "Env A3",
        UniversalModSourceSpec::EnvelopeFollower {
            tap_node_id: Some(node_a3),
            attack_ms: 5.0,
            release_ms: 50.0,
            sensitivity_db: 0.0,
            low_cut_hz: 20.0,
            high_cut_hz: 20_000.0,
        },
    );
    history
        .apply(
            &mut fixture.project,
            &ModMatrixCommand::AddSource {
                track_id: fixture.track_a,
                source: env_on_a3,
            },
        )
        .expect("add env a3");

    let three_hop_loop = make_route(
        15,
        4,
        None,
        AutomationTarget::TrackNodeParam {
            track_id: fixture.track_a,
            node_id: fixture.node_a1,
            param_key: ParamKey::new("drive").expect("key"),
        },
        0.5,
        ModScope::TrackControlRate,
    );
    assert!(matches!(
        history.apply(
            &mut fixture.project,
            &ModMatrixCommand::AddRoute {
                track_id: fixture.track_a,
                route: three_hop_loop,
            },
        ),
        Err(ModMatrixError::ModulationCycleDetected { .. })
    ));
}

#[test]
fn finite_range_capacity_scope_and_frozen_track_validation() {
    let mut fixture = build_fixture();
    let mut history = ModMatrixHistory::new();

    let invalid_sources = vec![
        UniversalModSourceSpec::Lfo {
            waveform: LfoWaveform::Sine,
            rate_hz: f64::NAN,
            sync_bpm: false,
            sync_division: SyncDivision::Quarter,
            phase_offset: 0.0,
            retrigger: false,
            smooth_ms: 0.0,
            polarity: ModPolarity::Bipolar,
        },
        UniversalModSourceSpec::Lfo {
            waveform: LfoWaveform::Triangle,
            rate_hz: 0.001,
            sync_bpm: false,
            sync_division: SyncDivision::Quarter,
            phase_offset: 0.0,
            retrigger: false,
            smooth_ms: 0.0,
            polarity: ModPolarity::Bipolar,
        },
        UniversalModSourceSpec::Lfo {
            waveform: LfoWaveform::Square,
            rate_hz: 1.0,
            sync_bpm: false,
            sync_division: SyncDivision::Quarter,
            phase_offset: 1.1,
            retrigger: false,
            smooth_ms: 0.0,
            polarity: ModPolarity::Bipolar,
        },
        UniversalModSourceSpec::EnvelopeFollower {
            tap_node_id: Some(PatchNodeId::new(999_999)),
            attack_ms: 10.0,
            release_ms: 50.0,
            sensitivity_db: 0.0,
            low_cut_hz: 100.0,
            high_cut_hz: 5_000.0,
        },
        UniversalModSourceSpec::EnvelopeFollower {
            tap_node_id: None,
            attack_ms: 10.0,
            release_ms: 50.0,
            sensitivity_db: 0.0,
            low_cut_hz: 5_000.0,
            high_cut_hz: 5_000.0,
        },
        UniversalModSourceSpec::StepModulator {
            step_count: 0,
            steps: Vec::new(),
            sync_division: SyncDivision::Sixteenth,
            swing: 0.0,
            smooth_ms: 0.0,
            polarity: ModPolarity::Unipolar,
        },
        UniversalModSourceSpec::StepModulator {
            step_count: 33,
            steps: vec![0.0; 33],
            sync_division: SyncDivision::Sixteenth,
            swing: 0.0,
            smooth_ms: 0.0,
            polarity: ModPolarity::Unipolar,
        },
        UniversalModSourceSpec::StepModulator {
            step_count: 4,
            steps: vec![0.0, 0.5],
            sync_division: SyncDivision::Sixteenth,
            swing: 0.0,
            smooth_ms: 0.0,
            polarity: ModPolarity::Unipolar,
        },
        UniversalModSourceSpec::StepModulator {
            step_count: 2,
            steps: vec![-0.1, 0.5],
            sync_division: SyncDivision::Sixteenth,
            swing: 0.0,
            smooth_ms: 0.0,
            polarity: ModPolarity::Unipolar,
        },
        UniversalModSourceSpec::StepModulator {
            step_count: 2,
            steps: vec![f64::INFINITY, 0.0],
            sync_division: SyncDivision::Sixteenth,
            swing: 0.0,
            smooth_ms: 0.0,
            polarity: ModPolarity::Bipolar,
        },
        UniversalModSourceSpec::Mpe {
            axis: MpeAxis::PolyAftertouch,
            curve: ModCurveKind::Linear,
            smooth_ms: -1.0,
        },
        UniversalModSourceSpec::Macro { slot_index: 8 },
        UniversalModSourceSpec::RandomWalk {
            rate_hz: f64::NEG_INFINITY,
            sync_bpm: false,
            slew_ms: 10.0,
            seed: 1,
        },
    ];

    for (idx, spec) in invalid_sources.into_iter().enumerate() {
        let rev = fixture.project.revision;
        let res = history.apply(
            &mut fixture.project,
            &ModMatrixCommand::AddSource {
                track_id: fixture.track_a,
                source: make_source(1000 + idx as u64, "Bad", spec),
            },
        );
        assert!(res.is_err(), "expected error for invalid source case {idx}");
        assert_eq!(fixture.project.revision, rev);
    }

    for i in 0..MAX_TRACK_MOD_SOURCES {
        history
            .apply(
                &mut fixture.project,
                &ModMatrixCommand::AddSource {
                    track_id: fixture.track_a,
                    source: make_source(1 + i as u64, &format!("Src {i}"), make_lfo_spec()),
                },
            )
            .expect("add within source limit");
    }
    assert!(matches!(
        history.apply(
            &mut fixture.project,
            &ModMatrixCommand::AddSource {
                track_id: fixture.track_a,
                source: make_source(999, "Overflow", make_lfo_spec()),
            },
        ),
        Err(ModMatrixError::SourceLimitExceeded { .. })
    ));

    let bad_poly_track_gain = make_route(
        500,
        1,
        None,
        AutomationTarget::TrackGainDb {
            track_id: fixture.track_a,
        },
        0.5,
        ModScope::PolyPerVoice,
    );
    assert!(matches!(
        history.apply(
            &mut fixture.project,
            &ModMatrixCommand::AddRoute {
                track_id: fixture.track_a,
                route: bad_poly_track_gain,
            },
        ),
        Err(ModMatrixError::InvalidPolyPerVoiceTarget { .. })
    ));

    let bad_poly_other_track = make_route(
        501,
        1,
        None,
        AutomationTarget::TrackNodeParam {
            track_id: fixture.track_b,
            node_id: fixture.node_b1,
            param_key: ParamKey::new("cutoff").expect("key"),
        },
        0.5,
        ModScope::PolyPerVoice,
    );
    assert!(matches!(
        history.apply(
            &mut fixture.project,
            &ModMatrixCommand::AddRoute {
                track_id: fixture.track_a,
                route: bad_poly_other_track,
            },
        ),
        Err(ModMatrixError::InvalidPolyPerVoiceTarget { .. })
    ));

    let bad_depth_route = make_route(
        502,
        1,
        None,
        AutomationTarget::TrackGainDb {
            track_id: fixture.track_a,
        },
        1.01,
        ModScope::TrackControlRate,
    );
    assert!(matches!(
        history.apply(
            &mut fixture.project,
            &ModMatrixCommand::AddRoute {
                track_id: fixture.track_a,
                route: bad_depth_route,
            },
        ),
        Err(ModMatrixError::ParameterOutOfRange {
            field: "route.depth",
            ..
        })
    ));

    let missing_send_route = make_route(
        503,
        1,
        None,
        AutomationTarget::TrackSendGainDb {
            track_id: fixture.track_a,
            send_id: SendId::new(888_888),
        },
        0.5,
        ModScope::TrackControlRate,
    );
    assert!(matches!(
        history.apply(
            &mut fixture.project,
            &ModMatrixCommand::AddRoute {
                track_id: fixture.track_a,
                route: missing_send_route,
            },
        ),
        Err(ModMatrixError::SendNotFound { .. })
    ));

    for i in 0..MAX_TRACK_MOD_ROUTES {
        history
            .apply(
                &mut fixture.project,
                &ModMatrixCommand::AddRoute {
                    track_id: fixture.track_a,
                    route: make_route(
                        1 + i as u64,
                        1,
                        None,
                        AutomationTarget::TrackGainDb {
                            track_id: fixture.track_a,
                        },
                        0.25,
                        ModScope::TrackControlRate,
                    ),
                },
            )
            .expect("add within route limit");
    }
    assert!(matches!(
        history.apply(
            &mut fixture.project,
            &ModMatrixCommand::AddRoute {
                track_id: fixture.track_a,
                route: make_route(
                    999,
                    1,
                    None,
                    AutomationTarget::TrackGainDb {
                        track_id: fixture.track_a,
                    },
                    0.25,
                    ModScope::TrackControlRate,
                ),
            },
        ),
        Err(ModMatrixError::RouteLimitExceeded { .. })
    ));

    let asset_id = fixture
        .project
        .id_allocator
        .allocate_audio_asset()
        .expect("asset");
    fixture
        .project
        .tracks
        .get_mut(&fixture.track_a)
        .expect("track a")
        .freeze_state = TrackFreezeState::Frozen(FreezeAssetMeta {
        asset_id,
        sha256_hex: "0".repeat(64),
        sample_rate: 48_000,
        channels: 2,
        frame_count: 96_000,
        tail_frames: 0,
        source_revision: fixture.project.revision.get(),
    });
    let rev_frozen = fixture.project.revision;
    assert!(matches!(
        history.apply(
            &mut fixture.project,
            &ModMatrixCommand::SetRouteDepth {
                track_id: fixture.track_a,
                route_id: ModulationRouteId::new(1),
                depth: 0.5,
            },
        ),
        Err(ModMatrixError::TrackFrozenWriteProtected { .. })
    ));
    assert!(matches!(
        history.undo(&mut fixture.project),
        Err(ModMatrixError::TrackFrozenWriteProtected { .. })
    ));
    assert_eq!(fixture.project.revision, rev_frozen);
}

#[test]
fn commands_cascade_remove_and_full_undo_redo_roundtrip() {
    let mut fixture = build_fixture();
    let mut history = ModMatrixHistory::new();

    let src1 = make_source(1, "LFO Main", make_lfo_spec());
    let src2 = make_source(
        2,
        "Macro Depth",
        UniversalModSourceSpec::Macro { slot_index: 2 },
    );
    history
        .apply(
            &mut fixture.project,
            &ModMatrixCommand::AddSource {
                track_id: fixture.track_a,
                source: src1,
            },
        )
        .expect("add src1");
    history
        .apply(
            &mut fixture.project,
            &ModMatrixCommand::AddSource {
                track_id: fixture.track_a,
                source: src2,
            },
        )
        .expect("add src2");

    let route1 = make_route(
        10,
        1,
        Some(2),
        AutomationTarget::TrackNodeParam {
            track_id: fixture.track_a,
            node_id: fixture.node_a1,
            param_key: ParamKey::new("cutoff").expect("key"),
        },
        0.5,
        ModScope::TrackControlRate,
    );
    let route2 = make_route(
        11,
        2,
        None,
        AutomationTarget::TrackPan {
            track_id: fixture.track_a,
        },
        -0.3,
        ModScope::TrackControlRate,
    );
    history
        .apply(
            &mut fixture.project,
            &ModMatrixCommand::AddRoute {
                track_id: fixture.track_a,
                route: route1,
            },
        )
        .expect("add route1");
    history
        .apply(
            &mut fixture.project,
            &ModMatrixCommand::AddRoute {
                track_id: fixture.track_a,
                route: route2,
            },
        )
        .expect("add route2");

    history
        .apply(
            &mut fixture.project,
            &ModMatrixCommand::SetRouteDepth {
                track_id: fixture.track_a,
                route_id: ModulationRouteId::new(10),
                depth: -0.8,
            },
        )
        .expect("set depth");
    history
        .apply(
            &mut fixture.project,
            &ModMatrixCommand::SetRouteEnabled {
                track_id: fixture.track_a,
                route_id: ModulationRouteId::new(10),
                enabled: false,
            },
        )
        .expect("disable route");
    history
        .apply(
            &mut fixture.project,
            &ModMatrixCommand::SetSourceEnabled {
                track_id: fixture.track_a,
                source_id: ModulatorId::new(1),
                enabled: false,
            },
        )
        .expect("disable source");

    assert!(matches!(
        history.apply(
            &mut fixture.project,
            &ModMatrixCommand::RemoveSource {
                track_id: fixture.track_a,
                source_id: ModulatorId::new(2),
                cascade_routes: false,
            },
        ),
        Err(ModMatrixError::SourceInUseByRoutes { .. })
    ));

    history
        .apply(
            &mut fixture.project,
            &ModMatrixCommand::RemoveSource {
                track_id: fixture.track_a,
                source_id: ModulatorId::new(2),
                cascade_routes: true,
            },
        )
        .expect("cascade remove src2");

    let after_cascade = track_mod_matrix(&fixture.project, fixture.track_a)
        .expect("read matrix")
        .expect("track matrix exists");
    assert!(!after_cascade.sources.contains_key(&ModulatorId::new(2)));
    assert!(
        !after_cascade
            .routes
            .contains_key(&ModulationRouteId::new(11))
    );
    assert_eq!(
        after_cascade
            .routes
            .get(&ModulationRouteId::new(10))
            .expect("route 10 remains")
            .via_source_id,
        None
    );

    history
        .apply(
            &mut fixture.project,
            &ModMatrixCommand::ClearTrackMatrix {
                track_id: fixture.track_a,
            },
        )
        .expect("clear matrix");
    assert!(
        !fixture
            .project
            .extra_fields
            .contains_key(MOD_MATRIX_EXTENSION_KEY)
    );

    let final_revision = fixture.project.revision;
    assert_eq!(history.undo_len(), 9);
    while history.can_undo() {
        history.undo(&mut fixture.project).expect("undo");
    }
    assert_eq!(fixture.project.revision.get(), 0);
    assert!(
        !fixture
            .project
            .extra_fields
            .contains_key(MOD_MATRIX_EXTENSION_KEY)
    );
    assert_eq!(history.redo_len(), 9);

    while history.can_redo() {
        history.redo(&mut fixture.project).expect("redo");
    }
    assert_eq!(fixture.project.revision, final_revision);
    assert!(
        !fixture
            .project
            .extra_fields
            .contains_key(MOD_MATRIX_EXTENSION_KEY)
    );
}

#[test]
fn curve_shaping_and_sync_division_beats_are_well_behaved() {
    for curve in [
        ModCurveKind::Linear,
        ModCurveKind::Exponential,
        ModCurveKind::Logarithmic,
        ModCurveKind::SCurve,
    ] {
        assert!((curve.shape_unit(0.0) - 0.0).abs() < 1e-12);
        assert!((curve.shape_unit(1.0) - 1.0).abs() < 1e-12);
        assert!((curve.shape_with_polarity(-1.0, ModPolarity::Bipolar) + 1.0).abs() < 1e-12);
        assert!((curve.shape_with_polarity(1.0, ModPolarity::Bipolar) - 1.0).abs() < 1e-12);
        assert!(curve.shape_unit(0.25) < curve.shape_unit(0.75));
    }

    assert!((SyncDivision::Bar1.beats() - 4.0).abs() < 1e-12);
    assert!((SyncDivision::Quarter.beats() - 1.0).abs() < 1e-12);
    assert!((SyncDivision::Sixteenth.beats() - 0.25).abs() < 1e-12);
    assert!((SyncDivision::ThirtySecond.beats() - 0.125).abs() < 1e-12);
}
