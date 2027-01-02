use super::{
    AudioBusDescriptor, BusActivationController, BusArrangementRequest, BusDirection, BusType,
    NegotiationError, NegotiationStatus, PluginBusCapabilities, ProcessorLifecycleState,
    SidechainRoute, SpeakerArrangement, can_adapt_arrangement, choose_best_fallback_arrangement,
};
use std::collections::BTreeMap;

fn build_stereo_with_sidechain_caps() -> PluginBusCapabilities {
    let mut inputs = BTreeMap::new();
    inputs.insert(
        0,
        AudioBusDescriptor::new(
            0,
            BusDirection::Input,
            BusType::Main,
            "主输入".to_string(),
            SpeakerArrangement::stereo(),
            &[SpeakerArrangement::mono(), SpeakerArrangement::stereo()],
            true,
        ),
    );
    inputs.insert(
        1,
        AudioBusDescriptor::new(
            1,
            BusDirection::Input,
            BusType::Aux,
            "侧链输入".to_string(),
            SpeakerArrangement::stereo(),
            &[
                SpeakerArrangement::empty(),
                SpeakerArrangement::mono(),
                SpeakerArrangement::stereo(),
            ],
            false,
        ),
    );
    let mut outputs = BTreeMap::new();
    outputs.insert(
        0,
        AudioBusDescriptor::new(
            0,
            BusDirection::Output,
            BusType::Main,
            "主输出".to_string(),
            SpeakerArrangement::stereo(),
            &[SpeakerArrangement::mono(), SpeakerArrangement::stereo()],
            true,
        ),
    );
    PluginBusCapabilities::new(inputs, outputs, 16)
}

fn build_surround_caps() -> PluginBusCapabilities {
    let mut inputs = BTreeMap::new();
    inputs.insert(
        0,
        AudioBusDescriptor::new(
            0,
            BusDirection::Input,
            BusType::Main,
            "环绕输入".to_string(),
            SpeakerArrangement::surround_5_1(),
            &[
                SpeakerArrangement::stereo(),
                SpeakerArrangement::surround_5_1(),
                SpeakerArrangement::surround_7_1(),
            ],
            true,
        ),
    );
    let mut outputs = BTreeMap::new();
    outputs.insert(
        0,
        AudioBusDescriptor::new(
            0,
            BusDirection::Output,
            BusType::Main,
            "环绕输出".to_string(),
            SpeakerArrangement::surround_5_1(),
            &[
                SpeakerArrangement::stereo(),
                SpeakerArrangement::surround_5_1(),
                SpeakerArrangement::surround_7_1(),
            ],
            true,
        ),
    );
    let mut caps = PluginBusCapabilities::new(inputs, outputs, 16);
    caps.enforce_main_io_symmetry_when_no_aux = true;
    caps
}

#[test]
fn speaker_arrangement_channel_counts_and_labels() {
    assert_eq!(SpeakerArrangement::empty().channel_count(), 0);
    assert_eq!(SpeakerArrangement::mono().channel_count(), 1);
    assert_eq!(SpeakerArrangement::stereo().channel_count(), 2);
    assert_eq!(SpeakerArrangement::lcr().channel_count(), 3);
    assert_eq!(SpeakerArrangement::quad().channel_count(), 4);
    assert_eq!(SpeakerArrangement::surround_5_0().channel_count(), 5);
    assert_eq!(SpeakerArrangement::surround_5_1().channel_count(), 6);
    assert_eq!(SpeakerArrangement::surround_7_1().channel_count(), 8);
    assert_eq!(SpeakerArrangement::atmos_7_1_4().channel_count(), 12);
    assert!(SpeakerArrangement::stereo().is_standard_layout());
    assert!(SpeakerArrangement::surround_5_1().contains(SpeakerArrangement::stereo()));
    assert_eq!(SpeakerArrangement::stereo().label_zh(), "立体声");
}

#[test]
fn exact_bus_arrangement_negotiation_succeeds() {
    let mut controller = match BusActivationController::new(build_stereo_with_sidechain_caps(), 256)
    {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "初始化控制器失败: {err}");
            return;
        }
    };
    let mut req_in = BTreeMap::new();
    req_in.insert(0, SpeakerArrangement::stereo());
    req_in.insert(1, SpeakerArrangement::mono());
    let mut req_out = BTreeMap::new();
    req_out.insert(0, SpeakerArrangement::stereo());

    let res = controller.set_bus_arrangements(&BusArrangementRequest::new(req_in, req_out), false);
    assert!(res.is_ok());
    if let Ok(result) = res {
        assert_eq!(result.status, NegotiationStatus::AcceptedExact);
        assert_eq!(result.plan.total_input_channels, 3);
        assert_eq!(result.plan.total_output_channels, 2);
        assert!(result.plan.fallback_notes.is_empty());
    }
    assert_eq!(
        controller.negotiated_arrangement(BusDirection::Input, 1),
        Some(SpeakerArrangement::mono())
    );
}

