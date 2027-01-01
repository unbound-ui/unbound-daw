use super::*;

fn err_str<E: std::fmt::Display>(err: E) -> String {
    err.to_string()
}

#[test]
fn test_address_validation_valid_and_invalid() -> Result<(), String> {
    let segs = validate_osc_address("/live/cue/01/go").map_err(err_str)?;
    assert_eq!(segs, vec!["live", "cue", "01", "go"]);

    assert_eq!(validate_osc_address(""), Err(OscRouterError::EmptyAddress));
    assert!(matches!(
        validate_osc_address("live/cue"),
        Err(OscRouterError::MissingLeadingSlash(_))
    ));
    assert!(matches!(
        validate_osc_address("/live/cue/"),
        Err(OscRouterError::TrailingSlash(_))
    ));
    let double_slash = ["/live", "", "cue"].join("/");
    assert!(matches!(
        validate_osc_address(&double_slash),
        Err(OscRouterError::EmptyAddressSegment(_))
    ));
    assert!(matches!(
        validate_osc_address("/live/cue*"),
        Err(OscRouterError::InvalidAddressCharacter { ch: '*', .. })
    ));
    assert!(matches!(
        validate_osc_address("/live/cue 1"),
        Err(OscRouterError::InvalidAddressCharacter { ch: ' ', .. })
    ));
    Ok(())
}

#[test]
fn test_wildcard_pattern_matching_all_operators() -> Result<(), String> {
    let star_pat = ["/cue", "*", "go"].join("/");
    assert!(match_osc_pattern(&star_pat, "/cue/intro/go").map_err(err_str)?);
    assert!(!match_osc_pattern(&star_pat, "/cue/a/b/go").map_err(err_str)?);
    assert!(match_osc_pattern("/cue/0?/go", "/cue/05/go").map_err(err_str)?);
    assert!(!match_osc_pattern("/cue/0?/go", "/cue/050/go").map_err(err_str)?);
    assert!(match_osc_pattern("/bank/[a-c][1-3]/fire", "/bank/b2/fire").map_err(err_str)?);
    assert!(!match_osc_pattern("/bank/[a-c][1-3]/fire", "/bank/d2/fire").map_err(err_str)?);
    assert!(match_osc_pattern("/bank/[!0-9]/fire", "/bank/x/fire").map_err(err_str)?);
    assert!(!match_osc_pattern("/bank/[!0-9]/fire", "/bank/7/fire").map_err(err_str)?);
    assert!(
        match_osc_pattern("/deck/{main,backup}/{go,stop}", "/deck/backup/stop").map_err(err_str)?
    );
    assert!(!match_osc_pattern("/deck/{main,backup}/{go,stop}", "/deck/aux/go").map_err(err_str)?);
    assert!(match_osc_pattern("/show/s[1-4]*_{go,fade}", "/show/s3_chorus_fade").map_err(err_str)?);
    Ok(())
}

#[test]
fn test_pattern_syntax_errors_are_chinese() {
    let cases = [
        "/cue/[a-z/go",
        "/cue/[z-a]/go",
        "/cue/a]/go",
        "/cue/{a,b/go",
        "/cue/{a,}/go",
        "/cue/a,b/go",
        "/cue/a}/go",
    ];
    for pat in cases {
        let res = validate_osc_pattern(pat);
        assert!(matches!(
            res,
            Err(OscRouterError::InvalidPatternSyntax { .. })
        ));
        if let Err(e) = res {
            let text = e.to_string();
            assert!(text.contains("通配模式语法无效"));
        }
    }
}

