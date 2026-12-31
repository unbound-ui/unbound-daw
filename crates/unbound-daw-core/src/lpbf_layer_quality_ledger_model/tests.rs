use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use super::{
    DefectEventCategory, LPBF_LEDGER_EXTRA_FIELD_KEY, LayerDefectIncident, LayerDisposition,
    LpbfLayerQualityLedger, LpbfLedgerError, MAX_LEDGER_LAYERS, fnv1a_64,
};

#[test]
fn ledger_hash_chain_tamper_detection() -> Result<(), LpbfLedgerError> {
    let mut ledger = LpbfLayerQualityLedger::new("BUILD-TI64-001".to_owned(), 99.5)?;
    for idx in 1..=64_u32 {
        ledger.append_layer(idx, idx as f32 * 0.03, 99.7, 0, 0, 0, 0)?;
    }
    assert_eq!(ledger.verify_chain(), Ok(()));

    if let Some(target_record) = ledger.layers.get_mut(&17) {
        target_record.keyhole_porosity_count = 3;
    }
    assert_eq!(
        ledger.verify_chain(),
        Err(LpbfLedgerError::ChainIntegrityBroken)
    );
    Ok(())
}

#[test]
fn ledger_extra_fields_roundtrip_and_summary() -> Result<(), LpbfLedgerError> {
    let mut ledger = LpbfLayerQualityLedger::new("BUILD-IN718-042".to_owned(), 99.5)?;
    ledger.append_layer(1, 0.03, 99.8, 0, 0, 0, 0)?;
    ledger.append_layer(2, 0.06, 99.6, 0, 0, 1, 0)?;
    ledger.append_layer(3, 0.09, 99.2, 1, 0, 2, 0)?;
    ledger.append_layer(4, 0.12, 99.7, 0, 0, 0, 1)?;
    ledger.append_incident(LayerDefectIncident {
        incident_seq: 1,
        layer_index: 4,
        category: DefectEventCategory::RecoaterBladeImpact,
        severity_score_0_to_100: 88,
        x_mm: 42.5,
        y_mm: 18.25,
        peak_keyhole_ratio: 0.72,
        spatter_count: 6,
    })?;

    let mut extra_fields: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    ledger.save_to_extra_fields(&mut extra_fields)?;
    assert!(extra_fields.contains_key(LPBF_LEDGER_EXTRA_FIELD_KEY));

    let reloaded = LpbfLayerQualityLedger::load_from_extra_fields(&extra_fields)?;
    assert_eq!(reloaded, Some(ledger.clone()));

    let summary = ledger.summarize();
    assert_eq!(summary.total_layers_recorded, 4);
    assert_eq!(summary.pass_layers, 2);
    assert_eq!(summary.hold_layers, 1);
    assert_eq!(summary.paused_or_scrap_layers, 1);
    assert!((summary.mean_estimated_density_pct - 99.575).abs() < 1e-4);
    assert!((summary.min_estimated_density_pct - 99.2).abs() < 1e-4);
    assert!(!summary.overall_release_approved);

    let mut clean_ledger = LpbfLayerQualityLedger::new("BUILD-CLEAN-001".to_owned(), 99.5)?;
    let first = clean_ledger.append_layer(1, 0.03, 99.8, 0, 0, 0, 0)?;
    assert_eq!(first.disposition, LayerDisposition::PassNominal);
    clean_ledger.append_layer(2, 0.06, 99.6, 0, 0, 0, 0)?;
    let clean_summary = clean_ledger.summarize();
    assert!(clean_summary.overall_release_approved);
    assert_eq!(fnv1a_64(b"lpbf-chain"), fnv1a_64(b"lpbf-chain"));
    Ok(())
}

