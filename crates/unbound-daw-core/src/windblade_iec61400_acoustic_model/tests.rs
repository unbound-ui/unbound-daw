use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use super::{
    IEC61400_BAND_COUNT, IEC61400_WIND_BIN_MAX_MS, IEC61400_WIND_BIN_MIN_MS, Iec61400Error,
    Iec61400MeasurementSite, TonalityVerdict, WINDBLADE_IEC61400_EXTRA_FIELD_KEY,
    WindBinAcousticRecord, WindbladeIec61400Profile, compute_apparent_sound_power_lwa,
    fnv1a_64_bytes,
};

fn make_sample_profile() -> WindbladeIec61400Profile {
    let mut bins = BTreeMap::new();
    let rec = WindBinAcousticRecord {
        wind_speed_bin_ms: 8,
        sample_count: 120,
        total_spl_dba: 62.5,
        background_spl_dba: 52.5,
        corrected_spl_dba: 62.041_199_826_559_25,
        apparent_sound_power_lwa_db: 105.031_899_9,
        third_octave_lwa_db: [72.5; IEC61400_BAND_COUNT],
        tonal_audibility_db: 1.5,
        tonality_verdict: TonalityVerdict::BelowAudibility,
    };
    bins.insert(8, rec);
    let mut profile = WindbladeIec61400Profile {
        schema_version: 1,
        site: Iec61400MeasurementSite {
            turbine_id: "WTG-01".to_string(),
            hub_height_m: 100.0,
            rotor_diameter_m: 120.0,
            slant_distance_m: 112.0,
            ground_plate_correction_db: 6.0,
            air_density_kg_m3: 1.225,
        },
        bins,
        checksum_fnv1a64: 0,
    };
    profile.recompute_checksum();
    profile
}

#[test]
fn apparent_sound_power_accuracy_and_background_correction() {
    let result = compute_apparent_sound_power_lwa(60.0, 50.0, 100.0, 6.0);
    assert!(result.is_ok());
    let Ok((corrected_spl, lwa)) = result else {
        return;
    };
    let expected_corrected = 10.0 * (10.0_f64.powf(6.0) - 10.0_f64.powf(5.0)).log10();
    let expected_lwa =
        expected_corrected + 10.0 * (4.0 * std::f64::consts::PI * 10000.0).log10() - 6.0;
    assert!((corrected_spl - expected_corrected).abs() <= 0.05);
    assert!((lwa - expected_lwa).abs() <= 0.05);
}

#[test]
fn rejects_insufficient_background_delta() {
    assert_eq!(
        compute_apparent_sound_power_lwa(52.9, 50.0, 100.0, 6.0),
        Err(Iec61400Error::BackgroundDeltaInsufficient)
    );
    assert_eq!(
        compute_apparent_sound_power_lwa(50.0, 50.0, 100.0, 6.0),
        Err(Iec61400Error::BackgroundDeltaInsufficient)
    );
    assert_eq!(
        compute_apparent_sound_power_lwa(f64::NAN, 50.0, 100.0, 6.0),
        Err(Iec61400Error::BackgroundDeltaInsufficient)
    );
    assert!(compute_apparent_sound_power_lwa(53.0, 50.0, 100.0, 6.0).is_ok());
}

#[test]
fn rejects_invalid_geometry_and_ground_plate_correction() {
    assert_eq!(
        compute_apparent_sound_power_lwa(60.0, 50.0, 0.0, 6.0),
        Err(Iec61400Error::InvalidSlantDistanceMeters)
    );
    assert_eq!(
        compute_apparent_sound_power_lwa(60.0, 50.0, -5.0, 6.0),
        Err(Iec61400Error::InvalidSlantDistanceMeters)
    );
    assert_eq!(
        compute_apparent_sound_power_lwa(60.0, 50.0, f64::INFINITY, 6.0),
        Err(Iec61400Error::InvalidSlantDistanceMeters)
    );
    assert_eq!(
        compute_apparent_sound_power_lwa(60.0, 50.0, 100.0, 12.1),
        Err(Iec61400Error::InvalidGroundPlateCorrection)
    );
    assert_eq!(
        compute_apparent_sound_power_lwa(60.0, 50.0, 100.0, -12.1),
        Err(Iec61400Error::InvalidGroundPlateCorrection)
    );
    assert_eq!(
        compute_apparent_sound_power_lwa(60.0, 50.0, 100.0, f64::NAN),
        Err(Iec61400Error::InvalidGroundPlateCorrection)
    );
}

