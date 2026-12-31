use std::fs;
use std::path::Path;

use super::{
    CryoseismArrivalPick, CryoseismMechanism, DEFAULT_ICE_P_WAVE_MPS, DEFAULT_ICE_S_WAVE_MPS,
    EXTRA_FIELD_KEY, GlacierCryoseismRiftModel, GlacierSensorStation, GlacierVelocityModel,
    GlacierZoneKind, MAX_CRYOSEISM_EVENTS, MAX_GLACIER_STATIONS, RiftModelError,
    classify_cryoseism_mechanism, compute_model_checksum, estimate_moment_magnitude_mw, fnv1a_64,
    locate_cryoseism_tdoa, validate_and_seal, verify_model_checksum,
};

fn sample_stations() -> Vec<GlacierSensorStation> {
    vec![
        GlacierSensorStation {
            station_id: "GL-01".to_string(),
            label_zh: "冰架东侧表层台".to_string(),
            east_m: 0.0,
            north_m: 0.0,
            depth_m: 0.0,
            zone: GlacierZoneKind::FirnLayer,
            sample_rate_hz: 4000.0,
        },
        GlacierSensorStation {
            station_id: "GL-02".to_string(),
            label_zh: "冰架北侧前缘台".to_string(),
            east_m: 600.0,
            north_m: 0.0,
            depth_m: 15.0,
            zone: GlacierZoneKind::ShelfFrontRift,
            sample_rate_hz: 4000.0,
        },
        GlacierSensorStation {
            station_id: "GL-03".to_string(),
            label_zh: "冷冰核心中层台".to_string(),
            east_m: 0.0,
            north_m: 600.0,
            depth_m: 30.0,
            zone: GlacierZoneKind::ColdIceCore,
            sample_rate_hz: 4000.0,
        },
        GlacierSensorStation {
            station_id: "GL-04".to_string(),
            label_zh: "温冰深井台站".to_string(),
            east_m: 600.0,
            north_m: 600.0,
            depth_m: 260.0,
            zone: GlacierZoneKind::TemperateWetIce,
            sample_rate_hz: 4000.0,
        },
    ]
}

fn synthetic_picks(
    stations: &[GlacierSensorStation],
    true_e: f64,
    true_n: f64,
    true_d: f64,
    t0: f64,
    p_wave_mps: f64,
) -> Vec<CryoseismArrivalPick> {
    stations
        .iter()
        .enumerate()
        .map(|(idx, st)| {
            let de = st.east_m - true_e;
            let dn = st.north_m - true_n;
            let dd = st.depth_m - true_d;
            let dist = (de * de + dn * dn + dd * dd).sqrt();
            CryoseismArrivalPick {
                station_index: idx as u8,
                arrival_time_s: t0 + dist / p_wave_mps,
                peak_amplitude_pa: 12.5,
                dominant_freq_hz: 15.0,
                snr_db: 22.0,
            }
        })
        .collect()
}

#[test]
fn tdoa_locates_synthetic_rift_event() {
    let stations = sample_stations();
    let model = GlacierVelocityModel::default();
    let true_e = 280.0;
    let true_n = 340.0;
    let true_d = 120.0;
    let picks = synthetic_picks(&stations, true_e, true_n, true_d, 10.5, model.p_wave_mps);

    let event_res = locate_cryoseism_tdoa(&stations, &picks, &model);
    assert!(event_res.is_ok());
    if let Ok(event) = event_res {
        let err_m = ((event.east_m - true_e).powi(2)
            + (event.north_m - true_n).powi(2)
            + (event.depth_m - true_d).powi(2))
        .sqrt();
        assert!(err_m < 15.0, "定位误差过大: {err_m:.3} m");
        assert!(event.rms_residual_s < 0.01);
        assert!(event.moment_magnitude_mw.is_finite());
        assert!(event.seismic_moment_nm > 0.0);
    }
}

#[test]
fn tdoa_rejects_insufficient_arrivals() {
    let stations = sample_stations();
    let model = GlacierVelocityModel::default();
    let picks = synthetic_picks(&stations[..3], 200.0, 200.0, 80.0, 0.0, model.p_wave_mps);
    assert_eq!(
        locate_cryoseism_tdoa(&stations, &picks, &model),
        Err(RiftModelError::InsufficientArrivals)
    );
}

