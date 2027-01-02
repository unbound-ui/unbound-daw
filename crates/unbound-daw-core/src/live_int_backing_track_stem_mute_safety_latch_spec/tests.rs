use super::*;

fn must_ok<T, E: fmt::Display>(res: Result<T, E>) -> T {
    match res {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "期望成功但返回错误：{e}");
            loop {}
        }
    }
}

fn must_stem_id(raw: &str) -> StemId {
    must_ok(StemId::new(raw))
}

fn must_group_id(raw: &str) -> GroupId {
    must_ok(GroupId::new(raw))
}

fn build_demo_controller() -> BackingTrackSafetyLatchController {
    let mut ctrl = must_ok(BackingTrackSafetyLatchController::new(48_000));
    must_ok(ctrl.register_stem(
        must_stem_id("click"),
        "主节拍器",
        StemRole::ClickTrack,
        ProtectionLevel::NeverAutoMute,
        0.0,
        LatchPolicy::sync_critical_policy(),
    ));
    must_ok(ctrl.register_stem(
        must_stem_id("ltc"),
        "灯光时间码",
        StemRole::TimecodeLtc,
        ProtectionLevel::NeverAutoMute,
        -3.0,
        LatchPolicy::timecode_hard_locked_policy(),
    ));
    must_ok(ctrl.register_stem(
        must_stem_id("synth"),
        "主合成器铺底",
        StemRole::SynthPad,
        ProtectionLevel::Standard,
        0.0,
        LatchPolicy::standard_music_policy(),
    ));
    must_ok(ctrl.register_stem(
        must_stem_id("vocal_bg"),
        "和声伴唱",
        StemRole::BackingVocal,
        ProtectionLevel::ShowCritical,
        -1.5,
        LatchPolicy::standard_music_policy(),
    ));
    ctrl
}

#[test]
fn test_press_and_hold_blocks_short_tap_and_allows_hold() {
    let mut ctrl = build_demo_controller();
    let click = must_stem_id("click");

    let blocked = must_ok(ctrl.request_mute(
        &click,
        MuteInteraction::Hold { held_ms: 400 },
        TriggerSource::UiClick,
        OperatorRole::MonitorEngineer,
        100,
        "误触测试",
    ));
    assert!(matches!(blocked, MuteDecision::Blocked { .. }));

    let started = must_ok(ctrl.request_mute(
        &click,
        MuteInteraction::Hold { held_ms: 1_500 },
        TriggerSource::UiClick,
        OperatorRole::MonitorEngineer,
        200,
        "确认静音节拍",
    ));
    assert!(matches!(started, MuteDecision::StartedFade { .. }));
    let completed = must_ok(ctrl.advance_clock(250));
    assert_eq!(completed, 1);
    let stem = match ctrl.get_stem(&click) {
        Some(s) => s,
        None => {
            assert!(false, "节拍分轨应当存在");
            return;
        }
    };
    assert_eq!(stem.state, MuteState::Muted);
    assert!(stem.current_gain_linear <= SILENCE_GAIN_EPSILON);
    assert_eq!(stem.blocked_attempt_count, 1);
}

#[test]
fn test_double_tap_confirm_and_window_expiry() {
    let mut ctrl = build_demo_controller();
    let synth = must_stem_id("synth");

    let first = must_ok(ctrl.request_mute(
        &synth,
        MuteInteraction::SingleTap,
        TriggerSource::UiClick,
        OperatorRole::StageTech,
        1_000,
        "第一次点击",
    ));
    assert!(matches!(first, MuteDecision::PendingConfirmation { .. }));

    must_ok(ctrl.advance_clock(3_000));
    let expired_state = ctrl.get_stem(&synth).map(|s| s.state);
    assert_eq!(expired_state, Some(MuteState::Active));

    let retry_first = must_ok(ctrl.request_mute(
        &synth,
        MuteInteraction::SingleTap,
        TriggerSource::UiClick,
        OperatorRole::StageTech,
        3_100,
        "重新发起",
    ));
    assert!(matches!(
        retry_first,
        MuteDecision::PendingConfirmation { .. }
    ));

    let second = must_ok(ctrl.request_mute(
        &synth,
        MuteInteraction::SingleTap,
        TriggerSource::UiClick,
        OperatorRole::StageTech,
        3_500,
        "窗口内双击确认",
    ));
    assert!(matches!(second, MuteDecision::StartedFade { .. }));
    assert_eq!(must_ok(ctrl.advance_clock(3_600)), 1);
    assert_eq!(
        ctrl.get_stem(&synth).map(|s| s.state),
        Some(MuteState::Muted)
    );
}

