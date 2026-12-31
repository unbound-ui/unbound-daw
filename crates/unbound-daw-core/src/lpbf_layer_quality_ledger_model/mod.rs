use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub mod chain;
pub mod entry;
pub mod persistence;

#[cfg(test)]
mod tests;

pub use chain::fnv1a_64;
pub use entry::{
    BuildQualitySummary, DefectEventCategory, FNV1A_64_OFFSET_BASIS, FNV1A_64_PRIME,
    LPBF_LEDGER_EXTRA_FIELD_KEY, LPBF_LEDGER_SCHEMA_VERSION, LayerDefectIncident, LayerDisposition,
    LayerQualityRecord, LpbfLedgerError, MAX_LEDGER_LAYERS,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LpbfLayerQualityLedger {
    pub schema_version: u32,
    pub build_job_id: String,
    pub density_pass_threshold_pct: f32,
    pub layers: BTreeMap<u32, LayerQualityRecord>,
    pub incidents: Vec<LayerDefectIncident>,
    pub head_chain_hash: u64,
}

impl LpbfLayerQualityLedger {
    pub fn new(
        build_job_id: String,
        density_pass_threshold_pct: f32,
    ) -> Result<Self, LpbfLedgerError> {
        entry::validate_density_pct(density_pass_threshold_pct)?;
        Ok(Self {
            schema_version: LPBF_LEDGER_SCHEMA_VERSION,
            build_job_id,
            density_pass_threshold_pct,
            layers: BTreeMap::new(),
            incidents: Vec::new(),
            head_chain_hash: FNV1A_64_OFFSET_BASIS,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn append_layer(
        &mut self,
        layer_index: u32,
        layer_height_mm: f32,
        estimated_density_pct: f32,
        keyhole_porosity_count: u32,
        lof_event_count: u32,
        spatter_burst_count: u32,
        recoater_alert_count: u32,
    ) -> Result<&LayerQualityRecord, LpbfLedgerError> {
        if self.layers.len() >= MAX_LEDGER_LAYERS {
            return Err(LpbfLedgerError::LedgerCapacityExceeded);
        }
        entry::validate_density_pct(estimated_density_pct)?;
        if let Some((last_layer, _)) = self.layers.last_key_value()
            && layer_index <= *last_layer
        {
            return Err(LpbfLedgerError::NonMonotonicLayerIndex);
        }

        let disposition = entry::classify_layer_disposition(
            estimated_density_pct,
            self.density_pass_threshold_pct,
            keyhole_porosity_count,
            lof_event_count,
            spatter_burst_count,
            recoater_alert_count,
        );

        let mut record = LayerQualityRecord {
            layer_index,
            layer_height_mm,
            estimated_density_pct,
            keyhole_porosity_count,
            lof_event_count,
            spatter_burst_count,
            recoater_alert_count,
            disposition,
            prev_chain_hash: self.head_chain_hash,
            record_chain_hash: 0,
        };
        record.record_chain_hash = chain::compute_record_chain_hash(&record);
        self.head_chain_hash = record.record_chain_hash;
        self.layers.insert(layer_index, record);
        self.layers
            .get(&layer_index)
            .ok_or(LpbfLedgerError::ChainIntegrityBroken)
    }

    pub fn append_incident(
        &mut self,
        incident: LayerDefectIncident,
    ) -> Result<(), LpbfLedgerError> {
        if self.layers.len() > MAX_LEDGER_LAYERS {
            return Err(LpbfLedgerError::LedgerCapacityExceeded);
        }
        self.incidents.push(incident);
        Ok(())
    }

    pub fn verify_chain(&self) -> Result<(), LpbfLedgerError> {
        chain::verify_records_chain(&self.layers, self.head_chain_hash)
    }

    pub fn summarize(&self) -> BuildQualitySummary {
        if self.layers.is_empty() {
            return BuildQualitySummary {
                total_layers_recorded: 0,
                pass_layers: 0,
                hold_layers: 0,
                paused_or_scrap_layers: 0,
                mean_estimated_density_pct: 0.0,
                min_estimated_density_pct: 0.0,
                overall_release_approved: false,
            };
        }

        let mut pass_layers: u32 = 0;
        let mut hold_layers: u32 = 0;
        let mut paused_or_scrap_layers: u32 = 0;
        let mut sum_density: f64 = 0.0;
        let mut min_density: f32 = 100.0;

        for record in self.layers.values() {
            match record.disposition {
                LayerDisposition::PassNominal => pass_layers += 1,
                LayerDisposition::HoldForCtInspection => hold_layers += 1,
                LayerDisposition::AutoPausedRecoaterFault
                | LayerDisposition::ScrapLayerExceeded => {
                    paused_or_scrap_layers += 1;
                }
            }
            sum_density += f64::from(record.estimated_density_pct);
            if record.estimated_density_pct < min_density {
                min_density = record.estimated_density_pct;
            }
        }

        let total_layers_recorded = match u32::try_from(self.layers.len()) {
            Ok(count) => count,
            Err(_) => u32::MAX,
        };
        let mean_estimated_density_pct = (sum_density / f64::from(total_layers_recorded)) as f32;
        let overall_release_approved = paused_or_scrap_layers == 0
            && hold_layers == 0
            && pass_layers == total_layers_recorded
            && self.verify_chain().is_ok();

        BuildQualitySummary {
            total_layers_recorded,
            pass_layers,
            hold_layers,
            paused_or_scrap_layers,
            mean_estimated_density_pct,
            min_estimated_density_pct: min_density,
            overall_release_approved,
        }
    }

    pub fn save_to_extra_fields(
        &self,
        extra_fields: &mut BTreeMap<String, serde_json::Value>,
    ) -> Result<(), LpbfLedgerError> {
        persistence::save_ledger_to_extra_fields(self, extra_fields)
    }

    pub fn load_from_extra_fields(
        extra_fields: &BTreeMap<String, serde_json::Value>,
    ) -> Result<Option<Self>, LpbfLedgerError> {
        persistence::load_ledger_from_extra_fields(extra_fields)
    }
}