#[test]
fn test_message_type_tags_and_argument_extraction() -> Result<(), String> {
    let msg = OscMessage::from_tagged(
        "/cue/main/trigger",
        ",ifsTb",
        vec![
            OscArg::Int32(42),
            OscArg::Float32(0.75),
            OscArg::String("chorus".to_string()),
            OscArg::Bool(true),
            OscArg::Blob(vec![0xDE, 0xAD, 0xBE, 0xEF]),
        ],
    )
    .map_err(err_str)?;

    assert_eq!(msg.extract_i32(0).map_err(err_str)?, 42);
    assert!((msg.extract_f32(1).map_err(err_str)? - 0.75).abs() < 1e-6);
    assert_eq!(msg.extract_str(2).map_err(err_str)?, "chorus");
    assert!(msg.extract_bool(3).map_err(err_str)?);
    assert_eq!(
        msg.extract_blob(4).map_err(err_str)?,
        &[0xDE, 0xAD, 0xBE, 0xEF]
    );

    assert!(matches!(
        msg.extract_i32(2),
        Err(OscRouterError::ArgumentTypeMismatch {
            index: 2,
            required: OscTypeTag::Int32,
            actual: OscTypeTag::String,
        })
    ));
    assert!(matches!(
        msg.extract_bool(9),
        Err(OscRouterError::ArgumentOutOfBounds { index: 9, len: 5 })
    ));

    let bad_bool = OscMessage::from_tagged("/cue/x", ",T", vec![OscArg::Bool(false)]);
    assert!(matches!(bad_bool, Err(OscRouterError::InvalidTypeTag(_))));

    let bad_nan = OscMessage::new("/cue/x", vec![OscArg::Float32(f32::NAN)]);
    assert!(matches!(
        bad_nan,
        Err(OscRouterError::InvalidFloatValue { index: 0 })
    ));
    Ok(())
}

#[test]
fn test_ntp_timetag_conversion_and_window_classification() -> Result<(), String> {
    let imm = NtpTimetag::immediate();
    assert!(imm.is_immediate());
    assert_eq!(imm.to_u64(), 1);
    assert_eq!(NtpTimetag::from_u64(1), imm);

    let t1 = NtpTimetag::from_millis(12_345).map_err(err_str)?;
    assert_eq!(t1.seconds, 12);
    assert_eq!(t1.to_millis(), 12_345);

    let t2 = t1
        .checked_add_millis(655)
        .ok_or_else(|| "时间加法失败".to_string())?;
    assert_eq!(t2.to_millis(), 13_000);
    assert_eq!(t2.elapsed_millis_since(t1), Some(655));
    assert_eq!(t1.elapsed_millis_since(t2), None);

    let policy = TimetagWindowPolicy::new(50, 5_000).map_err(err_str)?;
    let now = NtpTimetag::from_millis(10_000).map_err(err_str)?;

    assert_eq!(
        classify_timetag(NtpTimetag::immediate(), now, &policy),
        TimetagDisposition::ExecuteImmediately
    );
    assert_eq!(
        classify_timetag(
            NtpTimetag::from_millis(9_960).map_err(err_str)?,
            now,
            &policy
        ),
        TimetagDisposition::DueNow
    );
    assert_eq!(
        classify_timetag(
            NtpTimetag::from_millis(9_900).map_err(err_str)?,
            now,
            &policy
        ),
        TimetagDisposition::DroppedLate { late_ms: 100 }
    );
    assert_eq!(
        classify_timetag(
            NtpTimetag::from_millis(11_500).map_err(err_str)?,
            now,
            &policy
        ),
        TimetagDisposition::ScheduleFuture { delay_ms: 1_500 }
    );
    assert_eq!(
        classify_timetag(
            NtpTimetag::from_millis(20_000).map_err(err_str)?,
            now,
            &policy
        ),
        TimetagDisposition::RejectedTooFarFuture { ahead_ms: 10_000 }
    );
    Ok(())
}

