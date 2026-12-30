use std::collections::BTreeMap;

use super::types::{
    ArrayTopologyKind, HYDRO_ARRAY_SCHEMA_VERSION, HydroArrayModelError, HydroSonarArrayModel,
    HydrophoneElementSpec, MAX_HYDROPHONE_ELEMENTS,
};

impl HydroSonarArrayModel {
    pub fn default_linear_8ch() -> Self {
        let mut elements = BTreeMap::new();
        for idx in 0..8_u16 {
            elements.insert(
                idx,
                HydrophoneElementSpec {
                    element_id: idx,
                    pos_x_m: f64::from(idx) * 0.5,
                    pos_y_m: 0.0,
                    pos_z_m: 0.0,
                    sensitivity_db_re_1v_upa: -165.0,
                    enabled: true,
                },
            );
        }
        Self {
            schema_version: HYDRO_ARRAY_SCHEMA_VERSION,
            array_name: "默认八元均匀线列阵".to_string(),
            topology: ArrayTopologyKind::UniformLinear,
            nominal_sound_speed_m_s: 1500.0,
            elements,
            checksum_fnv1a_64: 0,
        }
    }

    pub fn validate(&self) -> Result<(), HydroArrayModelError> {
        if self.array_name.trim().is_empty() {
            return Err(HydroArrayModelError::EmptyArrayName);
        }
        if self.elements.len() > MAX_HYDROPHONE_ELEMENTS {
            return Err(HydroArrayModelError::ElementCapacityExceeded);
        }
        if !self.nominal_sound_speed_m_s.is_finite()
            || !(1400.0..=1600.0).contains(&self.nominal_sound_speed_m_s)
        {
            return Err(HydroArrayModelError::InvalidSoundSpeed);
        }
        let mut active_count = 0usize;
        for elem in self.elements.values() {
            if !elem.pos_x_m.is_finite()
                || !elem.pos_y_m.is_finite()
                || !elem.pos_z_m.is_finite()
                || !elem.sensitivity_db_re_1v_upa.is_finite()
            {
                return Err(HydroArrayModelError::NonFiniteParameter(format!(
                    "阵元 {}",
                    elem.element_id
                )));
            }
            if elem.enabled {
                active_count += 1;
            }
        }
        if active_count < 2 {
            return Err(HydroArrayModelError::InsufficientActiveElements);
        }
        Ok(())
    }
}
