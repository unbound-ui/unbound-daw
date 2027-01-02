use super::{
    ApoBypassNegotiator, ApoChainDescriptor, ApoEffectKind, AudioFormatSpec,
    AudioSignalProcessingMode, AudioStreamCategory, FallbackAction, NegotiationInput,
    RawModeRequestPolicy, UnsupportedRawReason, WasapiDeviceProfile, WasapiRawNegotiationError,
    WasapiShareMode, detect_runtime_apo_drift,
};
use std::collections::BTreeSet;

fn base_format() -> AudioFormatSpec {
    AudioFormatSpec {
        sample_rate_hz: 48_000,
        channels: 2,
        bit_depth: 32,
    }
}

fn base_device(endpoint_id: &str) -> WasapiDeviceProfile {
    let mut rates = BTreeSet::new();
    rates.insert(44_100);
    rates.insert(48_000);
    rates.insert(96_000);

    let mut depths = BTreeSet::new();
    depths.insert(16);
    depths.insert(24);
    depths.insert(32);

    let mut effects = BTreeSet::new();
    effects.insert(ApoEffectKind::StreamEffectSfx);
    effects.insert(ApoEffectKind::ModeEffectMfx);
    effects.insert(ApoEffectKind::VendorEnhancement);

    WasapiDeviceProfile {
        endpoint_id: endpoint_id.to_string(),
        driver_key: "vendor-audio-v1.0".to_string(),
        advertises_raw_mode: true,
        supports_exclusive_mode: true,
        supported_raw_sample_rates_hz: rates,
        supported_raw_bit_depths: depths,
        max_raw_channels: 8,
        apo_chain: ApoChainDescriptor::new(effects),
    }
}

fn base_input(endpoint_id: &str) -> NegotiationInput {
    NegotiationInput {
        device: base_device(endpoint_id),
        requested_share_mode: WasapiShareMode::Shared,
        requested_category: AudioStreamCategory::Media,
        policy: RawModeRequestPolicy::PreferRawFallbackDefault,
        os_build: 26_100,
        format: base_format(),
        property_store_rejected: false,
        simulated_hresult: None,
    }
}

#[test]
fn raw_mode_succeeds_and_bypasses_all_software_apos() {
    let mut negotiator = ApoBypassNegotiator::new();
    let input = base_input("ep-main");
    let result = negotiator.negotiate(&input);
    assert!(result.is_ok());
    if let Ok(report) = result {
        assert!(report.is_raw_active());
        assert_eq!(
            report.effective_processing_mode,
            AudioSignalProcessingMode::Raw
        );
        assert_eq!(report.fallback_action, FallbackAction::NoneUsedRaw);
        assert_eq!(report.bypassed_effects.len(), 3);
        assert!(report.retained_effects.is_empty());
        assert_eq!(report.estimated_apo_latency_us, 0);
        assert_eq!(report.estimated_apo_latency_frames, 0);
        assert!(!report.enhancements_warning_required);
        assert!(report.rejection_reason.is_none());
    }
}

#[test]
fn unsupported_device_falls_back_to_shared_default_with_warning() {
    let mut negotiator = ApoBypassNegotiator::new();
    let mut input = base_input("ep-legacy");
    input.device.advertises_raw_mode = false;
    let result = negotiator.negotiate(&input);
    assert!(result.is_ok());
    if let Ok(report) = result {
        assert!(!report.is_raw_active());
        assert_eq!(report.effective_share_mode, WasapiShareMode::Shared);
        assert_eq!(
            report.fallback_action,
            FallbackAction::FallbackToSharedDefaultWarnEnhancements
        );
        assert_eq!(
            report.rejection_reason,
            Some(UnsupportedRawReason::DeviceDoesNotAdvertiseRaw)
        );
        assert!(report.enhancements_warning_required);
        assert!(report.estimated_apo_latency_us > 0);
        assert!(report.estimated_apo_latency_frames > 0);
    }
}

