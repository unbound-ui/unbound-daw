use super::*;
use std::collections::BTreeSet;

fn assert_approx(actual: f64, target: f64, tol: f64) {
    assert!(
        (actual - target).abs() <= tol,
        "actual={} target={} tol={}",
        actual,
        target,
        tol
    );
}

#[test]
fn test_schema_and_constants_accessors() {
    assert_eq!(
        spec_schema_id(),
        "unbound_mpe_per_note_pitch_slide_pressure_spec_v1"
    );
    assert_eq!(spec_schema_version(), 1);
    assert_eq!(canonical_ppq(), 960);
    assert_eq!(compiled_mpe_points(), 64);
    assert_eq!(max_keyframes_per_lane(), 256);
    assert_eq!(slide_cc_number(), 74);
}

#[test]
fn test_legacy_ppq_normalization_and_errors() {
    assert_eq!(normalize_legacy_tick(480, 480), Ok(960));
    assert_eq!(normalize_legacy_tick(240, 480), Ok(480));
    assert_eq!(normalize_legacy_tick(-480, 480), Ok(-960));
    assert_eq!(normalize_legacy_tick(960, 960), Ok(960));
    assert_eq!(normalize_legacy_tick(320, 320), Ok(960));
    assert!(normalize_legacy_tick(100, 0).is_err());
    assert!(normalize_legacy_tick(100, 9601).is_err());
    assert!(normalize_legacy_tick(i64::MAX, 480).is_err());
}

#[test]
fn test_tick_sample_roundtrip_accuracy() {
    let sample_rate = 48_000_u32;
    let bpm_milli = 120_000_u32;
    let ticks = [0_u64, 120, 240, 480, 960, 1920, 3840, 15_360];
    for &t in &ticks {
        let frame_res = tick_to_sample_frame(t, sample_rate, bpm_milli);
        assert!(frame_res.is_ok());
        if let Ok(frame) = frame_res {
            let back = sample_frame_to_tick(frame, sample_rate, bpm_milli);
            assert!(back.is_ok());
            if let Ok(bt) = back {
                assert!(bt.abs_diff(t) <= 1);
            }
        }
    }
    assert!(tick_to_sample_frame(960, 0, bpm_milli).is_err());
    assert!(tick_to_sample_frame(960, sample_rate, 19_999).is_err());
    assert!(sample_frame_to_tick(48_000, 0, bpm_milli).is_err());
    assert!(sample_frame_to_tick(48_000, sample_rate, 400_001).is_err());
}

#[test]
fn test_tick_range_operations_and_overlap() {
    assert!(TickRange::new(500, 100).is_err());
    let r1 = TickRange::new(100, 500);
    let r2 = TickRange::new(400, 800);
    let r3 = TickRange::new(500, 900);
    assert!(r1.is_ok() && r2.is_ok() && r3.is_ok());
    if let (Ok(a), Ok(b), Ok(c)) = (r1, r2, r3) {
        assert_eq!(a.duration(), 400);
        assert!(a.contains_tick(100));
        assert!(!a.contains_tick(500));
        assert_approx(a.normalized_position(300), 0.5, 1e-9);
        assert!(a.overlaps(b));
        assert!(!a.overlaps(c));
        let shifted = a.shifted(-150);
        assert_eq!(shifted.start_tick, 0);
        assert_eq!(shifted.end_tick, 400);
        let shifted_fwd = a.shifted(250);
        assert_eq!(shifted_fwd.start_tick, 350);
        assert_eq!(shifted_fwd.end_tick, 750);
    }
}

