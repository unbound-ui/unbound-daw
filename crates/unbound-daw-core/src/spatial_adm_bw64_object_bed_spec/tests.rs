use super::{
    AdmAudioBlockFormat, AdmAudioChannelFormat, AdmAudioContent, AdmAudioObject,
    AdmAudioPackFormat, AdmAudioProgramme, AdmAudioTrackUid, AdmBw64Document, AdmBw64Error,
    AdmCartesianPosition, AdmCoordinateMode, AdmPolarPosition, AdmTypeDefinition, BedLayout,
    BedSpeakerLabel, Bw64ChnaChunk, Bw64ChnaEntry, TrackRole, ValidationOptions,
};
use std::collections::BTreeMap;

const ASSERT_TOLERANCE: f64 = 1e-6;

fn approx_eq(a: f64, b: f64) -> bool {
    (a - b).abs() <= ASSERT_TOLERANCE
}

fn make_stereo_bed_and_object_doc() -> AdmBw64Document {
    let mut channel_formats = BTreeMap::new();
    channel_formats.insert(
        "AC_00010001".to_string(),
        AdmAudioChannelFormat {
            id: "AC_00010001".to_string(),
            name: "LeftBed".to_string(),
            type_definition: AdmTypeDefinition::DirectSpeakers,
            blocks: vec![AdmAudioBlockFormat {
                id: "AB_00010001_00000001".to_string(),
                rtime_ns: 0,
                duration_ns: 4_000_000_000,
                coordinate_mode: AdmCoordinateMode::Polar,
                polar_position: Some(BedSpeakerLabel::L.nominal_polar()),
                cartesian_position: None,
                gain_linear: 1.0,
                jump_position: false,
                interpolation_length_ns: None,
                speaker_label: Some(BedSpeakerLabel::L),
            }],
        },
    );
    channel_formats.insert(
        "AC_00010002".to_string(),
        AdmAudioChannelFormat {
            id: "AC_00010002".to_string(),
            name: "RightBed".to_string(),
            type_definition: AdmTypeDefinition::DirectSpeakers,
            blocks: vec![AdmAudioBlockFormat {
                id: "AB_00010002_00000001".to_string(),
                rtime_ns: 0,
                duration_ns: 4_000_000_000,
                coordinate_mode: AdmCoordinateMode::Polar,
                polar_position: Some(BedSpeakerLabel::R.nominal_polar()),
                cartesian_position: None,
                gain_linear: 1.0,
                jump_position: false,
                interpolation_length_ns: None,
                speaker_label: Some(BedSpeakerLabel::R),
            }],
        },
    );
    channel_formats.insert(
        "AC_00031001".to_string(),
        AdmAudioChannelFormat {
            id: "AC_00031001".to_string(),
            name: "LeadObject".to_string(),
            type_definition: AdmTypeDefinition::Objects,
            blocks: vec![
                AdmAudioBlockFormat {
                    id: "AB_00031001_00000001".to_string(),
                    rtime_ns: 0,
                    duration_ns: 2_000_000_000,
                    coordinate_mode: AdmCoordinateMode::Polar,
                    polar_position: Some(AdmPolarPosition {
                        azimuth_deg: 0.0,
                        elevation_deg: 0.0,
                        distance: 1.0,
                    }),
                    cartesian_position: None,
                    gain_linear: 0.5,
                    jump_position: false,
                    interpolation_length_ns: None,
                    speaker_label: None,
                },
                AdmAudioBlockFormat {
                    id: "AB_00031001_00000002".to_string(),
                    rtime_ns: 2_000_000_000,
                    duration_ns: 2_000_000_000,
                    coordinate_mode: AdmCoordinateMode::Polar,
                    polar_position: Some(AdmPolarPosition {
                        azimuth_deg: 90.0,
                        elevation_deg: 30.0,
                        distance: 1.0,
                    }),
                    cartesian_position: None,
                    gain_linear: 1.0,
                    jump_position: false,
                    interpolation_length_ns: None,
                    speaker_label: None,
                },
            ],
        },
    );

    let mut pack_formats = BTreeMap::new();
    pack_formats.insert(
        "AP_00010002".to_string(),
        AdmAudioPackFormat {
            id: "AP_00010002".to_string(),
            name: "StereoBedPack".to_string(),
            type_definition: AdmTypeDefinition::DirectSpeakers,
            channel_format_ids: vec!["AC_00010001".to_string(), "AC_00010002".to_string()],
            bed_layout: Some(BedLayout::Stereo20),
        },
    );
    pack_formats.insert(
        "AP_00031001".to_string(),
        AdmAudioPackFormat {
            id: "AP_00031001".to_string(),
            name: "LeadObjectPack".to_string(),
            type_definition: AdmTypeDefinition::Objects,
            channel_format_ids: vec!["AC_00031001".to_string()],
            bed_layout: None,
        },
    );

    let mut track_uids = BTreeMap::new();
    track_uids.insert(
        "ATU_00000001".to_string(),
        AdmAudioTrackUid {
            id: "ATU_00000001".to_string(),
            sample_rate_hz: 48_000,
            bit_depth: 24,
            channel_format_id: "AC_00010001".to_string(),
            pack_format_id: "AP_00010002".to_string(),
        },
    );
    track_uids.insert(
        "ATU_00000002".to_string(),
        AdmAudioTrackUid {
            id: "ATU_00000002".to_string(),
            sample_rate_hz: 48_000,
            bit_depth: 24,
            channel_format_id: "AC_00010002".to_string(),
            pack_format_id: "AP_00010002".to_string(),
        },
    );
    track_uids.insert(
        "ATU_00000003".to_string(),
        AdmAudioTrackUid {
            id: "ATU_00000003".to_string(),
            sample_rate_hz: 48_000,
            bit_depth: 24,
            channel_format_id: "AC_00031001".to_string(),
            pack_format_id: "AP_00031001".to_string(),
        },
    );

    let mut objects = BTreeMap::new();
    objects.insert(
        "AO_1001".to_string(),
        AdmAudioObject {
            id: "AO_1001".to_string(),
            name: "MainBed".to_string(),
            start_ns: 0,
            duration_ns: 4_000_000_000,
            pack_format_ids: vec!["AP_00010002".to_string()],
            track_uid_ids: vec!["ATU_00000001".to_string(), "ATU_00000002".to_string()],
            gain_linear: 1.0,
            mute: false,
        },
    );
    objects.insert(
        "AO_1002".to_string(),
        AdmAudioObject {
            id: "AO_1002".to_string(),
            name: "MovingLead".to_string(),
            start_ns: 0,
            duration_ns: 4_000_000_000,
            pack_format_ids: vec!["AP_00031001".to_string()],
            track_uid_ids: vec!["ATU_00000003".to_string()],
            gain_linear: 1.0,
            mute: false,
        },
    );

    let mut contents = BTreeMap::new();
    contents.insert(
        "ACO_1001".to_string(),
        AdmAudioContent {
            id: "ACO_1001".to_string(),
            name: "MasterContent".to_string(),
            object_ids: vec!["AO_1001".to_string(), "AO_1002".to_string()],
        },
    );

    let mut programmes = BTreeMap::new();
    programmes.insert(
        "APR_1001".to_string(),
        AdmAudioProgramme {
            id: "APR_1001".to_string(),
            name: "MasterProgramme".to_string(),
            start_ns: 0,
            end_ns: 4_000_000_000,
            content_ids: vec!["ACO_1001".to_string()],
        },
    );

    let chna = Bw64ChnaChunk {
        num_tracks: 3,
        num_uids: 3,
        entries: vec![
            Bw64ChnaEntry {
                track_index: 1,
                track_uid_id: "ATU_00000001".to_string(),
                track_format_id: "AT_00010001_01".to_string(),
                pack_format_id: "AP_00010002".to_string(),
            },
            Bw64ChnaEntry {
                track_index: 2,
                track_uid_id: "ATU_00000002".to_string(),
                track_format_id: "AT_00010002_01".to_string(),
                pack_format_id: "AP_00010002".to_string(),
            },
            Bw64ChnaEntry {
                track_index: 3,
                track_uid_id: "ATU_00000003".to_string(),
                track_format_id: "AT_00031001_01".to_string(),
                pack_format_id: "AP_00031001".to_string(),
            },
        ],
    };

    AdmBw64Document {
        programmes,
        contents,
        objects,
        pack_formats,
        channel_formats,
        track_uids,
        chna,
    }
}

