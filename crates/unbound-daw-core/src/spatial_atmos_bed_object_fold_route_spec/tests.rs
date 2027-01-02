use super::{
    BedChannelRole, BedLayoutKind, BedObjectQuotaLedger, BinauralRenderMode, FoldDownMatrix,
    FoldDownTarget, FoldRouteEdge, FoldRouteError, LfeRoutingPolicy, ObjectAllocation,
    max_atmos_channels, max_bed_712_channels, max_objects_for_bed,
};
use std::collections::BTreeMap;

fn sample_object(object_id: u32, channel_index: usize) -> ObjectAllocation {
    ObjectAllocation {
        object_id,
        channel_index,
        group_id: 1,
        binaural_mode: BinauralRenderMode::Mid,
        x: 0.0,
        y: 0.5,
        z: 0.25,
        spread: 0.1,
        muted: false,
    }
}

#[test]
fn quota_limits_match_atmos_layouts() {
    assert_eq!(max_atmos_channels(), 128);
    assert_eq!(max_bed_712_channels(), 10);
    assert_eq!(max_objects_for_bed(BedLayoutKind::Atmos712), 118);
    assert_eq!(max_objects_for_bed(BedLayoutKind::Atmos714), 116);
    assert_eq!(max_objects_for_bed(BedLayoutKind::Atmos914), 114);
    assert_eq!(max_objects_for_bed(BedLayoutKind::Atmos916), 112);
    assert_eq!(max_objects_for_bed(BedLayoutKind::Surround51), 122);
    assert_eq!(max_objects_for_bed(BedLayoutKind::Stereo20), 126);
}

#[test]
fn ledger_fills_712_bed_and_118_objects_then_rejects_overflow() {
    let mut ledger = BedObjectQuotaLedger::new(BedLayoutKind::Atmos712);
    assert_eq!(ledger.bed_channel_count(), 10);
    assert_eq!(ledger.remaining_object_quota(), 118);

    for offset in 0..118u32 {
        let res = ledger.allocate_object(sample_object(offset + 1, 10 + offset as usize));
        assert!(res.is_ok());
    }

    assert_eq!(ledger.object_count(), 118);
    assert_eq!(ledger.total_used_channels(), 128);
    assert_eq!(ledger.remaining_object_quota(), 0);
    assert!((ledger.occupancy_ratio() - 1.0).abs() < 1e-12);
    assert!(ledger.validate_quota().is_ok());

    let overflow = ledger.allocate_object(sample_object(999, 127));
    assert_eq!(
        overflow,
        Err(FoldRouteError::ChannelQuotaExceeded {
            requested: 119,
            max_allowed: 118,
        })
    );

    let removed = ledger.remove_object(1);
    assert!(removed.is_some());
    assert_eq!(ledger.remaining_object_quota(), 1);
    assert!(ledger.allocate_object(sample_object(200, 10)).is_ok());
}

#[test]
fn ledger_rejects_collisions_duplicates_and_bad_coordinates() {
    let mut ledger = BedObjectQuotaLedger::new(BedLayoutKind::Atmos712);
    assert_eq!(
        ledger.allocate_object(sample_object(1, 3)),
        Err(FoldRouteError::BedObjectChannelCollision { channel_index: 3 })
    );

    assert!(ledger.allocate_object(sample_object(1, 10)).is_ok());
    assert_eq!(
        ledger.allocate_object(sample_object(1, 11)),
        Err(FoldRouteError::DuplicateObjectId { object_id: 1 })
    );
    assert_eq!(
        ledger.allocate_object(sample_object(2, 10)),
        Err(FoldRouteError::BedObjectChannelCollision { channel_index: 10 })
    );

    let bad_coord = ObjectAllocation {
        x: f64::NAN,
        ..sample_object(3, 12)
    };
    assert_eq!(
        ledger.allocate_object(bad_coord),
        Err(FoldRouteError::InvalidObjectCoordinate { object_id: 3 })
    );

    let out_of_range_z = ObjectAllocation {
        z: -0.1,
        ..sample_object(4, 13)
    };
    assert_eq!(
        ledger.allocate_object(out_of_range_z),
        Err(FoldRouteError::InvalidObjectCoordinate { object_id: 4 })
    );

    let bad_channel = sample_object(5, 128);
    assert_eq!(
        ledger.allocate_object(bad_channel),
        Err(FoldRouteError::InvalidObjectChannelIndex { channel_index: 128 })
    );
}

