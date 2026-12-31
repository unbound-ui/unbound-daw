use std::collections::BTreeSet;

use super::{
    CrossfadeCurve, FollowMode, LiveSetlistTransitionScheduler, PreloadState, QuantizeGrid,
    ResourceBudget, SETLIST_EXTRA_FIELD_KEY, SetlistCue, SetlistSchedulerError, TimeSignature,
    TransitionRequest,
};

fn default_budget() -> ResourceBudget {
    ResourceBudget {
        max_preload_memory_mib: 2_048,
        max_total_voices: 256,
        max_tail_spillover_ms: 8_000,
        preload_lookahead_cues: 2,
        allow_tempo_ramp: true,
    }
}

fn make_cue(
    id: &str,
    title: &str,
    bpm: f64,
    mem_mib: u32,
    voices: u32,
    tail_ms: u32,
    tail_voices: u32,
) -> SetlistCue {
    let mut tags = BTreeSet::new();
    tags.insert("live".to_owned());
    SetlistCue {
        cue_id: id.to_owned(),
        title: title.to_owned(),
        bpm,
        time_signature: TimeSignature {
            numerator: 4,
            denominator: 4,
        },
        duration_bars: 32,
        preload_memory_mib: mem_mib,
        active_voices: voices,
        tail_spillover_ms: tail_ms,
        tail_voices,
        follow_mode: FollowMode::AdvanceSequential,
        default_quantize: QuantizeGrid::Bar1,
        default_crossfade_bars: 2,
        default_curve: CrossfadeCurve::EqualPower,
        tags,
    }
}

#[test]
fn validates_constructor_and_chinese_errors() {
    assert_eq!(
        SETLIST_EXTRA_FIELD_KEY,
        "live_setlist_transition_scheduler_v1"
    );

    let empty_id = LiveSetlistTransitionScheduler::new("   ", 48_000, default_budget());
    assert_eq!(empty_id.err(), Some(SetlistSchedulerError::EmptySetlistId));

    let bad_sr = LiveSetlistTransitionScheduler::new("tour-2027", 4_000, default_budget());
    assert_eq!(
        bad_sr.err(),
        Some(SetlistSchedulerError::InvalidSampleRate {
            sample_rate_hz: 4_000
        })
    );
    if let Err(err) = LiveSetlistTransitionScheduler::new("tour-2027", 4_000, default_budget()) {
        assert!(err.to_string().contains("采样率"));
    }

    let bad_sig = TimeSignature::new(4, 3);
    assert_eq!(
        bad_sig.err(),
        Some(SetlistSchedulerError::InvalidTimeSignature {
            numerator: 4,
            denominator: 3
        })
    );
}

#[test]
fn supports_setlist_ordering_reorder_and_removal() -> Result<(), SetlistSchedulerError> {
    let mut scheduler = LiveSetlistTransitionScheduler::new("show-a", 48_000, default_budget())?;
    scheduler.add_cue(make_cue("c1", "Opening", 120.0, 256, 48, 2_000, 16))?;
    scheduler.add_cue(make_cue("c2", "Verse Drive", 128.0, 384, 64, 3_000, 24))?;
    scheduler.add_cue(make_cue("c3", "Encore", 132.0, 512, 80, 4_000, 32))?;

    assert_eq!(scheduler.ordered_cues(), &["c1", "c2", "c3"]);
    scheduler.reorder_cue("c3", 0)?;
    assert_eq!(scheduler.ordered_cues(), &["c3", "c1", "c2"]);
    scheduler.move_cue_relative("c1", 1)?;
    assert_eq!(scheduler.ordered_cues(), &["c3", "c2", "c1"]);

    let removed = scheduler.remove_cue("c2")?;
    assert_eq!(removed.cue_id, "c2");
    assert_eq!(scheduler.ordered_cues(), &["c3", "c1"]);
    assert_eq!(
        scheduler.reorder_cue("c1", 5).err(),
        Some(SetlistSchedulerError::InvalidCueOrder { index: 5, len: 2 })
    );
    Ok(())
}