#[test]
fn test_dual_zone_layout_and_overlap_guard() {
    let single = MpeDualZoneLayout::single_lower_15();
    assert_eq!(single.lower.master_channel(), 0);
    assert_eq!(single.lower.member_channels().len(), 15);
    assert!(!single.upper.is_enabled());
    assert_eq!(single.total_member_channels(), 15);
    assert_eq!(single.zone_for_member_channel(1), Some(MpeZoneKind::Lower));
    assert_eq!(single.zone_for_member_channel(15), Some(MpeZoneKind::Lower));
    assert_eq!(single.zone_for_member_channel(0), None);

    let split_res = MpeDualZoneLayout::balanced_split();
    assert!(split_res.is_ok());
    if let Ok(split) = split_res {
        assert_eq!(split.lower.member_channels(), vec![1, 2, 3, 4, 5, 6, 7]);
        assert_eq!(
            split.upper.member_channels(),
            vec![14, 13, 12, 11, 10, 9, 8]
        );
        assert_eq!(split.zone_for_member_channel(7), Some(MpeZoneKind::Lower));
        assert_eq!(split.zone_for_member_channel(8), Some(MpeZoneKind::Upper));
        assert_eq!(split.zone_for_member_channel(15), None);
        let frames = split.initialization_rpn_frames();
        assert_eq!(frames.len(), 6);
        let m1 = frames[0].to_midi1_messages();
        assert_eq!(m1.len(), 4);
        assert_eq!(m1[0].channel(), 0);
    }

    let lo = MpeZoneConfig::new(MpeZoneKind::Lower, 8, 2.0, 48.0);
    let hi = MpeZoneConfig::new(MpeZoneKind::Upper, 7, 2.0, 48.0);
    assert!(lo.is_ok() && hi.is_ok());
    if let (Ok(l), Ok(u)) = (lo, hi) {
        assert!(matches!(
            MpeDualZoneLayout::new(l, u),
            Err(MpeSpecError::ZoneOverlap { .. })
        ));
    }
    assert!(MpeZoneConfig::new(MpeZoneKind::Lower, 16, 2.0, 48.0).is_err());
    assert!(MpeZoneConfig::new(MpeZoneKind::Lower, 7, 0.5, 48.0).is_err());
    assert!(MpeZoneConfig::new(MpeZoneKind::Lower, 7, 2.0, 100.0).is_err());
}

#[test]
fn test_rpn_bend_sensitivity_encoding() {
    let zone = MpeZoneConfig::default_lower_full();
    let master_rpn = zone.master_bend_sensitivity_rpn();
    assert_eq!(master_rpn.channel, 0);
    assert_eq!(master_rpn.data_msb, 2);
    assert_eq!(master_rpn.data_lsb, 0);

    let member_rpn = zone.member_bend_sensitivity_rpn(1);
    assert!(member_rpn.is_ok());
    if let Ok(frame) = member_rpn {
        assert_eq!(frame.channel, 1);
        assert_eq!(frame.data_msb, 48);
        assert_eq!(frame.data_lsb, 0);
    }
    assert!(zone.member_bend_sensitivity_rpn(0).is_err());
    assert!(zone.member_bend_sensitivity_rpn(16).is_err());
}

#[test]
fn test_interpolation_modes_and_curve_eval() {
    let lin = InterpolationMode::Linear;
    let step = InterpolationMode::Step;
    let scurve = InterpolationMode::SCurve;
    let exp_res = InterpolationMode::exponential(2.0);
    assert!(exp_res.is_ok());
    assert!(InterpolationMode::exponential(5.0).is_err());
    assert_approx(lin.apply(0.5), 0.5, 1e-9);
    assert_approx(step.apply(0.9), 0.0, 1e-9);
    assert_approx(step.apply(1.0), 1.0, 1e-9);
    assert_approx(scurve.apply(0.5), 0.5, 1e-9);
    assert!(scurve.apply(0.25) < 0.25);
    assert!(scurve.apply(0.75) > 0.75);
    if let Ok(exp_mode) = exp_res {
        assert!(exp_mode.apply(0.5) < 0.5);
        assert_approx(exp_mode.apply(0.0), 0.0, 1e-9);
        assert_approx(exp_mode.apply(1.0), 1.0, 1e-9);
    }

    let curve_res = NoteExpressionCurve::new(ExpressionLaneKind::PitchBend, 48.0);
    assert!(curve_res.is_ok());
    if let Ok(mut curve) = curve_res {
        assert!(
            curve
                .upsert_keyframe(0.0, 0.0, InterpolationMode::Linear)
                .is_ok()
        );
        assert!(
            curve
                .upsert_keyframe(1.0, 12.0, InterpolationMode::Linear)
                .is_ok()
        );
        assert_approx(curve.evaluate_normalized(0.0), 0.0, 1e-9);
        assert_approx(curve.evaluate_normalized(0.5), 6.0, 1e-9);
        assert_approx(curve.evaluate_normalized(1.0), 12.0, 1e-9);
        assert_eq!(curve.len(), 2);
        assert!(
            curve
                .upsert_keyframe(0.5, 3.0, InterpolationMode::Step)
                .is_ok()
        );
        assert_eq!(curve.len(), 3);
        assert_approx(curve.evaluate_normalized(0.75), 3.0, 1e-9);
        assert!(
            curve
                .upsert_keyframe(0.5, 4.0, InterpolationMode::Linear)
                .is_ok()
        );
        assert_eq!(curve.len(), 3);
        assert!(curve.remove_keyframe_at(0.5).is_ok());
        assert_eq!(curve.len(), 2);
        assert!(curve.remove_keyframe_at(0.5).is_err());
        assert!(
            curve
                .upsert_keyframe(1.2, 0.0, InterpolationMode::Linear)
                .is_err()
        );
        assert!(
            curve
                .upsert_keyframe(0.2, 60.0, InterpolationMode::Linear)
                .is_err()
        );
    }
}

