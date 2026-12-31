#[path = "../src/podcast_breath_trim_planner/mod.rs"]
mod podcast_breath_trim_planner;

use std::collections::BTreeSet;

use podcast_breath_trim_planner::{
    BREATH_TRIM_EXTRA_FIELD_KEY, BREATH_TRIM_PLAN_SCHEMA_VERSION, BreathTrimPlanError,
    BreathTrimPolicy, MAX_PODCAST_TRACKS, MAX_TRIM_MARKERS, TrackLoudnessSnapshot, TrimAction,
    TrimCandidateKind, TrimCandidateMarker, build_breath_trim_plan, decode_breath_trim_plan_json,
    encode_breath_trim_plan_json, set_marker_action, solve_multitrack_loudness_gains,
};

fn base_policy() -> BreathTrimPolicy {
    BreathTrimPolicy {
        detect_threshold_db: -42.0,
        attenuation_db: -18.0,
        min_gap_keep_ms: 150,
        max_silence_ms: 1500,
        crossfade_ms: 40,
        preserve_speaker_overlap: true,
        exempt_speaker_ids: BTreeSet::new(),
    }
}

fn marker(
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
        peak_db: -36.5,
        confidence: 0.9,
        action,
    }
}

fn track(
    track_id: &str,
    integrated_lufs: f32,
    true_peak_dbtp: f32,
    speech_ratio: f32,
) -> TrackLoudnessSnapshot {
    TrackLoudnessSnapshot {
        track_id: track_id.to_owned(),
        integrated_lufs,
        true_peak_dbtp,
        speech_ratio,
    }
}

#[test]
fn suite_min_gap_keep_exact_boundaries_for_silence_and_ripple() -> Result<(), BreathTrimPlanError> {
    let mut policy = base_policy();
    policy.min_gap_keep_ms = 200;
    policy.max_silence_ms = 2000;
    policy.crossfade_ms = 50;

    let candidates = vec![
        marker(
            1,
            "t1",
            "host",
            TrimCandidateKind::LongSilence,
            0,
            199,
            TrimAction::RippleTrim,
        ),
        marker(
            2,
            "t1",
            "host",
            TrimCandidateKind::LongSilence,
            1000,
            1200,
            TrimAction::RippleTrim,
        ),
        marker(
            3,
            "t1",
            "host",
            TrimCandidateKind::LongSilence,
            2000,
            2201,
            TrimAction::RippleTrim,
        ),
        marker(
            4,
            "t1",
            "host",
            TrimCandidateKind::Breath,
            3000,
            3199,
            TrimAction::RippleTrim,
        ),
        marker(
            5,
            "t1",
            "host",
            TrimCandidateKind::Breath,
            4000,
            4200,
            TrimAction::RippleTrim,
        ),
        marker(
            6,
            "t1",
            "host",
            TrimCandidateKind::RoomToneSpike,
            5000,
            5120,
            TrimAction::Attenuate,
        ),
    ];

    let plan = build_breath_trim_plan(policy, &candidates)?;
    assert_eq!(plan.markers[0].action, TrimAction::Exempt);
    assert_eq!(plan.markers[1].action, TrimAction::Exempt);
    assert_eq!(plan.markers[2].action, TrimAction::RippleTrim);
    assert_eq!(plan.markers[3].action, TrimAction::Exempt);
    assert_eq!(plan.markers[4].action, TrimAction::RippleTrim);
    assert_eq!(plan.markers[5].action, TrimAction::Attenuate);
    assert_eq!(plan.total_saved_ms, 401);
    Ok(())
}