#[test]
fn computes_quantized_bar_boundary_launch_samples() -> Result<(), SetlistSchedulerError> {
    let sig = TimeSignature::new(4, 4)?;
    let now = 1_000_u64;
    assert_eq!(
        QuantizeGrid::Immediate.next_launch_sample(now, 0, 48_000, 120.0, sig)?,
        1_000
    );
    assert_eq!(
        QuantizeGrid::Beat.next_launch_sample(now, 0, 48_000, 120.0, sig)?,
        24_000
    );
    assert_eq!(
        QuantizeGrid::Bar1.next_launch_sample(now, 0, 48_000, 120.0, sig)?,
        96_000
    );
    assert_eq!(
        QuantizeGrid::Bar2.next_launch_sample(now, 0, 48_000, 120.0, sig)?,
        192_000
    );
    assert_eq!(
        QuantizeGrid::Bar4.next_launch_sample(now, 0, 48_000, 120.0, sig)?,
        384_000
    );
    assert_eq!(
        QuantizeGrid::Bar8.next_launch_sample(now, 0, 48_000, 120.0, sig)?,
        768_000
    );
    assert_eq!(
        QuantizeGrid::Bar1.next_launch_sample(96_000, 0, 48_000, 120.0, sig)?,
        96_000
    );
    Ok(())
}

#[test]
fn enforces_preload_memory_and_tail_spillover_voice_budgets() -> Result<(), SetlistSchedulerError> {
    let tight_budget = ResourceBudget {
        max_preload_memory_mib: 600,
        max_total_voices: 120,
        max_tail_spillover_ms: 4_000,
        preload_lookahead_cues: 2,
        allow_tempo_ramp: false,
    };
    let mut scheduler = LiveSetlistTransitionScheduler::new("tight-rig", 48_000, tight_budget)?;
    scheduler.add_cue(make_cue("a", "Track A", 120.0, 350, 60, 2_000, 30))?;
    scheduler.add_cue(make_cue("b", "Track B", 120.0, 350, 50, 2_000, 20))?;

    let req = TransitionRequest {
        source_cue_id: Some("a".to_owned()),
        target_cue_id: "b".to_owned(),
        trigger_sample: 12_000,
        grid_origin_sample: 0,
        quantize_override: None,
        crossfade_bars_override: None,
        curve_override: None,
        is_jump: false,
    };
    assert_eq!(
        scheduler.plan_transition(&req).err(),
        Some(SetlistSchedulerError::TailSpilloverVoiceBudgetExceeded {
            required_voices: 140,
            limit_voices: 120
        })
    );

    let mut mem_scheduler = LiveSetlistTransitionScheduler::new(
        "mem-rig",
        48_000,
        ResourceBudget {
            max_preload_memory_mib: 600,
            max_total_voices: 256,
            max_tail_spillover_ms: 4_000,
            preload_lookahead_cues: 2,
            allow_tempo_ramp: true,
        },
    )?;
    mem_scheduler.add_cue(make_cue("m1", "Mem A", 120.0, 350, 40, 2_000, 10))?;
    mem_scheduler.add_cue(make_cue("m2", "Mem B", 120.0, 350, 40, 2_000, 10))?;
    assert_eq!(
        mem_scheduler
            .plan_transition(&TransitionRequest {
                source_cue_id: Some("m1".to_owned()),
                target_cue_id: "m2".to_owned(),
                trigger_sample: 0,
                grid_origin_sample: 0,
                quantize_override: None,
                crossfade_bars_override: None,
                curve_override: None,
                is_jump: false,
            })
            .err(),
        Some(SetlistSchedulerError::PreloadMemoryBudgetExceeded {
            required_mib: 700,
            limit_mib: 600
        })
    );
    Ok(())
}