#[test]
fn test_keyframe_limit_enforced() {
    let curve_res = NoteExpressionCurve::new(ExpressionLaneKind::SlideCc74, 48.0);
    assert!(curve_res.is_ok());
    if let Ok(mut curve) = curve_res {
        for i in 0..max_keyframes_per_lane() {
            let t = (i as f64) / ((max_keyframes_per_lane() - 1) as f64);
            let res = curve.upsert_keyframe(t, 0.5, InterpolationMode::Linear);
            assert!(res.is_ok());
        }
        assert!(matches!(
            curve.upsert_keyframe(0.501234, 0.8, InterpolationMode::Linear),
            Err(MpeSpecError::KeyframeLimitExceeded { .. })
        ));
    }
}

#[test]
fn test_compiled_lane_zero_alloc_sampling_and_snapshot() {
    let range_a = TickRange::new(0, 960);
    let range_b = TickRange::new(480, 1440);
    assert!(range_a.is_ok() && range_b.is_ok());
    if let (Ok(ra), Ok(rb)) = (range_a, range_b) {
        let na = MpeNoteSpec::new(10, 60, ra, 100, 64, MpeZoneKind::Lower, 48.0);
        let nb = MpeNoteSpec::new(11, 64, rb, 90, 50, MpeZoneKind::Lower, 48.0);
        assert!(na.is_ok() && nb.is_ok());
        if let (Ok(mut a), Ok(b)) = (na, nb) {
            assert!(
                a.expressions
                    .pitch_bend
                    .upsert_keyframe(0.0, 0.0, InterpolationMode::Linear)
                    .is_ok()
            );
            assert!(
                a.expressions
                    .pitch_bend
                    .upsert_keyframe(1.0, 12.0, InterpolationMode::Linear)
                    .is_ok()
            );
            assert!(
                a.expressions
                    .slide_cc74
                    .upsert_keyframe(0.0, 0.0, InterpolationMode::Linear)
                    .is_ok()
            );
            assert!(
                a.expressions
                    .slide_cc74
                    .upsert_keyframe(1.0, 1.0, InterpolationMode::Linear)
                    .is_ok()
            );
            assert!(
                a.expressions
                    .pressure
                    .upsert_keyframe(0.0, 0.2, InterpolationMode::Linear)
                    .is_ok()
            );
            assert!(
                a.expressions
                    .pressure
                    .upsert_keyframe(1.0, 0.9, InterpolationMode::Linear)
                    .is_ok()
            );

            let compiled = a.expressions.compile();
            assert!(compiled.validate().is_ok());
            let mut acc = 0.0_f64;
            for i in 0..10_000_usize {
                let t = ((i % 1000) as f32) / 999.0;
                let s = compiled.sample_normalized(t);
                acc += s.pitch_bend_semitones + s.slide_norm + s.pressure_norm;
            }
            assert!(acc.is_finite() && acc > 0.0);

            let snap_res = CompiledMpeSnapshot::compile_from_notes(&[a, b]);
            assert!(snap_res.is_ok());
            if let Ok(snap) = snap_res {
                assert_eq!(snap.len(), 2);
                assert!(snap.get_by_id(10).is_some());
                assert_eq!(snap.active_at_tick(600).len(), 2);
                assert_eq!(snap.active_at_tick(200).len(), 1);
                assert_eq!(snap.active_at_tick(1500).len(), 0);
            }
        }
    }
}

