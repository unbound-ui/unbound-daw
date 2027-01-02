use std::collections::BTreeSet;

use super::{
    AudioExportFormat, BatchExportError, BatchStemExportSpec, RenderGraphNode, RenderNodeKind,
    StemExportRequest, StemTapMode, StorageQuotaPolicy, TailSilencePolicy,
    compile_batch_stem_export_plan, sanitize_filename_component,
};

fn node(
    node_id: &str,
    kind: RenderNodeKind,
    upstreams: &[&str],
    channel_count: u8,
    estimated_cost_units: u32,
) -> RenderGraphNode {
    let mut upstream_ids = BTreeSet::new();
    for up in upstreams {
        upstream_ids.insert((*up).to_string());
    }
    RenderGraphNode {
        node_id: node_id.to_string(),
        kind,
        upstream_ids,
        channel_count,
        estimated_cost_units,
    }
}

fn default_tail() -> TailSilencePolicy {
    TailSilencePolicy {
        threshold_dbfs: -72.0,
        hold_silence_ms: 500,
        max_tail_ms: 4_000,
        fade_out_ms: 150,
    }
}

fn generous_storage() -> StorageQuotaPolicy {
    StorageQuotaPolicy {
        available_bytes: 512 * 1024 * 1024,
        safety_reserve_bytes: 16 * 1024 * 1024,
        include_temp_cache_bytes: true,
    }
}

fn base_routing_graph() -> Vec<RenderGraphNode> {
    vec![
        node("trk_kick", RenderNodeKind::TrackSource, &[], 2, 20),
        node("trk_snare", RenderNodeKind::TrackSource, &[], 2, 25),
        node("trk_vocal", RenderNodeKind::TrackSource, &[], 2, 35),
        node("trk_unused", RenderNodeKind::TrackSource, &[], 2, 15),
        node(
            "fx_reverb",
            RenderNodeKind::SendReturnBus,
            &["trk_snare", "trk_vocal"],
            2,
            40,
        ),
        node(
            "bus_drums",
            RenderNodeKind::GroupBusMix,
            &["trk_kick", "trk_snare", "fx_reverb"],
            2,
            30,
        ),
        node(
            "bus_master",
            RenderNodeKind::MasterBusMix,
            &["bus_drums", "trk_vocal", "fx_reverb"],
            2,
            50,
        ),
    ]
}

#[test]
fn test_topological_waves_and_parallel_grouping() {
    let spec = BatchStemExportSpec {
        project_name: String::from("NightDrive"),
        sample_rate_hz: 48_000,
        timeline_duration_ms: 60_000,
        filename_template: String::from("{project}_{track}_{mode}_{format}"),
        max_filename_bytes: 120,
        max_parallel_workers: 2,
        default_tail_policy: default_tail(),
        target_storage: generous_storage(),
        routing_nodes: base_routing_graph(),
        stem_requests: vec![
            StemExportRequest {
                stem_id: String::from("stem_kick_dry"),
                source_node_id: String::from("trk_kick"),
                track_name: String::from("Kick"),
                bus_group: String::from("Drums"),
                tap_mode: StemTapMode::DryTrack,
                formats: vec![AudioExportFormat::WavPcm { bit_depth: 24 }],
                tail_policy_override: None,
            },
            StemExportRequest {
                stem_id: String::from("stem_drums_bus"),
                source_node_id: String::from("bus_drums"),
                track_name: String::from("DrumsBus"),
                bus_group: String::from("Drums"),
                tap_mode: StemTapMode::GroupBus,
                formats: vec![AudioExportFormat::Flac {
                    bit_depth: 24,
                    compression_level: 5,
                }],
                tail_policy_override: None,
            },
            StemExportRequest {
                stem_id: String::from("stem_master"),
                source_node_id: String::from("bus_master"),
                track_name: String::from("Master"),
                bus_group: String::from("Master"),
                tap_mode: StemTapMode::MasterMix,
                formats: vec![
                    AudioExportFormat::WavFloat32,
                    AudioExportFormat::Mp3Cbr { bitrate_kbps: 320 },
                ],
                tail_policy_override: None,
            },
        ],
    };

    match compile_batch_stem_export_plan(&spec) {
        Ok(plan) => {
            assert_eq!(plan.waves.len(), 5, "拓扑波次数量应为 5 层");
            assert_eq!(
                plan.waves[0].node_ids,
                vec!["trk_kick", "trk_snare", "trk_vocal"],
                "第 0 波次应仅包含可达源轨节点"
            );
            assert_eq!(
                plan.waves[0].worker_batches.len(),
                2,
                "并发上限为 2 时，3 个源轨应切分为 2 个并发批槽"
            );
            assert_eq!(
                plan.waves[0].total_cost_units, 80,
                "第 0 波次累计计算代价应为 80"
            );
            assert_eq!(
                plan.waves[1].node_ids,
                vec!["fx_reverb", "sink::stem_kick_dry::wav24::0"],
                "第 1 波次应并行调度混响发送总线与干声编码落盘"
            );
            assert_eq!(
                plan.waves[2].node_ids,
                vec!["bus_drums"],
                "第 2 波次应调度鼓组编组总线"
            );
            assert_eq!(
                plan.waves[3].node_ids,
                vec!["bus_master", "sink::stem_drums_bus::flac24::0"],
                "第 3 波次应并行调度母带总轨与鼓组编码落盘"
            );
            assert_eq!(
                plan.waves[4].node_ids.len(),
                2,
                "第 4 波次应包含母带总轨的 2 个不同格式编码节点"
            );
        }
        Err(err) => {
            assert_eq!(err.to_string(), "", "期望拓扑波次规划成功，实际报错：{err}");
        }
    }
}

