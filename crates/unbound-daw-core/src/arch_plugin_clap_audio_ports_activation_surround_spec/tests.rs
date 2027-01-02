use super::*;

fn make_negotiator() -> Result<ClapAudioPortsNegotiator, ClapSpecError> {
    let caps = ActivationCapabilities {
        can_activate_while_processing: false,
        allow_deactivate_last_main_output: false,
        common_sample_size: Some(SampleSize::F32),
    };
    let sleep = SleepBypassConfig {
        policy: SleepPolicy::CanSleep,
        sample_rate_hz: 48_000,
        tail_frames: 512,
        has_infinite_tail: false,
        latency_frames: 128,
        crossfade_frames: 64,
        silence_threshold_micro: 10,
    };
    ClapAudioPortsNegotiator::new(caps, sleep, SurroundNegotiationPolicy::default())
}

fn make_stereo_port(port_id: &str, direction: PortDirection, is_main: bool) -> AudioPortDescriptor {
    AudioPortDescriptor {
        port_id: port_id.to_owned(),
        display_name: port_id.to_owned(),
        direction,
        channel_count: 2,
        flags: if is_main {
            PortFlags::default_main_stereo()
        } else {
            PortFlags::default_aux()
        },
        in_place_pair_id: None,
        channel_map: ChannelMapSpec::from_layout(SurroundLayoutKind::Stereo).ok(),
    }
}

#[test]
fn register_and_activate_main_ports_succeeds() {
    let mut neg = match make_negotiator() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(
        neg.register_port(make_stereo_port("in_main", PortDirection::Input, true))
            .is_ok()
    );
    assert!(
        neg.register_port(make_stereo_port("out_main", PortDirection::Output, true))
            .is_ok()
    );

    let plan = neg.apply_port_activation(&PortActivationRequest {
        port_id: String::from("out_main"),
        target_active: true,
        sample_size: SampleSize::F32,
        context: ActivationContext::MainThreadStopped,
    });
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.target_state, PortActivationState::Active);
        assert!(p.requires_buffer_reallocation);
        assert_eq!(p.revision, 1);
    }
    assert_eq!(neg.active_main_output_count(), 1);
}

#[test]
fn reject_duplicate_and_invalid_in_place_pair() {
    let mut neg = match make_negotiator() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(
        neg.register_port(make_stereo_port("in_main", PortDirection::Input, true))
            .is_ok()
    );
    let dup = neg.register_port(make_stereo_port("in_main", PortDirection::Input, true));
    assert_eq!(
        dup,
        Err(ClapSpecError::DuplicatePortId {
            port_id: String::from("in_main")
        })
    );

    let bad_pair = AudioPortDescriptor {
        port_id: String::from("in_aux"),
        display_name: String::from("aux"),
        direction: PortDirection::Input,
        channel_count: 2,
        flags: PortFlags::default_aux(),
        in_place_pair_id: Some(String::from("in_main")),
        channel_map: None,
    };
    assert!(matches!(
        neg.register_port(bad_pair),
        Err(ClapSpecError::InvalidInPlacePair { .. })
    ));
}

#[test]
fn reject_audio_thread_activation_and_protect_last_main_output() {
    let mut neg = match make_negotiator() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(
        neg.register_port(make_stereo_port("out_main", PortDirection::Output, true))
            .is_ok()
    );

    let denied = neg.plan_port_activation(&PortActivationRequest {
        port_id: String::from("out_main"),
        target_active: true,
        sample_size: SampleSize::F32,
        context: ActivationContext::AudioThreadProcessing,
    });
    assert!(matches!(
        denied,
        Err(ClapSpecError::ActivationContextDenied { .. })
    ));

    assert!(
        neg.apply_port_activation(&PortActivationRequest {
            port_id: String::from("out_main"),
            target_active: true,
            sample_size: SampleSize::F32,
            context: ActivationContext::MainThreadStopped,
        })
        .is_ok()
    );

    let deactivate = neg.plan_port_activation(&PortActivationRequest {
        port_id: String::from("out_main"),
        target_active: false,
        sample_size: SampleSize::F32,
        context: ActivationContext::MainThreadStopped,
    });
    assert!(matches!(
        deactivate,
        Err(ClapSpecError::CannotDeactivateLastMainOutput { .. })
    ));
}

#[test]
fn common_sample_size_mismatch_is_rejected() {
    let mut neg = match make_negotiator() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(
        neg.register_port(make_stereo_port("in_main", PortDirection::Input, true))
            .is_ok()
    );
    let res = neg.plan_port_activation(&PortActivationRequest {
        port_id: String::from("in_main"),
        target_active: true,
        sample_size: SampleSize::F64,
        context: ActivationContext::MainThreadStopped,
    });
    assert_eq!(
        res,
        Err(ClapSpecError::CommonSampleSizeMismatch {
            expected: SampleSize::F32,
            actual: SampleSize::F64,
            port_id: String::from("in_main"),
        })
    );
}