#[test]
fn polar_cartesian_roundtrip_is_lossless_across_octants() -> Result<(), String> {
    let cases = [
        (0.0, 0.0, 1.0, 0.0, 1.0, 0.0),
        (90.0, 0.0, 1.0, -1.0, 0.0, 0.0),
        (-90.0, 0.0, 1.0, 1.0, 0.0, 0.0),
        (180.0, 0.0, 1.0, 0.0, -1.0, 0.0),
        (0.0, 90.0, 1.0, 0.0, 0.0, 1.0),
        (0.0, -90.0, 0.5, 0.0, 0.0, -0.5),
        (
            45.0,
            30.0,
            0.8,
            -0.4898979485566356,
            0.4898979485566356,
            0.4,
        ),
        (-135.0, -45.0, 0.6, 0.3, -0.3, -0.4242640687119285),
    ];

    for (az, el, dist, ex, ey, ez) in cases {
        let polar = AdmPolarPosition::new(az, el, dist).map_err(|e| e.to_string())?;
        let cart = polar.to_cartesian().map_err(|e| e.to_string())?;
        assert!(approx_eq(cart.x, ex));
        assert!(approx_eq(cart.y, ey));
        assert!(approx_eq(cart.z, ez));

        let back = cart.to_polar_unit_sphere().map_err(|e| e.to_string())?;
        assert!(approx_eq(back.distance, dist));
        assert!(approx_eq(back.elevation_deg, el));
        if el.abs() < 89.999 {
            assert!(approx_eq(back.azimuth_deg, az));
        }
    }
    Ok(())
}

