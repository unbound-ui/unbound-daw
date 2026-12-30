use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::rf_spectrum_coord_model::serialize::{
    compute_plan_checksum, deserialize_rf_spectrum_plan, serialize_rf_spectrum_plan,
};
use crate::rf_spectrum_coord_model::solver::{
    compute_imd_products, default_region_bands, occupied_tv_channels, solve_spectrum_coordination,
    validate_plan_conflicts,
};
use crate::rf_spectrum_coord_model::types::{
    AssignedCarrier, CoordinationRequest, FrequencyBandKhz, ImdOrder, RF_SPECTRUM_SCHEMA_KEY,
    RF_SPECTRUM_SCHEMA_VERSION, RF_STEP_KHZ, RegulatoryRegion, RfDeviceClass, RfSpectrumError,
    RfSpectrumPlan, SpectrumScanPoint, TvExclusionRange,
};

fn build_sample_plan() -> RfSpectrumPlan {
    let mut bands = BTreeMap::new();
    bands.insert(
        "uhf_470_698".to_string(),
        FrequencyBandKhz {
            id: "uhf_470_698".to_string(),
            start_khz: 470_000,
            end_khz: 698_000,
            tv_channel_width_khz: 8_000,
        },
    );

    let tv_exclusions = vec![
        TvExclusionRange {
            channel_number: 13,
            start_khz: 470_000,
            end_khz: 478_000,
            reason: "数字电视主台".to_string(),
        },
        TvExclusionRange {
            channel_number: 18,
            start_khz: 510_000,
            end_khz: 518_000,
            reason: "数字电视转播".to_string(),
        },
        TvExclusionRange {
            channel_number: 22,
            start_khz: 542_000,
            end_khz: 550_000,
            reason: "地方广播通道".to_string(),
        },
        TvExclusionRange {
            channel_number: 27,
            start_khz: 582_000,
            end_khz: 590_000,
            reason: "公共应急频道".to_string(),
        },
        TvExclusionRange {
            channel_number: 31,
            start_khz: 614_000,
            end_khz: 622_000,
            reason: "广电数字复用".to_string(),
        },
        TvExclusionRange {
            channel_number: 36,
            start_khz: 654_000,
            end_khz: 662_000,
            reason: "数字电视补点".to_string(),
        },
    ];

    let scan_points = vec![
        SpectrumScanPoint {
            freq_khz: 470_000,
            noise_floor_dbm: -102.0,
        },
        SpectrumScanPoint {
            freq_khz: 530_000,
            noise_floor_dbm: -99.0,
        },
        SpectrumScanPoint {
            freq_khz: 532_000,
            noise_floor_dbm: -72.0,
        },
        SpectrumScanPoint {
            freq_khz: 534_000,
            noise_floor_dbm: -101.0,
        },
        SpectrumScanPoint {
            freq_khz: 640_000,
            noise_floor_dbm: -98.0,
        },
        SpectrumScanPoint {
            freq_khz: 642_000,
            noise_floor_dbm: -68.0,
        },
        SpectrumScanPoint {
            freq_khz: 644_000,
            noise_floor_dbm: -100.0,
        },
        SpectrumScanPoint {
            freq_khz: 698_000,
            noise_floor_dbm: -103.0,
        },
    ];

    let mut requests = Vec::new();
    for idx in 0..32 {
        let device_class = match idx % 4 {
            0 => RfDeviceClass::HandheldMic,
            1 => RfDeviceClass::BodypackLav,
            2 => RfDeviceClass::InEarMonitor,
            _ => RfDeviceClass::IntercomBeltpack,
        };
        requests.push(CoordinationRequest {
            channel_id: format!("CH-{:02}", idx + 1),
            label: format!("无线通道 {:02}", idx + 1),
            device_class,
            band_id: "uhf_470_698".to_string(),
            min_carrier_spacing_khz: 300,
            imd_2tx_guard_khz: 100,
            imd_3tx_guard_khz: 50,
            priority: (32 - idx) as u8,
            locked_freq_khz: None,
        });
    }

    RfSpectrumPlan {
        schema_version: RF_SPECTRUM_SCHEMA_VERSION,
        region: RegulatoryRegion::ChinaSrrc,
        max_noise_threshold_dbm: -88.0,
        bands,
        tv_exclusions,
        scan_points,
        requests,
        assigned: Vec::new(),
        backup_spares: Vec::new(),
        checksum_fnv1a_64: 0,
    }
}

