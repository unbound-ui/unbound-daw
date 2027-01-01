use super::{
    BedChannelId, BedChannelRoute, BedLayoutKind, BinauralDistanceMode, BusRoutingSpecError,
    DynamicObjectSpec, FoldDownWeight, HybridBusRoutingSpec, NormalizedPosition, RoutingTargetKind,
    db_to_linear, max_speaker_channels, max_total_channels, normalize_signed_zero,
    validate_energy_preserved,
};

fn sample_object(object_id: u32, x: f64, y: f64, z: f64) -> DynamicObjectSpec {
    let position = match NormalizedPosition::new(x, y, z) {
        Ok(pos) => pos,
        Err(_) => NormalizedPosition {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        },
    };
    DynamicObjectSpec {
        object_id,
        position,
        spread: 0.25,
        gain_db: 0.0,
        lfe_send: 0.0,
        binaural_mode: BinauralDistanceMode::Mid,
        allow_lfe_route: false,
        muted: false,
    }
}

#[test]
fn layout_counts_and_object_budgets_match_spec() {
    assert_eq!(max_total_channels(), 128);
    assert_eq!(max_speaker_channels(), 16);
    assert_eq!(BedLayoutKind::Stereo20.channel_count(), 2);
    assert_eq!(BedLayoutKind::Surround51.channel_count(), 6);
    assert_eq!(BedLayoutKind::Atmos712.channel_count(), 10);
    assert_eq!(BedLayoutKind::Atmos712.max_object_count(), 118);
    assert_eq!(BedLayoutKind::Atmos714.channel_count(), 12);
    assert_eq!(BedLayoutKind::Atmos714.max_object_count(), 116);
    assert_eq!(BedLayoutKind::Atmos914.channel_count(), 14);
    assert_eq!(BedLayoutKind::Atmos916.channel_count(), 16);
    assert_eq!(BedLayoutKind::Atmos916.max_object_count(), 112);
    assert!(BedLayoutKind::Atmos916.contains_channel(BedChannelId::Lw));
    assert!(BedLayoutKind::Atmos916.contains_channel(BedChannelId::Rw));
    assert!(!BedLayoutKind::Atmos712.contains_channel(BedChannelId::Lw));
}

#[test]
fn channel_properties_and_binaural_sends() {
    assert!(BedChannelId::Lfe.is_lfe());
    assert!(!BedChannelId::C.is_lfe());
    assert!(BedChannelId::Ltf.is_height());
    assert!(BedChannelId::Rtr.is_height());
    assert!(!BedChannelId::Ls.is_height());
    assert_eq!(BinauralDistanceMode::Off.early_reflection_send(), 0.0);
    assert!(
        BinauralDistanceMode::Far.early_reflection_send()
            > BinauralDistanceMode::Near.early_reflection_send()
    );
    assert_eq!(normalize_signed_zero(-0.0).to_bits(), 0.0_f64.to_bits());
    assert_eq!(db_to_linear(-96.0), 0.0);
    assert!((db_to_linear(0.0) - 1.0).abs() < 1e-12);
}

#[test]
fn position_validation_rejects_non_finite_and_out_of_range() {
    assert!(NormalizedPosition::new(0.0, 1.0, 0.5).is_ok());
    assert_eq!(
        NormalizedPosition::new(f64::NAN, 0.0, 0.0),
        Err(BusRoutingSpecError::NonFiniteValue { field: "x" })
    );
    assert_eq!(
        NormalizedPosition::new(0.0, f64::INFINITY, 0.0),
        Err(BusRoutingSpecError::NonFiniteValue { field: "y" })
    );
    assert_eq!(
        NormalizedPosition::new(0.0, 0.0, -0.1),
        Err(BusRoutingSpecError::CoordinateOutOfRange {
            field: "z",
            value: -0.1,
            min: 0.0,
            max: 1.0,
        })
    );
}

#[test]
fn hybrid_spec_registers_up_to_limit_and_blocks_overflow() {
    let mut spec = match HybridBusRoutingSpec::new(BedLayoutKind::Atmos712, 48_000) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    for id in 0..118_u32 {
        assert!(
            spec.register_object(sample_object(id, 0.0, 0.5, 0.2))
                .is_ok()
        );
    }
    let overflow = spec.register_object(sample_object(999, 0.0, 0.0, 0.0));
    assert_eq!(
        overflow,
        Err(BusRoutingSpecError::ChannelBudgetExceeded {
            bed_channels: 10,
            requested_objects: 119,
            max_total: 128,
        })
    );
    let summary = spec.build_routing_summary();
    assert_eq!(summary.bed_channel_count, 10);
    assert_eq!(summary.object_count, 118);
    assert_eq!(summary.remaining_capacity, 0);
    assert_eq!(summary.total_channels_used, 128);
    assert!(spec.validate().is_ok());
}

