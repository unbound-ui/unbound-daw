use crate::id::{BusId, TrackId};
use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::timebase::{BeatUnit, BpmMilli, Tick, TimeSignature, Timebase};

use super::adm_meta::{
    AdmObjectMeta, SpatialNodeKind, SpatialStudioProjectState, validate_spatial_studio_state,
};
use super::error::SpatialBedError;
use super::persistence::{
    SPATIAL_STUDIO_EXTENSION_KEY, load_spatial_studio_state, save_spatial_studio_state,
};
use super::topology::{
    BedLayoutKind, CartesianPosition, SpeakerChannelId, SphericalPosition, cartesian_to_spherical,
    shortest_azimuth_delta_deg, spherical_to_cartesian,
};
use super::trajectory::{TrajectoryInterpolation, TrajectoryKeyframe, evaluate_node_pose_at_tick};

#[test]
fn topology_layouts_match_itu_standards() {
    assert_eq!(BedLayoutKind::Stereo20.channel_count(), 2);
    assert_eq!(BedLayoutKind::Surround51.channel_count(), 6);
    assert_eq!(BedLayoutKind::Atmos714.channel_count(), 12);

    assert_eq!(BedLayoutKind::Stereo20.lfe_channel_index(), None);
    assert_eq!(BedLayoutKind::Surround51.lfe_channel_index(), Some(3));
    assert_eq!(BedLayoutKind::Atmos714.lfe_channel_index(), Some(3));

    assert!(!BedLayoutKind::Stereo20.has_height_layer());
    assert!(!BedLayoutKind::Surround51.has_height_layer());
    assert!(BedLayoutKind::Atmos714.has_height_layer());

    let stereo: Vec<SpeakerChannelId> = BedLayoutKind::Stereo20
        .speakers()
        .iter()
        .map(|s| s.channel)
        .collect();
    assert_eq!(stereo, vec![SpeakerChannelId::L, SpeakerChannelId::R]);

    let s51: Vec<SpeakerChannelId> = BedLayoutKind::Surround51
        .speakers()
        .iter()
        .map(|s| s.channel)
        .collect();
    assert_eq!(
        s51,
        vec![
            SpeakerChannelId::L,
            SpeakerChannelId::R,
            SpeakerChannelId::C,
            SpeakerChannelId::Lfe,
            SpeakerChannelId::Ls,
            SpeakerChannelId::Rs,
        ]
    );

    let a714: Vec<SpeakerChannelId> = BedLayoutKind::Atmos714
        .speakers()
        .iter()
        .map(|s| s.channel)
        .collect();
    assert_eq!(
        a714,
        vec![
            SpeakerChannelId::L,
            SpeakerChannelId::R,
            SpeakerChannelId::C,
            SpeakerChannelId::Lfe,
            SpeakerChannelId::Lss,
            SpeakerChannelId::Rss,
            SpeakerChannelId::Lrs,
            SpeakerChannelId::Rrs,
            SpeakerChannelId::Ltf,
            SpeakerChannelId::Rtf,
            SpeakerChannelId::Ltr,
            SpeakerChannelId::Rtr,
        ]
    );

    for (idx, spk) in BedLayoutKind::Atmos714.speakers().iter().enumerate() {
        assert_eq!(spk.index, idx);
        assert_eq!(spk.is_lfe, spk.channel.is_lfe());
        assert!(spk.position.validate("speaker").is_ok());
    }

    let ltf = BedLayoutKind::Atmos714.find_channel(SpeakerChannelId::Ltf);
    assert!(ltf.is_some());
    if let Some(spec) = ltf {
        assert!((spec.position.azimuth_deg - 45.0).abs() <= 1e-12);
        assert!((spec.position.elevation_deg - 45.0).abs() <= 1e-12);
    }
}

