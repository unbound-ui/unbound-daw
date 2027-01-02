use super::{
    BounceDestination, BounceSpecError, BounceTargetMode, EffectKind, EffectSlot,
    EffectTransitionReason, FxBypassPolicy, OriginalClipDisposition, SourceClip, TailModeKind,
    TailSamplingMode, build_bounce_plan, compute_rollback_diff, db_x100_to_linear,
    default_bounce_config, detect_silence_tail_end, verify_bounce_invariants,
};

fn make_clip(id: &str, start: u64, end: u64, selected: bool) -> SourceClip {
    SourceClip {
        clip_id: id.to_owned(),
        track_id: "track-1".to_owned(),
        start_frame: start,
        end_frame: end,
        was_muted: false,
        was_disabled: false,
        gain_db_x100: 0,
        fade_in_frames: 0,
        fade_out_frames: 0,
        selected,
    }
}

fn make_effect(
    id: &str,
    slot: u32,
    kind: EffectKind,
    was_bypassed: bool,
    include: bool,
    tail: u64,
    latency: u64,
) -> EffectSlot {
    EffectSlot {
        effect_id: id.to_owned(),
        slot_index: slot,
        kind,
        was_bypassed,
        include_in_bounce: include,
        reported_tail_frames: tail,
        reported_latency_frames: latency,
    }
}

#[test]
fn bounce_plan_bypasses_included_effects_and_mutes_retained_clips() {
    let clips = vec![
        make_clip("clip-b", 48_000, 96_000, true),
        make_clip("clip-a", 0, 48_000, true),
        make_clip("clip-c", 96_000, 144_000, false),
    ];
    let effects = vec![
        make_effect("eq-1", 0, EffectKind::Insert, false, true, 0, 128),
        make_effect("rev-1", 1, EffectKind::Insert, false, true, 96_000, 256),
        make_effect("send-1", 2, EffectKind::Send, false, true, 120_000, 512),
        make_effect("meter-1", 3, EffectKind::Analyzer, false, true, 0, 0),
        make_effect("old-1", 4, EffectKind::Insert, true, true, 24_000, 64),
    ];
    let config = default_bounce_config(48_000);
    let plan = match build_bounce_plan("proj-1", "track-1", &clips, &effects, &config) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "构建并轨计划失败: {}", err);
            return;
        }
    };

    assert_eq!(plan.tail_plan.dry_start_frame, 0);
    assert_eq!(plan.tail_plan.dry_end_frame, 96_000);
    assert_eq!(plan.tail_plan.estimated_tail_frames, 96_000);
    assert_eq!(plan.tail_plan.allocated_tail_frames, 96_000);
    assert_eq!(plan.tail_plan.latency_preroll_frames, 384);
    assert_eq!(plan.tail_plan.render_end_frame, 192_000);
    assert_eq!(plan.tail_plan.tail_fade_out_frames, 960);
    assert_eq!(plan.rendered_clip.source_clip_ids, vec!["clip-a", "clip-b"]);
    assert_eq!(plan.rendered_clip.target_track_id, "track-1");
    assert!(!plan.tail_plan.tail_truncated);
    assert_eq!(plan.fingerprint_hex.len(), 16);

    assert_eq!(plan.effect_transitions.len(), 5);
    assert!(plan.effect_transitions[0].next_bypassed);
    assert_eq!(
        plan.effect_transitions[0].reason,
        EffectTransitionReason::BypassedAfterIncludedRender
    );
    assert!(plan.effect_transitions[1].next_bypassed);
    assert!(!plan.effect_transitions[2].next_bypassed);
    assert_eq!(
        plan.effect_transitions[2].reason,
        EffectTransitionReason::ExcludedSend
    );
    assert!(!plan.effect_transitions[3].next_bypassed);
    assert_eq!(
        plan.effect_transitions[3].reason,
        EffectTransitionReason::PreservedAnalyzer
    );
    assert!(plan.effect_transitions[4].next_bypassed);
    assert_eq!(
        plan.effect_transitions[4].reason,
        EffectTransitionReason::AlreadyBypassed
    );

    assert_eq!(plan.clip_transitions.len(), 2);
    for transition in &plan.clip_transitions {
        assert!(transition.next_muted);
        assert!(transition.retained_in_project);
        assert_eq!(
            transition.disposition,
            OriginalClipDisposition::MuteAndRetain
        );
    }
    assert!(verify_bounce_invariants(&plan).is_ok());
}