#[test]
fn duplicate_object_and_lfe_restrictions_enforced() {
    let mut spec = match HybridBusRoutingSpec::new(BedLayoutKind::Atmos714, 96_000) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    let obj = sample_object(7, -0.5, 0.8, 0.4);
    assert!(spec.register_object(obj).is_ok());
    assert_eq!(
        spec.register_object(obj),
        Err(BusRoutingSpecError::DuplicateObjectId { object_id: 7 })
    );

    let mut bad_lfe = sample_object(8, 0.0, 0.5, 0.0);
    bad_lfe.lfe_send = 0.3;
    bad_lfe.allow_lfe_route = false;
    assert_eq!(
        spec.register_object(bad_lfe),
        Err(BusRoutingSpecError::LfeDynamicRoutingForbidden { object_id: 8 })
    );

    let mut allowed_lfe = bad_lfe;
    allowed_lfe.allow_lfe_route = true;
    assert!(spec.register_object(allowed_lfe).is_ok());
}

#[test]
fn bed_route_validation_and_duplicate_bus_index() {
    let mut spec = match HybridBusRoutingSpec::new(BedLayoutKind::Surround51, 48_000) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    let invalid_channel = BedChannelRoute {
        channel: BedChannelId::Ltf,
        bus_index: 0,
        gain_db: 0.0,
        binaural_mode: BinauralDistanceMode::Off,
        muted: false,
    };
    assert_eq!(
        spec.assign_bed_route(invalid_channel),
        Err(BusRoutingSpecError::ChannelNotInLayout {
            layout: BedLayoutKind::Surround51,
            channel: BedChannelId::Ltf,
        })
    );
    let duplicate_idx = BedChannelRoute {
        channel: BedChannelId::R,
        bus_index: 0,
        gain_db: 0.0,
        binaural_mode: BinauralDistanceMode::Mid,
        muted: false,
    };
    assert_eq!(
        spec.assign_bed_route(duplicate_idx),
        Err(BusRoutingSpecError::DuplicateBusIndex { bus_index: 0 })
    );
}

#[test]
fn fold_down_preserves_energy_and_excludes_lfe() {
    let mut spec = match HybridBusRoutingSpec::new(BedLayoutKind::Atmos714, 48_000) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    assert!(
        spec.register_object(sample_object(42, -0.4, 0.9, 0.3))
            .is_ok()
    );
    let plan = match spec.compute_object_fold_down(42) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "下混失败: {}", e);
            return;
        }
    };
    assert_eq!(plan.target_kind, RoutingTargetKind::ObjectFoldDownToBed);
    assert!(plan.weights.iter().all(|w| !w.channel.is_lfe()));
    assert!((plan.energy_norm - 1.0).abs() < 1e-6);
    assert!(validate_energy_preserved(&plan.weights, 1e-6).is_ok());

    let bad_weights = [FoldDownWeight {
        channel: BedChannelId::L,
        weight: 0.5,
    }];
    assert!(validate_energy_preserved(&bad_weights, 1e-6).is_err());
}

#[test]
fn fingerprint_is_deterministic_and_errors_are_chinese() {
    let mut a = match HybridBusRoutingSpec::new(BedLayoutKind::Atmos916, 48_000) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    let mut b = match HybridBusRoutingSpec::new(BedLayoutKind::Atmos916, 48_000) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    assert!(a.register_object(sample_object(2, 0.2, 0.3, 0.4)).is_ok());
    assert!(a.register_object(sample_object(1, -0.2, 0.3, 0.4)).is_ok());
    assert!(b.register_object(sample_object(1, -0.2, 0.3, 0.4)).is_ok());
    assert!(b.register_object(sample_object(2, 0.2, 0.3, 0.4)).is_ok());
    assert_eq!(
        a.deterministic_fingerprint_fnv1a64(),
        b.deterministic_fingerprint_fnv1a64()
    );
    let _ = a.remove_object(2);
    assert_ne!(
        a.deterministic_fingerprint_fnv1a64(),
        b.deterministic_fingerprint_fnv1a64()
    );
    assert_eq!(
        HybridBusRoutingSpec::new(BedLayoutKind::Stereo20, 8_000)
            .err()
            .map(|err| err.to_string().contains("采样率")),
        Some(true)
    );
    assert!(
        BusRoutingSpecError::EmptyRouteMatrix
            .message_zh()
            .contains("路由矩阵")
    );
}
