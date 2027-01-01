use super::*;

fn default_timeline(
    markings: Vec<DynamicMarkingEvent>,
    hairpins: Vec<HairpinAnchorSpec>,
) -> Result<DynamicsCurveTimeline, DynamicsCurveError> {
    DynamicsCurveTimeline::build(DynamicVelocityMappingTable::default(), markings, hairpins)
}

#[test]
fn module_metadata_and_marking_table_are_monotonic() {
    assert_eq!(
        module_spec_key(),
        "score_dynamics_hairpin_velocity_curve_spec_v1"
    );
    assert_eq!(midi_value_bounds(), (1, 127));
    assert_eq!(exponential_curvature_bounds(), (0.25, 4.0));

    let table = DynamicVelocityMappingTable::default();
    assert!(table.validate().is_ok());

    let sustained_sequence = [
        DynamicMarking::Ppp,
        DynamicMarking::Pp,
        DynamicMarking::P,
        DynamicMarking::Mp,
        DynamicMarking::Mf,
        DynamicMarking::F,
        DynamicMarking::Ff,
        DynamicMarking::Fff,
    ];
    let mut prev_vel = 0u8;
    let mut prev_cc11 = 0u8;
    for (idx, marking) in sustained_sequence.iter().copied().enumerate() {
        assert!(marking.is_sustained());
        assert_eq!(marking.sustained_rank(), Some(idx));
        assert_eq!(DynamicMarking::from_sustained_rank(idx), marking);
        assert!(!marking.symbol().is_empty());

        let target = match table.resolve_sustained_target(marking) {
            Ok(v) => v,
            Err(err) => {
                assert!(false, "解析默认力度失败: {err}");
                return;
            }
        };
        assert_eq!(table.resolve_initial_target(marking), target);
        assert!(target.velocity > prev_vel);
        assert!(target.expression_cc11 > prev_cc11);
        prev_vel = target.velocity;
        prev_cc11 = target.expression_cc11;
    }

    assert!(!DynamicMarking::Sfz.is_sustained());
    assert!(!DynamicMarking::Fp.is_sustained());
    assert_eq!(DynamicMarking::Sfz.symbol(), "sfz");
    assert_eq!(DynamicMarking::Fp.symbol(), "fp");
    assert!(table.resolve_initial_target(DynamicMarking::Sfz).velocity > 80);
    assert_eq!(
        table.resolve_initial_target(DynamicMarking::Fp).velocity,
        96
    );
}

#[test]
fn linear_and_exponential_hairpin_curves_sample_deterministically() {
    let markings = vec![
        DynamicMarkingEvent {
            id: 1,
            voice_id: 1,
            tick: 0,
            marking: DynamicMarking::P,
            priority: 10,
            layer_order: 1,
        },
        DynamicMarkingEvent {
            id: 2,
            voice_id: 2,
            tick: 0,
            marking: DynamicMarking::P,
            priority: 10,
            layer_order: 1,
        },
    ];
    let hairpins = vec![
        HairpinAnchorSpec {
            id: 101,
            voice_id: 1,
            start_tick: 0,
            end_tick: 400,
            direction: HairpinDirection::Crescendo,
            curve_shape: HairpinCurveShape::Linear,
            explicit_start_marking: None,
            explicit_end_marking: Some(DynamicMarking::Ff),
            priority: 10,
            layer_order: 1,
        },
        HairpinAnchorSpec {
            id: 102,
            voice_id: 2,
            start_tick: 0,
            end_tick: 400,
            direction: HairpinDirection::Crescendo,
            curve_shape: HairpinCurveShape::Exponential { curvature: 2.0 },
            explicit_start_marking: Some(DynamicMarking::P),
            explicit_end_marking: Some(DynamicMarking::Ff),
            priority: 10,
            layer_order: 1,
        },
    ];

    let timeline = match default_timeline(markings, hairpins) {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "构建渐强时间线失败: {err}");
            return;
        }
    };

    assert_eq!(timeline.voice_ids(), vec![1, 2]);
    assert_eq!(timeline.mapping_table().sfz_release_ticks, 120);

    let linear_mid = match timeline.sample_voice_at(1, 200) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "采样线性中点失败: {err}");
            return;
        }
    };
    let exp_mid = match timeline.sample_voice_at(2, 200) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "采样指数中点失败: {err}");
            return;
        }
    };

    assert_eq!(linear_mid.velocity, 80);
    assert_eq!(linear_mid.expression_cc11, 82);
    assert_eq!(
        linear_mid.active_source,
        DynamicSampleSource::HairpinCurve {
            hairpin_id: 101,
            direction: HairpinDirection::Crescendo,
        }
    );

    assert_eq!(exp_mid.velocity, 64);
    assert_eq!(exp_mid.expression_cc11, 66);
    assert!(exp_mid.velocity < linear_mid.velocity);

    let range_first = match timeline.sample_voice_range(2, 0, 400, 100) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "区间采样失败: {err}");
            return;
        }
    };
    let range_second = match timeline.sample_voice_range(2, 0, 400, 100) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "重复区间采样失败: {err}");
            return;
        }
    };
    assert_eq!(range_first, range_second);
    assert_eq!(range_first.len(), 5);
    assert_eq!(range_first[0].velocity, 48);
    assert_eq!(range_first[4].velocity, 112);

    let unconfigured_voice = match timeline.sample_voice_at(99, 120) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "采样默认声部失败: {err}");
            return;
        }
    };
    assert_eq!(unconfigured_voice.velocity, 80);
    assert_eq!(
        unconfigured_voice.active_source,
        DynamicSampleSource::DefaultBaseline
    );
}

