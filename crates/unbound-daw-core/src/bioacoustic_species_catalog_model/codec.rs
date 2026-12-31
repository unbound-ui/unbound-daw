use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use super::types::{
    BIOACOUSTIC_CATALOG_SCHEMA_VERSION, BioacousticCatalogError, BioacousticSpeciesCatalog,
    ConservationStatus, MonitoringSiteProfile, SpeciesCallRecord, SpeciesVocalSignature,
    TaxonClass, VerificationState,
};

const PAYLOAD_MAGIC: &str = "BSC1";
const DIGEST_DOMAIN_TAG: &[u8] = b"BIOACOUSTIC_CATALOG_V1";

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

fn push_len_bytes(out: &mut Vec<u8>, bytes: &[u8]) {
    out.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
    out.extend_from_slice(bytes);
}

fn taxon_to_u8(taxon: TaxonClass) -> u8 {
    match taxon {
        TaxonClass::Bird => 0,
        TaxonClass::Amphibian => 1,
        TaxonClass::Mammal => 2,
        TaxonClass::Insect => 3,
        TaxonClass::Unknown => 4,
    }
}

fn taxon_from_u8(value: u8) -> Result<TaxonClass, BioacousticCatalogError> {
    match value {
        0 => Ok(TaxonClass::Bird),
        1 => Ok(TaxonClass::Amphibian),
        2 => Ok(TaxonClass::Mammal),
        3 => Ok(TaxonClass::Insect),
        4 => Ok(TaxonClass::Unknown),
        _ => Err(BioacousticCatalogError::new(
            "INVALID_TAXON_CODE",
            format!("无法识别的物种分类编码：{value}"),
        )),
    }
}

fn status_to_u8(status: ConservationStatus) -> u8 {
    match status {
        ConservationStatus::LeastConcern => 0,
        ConservationStatus::NearThreatened => 1,
        ConservationStatus::Vulnerable => 2,
        ConservationStatus::Endangered => 3,
        ConservationStatus::CriticallyEndangered => 4,
        ConservationStatus::DataDeficient => 5,
    }
}

fn status_from_u8(value: u8) -> Result<ConservationStatus, BioacousticCatalogError> {
    match value {
        0 => Ok(ConservationStatus::LeastConcern),
        1 => Ok(ConservationStatus::NearThreatened),
        2 => Ok(ConservationStatus::Vulnerable),
        3 => Ok(ConservationStatus::Endangered),
        4 => Ok(ConservationStatus::CriticallyEndangered),
        5 => Ok(ConservationStatus::DataDeficient),
        _ => Err(BioacousticCatalogError::new(
            "INVALID_STATUS_CODE",
            format!("无法识别的保护等级编码：{value}"),
        )),
    }
}

fn verification_to_u8(state: VerificationState) -> u8 {
    match state {
        VerificationState::PendingReview => 0,
        VerificationState::Confirmed => 1,
        VerificationState::Rejected => 2,
        VerificationState::Uncertain => 3,
    }
}

fn verification_from_u8(value: u8) -> Result<VerificationState, BioacousticCatalogError> {
    match value {
        0 => Ok(VerificationState::PendingReview),
        1 => Ok(VerificationState::Confirmed),
        2 => Ok(VerificationState::Rejected),
        3 => Ok(VerificationState::Uncertain),
        _ => Err(BioacousticCatalogError::new(
            "INVALID_VERIFICATION_CODE",
            format!("无法识别的复核状态编码：{value}"),
        )),
    }
}

fn encode_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

fn decode_hex_string(hex: &str) -> Result<String, BioacousticCatalogError> {
    if !hex.len().is_multiple_of(2) {
        return Err(BioacousticCatalogError::new(
            "INVALID_HEX_LENGTH",
            "载荷字段十六进制长度非法",
        ));
    }
    let raw = hex.as_bytes();
    let mut bytes = Vec::with_capacity(raw.len() / 2);
    let mut idx = 0usize;
    while idx < raw.len() {
        let hi = decode_nibble(raw[idx])?;
        let lo = decode_nibble(raw[idx + 1])?;
        bytes.push((hi << 4) | lo);
        idx += 2;
    }
    String::from_utf8(bytes)
        .map_err(|_| BioacousticCatalogError::new("INVALID_UTF8", "载荷字段包含非法 UTF-8 字节"))
}