#[test]
fn suite_crossfade_downgrade_boundary_relative_to_min_gap() -> Result<(), BreathTrimPlanError> {
    let mut policy = base_policy();
    policy.min_gap_keep_ms = 20;
    policy.crossfade_ms = 80;

    let candidates = vec![
        marker(
            1,
            "t1",
            "host",
            TrimCandidateKind::MouthClick,
            100,
            180,
            TrimAction::RippleTrim,
        ),
        marker(
            2,
            "t1",
            "host",
            TrimCandidateKind::MouthClick,
            300,
            381,
            TrimAction::RippleTrim,
        ),
        marker(
            3,
            "t1",
            "host",
            TrimCandidateKind::Breath,
            500,
            519,
            TrimAction::RippleTrim,
        ),
    ];

    let plan = build_breath_trim_plan(policy, &candidates)?;
    assert_eq!(plan.markers[0].action, TrimAction::Attenuate);
    assert_eq!(plan.markers[1].action, TrimAction::RippleTrim);
    assert_eq!(plan.markers[2].action, TrimAction::Exempt);
    assert_eq!(plan.total_saved_ms, 81);
    Ok(())
}

#[test]
fn suite_speaker_exemption_overrides_multiple_speakers() -> Result<(), BreathTrimPlanError> {
    let mut policy = base_policy();
    policy.exempt_speaker_ids.insert("guest_a".to_owned());
    policy.exempt_speaker_ids.insert("guest_b".to_owned());

    let candidates = vec![
        marker(
            1,
            "t1",
            "guest_a",
            TrimCandidateKind::LongSilence,
            0,
            600,
            TrimAction::RippleTrim,
        ),
        marker(
            2,
            "t2",
            "guest_b",
            TrimCandidateKind::Breath,
            1000,
            1500,
            TrimAction::Attenuate,
        ),
        marker(
            3,
            "t3",
            "Guest_A",
            TrimCandidateKind::LongSilence,
            2000,
            2600,
            TrimAction::RippleTrim,
        ),
    ];

    let plan = build_breath_trim_plan(policy, &candidates)?;
    assert_eq!(plan.markers[0].action, TrimAction::Exempt);
    assert_eq!(plan.markers[1].action, TrimAction::Exempt);
    assert_eq!(plan.markers[2].action, TrimAction::RippleTrim);
    assert_eq!(plan.total_saved_ms, 600);
    Ok(())
}

#[test]
fn suite_overlap_protection_handles_adjacent_same_and_chain_spans()
-> Result<(), BreathTrimPlanError> {
    let candidates = vec![
        marker(
            1,
            "t1",
            "host",
            TrimCandidateKind::Breath,
            1000,
            1400,
            TrimAction::RippleTrim,
        ),
        marker(
            2,
            "t2",
            "guest",
            TrimCandidateKind::Breath,
            1350,
            1750,
            TrimAction::RippleTrim,
        ),
        marker(
            3,
            "t3",
            "panelist",
            TrimCandidateKind::LongSilence,
            1700,
            2200,
            TrimAction::RippleTrim,
        ),
        marker(
            4,
            "t4",
            "host",
            TrimCandidateKind::LongSilence,
            2200,
            2600,
            TrimAction::RippleTrim,
        ),
        marker(
            5,
            "t5",
            "host",
            TrimCandidateKind::Breath,
            2400,
            2800,
            TrimAction::RippleTrim,
        ),
    ];

    let plan = build_breath_trim_plan(base_policy(), &candidates)?;
    assert_eq!(plan.markers[0].action, TrimAction::Exempt);
    assert_eq!(plan.markers[1].action, TrimAction::Exempt);
    assert_eq!(plan.markers[2].action, TrimAction::Exempt);
    assert_eq!(plan.markers[3].action, TrimAction::RippleTrim);
    assert_eq!(plan.markers[4].action, TrimAction::RippleTrim);
    assert_eq!(plan.total_saved_ms, 800);
    Ok(())
}

