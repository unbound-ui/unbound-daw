use super::{
    BounceLedger, BounceRequest, BounceTrimError, SourceDisableMode, SourceTrackState,
    TailTrimOutcome, TailTrimPolicy, WindowEnergy, apply_source_disable_mode, db_to_linear,
    evaluate_bounce_tail_trim, validate_policy,
};

fn sample_request() -> BounceRequest {
    BounceRequest {
        request_id: "bip-001".to_owned(),
        source_track_id: "trk-synth-1".to_owned(),
        source_track_name: "主合成器".to_owned(),
        target_track_id: "trk-audio-1".to_owned(),
        target_clip_id: "clip-audio-1".to_owned(),
        sample_rate_hz: 48_000,
        channels: 2,
        region_start_frame: 0,
        region_end_frame: 48_000,
        include_tail: true,
        policy: TailTrimPolicy {
            enabled: true,
            threshold_db: -60.0,
            min_silence_frames: 480,
            safety_padding_frames: 240,
            max_tail_frames: 96_000,
            fade_out_frames: 120,
        },
        disable_mode: SourceDisableMode::DisableAndBypass,
    }
}

#[test]
fn db_to_linear_converts_valid_values() -> Result<(), BounceTrimError> {
    let zero = db_to_linear(0.0)?;
    assert!((zero - 1.0).abs() < 1e-12);
    let minus_60 = db_to_linear(-60.0)?;
    assert!((minus_60 - 0.001).abs() < 1e-9);
    Ok(())
}

#[test]
fn db_to_linear_rejects_out_of_range_and_non_finite() {
    assert!(matches!(
        db_to_linear(1.0),
        Err(BounceTrimError::InvalidThresholdDb { .. })
    ));
    assert!(matches!(
        db_to_linear(-150.0),
        Err(BounceTrimError::InvalidThresholdDb { .. })
    ));
    assert!(matches!(
        db_to_linear(f64::NAN),
        Err(BounceTrimError::InvalidThresholdDb { .. })
    ));
    assert!(matches!(
        db_to_linear(f64::NEG_INFINITY),
        Err(BounceTrimError::InvalidThresholdDb { .. })
    ));
}

#[test]
fn validate_policy_checks_max_tail_and_fade_out() {
    let mut policy = TailTrimPolicy::default_music();
    policy.max_tail_frames = 0;
    assert!(matches!(
        validate_policy(&policy),
        Err(BounceTrimError::InvalidMaxTailFrames { value: 0 })
    ));

    let mut policy_fade = TailTrimPolicy::default_music();
    policy_fade.max_tail_frames = 100;
    policy_fade.fade_out_frames = 101;
    assert!(matches!(
        validate_policy(&policy_fade),
        Err(BounceTrimError::InvalidFadeOutFrames {
            fade_out: 101,
            max_allowed: 100,
        })
    ));
}

#[test]
fn trims_tail_after_sustained_silence_with_padding_and_fade() -> Result<(), BounceTrimError> {
    let request = sample_request();
    let source = SourceTrackState::active("trk-synth-1");
    let windows = [
        WindowEnergy {
            start_frame: 48_000,
            end_frame: 48_480,
            peak_linear: 0.05,
        },
        WindowEnergy {
            start_frame: 48_480,
            end_frame: 48_960,
            peak_linear: 0.0005,
        },
        WindowEnergy {
            start_frame: 48_960,
            end_frame: 49_440,
            peak_linear: 0.0001,
        },
    ];

    let report = evaluate_bounce_tail_trim(&request, &windows, &source)?;
    assert_eq!(report.outcome, TailTrimOutcome::TrimmedToSilence);
    assert_eq!(report.trimmed_end_frame, 48_720);
    assert_eq!(report.tail_frames_kept, 720);
    assert_eq!(report.tail_frames_trimmed, 720);
    assert_eq!(report.fade_out_applied_frames, 120);
    assert_eq!(report.total_duration_frames(), 48_720);
    assert!((report.tail_duration_ms(48_000) - 15.0).abs() < 1e-9);
    assert!(report.source_state.muted);
    assert!(report.source_state.disabled);
    assert!(report.source_state.plugins_bypassed);
    assert!(!report.source_state.hidden);
    assert!(report.source_state.retained_as_backup);
    Ok(())
}

