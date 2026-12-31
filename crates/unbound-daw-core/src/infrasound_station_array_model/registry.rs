use std::collections::BTreeMap;

use super::codec::{decode_payload, encode_canonical_bytes, encode_payload};
use super::types::{
    ArrayElementSpec, ElementHealthStatus, INFRASOUND_ARRAY_SCHEMA_VERSION,
    InfrasoundArrayRegistry, StationArrayError, StationArrayProfile, fnv1a_64,
};

fn validate_element(
    element: &ArrayElementSpec,
    sample_rate_hz: f32,
) -> Result<(), StationArrayError> {
    if element.element_id.trim().is_empty() {
        return Err(StationArrayError::new(
            "EMPTY_ELEMENT_ID",
            "阵元标识不能为空",
        ));
    }
    if !element.east_offset_m.is_finite()
        || !element.north_offset_m.is_finite()
        || !element.elevation_offset_m.is_finite()
    {
        return Err(StationArrayError::new(
            "INVALID_ELEMENT_COORDINATE",
            "阵元局部坐标偏移必须为有限浮点数",
        ));
    }
    if !element.sensitivity_counts_per_unit.is_finite()
        || element.sensitivity_counts_per_unit <= 0.0
    {
        return Err(StationArrayError::new(
            "INVALID_SENSITIVITY",
            "阵元灵敏度必须为大于零的有限浮点数",
        ));
    }
    let nyquist = sample_rate_hz * 0.5;
    if !element.low_cutoff_hz.is_finite()
        || !element.high_cutoff_hz.is_finite()
        || element.low_cutoff_hz <= 0.0
        || element.low_cutoff_hz >= element.high_cutoff_hz
        || element.high_cutoff_hz >= nyquist
    {
        return Err(StationArrayError::new(
            "INVALID_BANDPASS",
            "阵元响应频带必须满足零小于低截止频率小于高截止频率小于奈奎斯特频率",
        ));
    }
    Ok(())
}

fn validate_station(profile: &StationArrayProfile) -> Result<(), StationArrayError> {
    if profile.station_id.trim().is_empty() {
        return Err(StationArrayError::new(
            "EMPTY_STATION_ID",
            "台站标识不能为空",
        ));
    }
    if profile.station_name_zh.trim().is_empty() {
        return Err(StationArrayError::new(
            "EMPTY_STATION_NAME",
            "台站中文名称不能为空",
        ));
    }
    if !profile.latitude_deg.is_finite()
        || profile.latitude_deg < -90.0
        || profile.latitude_deg > 90.0
    {
        return Err(StationArrayError::new(
            "INVALID_LATITUDE",
            "台站纬度必须为负九十度至正九十度之间的有限浮点数",
        ));
    }
    if !profile.longitude_deg.is_finite()
        || profile.longitude_deg < -180.0
        || profile.longitude_deg > 180.0
    {
        return Err(StationArrayError::new(
            "INVALID_LONGITUDE",
            "台站经度必须为负一百八十度至正一百八十度之间的有限浮点数",
        ));
    }
    if !profile.elevation_m.is_finite() {
        return Err(StationArrayError::new(
            "INVALID_ELEVATION",
            "台站高程必须为有限浮点数",
        ));
    }
    if !profile.sample_rate_hz.is_finite() || profile.sample_rate_hz <= 0.0 {
        return Err(StationArrayError::new(
            "INVALID_SAMPLE_RATE",
            "台站采样率必须为大于零的有限浮点数",
        ));
    }
    for (key, element) in &profile.elements {
        if key != &element.element_id {
            return Err(StationArrayError::new(
                "ELEMENT_KEY_MISMATCH",
                "阵元映射键必须与阵元标识一致",
            ));
        }
        validate_element(element, profile.sample_rate_hz)?;
    }
    Ok(())
}

