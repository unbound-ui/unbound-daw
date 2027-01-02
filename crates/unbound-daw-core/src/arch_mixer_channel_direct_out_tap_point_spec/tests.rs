use super::{
    ChannelSignalState, DirectOutMuteLinkPolicy, DirectOutRouteTarget, DirectOutSpec,
    DirectOutSpecError, DirectOutSummingMode, DirectOutTapPoint, compute_effective_mute,
    db_to_linear, summarize_direct_out_matrix, validate_direct_out_spec, validate_tap_point,
};
use std::collections::BTreeMap;

fn sample_state(channel_id: &str) -> ChannelSignalState {
    ChannelSignalState {
        channel_id: channel_id.to_string(),
        channel_muted: false,
        channel_soloed: false,
        any_other_soloed: false,
        fader_db: -6.0,
        pan: 0.25,
        insert_active: true,
        eq_active: true,
        available_max_stage: DirectOutTapPoint::PostPan,
        solo_safe: false,
    }
}

fn sample_target(id: &str, bus_channels: u8, trim_db: f32) -> DirectOutRouteTarget {
    DirectOutRouteTarget {
        target_id: id.to_string(),
        bus_channels,
        trim_db,
        enabled: true,
        allow_trim_override: false,
    }
}

fn sample_spec(channel_id: &str) -> DirectOutSpec {
    DirectOutSpec {
        channel_id: channel_id.to_string(),
        tap_point: DirectOutTapPoint::PreFader,
        mute_link: DirectOutMuteLinkPolicy::FollowMute,
        summing_mode: DirectOutSummingMode::Exclusive,
        channel_trim_db: 0.0,
        min_trim_db: -24.0,
        max_trim_db: 12.0,
        targets: vec![sample_target("bus-a", 2, 0.0)],
        max_parallel_targets: 4,
        max_combined_trim_db: 12.0,
    }
}

#[test]
fn tap_point_stage_order_and_flags() {
    let stages = [
        DirectOutTapPoint::PreInsert,
        DirectOutTapPoint::PreEq,
        DirectOutTapPoint::PreFader,
        DirectOutTapPoint::PostFader,
        DirectOutTapPoint::PostPan,
    ];
    for (idx, stage) in stages.iter().enumerate() {
        assert_eq!(stage.stage_order() as usize, idx);
        assert!(!stage.label_zh().is_empty());
    }
    assert!(!DirectOutTapPoint::PreInsert.includes_insert());
    assert!(DirectOutTapPoint::PreEq.includes_insert());
    assert!(!DirectOutTapPoint::PreEq.includes_eq());
    assert!(DirectOutTapPoint::PreFader.includes_eq());
    assert!(!DirectOutTapPoint::PreFader.includes_fader());
    assert!(DirectOutTapPoint::PostFader.includes_fader());
    assert!(!DirectOutTapPoint::PostFader.includes_pan());
    assert!(DirectOutTapPoint::PostPan.includes_pan());
    assert!(DirectOutTapPoint::PostPan.requires_stereo_bus());
}

#[test]
fn validate_tap_point_rejects_unavailable_stage() {
    let mut state = sample_state("ch-1");
    state.available_max_stage = DirectOutTapPoint::PreFader;
    let err = match validate_tap_point(DirectOutTapPoint::PostFader, &state) {
        Ok(()) => panic_free_fail("应拒绝不可用抽头"),
        Err(e) => e,
    };
    assert_eq!(
        err,
        DirectOutSpecError::TapPointUnavailable {
            requested: DirectOutTapPoint::PostFader,
            max_available: DirectOutTapPoint::PreFader,
        }
    );
    assert!(err.to_string().contains("推子后"));
    assert!(validate_tap_point(DirectOutTapPoint::PreFader, &state).is_ok());
}

fn panic_free_fail(msg: &str) -> DirectOutSpecError {
    let _ = msg;
    DirectOutSpecError::EmptyChannelId
}

