use super::{
    AccentLevel, AccentSoundMapping, CompoundMeterSpec, SpecErrorCode, TimbreSlot,
    build_default_pattern_spec, check_pattern_spec, default_sound_map, resolve_pulse_events,
    validate_pattern_spec,
};

#[test]
fn valid_compound_six_eight_pattern() {
    let meter = CompoundMeterSpec::new("6/8", 6, 8, 2, vec![3, 3], 960);
    let spec_result = build_default_pattern_spec("metro-6-8-subdiv2", meter);
    assert!(spec_result.is_ok());
    let Ok(spec) = spec_result else {
        return;
    };

    let report_result = check_pattern_spec(&spec);
    assert!(report_result.is_ok());
    let Ok(report) = report_result else {
        return;
    };

    assert_eq!(report.total_pulses, 12);
    assert_eq!(report.subdiv_ticks, 240);
    assert_eq!(report.measure_ticks, 2880);
    assert_eq!(report.audible_pulses, 12);
    assert_eq!(report.muted_pulses, 0);
    assert_eq!(report.accent_counts.get(&AccentLevel::Primary), Some(&1));
    assert_eq!(report.accent_counts.get(&AccentLevel::Secondary), Some(&1));
    assert_eq!(report.accent_counts.get(&AccentLevel::Weak), Some(&10));
    assert!(report.group_head_indices.contains(&0));
    assert!(report.group_head_indices.contains(&6));
}

#[test]
fn valid_irregular_seven_eight_grouping() {
    let meter = CompoundMeterSpec::new("7/8", 7, 8, 1, vec![2, 2, 3], 960);
    let spec_result = build_default_pattern_spec("metro-7-8", meter);
    assert!(spec_result.is_ok());
    let Ok(spec) = spec_result else {
        return;
    };

    let report = validate_pattern_spec(&spec);
    assert!(report.is_valid());
    assert_eq!(report.total_pulses, 7);
    assert_eq!(report.subdiv_ticks, 480);
    assert_eq!(report.measure_ticks, 3360);
    assert_eq!(report.accent_counts.get(&AccentLevel::Primary), Some(&1));
    assert_eq!(report.accent_counts.get(&AccentLevel::Secondary), Some(&2));
    assert_eq!(report.accent_counts.get(&AccentLevel::Weak), Some(&4));
    assert!(report.group_head_indices.contains(&0));
    assert!(report.group_head_indices.contains(&2));
    assert!(report.group_head_indices.contains(&4));
}

#[test]
fn rejects_invalid_grouping_sum() {
    let meter = CompoundMeterSpec::new("9/8", 9, 8, 1, vec![3, 3, 2], 960);
    let result = build_default_pattern_spec("bad-group", meter);
    assert!(result.is_err());
    if let Err(issues) = result {
        assert!(issues.iter().any(|i| i.code == SpecErrorCode::InvalidMeter));
    }
}

#[test]
fn rejects_non_divisible_ppq_subdivision() {
    let meter = CompoundMeterSpec::new("6/8", 6, 8, 3, vec![3, 3], 400);
    let result = build_default_pattern_spec("bad-ppq", meter);
    assert!(result.is_err());
    if let Err(issues) = result {
        assert!(
            issues
                .iter()
                .any(|i| i.code == SpecErrorCode::PulseAlignmentMismatch)
        );
    }
}

#[test]
fn detects_misaligned_tick_offset() {
    let meter = CompoundMeterSpec::new("6/8", 6, 8, 1, vec![3, 3], 960);
    let Ok(mut spec) = build_default_pattern_spec("drift", meter) else {
        return;
    };
    spec.steps[3].tick_offset += 10;
    let report = validate_pattern_spec(&spec);
    assert!(!report.is_valid());
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.code == SpecErrorCode::PulseAlignmentMismatch)
    );
}

#[test]
fn rejects_muted_downbeat_when_disallowed() {
    let meter = CompoundMeterSpec::new("12/8", 12, 8, 1, vec![3, 3, 3, 3], 960);
    let Ok(mut spec) = build_default_pattern_spec("muted-downbeat", meter) else {
        return;
    };
    spec.steps[0].level = AccentLevel::Mute;
    spec.allow_muted_downbeat = false;
    let report = validate_pattern_spec(&spec);
    assert!(!report.is_valid());
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.code == SpecErrorCode::DownbeatMuted)
    );
}

#[test]
fn allows_muted_downbeat_when_explicitly_enabled() {
    let meter = CompoundMeterSpec::new("6/8", 6, 8, 1, vec![3, 3], 960);
    let Ok(mut spec) = build_default_pattern_spec("muted-ok", meter) else {
        return;
    };
    spec.steps[0].level = AccentLevel::Mute;
    spec.allow_muted_downbeat = true;
    let report = validate_pattern_spec(&spec);
    assert!(report.is_valid());
    assert_eq!(report.muted_pulses, 1);
    assert_eq!(report.audible_pulses, 5);
}

#[test]
fn rejects_non_monotonic_gain_and_bad_mute_mapping() {
    let meter = CompoundMeterSpec::new("6/8", 6, 8, 1, vec![3, 3], 960);
    let Ok(mut spec) = build_default_pattern_spec("bad-sound-map", meter) else {
        return;
    };
    let mut sound_map = default_sound_map();
    sound_map.insert(
        AccentLevel::Primary,
        AccentSoundMapping::new(AccentLevel::Primary, TimbreSlot::WoodblockHigh, -6.0, 80),
    );
    sound_map.insert(
        AccentLevel::Mute,
        AccentSoundMapping::new(AccentLevel::Mute, TimbreSlot::ClickSoft, -12.0, 10),
    );
    spec.sound_map = sound_map;

    let report = validate_pattern_spec(&spec);
    assert!(!report.is_valid());
    let timbre_errors = report
        .issues
        .iter()
        .filter(|i| i.code == SpecErrorCode::TimbreGainInvalid)
        .count();
    assert!(timbre_errors >= 3);
}

#[test]
fn resolves_multi_measure_events_with_exact_ticks() {
    let meter = CompoundMeterSpec::new("6/8", 6, 8, 1, vec![3, 3], 960);
    let Ok(mut spec) = build_default_pattern_spec("resolve-test", meter) else {
        return;
    };
    spec.steps[5].level = AccentLevel::Mute;

    let events_result = resolve_pulse_events(&spec, 2, 1920);
    assert!(events_result.is_ok());
    let Ok(events) = events_result else {
        return;
    };

    assert_eq!(events.len(), 12);
    assert_eq!(events[0].measure_index, 0);
    assert_eq!(events[0].absolute_tick, 1920);
    assert_eq!(events[0].level, AccentLevel::Primary);
    assert!(events[0].audible);
    assert_eq!(events[5].absolute_tick, 1920 + 5 * 480);
    assert_eq!(events[5].level, AccentLevel::Mute);
    assert!(!events[5].audible);
    assert_eq!(events[5].timbre, TimbreSlot::Silent);
    assert_eq!(events[6].measure_index, 1);
    assert_eq!(events[6].absolute_tick, 1920 + 2880);
    assert_eq!(events[6].level, AccentLevel::Primary);
}

#[test]
fn rejects_zero_measure_count_and_tick_overflow() {
    let meter = CompoundMeterSpec::new("6/8", 6, 8, 1, vec![3, 3], 960);
    let Ok(spec) = build_default_pattern_spec("overflow-test", meter) else {
        return;
    };
    assert!(resolve_pulse_events(&spec, 0, 0).is_err());
    assert!(resolve_pulse_events(&spec, 2, u64::MAX - 100).is_err());
}