#[test]
fn test_two_person_rule_requires_distinct_roles() {
    let mut ctrl = build_demo_controller();
    let vocal = must_stem_id("vocal_bg");
    must_ok(ctrl.set_stem_latch_mode(&vocal, LatchMode::TwoPersonRule, OperatorRole::FohEngineer));

    let pending = must_ok(ctrl.request_mute(
        &vocal,
        MuteInteraction::SingleTap,
        TriggerSource::UiClick,
        OperatorRole::StageTech,
        500,
        "舞台请求静音",
    ));
    let token = match pending {
        MuteDecision::PendingConfirmation { token, .. } => token,
        _ => {
            assert!(false, "双人复核首击应进入待确认");
            return;
        }
    };

    let same_role = ctrl.request_mute(
        &vocal,
        MuteInteraction::ConfirmToken { token },
        TriggerSource::UiClick,
        OperatorRole::StageTech,
        600,
        "同角色复核",
    );
    assert!(matches!(
        same_role,
        Err(SafetyLatchError::SameRoleSecondApproval(_))
    ));

    let bad_token = ctrl.request_mute(
        &vocal,
        MuteInteraction::ConfirmToken { token: token + 99 },
        TriggerSource::UiClick,
        OperatorRole::FohEngineer,
        650,
        "错误令牌",
    );
    assert!(matches!(
        bad_token,
        Err(SafetyLatchError::TokenMismatch { .. })
    ));

    let confirmed = must_ok(ctrl.request_mute(
        &vocal,
        MuteInteraction::ConfirmToken { token },
        TriggerSource::UiClick,
        OperatorRole::FohEngineer,
        700,
        "主扩复核确认",
    ));
    assert!(matches!(confirmed, MuteDecision::StartedFade { .. }));
}

#[test]
fn test_modifier_tap_and_timed_override() {
    let mut ctrl = build_demo_controller();
    let synth = must_stem_id("synth");
    must_ok(ctrl.set_stem_latch_mode(
        &synth,
        LatchMode::ModifierPlusTap,
        OperatorRole::FohEngineer,
    ));

    let denied = must_ok(ctrl.request_mute(
        &synth,
        MuteInteraction::ModifierTap {
            modifier_held: false,
        },
        TriggerSource::FootSwitch,
        OperatorRole::FohEngineer,
        100,
        "未按组合键",
    ));
    assert!(matches!(denied, MuteDecision::Blocked { .. }));

    let allowed = must_ok(ctrl.request_mute(
        &synth,
        MuteInteraction::ModifierTap {
            modifier_held: true,
        },
        TriggerSource::FootSwitch,
        OperatorRole::FohEngineer,
        200,
        "组合键确认",
    ));
    assert!(matches!(allowed, MuteDecision::StartedFade { .. }));

    let ltc = must_stem_id("ltc");
    let hard_blocked = must_ok(ctrl.request_mute(
        &ltc,
        MuteInteraction::SingleTap,
        TriggerSource::UiClick,
        OperatorRole::FohEngineer,
        300,
        "尝试静音时间码",
    ));
    assert!(matches!(hard_blocked, MuteDecision::Blocked { .. }));

    let exp = must_ok(ctrl.arm_override(&ltc, OperatorRole::MusicDirector, 400));
    assert!(exp > 400);
    let override_ok = must_ok(ctrl.request_mute(
        &ltc,
        MuteInteraction::SingleTap,
        TriggerSource::UiClick,
        OperatorRole::MusicDirector,
        500,
        "越权维护",
    ));
    assert!(matches!(override_ok, MuteDecision::StartedFade { .. }));
    must_ok(ctrl.revoke_override(&ltc, OperatorRole::MusicDirector));
}

