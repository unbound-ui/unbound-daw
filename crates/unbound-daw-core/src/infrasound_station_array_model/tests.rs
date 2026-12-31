use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;

use super::{
    ArrayElementSpec, ElementHealthStatus, INFRASOUND_ARRAY_EXTRA_FIELD_KEY,
    INFRASOUND_ARRAY_SCHEMA_VERSION, InfrasoundArrayRegistry, SensorKind, StationArrayProfile,
    fnv1a_64,
};

fn sample_station(station_id: &str) -> StationArrayProfile {
    StationArrayProfile {
        station_id: String::from(station_id),
        station_name_zh: String::from("长白山次声监测台"),
        latitude_deg: 42.0056,
        longitude_deg: 128.0574,
        elevation_m: 1850.5,
        sample_rate_hz: 100.0,
        wind_filter_ports: 12,
        elements: BTreeMap::new(),
    }
}

fn sample_element(
    element_id: &str,
    east_offset_m: f64,
    north_offset_m: f64,
    elevation_offset_m: f64,
    health: ElementHealthStatus,
) -> ArrayElementSpec {
    let mut tags = BTreeSet::new();
    tags.insert(String::from("主力阵元"));
    tags.insert(String::from("风噪滤波"));
    ArrayElementSpec {
        element_id: String::from(element_id),
        sensor_kind: SensorKind::Microbarometer,
        east_offset_m,
        north_offset_m,
        elevation_offset_m,
        sensitivity_counts_per_unit: 400000.0,
        low_cutoff_hz: 0.05,
        high_cutoff_hz: 18.0,
        health,
        tags,
    }
}