#[test]
fn active_group_counts_excludes_muted_objects() {
    let mut ledger = BedObjectQuotaLedger::new(BedLayoutKind::Atmos712);
    let mut obj_a = sample_object(1, 10);
    obj_a.group_id = 7;
    let mut obj_b = sample_object(2, 11);
    obj_b.group_id = 7;
    obj_b.muted = true;
    let mut obj_c = sample_object(3, 12);
    obj_c.group_id = 9;

    assert!(ledger.allocate_object(obj_a).is_ok());
    assert!(ledger.allocate_object(obj_b).is_ok());
    assert!(ledger.allocate_object(obj_c).is_ok());

    let counts = ledger.active_group_counts();
    assert_eq!(counts.get(&7), Some(&1));
    assert_eq!(counts.get(&9), Some(&1));
}

#[test]
fn standard_fold_matrices_cover_expected_routes() {
    let m_712_st = FoldDownMatrix::build_standard(
        BedLayoutKind::Atmos712,
        FoldDownTarget::Stereo20,
        LfeRoutingPolicy::MuteInDownmix,
    );
    assert!(m_712_st.is_ok());
    if let Ok(matrix) = m_712_st {
        assert_eq!(matrix.route_count(), 10);
        assert!(matrix.validate().is_ok());
    }

    let m_712_51 = FoldDownMatrix::build_standard(
        BedLayoutKind::Atmos712,
        FoldDownTarget::Surround51,
        LfeRoutingPolicy::PassThroughFiltered,
    );
    assert!(m_712_51.is_ok());

    let m_714_712 = FoldDownMatrix::build_standard(
        BedLayoutKind::Atmos714,
        FoldDownTarget::Atmos712,
        LfeRoutingPolicy::PassThroughFiltered,
    );
    assert!(m_714_712.is_ok());

    let m_916_712 = FoldDownMatrix::build_standard(
        BedLayoutKind::Atmos916,
        FoldDownTarget::Atmos712,
        LfeRoutingPolicy::PassThroughFiltered,
    );
    assert!(m_916_712.is_ok());

    let m_712_bin = FoldDownMatrix::build_standard(
        BedLayoutKind::Atmos712,
        FoldDownTarget::Binaural20,
        LfeRoutingPolicy::AttenuateMinus10Db,
    );
    assert!(m_712_bin.is_ok());

    let invalid_upmix = FoldDownMatrix::build_standard(
        BedLayoutKind::Stereo20,
        FoldDownTarget::Atmos712,
        LfeRoutingPolicy::MuteInDownmix,
    );
    assert_eq!(
        invalid_upmix,
        Err(FoldRouteError::InvalidFoldTarget {
            source_layout: BedLayoutKind::Stereo20,
            target: FoldDownTarget::Atmos712,
        })
    );
}