#[test]
fn spherical_cartesian_roundtrip_precision_within_1e_12() {
    let front = spherical_to_cartesian(SphericalPosition::new_unchecked(0.0, 0.0, 1.0));
    assert!(front.is_ok());
    if let Ok(c) = front {
        assert!(c.x.abs() <= 1e-12);
        assert!((c.y - 1.0).abs() <= 1e-12);
        assert!(c.z.abs() <= 1e-12);
    }

    let left = spherical_to_cartesian(SphericalPosition::new_unchecked(90.0, 0.0, 2.0));
    assert!(left.is_ok());
    if let Ok(c) = left {
        assert!((c.x + 2.0).abs() <= 1e-12);
        assert!(c.y.abs() <= 1e-12);
        assert!(c.z.abs() <= 1e-12);
    }

    let zenith = spherical_to_cartesian(SphericalPosition::new_unchecked(37.0, 90.0, 3.5));
    assert!(zenith.is_ok());
    if let Ok(c) = zenith {
        assert!(c.x.abs() <= 1e-12);
        assert!(c.y.abs() <= 1e-12);
        assert!((c.z - 3.5).abs() <= 1e-12);
        let back = cartesian_to_spherical(c);
        assert!(back.is_ok());
        if let Ok(sp) = back {
            assert!((sp.elevation_deg - 90.0).abs() <= 1e-12);
            assert!((sp.distance_m - 3.5).abs() <= 1e-12);
        }
    }

    let az_samples = [
        -180.0, -135.0, -90.0, -45.0, -12.5, 0.0, 30.0, 90.0, 147.25, 180.0,
    ];
    let el_samples = [-85.0, -45.0, -10.0, 0.0, 15.5, 45.0, 85.0];
    let dist_samples = [0.25, 1.0, 4.75, 15.0, 30.0];

    for &az in &az_samples {
        for &el in &el_samples {
            for &dist in &dist_samples {
                let original = SphericalPosition::new_unchecked(az, el, dist);
                let cart = spherical_to_cartesian(original);
                assert!(cart.is_ok());
                let Ok(cart) = cart else { continue };
                let recovered = cartesian_to_spherical(cart);
                assert!(recovered.is_ok());
                let Ok(recovered) = recovered else { continue };

                let az_err =
                    shortest_azimuth_delta_deg(original.azimuth_deg, recovered.azimuth_deg).abs();
                let el_err = (original.elevation_deg - recovered.elevation_deg).abs();
                let dist_err = (original.distance_m - recovered.distance_m).abs();
                assert!(az_err <= 1e-12, "az_err={az_err} for {original:?}");
                assert!(el_err <= 1e-12, "el_err={el_err} for {original:?}");
                assert!(dist_err <= 1e-12, "dist_err={dist_err} for {original:?}");

                let recart = spherical_to_cartesian(recovered);
                assert!(recart.is_ok());
                let Ok(recart) = recart else { continue };
                let euclid_err = ((cart.x - recart.x).powi(2)
                    + (cart.y - recart.y).powi(2)
                    + (cart.z - recart.z).powi(2))
                .sqrt();
                assert!(
                    euclid_err <= 1e-12,
                    "euclid_err={euclid_err} for {original:?}"
                );
            }
        }
    }

    assert_eq!(
        cartesian_to_spherical(CartesianPosition::new(0.0, 0.0, 0.0)),
        Err(SpatialBedError::InvalidCartesianZeroVector)
    );

    let near_min = cartesian_to_spherical(CartesianPosition::new(0.0, 0.25 - 1e-14, 0.0));
    assert!(near_min.is_ok());
    if let Ok(sp) = near_min {
        assert_eq!(sp.distance_m, 0.25);
        assert!(spherical_to_cartesian(sp).is_ok());
    }

    let near_max = cartesian_to_spherical(CartesianPosition::new(0.0, 30.0 + 1e-14, 0.0));
    assert!(near_max.is_ok());
    if let Ok(sp) = near_max {
        assert_eq!(sp.distance_m, 30.0);
        assert!(spherical_to_cartesian(sp).is_ok());
    }

    let out_of_range = cartesian_to_spherical(CartesianPosition::new(0.0, 30.0 + 1e-6, 0.0));
    assert!(out_of_range.is_ok());
    if let Ok(sp) = out_of_range {
        assert!(spherical_to_cartesian(sp).is_err());
    }
}