#[test]
fn suite_overlap_disabled_preserves_non_exempt_speaker_actions() -> Result<(), BreathTrimPlanError> {
    let mut policy = base_policy();
    policy.preserve_speaker_overlap = false;

    let candidates = vec![
        marker(
            1,
            "t1",
            "host",
            TrimCandidateKind::Breath,
            1000,
            1400,
            TrimAction::RippleTrim,
        ),
        marker(
            2,
            "t2",
            "guest",
            TrimCandidateKind::Breath,
            1200,
            1700,
            TrimAction::RippleTrim,
        ),
        marker(
            3,
            "t3",
            "panelist",
            TrimCandidateKind::MouthClick,
            1300,
            1600,
            TrimAction::Attenuate,
        ),
    ];

    let plan = build_breath_trim_plan(policy, &candidates)?;
    assert_eq!(plan.markers[0].action, TrimAction::RippleTrim);
    assert_eq!(plan.markers[1].action, TrimAction::RippleTrim);
    assert_eq!(plan.markers[2].action, TrimAction::Attenuate);
    assert_eq!(plan.total_saved_ms, 900);
    Ok(())
}

#[test]
fn suite_total_saved_ms_exactness_across_sorting_and_toggles() -> Result<(), BreathTrimPlanError> {
    let empty = build_breath_trim_plan(base_policy(), &[])?;
    assert_eq!(empty.total_saved_ms, 0);
    assert!(empty.markers.is_empty());

    let candidates = vec![
        marker(
            9,
            "t2",
            "host",
            TrimCandidateKind::LongSilence,
            500,
            900,
            TrimAction::RippleTrim,
        ),
        marker(
            5,
            "t1",
            "host",
            TrimCandidateKind::Breath,
            500,
            900,
            TrimAction::RippleTrim,
        ),
        marker(
            7,
            "t1",
            "host",
            TrimCandidateKind::MouthClick,
            2000,
            2350,
            TrimAction::Attenuate,
        ),
        marker(
            8,
            "t1",
            "host",
            TrimCandidateKind::RoomToneSpike,
            3000,
            3600,
            TrimAction::Exempt,
        ),
    ];

    let mut plan = build_breath_trim_plan(base_policy(), &candidates)?;
    assert_eq!(plan.markers[0].marker_id, 5);
    assert_eq!(plan.markers[1].marker_id, 9);
    assert_eq!(plan.total_saved_ms, 800);

    assert!(set_marker_action(&mut plan, 7, TrimAction::RippleTrim));
    assert_eq!(plan.total_saved_ms, 1150);

    assert!(set_marker_action(&mut plan, 8, TrimAction::RippleTrim));
    assert_eq!(plan.total_saved_ms, 1750);

    assert!(set_marker_action(&mut plan, 5, TrimAction::Attenuate));
    assert_eq!(plan.total_saved_ms, 1350);

    assert!(!set_marker_action(&mut plan, 9999, TrimAction::Exempt));
    assert_eq!(plan.total_saved_ms, 1350);
    Ok(())
}

#[test]
fn suite_total_saved_ms_saturates_on_u64_max_spans() -> Result<(), BreathTrimPlanError> {
    let candidates = vec![
        marker(
            1,
            "t1",
            "host",
            TrimCandidateKind::LongSilence,
            0,
            u64::MAX - 10,
            TrimAction::RippleTrim,
        ),
        marker(
            2,
            "t1",
            "host",
            TrimCandidateKind::LongSilence,
            0,
            500,
            TrimAction::RippleTrim,
        ),
    ];

    let plan = build_breath_trim_plan(base_policy(), &candidates)?;
    assert_eq!(plan.total_saved_ms, u64::MAX);
    Ok(())
}

#[test]
fn suite_multitrack_loudness_solver_accuracy_within_0_1_lu() -> Result<(), BreathTrimPlanError> {
    let target_lufs = -16.0_f32;
    let peak_ceiling = -1.0_f32;

    let tracks = vec![
        track("host", -20.4, -7.2, 0.85),
        track("guest_1", -13.2, -3.1, 0.78),
        track("guest_2", -24.0, -10.5, 0.62),
        track("music_bed", -28.0, -16.0, 0.1),
    ];

    let results = solve_multitrack_loudness_gains(&tracks, target_lufs, peak_ceiling)?;
    assert_eq!(results.len(), tracks.len());

    for (snapshot, rec) in tracks.iter().zip(results.iter()) {
        assert_eq!(rec.track_id, snapshot.track_id);
        let lufs_err = (rec.predicted_lufs - target_lufs).abs();
        let predicted_peak = snapshot.true_peak_dbtp + rec.recommended_gain_db;
        assert!(lufs_err <= 0.1);
        assert!(predicted_peak <= peak_ceiling + 1.0e-5);
        assert!((rec.limiter_headroom_db - (peak_ceiling - predicted_peak)).abs() <= 1.0e-4);
        assert!(rec.compliant);
    }

    let empty = solve_multitrack_loudness_gains(&[], target_lufs, peak_ceiling)?;
    assert!(empty.is_empty());
    Ok(())
}