#[test]
fn test_common_upstream_deduplication_and_buffer_release() {
    let spec = BatchStemExportSpec {
        project_name: String::from("SynthWave"),
        sample_rate_hz: 44_100,
        timeline_duration_ms: 30_000,
        filename_template: String::from("{project}_{bus}_{track}_{format}_{sr}"),
        max_filename_bytes: 160,
        max_parallel_workers: 4,
        default_tail_policy: default_tail(),
        target_storage: generous_storage(),
        routing_nodes: base_routing_graph(),
        stem_requests: vec![
            StemExportRequest {
                stem_id: String::from("stem_drums"),
                source_node_id: String::from("bus_drums"),
                track_name: String::from("Drums"),
                bus_group: String::from("Rhythm"),
                tap_mode: StemTapMode::GroupBus,
                formats: vec![
                    AudioExportFormat::WavPcm { bit_depth: 16 },
                    AudioExportFormat::OggVorbis { bitrate_kbps: 192 },
                ],
                tail_policy_override: None,
            },
            StemExportRequest {
                stem_id: String::from("stem_master"),
                source_node_id: String::from("bus_master"),
                track_name: String::from("Master"),
                bus_group: String::from("Out"),
                tap_mode: StemTapMode::MasterMix,
                formats: vec![AudioExportFormat::WavPcm { bit_depth: 24 }],
                tail_policy_override: None,
            },
        ],
    };

    match compile_batch_stem_export_plan(&spec) {
        Ok(plan) => {
            assert_eq!(
                plan.reuse_summary.pruned_unused_nodes,
                vec!["trk_unused"],
                "未被任何导出请求引用的孤立源轨应被剪枝"
            );
            assert_eq!(
                plan.reuse_summary.unique_upstream_nodes, 6,
                "去重后唯一上游渲染节点应为 6 个"
            );
            assert!(
                plan.reuse_summary.deduplicated_renders_saved > 0,
                "公共上游复用应带来正数的渲染去重节省次数"
            );
            assert!(
                plan.reuse_summary
                    .shared_node_ids
                    .contains(&String::from("fx_reverb")),
                "共享混响总线应出现在复用节点列表中"
            );
            assert!(
                plan.reuse_summary
                    .shared_node_ids
                    .contains(&String::from("bus_drums")),
                "被多格式和母带共同依赖的鼓组总线应标记为复用"
            );
            assert!(
                plan.reuse_summary.peak_retained_buffers >= 3,
                "峰值驻留缓冲数应准确反映并行波次重叠"
            );
            match plan.scheduled_nodes.get("fx_reverb") {
                Some(reverb_node) => {
                    assert!(
                        reverb_node.reused_across_consumers,
                        "混响总线应标记为跨消费者复用"
                    );
                    assert_eq!(
                        reverb_node.ref_count, 2,
                        "混响总线应被鼓组与母带 2 个下游共同引用"
                    );
                    assert_eq!(
                        reverb_node.release_after_wave, 3,
                        "混响总线缓冲应保留至最后一个消费者波次（波次 3）后释放"
                    );
                }
                None => assert!(false, "调度表中缺少混响总线节点"),
            }
        }
        Err(err) => {
            assert_eq!(
                err.to_string(),
                "",
                "期望公共上游去重规划成功，实际报错：{err}"
            );
        }
    }
}

