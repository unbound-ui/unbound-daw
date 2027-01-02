use super::*;

#[test]
fn canonical_constants_match_spec() {
    assert_eq!(canonical_ppq(), 960);
    assert_eq!(max_timing_cap_ticks(), 120);
    assert_eq!(max_velocity_cap(), 40);
}

#[test]
fn policy_validation_accepts_default_and_rejects_invalid() {
    let default_policy = HumanizeGaussPolicy::default();
    assert!(validate_policy(&default_policy).is_ok());

    let mut bad_ppq = default_policy.clone();
    bad_ppq.ppq = 480;
    assert_eq!(
        validate_policy(&bad_ppq),
        Err(HumanizeGaussError::InvalidPpq { actual: 480 })
    );

    let mut bad_timing = default_policy.clone();
    bad_timing.max_timing_ticks = 121;
    assert_eq!(
        validate_policy(&bad_timing),
        Err(HumanizeGaussError::TimingLimitExceeded {
            requested: 121,
            max_allowed: 120,
        })
    );

    let mut bad_vel = default_policy.clone();
    bad_vel.max_velocity_delta = 41;
    assert_eq!(
        validate_policy(&bad_vel),
        Err(HumanizeGaussError::VelocityLimitExceeded {
            requested: 41,
            max_allowed: 40,
        })
    );

    let mut bad_samples = default_policy.clone();
    bad_samples.gauss_samples = 1;
    assert_eq!(
        validate_policy(&bad_samples),
        Err(HumanizeGaussError::InvalidGaussianSamples {
            samples: 1,
            min_allowed: 2,
            max_allowed: 12,
        })
    );

    let mut bad_range = default_policy.clone();
    bad_range.min_velocity = 100;
    bad_range.max_velocity = 80;
    assert_eq!(
        validate_policy(&bad_range),
        Err(HumanizeGaussError::InvalidVelocityRange {
            min_vel: 100,
            max_vel: 80,
        })
    );

    let mut bad_bps = default_policy;
    bad_bps.timing_intensity_bps = 10_001;
    assert_eq!(
        validate_policy(&bad_bps),
        Err(HumanizeGaussError::InvalidIntensityBps {
            intensity_bps: 10_001,
        })
    );
}

#[test]
fn error_display_is_simplified_chinese() {
    let err = HumanizeGaussError::TimingLimitExceeded {
        requested: 200,
        max_allowed: 120,
    };
    let text = err.to_string();
    assert!(text.contains("时值微偏移上限超界"));
    assert!(text.contains("200"));
    assert!(text.contains("120"));

    let vel_err = HumanizeGaussError::InvalidNoteVelocity {
        note_id: 7,
        velocity: 0,
    };
    assert!(vel_err.to_string().contains("力度值无效"));
}

#[test]
fn splitmix64_and_pseudo_gaussian_are_deterministic_and_bounded() {
    assert_eq!(splitmix64(42), splitmix64(42));
    assert_ne!(splitmix64(42), splitmix64(43));

    for seed in 0..256_u64 {
        let s = sample_pseudo_gaussian_q15(seed, 6);
        assert!(s >= -32_767 && s <= 32_767);
    }
}

#[test]
fn deterministic_batch_matches_bit_for_bit() {
    let policy = HumanizeGaussPolicy {
        seed: 2027_0102,
        max_timing_ticks: 30,
        max_velocity_delta: 16,
        gauss_samples: 6,
        ..HumanizeGaussPolicy::default()
    };
    let mut notes = Vec::new();
    for idx in 0..128_u64 {
        notes.push(HumanizeNoteInput {
            note_id: idx + 1,
            step_index: (idx % 16) as u32,
            channel_tag: (idx % 16) as u8,
            tick: 960 + idx * 240,
            velocity: 90,
        });
    }
    let first = apply_humanize_batch(&policy, &notes);
    let second = apply_humanize_batch(&policy, &notes);
    assert!(first.is_ok());
    assert_eq!(first, second);

    if let Ok(report) = first {
        assert_eq!(report.offsets.len(), 128);
        assert!(report.max_abs_timing_offset <= 30);
        assert!(report.max_abs_velocity_offset <= 16);
        let hist = compute_timing_histogram(&report.offsets);
        assert!(!hist.is_empty());
        assert_eq!(summarize_batch_verdict(&report), HumanizeAuditVerdict::Pass);
    }
}

#[test]
fn non_negative_tick_and_velocity_clamping_work() {
    let policy = HumanizeGaussPolicy {
        seed: 99,
        max_timing_ticks: 120,
        max_velocity_delta: 40,
        min_velocity: 20,
        max_velocity: 110,
        ..HumanizeGaussPolicy::default()
    };

    let low_note = HumanizeNoteInput {
        note_id: 1,
        step_index: 0,
        channel_tag: 0,
        tick: 0,
        velocity: 20,
    };
    let high_note = HumanizeNoteInput {
        note_id: 2,
        step_index: 1,
        channel_tag: 0,
        tick: 480,
        velocity: 110,
    };
    let report = apply_humanize_batch(&policy, &[low_note, high_note]);
    assert!(report.is_ok());
    if let Ok(r) = report {
        for off in r.offsets.values() {
            assert!(off.humanized_velocity >= 20 && off.humanized_velocity <= 110);
            assert!(off.timing_offset_ticks >= -120 && off.timing_offset_ticks <= 120);
            assert!(off.velocity_offset >= -40 && off.velocity_offset <= 40);
        }
    }
}

#[test]
fn rejects_duplicate_note_and_invalid_channel_or_velocity() {
    let policy = HumanizeGaussPolicy::default();
    let n1 = HumanizeNoteInput {
        note_id: 10,
        step_index: 0,
        channel_tag: 0,
        tick: 960,
        velocity: 80,
    };
    assert_eq!(
        apply_humanize_batch(&policy, &[n1.clone(), n1]),
        Err(HumanizeGaussError::DuplicateNoteId { note_id: 10 })
    );

    let bad_ch = HumanizeNoteInput {
        note_id: 11,
        step_index: 0,
        channel_tag: 16,
        tick: 960,
        velocity: 80,
    };
    assert_eq!(
        compute_note_offset(&policy, &bad_ch),
        Err(HumanizeGaussError::ChannelTagOutOfRange { channel_tag: 16 })
    );

    let bad_vel = HumanizeNoteInput {
        note_id: 12,
        step_index: 0,
        channel_tag: 0,
        tick: 960,
        velocity: 128,
    };
    assert_eq!(
        compute_note_offset(&policy, &bad_vel),
        Err(HumanizeGaussError::InvalidNoteVelocity {
            note_id: 12,
            velocity: 128,
        })
    );
}
