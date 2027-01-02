use super::*;

fn make_base_engine() -> CueBusIsolationEngine {
    let mut engine = CueBusIsolationEngine::default();
    let foh = BusEndpoint::new(
        "foh_main",
        "主扩声立体声",
        BusRole::FrontOfHouseMain,
        OutputAssignment::StereoPair { left: 1, right: 2 },
    );
    assert!(foh.is_ok());
    if let Ok(b) = foh {
        assert!(engine.register_bus(b).is_ok());
    }
    let backing = BusEndpoint::new(
        "backing_stem",
        "伴奏总轨",
        BusRole::BackingTrackStem,
        OutputAssignment::Unassigned,
    );
    if let Ok(b) = backing {
        assert!(engine.register_bus(b).is_ok());
    }
    let monitor = BusEndpoint::new(
        "iem_bus",
        "乐手耳返监听",
        BusRole::StageMonitor,
        OutputAssignment::StereoPair { left: 3, right: 4 },
    );
    if let Ok(b) = monitor {
        assert!(engine.register_bus(b).is_ok());
    }
    let click = BusEndpoint::new(
        "click_bus",
        "节拍器轨",
        BusRole::ClickTrack,
        OutputAssignment::Mono { channel: 5 },
    );
    if let Ok(b) = click.and_then(|ep| ep.with_gain_and_pan(-300, 0)) {
        assert!(engine.register_bus(b).is_ok());
    }
    let guide = BusEndpoint::new(
        "guide_bus",
        "语音提示轨",
        BusRole::VoiceGuideCue,
        OutputAssignment::Mono { channel: 6 },
    );
    if let Ok(b) = guide.and_then(|ep| ep.with_gain_and_pan(-200, 0)) {
        assert!(engine.register_bus(b).is_ok());
    }
    let r_back = RouteEdge::new(
        "r_backing_foh",
        "backing_stem",
        "foh_main",
        RouteTapPoint::PostFader,
        0,
    );
    if let Ok(r) = r_back {
        assert!(engine.add_route(r).is_ok());
    }
    let r_click_iem = RouteEdge::new(
        "r_click_iem",
        "click_bus",
        "iem_bus",
        RouteTapPoint::PreFader,
        0,
    );
    if let Ok(r) = r_click_iem {
        assert!(engine.add_route(r).is_ok());
    }
    let spec = ClickTrackSpec::new("click_bus", 120_000, 4, 4, 2, 2, ClickTonePreset::Woodblock);
    if let Ok(s) = spec {
        assert!(engine.set_click_spec(s).is_ok());
    }
    engine
}

#[test]
fn clean_stage_topology_passes_isolation_audit() {
    let engine = make_base_engine();
    let report = engine.audit();
    assert!(report.passed);
    assert_eq!(report.critical_count, 0);
    assert_eq!(report.warning_count, 0);
    assert!(report.isolated_cue_bus_ids.contains("click_bus"));
    assert!(report.isolated_cue_bus_ids.contains("guide_bus"));
    assert!(report.leaked_cue_bus_ids.is_empty());
    assert!(report.fingerprint.starts_with("cue-bus-v1:"));
    assert!(engine.ensure_isolated().is_ok());
}

#[test]
fn detects_direct_and_transitive_leak_and_remediates() {
    let mut engine = make_base_engine();
    let direct = RouteEdge::new(
        "r_direct_leak",
        "click_bus",
        "foh_main",
        RouteTapPoint::PostFader,
        0,
    );
    if let Ok(r) = direct {
        assert!(engine.add_route(r).is_ok());
    }
    let indirect = RouteEdge::new(
        "r_guide_to_backing",
        "guide_bus",
        "backing_stem",
        RouteTapPoint::PreFader,
        0,
    );
    if let Ok(r) = indirect {
        assert!(engine.add_route(r).is_ok());
    }

    let report = engine.audit();
    assert!(!report.passed);
    assert!(report.critical_count >= 2);
    assert!(report.leaked_cue_bus_ids.contains("click_bus"));
    assert!(report.leaked_cue_bus_ids.contains("guide_bus"));
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == AuditFindingCode::DirectLeakToAudience)
    );
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == AuditFindingCode::TransitiveLeakToAudience)
    );
    assert!(engine.ensure_isolated().is_err());

    let fixed = engine.apply_safe_remediation();
    assert!(fixed.passed);
    assert_eq!(fixed.critical_count, 0);
    assert!(fixed.leaked_cue_bus_ids.is_empty());
}

#[test]
fn detects_physical_channel_overlap_and_reassigns() {
    let mut engine = make_base_engine();
    let bad_tc = BusEndpoint::new(
        "tc_bus",
        "时间码同步",
        BusRole::TimecodeSync,
        OutputAssignment::Mono { channel: 1 },
    );
    if let Ok(b) = bad_tc {
        assert!(engine.register_bus(b).is_ok());
    }

    let matrix = engine.resolve_output_isolation_matrix();
    assert!(matrix.conflicted_channels.contains(&1));

    let report = engine.audit();
    assert!(!report.passed);
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == AuditFindingCode::PhysicalChannelOverlap)
    );

    let after = engine.apply_safe_remediation();
    assert!(after.passed);
    let after_matrix = engine.resolve_output_isolation_matrix();
    assert!(after_matrix.conflicted_channels.is_empty());
}

