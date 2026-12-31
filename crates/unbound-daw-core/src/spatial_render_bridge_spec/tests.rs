use super::*;

#[test]
fn channel_layout_counts_and_object_budgets() {
    let cases = [
        (UnifiedChannelLayout::Stereo20, 2, 126, false, None, "2.0"),
        (
            UnifiedChannelLayout::Surround51,
            6,
            122,
            false,
            Some(3),
            "5.1",
        ),
        (
            UnifiedChannelLayout::Atmos714,
            12,
            116,
            true,
            Some(3),
            "7.1.4",
        ),
        (
            UnifiedChannelLayout::Atmos916,
            16,
            112,
            true,
            Some(3),
            "9.1.6",
        ),
    ];
    for (layout, count, max_objects, has_height, lfe_idx, label) in cases {
        assert_eq!(layout.channel_count(), count);
        assert_eq!(layout.slots().len(), count);
        assert_eq!(layout.max_dynamic_objects(), max_objects);
        assert_eq!(layout.has_height_layer(), has_height);
        assert_eq!(layout.lfe_channel_index(), lfe_idx);
        assert_eq!(layout.label(), label);
    }
    assert!(UnifiedChannelLayout::Atmos916.contains_channel(SpeakerChannelId::Lw));
    assert!(UnifiedChannelLayout::Atmos916.contains_channel(SpeakerChannelId::Rw));
    assert!(UnifiedChannelLayout::Atmos916.contains_channel(SpeakerChannelId::Ltm));
    assert!(UnifiedChannelLayout::Atmos916.contains_channel(SpeakerChannelId::Rtm));
    assert!(!UnifiedChannelLayout::Atmos714.contains_channel(SpeakerChannelId::Lw));
    assert!(SpeakerChannelId::Lfe.is_lfe());
    assert!(!SpeakerChannelId::L.is_lfe());
    assert_eq!(SpeakerChannelId::Lfe.code(), "LFE");
    assert_eq!(SpeakerChannelId::Lw.code(), "Lw");
    assert_eq!(SpeakerChannelId::Rtm.code(), "Rtm");
}

#[test]
fn object_coordinate_round_trip_and_validation() -> Result<(), SpatialRenderBridgeError> {
    let coord = ObjectCoordinate::new(30.0, 45.0, 2.5)?;
    let cart = coord.to_unit_cartesian()?;
    let back = ObjectCoordinate::from_cartesian(cart.x, cart.y, cart.z, coord.distance_m)?;
    assert!((back.azimuth_deg - coord.azimuth_deg).abs() < 1e-9);
    assert!((back.elevation_deg - coord.elevation_deg).abs() < 1e-9);
    assert!((back.distance_m - coord.distance_m).abs() < 1e-9);

    let wrapped = normalize_azimuth_deg(210.0)?;
    assert!((wrapped - (-150.0)).abs() < 1e-9);
    assert_eq!(normalize_azimuth_deg(180.0)?, 180.0);
    assert_eq!(normalize_zero(-0.0).to_bits(), 0.0_f64.to_bits());

    let err_nan = ObjectCoordinate::new(f64::NAN, 0.0, 1.0);
    assert_eq!(
        err_nan,
        Err(SpatialRenderBridgeError::NonFiniteValue {
            field: "azimuth_deg"
        })
    );
    let err_dist = ObjectCoordinate::new(0.0, 0.0, 0.1);
    assert_eq!(
        err_dist,
        Err(SpatialRenderBridgeError::OutOfRange {
            field: "distance_m"
        })
    );
    let err_el = ObjectCoordinate::new(0.0, 95.0, 1.0);
    assert_eq!(
        err_el,
        Err(SpatialRenderBridgeError::OutOfRange {
            field: "elevation_deg"
        })
    );
    let err_cart = ObjectCoordinate::from_cartesian(f64::INFINITY, 0.0, 0.0, 1.0);
    assert_eq!(
        err_cart,
        Err(SpatialRenderBridgeError::NonFiniteValue { field: "x" })
    );
    let origin = ObjectCoordinate::from_cartesian(0.0, 0.0, 0.0, 1.0)?;
    assert_eq!(origin.azimuth_deg, 0.0);
    assert_eq!(origin.elevation_deg, 0.0);
    Ok(())
}

