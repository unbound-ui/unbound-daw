use super::*;

fn sample_pattern() -> Vec<MidiNoteEvent> {
    vec![
        MidiNoteEvent {
            note_id: 101,
            channel: 9,
            pitch: 36,
            start_tick: 0,
            duration_ticks: 120,
            velocity: 118,
        },
        MidiNoteEvent {
            note_id: 102,
            channel: 9,
            pitch: 42,
            start_tick: 240,
            duration_ticks: 60,
            velocity: 84,
        },
        MidiNoteEvent {
            note_id: 103,
            channel: 9,
            pitch: 38,
            start_tick: 480,
            duration_ticks: 120,
            velocity: 108,
        },
        MidiNoteEvent {
            note_id: 104,
            channel: 0,
            pitch: 60,
            start_tick: 960,
            duration_ticks: 480,
            velocity: 72,
        },
        MidiNoteEvent {
            note_id: 105,
            channel: 0,
            pitch: 64,
            start_tick: 1920,
            duration_ticks: 480,
            velocity: 22,
        },
    ]
}

#[test]
fn seed_reproducibility_is_bit_exact() {
    let notes = sample_pattern();
    let cfg = HumanizeConfig::default_groove(HumanizeSeed::new(42, 7));
    let snapshot = match verify_reproducibility(&notes, &cfg) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "意外失败: {e}");
            return;
        }
    };
    let r1 = match humanize_notes(&notes, &cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外失败: {e}");
            return;
        }
    };
    assert_eq!(snapshot.digest_fnv64, r1.summary.digest_fnv64);
    assert_eq!(snapshot.note_count, notes.len());
}

#[test]
fn input_order_does_not_affect_output() {
    let notes = sample_pattern();
    let mut reversed = notes.clone();
    reversed.reverse();
    let cfg = HumanizeConfig::default_groove(HumanizeSeed::new(99, 13));
    let a = match humanize_notes(&notes, &cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外失败: {e}");
            return;
        }
    };
    let b = match humanize_notes(&reversed, &cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外失败: {e}");
            return;
        }
    };
    assert_eq!(a.summary.digest_fnv64, b.summary.digest_fnv64);
    assert_eq!(a.events, b.events);
    assert_eq!(a.deltas, b.deltas);
}

#[test]
fn different_seeds_produce_distinct_results() {
    let notes = sample_pattern();
    let c1 = HumanizeConfig::default_groove(HumanizeSeed::new(1, 1));
    let c2 = HumanizeConfig::default_groove(HumanizeSeed::new(2, 1));
    let r1 = match humanize_notes(&notes, &c1) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外失败: {e}");
            return;
        }
    };
    let r2 = match humanize_notes(&notes, &c2) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外失败: {e}");
            return;
        }
    };
    assert_ne!(r1.summary.digest_fnv64, r2.summary.digest_fnv64);
    let diffs = diff_results(&r1, &r2);
    assert!(!diffs.is_empty());
}

#[test]
fn per_note_seed_isolation_holds_for_subset() {
    let notes = sample_pattern();
    let cfg = HumanizeConfig::default_groove(HumanizeSeed::new(2027, 5));
    let full = match humanize_notes(&notes, &cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外失败: {e}");
            return;
        }
    };
    let mut selected = BTreeSet::new();
    selected.insert(102);
    selected.insert(104);
    let sub = match humanize_subset(&notes, &selected, &cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外失败: {e}");
            return;
        }
    };
    for note_id in [102u64, 104u64] {
        let f_ev = full.events.iter().find(|n| n.note_id == note_id);
        let s_ev = sub.events.iter().find(|n| n.note_id == note_id);
        assert_eq!(f_ev, s_ev);
    }
    for note_id in [101u64, 103u64, 105u64] {
        let orig = notes.iter().find(|n| n.note_id == note_id);
        let s_ev = sub.events.iter().find(|n| n.note_id == note_id);
        assert_eq!(orig, s_ev);
    }
}

#[test]
fn zero_strength_is_identity_transform() {
    let notes = sample_pattern();
    let mut cfg = HumanizeConfig::default_groove(HumanizeSeed::new(55, 8));
    cfg.timing_strength_pct = 0;
    cfg.velocity_strength_pct = 0;
    let res = match humanize_notes(&notes, &cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外失败: {e}");
            return;
        }
    };
    assert_eq!(res.events, notes);
    assert_eq!(res.summary.max_abs_timing_offset_ticks, 0);
    assert_eq!(res.summary.max_abs_velocity_delta, 0);
    assert!(res.summary.touched_note_ids.is_empty());
}

