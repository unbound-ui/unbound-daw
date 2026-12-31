use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::lpbf_meltpool_acoustic_model::alloy::{
    AcousticChannelCalibration, LPBF_MELTPOOL_EXTRA_FIELD_KEY, LpbfAlloyKind, LpbfModelError,
    LpbfProcessWindow, MAX_SCAN_TRACKS_PER_LAYER, MeltPoolAcousticTelemetry, MeltPoolRegime,
    RecoaterContactSeverity, validate_calibration, validate_process_window, validate_telemetry,
};

pub const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_64_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LpbfMeltPoolAcousticModel {
    pub schema_version: u32,
    pub build_job_id: String,
    pub machine_serial: String,
    pub process_window: LpbfProcessWindow,
    pub calibration: AcousticChannelCalibration,
    pub active_layer_index: u32,
    pub recent_tracks: BTreeMap<u16, MeltPoolAcousticTelemetry>,
    pub model_digest_fnv1a64: u64,
}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

fn feed_bytes(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
}

fn feed_str(hash: &mut u64, value: &str) {
    feed_bytes(hash, &(value.len() as u64).to_le_bytes());
    feed_bytes(hash, value.as_bytes());
}

fn feed_f32(hash: &mut u64, value: f32) {
    let canonical = if value == 0.0 { 0.0_f32 } else { value };
    feed_bytes(hash, &canonical.to_bits().to_le_bytes());
}

fn alloy_tag(alloy: LpbfAlloyKind) -> u8 {
    match alloy {
        LpbfAlloyKind::Ti6Al4V => 1,
        LpbfAlloyKind::Inconel718 => 2,
        LpbfAlloyKind::AlSi10Mg => 3,
        LpbfAlloyKind::Stainless316L => 4,
        LpbfAlloyKind::CobaltChrome => 5,
    }
}

fn regime_tag(regime: MeltPoolRegime) -> u8 {
    match regime {
        MeltPoolRegime::ConductionNominal => 1,
        MeltPoolRegime::TransitionOptimal => 2,
        MeltPoolRegime::KeyholePorosityRisk => 3,
        MeltPoolRegime::LackOfFusionRisk => 4,
        MeltPoolRegime::BallingInstability => 5,
    }
}

fn recoater_tag(severity: RecoaterContactSeverity) -> u8 {
    match severity {
        RecoaterContactSeverity::Clear => 1,
        RecoaterContactSeverity::PowderShortageDrag => 2,
        RecoaterContactSeverity::MinorPartWarpBrush => 3,
        RecoaterContactSeverity::SevereBladeCollision => 4,
    }
}

fn compute_model_digest(model: &LpbfMeltPoolAcousticModel) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    feed_bytes(&mut hash, &model.schema_version.to_le_bytes());
    feed_str(&mut hash, &model.build_job_id);
    feed_str(&mut hash, &model.machine_serial);

    feed_bytes(&mut hash, &[alloy_tag(model.process_window.alloy)]);
    feed_f32(&mut hash, model.process_window.laser_power_watts);
    feed_f32(&mut hash, model.process_window.scan_speed_mm_per_sec);
    feed_f32(&mut hash, model.process_window.hatch_spacing_mm);
    feed_f32(&mut hash, model.process_window.layer_thickness_mm);
    feed_f32(&mut hash, model.process_window.nominal_ved_j_per_mm3);
    feed_f32(&mut hash, model.process_window.keyhole_ved_upper_j_per_mm3);
    feed_f32(&mut hash, model.process_window.lof_ved_lower_j_per_mm3);
    feed_bytes(
        &mut hash,
        &model.process_window.oxygen_ppm_limit.to_le_bytes(),
    );

    feed_f32(
        &mut hash,
        model.calibration.airborne_mic_sensitivity_mv_per_pa,
    );
    feed_f32(&mut hash, model.calibration.substrate_ae_gain_db);
    feed_bytes(&mut hash, &model.calibration.sample_rate_hz.to_le_bytes());
    feed_f32(&mut hash, model.calibration.argon_flow_velocity_m_per_sec);

    feed_bytes(&mut hash, &model.active_layer_index.to_le_bytes());
    feed_bytes(&mut hash, &(model.recent_tracks.len() as u64).to_le_bytes());

    for (track_key, telemetry) in &model.recent_tracks {
        feed_bytes(&mut hash, &track_key.to_le_bytes());
        feed_bytes(&mut hash, &telemetry.layer_index.to_le_bytes());
        feed_bytes(&mut hash, &telemetry.track_index.to_le_bytes());
        feed_f32(&mut hash, telemetry.airborne_ultrasound_db);
        feed_f32(&mut hash, telemetry.substrate_ae_rms_mv);
        feed_f32(&mut hash, telemetry.keyhole_band_ratio);
        feed_f32(&mut hash, telemetry.spatter_burst_rate_hz);
        feed_f32(&mut hash, telemetry.recoater_impact_peak_g);
        feed_bytes(&mut hash, &[regime_tag(telemetry.estimated_regime)]);
        feed_bytes(&mut hash, &[recoater_tag(telemetry.recoater_severity)]);
        feed_f32(&mut hash, telemetry.porosity_probability);
    }

    hash
}

