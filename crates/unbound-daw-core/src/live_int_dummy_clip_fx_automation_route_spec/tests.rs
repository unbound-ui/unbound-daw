use std::collections::BTreeMap;

use super::{
    DummyClipAudioBypassConfig, DummyClipEnvelopePoint, DummyClipFxAutomationRouter,
    DummyClipInputBypassMode, DummyClipLaunchQuantization, DummyClipRouteError, DummyClipSlotSpec,
    EnvelopeModulationCurve, EnvelopeTargetMode, FxEnvelopeModulationLane, RouteSlotState,
    SeamlessSwitchPolicy,
};

fn build_clip(
    clip_id: &str,
    quantization: DummyClipLaunchQuantization,
    policy: SeamlessSwitchPolicy,
    crossfade_ms: f64,
    loop_enabled: bool,
) -> DummyClipSlotSpec {
    DummyClipSlotSpec {
        clip_id: clip_id.to_owned(),
        label: String::from("测试哑片段"),
        bypass: DummyClipAudioBypassConfig {
            mode: DummyClipInputBypassMode::AudioSourceBypass,
            channel_count: 2,
            block_source_audio: true,
            preserve_sidechain_tap: true,
            monitor_pass_through_gain: 1.0,
        },
        launch_quantization: quantization,
        switch_policy: policy,
        crossfade_ms,
        length_beats: 4.0,
        loop_enabled,
        modulation_lanes: vec![FxEnvelopeModulationLane {
            parameter_id: String::from("filter.cutoff"),
            target_mode: EnvelopeTargetMode::AbsoluteOverride,
            depth: 1.0,
            points: vec![
                DummyClipEnvelopePoint {
                    position_beats: 0.0,
                    normalized_value: 0.0,
                    curve: EnvelopeModulationCurve::Linear,
                },
                DummyClipEnvelopePoint {
                    position_beats: 4.0,
                    normalized_value: 1.0,
                    curve: EnvelopeModulationCurve::Linear,
                },
            ],
        }],
    }
}

#[test]
fn register_and_arm_dummy_clip_succeeds() -> Result<(), DummyClipRouteError> {
    let mut router = DummyClipFxAutomationRouter::new("bus-fx-1", 48_000, 120.0, 2)?;
    let clip = build_clip(
        "dummy-a",
        DummyClipLaunchQuantization::OneBar,
        SeamlessSwitchPolicy::EqualPowerCrossfade,
        15.0,
        true,
    );
    router.register_clip(clip)?;
    assert_eq!(router.clip_count(), 1);
    router.arm_clip("dummy-a")?;
    let snap = router.snapshot(0.0)?;
    assert_eq!(snap.state, RouteSlotState::Armed);
    assert_eq!(snap.armed_clip_id.as_deref(), Some("dummy-a"));
    assert!(!snap.bypass_active);
    Ok(())
}

#[test]
fn bypass_configuration_rejects_unblocked_source_audio() -> Result<(), DummyClipRouteError> {
    let mut router = DummyClipFxAutomationRouter::new("bus-fx-2", 48_000, 120.0, 2)?;
    let mut clip = build_clip(
        "dummy-bad",
        DummyClipLaunchQuantization::Immediate,
        SeamlessSwitchPolicy::CrossfadeLinear,
        10.0,
        false,
    );
    clip.bypass.block_source_audio = false;
    let err = router.register_clip(clip).err();
    assert!(matches!(
        err,
        Some(DummyClipRouteError::InvalidBypassConfiguration(_))
    ));
    Ok(())
}

#[test]
fn quantization_and_seamless_switch_lifecycle() -> Result<(), DummyClipRouteError> {
    let mut router = DummyClipFxAutomationRouter::new("bus-fx-3", 48_000, 120.0, 2)?;
    router.register_clip(build_clip(
        "dummy-a",
        DummyClipLaunchQuantization::Immediate,
        SeamlessSwitchPolicy::ImmediateReset,
        0.0,
        true,
    ))?;
    router.register_clip(build_clip(
        "dummy-b",
        DummyClipLaunchQuantization::OneBar,
        SeamlessSwitchPolicy::EqualPowerCrossfade,
        20.0,
        true,
    ))?;

    let first_plan = router.plan_seamless_switch("dummy-a", 12_000)?;
    assert_eq!(first_plan.quantized_execute_sample, 12_000);
    assert!(first_plan.declick_required);
    router.commit_switch(&first_plan)?;
    assert!(router.audio_bypass_active());

    let second_plan = router.plan_seamless_switch("dummy-b", 12_000)?;
    assert_eq!(second_plan.from_clip_id.as_deref(), Some("dummy-a"));
    assert_eq!(second_plan.quantized_execute_sample, 96_000);
    assert_eq!(second_plan.crossfade_samples, 960);
    assert!(!second_plan.declick_required);
    router.commit_switch(&second_plan)?;
    assert_eq!(router.snapshot(1.0)?.state, RouteSlotState::Releasing);

    router.finish_release()?;
    let snap = router.snapshot(1.0)?;
    assert_eq!(snap.state, RouteSlotState::Active);
    assert_eq!(snap.active_clip_id.as_deref(), Some("dummy-b"));
    Ok(())
}

