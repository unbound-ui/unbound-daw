use super::*;

fn sample_spec(node_id: &str) -> BufferAlignmentSpec {
    BufferAlignmentSpec {
        node_id: String::from(node_id),
        isa: SimdIsaProfile::Avx2,
        format: SampleStorageFormat::F32,
        layout: BufferLayoutKind::Planar,
        channels: 2,
        frames_per_block: 128,
        requested_alignment_bytes: 32,
        base_offset_bytes: 0,
        explicit_stride_bytes: None,
        tile_lanes: None,
    }
}

#[test]
fn test_isa_and_format_lanes() {
    assert_eq!(SimdIsaProfile::Scalar.lane_count_f32(), 1);
    assert_eq!(SimdIsaProfile::Sse2.lane_count_f32(), 4);
    assert_eq!(SimdIsaProfile::Avx2.lane_count_f32(), 8);
    assert_eq!(SimdIsaProfile::Avx512.lane_count_f32(), 16);
    assert_eq!(SimdIsaProfile::Neon.lane_count_f32(), 4);

    assert_eq!(
        SampleStorageFormat::F64.lanes_for_isa(SimdIsaProfile::Avx2),
        4
    );
    assert_eq!(
        SampleStorageFormat::I16.lanes_for_isa(SimdIsaProfile::Sse2),
        8
    );
    assert_eq!(
        SampleStorageFormat::F64.lanes_for_isa(SimdIsaProfile::Scalar),
        1
    );
}

#[test]
fn test_align_up_and_recommended_stride() {
    assert_eq!(align_up(0, 32), Some(0));
    assert_eq!(align_up(1, 32), Some(32));
    assert_eq!(align_up(64, 32), Some(64));
    assert_eq!(align_up(65, 32), Some(96));
    assert_eq!(align_up(10, 0), None);
    assert_eq!(align_up(10, 30), None);

    assert_eq!(recommended_stride_bytes(100, 32, None), Some(128));
    assert_eq!(recommended_stride_bytes(100, 32, Some(64)), Some(128));
    assert_eq!(recommended_stride_bytes(65, 16, Some(64)), Some(128));
    assert_eq!(recommended_stride_bytes(65, 16, Some(48)), None);
}

#[test]
fn test_evaluate_planar_avx2_compliant() {
    let policy = default_realtime_policy();
    let spec = sample_spec("主混音");
    let report = match evaluate_node_alignment(&spec, &policy) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };
    assert_eq!(report.effective_lanes, 8);
    assert_eq!(report.effective_alignment_bytes, 32);
    assert_eq!(report.vector_iterations, 16);
    assert_eq!(report.tail_scalar_elements, 0);
    assert_eq!(report.active_bytes, 1024);
    assert_eq!(report.row_stride_bytes, 512);
    assert_eq!(report.padded_total_bytes, 1024);
    assert_eq!(report.padding_bytes, 0);
    assert_eq!(report.padding_bps, 0);
    assert_eq!(report.risk_level, AlignmentRiskLevel::Compliant);
}

#[test]
fn test_evaluate_packed_tiles_with_tail_padding() {
    let mut policy = default_realtime_policy();
    policy.max_padding_bps = 4_000;
    let mut spec = sample_spec("总线打包");
    spec.layout = BufferLayoutKind::PackedTiles;
    spec.channels = 6;
    spec.frames_per_block = 64;
    spec.tile_lanes = Some(8);
    let report = match evaluate_node_alignment(&spec, &policy) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };
    assert_eq!(report.row_count, 1);
    assert_eq!(report.active_bytes, 6 * 64 * 4);
    assert_eq!(report.padded_total_bytes, 8 * 64 * 4);
    assert_eq!(report.padding_bytes, 2 * 64 * 4);
    assert_eq!(report.padding_bps, 2_500);
    assert_eq!(report.risk_level, AlignmentRiskLevel::TailPaddingHeavy);
}

#[test]
fn test_alignment_and_stride_rejections() {
    let policy = default_realtime_policy();

    let mut bad_align = sample_spec("对齐不足");
    bad_align.requested_alignment_bytes = 16;
    assert_eq!(
        evaluate_node_alignment(&bad_align, &policy),
        Err(SimdSpecError::AlignmentBelowIsa {
            node_id: String::from("对齐不足"),
            actual: 16,
            required: 32,
        })
    );

    let mut bad_offset = sample_spec("偏移未对齐");
    bad_offset.base_offset_bytes = 12;
    assert_eq!(
        evaluate_node_alignment(&bad_offset, &policy),
        Err(SimdSpecError::BaseOffsetMisaligned {
            node_id: String::from("偏移未对齐"),
            base_offset_bytes: 12,
            alignment_bytes: 32,
        })
    );

    let mut short_stride = sample_spec("步幅过小");
    short_stride.explicit_stride_bytes = Some(256);
    assert_eq!(
        evaluate_node_alignment(&short_stride, &policy),
        Err(SimdSpecError::StrideBelowRowBytes {
            node_id: String::from("步幅过小"),
            stride_bytes: 256,
            min_row_bytes: 512,
        })
    );

    let mut bad_stride = sample_spec("步幅未对齐");
    bad_stride.explicit_stride_bytes = Some(520);
    assert_eq!(
        evaluate_node_alignment(&bad_stride, &policy),
        Err(SimdSpecError::StrideMisaligned {
            node_id: String::from("步幅未对齐"),
            stride_bytes: 520,
            alignment_bytes: 32,
        })
    );
}