#[test]
fn test_filename_collision_disambiguation_case_insensitive() {
    let spec = BatchStemExportSpec {
        project_name: String::from("Album"),
        sample_rate_hz: 48_000,
        timeline_duration_ms: 10_000,
        filename_template: String::from("{track}_{mode}"),
        max_filename_bytes: 64,
        max_parallel_workers: 4,
        default_tail_policy: default_tail(),
        target_storage: generous_storage(),
        routing_nodes: vec![
            node("t1", RenderNodeKind::TrackSource, &[], 2, 10),
            node("t2", RenderNodeKind::TrackSource, &[], 2, 10),
            node("t3", RenderNodeKind::TrackSource, &[], 2, 10),
        ],
        stem_requests: vec![
            StemExportRequest {
                stem_id: String::from("s1"),
                source_node_id: String::from("t1"),
                track_name: String::from("LeadVocal"),
                bus_group: String::from("Vox"),
                tap_mode: StemTapMode::WetWithSends,
                formats: vec![AudioExportFormat::WavPcm { bit_depth: 24 }],
                tail_policy_override: None,
            },
            StemExportRequest {
                stem_id: String::from("s2"),
                source_node_id: String::from("t2"),
                track_name: String::from("leadvocal"),
                bus_group: String::from("Vox"),
                tap_mode: StemTapMode::WetWithSends,
                formats: vec![AudioExportFormat::WavPcm { bit_depth: 24 }],
                tail_policy_override: None,
            },
            StemExportRequest {
                stem_id: String::from("s3"),
                source_node_id: String::from("t3"),
                track_name: String::from("LEADVOCAL"),
                bus_group: String::from("Vox"),
                tap_mode: StemTapMode::WetWithSends,
                formats: vec![AudioExportFormat::WavPcm { bit_depth: 24 }],
                tail_policy_override: None,
            },
        ],
    };

    match compile_batch_stem_export_plan(&spec) {
        Ok(plan) => {
            assert_eq!(plan.output_files.len(), 3, "应生成 3 个分轨输出文件");
            assert_eq!(
                plan.output_files[0].sanitized_filename, "LeadVocal_wet.wav",
                "首个文件应保留原始展开名"
            );
            assert_eq!(
                plan.output_files[0].disambiguated_index, None,
                "首个未冲突文件不应分配消歧序号"
            );
            assert_eq!(
                plan.output_files[1].sanitized_filename, "leadvocal_wet_002.wav",
                "第二个大小写碰撞文件应确定性追加 _002 后缀"
            );
            assert_eq!(
                plan.output_files[1].disambiguated_index,
                Some(2),
                "第二个文件消歧序号应为 2"
            );
            assert_eq!(
                plan.output_files[2].sanitized_filename, "LEADVOCAL_wet_003.wav",
                "第三个碰撞文件应确定性追加 _003 后缀"
            );
            assert_eq!(
                plan.filename_collisions.len(),
                2,
                "应记录 2 条文件名冲突消歧诊断"
            );
            assert_eq!(
                plan.filename_collisions[0].assigned_suffix_index, 2,
                "首条冲突记录应指明分配序号 2"
            );
        }
        Err(err) => {
            assert_eq!(
                err.to_string(),
                "",
                "期望文件名冲突消歧成功，实际报错：{err}"
            );
        }
    }
}

