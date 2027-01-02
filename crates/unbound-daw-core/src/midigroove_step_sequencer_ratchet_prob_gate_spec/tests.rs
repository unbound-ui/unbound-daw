use super::*;

#[test]
fn ratchet_uniform_and_weighted_partition_preserves_total_ticks() {
    let uniform = RatchetSpec::uniform(3).ok();
    assert!(uniform.is_some());
    if let Some(spec) = uniform {
        let parts = spec.partition_durations(240).ok();
        assert_eq!(parts, Some(vec![80, 80, 80]));
    }

    let odd_total = RatchetSpec::uniform(3).ok();
    if let Some(spec) = odd_total {
        let parts = spec.partition_durations(250).ok();
        assert_eq!(parts, Some(vec![84, 83, 83]));
    }

    let accel = RatchetSpec {
        count: 4,
        mode: RatchetMode::Accelerating {
            factor_permille: 1500,
        },
        ..RatchetSpec::default()
    };
    let accel_parts = accel.partition_durations(240).ok();
    assert!(accel_parts.is_some());
    if let Some(parts) = accel_parts {
        let sum: u64 = parts.iter().sum();
        assert_eq!(sum, 240);
        assert!(parts[0] >= parts[3]);
    }

    let custom = RatchetSpec {
        count: 3,
        mode: RatchetMode::CustomWeights(vec![1, 2, 1]),
        ..RatchetSpec::default()
    };
    let custom_parts = custom.partition_durations(240).ok();
    assert_eq!(custom_parts, Some(vec![60, 120, 60]));
}

#[test]
fn velocity_ramp_and_drop_mask_behave_as_specified() {
    let fade_out = RatchetSpec {
        count: 4,
        velocity_ramp: VelocityRamp::FadeOut { end_permille: 250 },
        drop_mask: 0b0010,
        ..RatchetSpec::default()
    };
    assert_eq!(fade_out.velocity_for_sub(100, 0), 100);
    assert_eq!(fade_out.velocity_for_sub(100, 3), 25);
    assert!(!fade_out.is_sub_dropped(0));
    assert!(fade_out.is_sub_dropped(1));

    let accent = RatchetSpec {
        count: 3,
        velocity_ramp: VelocityRamp::AccentFirst {
            accent_delta: 20,
            body_delta: -15,
        },
        ..RatchetSpec::default()
    };
    assert_eq!(accent.velocity_for_sub(100, 0), 120);
    assert_eq!(accent.velocity_for_sub(100, 1), 85);
    assert_eq!(accent.velocity_for_sub(100, 2), 85);
}

#[test]
fn deterministic_probability_and_audit_converge() {
    let a = deterministic_roll_bps(42, 3, 1, 8, 2);
    let b = deterministic_roll_bps(42, 3, 1, 8, 2);
    assert_eq!(a, b);
    assert!(a < 10_000);

    let timing = TimingConfig::default_16th(16).ok();
    assert!(timing.is_some());
    let Some(timing) = timing else {
        return;
    };
    let mut pattern = PatternSpec::new("概率测试", timing, 20270102).ok();
    assert!(pattern.is_some());
    let Some(pattern) = pattern.as_mut() else {
        return;
    };
    let mut lane = match LaneSpec::new(1, "踩镲", 9) {
        Ok(l) => l,
        Err(_) => return,
    };
    let mut step = match StepSpec::new_single(0, 42, 100, 9) {
        Ok(s) => s,
        Err(_) => return,
    };
    step.condition = match TrigCondition::from_percent(50) {
        Ok(c) => c,
        Err(_) => return,
    };
    assert!(lane.insert_step(step).is_ok());
    assert!(pattern.insert_lane(lane).is_ok());

    let report = match audit_probability_distribution(pattern, 1, 0, 5000) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(report.expected_bps, Some(5000));
    assert!(report.max_abs_error_bps.unwrap_or(9999) < 350);
}

#[test]
fn per_sub_hit_probability_and_pitch_step_expand_correctly() {
    let timing = match TimingConfig::default_16th(4) {
        Ok(t) => t,
        Err(_) => return,
    };
    let mut pattern = match PatternSpec::new("连击展开", timing, 77) {
        Ok(p) => p,
        Err(_) => return,
    };
    let mut lane = match LaneSpec::new(1, "军鼓", 9) {
        Ok(l) => l,
        Err(_) => return,
    };
    let mut step = match StepSpec::new_single(1, 38, 110, 9) {
        Ok(s) => s,
        Err(_) => return,
    };
    step.ratchet = RatchetSpec {
        count: 4,
        mode: RatchetMode::Uniform,
        velocity_ramp: VelocityRamp::FadeIn {
            start_permille: 500,
        },
        gate_ratio_permille: 750,
        pitch_step_semitones: 2,
        drop_mask: 0,
    };
    step.condition = TrigCondition::PercentBps(6000);
    step.prob_scope = ProbabilityScope::PerSubHit;
    assert!(lane.insert_step(step).is_ok());
    assert!(pattern.insert_lane(lane).is_ok());

    let r1 = match expand_pattern(&pattern, 0, 2, false) {
        Ok(r) => r,
        Err(_) => return,
    };
    let r2 = match expand_pattern(&pattern, 0, 2, false) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(r1.summary.fingerprint, r2.summary.fingerprint);
    assert_eq!(r1.events.len() + r1.skipped.len(), 8);
    for ev in &r1.events {
        assert_eq!(ev.pitch, 38 + ev.sub_index * 2);
    }
}