#[test]
fn sleep_drains_tail_then_sleeps_and_wakes_on_audio() {
    let mut neg = match make_negotiator() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let d1 = neg.evaluate_sleep_and_bypass(&SleepEvaluationInput {
        user_bypass: false,
        host_suspended: false,
        any_port_active: true,
        input_peak_micro: 0,
        parameter_changed: false,
        block_frames: 256,
    });
    assert_eq!(d1.sleep_state, PluginSleepState::DrainingTail);
    assert!(d1.should_call_process);
    assert_eq!(d1.crossfade_frames, 64);

    let d2 = neg.evaluate_sleep_and_bypass(&SleepEvaluationInput {
        user_bypass: false,
        host_suspended: false,
        any_port_active: true,
        input_peak_micro: 0,
        parameter_changed: false,
        block_frames: 256,
    });
    assert_eq!(d2.sleep_state, PluginSleepState::Sleeping);
    assert_eq!(d2.action, BypassAction::ZeroOutput);
    assert_eq!(d2.reason, Some(DormantReason::TailExpired));
    assert!(!d2.should_call_process);

    let d3 = neg.evaluate_sleep_and_bypass(&SleepEvaluationInput {
        user_bypass: false,
        host_suspended: false,
        any_port_active: true,
        input_peak_micro: 500,
        parameter_changed: false,
        block_frames: 256,
    });
    assert_eq!(d3.sleep_state, PluginSleepState::Awake);
    assert_eq!(d3.action, BypassAction::ProcessNormal);
    assert!(d3.should_call_process);
}

#[test]
fn user_bypass_applies_latency_compensation() {
    let mut neg = match make_negotiator() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let decision = neg.evaluate_sleep_and_bypass(&SleepEvaluationInput {
        user_bypass: true,
        host_suspended: false,
        any_port_active: true,
        input_peak_micro: 1000,
        parameter_changed: false,
        block_frames: 128,
    });
    assert_eq!(decision.sleep_state, PluginSleepState::Bypassed);
    assert_eq!(decision.action, BypassAction::DryDelayCompensated);
    assert_eq!(decision.latency_compensation_frames, 128);
    assert!(!decision.should_call_process);
}

#[test]
fn surround_exact_match_and_permutation_work() {
    let host_51 = match ChannelMapSpec::from_layout(SurroundLayoutKind::Surround5_1) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let policy = SurroundNegotiationPolicy::default();
    let exact = negotiate_surround_map(&host_51, &host_51, &policy);
    assert!(exact.is_ok());
    if let Ok(r) = exact {
        assert_eq!(r.mode, ChannelMapMode::ExactMatch);
        assert_eq!(r.routes.len(), 6);
    }

    let film_order = match ChannelMapSpec::custom(vec![
        SurroundChannelId::Fl,
        SurroundChannelId::Fc,
        SurroundChannelId::Fr,
        SurroundChannelId::Bl,
        SurroundChannelId::Br,
        SurroundChannelId::Lfe,
    ]) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let perm = negotiate_surround_map(&host_51, &film_order, &policy);
    assert!(perm.is_ok());
    if let Ok(r) = perm {
        assert_eq!(r.mode, ChannelMapMode::Permuted);
        assert_eq!(r.routes.len(), 6);
    }
}

#[test]
fn surround_downmix_51_to_stereo_and_upmix_stereo_to_51() {
    let host_51 = match ChannelMapSpec::from_layout(SurroundLayoutKind::Surround5_1) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let stereo = match ChannelMapSpec::from_layout(SurroundLayoutKind::Stereo) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let policy = SurroundNegotiationPolicy::default();
    let down = negotiate_surround_map(&host_51, &stereo, &policy);
    assert!(down.is_ok());
    if let Ok(r) = down {
        assert_eq!(r.mode, ChannelMapMode::Downmix);
        assert_eq!(r.dropped_channels, vec![SurroundChannelId::Lfe]);
        assert!(r.routes.len() >= 6);
    }

    let up = negotiate_surround_map(&stereo, &host_51, &policy);
    assert!(up.is_ok());
    if let Ok(r) = up {
        assert_eq!(r.mode, ChannelMapMode::Upmix);
        assert_eq!(r.routes.len(), 2);
        assert_eq!(r.synthesized_silent_channels.len(), 4);
    }
}

#[test]
fn negotiator_records_audit_events_for_surround() {
    let mut neg = match make_negotiator() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(
        neg.register_port(make_stereo_port("out_main", PortDirection::Output, true))
            .is_ok()
    );
    let host_51 = match ChannelMapSpec::from_layout(SurroundLayoutKind::Surround5_1) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let res = neg.negotiate_port_surround("out_main", &host_51);
    assert!(res.is_ok());
    assert_eq!(neg.audit_log().len(), 2);
}
