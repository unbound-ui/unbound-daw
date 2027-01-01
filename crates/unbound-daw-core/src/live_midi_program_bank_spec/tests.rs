use super::*;

#[test]
fn validates_midi_address_bounds() {
    let ok = MidiProgramAddress::new(0, Some(1), Some(64), 127);
    assert!(ok.is_ok());
    if let Ok(addr) = ok {
        assert_eq!(addr.bank_index_14bit(), Some(192));
    }

    assert_eq!(
        MidiProgramAddress::new(16, None, None, 0),
        Err(ProgramBankError::InvalidChannel { channel: 16 })
    );
    assert_eq!(
        MidiProgramAddress::new(0, Some(128), None, 0),
        Err(ProgramBankError::InvalidBankMsb { value: 128 })
    );
    assert_eq!(
        MidiProgramAddress::new(0, None, Some(128), 0),
        Err(ProgramBankError::InvalidBankLsb { value: 128 })
    );
    assert_eq!(
        MidiProgramAddress::new(0, None, None, 128),
        Err(ProgramBankError::InvalidProgram { value: 128 })
    );
}

#[test]
fn builds_bank_and_program_events_in_requested_order() {
    let Ok(addr) = MidiProgramAddress::new(2, Some(5), Some(9), 42) else {
        assert!(false);
        return;
    };
    let Ok(msb_first) = build_bank_program_events(&addr, BankSelectOrder::MsbLsbProgram, 384)
    else {
        assert!(false);
        return;
    };
    assert_eq!(msb_first.len(), 3);
    assert_eq!(
        msb_first[0].kind,
        MidiSwitchEventKind::ControlChange {
            controller: 0,
            value: 5
        }
    );
    assert_eq!(
        msb_first[1].kind,
        MidiSwitchEventKind::ControlChange {
            controller: 32,
            value: 9
        }
    );
    assert_eq!(
        msb_first[2].kind,
        MidiSwitchEventKind::ProgramChange { program: 42 }
    );

    let Ok(lsb_first) = build_bank_program_events(&addr, BankSelectOrder::LsbMsbProgram, 384)
    else {
        assert!(false);
        return;
    };
    assert_eq!(
        lsb_first[0].kind,
        MidiSwitchEventKind::ControlChange {
            controller: 32,
            value: 9
        }
    );
    assert_eq!(
        lsb_first[1].kind,
        MidiSwitchEventKind::ControlChange {
            controller: 0,
            value: 5
        }
    );

    let Ok(pc_only) = build_bank_program_events(&addr, BankSelectOrder::ProgramOnly, 384) else {
        assert!(false);
        return;
    };
    assert_eq!(pc_only.len(), 1);
    assert_eq!(
        pc_only[0].kind,
        MidiSwitchEventKind::ProgramChange { program: 42 }
    );
}

#[test]
fn evaluates_fade_curves_endpoints_and_monotonicity() {
    let curves = [
        FadeCurve::Linear,
        FadeCurve::EqualPower,
        FadeCurve::SCurve,
        FadeCurve::Exponential,
    ];
    for curve in curves {
        let Ok(out_start) = evaluate_fade_out_gain(curve, 0.0) else {
            assert!(false);
            return;
        };
        let Ok(out_mid) = evaluate_fade_out_gain(curve, 0.5) else {
            assert!(false);
            return;
        };
        let Ok(out_end) = evaluate_fade_out_gain(curve, 1.0) else {
            assert!(false);
            return;
        };
        assert!((out_start - 1.0).abs() < 1e-9);
        assert!(out_end.abs() < 1e-9);
        assert!(out_start >= out_mid && out_mid >= out_end);

        let Ok(in_start) = evaluate_fade_in_gain(curve, 0.0) else {
            assert!(false);
            return;
        };
        let Ok(in_mid) = evaluate_fade_in_gain(curve, 0.5) else {
            assert!(false);
            return;
        };
        let Ok(in_end) = evaluate_fade_in_gain(curve, 1.0) else {
            assert!(false);
            return;
        };
        assert!(in_start.abs() < 1e-9);
        assert!((in_end - 1.0).abs() < 1e-9);
        assert!(in_start <= in_mid && in_mid <= in_end);
    }

    let Ok(out_ep) = evaluate_fade_out_gain(FadeCurve::EqualPower, 0.5) else {
        assert!(false);
        return;
    };
    let Ok(in_ep) = evaluate_fade_in_gain(FadeCurve::EqualPower, 0.5) else {
        assert!(false);
        return;
    };
    assert!((out_ep * out_ep + in_ep * in_ep - 1.0).abs() < 1e-9);

    assert!(evaluate_fade_out_gain(FadeCurve::Linear, -0.1).is_err());
    assert!(evaluate_fade_in_gain(FadeCurve::Linear, 1.1).is_err());
}

#[test]
fn converts_ms_and_samples_round_trip() {
    let Ok(samples) = ms_to_samples(10.0, 48_000) else {
        assert!(false);
        return;
    };
    assert_eq!(samples, 480);
    let Ok(ms) = samples_to_ms(samples, 48_000) else {
        assert!(false);
        return;
    };
    assert!((ms - 10.0).abs() < 1e-9);
    assert_eq!(
        ms_to_samples(10.0, 0),
        Err(ProgramBankError::InvalidSampleRate { sample_rate_hz: 0 })
    );
}