#[test]
fn suite_multitrack_loudness_solver_peak_limited_and_max_tracks()
-> Result<(), BreathTrimPlanError> {
    let target_lufs = -16.0_f32;
    let peak_ceiling = -1.0_f32;

    let limited = vec![track("hot_peaks", -24.0, -2.0, 0.7)];
    let limited_res = solve_multitrack_loudness_gains(&limited, target_lufs, peak_ceiling)?;
    assert_eq!(limited_res.len(), 1);
    assert!((limited_res[0].recommended_gain_db - 1.0).abs() <= 1.0e-5);
    assert!((limited_res[0].predicted_lufs - (-23.0)).abs() <= 1.0e-5);
    assert!(limited_res[0].limiter_headroom_db.abs() <= 1.0e-5);
    assert!(!limited_res[0].compliant);

    let full_tracks: Vec<TrackLoudnessSnapshot> = (0..MAX_PODCAST_TRACKS)
        .map(|idx| track(&format!("track_{idx}"), -22.0, -9.0, 0.75))
        .collect();
    let full_res = solve_multitrack_loudness_gains(&full_tracks, target_lufs, peak_ceiling)?;
    assert_eq!(full_res.len(), MAX_PODCAST_TRACKS);
    for rec in full_res {
        assert!((rec.predicted_lufs - target_lufs).abs() <= 0.1);
        assert!(rec.compliant);
    }
    Ok(())
}

#[test]
fn suite_multitrack_loudness_solver_rejects_invalid_inputs() {
    let too_many: Vec<TrackLoudnessSnapshot> = (0..=MAX_PODCAST_TRACKS)
        .map(|idx| track(&format!("t_{idx}"), -18.0, -5.0, 0.7))
        .collect();
    assert!(matches!(
        solve_multitrack_loudness_gains(&too_many, -16.0, -1.0),
        Err(BreathTrimPlanError::TooManyTracks { count, max })
            if count == MAX_PODCAST_TRACKS + 1 && max == MAX_PODCAST_TRACKS
    ));

    let valid_track = vec![track("t1", -18.0, -5.0, 0.7)];
    assert!(matches!(
        solve_multitrack_loudness_gains(&valid_track, f32::NAN, -1.0),
        Err(BreathTrimPlanError::InvalidLoudnessValue { value }) if value.is_nan()
    ));
    assert!(matches!(
        solve_multitrack_loudness_gains(&valid_track, -16.0, 1.0),
        Err(BreathTrimPlanError::InvalidLoudnessValue { value }) if (value - 1.0).abs() <= 1.0e-6
    ));

    let bad_ratio = vec![track("t1", -18.0, -5.0, 1.25)];
    assert!(matches!(
        solve_multitrack_loudness_gains(&bad_ratio, -16.0, -1.0),
        Err(BreathTrimPlanError::InvalidLoudnessValue { value }) if (value - 1.25).abs() <= 1.0e-6
    ));
}

