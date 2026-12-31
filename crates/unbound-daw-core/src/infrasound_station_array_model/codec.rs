use std::collections::{BTreeMap, BTreeSet};

use super::types::{
    ArrayElementSpec, ElementHealthStatus, INFRASOUND_ARRAY_SCHEMA_VERSION,
    InfrasoundArrayRegistry, SensorKind, StationArrayError, StationArrayProfile, fnv1a_64,
};

const PAYLOAD_MAGIC: &str = "ISAW1";

fn sensor_kind_to_byte(kind: SensorKind) -> u8 {
    match kind {
        SensorKind::Microbarometer => 1,
        SensorKind::GeophoneVertical => 2,
        SensorKind::GeophoneTriaxial => 3,
        SensorKind::BroadbandSeismometer => 4,
    }
}

fn byte_to_sensor_kind(byte: u8) -> Result<SensorKind, StationArrayError> {
    match byte {
        1 => Ok(SensorKind::Microbarometer),
        2 => Ok(SensorKind::GeophoneVertical),
        3 => Ok(SensorKind::GeophoneTriaxial),
        4 => Ok(SensorKind::BroadbandSeismometer),
        _ => Err(StationArrayError::new(
            "INVALID_SENSOR_KIND",
            "台站阵列载荷包含未知的传感器类型编码",
        )),
    }
}

fn health_to_byte(status: ElementHealthStatus) -> u8 {
    match status {
        ElementHealthStatus::Online => 1,
        ElementHealthStatus::DegradedWindNoise => 2,
        ElementHealthStatus::CalibrationExpired => 3,
        ElementHealthStatus::Offline => 4,
    }
}

fn byte_to_health(byte: u8) -> Result<ElementHealthStatus, StationArrayError> {
    match byte {
        1 => Ok(ElementHealthStatus::Online),
        2 => Ok(ElementHealthStatus::DegradedWindNoise),
        3 => Ok(ElementHealthStatus::CalibrationExpired),
        4 => Ok(ElementHealthStatus::Offline),
        _ => Err(StationArrayError::new(
            "INVALID_HEALTH_STATUS",
            "台站阵列载荷包含未知的阵元健康状态编码",
        )),
    }
}

fn normalize_f64(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn normalize_f32(value: f32) -> f32 {
    if value == 0.0 { 0.0 } else { value }
}

fn push_str(out: &mut Vec<u8>, value: &str) {
    let bytes = value.as_bytes();
    out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(bytes);
}

fn push_f64(out: &mut Vec<u8>, value: f64) {
    out.extend_from_slice(&normalize_f64(value).to_le_bytes());
}

fn push_f32(out: &mut Vec<u8>, value: f32) {
    out.extend_from_slice(&normalize_f32(value).to_le_bytes());
}

pub(crate) fn encode_canonical_bytes(registry: &InfrasoundArrayRegistry) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&registry.schema_version.to_le_bytes());
    out.extend_from_slice(&(registry.stations.len() as u32).to_le_bytes());
    for (key, station) in &registry.stations {
        push_str(&mut out, key);
        push_str(&mut out, &station.station_id);
        push_str(&mut out, &station.station_name_zh);
        push_f64(&mut out, station.latitude_deg);
        push_f64(&mut out, station.longitude_deg);
        push_f32(&mut out, station.elevation_m);
        push_f32(&mut out, station.sample_rate_hz);
        out.extend_from_slice(&station.wind_filter_ports.to_le_bytes());
        out.extend_from_slice(&(station.elements.len() as u32).to_le_bytes());
        for (elem_key, element) in &station.elements {
            push_str(&mut out, elem_key);
            push_str(&mut out, &element.element_id);
            out.push(sensor_kind_to_byte(element.sensor_kind));
            push_f64(&mut out, element.east_offset_m);
            push_f64(&mut out, element.north_offset_m);
            push_f64(&mut out, element.elevation_offset_m);
            push_f64(&mut out, element.sensitivity_counts_per_unit);
            push_f32(&mut out, element.low_cutoff_hz);
            push_f32(&mut out, element.high_cutoff_hz);
            out.push(health_to_byte(element.health));
            out.extend_from_slice(&(element.tags.len() as u32).to_le_bytes());
            for tag in &element.tags {
                push_str(&mut out, tag);
            }
        }
    }
    out
}

pub(crate) fn encode_payload(schema_version: u32, checksum: u64, canonical: &[u8]) -> String {
    let mut hex = String::with_capacity(canonical.len() * 2);
    const HEX_DIGITS: &[u8; 16] = b"0123456789abcdef";
    for byte in canonical {
        hex.push(HEX_DIGITS[(*byte >> 4) as usize] as char);
        hex.push(HEX_DIGITS[(*byte & 0x0f) as usize] as char);
    }
    format!("{PAYLOAD_MAGIC}:{schema_version}:{checksum:016x}:{hex}")
}