impl InfrasoundArrayRegistry {
    pub fn new() -> Self {
        Self {
            schema_version: INFRASOUND_ARRAY_SCHEMA_VERSION,
            stations: BTreeMap::new(),
            checksum_fnv1a64: 0,
        }
    }

    pub(crate) fn validate_all(&self) -> Result<(), StationArrayError> {
        if self.schema_version != INFRASOUND_ARRAY_SCHEMA_VERSION {
            return Err(StationArrayError::new(
                "UNSUPPORTED_SCHEMA_VERSION",
                "台站阵列注册表架构版本不受支持",
            ));
        }
        for (key, station) in &self.stations {
            if key != &station.station_id {
                return Err(StationArrayError::new(
                    "STATION_KEY_MISMATCH",
                    "台站映射键必须与台站标识一致",
                ));
            }
            validate_station(station)?;
        }
        Ok(())
    }

    pub fn upsert_station(
        &mut self,
        profile: StationArrayProfile,
    ) -> Result<(), StationArrayError> {
        validate_station(&profile)?;
        if self.schema_version == 0 {
            self.schema_version = INFRASOUND_ARRAY_SCHEMA_VERSION;
        }
        self.stations.insert(profile.station_id.clone(), profile);
        self.recompute_checksum();
        Ok(())
    }

    pub fn upsert_element(
        &mut self,
        station_id: &str,
        element: ArrayElementSpec,
    ) -> Result<(), StationArrayError> {
        let Some(station) = self.stations.get_mut(station_id) else {
            return Err(StationArrayError::new(
                "STATION_NOT_FOUND",
                "未找到指定标识的监测台站",
            ));
        };
        validate_element(&element, station.sample_rate_hz)?;
        station.elements.insert(element.element_id.clone(), element);
        self.recompute_checksum();
        Ok(())
    }

    pub fn compute_aperture_meters(&self, station_id: &str) -> Result<f64, StationArrayError> {
        let Some(station) = self.stations.get(station_id) else {
            return Err(StationArrayError::new(
                "STATION_NOT_FOUND",
                "未找到指定标识的监测台站",
            ));
        };
        let items: Vec<&ArrayElementSpec> = station.elements.values().collect();
        if items.len() < 2 {
            return Ok(0.0);
        }
        let mut max_dist_sq: f64 = 0.0;
        let mut i = 0;
        while i < items.len() {
            let a = items[i];
            let mut j = i + 1;
            while j < items.len() {
                let b = items[j];
                let de = a.east_offset_m - b.east_offset_m;
                let dn = a.north_offset_m - b.north_offset_m;
                let dz = a.elevation_offset_m - b.elevation_offset_m;
                let dist_sq = de * de + dn * dn + dz * dz;
                if dist_sq > max_dist_sq {
                    max_dist_sq = dist_sq;
                }
                j += 1;
            }
            i += 1;
        }
        Ok(max_dist_sq.sqrt())
    }

    pub fn online_element_count(&self, station_id: &str) -> usize {
        let Some(station) = self.stations.get(station_id) else {
            return 0;
        };
        station
            .elements
            .values()
            .filter(|item| item.health == ElementHealthStatus::Online)
            .count()
    }

    pub fn recompute_checksum(&mut self) -> u64 {
        let canonical = self.canonical_digest_bytes();
        self.checksum_fnv1a64 = fnv1a_64(&canonical);
        self.checksum_fnv1a64
    }

    pub fn canonical_digest_bytes(&self) -> Vec<u8> {
        encode_canonical_bytes(self)
    }

    pub fn to_extra_field_payload(&mut self) -> Result<String, StationArrayError> {
        self.validate_all()?;
        let canonical = self.canonical_digest_bytes();
        let checksum = fnv1a_64(&canonical);
        self.checksum_fnv1a64 = checksum;
        Ok(encode_payload(self.schema_version, checksum, &canonical))
    }

    pub fn from_extra_field_payload(payload: &str) -> Result<Self, StationArrayError> {
        decode_payload(payload)
    }
}