#[test]
fn binaural_params_validation_interlock_and_budget() -> Result<(), SpatialRenderBridgeError> {
    let default_params = BinauralRenderParams::default();
    assert_eq!(default_params.spatial_budget_micros()?, 933);

    let low_latency = BinauralRenderParams {
        block_size: 64,
        sample_rate_hz: 96000.0,
        distance_mode: BinauralDistanceMode::Far,
        ..default_params
    };
    assert_eq!(low_latency.spatial_budget_micros()?, 233);
    assert_eq!(low_latency.distance_mode.early_reflection_mix(), 0.48);

    let bad_interlock = BinauralRenderParams {
        monitor_mode: BinauralMonitorMode::BinauralHrtf,
        crossfeed_bypassed: false,
        ..default_params
    };
    assert_eq!(
        bad_interlock.validated(),
        Err(SpatialRenderBridgeError::CrossfeedInterlockViolation)
    );

    let bad_block = BinauralRenderParams {
        block_size: 192,
        ..default_params
    };
    assert_eq!(
        bad_block.validated(),
        Err(SpatialRenderBridgeError::InvalidBlockSize { block_size: 192 })
    );

    let speaker_mode = BinauralRenderParams {
        monitor_mode: BinauralMonitorMode::SpeakerMatrix,
        distance_mode: BinauralDistanceMode::Off,
        crossfeed_bypassed: false,
        ..default_params
    };
    assert!(speaker_mode.validated().is_ok());
    assert_eq!(speaker_mode.distance_mode.early_reflection_mix(), 0.0);

    let bad_head = HeadOrientation {
        yaw_deg: 200.0,
        pitch_deg: 0.0,
        roll_deg: 0.0,
    };
    assert_eq!(
        bad_head.validated(),
        Err(SpatialRenderBridgeError::OutOfRange {
            field: "head_yaw_deg"
        })
    );
    Ok(())
}

#[test]
fn speaker_mapping_normalization_and_errors() -> Result<(), SpatialRenderBridgeError> {
    let raw = [
        SpeakerMapEntry {
            channel: SpeakerChannelId::R,
            gain_linear: 3.0,
        },
        SpeakerMapEntry {
            channel: SpeakerChannelId::L,
            gain_linear: 1.0,
        },
    ];
    let normalized = normalize_speaker_mapping(UnifiedChannelLayout::Stereo20, &raw)?;
    assert_eq!(normalized.entries.len(), 2);
    assert_eq!(normalized.entries[0].channel, SpeakerChannelId::L);
    assert_eq!(normalized.entries[1].channel, SpeakerChannelId::R);
    assert!((normalized.entries[0].gain_linear - 0.25).abs() < 1e-12);
    assert!((normalized.entries[1].gain_linear - 0.75).abs() < 1e-12);

    let empty = normalize_speaker_mapping(UnifiedChannelLayout::Stereo20, &[]);
    assert_eq!(empty, Err(SpatialRenderBridgeError::EmptySpeakerMapping));

    let dup = [
        SpeakerMapEntry {
            channel: SpeakerChannelId::L,
            gain_linear: 1.0,
        },
        SpeakerMapEntry {
            channel: SpeakerChannelId::L,
            gain_linear: 1.0,
        },
    ];
    assert_eq!(
        normalize_speaker_mapping(UnifiedChannelLayout::Stereo20, &dup),
        Err(SpatialRenderBridgeError::DuplicateSpeakerChannel { channel_code: "L" })
    );

    let unsupported = [SpeakerMapEntry {
        channel: SpeakerChannelId::Ltf,
        gain_linear: 1.0,
    }];
    assert_eq!(
        normalize_speaker_mapping(UnifiedChannelLayout::Surround51, &unsupported),
        Err(SpatialRenderBridgeError::UnsupportedSpeakerChannel {
            channel_code: "Ltf",
            layout_label: "5.1",
        })
    );

    let zero_gain = [SpeakerMapEntry {
        channel: SpeakerChannelId::L,
        gain_linear: 0.0,
    }];
    assert_eq!(
        normalize_speaker_mapping(UnifiedChannelLayout::Stereo20, &zero_gain),
        Err(SpatialRenderBridgeError::ZeroTotalSpeakerGain)
    );
    Ok(())
}

