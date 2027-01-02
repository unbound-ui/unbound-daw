use super::{
    DynamicLevel, DynamicMark, DynamicsSpecErrorKind, HairpinKind, HairpinSpan,
    ScoreDynamicsValidator, SpanLimits, interpolate_velocity, validate_dynamics_score,
    validate_hairpin_monotonicity,
};

fn mark(id: u64, staff: u32, voice: u16, tick: u64, level: DynamicLevel) -> DynamicMark {
    DynamicMark {
        id,
        staff_id: staff,
        voice_id: voice,
        tick,
        level,
        velocity_override: None,
    }
}

fn hairpin(
    id: u64,
    staff: u32,
    voice: u16,
    kind: HairpinKind,
    start_tick: u64,
    end_tick: u64,
    start_dynamic: Option<DynamicLevel>,
    target_dynamic: Option<DynamicLevel>,
) -> HairpinSpan {
    HairpinSpan {
        id,
        staff_id: staff,
        voice_id: voice,
        kind,
        start_tick,
        end_tick,
        start_dynamic,
        target_dynamic,
        start_mark_id: None,
        end_mark_id: None,
    }
}

#[test]
fn dynamic_level_ordering_and_symbols() {
    let levels = DynamicLevel::all();
    assert_eq!(levels.len(), 6);
    for pair in levels.windows(2) {
        let low = pair[0];
        let high = pair[1];
        assert!(low < high);
        assert!(low.rank() < high.rank());
        assert!(low.default_velocity() < high.default_velocity());
        let (_, low_max) = low.midi_velocity_range();
        let (high_min, _) = high.midi_velocity_range();
        assert!(low_max < high_min);
        assert_eq!(DynamicLevel::from_symbol(low.symbol()), Some(low));
    }
    assert_eq!(DynamicLevel::from_symbol("fff"), None);
    assert_eq!(DynamicLevel::Pp.label(), "极弱");
    assert_eq!(DynamicLevel::Ff.label(), "极强");
    assert_eq!(HairpinKind::Crescendo.label(), "渐强");
    assert_eq!(HairpinKind::Decrescendo.label(), "渐弱");
    assert_eq!(HairpinKind::Crescendo.symbol(), "<");
    assert_eq!(HairpinKind::Decrescendo.symbol(), ">");
}

#[test]
fn valid_crescendo_and_decrescendo_chain() {
    let mut validator = ScoreDynamicsValidator::with_default_limits();
    assert!(
        validator
            .add_mark(mark(1, 0, 0, 0, DynamicLevel::Pp))
            .is_ok()
    );
    assert!(
        validator
            .add_mark(mark(2, 0, 0, 960, DynamicLevel::F))
            .is_ok()
    );
    assert!(
        validator
            .add_mark(mark(3, 0, 0, 1920, DynamicLevel::P))
            .is_ok()
    );

    let mut hp1 = hairpin(
        10,
        0,
        0,
        HairpinKind::Crescendo,
        0,
        960,
        Some(DynamicLevel::Pp),
        Some(DynamicLevel::F),
    );
    hp1.start_mark_id = Some(1);
    hp1.end_mark_id = Some(2);

    let mut hp2 = hairpin(
        11,
        0,
        0,
        HairpinKind::Decrescendo,
        960,
        1920,
        Some(DynamicLevel::F),
        Some(DynamicLevel::P),
    );
    hp2.start_mark_id = Some(2);
    hp2.end_mark_id = Some(3);

    assert!(validator.add_hairpin(hp1).is_ok());
    assert!(validator.add_hairpin(hp2).is_ok());

    let report = match validator.validate_strict() {
        Ok(r) => r,
        Err(errs) => {
            assert!(errs.is_empty(), "预期无错误，实际收到: {:?}", errs);
            return;
        }
    };
    assert_eq!(report.total_marks, 3);
    assert_eq!(report.total_hairpins, 2);
    assert_eq!(report.crescendo_count, 1);
    assert_eq!(report.decrescendo_count, 1);
    assert_eq!(report.max_span_ticks_observed, 960);

    let mid_cresc = report.sample_velocity_at(0, 0, 480);
    assert_eq!(mid_cresc, Some(69));
    let mid_decresc = report.sample_velocity_at(0, 0, 1440);
    assert_eq!(mid_decresc, Some(77));

    let summary = report.lane_summary(0, 0);
    assert!(summary.is_some());
    if let Some(s) = summary {
        assert_eq!(s.mark_count, 3);
        assert_eq!(s.hairpin_count, 2);
        assert_eq!(s.min_level, Some(DynamicLevel::Pp));
        assert_eq!(s.max_level, Some(DynamicLevel::F));
    }
}