#[test]
fn solve_32_channels_zero_imd_and_tv_conflict() {
    assert_eq!(RF_SPECTRUM_SCHEMA_KEY, "rf_spectrum_coord_model_v1");
    assert_eq!(RF_STEP_KHZ, 25);

    let base = build_sample_plan();
    let tv_set = occupied_tv_channels(&base.tv_exclusions);
    assert_eq!(tv_set.len(), 6);
    assert!(tv_set.contains(&13));
    assert!(tv_set.contains(&36));

    let solved_result = solve_spectrum_coordination(&base, 6);
    assert!(solved_result.is_ok());
    let Ok(solved) = solved_result else {
        return;
    };

    assert_eq!(solved.assigned.len(), 32);
    assert_eq!(solved.backup_spares.len(), 6);
    assert!(solved.backup_spares.iter().all(|c| c.is_backup_spare));

    let all_carriers: Vec<&AssignedCarrier> = solved
        .assigned
        .iter()
        .chain(solved.backup_spares.iter())
        .collect();
    for carrier in &all_carriers {
        assert!(carrier.freq_khz >= 470_000 && carrier.freq_khz <= 698_000);
        assert!(carrier.estimated_noise_dbm <= -88.0);
        for ex in &solved.tv_exclusions {
            assert!(
                carrier.freq_khz < ex.start_khz || carrier.freq_khz > ex.end_khz,
                "carrier {} hit tv exclusion {}",
                carrier.channel_id,
                ex.channel_number
            );
        }
    }

    let conflicts = validate_plan_conflicts(&solved);
    assert!(conflicts.is_empty());
    assert_eq!(solved.checksum_fnv1a_64, compute_plan_checksum(&solved));
}