#[test]
fn bounce_plan_tail_truncation_and_fixed_mode() {
    let clips = vec![make_clip("clip-1", 10_000, 20_000, true)];
    let effects = vec![make_effect(
        "rev-long",
        0,
        EffectKind::Insert,
        false,
        true,
        500_000,
        0,
    )];

    let mut auto_cfg = default_bounce_config(48_000);
    auto_cfg.tail_mode = TailSamplingMode::AutoDetectSilence {
        threshold_db_x100: -6000,
        hold_frames: 4_800,
        max_tail_frames: 100_000,
    };
    let auto_plan = match build_bounce_plan("proj-1", "track-1", &clips, &effects, &auto_cfg) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "自动尾音截断计划构建失败: {}", err);
            return;
        }
    };
    assert_eq!(
        auto_plan.tail_plan.mode_kind,
        TailModeKind::AutoDetectSilence
    );
    assert_eq!(auto_plan.tail_plan.allocated_tail_frames, 100_000);
    assert!(auto_plan.tail_plan.tail_truncated);

    let mut fixed_cfg = default_bounce_config(48_000);
    fixed_cfg.tail_mode = TailSamplingMode::FixedFrames {
        tail_frames: 24_000,
    };
    fixed_cfg.destination = BounceDestination::NewAudioTrackBelow;
    fixed_cfg.fx_bypass_policy = FxBypassPolicy::BypassAllAfterBounce;
    let fixed_plan = match build_bounce_plan("proj-1", "track-1", &clips, &effects, &fixed_cfg) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "固定尾音计划构建失败: {}", err);
            return;
        }
    };
    assert_eq!(fixed_plan.tail_plan.mode_kind, TailModeKind::FixedFrames);
    assert_eq!(fixed_plan.tail_plan.allocated_tail_frames, 24_000);
    assert_eq!(
        fixed_plan.rendered_clip.target_track_id,
        "track-1-bip-below"
    );
    assert!(fixed_plan.effect_transitions[0].next_bypassed);
}

#[test]
fn detect_silence_tail_handles_active_tail_and_non_finite() {
    let mut samples = vec![0.5_f64; 10];
    samples.extend(vec![0.0005_f64; 20]);
    let threshold = db_x100_to_linear(-6000);
    assert!((threshold - 0.001_f64).abs() < 1e-9);

    let result = match detect_silence_tail_end(&samples, -6000, 8, 100) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "静音尾音检测失败: {}", err);
            return;
        }
    };
    assert!(result.hit_silence);
    assert_eq!(result.tail_frames, 18);
    assert!(!result.truncated_by_limit);

    let truncated = match detect_silence_tail_end(&vec![0.2_f64; 50], -6000, 5, 20) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "截断尾音检测失败: {}", err);
            return;
        }
    };
    assert!(!truncated.hit_silence);
    assert!(truncated.truncated_by_limit);
    assert_eq!(truncated.tail_frames, 20);

    let err = detect_silence_tail_end(&[0.1, f64::NAN], -6000, 1, 10);
    assert_eq!(err, Err(BounceSpecError::NonFiniteSample { index: 1 }));
}