fn decode_nibble(byte: u8) -> Result<u8, BioacousticCatalogError> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        _ => Err(BioacousticCatalogError::new(
            "INVALID_HEX_CHAR",
            "载荷字段包含非法十六进制字符",
        )),
    }
}

fn parse_u32_field(text: &str, err_msg: &str) -> Result<u32, BioacousticCatalogError> {
    text.parse::<u32>()
        .map_err(|_| BioacousticCatalogError::new("INVALID_U32", err_msg))
}

fn parse_u64_field(text: &str, err_msg: &str) -> Result<u64, BioacousticCatalogError> {
    text.parse::<u64>()
        .map_err(|_| BioacousticCatalogError::new("INVALID_U64", err_msg))
}

fn parse_u8_field(text: &str, err_msg: &str) -> Result<u8, BioacousticCatalogError> {
    text.parse::<u8>()
        .map_err(|_| BioacousticCatalogError::new("INVALID_U8", err_msg))
}

fn parse_usize_field(text: &str, err_msg: &str) -> Result<usize, BioacousticCatalogError> {
    text.parse::<usize>()
        .map_err(|_| BioacousticCatalogError::new("INVALID_USIZE", err_msg))
}

fn parse_hex_u32_f32(text: &str, err_msg: &str) -> Result<f32, BioacousticCatalogError> {
    if text.len() != 8
        || !text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(BioacousticCatalogError::new("INVALID_F32_HEX", err_msg));
    }
    let bits = u32::from_str_radix(text, 16)
        .map_err(|_| BioacousticCatalogError::new("INVALID_F32_HEX", err_msg))?;
    Ok(f32::from_bits(bits))
}

fn parse_hex_u64_f64(text: &str, err_msg: &str) -> Result<f64, BioacousticCatalogError> {
    if text.len() != 16
        || !text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(BioacousticCatalogError::new("INVALID_F64_HEX", err_msg));
    }
    let bits = u64::from_str_radix(text, 16)
        .map_err(|_| BioacousticCatalogError::new("INVALID_F64_HEX", err_msg))?;
    Ok(f64::from_bits(bits))
}

fn parse_hex_u64(text: &str, err_msg: &str) -> Result<u64, BioacousticCatalogError> {
    if text.len() != 16
        || !text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(BioacousticCatalogError::new(
            "INVALID_CHECKSUM_HEX",
            err_msg,
        ));
    }
    u64::from_str_radix(text, 16)
        .map_err(|_| BioacousticCatalogError::new("INVALID_CHECKSUM_HEX", err_msg))
}

fn encode_tags(tags: &BTreeSet<String>) -> String {
    if tags.is_empty() {
        return String::from("-");
    }
    let mut parts = Vec::with_capacity(tags.len());
    for tag in tags {
        parts.push(encode_hex(tag.as_bytes()));
    }
    parts.join(",")
}

fn decode_tags(text: &str) -> Result<BTreeSet<String>, BioacousticCatalogError> {
    let mut tags = BTreeSet::new();
    if text == "-" {
        return Ok(tags);
    }
    for part in text.split(',') {
        let tag = decode_hex_string(part)?;
        if !tags.insert(tag) {
            return Err(BioacousticCatalogError::new(
                "DUPLICATE_TAG",
                "载荷物种标签存在重复项",
            ));
        }
    }
    Ok(tags)
}

fn decode_species_line(fields: &[&str]) -> Result<SpeciesVocalSignature, BioacousticCatalogError> {
    if fields.len() != 13 {
        return Err(BioacousticCatalogError::new(
            "INVALID_SPECIES_RECORD",
            "载荷物种记录字段数量非法",
        ));
    }
    Ok(SpeciesVocalSignature {
        species_id: decode_hex_string(fields[1])?,
        scientific_name: decode_hex_string(fields[2])?,
        common_name_zh: decode_hex_string(fields[3])?,
        taxon_class: taxon_from_u8(parse_u8_field(fields[4], "物种分类编码非法")?)?,
        conservation_status: status_from_u8(parse_u8_field(fields[5], "保护等级编码非法")?)?,
        min_freq_hz: parse_hex_u32_f32(fields[6], "最低频率位模式非法")?,
        max_freq_hz: parse_hex_u32_f32(fields[7], "最高频率位模式非法")?,
        peak_freq_hz: parse_hex_u32_f32(fields[8], "峰值频率位模式非法")?,
        min_duration_ms: parse_u32_field(fields[9], "最小时长字段非法")?,
        max_duration_ms: parse_u32_field(fields[10], "最大时长字段非法")?,
        min_snr_db: parse_hex_u32_f32(fields[11], "最小信噪比位模式非法")?,
        tags: decode_tags(fields[12])?,
    })
}