#[test]
fn fallback_negotiation_selects_closest_supported_layout() {
    let mut controller = match BusActivationController::new(build_surround_caps(), 512) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "初始化控制器失败: {err}");
            return;
        }
    };
    let mut req_in = BTreeMap::new();
    req_in.insert(0, SpeakerArrangement::surround_5_0());
    let mut req_out = BTreeMap::new();
    req_out.insert(0, SpeakerArrangement::surround_5_0());

    let rejected = controller.set_bus_arrangements(
        &BusArrangementRequest::new(req_in.clone(), req_out.clone()),
        false,
    );
    assert!(matches!(
        rejected,
        Err(NegotiationError::UnsupportedArrangement { .. })
    ));

    let accepted =
        controller.set_bus_arrangements(&BusArrangementRequest::new(req_in, req_out), true);
    assert!(accepted.is_ok());
    if let Ok(result) = accepted {
        assert_eq!(result.status, NegotiationStatus::AcceptedWithFallback);
        assert_eq!(
            result.plan.input_arrangements.get(&0).copied(),
            Some(SpeakerArrangement::surround_5_1())
        );
        assert_eq!(result.plan.fallback_notes.len(), 2);
    }
}

#[test]
fn negotiation_rejects_count_mismatch_and_symmetry_violation() {
    let mut controller = match BusActivationController::new(build_surround_caps(), 128) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "初始化控制器失败: {err}");
            return;
        }
    };
    let empty_in = BTreeMap::new();
    let mut req_out = BTreeMap::new();
    req_out.insert(0, SpeakerArrangement::stereo());
    let mismatch =
        controller.set_bus_arrangements(&BusArrangementRequest::new(empty_in, req_out), false);
    assert!(matches!(
        mismatch,
        Err(NegotiationError::ArrangementCountMismatch { .. })
    ));

    let mut req_in = BTreeMap::new();
    req_in.insert(0, SpeakerArrangement::stereo());
    let mut asym_out = BTreeMap::new();
    asym_out.insert(0, SpeakerArrangement::surround_5_1());
    let sym_err =
        controller.set_bus_arrangements(&BusArrangementRequest::new(req_in, asym_out), false);
    assert!(matches!(
        sym_err,
        Err(NegotiationError::MainIoSymmetryViolated { .. })
    ));
}

#[test]
fn sidechain_attach_detach_and_activation_rules() {
    let mut controller = match BusActivationController::new(build_stereo_with_sidechain_caps(), 256)
    {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "初始化控制器失败: {err}");
            return;
        }
    };
    assert!(!controller.is_bus_active(BusDirection::Input, 1));
    assert_eq!(controller.total_active_channels(BusDirection::Input), 2);

    let route = SidechainRoute::new(
        "track-kick".to_string(),
        1,
        SpeakerArrangement::mono(),
        true,
    );
    assert!(controller.attach_sidechain(route).is_ok());
    assert!(controller.is_bus_active(BusDirection::Input, 1));
    assert_eq!(controller.total_active_channels(BusDirection::Input), 4);
    assert!(controller.sidechain_route(1).is_some());

    let bad_role = SidechainRoute::new(
        "track-bass".to_string(),
        0,
        SpeakerArrangement::stereo(),
        true,
    );
    assert!(matches!(
        controller.attach_sidechain(bad_role),
        Err(NegotiationError::InvalidBusRole { .. })
    ));

    let bad_id = SidechainRoute::new("   ".to_string(), 1, SpeakerArrangement::stereo(), true);
    assert!(matches!(
        controller.attach_sidechain(bad_id),
        Err(NegotiationError::EmptySidechainSourceId)
    ));

    assert!(matches!(controller.detach_sidechain(1), Ok(true)));
    assert!(!controller.is_bus_active(BusDirection::Input, 1));
}

#[test]
fn processing_state_locks_bus_mutations_and_protects_main_output() {
    let mut controller = match BusActivationController::new(build_stereo_with_sidechain_caps(), 256)
    {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "初始化控制器失败: {err}");
            return;
        }
    };
    assert!(matches!(
        controller.activate_bus(BusDirection::Output, 0, false),
        Err(NegotiationError::MainOutputMustBeActive { bus_index: 0 })
    ));
    assert!(controller.begin_processing().is_ok());
    assert_eq!(
        controller.lifecycle_state(),
        ProcessorLifecycleState::Processing
    );
    assert!(matches!(
        controller.activate_bus(BusDirection::Input, 1, true),
        Err(NegotiationError::ActiveStateWhileProcessing)
    ));
    controller.stop_processing();
    assert_eq!(
        controller.lifecycle_state(),
        ProcessorLifecycleState::SetupDone
    );
    assert!(
        controller
            .activate_bus(BusDirection::Input, 1, true)
            .is_ok()
    );
}

#[test]
fn helper_functions_adapt_and_fallback_deterministically() {
    assert!(can_adapt_arrangement(
        SpeakerArrangement::mono(),
        SpeakerArrangement::stereo()
    ));
    assert!(can_adapt_arrangement(
        SpeakerArrangement::stereo(),
        SpeakerArrangement::surround_5_1()
    ));
    assert!(!can_adapt_arrangement(
        SpeakerArrangement::empty(),
        SpeakerArrangement::stereo()
    ));

    let desc = AudioBusDescriptor::new(
        1,
        BusDirection::Input,
        BusType::Aux,
        "辅助".to_string(),
        SpeakerArrangement::stereo(),
        &[SpeakerArrangement::stereo()],
        false,
    );
    let chosen = choose_best_fallback_arrangement(&desc, SpeakerArrangement::quad(), true);
    assert_eq!(chosen, Some(SpeakerArrangement::stereo()));
}
