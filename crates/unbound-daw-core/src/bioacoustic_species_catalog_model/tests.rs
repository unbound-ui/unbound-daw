use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use super::{
    BIOACOUSTIC_CATALOG_EXTRA_FIELD_KEY, BIOACOUSTIC_CATALOG_SCHEMA_VERSION,
    BioacousticSpeciesCatalog, ConservationStatus, MonitoringSiteProfile, SpeciesCallRecord,
    SpeciesVocalSignature, TaxonClass, VerificationState, fnv1a_64,
};

fn sample_bird() -> SpeciesVocalSignature {
    let mut tags = BTreeSet::new();
    tags.insert(String::from("晨鸣"));
    tags.insert(String::from("森林"));
    SpeciesVocalSignature {
        species_id: String::from("sp-bird-01"),
        scientific_name: String::from("Turdus merula"),
        common_name_zh: String::from("乌鸫"),
        taxon_class: TaxonClass::Bird,
        conservation_status: ConservationStatus::LeastConcern,
        min_freq_hz: 1800.0,
        max_freq_hz: 5200.0,
        peak_freq_hz: 3200.0,
        min_duration_ms: 250,
        max_duration_ms: 4200,
        min_snr_db: 8.5,
        tags,
    }
}

fn sample_amphibian() -> SpeciesVocalSignature {
    SpeciesVocalSignature {
        species_id: String::from("sp-amp-01"),
        scientific_name: String::from("Rhacophorus omeimontis"),
        common_name_zh: String::from("峨眉树蛙"),
        taxon_class: TaxonClass::Amphibian,
        conservation_status: ConservationStatus::Vulnerable,
        min_freq_hz: 900.0,
        max_freq_hz: 2600.0,
        peak_freq_hz: 1750.0,
        min_duration_ms: 120,
        max_duration_ms: 900,
        min_snr_db: 6.0,
        tags: BTreeSet::new(),
    }
}

fn sample_site() -> MonitoringSiteProfile {
    MonitoringSiteProfile {
        site_id: String::from("site-01"),
        site_name_zh: String::from("云雾林一号样点"),
        latitude_deg: 29.56321,
        longitude_deg: 103.42891,
        elevation_m: 1420.5,
        habitat_zh: String::from("亚热带常绿阔叶林"),
        mic_sensitivity_dbfs_per_pa: -28.0,
        sample_rate_hz: 48_000,
    }
}

fn sample_record() -> SpeciesCallRecord {
    SpeciesCallRecord {
        record_id: 1,
        site_id: String::from("site-01"),
        species_id: String::from("sp-bird-01"),
        start_timestamp_ms: 1_767_168_000_000,
        duration_ms: 1250,
        peak_freq_hz: 3180.0,
        snr_db: 14.2,
        confidence: 0.93,
        state: VerificationState::PendingReview,
        reviewer_note_zh: String::new(),
    }
}

fn build_populated_catalog() -> BioacousticSpeciesCatalog {
    let mut catalog = BioacousticSpeciesCatalog::new();
    let res_bird = catalog.upsert_species(sample_bird());
    assert!(res_bird.is_ok());
    let res_amp = catalog.upsert_species(sample_amphibian());
    assert!(res_amp.is_ok());
    let res_site = catalog.upsert_site(sample_site());
    assert!(res_site.is_ok());
    let res_rec = catalog.append_call_record(sample_record());
    assert!(res_rec.is_ok());
    catalog
}

#[test]
fn catalog_validation_and_checksum() {
    assert_eq!(BIOACOUSTIC_CATALOG_SCHEMA_VERSION, 1);
    assert_eq!(
        BIOACOUSTIC_CATALOG_EXTRA_FIELD_KEY,
        "bioacoustic.species_catalog.v1"
    );

    let mut catalog = BioacousticSpeciesCatalog::new();
    let mut bad_freq = sample_bird();
    bad_freq.min_freq_hz = 4000.0;
    bad_freq.max_freq_hz = 3000.0;
    let err_freq = catalog.upsert_species(bad_freq);
    assert!(err_freq.is_err());
    if let Err(err) = err_freq {
        assert_eq!(err.code, "INVALID_FREQ_RANGE");
        assert!(!err.message_zh.is_empty());
    }

    let ok_bird = catalog.upsert_species(sample_bird());
    assert!(ok_bird.is_ok());

    let missing_site = catalog.append_call_record(sample_record());
    assert!(missing_site.is_err());
    if let Err(err) = missing_site {
        assert_eq!(err.code, "MISSING_SITE_REF");
        assert!(err.message_zh.contains("样点"));
    }

    let ok_site = catalog.upsert_site(sample_site());
    assert!(ok_site.is_ok());
    let ok_rec = catalog.append_call_record(sample_record());
    assert!(ok_rec.is_ok());

    let dup_rec = catalog.append_call_record(sample_record());
    assert!(dup_rec.is_err());

    let update_ok = catalog.update_verification(
        1,
        VerificationState::Confirmed,
        String::from("人工复核确认为乌鸫典型鸣唱"),
    );
    assert!(update_ok.is_ok());
    assert!(
        catalog
            .update_verification(999, VerificationState::Rejected, String::from("不存在"))
            .is_err()
    );

    let digest_a = catalog.canonical_digest_bytes();
    let digest_b = catalog.canonical_digest_bytes();
    assert_eq!(digest_a, digest_b);
    assert_eq!(fnv1a_64(&digest_a), fnv1a_64(&digest_b));
    assert_eq!(catalog.recompute_checksum(), fnv1a_64(&digest_a));

    let _ = catalog.upsert_species(sample_amphibian());
    let counts = catalog.count_by_taxon();
    assert_eq!(counts.get(&TaxonClass::Bird), Some(&1));
    assert_eq!(counts.get(&TaxonClass::Amphibian), Some(&1));
    assert_eq!(counts.get(&TaxonClass::Mammal), None);
}