#[test]
fn sfz_and_fp_transients_behave_without_corrupting_baseline() {
    let markings = vec![
        DynamicMarkingEvent {
            id: 10,
            voice_id: 1,
            tick: 0,
            marking: DynamicMarking::Mp,
            priority: 10,
            layer_order: 1,
        },
        DynamicMarkingEvent {
            id: 11,
            voice_id: 1,
            tick: 240,
            marking: DynamicMarking::Sfz,
            priority: 20,
            layer_order: 2,
        },
        DynamicMarkingEvent {
            id: 12,
            voice_id: 1,
            tick: 600,
            marking: DynamicMarking::Fp,
            priority: 20,
            layer_order: 3,
        },
    ];
    let timeline = match default_timeline(markings, Vec::new()) {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "构建瞬态测试时间线失败: {err}");
            return;
        }
    };

    let sfz_attack = match timeline.sample_voice_at(1, 240) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(sfz_attack.velocity, 90);
    assert_eq!(sfz_attack.expression_cc11, 88);
    assert_eq!(
        sfz_attack.active_source,
        DynamicSampleSource::SforzandoImpulse { event_id: 11 }
    );

    let sfz_half = match timeline.sample_voice_at(1, 300) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(sfz_half.velocity, 77);

    let sfz_after = match timeline.sample_voice_at(1, 360) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(sfz_after.velocity, 64);
    assert_eq!(
        sfz_after.active_source,
        DynamicSampleSource::SustainedMarking {
            event_id: 10,
            marking: DynamicMarking::Mp,
        }
    );

    let fp_attack = match timeline.sample_voice_at(1, 600) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(fp_attack.velocity, 96);
    assert_eq!(
        fp_attack.active_source,
        DynamicSampleSource::FortePianoDrop { event_id: 12 }
    );

    let fp_mid = match timeline.sample_voice_at(1, 648) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(fp_mid.velocity, 72);

    let fp_settled = match timeline.sample_voice_at(1, 696) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(fp_settled.velocity, 48);
    assert_eq!(
        fp_settled.active_source,
        DynamicSampleSource::SustainedMarking {
            event_id: 12,
            marking: DynamicMarking::P,
        }
    );
}

