use super::*;
use std::collections::{BTreeMap, BTreeSet};

fn span(start: u64, end: u64) -> TickSpan {
    match TickSpan::new(start, end) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "测试构造区间失败：{}", err);
            TickSpan {
                start_tick: 0,
                end_tick: 1,
            }
        }
    }
}

fn default_tempo_map() -> TempoMapDep {
    TempoMapDep {
        sample_rate_hz: 48_000,
        ppq: 960,
        points: vec![
            TempoPoint {
                tick: 0,
                bpm_milli: 120_000,
                ramp_to_next: false,
            },
            TempoPoint {
                tick: 3_840,
                bpm_milli: 128_000,
                ramp_to_next: true,
            },
        ],
    }
}

fn build_kick_track() -> TrackFreezeSpec {
    let mut eq_params = BTreeMap::new();
    eq_params.insert("low_shelf_db_milli".to_string(), 2_500);
    eq_params.insert("high_cut_hz".to_string(), 16_000);

    TrackFreezeSpec {
        track_id: "track_kick".to_string(),
        total_ticks: 7_680,
        segment_len_ticks: 1_920,
        freeze_up_to_slot: Some(0),
        preroll_ticks: 120,
        base_tail_ticks: 240,
        midi_clips: vec![
            MidiClipDep {
                clip_id: "midi_kick_1".to_string(),
                span: span(0, 1_920),
                content_hash: 0x1111_2222_3333_4444,
                transpose_semitones: 0,
                velocity_scale_bps: 10_000,
                muted: false,
            },
            MidiClipDep {
                clip_id: "midi_kick_2".to_string(),
                span: span(3_840, 5_760),
                content_hash: 0x5555_6666_7777_8888,
                transpose_semitones: 0,
                velocity_scale_bps: 9_500,
                muted: false,
            },
        ],
        audio_clips: Vec::new(),
        plugin_chain: vec![
            PluginSlotDep {
                slot_index: 0,
                plugin_id: "unbound.eq.pro".to_string(),
                preset_hash: 0xaaaa_0001,
                bypassed: false,
                tempo_synced: false,
                latency_samples: 64,
                tail_ticks: 240,
                params: eq_params,
            },
            PluginSlotDep {
                slot_index: 1,
                plugin_id: "unbound.meter.post".to_string(),
                preset_hash: 0xbbbb_0002,
                bypassed: false,
                tempo_synced: false,
                latency_samples: 0,
                tail_ticks: 0,
                params: BTreeMap::new(),
            },
        ],
        automation_lanes: vec![
            AutomationLaneDep {
                lane_id: "auto_kick_eq".to_string(),
                target_slot: 0,
                param_id: "low_shelf_db_milli".to_string(),
                points: vec![
                    AutomationPoint {
                        tick: 0,
                        value_micros: 2_500_000,
                        curve: AutomationCurveKind::Linear,
                    },
                    AutomationPoint {
                        tick: 2_400,
                        value_micros: 4_000_000,
                        curve: AutomationCurveKind::Smooth,
                    },
                ],
            },
            AutomationLaneDep {
                lane_id: "auto_post_meter".to_string(),
                target_slot: 1,
                param_id: "peak_hold_ms".to_string(),
                points: vec![AutomationPoint {
                    tick: 1_000,
                    value_micros: 500_000,
                    curve: AutomationCurveKind::Step,
                }],
            },
        ],
        sidechain_sources: Vec::new(),
    }
}

fn build_bass_track() -> TrackFreezeSpec {
    let mut comp_params = BTreeMap::new();
    comp_params.insert("threshold_millidb".to_string(), -18_000);
    comp_params.insert("ratio_bps".to_string(), 40_000);

    TrackFreezeSpec {
        track_id: "track_bass".to_string(),
        total_ticks: 7_680,
        segment_len_ticks: 1_920,
        freeze_up_to_slot: None,
        preroll_ticks: 0,
        base_tail_ticks: 120,
        midi_clips: Vec::new(),
        audio_clips: vec![AudioClipDep {
            clip_id: "audio_bass_main".to_string(),
            span: span(0, 7_680),
            source_asset_hash: 0x9999_aaaa_bbbb_cccc,
            source_offset_samples: 0,
            gain_millidb: -1_500,
            tempo_synced: false,
            warp_signature: 0,
            muted: false,
        }],
        plugin_chain: vec![PluginSlotDep {
            slot_index: 0,
            plugin_id: "unbound.comp.sidechain".to_string(),
            preset_hash: 0xcccc_0003,
            bypassed: false,
            tempo_synced: false,
            latency_samples: 128,
            tail_ticks: 360,
            params: comp_params,
        }],
        automation_lanes: vec![AutomationLaneDep {
            lane_id: "auto_bass_thresh".to_string(),
            target_slot: 0,
            param_id: "threshold_millidb".to_string(),
            points: vec![
                AutomationPoint {
                    tick: 0,
                    value_micros: -18_000_000,
                    curve: AutomationCurveKind::Exponential,
                },
                AutomationPoint {
                    tick: 4_800,
                    value_micros: -24_000_000,
                    curve: AutomationCurveKind::Linear,
                },
            ],
        }],
        sidechain_sources: vec![SidechainSourceDep {
            source_track_id: "track_kick".to_string(),
            target_slot: 0,
            send_level_millidb: 0,
            pre_fader: true,
            preroll_ticks: 120,
            tail_ticks: 240,
        }],
    }
}

