use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use crate::ifb_tally_cue_policy_model::{
    IFB_TALLY_SCHEMA_KEY, IFB_TALLY_SCHEMA_VERSION, IfbAlertSeverity, IfbChannelConfig,
    IfbInterruptSource, IfbPolicyError, IfbTallyPolicyPlan, InterlockPolicyKind,
    InterruptPriority, MAX_IFB_CHANNELS, StudioTallyState, arbitrate_ifb_channels,
    compute_ifb_checksum, deserialize_ifb_policy, evaluate_ifb_tally_alerts,
    export_ifb_routing_csv, register_ifb_channel, serialize_ifb_policy, update_studio_tally,
};

fn build_source(
    source_id: &str,
    label: &str,
    priority: InterruptPriority,
    talk_pressed: bool,
    duck_depth_db_x10: i16,
) -> IfbInterruptSource {
    IfbInterruptSource {
        source_id: source_id.to_string(),
        label: label.to_string(),
        priority,
        talk_pressed,
        duck_depth_db_x10,
    }
}

fn build_base_plan() -> IfbTallyPolicyPlan {
    let mut sources = BTreeMap::new();
    sources.insert(
        "src_ap".to_string(),
        build_source(
            "src_ap",
            "助理制作",
            InterruptPriority::AssistantProducer,
            false,
            -90,
        ),
    );
    sources.insert(
        "src_fm".to_string(),
        build_source(
            "src_fm",
            "舞台监督",
            InterruptPriority::FloorManager,
            false,
            -120,
        ),
    );
    sources.insert(
        "src_dir".to_string(),
        build_source(
            "src_dir",
            "总导演",
            InterruptPriority::MainDirector,
            false,
            -180,
        ),
    );
    sources.insert(
        "src_emg".to_string(),
        build_source(
            "src_emg",
            "紧急总控",
            InterruptPriority::EmergencyOverride,
            false,
            -240,
        ),
    );

    let mut plan = IfbTallyPolicyPlan {
        schema_version: IFB_TALLY_SCHEMA_VERSION,
        show_name: "晚间直播特别节目".to_string(),
        sources,
        channels: BTreeMap::new(),
        checksum_fnv1a_64: 0,
    };
    plan.checksum_fnv1a_64 = compute_ifb_checksum(&plan);
    plan
}

fn all_interrupters() -> BTreeSet<String> {
    ["src_ap", "src_fm", "src_dir", "src_emg"]
        .into_iter()
        .map(str::to_string)
        .collect()
}

fn sample_channel(
    channel_id: &str,
    talent_name: &str,
    studio_room: &str,
    active_tally: StudioTallyState,
    interlock_policy: InterlockPolicyKind,
    mic_live: bool,
) -> IfbChannelConfig {
    IfbChannelConfig {
        channel_id: channel_id.to_string(),
        talent_name: talent_name.to_string(),
        studio_room: studio_room.to_string(),
        program_source_id: "pgm_main".to_string(),
        default_duck_db_x10: -120,
        allowed_interrupters: all_interrupters(),
        active_tally,
        interlock_policy,
        mic_live,
    }
}

#[test]
fn ifb_priority_arbitration_and_on_air_interlock() {
    let mut plan = build_base_plan();
    let register_res = register_ifb_channel(
        &mut plan,
        sample_channel(
            "ifb_host_a",
            "主持人甲",
            "一号演播室",
            StudioTallyState::OffAir,
            InterlockPolicyKind::BlockNonEmergencyOnAir,
            false,
        ),
    );
    assert!(register_res.is_ok());

    let levels = [
        ("src_ap", InterruptPriority::AssistantProducer, -90),
        ("src_fm", InterruptPriority::FloorManager, -120),
        ("src_dir", InterruptPriority::MainDirector, -180),
        ("src_emg", InterruptPriority::EmergencyOverride, -240),
    ];

    for (id, expected_priority, expected_duck) in levels {
        if let Some(src) = plan.sources.get_mut(id) {
            src.talk_pressed = true;
        }
        let decisions = match arbitrate_ifb_channels(&plan) {
            Ok(d) => d,
            Err(err) => {
                assert!(false, "意外错误：{err}");
                return;
            }
        };
        if let Some(decision) = decisions.get("ifb_host_a") {
            assert_eq!(decision.winning_source_id.as_deref(), Some(id));
            assert_eq!(decision.winning_priority, expected_priority);
            assert_eq!(decision.program_duck_db_x10, expected_duck);
            assert!(!decision.speaker_muted_by_tally);
            assert!(!decision.blocked_by_on_air_interlock);
        } else {
            assert!(false, "缺少频道仲裁结果");
        }
    }

    if let Some(src) = plan.sources.get_mut("src_emg") {
        src.talk_pressed = false;
    }
    let tally_res = update_studio_tally(&mut plan, "ifb_host_a", StudioTallyState::OnAirRed, true);
    assert!(tally_res.is_ok());

    let blocked_decisions = match arbitrate_ifb_channels(&plan) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            return;
        }
    };
    if let Some(decision) = blocked_decisions.get("ifb_host_a") {
        assert_eq!(decision.winning_source_id, None);
        assert_eq!(
            decision.winning_priority,
            InterruptPriority::BackgroundProgram
        );
        assert!(decision.speaker_muted_by_tally);
        assert!(decision.blocked_by_on_air_interlock);
    } else {
        assert!(false, "缺少红灯拦截仲裁结果");
    }

    if let Some(src) = plan.sources.get_mut("src_emg") {
        src.talk_pressed = true;
    }
    let emergency_decisions = match arbitrate_ifb_channels(&plan) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            return;
        }
    };
    if let Some(decision) = emergency_decisions.get("ifb_host_a") {
        assert_eq!(decision.winning_source_id.as_deref(), Some("src_emg"));
        assert_eq!(
            decision.winning_priority,
            InterruptPriority::EmergencyOverride
        );
        assert_eq!(decision.program_duck_db_x10, -240);
        assert!(decision.speaker_muted_by_tally);
        assert!(!decision.blocked_by_on_air_interlock);
    } else {
        assert!(false, "缺少紧急覆盖仲裁结果");
    }
}