#[test]
fn trajectory_shortest_arc_across_antimeridian() {
    let mut state = SpatialStudioProjectState::new(BedLayoutKind::Atmos714);
    let obj_linear = AdmObjectMeta {
        object_id: "AO_LIN".to_string(),
        name: "环绕飞行器".to_string(),
        node_kind: SpatialNodeKind::DynamicObject,
        track_id: Some(TrackId::new(1)),
        bus_id: None,
        pack_format_id: "AP_OBJ_DYN".to_string(),
        bed_channel: None,
        default_position: SphericalPosition::new_unchecked(0.0, 0.0, 2.0),
        default_spread: 0.2,
        default_gain: 1.0,
        lfe_send_gain: 0.0,
        mute: false,
        keyframes: vec![
            TrajectoryKeyframe {
                tick: Tick::new(100),
                position: SphericalPosition::new_unchecked(170.0, 10.0, 2.0),
                spread: 0.1,
                gain: 0.8,
                interpolation: TrajectoryInterpolation::Linear,
            },
            TrajectoryKeyframe {
                tick: Tick::new(200),
                position: SphericalPosition::new_unchecked(-170.0, 30.0, 4.0),
                spread: 0.5,
                gain: 1.2,
                interpolation: TrajectoryInterpolation::Step,
            },
            TrajectoryKeyframe {
                tick: Tick::new(300),
                position: SphericalPosition::new_unchecked(-90.0, 0.0, 1.0),
                spread: 0.0,
                gain: 1.0,
                interpolation: TrajectoryInterpolation::Linear,
            },
        ],
    };
    state
        .objects
        .insert(obj_linear.object_id.clone(), obj_linear);

    let obj_cr = AdmObjectMeta {
        object_id: "AO_CR".to_string(),
        name: "平滑曲线声源".to_string(),
        node_kind: SpatialNodeKind::DynamicObject,
        track_id: Some(TrackId::new(2)),
        bus_id: None,
        pack_format_id: "AP_OBJ_DYN".to_string(),
        bed_channel: None,
        default_position: SphericalPosition::new_unchecked(0.0, 0.0, 2.0),
        default_spread: 0.0,
        default_gain: 1.0,
        lfe_send_gain: 0.0,
        mute: false,
        keyframes: vec![
            TrajectoryKeyframe {
                tick: Tick::new(0),
                position: SphericalPosition::new_unchecked(150.0, 0.0, 2.0),
                spread: 0.0,
                gain: 1.0,
                interpolation: TrajectoryInterpolation::CatmullRom,
            },
            TrajectoryKeyframe {
                tick: Tick::new(100),
                position: SphericalPosition::new_unchecked(170.0, 15.0, 2.0),
                spread: 0.2,
                gain: 1.0,
                interpolation: TrajectoryInterpolation::CatmullRom,
            },
            TrajectoryKeyframe {
                tick: Tick::new(200),
                position: SphericalPosition::new_unchecked(-170.0, 15.0, 2.0),
                spread: 0.2,
                gain: 1.0,
                interpolation: TrajectoryInterpolation::CatmullRom,
            },
            TrajectoryKeyframe {
                tick: Tick::new(300),
                position: SphericalPosition::new_unchecked(-150.0, 0.0, 2.0),
                spread: 0.0,
                gain: 1.0,
                interpolation: TrajectoryInterpolation::CatmullRom,
            },
        ],
    };
    state.objects.insert(obj_cr.object_id.clone(), obj_cr);

    assert!(validate_spatial_studio_state(&state).is_ok());

    let before = evaluate_node_pose_at_tick(&state, "AO_LIN", Tick::new(50));
    assert!(before.is_ok());
    if let Ok(p) = before {
        assert!((p.position.azimuth_deg - 170.0).abs() <= 1e-12);
    }

    let mid = evaluate_node_pose_at_tick(&state, "AO_LIN", Tick::new(150));
    assert!(mid.is_ok());
    if let Ok(p) = mid {
        assert!(shortest_azimuth_delta_deg(p.position.azimuth_deg, 180.0).abs() <= 1e-12);
        assert!((p.position.elevation_deg - 20.0).abs() <= 1e-12);
        assert!((p.position.distance_m - 3.0).abs() <= 1e-12);
        assert!((p.spread - 0.3).abs() <= 1e-12);
        assert!((p.gain - 1.0).abs() <= 1e-12);
    }

    let step_mid = evaluate_node_pose_at_tick(&state, "AO_LIN", Tick::new(250));
    assert!(step_mid.is_ok());
    if let Ok(p) = step_mid {
        assert!((p.position.azimuth_deg + 170.0).abs() <= 1e-12);
    }

    let cr_mid = evaluate_node_pose_at_tick(&state, "AO_CR", Tick::new(150));
    assert!(cr_mid.is_ok());
    if let Ok(p) = cr_mid {
        assert!(shortest_azimuth_delta_deg(p.position.azimuth_deg, 180.0).abs() <= 1e-12);
        assert!(p.position.elevation_deg > 15.0);
    }
}

