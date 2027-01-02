use super::{
    AsioChannelDirection, AsioChannelInfo, AsioChannelLayoutRegistry, AsioChannelLayoutTable,
    AsioChannelSpecError, AsioMaskAlignmentPolicy, AsioSampleType, ChannelActivationMask,
    StereoPairBinding, StereoPairingMode, StereoRole, align_up_usize, compute_mask_sync_diff,
    extract_driver_active_mask, validate_and_plan_asio_activation,
};

fn make_channel(
    index: u16,
    direction: AsioChannelDirection,
    name: &str,
    is_active: bool,
    channel_group: u16,
    sample_type: AsioSampleType,
) -> AsioChannelInfo {
    AsioChannelInfo {
        index,
        direction,
        name: name.to_string(),
        is_active,
        channel_group,
        sample_type,
        clock_domain_id: 0,
    }
}

fn sample_studio_table() -> AsioChannelLayoutTable {
    AsioChannelLayoutTable {
        driver_id: "asio-studio-8x8".to_string(),
        input_channels: vec![
            make_channel(
                0,
                AsioChannelDirection::Input,
                "Analog In 1",
                true,
                0,
                AsioSampleType::Int32Lsb,
            ),
            make_channel(
                1,
                AsioChannelDirection::Input,
                "Analog In 2",
                true,
                0,
                AsioSampleType::Int32Lsb,
            ),
            make_channel(
                2,
                AsioChannelDirection::Input,
                "ADAT In 1",
                false,
                1,
                AsioSampleType::Int32Lsb24,
            ),
            make_channel(
                3,
                AsioChannelDirection::Input,
                "ADAT In 2",
                false,
                1,
                AsioSampleType::Int32Lsb24,
            ),
        ],
        output_channels: vec![
            make_channel(
                0,
                AsioChannelDirection::Output,
                "Main Out L",
                true,
                0,
                AsioSampleType::Float32Lsb,
            ),
            make_channel(
                1,
                AsioChannelDirection::Output,
                "Main Out R",
                true,
                0,
                AsioSampleType::Float32Lsb,
            ),
            make_channel(
                2,
                AsioChannelDirection::Output,
                "Cue Out L",
                false,
                1,
                AsioSampleType::Float32Lsb,
            ),
            make_channel(
                3,
                AsioChannelDirection::Output,
                "Cue Out R",
                false,
                1,
                AsioSampleType::Float32Lsb,
            ),
        ],
        preferred_buffer_frames: 128,
    }
}

#[test]
fn test_sample_type_metadata_and_alignment() {
    assert_eq!(AsioSampleType::Int16Lsb.container_bytes(), 2);
    assert_eq!(AsioSampleType::Int16Lsb.valid_bits(), 16);
    assert!(AsioSampleType::Int16Lsb.is_little_endian());
    assert!(AsioSampleType::Int16Lsb.is_host_native_friendly());

    assert_eq!(AsioSampleType::Int24Lsb.container_bytes(), 3);
    assert_eq!(AsioSampleType::Int24Lsb.natural_alignment_bytes(), 1);
    assert!(AsioSampleType::Int24Lsb.is_packed_24bit());

    assert_eq!(AsioSampleType::Float64Msb.container_bytes(), 8);
    assert_eq!(AsioSampleType::Float64Msb.valid_bits(), 64);
    assert!(AsioSampleType::Float64Msb.is_float());
    assert!(!AsioSampleType::Float64Msb.is_little_endian());

    assert_eq!(AsioSampleType::DsdInt8Lsb1.container_bytes(), 1);
    assert!(AsioSampleType::DsdInt8Lsb1.is_dsd());

    assert_eq!(align_up_usize(384, 32), Ok(384));
    assert_eq!(align_up_usize(385, 32), Ok(416));
    assert_eq!(
        align_up_usize(64, 3),
        Err(AsioChannelSpecError::InvalidAlignmentBytes { alignment: 3 })
    );
}

#[test]
fn test_bitmask_operations_across_words() {
    let mask_res =
        ChannelActivationMask::from_indices(AsioChannelDirection::Input, &[0, 63, 64, 191, 255]);
    let Ok(mut mask) = mask_res else {
        assert!(false, "位掩码构建应成功");
        return;
    };
    assert_eq!(mask.active_count(), 5);
    assert_eq!(mask.highest_active_index(), Some(255));
    assert_eq!(mask.active_indices(), vec![0, 63, 64, 191, 255]);
    assert!(mask.is_set(64));
    assert!(!mask.is_set(65));

    assert_eq!(mask.clear(AsioChannelDirection::Input, 255), Ok(()));
    assert_eq!(mask.highest_active_index(), Some(191));
    assert_eq!(mask.first_out_of_range_bit(128), Some(191));

    let oob = mask.set(AsioChannelDirection::Output, 256);
    assert_eq!(
        oob,
        Err(AsioChannelSpecError::ChannelIndexOutOfBounds {
            direction: AsioChannelDirection::Output,
            index: 256,
            limit: 256,
        })
    );
}