#[test]
fn ifb_alert_evaluation_and_csv_deterministic_order() {
    let mut plan = build_base_plan();
    if let Some(src) = plan.sources.get_mut("src_dir") {
        src.talk_pressed = true;
    }
    if let Some(src) = plan.sources.get_mut("src_fm") {
        src.talk_pressed = true;
    }

    assert!(
        register_ifb_channel(
            &mut plan,
            sample_channel(
                "ch_02",
                "嘉宾乙",
                "二号演播室",
                StudioTallyState::OnAirRed,
                InterlockPolicyKind::AllowAll,
                true,
            ),
        )
        .is_ok()
    );
    assert!(
        register_ifb_channel(
            &mut plan,
            sample_channel(
                "ch_01",
                "主持人甲",
                "一号演播室",
                StudioTallyState::OnAirRed,
                InterlockPolicyKind::BlockNonEmergencyOnAir,
                true,
            ),
        )
        .is_ok()
    );

    let alerts = evaluate_ifb_tally_alerts(&plan);
    assert!(
        alerts
            .iter()
            .any(|a| a.channel_id == "ch_02" && a.severity == IfbAlertSeverity::Critical)
    );
    assert!(alerts.iter().any(|a| a.channel_id == "ch_01"
        && a.severity == IfbAlertSeverity::Warning
        && a.summary_zh.contains("拦截")));
    assert!(
        alerts
            .iter()
            .any(|a| a.summary_zh.contains("优先级自动仲裁"))
    );

    let csv_first = export_ifb_routing_csv(&plan);
    let csv_second = export_ifb_routing_csv(&plan);
    assert_eq!(csv_first, csv_second);
    let lines: Vec<&str> = csv_first.lines().collect();
    assert_eq!(lines.len(), 3);
    assert!(lines[1].starts_with("ch_01,"));
    assert!(lines[2].starts_with("ch_02,"));
}

#[test]
fn ifb_policy_checksum_roundtrip() {
    let mut plan = build_base_plan();
    assert_eq!(IFB_TALLY_SCHEMA_KEY, "ifb_tally_cue_policy_model_v1");
    assert!(
        register_ifb_channel(
            &mut plan,
            sample_channel(
                "ch_roundtrip",
                "主持人",
                "主演播室",
                StudioTallyState::PreviewGreen,
                InterlockPolicyKind::MuteSpeakerOnAir,
                false,
            ),
        )
        .is_ok()
    );

    let encoded = match serialize_ifb_policy(&plan) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "序列化失败：{err}");
            return;
        }
    };
    let decoded = match deserialize_ifb_policy(&encoded) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "反序列化失败：{err}");
            return;
        }
    };
    assert_eq!(decoded, plan);

    let tampered = encoded.replace("主演播室", "副演播室");
    let tamper_err = deserialize_ifb_policy(&tampered);
    assert!(matches!(
        tamper_err,
        Err(IfbPolicyError::ChecksumMismatch { .. })
    ));

    let broken_err = deserialize_ifb_policy("{invalid_json");
    assert!(matches!(
        broken_err,
        Err(IfbPolicyError::DeserializeFailed { .. })
    ));
}