#[test]
fn require_raw_returns_chinese_error_when_rejected() {
    let mut negotiator = ApoBypassNegotiator::new();
    let mut input = base_input("ep-strict");
    input.policy = RawModeRequestPolicy::RequireRaw;
    input.simulated_hresult = Some(0x8889_0008_u32 as i32);
    let result = negotiator.negotiate(&input);
    assert!(result.is_err());
    if let Err(err) = result {
        assert_eq!(
            err,
            WasapiRawNegotiationError::MandatoryRawRejected {
                endpoint_id: "ep-strict".to_string(),
                reason: UnsupportedRawReason::HresultRejected(0x8889_0008_u32 as i32),
            }
        );
        let msg = err.to_string();
        assert!(msg.contains("强制要求 Raw 模式"));
        assert!(msg.contains("0x88890008"));
    }
}

#[test]
fn allow_protected_efx_only_keeps_limiter_protection() {
    let mut negotiator = ApoBypassNegotiator::new();
    let mut input = base_input("ep-laptop");
    input.policy = RawModeRequestPolicy::AllowProtectedEfxOnly;
    input
        .device
        .apo_chain
        .active_effects
        .insert(ApoEffectKind::LimiterProtection);
    input.device.apo_chain.mandatory_protection_efx = true;

    let result = negotiator.negotiate(&input);
    assert!(result.is_ok());
    if let Ok(report) = result {
        assert!(report.is_raw_active());
        assert_eq!(
            report.fallback_action,
            FallbackAction::UsedRawWithProtectedEfx
        );
        assert!(
            report
                .retained_effects
                .contains(&ApoEffectKind::LimiterProtection)
        );
        assert!(
            !report
                .bypassed_effects
                .contains(&ApoEffectKind::LimiterProtection)
        );
        assert_eq!(
            report.estimated_apo_latency_us,
            ApoEffectKind::LimiterProtection.typical_latency_us()
        );
    }
}

#[test]
fn prefer_exclusive_fallback_switches_when_raw_blocked() {
    let mut negotiator = ApoBypassNegotiator::new();
    let mut input = base_input("ep-usb-dac");
    input.policy = RawModeRequestPolicy::PreferRawFallbackExclusive;
    input.device.advertises_raw_mode = false;
    input.device.supports_exclusive_mode = true;

    let result = negotiator.negotiate(&input);
    assert!(result.is_ok());
    if let Ok(report) = result {
        assert_eq!(report.effective_share_mode, WasapiShareMode::Exclusive);
        assert_eq!(report.fallback_action, FallbackAction::FallbackToExclusive);
        assert_eq!(report.estimated_apo_latency_us, 0);
    }
}

#[test]
fn driver_blacklist_and_os_threshold_block_raw_mode() {
    let mut negotiator = ApoBypassNegotiator::new();
    assert!(
        negotiator
            .add_blacklisted_driver("Vendor-Audio-V1.0")
            .is_ok()
    );
    assert!(negotiator.is_driver_blacklisted("vendor-audio-v1.0"));

    let input = base_input("ep-blacklisted");
    let result = negotiator.negotiate(&input);
    assert!(result.is_ok());
    if let Ok(report) = result {
        assert_eq!(
            report.rejection_reason,
            Some(UnsupportedRawReason::DriverBlacklistMatched)
        );
    }

    let mut old_os = base_input("ep-win8");
    old_os.device.driver_key = "clean-driver-2.0".to_string();
    old_os.os_build = 9_600;
    let old_result = negotiator.negotiate(&old_os);
    assert!(old_result.is_ok());
    if let Ok(report) = old_result {
        assert_eq!(
            report.rejection_reason,
            Some(UnsupportedRawReason::OsVersionBelowThreshold)
        );
    }
}