impl LpbfMeltPoolAcousticModel {
    pub fn validate(&self) -> Result<(), LpbfModelError> {
        let _ved = validate_process_window(&self.process_window)?;
        validate_calibration(&self.calibration)?;
        if self.recent_tracks.len() > MAX_SCAN_TRACKS_PER_LAYER {
            return Err(LpbfModelError::TrackCapacityExceeded);
        }
        for telemetry in self.recent_tracks.values() {
            validate_telemetry(telemetry)?;
        }
        Ok(())
    }

    pub fn recompute_digest(&mut self) -> u64 {
        let digest = compute_model_digest(self);
        self.model_digest_fnv1a64 = digest;
        digest
    }

    pub fn verify_digest(&self) -> Result<(), LpbfModelError> {
        let expected = compute_model_digest(self);
        if self.model_digest_fnv1a64 != expected {
            return Err(LpbfModelError::DigestMismatch);
        }
        Ok(())
    }

    pub fn upsert_track(
        &mut self,
        telemetry: MeltPoolAcousticTelemetry,
    ) -> Result<(), LpbfModelError> {
        validate_telemetry(&telemetry)?;
        if !self.recent_tracks.contains_key(&telemetry.track_index)
            && self.recent_tracks.len() >= MAX_SCAN_TRACKS_PER_LAYER
        {
            return Err(LpbfModelError::TrackCapacityExceeded);
        }
        self.recent_tracks.insert(telemetry.track_index, telemetry);
        self.recompute_digest();
        Ok(())
    }

    pub fn save_to_extra_fields(
        &self,
        extra_fields: &mut BTreeMap<String, serde_json::Value>,
    ) -> Result<(), LpbfModelError> {
        self.validate()?;
        self.verify_digest()?;
        let encoded =
            serde_json::to_value(self).map_err(|_| LpbfModelError::ExtraFieldCodecFailed)?;
        extra_fields.insert(LPBF_MELTPOOL_EXTRA_FIELD_KEY.to_string(), encoded);
        Ok(())
    }

    pub fn load_from_extra_fields(
        extra_fields: &BTreeMap<String, serde_json::Value>,
    ) -> Result<Option<Self>, LpbfModelError> {
        let Some(raw_value) = extra_fields.get(LPBF_MELTPOOL_EXTRA_FIELD_KEY) else {
            return Ok(None);
        };
        let decoded: Self = serde_json::from_value(raw_value.clone())
            .map_err(|_| LpbfModelError::ExtraFieldCodecFailed)?;
        decoded.validate()?;
        decoded.verify_digest()?;
        Ok(Some(decoded))
    }
}