#[test]
fn test_adjacent_stereo_pair_planning_and_alignment() {
    let table = sample_studio_table();
    let policy = AsioMaskAlignmentPolicy::default();

    let Ok(in_mask) = ChannelActivationMask::from_indices(AsioChannelDirection::Input, &[0, 1])
    else {
        assert!(false, "输入掩码构建应成功");
        return;
    };
    let Ok(out_mask) =
        ChannelActivationMask::from_indices(AsioChannelDirection::Output, &[0, 1, 2, 3])
    else {
        assert!(false, "输出掩码构建应成功");
        return;
    };

    let Ok(report) = validate_and_plan_asio_activation(&table, in_mask, out_mask, &policy) else {
        assert!(false, "合法激活计划应通过校验");
        return;
    };

    assert_eq!(report.active_slots.len(), 6);
    assert_eq!(report.paired_stereo_groups, 3);
    assert_eq!(report.total_buffer_pool_bytes, 6 * 128 * 4);
    assert!(report.input_sync_diff.is_synced());
    assert_eq!(report.output_sync_diff.to_activate, vec![2, 3]);
    assert!(report.output_sync_diff.to_deactivate.is_empty());
    assert_eq!(report.active_slots[0].stereo_role, StereoRole::Left);
    assert_eq!(report.active_slots[0].pair_partner, Some(1));
    assert_eq!(report.active_slots[1].stereo_role, StereoRole::Right);
    assert_eq!(report.active_slots[1].pair_partner, Some(0));
    assert_ne!(report.layout_fingerprint, 0);
}

#[test]
fn test_incomplete_stereo_pair_and_group_mismatch_rejected() {
    let mut table = sample_studio_table();
    let mut policy = AsioMaskAlignmentPolicy::default();
    policy.block_granularity = 1;

    let Ok(half_pair_in) = ChannelActivationMask::from_indices(AsioChannelDirection::Input, &[0])
    else {
        assert!(false, "掩码构建应成功");
        return;
    };
    let Ok(out_mask) = ChannelActivationMask::from_indices(AsioChannelDirection::Output, &[0, 1])
    else {
        assert!(false, "掩码构建应成功");
        return;
    };

    let err_incomplete = validate_and_plan_asio_activation(&table, half_pair_in, out_mask, &policy);
    assert_eq!(
        err_incomplete,
        Err(AsioChannelSpecError::StereoPairIncomplete {
            direction: AsioChannelDirection::Input,
            channel: 0,
            partner: 1,
        })
    );

    table.input_channels[1].channel_group = 9;
    let Ok(full_pair_in) =
        ChannelActivationMask::from_indices(AsioChannelDirection::Input, &[0, 1])
    else {
        assert!(false, "掩码构建应成功");
        return;
    };
    let err_group = validate_and_plan_asio_activation(&table, full_pair_in, out_mask, &policy);
    assert_eq!(
        err_group,
        Err(AsioChannelSpecError::StereoPairGroupMismatch {
            direction: AsioChannelDirection::Input,
            left: 0,
            right: 1,
            left_group: 0,
            right_group: 9,
        })
    );
}

#[test]
fn test_explicit_pairs_and_overlap_detection() {
    let table = sample_studio_table();
    let mut policy = AsioMaskAlignmentPolicy::default();
    policy.output_pairing = StereoPairingMode::ExplicitPairs;
    policy.explicit_output_pairs = vec![
        StereoPairBinding {
            left_channel: 0,
            right_channel: 1,
            label: "主监听立体声".to_string(),
        },
        StereoPairBinding {
            left_channel: 1,
            right_channel: 2,
            label: "冲突绑定".to_string(),
        },
    ];

    let Ok(in_mask) = ChannelActivationMask::from_indices(AsioChannelDirection::Input, &[0, 1])
    else {
        assert!(false, "掩码构建应成功");
        return;
    };
    let Ok(out_mask) = ChannelActivationMask::from_indices(AsioChannelDirection::Output, &[0, 1])
    else {
        assert!(false, "掩码构建应成功");
        return;
    };

    let err = validate_and_plan_asio_activation(&table, in_mask, out_mask, &policy);
    assert_eq!(
        err,
        Err(AsioChannelSpecError::OverlappingExplicitPair {
            direction: AsioChannelDirection::Output,
            channel: 1,
        })
    );
}