#[test]
fn ifb_channel_limits_and_error_variants() {
    let mut plan = build_base_plan();
    for idx in 0..MAX_IFB_CHANNELS {
        let id = format!("ch_{idx:02}");
        let res = register_ifb_channel(
            &mut plan,
            sample_channel(
                &id,
                "演播人员",
                "测试厅",
                StudioTallyState::OffAir,
                InterlockPolicyKind::MuteSpeakerOnAir,
                false,
            ),
        );
        assert!(res.is_ok());
    }

    let dup_err = register_ifb_channel(
        &mut plan,
        sample_channel(
            "ch_00",
            "演播人员",
            "测试厅",
            StudioTallyState::OffAir,
            InterlockPolicyKind::MuteSpeakerOnAir,
            false,
        ),
    );
    assert!(matches!(
        dup_err,
        Err(IfbPolicyError::DuplicateChannel { .. })
    ));

    let limit_err = register_ifb_channel(
        &mut plan,
        sample_channel(
            "ch_overflow",
            "演播人员",
            "测试厅",
            StudioTallyState::OffAir,
            InterlockPolicyKind::MuteSpeakerOnAir,
            false,
        ),
    );
    assert!(matches!(
        limit_err,
        Err(IfbPolicyError::ChannelLimitExceeded {
            limit: MAX_IFB_CHANNELS
        })
    ));

    let unknown_ch_err =
        update_studio_tally(&mut plan, "ch_missing", StudioTallyState::OnAirRed, true);
    assert!(matches!(
        unknown_ch_err,
        Err(IfbPolicyError::UnknownChannel { .. })
    ));

    let mut fresh = build_base_plan();
    let mut bad_duck = sample_channel(
        "ch_duck",
        "演播人员",
        "测试厅",
        StudioTallyState::OffAir,
        InterlockPolicyKind::MuteSpeakerOnAir,
        false,
    );
    bad_duck.default_duck_db_x10 = 10;
    assert!(matches!(
        register_ifb_channel(&mut fresh, bad_duck),
        Err(IfbPolicyError::InvalidDuckDepth { duck_db_x10: 10 })
    ));

    let mut unknown_src_ch = sample_channel(
        "ch_src",
        "演播人员",
        "测试厅",
        StudioTallyState::OffAir,
        InterlockPolicyKind::MuteSpeakerOnAir,
        false,
    );
    unknown_src_ch
        .allowed_interrupters
        .insert("src_missing".to_string());
    assert!(matches!(
        register_ifb_channel(&mut fresh, unknown_src_ch),
        Err(IfbPolicyError::UnknownSource { .. })
    ));
}

#[test]
fn source_hygiene_guard() {
    let module_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("ifb_tally_cue_policy_model");
    let slash_slash = format!("{}{}", '/', '/');
    let slash_star = format!("{}{}", '/', '*');
    let star_slash = format!("{}{}", '*', '/');
    let unwrap_tok = format!("{}{}", "un", "wrap(");
    let expect_tok = format!("{}{}", "ex", "pect(");
    let panic_tok = format!("{}{}", "pa", "nic!(");
    let todo_tok = format!("{}{}", "to", "do!(");
    let unimpl_tok = format!("{}{}", "unimp", "lemented!(");
    let unsafe_tok = format!("{}{}", "un", "safe ");
    let extern_tok = format!("{}{}", "ex", "tern ");
    let hashmap_tok = format!("{}{}", "Hash", "Map");
    let hashset_tok = format!("{}{}", "Hash", "Set");
    let forbidden_tokens = [
        (unsafe_tok.as_str(), "forbidden_unsafe"),
        (extern_tok.as_str(), "forbidden_extern"),
        (hashmap_tok.as_str(), "forbidden_hash_map"),
        (hashset_tok.as_str(), "forbidden_hash_set"),
        (unwrap_tok.as_str(), "forbidden_unwrap"),
        (expect_tok.as_str(), "forbidden_expect"),
        (panic_tok.as_str(), "forbidden_panic"),
        (todo_tok.as_str(), "forbidden_todo"),
        (unimpl_tok.as_str(), "forbidden_unimpl"),
    ];
    let entries = match fs::read_dir(&module_dir) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "读取模块目录失败：{err}");
            return;
        }
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        let content = match fs::read_to_string(&path) {
            Ok(c) => c,
            Err(err) => {
                assert!(false, "读取源码失败：{err}");
                return;
            }
        };
        assert!(!content.contains(&slash_slash), "检测到单行注释：{path:?}");
        assert!(!content.contains(&slash_star), "检测到块注释起始：{path:?}");
        assert!(!content.contains(&star_slash), "检测到块注释结束：{path:?}");
        for (needle, label) in forbidden_tokens {
            assert!(
                !content.contains(needle),
                "检测到禁用标识 {label}：{path:?}"
            );
        }
    }
}