#[test]
fn imd_2tx_and_3tx_math_exactness() {
    let two_tx = vec![
        AssignedCarrier {
            channel_id: "A".to_string(),
            label: "甲".to_string(),
            device_class: RfDeviceClass::HandheldMic,
            freq_khz: 500_000,
            estimated_noise_dbm: -100.0,
            is_backup_spare: false,
        },
        AssignedCarrier {
            channel_id: "B".to_string(),
            label: "乙".to_string(),
            device_class: RfDeviceClass::HandheldMic,
            freq_khz: 501_000,
            estimated_noise_dbm: -100.0,
            is_backup_spare: false,
        },
        AssignedCarrier {
            channel_id: "V2".to_string(),
            label: "丙".to_string(),
            device_class: RfDeviceClass::BodypackLav,
            freq_khz: 499_000,
            estimated_noise_dbm: -100.0,
            is_backup_spare: false,
        },
    ];
    let hit_2tx = compute_imd_products(&two_tx, 0, 0);
    assert!(hit_2tx.iter().any(|c| {
        c.order == ImdOrder::TwoTxThirdOrder
            && c.product_freq_khz == 499_000
            && c.victim_channel_id == "V2"
            && c.delta_khz == 0
    }));

    let mut boundary_2tx = two_tx.clone();
    boundary_2tx[2].freq_khz = 499_100;
    assert!(
        compute_imd_products(&boundary_2tx, 100, 0)
            .iter()
            .any(|c| c.order == ImdOrder::TwoTxThirdOrder && c.delta_khz == 100)
    );
    assert!(
        compute_imd_products(&boundary_2tx, 99, 0)
            .iter()
            .all(|c| c.order != ImdOrder::TwoTxThirdOrder || c.victim_channel_id != "V2")
    );

    let three_tx = vec![
        AssignedCarrier {
            channel_id: "C1".to_string(),
            label: "一".to_string(),
            device_class: RfDeviceClass::HandheldMic,
            freq_khz: 500_000,
            estimated_noise_dbm: -100.0,
            is_backup_spare: false,
        },
        AssignedCarrier {
            channel_id: "C2".to_string(),
            label: "二".to_string(),
            device_class: RfDeviceClass::HandheldMic,
            freq_khz: 502_500,
            estimated_noise_dbm: -100.0,
            is_backup_spare: false,
        },
        AssignedCarrier {
            channel_id: "C3".to_string(),
            label: "三".to_string(),
            device_class: RfDeviceClass::HandheldMic,
            freq_khz: 501_000,
            estimated_noise_dbm: -100.0,
            is_backup_spare: false,
        },
        AssignedCarrier {
            channel_id: "V3".to_string(),
            label: "四".to_string(),
            device_class: RfDeviceClass::InEarMonitor,
            freq_khz: 501_500,
            estimated_noise_dbm: -100.0,
            is_backup_spare: false,
        },
    ];
    let hit_3tx = compute_imd_products(&three_tx, 0, 0);
    assert!(hit_3tx.iter().any(|c| {
        c.order == ImdOrder::ThreeTxThirdOrder
            && c.product_freq_khz == 501_500
            && c.victim_channel_id == "V3"
            && c.delta_khz == 0
    }));

    let mut boundary_3tx = three_tx.clone();
    boundary_3tx[3].freq_khz = 501_550;
    assert!(
        compute_imd_products(&boundary_3tx, 0, 50)
            .iter()
            .any(|c| c.order == ImdOrder::ThreeTxThirdOrder && c.delta_khz == 50)
    );
    assert!(
        compute_imd_products(&boundary_3tx, 0, 49)
            .iter()
            .all(|c| c.order != ImdOrder::ThreeTxThirdOrder || c.victim_channel_id != "V3")
    );
}

#[test]
fn spectrum_plan_canonical_json_and_checksum_roundtrip() {
    let base = build_sample_plan();
    let solved_result = solve_spectrum_coordination(&base, 4);
    assert!(solved_result.is_ok());
    let Ok(solved) = solved_result else {
        return;
    };

    let json_first = serialize_rf_spectrum_plan(&solved);
    assert!(json_first.is_ok());
    let Ok(raw_first) = json_first else {
        return;
    };

    let restored_result = deserialize_rf_spectrum_plan(&raw_first);
    assert!(restored_result.is_ok());
    let Ok(restored) = restored_result else {
        return;
    };
    assert_eq!(restored, solved);

    let json_second = serialize_rf_spectrum_plan(&restored);
    assert!(json_second.is_ok());
    let Ok(raw_second) = json_second else {
        return;
    };
    assert_eq!(raw_first, raw_second);

    let tampered = raw_first.replacen("CH-01", "CH-09", 1);
    let err = deserialize_rf_spectrum_plan(&tampered);
    assert!(matches!(err, Err(RfSpectrumError::ChecksumMismatch { .. })));
}

