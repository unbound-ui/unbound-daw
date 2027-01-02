use super::*;

fn build_standard_spec() -> Result<ArrangerTrackSpec, ArrangerError> {
    let mut spec = ArrangerTrackSpec::new();
    spec.register_region(SectionRegion {
        id: String::from("sec-intro"),
        name: String::from("前奏段落"),
        kind: SectionKind::Intro,
        start_tick: 0,
        end_tick: 960,
        tempo_bpm_millis: 120_000,
    })?;
    spec.register_region(SectionRegion {
        id: String::from("sec-verse"),
        name: String::from("主歌段落"),
        kind: SectionKind::Verse,
        start_tick: 960,
        end_tick: 2880,
        tempo_bpm_millis: 120_000,
    })?;
    spec.register_region(SectionRegion {
        id: String::from("sec-chorus"),
        name: String::from("副歌段落"),
        kind: SectionKind::Chorus,
        start_tick: 2880,
        end_tick: 4800,
        tempo_bpm_millis: 124_000,
    })?;
    spec.register_region(SectionRegion {
        id: String::from("sec-bridge"),
        name: String::from("桥段段落"),
        kind: SectionKind::Bridge,
        start_tick: 4800,
        end_tick: 5760,
        tempo_bpm_millis: 118_000,
    })?;
    spec.register_region(SectionRegion {
        id: String::from("sec-outro"),
        name: String::from("尾奏段落"),
        kind: SectionKind::Outro,
        start_tick: 5760,
        end_tick: 6720,
        tempo_bpm_millis: 116_000,
    })?;
    Ok(spec)
}

#[test]
fn test_region_overlap_and_invalid_bounds_rejected() -> Result<(), String> {
    let mut spec = build_standard_spec().map_err(|e| format!("初始化标准段落失败：{}", e))?;
    assert_eq!(
        spec.ordered_regions().len(),
        5,
        "相邻无缝注册的 5 个标准段落应全部成功入表"
    );
    assert_eq!(SectionKind::Intro.label_zh(), "前奏", "前奏标签应匹配");
    assert_eq!(SectionKind::Verse.label_zh(), "主歌", "主歌标签应匹配");
    assert_eq!(SectionKind::Chorus.label_zh(), "副歌", "副歌标签应匹配");
    assert_eq!(SectionKind::Bridge.label_zh(), "桥段", "桥段标签应匹配");
    assert_eq!(SectionKind::Outro.label_zh(), "尾奏", "尾奏标签应匹配");

    let overlap_err = spec.register_region(SectionRegion {
        id: String::from("sec-overlap"),
        name: String::from("冲突段落"),
        kind: SectionKind::Verse,
        start_tick: 2400,
        end_tick: 3200,
        tempo_bpm_millis: 120_000,
    });
    match overlap_err {
        Err(ArrangerError::OverlappingRegion {
            new_region_id,
            existing_region_id,
            overlap_start_tick,
            overlap_end_tick,
        }) => {
            assert_eq!(new_region_id, "sec-overlap", "冲突新段落标识不匹配");
            assert!(
                existing_region_id == "sec-verse" || existing_region_id == "sec-chorus",
                "冲突既有段落应为主歌或副歌"
            );
            assert!(
                overlap_start_tick < overlap_end_tick,
                "重叠区间起止刻度必须有效"
            );
        }
        other => {
            return Err(format!("预期拦截段落重叠错误，实际返回：{:?}", other));
        }
    }

    let invalid_range = spec.register_region(SectionRegion {
        id: String::from("sec-zero"),
        name: String::from("零长段落"),
        kind: SectionKind::Outro,
        start_tick: 7000,
        end_tick: 7000,
        tempo_bpm_millis: 120_000,
    });
    assert!(
        matches!(invalid_range, Err(ArrangerError::InvalidRegionRange { .. })),
        "零长度段落区间应被拒绝"
    );

    let duplicate_err = spec.register_region(SectionRegion {
        id: String::from("sec-intro"),
        name: String::from("重复前奏"),
        kind: SectionKind::Intro,
        start_tick: 7000,
        end_tick: 7960,
        tempo_bpm_millis: 120_000,
    });
    assert!(
        matches!(duplicate_err, Err(ArrangerError::DuplicateRegionId { .. })),
        "重复段落标识应被拒绝"
    );
    Ok(())
}