#[test]
fn suite_json_round_trip_idempotent_and_recomputes_tampered_saved_ms()
-> Result<(), BreathTrimPlanError> {
    let mut policy = base_policy();
    policy.exempt_speaker_ids.insert("narrator".to_owned());

    let candidates = vec![
        marker(
            1,
            "t1",
            "host",
            TrimCandidateKind::Breath,
            100,
            450,
            TrimAction::RippleTrim,
        ),
        marker(
            2,
            "t1",
            "host",
            TrimCandidateKind::MouthClick,
            900,
            1150,
            TrimAction::Attenuate,
        ),
        marker(
            3,
            "t2",
            "narrator",
            TrimCandidateKind::LongSilence,
            2000,
            2900,
            TrimAction::RippleTrim,
        ),
        marker(
            4,
            "t1",
            "host",
            TrimCandidateKind::RoomToneSpike,
            3500,
            4200,
            TrimAction::RippleTrim,
        ),
    ];

    let plan = build_breath_trim_plan(policy, &candidates)?;
    assert_eq!(plan.schema_version, BREATH_TRIM_PLAN_SCHEMA_VERSION);
    assert_eq!(BREATH_TRIM_EXTRA_FIELD_KEY, "podcast_breath_trim_planner_v1");
    assert_eq!(plan.total_saved_ms, 1050);

    let json_first = encode_breath_trim_plan_json(&plan)?;
    let decoded_first = decode_breath_trim_plan_json(&json_first)?;
    assert_eq!(decoded_first, plan);

    let json_second = encode_breath_trim_plan_json(&decoded_first)?;
    assert_eq!(json_second, json_first);

    let tampered = json_first.replace("\"total_saved_ms\": 1050", "\"total_saved_ms\": 42");
    assert_ne!(tampered, json_first);
    let repaired = decode_breath_trim_plan_json(&tampered)?;
    assert_eq!(repaired.total_saved_ms, 1050);
    assert_eq!(repaired.markers, plan.markers);
    Ok(())
}

#[test]
fn suite_json_decode_and_policy_validation_reject_bad_payloads() -> Result<(), BreathTrimPlanError>
{
    let plan = build_breath_trim_plan(
        base_policy(),
        &[marker(
            1,
            "t1",
            "host",
            TrimCandidateKind::Breath,
            100,
            400,
            TrimAction::RippleTrim,
        )],
    )?;
    let valid_json = encode_breath_trim_plan_json(&plan)?;

    let wrong_version = valid_json.replace("\"schema_version\": 1", "\"schema_version\": 99");
    assert!(matches!(
        decode_breath_trim_plan_json(&wrong_version),
        Err(BreathTrimPlanError::CodecFailure { .. })
    ));

    let bad_span = valid_json.replace("\"end_ms\": 400", "\"end_ms\": 100");
    assert!(matches!(
        decode_breath_trim_plan_json(&bad_span),
        Err(BreathTrimPlanError::InvalidSpan {
            start_ms: 100,
            end_ms: 100
        })
    ));

    let bad_crossfade = valid_json.replace("\"crossfade_ms\": 40", "\"crossfade_ms\": 501");
    assert!(matches!(
        decode_breath_trim_plan_json(&bad_crossfade),
        Err(BreathTrimPlanError::InvalidCrossfadeMs { crossfade_ms: 501 })
    ));

    let bad_bounds = valid_json.replace("\"min_gap_keep_ms\": 150", "\"min_gap_keep_ms\": 2000");
    assert!(matches!(
        decode_breath_trim_plan_json(&bad_bounds),
        Err(BreathTrimPlanError::InvalidWindowBounds {
            min_ms: 2000,
            max_ms: 1500
        })
    ));

    assert!(matches!(
        decode_breath_trim_plan_json("{broken"),
        Err(BreathTrimPlanError::CodecFailure { .. })
    ));

    let overflow_markers: Vec<TrimCandidateMarker> = (0..=MAX_TRIM_MARKERS)
        .map(|idx| {
            let start = (idx as u64) * 10;
            marker(
                idx as u64,
                "t1",
                "host",
                TrimCandidateKind::Breath,
                start,
                start + 5,
                TrimAction::Attenuate,
            )
        })
        .collect();
    assert!(matches!(
        build_breath_trim_plan(base_policy(), &overflow_markers),
        Err(BreathTrimPlanError::TooManyMarkers { count, max })
            if count == MAX_TRIM_MARKERS + 1 && max == MAX_TRIM_MARKERS
    ));
    Ok(())
}