fn build_ambient_audio_track() -> TrackFreezeSpec {
    TrackFreezeSpec {
        track_id: "track_ambient".to_string(),
        total_ticks: 7_680,
        segment_len_ticks: 1_920,
        freeze_up_to_slot: None,
        preroll_ticks: 0,
        base_tail_ticks: 0,
        midi_clips: Vec::new(),
        audio_clips: vec![AudioClipDep {
            clip_id: "audio_pad_raw".to_string(),
            span: span(0, 7_680),
            source_asset_hash: 0x7777_1234_5678_9999,
            source_offset_samples: 4_800,
            gain_millidb: 0,
            tempo_synced: false,
            warp_signature: 0,
            muted: false,
        }],
        plugin_chain: Vec::new(),
        automation_lanes: Vec::new(),
        sidechain_sources: Vec::new(),
    }
}

fn make_graph() -> FreezeDependencyGraph {
    let mut graph = match FreezeDependencyGraph::new(default_tempo_map()) {
        Ok(g) => g,
        Err(err) => {
            assert!(false, "初始化依赖图失败：{}", err);
            return match FreezeDependencyGraph::new(TempoMapDep {
                sample_rate_hz: 48_000,
                ppq: 960,
                points: Vec::new(),
            }) {
                Ok(g) => g,
                Err(_) => loop {},
            };
        }
    };
    assert!(graph.register_track(build_kick_track()).is_ok());
    assert!(graph.register_track(build_bass_track()).is_ok());
    assert!(graph.register_track(build_ambient_audio_track()).is_ok());
    graph
}

#[test]
fn test_segment_fingerprint_determinism_and_input_sensitivity() {
    let mut graph_a = make_graph();
    let mut graph_b = make_graph();

    let fps_a = match graph_a.compute_all_fingerprints() {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "计算指纹失败：{}", err);
            return;
        }
    };
    let fps_b = match graph_b.compute_all_fingerprints() {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "重复计算指纹失败：{}", err);
            return;
        }
    };
    assert_eq!(fps_a, fps_b);
    let sample_fp = fps_a.get(&("track_kick".to_string(), 0)).copied();
    assert!(sample_fp.is_some());
    if let Some(fp) = sample_fp {
        assert_eq!(fp.to_hex().len(), 32);
    }

    let mut kick_post_modified = build_kick_track();
    kick_post_modified.plugin_chain[1]
        .params
        .insert("peak_hold_ms".to_string(), 999);
    assert!(graph_b.update_track(kick_post_modified).is_ok());
    let fps_after_post_edit = match graph_b.compute_all_fingerprints() {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "更新冻结边界后插件失败：{}", err);
            return;
        }
    };
    assert_eq!(fps_a, fps_after_post_edit);

    let mut kick_midi_modified = build_kick_track();
    kick_midi_modified.midi_clips[0].content_hash = 0xdead_beef_cafe_0001;
    assert!(graph_a.update_track(kick_midi_modified).is_ok());
    let fps_after_midi_edit = match graph_a.compute_all_fingerprints() {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "更新 MIDI 片段后计算指纹失败：{}", err);
            return;
        }
    };

    assert_ne!(
        fps_a.get(&("track_kick".to_string(), 0)),
        fps_after_midi_edit.get(&("track_kick".to_string(), 0))
    );
    assert_ne!(
        fps_a.get(&("track_kick".to_string(), 1)),
        fps_after_midi_edit.get(&("track_kick".to_string(), 1))
    );
    assert_eq!(
        fps_a.get(&("track_kick".to_string(), 3)),
        fps_after_midi_edit.get(&("track_kick".to_string(), 3))
    );
    assert_ne!(
        fps_a.get(&("track_bass".to_string(), 0)),
        fps_after_midi_edit.get(&("track_bass".to_string(), 0))
    );
    assert_eq!(
        fps_a.get(&("track_ambient".to_string(), 0)),
        fps_after_midi_edit.get(&("track_ambient".to_string(), 0))
    );
}