#[test]
fn envelope_modulation_sampling_and_looping() -> Result<(), DummyClipRouteError> {
    let mut router = DummyClipFxAutomationRouter::new("bus-fx-4", 48_000, 120.0, 2)?;
    let mut clip = build_clip(
        "dummy-env",
        DummyClipLaunchQuantization::Immediate,
        SeamlessSwitchPolicy::CrossfadeLinear,
        10.0,
        true,
    );
    clip.modulation_lanes.push(FxEnvelopeModulationLane {
        parameter_id: String::from("reverb.mix"),
        target_mode: EnvelopeTargetMode::RelativeBipolar,
        depth: 0.5,
        points: vec![
            DummyClipEnvelopePoint {
                position_beats: 0.0,
                normalized_value: 0.0,
                curve: EnvelopeModulationCurve::SteppedHold,
            },
            DummyClipEnvelopePoint {
                position_beats: 2.0,
                normalized_value: 1.0,
                curve: EnvelopeModulationCurve::Exponential,
            },
            DummyClipEnvelopePoint {
                position_beats: 4.0,
                normalized_value: 0.0,
                curve: EnvelopeModulationCurve::Logarithmic,
            },
        ],
    });
    router.register_clip(clip)?;
    let plan = router.plan_seamless_switch("dummy-env", 0)?;
    router.commit_switch(&plan)?;

    let mods = router.evaluate_modulation_at_beat(5.0)?;
    let cutoff = mods.get("filter.cutoff").copied().unwrap_or(-1.0);
    let reverb = mods.get("reverb.mix").copied().unwrap_or(99.0);
    assert!((cutoff - 0.25).abs() < 1e-6);
    assert!((reverb - (-0.5)).abs() < 1e-6);
    Ok(())
}

#[test]
fn blend_modulation_values_supports_equal_power_and_snap() {
    let mut from = BTreeMap::new();
    from.insert(String::from("delay.feedback"), 1.0);
    let mut to = BTreeMap::new();
    to.insert(String::from("delay.feedback"), 1.0);

    let eq = DummyClipFxAutomationRouter::blend_modulation_values(
        &from,
        &to,
        0.5,
        SeamlessSwitchPolicy::EqualPowerCrossfade,
    );
    let eq_val = eq.get("delay.feedback").copied().unwrap_or(0.0);
    assert!((eq_val - std::f64::consts::SQRT_2).abs() < 1e-6);

    let snap_low = DummyClipFxAutomationRouter::blend_modulation_values(
        &from,
        &BTreeMap::new(),
        0.4,
        SeamlessSwitchPolicy::ZeroCrossingSnap,
    );
    assert_eq!(snap_low.get("delay.feedback").copied(), Some(1.0));
}

#[test]
fn blocking_clip_disarms_and_rejects_switch() -> Result<(), DummyClipRouteError> {
    let mut router = DummyClipFxAutomationRouter::new("bus-fx-5", 48_000, 120.0, 2)?;
    router.register_clip(build_clip(
        "dummy-lock",
        DummyClipLaunchQuantization::OneBeat,
        SeamlessSwitchPolicy::CrossfadeLinear,
        5.0,
        true,
    ))?;
    router.arm_clip("dummy-lock")?;
    router.set_clip_blocked("dummy-lock", true)?;

    let snap = router.snapshot(0.0)?;
    assert_eq!(snap.state, RouteSlotState::Idle);
    assert!(snap.armed_clip_id.is_none());
    assert!(matches!(
        router.plan_seamless_switch("dummy-lock", 0),
        Err(DummyClipRouteError::ClipBlocked(_))
    ));
    Ok(())
}