#[test]
fn same_voice_conflict_priority_and_truncation_are_deterministic() {
    let markings = vec![
        DynamicMarkingEvent {
            id: 1,
            voice_id: 1,
            tick: 0,
            marking: DynamicMarking::P,
            priority: 10,
            layer_order: 1,
        },
        DynamicMarkingEvent {
            id: 2,
            voice_id: 1,
            tick: 0,
            marking: DynamicMarking::F,
            priority: 15,
            layer_order: 0,
        },
        DynamicMarkingEvent {
            id: 3,
            voice_id: 1,
            tick: 300,
            marking: DynamicMarking::Pp,
            priority: 20,
            layer_order: 1,
        },
        DynamicMarkingEvent {
            id: 4,
            voice_id: 1,
            tick: 480,
            marking: DynamicMarking::Sfz,
            priority: 10,
            layer_order: 1,
        },
        DynamicMarkingEvent {
            id: 5,
            voice_id: 1,
            tick: 480,
            marking: DynamicMarking::Sfz,
            priority: 10,
            layer_order: 2,
        },
    ];
    let hairpins = vec![
        HairpinAnchorSpec {
            id: 201,
            voice_id: 1,
            start_tick: 0,
            end_tick: 600,
            direction: HairpinDirection::Diminuendo,
            curve_shape: HairpinCurveShape::Linear,
            explicit_start_marking: None,
            explicit_end_marking: None,
            priority: 15,
            layer_order: 1,
        },
        HairpinAnchorSpec {
            id: 202,
            voice_id: 1,
            start_tick: 100,
            end_tick: 260,
            direction: HairpinDirection::Crescendo,
            curve_shape: HairpinCurveShape::Linear,
            explicit_start_marking: Some(DynamicMarking::Mp),
            explicit_end_marking: Some(DynamicMarking::Ff),
            priority: 25,
            layer_order: 1,
        },
    ];

    let timeline = match default_timeline(markings, hairpins) {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "构建冲突测试时间线失败: {err}");
            return;
        }
    };

    let conflicts = timeline.conflict_resolutions();
    assert!(conflicts.contains(&DynamicConflictResolution {
        voice_id: 1,
        tick: 0,
        kind: DynamicConflictKind::SameTickMarkingOverride,
        winner_id: 2,
        loser_id: 1,
    }));
    assert!(conflicts.contains(&DynamicConflictResolution {
        voice_id: 1,
        tick: 300,
        kind: DynamicConflictKind::MarkingTruncatesHairpin,
        winner_id: 3,
        loser_id: 201,
    }));
    assert!(conflicts.contains(&DynamicConflictResolution {
        voice_id: 1,
        tick: 100,
        kind: DynamicConflictKind::OverlappingHairpinOverride,
        winner_id: 202,
        loser_id: 201,
    }));
    assert!(conflicts.contains(&DynamicConflictResolution {
        voice_id: 1,
        tick: 480,
        kind: DynamicConflictKind::SameTickMarkingOverride,
        winner_id: 5,
        loser_id: 4,
    }));

    let at_180 = match timeline.sample_voice_at(1, 180) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(
        at_180.active_source,
        DynamicSampleSource::HairpinCurve {
            hairpin_id: 202,
            direction: HairpinDirection::Crescendo,
        }
    );

    let at_300 = match timeline.sample_voice_at(1, 300) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(at_300.velocity, 32);
    assert_eq!(
        at_300.active_source,
        DynamicSampleSource::SustainedMarking {
            event_id: 3,
            marking: DynamicMarking::Pp,
        }
    );
}

