use std::collections::BTreeSet;

use super::{
    HumanizeError, HumanizeLane, HumanizeNoteInput, HumanizePolicy, apply_humanize_batch,
    apply_humanize_note, canonical_ppq, clamp_z_milli, compute_timing_offset_ticks,
    compute_velocity_delta, default_clamp_sigma_multiplier_milli, derive_lane_seed, max_note_count,
    max_timing_bound_ticks, max_timing_sigma_ticks, max_velocity_bound, max_velocity_sigma,
    pseudo_gaussian_z_milli, summarize_distribution_stats, verify_bit_exact_reproducibility,
};

fn sample_note(id: u64, tick: u64, vel: u8, channel: u8) -> HumanizeNoteInput {
    HumanizeNoteInput {
        note_id: id,
        step_index: (id % 16) as u32,
        channel,
        note_on_tick: tick,
        duration_ticks: 240,
        velocity: vel,
    }
}

#[test]
fn canonical_constants_match_spec() {
    assert_eq!(canonical_ppq(), 960);
    assert_eq!(max_timing_sigma_ticks(), 120);
    assert_eq!(max_timing_bound_ticks(), 480);
    assert_eq!(max_velocity_sigma(), 40);
    assert_eq!(max_velocity_bound(), 64);
    assert_eq!(default_clamp_sigma_multiplier_milli(), 3_000);
    assert_eq!(max_note_count(), 16_384);
}

#[test]
fn policy_validation_accepts_default_and_rejects_boundaries() {
    let ok = HumanizePolicy::default_spec(42);
    assert!(ok.validate().is_ok());

    let mut bad_ppq = ok.clone();
    bad_ppq.ppq = 480;
    assert_eq!(
        bad_ppq.validate(),
        Err(HumanizeError::InvalidPpq { actual: 480 })
    );

    let mut bad_t_sigma = ok.clone();
    bad_t_sigma.timing_sigma_ticks = 121;
    assert!(matches!(
        bad_t_sigma.validate(),
        Err(HumanizeError::TimingSigmaOutOfRange { .. })
    ));

    let mut bad_t_bound = ok.clone();
    bad_t_bound.timing_max_abs_ticks = 481;
    assert!(matches!(
        bad_t_bound.validate(),
        Err(HumanizeError::TimingBoundOutOfRange { .. })
    ));

    let mut bad_v_sigma = ok.clone();
    bad_v_sigma.velocity_sigma = 41;
    assert!(matches!(
        bad_v_sigma.validate(),
        Err(HumanizeError::VelocitySigmaOutOfRange { .. })
    ));

    let mut bad_v_bound = ok.clone();
    bad_v_bound.velocity_max_abs = 65;
    assert!(matches!(
        bad_v_bound.validate(),
        Err(HumanizeError::VelocityBoundOutOfRange { .. })
    ));

    let mut bad_clamp = ok.clone();
    bad_clamp.clamp_sigma_multiplier_milli = 999;
    assert!(matches!(
        bad_clamp.validate(),
        Err(HumanizeError::ClampMultiplierOutOfRange { .. })
    ));

    let mut bad_strength = ok.clone();
    bad_strength.strength_permille = 1_001;
    assert!(matches!(
        bad_strength.validate(),
        Err(HumanizeError::InvalidStrength { .. })
    ));

    let mut bad_vel_range = ok.clone();
    bad_vel_range.min_velocity = 100;
    bad_vel_range.max_velocity = 50;
    assert!(matches!(
        bad_vel_range.validate(),
        Err(HumanizeError::InvalidVelocityRange { .. })
    ));

    let mut bad_t_bias = ok.clone();
    bad_t_bias.timing_bias_ticks = 241;
    assert!(matches!(
        bad_t_bias.validate(),
        Err(HumanizeError::InvalidTimingBias { .. })
    ));

    let mut bad_v_bias = ok.clone();
    bad_v_bias.velocity_bias = -49;
    assert!(matches!(
        bad_v_bias.validate(),
        Err(HumanizeError::InvalidVelocityBias { .. })
    ));
}

#[test]
fn error_display_messages_are_chinese() {
    let err = HumanizeError::InvalidPpq { actual: 480 };
    let msg = err.to_string();
    assert!(msg.contains("PPQ 基准无效"));
    assert!(msg.contains("960"));

    let dup = HumanizeError::DuplicateNoteId { note_id: 7 };
    assert!(dup.to_string().contains("重复音符标识"));

    let vel = HumanizeError::InvalidVelocity {
        note_id: 3,
        velocity: 0,
    };
    assert!(vel.to_string().contains("力度无效"));
}

#[test]
fn lane_seeds_are_distinct_across_lanes_and_inputs() {
    let a = derive_lane_seed(123, 1, 0, 0, HumanizeLane::Timing);
    let b = derive_lane_seed(123, 1, 0, 0, HumanizeLane::Velocity);
    let c = derive_lane_seed(123, 1, 0, 0, HumanizeLane::Duration);
    let d = derive_lane_seed(124, 1, 0, 0, HumanizeLane::Timing);
    assert_ne!(a, b);
    assert_ne!(b, c);
    assert_ne!(a, c);
    assert_ne!(a, d);
}

