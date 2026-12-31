use super::*;

#[test]
fn layout_metadata_matches_atmos_standards() {
    assert_eq!(BedLayout::Atmos712.channel_count(), 10);
    assert_eq!(BedLayout::Atmos714.channel_count(), 12);
    assert_eq!(BedLayout::Atmos916.channel_count(), 16);

    assert_eq!(BedLayout::Atmos712.height_channel_count(), 2);
    assert_eq!(BedLayout::Atmos714.height_channel_count(), 4);
    assert_eq!(BedLayout::Atmos916.height_channel_count(), 6);

    assert!(!BedLayout::Atmos712.has_wide_channels());
    assert!(!BedLayout::Atmos714.has_wide_channels());
    assert!(BedLayout::Atmos916.has_wide_channels());

    assert_eq!(BedLayout::Atmos712.label(), "7.1.2");
    assert_eq!(BedLayout::Atmos714.label(), "7.1.4");
    assert_eq!(BedLayout::Atmos916.label(), "9.1.6");
}

#[test]
fn identity_routing_tables_validate_and_passthrough() {
    let layouts = [
        BedLayout::Atmos712,
        BedLayout::Atmos714,
        BedLayout::Atmos916,
    ];
    for layout in layouts {
        let table = BedRoutingTable::identity(layout);
        assert!(table.validate().is_ok());
        assert_eq!(table.active_route_count(), layout.channel_count());

        let input: Vec<f64> = (0..layout.channel_count())
            .map(|idx| (idx as f64 + 1.0) * 0.05)
            .collect();
        let output = table.apply_frame(&input);
        assert_eq!(output, Ok(input));
    }
}

#[test]
fn routing_table_rejects_empty_and_missing_channel() {
    let empty = BedRoutingTable {
        layout: BedLayout::Atmos712,
        entries: Vec::new(),
        allow_lfe_passthrough: true,
        enforce_layer_isolation: true,
    };
    assert_eq!(empty.validate(), Err(BedRoutingError::EmptyRoutingTable));

    let mut missing = BedRoutingTable::identity(BedLayout::Atmos712);
    missing.entries.pop();
    assert!(matches!(
        missing.validate(),
        Err(BedRoutingError::MissingSourceChannel {
            channel: BedChannel::RightTopSide
        })
    ));
}

#[test]
fn routing_table_rejects_duplicate_source_and_target_slot() {
    let mut dup_source = BedRoutingTable::identity(BedLayout::Atmos712);
    dup_source.entries[1].source_channel = BedChannel::Left;
    assert!(matches!(
        dup_source.validate(),
        Err(BedRoutingError::DuplicateSourceChannel {
            channel: BedChannel::Left
        })
    ));

    let mut dup_slot = BedRoutingTable::identity(BedLayout::Atmos712);
    dup_slot.entries[1].target_slot = 0;
    assert!(matches!(
        dup_slot.validate(),
        Err(BedRoutingError::DuplicateTargetSlot { slot: 0 })
    ));
}

#[test]
fn routing_table_rejects_lfe_violation_and_cross_layer() {
    let mut lfe_invert = BedRoutingTable::identity(BedLayout::Atmos714);
    lfe_invert.entries[3].phase_invert = true;
    assert!(matches!(
        lfe_invert.validate(),
        Err(BedRoutingError::LfeRoutingViolation { .. })
    ));

    let mut lfe_cross = BedRoutingTable::identity(BedLayout::Atmos714);
    lfe_cross.entries[3].target_channel = BedChannel::Center;
    lfe_cross.entries[2].target_channel = BedChannel::Lfe;
    assert!(matches!(
        lfe_cross.validate(),
        Err(BedRoutingError::LfeRoutingViolation { .. })
    ));

    let mut cross_layer = BedRoutingTable::identity(BedLayout::Atmos712);
    cross_layer.entries[0].target_channel = BedChannel::LeftTopSide;
    cross_layer.entries[8].target_channel = BedChannel::Left;
    assert!(matches!(
        cross_layer.validate(),
        Err(BedRoutingError::CrossLayerViolation { .. })
    ));
}