#[test]
fn post_pan_requires_stereo_target() {
    let state = sample_state("ch-1");
    let mut spec = sample_spec("ch-1");
    spec.tap_point = DirectOutTapPoint::PostPan;
    spec.targets = vec![sample_target("mono-bus", 1, 0.0)];

    let result = validate_direct_out_spec(&spec, &state);
    assert_eq!(
        result,
        Err(DirectOutSpecError::PostPanRequiresStereoTarget {
            target_id: "mono-bus".to_string(),
            bus_channels: 1,
        })
    );
}

#[test]
fn post_fader_and_post_pan_apply_fader_and_pan() {
    let state = sample_state("ch-1");
    let mut pre_spec = sample_spec("ch-1");
    pre_spec.tap_point = DirectOutTapPoint::PreFader;
    let pre_report = validate_direct_out_spec(&pre_spec, &state);
    assert!(pre_report.is_ok());
    if let Ok(report) = pre_report
        && let Some(route) = report.routes.get("bus-a")
    {
        assert!((route.applied_fader_db - 0.0).abs() < 1e-6);
        assert!((route.applied_pan - 0.0).abs() < 1e-6);
    }

    let mut post_spec = sample_spec("ch-1");
    post_spec.tap_point = DirectOutTapPoint::PostPan;
    let post_report = validate_direct_out_spec(&post_spec, &state);
    assert!(post_report.is_ok());
    if let Ok(report) = post_report
        && let Some(route) = report.routes.get("bus-a")
    {
        assert!((route.applied_fader_db - (-6.0)).abs() < 1e-6);
        assert!((route.applied_pan - 0.25).abs() < 1e-6);
        assert!((route.effective_linear_gain - db_to_linear(-6.0)).abs() < 1e-5);
    }
}

#[test]
fn mute_and_solo_linkage_policies() {
    let mut state = sample_state("ch-1");
    state.channel_muted = true;
    assert_eq!(
        compute_effective_mute(DirectOutMuteLinkPolicy::FollowMute, &state),
        (true, Some("跟随通道静音"))
    );
    assert_eq!(
        compute_effective_mute(DirectOutMuteLinkPolicy::Independent, &state),
        (false, None)
    );

    state.channel_muted = false;
    state.any_other_soloed = true;
    assert_eq!(
        compute_effective_mute(DirectOutMuteLinkPolicy::FollowMute, &state),
        (true, Some("其他通道独奏导致静音"))
    );

    state.solo_safe = true;
    assert_eq!(
        compute_effective_mute(DirectOutMuteLinkPolicy::FollowMute, &state),
        (false, None)
    );
}

#[test]
fn exclusive_mode_rejects_multiple_active_targets_and_trim_conflict() {
    let state = sample_state("ch-1");
    let mut spec = sample_spec("ch-1");
    spec.targets = vec![
        sample_target("bus-a", 2, 0.0),
        sample_target("bus-b", 2, 0.0),
    ];
    assert_eq!(
        validate_direct_out_spec(&spec, &state),
        Err(DirectOutSpecError::ExclusiveModeMultipleActiveTargets { active_count: 2 })
    );

    spec.targets = vec![sample_target("bus-a", 2, 3.0)];
    spec.channel_trim_db = -2.0;
    assert_eq!(
        validate_direct_out_spec(&spec, &state),
        Err(DirectOutSpecError::TrimConflictInExclusiveMode {
            target_id: "bus-a".to_string(),
            channel_trim_db: -2.0,
            target_trim_db: 3.0,
        })
    );

    spec.targets[0].allow_trim_override = true;
    let ok = validate_direct_out_spec(&spec, &state);
    assert!(ok.is_ok());
    if let Ok(report) = ok
        && let Some(route) = report.routes.get("bus-a")
    {
        assert!((route.effective_trim_db - 3.0).abs() < 1e-6);
    }
}

