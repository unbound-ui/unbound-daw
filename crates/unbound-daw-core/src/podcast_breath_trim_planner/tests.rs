use std::collections::BTreeSet;

use super::{
    BREATH_TRIM_EXTRA_FIELD_KEY, BREATH_TRIM_PLAN_SCHEMA_VERSION, BreathTrimPlanError,
    BreathTrimPolicy, MAX_PODCAST_TRACKS, MAX_TRIM_MARKERS, TrackLoudnessSnapshot, TrimAction,
    TrimCandidateKind, TrimCandidateMarker, build_breath_trim_plan, decode_breath_trim_plan_json,
    encode_breath_trim_plan_json, set_marker_action, solve_multitrack_loudness_gains,
};

fn default_policy() -> BreathTrimPolicy {
    BreathTrimPolicy {
        detect_threshold_db: -42.0,
        attenuation_db: -18.0,
        min_gap_keep_ms: 150,
        max_silence_ms: 1200,
        crossfade_ms: 25,
        preserve_speaker_overlap: true,
        exempt_speaker_ids: BTreeSet::new(),
    }
}

fn make_marker(
    marker_id: u64,
    track_id: &str,
    speaker_id: &str,
    kind: TrimCandidateKind,
    start_ms: u64,
    end_ms: u64,
    action: TrimAction,
) -> TrimCandidateMarker {
    TrimCandidateMarker {
        marker_id,
        track_id: track_id.to_owned(),
        speaker_id: speaker_id.to_owned(),
        kind,
        start_ms,
        end_ms,
        peak_db: -38.0,
        confidence: 0.92,
        action,
    }
}

#[test]
fn build_plan_sorts_markers_and_computes_saved_ms() -> Result<(), BreathTrimPlanError> {
    let candidates = vec![
        make_marker(
            3,
            "t1",
            "host",
            TrimCandidateKind::LongSilence,
            4000,
            5200,
            TrimAction::RippleTrim,
        ),
        make_marker(
            1,
            "t1",
            "host",
            TrimCandidateKind::Breath,
            500,
            800,
            TrimAction::RippleTrim,
        ),
        make_marker(
            2,
            "t1",
            "host",
            TrimCandidateKind::MouthClick,
            1500,
            1620,
            TrimAction::Attenuate,
        ),
    ];

    let plan = build_breath_trim_plan(default_policy(), &candidates)?;
    assert_eq!(plan.schema_version, BREATH_TRIM_PLAN_SCHEMA_VERSION);
    assert_eq!(BREATH_TRIM_EXTRA_FIELD_KEY, "podcast_breath_trim_planner_v1");
    assert_eq!(plan.markers[0].marker_id, 1);
    assert_eq!(plan.markers[1].marker_id, 2);
    assert_eq!(plan.markers[2].marker_id, 3);
    assert_eq!(plan.total_saved_ms, 1500);
    Ok(())
}

#[test]
fn long_silence_below_or_equal_min_gap_is_exempt() -> Result<(), BreathTrimPlanError> {
    let candidates = vec![
        make_marker(
            10,
            "t1",
            "host",
            TrimCandidateKind::LongSilence,
            1000,
            1150,
            TrimAction::RippleTrim,
        ),
        make_marker(
            11,
            "t1",
            "host",
            TrimCandidateKind::LongSilence,
            2000,
            2100,
            TrimAction::Attenuate,
        ),
        make_marker(
            12,
            "t1",
            "host",
            TrimCandidateKind::LongSilence,
            3000,
            3600,
            TrimAction::RippleTrim,
        ),
    ];

    let plan = build_breath_trim_plan(default_policy(), &candidates)?;
    assert_eq!(plan.markers[0].action, TrimAction::Exempt);
    assert_eq!(plan.markers[1].action, TrimAction::Exempt);
    assert_eq!(plan.markers[2].action, TrimAction::RippleTrim);
    assert_eq!(plan.total_saved_ms, 600);
    Ok(())
}