#[test]
fn downbeat_protection_and_clamping_rules() {
    let notes = vec![
        MidiNoteEvent {
            note_id: 1,
            channel: 9,
            pitch: 36,
            start_tick: 0,
            duration_ticks: 100,
            velocity: 127,
        },
        MidiNoteEvent {
            note_id: 2,
            channel: 9,
            pitch: 38,
            start_tick: 1920,
            duration_ticks: 100,
            velocity: 1,
        },
    ];
    let mut cfg = HumanizeConfig::default_groove(HumanizeSeed::new(777, 1));
    cfg.max_early_ticks = 40;
    cfg.max_late_ticks = 40;
    cfg.timing_strength_pct = 100;
    cfg.velocity_max_delta = 30;
    cfg.velocity_strength_pct = 100;
    cfg.min_velocity = 10;
    cfg.max_velocity = 120;
    cfg.preserve_downbeat_ticks = Some(1920);
    cfg.downbeat_scale_pct = 0;

    let res = match humanize_notes(&notes, &cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外失败: {e}");
            return;
        }
    };
    assert_eq!(res.summary.downbeat_protected_count, 2);
    for d in &res.deltas {
        assert!(d.on_downbeat);
        assert_eq!(d.timing_offset_ticks, 0);
    }
    for ev in &res.events {
        assert!(ev.velocity >= cfg.min_velocity && ev.velocity <= cfg.max_velocity);
        assert!(ev.duration_ticks >= 1);
    }
    assert!(res.summary.clamped_velocity_count >= 1);
}

#[test]
fn validation_rejects_invalid_inputs_in_chinese() {
    let notes = sample_pattern();
    let mut cfg = HumanizeConfig::default_groove(HumanizeSeed::new(1, 2));
    cfg.ppq = 0;
    let err = humanize_notes(&notes, &cfg).err();
    assert!(err.as_ref().is_some_and(|e| e.to_string().contains("PPQ")));

    let mut cfg_bias = HumanizeConfig::default_groove(HumanizeSeed::new(1, 2));
    cfg_bias.timing_bias_permille = 1500;
    let err_bias = humanize_notes(&notes, &cfg_bias).err();
    assert!(
        err_bias
            .as_ref()
            .is_some_and(|e| e.to_string().contains("千分比"))
    );

    let dup = vec![notes[0].clone(), notes[0].clone()];
    let ok_cfg = HumanizeConfig::default_groove(HumanizeSeed::new(1, 2));
    let err_dup = humanize_notes(&dup, &ok_cfg).err();
    assert!(
        err_dup
            .as_ref()
            .is_some_and(|e| e.to_string().contains("重复"))
    );

    let empty_sel = BTreeSet::new();
    let err_sel = humanize_subset(&notes, &empty_sel, &ok_cfg).err();
    assert!(
        err_sel
            .as_ref()
            .is_some_and(|e| e.to_string().contains("为空"))
    );
}

#[test]
fn snapshot_verification_detects_tampering() {
    let notes = sample_pattern();
    let cfg = HumanizeConfig::default_groove(HumanizeSeed::new(314, 159));
    let res = match humanize_notes(&notes, &cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外失败: {e}");
            return;
        }
    };
    let snap = create_snapshot(&cfg, &res);
    assert!(snap.verify_replay(&res).is_ok());

    let mut tampered = res.clone();
    tampered.summary.digest_fnv64 ^= 1;
    let err = snap.verify_replay(&tampered).err();
    assert!(
        err.as_ref()
            .is_some_and(|e| e.to_string().contains("摘要不匹配"))
    );
}

#[test]
fn channel_bounds_and_summary_metrics_are_consistent() {
    let notes = sample_pattern();
    let mut cfg = HumanizeConfig::default_groove(HumanizeSeed::new(88, 99));
    cfg.distribution = DistributionMode::Uniform;
    let res = match humanize_notes(&notes, &cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外失败: {e}");
            return;
        }
    };
    let bounds = channel_timing_bounds(&res);
    assert_eq!(bounds.get(&0).is_some(), true);
    assert_eq!(bounds.get(&9).is_some(), true);
    for (min_off, max_off) in bounds.values() {
        assert!(min_off <= max_off);
    }
    assert_eq!(res.summary.channel_counts.get(&0), Some(&2));
    assert_eq!(res.summary.channel_counts.get(&9), Some(&3));
    assert_eq!(res.summary.digest_fnv64, compute_digest(&res.events));
}
