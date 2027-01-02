use super::{
    ChokeGroupError, ChokeGroupPolicy, ChokeGroupSpec, ChokePriorityMode, ChokeReason, ChokeRule,
    DrumTriggerEvent, HiHatRole, RampCurveShape, build_ramp_envelope, evaluate_ramp_gain_permille,
    ms_to_samples, prune_finished_voices, tick_to_sample,
};

fn ev(event_id: u64, tick: u64, midi_note: u8, velocity: u8) -> DrumTriggerEvent {
    DrumTriggerEvent {
        event_id,
        tick,
        channel: 9,
        midi_note,
        velocity,
    }
}

#[test]
fn gm_hihat_defaults_register_expected_members() -> Result<(), ChokeGroupError> {
    let spec = ChokeGroupSpec::with_gm_hihat_defaults(48_000)?;
    let members = match spec.group_members(1) {
        Some(found) => found,
        None => return Err(ChokeGroupError::MissingPolicy { group_id: 1 }),
    };
    assert_eq!(members.len(), 3);
    assert!(members.contains(&42));
    assert!(members.contains(&44));
    assert!(members.contains(&46));
    assert_eq!(spec.ppq(), 960);
    assert_eq!(spec.sample_rate_hz(), 48_000);
    Ok(())
}

#[test]
fn closed_hihat_cuts_open_hihat_with_ramp() -> Result<(), ChokeGroupError> {
    let spec = ChokeGroupSpec::with_gm_hihat_defaults(48_000)?;
    let events = [ev(1, 0, 46, 100), ev(2, 480, 42, 110)];
    let report = spec.evaluate_batch(&events)?;
    assert_eq!(report.accepted_events, 2);
    assert_eq!(report.suppressed_events, 0);
    assert_eq!(report.choke_decisions.len(), 1);
    let decision = report.choke_decisions[0];
    assert_eq!(decision.victim_note, 46);
    assert_eq!(decision.attacker_note, 42);
    assert_eq!(decision.reason, ChokeReason::HiHatClosedOverridesOpen);
    assert_eq!(decision.ramp_ms, 6);
    assert_eq!(decision.ramp_samples, 288);
    assert_eq!(decision.curve, RampCurveShape::CosineHalf);
    Ok(())
}

#[test]
fn pedal_hihat_cuts_open_hihat() -> Result<(), ChokeGroupError> {
    let spec = ChokeGroupSpec::with_gm_hihat_defaults(44_100)?;
    let events = [ev(1, 0, 46, 95), ev(2, 240, 44, 90)];
    let report = spec.evaluate_batch(&events)?;
    assert_eq!(report.choke_decisions.len(), 1);
    assert_eq!(
        report.choke_decisions[0].reason,
        ChokeReason::HiHatPedalOverridesOpen
    );
    assert_eq!(report.choke_decisions[0].ramp_ms, 8);
    assert_eq!(report.choke_decisions[0].ramp_samples, 353);
    Ok(())
}

#[test]
fn same_tick_closed_hihat_wins_over_open_hihat() -> Result<(), ChokeGroupError> {
    let spec = ChokeGroupSpec::with_gm_hihat_defaults(48_000)?;
    let events = [ev(1, 960, 46, 120), ev(2, 960, 42, 80)];
    let report = spec.evaluate_batch(&events)?;
    assert_eq!(report.accepted_events, 1);
    assert_eq!(report.suppressed_events, 1);
    assert_eq!(report.active_voices.len(), 1);
    assert_eq!(report.active_voices[0].midi_note, 42);
    Ok(())
}

#[test]
fn same_tick_newest_wins_mode_selects_latest_event() -> Result<(), ChokeGroupError> {
    let mut spec = ChokeGroupSpec::new(48_000, 960, 120_000)?;
    let mut policy = ChokeGroupPolicy::new(2)?;
    policy.priority_mode = ChokePriorityMode::NewestWins;
    spec.register_policy(policy)?;
    spec.register_rule(ChokeRule {
        group_id: 2,
        midi_note: 50,
        role: HiHatRole::Other,
        priority_rank: 50,
        release_ramp_ms: 5,
        ramp_curve: RampCurveShape::Linear,
        cut_self: true,
        allow_retrigger_fade: true,
    })?;
    spec.register_rule(ChokeRule {
        group_id: 2,
        midi_note: 51,
        role: HiHatRole::Other,
        priority_rank: 60,
        release_ramp_ms: 5,
        ramp_curve: RampCurveShape::Linear,
        cut_self: true,
        allow_retrigger_fade: true,
    })?;
    let events = [ev(10, 0, 51, 100), ev(11, 0, 50, 90)];
    let report = spec.evaluate_batch(&events)?;
    assert_eq!(report.accepted_events, 1);
    assert_eq!(report.suppressed_events, 1);
    assert_eq!(report.active_voices[0].voice_id, 11);
    Ok(())
}

#[test]
fn self_retrigger_records_self_cut_reason() -> Result<(), ChokeGroupError> {
    let spec = ChokeGroupSpec::with_gm_hihat_defaults(48_000)?;
    let events = [ev(1, 0, 42, 90), ev(2, 120, 42, 105)];
    let report = spec.evaluate_batch(&events)?;
    assert_eq!(report.choke_decisions.len(), 1);
    assert_eq!(
        report.choke_decisions[0].reason,
        ChokeReason::SelfRetriggerCut
    );
    Ok(())
}