#[test]
fn ripple_trim_shorter_than_min_gap_is_exempt() -> Result<(), BreathTrimPlanError> {
    let candidates = vec![make_marker(
        20,
        "t1",
        "host",
        TrimCandidateKind::Breath,
        200,
        300,
        TrimAction::RippleTrim,
    )];

    let plan = build_breath_trim_plan(default_policy(), &candidates)?;
    assert_eq!(plan.markers[0].action, TrimAction::Exempt);
    assert_eq!(plan.total_saved_ms, 0);
    Ok(())
}

#[test]
fn ripple_trim_within_crossfade_downgrades_to_attenuate() -> Result<(), BreathTrimPlanError> {
    let mut policy = default_policy();
    policy.min_gap_keep_ms = 20;
    policy.crossfade_ms = 40;

    let candidates = vec![make_marker(
        30,
        "t1",
        "host",
        TrimCandidateKind::MouthClick,
        500,
        535,
        TrimAction::RippleTrim,
    )];

    let plan = build_breath_trim_plan(policy, &candidates)?;
    assert_eq!(plan.markers[0].action, TrimAction::Attenuate);
    assert_eq!(plan.total_saved_ms, 0);
    Ok(())
}

#[test]
fn exempt_speaker_ids_overrides_all_actions() -> Result<(), BreathTrimPlanError> {
    let mut policy = default_policy();
    policy.exempt_speaker_ids.insert("guest".to_owned());

    let candidates = vec![
        make_marker(
            1,
            "t1",
            "guest",
            TrimCandidateKind::LongSilence,
            1000,
            2500,
            TrimAction::RippleTrim,
        ),
        make_marker(
            2,
            "t2",
            "host",
            TrimCandidateKind::LongSilence,
            3000,
            4000,
            TrimAction::RippleTrim,
        ),
    ];

    let plan = build_breath_trim_plan(policy, &candidates)?;
    assert_eq!(plan.markers[0].action, TrimAction::Exempt);
    assert_eq!(plan.markers[1].action, TrimAction::RippleTrim);
    assert_eq!(plan.total_saved_ms, 1000);
    Ok(())
}

#[test]
fn preserve_speaker_overlap_exempts_both_speakers() -> Result<(), BreathTrimPlanError> {
    let candidates = vec![
        make_marker(
            1,
            "t1",
            "host",
            TrimCandidateKind::Breath,
            1000,
            1600,
            TrimAction::RippleTrim,
        ),
        make_marker(
            2,
            "t2",
            "guest",
            TrimCandidateKind::Breath,
            1400,
            2000,
            TrimAction::RippleTrim,
        ),
        make_marker(
            3,
            "t1",
            "host",
            TrimCandidateKind::LongSilence,
            3000,
            3500,
            TrimAction::RippleTrim,
        ),
    ];

    let plan = build_breath_trim_plan(default_policy(), &candidates)?;
    assert_eq!(plan.markers[0].action, TrimAction::Exempt);
    assert_eq!(plan.markers[1].action, TrimAction::Exempt);
    assert_eq!(plan.markers[2].action, TrimAction::RippleTrim);
    assert_eq!(plan.total_saved_ms, 500);
    Ok(())
}

#[test]
fn allow_speaker_overlap_keeps_actions_when_disabled() -> Result<(), BreathTrimPlanError> {
    let mut policy = default_policy();
    policy.preserve_speaker_overlap = false;

    let candidates = vec![
        make_marker(
            1,
            "t1",
            "host",
            TrimCandidateKind::Breath,
            1000,
            1600,
            TrimAction::RippleTrim,
        ),
        make_marker(
            2,
            "t2",
            "guest",
            TrimCandidateKind::Breath,
            1400,
            2000,
            TrimAction::RippleTrim,
        ),
    ];

    let plan = build_breath_trim_plan(policy, &candidates)?;
    assert_eq!(plan.markers[0].action, TrimAction::RippleTrim);
    assert_eq!(plan.markers[1].action, TrimAction::RippleTrim);
    assert_eq!(plan.total_saved_ms, 1200);
    Ok(())
}