#[test]
fn test_midi1_and_midi2_codec_roundtrip() {
    let range = 48.0;
    let bends = [-48.0, -24.0, -1.5, 0.0, 0.25, 12.0, 48.0];
    for &b in &bends {
        let enc14 = encode_pitch_bend_14bit(b, range);
        assert!(enc14.is_ok());
        if let Ok(raw) = enc14 {
            let dec14 = decode_pitch_bend_14bit(raw, range);
            assert!(dec14.is_ok());
            if let Ok(val) = dec14 {
                assert_approx(val, b, 0.01);
            }
        }
        let enc32 = encode_per_note_pitch_bend_32bit(b, range);
        assert!(enc32.is_ok());
        if let Ok(raw32) = enc32 {
            let dec32 = decode_per_note_pitch_bend_32bit(raw32, range);
            assert!(dec32.is_ok());
            if let Ok(val32) = dec32 {
                assert_approx(val32, b, 1e-6);
            }
        }
    }
    assert!(encode_pitch_bend_14bit(49.0, range).is_err());
    assert!(decode_pitch_bend_14bit(16_384, range).is_err());

    let slide_raw = encode_slide_cc74(0.5);
    assert!(slide_raw.is_ok());
    if let Ok(s) = slide_raw {
        assert_eq!(s, 64);
        if let Ok(back) = decode_slide_cc74(s) {
            assert_approx(back, 0.5, 0.01);
        }
    }
    let pres_raw = encode_pressure_7bit(1.0);
    assert!(pres_raw.is_ok());
    if let Ok(p) = pres_raw {
        assert_eq!(p, 127);
        if let Ok(back) = decode_pressure_7bit(p) {
            assert_approx(back, 1.0, 1e-9);
        }
    }
    let ctrl32 = encode_per_note_controller_32bit(ExpressionLaneKind::SlideCc74, 0.75);
    assert!(ctrl32.is_ok());
    if let Ok(c) = ctrl32 {
        assert_approx(decode_per_note_controller_32bit(c), 0.75, 1e-6);
    }

    let ump_pb = Midi2UmpMessage::PerNotePitchBend {
        group: 0,
        channel: 2,
        note: 60,
        data_32bit: 0x8000_0000,
    };
    let words = ump_pb.to_words();
    assert_eq!(words[1], 0x8000_0000);
    assert_eq!((words[0] >> 28) & 0x0F, 0x4);
}

#[test]
fn test_allocator_round_robin_fairness_and_invariants() {
    let zone_res = MpeZoneConfig::new(MpeZoneKind::Lower, 4, 2.0, 48.0);
    assert!(zone_res.is_ok());
    if let Ok(zone) = zone_res {
        let mut alloc = MpeChannelAllocator::new(
            zone,
            AllocationPolicy::RoundRobin,
            StealPolicy::OldestActive,
        );
        let mut channels = Vec::new();
        for i in 1_u64..=8 {
            let out = alloc.allocate_note(i, (60 + (i % 12)) as u8, 100, i * 120);
            assert!(out.is_ok());
            if let Ok(o) = out {
                channels.push(o.channel());
            }
            let rel = alloc.release_note(i, i * 120 + 60);
            assert!(rel.is_ok());
        }
        assert_eq!(channels, vec![1, 2, 3, 4, 1, 2, 3, 4]);
        let report = alloc.fairness_report();
        assert_eq!(report.total_allocations, 8);
        assert_eq!(report.total_steals, 0);
        assert_eq!(report.allocation_spread, 0);
        assert_eq!(report.min_allocations, 2);
        assert_eq!(report.max_allocations, 2);
        assert!(alloc.validate_invariants().is_empty());
    }
}