#[test]
fn plans_fade_out_then_switch_with_hanging_note_cleanup() {
    let config = AntiPopConfig::default_live();
    let Ok(addr) = MidiProgramAddress::new(1, Some(0), Some(2), 18) else {
        assert!(false);
        return;
    };
    let req = PatchSwitchRequest {
        request_id: 7,
        requested_at_ms: 100.0,
        address: addr,
        measured_peak_db: -12.0,
    };
    let Ok(plan) = plan_single_switch(&config, None, &req, Vec::new()) else {
        assert!(false);
        return;
    };
    assert!(!plan.skipped_as_duplicate);
    assert!(!plan.bypassed_fade_as_silent);
    assert_eq!(plan.windows.fade_out_samples, 384);
    assert_eq!(plan.windows.settle_samples, 96);
    assert_eq!(plan.windows.fade_in_samples, 240);
    assert_eq!(plan.windows.total_samples, 720);
    assert!(verify_event_order(&plan.events));
    assert_eq!(plan.events.len(), 5);
    assert_eq!(plan.events[0].stage, SwitchStage::ClearHangingNotes);
    assert_eq!(
        plan.events[0].kind,
        MidiSwitchEventKind::ControlChange {
            controller: 64,
            value: 0
        }
    );
    assert_eq!(
        plan.events[1].kind,
        MidiSwitchEventKind::ControlChange {
            controller: 123,
            value: 0
        }
    );
    assert_eq!(plan.events[2].stage, SwitchStage::SendBankAndProgram);
    let report = format_switch_plan_report(&plan);
    assert!(report.contains("请求=7"));
    assert!(report.contains("通道=1"));
}

#[test]
fn bypasses_fade_when_silent_and_falls_back_from_dual_slot_when_single() {
    let mut silent_cfg = AntiPopConfig::default_live();
    silent_cfg.transition_mode = SwitchTransitionMode::ImmediateCutWhenSilent;
    let Ok(addr) = MidiProgramAddress::new(0, Some(0), Some(0), 5) else {
        assert!(false);
        return;
    };
    let silent_req = PatchSwitchRequest {
        request_id: 10,
        requested_at_ms: 50.0,
        address: addr,
        measured_peak_db: -72.0,
    };
    let Ok(silent_plan) = plan_single_switch(&silent_cfg, None, &silent_req, Vec::new()) else {
        assert!(false);
        return;
    };
    assert!(silent_plan.bypassed_fade_as_silent);
    assert_eq!(silent_plan.windows.total_samples, 0);

    let mut dual_cfg = AntiPopConfig::default_live();
    dual_cfg.transition_mode = SwitchTransitionMode::CrossfadeDualSlot;
    dual_cfg.active_slots = 1;
    let Ok(fallback_plan) = plan_single_switch(&dual_cfg, None, &silent_req, Vec::new()) else {
        assert!(false);
        return;
    };
    assert_eq!(fallback_plan.mode, SwitchTransitionMode::FadeOutThenSwitch);

    dual_cfg.active_slots = 2;
    let Ok(dual_plan) = plan_single_switch(&dual_cfg, None, &silent_req, Vec::new()) else {
        assert!(false);
        return;
    };
    assert_eq!(dual_plan.mode, SwitchTransitionMode::CrossfadeDualSlot);
    assert_eq!(dual_plan.windows.switch_offset_samples, 0);
    assert_eq!(dual_plan.windows.total_samples, 384);
}

#[test]
fn coalesces_rapid_requests_and_skips_duplicate_address() {
    let config = AntiPopConfig::default_live();
    let Ok(a1) = MidiProgramAddress::new(0, Some(0), Some(0), 1) else {
        assert!(false);
        return;
    };
    let Ok(a2) = MidiProgramAddress::new(0, Some(0), Some(0), 2) else {
        assert!(false);
        return;
    };
    let Ok(a3) = MidiProgramAddress::new(0, Some(0), Some(0), 3) else {
        assert!(false);
        return;
    };
    let requests = [
        PatchSwitchRequest {
            request_id: 1,
            requested_at_ms: 10.0,
            address: a2,
            measured_peak_db: -18.0,
        },
        PatchSwitchRequest {
            request_id: 2,
            requested_at_ms: 18.0,
            address: a3,
            measured_peak_db: -18.0,
        },
        PatchSwitchRequest {
            request_id: 3,
            requested_at_ms: 60.0,
            address: a3,
            measured_peak_db: -18.0,
        },
    ];
    let Ok((plans, summary)) = plan_switch_batch(&config, Some(&a1), &requests) else {
        assert!(false);
        return;
    };
    assert_eq!(summary.total_requests, 3);
    assert_eq!(summary.coalesced_count, 1);
    assert_eq!(summary.executed_plans, 1);
    assert_eq!(summary.skipped_duplicate_count, 1);
    assert_eq!(plans.len(), 2);
    assert_eq!(plans[0].request_id, 2);
    assert_eq!(plans[0].coalesced_request_ids, vec![1]);
    assert!(plans[1].skipped_as_duplicate);
}

#[test]
fn formats_simplified_chinese_errors_and_rejects_bad_config() {
    let mut cfg = AntiPopConfig::default_live();
    cfg.active_slots = 8;
    let err = cfg.validate();
    assert!(err.is_err());
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("并发音色槽位数量非法"));
    }

    let empty = coalesce_switch_requests(&[], 10.0);
    assert_eq!(empty, Err(ProgramBankError::EmptySwitchQueue));
    if let Err(e) = empty {
        assert!(e.to_string().contains("切换请求队列为空"));
    }
}
