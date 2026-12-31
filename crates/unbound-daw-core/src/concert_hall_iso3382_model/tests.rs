use std::fs;
use std::path::Path;

use super::{
    CONCERT_HALL_ISO3382_SCHEMA_KEY, CONCERT_HALL_ISO3382_SCHEMA_VERSION, ConcertHallIso3382Model,
    HallGeometry, HallMeasurementPoint, HallModelError, HallUsageClass, OCTAVE_BAND_COUNT,
    OCTAVE_CENTER_FREQS_HZ, OctaveBandIso3382Metrics, RoomModeKind, SPEED_OF_SOUND_MPS,
    analyze_room_eigenmodes, compute_schroeder_frequency_hz, fnv1a_64,
    summarize_hall_spatial_metrics,
};

fn sample_symphony_geometry() -> HallGeometry {
    HallGeometry {
        hall_name: "金色大厅交响音乐厅".to_string(),
        usage: HallUsageClass::SymphonyHall,
        length_m: 48.0,
        width_m: 20.0,
        height_m: 17.5,
        volume_m3: 16_800.0,
        surface_area_m2: 4_300.0,
        seat_count: 1744,
    }
}

fn sample_metrics(
    t30_s: [f64; OCTAVE_BAND_COUNT],
    inr_db: [f64; OCTAVE_BAND_COUNT],
) -> OctaveBandIso3382Metrics {
    OctaveBandIso3382Metrics {
        edt_s: [
            t30_s[0] * 0.95,
            t30_s[1] * 0.95,
            t30_s[2] * 0.94,
            t30_s[3] * 0.94,
            t30_s[4] * 0.92,
            t30_s[5] * 0.90,
        ],
        t20_s: t30_s,
        t30_s,
        c80_db: [-1.5, -1.0, -0.5, 0.5, 1.2, 2.0],
        d50_ratio: [0.38, 0.42, 0.46, 0.50, 0.54, 0.58],
        ts_ms: [140.0, 130.0, 120.0, 115.0, 105.0, 95.0],
        strength_g_db: [3.2, 3.8, 4.1, 4.0, 3.4, 2.5],
        lateral_lf80: [0.22, 0.24, 0.25, 0.23, 0.21, 0.19],
        inr_db,
        regression_r2: [0.996, 0.998, 0.999, 0.999, 0.998, 0.995],
    }
}

#[test]
fn schroeder_cutoff_and_eigenmode_formula() {
    assert_eq!(
        CONCERT_HALL_ISO3382_SCHEMA_KEY,
        "concert_hall_iso3382_model_v1"
    );
    assert_eq!(CONCERT_HALL_ISO3382_SCHEMA_VERSION, 1);
    assert_eq!(
        OCTAVE_CENTER_FREQS_HZ,
        [125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0]
    );

    let geometry = sample_symphony_geometry();
    let rt60_mid_s = 2.0;
    let schroeder_res = compute_schroeder_frequency_hz(rt60_mid_s, geometry.volume_m3);
    assert!(schroeder_res.is_ok());
    let Ok(schroeder_hz) = schroeder_res else {
        return;
    };
    let expected_schroeder = 2000.0 * (rt60_mid_s / geometry.volume_m3).sqrt();
    assert!((schroeder_hz - expected_schroeder).abs() <= 1e-6);

    let summary_res = analyze_room_eigenmodes(&geometry, rt60_mid_s, 30.0);
    assert!(summary_res.is_ok());
    let Ok(summary) = summary_res else {
        return;
    };
    assert!((summary.schroeder_freq_hz - expected_schroeder).abs() <= 1e-6);

    let expected_lowest_axial = SPEED_OF_SOUND_MPS / (2.0 * geometry.length_m);
    assert!((summary.lowest_axial_hz - expected_lowest_axial).abs() <= 1e-4);

    assert!(summary.modes.iter().any(|mode| {
        mode.nx == 1
            && mode.ny == 0
            && mode.nz == 0
            && mode.kind == RoomModeKind::Axial
            && (mode.freq_hz - expected_lowest_axial).abs() <= 1e-4
    }));
    assert!(
        summary
            .modes
            .iter()
            .any(|mode| mode.kind == RoomModeKind::Tangential)
    );
    assert!(
        summary
            .modes
            .iter()
            .any(|mode| mode.kind == RoomModeKind::Oblique)
    );

    for pair in summary.modes.windows(2) {
        assert!(pair[0].freq_hz <= pair[1].freq_hz);
    }

    assert!(compute_schroeder_frequency_hz(0.0, 1000.0).is_err());
    assert!(compute_schroeder_frequency_hz(2.0, f64::NAN).is_err());
    assert!(analyze_room_eigenmodes(&geometry, 2.0, -5.0).is_err());
}