#[test]
fn adm_validation_rejects_invalid_states() {
    let mut bad_ver = SpatialStudioProjectState::new(BedLayoutKind::Surround51);
    bad_ver.schema_version = 99;
    assert!(matches!(
        validate_spatial_studio_state(&bad_ver),
        Err(SpatialBedError::UnsupportedSchemaVersion { .. })
    ));

    let mut bad_lfe = SpatialStudioProjectState::new(BedLayoutKind::Surround51);
    bad_lfe.lfe_management.cutoff_hz = 75;
    assert!(matches!(
        validate_spatial_studio_state(&bad_lfe),
        Err(SpatialBedError::InvalidLfeCutoffHz { cutoff_hz: 75 })
    ));

    let mut bad_bed = SpatialStudioProjectState::new(BedLayoutKind::Stereo20);
    bad_bed.objects.insert(
        "AO_BED_HEIGHT".to_string(),
        AdmObjectMeta {
            object_id: "AO_BED_HEIGHT".to_string(),
            name: "错误顶置通道".to_string(),
            node_kind: SpatialNodeKind::Bed,
            track_id: None,
            bus_id: Some(BusId::new(1)),
            pack_format_id: "AP_BED_MAIN".to_string(),
            bed_channel: Some(SpeakerChannelId::Ltf),
            default_position: SphericalPosition::new_unchecked(45.0, 45.0, 1.0),
            default_spread: 0.0,
            default_gain: 1.0,
            lfe_send_gain: 0.0,
            mute: false,
            keyframes: Vec::new(),
        },
    );
    assert!(matches!(
        validate_spatial_studio_state(&bad_bed),
        Err(SpatialBedError::InvalidBedChannelAssignment { .. })
    ));

    let mut bad_kf = SpatialStudioProjectState::new(BedLayoutKind::Atmos714);
    bad_kf.objects.insert(
        "AO_DUP".to_string(),
        AdmObjectMeta {
            object_id: "AO_DUP".to_string(),
            name: "重复关键帧".to_string(),
            node_kind: SpatialNodeKind::DynamicObject,
            track_id: None,
            bus_id: None,
            pack_format_id: "AP_OBJ_DYN".to_string(),
            bed_channel: None,
            default_position: SphericalPosition::new_unchecked(0.0, 0.0, 1.0),
            default_spread: 0.0,
            default_gain: 1.0,
            lfe_send_gain: 0.0,
            mute: false,
            keyframes: vec![
                TrajectoryKeyframe {
                    tick: Tick::new(480),
                    position: SphericalPosition::new_unchecked(0.0, 0.0, 1.0),
                    spread: 0.0,
                    gain: 1.0,
                    interpolation: TrajectoryInterpolation::Linear,
                },
                TrajectoryKeyframe {
                    tick: Tick::new(480),
                    position: SphericalPosition::new_unchecked(30.0, 0.0, 1.0),
                    spread: 0.0,
                    gain: 1.0,
                    interpolation: TrajectoryInterpolation::Linear,
                },
            ],
        },
    );
    assert!(matches!(
        validate_spatial_studio_state(&bad_kf),
        Err(SpatialBedError::DuplicateKeyframeTick { tick: 480, .. })
    ));

    let mut nan_pos = SpatialStudioProjectState::new(BedLayoutKind::Atmos714);
    nan_pos.lfe_management.lfe_gain_db = f64::NAN;
    assert!(matches!(
        validate_spatial_studio_state(&nan_pos),
        Err(SpatialBedError::NonFiniteParameter { .. })
    ));
}

