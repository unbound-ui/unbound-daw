use super::*;

#[test]
fn constructor_validates_sample_rate_and_channels() {
    assert_eq!(
        DeliveryComplianceBridge::new(4_000.0, 2).err(),
        Some(BridgeError::InvalidSampleRate)
    );
    assert_eq!(
        DeliveryComplianceBridge::new(f32::NAN, 2).err(),
        Some(BridgeError::InvalidSampleRate)
    );
    assert_eq!(
        DeliveryComplianceBridge::new(48_000.0, 0).err(),
        Some(BridgeError::ChannelCountOutOfRange)
    );
    assert_eq!(
        DeliveryComplianceBridge::new(48_000.0, MAX_BRIDGE_CHANNELS + 1).err(),
        Some(BridgeError::ChannelCountOutOfRange)
    );
    let mut bridge = match DeliveryComplianceBridge::new(48_000.0, 2) {
        Ok(b) => b,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    assert_eq!(
        bridge.process_block(&[0.1, 0.2, 0.3]).err(),
        Some(BridgeError::BufferLengthMismatch)
    );
    assert!(!BridgeError::InvalidSampleRate.to_string().is_empty());
    assert!(!BridgeError::ChannelCountOutOfRange.to_string().is_empty());
    assert!(!BridgeError::BufferLengthMismatch.to_string().is_empty());
    assert!(
        !BridgeError::InvalidMeasurementSnapshot
            .to_string()
            .is_empty()
    );
}

#[test]
fn all_eight_platforms_and_legacy_mappings_covered() {
    assert_eq!(ALL_TARGETS.len(), PLATFORM_TARGET_COUNT);
    for (idx, target) in ALL_TARGETS.iter().enumerate() {
        assert_eq!(target.index(), idx);
        let spec = target.spec();
        assert_eq!(spec.target, *target);
        assert_eq!(spec.legacy_platform, target.legacy_platform());
        assert!(!target.label_zh().is_empty());
        assert!(!spec.legacy_platform.label_zh().is_empty());
        let _ = spec.legacy_platform.default_target();
    }
    assert_eq!(
        LegacyCompliancePlatform::ClubCd.default_target(),
        BridgePlatformTarget::SpotifyLoud
    );
    assert_eq!(
        BridgeVerdict::from_gate_code(BridgeVerdict::Pass.to_gate_code()),
        Some(BridgeVerdict::Pass)
    );
    assert_eq!(
        BridgeVerdict::from_gate_code(BridgeVerdict::Warning.to_gate_code()),
        Some(BridgeVerdict::Warning)
    );
    assert_eq!(
        BridgeVerdict::from_gate_code(BridgeVerdict::Reject.to_gate_code()),
        Some(BridgeVerdict::Reject)
    );
    assert_eq!(BridgeVerdict::from_gate_code(99), None);
    assert!(!BridgeVerdict::Pass.is_blocking());
    assert!(!BridgeVerdict::Warning.is_blocking());
    assert!(BridgeVerdict::Reject.is_blocking());
    assert!(!BridgeVerdict::Pass.label_zh().is_empty());
    assert!(!BridgeVerdict::Warning.legacy_severity_zh().is_empty());
    assert!(!BridgeVerdict::Reject.label_zh().is_empty());
    assert!(!BridgeReasonCode::Compliant.label_zh().is_empty());
    assert!(!BridgeReasonCode::AllSilent.label_zh().is_empty());
    assert!(
        !BridgeReasonCode::NonFiniteSamplesDetected
            .label_zh()
            .is_empty()
    );
    assert!(!BridgeReasonCode::ClippingDetected.label_zh().is_empty());
    assert!(!BridgeReasonCode::TruePeakExceeded.label_zh().is_empty());
    assert!(
        !BridgeReasonCode::LoudnessRangeExceeded
            .label_zh()
            .is_empty()
    );
    assert!(
        !BridgeReasonCode::IntersamplePeakDetected
            .label_zh()
            .is_empty()
    );
    assert!(!BridgeReasonCode::DcOffsetHigh.label_zh().is_empty());
}

#[test]
fn compliant_material_passes_all_eight_platforms() {
    let snapshot = BridgeMetricsSnapshot {
        sample_rate_hz: 48_000.0,
        channels: 2,
        frames_processed: 48_000,
        integrated_lufs: -14.0,
        short_term_max_lufs: -12.0,
        momentary_max_lufs: -11.0,
        true_peak_dbtp: -5.5,
        lra_lu: 7.0,
        dc_offset_max_abs: 0.001,
        clipped_samples: 0,
        first_clip_frame: None,
        longest_clip_run: 0,
        intersample_peak_events: 0,
        head_silence_ms: 0,
        tail_silence_ms: 0,
        sanitized_non_finite_count: 0,
        is_all_silent: false,
    };
    let report = match DeliveryComplianceBridge::evaluate_snapshot(&snapshot) {
        Ok(r) => r,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    assert_eq!(report.overall_verdict, BridgeVerdict::Pass);
    assert!(!report.blocks_release);
    assert_eq!(report.failing_platform_count(), 0);
    assert_eq!(report.warning_platform_count(), 0);
    assert!(report.active_isp_locators().is_empty());
    let spotify_loud = report.entry_for(BridgePlatformTarget::SpotifyLoud);
    assert!(spotify_loud.gain_adjustment_db > 2.9);
    assert!(!spotify_loud.dynamic_penalty_applied);
    let ebu = report.entry_for(BridgePlatformTarget::EbuR128Broadcast);
    assert!(ebu.dynamic_penalty_applied);
    assert!(ebu.gain_adjustment_db < -8.9);
}

#[test]
fn silent_track_returns_warning_without_blocking() {
    let mut bridge = match DeliveryComplianceBridge::new(48_000.0, 2) {
        Ok(b) => b,
        Err(_) => return,
    };
    let silence = [0.0_f32; 960];
    assert!(bridge.process_block(&silence).is_ok());
    assert!(bridge.is_all_silent());
    assert_eq!(bridge.frames_processed(), 480);
    assert_eq!(bridge.dc_offset_max_abs(), 0.0);
    assert_eq!(bridge.true_peak_linear(), 0.0);
    let report = match bridge.build_report(-120.0, -120.0, -120.0, 0.0) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(report.overall_verdict, BridgeVerdict::Warning);
    assert!(!report.blocks_release);
    assert_eq!(report.warning_platform_count(), PLATFORM_TARGET_COUNT);
    assert_eq!(
        report
            .entry_for(BridgePlatformTarget::SpotifyStandard)
            .reason,
        BridgeReasonCode::AllSilent
    );
}

#[test]
fn nan_inf_and_denormal_samples_are_sanitized_and_rejected() {
    let mut bridge = match DeliveryComplianceBridge::new(48_000.0, 1) {
        Ok(b) => b,
        Err(_) => return,
    };
    let samples = [
        0.0_f32,
        1.0e-30_f32,
        f32::NAN,
        f32::INFINITY,
        -0.0_f32,
        0.25,
    ];
    assert!(bridge.process_block(&samples).is_ok());
    assert_eq!(bridge.sanitized_non_finite_count(), 2);
    let report = match bridge.build_report(-16.0, -14.0, -12.0, 6.0) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(report.overall_verdict, BridgeVerdict::Reject);
    assert!(report.blocks_release);
    assert_eq!(report.failing_platform_count(), PLATFORM_TARGET_COUNT);
    assert_eq!(
        report
            .entry_for(BridgePlatformTarget::AtscA85Broadcast)
            .reason,
        BridgeReasonCode::NonFiniteSamplesDetected
    );
    bridge.reset();
    assert_eq!(bridge.frames_processed(), 0);
    assert_eq!(bridge.sanitized_non_finite_count(), 0);
    assert_eq!(bridge.clipped_samples(), 0);
}

#[test]
fn isp_clipping_and_dc_offset_are_localized() {
    let mut bridge = match DeliveryComplianceBridge::new(48_000.0, 1) {
        Ok(b) => b,
        Err(_) => return,
    };
    let isp_wave = [
        -0.9_f32, 0.9, 0.9, -0.9, -0.9, 0.9, 0.9, -0.9, 0.0, 1.0, 1.0, 0.0,
    ];
    assert!(bridge.process_block(&isp_wave).is_ok());
    assert!(bridge.true_peak_dbtp() > 0.0);
    assert_eq!(bridge.clipped_samples(), 2);
    let report = match bridge.build_report(-14.0, -12.0, -10.0, 8.0) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(report.overall_verdict, BridgeVerdict::Reject);
    assert!(report.blocks_release);
    assert_eq!(report.snapshot.first_clip_frame, Some(9));
    assert_eq!(report.snapshot.longest_clip_run, 2);
    assert!(report.snapshot.intersample_peak_events >= 1);
    assert!(!report.active_isp_locators().is_empty());
    let first_locator = report.active_isp_locators()[0];
    assert!(first_locator.peak_linear > 1.0);
    assert!(first_locator.peak_dbtp > 0.0);
    assert_eq!(first_locator.channel, 0);

    let dc_snapshot = BridgeMetricsSnapshot {
        sample_rate_hz: 48_000.0,
        channels: 1,
        frames_processed: 48_000,
        integrated_lufs: -14.0,
        short_term_max_lufs: -12.0,
        momentary_max_lufs: -11.0,
        true_peak_dbtp: -5.5,
        lra_lu: 7.0,
        dc_offset_max_abs: 0.05,
        clipped_samples: 0,
        first_clip_frame: None,
        longest_clip_run: 0,
        intersample_peak_events: 0,
        head_silence_ms: 0,
        tail_silence_ms: 0,
        sanitized_non_finite_count: 0,
        is_all_silent: false,
    };
    let dc_report = match DeliveryComplianceBridge::evaluate_snapshot(&dc_snapshot) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(dc_report.overall_verdict, BridgeVerdict::Warning);
    assert_eq!(
        dc_report
            .entry_for(BridgePlatformTarget::YouTubeMusic)
            .reason,
        BridgeReasonCode::DcOffsetHigh
    );
}
