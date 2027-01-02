use super::{
    ArrangerSection, ArrangerTrackSpec, ArrangerValidationError, JumpQuantizeMode,
    JumpTransitionStyle, OrderEntryId, PlaybackOrderEntry, RepeatMode, SeamlessJumpRequest,
    SectionId, SectionJumpRule, SectionRole,
};

fn build_section(id: u64, name: &str, role: SectionRole, start: u64, end: u64) -> ArrangerSection {
    ArrangerSection {
        id: SectionId(id),
        name: name.to_string(),
        role,
        start_sample: start,
        end_sample: end,
        beats_per_bar: 4,
        beat_unit: 4,
        samples_per_beat: 24_000,
        entry_marker_label: Some(format!("{name} 起点")),
        exit_marker_label: Some(format!("{name} 终点")),
        allow_incoming_jump: true,
        allow_outgoing_jump: true,
    }
}

fn build_entry(id: u64, section_id: u64, repeat: RepeatMode) -> PlaybackOrderEntry {
    PlaybackOrderEntry {
        id: OrderEntryId(id),
        section_id: SectionId(section_id),
        repeat,
        jump_rule: SectionJumpRule::default(),
        enabled: true,
        label_override: None,
    }
}

fn build_sample_spec() -> ArrangerTrackSpec {
    let mut spec = ArrangerTrackSpec::new(48_000, 1_000_000);
    let _ = spec.register_section(build_section(1, "前奏", SectionRole::Intro, 0, 192_000));
    let _ = spec.register_section(build_section(
        2,
        "主歌",
        SectionRole::Verse,
        192_000,
        384_000,
    ));
    let _ = spec.register_section(build_section(
        3,
        "副歌",
        SectionRole::Chorus,
        384_000,
        576_000,
    ));
    let _ = spec.register_section(build_section(
        4,
        "尾声",
        SectionRole::Outro,
        576_000,
        768_000,
    ));
    let _ = spec.append_order_entry(build_entry(10, 1, RepeatMode::Fixed(1)));
    let _ = spec.append_order_entry(build_entry(11, 2, RepeatMode::Fixed(2)));
    let _ = spec.append_order_entry(build_entry(12, 3, RepeatMode::Fixed(2)));
    let _ = spec.append_order_entry(build_entry(13, 4, RepeatMode::Fixed(1)));
    spec
}

#[test]
fn valid_arranger_spec_expands_and_preserves_source_ranges() {
    let mut spec = build_sample_spec();
    let snapshot = spec.capture_snapshot();
    let report = spec.validate();
    assert!(report.valid);
    assert!(report.non_destructive_verified);
    assert_eq!(report.section_count, 4);
    assert_eq!(report.active_entry_count, 4);
    assert_eq!(report.total_expanded_steps, 6);
    assert_eq!(report.total_virtual_samples, 6 * 192_000);
    assert!(report.issues.is_empty());

    let reorder_res = spec.reorder_entries(&[
        OrderEntryId(12),
        OrderEntryId(10),
        OrderEntryId(11),
        OrderEntryId(13),
    ]);
    assert!(reorder_res.is_ok());
    assert!(spec.verify_non_destructive(&snapshot));

    let duration = spec.total_virtual_duration_seconds();
    assert_eq!(duration, Ok(24.0));
}

#[test]
fn rejects_overlapping_sections_and_out_of_bounds_ranges() {
    let mut spec = ArrangerTrackSpec::new(48_000, 300_000);
    let first = build_section(1, "前奏", SectionRole::Intro, 0, 200_000);
    assert!(spec.register_section(first).is_ok());

    let overlap = build_section(2, "主歌", SectionRole::Verse, 150_000, 280_000);
    assert_eq!(
        spec.register_section(overlap),
        Err(ArrangerValidationError::OverlappingSections {
            first_id: SectionId(1),
            second_id: SectionId(2),
        })
    );

    let oob = build_section(3, "尾声", SectionRole::Outro, 200_000, 350_000);
    assert_eq!(
        spec.register_section(oob),
        Err(ArrangerValidationError::SectionExceedsTimeline {
            section_id: SectionId(3),
            end_sample: 350_000,
            timeline_length_samples: 300_000,
        })
    );
}

#[test]
fn validates_loop_counts_and_skip_behavior() {
    let mut spec = build_sample_spec();
    let zero_res = spec.set_entry_repeat(OrderEntryId(11), RepeatMode::Fixed(0));
    assert_eq!(
        zero_res,
        Err(ArrangerValidationError::ZeroRepeatCount {
            entry_id: OrderEntryId(11),
        })
    );

    let over_res = spec.set_entry_repeat(OrderEntryId(11), RepeatMode::Fixed(128));
    assert_eq!(
        over_res,
        Err(ArrangerValidationError::LoopCountExceeded {
            entry_id: OrderEntryId(11),
            requested: 128,
            limit: 64,
        })
    );

    assert!(
        spec.set_entry_repeat(OrderEntryId(11), RepeatMode::Skip)
            .is_ok()
    );
    let unref = spec.find_unreferenced_sections();
    assert!(unref.contains(&SectionId(2)));
    assert_eq!(unref.len(), 1);
}