#[test]
fn test_allocator_steal_policies_and_reject() {
    let zone_res = MpeZoneConfig::new(MpeZoneKind::Lower, 2, 2.0, 48.0);
    assert!(zone_res.is_ok());
    if let Ok(zone) = zone_res {
        let mut reject_alloc = MpeChannelAllocator::new(
            zone.clone(),
            AllocationPolicy::RoundRobin,
            StealPolicy::RejectNew,
        );
        assert!(reject_alloc.allocate_note(1, 60, 100, 0).is_ok());
        assert!(reject_alloc.allocate_note(2, 64, 100, 10).is_ok());
        assert!(matches!(
            reject_alloc.allocate_note(3, 67, 100, 20),
            Err(MpeSpecError::NoAvailableMemberChannel { .. })
        ));
        assert_eq!(reject_alloc.fairness_report().total_rejections, 1);

        let mut vel_alloc = MpeChannelAllocator::new(
            zone.clone(),
            AllocationPolicy::LowestChannel,
            StealPolicy::LowestVelocity,
        );
        assert!(vel_alloc.allocate_note(1, 60, 110, 0).is_ok());
        assert!(vel_alloc.allocate_note(2, 64, 40, 10).is_ok());
        let stolen = vel_alloc.allocate_note(3, 67, 120, 20);
        assert!(stolen.is_ok());
        if let Ok(ChannelAllocationOutcome::Stolen {
            evicted_note_id,
            reason,
            ..
        }) = stolen
        {
            assert_eq!(evicted_note_id, 2);
            assert_eq!(reason, StealPolicy::LowestVelocity);
        } else {
            assert!(false, "target stolen outcome");
        }
        assert!(vel_alloc.validate_invariants().is_empty());

        let mut rel_alloc = MpeChannelAllocator::new(
            zone,
            AllocationPolicy::LeastRecentlyUsed,
            StealPolicy::ReleasedFirst,
        );
        assert!(rel_alloc.allocate_note(1, 60, 100, 0).is_ok());
        assert!(rel_alloc.allocate_note(2, 64, 100, 10).is_ok());
        assert!(rel_alloc.mark_releasing(2, 15).is_ok());
        let stolen_rel = rel_alloc.allocate_note(3, 67, 100, 20);
        assert!(stolen_rel.is_ok());
        if let Ok(ChannelAllocationOutcome::Stolen {
            evicted_note_id, ..
        }) = stolen_rel
        {
            assert_eq!(evicted_note_id, 2);
        } else {
            assert!(false, "target releasing voice stolen");
        }
        let panic_msgs = rel_alloc.panic_all_notes_off();
        assert_eq!(panic_msgs.len(), 6);
        assert_eq!(rel_alloc.active_voice_count(), 0);
    }
}

#[test]
fn test_allocator_sticky_policy_and_duplicate_guard() {
    let zone_res = MpeZoneConfig::new(MpeZoneKind::Upper, 3, 2.0, 48.0);
    assert!(zone_res.is_ok());
    if let Ok(zone) = zone_res {
        let mut alloc = MpeChannelAllocator::new(
            zone,
            AllocationPolicy::NoteNumberSticky,
            StealPolicy::SameNoteFirst,
        );
        let first = alloc.allocate_note(100, 62, 90, 0);
        assert!(first.is_ok());
        if let Ok(f) = first {
            let ch = f.channel();
            assert!(matches!(
                alloc.allocate_note(100, 62, 90, 10),
                Err(MpeSpecError::DuplicateActiveNote { .. })
            ));
            assert!(alloc.release_note(100, 100).is_ok());
            let second = alloc.allocate_note(101, 62, 95, 120);
            assert!(second.is_ok());
            if let Ok(s) = second {
                assert_eq!(s.channel(), ch);
                assert!(matches!(s, ChannelAllocationOutcome::ReusedSameNote { .. }));
            }
        }
    }
}