#[test]
fn test_illegal_path_chars_reserved_names_and_utf8_truncation() {
    assert_eq!(
        sanitize_filename_component("  Vocals:Main/Lead*?<>|\"..  "),
        "Vocals_Main_Lead",
        "非法路径字符与首尾点号空白应被安全清洗"
    );
    assert_eq!(
        sanitize_filename_component("CON"),
        "stem_CON",
        "Windows 保留设备名 CON 必须自动加前缀规避"
    );
    assert_eq!(
        sanitize_filename_component("aux."),
        "stem_aux",
        "带尾随点号的保留设备名 aux. 清洗后仍须规避"
    );
    assert_eq!(
        sanitize_filename_component(":?*<>|..."),
        "unnamed_stem",
        "全部由非法字符组成的名称应回退为默认安全名"
    );

    let spec = BatchStemExportSpec {
        project_name: String::from("星辰大海交响曲"),
        sample_rate_hz: 48_000,
        timeline_duration_ms: 5_000,
        filename_template: String::from("{project}_{track}_{index}"),
        max_filename_bytes: 28,
        max_parallel_workers: 2,
        default_tail_policy: default_tail(),
        target_storage: generous_storage(),
        routing_nodes: vec![node("t1", RenderNodeKind::TrackSource, &[], 2, 10)],
        stem_requests: vec![StemExportRequest {
            stem_id: String::from("s_cn"),
            source_node_id: String::from("t1"),
            track_name: String::from("第一小提琴声部:主奏/湿声"),
            bus_group: String::from("弦乐"),
            tap_mode: StemTapMode::DryTrack,
            formats: vec![AudioExportFormat::Flac {
                bit_depth: 16,
                compression_level: 2,
            }],
            tail_policy_override: None,
        }],
    };

    match compile_batch_stem_export_plan(&spec) {
        Ok(plan) => {
            let name = &plan.output_files[0].sanitized_filename;
            assert!(
                name.len() <= 28,
                "截断后的文件名总字节数不得超过 28，实际为 {}",
                name.len()
            );
            assert!(
                name.ends_with(".flac"),
                "截断后必须完整保留 .flac 扩展名，实际为 {name}"
            );
            assert!(
                !name.contains(':') && !name.contains('/'),
                "最终文件名不得残留非法路径字符：{name}"
            );
        }
        Err(err) => {
            assert_eq!(
                err.to_string(),
                "",
                "期望中文截断与清洗规划成功，实际报错：{err}"
            );
        }
    }
}

#[test]
fn test_insufficient_disk_space_rejected() {
    let spec = BatchStemExportSpec {
        project_name: String::from("LargeSession"),
        sample_rate_hz: 96_000,
        timeline_duration_ms: 180_000,
        filename_template: String::from("{project}_{track}"),
        max_filename_bytes: 120,
        max_parallel_workers: 2,
        default_tail_policy: default_tail(),
        target_storage: StorageQuotaPolicy {
            available_bytes: 50 * 1024 * 1024,
            safety_reserve_bytes: 10 * 1024 * 1024,
            include_temp_cache_bytes: true,
        },
        routing_nodes: vec![node("bus_master", RenderNodeKind::MasterBusMix, &[], 2, 50)],
        stem_requests: vec![StemExportRequest {
            stem_id: String::from("master_96k"),
            source_node_id: String::from("bus_master"),
            track_name: String::from("Master"),
            bus_group: String::from("Master"),
            tap_mode: StemTapMode::MasterMix,
            formats: vec![AudioExportFormat::WavFloat32],
            tail_policy_override: None,
        }],
    };

    match compile_batch_stem_export_plan(&spec) {
        Ok(_) => assert!(false, "磁盘可用空间不足时必须拦截导出计划"),
        Err(err) => {
            let msg = err.to_string();
            assert!(
                matches!(
                    err,
                    BatchExportError::InsufficientDiskSpace {
                        required_bytes,
                        available_bytes: 52_428_800,
                        shortfall_bytes
                    } if required_bytes > 52_428_800 && shortfall_bytes == required_bytes - 52_428_800
                ),
                "应返回精确的磁盘空间不足错误与缺口字节，实际：{msg}"
            );
            assert!(
                msg.contains("目标磁盘空间不足"),
                "错误诊断文案必须为简体中文：{msg}"
            );
        }
    }
}