#[test]
fn test_non_destructive_reorder_and_bidirectional_mapping() -> Result<(), String> {
    let mut spec = build_standard_spec().map_err(|e| format!("初始化标准段落失败：{}", e))?;
    spec.register_chain(ArrangerChain {
        chain_id: String::from("chain-hook-first"),
        title: String::from("副歌前置电台版"),
        steps: vec![
            ArrangerStep {
                step_id: String::from("step-1"),
                region_id: String::from("sec-intro"),
                repeat_count: 1,
                skipped: false,
                crossfade_out_ticks: 0,
                crossfade_curve: CrossfadeCurve::Linear,
            },
            ArrangerStep {
                step_id: String::from("step-2"),
                region_id: String::from("sec-chorus"),
                repeat_count: 1,
                skipped: false,
                crossfade_out_ticks: 0,
                crossfade_curve: CrossfadeCurve::EqualPower,
            },
            ArrangerStep {
                step_id: String::from("step-3"),
                region_id: String::from("sec-verse"),
                repeat_count: 1,
                skipped: false,
                crossfade_out_ticks: 0,
                crossfade_curve: CrossfadeCurve::SCurve,
            },
            ArrangerStep {
                step_id: String::from("step-4"),
                region_id: String::from("sec-outro"),
                repeat_count: 1,
                skipped: false,
                crossfade_out_ticks: 0,
                crossfade_curve: CrossfadeCurve::Linear,
            },
        ],
    })
    .map_err(|e| format!("注册编排播放链失败：{}", e))?;

    let playlist = spec
        .compile_active_chain()
        .map_err(|e| format!("编译当前激活编排链失败：{}", e))?;
    assert_eq!(
        playlist.chain_id, "chain-hook-first",
        "激活播放链标识不匹配"
    );
    assert_eq!(playlist.title, "副歌前置电台版", "播放链标题不匹配");
    assert_eq!(
        playlist.total_virtual_ticks, 5760,
        "重排后总虚拟时长应为 960 + 1920 + 1920 + 960 = 5760"
    );
    assert_eq!(playlist.segments.len(), 4, "重排后应包含 4 个播放片段");
    assert_eq!(
        playlist.segments[1].section_kind,
        SectionKind::Chorus,
        "第 2 个播放片段应为前置的副歌"
    );

    let mapped = playlist
        .map_virtual_to_source(1060)
        .map_err(|e| format!("虚拟坐标正向映射失败：{}", e))?;
    assert_eq!(mapped.virtual_tick, 1060, "映射返回的虚拟坐标应一致");
    assert_eq!(
        mapped.primary.region_id, "sec-chorus",
        "虚拟坐标 1060 应落入前置副歌段落"
    );
    assert_eq!(
        mapped.primary.source_tick, 2980,
        "虚拟坐标 1060 对应原始时间轴坐标应为 2880 + 100 = 2980"
    );
    assert_eq!(
        mapped.primary.local_offset_ticks, 100,
        "段落内局部偏移应为 100 刻度"
    );
    assert!(
        mapped.crossfade_partner.is_none(),
        "零淡变场景不应存在交叉淡变伙伴"
    );

    let reverse = playlist.map_source_to_virtual(2980);
    assert_eq!(reverse.len(), 1, "原始坐标 2980 应精确映射为 1 个虚拟位置");
    assert_eq!(
        reverse[0].virtual_tick, 1060,
        "双向映射往返结果必须严格一致"
    );
    Ok(())
}