#[test]
fn non_monotonic_layer_and_capacity_guard() -> Result<(), LpbfLedgerError> {
    assert_eq!(
        LpbfLayerQualityLedger::new("BAD-LOW".to_owned(), -0.1),
        Err(LpbfLedgerError::InvalidDensityRange)
    );
    assert_eq!(
        LpbfLayerQualityLedger::new("BAD-HIGH".to_owned(), 100.1),
        Err(LpbfLedgerError::InvalidDensityRange)
    );
    assert_eq!(
        LpbfLayerQualityLedger::new("BAD-NAN".to_owned(), f32::NAN),
        Err(LpbfLedgerError::InvalidDensityRange)
    );

    let mut ledger = LpbfLayerQualityLedger::new("BUILD-GUARD".to_owned(), 99.5)?;
    ledger.append_layer(10, 0.30, 99.8, 0, 0, 0, 0)?;
    assert_eq!(
        ledger.append_layer(10, 0.30, 99.8, 0, 0, 0, 0),
        Err(LpbfLedgerError::NonMonotonicLayerIndex)
    );
    assert_eq!(
        ledger.append_layer(9, 0.27, 99.8, 0, 0, 0, 0),
        Err(LpbfLedgerError::NonMonotonicLayerIndex)
    );
    assert_eq!(
        ledger.append_layer(11, 0.33, -1.0, 0, 0, 0, 0),
        Err(LpbfLedgerError::InvalidDensityRange)
    );
    assert_eq!(
        ledger.append_layer(11, 0.33, 101.0, 0, 0, 0, 0),
        Err(LpbfLedgerError::InvalidDensityRange)
    );
    assert_eq!(
        ledger.append_layer(11, 0.33, f32::NAN, 0, 0, 0, 0),
        Err(LpbfLedgerError::InvalidDensityRange)
    );

    let mut full_ledger = LpbfLayerQualityLedger::new("BUILD-CAP".to_owned(), 99.5)?;
    let cap_u32 = match u32::try_from(MAX_LEDGER_LAYERS) {
        Ok(count) => count,
        Err(_) => 0,
    };
    assert!(cap_u32 > 0);
    for idx in 1..=cap_u32 {
        full_ledger.append_layer(idx, idx as f32 * 0.03, 99.8, 0, 0, 0, 0)?;
    }
    assert_eq!(
        full_ledger.append_layer(cap_u32 + 1, 130.0, 99.8, 0, 0, 0, 0),
        Err(LpbfLedgerError::LedgerCapacityExceeded)
    );
    Ok(())
}

fn is_ident_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_'
}

fn contains_whole_word(text: &str, word: &str) -> bool {
    let mut start = 0;
    while let Some(offset) = text[start..].find(word) {
        let abs_start = start + offset;
        let abs_end = abs_start + word.len();
        let before_ok = text[..abs_start]
            .chars()
            .next_back()
            .is_none_or(|ch| !is_ident_char(ch));
        let after_ok = text[abs_end..]
            .chars()
            .next()
            .is_none_or(|ch| !is_ident_char(ch));
        if before_ok && after_ok {
            return true;
        }
        start = abs_end;
    }
    false
}

#[test]
fn source_hygiene_guard() {
    let dir_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("lpbf_layer_quality_ledger_model");
    let entries = fs::read_dir(&dir_path);
    assert!(entries.is_ok());

    let line_comment = ["/", "/"].concat();
    let block_comment = ["/", "*"].concat();
    let forbidden_tokens = [
        line_comment,
        block_comment,
        ["un", "safe"].concat(),
        ["ex", "tern"].concat(),
        ["trans", "mute"].concat(),
        ["Hash", "Map"].concat(),
        ["Hash", "Set"].concat(),
        ["un", "wrap"].concat(),
        ["ex", "pect"].concat(),
        ["pan", "ic!"].concat(),
        ["to", "do!"].concat(),
        ["unimple", "mented!"].concat(),
    ];
    let reserved_word = ["g", "en"].concat();

    if let Ok(read_dir) = entries {
        for item in read_dir {
            assert!(item.is_ok());
            if let Ok(entry) = item {
                let path = entry.path();
                if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
                    continue;
                }
                let content_res = fs::read_to_string(&path);
                assert!(content_res.is_ok());
                if let Ok(content) = content_res {
                    for token in &forbidden_tokens {
                        assert!(
                            !content.contains(token.as_str()),
                            "文件 {:?} 命中禁用词 {}",
                            path,
                            token
                        );
                    }
                    assert!(
                        !contains_whole_word(&content, &reserved_word),
                        "文件 {:?} 命中保留字 {}",
                        path,
                        reserved_word
                    );
                }
            }
        }
    }
}