#[test]
fn bonello_monotonic_and_cluster_detection() {
    let cubic_room = HallGeometry {
        hall_name: "立方体共振测试室".to_string(),
        usage: HallUsageClass::ChamberMusicHall,
        length_m: 4.0,
        width_m: 4.0,
        height_m: 4.0,
        volume_m3: 64.0,
        surface_area_m2: 96.0,
        seat_count: 16,
    };
    let cubic_res = analyze_room_eigenmodes(&cubic_room, 1.2, 200.0);
    assert!(cubic_res.is_ok());
    let Ok(cubic_summary) = cubic_res else {
        return;
    };
    assert!(!cubic_summary.bonello_monotonic);
    assert!(cubic_summary.degenerate_cluster_count > 0);

    let proportioned_hall = HallGeometry {
        hall_name: "黄金比例室内乐厅".to_string(),
        usage: HallUsageClass::ChamberMusicHall,
        length_m: 12.32,
        width_m: 10.24,
        height_m: 8.0,
        volume_m3: 1009.2544,
        surface_area_m2: 613.2736,
        seat_count: 240,
    };
    let well_res = analyze_room_eigenmodes(&proportioned_hall, 1.4, 200.0);
    assert!(well_res.is_ok());
    let Ok(well_summary) = well_res else {
        return;
    };
    assert!(well_summary.bonello_monotonic);
}

#[test]
fn spatial_summary_bass_treble_ratio() {
    let model_res = ConcertHallIso3382Model::new(sample_symphony_geometry());
    assert!(model_res.is_ok());
    let Ok(mut model) = model_res else {
        return;
    };

    let p1 = HallMeasurementPoint {
        point_id: 101,
        zone_label: "池座前区".to_string(),
        source_index: 0,
        position_m: [12.0, 10.0, 1.2],
        metrics: sample_metrics(
            [2.4, 2.2, 2.0, 2.0, 1.8, 1.4],
            [48.0, 50.0, 52.0, 54.0, 51.0, 46.0],
        ),
        indirect_sti: 0.62,
    };
    let p2 = HallMeasurementPoint {
        point_id: 102,
        zone_label: "池座后区".to_string(),
        source_index: 0,
        position_m: [32.0, 10.0, 1.2],
        metrics: sample_metrics(
            [2.6, 2.4, 2.2, 2.2, 1.8, 1.6],
            [45.0, 47.0, 49.0, 50.0, 48.0, 44.0],
        ),
        indirect_sti: 0.58,
    };

    assert!(model.register_point(p1).is_ok());
    assert!(model.register_point(p2).is_ok());

    let summary_res = summarize_hall_spatial_metrics(&model);
    assert!(summary_res.is_ok());
    let Ok(summary) = summary_res else {
        return;
    };

    assert!((summary.mid_t30_s - 2.1).abs() <= 1e-9);
    assert!((summary.spatial_t30_std_s - 0.1).abs() <= 1e-9);
    let expected_br = (2.5 + 2.3) / (2.1 + 2.1);
    let expected_tr = (1.8 + 1.5) / (2.1 + 2.1);
    assert!((summary.bass_ratio - expected_br).abs() <= 1e-9);
    assert!((summary.treble_ratio - expected_tr).abs() <= 1e-9);
    assert!((summary.mean_sti - 0.60).abs() <= 1e-9);
    assert!((summary.mid_c80_db - 0.0).abs() <= 1e-9);
    assert!((summary.mid_d50_ratio - 0.48).abs() <= 1e-9);
    assert!(summary.invalid_inr_points.is_empty());
}