#[test]
fn test_emitter_deadband_suppression() {
    let emitter_res = MpeExpressionEmitter::new(
        48.0,
        MpeEmitterThresholds {
            pitch_bend_deadband_14bit: 2,
            slide_deadband_7bit: 1,
            pressure_deadband_7bit: 1,
        },
    );
    assert!(emitter_res.is_ok());
    if let Ok(mut emitter) = emitter_res {
        let s0 = MpeExpressionSample {
            pitch_bend_semitones: 0.0,
            slide_norm: 0.5,
            pressure_norm: 0.2,
        };
        let first = emitter.emit_sample(1, s0);
        assert!(first.is_ok());
        if let Ok(msgs) = first {
            assert_eq!(msgs.len(), 3);
        }
        let dup = emitter.emit_sample(1, s0);
        assert!(dup.is_ok());
        if let Ok(msgs) = dup {
            assert_eq!(msgs.len(), 0);
        }
        assert_eq!(emitter.suppressed_count(), 3);
        assert!(emitter.reset_channel(1).is_ok());
        let after_reset = emitter.emit_sample(1, s0);
        assert!(after_reset.is_ok());
        if let Ok(msgs) = after_reset {
            assert_eq!(msgs.len(), 3);
        }
    }
}

#[test]
fn test_render_notes_to_mpe_plan_full_flow() {
    let zone_res = MpeZoneConfig::new(MpeZoneKind::Lower, 4, 2.0, 48.0);
    let r1 = TickRange::new(0, 960);
    let r2 = TickRange::new(240, 1200);
    assert!(zone_res.is_ok() && r1.is_ok() && r2.is_ok());
    if let (Ok(zone), Ok(ra), Ok(rb)) = (zone_res, r1, r2) {
        let n1 = MpeNoteSpec::new(1, 60, ra, 100, 64, MpeZoneKind::Lower, 48.0);
        let n2 = MpeNoteSpec::new(2, 67, rb, 95, 64, MpeZoneKind::Lower, 48.0);
        assert!(n1.is_ok() && n2.is_ok());
        if let (Ok(mut a), Ok(b)) = (n1, n2) {
            assert!(
                a.expressions
                    .pitch_bend
                    .upsert_keyframe(0.0, 0.0, InterpolationMode::Linear)
                    .is_ok()
            );
            assert!(
                a.expressions
                    .pitch_bend
                    .upsert_keyframe(1.0, 7.0, InterpolationMode::Linear)
                    .is_ok()
            );
            let plan_res = render_notes_to_mpe_plan(
                zone,
                AllocationPolicy::RoundRobin,
                StealPolicy::OldestActive,
                &[a, b],
                240,
                MpeEmitterThresholds::default(),
            );
            assert!(plan_res.is_ok());
            if let Ok(plan) = plan_res {
                assert_eq!(plan.fairness.total_allocations, 2);
                let mut used_channels = BTreeSet::new();
                let mut note_on_count = 0_usize;
                let mut note_off_count = 0_usize;
                for ev in &plan.events {
                    match ev.message {
                        Midi1Message::NoteOn { channel, .. } => {
                            used_channels.insert(channel);
                            note_on_count += 1;
                        }
                        Midi1Message::NoteOff { .. } => {
                            note_off_count += 1;
                        }
                        _ => {}
                    }
                }
                assert_eq!(note_on_count, 2);
                assert_eq!(note_off_count, 2);
                assert_eq!(used_channels.len(), 2);
            }
        }
    }
}

#[test]
fn test_diff_expression_curves_and_copy_catalog() {
    let before = NoteExpressionCurve::flat(ExpressionLaneKind::PitchBend, 48.0);
    let after = NoteExpressionCurve::new(ExpressionLaneKind::PitchBend, 48.0);
    assert!(before.is_ok() && after.is_ok());
    if let (Ok(b), Ok(mut a)) = (before, after) {
        assert!(
            a.upsert_keyframe(0.0, 0.0, InterpolationMode::Linear)
                .is_ok()
        );
        assert!(
            a.upsert_keyframe(1.0, 12.0, InterpolationMode::Linear)
                .is_ok()
        );
        let diff = diff_expression_curves(&b, &a, 16);
        assert!(diff.changed);
        assert_approx(diff.max_abs_delta, 12.0, 1e-6);
        let same = diff_expression_curves(&b, &b, 16);
        assert!(!same.changed);
    }

    let catalog = ui_copy_catalog();
    assert_eq!(catalog.len(), 10);
    for entry in catalog {
        assert!(!entry.key.is_empty());
        assert!(!entry.label_zh.is_empty());
    }
    let err_msg = format!(
        "{}",
        MpeSpecError::NoAvailableMemberChannel {
            zone: MpeZoneKind::Lower
        }
    );
    assert!(err_msg.contains("下分区"));
}