#[test]
fn set_marker_action_updates_saved_ms_and_handles_missing_id() -> Result<(), BreathTrimPlanError> {
    let candidates = vec![
        make_marker(
            1,
            "t1",
            "host",
            TrimCandidateKind::LongSilence,
            1000,
            1500,
            TrimAction::RippleTrim,
        ),
        make_marker(
            2,
            "t1",
            "host",
            TrimCandidateKind::Breath,
            2000,
            2300,
            TrimAction::Attenuate,
        ),
    ];

    let mut plan = build_breath_trim_plan(default_policy(), &candidates)?;
    assert_eq!(plan.total_saved_ms, 500);

    assert!(set_marker_action(&mut plan, 2, TrimAction::RippleTrim));
    assert_eq!(plan.total_saved_ms, 800);

    assert!(set_marker_action(&mut plan, 1, TrimAction::Exempt));
    assert_eq!(plan.total_saved_ms, 300);

    assert!(!set_marker_action(&mut plan, 999, TrimAction::Exempt));
    assert_eq!(plan.total_saved_ms, 300);
    Ok(())
}

#[test]
fn json_round_trip_preserves_plan_and_recomputes_saved_ms() -> Result<(), BreathTrimPlanError> {
    let mut policy = default_policy();
    policy.exempt_speaker_ids.insert("narrator".to_owned());

    let candidates = vec![
        make_marker(
            10,
            "t1",
            "host",
            TrimCandidateKind::RoomToneSpike,
            500,
            900,
            TrimAction::RippleTrim,
        ),
        make_marker(
            11,
            "t2",
            "narrator",
            TrimCandidateKind::Breath,
            1200,
            1500,
            TrimAction::RippleTrim,
        ),
    ];

    let original = build_breath_trim_plan(policy, &candidates)?;
    let encoded = encode_breath_trim_plan_json(&original)?;
    let decoded = decode_breath_trim_plan_json(&encoded)?;
    assert_eq!(decoded, original);
    Ok(())
}

#[test]
fn json_decode_rejects_wrong_schema_version_and_corrupt_input() -> Result<(), BreathTrimPlanError> {
    let plan = build_breath_trim_plan(default_policy(), &[])?;
    let mut tampered = plan;
    tampered.schema_version = 99;
    let encoded = encode_breath_trim_plan_json(&tampered)?;
    let err = decode_breath_trim_plan_json(&encoded);
    assert!(matches!(err, Err(BreathTrimPlanError::CodecFailure { .. })));

    let invalid = decode_breath_trim_plan_json("{not valid json");
    assert!(matches!(
        invalid,
        Err(BreathTrimPlanError::CodecFailure { .. })
    ));
    Ok(())
}

#[test]
fn build_plan_rejects_invalid_window_bounds() {
    let mut policy = default_policy();
    policy.min_gap_keep_ms = 500;
    policy.max_silence_ms = 400;

    let err = build_breath_trim_plan(policy, &[]);
    assert_eq!(
        err,
        Err(BreathTrimPlanError::InvalidWindowBounds {
            min_ms: 500,
            max_ms: 400,
        })
    );
}

#[test]
fn build_plan_rejects_invalid_crossfade_ms() {
    let mut policy = default_policy();
    policy.crossfade_ms = 600;

    let err = build_breath_trim_plan(policy, &[]);
    assert_eq!(
        err,
        Err(BreathTrimPlanError::InvalidCrossfadeMs { crossfade_ms: 600 })
    );
}

#[test]
fn build_plan_rejects_invalid_span() {
    let equal_span = vec![make_marker(
        1,
        "t1",
        "host",
        TrimCandidateKind::Breath,
        1000,
        1000,
        TrimAction::Attenuate,
    )];
    assert_eq!(
        build_breath_trim_plan(default_policy(), &equal_span),
        Err(BreathTrimPlanError::InvalidSpan {
            start_ms: 1000,
            end_ms: 1000,
        })
    );

    let inverted_span = vec![make_marker(
        2,
        "t1",
        "host",
        TrimCandidateKind::Breath,
        1200,
        800,
        TrimAction::Attenuate,
    )];
    assert_eq!(
        build_breath_trim_plan(default_policy(), &inverted_span),
        Err(BreathTrimPlanError::InvalidSpan {
            start_ms: 1200,
            end_ms: 800,
        })
    );
}