fn decode_site_line(fields: &[&str]) -> Result<MonitoringSiteProfile, BioacousticCatalogError> {
    if fields.len() != 9 {
        return Err(BioacousticCatalogError::new(
            "INVALID_SITE_RECORD",
            "载荷监测样点字段数量非法",
        ));
    }
    Ok(MonitoringSiteProfile {
        site_id: decode_hex_string(fields[1])?,
        site_name_zh: decode_hex_string(fields[2])?,
        latitude_deg: parse_hex_u64_f64(fields[3], "纬度位模式非法")?,
        longitude_deg: parse_hex_u64_f64(fields[4], "经度位模式非法")?,
        elevation_m: parse_hex_u32_f32(fields[5], "海拔位模式非法")?,
        habitat_zh: decode_hex_string(fields[6])?,
        mic_sensitivity_dbfs_per_pa: parse_hex_u32_f32(fields[7], "麦克风灵敏度位模式非法")?,
        sample_rate_hz: parse_u32_field(fields[8], "采样率字段非法")?,
    })
}

fn decode_call_record_line(fields: &[&str]) -> Result<SpeciesCallRecord, BioacousticCatalogError> {
    if fields.len() != 11 {
        return Err(BioacousticCatalogError::new(
            "INVALID_CALL_RECORD",
            "载荷叫声事件字段数量非法",
        ));
    }
    Ok(SpeciesCallRecord {
        record_id: parse_u64_field(fields[1], "叫声记录编号非法")?,
        site_id: decode_hex_string(fields[2])?,
        species_id: decode_hex_string(fields[3])?,
        start_timestamp_ms: parse_u64_field(fields[4], "起始时间戳字段非法")?,
        duration_ms: parse_u32_field(fields[5], "持续时长字段非法")?,
        peak_freq_hz: parse_hex_u32_f32(fields[6], "叫声峰值频率位模式非法")?,
        snr_db: parse_hex_u32_f32(fields[7], "叫声信噪比位模式非法")?,
        confidence: parse_hex_u32_f32(fields[8], "检测置信度位模式非法")?,
        state: verification_from_u8(parse_u8_field(fields[9], "复核状态编码非法")?)?,
        reviewer_note_zh: decode_hex_string(fields[10])?,
    })
}

impl BioacousticSpeciesCatalog {
    pub fn recompute_checksum(&mut self) -> u64 {
        let canonical = self.canonical_digest_bytes();
        self.checksum_fnv1a64 = fnv1a_64(&canonical);
        self.checksum_fnv1a64
    }

    pub fn canonical_digest_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(DIGEST_DOMAIN_TAG);
        out.extend_from_slice(&self.schema_version.to_le_bytes());

        out.extend_from_slice(&(self.species.len() as u64).to_le_bytes());
        for (key, sig) in &self.species {
            push_len_bytes(&mut out, key.as_bytes());
            push_len_bytes(&mut out, sig.species_id.as_bytes());
            push_len_bytes(&mut out, sig.scientific_name.as_bytes());
            push_len_bytes(&mut out, sig.common_name_zh.as_bytes());
            out.push(taxon_to_u8(sig.taxon_class));
            out.push(status_to_u8(sig.conservation_status));
            out.extend_from_slice(&sig.min_freq_hz.to_bits().to_le_bytes());
            out.extend_from_slice(&sig.max_freq_hz.to_bits().to_le_bytes());
            out.extend_from_slice(&sig.peak_freq_hz.to_bits().to_le_bytes());
            out.extend_from_slice(&sig.min_duration_ms.to_le_bytes());
            out.extend_from_slice(&sig.max_duration_ms.to_le_bytes());
            out.extend_from_slice(&sig.min_snr_db.to_bits().to_le_bytes());
            out.extend_from_slice(&(sig.tags.len() as u64).to_le_bytes());
            for tag in &sig.tags {
                push_len_bytes(&mut out, tag.as_bytes());
            }
        }