#[test]
fn polar_and_cartesian_bounds_reject_invalid_values() {
    assert!(matches!(
        AdmPolarPosition::new(181.0, 0.0, 1.0),
        Err(AdmBw64Error::CoordinateOutOfRange {
            axis: "方位角", ..
        })
    ));
    assert!(matches!(
        AdmPolarPosition::new(0.0, -91.0, 1.0),
        Err(AdmBw64Error::CoordinateOutOfRange {
            axis: "俯仰角", ..
        })
    ));
    assert!(matches!(
        AdmPolarPosition::new(0.0, 0.0, 1.2),
        Err(AdmBw64Error::CoordinateOutOfRange {
            axis: "极坐标距离",
            ..
        })
    ));
    assert!(matches!(
        AdmCartesianPosition::new(f64::NAN, 0.0, 0.0),
        Err(AdmBw64Error::CoordinateOutOfRange {
            axis: "笛卡尔X轴",
            ..
        })
    ));
    if let Ok(corner) = AdmCartesianPosition::new(1.0, 1.0, 1.0) {
        assert!(matches!(
            corner.to_polar_unit_sphere(),
            Err(AdmBw64Error::CartesianOutsideUnitSphere { .. })
        ));
        if let Ok(clamped) = corner.to_polar_clamped() {
            assert!(approx_eq(clamped.distance, 1.0));
        } else {
            assert!(false);
        }
    } else {
        assert!(false);
    }
}

