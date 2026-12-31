use crate::rf_spectrum_coord_model::{
    AssignedCarrier, CoordinationRequest, FrequencyBandKhz, ImdOrder, RF_SPECTRUM_SCHEMA_KEY,
    RF_SPECTRUM_SCHEMA_VERSION, RF_STEP_KHZ, RegulatoryRegion, RfDeviceClass, RfSpectrumError,
    RfSpectrumPlan, SpectrumScanPoint, TvExclusionRange, compute_imd_products,
    compute_plan_checksum, default_region_bands, deserialize_rf_spectrum_plan,
    occupied_tv_channels, serialize_rf_spectrum_plan, solve_spectrum_coordination,
    validate_plan_conflicts,
};
use std::collections::BTreeMap;

fn make_sample_band_map() -> BTreeMap<String, FrequencyBandKhz> {
    let mut bands = BTreeMap::new();
    bands.insert(
        "uhf_main".to_string(),
        FrequencyBandKhz {
            id: "uhf_main".to_string(),
            start_khz: 470_000,
            end_khz: 698_000,
            tv_channel_width_khz: 8_000,
        },
    );
    bands
}

fn make_sample_tv_exclusions() -> Vec<TvExclusionRange> {
    vec![
        TvExclusionRange {
            channel_number: 21,
            start_khz: 470_000,
            end_khz: 478_000,
            reason: "本地数字电视".to_string(),
        },
        TvExclusionRange {
            channel_number: 24,
            start_khz: 494_000,
            end_khz: 502_000,
            reason: "本地数字电视".to_string(),
        },
        TvExclusionRange {
            channel_number: 29,
            start_khz: 534_000,
            end_khz: 542_000,
            reason: "本地数字电视".to_string(),
        },
        TvExclusionRange {
            channel_number: 34,
            start_khz: 574_000,
            end_khz: 582_000,
            reason: "本地数字电视".to_string(),
        },
        TvExclusionRange {
            channel_number: 39,
            start_khz: 614_000,
            end_khz: 622_000,
            reason: "本地数字电视".to_string(),
        },
        TvExclusionRange {
            channel_number: 45,
            start_khz: 662_000,
            end_khz: 670_000,
            reason: "本地数字电视".to_string(),
        },
    ]
}

fn make_sample_scan() -> Vec<SpectrumScanPoint> {
    let mut points = Vec::new();
    let mut freq = 470_000u32;
    while freq <= 698_000 {
        let noise = if (510_000..=516_000).contains(&freq) || (640_000..=646_000).contains(&freq) {
            -70.0
        } else {
            -102.0
        };
        points.push(SpectrumScanPoint {
            freq_khz: freq,
            noise_floor_dbm: noise,
        });
        freq += 2_000;
    }
    points
}

fn make_32_channel_requests() -> Vec<CoordinationRequest> {
    let classes = [
        RfDeviceClass::HandheldMic,
        RfDeviceClass::BodypackLav,
        RfDeviceClass::InEarMonitor,
        RfDeviceClass::IntercomBeltpack,
    ];
    let mut requests = Vec::with_capacity(32);
    for idx in 0..32usize {
        requests.push(CoordinationRequest {
            channel_id: format!("ch_{:02}", idx + 1),
            label: format!("通道 {:02}", idx + 1),
            device_class: classes[idx % classes.len()],
            band_id: "uhf_main".to_string(),
            min_carrier_spacing_khz: 350,
            imd_2tx_guard_khz: 100,
            imd_3tx_guard_khz: 25,
            priority: (32 - idx) as u8,
            locked_freq_khz: None,
        });
    }
    requests
}

#[test]
fn solve_32_channels_zero_imd_and_tv_conflict() {
    let plan = RfSpectrumPlan {
        schema_version: RF_SPECTRUM_SCHEMA_VERSION,
        region: RegulatoryRegion::ChinaSrrc,
        max_noise_threshold_dbm: -88.0,
        bands: make_sample_band_map(),
        tv_exclusions: make_sample_tv_exclusions(),
        scan_points: make_sample_scan(),
        requests: make_32_channel_requests(),
        assigned: Vec::new(),
        backup_spares: Vec::new(),
        checksum_fnv1a_64: 0,
    };
    let solved = match solve_spectrum_coordination(&plan, 6) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(solved.assigned.len(), 32);
    assert_eq!(solved.backup_spares.len(), 6);

    for carrier in solved.assigned.iter().chain(solved.backup_spares.iter()) {
        assert!(carrier.freq_khz >= 470_000 && carrier.freq_khz <= 698_000);
        assert_eq!(carrier.freq_khz % RF_STEP_KHZ, 0);
        assert!(carrier.estimated_noise_dbm <= -88.0);
        for ex in &solved.tv_exclusions {
            assert!(carrier.freq_khz < ex.start_khz || carrier.freq_khz > ex.end_khz);
        }
    }

    let conflicts = validate_plan_conflicts(&solved);
    assert_eq!(conflicts.len(), 0);
    assert_eq!(occupied_tv_channels(&solved.tv_exclusions).len(), 6);
}