#[test]
fn test_cyclic_dependency_rejected() {
    let spec = BatchStemExportSpec {
        project_name: String::from("LoopProject"),
        sample_rate_hz: 48_000,
        timeline_duration_ms: 10_000,
        filename_template: String::from("{project}_{track}"),
        max_filename_bytes: 120,
        max_parallel_workers: 2,
        default_tail_policy: default_tail(),
        target_storage: generous_storage(),
        routing_nodes: vec![
            node("bus_a", RenderNodeKind::GroupBusMix, &["bus_c"], 2, 20),
            node("bus_b", RenderNodeKind::GroupBusMix, &["bus_a"], 2, 20),
            node("bus_c", RenderNodeKind::SendReturnBus, &["bus_b"], 2, 20),
        ],
        stem_requests: vec![StemExportRequest {
            stem_id: String::from("stem_loop"),
            source_node_id: String::from("bus_a"),
            track_name: String::from("LoopBus"),
            bus_group: String::from("Loop"),
            tap_mode: StemTapMode::GroupBus,
            formats: vec![AudioExportFormat::WavPcm { bit_depth: 16 }],
            tail_policy_override: None,
        }],
    };

    match compile_batch_stem_export_plan(&spec) {
        Ok(_) => assert!(false, "存在循环依赖的渲染图必须被拒绝"),
        Err(BatchExportError::CyclicDependency { cycle_nodes }) => {
            assert_eq!(
                cycle_nodes,
                vec!["bus_a", "bus_b", "bus_c"],
                "环路节点列表应确定性包含全部成环节点"
            );
        }
        Err(other) => {
            assert_eq!(
                other.to_string(),
                "循环依赖",
                "期望返回循环依赖错误，实际：{other}"
            );
        }
    }
}

#[test]
fn test_tail_silence_policy_validation_and_dry_vs_wet_budget() {
    let invalid_tail_spec = BatchStemExportSpec {
        project_name: String::from("TailTest"),
        sample_rate_hz: 48_000,
        timeline_duration_ms: 20_000,
        filename_template: String::from("{track}"),
        max_filename_bytes: 80,
        max_parallel_workers: 2,
        default_tail_policy: TailSilencePolicy {
            threshold_dbfs: -60.0,
            hold_silence_ms: 500,
            max_tail_ms: 1_000,
            fade_out_ms: 1_500,
        },
        target_storage: generous_storage(),
        routing_nodes: vec![node("t1", RenderNodeKind::TrackSource, &[], 2, 10)],
        stem_requests: vec![StemExportRequest {
            stem_id: String::from("s1"),
            source_node_id: String::from("t1"),
            track_name: String::from("Pad"),
            bus_group: String::from("Synth"),
            tap_mode: StemTapMode::WetWithSends,
            formats: vec![AudioExportFormat::WavPcm { bit_depth: 24 }],
            tail_policy_override: None,
        }],
    };

    match compile_batch_stem_export_plan(&invalid_tail_spec) {
        Ok(_) => assert!(false, "淡出时长大于最大尾音上限时必须报错"),
        Err(err) => {
            assert!(
                matches!(err, BatchExportError::InvalidTailPolicy { .. }),
                "应返回尾音策略无效错误，实际：{err}"
            );
        }
    }

    let valid_spec = BatchStemExportSpec {
        project_name: String::from("TailBudget"),
        sample_rate_hz: 48_000,
        timeline_duration_ms: 20_000,
        filename_template: String::from("{track}_{mode}"),
        max_filename_bytes: 80,
        max_parallel_workers: 2,
        default_tail_policy: default_tail(),
        target_storage: StorageQuotaPolicy {
            available_bytes: 256 * 1024 * 1024,
            safety_reserve_bytes: 8 * 1024 * 1024,
            include_temp_cache_bytes: false,
        },
        routing_nodes: vec![node("t1", RenderNodeKind::TrackSource, &[], 2, 10)],
        stem_requests: vec![
            StemExportRequest {
                stem_id: String::from("dry_s"),
                source_node_id: String::from("t1"),
                track_name: String::from("Guitar"),
                bus_group: String::from("Gtr"),
                tap_mode: StemTapMode::DryTrack,
                formats: vec![AudioExportFormat::WavPcm { bit_depth: 24 }],
                tail_policy_override: None,
            },
            StemExportRequest {
                stem_id: String::from("wet_s"),
                source_node_id: String::from("t1"),
                track_name: String::from("Guitar"),
                bus_group: String::from("Gtr"),
                tap_mode: StemTapMode::WetWithSends,
                formats: vec![AudioExportFormat::WavPcm { bit_depth: 24 }],
                tail_policy_override: Some(TailSilencePolicy {
                    threshold_dbfs: -80.0,
                    hold_silence_ms: 600,
                    max_tail_ms: 6_000,
                    fade_out_ms: 200,
                }),
            },
        ],
    };

    match compile_batch_stem_export_plan(&valid_spec) {
        Ok(plan) => {
            assert_eq!(
                plan.output_files[0].effective_tail_ms, 0,
                "未覆盖尾音策略的干声分轨默认不追加尾音延长"
            );
            assert_eq!(
                plan.output_files[0].effective_duration_ms, 20_000,
                "干声分轨有效渲染时长应等于时间线时长"
            );
            assert_eq!(
                plan.output_files[1].effective_tail_ms, 6_000,
                "湿声分轨应采用显式覆盖的 6000 ms 尾音上限"
            );
            assert_eq!(
                plan.output_files[1].effective_duration_ms, 26_000,
                "湿声分轨有效渲染时长应为时间线加尾音上限"
            );
            assert_eq!(
                plan.storage_report.temp_cache_peak_bytes, 0,
                "关闭临时缓冲计入时，临时缓冲峰值字节应为 0"
            );
            assert!(
                plan.storage_report.remaining_headroom_bytes > 0,
                "可用空间充足时剩余余量应大于 0"
            );
        }
        Err(err) => {
            assert_eq!(
                err.to_string(),
                "",
                "期望尾音预算对比规划成功，实际报错：{err}"
            );
        }
    }
}