#[test]
fn array_geometry_and_checksum() {
    let mut registry = InfrasoundArrayRegistry::new();
    assert_eq!(registry.schema_version, INFRASOUND_ARRAY_SCHEMA_VERSION);
    assert_eq!(
        INFRASOUND_ARRAY_EXTRA_FIELD_KEY,
        "infrasound.station_array.v1"
    );

    let mut bad_lat = sample_station("IS-BAD-LAT");
    bad_lat.latitude_deg = 95.0;
    let err = registry.upsert_station(bad_lat);
    assert!(err.is_err());
    if let Err(error) = err {
        assert_eq!(error.code, "INVALID_LATITUDE");
        assert!(
            error
                .message_zh
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }

    let mut bad_lon = sample_station("IS-BAD-LON");
    bad_lon.longitude_deg = -181.0;
    let err = registry.upsert_station(bad_lon);
    assert!(err.is_err());
    if let Err(error) = err {
        assert_eq!(error.code, "INVALID_LONGITUDE");
        assert!(
            error
                .message_zh
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }

    let station = sample_station("IS-CBS-01");
    assert!(registry.upsert_station(station).is_ok());

    let mut bad_band = sample_element("E-BAD", 0.0, 0.0, 0.0, ElementHealthStatus::Online);
    bad_band.low_cutoff_hz = 12.0;
    bad_band.high_cutoff_hz = 12.0;
    let err = registry.upsert_element("IS-CBS-01", bad_band);
    assert!(err.is_err());
    if let Err(error) = err {
        assert_eq!(error.code, "INVALID_BANDPASS");
        assert!(
            error
                .message_zh
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }

    let mut too_high = sample_element("E-HIGH", 0.0, 0.0, 0.0, ElementHealthStatus::Online);
    too_high.high_cutoff_hz = 50.0;
    let err = registry.upsert_element("IS-CBS-01", too_high);
    assert!(err.is_err());

    assert!(
        registry
            .upsert_element(
                "IS-CBS-01",
                sample_element("E1", 0.0, 0.0, 0.0, ElementHealthStatus::Online),
            )
            .is_ok()
    );
    assert!(
        registry
            .upsert_element(
                "IS-CBS-01",
                sample_element(
                    "E2",
                    300.0,
                    400.0,
                    0.0,
                    ElementHealthStatus::DegradedWindNoise
                ),
            )
            .is_ok()
    );
    assert!(
        registry
            .upsert_element(
                "IS-CBS-01",
                sample_element("E3", 300.0, 400.0, 1200.0, ElementHealthStatus::Online),
            )
            .is_ok()
    );

    assert_eq!(registry.online_element_count("IS-CBS-01"), 2);
    assert_eq!(registry.online_element_count("MISSING"), 0);

    let aperture = registry.compute_aperture_meters("IS-CBS-01");
    assert!(aperture.is_ok());
    if let Ok(value) = aperture {
        assert!((value - 1300.0).abs() < 1e-6);
    }

    let digest_a = registry.canonical_digest_bytes();
    let hash_a = fnv1a_64(&digest_a);
    let recomputed = registry.recompute_checksum();
    let payload_a = registry.to_extra_field_payload();
    let payload_b = registry.to_extra_field_payload();
    assert_eq!(hash_a, recomputed);
    assert_eq!(payload_a, payload_b);
}

#[test]
fn array_extra_fields_roundtrip() {
    let mut registry = InfrasoundArrayRegistry::new();
    let station = sample_station("IS-KML-01");
    assert!(registry.upsert_station(station).is_ok());

    let mut elem_geo = sample_element("G1", -150.25, 220.75, 12.5, ElementHealthStatus::Online);
    elem_geo.sensor_kind = SensorKind::BroadbandSeismometer;
    elem_geo.tags.insert(String::from("基准:参考:台阵"));
    assert!(registry.upsert_element("IS-KML-01", elem_geo).is_ok());
    assert!(
        registry
            .upsert_element(
                "IS-KML-01",
                sample_element(
                    "M1",
                    100.0,
                    -80.0,
                    0.0,
                    ElementHealthStatus::CalibrationExpired
                ),
            )
            .is_ok()
    );

    let payload_res = registry.to_extra_field_payload();
    assert!(payload_res.is_ok());
    let Ok(payload) = payload_res else {
        return;
    };

    let restored_res = InfrasoundArrayRegistry::from_extra_field_payload(&payload);
    assert!(restored_res.is_ok());
    let Ok(restored) = restored_res else {
        return;
    };
    assert_eq!(registry, restored);

    let mut bytes = payload.into_bytes();
    let last_idx = bytes.len() - 1;
    bytes[last_idx] = if bytes[last_idx] == b'0' { b'1' } else { b'0' };
    let Ok(tampered) = String::from_utf8(bytes) else {
        return;
    };
    let tampered_res = InfrasoundArrayRegistry::from_extra_field_payload(&tampered);
    assert!(tampered_res.is_err());
    if let Err(error) = tampered_res {
        assert_eq!(error.code, "CHECKSUM_MISMATCH");
        assert!(
            error
                .message_zh
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("infrasound_station_array_model");
    let entries_res = fs::read_dir(&dir);
    assert!(entries_res.is_ok());
    let Ok(entries) = entries_res else {
        return;
    };

    let slash_slash = format!("{}{}", '/', '/');
    let slash_star = format!("{}{}", '/', '*');
    let bad_u = format!("{}{}", "un", "safe");
    let bad_e = format!("{}{}", "ex", "tern");
    let bad_hm = format!("{}{}", "Hash", "Map");
    let bad_hs = format!("{}{}", "Hash", "Set");
    let bad_uw = format!("{}{}", "unw", "rap(");
    let bad_ex = format!("{}{}", "exp", "ect(");
    let bad_p = format!("{}{}", "pan", "ic!");
    let bad_t = format!("{}{}", "to", "do!");
    let bad_ui = format!("{}{}", "unimple", "mented!");
    let forbidden_tokens = [
        slash_slash.as_str(),
        slash_star.as_str(),
        bad_u.as_str(),
        bad_e.as_str(),
        bad_hm.as_str(),
        bad_hs.as_str(),
        bad_uw.as_str(),
        bad_ex.as_str(),
        bad_p.as_str(),
        bad_t.as_str(),
        bad_ui.as_str(),
    ];
    let bad_kw = format!("{}{}", "ge", "n");

    let mut file_count = 0usize;
    for entry_res in entries {
        assert!(entry_res.is_ok());
        let Ok(entry) = entry_res else {
            return;
        };
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        file_count += 1;
        let content_res = fs::read_to_string(&path);
        assert!(content_res.is_ok());
        let Ok(content) = content_res else {
            return;
        };
        for token in &forbidden_tokens {
            assert!(
                !content.contains(token),
                "检测到禁用片段 {:?} 于 {:?}",
                token,
                path
            );
        }
        for word in content.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_')) {
            assert_ne!(word, bad_kw, "检测到保留关键字于 {:?}", path);
        }
    }
    assert!(file_count >= 4);
}