#[test]
fn detects_monotonicity_violations() {
    assert_eq!(
        validate_hairpin_monotonicity(HairpinKind::Crescendo, DynamicLevel::P, DynamicLevel::F),
        Ok(3)
    );
    assert_eq!(
        validate_hairpin_monotonicity(HairpinKind::Decrescendo, DynamicLevel::Ff, DynamicLevel::Mp),
        Ok(-3)
    );
    assert!(
        validate_hairpin_monotonicity(HairpinKind::Crescendo, DynamicLevel::Mf, DynamicLevel::Mf)
            .is_err()
    );
    assert!(
        validate_hairpin_monotonicity(HairpinKind::Crescendo, DynamicLevel::F, DynamicLevel::P)
            .is_err()
    );
    assert!(
        validate_hairpin_monotonicity(HairpinKind::Decrescendo, DynamicLevel::P, DynamicLevel::F)
            .is_err()
    );

    let marks = [mark(1, 0, 0, 0, DynamicLevel::Mf)];
    let hairpins = [
        hairpin(
            10,
            0,
            0,
            HairpinKind::Crescendo,
            0,
            960,
            Some(DynamicLevel::F),
            Some(DynamicLevel::P),
        ),
        hairpin(
            11,
            0,
            0,
            HairpinKind::Decrescendo,
            960,
            1920,
            Some(DynamicLevel::Mp),
            Some(DynamicLevel::Mf),
        ),
    ];
    let report = validate_dynamics_score(&marks, &hairpins, SpanLimits::default_spec());
    assert!(!report.is_valid());
    let counts = report.error_count_by_kind();
    assert_eq!(
        counts.get(&DynamicsSpecErrorKind::CrescendoNotIncreasing),
        Some(&1)
    );
    assert_eq!(
        counts.get(&DynamicsSpecErrorKind::DecrescendoNotDecreasing),
        Some(&1)
    );
}

#[test]
fn detects_velocity_override_monotonicity_conflict() {
    let mut m1 = mark(1, 0, 0, 0, DynamicLevel::P);
    m1.velocity_override = Some(95);
    let mut m2 = mark(2, 0, 0, 960, DynamicLevel::Mf);
    m2.velocity_override = Some(80);
    let mut hp = hairpin(
        10,
        0,
        0,
        HairpinKind::Crescendo,
        0,
        960,
        Some(DynamicLevel::P),
        Some(DynamicLevel::Mf),
    );
    hp.start_mark_id = Some(1);
    hp.end_mark_id = Some(2);

    let report = validate_dynamics_score(&[m1, m2], &[hp], SpanLimits::default_spec());
    assert!(!report.is_valid());
    assert!(
        report
            .errors
            .iter()
            .any(|e| e.kind == DynamicsSpecErrorKind::VelocityNotMonotonic)
    );
}

#[test]
fn detects_span_and_overlap_errors() {
    let mut limits = SpanLimits::default_spec();
    limits.allow_touching_endpoints = false;
    let marks = [mark(1, 0, 0, 0, DynamicLevel::Pp)];
    let hairpins = [
        hairpin(
            1,
            0,
            0,
            HairpinKind::Crescendo,
            500,
            500,
            Some(DynamicLevel::P),
            Some(DynamicLevel::F),
        ),
        hairpin(
            2,
            0,
            0,
            HairpinKind::Crescendo,
            0,
            60,
            Some(DynamicLevel::Pp),
            Some(DynamicLevel::P),
        ),
        hairpin(
            3,
            0,
            0,
            HairpinKind::Crescendo,
            1000,
            20000,
            Some(DynamicLevel::Pp),
            Some(DynamicLevel::Ff),
        ),
        hairpin(
            4,
            0,
            0,
            HairpinKind::Crescendo,
            2000,
            3000,
            Some(DynamicLevel::P),
            Some(DynamicLevel::F),
        ),
        hairpin(
            5,
            0,
            0,
            HairpinKind::Decrescendo,
            3000,
            4000,
            Some(DynamicLevel::F),
            Some(DynamicLevel::P),
        ),
    ];
    let report = validate_dynamics_score(&marks, &hairpins, limits);
    let counts = report.error_count_by_kind();
    assert_eq!(
        counts.get(&DynamicsSpecErrorKind::EmptyOrReversedSpan),
        Some(&1)
    );
    assert_eq!(counts.get(&DynamicsSpecErrorKind::SpanTooShort), Some(&1));
    assert_eq!(counts.get(&DynamicsSpecErrorKind::SpanTooLong), Some(&1));
    assert_eq!(
        counts.get(&DynamicsSpecErrorKind::OverlappingHairpins),
        Some(&2)
    );
}