#[test]
fn test_repeat_expansion_and_skip_step_semantics() -> Result<(), String> {
    let mut spec = build_standard_spec().map_err(|e| format!("初始化标准段落失败：{}", e))?;
    spec.register_chain(ArrangerChain {
        chain_id: String::from("chain-repeat"),
        title: String::from("副歌三连重复版"),
        steps: vec![
            ArrangerStep {
                step_id: String::from("st-verse"),
                region_id: String::from("sec-verse"),
                repeat_count: 1,
                skipped: false,
                crossfade_out_ticks: 0,
                crossfade_curve: CrossfadeCurve::Linear,
            },
            ArrangerStep {
                step_id: String::from("st-bridge-skip"),
                region_id: String::from("sec-bridge"),
                repeat_count: 0,
                skipped: true,
                crossfade_out_ticks: 0,
                crossfade_curve: CrossfadeCurve::Linear,
            },
            ArrangerStep {
                step_id: String::from("st-chorus-x3"),
                region_id: String::from("sec-chorus"),
                repeat_count: 3,
                skipped: false,
                crossfade_out_ticks: 0,
                crossfade_curve: CrossfadeCurve::EqualPower,
            },
        ],
    })
    .map_err(|e| format!("注册重复编排链失败：{}", e))?;

    let playlist = spec
        .compile_chain("chain-repeat")
        .map_err(|e| format!("编译重复编排链失败：{}", e))?;
    assert_eq!(
        playlist.segments.len(),
        4,
        "主歌 1 遍加副歌 3 遍且跳过桥段，共应展开为 4 个片段"
    );
    assert_eq!(
        playlist.total_virtual_ticks, 7680,
        "总虚拟时长应为 1920 + 1920 * 3 = 7680"
    );
    assert_eq!(
        playlist.region_play_counts.get("sec-chorus").copied(),
        Some(3),
        "副歌播放次数统计应为 3"
    );
    assert_eq!(
        playlist.region_play_counts.get("sec-bridge").copied(),
        None,
        "被跳过桥段不应计入播放次数"
    );

    let bridge_hits = playlist.map_source_to_virtual(5000);
    assert!(
        bridge_hits.is_empty(),
        "被跳过段落中的原始坐标在虚拟播放列表中不应有落点"
    );

    let chorus_hits = playlist.map_source_to_virtual(3000);
    assert_eq!(
        chorus_hits.len(),
        3,
        "重复 3 次的副歌原始坐标 3000 应返回 3 个虚拟播放时刻"
    );
    assert_eq!(
        chorus_hits[0].virtual_tick, 2040,
        "第 1 遍副歌落点应为 2040"
    );
    assert_eq!(
        chorus_hits[1].virtual_tick, 3960,
        "第 2 遍副歌落点应为 3960"
    );
    assert_eq!(
        chorus_hits[2].virtual_tick, 5880,
        "第 3 遍副歌落点应为 5880"
    );
    assert_eq!(
        chorus_hits[2].repetition_index, 3,
        "第 3 个落点重复序号应为 3"
    );
    Ok(())
}

#[test]
fn test_multiple_chains_and_crossfade_duration_accounting() -> Result<(), String> {
    let mut spec = build_standard_spec().map_err(|e| format!("初始化标准段落失败：{}", e))?;
    spec.register_chain(ArrangerChain {
        chain_id: String::from("chain-dry"),
        title: String::from("硬切标准版"),
        steps: vec![
            ArrangerStep {
                step_id: String::from("d-1"),
                region_id: String::from("sec-intro"),
                repeat_count: 1,
                skipped: false,
                crossfade_out_ticks: 0,
                crossfade_curve: CrossfadeCurve::Linear,
            },
            ArrangerStep {
                step_id: String::from("d-2"),
                region_id: String::from("sec-outro"),
                repeat_count: 1,
                skipped: false,
                crossfade_out_ticks: 0,
                crossfade_curve: CrossfadeCurve::Linear,
            },
        ],
    })
    .map_err(|e| format!("注册硬切链失败：{}", e))?;

    spec.register_chain(ArrangerChain {
        chain_id: String::from("chain-xfade"),
        title: String::from("平滑淡变衔接版"),
        steps: vec![
            ArrangerStep {
                step_id: String::from("x-1"),
                region_id: String::from("sec-intro"),
                repeat_count: 1,
                skipped: false,
                crossfade_out_ticks: 160,
                crossfade_curve: CrossfadeCurve::EqualPower,
            },
            ArrangerStep {
                step_id: String::from("x-2"),
                region_id: String::from("sec-outro"),
                repeat_count: 1,
                skipped: false,
                crossfade_out_ticks: 120,
                crossfade_curve: CrossfadeCurve::SCurve,
            },
        ],
    })
    .map_err(|e| format!("注册平滑淡变链失败：{}", e))?;

    assert_eq!(
        spec.active_chain_id(),
        Some("chain-dry"),
        "首个注册的播放链应自动成为默认激活链"
    );
    spec.set_active_chain("chain-xfade")
        .map_err(|e| format!("切换激活播放链失败：{}", e))?;
    assert_eq!(
        spec.active_chain_id(),
        Some("chain-xfade"),
        "切换后当前激活链应更新为 chain-xfade"
    );

    let dry = spec
        .compile_chain("chain-dry")
        .map_err(|e| format!("编译硬切链失败：{}", e))?;
    let xfade = spec
        .compile_active_chain()
        .map_err(|e| format!("编译平滑淡变链失败：{}", e))?;

    assert_eq!(dry.total_virtual_ticks, 1920, "硬切版总时长应为 1920");
    assert_eq!(
        xfade.total_virtual_ticks, 1760,
        "160 刻度淡变重叠后总时长应为 960 + 960 - 160 = 1760"
    );
    assert_eq!(
        xfade.total_crossfade_overlap_ticks, 160,
        "末尾段落后无后续衔接，总重叠淡变时长应为 160"
    );
    assert_eq!(
        xfade.segments[1].crossfade_out_ticks, 0,
        "末尾段落有效淡出重叠时长应归零"
    );
    assert_eq!(
        xfade.segments[1].duration_ticks(),
        960,
        "第二段自身长度仍应保持 960 刻度"
    );

    let mid_xfade = xfade
        .map_virtual_to_source(880)
        .map_err(|e| format!("淡变重叠区映射失败：{}", e))?;
    assert_eq!(
        mid_xfade.primary.region_id, "sec-intro",
        "淡变重叠区主出段应为前奏"
    );
    let Some(partner) = mid_xfade.crossfade_partner else {
        return Err(String::from("淡变重叠区中点 880 必须返回交叉淡变入段伙伴"));
    };
    assert_eq!(partner.region_id, "sec-outro", "淡变入段应为尾奏");
    assert_eq!(
        partner.source_tick, 5840,
        "淡变中点对应尾奏原始刻度应为 5760 + 80 = 5840"
    );
    assert_eq!(
        partner.outgoing_weight_permille, 500,
        "淡变中点出段权重应为千分之 500"
    );
    assert_eq!(
        partner.incoming_weight_permille, 500,
        "淡变中点入段权重应为千分之 500"
    );
    assert_eq!(
        partner.curve.label_zh(),
        "等功率淡变",
        "淡变曲线中文标签应一致"
    );
    Ok(())
}