#[test]
fn test_router_scheduled_queue_priority_arbitration_and_debounce() -> Result<(), String> {
    let policy = TimetagWindowPolicy::new(100, 10_000).map_err(err_str)?;
    let mut router = OscCueTriggerRouter::new(policy, 16).map_err(err_str)?;

    let star_pat = ["/cue", "*", "go"].join("/");
    router
        .register_route(
            CueRouteRule::new(
                "r-normal",
                star_pat,
                "cue-opening",
                CueAction::Go,
                CuePriority::Normal,
                250,
                vec![OscTypeTag::Int32],
            )
            .map_err(err_str)?,
        )
        .map_err(err_str)?;

    router
        .register_route(
            CueRouteRule::new(
                "r-emergency",
                "/cue/opening/{go,halt_stop}",
                "cue-opening",
                CueAction::Stop,
                CuePriority::Emergency,
                250,
                vec![OscTypeTag::Int32],
            )
            .map_err(err_str)?,
        )
        .map_err(err_str)?;

    let now = NtpTimetag::from_millis(1_000).map_err(err_str)?;
    let future = NtpTimetag::from_millis(1_500).map_err(err_str)?;
    let msg = OscMessage::new("/cue/opening/go", vec![OscArg::Int32(1)]).map_err(err_str)?;

    let sched_report = router.ingest_message(&msg, future, now).map_err(err_str)?;
    assert_eq!(
        sched_report.disposition,
        TimetagDisposition::ScheduleFuture { delay_ms: 500 }
    );
    assert_eq!(sched_report.scheduled.len(), 2);
    assert_eq!(router.pending_count(), 2);

    let early_poll = router.poll_due(NtpTimetag::from_millis(1_499).map_err(err_str)?);
    assert!(early_poll.executed.is_empty());
    assert_eq!(router.pending_count(), 2);

    let due_poll = router.poll_due(future);
    assert_eq!(due_poll.executed.len(), 1);
    assert_eq!(due_poll.executed[0].route_id, "r-emergency");
    assert_eq!(due_poll.executed[0].action, CueAction::Stop);
    assert_eq!(due_poll.superseded.len(), 1);
    assert_eq!(due_poll.superseded[0].dropped_route_id, "r-normal");
    assert_eq!(router.pending_count(), 0);

    let dup_time = NtpTimetag::from_millis(1_600).map_err(err_str)?;
    let dup_report = router
        .ingest_message(&msg, NtpTimetag::immediate(), dup_time)
        .map_err(err_str)?;
    assert_eq!(dup_report.debounced.len(), 1);
    assert_eq!(dup_report.debounced[0].route_id, "r-emergency");
    assert_eq!(dup_report.debounced[0].remaining_ms, 150);
    assert_eq!(dup_report.executed.len(), 1);
    assert_eq!(dup_report.executed[0].route_id, "r-normal");

    let after_debounce = NtpTimetag::from_millis(1_900).map_err(err_str)?;
    let fresh_report = router
        .ingest_message(&msg, NtpTimetag::immediate(), after_debounce)
        .map_err(err_str)?;
    assert_eq!(fresh_report.executed.len(), 1);
    assert_eq!(fresh_report.executed[0].route_id, "r-emergency");
    assert_eq!(fresh_report.superseded.len(), 1);
    Ok(())
}

#[test]
fn test_queue_capacity_cancel_and_clear_expired() -> Result<(), String> {
    let policy = TimetagWindowPolicy::new(50, 5_000).map_err(err_str)?;
    let mut router = OscCueTriggerRouter::new(policy, 2).map_err(err_str)?;

    router
        .register_route(
            CueRouteRule::new(
                "r-fade",
                "/cue/fade",
                "cue-a",
                CueAction::FadeOut { duration_ms: 800 },
                CuePriority::ShowCritical,
                0,
                Vec::new(),
            )
            .map_err(err_str)?,
        )
        .map_err(err_str)?;

    let now = NtpTimetag::from_millis(2_000).map_err(err_str)?;
    let msg = OscMessage::new("/cue/fade", Vec::new()).map_err(err_str)?;

    router
        .ingest_message(&msg, NtpTimetag::from_millis(2_100).map_err(err_str)?, now)
        .map_err(err_str)?;
    router
        .ingest_message(&msg, NtpTimetag::from_millis(2_500).map_err(err_str)?, now)
        .map_err(err_str)?;

    let overflow =
        router.ingest_message(&msg, NtpTimetag::from_millis(2_600).map_err(err_str)?, now);
    assert_eq!(
        overflow,
        Err(OscRouterError::QueueCapacityExceeded { limit: 2 })
    );

    let expired = router.clear_expired(NtpTimetag::from_millis(2_200).map_err(err_str)?);
    assert_eq!(expired, 1);
    assert_eq!(router.pending_count(), 1);

    let canceled = router.cancel_cue("cue-a");
    assert_eq!(canceled, 1);
    assert_eq!(router.pending_count(), 0);
    Ok(())
}