#[test]
fn test_contiguity_granularity_and_driver_sync_enforcement() {
    let table = sample_studio_table();
    let mut policy = AsioMaskAlignmentPolicy::default();
    policy.require_contiguous_from_zero = true;

    let Ok(in_mask) = ChannelActivationMask::from_indices(AsioChannelDirection::Input, &[2, 3])
    else {
        assert!(false, "掩码构建应成功");
        return;
    };
    let Ok(out_mask) = ChannelActivationMask::from_indices(AsioChannelDirection::Output, &[0, 1])
    else {
        assert!(false, "掩码构建应成功");
        return;
    };

    let err_contig = validate_and_plan_asio_activation(&table, in_mask, out_mask, &policy);
    assert_eq!(
        err_contig,
        Err(AsioChannelSpecError::NonContiguousActiveMask {
            direction: AsioChannelDirection::Input,
            missing_index: 0,
        })
    );

    policy.require_contiguous_from_zero = false;
    policy.require_driver_active_sync = true;
    let err_sync = validate_and_plan_asio_activation(&table, in_mask, out_mask, &policy);
    assert_eq!(
        err_sync,
        Err(AsioChannelSpecError::DriverActiveStateDrift {
            direction: AsioChannelDirection::Input,
            to_activate: 2,
            to_deactivate: 2,
        })
    );

    let Ok(drv_in) = extract_driver_active_mask(AsioChannelDirection::Input, &table.input_channels)
    else {
        assert!(false, "提取驱动掩码应成功");
        return;
    };
    let diff = compute_mask_sync_diff(in_mask, drv_in);
    assert_eq!(diff.to_activate, vec![2, 3]);
    assert_eq!(diff.to_deactivate, vec![0, 1]);
}

#[test]
fn test_mixed_dsd_pcm_and_packed_24bit_warnings() {
    let mut table = sample_studio_table();
    table.input_channels[0].sample_type = AsioSampleType::DsdInt8Lsb1;
    table.input_channels[1].sample_type = AsioSampleType::DsdInt8Lsb1;

    let policy = AsioMaskAlignmentPolicy::default();
    let Ok(in_mask) = ChannelActivationMask::from_indices(AsioChannelDirection::Input, &[0, 1])
    else {
        assert!(false, "掩码构建应成功");
        return;
    };
    let Ok(out_mask) = ChannelActivationMask::from_indices(AsioChannelDirection::Output, &[0, 1])
    else {
        assert!(false, "掩码构建应成功");
        return;
    };

    let err_mixed = validate_and_plan_asio_activation(&table, in_mask, out_mask, &policy);
    assert_eq!(err_mixed, Err(AsioChannelSpecError::MixedDsdAndPcmActive));

    let mut packed_table = sample_studio_table();
    packed_table.input_channels[0].sample_type = AsioSampleType::Int24Lsb;
    packed_table.input_channels[1].sample_type = AsioSampleType::Int24Lsb;
    packed_table.input_channels[1].clock_domain_id = 2;
    packed_table.preferred_buffer_frames = 127;

    let Ok(report) = validate_and_plan_asio_activation(&packed_table, in_mask, out_mask, &policy)
    else {
        assert!(false, "24位紧缩通道应生成告警并完成对齐规划");
        return;
    };
    assert_eq!(report.active_slots[0].buffer_bytes_unaligned, 381);
    assert_eq!(report.active_slots[0].buffer_bytes_aligned, 384);
    assert!(
        report
            .warnings_zh
            .iter()
            .any(|w| w.contains("24位紧缩小端整型"))
    );
    assert!(report.warnings_zh.iter().any(|w| w.contains("时钟域")));
}

#[test]
fn test_registry_audit_and_chinese_errors() {
    let mut registry = AsioChannelLayoutRegistry::new();
    let valid_table = sample_studio_table();
    assert_eq!(registry.register(valid_table.clone()), Ok(()));
    assert_eq!(
        registry.register(valid_table),
        Err(AsioChannelSpecError::RegistryDriverAlreadyExists {
            driver_id: "asio-studio-8x8".to_string(),
        })
    );

    let mut broken_table = sample_studio_table();
    broken_table.driver_id = "asio-broken-group".to_string();
    broken_table.input_channels[1].sample_type = AsioSampleType::Int16Lsb;
    assert_eq!(registry.register(broken_table), Ok(()));

    let policy = AsioMaskAlignmentPolicy::default();
    let audit = registry.audit_all_with_driver_masks(&policy);
    assert_eq!(audit.checked_drivers, 2);
    assert!(audit.valid_drivers.contains("asio-studio-8x8"));
    assert!(audit.failed_drivers.contains_key("asio-broken-group"));
    if let Some(reason) = audit.failed_drivers.get("asio-broken-group") {
        assert!(reason.contains("不一致的采样类型"));
    } else {
        assert!(false, "应包含失败驱动的中文错误原因");
    }

    assert_eq!(registry.driver_ids().len(), 2);
    assert!(registry.get("asio-studio-8x8").is_some());
    assert!(registry.remove("asio-broken-group").is_ok());
    assert_eq!(
        registry.remove("missing-driver"),
        Err(AsioChannelSpecError::RegistryDriverNotFound {
            driver_id: "missing-driver".to_string(),
        })
    );

    let empty_err = AsioChannelSpecError::EmptyActivationSelection.to_string();
    assert!(empty_err.contains("至少需激活一路通道"));
}