#[test]
fn test_topological_order_and_cycle_detection() {
    let graph = make_graph();
    let order = match graph.topological_order() {
        Ok(o) => o,
        Err(err) => {
            assert!(false, "拓扑排序失败：{}", err);
            return;
        }
    };
    let kick_pos = order.iter().position(|id| id == "track_kick");
    let bass_pos = order.iter().position(|id| id == "track_bass");
    assert!(kick_pos.is_some());
    assert!(bass_pos.is_some());
    if let (Some(k), Some(b)) = (kick_pos, bass_pos) {
        assert!(k < b);
    }

    let mut cyclic_graph = make_graph();
    let mut kick_with_cycle = build_kick_track();
    kick_with_cycle.sidechain_sources.push(SidechainSourceDep {
        source_track_id: "track_bass".to_string(),
        target_slot: 0,
        send_level_millidb: -6_000,
        pre_fader: false,
        preroll_ticks: 0,
        tail_ticks: 0,
    });
    assert!(cyclic_graph.update_track(kick_with_cycle).is_ok());

    let err = cyclic_graph.topological_order();
    assert!(matches!(
        err,
        Err(FreezeCacheError::CyclicSidechainDependency { .. })
    ));
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("检测到侧链循环依赖路径"));
    }
}

#[test]
fn test_dirty_span_propagation_and_incremental_rerender_plan() {
    let mut graph = make_graph();
    let initial_fps = match graph.compute_all_fingerprints() {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "初始指纹计算失败：{}", err);
            return;
        }
    };

    let mut updated_kick = build_kick_track();
    updated_kick.midi_clips[0].velocity_scale_bps = 8_000;
    assert!(graph.update_track(updated_kick).is_ok());

    let changes = vec![
        InvalidationChange::MidiClipChanged {
            track_id: "track_kick".to_string(),
            span: span(0, 1_920),
        },
        InvalidationChange::AutomationChanged {
            track_id: "track_kick".to_string(),
            slot_index: 1,
            span: span(3_840, 5_760),
        },
        InvalidationChange::PluginParamChanged {
            track_id: "track_kick".to_string(),
            slot_index: 1,
            affected_span: None,
        },
    ];

    let plan = match graph.plan_incremental_rerender(&changes, &initial_fps) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "生成增量重渲染计划失败：{}", err);
            return;
        }
    };

    assert!(plan.track_summaries.contains_key("track_kick"));
    assert!(plan.track_summaries.contains_key("track_bass"));
    assert!(!plan.track_summaries.contains_key("track_ambient"));

    if let Some(bass_summary) = plan.track_summaries.get("track_bass") {
        assert!(bass_summary.propagated_from_upstream);
        assert!(bass_summary.affected_segments.contains(&0));
        assert!(bass_summary.affected_segments.contains(&1));
    }

    let mut seen_bass = false;
    for task in &plan.ordered_tasks {
        if task.track_id == "track_bass" {
            seen_bass = true;
        } else if task.track_id == "track_kick" {
            assert!(!seen_bass);
        }
        assert!(task.reason_count >= 1);
    }
    assert!(plan.estimated_render_ticks > 0);
    assert!(plan.cache_hit_ratio_bps > 0 && plan.cache_hit_ratio_bps < 10_000);

    let noop_plan = match graph.plan_incremental_rerender(
        &[InvalidationChange::MidiClipChanged {
            track_id: "track_kick".to_string(),
            span: span(0, 1_920),
        }],
        &match graph.compute_all_fingerprints() {
            Ok(m) => m,
            Err(_) => BTreeMap::new(),
        },
    ) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "伪脏跳过规划失败：{}", err);
            return;
        }
    };
    assert!(noop_plan.ordered_tasks.is_empty());
    assert_eq!(
        noop_plan.skipped_unchanged_segments,
        noop_plan.total_candidate_segments
    );
    assert_eq!(noop_plan.cache_hit_ratio_bps, 10_000);
}