#[test]
fn imd_2tx_and_3tx_math_exactness() {
    let two_tx_carriers = vec![
        AssignedCarrier {
            channel_id: "tx1".to_string(),
            label: "甲".to_string(),
            device_class: RfDeviceClass::HandheldMic,
            freq_khz: 500_000,
            estimated_noise_dbm: -100.0,
            is_backup_spare: false,
        },
        AssignedCarrier {
            channel_id: "tx2".to_string(),
            label: "乙".to_string(),
            device_class: RfDeviceClass::HandheldMic,
            freq_khz: 502_000,
            estimated_noise_dbm: -100.0,
            is_backup_spare: false,
        },
        AssignedCarrier {
            channel_id: "rx_hit".to_string(),
            label: "受害".to_string(),
            device_class: RfDeviceClass::BodypackLav,
            freq_khz: 498_000,
            estimated_noise_dbm: -100.0,
            is_backup_spare: false,
        },
    ];
    let hits_2tx = compute_imd_products(&two_tx_carriers, 100, 0);
    assert_eq!(hits_2tx.len(), 2);
    assert!(hits_2tx.iter().any(|h| {
        h.order == ImdOrder::TwoTxThirdOrder
            && h.product_freq_khz == 498_000
            && h.victim_channel_id == "rx_hit"
            && h.delta_khz == 0
    }));
    assert!(hits_2tx.iter().any(|h| {
        h.order == ImdOrder::TwoTxThirdOrder
            && h.product_freq_khz == 502_000
            && h.victim_channel_id == "tx2"
            && h.delta_khz == 0
    }));

    let three_tx_carriers = vec![
        AssignedCarrier {
            channel_id: "a".to_string(),
            label: "甲".to_string(),
            device_class: RfDeviceClass::HandheldMic,
            freq_khz: 500_000,
            estimated_noise_dbm: -100.0,
            is_backup_spare: false,
        },
        AssignedCarrier {
            channel_id: "b".to_string(),
            label: "乙".to_string(),
            device_class: RfDeviceClass::HandheldMic,
            freq_khz: 505_000,
            estimated_noise_dbm: -100.0,
            is_backup_spare: false,
        },
        AssignedCarrier {
            channel_id: "c".to_string(),
            label: "丙".to_string(),
            device_class: RfDeviceClass::HandheldMic,
            freq_khz: 501_000,
            estimated_noise_dbm: -100.0,
            is_backup_spare: false,
        },
        AssignedCarrier {
            channel_id: "v".to_string(),
            label: "受害".to_string(),
            device_class: RfDeviceClass::InEarMonitor,
            freq_khz: 504_025,
            estimated_noise_dbm: -100.0,
            is_backup_spare: false,
        },
    ];
    let hits_3tx = compute_imd_products(&three_tx_carriers, 0, 25);
    assert!(hits_3tx.iter().any(|h| {
        h.order == ImdOrder::ThreeTxThirdOrder
            && h.product_freq_khz == 504_000
            && h.victim_channel_id == "v"
            && h.delta_khz == 25
    }));
    let miss_3tx = compute_imd_products(&three_tx_carriers, 0, 24);
    assert!(!miss_3tx.iter().any(|h| {
        h.order == ImdOrder::ThreeTxThirdOrder
            && h.product_freq_khz == 504_000
            && h.victim_channel_id == "v"
    }));
}