        out.extend_from_slice(&(self.sites.len() as u64).to_le_bytes());
        for (key, site) in &self.sites {
            push_len_bytes(&mut out, key.as_bytes());
            push_len_bytes(&mut out, site.site_id.as_bytes());
            push_len_bytes(&mut out, site.site_name_zh.as_bytes());
            out.extend_from_slice(&site.latitude_deg.to_bits().to_le_bytes());
            out.extend_from_slice(&site.longitude_deg.to_bits().to_le_bytes());
            out.extend_from_slice(&site.elevation_m.to_bits().to_le_bytes());
            push_len_bytes(&mut out, site.habitat_zh.as_bytes());
            out.extend_from_slice(&site.mic_sensitivity_dbfs_per_pa.to_bits().to_le_bytes());
            out.extend_from_slice(&site.sample_rate_hz.to_le_bytes());
        }

        out.extend_from_slice(&(self.records.len() as u64).to_le_bytes());
        for (key, rec) in &self.records {
            out.extend_from_slice(&key.to_le_bytes());
            out.extend_from_slice(&rec.record_id.to_le_bytes());
            push_len_bytes(&mut out, rec.site_id.as_bytes());
            push_len_bytes(&mut out, rec.species_id.as_bytes());
            out.extend_from_slice(&rec.start_timestamp_ms.to_le_bytes());
            out.extend_from_slice(&rec.duration_ms.to_le_bytes());
            out.extend_from_slice(&rec.peak_freq_hz.to_bits().to_le_bytes());
            out.extend_from_slice(&rec.snr_db.to_bits().to_le_bytes());
            out.extend_from_slice(&rec.confidence.to_bits().to_le_bytes());
            out.push(verification_to_u8(rec.state));
            push_len_bytes(&mut out, rec.reviewer_note_zh.as_bytes());
        }