#[test]
fn resolves_bar_beat_and_section_end_seamless_jumps() {
    let spec = build_sample_spec();
    let bar_jump = spec.resolve_seamless_jump(&SeamlessJumpRequest {
        current_entry_id: OrderEntryId(11),
        current_sample: 216_000,
        target_entry_id: OrderEntryId(12),
        requested_rule: SectionJumpRule {
            quantize: JumpQuantizeMode::Bar(1),
            transition: JumpTransitionStyle::Crossfade,
            crossfade_samples: 1024,
            lookahead_samples: 256,
            require_zero_crossing: true,
            phase_lock_to_grid: true,
            preserve_reverb_tail: true,
        },
    });
    assert!(bar_jump.is_ok());
    if let Ok(plan) = bar_jump {
        assert_eq!(plan.trigger_sample, 288_000);
        assert_eq!(plan.wait_samples, 72_000);
        assert_eq!(plan.target_start_sample, 384_000);
        assert_eq!(plan.crossfade_samples, 1024);
        assert!(plan.preserves_tail);
        assert!(plan.grid_aligned);
    }

    let beat_jump = spec.resolve_seamless_jump(&SeamlessJumpRequest {
        current_entry_id: OrderEntryId(11),
        current_sample: 200_000,
        target_entry_id: OrderEntryId(12),
        requested_rule: SectionJumpRule {
            quantize: JumpQuantizeMode::Beat(1),
            transition: JumpTransitionStyle::HardCut,
            crossfade_samples: 512,
            lookahead_samples: 128,
            require_zero_crossing: false,
            phase_lock_to_grid: true,
            preserve_reverb_tail: false,
        },
    });
    assert!(beat_jump.is_ok());
    if let Ok(plan) = beat_jump {
        assert_eq!(plan.trigger_sample, 216_000);
        assert_eq!(plan.crossfade_samples, 0);
    }

    let end_jump = spec.resolve_seamless_jump(&SeamlessJumpRequest {
        current_entry_id: OrderEntryId(10),
        current_sample: 10_000,
        target_entry_id: OrderEntryId(13),
        requested_rule: SectionJumpRule {
            quantize: JumpQuantizeMode::SectionEnd,
            transition: JumpTransitionStyle::TailDecay,
            crossfade_samples: 2048,
            lookahead_samples: 256,
            require_zero_crossing: true,
            phase_lock_to_grid: true,
            preserve_reverb_tail: true,
        },
    });
    assert!(end_jump.is_ok());
    if let Ok(plan) = end_jump {
        assert_eq!(plan.trigger_sample, 192_000);
        assert!(plan.preserves_tail);
    }
}

#[test]
fn rejects_disallowed_jumps_and_out_of_section_playhead() {
    let mut spec = build_sample_spec();
    if let Some(sec) = spec.sections.get_mut(&SectionId(2)) {
        sec.allow_outgoing_jump = false;
    }
    if let Some(sec) = spec.sections.get_mut(&SectionId(3)) {
        sec.allow_incoming_jump = false;
    }

    let out_err = spec.resolve_seamless_jump(&SeamlessJumpRequest {
        current_entry_id: OrderEntryId(11),
        current_sample: 200_000,
        target_entry_id: OrderEntryId(13),
        requested_rule: SectionJumpRule::default(),
    });
    assert_eq!(
        out_err,
        Err(ArrangerValidationError::OutgoingJumpDisallowed {
            entry_id: OrderEntryId(11),
            section_id: SectionId(2),
        })
    );

    let in_err = spec.resolve_seamless_jump(&SeamlessJumpRequest {
        current_entry_id: OrderEntryId(10),
        current_sample: 10_000,
        target_entry_id: OrderEntryId(12),
        requested_rule: SectionJumpRule::default(),
    });
    assert_eq!(
        in_err,
        Err(ArrangerValidationError::IncomingJumpDisallowed {
            entry_id: OrderEntryId(12),
            section_id: SectionId(3),
        })
    );

    let pos_err = spec.resolve_seamless_jump(&SeamlessJumpRequest {
        current_entry_id: OrderEntryId(10),
        current_sample: 500_000,
        target_entry_id: OrderEntryId(13),
        requested_rule: SectionJumpRule::default(),
    });
    assert_eq!(
        pos_err,
        Err(ArrangerValidationError::PlayheadOutOfSection {
            entry_id: OrderEntryId(10),
            section_id: SectionId(1),
            sample: 500_000,
        })
    );
}

#[test]
fn rejects_infinite_entry_before_last_active_step_and_maps_virtual_samples() {
    let mut spec = build_sample_spec();
    let _ = spec.set_entry_repeat(OrderEntryId(11), RepeatMode::InfiniteUntilExit);
    let report = spec.validate();
    assert!(!report.valid);
    assert!(
        report
            .issues
            .contains(&ArrangerValidationError::InfiniteEntryNotTerminal {
                entry_id: OrderEntryId(11),
            })
    );

    assert!(
        spec.set_entry_repeat(OrderEntryId(11), RepeatMode::Fixed(2))
            .is_ok()
    );
    let mapped = spec.map_virtual_to_source_sample(192_000 + 5_000);
    assert_eq!(
        mapped,
        Ok(Some((OrderEntryId(11), SectionId(2), 192_000 + 5_000)))
    );
    let past_end = spec.map_virtual_to_source_sample(9_000_000);
    assert_eq!(past_end, Ok(None));
}

#[test]
fn validates_chinese_error_messages_and_reorder_mismatch() {
    let mut spec = build_sample_spec();
    let bad = spec.reorder_entries(&[OrderEntryId(10), OrderEntryId(10)]);
    assert_eq!(bad, Err(ArrangerValidationError::ReorderSetMismatch));
    if let Err(err) = bad {
        let msg = err.to_string();
        assert!(msg.contains("播放序列表"));
    }
    let _ = spec.set_entry_enabled(OrderEntryId(10), false);
    let _ = spec.set_entry_enabled(OrderEntryId(11), false);
    let _ = spec.set_entry_enabled(OrderEntryId(12), false);
    let _ = spec.set_entry_enabled(OrderEntryId(13), false);
    let report = spec.validate();
    assert!(!report.valid);
    assert!(
        report
            .issues
            .contains(&ArrangerValidationError::NoActivePlaybackStep)
    );
}