#[test]
fn test_emergency_fade_preserves_click_and_recovers_smoothly() {
    let mut ctrl = build_demo_controller();
    must_ok(ctrl.set_show_live(true, OperatorRole::FohEngineer));
    let click = must_stem_id("click");
    let synth = must_stem_id("synth");
    let ltc = must_stem_id("ltc");

    let report = must_ok(ctrl.trigger_panic_fade(
        ScopeSelection::AllMusicStemsKeepClick,
        None,
        None,
        TriggerSource::PanicButton,
        OperatorRole::FohEngineer,
        1_000,
        "主扩啸叫紧急撤除音乐轨",
    ));
    assert!(ctrl.is_panic_active());
    assert_eq!(report.affected_stems.len(), 2);
    assert!(report.preserved_stems.contains(&click));
    assert!(report.preserved_stems.contains(&ltc));

    must_ok(ctrl.advance_clock(1_050));
    assert_eq!(
        ctrl.get_stem(&synth).map(|s| s.state),
        Some(MuteState::EmergencySilenced)
    );
    assert_eq!(
        ctrl.get_stem(&click).map(|s| s.state),
        Some(MuteState::Active)
    );

    let recovery = must_ok(ctrl.recover_from_panic(OperatorRole::FohEngineer, 2_000, None));
    assert_eq!(recovery.recovered_stems.len(), 2);
    must_ok(ctrl.advance_clock(2_100));
    assert!(!ctrl.is_panic_active());
    assert_eq!(
        ctrl.get_stem(&synth).map(|s| s.state),
        Some(MuteState::Active)
    );
    assert!(
        ctrl.get_stem(&synth)
            .map(|s| (s.current_gain_linear - 1.0).abs() < 1e-4)
            .unwrap_or(false)
    );
}

#[test]
fn test_group_linked_mute_respects_never_auto_mute_members() {
    let mut ctrl = build_demo_controller();
    let gid = must_group_id("show_bus");
    must_ok(ctrl.create_group(gid.clone(), "演出总伴奏组", true, None));
    let click = must_stem_id("click");
    let synth = must_stem_id("synth");
    must_ok(ctrl.assign_stem_to_group(&click, &gid));
    must_ok(ctrl.assign_stem_to_group(&synth, &gid));
    must_ok(ctrl.set_stem_latch_mode(&synth, LatchMode::Unlocked, OperatorRole::FohEngineer));

    let report = must_ok(ctrl.request_group_mute(
        &gid,
        MuteInteraction::SingleTap,
        TriggerSource::OscCommand,
        OperatorRole::FohEngineer,
        100,
        "分组静音",
    ));
    assert!(report.faded_stems.contains(&synth));
    assert_eq!(report.blocked_stems.len(), 1);
    assert_eq!(report.blocked_stems[0].0, click);
}

#[test]
fn test_fade_curves_plan_and_buffer_zero_crossing_snap() {
    let curves = [
        FadeCurve::Linear,
        FadeCurve::EqualPowerSine,
        FadeCurve::Exponential,
        FadeCurve::SCurveSmoothstep,
        FadeCurve::CosineRaised,
    ];
    for curve in curves {
        assert!((evaluate_fade_progress(curve, 0.0) - 0.0).abs() < 1e-9);
        assert!((evaluate_fade_progress(curve, 1.0) - 1.0).abs() < 1e-9);
        let mid = evaluate_fade_progress(curve, 0.5);
        assert!(mid > 0.0 && mid < 1.0);
    }

    let spec = must_ok(FadeSpec::new(FadeCurve::EqualPowerSine, 30, 10, true, 0.01));
    let plan = must_ok(build_fade_plan(
        &spec,
        FadeDirection::FadeOut,
        1.0,
        0.0,
        48_000,
    ));
    assert_eq!(plan.total_samples, 1_440);
    assert_eq!(plan.grade, ClickFreeGrade::StudioClean);

    let mut buffer: Vec<f64> = (0..128)
        .map(|i| ((i as f64) * std::f64::consts::PI / 16.0).sin() * 0.8)
        .collect();
    let outcome = apply_fade_to_buffer(&mut buffer, 1.0, 0.0, FadeCurve::CosineRaised, true);
    assert_eq!(outcome.processed_samples, 128);
    assert!(outcome.zero_crossings_seen > 0);
    assert!(outcome.snapped_sample_index.is_some());
    assert!(buffer[127].abs() <= SILENCE_GAIN_EPSILON);
    assert!(linear_to_db(db_to_linear(-6.0)) + 6.0 < 0.05);
}