fn decode_hex(input: &str) -> Result<Vec<u8>, StationArrayError> {
    if !input.len().is_multiple_of(2) {
        return Err(StationArrayError::new(
            "INVALID_PAYLOAD_HEX",
            "台站阵列载荷十六进制长度必须为偶数",
        ));
    }
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    let mut index = 0;
    while index < bytes.len() {
        let hi = decode_nibble(bytes[index])?;
        let lo = decode_nibble(bytes[index + 1])?;
        out.push((hi << 4) | lo);
        index += 2;
    }
    Ok(out)
}

fn decode_nibble(byte: u8) -> Result<u8, StationArrayError> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        b'A'..=b'F' => Ok(byte - b'A' + 10),
        _ => Err(StationArrayError::new(
            "INVALID_PAYLOAD_HEX",
            "台站阵列载荷包含非法十六进制字符",
        )),
    }
}

struct ByteCursor<'a> {
    data: &'a [u8],
    offset: usize,
}

impl<'a> ByteCursor<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, offset: 0 }
    }

    fn take(&mut self, len: usize) -> Result<&'a [u8], StationArrayError> {
        let end = self
            .offset
            .checked_add(len)
            .ok_or_else(|| StationArrayError::new("CORRUPT_PAYLOAD", "台站阵列载荷长度溢出"))?;
        let slice = self.data.get(self.offset..end).ok_or_else(|| {
            StationArrayError::new("CORRUPT_PAYLOAD", "台站阵列载荷数据不完整或被截断")
        })?;
        self.offset = end;
        Ok(slice)
    }

    fn read_u8(&mut self) -> Result<u8, StationArrayError> {
        let slice = self.take(1)?;
        slice
            .first()
            .copied()
            .ok_or_else(|| StationArrayError::new("CORRUPT_PAYLOAD", "台站阵列载荷缺少字节字段"))
    }

    fn read_u16(&mut self) -> Result<u16, StationArrayError> {
        let slice = self.take(2)?;
        let arr: [u8; 2] = slice
            .try_into()
            .map_err(|_| StationArrayError::new("CORRUPT_PAYLOAD", "台站阵列载荷缺少短整数字段"))?;
        Ok(u16::from_le_bytes(arr))
    }

    fn read_u32(&mut self) -> Result<u32, StationArrayError> {
        let slice = self.take(4)?;
        let arr: [u8; 4] = slice
            .try_into()
            .map_err(|_| StationArrayError::new("CORRUPT_PAYLOAD", "台站阵列载荷缺少整数字段"))?;
        Ok(u32::from_le_bytes(arr))
    }

    fn read_f32(&mut self) -> Result<f32, StationArrayError> {
        let slice = self.take(4)?;
        let arr: [u8; 4] = slice.try_into().map_err(|_| {
            StationArrayError::new("CORRUPT_PAYLOAD", "台站阵列载荷缺少单精度浮点字段")
        })?;
        Ok(f32::from_le_bytes(arr))
    }

    fn read_f64(&mut self) -> Result<f64, StationArrayError> {
        let slice = self.take(8)?;
        let arr: [u8; 8] = slice.try_into().map_err(|_| {
            StationArrayError::new("CORRUPT_PAYLOAD", "台站阵列载荷缺少双精度浮点字段")
        })?;
        Ok(f64::from_le_bytes(arr))
    }

    fn read_string(&mut self) -> Result<String, StationArrayError> {
        let len = self.read_u32()? as usize;
        let slice = self.take(len)?;
        std::str::from_utf8(slice)
            .map(String::from)
            .map_err(|_| StationArrayError::new("INVALID_UTF8", "台站阵列载荷包含非法文本编码"))
    }
}