#[test]
fn short_dip_below_threshold_does_not_trim_prematurely() -> Result<(), BounceTrimError> {
    let request = sample_request();
    let source = SourceTrackState::active("trk-synth-1");
    let windows = [
        WindowEnergy {
            start_frame: 48_000,
            end_frame: 48_240,
            peak_linear: 0.02,
        },
        WindowEnergy {
            start_frame: 48_240,
            end_frame: 48_480,
            peak_linear: 0.0002,
        },
        WindowEnergy {
            start_frame: 48_480,
            end_frame: 48_720,
            peak_linear: 0.01,
        },
    ];

    let report = evaluate_bounce_tail_trim(&request, &windows, &source)?;
    assert_eq!(report.outcome, TailTrimOutcome::KeptFullTail);
    assert_eq!(report.trimmed_end_frame, 48_720);
    assert_eq!(report.tail_frames_trimmed, 0);
    Ok(())
}

#[test]
fn all_silent_tail_falls_back_to_region_end() -> Result<(), BounceTrimError> {
    let request = sample_request();
    let source = SourceTrackState::active("trk-synth-1");
    let windows = [
        WindowEnergy {
            start_frame: 48_000,
            end_frame: 48_480,
            peak_linear: 0.0,
        },
        WindowEnergy {
            start_frame: 48_480,
            end_frame: 48_960,
            peak_linear: 0.0001,
        },
    ];

    let report = evaluate_bounce_tail_trim(&request, &windows, &source)?;
    assert_eq!(report.outcome, TailTrimOutcome::FallbackToRegionEnd);
    assert_eq!(report.trimmed_end_frame, 48_000);
    assert_eq!(report.tail_frames_kept, 0);
    assert_eq!(report.tail_frames_trimmed, 960);
    assert_eq!(report.fade_out_applied_frames, 0);
    Ok(())
}

#[test]
fn excluded_tail_keeps_exact_region_end() -> Result<(), BounceTrimError> {
    let mut request = sample_request();
    request.include_tail = false;
    let source = SourceTrackState::active("trk-synth-1");
    let windows = [WindowEnergy {
        start_frame: 48_000,
        end_frame: 49_000,
        peak_linear: 0.5,
    }];

    let report = evaluate_bounce_tail_trim(&request, &windows, &source)?;
    assert_eq!(report.outcome, TailTrimOutcome::TailExcluded);
    assert_eq!(report.trimmed_end_frame, 48_000);
    assert_eq!(report.tail_frames_kept, 0);
    assert_eq!(report.tail_frames_trimmed, 1_000);
    Ok(())
}

#[test]
fn disabled_policy_caps_at_max_tail_frames() -> Result<(), BounceTrimError> {
    let mut request = sample_request();
    request.policy = TailTrimPolicy::disabled();
    request.policy.max_tail_frames = 500;
    let source = SourceTrackState::active("trk-synth-1");
    let windows = [WindowEnergy {
        start_frame: 48_000,
        end_frame: 49_000,
        peak_linear: 0.1,
    }];

    let report = evaluate_bounce_tail_trim(&request, &windows, &source)?;
    assert_eq!(report.outcome, TailTrimOutcome::CappedByMaxTail);
    assert_eq!(report.trimmed_end_frame, 48_500);
    assert_eq!(report.tail_frames_kept, 500);
    assert_eq!(report.tail_frames_trimmed, 500);
    Ok(())
}

#[test]
fn source_disable_modes_transition_correctly() {
    let base = SourceTrackState::active("trk-1");

    let keep = apply_source_disable_mode(&base, SourceDisableMode::KeepActive);
    assert_eq!(keep, base);

    let mute = apply_source_disable_mode(&base, SourceDisableMode::MuteOnly);
    assert!(mute.muted);
    assert!(!mute.disabled);
    assert!(!mute.plugins_bypassed);
    assert!(!mute.hidden);
    assert!(mute.retained_as_backup);

    let disable = apply_source_disable_mode(&base, SourceDisableMode::DisableAndBypass);
    assert!(disable.muted);
    assert!(disable.disabled);
    assert!(disable.plugins_bypassed);
    assert!(!disable.hidden);

    let hide = apply_source_disable_mode(&base, SourceDisableMode::HideAndDisable);
    assert!(hide.muted);
    assert!(hide.disabled);
    assert!(hide.plugins_bypassed);
    assert!(hide.hidden);
}