        out
    }

    pub fn to_extra_field_payload(&mut self) -> Result<String, BioacousticCatalogError> {
        self.validate_all()?;
        let checksum = self.recompute_checksum();
        let mut out = String::new();
        let _ = writeln!(
            &mut out,
            "{PAYLOAD_MAGIC}|{}|{checksum:016x}|{}|{}|{}",
            self.schema_version,
            self.species.len(),
            self.sites.len(),
            self.records.len()
        );
        for sig in self.species.values() {
            let _ = writeln!(
                &mut out,
                "S|{}|{}|{}|{}|{}|{:08x}|{:08x}|{:08x}|{}|{}|{:08x}|{}",
                encode_hex(sig.species_id.as_bytes()),
                encode_hex(sig.scientific_name.as_bytes()),
                encode_hex(sig.common_name_zh.as_bytes()),
                taxon_to_u8(sig.taxon_class),
                status_to_u8(sig.conservation_status),
                sig.min_freq_hz.to_bits(),
                sig.max_freq_hz.to_bits(),
                sig.peak_freq_hz.to_bits(),
                sig.min_duration_ms,
                sig.max_duration_ms,
                sig.min_snr_db.to_bits(),
                encode_tags(&sig.tags)
            );
        }
        for site in self.sites.values() {
            let _ = writeln!(
                &mut out,
                "T|{}|{}|{:016x}|{:016x}|{:08x}|{}|{:08x}|{}",
                encode_hex(site.site_id.as_bytes()),
                encode_hex(site.site_name_zh.as_bytes()),
                site.latitude_deg.to_bits(),
                site.longitude_deg.to_bits(),
                site.elevation_m.to_bits(),
                encode_hex(site.habitat_zh.as_bytes()),
                site.mic_sensitivity_dbfs_per_pa.to_bits(),
                site.sample_rate_hz
            );
        }
        for rec in self.records.values() {
            let _ = writeln!(
                &mut out,
                "R|{}|{}|{}|{}|{}|{:08x}|{:08x}|{:08x}|{}|{}",
                rec.record_id,
                encode_hex(rec.site_id.as_bytes()),
                encode_hex(rec.species_id.as_bytes()),
                rec.start_timestamp_ms,
                rec.duration_ms,
                rec.peak_freq_hz.to_bits(),
                rec.snr_db.to_bits(),
                rec.confidence.to_bits(),
                verification_to_u8(rec.state),
                encode_hex(rec.reviewer_note_zh.as_bytes())
            );
        }
        Ok(out)
    }

    pub fn from_extra_field_payload(payload: &str) -> Result<Self, BioacousticCatalogError> {
        let mut lines = payload.lines();
        let Some(header) = lines.next() else {
            return Err(BioacousticCatalogError::new(
                "EMPTY_PAYLOAD",
                "物种目录载荷为空",
            ));
        };
        let header_fields: Vec<&str> = header.split('|').collect();
        if header_fields.len() != 6 || header_fields[0] != PAYLOAD_MAGIC {
            return Err(BioacousticCatalogError::new(
                "INVALID_HEADER",
                "物种目录载荷头格式非法",
            ));
        }
        let schema_version = parse_u32_field(header_fields[1], "载荷架构版本非法")?;
        if schema_version != BIOACOUSTIC_CATALOG_SCHEMA_VERSION {
            return Err(BioacousticCatalogError::new(
                "UNSUPPORTED_SCHEMA_VERSION",
                format!("不支持的物种目录架构版本：{schema_version}"),
            ));
        }
        let expected_checksum = parse_hex_u64(header_fields[2], "载荷校验和格式非法")?;
        let species_count = parse_usize_field(header_fields[3], "物种条目数非法")?;
        let site_count = parse_usize_field(header_fields[4], "样点条目数非法")?;
        let record_count = parse_usize_field(header_fields[5], "叫声记录条目数非法")?;

        let mut species = BTreeMap::new();
        let mut sites = BTreeMap::new();
        let mut records = BTreeMap::new();

        for line in lines {
            if line.is_empty() {
                return Err(BioacousticCatalogError::new(
                    "EMPTY_PAYLOAD_LINE",
                    "物种目录载荷包含非法空行",
                ));
            }
            let fields: Vec<&str> = line.split('|').collect();
            match fields.first().copied() {
                Some("S") => {
                    let sig = decode_species_line(&fields)?;
                    if species.insert(sig.species_id.clone(), sig).is_some() {
                        return Err(BioacousticCatalogError::new(
                            "DUPLICATE_SPECIES_ID",
                            "载荷中存在重复的物种编号",
                        ));
                    }
                }
                Some("T") => {
                    let site = decode_site_line(&fields)?;
                    if sites.insert(site.site_id.clone(), site).is_some() {
                        return Err(BioacousticCatalogError::new(
                            "DUPLICATE_SITE_ID",
                            "载荷中存在重复的监测样点编号",
                        ));
                    }
                }
                Some("R") => {
                    let rec = decode_call_record_line(&fields)?;
                    if records.insert(rec.record_id, rec).is_some() {
                        return Err(BioacousticCatalogError::new(
                            "DUPLICATE_RECORD_ID",
                            "载荷中存在重复的叫声记录编号",
                        ));
                    }
                }
                _ => {
                    return Err(BioacousticCatalogError::new(
                        "UNKNOWN_RECORD_TAG",
                        "载荷包含未知的记录行类型",
                    ));
                }
            }
        }

        if species.len() != species_count
            || sites.len() != site_count
            || records.len() != record_count
        {
            return Err(BioacousticCatalogError::new(
                "RECORD_COUNT_MISMATCH",
                "载荷记录数量与头信息声明不一致",
            ));
        }

        let mut catalog = Self {
            schema_version,
            species,
            sites,
            records,
            checksum_fnv1a64: expected_checksum,
        };
        catalog.validate_all()?;
        let actual_checksum = catalog.recompute_checksum();
        if actual_checksum != expected_checksum {
            return Err(BioacousticCatalogError::new(
                "CHECKSUM_MISMATCH",
                format!(
                    "物种目录校验和不匹配：期望 {expected_checksum:016x}，实际 {actual_checksum:016x}"
                ),
            ));
        }
        Ok(catalog)
    }
}