#[test]
fn matrix_validation_rejects_empty_duplicate_lfe_and_bad_gain() {
    assert_eq!(
        FoldDownMatrix::from_edges(
            BedLayoutKind::Atmos712,
            FoldDownTarget::Stereo20,
            LfeRoutingPolicy::MuteInDownmix,
            Vec::new(),
        ),
        Err(FoldRouteError::EmptyFoldMatrix)
    );

    let dup_edge = FoldRouteEdge {
        source: BedChannelRole::L,
        target: BedChannelRole::L,
        gain_linear: 0.5,
        delay_ms: 0.0,
    };
    assert_eq!(
        FoldDownMatrix::from_edges(
            BedLayoutKind::Atmos712,
            FoldDownTarget::Stereo20,
            LfeRoutingPolicy::MuteInDownmix,
            vec![dup_edge, dup_edge],
        ),
        Err(FoldRouteError::DuplicateFoldRoute {
            source: BedChannelRole::L,
            target: BedChannelRole::L,
        })
    );

    let lfe_edge = FoldRouteEdge {
        source: BedChannelRole::Lfe,
        target: BedChannelRole::L,
        gain_linear: 0.3,
        delay_ms: 0.0,
    };
    assert_eq!(
        FoldDownMatrix::from_edges(
            BedLayoutKind::Atmos712,
            FoldDownTarget::Stereo20,
            LfeRoutingPolicy::MuteInDownmix,
            vec![lfe_edge],
        ),
        Err(FoldRouteError::LfeDirectFoldForbidden)
    );

    let bad_gain = FoldRouteEdge {
        source: BedChannelRole::L,
        target: BedChannelRole::L,
        gain_linear: 1.5,
        delay_ms: 0.0,
    };
    assert_eq!(
        FoldDownMatrix::from_edges(
            BedLayoutKind::Atmos712,
            FoldDownTarget::Stereo20,
            LfeRoutingPolicy::MuteInDownmix,
            vec![bad_gain],
        ),
        Err(FoldRouteError::GainOutOfRange {
            source: BedChannelRole::L,
            target: BedChannelRole::L,
        })
    );

    let nan_gain = FoldRouteEdge {
        source: BedChannelRole::R,
        target: BedChannelRole::R,
        gain_linear: f64::NAN,
        delay_ms: 0.0,
    };
    assert_eq!(
        FoldDownMatrix::from_edges(
            BedLayoutKind::Atmos712,
            FoldDownTarget::Stereo20,
            LfeRoutingPolicy::MuteInDownmix,
            vec![nan_gain],
        ),
        Err(FoldRouteError::NonFiniteGain {
            source: BedChannelRole::R,
            target: BedChannelRole::R,
        })
    );

    let bad_delay = FoldRouteEdge {
        source: BedChannelRole::R,
        target: BedChannelRole::R,
        gain_linear: 0.5,
        delay_ms: -1.0,
    };
    assert_eq!(
        FoldDownMatrix::from_edges(
            BedLayoutKind::Atmos712,
            FoldDownTarget::Stereo20,
            LfeRoutingPolicy::MuteInDownmix,
            vec![bad_delay],
        ),
        Err(FoldRouteError::InvalidDelayMs {
            source: BedChannelRole::R,
            target: BedChannelRole::R,
        })
    );
}

#[test]
fn apply_frame_normalize_and_signature_are_deterministic() {
    let mut matrix = FoldDownMatrix::build_standard(
        BedLayoutKind::Atmos712,
        FoldDownTarget::Stereo20,
        LfeRoutingPolicy::AttenuateMinus10Db,
    )
    .ok()
    .into_iter()
    .next();
    assert!(matrix.is_some());
    if let Some(ref mut mat) = matrix {
        let sig_before = mat.deterministic_signature();
        assert_eq!(sig_before, mat.deterministic_signature());

        mat.normalize_target_gains();
        for &sum in mat.target_gain_sums().values() {
            assert!(sum <= 1.0 + 1e-12);
        }

        let mut input = BTreeMap::new();
        input.insert(BedChannelRole::L, 1.0);
        input.insert(BedChannelRole::R, 1.0);
        input.insert(BedChannelRole::C, 1.0);
        input.insert(BedChannelRole::Lfe, f64::NAN);

        let out = mat.apply_frame(&input);
        assert!(out.is_ok());
        if let Ok(frame) = out {
            let l = frame.get(&BedChannelRole::L).copied().unwrap_or(-1.0);
            let r = frame.get(&BedChannelRole::R).copied().unwrap_or(-1.0);
            assert!(l > 0.0 && l <= 1.0 + 1e-12);
            assert!((l - r).abs() < 1e-12);
        }
    }
}

#[test]
fn all_error_messages_are_simplified_chinese() {
    let errors = [
        FoldRouteError::ChannelQuotaExceeded {
            requested: 119,
            max_allowed: 118,
        },
        FoldRouteError::DuplicateObjectId { object_id: 1 },
        FoldRouteError::BedObjectChannelCollision { channel_index: 0 },
        FoldRouteError::InvalidObjectChannelIndex { channel_index: 128 },
        FoldRouteError::InvalidObjectCoordinate { object_id: 2 },
        FoldRouteError::DuplicateFoldRoute {
            source: BedChannelRole::L,
            target: BedChannelRole::L,
        },
        FoldRouteError::NonFiniteGain {
            source: BedChannelRole::L,
            target: BedChannelRole::L,
        },
        FoldRouteError::GainOutOfRange {
            source: BedChannelRole::L,
            target: BedChannelRole::L,
        },
        FoldRouteError::InvalidDelayMs {
            source: BedChannelRole::L,
            target: BedChannelRole::L,
        },
        FoldRouteError::InvalidFoldTarget {
            source_layout: BedLayoutKind::Stereo20,
            target: FoldDownTarget::Atmos712,
        },
        FoldRouteError::LfeDirectFoldForbidden,
        FoldRouteError::EmptyFoldMatrix,
    ];
    for err in errors {
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert!(
            msg.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
}
