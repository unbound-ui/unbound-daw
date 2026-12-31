use std::collections::BTreeMap;

use super::LpbfLayerQualityLedger;
use super::entry::{LPBF_LEDGER_EXTRA_FIELD_KEY, LpbfLedgerError, validate_density_pct};

pub fn save_ledger_to_extra_fields(
    ledger: &LpbfLayerQualityLedger,
    extra_fields: &mut BTreeMap<String, serde_json::Value>,
) -> Result<(), LpbfLedgerError> {
    let encoded =
        serde_json::to_value(ledger).map_err(|_| LpbfLedgerError::ExtraFieldCodecFailed)?;
    extra_fields.insert(LPBF_LEDGER_EXTRA_FIELD_KEY.to_owned(), encoded);
    Ok(())
}

pub fn load_ledger_from_extra_fields(
    extra_fields: &BTreeMap<String, serde_json::Value>,
) -> Result<Option<LpbfLayerQualityLedger>, LpbfLedgerError> {
    let Some(raw_value) = extra_fields.get(LPBF_LEDGER_EXTRA_FIELD_KEY) else {
        return Ok(None);
    };
    let ledger: LpbfLayerQualityLedger = serde_json::from_value(raw_value.clone())
        .map_err(|_| LpbfLedgerError::ExtraFieldCodecFailed)?;
    validate_density_pct(ledger.density_pass_threshold_pct)?;
    ledger.verify_chain()?;
    Ok(Some(ledger))
}