#[test]
fn moment_magnitude_monotonic() {
    let moments = [1e6, 1e8, 1e10, 1e12, 1e14, 1e16];
    for pair in moments.windows(2) {
        let m0 = estimate_moment_magnitude_mw(pair[0]);
        let m1 = estimate_moment_magnitude_mw(pair[1]);
        assert!(m1 > m0);
    }
    assert!(estimate_moment_magnitude_mw(0.0) <= -10.0);
    assert!(estimate_moment_magnitude_mw(-5.0) <= -10.0);
}

#[test]
fn mechanism_classification_boundaries() {
    assert_eq!(
        classify_cryoseism_mechanism(1200.0, 0.2, 50.0),
        CryoseismMechanism::SubmarineBubbleBurst
    );
    assert_eq!(
        classify_cryoseism_mechanism(60.0, 0.7, 10.0),
        CryoseismMechanism::SurfaceTensileCrevasse
    );
    assert_eq!(
        classify_cryoseism_mechanism(25.0, 2.5, 220.0),
        CryoseismMechanism::BasalStickSlip
    );
    assert_eq!(
        classify_cryoseism_mechanism(12.0, 1.8, 80.0),
        CryoseismMechanism::IceShelfRiftBending
    );
    assert_eq!(
        classify_cryoseism_mechanism(80.0, 0.8, 90.0),
        CryoseismMechanism::EnglacialFracture
    );
}

#[test]
fn fnv1a64_roundtrip_and_tamper_detection() {
    assert_eq!(EXTRA_FIELD_KEY, "glacier_cryoseism_rift_model_v1");
    assert_eq!(fnv1a_64(b"glacier"), fnv1a_64(b"glacier"));
    assert_ne!(fnv1a_64(b"glacier"), fnv1a_64(b"iceberg"));

    let stations = sample_stations();
    let velocity = GlacierVelocityModel::default();
    let picks = synthetic_picks(&stations, 250.0, 260.0, 90.0, 2.0, velocity.p_wave_mps);
    let event_res = locate_cryoseism_tdoa(&stations, &picks, &velocity);
    assert!(event_res.is_ok());
    let Ok(event) = event_res else {
        return;
    };

    let mut rift_model = GlacierCryoseismRiftModel {
        schema_version: 1,
        site_name_zh: "南极冰架试验站".to_string(),
        velocity_model: velocity,
        stations,
        events: vec![event],
        checksum_fnv1a64: 0,
    };

    assert_eq!(validate_and_seal(&mut rift_model), Ok(()));
    assert_eq!(verify_model_checksum(&rift_model), Ok(()));
    assert_eq!(
        rift_model.checksum_fnv1a64,
        compute_model_checksum(&rift_model)
    );

    let json_res = serde_json::to_string(&rift_model);
    assert!(json_res.is_ok());
    if let Ok(json_str) = json_res {
        let parsed_res: Result<GlacierCryoseismRiftModel, _> = serde_json::from_str(&json_str);
        assert!(parsed_res.is_ok());
        if let Ok(mut parsed) = parsed_res {
            assert_eq!(verify_model_checksum(&parsed), Ok(()));
            parsed.site_name_zh = "被篡改站点".to_string();
            assert_eq!(
                verify_model_checksum(&parsed),
                Err(RiftModelError::ChecksumMismatch)
            );
        }
    }
}