#[test]
fn inr_threshold_flagging() {
    let model_res = ConcertHallIso3382Model::new(sample_symphony_geometry());
    assert!(model_res.is_ok());
    let Ok(mut model) = model_res else {
        return;
    };

    let valid_point = HallMeasurementPoint {
        point_id: 1,
        zone_label: "楼座中区".to_string(),
        source_index: 0,
        position_m: [26.0, 10.0, 6.5],
        metrics: sample_metrics(
            [2.1, 2.0, 1.9, 1.9, 1.7, 1.5],
            [35.0, 38.0, 42.0, 44.0, 41.0, 36.0],
        ),
        indirect_sti: 0.64,
    };
    let low_inr_point_a = HallMeasurementPoint {
        point_id: 2,
        zone_label: "边角低信噪测点".to_string(),
        source_index: 1,
        position_m: [44.0, 18.5, 1.2],
        metrics: sample_metrics(
            [2.2, 2.1, 2.0, 2.0, 1.8, 1.5],
            [34.9, 40.0, 42.0, 43.0, 40.0, 37.0],
        ),
        indirect_sti: 0.55,
    };
    let low_inr_point_b = HallMeasurementPoint {
        point_id: 3,
        zone_label: "高频底噪偏高测点".to_string(),
        source_index: 1,
        position_m: [40.0, 2.0, 1.2],
        metrics: sample_metrics(
            [2.1, 2.0, 1.95, 1.95, 1.75, 1.45],
            [41.0, 42.0, 44.0, 43.0, 39.0, 31.5],
        ),
        indirect_sti: 0.57,
    };

    assert!(model.upsert_point(valid_point).is_ok());
    assert!(model.upsert_point(low_inr_point_a).is_ok());
    assert!(model.upsert_point(low_inr_point_b).is_ok());

    let summary_res = summarize_hall_spatial_metrics(&model);
    assert!(summary_res.is_ok());
    let Ok(summary) = summary_res else {
        return;
    };

    assert!(!summary.invalid_inr_points.contains(&1));
    assert!(summary.invalid_inr_points.contains(&2));
    assert!(summary.invalid_inr_points.contains(&3));
    assert_eq!(summary.invalid_inr_points.len(), 2);
}