#[test]
fn rejects_non_contiguous_and_out_of_range_windows() {
    let request = sample_request();
    let source = SourceTrackState::active("trk-synth-1");

    let gap_windows = [WindowEnergy {
        start_frame: 48_100,
        end_frame: 48_500,
        peak_linear: 0.1,
    }];
    assert!(matches!(
        evaluate_bounce_tail_trim(&request, &gap_windows, &source),
        Err(BounceTrimError::NonContiguousWindow {
            index: 0,
            expected_start: 48_000,
            actual_start: 48_100,
        })
    ));

    let too_long_windows = [WindowEnergy {
        start_frame: 48_000,
        end_frame: 200_000,
        peak_linear: 0.1,
    }];
    assert!(matches!(
        evaluate_bounce_tail_trim(&request, &too_long_windows, &source),
        Err(BounceTrimError::WindowOutOfRange {
            index: 0,
            window_end: 200_000,
            max_end: 144_000,
        })
    ));
}

#[test]
fn rejects_invalid_request_parameters() {
    let source = SourceTrackState::active("trk-synth-1");

    let mut same_track = sample_request();
    same_track.target_track_id = "trk-synth-1".to_owned();
    assert!(matches!(
        evaluate_bounce_tail_trim(&same_track, &[], &source),
        Err(BounceTrimError::SameSourceAndTargetTrack { .. })
    ));

    let mut empty_name = sample_request();
    empty_name.source_track_name = "   ".to_owned();
    assert!(matches!(
        evaluate_bounce_tail_trim(&empty_name, &[], &source),
        Err(BounceTrimError::EmptyIdentifier {
            field: "source_track_name"
        })
    ));

    let mut bad_rate = sample_request();
    bad_rate.sample_rate_hz = 0;
    assert!(matches!(
        evaluate_bounce_tail_trim(&bad_rate, &[], &source),
        Err(BounceTrimError::InvalidSampleRate { value: 0 })
    ));

    let mut bad_range = sample_request();
    bad_range.region_start_frame = 50_000;
    bad_range.region_end_frame = 48_000;
    assert!(matches!(
        evaluate_bounce_tail_trim(&bad_range, &[], &source),
        Err(BounceTrimError::InvalidRegionRange {
            start: 50_000,
            end: 48_000,
        })
    ));
}

#[test]
fn ledger_records_deduplicates_and_restores_source_snapshot() -> Result<(), BounceTrimError> {
    let mut ledger = BounceLedger::new();
    let request = sample_request();
    let source = SourceTrackState::active("trk-synth-1");
    let windows = [
        WindowEnergy {
            start_frame: 48_000,
            end_frame: 48_480,
            peak_linear: 0.05,
        },
        WindowEnergy {
            start_frame: 48_480,
            end_frame: 49_000,
            peak_linear: 0.0,
        },
    ];

    let report = ledger.record_bounce(&request, &windows, &source)?;
    assert_eq!(report.outcome, TailTrimOutcome::TrimmedToSilence);
    assert_eq!(ledger.report_count(), 1);
    assert!(ledger.is_source_disabled("trk-synth-1"));
    assert!(ledger.get_report("bip-001").is_some());

    assert!(matches!(
        ledger.record_bounce(&request, &windows, &source),
        Err(BounceTrimError::DuplicateRequestId { .. })
    ));

    let restored = ledger.restore_source_track("trk-synth-1")?;
    assert_eq!(restored, source);
    assert!(!ledger.is_source_disabled("trk-synth-1"));

    assert!(matches!(
        ledger.restore_source_track("trk-synth-1"),
        Err(BounceTrimError::SourceTrackNotFound { .. })
    ));
    Ok(())
}

#[test]
fn error_messages_are_chinese() {
    let err = BounceTrimError::InvalidSampleRate { value: 0 };
    assert!(err.to_string().contains("采样率"));
    let err2 = BounceTrimError::DuplicateRequestId {
        request_id: "bip-1".to_owned(),
    };
    assert!(err2.to_string().contains("原位并轨"));
}