#[test]
fn test_unmute_fade_in_and_automation_protection() {
    let mut ctrl = build_demo_controller();
    let synth = must_stem_id("synth");
    let click = must_stem_id("click");

    let auto_block = must_ok(ctrl.request_mute(
        &click,
        MuteInteraction::SingleTap,
        TriggerSource::AutomationLane,
        OperatorRole::AutomatedShowControl,
        50,
        "自动化尝试",
    ));
    assert!(matches!(auto_block, MuteDecision::Blocked { .. }));

    must_ok(ctrl.set_stem_latch_mode(&synth, LatchMode::Unlocked, OperatorRole::FohEngineer));
    must_ok(ctrl.request_mute(
        &synth,
        MuteInteraction::SingleTap,
        TriggerSource::UiClick,
        OperatorRole::StageTech,
        100,
        "静音合成器",
    ));
    must_ok(ctrl.advance_clock(200));
    assert_eq!(
        ctrl.get_stem(&synth).map(|s| s.state),
        Some(MuteState::Muted)
    );

    let fade_in_plan =
        must_ok(ctrl.request_unmute(&synth, TriggerSource::UiClick, OperatorRole::StageTech, 300));
    assert_eq!(fade_in_plan.direction, FadeDirection::FadeIn);
    must_ok(ctrl.advance_clock(400));
    assert_eq!(
        ctrl.get_stem(&synth).map(|s| s.state),
        Some(MuteState::Active)
    );
}

#[test]
fn test_manifest_roundtrip_checksum_and_tamper_detection() {
    let ctrl = build_demo_controller();
    let manifest = ctrl.export_manifest_text();
    let summary = must_ok(BackingTrackSafetyLatchController::verify_manifest_text(
        &manifest,
    ));
    assert_eq!(summary.sample_rate_hz, 48_000);
    assert_eq!(summary.stem_count, 4);
    assert_eq!(summary.group_count, 0);

    let tampered = manifest.replace("主节拍器", "被篡改轨");
    let err = BackingTrackSafetyLatchController::verify_manifest_text(&tampered);
    assert!(matches!(
        err,
        Err(SafetyLatchError::ChecksumMismatch { .. })
    ));

    let summary_zh = ctrl.format_status_summary_zh();
    assert!(summary_zh.contains("伴奏安全锁状态"));
    assert!(ctrl.check_invariants().is_empty());
}

#[test]
fn test_chinese_error_messages_and_clock_regression_guard() {
    let mut ctrl = build_demo_controller();
    let err = ctrl.advance_clock(100);
    assert!(err.is_ok());
    let regressed = ctrl.advance_clock(50);
    match regressed {
        Err(e) => assert!(e.to_string().contains("演出时钟不允许倒退")),
        Ok(_) => assert!(false, "时钟倒退应当报错"),
    }

    let empty = StemId::new("   ");
    match empty {
        Err(e) => assert!(e.to_string().contains("不能为空")),
        Ok(_) => assert!(false, "空标识应当报错"),
    }

    let missing = ctrl.request_mute(
        &must_stem_id("unknown"),
        MuteInteraction::SingleTap,
        TriggerSource::UiClick,
        OperatorRole::FohEngineer,
        150,
        "不存在的分轨",
    );
    match missing {
        Err(e) => assert!(e.to_string().contains("未找到指定的伴奏分轨")),
        Ok(_) => assert!(false, "未知分轨应当报错"),
    }
}
