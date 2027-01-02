use super::{
    ChannelScope, ChokeCurve, ChokeDirection, ChokeFadeSpec, ChokeGroupConfig, ChokeGroupId,
    ChokeGroupRule, ChokeReason, ChokeSpecError, HiHatArticulation, HiHatPedalPolicy,
    PedalControlEvent, PercussionNoteEvent, SameTickPriority, acoustic_room_hihat_config,
    audit_plan, classify_hihat_pedal, evaluate_fade_gain, gm_closed_hihat_note,
    gm_mute_triangle_note, gm_open_hihat_note, gm_open_triangle_note, gm_pedal_hihat_note,
    gm_standard_drum_kit_config, minimal_hihat_only_config, resolve_choke_plan,
    tight_electronic_hihat_config, validate_config, verify_plan_fingerprint,
};
use std::collections::BTreeSet;

fn make_note(
    event_id: u64,
    channel: u8,
    note: u8,
    velocity: u8,
    start_tick: u64,
    duration_ticks: u64,
) -> PercussionNoteEvent {
    PercussionNoteEvent {
        event_id,
        channel,
        note,
        velocity,
        start_tick,
        duration_ticks,
        articulation: None,
        bypass_choke: false,
    }
}

#[test]
fn presets_pass_validation() {
    assert_eq!(validate_config(&gm_standard_drum_kit_config()), Ok(()));
    assert_eq!(validate_config(&tight_electronic_hihat_config()), Ok(()));
    assert_eq!(validate_config(&acoustic_room_hihat_config()), Ok(()));
    assert_eq!(validate_config(&minimal_hihat_only_config()), Ok(()));
}

