use super::*;

fn sample_7_1_2_frame() -> BTreeMap<BedChannel, f64> {
    let mut frame = BTreeMap::new();
    frame.insert(BedChannel::Left, 0.50);
    frame.insert(BedChannel::Right, 0.45);
    frame.insert(BedChannel::Center, 0.60);
    frame.insert(BedChannel::Lfe, 0.25);
    frame.insert(BedChannel::LeftSideSurround, 0.30);
    frame.insert(BedChannel::RightSideSurround, 0.30);
    frame.insert(BedChannel::LeftRearSurround, 0.20);
    frame.insert(BedChannel::RightRearSurround, 0.20);
    frame.insert(BedChannel::LeftTopSurround, 0.15);
    frame.insert(BedChannel::RightTopSurround, 0.15);
    frame
}

#[test]
fn quota_accepts_7_1_2_bed_and_118_objects() {
    let mut spec = BedObjectRoutingSpec::new_standard_7_1_2();
    for id in 1..=118_u16 {
        let route = ObjectRoute::new(id, format!("obj-{id}"), 0.0, 15.0, 0.0, id % 2 == 0);
        assert!(route.is_ok());
        if let Ok(r) = route {
            assert!(spec.add_object(r).is_ok());
        }
    }
    let summary = spec.summary();
    assert_eq!(summary.bed_count, max_bed_channels());
    assert_eq!(summary.object_count, max_object_count());
    assert_eq!(summary.total_count, max_total_atmos_channels());
    assert_eq!(summary.remaining_objects, 0);
    assert_eq!(summary.surround_bed_count, 4);
    assert_eq!(summary.height_bed_count, 2);
    assert!(spec.validate().is_ok());

    let extra = ObjectRoute {
        object_id: 119,
        label: String::from("overflow"),
        azimuth_deg: 0.0,
        elevation_deg: 0.0,
        trim_db: 0.0,
        dynamic: false,
    };
    assert_eq!(
        spec.add_object(extra),
        Err(AtmosSpecError::InvalidObjectId { object_id: 119 })
    );
}

#[test]
fn quota_rejects_duplicate_and_invalid_bed_counts() {
    let empty = BTreeSet::new();
    assert_eq!(
        BedObjectRoutingSpec::with_beds(empty),
        Err(AtmosSpecError::InvalidBedChannelCount { count: 0, max: 10 })
    );

    let mut spec = BedObjectRoutingSpec::new_standard_7_1_2();
    let first = ObjectRoute::new(7, "lead", -30.0, 10.0, -1.5, true);
    let dup = ObjectRoute::new(7, "lead-dup", 30.0, 10.0, 0.0, false);
    assert!(first.is_ok());
    assert!(dup.is_ok());
    if let (Ok(r1), Ok(r2)) = (first, dup) {
        assert!(spec.add_object(r1).is_ok());
        assert_eq!(
            spec.add_object(r2),
            Err(AtmosSpecError::DuplicateObjectId { object_id: 7 })
        );
    }
    assert!(spec.remove_object(7).is_some());
    assert_eq!(spec.remaining_object_quota(), 118);
}

#[test]
fn object_route_validation_uses_simplified_chinese_errors() {
    let bad_label = ObjectRoute::new(1, "   ", 0.0, 0.0, 0.0, false);
    assert_eq!(
        bad_label,
        Err(AtmosSpecError::EmptyObjectLabel { object_id: 1 })
    );
    if let Err(err) = bad_label {
        assert!(err.to_string().contains("名称不能为空"));
    }

    let bad_az = ObjectRoute::new(2, "bad-az", 210.0, 0.0, 0.0, false);
    assert_eq!(
        bad_az,
        Err(AtmosSpecError::ObjectAzimuthOutOfRange {
            object_id: 2,
            azimuth_deg: 210.0,
        })
    );

    let bad_el = ObjectRoute::new(3, "bad-el", 0.0, -5.0, 0.0, false);
    assert_eq!(
        bad_el,
        Err(AtmosSpecError::ObjectElevationOutOfRange {
            object_id: 3,
            elevation_deg: -5.0,
        })
    );

    let bad_trim = ObjectRoute::new(4, "bad-trim", 0.0, 0.0, 18.0, false);
    assert_eq!(
        bad_trim,
        Err(AtmosSpecError::TrimOutOfRange {
            value_db: 18.0,
            min_db: -12.0,
            max_db: 12.0,
        })
    );
    if let Err(err) = bad_trim {
        assert!(err.to_string().contains("微调增益超出允许范围"));
    }
}

#[test]
fn trim_offsets_surround_height_and_bypass_behave_as_specified() {
    let mut trims = TrimOffsets::default_for_format(DownmixFormat::Surround51);
    assert!((trims.effective_trim_db(BedChannel::LeftSideSurround) - (-1.5)).abs() < 1e-6);
    assert!((trims.effective_trim_db(BedChannel::LeftTopSurround) - (-3.0)).abs() < 1e-6);
    assert!(
        trims
            .set_bed_offset(BedChannel::LeftTopSurround, -10.5)
            .is_ok()
    );
    assert!((trims.effective_trim_db(BedChannel::LeftTopSurround) - (-13.5)).abs() < 1e-6);
    assert!((trims.clamped_effective_trim_db(BedChannel::LeftTopSurround) - (-12.0)).abs() < 1e-6);

    trims.mode = TrimMode::Bypass;
    assert!((trims.effective_trim_db(BedChannel::LeftTopSurround)).abs() < 1e-6);
    assert!((trims.effective_trim_db(BedChannel::LeftSideSurround)).abs() < 1e-6);
}