#[test]
fn ramp_curves_are_monotonic_and_hit_zero() -> Result<(), ChokeGroupError> {
    let curves = [
        RampCurveShape::Linear,
        RampCurveShape::Exponential,
        RampCurveShape::CosineHalf,
        RampCurveShape::FastDrop,
    ];
    for curve in curves {
        let env = build_ramp_envelope(curve, 1_000, 480, 5, 17)?;
        assert_eq!(env.first().map(|p| p.gain_permille), Some(1_000));
        assert_eq!(env.last().map(|p| p.gain_permille), Some(0));
        for pair in env.windows(2) {
            assert!(pair[0].gain_permille >= pair[1].gain_permille);
            assert!(pair[0].sample_offset <= pair[1].sample_offset);
        }
    }
    let mid_linear = evaluate_ramp_gain_permille(RampCurveShape::Linear, 1_000, 240, 480, 0);
    let mid_fast = evaluate_ramp_gain_permille(RampCurveShape::FastDrop, 1_000, 240, 480, 0);
    assert!(mid_fast < mid_linear);
    Ok(())
}

#[test]
fn prune_finished_voices_removes_completed_chokes() -> Result<(), ChokeGroupError> {
    let spec = ChokeGroupSpec::with_gm_hihat_defaults(48_000)?;
    let events = [ev(1, 0, 46, 100), ev(2, 960, 42, 110)];
    let mut report = spec.evaluate_batch(&events)?;
    let cut_sample = tick_to_sample(960, 960, 120_000, 48_000)?;
    let ramp = ms_to_samples(48_000, 6)?;
    prune_finished_voices(&mut report.active_voices, cut_sample + ramp - 1);
    assert_eq!(report.active_voices.len(), 2);
    prune_finished_voices(&mut report.active_voices, cut_sample + ramp);
    assert_eq!(report.active_voices.len(), 1);
    assert_eq!(report.active_voices[0].midi_note, 42);
    Ok(())
}

#[test]
fn error_messages_are_chinese_and_reject_invalid_inputs() {
    let bad_group = ChokeGroupPolicy::new(0);
    assert!(matches!(
        bad_group,
        Err(ChokeGroupError::InvalidGroupId { group_id: 0 })
    ));
    if let Err(err) = bad_group {
        assert!(err.to_string().contains("互斥截音组编号非法"));
    }

    let bad_sr = ms_to_samples(1_000, 8);
    assert!(matches!(
        bad_sr,
        Err(ChokeGroupError::InvalidSampleRate {
            sample_rate_hz: 1_000
        })
    ));

    let bad_ramp = ms_to_samples(48_000, 500);
    assert!(matches!(
        bad_ramp,
        Err(ChokeGroupError::InvalidRampDurationMs {
            duration_ms: 500,
            ..
        })
    ));
}

#[test]
fn rule_conflict_and_unsorted_ticks_are_rejected() -> Result<(), ChokeGroupError> {
    let mut spec = ChokeGroupSpec::with_gm_hihat_defaults(48_000)?;
    spec.register_policy(ChokeGroupPolicy::new(2)?)?;
    let conflict = spec.register_rule(ChokeRule {
        group_id: 2,
        midi_note: 42,
        role: HiHatRole::Closed,
        priority_rank: 80,
        release_ramp_ms: 6,
        ramp_curve: RampCurveShape::Linear,
        cut_self: true,
        allow_retrigger_fade: true,
    });
    assert!(matches!(
        conflict,
        Err(ChokeGroupError::RuleConflict {
            note: 42,
            existing_group: 1,
            requested_group: 2
        })
    ));

    let unsorted = [ev(1, 480, 46, 100), ev(2, 240, 42, 100)];
    let order_err = spec.evaluate_batch(&unsorted);
    assert!(matches!(
        order_err,
        Err(ChokeGroupError::InvalidTickOrder {
            previous_tick: 480,
            current_tick: 240
        })
    ));
    Ok(())
}

#[test]
fn ungrouped_notes_pass_through_without_choking() -> Result<(), ChokeGroupError> {
    let spec = ChokeGroupSpec::with_gm_hihat_defaults(48_000)?;
    let events = [ev(1, 0, 36, 120), ev(2, 0, 38, 100), ev(3, 0, 46, 90)];
    let report = spec.evaluate_batch(&events)?;
    assert_eq!(report.accepted_events, 3);
    assert_eq!(report.suppressed_events, 0);
    assert!(report.choke_decisions.is_empty());
    assert_eq!(report.active_voices.len(), 3);
    Ok(())
}

#[test]
fn tick_to_sample_at_120_bpm_is_exact() -> Result<(), ChokeGroupError> {
    let quarter = tick_to_sample(960, 960, 120_000, 48_000)?;
    assert_eq!(quarter, 24_000);
    let eighth = tick_to_sample(480, 960, 120_000, 48_000)?;
    assert_eq!(eighth, 12_000);
    Ok(())
}