#[test]
fn catalog_extra_fields_roundtrip() {
    let mut catalog = build_populated_catalog();
    let encoded_res = catalog.to_extra_field_payload();
    assert!(encoded_res.is_ok());
    let Ok(payload) = encoded_res else {
        return;
    };

    let decoded_res = BioacousticSpeciesCatalog::from_extra_field_payload(&payload);
    assert!(decoded_res.is_ok());
    let Ok(decoded) = decoded_res else {
        return;
    };
    assert_eq!(decoded, catalog);

    let bytes = payload.as_bytes();
    for idx in 0..bytes.len() {
        let mut tampered = bytes.to_vec();
        let original = tampered[idx];
        tampered[idx] = if original == b'a' {
            b'b'
        } else if original == b'0' {
            b'1'
        } else if original == b'S' {
            b'X'
        } else if original == b'\n' {
            b' '
        } else if original == b'|' {
            b'/'
        } else {
            b'0'
        };
        if tampered[idx] == original {
            tampered[idx] = b'z';
        }
        if let Ok(tampered_str) = String::from_utf8(tampered) {
            assert!(
                BioacousticSpeciesCatalog::from_extra_field_payload(&tampered_str).is_err(),
                "篡改字节索引 {idx} 应被拒绝"
            );
        }
    }

    let mut empty = BioacousticSpeciesCatalog::new();
    let empty_encoded = empty.to_extra_field_payload();
    assert!(empty_encoded.is_ok());
    if let Ok(empty_payload) = empty_encoded {
        let empty_decoded = BioacousticSpeciesCatalog::from_extra_field_payload(&empty_payload);
        assert_eq!(empty_decoded, Ok(empty));
    }
}

fn is_ident_char(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn contains_standalone_word(haystack: &str, needle: &str) -> bool {
    let h = haystack.as_bytes();
    let n = needle.as_bytes();
    if n.is_empty() || h.len() < n.len() {
        return false;
    }
    let mut i = 0usize;
    while i + n.len() <= h.len() {
        if &h[i..i + n.len()] == n {
            let left_ok = i == 0 || !is_ident_char(h[i - 1]);
            let right_ok = i + n.len() == h.len() || !is_ident_char(h[i + n.len()]);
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
        .join("bioacoustic_species_catalog_model");
    let entries_res = fs::read_dir(&dir);
    assert!(entries_res.is_ok());
    let Ok(entries) = entries_res else {
        return;
    };

    let line_comment = ["/", "/"].concat();
    let block_open = ["/", "*"].concat();
    let block_close = ["*", "/"].concat();
    let banned_tokens = [
        line_comment,
        block_open,
        block_close,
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
    ];
    let banned_word = ["g", "en"].concat();

    let mut checked_files = 0usize;
    for entry_res in entries {
        assert!(entry_res.is_ok());
        let Ok(entry) = entry_res else {
            continue;
        };
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        let content_res = fs::read_to_string(&path);
        assert!(content_res.is_ok());
        let Ok(content) = content_res else {
            continue;
        };
        for token in &banned_tokens {
            assert!(
                !content.contains(token.as_str()),
                "文件 {} 命中禁用标记 {}",
                path.display(),
                token
            );
        }
        assert!(
            !contains_standalone_word(&content, &banned_word),
            "文件 {} 命中保留字标识符 {}",
            path.display(),
            banned_word
        );
        checked_files += 1;
    }
    assert!(checked_files >= 4);
}