#[test]
fn closed_hihat_chokes_open_hihat_and_records_audit() {
    let config = tight_electronic_hihat_config();
    let notes = vec![
        make_note(1, 9, gm_open_hihat_note(), 100, 0, 960),
        make_note(2, 9, gm_closed_hihat_note(), 110, 480, 240),
    ];
    let plan = resolve_choke_plan(&config, &notes, &[]);
    assert!(plan.is_ok());
    let plan = match plan {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert_eq!(plan.summary.total_notes, 2);
    assert_eq!(plan.summary.choked_notes, 1);
    assert_eq!(plan.summary.total_trimmed_ticks, 480);
    assert_eq!(plan.notes[0].effective_end_tick, 480);
    assert!(plan.notes[0].choked);
    assert_eq!(
        plan.notes[0].choke_reason,
        Some(ChokeReason::GroupChoke {
            group_id: ChokeGroupId(1),
            choker_event_id: 2,
            choker_note: gm_closed_hihat_note(),
        })
    );
    assert!(verify_plan_fingerprint(&plan));
    assert!(audit_plan(&plan).is_empty());
}

#[test]
fn open_hihat_does_not_choke_closed_hihat_in_master_target_mode() {
    let config = gm_standard_drum_kit_config();
    let notes = vec![
        make_note(1, 9, gm_closed_hihat_note(), 90, 0, 480),
        make_note(2, 9, gm_open_hihat_note(), 115, 240, 480),
    ];
    let plan = resolve_choke_plan(&config, &notes, &[]);
    assert!(plan.is_ok());
    if let Ok(plan) = plan {
        assert_eq!(plan.summary.choked_notes, 0);
        assert_eq!(plan.notes[0].effective_end_tick, 480);
    }
}

#[test]
fn mutual_triangle_group_chokes_both_directions() {
    let config = gm_standard_drum_kit_config();
    let notes = vec![
        make_note(1, 9, gm_open_triangle_note(), 100, 0, 1000),
        make_note(2, 9, gm_mute_triangle_note(), 95, 300, 500),
        make_note(3, 9, gm_open_triangle_note(), 100, 600, 400),
    ];
    let plan = resolve_choke_plan(&config, &notes, &[]);
    assert!(plan.is_ok());
    if let Ok(plan) = plan {
        assert_eq!(plan.summary.choked_notes, 2);
        assert_eq!(plan.notes[0].effective_end_tick, 300);
        assert_eq!(plan.notes[1].effective_end_tick, 600);
        assert_eq!(plan.notes[2].effective_end_tick, 1000);
    }
}

#[test]
fn same_tick_choker_suppresses_open_hihat() {
    let config = gm_standard_drum_kit_config();
    let notes = vec![
        make_note(10, 9, gm_open_hihat_note(), 120, 480, 960),
        make_note(11, 9, gm_pedal_hihat_note(), 80, 480, 240),
    ];
    let plan = resolve_choke_plan(&config, &notes, &[]);
    assert!(plan.is_ok());
    if let Ok(plan) = plan {
        assert_eq!(plan.summary.suppressed_notes, 1);
        let open_note = plan.notes.iter().find(|n| n.event_id == 10);
        assert!(open_note.is_some());
        if let Some(n) = open_note {
            assert!(n.suppressed);
            assert_eq!(n.effective_end_tick, 480);
        }
        assert!(audit_plan(&plan).is_empty());
    }
}

#[test]
fn pedal_cc4_close_chokes_ringing_open_hihat() {
    let config = acoustic_room_hihat_config();
    let notes = vec![make_note(1, 9, gm_open_hihat_note(), 105, 0, 1920)];
    let pedal = vec![
        PedalControlEvent {
            event_id: 100,
            channel: 9,
            cc_number: 4,
            value: 10,
            tick: 120,
        },
        PedalControlEvent {
            event_id: 101,
            channel: 9,
            cc_number: 4,
            value: 112,
            tick: 600,
        },
    ];
    let plan = resolve_choke_plan(&config, &notes, &pedal);
    assert!(plan.is_ok());
    if let Ok(plan) = plan {
        assert_eq!(plan.summary.pedal_chokes, 1);
        assert_eq!(plan.notes[0].effective_end_tick, 600);
        assert_eq!(plan.notes[0].fade_start_tick, 552);
        assert_eq!(
            plan.notes[0].choke_reason,
            Some(ChokeReason::PedalClose {
                cc_event_id: 101,
                cc_value: 112,
            })
        );
    }
}

#[test]
fn per_channel_vs_global_scope_isolation() {
    let notes = vec![
        make_note(1, 9, gm_open_hihat_note(), 100, 0, 960),
        make_note(2, 10, gm_closed_hihat_note(), 100, 480, 240),
    ];
    let per_ch = tight_electronic_hihat_config();
    if let Ok(plan) = resolve_choke_plan(&per_ch, &notes, &[]) {
        assert_eq!(plan.summary.choked_notes, 0);
    } else {
        assert!(false, "分通道校验应通过");
    }
    let global = minimal_hihat_only_config();
    if let Ok(plan) = resolve_choke_plan(&global, &notes, &[]) {
        assert_eq!(plan.summary.choked_notes, 1);
        assert_eq!(plan.notes[0].effective_end_tick, 480);
    } else {
        assert!(false, "全局校验应通过");
    }
}

#[test]
fn self_retrigger_and_bypass_flag_behavior() {
    let config = tight_electronic_hihat_config();
    let mut bypassed = make_note(1, 9, gm_open_hihat_note(), 100, 0, 960);
    bypassed.bypass_choke = true;
    let notes = vec![
        bypassed,
        make_note(2, 9, gm_closed_hihat_note(), 100, 120, 480),
        make_note(3, 9, gm_closed_hihat_note(), 100, 300, 480),
    ];
    if let Ok(plan) = resolve_choke_plan(&config, &notes, &[]) {
        assert_eq!(plan.notes[0].effective_end_tick, 960);
        assert!(!plan.notes[0].choked);
        assert_eq!(plan.notes[1].effective_end_tick, 300);
        assert_eq!(plan.summary.self_retriggers, 1);
    } else {
        assert!(false, "自重触发测试失败");
    }
}

#[test]
fn pedal_classification_and_fade_curves() {
    let policy = HiHatPedalPolicy::standard();
    assert_eq!(classify_hihat_pedal(&policy, 0), HiHatArticulation::Open);
    assert_eq!(
        classify_hihat_pedal(&policy, 60),
        HiHatArticulation::HalfOpen
    );
    assert_eq!(
        classify_hihat_pedal(&policy, 127),
        HiHatArticulation::Closed
    );

    assert_eq!(evaluate_fade_gain(ChokeCurve::LinearFade, 0, 100), Ok(1.0));
    assert_eq!(evaluate_fade_gain(ChokeCurve::LinearFade, 50, 100), Ok(0.5));
    assert_eq!(
        evaluate_fade_gain(ChokeCurve::LinearFade, 100, 100),
        Ok(0.0)
    );
    assert_eq!(
        evaluate_fade_gain(ChokeCurve::RaisedCosineFade, 50, 100),
        Ok(0.5)
    );
    assert_eq!(
        evaluate_fade_gain(ChokeCurve::ExponentialFade, 100, 0),
        Err(ChokeSpecError::ZeroDivisionProgress)
    );
}

#[test]
fn validation_errors_return_simplified_chinese_messages() {
    let bad_group = ChokeGroupId::new(0);
    assert_eq!(bad_group, Err(ChokeSpecError::InvalidGroupId { id: 0 }));
    if let Err(err) = bad_group {
        assert!(err.message_zh().contains("互斥组编号无效"));
    }

    let mut cfg: ChokeGroupConfig = gm_standard_drum_kit_config();
    cfg.ppq = 10;
    let res = validate_config(&cfg);
    assert!(matches!(res, Err(ChokeSpecError::InvalidPpq { ppq: 10 })));
    if let Err(err) = res {
        assert!(err.message_zh().contains("刻度数无效"));
    }

    let mut bad_rule = ChokeGroupRule {
        group_id: ChokeGroupId(9),
        name: String::from("非法硬截断"),
        direction: ChokeDirection::Mutual,
        members: BTreeSet::new(),
        masters: BTreeSet::new(),
        targets: BTreeSet::new(),
        fade: ChokeFadeSpec {
            curve: ChokeCurve::HardCut,
            fade_ticks: 10,
            min_survive_ticks: 1,
            min_gap_ticks: 0,
        },
        same_tick_priority: SameTickPriority::ChokerWins,
        retrigger_self: false,
        respect_pedal_cc4: false,
        velocity_threshold: 1,
        enabled: true,
    };
    bad_rule.members.insert(42);
    let mut cfg2 = ChokeGroupConfig {
        ppq: 960,
        channel_scope: ChannelScope::PerChannel,
        rules: std::collections::BTreeMap::new(),
        pedal_policy: HiHatPedalPolicy::standard(),
    };
    cfg2.rules.insert(ChokeGroupId(9), bad_rule);
    let res2 = validate_config(&cfg2);
    assert!(matches!(
        res2,
        Err(ChokeSpecError::InvalidFadeSpec {
            group_id: ChokeGroupId(9)
        })
    ));
}

#[test]
fn fingerprint_tamper_is_detected_by_audit() {
    let config = gm_standard_drum_kit_config();
    let notes = vec![
        make_note(1, 9, gm_open_hihat_note(), 100, 0, 960),
        make_note(2, 9, gm_closed_hihat_note(), 100, 240, 240),
    ];
    if let Ok(mut plan) = resolve_choke_plan(&config, &notes, &[]) {
        assert!(verify_plan_fingerprint(&plan));
        plan.fingerprint ^= 1;
        assert!(!verify_plan_fingerprint(&plan));
        let warnings = audit_plan(&plan);
        assert!(!warnings.is_empty());
        assert!(warnings[0].contains("指纹校验失败"));
    } else {
        assert!(false, "计划生成应成功");
    }
}