#[test]
fn validation_errors_return_simplified_chinese_messages() {
    let mut bad_range_table = DynamicVelocityMappingTable::default();
    bad_range_table.sustained_levels[0].velocity = 0;
    let err = match bad_range_table.validate() {
        Ok(()) => {
            assert!(false);
            return;
        }
        Err(e) => e,
    };
    assert!(err.to_string().contains("超出合法 MIDI 范围"));

    let mut non_mono_table = DynamicVelocityMappingTable::default();
    non_mono_table.sustained_levels[3].velocity = non_mono_table.sustained_levels[2].velocity;
    let err = match non_mono_table.validate() {
        Ok(()) => {
            assert!(false);
            return;
        }
        Err(e) => e,
    };
    assert!(err.to_string().contains("严格递增"));

    let mut bad_sfz_table = DynamicVelocityMappingTable::default();
    bad_sfz_table.sfz_release_ticks = 0;
    let err = match bad_sfz_table.validate() {
        Ok(()) => {
            assert!(false);
            return;
        }
        Err(e) => e,
    };
    assert!(err.to_string().contains("衰减时长"));

    let mut bad_fp_table = DynamicVelocityMappingTable::default();
    bad_fp_table.fp_attack_marking = DynamicMarking::P;
    bad_fp_table.fp_sustain_marking = DynamicMarking::F;
    let err = match bad_fp_table.validate() {
        Ok(()) => {
            assert!(false);
            return;
        }
        Err(e) => e,
    };
    assert!(err.to_string().contains("fp 力度落差配置无效"));

    let mut bad_step_table = DynamicVelocityMappingTable::default();
    bad_step_table.default_hairpin_step_levels = 0;
    let err = match bad_step_table.validate() {
        Ok(()) => {
            assert!(false);
            return;
        }
        Err(e) => e,
    };
    assert!(err.to_string().contains("默认渐强渐弱级差"));

    let bad_curvature = default_timeline(
        Vec::new(),
        vec![HairpinAnchorSpec {
            id: 1,
            voice_id: 1,
            start_tick: 0,
            end_tick: 100,
            direction: HairpinDirection::Crescendo,
            curve_shape: HairpinCurveShape::Exponential { curvature: 9.0 },
            explicit_start_marking: Some(DynamicMarking::P),
            explicit_end_marking: Some(DynamicMarking::F),
            priority: 1,
            layer_order: 1,
        }],
    );
    match bad_curvature {
        Err(e) => assert!(e.to_string().contains("指数曲线曲率")),
        Ok(_) => assert!(false),
    }

    let bad_direction = default_timeline(
        Vec::new(),
        vec![HairpinAnchorSpec {
            id: 2,
            voice_id: 1,
            start_tick: 0,
            end_tick: 100,
            direction: HairpinDirection::Crescendo,
            curve_shape: HairpinCurveShape::Linear,
            explicit_start_marking: Some(DynamicMarking::Ff),
            explicit_end_marking: Some(DynamicMarking::Pp),
            priority: 1,
            layer_order: 1,
        }],
    );
    match bad_direction {
        Err(e) => assert!(e.to_string().contains("起止力度方向冲突")),
        Ok(_) => assert!(false),
    }

    let bad_anchor = default_timeline(
        Vec::new(),
        vec![HairpinAnchorSpec {
            id: 3,
            voice_id: 1,
            start_tick: 0,
            end_tick: 100,
            direction: HairpinDirection::Crescendo,
            curve_shape: HairpinCurveShape::Linear,
            explicit_start_marking: Some(DynamicMarking::Sfz),
            explicit_end_marking: Some(DynamicMarking::F),
            priority: 1,
            layer_order: 1,
        }],
    );
    match bad_anchor {
        Err(e) => assert!(e.to_string().contains("瞬态或复合记号")),
        Ok(_) => assert!(false),
    }

    let bad_range = default_timeline(
        Vec::new(),
        vec![HairpinAnchorSpec {
            id: 4,
            voice_id: 1,
            start_tick: 200,
            end_tick: 200,
            direction: HairpinDirection::Crescendo,
            curve_shape: HairpinCurveShape::Linear,
            explicit_start_marking: Some(DynamicMarking::P),
            explicit_end_marking: Some(DynamicMarking::F),
            priority: 1,
            layer_order: 1,
        }],
    );
    match bad_range {
        Err(e) => assert!(e.to_string().contains("时间区间无效")),
        Ok(_) => assert!(false),
    }

    let dup_events = default_timeline(
        vec![
            DynamicMarkingEvent {
                id: 7,
                voice_id: 1,
                tick: 0,
                marking: DynamicMarking::P,
                priority: 1,
                layer_order: 1,
            },
            DynamicMarkingEvent {
                id: 7,
                voice_id: 1,
                tick: 100,
                marking: DynamicMarking::F,
                priority: 1,
                layer_order: 1,
            },
        ],
        Vec::new(),
    );
    match dup_events {
        Err(e) => assert!(e.to_string().contains("重复的力度记号事件编号")),
        Ok(_) => assert!(false),
    }

    let dup_hairpins = default_timeline(
        Vec::new(),
        vec![
            HairpinAnchorSpec {
                id: 8,
                voice_id: 1,
                start_tick: 0,
                end_tick: 100,
                direction: HairpinDirection::Crescendo,
                curve_shape: HairpinCurveShape::Linear,
                explicit_start_marking: Some(DynamicMarking::P),
                explicit_end_marking: Some(DynamicMarking::F),
                priority: 1,
                layer_order: 1,
            },
            HairpinAnchorSpec {
                id: 8,
                voice_id: 1,
                start_tick: 100,
                end_tick: 200,
                direction: HairpinDirection::Diminuendo,
                curve_shape: HairpinCurveShape::Linear,
                explicit_start_marking: Some(DynamicMarking::F),
                explicit_end_marking: Some(DynamicMarking::P),
                priority: 1,
                layer_order: 1,
            },
        ],
    );
    match dup_hairpins {
        Err(e) => assert!(e.to_string().contains("重复的渐强渐弱锚点编号")),
        Ok(_) => assert!(false),
    }

    let ok_timeline = match default_timeline(Vec::new(), Vec::new()) {
        Ok(t) => t,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    match ok_timeline.sample_voice_range(1, 200, 100, 10) {
        Err(e) => assert!(e.to_string().contains("采样区间参数非法")),
        Ok(_) => assert!(false),
    }
    match ok_timeline.sample_voice_range(1, 0, 1_000_000, 1) {
        Err(e) => assert!(e.to_string().contains("超过安全上限")),
        Ok(_) => assert!(false),
    }
}
