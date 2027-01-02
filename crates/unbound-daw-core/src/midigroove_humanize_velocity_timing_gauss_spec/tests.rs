use super::{
    ChannelConstraintOverride, GaussChannelTag, HumanizeError, HumanizeProfile, MidiNoteInput,
    TruncationPolicy, build_humanize_plan, canonical_ppq, derive_note_seed,
    export_constraint_snapshot, fold_into_bounds, humanize_note, invert_legacy_tick_to_canonical,
    max_notes_per_batch, max_timing_abs_clamp_ticks, max_timing_sigma_ticks, max_velocity_sigma,
    sample_standard_normal_pair, uniform_open_unit, validate_profile,
};
use std::collections::{BTreeMap, BTreeSet};

fn make_note(
    id: u64,
    step: u32,
    channel: u8,
    tick: u64,
    velocity: u8,
    downbeat: bool,
) -> MidiNoteInput {
    MidiNoteInput {
        note_id: id,
        step_index: step,
        channel,
        pitch: 60,
        tick,
        duration_ticks: 240,
        velocity,
        is_downbeat: downbeat,
    }
}

fn make_batch(count: usize) -> Vec<MidiNoteInput> {
    let mut out = Vec::with_capacity(count);
    let mut i = 0_usize;
    while i < count {
        out.push(make_note(
            (i as u64) + 1,
            (i % 16) as u32,
            0,
            (i as u64) * 240,
            84,
            i % 4 == 0,
        ));
        i += 1;
    }
    out
}

#[test]
fn canonical_constants_match_rfc() {
    assert_eq!(canonical_ppq(), 960);
    assert_eq!(max_timing_sigma_ticks(), 120);
    assert_eq!(max_velocity_sigma(), 40);
    assert_eq!(max_timing_abs_clamp_ticks(), 480);
    assert_eq!(max_notes_per_batch(), 16_384);
}

#[test]
fn deterministic_replay_is_bit_identical() {
    let profile = HumanizeProfile::default();
    let notes = make_batch(128);
    let a = build_humanize_plan(&profile, &notes, BTreeMap::new(), BTreeSet::new());
    let b = build_humanize_plan(&profile, &notes, BTreeMap::new(), BTreeSet::new());
    assert_eq!(a, b);
}

#[test]
fn different_seeds_produce_distinct_offsets() {
    let p1 = HumanizeProfile {
        seed: 101,
        ..HumanizeProfile::default()
    };
    let p2 = HumanizeProfile {
        seed: 202,
        ..HumanizeProfile::default()
    };
    let note = make_note(42, 3, 0, 960, 90, false);
    let o1 = humanize_note(&p1, &note, false, None);
    let o2 = humanize_note(&p2, &note, false, None);
    assert!(o1.is_ok() && o2.is_ok());
    assert_ne!(o1, o2);
}

#[test]
fn zero_amount_leaves_notes_unchanged() {
    let profile = HumanizeProfile {
        amount_permille: 0,
        ..HumanizeProfile::default()
    };
    let notes = make_batch(32);
    let plan = build_humanize_plan(&profile, &notes, BTreeMap::new(), BTreeSet::new());
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        for off in &p.offsets {
            assert_eq!(off.timing_delta_ticks, 0);
            assert_eq!(off.velocity_delta, 0);
            assert_eq!(off.duration_delta_ticks, 0);
        }
    }
}

#[test]
fn preserve_downbeat_and_locked_notes() {
    let profile = HumanizeProfile {
        preserve_downbeat: true,
        ..HumanizeProfile::default()
    };
    let notes = vec![
        make_note(1, 0, 0, 0, 100, true),
        make_note(2, 1, 0, 240, 100, false),
        make_note(3, 2, 0, 480, 100, false),
    ];
    let mut locked = BTreeSet::new();
    locked.insert(3);
    let plan = build_humanize_plan(&profile, &notes, BTreeMap::new(), locked);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.offsets[0].timing_delta_ticks, 0);
        assert_eq!(p.offsets[0].velocity_delta, 0);
        assert_eq!(p.offsets[2].timing_delta_ticks, 0);
        assert_eq!(p.offsets[2].velocity_delta, 0);
    }
}

#[test]
fn validation_rejects_invalid_profiles_with_chinese_messages() {
    let bad_ppq = HumanizeProfile {
        ppq: 480,
        ..HumanizeProfile::default()
    };
    assert_eq!(
        validate_profile(&bad_ppq),
        Err(HumanizeError::UnsupportedPpq { actual: 480 })
    );
    assert!(
        HumanizeError::UnsupportedPpq { actual: 480 }
            .to_string()
            .contains("不支持的时间基准")
    );

    let bad_sigma = HumanizeProfile {
        timing_sigma_ticks: 121,
        ..HumanizeProfile::default()
    };
    assert!(validate_profile(&bad_sigma).is_err());

    let bad_vel_sigma = HumanizeProfile {
        velocity_sigma: 41,
        ..HumanizeProfile::default()
    };
    assert!(validate_profile(&bad_vel_sigma).is_err());

    let bad_bounds = HumanizeProfile {
        velocity_min: 100,
        velocity_max: 50,
        ..HumanizeProfile::default()
    };
    assert!(validate_profile(&bad_bounds).is_err());

    let bad_trunc = HumanizeProfile {
        sigma_truncation_tenths: 4,
        ..HumanizeProfile::default()
    };
    assert!(validate_profile(&bad_trunc).is_err());

    let bad_corr = HumanizeProfile {
        timing_velocity_corr_milli: 1200,
        ..HumanizeProfile::default()
    };
    assert!(validate_profile(&bad_corr).is_err());
}

