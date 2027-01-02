use super::{
    GatePhase, GateWindowRequest, PunchRollConfig, PunchRollError, RollStackMode, TimeSignature,
    classify_playhead_phase, collect_armed_track_ids, compute_count_in_samples,
    validate_and_plan_punch_roll, validate_track_gate_windows,
};

fn base_config() -> PunchRollConfig {
    PunchRollConfig {
        enabled: true,
        punch_in_samples: 480_000,
        punch_out_samples: 960_000,
        pre_roll_samples: 96_000,
        post_roll_samples: 48_000,
        count_in_bars: 2,
        tempo_bpm_millies: 120_000,
        sample_rate_hz: 48_000,
        time_signature: TimeSignature {
            numerator: 4,
            denominator: 4,
        },
        stack_mode: RollStackMode::Additive,
        timeline_end_samples: None,
    }
}

#[test]
fn count_in_samples_exact_for_four_four_at_120_bpm() {
    let result = compute_count_in_samples(
        2,
        120_000,
        48_000,
        TimeSignature {
            numerator: 4,
            denominator: 4,
        },
    );
    assert_eq!(result, Ok(192_000));
}

#[test]
fn count_in_samples_exact_for_three_eight_time_signature() {
    let result = compute_count_in_samples(
        2,
        120_000,
        48_000,
        TimeSignature {
            numerator: 3,
            denominator: 8,
        },
    );
    assert_eq!(result, Ok(72_000));
}

#[test]
fn additive_stack_mode_computes_full_window_without_clamping() {
    let cfg = base_config();
    let plan = match validate_and_plan_punch_roll(&cfg) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外失败：{err}");
            return;
        }
    };
    assert_eq!(plan.count_in_samples, 192_000);
    assert_eq!(plan.raw_lead_in_samples, 288_000);
    assert_eq!(plan.effective_lead_in_samples, 288_000);
    assert_eq!(plan.raw_transport_start_signed, 192_000);
    assert_eq!(plan.transport_start_samples, 192_000);
    assert_eq!(plan.pre_roll_clamped_samples, 0);
    assert_eq!(plan.pre_roll_start_samples, 192_000);
    assert_eq!(plan.count_in_start_samples, 288_000);
    assert_eq!(plan.post_roll_end_samples, 1_008_000);
    assert_eq!(plan.post_roll_clamped_samples, 0);
    assert_eq!(plan.total_transport_samples, 816_000);
}

#[test]
fn max_stack_mode_uses_longer_lead_in_window() {
    let mut cfg = base_config();
    cfg.stack_mode = RollStackMode::MaxOfPreRollAndCountIn;
    let plan = match validate_and_plan_punch_roll(&cfg) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外失败：{err}");
            return;
        }
    };
    assert_eq!(plan.raw_lead_in_samples, 192_000);
    assert_eq!(plan.transport_start_samples, 288_000);
    assert_eq!(plan.pre_roll_start_samples, 384_000);
    assert_eq!(plan.count_in_start_samples, 288_000);
}

#[test]
fn zero_point_underflow_is_clamped_and_recorded() {
    let mut cfg = base_config();
    cfg.punch_in_samples = 100_000;
    cfg.punch_out_samples = 300_000;
    let plan = match validate_and_plan_punch_roll(&cfg) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外失败：{err}");
            return;
        }
    };
    assert_eq!(plan.raw_lead_in_samples, 288_000);
    assert_eq!(plan.raw_transport_start_signed, -188_000);
    assert_eq!(plan.transport_start_samples, 0);
    assert_eq!(plan.pre_roll_clamped_samples, 188_000);
    assert_eq!(plan.effective_lead_in_samples, 100_000);
    assert_eq!(plan.pre_roll_start_samples, 0);
    assert_eq!(plan.count_in_start_samples, 0);
    assert_eq!(classify_playhead_phase(&plan, 0), GatePhase::CountIn);
}

#[test]
fn post_roll_clamps_to_timeline_end_while_valid_punch_out_passes() {
    let mut cfg = base_config();
    cfg.timeline_end_samples = Some(980_000);
    let plan = match validate_and_plan_punch_roll(&cfg) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外失败：{err}");
            return;
        }
    };
    assert_eq!(plan.post_roll_end_samples, 980_000);
    assert_eq!(plan.post_roll_clamped_samples, 28_000);
}