#[test]
fn rollback_diff_detects_clip_and_effect_mutations() {
    let clips = vec![make_clip("clip-1", 0, 48_000, true)];
    let effects = vec![make_effect(
        "comp-1",
        0,
        EffectKind::Insert,
        false,
        true,
        0,
        64,
    )];
    let cfg = default_bounce_config(48_000);
    let plan = match build_bounce_plan("proj-1", "track-1", &clips, &effects, &cfg) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "构建回滚测试计划失败: {}", err);
            return;
        }
    };

    let clean_diff = match compute_rollback_diff(&plan.rollback_snapshot, &clips, &effects) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "回滚差异计算失败: {}", err);
            return;
        }
    };
    assert!(clean_diff.is_clean);

    let mut mutated_clips = clips.clone();
    mutated_clips[0].was_muted = true;
    let mut mutated_effects = effects.clone();
    mutated_effects[0].was_bypassed = true;
    let dirty_diff =
        match compute_rollback_diff(&plan.rollback_snapshot, &mutated_clips, &mutated_effects) {
            Ok(d) => d,
            Err(err) => {
                assert!(false, "脏状态差异计算失败: {}", err);
                return;
            }
        };
    assert!(!dirty_diff.is_clean);
    assert_eq!(dirty_diff.changed_clips, vec!["clip-1"]);
    assert_eq!(dirty_diff.changed_effects, vec!["comp-1"]);
}

#[test]
fn validates_error_cases_with_chinese_messages() {
    let cfg = default_bounce_config(48_000);
    let clips = vec![make_clip("c1", 0, 1000, true)];
    let err = build_bounce_plan("", "track-1", &clips, &[], &cfg);
    assert_eq!(err, Err(BounceSpecError::EmptyProjectId));
    assert!(err.err().is_some_and(|e| e.to_string().contains("工程")));

    let mut locked_cfg = cfg.clone();
    locked_cfg.track_locked = true;
    let locked_err = build_bounce_plan("proj", "track-1", &clips, &[], &locked_cfg);
    assert!(matches!(
        locked_err,
        Err(BounceSpecError::LockedTrackBounce { .. })
    ));

    let overlap_clips = vec![
        make_clip("c1", 0, 2000, true),
        make_clip("c2", 1500, 3000, true),
    ];
    let overlap_err = build_bounce_plan("proj", "track-1", &overlap_clips, &[], &cfg);
    assert!(matches!(
        overlap_err,
        Err(BounceSpecError::ClipOverlap { .. })
    ));

    let mut full_cfg = cfg.clone();
    full_cfg.target_mode = BounceTargetMode::FullTrack;
    let no_match_err = build_bounce_plan("proj", "other-track", &clips, &[], &full_cfg);
    assert_eq!(no_match_err, Err(BounceSpecError::NoClipsSelected));
}

#[test]
fn fingerprint_is_deterministic_regardless_of_input_order() {
    let cfg = default_bounce_config(48_000);
    let clips_a = vec![
        make_clip("c1", 0, 10_000, true),
        make_clip("c2", 10_000, 20_000, true),
    ];
    let clips_b = vec![
        make_clip("c2", 10_000, 20_000, true),
        make_clip("c1", 0, 10_000, true),
    ];
    let effects_a = vec![
        make_effect("e1", 0, EffectKind::Insert, false, true, 1000, 32),
        make_effect("e2", 1, EffectKind::Insert, false, true, 2000, 64),
    ];
    let effects_b = vec![
        make_effect("e2", 1, EffectKind::Insert, false, true, 2000, 64),
        make_effect("e1", 0, EffectKind::Insert, false, true, 1000, 32),
    ];

    let plan_a = build_bounce_plan("proj-1", "track-1", &clips_a, &effects_a, &cfg);
    let plan_b = build_bounce_plan("proj-1", "track-1", &clips_b, &effects_b, &cfg);
    assert_eq!(
        plan_a.as_ref().map(|p| p.fingerprint_hex.as_str()),
        plan_b.as_ref().map(|p| p.fingerprint_hex.as_str())
    );
}