#[test]
fn test_bidirectional_feedback_mapping() -> Result<(), String> {
    let policy = TimetagWindowPolicy::new(50, 5_000).map_err(err_str)?;
    let mut router = OscCueTriggerRouter::new(policy, 8).map_err(err_str)?;

    router
        .register_feedback_rule(
            FeedbackMappingRule::new("cue-verse", "/feedback/cue/verse/state", true, true)
                .map_err(err_str)?,
        )
        .map_err(err_str)?;
    router
        .register_feedback_rule(
            FeedbackMappingRule::new("cue-outro", "/feedback/cue/outro/state", false, false)
                .map_err(err_str)?,
        )
        .map_err(err_str)?;

    let snap_running =
        CueStatusSnapshot::new("cue-verse", CuePlaybackState::Running, 0.45, "主歌A")
            .map_err(err_str)?;
    let snap_done = CueStatusSnapshot::new("cue-outro", CuePlaybackState::Completed, 1.0, "尾声")
        .map_err(err_str)?;
    let snap_unmapped =
        CueStatusSnapshot::new("cue-none", CuePlaybackState::Idle, 0.0, "待机").map_err(err_str)?;

    let batch = router
        .build_batch_feedback(&[snap_running, snap_done, snap_unmapped])
        .map_err(err_str)?;
    assert_eq!(batch.len(), 2);

    assert_eq!(batch[0].address, "/feedback/cue/verse/state");
    assert_eq!(batch[0].type_tags, ",sTsif");
    assert_eq!(batch[0].extract_str(0).map_err(err_str)?, "运行中");
    assert!(batch[0].extract_bool(1).map_err(err_str)?);
    assert_eq!(batch[0].extract_str(2).map_err(err_str)?, "主歌A");
    assert_eq!(batch[0].extract_i32(3).map_err(err_str)?, 2);
    assert!((batch[0].extract_f32(4).map_err(err_str)? - 0.45).abs() < 1e-6);

    assert_eq!(batch[1].address, "/feedback/cue/outro/state");
    assert_eq!(batch[1].type_tags, ",sFs");
    assert_eq!(batch[1].extract_str(0).map_err(err_str)?, "已完成");
    assert!(!batch[1].extract_bool(1).map_err(err_str)?);

    let bad_ratio = CueStatusSnapshot::new("cue-verse", CuePlaybackState::Running, 1.5, "主歌A");
    assert_eq!(bad_ratio, Err(OscRouterError::InvalidProgressRatio));
    Ok(())
}

#[test]
fn test_route_management_and_tag_schema_rejection() -> Result<(), String> {
    let policy = TimetagWindowPolicy::new(50, 5_000).map_err(err_str)?;
    let mut router = OscCueTriggerRouter::new(policy, 8).map_err(err_str)?;

    router
        .register_route(
            CueRouteRule::new(
                "r-jump",
                "/cue/jump",
                "cue-bridge",
                CueAction::JumpTo { cue_number: 12 },
                CuePriority::Normal,
                0,
                vec![OscTypeTag::Int32, OscTypeTag::String],
            )
            .map_err(err_str)?,
        )
        .map_err(err_str)?;

    assert!(router.active_cue_ids().contains("cue-bridge"));

    let now = NtpTimetag::from_millis(500).map_err(err_str)?;
    let wrong_args = OscMessage::new("/cue/jump", vec![OscArg::Int32(12)]).map_err(err_str)?;
    assert!(matches!(
        router.ingest_message(&wrong_args, NtpTimetag::immediate(), now),
        Err(OscRouterError::ArgumentCountMismatch {
            required: 2,
            actual: 1
        })
    ));

    router.set_route_enabled("r-jump", false).map_err(err_str)?;
    assert!(!router.active_cue_ids().contains("cue-bridge"));
    let report = router
        .ingest_message(&wrong_args, NtpTimetag::immediate(), now)
        .map_err(err_str)?;
    assert_eq!(report.matched_routes, 0);

    let removed = router.remove_route("r-jump").map_err(err_str)?;
    assert_eq!(removed.cue_id, "cue-bridge");
    assert_eq!(
        router.remove_route("r-jump"),
        Err(OscRouterError::RouteNotFound("r-jump".to_string()))
    );
    Ok(())
}