#[test]
fn detects_routing_cycle_and_breaks_it() {
    let mut engine = make_base_engine();
    let r1 = RouteEdge::new(
        "r_iem_back",
        "iem_bus",
        "click_bus",
        RouteTapPoint::PreInsert,
        0,
    );
    if let Ok(r) = r1 {
        assert!(engine.add_route(r).is_ok());
    }

    let report = engine.audit();
    assert!(!report.passed);
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == AuditFindingCode::RoutingCycleDetected)
    );

    let fixed = engine.apply_safe_remediation();
    assert!(fixed.passed);
}

#[test]
fn blocks_cue_ducking_against_audience_bus() {
    let mut engine = make_base_engine();
    let bad_duck = CueDuckingRule::new("duck_foh", "guide_bus", "foh_main", 600, 10, 120);
    if let Ok(rule) = bad_duck {
        assert!(engine.add_ducking_rule(rule).is_ok());
    }

    let report = engine.audit();
    assert!(!report.passed);
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == AuditFindingCode::CueDuckingHitsAudienceBus)
    );

    let fixed = engine.apply_safe_remediation();
    assert!(fixed.passed);
}

#[test]
fn cue_timeline_and_overlap_detection_work() {
    let mut engine = make_base_engine();
    let cue1 = VoiceGuideCueEvent::new(
        "cue_chorus",
        "guide_bus",
        2,
        1,
        0,
        1,
        1500,
        5,
        CueCategory::SectionIntro,
        CueLanguage::SimplifiedChinese,
        "进副歌",
        4,
    );
    let cue2 = VoiceGuideCueEvent::new(
        "cue_count",
        "guide_bus",
        2,
        2,
        0,
        1,
        800,
        9,
        CueCategory::CountInSpeech,
        CueLanguage::Bilingual,
        "预备四拍",
        4,
    );
    if let Ok(c) = cue1 {
        assert!(engine.schedule_cue(c).is_ok());
    }
    if let Ok(c) = cue2 {
        assert!(engine.schedule_cue(c).is_ok());
    }

    let plan = engine.plan_cue_timeline("click_bus");
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.events.len(), 2);
        assert_eq!(p.events[0].start_ms, 1500);
        assert_eq!(p.overlaps.len(), 1);
        assert_eq!(p.overlaps[0].winner_cue_id, "cue_count");
    }

    let report = engine.audit();
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == AuditFindingCode::CueOverlapConflict)
    );
}

#[test]
fn hearing_ceiling_and_split_pan_remediation() {
    let policy = PerformerSafetyPolicy::new(
        -600,
        CueSeparationMode::SplitClickLeftGuideRight,
        true,
        1000,
    );
    assert!(policy.is_ok());
    let mut engine = match policy {
        Ok(p) => CueBusIsolationEngine::new(p),
        Err(_) => CueBusIsolationEngine::default(),
    };
    let shared = OutputAssignment::StereoPair { left: 7, right: 8 };
    let click = BusEndpoint::new("c_bus", "节拍", BusRole::ClickTrack, shared)
        .and_then(|b| b.with_gain_and_pan(0, 0));
    let guide = BusEndpoint::new("g_bus", "提示", BusRole::VoiceGuideCue, shared)
        .and_then(|b| b.with_gain_and_pan(-200, 0));
    if let Ok(b) = click {
        assert!(engine.register_bus(b).is_ok());
    }
    if let Ok(b) = guide {
        assert!(engine.register_bus(b).is_ok());
    }

    let report = engine.audit();
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == AuditFindingCode::HearingCeilingExceeded)
    );
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == AuditFindingCode::ClickGuidePanCollision)
    );

    let after = engine.apply_safe_remediation();
    assert_eq!(after.critical_count, 0);
    assert!(
        after
            .findings
            .iter()
            .all(|f| f.code != AuditFindingCode::ClickGuidePanCollision)
    );
    assert_eq!(engine.get_bus("c_bus").map(|b| b.pan_permille), Some(-1000));
    assert_eq!(engine.get_bus("g_bus").map(|b| b.pan_permille), Some(1000));
}

#[test]
fn emergency_mute_and_chinese_error_messages() {
    let mut engine = make_base_engine();
    let muted = engine.emergency_mute_all_cue_buses();
    assert_eq!(muted, vec!["click_bus".to_owned(), "guide_bus".to_owned()]);
    assert!(engine.get_bus("click_bus").is_some_and(|b| b.muted));
    assert!(engine.get_bus("foh_main").is_some_and(|b| !b.muted));

    let err_stereo = OutputAssignment::StereoPair { left: 3, right: 3 }.validate();
    assert!(err_stereo.is_err());
    if let Err(e) = err_stereo {
        assert!(e.to_string().contains("立体声"));
    }

    let err_self = RouteEdge::new("rs", "click_bus", "click_bus", RouteTapPoint::PreFader, 0);
    assert!(err_self.is_err());
    if let Err(e) = err_self {
        assert!(e.to_string().contains("自环"));
    }

    let err_bpm = ClickTrackSpec::new(
        "click_bus",
        10_000,
        4,
        4,
        1,
        1,
        ClickTonePreset::DigitalBeep,
    );
    assert!(err_bpm.is_err());
    if let Err(e) = err_bpm {
        assert!(e.to_string().contains("速度值"));
    }
}
