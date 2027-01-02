use super::{
    ArrangementError, AsymmetryPolicy, AudioBusDescriptor, BusDirection, BusKind, BusTopology,
    BypassAction, BypassDegradationState, ChannelMismatchKind, FallbackPolicy, HostBusRequest,
    NegotiationOutcome, SpeakerArrangement, build_bypass_plan, negotiate_bus_arrangements,
    validate_asymmetry,
};
use std::collections::{BTreeMap, BTreeSet};

fn make_set(items: &[SpeakerArrangement]) -> BTreeSet<SpeakerArrangement> {
    let mut set = BTreeSet::new();
    for item in items {
        set.insert(*item);
    }
    set
}

fn stereo_topology_with_sidechain() -> BusTopology {
    let mut topo = BusTopology::new(8);
    let _ = topo.insert_bus(AudioBusDescriptor {
        index: 0,
        direction: BusDirection::Input,
        kind: BusKind::Main,
        name: "主输入".to_string(),
        active_by_default: true,
        default_arrangement: SpeakerArrangement::stereo(),
        supported_arrangements: make_set(&[
            SpeakerArrangement::mono(),
            SpeakerArrangement::stereo(),
            SpeakerArrangement::surround_5_1(),
        ]),
    });
    let _ = topo.insert_bus(AudioBusDescriptor {
        index: 1,
        direction: BusDirection::Input,
        kind: BusKind::Aux,
        name: "侧链输入".to_string(),
        active_by_default: false,
        default_arrangement: SpeakerArrangement::stereo(),
        supported_arrangements: make_set(&[
            SpeakerArrangement::mono(),
            SpeakerArrangement::stereo(),
        ]),
    });
    let _ = topo.insert_bus(AudioBusDescriptor {
        index: 0,
        direction: BusDirection::Output,
        kind: BusKind::Main,
        name: "主输出".to_string(),
        active_by_default: true,
        default_arrangement: SpeakerArrangement::stereo(),
        supported_arrangements: make_set(&[
            SpeakerArrangement::mono(),
            SpeakerArrangement::stereo(),
            SpeakerArrangement::surround_5_1(),
        ]),
    });
    topo
}

#[test]
fn speaker_arrangement_presets_and_bit_ops() {
    let mono = SpeakerArrangement::mono();
    let stereo = SpeakerArrangement::stereo();
    let s51 = SpeakerArrangement::surround_5_1();
    let s71 = SpeakerArrangement::surround_7_1();

    assert_eq!(mono.channel_count(), 1);
    assert_eq!(stereo.channel_count(), 2);
    assert_eq!(SpeakerArrangement::lcr().channel_count(), 3);
    assert_eq!(SpeakerArrangement::quad().channel_count(), 4);
    assert_eq!(s51.channel_count(), 6);
    assert_eq!(s71.channel_count(), 8);
    assert!(stereo.is_subset_of(s51));
    assert!(s51.is_subset_of(s71));
    assert_eq!(stereo.intersection(s51), stereo);
    assert_eq!(mono.union(stereo).channel_count(), 3);
    assert!(mono.is_standard_preset());
    assert!(stereo.is_standard_preset());
    assert!(!SpeakerArrangement::from_bits(1_u64 << 25).is_standard_preset());
    assert!(SpeakerArrangement::from_bits(1_u64 << 25).has_unknown_reserved_bits());
    assert_eq!(stereo.speaker_indices(), vec![0, 1]);
}

#[test]
fn topology_validation_checks_rules_and_chinese_errors() {
    let empty_topo = BusTopology::new(8);
    match empty_topo.validate() {
        Err(ArrangementError::MissingMainOutputBus) => {}
        other => assert!(matches!(other, Err(ArrangementError::MissingMainOutputBus))),
    }
    let msg = ArrangementError::MissingMainOutputBus.to_string();
    assert!(msg.contains("主输出总线"));

    let mut dup_topo = stereo_topology_with_sidechain();
    let dup_res = dup_topo.insert_bus(AudioBusDescriptor {
        index: 0,
        direction: BusDirection::Input,
        kind: BusKind::Aux,
        name: "重复索引".to_string(),
        active_by_default: false,
        default_arrangement: SpeakerArrangement::mono(),
        supported_arrangements: make_set(&[SpeakerArrangement::mono()]),
    });
    assert!(matches!(
        dup_res,
        Err(ArrangementError::DuplicateBusIndex {
            direction: BusDirection::Input,
            index: 0
        })
    ));
}

#[test]
fn negotiation_exact_match_symmetric_succeeds() {
    let topo = stereo_topology_with_sidechain();
    let mut req_in = BTreeMap::new();
    req_in.insert(0, SpeakerArrangement::stereo());
    req_in.insert(1, SpeakerArrangement::stereo());
    let mut req_out = BTreeMap::new();
    req_out.insert(0, SpeakerArrangement::stereo());

    let req = HostBusRequest::new(req_in, req_out, false);
    let result = negotiate_bus_arrangements(
        &topo,
        &req,
        FallbackPolicy::StrictMatch,
        AsymmetryPolicy::AllowAuxSidechain,
    );
    assert!(result.is_ok());
    if let Ok(res) = result {
        assert_eq!(res.asymmetry.main_input_channels, 2);
        assert_eq!(res.asymmetry.main_output_channels, 2);
        assert!(res.bypass_plan.is_none());
        if let Some(in0) = res.inputs.get(&0) {
            assert_eq!(in0.outcome, NegotiationOutcome::AcceptedExact);
            assert_eq!(in0.mismatch, ChannelMismatchKind::None);
        }
    }
}