#[test]
fn build_plan_rejects_too_many_markers() {
    let mut candidates = Vec::with_capacity(MAX_TRIM_MARKERS + 1);
    for idx in 0..=(MAX_TRIM_MARKERS as u64) {
        let start_ms = idx * 100;
        candidates.push(make_marker(
            idx,
            "t1",
            "host",
            TrimCandidateKind::Breath,
            start_ms,
            start_ms + 50,
            TrimAction::Attenuate,
        ));
    }

    let err = build_breath_trim_plan(default_policy(), &candidates);
    assert_eq!(
        err,
        Err(BreathTrimPlanError::TooManyMarkers {
            count: MAX_TRIM_MARKERS + 1,
            max: MAX_TRIM_MARKERS,
        })
    );
}

#[test]
fn solve_loudness_gains_hits_target_and_respects_peak_ceiling() -> Result<(), BreathTrimPlanError> {
    let tracks = vec![
        TrackLoudnessSnapshot {
            track_id: "host".to_owned(),
            integrated_lufs: -20.0,
            true_peak_dbtp: -7.0,
            speech_ratio: 0.72,
        },
        TrackLoudnessSnapshot {
            track_id: "guest".to_owned(),
            integrated_lufs: -18.0,
            true_peak_dbtp: -1.5,
            speech_ratio: 0.58,
        },
    ];

    let recs = solve_multitrack_loudness_gains(&tracks, -16.0, -1.0)?;
    assert_eq!(recs.len(), 2);

    let host = &recs[0];
    assert_eq!(host.track_id, "host");
    assert!((host.recommended_gain_db - 4.0).abs() <= 1.0e-4);
    assert!((host.predicted_lufs - (-16.0)).abs() <= 0.1);
    assert!((host.limiter_headroom_db - 2.0).abs() <= 1.0e-4);
    assert!(host.compliant);

    let guest = &recs[1];
    assert_eq!(guest.track_id, "guest");
    assert!((guest.recommended_gain_db - 0.5).abs() <= 1.0e-4);
    assert!((guest.predicted_lufs - (-17.5)).abs() <= 0.1);
    assert!(guest.limiter_headroom_db >= -1.0e-5);
    assert!(!guest.compliant);
    Ok(())
}

#[test]
fn solve_loudness_gains_rejects_too_many_tracks_and_invalid_values() {
    let mut tracks = Vec::with_capacity(MAX_PODCAST_TRACKS + 1);
    for idx in 0..=MAX_PODCAST_TRACKS {
        tracks.push(TrackLoudnessSnapshot {
            track_id: format!("t{idx}"),
            integrated_lufs: -18.0,
            true_peak_dbtp: -3.0,
            speech_ratio: 0.5,
        });
    }
    assert_eq!(
        solve_multitrack_loudness_gains(&tracks, -16.0, -1.0),
        Err(BreathTrimPlanError::TooManyTracks {
            count: MAX_PODCAST_TRACKS + 1,
            max: MAX_PODCAST_TRACKS,
        })
    );

    let nan_err = solve_multitrack_loudness_gains(&[], f32::NAN, -1.0);
    assert!(matches!(
        nan_err,
        Err(BreathTrimPlanError::InvalidLoudnessValue { .. })
    ));

    let bad_ratio = vec![TrackLoudnessSnapshot {
        track_id: "t0".to_owned(),
        integrated_lufs: -18.0,
        true_peak_dbtp: -3.0,
        speech_ratio: 1.5,
    }];
    assert_eq!(
        solve_multitrack_loudness_gains(&bad_ratio, -16.0, -1.0),
        Err(BreathTrimPlanError::InvalidLoudnessValue { value: 1.5 })
    );
}