#[test]
fn bridge_spec_fingerprint_determinism_and_error_text() -> Result<(), SpatialRenderBridgeError> {
    assert_eq!(fnv1a_64_bytes(b""), FNV1A_64_OFFSET_BASIS);
    let speakers = [
        SpeakerMapEntry {
            channel: SpeakerChannelId::R,
            gain_linear: 1.0,
        },
        SpeakerMapEntry {
            channel: SpeakerChannelId::L,
            gain_linear: 1.0,
        },
    ];
    let obj_a = SpatialObjectBridgeEntry {
        object_id: 2,
        coordinate: ObjectCoordinate::new(45.0, 15.0, 3.0)?,
        spread: 0.25,
        gain_linear: 1.0,
        binaural_mode: BinauralDistanceMode::Near,
        muted: false,
    };
    let obj_b = SpatialObjectBridgeEntry {
        object_id: 1,
        coordinate: ObjectCoordinate::new(-30.0, 0.0, 2.0)?,
        spread: 0.1,
        gain_linear: 0.8,
        binaural_mode: BinauralDistanceMode::Mid,
        muted: false,
    };

    let spec_one = UnifiedSpatialBridgeSpec::new(
        UnifiedChannelLayout::Atmos714,
        BinauralRenderParams::default(),
        &speakers,
        &[obj_a, obj_b],
    )?;
    let spec_two = UnifiedSpatialBridgeSpec::new(
        UnifiedChannelLayout::Atmos714,
        BinauralRenderParams::default(),
        &[speakers[1], speakers[0]],
        &[obj_b, obj_a],
    )?;
    let fp_one = spec_one.fingerprint_fnv1a64();
    let fp_two = spec_two.fingerprint_fnv1a64();
    assert_eq!(fp_one, fp_two);
    assert!(spec_one.verify_fingerprint(fp_two).is_ok());
    let mismatch = spec_one.verify_fingerprint(fp_two ^ 1);
    assert_eq!(
        mismatch,
        Err(SpatialRenderBridgeError::FingerprintMismatch {
            expected: fp_two ^ 1,
            actual: fp_one,
        })
    );

    let mut overflow_objects = Vec::with_capacity(113);
    for id in 0..113 {
        overflow_objects.push(SpatialObjectBridgeEntry {
            object_id: id,
            coordinate: ObjectCoordinate::new(0.0, 0.0, 1.0)?,
            spread: 0.0,
            gain_linear: 1.0,
            binaural_mode: BinauralDistanceMode::Off,
            muted: false,
        });
    }
    let overflow = UnifiedSpatialBridgeSpec::new(
        UnifiedChannelLayout::Atmos916,
        BinauralRenderParams::default(),
        &speakers,
        &overflow_objects,
    );
    assert_eq!(
        overflow,
        Err(SpatialRenderBridgeError::ChannelBudgetExceeded {
            requested: 129,
            max_allowed: 128,
        })
    );

    let sample_err = SpatialRenderBridgeError::CrossfeedInterlockViolation;
    assert!(sample_err.to_string().contains("耳机交叉馈电"));
    Ok(())
}