#[test]
fn persistence_project_extra_fields_deterministic_roundtrip() {
    let Ok(name) = NonEmptyString::new("空间音频测试工程") else {
        return;
    };
    let Ok(bpm) = BpmMilli::new(120_000) else {
        return;
    };
    let Ok(sig) = TimeSignature::new(4, BeatUnit::Quarter) else {
        return;
    };
    let mut project = Project::new(name, Timebase::new(bpm, sig));
    let initial = load_spatial_studio_state(&project);
    assert!(initial.is_ok());
    if let Ok(st) = initial {
        assert_eq!(st.master_bed_layout, BedLayoutKind::Stereo20);
    }

    let mut state = SpatialStudioProjectState::new(BedLayoutKind::Atmos714);
    state.lfe_management.cutoff_hz = 100;
    state.lfe_management.lfe_gain_db = -3.0;
    if let Some(content) = state.contents.get_mut("AC_0001") {
        content.object_ids.insert("AO_001".to_string());
        content.object_ids.insert("AO_002".to_string());
    }
    state.objects.insert(
        "AO_002".to_string(),
        AdmObjectMeta {
            object_id: "AO_002".to_string(),
            name: "顶部雨声".to_string(),
            node_kind: SpatialNodeKind::DynamicObject,
            track_id: Some(TrackId::new(12)),
            bus_id: None,
            pack_format_id: "AP_OBJ_DYN".to_string(),
            bed_channel: None,
            default_position: SphericalPosition::new_unchecked(-45.0, 60.0, 3.0),
            default_spread: 0.65,
            default_gain: 0.9,
            lfe_send_gain: 0.1,
            mute: false,
            keyframes: vec![
                TrajectoryKeyframe {
                    tick: Tick::new(0),
                    position: SphericalPosition::new_unchecked(175.0, 45.0, 3.0),
                    spread: 0.5,
                    gain: 1.0,
                    interpolation: TrajectoryInterpolation::CatmullRom,
                },
                TrajectoryKeyframe {
                    tick: Tick::new(960),
                    position: SphericalPosition::new_unchecked(-175.0, 60.0, 2.5),
                    spread: 0.7,
                    gain: 0.85,
                    interpolation: TrajectoryInterpolation::Linear,
                },
            ],
        },
    );
    state.objects.insert(
        "AO_001".to_string(),
        AdmObjectMeta {
            object_id: "AO_001".to_string(),
            name: "主声床左前".to_string(),
            node_kind: SpatialNodeKind::Bed,
            track_id: None,
            bus_id: Some(BusId::new(2)),
            pack_format_id: "AP_BED_MAIN".to_string(),
            bed_channel: Some(SpeakerChannelId::L),
            default_position: SphericalPosition::new_unchecked(30.0, -0.0, 1.0),
            default_spread: 0.0,
            default_gain: 1.0,
            lfe_send_gain: 0.0,
            mute: false,
            keyframes: Vec::new(),
        },
    );

    assert!(save_spatial_studio_state(&mut project, &state).is_ok());
    assert!(
        project
            .extra_fields
            .contains_key(SPATIAL_STUDIO_EXTENSION_KEY)
    );

    let loaded_first = load_spatial_studio_state(&project);
    assert!(loaded_first.is_ok());
    let Ok(loaded_first) = loaded_first else {
        return;
    };

    let json_first = loaded_first.to_canonical_json();
    assert!(json_first.is_ok());
    let Ok(json_first) = json_first else { return };

    let decoded_second = SpatialStudioProjectState::from_canonical_json(&json_first);
    assert!(decoded_second.is_ok());
    let Ok(decoded_second) = decoded_second else {
        return;
    };

    let json_second = decoded_second.to_canonical_json();
    assert!(json_second.is_ok());
    let Ok(json_second) = json_second else { return };

    assert_eq!(json_first.as_bytes(), json_second.as_bytes());
    assert_eq!(loaded_first, decoded_second);
}

#[test]
fn source_hygiene_guard() {
    let module_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("spatial_bed_model");
    let entries = std::fs::read_dir(&module_dir);
    assert!(entries.is_ok());
    let Ok(entries) = entries else { return };

    let slash_slash = concat!("/", "/");
    let slash_star = concat!("/", "*");
    let kw_u = concat!("un", "safe");
    let kw_e = concat!("ex", "tern");
    let kw_hm = concat!("Hash", "Map");
    let kw_hs = concat!("Hash", "Set");
    let call_uw = concat!(".un", "wrap(");
    let call_ex = concat!(".ex", "pect(");
    let macro_p = concat!("pa", "nic!");
    let macro_t = concat!("to", "do!");
    let macro_ui = concat!("unimple", "mented!");

    let mut checked_files = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        checked_files += 1;
        let is_tests = path.file_name().and_then(|s| s.to_str()) == Some("tests.rs");
        let Ok(content) = std::fs::read_to_string(&path) else {
            continue;
        };
        assert!(!content.contains(slash_slash), "line comment in {:?}", path);
        assert!(!content.contains(slash_star), "block comment in {:?}", path);
        assert!(!content.contains(kw_u), "forbidden kw_u in {:?}", path);
        assert!(!content.contains(kw_e), "forbidden kw_e in {:?}", path);
        assert!(!content.contains(kw_hm), "forbidden kw_hm in {:?}", path);
        assert!(!content.contains(kw_hs), "forbidden kw_hs in {:?}", path);
        if !is_tests {
            assert!(
                !content.contains(call_uw),
                "forbidden call_uw in {:?}",
                path
            );
            assert!(
                !content.contains(call_ex),
                "forbidden call_ex in {:?}",
                path
            );
            assert!(
                !content.contains(macro_p),
                "forbidden macro_p in {:?}",
                path
            );
            assert!(
                !content.contains(macro_t),
                "forbidden macro_t in {:?}",
                path
            );
            assert!(
                !content.contains(macro_ui),
                "forbidden macro_ui in {:?}",
                path
            );
        }
    }
    assert!(checked_files >= 7);
}