#[test]
fn invalid_punch_order_and_zero_length_return_chinese_errors() {
    let mut reversed = base_config();
    reversed.punch_in_samples = 600_000;
    reversed.punch_out_samples = 500_000;
    match validate_and_plan_punch_roll(&reversed) {
        Err(err @ PunchRollError::InvalidPunchOrder { .. }) => {
            assert!(err.to_string().contains("切入切出点顺序非法"));
        }
        other => assert!(false, "应返回顺序错误，实际为：{other:?}"),
    }

    let mut zero_len = base_config();
    zero_len.punch_in_samples = 500_000;
    zero_len.punch_out_samples = 500_000;
    match validate_and_plan_punch_roll(&zero_len) {
        Err(err @ PunchRollError::ZeroLengthPunch { .. }) => {
            assert!(err.to_string().contains("长度为零"));
        }
        other => assert!(false, "应返回零长度错误，实际为：{other:?}"),
    }
}

#[test]
fn invalid_time_signature_and_disabled_state_return_chinese_errors() {
    let mut disabled = base_config();
    disabled.enabled = false;
    match validate_and_plan_punch_roll(&disabled) {
        Err(err @ PunchRollError::Disabled) => {
            assert!(err.to_string().contains("未启用"));
        }
        other => assert!(false, "应返回未启用错误，实际为：{other:?}"),
    }

    let mut bad_sig = base_config();
    bad_sig.time_signature = TimeSignature {
        numerator: 4,
        denominator: 3,
    };
    match validate_and_plan_punch_roll(&bad_sig) {
        Err(err @ PunchRollError::InvalidTimeSignature { .. }) => {
            assert!(err.to_string().contains("拍号无效"));
        }
        other => assert!(false, "应返回拍号无效错误，实际为：{other:?}"),
    }
}

#[test]
fn phase_classification_covers_all_five_gate_phases() {
    let cfg = base_config();
    let plan = match validate_and_plan_punch_roll(&cfg) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外失败：{err}");
            return;
        }
    };
    assert_eq!(classify_playhead_phase(&plan, 100_000), GatePhase::Outside);
    assert_eq!(classify_playhead_phase(&plan, 192_000), GatePhase::PreRoll);
    assert_eq!(classify_playhead_phase(&plan, 288_000), GatePhase::CountIn);
    assert_eq!(
        classify_playhead_phase(&plan, 480_000),
        GatePhase::PunchRecord
    );
    assert_eq!(classify_playhead_phase(&plan, 960_000), GatePhase::PostRoll);
    assert_eq!(
        classify_playhead_phase(&plan, 1_008_000),
        GatePhase::Outside
    );
}

#[test]
fn track_gate_window_validation_accepts_valid_and_rejects_violations() {
    let cfg = base_config();
    let plan = match validate_and_plan_punch_roll(&cfg) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外失败：{err}");
            return;
        }
    };
    let valid_requests = vec![
        GateWindowRequest {
            track_id: "vocal-a".to_string(),
            armed: true,
            gate_open_samples: 480_000,
            gate_close_samples: 720_000,
        },
        GateWindowRequest {
            track_id: "guitar-b".to_string(),
            armed: true,
            gate_open_samples: 500_000,
            gate_close_samples: 960_000,
        },
    ];
    let armed = match collect_armed_track_ids(&valid_requests) {
        Ok(set) => set,
        Err(err) => {
            assert!(false, "意外失败：{err}");
            return;
        }
    };
    assert_eq!(armed.len(), 2);

    let verdicts = match validate_track_gate_windows(&plan, &valid_requests) {
        Ok(map) => map,
        Err(err) => {
            assert!(false, "意外失败：{err}");
            return;
        }
    };
    assert_eq!(verdicts.len(), 2);
    assert!(
        verdicts
            .get("vocal-a")
            .is_some_and(|v| v.active_during_punch && v.phase_at_open == GatePhase::PunchRecord)
    );

    let outside = vec![GateWindowRequest {
        track_id: "bass".to_string(),
        armed: true,
        gate_open_samples: 470_000,
        gate_close_samples: 700_000,
    }];
    match validate_track_gate_windows(&plan, &outside) {
        Err(err @ PunchRollError::GateOutsidePunchWindow { .. }) => {
            assert!(err.to_string().contains("越出穿插录音区间"));
        }
        other => assert!(false, "应返回越界错误，实际为：{other:?}"),
    }

    let unarmed = vec![GateWindowRequest {
        track_id: "keys".to_string(),
        armed: false,
        gate_open_samples: 480_000,
        gate_close_samples: 600_000,
    }];
    match validate_track_gate_windows(&plan, &unarmed) {
        Err(err @ PunchRollError::UnarmedTrackWithGate { .. }) => {
            assert!(err.to_string().contains("未处于录音预备状态"));
        }
        other => assert!(false, "应返回未预备错误，实际为：{other:?}"),
    }
}