#[test]
fn fnv1a_checksum_verifies_and_detects_single_bit_tamper() {
    let base_hash = fnv1a_64_bytes(b"windblade-iec61400");
    assert_eq!(base_hash, fnv1a_64_bytes(b"windblade-iec61400"));
    assert_ne!(base_hash, fnv1a_64_bytes(b"windblade-iec61401"));

    let profile = make_sample_profile();
    assert!(profile.verify_checksum().is_ok());

    let mut tampered_sum = profile.clone();
    tampered_sum.checksum_fnv1a64 ^= 1;
    assert!(matches!(
        tampered_sum.verify_checksum(),
        Err(Iec61400Error::ChecksumMismatch { .. })
    ));

    let mut tampered_lwa = profile.clone();
    if let Some(rec) = tampered_lwa.bins.get_mut(&8) {
        rec.apparent_sound_power_lwa_db =
            f64::from_bits(rec.apparent_sound_power_lwa_db.to_bits() ^ 1);
    }
    assert!(matches!(
        tampered_lwa.verify_checksum(),
        Err(Iec61400Error::ChecksumMismatch { .. })
    ));

    let mut tampered_tonal = profile;
    if let Some(rec) = tampered_tonal.bins.get_mut(&8) {
        rec.tonal_audibility_db = f64::from_bits(rec.tonal_audibility_db.to_bits() ^ 1);
    }
    assert!(matches!(
        tampered_tonal.verify_checksum(),
        Err(Iec61400Error::ChecksumMismatch { .. })
    ));
}

#[test]
fn extra_fields_and_error_messages_match_contract() {
    assert_eq!(IEC61400_BAND_COUNT, 27);
    assert_eq!(IEC61400_WIND_BIN_MIN_MS, 3);
    assert_eq!(IEC61400_WIND_BIN_MAX_MS, 12);
    assert!(TonalityVerdict::BelowAudibility < TonalityVerdict::Marginal);
    assert!(TonalityVerdict::Marginal < TonalityVerdict::AudiblePenaltyRequired);

    let profile = make_sample_profile();
    let mut extra = BTreeMap::new();
    profile.insert_to_extra_fields(&mut extra);
    let expected = format!("v=1;id=WTG-01;bins=1;sum={:016x}", profile.checksum_fnv1a64);
    assert_eq!(
        extra.get(WINDBLADE_IEC61400_EXTRA_FIELD_KEY),
        Some(&expected)
    );

    let errors = [
        Iec61400Error::InvalidSampleRateHz(0),
        Iec61400Error::InvalidWindSpeedBin(2),
        Iec61400Error::InvalidSlantDistanceMeters,
        Iec61400Error::InvalidGroundPlateCorrection,
        Iec61400Error::BackgroundDeltaInsufficient,
        Iec61400Error::BandCountMismatch {
            expected: 27,
            actual: 10,
        },
        Iec61400Error::ChecksumMismatch {
            expected: 1,
            actual: 2,
        },
    ];
    for err in errors {
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert!(
            msg.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("windblade_iec61400_acoustic_model");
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
        ["trans", "mute"].concat(),
        ["Hash", "Map"].concat(),
        ["Hash", "Set"].concat(),
        ["un", "wrap("].concat(),
        ["ex", "pect("].concat(),
        ["pa", "nic!"].concat(),
        ["to", "do!"].concat(),
        ["unimple", "mented!"].concat(),
        ["Draw2dColor", "::Rgba"].concat(),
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
                "命中禁用片段: {} in {}",
                token,
                path.display()
            );
        }
        for word in content.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_') {
            assert_ne!(word, banned_word.as_str(), "命中保留字: {}", path.display());
        }
        checked_files += 1;
    }
    assert!(checked_files >= 4);
}