#[test]
fn test_crossfade_exceeding_segment_limit_rejected() -> Result<(), String> {
    let mut spec = build_standard_spec().map_err(|e| format!("初始化标准段落失败：{}", e))?;
    spec.register_chain(ArrangerChain {
        chain_id: String::from("chain-bad-xfade"),
        title: String::from("过长淡变异常链"),
        steps: vec![
            ArrangerStep {
                step_id: String::from("b-1"),
                region_id: String::from("sec-intro"),
                repeat_count: 1,
                skipped: false,
                crossfade_out_ticks: 600,
                crossfade_curve: CrossfadeCurve::SCurve,
            },
            ArrangerStep {
                step_id: String::from("b-2"),
                region_id: String::from("sec-outro"),
                repeat_count: 1,
                skipped: false,
                crossfade_out_ticks: 0,
                crossfade_curve: CrossfadeCurve::Linear,
            },
        ],
    })
    .map_err(|e| format!("注册过长淡变测试链失败：{}", e))?;

    let err = spec.compile_chain("chain-bad-xfade");
    match err {
        Err(ArrangerError::CrossfadeExceedsLimit {
            requested_ticks,
            max_allowed_ticks,
            ..
        }) => {
            assert_eq!(requested_ticks, 600, "报错应准确回显请求的淡变时长 600");
            assert_eq!(
                max_allowed_ticks, 480,
                "960 刻度段落允许的最大淡变上限应为 480"
            );
        }
        other => {
            return Err(format!("预期拦截淡变超限错误，实际返回：{:?}", other));
        }
    }
    Ok(())
}