#[test]
fn duplicate_note_id_is_rejected() {
    let profile = HumanizeProfile::default();
    let notes = vec![
        make_note(7, 0, 0, 0, 80, true),
        make_note(7, 1, 0, 240, 80, false),
    ];
    let res = build_humanize_plan(&profile, &notes, BTreeMap::new(), BTreeSet::new());
    assert_eq!(res, Err(HumanizeError::DuplicateNoteId { note_id: 7 }));
}

#[test]
fn truncation_policies_stay_within_bounds() {
    let notes = make_batch(300);
    let policies = [
        TruncationPolicy::Clamp,
        TruncationPolicy::Fold,
        TruncationPolicy::Resample,
    ];
    for policy in policies {
        let profile = HumanizeProfile {
            timing_sigma_ticks: 80,
            timing_clamp_ticks: 90,
            velocity_sigma: 30,
            velocity_min: 20,
            velocity_max: 110,
            duration_sigma_ticks: 100,
            duration_clamp_ticks: 120,
            sigma_truncation_tenths: 15,
            policy,
            ..HumanizeProfile::default()
        };
        let plan = build_humanize_plan(&profile, &notes, BTreeMap::new(), BTreeSet::new());
        assert!(plan.is_ok());
        if let Ok(p) = plan {
            for off in &p.offsets {
                assert!(off.timing_delta_ticks.abs() <= 90);
                assert!(off.applied_velocity >= 20 && off.applied_velocity <= 110);
                assert!(off.applied_duration_ticks >= 1);
            }
        }
    }
}

#[test]
fn fold_into_bounds_is_symmetric_and_clamped() {
    let x = fold_into_bounds(3.5, 2.0);
    assert!((x - 0.5).abs() < 1e-9);
    let y = fold_into_bounds(-3.5, 2.0);
    assert!((y - (-0.5)).abs() < 1e-9);
    let z = fold_into_bounds(0.0, 0.0);
    assert_eq!(z, 0.0);
}

#[test]
fn empirical_distribution_and_correlation_follow_spec() {
    let profile = HumanizeProfile {
        seed: 0xABCD_EF01_2345_6789,
        timing_sigma_ticks: 24,
        timing_mean_bias_ticks: 5,
        timing_clamp_ticks: 160,
        velocity_sigma: 12,
        velocity_mean_bias: 0,
        velocity_min: 1,
        velocity_max: 127,
        sigma_truncation_tenths: 35,
        timing_velocity_corr_milli: 750,
        ..HumanizeProfile::default()
    };
    let notes = make_batch(1000);
    let plan = build_humanize_plan(&profile, &notes, BTreeMap::new(), BTreeSet::new());
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.stats.sample_count, 1000);
        assert!(p.stats.timing_mean > 0.0 && p.stats.timing_mean < 10.0);
        assert!(p.stats.timing_stddev > 18.0 && p.stats.timing_stddev < 30.0);
        assert!(p.stats.velocity_stddev > 8.0 && p.stats.velocity_stddev < 16.0);
        assert!(p.stats.empirical_corr > 0.6 && p.stats.empirical_corr < 0.9);
    }
}

#[test]
fn tick_floor_never_underflows_zero() {
    let profile = HumanizeProfile {
        timing_sigma_ticks: 0,
        timing_clamp_ticks: 120,
        timing_mean_bias_ticks: -90,
        ..HumanizeProfile::default()
    };
    let note = make_note(9, 0, 0, 10, 80, false);
    let res = humanize_note(&profile, &note, false, None);
    assert!(res.is_ok());
    if let Ok(off) = res {
        assert_eq!(off.applied_tick, 0);
        assert_eq!(off.timing_delta_ticks, -10);
        assert!(off.truncated_timing);
    }
}

#[test]
fn channel_override_applies_independently() {
    let profile = HumanizeProfile {
        timing_sigma_ticks: 0,
        velocity_sigma: 0,
        duration_sigma_ticks: 0,
        ..HumanizeProfile::default()
    };
    let mut overrides = BTreeMap::new();
    overrides.insert(
        2,
        ChannelConstraintOverride {
            timing_sigma_ticks: Some(30),
            velocity_sigma: Some(15),
            duration_sigma_ticks: None,
            timing_mean_bias_ticks: None,
            preserve_downbeat: None,
        },
    );
    let notes = vec![
        make_note(1, 0, 0, 960, 80, false),
        make_note(2, 0, 2, 960, 80, false),
    ];
    let plan = build_humanize_plan(&profile, &notes, overrides, BTreeSet::new());
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.offsets[0].timing_delta_ticks, 0);
        assert_eq!(p.offsets[0].velocity_delta, 0);
        let snap = export_constraint_snapshot(&p);
        assert_eq!(snap.len(), 2);
        assert!(snap.contains_key(&1) && snap.contains_key(&2));
    }
}

#[test]
fn legacy_ppq_conversion_is_exact_and_safe() {
    assert_eq!(invert_legacy_tick_to_canonical(480, 480), Ok(960));
    assert_eq!(invert_legacy_tick_to_canonical(-240, 480), Ok(-480));
    assert_eq!(invert_legacy_tick_to_canonical(960, 960), Ok(960));
    assert_eq!(
        invert_legacy_tick_to_canonical(100, 0),
        Err(HumanizeError::UnsupportedPpq { actual: 0 })
    );
}

#[test]
fn uniform_and_normal_primitives_are_finite() {
    let sa = derive_note_seed(7, 8, 9, GaussChannelTag::Timing, 0);
    let sb = derive_note_seed(7, 8, 9, GaussChannelTag::Timing, 1);
    let u = uniform_open_unit(sa);
    assert!(u > 0.0 && u < 1.0);
    let (z0, z1) = sample_standard_normal_pair(sa, sb);
    assert!(z0.is_finite() && z1.is_finite());
}