#[test]
fn region_bands_and_error_guards() {
    assert!(!default_region_bands(RegulatoryRegion::ChinaSrrc).is_empty());
    assert!(!default_region_bands(RegulatoryRegion::UsFcc).is_empty());
    assert!(!default_region_bands(RegulatoryRegion::EuEtsi).is_empty());
    assert!(default_region_bands(RegulatoryRegion::Custom).is_empty());

    let mut invalid_band_plan = build_sample_plan();
    invalid_band_plan.bands.insert(
        "bad".to_string(),
        FrequencyBandKhz {
            id: "bad".to_string(),
            start_khz: 600_000,
            end_khz: 500_000,
            tv_channel_width_khz: 8_000,
        },
    );
    assert!(matches!(
        solve_spectrum_coordination(&invalid_band_plan, 0),
        Err(RfSpectrumError::InvalidBandRange { .. })
    ));

    let mut non_finite = build_sample_plan();
    non_finite.scan_points.push(SpectrumScanPoint {
        freq_khz: 550_000,
        noise_floor_dbm: f32::NAN,
    });
    assert!(matches!(
        solve_spectrum_coordination(&non_finite, 0),
        Err(RfSpectrumError::NonFiniteScanSample)
    ));

    let mut unknown_band = build_sample_plan();
    unknown_band.requests[0].band_id = "missing_band".to_string();
    assert!(matches!(
        solve_spectrum_coordination(&unknown_band, 0),
        Err(RfSpectrumError::UnknownBand { .. })
    ));

    let mut locked_blocked = build_sample_plan();
    locked_blocked.requests[0].locked_freq_khz = Some(472_000);
    assert!(matches!(
        solve_spectrum_coordination(&locked_blocked, 0),
        Err(RfSpectrumError::LockedFrequencyBlocked { .. })
    ));
}

fn contains_word(haystack: &str, needle: &str) -> bool {
    let bytes = haystack.as_bytes();
    let nbytes = needle.as_bytes();
    if nbytes.is_empty() || nbytes.len() > bytes.len() {
        return false;
    }
    let mut i = 0;
    while i + nbytes.len() <= bytes.len() {
        if &bytes[i..i + nbytes.len()] == nbytes {
            let left_ok = i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
            let right = i + nbytes.len();
            let right_ok = right == bytes.len()
                || !(bytes[right].is_ascii_alphanumeric() || bytes[right] == b'_');
            if left_ok && right_ok {
                return true;
            }
        }
        i += 1;
    }
    false
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("rf_spectrum_coord_model");
    let files = [
        "mod.rs",
        "types.rs",
        "solver.rs",
        "serialize.rs",
        "tests.rs",
    ];
    let forbidden_tokens = [
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("un", "wrap"),
        concat!("pa", "nic!"),
        concat!("to", "do!"),
        concat!("unimple", "mented!"),
        concat!("Draw2dColor::", "Rgba"),
    ];
    let slash_slash = concat!("/", "/");
    let slash_star = concat!("/", "*");
    let gen_kw = concat!("g", "en");
    let expect_kw = concat!("ex", "pect");

    for file in files {
        let path = dir.join(file);
        let content_res = fs::read_to_string(&path);
        assert!(content_res.is_ok());
        let Ok(content) = content_res else {
            continue;
        };
        assert!(!content.contains(slash_slash), "comment found in {}", file);
        assert!(
            !content.contains(slash_star),
            "block comment found in {}",
            file
        );
        assert!(
            !contains_word(&content, gen_kw),
            "reserved kw found in {}",
            file
        );
        assert!(
            !contains_word(&content, expect_kw),
            "forbidden token {} found in {}",
            expect_kw,
            file
        );
        for token in forbidden_tokens {
            assert!(
                !content.contains(token),
                "forbidden token {} found in {}",
                token,
                file
            );
        }
    }

    let types_res = fs::read_to_string(dir.join("types.rs"));
    assert!(types_res.is_ok());
    let Ok(types_src) = types_res else {
        return;
    };
    let error_attr = concat!("#[", "error(\"");
    let mut rest = types_src.as_str();
    let mut count = 0usize;
    while let Some(pos) = rest.find(error_attr) {
        let after = &rest[pos + error_attr.len()..];
        if let Some(end) = after.find("\")]") {
            let msg = &after[..end];
            assert!(msg.chars().any(|ch| ch > '\u{007f}'));
            count += 1;
            rest = &after[end + 3..];
        } else {
            break;
        }
    }
    assert_eq!(count, 7);
}