#[test]
fn negotiation_downmix_adaptation_from_7_1_to_5_1() {
    let topo = stereo_topology_with_sidechain();
    let mut req_in = BTreeMap::new();
    req_in.insert(0, SpeakerArrangement::surround_7_1());
    let mut req_out = BTreeMap::new();
    req_out.insert(0, SpeakerArrangement::surround_7_1());

    let req = HostBusRequest::new(req_in, req_out, false);
    let result = negotiate_bus_arrangements(
        &topo,
        &req,
        FallbackPolicy::AllowDownmix,
        AsymmetryPolicy::AllowAuxSidechain,
    );
    assert!(result.is_ok());
    if let Ok(res) = result {
        assert!(!res.warnings_zh.is_empty());
        if let Some(in0) = res.inputs.get(&0) {
            assert_eq!(in0.negotiated, SpeakerArrangement::surround_5_1());
            assert_eq!(in0.outcome, NegotiationOutcome::AcceptedAdapted);
            assert_eq!(in0.mismatch, ChannelMismatchKind::DownmixRequired);
        }
    }
}

#[test]
fn negotiation_deactivate_aux_when_unsupported() {
    let topo = stereo_topology_with_sidechain();
    let mut req_in = BTreeMap::new();
    req_in.insert(0, SpeakerArrangement::stereo());
    req_in.insert(1, SpeakerArrangement::quad());
    let mut req_out = BTreeMap::new();
    req_out.insert(0, SpeakerArrangement::stereo());

    let req = HostBusRequest::new(req_in, req_out, false);
    let result = negotiate_bus_arrangements(
        &topo,
        &req,
        FallbackPolicy::DeactivateAux,
        AsymmetryPolicy::SymmetricOnly,
    );
    assert!(result.is_ok());
    if let Ok(res) = result {
        if let Some(aux1) = res.inputs.get(&1) {
            assert!(!aux1.active);
            assert_eq!(aux1.outcome, NegotiationOutcome::DeactivatedAux);
        }
        assert_eq!(res.asymmetry.aux_input_count, 0);
        assert!(res.asymmetry.is_symmetric);
    }
}

#[test]
fn negotiation_prefers_bypass_plan_on_failure() {
    let topo = stereo_topology_with_sidechain();
    let mut req_in = BTreeMap::new();
    req_in.insert(0, SpeakerArrangement::from_bits(1_u64 << 30));
    let mut req_out = BTreeMap::new();
    req_out.insert(0, SpeakerArrangement::stereo());

    let req = HostBusRequest::new(req_in, req_out, true);
    let result = negotiate_bus_arrangements(
        &topo,
        &req,
        FallbackPolicy::StrictMatch,
        AsymmetryPolicy::AllowAuxSidechain,
    );
    assert!(result.is_ok());
    if let Ok(res) = result {
        assert!(res.bypass_plan.is_some());
        if let Some(plan) = res.bypass_plan {
            assert_eq!(plan.state, BypassDegradationState::SoftBypass);
            assert_eq!(plan.action, BypassAction::PassThrough);
            assert_eq!(plan.routes.len(), 2);
        }
    }
}

#[test]
fn asymmetry_validation_policies() {
    let mono = SpeakerArrangement::mono();
    let stereo = SpeakerArrangement::stereo();
    let s51 = SpeakerArrangement::surround_5_1();

    assert!(validate_asymmetry(mono, stereo, 0, 0, AsymmetryPolicy::SymmetricOnly).is_err());
    assert!(validate_asymmetry(mono, stereo, 0, 0, AsymmetryPolicy::AllowMonoToStereo).is_ok());
    assert!(validate_asymmetry(stereo, mono, 0, 0, AsymmetryPolicy::AllowMonoToStereo).is_err());
    assert!(validate_asymmetry(stereo, mono, 0, 0, AsymmetryPolicy::AllowStereoToMono).is_ok());
    assert!(validate_asymmetry(mono, s51, 0, 0, AsymmetryPolicy::AllowAnySupported).is_ok());
}

#[test]
fn bypass_plan_channel_matrix_variants() {
    let mono_to_stereo = build_bypass_plan(
        SpeakerArrangement::mono(),
        SpeakerArrangement::stereo(),
        BypassDegradationState::SoftBypass,
        "单声道旁通复制".to_string(),
    );
    assert_eq!(mono_to_stereo.action, BypassAction::MonoToStereoDuplicate);
    assert_eq!(mono_to_stereo.routes.len(), 2);
    assert_eq!(mono_to_stereo.routes[0].gain_permille, 707);

    let stereo_to_mono = build_bypass_plan(
        SpeakerArrangement::stereo(),
        SpeakerArrangement::mono(),
        BypassDegradationState::SoftBypass,
        "立体声下混折叠".to_string(),
    );
    assert_eq!(stereo_to_mono.action, BypassAction::StereoToMonoFoldDown);
    assert_eq!(stereo_to_mono.routes.len(), 2);
    assert_eq!(stereo_to_mono.routes[0].gain_permille, 500);

    let muted = build_bypass_plan(
        SpeakerArrangement::stereo(),
        SpeakerArrangement::stereo(),
        BypassDegradationState::MutedSafety,
        "安全静音".to_string(),
    );
    assert_eq!(muted.action, BypassAction::ClearInactiveAux);
    assert_eq!(muted.routes[0].input_channel, None);
    assert_eq!(muted.routes[0].gain_permille, 0);
}
