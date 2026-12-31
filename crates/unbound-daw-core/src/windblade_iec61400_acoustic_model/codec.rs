use std::collections::BTreeMap;

use super::types::{Iec61400Error, WINDBLADE_IEC61400_EXTRA_FIELD_KEY, WindbladeIec61400Profile};

pub fn fnv1a_64_bytes(data: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in data {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

pub fn compute_apparent_sound_power_lwa(
    total_spl_dba: f64,
    background_spl_dba: f64,
    slant_distance_m: f64,
    ground_plate_correction_db: f64,
) -> Result<(f64, f64), Iec61400Error> {
    if !slant_distance_m.is_finite() || slant_distance_m <= 0.0 {
        return Err(Iec61400Error::InvalidSlantDistanceMeters);
    }
    if !ground_plate_correction_db.is_finite() || ground_plate_correction_db.abs() > 12.0 {
        return Err(Iec61400Error::InvalidGroundPlateCorrection);
    }
    let delta_db = total_spl_dba - background_spl_dba;
    if !delta_db.is_finite() || delta_db < 3.0 {
        return Err(Iec61400Error::BackgroundDeltaInsufficient);
    }
    let energy_diff = 10.0_f64.powf(0.1 * total_spl_dba) - 10.0_f64.powf(0.1 * background_spl_dba);
    let corrected_spl = 10.0 * energy_diff.log10();
    let geo_spread =
        10.0 * (4.0 * std::f64::consts::PI * slant_distance_m * slant_distance_m).log10();
    let lwa = corrected_spl + geo_spread - ground_plate_correction_db;
    Ok((corrected_spl, lwa))
}

impl WindbladeIec61400Profile {
    pub fn recompute_checksum(&mut self) -> u64 {
        let mut buf = Vec::new();
        buf.extend_from_slice(&self.schema_version.to_le_bytes());
        buf.extend_from_slice(self.site.turbine_id.as_bytes());
        for (bin, rec) in &self.bins {
            buf.push(*bin);
            buf.extend_from_slice(&rec.sample_count.to_le_bytes());
            buf.extend_from_slice(&rec.apparent_sound_power_lwa_db.to_bits().to_le_bytes());
            buf.extend_from_slice(&rec.tonal_audibility_db.to_bits().to_le_bytes());
        }
        let sum = fnv1a_64_bytes(&buf);
        self.checksum_fnv1a64 = sum;
        sum
    }

    pub fn verify_checksum(&self) -> Result<(), Iec61400Error> {
        let mut probe = self.clone();
        let actual = probe.recompute_checksum();
        if actual != self.checksum_fnv1a64 {
            return Err(Iec61400Error::ChecksumMismatch {
                expected: self.checksum_fnv1a64,
                actual,
            });
        }
        Ok(())
    }

    pub fn insert_to_extra_fields(&self, extra_fields: &mut BTreeMap<String, String>) {
        let serialized = format!(
            "v={};id={};bins={};sum={:016x}",
            self.schema_version,
            self.site.turbine_id,
            self.bins.len(),
            self.checksum_fnv1a64
        );
        extra_fields.insert(WINDBLADE_IEC61400_EXTRA_FIELD_KEY.to_string(), serialized);
    }
}