#[test]
fn routing_table_gain_bounds_and_mute() {
    let mut gain_bad = BedRoutingTable::identity(BedLayout::Atmos712);
    gain_bad.entries[0].gain_db = 18.0;
    assert!(matches!(
        gain_bad.validate(),
        Err(BedRoutingError::GainOutOfRange { .. })
    ));

    let mut nan_gain = BedRoutingTable::identity(BedLayout::Atmos712);
    nan_gain.entries[0].gain_db = f64::NAN;
    assert!(matches!(
        nan_gain.validate(),
        Err(BedRoutingError::NonFiniteGain { .. })
    ));

    let mut muted = BedRoutingTable::identity(BedLayout::Atmos712);
    muted.entries[0].mute = true;
    assert!(muted.validate().is_ok());
    assert_eq!(muted.active_route_count(), 9);
    let input = vec![0.5; 10];
    let output = match muted.apply_frame(&input) {
        Ok(values) => values,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(output[0], 0.0);
    assert!((output[1] - 0.5).abs() < 1e-12);
}

#[test]
fn all_supported_standard_downmix_matrices_pass_validation() {
    let sources = [
        BedLayout::Atmos916,
        BedLayout::Atmos714,
        BedLayout::Atmos712,
    ];
    let targets = [
        DownmixTarget::Atmos714,
        DownmixTarget::Atmos712,
        DownmixTarget::Surround71,
        DownmixTarget::Surround51,
        DownmixTarget::Stereo20,
    ];
    let mut verified_count = 0_usize;
    for source in sources {
        for target in targets {
            let matrix_result = DownmixMatrix::standard(source, target);
            if is_supported_downmix_path(source, target) {
                let matrix = match matrix_result {
                    Ok(value) => value,
                    Err(err) => {
                        assert!(false, "{err}");
                        return;
                    }
                };
                let report = match matrix.validate() {
                    Ok(value) => value,
                    Err(err) => {
                        assert!(false, "{err}");
                        return;
                    }
                };
                assert!(!report.lfe_folddown_leak);
                assert!(report.symmetry_max_delta <= 1e-9);
                assert!(report.non_zero_entries > 0);
                verified_count += 1;
            } else {
                assert!(matches!(
                    matrix_result,
                    Err(BedRoutingError::UnsupportedDownmixPath { .. })
                ));
            }
        }
    }
    assert_eq!(verified_count, 12);
}

#[test]
fn downmix_rejects_lfe_leak_and_asymmetry() {
    let mut matrix = match DownmixMatrix::standard(BedLayout::Atmos712, DownmixTarget::Stereo20) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let mut coeffs = matrix.coefficients().to_vec();
    coeffs[3] = 0.25;
    let leaked = match DownmixMatrix::from_rows(
        BedLayout::Atmos712,
        DownmixTarget::Stereo20,
        DownmixNormalization::PowerPreserve,
        coeffs,
    ) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(matches!(
        leaked.validate(),
        Err(BedRoutingError::LfeRoutingViolation { .. })
    ));

    let mut asym_coeffs = matrix.coefficients().to_vec();
    asym_coeffs[0] = 0.9;
    matrix = match DownmixMatrix::from_rows(
        BedLayout::Atmos712,
        DownmixTarget::Stereo20,
        DownmixNormalization::PowerPreserve,
        asym_coeffs,
    ) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(matches!(
        matrix.validate(),
        Err(BedRoutingError::StereoSymmetryViolation { .. })
    ));
}

#[test]
fn downmix_apply_frame_drops_lfe_for_stereo_and_preserves_for_51() {
    let m20 = match DownmixMatrix::standard(BedLayout::Atmos916, DownmixTarget::Stereo20) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let mut lfe_only = vec![0.0; BedLayout::Atmos916.channel_count()];
    lfe_only[3] = 1.0;
    let out20 = match m20.apply_frame(&lfe_only) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(out20, vec![0.0, 0.0]);

    let m51 = match DownmixMatrix::standard(BedLayout::Atmos916, DownmixTarget::Surround51) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let out51 = match m51.apply_frame(&lfe_only) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(out51, vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
}

#[test]
fn error_display_messages_are_simplified_chinese() {
    let err = BedRoutingError::UnsupportedDownmixPath {
        source: BedLayout::Atmos712,
        target: DownmixTarget::Atmos714,
    };
    let text = err.to_string();
    assert!(text.contains("不支持从"));
    assert!(text.contains("7.1.2"));
    assert!(text.contains("7.1.4"));

    let empty = BedRoutingError::EmptyRoutingTable.to_string();
    assert!(empty.contains("不能为空"));
}