#[test]
fn test_audit_graph_and_duplicate_or_empty() {
    let policy = default_realtime_policy();
    assert_eq!(
        audit_graph_simd_budget(&[], &policy),
        Err(SimdSpecError::EmptyGraph)
    );

    let mut s1 = sample_spec("节点A");
    s1.isa = SimdIsaProfile::Sse2;
    s1.requested_alignment_bytes = 16;

    let mut s2 = sample_spec("节点B");
    s2.isa = SimdIsaProfile::Scalar;
    s2.requested_alignment_bytes = 4;

    let report = match audit_graph_simd_budget(&[s1.clone(), s2], &policy) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };
    assert_eq!(report.node_reports.len(), 2);
    assert_eq!(report.total_active_bytes, 2048);
    assert_eq!(report.total_padded_bytes, 2048);
    assert_eq!(report.total_padding_bytes, 0);
    assert_eq!(
        report.worst_risk_level,
        AlignmentRiskLevel::UnalignedFallback
    );
    assert_eq!(report.isa_counts.get(&SimdIsaProfile::Sse2), Some(&1));
    assert_eq!(report.isa_counts.get(&SimdIsaProfile::Scalar), Some(&1));

    assert_eq!(
        audit_graph_simd_budget(&[s1.clone(), s1], &policy),
        Err(SimdSpecError::DuplicateNodeId {
            node_id: String::from("节点A"),
        })
    );
}

#[test]
fn test_budget_and_tail_scalar_detection() {
    let mut policy = default_realtime_policy();
    policy.enforce_power_of_two_frames = false;
    policy.max_padding_bps = 5_000;

    let mut spec = sample_spec("尾部标量");
    spec.frames_per_block = 13;
    spec.channels = 1;
    let report = match audit_graph_simd_budget(&[spec], &policy) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };
    assert!(report.tail_nodes.contains("尾部标量"));
    let node = match report.node_reports.get("尾部标量") {
        Some(n) => n,
        None => {
            assert!(false, "缺少节点报告");
            return;
        }
    };
    assert_eq!(node.vector_iterations, 1);
    assert_eq!(node.tail_scalar_elements, 5);
    assert_eq!(node.row_stride_bytes, 64);

    let mut tight = default_realtime_policy();
    tight.max_node_bytes = 512;
    tight.max_total_bytes = 1024;
    let over = sample_spec("超预算");
    assert_eq!(
        evaluate_node_alignment(&over, &tight),
        Err(SimdSpecError::BudgetExceeded {
            scope: String::from("节点 超预算"),
            used_bytes: 1024,
            limit_bytes: 512,
        })
    );
}

#[test]
fn test_cache_line_stride_and_error_display_chinese() {
    let mut policy = default_realtime_policy();
    policy.require_cache_line_stride = true;
    policy.cache_line_bytes = 64;
    let mut spec = sample_spec("缓存行对齐");
    spec.frames_per_block = 8;
    spec.channels = 1;
    spec.requested_alignment_bytes = 32;
    spec.explicit_stride_bytes = Some(32);

    let err = evaluate_node_alignment(&spec, &policy);
    assert_eq!(
        err,
        Err(SimdSpecError::StrideMisaligned {
            node_id: String::from("缓存行对齐"),
            stride_bytes: 32,
            alignment_bytes: 64,
        })
    );
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("未按"));
        assert!(msg.contains("字节对齐"));
    }
}

#[test]
fn test_disallowed_isa_and_invalid_policy() {
    let policy = default_realtime_policy();
    let mut spec = sample_spec("禁用指令集");
    spec.isa = SimdIsaProfile::Avx512;
    spec.requested_alignment_bytes = 64;
    assert_eq!(
        evaluate_node_alignment(&spec, &policy),
        Err(SimdSpecError::DisallowedIsa {
            node_id: String::from("禁用指令集"),
            isa: SimdIsaProfile::Avx512,
        })
    );

    let mut bad_policy = default_realtime_policy();
    bad_policy.max_padding_bps = 10_001;
    assert_eq!(
        validate_policy(&bad_policy),
        Err(SimdSpecError::InvalidPaddingRatio {
            padding_bps: 10_001
        })
    );

    let mut bad_tile = sample_spec("分块错误");
    bad_tile.layout = BufferLayoutKind::PackedTiles;
    bad_tile.tile_lanes = Some(4);
    assert_eq!(
        evaluate_node_alignment(&bad_tile, &policy),
        Err(SimdSpecError::InvalidTileWidth {
            node_id: String::from("分块错误"),
            tile_lanes: 4,
            expected_lanes: 8,
        })
    );
}