#[test]
fn fnv1a_64_roundtrip_and_tamper() {
    assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);
    assert_ne!(fnv1a_64(b"iso3382"), fnv1a_64(b"iso3383"));

    let model_res = ConcertHallIso3382Model::new(sample_symphony_geometry());
    assert!(model_res.is_ok());
    let Ok(mut model) = model_res else {
        return;
    };

    let point = HallMeasurementPoint {
        point_id: 7,
        zone_label: "乐池指挥位".to_string(),
        source_index: 0,
        position_m: [8.5, 10.0, 1.5],
        metrics: sample_metrics(
            [2.3, 2.1, 1.95, 1.95, 1.75, 1.45],
            [52.0, 54.0, 55.0, 56.0, 53.0, 49.0],
        ),
        indirect_sti: 0.66,
    };
    assert!(model.register_point(point.clone()).is_ok());
    assert!(matches!(
        model.register_point(point),
        Err(HallModelError::DuplicatePointId(7))
    ));
    assert!(model.verify_checksum().is_ok());

    let encoded_res = model.export_extra_field_json();
    assert!(encoded_res.is_ok());
    let Ok(encoded) = encoded_res else {
        return;
    };

    let decoded_res = ConcertHallIso3382Model::import_extra_field_json(&encoded);
    assert!(decoded_res.is_ok(), "解码失败：{:?}", decoded_res);
    if let Ok(decoded) = decoded_res {
        assert_eq!(decoded.schema_version, model.schema_version);
        assert_eq!(decoded.geometry, model.geometry);
        assert_eq!(decoded.checksum_fnv1a_64, model.checksum_fnv1a_64);
        assert_eq!(decoded.points.len(), model.points.len());
    }

    let tampered_geom = encoded.replacen("1744", "1745", 1);
    assert_ne!(tampered_geom, encoded);
    assert!(matches!(
        ConcertHallIso3382Model::import_extra_field_json(&tampered_geom),
        Err(HallModelError::ChecksumMismatch { .. })
    ));

    let tampered_point = encoded.replacen("乐池指挥位", "乐池指挥席", 1);
    assert_ne!(tampered_point, encoded);
    assert!(matches!(
        ConcertHallIso3382Model::import_extra_field_json(&tampered_point),
        Err(HallModelError::ChecksumMismatch { .. })
    ));

    let bad_point = HallMeasurementPoint {
        point_id: 9,
        zone_label: "异常测点".to_string(),
        source_index: 0,
        position_m: [5.0, 5.0, 1.2],
        metrics: sample_metrics(
            [f64::NAN, 2.0, 2.0, 2.0, 1.8, 1.5],
            [45.0; OCTAVE_BAND_COUNT],
        ),
        indirect_sti: 0.6,
    };
    assert!(matches!(
        model.upsert_point(bad_point),
        Err(HallModelError::NonFiniteMetric { point_id: 9, .. })
    ));
    assert!(matches!(
        model.get_point(999),
        Err(HallModelError::PointNotFound(999))
    ));
    assert!(model.remove_point(7).is_ok());
    assert!(matches!(
        model.remove_point(7),
        Err(HallModelError::PointNotFound(7))
    ));
}

fn contains_standalone_word(source: &str, target: &str) -> bool {
    let bytes = source.as_bytes();
    let target_bytes = target.as_bytes();
    if target_bytes.is_empty() || bytes.len() < target_bytes.len() {
        return false;
    }
    let is_ident = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    for idx in 0..=(bytes.len() - target_bytes.len()) {
        if &bytes[idx..(idx + target_bytes.len())] == target_bytes {
            let left_ok = idx == 0 || !is_ident(bytes[idx - 1]);
            let right_idx = idx + target_bytes.len();
            let right_ok = right_idx == bytes.len() || !is_ident(bytes[right_idx]);
            if left_ok && right_ok {
                return true;
            }
        }
    }
    false
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("concert_hall_iso3382_model");
    let entries_res = fs::read_dir(&dir);
    assert!(entries_res.is_ok());
    let Ok(entries) = entries_res else {
        return;
    };

    let banned_tokens = [
        ["/", "/"].concat(),
        ["/", "*"].concat(),
        ["*", "/"].concat(),
        ["un", "safe"].concat(),
        ["ex", "tern"].concat(),
        ["Hash", "Map"].concat(),
        ["Hash", "Set"].concat(),
        ["un", "wrap("].concat(),
        ["ex", "pect("].concat(),
        ["pan", "ic!"].concat(),
        ["to", "do!"].concat(),
        ["unimple", "mented!"].concat(),
        ["Draw2dColor", "::Rgba"].concat(),
        ["trans", "mute"].concat(),
    ];
    let banned_word = ["g", "en"].concat();

    let mut checked_files = 0usize;
    for entry_res in entries {
        assert!(entry_res.is_ok());
        let Ok(entry) = entry_res else {
            return;
        };
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        let content_res = fs::read_to_string(&path);
        assert!(content_res.is_ok());
        let Ok(content) = content_res else {
            return;
        };
        for token in &banned_tokens {
            assert!(
                !content.contains(token.as_str()),
                "文件 {:?} 命中禁用标记 {}",
                path,
                token
            );
        }
        assert!(
            !contains_standalone_word(&content, &banned_word),
            "文件 {:?} 命中 Rust 2024 保留字",
            path
        );
        checked_files += 1;
    }
    assert_eq!(checked_files, 5);
}