#[test]
fn test_tempo_map_and_structural_invalidation_scoping() {
    let mut graph = make_graph();
    let initial_fps = match graph.compute_all_fingerprints() {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "初始指纹失败：{}", err);
            return;
        }
    };

    let mut new_tempo = default_tempo_map();
    new_tempo.points[1].bpm_milli = 135_000;
    assert!(graph.set_tempo_map(new_tempo).is_ok());

    let tempo_changes = vec![InvalidationChange::TempoMapChanged {
        span: span(3_840, 5_760),
    }];
    let summaries = match graph.propagate_dirty_spans(&tempo_changes) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "速度图脏区间传播失败：{}", err);
            return;
        }
    };

    assert!(summaries.contains_key("track_kick"));
    assert!(summaries.contains_key("track_bass"));
    assert!(!summaries.contains_key("track_ambient"));
    if let Some(kick_sum) = summaries.get("track_kick") {
        assert!(!kick_sum.affected_segments.contains(&0));
        assert!(!kick_sum.affected_segments.contains(&1));
        assert!(kick_sum.affected_segments.contains(&2));
        assert!(kick_sum.affected_segments.contains(&3));
    }

    let structural_changes = vec![
        InvalidationChange::AudioClipChanged {
            track_id: "track_ambient".to_string(),
            span: span(1_920, 3_840),
        },
        InvalidationChange::PluginChainChanged {
            track_id: "track_ambient".to_string(),
        },
        InvalidationChange::SidechainRoutingChanged {
            target_track_id: "track_bass".to_string(),
            source_track_id: "track_kick".to_string(),
        },
    ];
    let struct_plan = match graph.plan_incremental_rerender(&structural_changes, &initial_fps) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "结构变更规划失败：{}", err);
            return;
        }
    };
    assert!(struct_plan.track_summaries.contains_key("track_ambient"));
    assert!(struct_plan.track_summaries.contains_key("track_bass"));
}