#[test]
fn plans_commits_transitions_jumps_and_tail_spillover() -> Result<(), SetlistSchedulerError> {
    let mut scheduler = LiveSetlistTransitionScheduler::new("arena", 48_000, default_budget())?;
    let mut c1 = make_cue("s1", "Intro", 120.0, 300, 40, 2_500, 16);
    c1.follow_mode = FollowMode::JumpTo {
        target_cue_id: "s3".to_owned(),
    };
    let c2 = make_cue("s2", "Interlude", 125.0, 250, 36, 1_500, 12);
    let c3 = make_cue("s3", "Finale", 128.0, 400, 56, 3_000, 20);
    scheduler.add_cue(c1)?;
    scheduler.add_cue(c2)?;
    scheduler.add_cue(c3)?;
    scheduler.validate_setlist()?;

    let start_plan = scheduler.commit_transition(&TransitionRequest {
        source_cue_id: None,
        target_cue_id: "s1".to_owned(),
        trigger_sample: 0,
        grid_origin_sample: 0,
        quantize_override: Some(QuantizeGrid::Immediate),
        crossfade_bars_override: Some(0),
        curve_override: Some(CrossfadeCurve::Cut),
        is_jump: false,
    })?;
    assert_eq!(start_plan.launch_sample, 0);
    assert_eq!(scheduler.active_cue_id(), Some("s1"));
    assert_eq!(scheduler.preload_state("s1"), Some(PreloadState::Active));
    assert_eq!(scheduler.preload_state("s2"), Some(PreloadState::Ready));

    let next_plan = scheduler.plan_advance_next(5_000, 0)?;
    assert!(next_plan.is_some());
    if let Some(plan) = next_plan {
        assert_eq!(plan.target_cue_id, "s3");
        assert_eq!(plan.launch_sample, 96_000);
        assert_eq!(plan.tail_spillover_ms, 2_500);
        assert!(plan.tail_spillover_end_sample > plan.crossfade_end_sample);
    }

    let jump_plan = scheduler.plan_jump(
        "s2",
        10_000,
        0,
        Some(QuantizeGrid::Bar2),
        Some(1),
        Some(CrossfadeCurve::EqualPower),
    )?;
    assert!(jump_plan.is_jump);
    assert_eq!(jump_plan.launch_sample, 192_000);
    assert_eq!(jump_plan.crossfade_curve, CrossfadeCurve::EqualPower);
    Ok(())
}

#[test]
fn verifies_crossfade_gain_curves_and_deterministic_fnv1a_digest()
-> Result<(), SetlistSchedulerError> {
    let (out_mid, in_mid) = CrossfadeCurve::EqualPower.gain_pair(0.5);
    let power = out_mid * out_mid + in_mid * in_mid;
    assert!((power - 1.0).abs() < 1e-12);
    assert_eq!(CrossfadeCurve::Cut.gain_pair(0.5), (1.0, 0.0));
    assert_eq!(CrossfadeCurve::Cut.gain_pair(1.0), (0.0, 1.0));

    let mut s1 = LiveSetlistTransitionScheduler::new("digest-check", 48_000, default_budget())?;
    s1.add_cue(make_cue("x1", "One", 120.0, 200, 32, 1_000, 8))?;
    s1.add_cue(make_cue("x2", "Two", 124.0, 220, 36, 1_200, 10))?;

    let mut s2 = LiveSetlistTransitionScheduler::new("digest-check", 48_000, default_budget())?;
    s2.add_cue(make_cue("x1", "One", 120.0, 200, 32, 1_000, 8))?;
    s2.add_cue(make_cue("x2", "Two", 124.0, 220, 36, 1_200, 10))?;

    let snap1 = s1.audit_snapshot();
    let snap2 = s2.audit_snapshot();
    assert_eq!(snap1.digest, snap2.digest);
    assert_eq!(snap1.digest_hex.len(), 16);

    s2.reorder_cue("x2", 0)?;
    assert_ne!(s1.compute_digest(), s2.compute_digest());
    Ok(())
}