#[test]
fn matrix_gain_clamping_and_validation_work_across_formats() {
    let mut matrix = DownmixMatrixSpec::standard(DownmixFormat::Stereo20);
    assert_eq!(
        matrix.set_cell(BedChannel::Center, OutputChannel::Left, 9.0, false),
        Err(AtmosSpecError::MatrixGainOutOfRange {
            value_db: 9.0,
            min_db: -24.0,
            max_db: 6.0,
        })
    );
    let clamped_high = matrix.set_cell_clamped(BedChannel::Left, OutputChannel::Left, 15.0, false);
    assert_eq!(clamped_high, Ok(6.0));
    let clamped_low = matrix.set_cell_clamped(BedChannel::Right, OutputChannel::Right, -40.0, true);
    assert_eq!(clamped_low, Ok(-24.0));
    assert_eq!(
        matrix.set_cell_clamped(BedChannel::Right, OutputChannel::Right, f64::NAN, false),
        Err(AtmosSpecError::NonFiniteParameter { field: "gain_db" })
    );
}

#[test]
fn all_four_downmix_formats_conserve_loudness_when_normalized() {
    let routing = BedObjectRoutingSpec::new_standard_7_1_2();
    let input = sample_7_1_2_frame();
    let formats = [
        DownmixFormat::Surround51,
        DownmixFormat::Stereo20,
        DownmixFormat::LoRo,
        DownmixFormat::LtRt,
    ];
    for format in formats {
        let matrix = DownmixMatrixSpec::standard(format);
        let result = evaluate_spec(&routing, &matrix, &input, default_loudness_tolerance_db());
        assert!(result.is_ok());
        if let Ok(eval) = result {
            assert_eq!(eval.format, format);
            assert_eq!(eval.output_frame.len(), format.output_channels().len());
            assert!(eval.loudness.conserved);
            assert!(eval.loudness.delta_db.abs() <= 1e-6);
            assert!(eval.fingerprint.starts_with("atmos-spec:"));
            assert_eq!(eval.fingerprint.len(), "atmos-spec:".len() + 16);
        }
    }
}

#[test]
fn unnormalized_matrix_flags_loudness_conservation_violation() {
    let routing = BedObjectRoutingSpec::new_standard_7_1_2();
    let input = sample_7_1_2_frame();
    let mut matrix = DownmixMatrixSpec::standard(DownmixFormat::LtRt);
    matrix.normalize_energy = false;
    assert!(
        matrix
            .set_cell(BedChannel::Left, OutputChannel::LeftTotal, -18.0, false)
            .is_ok()
    );
    assert!(
        matrix
            .set_cell(BedChannel::Right, OutputChannel::RightTotal, -18.0, false)
            .is_ok()
    );

    let result = evaluate_spec(&routing, &matrix, &input, 0.25);
    assert!(matches!(
        result,
        Err(AtmosSpecError::LoudnessConservationViolated { .. })
    ));
}

#[test]
fn fingerprint_is_deterministic_and_sensitive_to_changes() {
    let mut routing_a = BedObjectRoutingSpec::new_standard_7_1_2();
    let mut routing_b = BedObjectRoutingSpec::new_standard_7_1_2();
    let matrix = DownmixMatrixSpec::standard(DownmixFormat::LoRo);
    let fp_a1 = matrix.fingerprint(&routing_a);
    let fp_a2 = matrix.fingerprint(&routing_a);
    assert_eq!(fp_a1, fp_a2);

    let obj = ObjectRoute::new(1, "dialog", 0.0, 0.0, -1.0, false);
    assert!(obj.is_ok());
    if let Ok(route) = obj {
        assert!(routing_b.add_object(route).is_ok());
    }
    let fp_b = matrix.fingerprint(&routing_b);
    assert_ne!(fp_a1, fp_b);

    let mut matrix_alt = DownmixMatrixSpec::standard(DownmixFormat::LoRo);
    matrix_alt.trim_offsets.height_trim_db = -2.0;
    let fp_c = matrix_alt.fingerprint(&routing_a);
    assert_ne!(fp_a1, fp_c);

    let obj_a = ObjectRoute::new(1, "dialog", 0.0, 0.0, -1.0, false);
    assert!(obj_a.is_ok());
    if let Ok(route) = obj_a {
        assert!(routing_a.add_object(route).is_ok());
    }
    assert_eq!(matrix.fingerprint(&routing_a), fp_b);
}

#[test]
fn empty_and_zero_energy_frames_return_errors() {
    let matrix = DownmixMatrixSpec::standard(DownmixFormat::Stereo20);
    let empty = BTreeMap::new();
    assert_eq!(
        matrix.downmix_frame(&empty),
        Err(AtmosSpecError::EmptyInputSignal)
    );

    let mut silence = BTreeMap::new();
    silence.insert(BedChannel::Left, 0.0);
    silence.insert(BedChannel::Right, 0.0);
    assert_eq!(
        matrix.loudness_conservation_report(&silence, 0.5),
        Err(AtmosSpecError::ZeroReferenceEnergy)
    );
    assert_eq!(
        matrix.loudness_conservation_report(&silence, -0.1),
        Err(AtmosSpecError::InvalidTolerance { tolerance_db: -0.1 })
    );
}
