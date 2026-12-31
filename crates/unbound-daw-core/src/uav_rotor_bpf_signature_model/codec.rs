use super::acoustics::{compute_bpf_harmonic_signature, speed_of_sound_air_m_s};
use super::types::{
    AcousticSensorArrayNode, ArrayTopologyKind, MAX_ARRAY_NODES, MAX_UAV_PROFILES,
    RotorAirframeClass, UAV_SIGNATURE_SCHEMA_VERSION, UavRotorBpfSignatureModel, UavRotorProfile,
    UavSignatureModelError,
};
use std::collections::{BTreeMap, BTreeSet};

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

impl UavRotorBpfSignatureModel {
    pub fn default_perimeter_defense_zone() -> Self {
        let mut profiles = BTreeMap::new();
        let mut array_nodes = BTreeMap::new();
        let mut active_node_ids = BTreeSet::new();
        profiles.insert(
            1,
            UavRotorProfile {
                profile_id: 1,
                display_name_zh: String::from("轻型消费级四旋翼机型"),
                airframe: RotorAirframeClass::ConsumerQuad,
                rotor_count: 4,
                blades_per_rotor: 2,
                hover_rpm_min: 4800.0,
                hover_rpm_max: 7200.0,
                harmonic_count: 5,
                source_spl_1m_db: 72.0,
            },
        );
        array_nodes.insert(
            1,
            AcousticSensorArrayNode {
                node_id: 1,
                site_label_zh: String::from("北区围界声学哨站"),
                topology: ArrayTopologyKind::UniformCircular4,
                baseline_m: 0.35,
                sample_rate_hz: 48_000,
                ambient_temp_c: 20.0,
                noise_floor_db: 38.0,
                enabled: true,
            },
        );
        active_node_ids.insert(1);
        Self {
            schema_version: UAV_SIGNATURE_SCHEMA_VERSION,
            zone_code: String::from("重点设施低空防区一号"),
            zone_name_zh: String::from("低空多旋翼声学警戒监测网"),
            profiles,
            array_nodes,
            active_node_ids,
            checksum_fnv1a_64: 0,
        }
    }

    pub fn validate(&self) -> Result<(), UavSignatureModelError> {
        if self.zone_code.trim().is_empty() {
            return Err(UavSignatureModelError::EmptyZoneCode);
        }
        if self.profiles.len() > MAX_UAV_PROFILES {
            return Err(UavSignatureModelError::ProfileCapacityExceeded);
        }
        if self.array_nodes.len() > MAX_ARRAY_NODES {
            return Err(UavSignatureModelError::ArrayNodeCapacityExceeded);
        }
        for profile in self.profiles.values() {
            let _ =
                compute_bpf_harmonic_signature(profile, profile.hover_rpm_min, 20.0, 38.0, 6.0)?;
        }
        for node in self.array_nodes.values() {
            if !node.baseline_m.is_finite()
                || node.baseline_m <= 0.0
                || !(8_000..=192_000).contains(&node.sample_rate_hz)
                || !node.noise_floor_db.is_finite()
            {
                return Err(UavSignatureModelError::InvalidArrayNode);
            }
            let _ = speed_of_sound_air_m_s(node.ambient_temp_c)?;
        }
        Ok(())
    }

    pub fn recompute_checksum(&mut self) -> Result<u64, UavSignatureModelError> {
        self.checksum_fnv1a_64 = 0;
        let bytes = serde_json::to_vec(self)
            .map_err(|err| UavSignatureModelError::CodecFailed(err.to_string()))?;
        let digest = fnv1a_64(&bytes);
        self.checksum_fnv1a_64 = digest;
        Ok(digest)
    }

    pub fn verify_checksum(&self) -> Result<(), UavSignatureModelError> {
        let mut copy = self.clone();
        let expected = copy.checksum_fnv1a_64;
        let actual = copy.recompute_checksum()?;
        if expected != actual {
            return Err(UavSignatureModelError::ChecksumMismatch { expected, actual });
        }
        Ok(())
    }

    pub fn to_extra_field_json(&self) -> Result<String, UavSignatureModelError> {
        self.validate()?;
        serde_json::to_string(self)
            .map_err(|err| UavSignatureModelError::CodecFailed(err.to_string()))
    }

    pub fn from_extra_field_json(payload: &str) -> Result<Self, UavSignatureModelError> {
        let model: Self = serde_json::from_str(payload)
            .map_err(|err| UavSignatureModelError::CodecFailed(err.to_string()))?;
        model.validate()?;
        model.verify_checksum()?;
        Ok(model)
    }
}
