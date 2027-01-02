use super::{
    BypassPolicy, BypassReason, DeviceCapabilities, DuckingConfig, DuckingLevel,
    EchoCancellationConfig, PropertyValue, SpecError, VoiceProcessingController,
    VoiceProcessingMode, VoiceProcessingSpec, VoiceQualityMode,
};
use std::error::Error;

fn standard_device() -> DeviceCapabilities {
    DeviceCapabilities {
        device_id: "coreaudio-built-in-mic".to_string(),
        sample_rate_hz: 48_000,
        buffer_frames: 256,
        has_input_bus: true,
        has_output_bus: true,
        is_aggregate_device: false,
        supports_voice_processing_io: true,
        supports_advanced_ducking: true,
        input_channels: 1,
        output_channels: 2,
    }
}

fn talkback_session() -> super::SessionContext {
    super::SessionContext {
        is_music_playback_active: false,
        is_recording_armed: false,
        is_monitoring_exclusive: false,
        is_talkback_active: true,
        active_peer_streams: 1,
    }
}

#[test]
fn voice_chat_active_with_advanced_ducking() -> Result<(), Box<dyn Error>> {
    let mut spec = VoiceProcessingSpec::default();
    spec.ducking = DuckingConfig {
        enable_advanced_ducking: true,
        ducking_level: DuckingLevel::Max,
        other_audio_attenuation_db: -20.0,
        disable_ducking_on_music_playback: true,
    };
    spec.echo_cancel.agc_enabled = true;
    spec.echo_cancel.quality_mode = VoiceQualityMode::LowLatency;

    let controller = VoiceProcessingController::new(spec)?;
    let state = controller.evaluate_state(&standard_device(), &talkback_session())?;

    assert!(state.voice_processing_active);
    assert!(!state.is_bypassed());
    assert!(state.aec_active);
    assert!(state.agc_active);
    assert!(state.ducking_active);
    assert!((state.ducking_attenuation_db - (-20.0)).abs() < 1e-6);
    assert!(state.bypass_reasons.is_empty());
    assert_eq!(
        state
            .property_writes
            .get("kAUVoiceIOProperty_BypassVoiceProcessing"),
        Some(&PropertyValue::Bool(false))
    );
    assert!(state.estimated_latency_ms > 5.0);
    Ok(())
}

#[test]
fn bypass_on_music_playback_and_recording_armed() -> Result<(), Box<dyn Error>> {
    let controller = VoiceProcessingController::new(VoiceProcessingSpec::default())?;
    let session = super::SessionContext {
        is_music_playback_active: true,
        is_recording_armed: true,
        is_monitoring_exclusive: false,
        is_talkback_active: false,
        active_peer_streams: 0,
    };

    let state = controller.evaluate_state(&standard_device(), &session)?;
    assert!(!state.voice_processing_active);
    assert!(state.is_bypassed());
    assert!(!state.aec_active);
    assert!(!state.ducking_active);
    assert_eq!(state.ducking_attenuation_db, 0.0);
    assert!(
        state
            .bypass_reasons
            .contains(&BypassReason::MusicPlaybackProtected)
    );
    assert!(
        state
            .bypass_reasons
            .contains(&BypassReason::RecordingArmedProtected)
    );
    assert_eq!(state.reason_descriptions_zh().len(), 2);
    Ok(())
}

#[test]
fn bypass_on_unsupported_device_aggregate_and_bad_rate() -> Result<(), Box<dyn Error>> {
    let controller = VoiceProcessingController::new(VoiceProcessingSpec::default())?;
    let mut device = standard_device();
    device.supports_voice_processing_io = false;
    device.is_aggregate_device = true;
    device.sample_rate_hz = 96_000;
    device.buffer_frames = 32;
    device.input_channels = 0;

    let state = controller.evaluate_state(&device, &talkback_session())?;
    assert!(state.is_bypassed());
    assert!(
        state
            .bypass_reasons
            .contains(&BypassReason::DeviceUnsupported)
    );
    assert!(
        state
            .bypass_reasons
            .contains(&BypassReason::AggregateDeviceFallback)
    );
    assert!(
        state
            .bypass_reasons
            .contains(&BypassReason::SampleRateOutOfRange)
    );
    assert!(
        state
            .bypass_reasons
            .contains(&BypassReason::BufferSizeUnsupported)
    );
    assert!(state.bypass_reasons.contains(&BypassReason::ZeroChannelBus));
    Ok(())
}

