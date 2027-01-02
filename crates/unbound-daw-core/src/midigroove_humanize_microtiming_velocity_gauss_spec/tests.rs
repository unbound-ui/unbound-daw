use super::{
    BeatAnchorRule, BeatAnchorStrength, ChordOrderMode, ConstraintAdjustmentKind, HumanizeConfig,
    HumanizeError, MidiNoteEvent, SplitMix64, TimeSignature, TimingReferenceUnit,
    classify_beat_anchor, humanize_sequence, ms_to_ticks, ticks_to_ms, verify_reproducibility,
};

fn build_note(
    note_id: u64,
    channel: u8,
    pitch: u8,
    start_tick: u64,
    duration_ticks: u64,
    velocity: u8,
) -> MidiNoteEvent {
    MidiNoteEvent {
        note_id,
        channel,
        pitch,
        start_tick,
        duration_ticks,
        velocity,
    }
}

#[test]
fn splitmix64_and_clt_gaussian_are_deterministic_and_well_formed() {
    let mut rng_a = SplitMix64::new(0x5eed_cafe_1234_5678);
    let mut rng_b = SplitMix64::new(0x5eed_cafe_1234_5678);
    assert_eq!(rng_a.state(), rng_b.state());

    for _ in 0..64 {
        assert_eq!(rng_a.next_u64(), rng_b.next_u64());
    }

    let mut gauss_rng = SplitMix64::from_domain_seed(2027, 99, 7);
    let mut sum = 0.0;
    let mut sum_sq = 0.0;
    let sample_count = 4000;
    let truncate = 2.5;
    for _ in 0..sample_count {
        let z = gauss_rng.next_clt_gaussian(12, truncate);
        assert!(z >= -truncate && z <= truncate);
        sum += z;
        sum_sq += z * z;
    }
    let mean = sum / f64::from(sample_count);
    let variance = (sum_sq / f64::from(sample_count)) - mean * mean;
    assert!(mean.abs() < 0.08);
    assert!(variance > 0.70 && variance < 1.15);
}