#[test]
fn test_freeze_unfreeze_state_machine_full_lifecycle() {
    let graph = make_graph();
    let fps = match graph.compute_all_fingerprints() {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "计算指纹失败：{}", err);
            return;
        }
    };
    let kick_spec = match graph.track("track_kick") {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "获取音轨失败：{}", err);
            return;
        }
    };

    let mut sm = match TrackFreezeStateMachine::new("track_kick", kick_spec.segment_count()) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "创建状态机失败：{}", err);
            return;
        }
    };
    assert_eq!(sm.track_id(), "track_kick");
    assert_eq!(sm.state_label(), "未冻结");
    assert!(sm.cached_fingerprints().is_empty());

    let fp0 = match fps.get(&("track_kick".to_string(), 0)).copied() {
        Some(f) => f,
        None => {
            assert!(false, "缺少切片 0 指纹");
            return;
        }
    };
    assert_eq!(
        sm.resolve_playback(0, fp0),
        Ok(PlaybackResolution::RealtimeRequired)
    );

    let gen1 = match sm.begin_freeze() {
        Ok(g) => g,
        Err(err) => {
            assert!(false, "开始冻结失败：{}", err);
            return;
        }
    };
    assert_eq!(gen1, 1);
    assert_eq!(sm.state_label(), "冻结渲染中");
    assert!(sm.cancel_freeze().is_ok());
    assert_eq!(sm.state_label(), "未冻结");

    let gen2 = match sm.begin_freeze() {
        Ok(g) => g,
        Err(err) => {
            assert!(false, "重新开始冻结失败：{}", err);
            return;
        }
    };
    assert_eq!(gen2, 2);

    for seg_idx in 0..kick_spec.segment_count() {
        let seg_span = match kick_spec.segment_span(seg_idx) {
            Ok(s) => s,
            Err(err) => {
                assert!(false, "切片区间失败：{}", err);
                return;
            }
        };
        let fp = match fps.get(&("track_kick".to_string(), seg_idx)).copied() {
            Some(f) => f,
            None => {
                assert!(false, "缺少切片指纹");
                return;
            }
        };
        let done = match sm.complete_segment(CachedSegmentEntry {
            segment_index: seg_idx,
            span: seg_span,
            fingerprint: fp,
            rendered_generation: 0,
        }) {
            Ok(d) => d,
            Err(err) => {
                assert!(false, "提交切片失败：{}", err);
                return;
            }
        };
        assert_eq!(done, seg_idx + 1 == kick_spec.segment_count());
    }

    assert_eq!(sm.state_label(), "已冻结");
    assert_eq!(sm.cached_fingerprints().len(), 4);
    assert_eq!(
        sm.resolve_playback(0, fp0),
        Ok(PlaybackResolution::CacheHit {
            segment_index: 0,
            rendered_generation: 2,
        })
    );

    let mut stale = BTreeSet::new();
    stale.insert(0);
    stale.insert(1);
    assert!(sm.apply_invalidation(vec![span(0, 2_160)], stale).is_ok());
    assert_eq!(sm.state_label(), "局部失效");

    let mut extra_stale = BTreeSet::new();
    extra_stale.insert(1);
    assert!(
        sm.apply_invalidation(vec![span(1_920, 3_000)], extra_stale)
            .is_ok()
    );
    assert_eq!(
        sm.resolve_playback(0, fp0),
        Ok(PlaybackResolution::CacheStaleNeedsRerender { segment_index: 0 })
    );
    let fp3 = match fps.get(&("track_kick".to_string(), 3)).copied() {
        Some(f) => f,
        None => {
            assert!(false, "缺少切片 3 指纹");
            return;
        }
    };
    assert_eq!(
        sm.resolve_playback(3, fp3),
        Ok(PlaybackResolution::CacheHit {
            segment_index: 3,
            rendered_generation: 2,
        })
    );

    let gen3 = match sm.begin_incremental_rerender() {
        Ok(g) => g,
        Err(err) => {
            assert!(false, "启动增量重渲染失败：{}", err);
            return;
        }
    };
    assert_eq!(gen3, 3);
    assert_eq!(sm.state_label(), "增量重渲染中");

    let new_fp0 = DependencyFingerprint {
        hi: fp0.hi ^ 0xff,
        lo: fp0.lo ^ 0xaa,
    };
    let done0 = match sm.complete_segment(CachedSegmentEntry {
        segment_index: 0,
        span: span(0, 1_920),
        fingerprint: new_fp0,
        rendered_generation: 0,
    }) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "增量重渲染切片 0 失败：{}", err);
            return;
        }
    };
    assert!(!done0);
    assert_eq!(
        sm.resolve_playback(0, new_fp0),
        Ok(PlaybackResolution::CacheHit {
            segment_index: 0,
            rendered_generation: 3,
        })
    );
    assert_eq!(
        sm.resolve_playback(1, fp0),
        Ok(PlaybackResolution::CacheStaleNeedsRerender { segment_index: 1 })
    );

    assert!(sm.cancel_rerender().is_ok());
    assert_eq!(sm.state_label(), "局部失效");

    let gen4 = match sm.begin_incremental_rerender() {
        Ok(g) => g,
        Err(err) => {
            assert!(false, "再次启动增量重渲染失败：{}", err);
            return;
        }
    };
    assert_eq!(gen4, 4);
    assert_eq!(
        sm.complete_segment(CachedSegmentEntry {
            segment_index: 0,
            span: span(0, 1_920),
            fingerprint: new_fp0,
            rendered_generation: 0,
        }),
        Ok(false)
    );
    assert_eq!(
        sm.complete_segment(CachedSegmentEntry {
            segment_index: 1,
            span: span(1_920, 3_840),
            fingerprint: new_fp0,
            rendered_generation: 0,
        }),
        Ok(true)
    );
    assert_eq!(sm.state_label(), "已冻结");
    assert!(matches!(
        sm.state(),
        TrackFreezeState::Frozen { generation: 4, .. }
    ));

    assert!(sm.begin_unfreeze().is_ok());
    assert_eq!(sm.state_label(), "解冻释放中");
    assert!(sm.finish_unfreeze().is_ok());
    assert_eq!(sm.state_label(), "未冻结");
}