#[test]
fn test_missing_upstream_and_empty_request_rejected() {
    let missing_up_spec = BatchStemExportSpec {
        project_name: String::from("Broken"),
        sample_rate_hz: 48_000,
        timeline_duration_ms: 10_000,
        filename_template: String::from("{track}"),
        max_filename_bytes: 80,
        max_parallel_workers: 2,
        default_tail_policy: default_tail(),
        target_storage: generous_storage(),
        routing_nodes: vec![node(
            "bus_a",
            RenderNodeKind::GroupBusMix,
            &["ghost_node"],
            2,
            10,
        )],
        stem_requests: vec![StemExportRequest {
            stem_id: String::from("s1"),
            source_node_id: String::from("bus_a"),
            track_name: String::from("BusA"),
            bus_group: String::from("A"),
            tap_mode: StemTapMode::GroupBus,
            formats: vec![AudioExportFormat::WavPcm { bit_depth: 24 }],
            tail_policy_override: None,
        }],
    };

    match compile_batch_stem_export_plan(&missing_up_spec) {
        Ok(_) => assert!(false, "引用不存在的上游节点时必须拒绝规划"),
        Err(BatchExportError::MissingUpstreamNode {
            node_id,
            missing_upstream,
        }) => {
            assert_eq!(node_id, "bus_a", "应指出引用方节点标识");
            assert_eq!(missing_upstream, "ghost_node", "应指出缺失的上游节点标识");
        }
        Err(other) => {
            assert_eq!(
                other.to_string(),
                "缺失上游节点",
                "期望缺失上游节点错误，实际：{other}"
            );
        }
    }

    let empty_req_spec = BatchStemExportSpec {
        project_name: String::from("Empty"),
        sample_rate_hz: 48_000,
        timeline_duration_ms: 10_000,
        filename_template: String::from("{track}"),
        max_filename_bytes: 80,
        max_parallel_workers: 2,
        default_tail_policy: default_tail(),
        target_storage: generous_storage(),
        routing_nodes: vec![],
        stem_requests: vec![],
    };

    match compile_batch_stem_export_plan(&empty_req_spec) {
        Ok(_) => assert!(false, "分轨导出请求为空时必须拒绝规划"),
        Err(err) => {
            assert!(
                matches!(err, BatchExportError::InvalidSpec { .. }),
                "空请求应返回规范无效错误，实际：{err}"
            );
        }
    }
}