#[test]
fn spectrum_plan_canonical_json_and_checksum_roundtrip() {
    assert_eq!(RF_SPECTRUM_SCHEMA_KEY, "rf_spectrum_coord_model_v1");
    let bands = default_region_bands(RegulatoryRegion::ChinaSrrc);
    assert!(!bands.is_empty());
    let plan = RfSpectrumPlan {
        schema_version: RF_SPECTRUM_SCHEMA_VERSION,
        region: RegulatoryRegion::ChinaSrrc,
        max_noise_threshold_dbm: -88.0,
        bands: make_sample_band_map(),
        tv_exclusions: make_sample_tv_exclusions(),
        scan_points: make_sample_scan(),
        requests: make_32_channel_requests().into_iter().take(4).collect(),
        assigned: Vec::new(),
        backup_spares: Vec::new(),
        checksum_fnv1a_64: 0,
    };
    let solved = match solve_spectrum_coordination(&plan, 2) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let json1 = match serialize_rf_spectrum_plan(&solved) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let roundtrip = match deserialize_rf_spectrum_plan(&json1) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let json2 = match serialize_rf_spectrum_plan(&roundtrip) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(json1, json2);
    assert_eq!(
        compute_plan_checksum(&roundtrip),
        roundtrip.checksum_fnv1a_64
    );

    let tampered = json1.replacen("\"ChinaSrrc\"", "\"EuEtsi\"", 1);
    let err = deserialize_rf_spectrum_plan(&tampered);
    assert!(matches!(err, Err(RfSpectrumError::ChecksumMismatch { .. })));
}

#[test]
fn error_paths_and_region_defaults() {
    assert!(!default_region_bands(RegulatoryRegion::UsFcc).is_empty());
    assert!(!default_region_bands(RegulatoryRegion::EuEtsi).is_empty());
    assert!(default_region_bands(RegulatoryRegion::Custom).is_empty());

    let mut bad_band = BTreeMap::new();
    bad_band.insert(
        "bad".to_string(),
        FrequencyBandKhz {
            id: "bad".to_string(),
            start_khz: 600_000,
            end_khz: 500_000,
            tv_channel_width_khz: 8_000,
        },
    );
    let bad_plan = RfSpectrumPlan {
        schema_version: RF_SPECTRUM_SCHEMA_VERSION,
        region: RegulatoryRegion::Custom,
        max_noise_threshold_dbm: -90.0,
        bands: bad_band,
        tv_exclusions: Vec::new(),
        scan_points: Vec::new(),
        requests: Vec::new(),
        assigned: Vec::new(),
        backup_spares: Vec::new(),
        checksum_fnv1a_64: 0,
    };
    assert!(matches!(
        solve_spectrum_coordination(&bad_plan, 0),
        Err(RfSpectrumError::InvalidBandRange { .. })
    ));

    let bad_scan_plan = RfSpectrumPlan {
        schema_version: RF_SPECTRUM_SCHEMA_VERSION,
        region: RegulatoryRegion::ChinaSrrc,
        max_noise_threshold_dbm: -90.0,
        bands: make_sample_band_map(),
        tv_exclusions: Vec::new(),
        scan_points: vec![SpectrumScanPoint {
            freq_khz: 480_000,
            noise_floor_dbm: f32::NAN,
        }],
        requests: Vec::new(),
        assigned: Vec::new(),
        backup_spares: Vec::new(),
        checksum_fnv1a_64: 0,
    };
    assert!(matches!(
        solve_spectrum_coordination(&bad_scan_plan, 0),
        Err(RfSpectrumError::NonFiniteScanSample)
    ));

    let blocked_lock_plan = RfSpectrumPlan {
        schema_version: RF_SPECTRUM_SCHEMA_VERSION,
        region: RegulatoryRegion::ChinaSrrc,
        max_noise_threshold_dbm: -90.0,
        bands: make_sample_band_map(),
        tv_exclusions: make_sample_tv_exclusions(),
        scan_points: Vec::new(),
        requests: vec![CoordinationRequest {
            channel_id: "lock_1".to_string(),
            label: "锁定".to_string(),
            device_class: RfDeviceClass::HandheldMic,
            band_id: "uhf_main".to_string(),
            min_carrier_spacing_khz: 350,
            imd_2tx_guard_khz: 100,
            imd_3tx_guard_khz: 50,
            priority: 10,
            locked_freq_khz: Some(472_000),
        }],
        assigned: Vec::new(),
        backup_spares: Vec::new(),
        checksum_fnv1a_64: 0,
    };
    assert!(matches!(
        solve_spectrum_coordination(&blocked_lock_plan, 0),
        Err(RfSpectrumError::LockedFrequencyBlocked { .. })
    ));
}