#[test]
fn test_error_validation_and_chinese_messages() {
    let invalid_span = TickSpan::new(100, 100);
    assert!(matches!(
        invalid_span,
        Err(FreezeCacheError::InvalidTickSpan { .. })
    ));
    if let Err(e) = invalid_span {
        assert!(e.to_string().contains("无效的时间区间"));
    }

    let bad_tempo_cfg = FreezeDependencyGraph::new(TempoMapDep {
        sample_rate_hz: 0,
        ppq: 960,
        points: Vec::new(),
    });
    assert!(matches!(
        bad_tempo_cfg,
        Err(FreezeCacheError::InvalidTempoMapConfig { .. })
    ));
    if let Err(e) = bad_tempo_cfg {
        assert!(e.to_string().contains("速度图基础配置无效"));
    }

    let bad_tempo_bpm = FreezeDependencyGraph::new(TempoMapDep {
        sample_rate_hz: 48_000,
        ppq: 960,
        points: vec![TempoPoint {
            tick: 0,
            bpm_milli: 0,
            ramp_to_next: false,
        }],
    });
    assert!(matches!(
        bad_tempo_bpm,
        Err(FreezeCacheError::InvalidTempoBpm { .. })
    ));
    if let Err(e) = bad_tempo_bpm {
        assert!(e.to_string().contains("速度值必须大于零"));
    }

    let mut graph = make_graph();
    let dup = graph.register_track(build_kick_track());
    assert!(matches!(dup, Err(FreezeCacheError::DuplicateTrack { .. })));
    if let Err(e) = dup {
        assert!(e.to_string().contains("禁止重复注册"));
    }

    let mut unknown_sc = build_bass_track();
    unknown_sc.track_id = "track_orphan".to_string();
    unknown_sc.sidechain_sources[0].source_track_id = "missing_track".to_string();
    assert!(graph.register_track(unknown_sc).is_ok());
    let topo_err = graph.topological_order();
    assert!(matches!(
        topo_err,
        Err(FreezeCacheError::UnknownSidechainSource { .. })
    ));
    if let Err(e) = topo_err {
        assert!(e.to_string().contains("不存在的侧链源音轨"));
    }

    let mut bad_spec = build_kick_track();
    bad_spec.track_id = " ".to_string();
    assert!(matches!(
        bad_spec.validate(),
        Err(FreezeCacheError::EmptyIdentifier { .. })
    ));

    let mut bad_dur = build_kick_track();
    bad_dur.total_ticks = 0;
    assert!(matches!(
        bad_dur.validate(),
        Err(FreezeCacheError::InvalidTrackDuration { .. })
    ));

    let mut bad_seg_len = build_kick_track();
    bad_seg_len.segment_len_ticks = 0;
    assert!(matches!(
        bad_seg_len.validate(),
        Err(FreezeCacheError::InvalidSegmentLength { .. })
    ));

    let mut bad_dup_slot = build_kick_track();
    bad_dup_slot.plugin_chain[1].slot_index = 0;
    assert!(matches!(
        bad_dup_slot.validate(),
        Err(FreezeCacheError::DuplicatePluginSlot { .. })
    ));

    let mut bad_boundary = build_kick_track();
    bad_boundary.freeze_up_to_slot = Some(9);
    assert!(matches!(
        bad_boundary.validate(),
        Err(FreezeCacheError::InvalidFreezeBoundary { .. })
    ));

    let mut sm = match TrackFreezeStateMachine::new("track_kick", 2) {
        Ok(m) => m,
        Err(_) => return,
    };
    let bad_unfreeze = sm.begin_unfreeze();
    assert!(matches!(
        bad_unfreeze,
        Err(FreezeCacheError::InvalidStateTransition { .. })
    ));
    if let Err(e) = bad_unfreeze {
        assert!(e.to_string().contains("状态转换非法"));
    }

    assert!(sm.begin_freeze().is_ok());
    let out_of_range = sm.complete_segment(CachedSegmentEntry {
        segment_index: 5,
        span: span(0, 100),
        fingerprint: DependencyFingerprint { hi: 1, lo: 2 },
        rendered_generation: 1,
    });
    assert!(matches!(
        out_of_range,
        Err(FreezeCacheError::SegmentOutOfRange { .. })
    ));

    assert!(
        sm.complete_segment(CachedSegmentEntry {
            segment_index: 0,
            span: span(0, 100),
            fingerprint: DependencyFingerprint { hi: 1, lo: 2 },
            rendered_generation: 1,
        })
        .is_ok()
    );
    let not_pending = sm.complete_segment(CachedSegmentEntry {
        segment_index: 0,
        span: span(0, 100),
        fingerprint: DependencyFingerprint { hi: 1, lo: 2 },
        rendered_generation: 1,
    });
    assert!(matches!(
        not_pending,
        Err(FreezeCacheError::SegmentNotPending { .. })
    ));
    if let Err(e) = not_pending {
        assert!(e.to_string().contains("不在当前待渲染队列中"));
    }

    let empty_err = FreezeCacheError::EmptyRerenderSet {
        track_id: "track_kick".to_string(),
    };
    assert!(empty_err.to_string().contains("没有待重算的失效切片"));
}