#[test]
fn pseudo_gaussian_distribution_matches_normal_properties() {
    let count = 4_000_u64;
    let mut samples = Vec::with_capacity(count as usize);
    for id in 0..count {
        let z = pseudo_gaussian_z_milli(
            0x2027_0102_u64,
            id,
            (id % 32) as u32,
            (id % 4) as u8,
            HumanizeLane::Timing,
        );
        assert!((-6_000..=6_000).contains(&z));
        samples.push(z);
    }

    let stats = summarize_distribution_stats(&samples);
    assert_eq!(stats.sample_count, count as usize);
    assert!(stats.mean_milli.abs() < 80);
    assert!((850..=1_150).contains(&stats.variance_milli));
    assert!((640..=720).contains(&stats.within_one_sigma_permille));
    assert!((930..=975).contains(&stats.within_two_sigma_permille));
    assert!(stats.within_three_sigma_permille >= 990);
}

#[test]
fn clamp_z_milli_bounds_and_flags() {
    assert_eq!(clamp_z_milli(2_500, 3_000), (2_500, false));
    assert_eq!(clamp_z_milli(3_000, 3_000), (3_000, false));
    assert_eq!(clamp_z_milli(3_001, 3_000), (3_000, true));
    assert_eq!(clamp_z_milli(-4_200, 3_000), (-3_000, true));
}

#[test]
fn negative_tick_and_velocity_bounds_are_clamped() {
    let mut policy = HumanizePolicy::default_spec(99);
    policy.timing_sigma_ticks = 60;
    policy.timing_max_abs_ticks = 200;
    policy.timing_bias_ticks = -120;
    policy.velocity_sigma = 25;
    policy.velocity_max_abs = 60;
    policy.velocity_bias = -40;
    policy.min_velocity = 10;
    policy.max_velocity = 120;

    let note = sample_note(10, 5, 15, 0);
    let res = match apply_humanize_note(&policy, &note) {
        Ok(value) => value,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    assert_eq!(res.adjusted_tick, 0);
    assert_eq!(res.timing_delta_ticks, -5);
    assert!(res.timing_clamped);
    assert!(res.adjusted_velocity >= 10 && res.adjusted_velocity <= 120);
}

#[test]
fn channel_filter_and_zero_strength_bypass_humanize() {
    let mut policy = HumanizePolicy::default_spec(77);
    let mut allowed = BTreeSet::new();
    allowed.insert(2);
    policy.channel_filter = allowed;

    let skipped = sample_note(1, 960, 100, 0);
    assert_eq!(
        compute_timing_offset_ticks(&policy, &skipped),
        (0, 0, false)
    );
    assert_eq!(compute_velocity_delta(&policy, &skipped), (0, 0, false));

    policy.strength_permille = 0;
    let active_ch = sample_note(2, 960, 100, 2);
    assert_eq!(
        compute_timing_offset_ticks(&policy, &active_ch),
        (0, 0, false)
    );
    assert_eq!(compute_velocity_delta(&policy, &active_ch), (0, 0, false));
}

#[test]
fn batch_rejects_duplicates_and_invalid_notes() {
    let policy = HumanizePolicy::default_spec(1);
    let notes = vec![sample_note(5, 0, 90, 0), sample_note(5, 480, 90, 0)];
    assert_eq!(
        apply_humanize_batch(&policy, &notes),
        Err(HumanizeError::DuplicateNoteId { note_id: 5 })
    );

    let bad_vel = sample_note(8, 0, 0, 0);
    assert_eq!(
        apply_humanize_note(&policy, &bad_vel),
        Err(HumanizeError::InvalidVelocity {
            note_id: 8,
            velocity: 0
        })
    );

    let mut bad_dur = sample_note(9, 0, 90, 0);
    bad_dur.duration_ticks = 0;
    assert_eq!(
        apply_humanize_note(&policy, &bad_dur),
        Err(HumanizeError::InvalidDuration {
            note_id: 9,
            duration_ticks: 0
        })
    );
}

#[test]
fn batch_report_is_bit_exact_and_summarizes_by_channel() {
    let policy = HumanizePolicy::default_spec(0xABCD_1234_u64);
    let notes: Vec<HumanizeNoteInput> = (1..=64_u64)
        .map(|i| sample_note(i, i * 240, 80, (i % 3) as u8))
        .collect();

    let ok = match verify_bit_exact_reproducibility(&policy, &notes) {
        Ok(value) => value,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    assert!(ok);

    let report = match apply_humanize_batch(&policy, &notes) {
        Ok(value) => value,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    assert_eq!(report.notes.len(), 64);
    assert_eq!(report.channel_summaries.len(), 3);
    let total_summarized: usize = report
        .channel_summaries
        .values()
        .map(|s| s.note_count)
        .sum();
    assert_eq!(total_summarized, 64);
}
