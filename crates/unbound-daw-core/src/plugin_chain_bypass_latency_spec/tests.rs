use super::*;

fn sample_slot(id: &str, latency: u64, mode: BypassMode, active: bool) -> PluginSlotSpec {
    PluginSlotSpec {
        slot_id: id.to_string(),
        latency_samples: latency,
        polarity: PhasePolarity::Normal,
        phase_shift_deg: 0.0,
        bypass_mode: mode,
        active,
        tail_samples: 1024,
        dry_gain: 1.0,
        wet_gain: 1.0,
    }
}

#[test]
fn validates_default_policy_and_builds_chain_plan() {
    let policy = BypassPolicyConfig::default();
    let slots = vec![
        sample_slot("eq", 128, BypassMode::Crossfade, true),
        sample_slot("comp", 256, BypassMode::TailDrain, false),
    ];
    let plan = build_chain_alignment_plan(&policy, &slots);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.total_latency_samples, 384);
        assert_eq!(p.parallel_dry_delay_samples, 384);
        assert!(p.requires_pdc_recalc);
        assert_eq!(p.slots.len(), 2);
        assert_eq!(p.slots[0].bypass_delay_samples, 128);
        assert_eq!(p.slots[1].tail_drain_samples, 1024);
    }
}

#[test]
fn rejects_duplicate_slot_ids() {
    let policy = BypassPolicyConfig::default();
    let slots = vec![
        sample_slot("dup", 64, BypassMode::Crossfade, true),
        sample_slot("dup", 128, BypassMode::Crossfade, true),
    ];
    let err = build_chain_alignment_plan(&policy, &slots);
    assert_eq!(
        err,
        Err(BypassLatencyError::DuplicateSlotId("dup".to_string()))
    );
}

#[test]
fn rejects_chain_latency_exceeding_limit() {
    let mut policy = BypassPolicyConfig::default();
    policy.max_chain_latency_samples = 200;
    let slots = vec![
        sample_slot("a", 120, BypassMode::Crossfade, true),
        sample_slot("b", 120, BypassMode::Crossfade, true),
    ];
    let err = build_chain_alignment_plan(&policy, &slots);
    assert_eq!(err, Err(BypassLatencyError::ChainLatencyExceeded(240, 200)));
}

#[test]
fn phase_locked_crossfade_enforces_tolerance() {
    let policy = BypassPolicyConfig::default();
    let mut slot = sample_slot("limiter", 512, BypassMode::PhaseLockedCrossfade, true);
    slot.phase_shift_deg = 25.0;
    let err = build_chain_alignment_plan(&policy, &[slot]);
    assert_eq!(
        err,
        Err(BypassLatencyError::PhaseMismatchExceeded(
            "limiter".to_string()
        ))
    );
}

#[test]
fn equal_power_fade_preserves_energy() {
    let mid = compute_fade_gains(FadeCurve::EqualPower, 0.5);
    assert!(mid.is_ok());
    if let Ok(frame) = mid {
        let power = frame.dry_gain * frame.dry_gain + frame.wet_gain * frame.wet_gain;
        assert!((power - 1.0).abs() < 1e-12);
    }
    assert_eq!(
        compute_fade_gains(FadeCurve::Linear, 1.2),
        Err(BypassLatencyError::FadeProgressOutOfRange)
    );
}

#[test]
fn plans_tail_drain_transition_with_end_sample() {
    let policy = BypassPolicyConfig::default();
    let slot = sample_slot("reverb", 256, BypassMode::TailDrain, true);
    let tr = plan_bypass_transition(&policy, &slot, false, 1000, Some(240));
    assert!(tr.is_ok());
    if let Ok(t) = tr {
        assert_eq!(t.fade_samples, 240);
        assert_eq!(t.tail_drain_samples, 1024);
        assert_eq!(t.end_sample, 2264);
        assert!(t.from_active);
        assert!(!t.to_active);
    }
}

#[test]
fn error_messages_are_simplified_chinese() {
    let samples = [
        BypassLatencyError::InvalidSampleRate(100),
        BypassLatencyError::InvalidMaxLatency,
        BypassLatencyError::InvalidFadeLimit,
        BypassLatencyError::EmptySlotId,
        BypassLatencyError::SampleOffsetOverflow,
    ];
    for err in samples {
        let text = err.to_string();
        assert!(!text.is_empty());
        assert!(text.chars().all(|c| !c.is_ascii_alphabetic()));
    }
}

#[test]
fn normalizes_phase_degrees_into_signed_half_circle() {
    assert_eq!(normalize_phase_deg(270.0), Ok(-90.0));
    assert_eq!(normalize_phase_deg(-270.0), Ok(90.0));
    assert_eq!(
        normalize_phase_deg(f64::NAN),
        Err(BypassLatencyError::InvalidPhaseShift)
    );
}