#[test]
fn category_format_policy_and_property_store_guards() {
    let mut negotiator = ApoBypassNegotiator::new();

    let mut cat = base_input("ep-comm");
    cat.requested_category = AudioStreamCategory::Communications;
    if let Ok(report) = negotiator.negotiate(&cat) {
        assert_eq!(
            report.rejection_reason,
            Some(UnsupportedRawReason::EndpointCategoryDisallowed)
        );
    }

    let mut fmt = base_input("ep-192k");
    fmt.format.sample_rate_hz = 192_000;
    if let Ok(report) = negotiator.negotiate(&fmt) {
        assert_eq!(
            report.rejection_reason,
            Some(UnsupportedRawReason::FormatIncompatibleInRawMode)
        );
    }

    let mut policy = base_input("ep-policy");
    policy.device.apo_chain.system_policy_forces_enhancements = true;
    if let Ok(report) = negotiator.negotiate(&policy) {
        assert_eq!(
            report.rejection_reason,
            Some(UnsupportedRawReason::SystemPolicyDisabled)
        );
    }

    let mut prop = base_input("ep-prop");
    prop.property_store_rejected = true;
    if let Ok(report) = negotiator.negotiate(&prop) {
        assert_eq!(
            report.rejection_reason,
            Some(UnsupportedRawReason::InitializePropertyStoreRejected)
        );
    }
}

#[test]
fn batch_summary_and_runtime_drift_detection_work() {
    let mut negotiator = ApoBypassNegotiator::new();
    assert!(negotiator.negotiate(&base_input("ep-1")).is_ok());

    let mut fallback = base_input("ep-2");
    fallback.device.advertises_raw_mode = false;
    assert!(negotiator.negotiate(&fallback).is_ok());

    let mut exclusive = base_input("ep-3");
    exclusive.requested_share_mode = WasapiShareMode::Exclusive;
    assert!(negotiator.negotiate(&exclusive).is_ok());

    let summary = negotiator.summarize_cached();
    assert_eq!(summary.total_endpoints, 3);
    assert_eq!(summary.raw_granted, 1);
    assert_eq!(summary.fallback_default, 1);
    assert_eq!(summary.exclusive_direct, 1);
    assert_eq!(summary.enhancements_warned, 1);
    assert!(summary.max_estimated_latency_us > 0);

    if let Some(raw_report) = negotiator.cached_report("ep-1") {
        let mut observed = BTreeSet::new();
        observed.insert(ApoEffectKind::SpatialAudio);
        let alert = detect_runtime_apo_drift(raw_report, &observed);
        assert!(alert.is_some());
        if let Some(a) = alert {
            assert_eq!(a.endpoint_id, "ep-1");
            assert!(
                a.unexpected_active_effects
                    .contains(&ApoEffectKind::SpatialAudio)
            );
        }
        let empty = BTreeSet::new();
        assert!(detect_runtime_apo_drift(raw_report, &empty).is_none());
    }
}

#[test]
fn invalid_inputs_return_chinese_validation_errors() {
    let mut negotiator = ApoBypassNegotiator::new();

    let mut bad_ep = base_input("   ");
    assert_eq!(
        negotiator.negotiate(&bad_ep),
        Err(WasapiRawNegotiationError::EmptyEndpointId)
    );

    bad_ep.device.endpoint_id = "ep-ok".to_string();
    bad_ep.format.sample_rate_hz = 1_000;
    assert_eq!(
        negotiator.negotiate(&bad_ep),
        Err(WasapiRawNegotiationError::InvalidSampleRate(1_000))
    );

    bad_ep.format.sample_rate_hz = 48_000;
    bad_ep.format.channels = 0;
    assert_eq!(
        negotiator.negotiate(&bad_ep),
        Err(WasapiRawNegotiationError::InvalidChannels(0))
    );

    bad_ep.format.channels = 2;
    bad_ep.format.bit_depth = 8;
    assert_eq!(
        negotiator.negotiate(&bad_ep),
        Err(WasapiRawNegotiationError::UnsupportedBitDepth(8))
    );

    bad_ep.format.bit_depth = 24;
    bad_ep.os_build = 0;
    assert_eq!(
        negotiator.negotiate(&bad_ep),
        Err(WasapiRawNegotiationError::InvalidOsBuild(0))
    );
}