#[test]
fn validation_limits_and_error_messages_zh_non_empty() {
    let errors = [
        RiftModelError::TooManyStations,
        RiftModelError::TooManyEvents,
        RiftModelError::InsufficientArrivals,
        RiftModelError::InvalidCoordinate,
        RiftModelError::InvalidSampleRate,
        RiftModelError::ChecksumMismatch,
        RiftModelError::SerdeFailed("示例".to_string()),
    ];
    for err in &errors {
        let msg = err.message_zh();
        assert!(!msg.trim().is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }

    assert!((DEFAULT_ICE_P_WAVE_MPS - 3850.0).abs() < f64::EPSILON);
    assert!((DEFAULT_ICE_S_WAVE_MPS - 1940.0).abs() < f64::EPSILON);

    let mut stations = sample_stations();
    for idx in 4..=MAX_GLACIER_STATIONS {
        stations.push(GlacierSensorStation {
            station_id: format!("GL-{idx:02}"),
            label_zh: "扩展监测台".to_string(),
            east_m: idx as f64 * 10.0,
            north_m: 0.0,
            depth_m: 0.0,
            zone: GlacierZoneKind::ColdIceCore,
            sample_rate_hz: 1000.0,
        });
    }
    let mut model = GlacierCryoseismRiftModel {
        schema_version: 1,
        site_name_zh: "超限测试".to_string(),
        velocity_model: GlacierVelocityModel::default(),
        stations,
        events: Vec::new(),
        checksum_fnv1a64: 0,
    };
    assert_eq!(
        validate_and_seal(&mut model),
        Err(RiftModelError::TooManyStations)
    );

    model.stations = sample_stations();
    model.stations[0].sample_rate_hz = 0.0;
    assert_eq!(
        validate_and_seal(&mut model),
        Err(RiftModelError::InvalidSampleRate)
    );

    model.stations = sample_stations();
    model.stations[0].east_m = f64::NAN;
    assert_eq!(
        validate_and_seal(&mut model),
        Err(RiftModelError::InvalidCoordinate)
    );

    model.stations = sample_stations();
    model.events = (0..=MAX_CRYOSEISM_EVENTS)
        .map(|i| super::CryoseismRiftEvent {
            event_id: i as u64,
            mechanism: CryoseismMechanism::EnglacialFracture,
            east_m: 0.0,
            north_m: 0.0,
            depth_m: 10.0,
            moment_magnitude_mw: 0.0,
            seismic_moment_nm: 1e9,
            rms_residual_s: 0.001,
            energy_ratio_low_high: 1.0,
        })
        .collect();
    assert_eq!(
        validate_and_seal(&mut model),
        Err(RiftModelError::TooManyEvents)
    );
}

#[test]
fn labels_zh_non_empty() {
    let mechanisms = [
        CryoseismMechanism::BasalStickSlip,
        CryoseismMechanism::SurfaceTensileCrevasse,
        CryoseismMechanism::EnglacialFracture,
        CryoseismMechanism::IceShelfRiftBending,
        CryoseismMechanism::SubmarineBubbleBurst,
    ];
    for mech in mechanisms {
        assert!(!mech.label_zh().trim().is_empty());
    }
    let zones = [
        GlacierZoneKind::ColdIceCore,
        GlacierZoneKind::TemperateWetIce,
        GlacierZoneKind::FirnLayer,
        GlacierZoneKind::ShelfFrontRift,
        GlacierZoneKind::BasalSubmarineCavity,
    ];
    for zone in zones {
        assert!(!zone.label_zh().trim().is_empty());
    }
}

fn is_ident_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_'
}

fn contains_word(text: &str, word: &str) -> bool {
    let mut start = 0;
    while let Some(rel) = text[start..].find(word) {
        let idx = start + rel;
        let end = idx + word.len();
        let before_ok = text[..idx]
            .chars()
            .next_back()
            .is_none_or(|c| !is_ident_char(c));
        let after_ok = text[end..].chars().next().is_none_or(|c| !is_ident_char(c));
        if before_ok && after_ok {
            return true;
        }
        start = end;
    }
    false
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("glacier_cryoseism_rift_model");
    let entries_res = fs::read_dir(&dir);
    assert!(entries_res.is_ok());
    let Ok(entries) = entries_res else {
        return;
    };

    let forbidden_tokens = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("*", "/"),
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("trans", "mute"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("un", "wrap"),
        concat!("ex", "pect"),
        concat!("pan", "ic!"),
        concat!("to", "do!"),
        concat!("unimpl", "emented!"),
    ];
    let reserved_word = concat!("g", "en");

    let mut checked = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        let content_res = fs::read_to_string(&path);
        assert!(content_res.is_ok());
        let Ok(content) = content_res else {
            continue;
        };
        checked += 1;
        for token in forbidden_tokens {
            assert!(
                !content.contains(token),
                "文件 {:?} 命中禁用标记",
                path.file_name()
            );
        }
        assert!(
            !contains_word(&content, reserved_word),
            "文件 {:?} 使用了 Rust 2024 保留字",
            path.file_name()
        );
    }
    assert!(checked >= 4);
}