#[test]
fn test_flatten_plan_clip_slicing_and_total_duration() -> Result<(), String> {
    let mut spec = build_standard_spec().map_err(|e| format!("初始化标准段落失败：{}", e))?;
    spec.register_chain(ArrangerChain {
        chain_id: String::from("chain-flatten"),
        title: String::from("扁平化导出链"),
        steps: vec![
            ArrangerStep {
                step_id: String::from("f-1"),
                region_id: String::from("sec-chorus"),
                repeat_count: 2,
                skipped: false,
                crossfade_out_ticks: 100,
                crossfade_curve: CrossfadeCurve::EqualPower,
            },
            ArrangerStep {
                step_id: String::from("f-2"),
                region_id: String::from("sec-intro"),
                repeat_count: 1,
                skipped: false,
                crossfade_out_ticks: 0,
                crossfade_curve: CrossfadeCurve::Linear,
            },
        ],
    })
    .map_err(|e| format!("注册扁平化测试链失败：{}", e))?;

    let playlist = spec
        .compile_chain("chain-flatten")
        .map_err(|e| format!("编译扁平化测试链失败：{}", e))?;
    let clips = vec![
        SourceClip {
            clip_id: String::from("clip-drum"),
            track_id: String::from("trk-drum"),
            start_tick: 0,
            end_tick: 4000,
        },
        SourceClip {
            clip_id: String::from("clip-vocal"),
            track_id: String::from("trk-vocal"),
            start_tick: 3000,
            end_tick: 5200,
        },
    ];

    let plan = playlist
        .build_flatten_plan(&clips)
        .map_err(|e| format!("生成扁平化切分计划失败：{}", e))?;

    assert_eq!(plan.segment_count, 3, "扁平化计划应对应 3 个展开段落");
    assert_eq!(
        plan.total_virtual_ticks, 4600,
        "总时长应为 1920 + 1920 + 960 - 100 - 100 = 4600"
    );
    assert_eq!(
        plan.total_slice_count, 5,
        "鼓轨命中全部 3 段、人声轨命中 2 遍副歌，共应切出 5 个目标片段"
    );
    assert_eq!(
        plan.region_play_counts.get("sec-chorus").copied(),
        Some(2),
        "扁平化统计中副歌应播放 2 遍"
    );

    let first_drum = &plan.slices[0];
    assert_eq!(first_drum.source_clip_id, "clip-drum", "首个切片应来自鼓轨");
    assert_eq!(
        first_drum.source_trim_start_tick, 2880,
        "鼓轨在第 1 遍副歌中的裁剪起点应为 2880"
    );
    assert_eq!(
        first_drum.source_trim_end_tick, 4000,
        "鼓轨在第 1 遍副歌中的裁剪终点应为 4000"
    );
    assert_eq!(
        first_drum.duration_ticks(),
        1120,
        "鼓轨首切片时长应为 1120 刻度"
    );
    assert_eq!(
        first_drum.fade_out_ticks, 0,
        "未触及段落尾部的切片不应误加段落淡出"
    );

    let first_vocal = &plan.slices[1];
    assert_eq!(
        first_vocal.source_clip_id, "clip-vocal",
        "第二个切片应来自人声轨"
    );
    assert_eq!(
        first_vocal.dest_start_tick, 120,
        "人声片段在目标虚拟轴起点应为 3000 - 2880 = 120"
    );
    assert_eq!(
        first_vocal.fade_out_ticks, 100,
        "触及副歌尾部的切片应继承 100 刻度淡出缓冲"
    );

    let intro_drum = &plan.slices[4];
    assert_eq!(
        intro_drum.fade_in_ticks, 100,
        "衔接在前奏起点的切片应继承 100 刻度淡入缓冲"
    );
    Ok(())
}

#[test]
fn test_automation_seam_audit_detects_jump_and_crossfade_mitigation() -> Result<(), String> {
    let mut spec = build_standard_spec().map_err(|e| format!("初始化标准段落失败：{}", e))?;
    spec.register_chain(ArrangerChain {
        chain_id: String::from("chain-audit"),
        title: String::from("自动化衔接审计链"),
        steps: vec![
            ArrangerStep {
                step_id: String::from("a-1"),
                region_id: String::from("sec-intro"),
                repeat_count: 1,
                skipped: false,
                crossfade_out_ticks: 0,
                crossfade_curve: CrossfadeCurve::Linear,
            },
            ArrangerStep {
                step_id: String::from("a-2"),
                region_id: String::from("sec-chorus"),
                repeat_count: 1,
                skipped: false,
                crossfade_out_ticks: 120,
                crossfade_curve: CrossfadeCurve::SCurve,
            },
            ArrangerStep {
                step_id: String::from("a-3"),
                region_id: String::from("sec-outro"),
                repeat_count: 1,
                skipped: false,
                crossfade_out_ticks: 0,
                crossfade_curve: CrossfadeCurve::Linear,
            },
        ],
    })
    .map_err(|e| format!("注册审计链失败：{}", e))?;

    let playlist = spec
        .compile_chain("chain-audit")
        .map_err(|e| format!("编译审计链失败：{}", e))?;

    let lanes = vec![
        AutomationLane {
            lane_id: String::from("lane-vol"),
            track_id: String::from("trk-master"),
            parameter_name: String::from("总线推子音量"),
            points: vec![
                AutomationPoint {
                    tick: 0,
                    value_bp: 5000,
                },
                AutomationPoint {
                    tick: 960,
                    value_bp: 5200,
                },
                AutomationPoint {
                    tick: 2880,
                    value_bp: 8500,
                },
                AutomationPoint {
                    tick: 4800,
                    value_bp: 8400,
                },
                AutomationPoint {
                    tick: 5760,
                    value_bp: 4200,
                },
            ],
        },
        AutomationLane {
            lane_id: String::from("lane-pan"),
            track_id: String::from("trk-master"),
            parameter_name: String::from("声像平衡"),
            points: vec![
                AutomationPoint {
                    tick: 0,
                    value_bp: 0,
                },
                AutomationPoint {
                    tick: 6720,
                    value_bp: 100,
                },
            ],
        },
    ];

    let report = playlist.audit_automation_seams(&lanes, 800);
    assert_eq!(
        report.checked_seam_count, 4,
        "2 处段落衔接乘以 2 条自动化轨道共应审计 4 项"
    );
    assert_eq!(
        report.critical_count, 1,
        "前奏到副歌音量无淡变跳变 3300bp 应判为严重告警"
    );
    assert_eq!(
        report.warning_count, 1,
        "副歌到尾奏音量跳变 4200bp 但含 120 刻度淡变应判为警告"
    );
    assert_eq!(
        report.passed_count, 2,
        "声像平衡两处衔接变化均在阈值内应全部通过"
    );
    assert!(
        report.issues[0].diagnostic_zh.contains("严重跳变"),
        "严重告警诊断文案必须包含中文原因说明"
    );
    assert!(
        report.issues[2].diagnostic_zh.contains("S形平滑淡变"),
        "警告诊断文案必须包含淡变曲线中文名称"
    );
    Ok(())
}