pub(crate) fn decode_payload(payload: &str) -> Result<InfrasoundArrayRegistry, StationArrayError> {
    let mut parts = payload.split(':');
    let magic = parts.next().ok_or_else(|| {
        StationArrayError::new("INVALID_PAYLOAD_FORMAT", "台站阵列载荷缺少协议头")
    })?;
    if magic != PAYLOAD_MAGIC {
        return Err(StationArrayError::new(
            "INVALID_PAYLOAD_MAGIC",
            "台站阵列载荷协议标识不匹配",
        ));
    }
    let version_str = parts.next().ok_or_else(|| {
        StationArrayError::new("INVALID_PAYLOAD_FORMAT", "台站阵列载荷缺少版本号")
    })?;
    let checksum_str = parts.next().ok_or_else(|| {
        StationArrayError::new("INVALID_PAYLOAD_FORMAT", "台站阵列载荷缺少校验和字段")
    })?;
    let hex_str = parts.next().ok_or_else(|| {
        StationArrayError::new("INVALID_PAYLOAD_FORMAT", "台站阵列载荷缺少数据体")
    })?;
    if parts.next().is_some() {
        return Err(StationArrayError::new(
            "INVALID_PAYLOAD_FORMAT",
            "台站阵列载荷包含多余分段",
        ));
    }
    let header_version = version_str.parse::<u32>().map_err(|_| {
        StationArrayError::new("INVALID_SCHEMA_VERSION", "台站阵列载荷版本号格式无效")
    })?;
    if header_version != INFRASOUND_ARRAY_SCHEMA_VERSION {
        return Err(StationArrayError::new(
            "UNSUPPORTED_SCHEMA_VERSION",
            "不支持的台站阵列载荷架构版本",
        ));
    }
    if checksum_str.len() != 16 {
        return Err(StationArrayError::new(
            "INVALID_CHECKSUM_FORMAT",
            "台站阵列载荷校验和长度必须为十六位十六进制字符",
        ));
    }
    let expected_checksum = u64::from_str_radix(checksum_str, 16).map_err(|_| {
        StationArrayError::new("INVALID_CHECKSUM_FORMAT", "台站阵列载荷校验和格式无效")
    })?;
    let canonical = decode_hex(hex_str)?;
    let actual_checksum = fnv1a_64(&canonical);
    if actual_checksum != expected_checksum {
        return Err(StationArrayError::new(
            "CHECKSUM_MISMATCH",
            "台站阵列载荷校验和不匹配，数据可能已损坏或被篡改",
        ));
    }

    let mut cursor = ByteCursor::new(&canonical);
    let schema_version = cursor.read_u32()?;
    if schema_version != header_version {
        return Err(StationArrayError::new(
            "SCHEMA_VERSION_MISMATCH",
            "台站阵列载荷头版本号与数据体版本号不一致",
        ));
    }
    let station_count = cursor.read_u32()? as usize;
    let mut stations = BTreeMap::new();
    for _ in 0..station_count {
        let key = cursor.read_string()?;
        let station_id = cursor.read_string()?;
        if key != station_id {
            return Err(StationArrayError::new(
                "STATION_KEY_MISMATCH",
                "台站索引键与台站标识不一致",
            ));
        }
        let station_name_zh = cursor.read_string()?;
        let latitude_deg = cursor.read_f64()?;
        let longitude_deg = cursor.read_f64()?;
        let elevation_m = cursor.read_f32()?;
        let sample_rate_hz = cursor.read_f32()?;
        let wind_filter_ports = cursor.read_u16()?;
        let element_count = cursor.read_u32()? as usize;
        let mut elements = BTreeMap::new();
        for _ in 0..element_count {
            let elem_key = cursor.read_string()?;
            let element_id = cursor.read_string()?;
            if elem_key != element_id {
                return Err(StationArrayError::new(
                    "ELEMENT_KEY_MISMATCH",
                    "阵元索引键与阵元标识不一致",
                ));
            }
            let sensor_kind = byte_to_sensor_kind(cursor.read_u8()?)?;
            let east_offset_m = cursor.read_f64()?;
            let north_offset_m = cursor.read_f64()?;
            let elevation_offset_m = cursor.read_f64()?;
            let sensitivity_counts_per_unit = cursor.read_f64()?;
            let low_cutoff_hz = cursor.read_f32()?;
            let high_cutoff_hz = cursor.read_f32()?;
            let health = byte_to_health(cursor.read_u8()?)?;
            let tag_count = cursor.read_u32()? as usize;
            let mut tags = BTreeSet::new();
            for _ in 0..tag_count {
                let tag = cursor.read_string()?;
                tags.insert(tag);
            }
            elements.insert(
                elem_key,
                ArrayElementSpec {
                    element_id,
                    sensor_kind,
                    east_offset_m,
                    north_offset_m,
                    elevation_offset_m,
                    sensitivity_counts_per_unit,
                    low_cutoff_hz,
                    high_cutoff_hz,
                    health,
                    tags,
                },
            );
        }
        stations.insert(
            key,
            StationArrayProfile {
                station_id,
                station_name_zh,
                latitude_deg,
                longitude_deg,
                elevation_m,
                sample_rate_hz,
                wind_filter_ports,
                elements,
            },
        );
    }
    if cursor.offset != canonical.len() {
        return Err(StationArrayError::new(
            "TRAILING_BYTES",
            "台站阵列载荷存在多余尾随字节",
        ));
    }

    let registry = InfrasoundArrayRegistry {
        schema_version,
        stations,
        checksum_fnv1a64: actual_checksum,
    };
    registry.validate_all()?;
    Ok(registry)
}