#[test]
fn full_adm_bw64_document_validates_and_maps_chna_tracks() -> Result<(), String> {
    let doc = make_stereo_bed_and_object_doc();
    let report = doc
        .validate(ValidationOptions::default())
        .map_err(|e| e.to_string())?;

    assert_eq!(report.programme_count, 1);
    assert_eq!(report.content_count, 1);
    assert_eq!(report.object_count, 2);
    assert_eq!(report.pack_format_count, 2);
    assert_eq!(report.channel_format_count, 3);
    assert_eq!(report.total_block_count, 4);
    assert_eq!(report.bed_track_count, 2);
    assert_eq!(report.object_track_count, 1);
    assert!(report.detected_gaps.is_empty());

    let track1 = report
        .track_bindings
        .get(&1)
        .ok_or_else(|| "缺少轨道1绑定".to_string())?;
    assert_eq!(track1.len(), 1);
    assert_eq!(track1[0].role, TrackRole::Bed);
    assert_eq!(track1[0].object_ids, vec!["AO_1001".to_string()]);

    let track3 = report
        .track_bindings
        .get(&3)
        .ok_or_else(|| "缺少轨道3绑定".to_string())?;
    assert_eq!(track3.len(), 1);
    assert_eq!(track3[0].role, TrackRole::Object);
    assert_eq!(track3[0].object_ids, vec!["AO_1002".to_string()]);
    Ok(())
}

#[test]
fn timeline_detects_overlap_and_gap_properly() -> Result<(), String> {
    let mut doc = make_stereo_bed_and_object_doc();
    let cf = doc
        .channel_formats
        .get_mut("AC_00031001")
        .ok_or_else(|| "缺少测试声道".to_string())?;

    cf.blocks[1].rtime_ns = 1_500_000_000;
    assert!(matches!(
        cf.validate_timeline(true),
        Err(AdmBw64Error::OverlappingBlocks { .. })
    ));

    cf.blocks[1].rtime_ns = 2_500_000_000;
    assert!(matches!(
        cf.validate_timeline(true),
        Err(AdmBw64Error::NonContiguousBlocks { .. })
    ));

    let gaps = cf.validate_timeline(false).map_err(|e| e.to_string())?;
    assert_eq!(gaps.len(), 1);
    assert_eq!(gaps[0].gap_start_ns, 2_000_000_000);
    assert_eq!(gaps[0].gap_end_ns, 2_500_000_000);
    Ok(())
}

#[test]
fn linear_and_jump_interpolation_evaluates_object_trajectory() -> Result<(), String> {
    let doc = make_stereo_bed_and_object_doc();
    let cf = doc
        .channel_formats
        .get("AC_00031001")
        .ok_or_else(|| "缺少对象声道".to_string())?;

    let mid = cf.evaluate_at(3_000_000_000).map_err(|e| e.to_string())?;
    assert_eq!(mid.active_block_id, "AB_00031001_00000002");
    assert!(approx_eq(mid.polar.azimuth_deg, 45.0));
    assert!(approx_eq(mid.polar.elevation_deg, 15.0));
    assert!(approx_eq(mid.gain_linear, 0.75));

    let jump_cf = AdmAudioChannelFormat {
        id: "AC_00031002".to_string(),
        name: "JumpObject".to_string(),
        type_definition: AdmTypeDefinition::Objects,
        blocks: vec![
            AdmAudioBlockFormat {
                id: "AB_00031002_00000001".to_string(),
                rtime_ns: 0,
                duration_ns: 1_000_000_000,
                coordinate_mode: AdmCoordinateMode::Cartesian,
                polar_position: None,
                cartesian_position: Some(AdmCartesianPosition {
                    x: -1.0,
                    y: 0.0,
                    z: 0.0,
                }),
                gain_linear: 1.0,
                jump_position: false,
                interpolation_length_ns: None,
                speaker_label: None,
            },
            AdmAudioBlockFormat {
                id: "AB_00031002_00000002".to_string(),
                rtime_ns: 1_000_000_000,
                duration_ns: 1_000_000_000,
                coordinate_mode: AdmCoordinateMode::Cartesian,
                polar_position: None,
                cartesian_position: Some(AdmCartesianPosition {
                    x: 1.0,
                    y: 0.0,
                    z: 0.0,
                }),
                gain_linear: 1.0,
                jump_position: true,
                interpolation_length_ns: Some(200_000_000),
                speaker_label: None,
            },
        ],
    };

    let during_jump = jump_cf
        .evaluate_at(1_100_000_000)
        .map_err(|e| e.to_string())?;
    assert!(approx_eq(during_jump.cartesian.x, 0.0));

    let after_jump = jump_cf
        .evaluate_at(1_500_000_000)
        .map_err(|e| e.to_string())?;
    assert!(approx_eq(after_jump.cartesian.x, 1.0));
    Ok(())
}