#[test]
fn micro_timing_boundary_policies_and_swing_work() {
    let mut timing = match TimingConfig::default_16th(4) {
        Ok(t) => t,
        Err(_) => return,
    };
    timing.swing_permille = 100;

    let mut pattern = match PatternSpec::new("边界与摇摆", timing, 1) {
        Ok(p) => p,
        Err(_) => return,
    };
    pattern.boundary_policy = BoundaryPolicy::RejectOutOfBounds;
    let mut lane = match LaneSpec::new(1, "底鼓", 9) {
        Ok(l) => l,
        Err(_) => return,
    };
    let mut step0 = match StepSpec::new_single(0, 36, 120, 9) {
        Ok(s) => s,
        Err(_) => return,
    };
    step0.micro_timing = MicroTimingUnit::Ticks(-20);
    assert!(lane.insert_step(step0).is_ok());
    assert!(pattern.insert_lane(lane).is_ok());

    assert!(expand_pattern(&pattern, 0, 1, false).is_err());

    pattern.boundary_policy = BoundaryPolicy::WrapModulo;
    let wrapped = match expand_pattern(&pattern, 0, 1, false) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(wrapped.events.len(), 1);
    assert_eq!(wrapped.events[0].start_tick, 940);
    assert_eq!(wrapped.summary.total_boundary_adjustments, 1);

    pattern.boundary_policy = BoundaryPolicy::ClampToPattern;
    let clamped = match expand_pattern(&pattern, 0, 1, false) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(clamped.events[0].start_tick, 0);
}

#[test]
fn conditional_chains_and_manifest_checksum_integrity() {
    let timing = match TimingConfig::default_16th(4) {
        Ok(t) => t,
        Err(_) => return,
    };
    let mut pattern = match PatternSpec::new("条件链路", timing, 9) {
        Ok(p) => p,
        Err(_) => return,
    };
    let mut lane1 = match LaneSpec::new(1, "主轨", 0) {
        Ok(l) => l,
        Err(_) => return,
    };
    let mut s0 = match StepSpec::new_single(0, 60, 100, 0) {
        Ok(s) => s,
        Err(_) => return,
    };
    s0.condition = TrigCondition::Ratio {
        numerator: 1,
        denominator: 2,
    };
    let mut s1 = match StepSpec::new_single(1, 64, 100, 0) {
        Ok(s) => s,
        Err(_) => return,
    };
    s1.condition = TrigCondition::PreviousFired;
    let mut s2 = match StepSpec::new_single(2, 67, 100, 0) {
        Ok(s) => s,
        Err(_) => return,
    };
    s2.condition = TrigCondition::Fill;
    assert!(lane1.insert_step(s0).is_ok());
    assert!(lane1.insert_step(s1).is_ok());
    assert!(lane1.insert_step(s2).is_ok());
    assert!(pattern.insert_lane(lane1).is_ok());

    let no_fill = match expand_pattern(&pattern, 0, 2, false) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(no_fill.events.len(), 2);

    let with_fill = match expand_pattern(&pattern, 0, 2, true) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(with_fill.events.len(), 4);

    let manifest = export_manifest_text(&pattern, &with_fill);
    assert_eq!(verify_manifest_checksum(&manifest), Ok(true));
    let tampered = manifest.replace("v=100", "v=101");
    assert!(verify_manifest_checksum(&tampered).is_err());
}

#[test]
fn overlap_truncation_and_chinese_error_messages() {
    let timing = match TimingConfig::default_16th(4) {
        Ok(t) => t,
        Err(_) => return,
    };
    let mut pattern = match PatternSpec::new("重叠裁切", timing, 5) {
        Ok(p) => p,
        Err(_) => return,
    };
    pattern.overlap_policy = OverlapPolicy::TruncatePrevious;
    let mut lane = match LaneSpec::new(1, "贝斯", 1) {
        Ok(l) => l,
        Err(_) => return,
    };
    let mut s0 = match StepSpec::new_single(0, 36, 100, 1) {
        Ok(s) => s,
        Err(_) => return,
    };
    s0.gate.length_permille = 2000;
    let s1 = match StepSpec::new_single(1, 36, 100, 1) {
        Ok(s) => s,
        Err(_) => return,
    };
    assert!(lane.insert_step(s0).is_ok());
    assert!(lane.insert_step(s1).is_ok());
    assert!(pattern.insert_lane(lane).is_ok());

    let result = match expand_pattern(&pattern, 0, 1, false) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(result.events.len(), 2);
    assert_eq!(result.events[0].end_tick, result.events[1].start_tick);
    assert_eq!(result.summary.total_truncated_overlaps, 1);

    let err = TimingConfig::default_16th(0).err();
    assert!(err.is_some());
    if let Some(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("步进总数超出合法范围"));
    }
}