#[test]
fn beat_anchor_classification_covers_4_4_and_6_8_meters() {
    let sig_4_4 = match TimeSignature::new(4, 4) {
        Ok(sig) => sig,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let p0 = match classify_beat_anchor(0, 480, sig_4_4) {
        Ok(pos) => pos,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(p0.bar_index, 0);
    assert_eq!(p0.beat_index, 0);
    assert_eq!(p0.strength, BeatAnchorStrength::Downbeat);
    assert_eq!(p0.strength.label_zh(), "小节首强拍");

    let p2 = match classify_beat_anchor(960, 480, sig_4_4) {
        Ok(pos) => pos,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(p2.strength, BeatAnchorStrength::SecondaryStrong);
    assert_eq!(p2.strength.label_zh(), "次强拍");

    let p1 = match classify_beat_anchor(480, 480, sig_4_4) {
        Ok(pos) => pos,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(p1.strength, BeatAnchorStrength::WeakBeat);
    assert_eq!(p1.strength.label_zh(), "常规弱拍");

    let sub = match classify_beat_anchor(240, 480, sig_4_4) {
        Ok(pos) => pos,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(sub.strength, BeatAnchorStrength::Subdivision);
    assert_eq!(sub.strength.label_zh(), "细分切分拍");

    let sig_6_8 = match TimeSignature::new(6, 8) {
        Ok(sig) => sig,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(sig_6_8.beat_ticks(480), 240);
    assert_eq!(sig_6_8.bar_ticks(480), 1440);
    let compound_secondary = match classify_beat_anchor(720, 480, sig_6_8) {
        Ok(pos) => pos,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(
        compound_secondary.strength,
        BeatAnchorStrength::SecondaryStrong
    );
}

#[test]
fn beat_anchor_weighting_and_downbeat_lock_behave_as_specified() {
    let mut cfg = HumanizeConfig::studio_default(4242);
    cfg.beat_weights.anchor_lock_downbeat = true;
    cfg.timing.unit = TimingReferenceUnit::Ticks;
    cfg.timing.sigma_ticks = 20.0;

    let mut notes = Vec::new();
    for bar in 0..8_u64 {
        let base = bar * 1920;
        notes.push(build_note(bar * 4 + 1, 0, 60, base, 200, 90));
        notes.push(build_note(bar * 4 + 2, 0, 62, base + 480, 200, 90));
        notes.push(build_note(bar * 4 + 3, 0, 64, base + 960, 200, 90));
        notes.push(build_note(bar * 4 + 4, 0, 65, base + 1200, 200, 90));
    }

    let report = match humanize_sequence(&cfg, &notes) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };

    assert_eq!(report.audit.downbeat_locks_count, 8);
    for item in &report.notes {
        if item.beat_anchor.strength == BeatAnchorStrength::Downbeat {
            assert_eq!(item.final_timing_offset_ticks, 0);
            assert!(
                item.adjustments
                    .contains(&ConstraintAdjustmentKind::DownbeatAnchorLocked)
            );
        }
    }

    let downbeat_bucket = report
        .audit
        .anchor_breakdown
        .get(&BeatAnchorStrength::Downbeat);
    let sub_bucket = report
        .audit
        .anchor_breakdown
        .get(&BeatAnchorStrength::Subdivision);
    match (downbeat_bucket, sub_bucket) {
        (Some(d), Some(s)) => {
            assert_eq!(d.mean_abs_offset_ticks, 0.0);
            assert!(s.mean_abs_offset_ticks > d.mean_abs_offset_ticks);
        }
        _ => assert!(false, "缺少节拍锚点统计分桶"),
    }
}

#[test]
fn push_pull_bias_and_dual_reference_units_convert_accurately() {
    let ticks_at_120 = ms_to_ticks(10.0, 480, 120.0);
    assert!((ticks_at_120 - 9.6).abs() < 1e-6);
    let roundtrip_ms = ticks_to_ms(ticks_at_120, 480, 120.0);
    assert!((roundtrip_ms - 10.0).abs() < 1e-6);
    assert_eq!(ticks_to_ms(10.0, 0, 120.0), 0.0);

    let mut push_cfg = HumanizeConfig::studio_default(777);
    push_cfg.timing.unit = TimingReferenceUnit::Milliseconds;
    push_cfg.timing.sigma_ms = 2.0;
    push_cfg.timing.push_pull_bias_ms = -15.0;

    let mut pull_cfg = push_cfg.clone();
    pull_cfg.timing.push_pull_bias_ms = 15.0;

    let mut hybrid_max_cfg = push_cfg.clone();
    hybrid_max_cfg.timing.unit = TimingReferenceUnit::HybridMax;
    hybrid_max_cfg.timing.sigma_ticks = 18.0;
    hybrid_max_cfg.timing.push_pull_bias_ticks = 20.0;

    let mut notes = Vec::new();
    for i in 0..16_u64 {
        notes.push(build_note(i + 1, 0, 60, 1920 + i * 240, 120, 88));
    }

    let push_report = match humanize_sequence(&push_cfg, &notes) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let pull_report = match humanize_sequence(&pull_cfg, &notes) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let hybrid_report = match humanize_sequence(&hybrid_max_cfg, &notes) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };

    assert!(push_report.audit.timing_stats.mean_ticks < -5.0);
    assert!(pull_report.audit.timing_stats.mean_ticks > 5.0);
    assert!(hybrid_report.audit.timing_stats.mean_ticks > 5.0);
}

#[test]
fn chord_spread_clamp_and_order_anti_inversion_work_for_all_modes() {
    let chord_notes = vec![
        build_note(10, 0, 60, 960, 400, 92),
        build_note(11, 0, 64, 962, 400, 90),
        build_note(12, 0, 67, 964, 400, 88),
        build_note(13, 0, 72, 966, 400, 86),
    ];

    for mode in [
        ChordOrderMode::PreserveOriginal,
        ChordOrderMode::LowToHigh,
        ChordOrderMode::HighToLow,
    ] {
        let mut cfg = HumanizeConfig::studio_default(9991);
        cfg.timing.unit = TimingReferenceUnit::Ticks;
        cfg.timing.sigma_ticks = 35.0;
        cfg.timing.max_abs_offset_ticks = 60;
        cfg.chord_legato.chord_window_ticks = 12;
        cfg.chord_legato.max_chord_spread_ticks = 8;
        cfg.chord_legato.chord_order_mode = mode;

        let report = match humanize_sequence(&cfg, &chord_notes) {
            Ok(r) => r,
            Err(err) => {
                assert!(false, "{}", err);
                return;
            }
        };

        assert_eq!(report.audit.chord_clusters_detected, 1);

        let mut starts: Vec<u64> = report
            .notes
            .iter()
            .map(|n| n.humanized.start_tick)
            .collect();
        let min_s = match starts.iter().copied().min() {
            Some(v) => v,
            None => 0,
        };
        let max_s = match starts.iter().copied().max() {
            Some(v) => v,
            None => 0,
        };
        assert!(max_s.saturating_sub(min_s) <= 8);

        match mode {
            ChordOrderMode::PreserveOriginal | ChordOrderMode::LowToHigh => {
                for w in starts.windows(2) {
                    assert!(w[0] <= w[1]);
                }
            }
            ChordOrderMode::HighToLow => {
                starts.reverse();
                for w in starts.windows(2) {
                    assert!(w[0] <= w[1]);
                }
            }
        }
    }
}

#[test]
fn same_pitch_legato_prevents_inversion_and_overlap() {
    let mut cfg = HumanizeConfig::studio_default(314159);
    cfg.timing.unit = TimingReferenceUnit::Ticks;
    cfg.timing.sigma_ticks = 30.0;
    cfg.timing.max_abs_offset_ticks = 40;
    cfg.velocity_gate.gate_sigma_ratio = 0.20;
    cfg.velocity_gate.max_gate_ratio = 1.40;
    cfg.chord_legato.min_same_pitch_separation_ticks = 6;
    cfg.chord_legato.min_same_pitch_gap_ticks = 3;
    cfg.chord_legato.prevent_same_pitch_overlap = true;

    let notes = vec![
        build_note(1, 0, 60, 480, 120, 90),
        build_note(2, 0, 60, 600, 120, 95),
        build_note(3, 0, 60, 720, 120, 85),
        build_note(4, 0, 60, 840, 120, 92),
    ];

    let report = match humanize_sequence(&cfg, &notes) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };

    for pair in report.notes.windows(2) {
        let prev = pair[0].humanized;
        let next = pair[1].humanized;
        assert!(next.start_tick >= prev.start_tick + 6);
        assert!(prev.end_tick() + 3 <= next.start_tick);
    }
}

#[test]
fn velocity_gate_coupling_and_reproducibility_audit_are_exact() {
    let mut cfg = HumanizeConfig::studio_default(20270101);
    cfg.velocity_gate.velocity_sigma = 0.0;
    cfg.velocity_gate.gate_sigma_ratio = 0.0;
    cfg.velocity_gate.velocity_gate_coupling = 0.8;
    cfg.beat_weights.downbeat = BeatAnchorRule {
        timing_weight: 0.0,
        velocity_weight: 0.0,
        velocity_accent_bias: 16.0,
        push_pull_scale: 0.0,
    };
    cfg.beat_weights.subdivision = BeatAnchorRule {
        timing_weight: 0.0,
        velocity_weight: 0.0,
        velocity_accent_bias: -16.0,
        push_pull_scale: 0.0,
    };

    let notes = vec![
        build_note(100, 1, 60, 0, 400, 80),
        build_note(101, 1, 62, 240, 400, 80),
    ];

    let report = match humanize_sequence(&cfg, &notes) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };

    assert_eq!(report.notes[0].humanized.velocity, 96);
    assert_eq!(report.notes[1].humanized.velocity, 64);
    assert!(report.notes[0].humanized.duration_ticks > 400);
    assert!(report.notes[1].humanized.duration_ticks < 400);
    assert!(report.audit.velocity_stats.max_velocity == 96);
    assert!(report.audit.velocity_stats.min_velocity == 64);
    assert!(!report.audit.diagnostics.is_empty());

    let check_ok = match verify_reproducibility(&cfg, &notes, &report) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert!(check_ok.is_reproducible);
    assert!(check_ok.mismatched_note_ids.is_empty());
    assert!(check_ok.summary_zh.contains("可复现审计通过"));

    let mut tampered = report.clone();
    tampered.notes[0].humanized.velocity = 95;
    tampered.audit.output_fingerprint ^= 1;
    let check_fail = match verify_reproducibility(&cfg, &notes, &tampered) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert!(!check_fail.is_reproducible);
    assert_eq!(check_fail.mismatched_note_ids, vec![100]);
    assert!(check_fail.summary_zh.contains("可复现审计失败"));
}

#[test]
fn validation_errors_and_adjustment_labels_are_simplified_chinese() {
    let mut bad_cfg = HumanizeConfig::studio_default(1);
    bad_cfg.ppq = 0;
    let err_ppq = humanize_sequence(&bad_cfg, &[]);
    assert!(matches!(err_ppq, Err(HumanizeError::InvalidPpq(0))));
    if let Err(err) = err_ppq {
        assert!(err.to_string().contains("无效的四分音符分辨率"));
    }

    let mut bad_bpm = HumanizeConfig::studio_default(1);
    bad_bpm.tempo_bpm = 10.0;
    assert!(matches!(
        humanize_sequence(&bad_bpm, &[]),
        Err(HumanizeError::InvalidTempoBpm(_))
    ));

    let mut bad_clt = HumanizeConfig::studio_default(1);
    bad_clt.clt_samples = 2;
    assert!(matches!(
        humanize_sequence(&bad_clt, &[]),
        Err(HumanizeError::InvalidCltSamples(2))
    ));

    let mut bad_vel = HumanizeConfig::studio_default(1);
    bad_vel.velocity_gate.min_velocity = 100;
    bad_vel.velocity_gate.max_velocity = 80;
    assert!(matches!(
        humanize_sequence(&bad_vel, &[]),
        Err(HumanizeError::InvalidVelocityRange { .. })
    ));

    let cfg = HumanizeConfig::studio_default(1);
    let dup_notes = vec![
        build_note(5, 0, 60, 0, 120, 80),
        build_note(5, 0, 64, 120, 120, 80),
    ];
    assert!(matches!(
        humanize_sequence(&cfg, &dup_notes),
        Err(HumanizeError::DuplicateNoteId(5))
    ));

    let bad_pitch = vec![build_note(6, 0, 128, 0, 120, 80)];
    assert!(matches!(
        humanize_sequence(&cfg, &bad_pitch),
        Err(HumanizeError::InvalidNote { note_id: 6, .. })
    ));

    let all_kinds = [
        ConstraintAdjustmentKind::DownbeatAnchorLocked,
        ConstraintAdjustmentKind::NonNegativeStartClamped,
        ConstraintAdjustmentKind::MaxOffsetClamped,
        ConstraintAdjustmentKind::ChordSpreadClamped,
        ConstraintAdjustmentKind::ChordOrderPreserved,
        ConstraintAdjustmentKind::SamePitchInversionPrevented,
        ConstraintAdjustmentKind::LegatoOverlapTrimmed,
    ];
    for kind in all_kinds {
        assert!(!kind.label_zh().is_empty());
    }
}