#[test]
fn test_empty_active_chain_and_out_of_bounds_virtual_query() -> Result<(), String> {
    let mut spec = build_standard_spec().map_err(|e| format!("初始化标准段落失败：{}", e))?;
    assert!(
        matches!(
            spec.compile_active_chain(),
            Err(ArrangerError::NoActiveChain)
        ),
        "未注册任何播放链时编译激活链应返回未激活错误"
    );

    let unknown_ref = spec.register_chain(ArrangerChain {
        chain_id: String::from("chain-bad-ref"),
        title: String::from("非法引用链"),
        steps: vec![ArrangerStep {
            step_id: String::from("u-1"),
            region_id: String::from("sec-missing"),
            repeat_count: 1,
            skipped: false,
            crossfade_out_ticks: 0,
            crossfade_curve: CrossfadeCurve::Linear,
        }],
    });
    assert!(
        matches!(
            unknown_ref,
            Err(ArrangerError::UnknownRegionReference { .. })
        ),
        "引用不存在段落的播放链应被拦截"
    );

    spec.register_chain(ArrangerChain {
        chain_id: String::from("chain-all-skipped"),
        title: String::from("全跳过空链"),
        steps: vec![ArrangerStep {
            step_id: String::from("s-1"),
            region_id: String::from("sec-intro"),
            repeat_count: 1,
            skipped: true,
            crossfade_out_ticks: 0,
            crossfade_curve: CrossfadeCurve::Linear,
        }],
    })
    .map_err(|e| format!("注册全跳过测试链失败：{}", e))?;

    assert!(
        matches!(
            spec.compile_chain("chain-all-skipped"),
            Err(ArrangerError::EmptyActivePlaylist { .. })
        ),
        "全跳过播放链编译时应返回空播放列表错误"
    );

    spec.register_chain(ArrangerChain {
        chain_id: String::from("chain-single"),
        title: String::from("单段试听链"),
        steps: vec![ArrangerStep {
            step_id: String::from("o-1"),
            region_id: String::from("sec-intro"),
            repeat_count: 1,
            skipped: false,
            crossfade_out_ticks: 0,
            crossfade_curve: CrossfadeCurve::Linear,
        }],
    })
    .map_err(|e| format!("注册单段测试链失败：{}", e))?;

    let playlist = spec
        .compile_chain("chain-single")
        .map_err(|e| format!("编译单段试听链失败：{}", e))?;
    let oob = playlist.map_virtual_to_source(960);
    match oob {
        Err(ArrangerError::VirtualTickOutOfBounds {
            virtual_tick,
            total_virtual_ticks,
        }) => {
            assert_eq!(virtual_tick, 960, "越界查询坐标应为 960");
            assert_eq!(total_virtual_ticks, 960, "总有效虚拟时长应为 960");
        }
        other => {
            return Err(format!("预期拦截虚拟坐标越界错误，实际返回：{:?}", other));
        }
    }
    Ok(())
}