#[test]
fn shortest_azimuth_wraparound_crosses_back_hemisphere() -> Result<(), String> {
    let wrap_cf = AdmAudioChannelFormat {
        id: "AC_00031003".to_string(),
        name: "WrapObject".to_string(),
        type_definition: AdmTypeDefinition::Objects,
        blocks: vec![
            AdmAudioBlockFormat {
                id: "AB_00031003_00000001".to_string(),
                rtime_ns: 0,
                duration_ns: 1_000_000_000,
                coordinate_mode: AdmCoordinateMode::Polar,
                polar_position: Some(AdmPolarPosition {
                    azimuth_deg: 170.0,
                    elevation_deg: 0.0,
                    distance: 1.0,
                }),
                cartesian_position: None,
                gain_linear: 1.0,
                jump_position: false,
                interpolation_length_ns: None,
                speaker_label: None,
            },
            AdmAudioBlockFormat {
                id: "AB_00031003_00000002".to_string(),
                rtime_ns: 1_000_000_000,
                duration_ns: 1_000_000_000,
                coordinate_mode: AdmCoordinateMode::Polar,
                polar_position: Some(AdmPolarPosition {
                    azimuth_deg: -170.0,
                    elevation_deg: 0.0,
                    distance: 1.0,
                }),
                cartesian_position: None,
                gain_linear: 1.0,
                jump_position: false,
                interpolation_length_ns: None,
                speaker_label: None,
            },
        ],
    };
    let mid = wrap_cf
        .evaluate_at(1_500_000_000)
        .map_err(|e| e.to_string())?;
    assert!(approx_eq(mid.polar.azimuth_deg.abs(), 180.0));
    Ok(())
}

#[test]
fn topology_and_chna_violations_return_chinese_errors() -> Result<(), String> {
    let mut doc = make_stereo_bed_and_object_doc();
    let pf = doc
        .pack_formats
        .get_mut("AP_00010002")
        .ok_or_else(|| "缺少声床包".to_string())?;
    pf.bed_layout = Some(BedLayout::Surround51);
    let err = doc
        .validate(ValidationOptions::default())
        .err()
        .ok_or_else(|| "期望声床布局校验失败".to_string())?;
    assert!(matches!(err, AdmBw64Error::BedLayoutSpeakerMismatch { .. }));
    assert!(err.to_string().contains("扬声器集合与声明布局不一致"));

    let mut chna_conflict_doc = make_stereo_bed_and_object_doc();
    chna_conflict_doc.chna.entries.push(Bw64ChnaEntry {
        track_index: 1,
        track_uid_id: "ATU_00000003".to_string(),
        track_format_id: "AT_00031001_01".to_string(),
        pack_format_id: "AP_00031001".to_string(),
    });
    chna_conflict_doc.chna.num_uids = 4;
    let role_err = chna_conflict_doc
        .validate(ValidationOptions::default())
        .err()
        .ok_or_else(|| "期望轨道角色冲突失败".to_string())?;
    assert!(matches!(
        role_err,
        AdmBw64Error::ChnaTrackRoleConflict { track_index: 1 }
    ));
    assert!(role_err.to_string().contains("同时混用了声床与对象角色"));

    assert_eq!(
        AdmTypeDefinition::from_type_code("0001").map_err(|e| e.to_string())?,
        AdmTypeDefinition::DirectSpeakers
    );
    assert_eq!(
        AdmTypeDefinition::from_type_code("0003").map_err(|e| e.to_string())?,
        AdmTypeDefinition::Objects
    );
    assert!(AdmTypeDefinition::from_type_code("9999").is_err());
    Ok(())
}