#[test]
fn detects_anchor_and_duplicate_errors() {
    let m1 = mark(1, 0, 0, 0, DynamicLevel::P);
    let m2 = mark(2, 1, 0, 480, DynamicLevel::F);
    let mut bad_vel = mark(3, 0, 0, 960, DynamicLevel::Mf);
    bad_vel.velocity_override = Some(0);
    let dup_tick = mark(4, 0, 0, 0, DynamicLevel::Mp);

    let mut hp = hairpin(
        10,
        0,
        0,
        HairpinKind::Crescendo,
        0,
        960,
        Some(DynamicLevel::Pp),
        Some(DynamicLevel::F),
    );
    hp.start_mark_id = Some(1);
    hp.end_mark_id = Some(2);

    let mut hp_unknown = hairpin(
        11,
        0,
        0,
        HairpinKind::Decrescendo,
        1200,
        1800,
        Some(DynamicLevel::F),
        Some(DynamicLevel::P),
    );
    hp_unknown.start_mark_id = Some(999);

    let report = validate_dynamics_score(
        &[m1, m2, bad_vel, dup_tick],
        &[hp, hp_unknown],
        SpanLimits::default_spec(),
    );
    let counts = report.error_count_by_kind();
    assert_eq!(
        counts.get(&DynamicsSpecErrorKind::InvalidVelocityOverride),
        Some(&1)
    );
    assert_eq!(
        counts.get(&DynamicsSpecErrorKind::DuplicateMarkAtTick),
        Some(&1)
    );
    assert_eq!(
        counts.get(&DynamicsSpecErrorKind::AnchorLevelMismatch),
        Some(&1)
    );
    assert_eq!(
        counts.get(&DynamicsSpecErrorKind::AnchorScopeMismatch),
        Some(&1)
    );
    assert_eq!(
        counts.get(&DynamicsSpecErrorKind::AnchorTickMismatch),
        Some(&1)
    );
    assert_eq!(
        counts.get(&DynamicsSpecErrorKind::UnknownAnchorMark),
        Some(&1)
    );
}

#[test]
fn rejects_invalid_limits_and_missing_dynamics() {
    let mut bad_limits = SpanLimits::default_spec();
    bad_limits.min_span_ticks = 0;
    assert!(ScoreDynamicsValidator::new(bad_limits).is_err());

    let hp = hairpin(1, 2, 1, HairpinKind::Crescendo, 0, 960, None, None);
    let report = validate_dynamics_score(&[], &[hp], SpanLimits::default_spec());
    assert!(
        report
            .errors
            .iter()
            .any(|e| e.kind == DynamicsSpecErrorKind::MissingStartDynamic)
    );
    assert_eq!(interpolate_velocity(100, 100, 50, 90, 100), None);
    assert_eq!(interpolate_velocity(0, 100, 40, 80, 150), None);
    assert_eq!(interpolate_velocity(0, 100, 40, 80, 50), Some(60));
}

#[test]
fn allows_duplicate_id_detection_and_missing_target_when_optional() {
    let mut limits = SpanLimits::default_spec();
    limits.require_target_dynamic = false;
    let m1 = mark(1, 0, 0, 0, DynamicLevel::P);
    let m1_dup = mark(1, 0, 0, 480, DynamicLevel::F);
    let hp = hairpin(
        7,
        0,
        0,
        HairpinKind::Crescendo,
        0,
        480,
        Some(DynamicLevel::P),
        None,
    );
    let report = validate_dynamics_score(&[m1, m1_dup], &[hp], limits);
    assert!(
        report
            .errors
            .iter()
            .any(|e| e.kind == DynamicsSpecErrorKind::DuplicateMarkId)
    );
    assert!(
        !report
            .errors
            .iter()
            .any(|e| e.kind == DynamicsSpecErrorKind::MissingTargetDynamic)
    );
    assert_eq!(
        report.sample_velocity_at(0, 0, 240),
        Some(DynamicLevel::P.default_velocity())
    );
    assert_eq!(report.lane_summary(9, 9), None);
}