#[test]
fn multi_summing_validates_parallel_limit_combined_trim_and_headroom() {
    let state = sample_state("ch-1");
    let mut spec = sample_spec("ch-1");
    spec.summing_mode = DirectOutSummingMode::MultiSumming;
    spec.max_parallel_targets = 2;
    spec.targets = vec![
        sample_target("bus-1", 2, 0.0),
        sample_target("bus-2", 2, 0.0),
        sample_target("bus-3", 2, 0.0),
    ];
    assert_eq!(
        validate_direct_out_spec(&spec, &state),
        Err(DirectOutSpecError::ParallelTargetLimitExceeded {
            active_count: 3,
            limit: 2,
        })
    );

    spec.max_parallel_targets = 4;
    spec.channel_trim_db = 8.0;
    spec.targets = vec![sample_target("bus-1", 2, 6.0)];
    spec.max_combined_trim_db = 12.0;
    assert_eq!(
        validate_direct_out_spec(&spec, &state),
        Err(DirectOutSpecError::CombinedTrimExceedsLimit {
            target_id: "bus-1".to_string(),
            combined_db: 14.0,
            limit_db: 12.0,
        })
    );

    spec.channel_trim_db = 6.0;
    spec.max_combined_trim_db = 6.0;
    spec.targets = vec![
        sample_target("bus-1", 2, 0.0),
        sample_target("bus-2", 2, 0.0),
        sample_target("bus-3", 2, 0.0),
    ];
    let err = validate_direct_out_spec(&spec, &state);
    assert!(matches!(
        err,
        Err(DirectOutSpecError::MultiSummingHeadroomConflict {
            active_count: 3,
            ..
        })
    ));
}

#[test]
fn matrix_summary_and_validation_errors() {
    let mut states = BTreeMap::new();
    states.insert("ch-1".to_string(), sample_state("ch-1"));
    states.insert("ch-2".to_string(), sample_state("ch-2"));

    let mut s2 = sample_spec("ch-2");
    s2.mute_link = DirectOutMuteLinkPolicy::Independent;
    let specs = vec![sample_spec("ch-1"), s2];
    let summary = summarize_direct_out_matrix(&specs, &states);
    assert!(summary.is_ok());
    if let Ok(map) = summary {
        assert_eq!(map.len(), 2);
        assert!(map.contains_key("ch-1"));
        assert!(map.contains_key("ch-2"));
    }

    let dup = vec![sample_spec("ch-1"), sample_spec("ch-1")];
    assert_eq!(
        summarize_direct_out_matrix(&dup, &states),
        Err(DirectOutSpecError::DuplicateChannelSpec {
            channel_id: "ch-1".to_string(),
        })
    );

    let missing = vec![sample_spec("ch-99")];
    assert_eq!(
        summarize_direct_out_matrix(&missing, &states),
        Err(DirectOutSpecError::MissingChannelState {
            channel_id: "ch-99".to_string(),
        })
    );
}

#[test]
fn db_to_linear_handles_boundaries() {
    assert!((db_to_linear(0.0) - 1.0).abs() < 1e-6);
    assert!((db_to_linear(-120.0) - 0.0).abs() < 1e-6);
    assert!((db_to_linear(-150.0) - 0.0).abs() < 1e-6);
    assert!((db_to_linear(f32::NAN) - 0.0).abs() < 1e-6);
    assert!((db_to_linear(f32::INFINITY) - 0.0).abs() < 1e-6);
    assert!((db_to_linear(6.0206) - 2.0).abs() < 1e-3);
}

#[test]
fn independent_mode_emits_warning_when_channel_muted() {
    let mut state = sample_state("ch-1");
    state.channel_muted = true;
    state.insert_active = false;
    state.eq_active = false;
    let mut spec = sample_spec("ch-1");
    spec.mute_link = DirectOutMuteLinkPolicy::Independent;
    let result = validate_direct_out_spec(&spec, &state);
    assert!(result.is_ok());
    if let Ok(report) = result {
        assert!(!report.channel_silenced_by_mute_or_solo);
        assert_eq!(report.warnings.len(), 3);
        if let Some(route) = report.routes.get("bus-a") {
            assert!(!route.effective_muted);
            assert!(route.effective_linear_gain > 0.99);
        }
    }
}