#[test]
fn idempotent_apply_diff_and_restore_baseline() -> Result<(), Box<dyn Error>> {
    let mut controller =
        VoiceProcessingController::with_audit_capacity(VoiceProcessingSpec::default(), 4)?;
    let device = standard_device();

    let (first_state, first_diff) = controller.apply(&device, &talkback_session())?;
    assert!(first_state.voice_processing_active);
    assert!(!first_diff.is_empty());

    let (_, second_diff) = controller.apply(&device, &talkback_session())?;
    assert!(second_diff.is_empty());

    let music_session = super::SessionContext {
        is_music_playback_active: true,
        ..Default::default()
    };
    let (bypass_state, third_diff) = controller.apply(&device, &music_session)?;
    assert!(bypass_state.is_bypassed());
    assert_eq!(
        third_diff.get("kAUVoiceIOProperty_BypassVoiceProcessing"),
        Some(&PropertyValue::Bool(true))
    );

    let (restored, restore_diff) = controller.restore_baseline(&device.device_id)?;
    assert!(restored.voice_processing_active);
    assert_eq!(
        restore_diff.get("kAUVoiceIOProperty_BypassVoiceProcessing"),
        Some(&PropertyValue::Bool(false))
    );
    assert_eq!(controller.audit_log().len(), 4);
    Ok(())
}

#[test]
fn validation_errors_are_simplified_chinese() {
    let mut bad_tail = VoiceProcessingSpec::default();
    bad_tail.echo_cancel.tail_length_ms = 5;
    let err = VoiceProcessingController::new(bad_tail).err();
    assert_eq!(err, Some(SpecError::InvalidTailLength { tail_ms: 5 }));
    if let Some(e) = err {
        assert!(e.to_string().contains("回声尾音长度无效"));
    }

    let mut bad_duck = VoiceProcessingSpec::default();
    bad_duck.ducking.other_audio_attenuation_db = 2.0;
    let err = bad_duck.validate().err();
    assert!(matches!(
        err,
        Some(SpecError::InvalidDuckingAttenuation { .. })
    ));

    let mut bad_policy = BypassPolicy::default();
    bad_policy.allowed_buffer_frames.insert(192);
    let err = bad_policy.validate().err();
    assert_eq!(err, Some(SpecError::InvalidBufferSize { frames: 192 }));

    let mut bad_delay = EchoCancellationConfig::default();
    bad_delay.reference_delay_ms = -1.0;
    assert!(matches!(
        bad_delay.validate().err(),
        Some(SpecError::InvalidReferenceDelay { .. })
    ));

    let mut controller_result = VoiceProcessingController::new(VoiceProcessingSpec {
        echo_cancel: EchoCancellationConfig {
            mode: VoiceProcessingMode::Disabled,
            ..Default::default()
        },
        ..Default::default()
    });
    if let Ok(ref mut ctrl) = controller_result {
        let err = ctrl.restore_baseline("dev").err();
        assert_eq!(err, Some(SpecError::MissingBaselineState));
    }
}

#[test]
fn audit_log_caps_at_configured_capacity() -> Result<(), Box<dyn Error>> {
    let mut controller =
        VoiceProcessingController::with_audit_capacity(VoiceProcessingSpec::default(), 2)?;
    let device = standard_device();
    for step in 0..5 {
        let session = super::SessionContext {
            is_music_playback_active: step % 2 == 1,
            is_talkback_active: step % 2 == 0,
            ..Default::default()
        };
        controller.apply(&device, &session)?;
    }
    assert_eq!(controller.audit_log().len(), 2);
    assert_eq!(controller.audit_log()[0].sequence, 4);
    assert_eq!(controller.audit_log()[1].sequence, 5);
    Ok(())
}
