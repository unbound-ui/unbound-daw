use std::collections::{BTreeMap, BTreeSet};

const UMID_BASIC_LEN: usize = 32;
const UMID_EXTENDED_LEN: usize = 64;
const ORIGINATOR_REF_LEN: usize = 32;
const UMID_UL_LEN: usize = 12;
const UMID_UL_HEADER: [u8; 4] = [0x06, 0x0A, 0x2B, 0x34];
const UMID_UL_CATEGORY: u8 = 0x01;
const UMID_UL_DESIGNATOR: u8 = 0x01;
const UMID_UL_STRUCTURE: u8 = 0x01;
const UMID_UL_VERSION_LATEST: u8 = 0x05;
const UMID_UL_VERSION_LEGACY: u8 = 0x01;
const UMID_UL_ITEM: u8 = 0x01;
const UMID_UL_ORG_SMPTE: u8 = 0x01;
const UMID_LENGTH_BASIC: u8 = 0x13;
const UMID_LENGTH_EXTENDED: u8 = 0x33;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum UmidForm {
    Absent,
    BasicZeroPadded64,
    Basic32,
    Extended64,
    Malformed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum UmidMaterialType {
    Picture,
    Audio,
    Data,
    Other,
    SinglePictureGroup,
    SingleAudioGroup,
    SingleDataGroup,
    SingleOtherGroup,
    Unknown(u8),
}

impl UmidMaterialType {
    pub fn from_byte(byte: u8) -> Self {
        match byte {
            0x01 => Self::Picture,
            0x02 => Self::Audio,
            0x03 => Self::Data,
            0x04 => Self::Other,
            0x0D => Self::SinglePictureGroup,
            0x0E => Self::SingleAudioGroup,
            0x0F => Self::SingleDataGroup,
            0x10 => Self::SingleOtherGroup,
            other => Self::Unknown(other),
        }
    }

    pub fn to_byte(self) -> u8 {
        match self {
            Self::Picture => 0x01,
            Self::Audio => 0x02,
            Self::Data => 0x03,
            Self::Other => 0x04,
            Self::SinglePictureGroup => 0x0D,
            Self::SingleAudioGroup => 0x0E,
            Self::SingleDataGroup => 0x0F,
            Self::SingleOtherGroup => 0x10,
            Self::Unknown(value) => value,
        }
    }

    pub fn is_audio_related(self) -> bool {
        matches!(self, Self::Audio | Self::SingleAudioGroup)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UmidUniversalLabel {
    pub bytes: [u8; UMID_UL_LEN],
}

impl UmidUniversalLabel {
    pub fn new(version: u8, material_type: UmidMaterialType, creation_method: u8) -> Self {
        Self {
            bytes: [
                UMID_UL_HEADER[0],
                UMID_UL_HEADER[1],
                UMID_UL_HEADER[2],
                UMID_UL_HEADER[3],
                UMID_UL_CATEGORY,
                UMID_UL_DESIGNATOR,
                UMID_UL_STRUCTURE,
                version,
                UMID_UL_ITEM,
                UMID_UL_ORG_SMPTE,
                material_type.to_byte(),
                creation_method,
            ],
        }
    }

    pub fn version(&self) -> u8 {
        self.bytes[7]
    }

    pub fn material_type(&self) -> UmidMaterialType {
        UmidMaterialType::from_byte(self.bytes[10])
    }

    pub fn creation_method(&self) -> u8 {
        self.bytes[11]
    }

    pub fn has_valid_prefix(&self) -> bool {
        self.bytes[0..4] == UMID_UL_HEADER
            && self.bytes[4] == UMID_UL_CATEGORY
            && self.bytes[5] == UMID_UL_DESIGNATOR
            && self.bytes[6] == UMID_UL_STRUCTURE
            && self.bytes[8] == UMID_UL_ITEM
            && self.bytes[9] == UMID_UL_ORG_SMPTE
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UmidSourcePack {
    pub time_date: [u8; 8],
    pub spatial_coords: [u8; 12],
    pub country_org_user: [u8; 12],
}

impl UmidSourcePack {
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        let mut time_date = [0u8; 8];
        let mut spatial_coords = [0u8; 12];
        let mut country_org_user = [0u8; 12];
        time_date.copy_from_slice(&bytes[0..8]);
        spatial_coords.copy_from_slice(&bytes[8..20]);
        country_org_user.copy_from_slice(&bytes[20..32]);
        Self {
            time_date,
            spatial_coords,
            country_org_user,
        }
    }

    pub fn is_all_zero(&self) -> bool {
        self.time_date.iter().all(|b| *b == 0)
            && self.spatial_coords.iter().all(|b| *b == 0)
            && self.country_org_user.iter().all(|b| *b == 0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedUmid {
    pub form: UmidForm,
    pub label: UmidUniversalLabel,
    pub length_byte: u8,
    pub instance_number: u32,
    pub material_number: [u8; 16],
    pub source_pack: Option<UmidSourcePack>,
}

impl ParsedUmid {
    pub fn is_material_number_zero(&self) -> bool {
        self.material_number.iter().all(|b| *b == 0)
    }

    pub fn canonical_hex(&self) -> String {
        let mut out = String::with_capacity(if self.source_pack.is_some() { 128 } else { 64 });
        push_hex(&mut out, &self.label.bytes);
        push_hex(&mut out, &[self.length_byte]);
        let inst = self.instance_number.to_be_bytes();
        push_hex(&mut out, &inst[1..4]);
        push_hex(&mut out, &self.material_number);
        if let Some(pack) = &self.source_pack {
            push_hex(&mut out, &pack.time_date);
            push_hex(&mut out, &pack.spatial_coords);
            push_hex(&mut out, &pack.country_org_user);
        }
        out
    }

    pub fn material_number_hex(&self) -> String {
        let mut out = String::with_capacity(32);
        push_hex(&mut out, &self.material_number);
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EbuR99OriginatorRef {
    pub country_code: String,
    pub organisation_code: String,
    pub serial_number: String,
    pub origination_time: String,
    pub random_number: String,
}

impl EbuR99OriginatorRef {
    pub fn format_fixed32(&self) -> Result<[u8; ORIGINATOR_REF_LEN], String> {
        let combined = format!(
            "{}{}{}{}{}",
            self.country_code,
            self.organisation_code,
            self.serial_number,
            self.origination_time,
            self.random_number
        );
        let raw = combined.as_bytes();
        if raw.len() != ORIGINATOR_REF_LEN {
            return Err(format!(
                "OriginatorReference 拼接长度必须为 32 字节，实际为 {} 字节",
                raw.len()
            ));
        }
        let mut slot = [0u8; ORIGINATOR_REF_LEN];
        slot.copy_from_slice(raw);
        let _ = parse_ebu_r99_originator_ref(&slot, true)?;
        Ok(slot)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BwfIssueSeverity {
    Error,
    Warning,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BwfIssueCode {
    UmidInvalidLength,
    UmidAbsentNotAllowed,
    UmidUnexpectedPresenceInV0,
    UmidInvalidUniversalLabelPrefix,
    UmidLegacyVersionUsed,
    UmidUnknownMaterialType,
    UmidNonAudioMaterialType,
    UmidInvalidCreationMethod,
    UmidLengthByteMismatch,
    UmidZeroMaterialNumber,
    UmidExtendedRequired,
    UmidZeroSourcePack,
    OriginatorRefEmpty,
    OriginatorRefNonPrintableAscii,
    OriginatorRefInvalidCountryCode,
    OriginatorRefInvalidOrganisationCode,
    OriginatorRefInvalidSerialNumber,
    OriginatorRefInvalidOriginationTime,
    OriginatorRefInvalidRandomNumber,
    DuplicateUmid,
    DuplicateMaterialNumberDifferentInstance,
    DuplicateOriginatorRef,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BwfValidationIssue {
    pub severity: BwfIssueSeverity,
    pub code: BwfIssueCode,
    pub asset_id: String,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BwfValidationPolicy {
    pub allow_absent_umid: bool,
    pub allow_legacy_ul_version: bool,
    pub require_audio_material_type: bool,
    pub require_extended_umid: bool,
    pub require_nonzero_material_number: bool,
    pub require_ebu_r99_format: bool,
    pub require_numeric_serial: bool,
}

impl BwfValidationPolicy {
    pub fn broadcast_strict() -> Self {
        Self {
            allow_absent_umid: false,
            allow_legacy_ul_version: false,
            require_audio_material_type: true,
            require_extended_umid: false,
            require_nonzero_material_number: true,
            require_ebu_r99_format: true,
            require_numeric_serial: true,
        }
    }

    pub fn studio_compatible() -> Self {
        Self {
            allow_absent_umid: true,
            allow_legacy_ul_version: true,
            require_audio_material_type: false,
            require_extended_umid: false,
            require_nonzero_material_number: true,
            require_ebu_r99_format: true,
            require_numeric_serial: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BwfIdentityRecord {
    pub asset_id: String,
    pub bext_version: u16,
    pub umid_slot: [u8; UMID_EXTENDED_LEN],
    pub originator_reference: [u8; ORIGINATOR_REF_LEN],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BwfValidationReport {
    pub asset_id: String,
    pub umid_form: UmidForm,
    pub parsed_umid: Option<ParsedUmid>,
    pub parsed_originator_ref: Option<EbuR99OriginatorRef>,
    pub issues: Vec<BwfValidationIssue>,
}

impl BwfValidationReport {
    pub fn is_valid(&self) -> bool {
        !self
            .issues
            .iter()
            .any(|item| item.severity == BwfIssueSeverity::Error)
    }

    pub fn error_count(&self) -> usize {
        self.issues
            .iter()
            .filter(|item| item.severity == BwfIssueSeverity::Error)
            .count()
    }

    pub fn warning_count(&self) -> usize {
        self.issues
            .iter()
            .filter(|item| item.severity == BwfIssueSeverity::Warning)
            .count()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BwfAuditReport {
    pub total_assets: usize,
    pub valid_assets: usize,
    pub invalid_assets: usize,
    pub unique_umids: usize,
    pub unique_material_numbers: usize,
    pub unique_originator_refs: usize,
    pub reports: Vec<BwfValidationReport>,
    pub ledger_issues: Vec<BwfValidationIssue>,
}

impl BwfAuditReport {
    pub fn is_all_clean(&self) -> bool {
        self.invalid_assets == 0
            && !self
                .ledger_issues
                .iter()
                .any(|item| item.severity == BwfIssueSeverity::Error)
    }
}

#[derive(Debug, Default, Clone)]
pub struct BwfIdentityLedger {
    umid_to_assets: BTreeMap<String, BTreeSet<String>>,
    material_to_instances: BTreeMap<String, BTreeSet<(u32, String)>>,
    originator_ref_to_assets: BTreeMap<String, BTreeSet<String>>,
}

impl BwfIdentityLedger {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn audit_batch(
        &mut self,
        records: &[BwfIdentityRecord],
        policy: BwfValidationPolicy,
    ) -> BwfAuditReport {
        let mut reports = Vec::with_capacity(records.len());
        let mut ledger_issues = Vec::new();
        let mut valid_assets = 0usize;

        for record in records {
            let report = validate_bwf_identity_record(record, policy);
            if report.is_valid() {
                valid_assets += 1;
            }
            if let Some(umid) = &report.parsed_umid {
                let full_hex = umid.canonical_hex();
                let mat_hex = umid.material_number_hex();

                let seen_assets = self.umid_to_assets.entry(full_hex).or_default();
                if let Some(existing_id) = seen_assets.iter().next() {
                    ledger_issues.push(BwfValidationIssue {
                        severity: BwfIssueSeverity::Error,
                        code: BwfIssueCode::DuplicateUmid,
                        asset_id: record.asset_id.clone(),
                        message: format!("检测到重复 UMID，已存在于素材 {}", existing_id),
                    });
                }
                seen_assets.insert(record.asset_id.clone());

                let mat_entries = self.material_to_instances.entry(mat_hex).or_default();
                if mat_entries
                    .iter()
                    .any(|(inst, asset)| *inst != umid.instance_number && asset != &record.asset_id)
                {
                    ledger_issues.push(BwfValidationIssue {
                        severity: BwfIssueSeverity::Warning,
                        code: BwfIssueCode::DuplicateMaterialNumberDifferentInstance,
                        asset_id: record.asset_id.clone(),
                        message: format!(
                            "检测到相同 MaterialNumber 但不同 InstanceNumber ({})",
                            umid.instance_number
                        ),
                    });
                }
                mat_entries.insert((umid.instance_number, record.asset_id.clone()));
            }

            let trimmed_ref = trim_ascii_padding(&record.originator_reference);
            if !trimmed_ref.is_empty() {
                let ref_key = String::from_utf8_lossy(trimmed_ref).into_owned();
                let ref_assets = self.originator_ref_to_assets.entry(ref_key).or_default();
                if let Some(existing_id) = ref_assets.iter().next() {
                    ledger_issues.push(BwfValidationIssue {
                        severity: BwfIssueSeverity::Error,
                        code: BwfIssueCode::DuplicateOriginatorRef,
                        asset_id: record.asset_id.clone(),
                        message: format!(
                            "检测到重复 OriginatorReference，已存在于素材 {}",
                            existing_id
                        ),
                    });
                }
                ref_assets.insert(record.asset_id.clone());
            }

            reports.push(report);
        }

        let total_assets = records.len();
        BwfAuditReport {
            total_assets,
            valid_assets,
            invalid_assets: total_assets.saturating_sub(valid_assets),
            unique_umids: self.umid_to_assets.len(),
            unique_material_numbers: self.material_to_instances.len(),
            unique_originator_refs: self.originator_ref_to_assets.len(),
            reports,
            ledger_issues,
        }
    }
}

pub fn parse_umid_hex(input: &str) -> Result<Vec<u8>, String> {
    let compact: String = input
        .chars()
        .filter(|ch| !ch.is_ascii_whitespace() && *ch != '-' && *ch != '.')
        .collect();
    if compact.len() != UMID_BASIC_LEN * 2 && compact.len() != UMID_EXTENDED_LEN * 2 {
        return Err(format!(
            "UMID 十六进制长度必须为 64 或 128 个字符，实际为 {} 个字符",
            compact.len()
        ));
    }
    let bytes = compact.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    let mut idx = 0usize;
    while idx < bytes.len() {
        let hi = decode_hex_nibble(bytes[idx])
            .ok_or_else(|| format!("UMID 十六进制在位置 {} 存在非法字符", idx))?;
        let lo = decode_hex_nibble(bytes[idx + 1])
            .ok_or_else(|| format!("UMID 十六进制在位置 {} 存在非法字符", idx + 1))?;
        out.push((hi << 4) | lo);
        idx += 2;
    }
    Ok(out)
}

pub fn classify_umid_slice(bytes: &[u8]) -> UmidForm {
    if bytes.len() == UMID_BASIC_LEN {
        if bytes.iter().all(|b| *b == 0) {
            UmidForm::Absent
        } else {
            UmidForm::Basic32
        }
    } else if bytes.len() == UMID_EXTENDED_LEN {
        if bytes.iter().all(|b| *b == 0) {
            UmidForm::Absent
        } else if bytes[UMID_BASIC_LEN..UMID_EXTENDED_LEN]
            .iter()
            .all(|b| *b == 0)
        {
            UmidForm::BasicZeroPadded64
        } else {
            UmidForm::Extended64
        }
    } else {
        UmidForm::Malformed
    }
}

pub fn parse_umid_bytes(bytes: &[u8]) -> Result<Option<ParsedUmid>, String> {
    let form = classify_umid_slice(bytes);
    match form {
        UmidForm::Absent => Ok(None),
        UmidForm::Malformed => Err(format!(
            "UMID 字节长度必须为 32 或 64 字节，实际为 {} 字节",
            bytes.len()
        )),
        UmidForm::Basic32 | UmidForm::BasicZeroPadded64 | UmidForm::Extended64 => {
            let mut label_bytes = [0u8; UMID_UL_LEN];
            label_bytes.copy_from_slice(&bytes[0..UMID_UL_LEN]);
            let length_byte = bytes[12];
            let instance_number = u32::from_be_bytes([0, bytes[13], bytes[14], bytes[15]]);
            let mut material_number = [0u8; 16];
            material_number.copy_from_slice(&bytes[16..32]);
            let source_pack = if form == UmidForm::Extended64 {
                let mut pack_bytes = [0u8; 32];
                pack_bytes.copy_from_slice(&bytes[32..64]);
                Some(UmidSourcePack::from_bytes(pack_bytes))
            } else {
                None
            };
            Ok(Some(ParsedUmid {
                form,
                label: UmidUniversalLabel { bytes: label_bytes },
                length_byte,
                instance_number,
                material_number,
                source_pack,
            }))
        }
    }
}

pub fn parse_ebu_r99_originator_ref(
    slot: &[u8; ORIGINATOR_REF_LEN],
    require_numeric_serial: bool,
) -> Result<EbuR99OriginatorRef, String> {
    if slot.iter().any(|b| *b < 0x20 || *b > 0x7E) {
        return Err("OriginatorReference 必须为可打印 ASCII 字符且不可含控制字节".to_string());
    }
    let country = &slot[0..2];
    if !country.iter().all(|b| b.is_ascii_uppercase()) {
        return Err("OriginatorReference 国家码 CC 必须为 2 位大写 ASCII 字母".to_string());
    }
    let org = &slot[2..5];
    if !org
        .iter()
        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
    {
        return Err("OriginatorReference 机构码 OOO 必须为 3 位大写字母或数字".to_string());
    }
    let serial = &slot[5..17];
    let serial_ok = if require_numeric_serial {
        serial.iter().all(|b| b.is_ascii_digit())
    } else {
        serial
            .iter()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
    };
    if !serial_ok {
        return Err(if require_numeric_serial {
            "OriginatorReference 序列号必须为 12 位 ASCII 数字".to_string()
        } else {
            "OriginatorReference 序列号必须为 12 位大写字母或数字".to_string()
        });
    }
    let time_bytes = &slot[17..23];
    if !is_valid_hhmmss(time_bytes) {
        return Err("OriginatorReference 时间字段必须为合法 HHMMSS 格式".to_string());
    }
    let random_bytes = &slot[23..32];
    if !random_bytes.iter().all(|b| b.is_ascii_digit()) {
        return Err("OriginatorReference 随机码必须为 9 位 ASCII 数字".to_string());
    }
    Ok(EbuR99OriginatorRef {
        country_code: ascii_bytes_to_string(country),
        organisation_code: ascii_bytes_to_string(org),
        serial_number: ascii_bytes_to_string(serial),
        origination_time: ascii_bytes_to_string(time_bytes),
        random_number: ascii_bytes_to_string(random_bytes),
    })
}

pub fn build_ebu_r99_originator_ref(
    country_code: &str,
    organisation_code: &str,
    serial_number: &str,
    origination_time: &str,
    random_number: &str,
) -> Result<[u8; ORIGINATOR_REF_LEN], String> {
    let model = EbuR99OriginatorRef {
        country_code: country_code.to_string(),
        organisation_code: organisation_code.to_string(),
        serial_number: serial_number.to_string(),
        origination_time: origination_time.to_string(),
        random_number: random_number.to_string(),
    };
    model.format_fixed32()
}

pub fn extract_bext_umid_and_originator_ref(
    bext_payload: &[u8],
) -> Result<(u16, [u8; UMID_EXTENDED_LEN], [u8; ORIGINATOR_REF_LEN]), String> {
    const MIN_BEXT_LEN: usize = 348;
    const ORIGINATOR_REF_OFFSET: usize = 288;
    const VERSION_OFFSET: usize = 346;
    const UMID_OFFSET: usize = 348;

    if bext_payload.len() < MIN_BEXT_LEN {
        return Err(format!(
            "BWF bext 块长度不足，至少需要 {} 字节，实际为 {} 字节",
            MIN_BEXT_LEN,
            bext_payload.len()
        ));
    }
    let mut originator_ref = [0u8; ORIGINATOR_REF_LEN];
    originator_ref.copy_from_slice(
        &bext_payload[ORIGINATOR_REF_OFFSET..ORIGINATOR_REF_OFFSET + ORIGINATOR_REF_LEN],
    );
    let bext_version = u16::from_le_bytes([
        bext_payload[VERSION_OFFSET],
        bext_payload[VERSION_OFFSET + 1],
    ]);
    let mut umid_slot = [0u8; UMID_EXTENDED_LEN];
    if bext_version >= 1 {
        if bext_payload.len() < UMID_OFFSET + UMID_EXTENDED_LEN {
            return Err(format!(
                "BWF v{} bext 块长度不足，缺少完整的 64 字节 UMID 槽位",
                bext_version
            ));
        }
        umid_slot.copy_from_slice(&bext_payload[UMID_OFFSET..UMID_OFFSET + UMID_EXTENDED_LEN]);
    }
    Ok((bext_version, umid_slot, originator_ref))
}

pub fn validate_bwf_identity_record(
    record: &BwfIdentityRecord,
    policy: BwfValidationPolicy,
) -> BwfValidationReport {
    let mut issues = Vec::new();
    let umid_form = classify_umid_slice(&record.umid_slot);
    let parsed_umid = match parse_umid_bytes(&record.umid_slot) {
        Ok(value) => value,
        Err(message) => {
            issues.push(BwfValidationIssue {
                severity: BwfIssueSeverity::Error,
                code: BwfIssueCode::UmidInvalidLength,
                asset_id: record.asset_id.clone(),
                message,
            });
            None
        }
    };

    if record.bext_version == 0 && umid_form != UmidForm::Absent {
        issues.push(BwfValidationIssue {
            severity: BwfIssueSeverity::Warning,
            code: BwfIssueCode::UmidUnexpectedPresenceInV0,
            asset_id: record.asset_id.clone(),
            message: "BWF bext v0 规范不包含 UMID 字段，建议升级到 v1 或 v2".to_string(),
        });
    }

    match &parsed_umid {
        None => {
            if record.bext_version >= 1 && !policy.allow_absent_umid {
                issues.push(BwfValidationIssue {
                    severity: BwfIssueSeverity::Error,
                    code: BwfIssueCode::UmidAbsentNotAllowed,
                    asset_id: record.asset_id.clone(),
                    message: "当前校验策略不允许 UMID 字段为空".to_string(),
                });
            }
        }
        Some(umid) => validate_parsed_umid(&record.asset_id, umid, policy, &mut issues),
    }

    let parsed_originator_ref = validate_originator_ref(
        &record.asset_id,
        &record.originator_reference,
        policy,
        &mut issues,
    );

    BwfValidationReport {
        asset_id: record.asset_id.clone(),
        umid_form,
        parsed_umid,
        parsed_originator_ref,
        issues,
    }
}

fn validate_parsed_umid(
    asset_id: &str,
    umid: &ParsedUmid,
    policy: BwfValidationPolicy,
    issues: &mut Vec<BwfValidationIssue>,
) {
    if !umid.label.has_valid_prefix() {
        issues.push(BwfValidationIssue {
            severity: BwfIssueSeverity::Error,
            code: BwfIssueCode::UmidInvalidUniversalLabelPrefix,
            asset_id: asset_id.to_string(),
            message: "UMID Universal Label 前缀不符合 SMPTE ST 330 规范".to_string(),
        });
    }
    let version = umid.label.version();
    if version == UMID_UL_VERSION_LEGACY {
        if !policy.allow_legacy_ul_version {
            issues.push(BwfValidationIssue {
                severity: BwfIssueSeverity::Error,
                code: BwfIssueCode::UmidLegacyVersionUsed,
                asset_id: asset_id.to_string(),
                message: "检测到旧版 SMPTE UMID 版本号 0x01，严格模式要求使用 0x05".to_string(),
            });
        }
    } else if version != UMID_UL_VERSION_LATEST {
        issues.push(BwfValidationIssue {
            severity: BwfIssueSeverity::Error,
            code: BwfIssueCode::UmidInvalidUniversalLabelPrefix,
            asset_id: asset_id.to_string(),
            message: format!("UMID 版本字节 0x{:02X} 非法，应为 0x01 或 0x05", version),
        });
    }

    let mat_type = umid.label.material_type();
    if matches!(mat_type, UmidMaterialType::Unknown(_)) {
        issues.push(BwfValidationIssue {
            severity: BwfIssueSeverity::Error,
            code: BwfIssueCode::UmidUnknownMaterialType,
            asset_id: asset_id.to_string(),
            message: format!(
                "UMID 素材类型字节 0x{:02X} 未在规范中定义",
                mat_type.to_byte()
            ),
        });
    } else if policy.require_audio_material_type && !mat_type.is_audio_related() {
        issues.push(BwfValidationIssue {
            severity: BwfIssueSeverity::Error,
            code: BwfIssueCode::UmidNonAudioMaterialType,
            asset_id: asset_id.to_string(),
            message: "广播音频 BWF 的 UMID 素材类型必须为音频或单音频组".to_string(),
        });
    }

    let method = umid.label.creation_method();
    if method > 0x7F {
        issues.push(BwfValidationIssue {
            severity: BwfIssueSeverity::Error,
            code: BwfIssueCode::UmidInvalidCreationMethod,
            asset_id: asset_id.to_string(),
            message: format!("UMID 创建方法字节 0x{:02X} 超出有效范围", method),
        });
    }

    match umid.form {
        UmidForm::Extended64 => {
            if umid.length_byte != UMID_LENGTH_EXTENDED {
                issues.push(BwfValidationIssue {
                    severity: BwfIssueSeverity::Error,
                    code: BwfIssueCode::UmidLengthByteMismatch,
                    asset_id: asset_id.to_string(),
                    message: format!(
                        "Extended UMID 的长度字节应为 0x33，实际为 0x{:02X}",
                        umid.length_byte
                    ),
                });
            }
            if let Some(pack) = &umid.source_pack
                && pack.is_all_zero()
            {
                issues.push(BwfValidationIssue {
                    severity: BwfIssueSeverity::Warning,
                    code: BwfIssueCode::UmidZeroSourcePack,
                    asset_id: asset_id.to_string(),
                    message: "Extended UMID 的 Source Pack 全为零值".to_string(),
                });
            }
        }
        UmidForm::Basic32 | UmidForm::BasicZeroPadded64 => {
            if umid.length_byte != UMID_LENGTH_BASIC {
                issues.push(BwfValidationIssue {
                    severity: BwfIssueSeverity::Error,
                    code: BwfIssueCode::UmidLengthByteMismatch,
                    asset_id: asset_id.to_string(),
                    message: format!(
                        "Basic UMID 的长度字节应为 0x13，实际为 0x{:02X}",
                        umid.length_byte
                    ),
                });
            }
            if policy.require_extended_umid {
                issues.push(BwfValidationIssue {
                    severity: BwfIssueSeverity::Error,
                    code: BwfIssueCode::UmidExtendedRequired,
                    asset_id: asset_id.to_string(),
                    message: "当前策略要求使用 64 字节 Extended UMID".to_string(),
                });
            }
        }
        UmidForm::Absent | UmidForm::Malformed => {}
    }

    if policy.require_nonzero_material_number && umid.is_material_number_zero() {
        issues.push(BwfValidationIssue {
            severity: BwfIssueSeverity::Error,
            code: BwfIssueCode::UmidZeroMaterialNumber,
            asset_id: asset_id.to_string(),
            message: "UMID 的 MaterialNumber 不可全为零".to_string(),
        });
    }
}

fn validate_originator_ref(
    asset_id: &str,
    slot: &[u8; ORIGINATOR_REF_LEN],
    policy: BwfValidationPolicy,
    issues: &mut Vec<BwfValidationIssue>,
) -> Option<EbuR99OriginatorRef> {
    let trimmed = trim_ascii_padding(slot);
    if trimmed.is_empty() {
        issues.push(BwfValidationIssue {
            severity: BwfIssueSeverity::Error,
            code: BwfIssueCode::OriginatorRefEmpty,
            asset_id: asset_id.to_string(),
            message: "OriginatorReference 不可为空".to_string(),
        });
        return None;
    }
    if trimmed.iter().any(|b| *b < 0x20 || *b > 0x7E) {
        issues.push(BwfValidationIssue {
            severity: BwfIssueSeverity::Error,
            code: BwfIssueCode::OriginatorRefNonPrintableAscii,
            asset_id: asset_id.to_string(),
            message: "OriginatorReference 包含非可打印 ASCII 字符".to_string(),
        });
        return None;
    }
    if !policy.require_ebu_r99_format {
        return None;
    }

    match parse_ebu_r99_originator_ref(slot, policy.require_numeric_serial) {
        Ok(parsed) => Some(parsed),
        Err(message) => {
            let code = if message.contains("国家码") {
                BwfIssueCode::OriginatorRefInvalidCountryCode
            } else if message.contains("机构码") {
                BwfIssueCode::OriginatorRefInvalidOrganisationCode
            } else if message.contains("序列号") {
                BwfIssueCode::OriginatorRefInvalidSerialNumber
            } else if message.contains("时间字段") {
                BwfIssueCode::OriginatorRefInvalidOriginationTime
            } else if message.contains("随机码") {
                BwfIssueCode::OriginatorRefInvalidRandomNumber
            } else {
                BwfIssueCode::OriginatorRefNonPrintableAscii
            };
            issues.push(BwfValidationIssue {
                severity: BwfIssueSeverity::Error,
                code,
                asset_id: asset_id.to_string(),
                message,
            });
            None
        }
    }
}

fn trim_ascii_padding(bytes: &[u8]) -> &[u8] {
    let mut end = bytes.len();
    while end > 0 && (bytes[end - 1] == 0 || bytes[end - 1] == b' ') {
        end -= 1;
    }
    let mut start = 0usize;
    while start < end && bytes[start] == b' ' {
        start += 1;
    }
    &bytes[start..end]
}

fn is_valid_hhmmss(bytes: &[u8]) -> bool {
    if bytes.len() != 6 || !bytes.iter().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let hour = (bytes[0] - b'0') * 10 + (bytes[1] - b'0');
    let minute = (bytes[2] - b'0') * 10 + (bytes[3] - b'0');
    let second = (bytes[4] - b'0') * 10 + (bytes[5] - b'0');
    hour <= 23 && minute <= 59 && second <= 59
}

fn ascii_bytes_to_string(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn decode_hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn push_hex(out: &mut String, bytes: &[u8]) {
    const DIGITS: &[u8; 16] = b"0123456789ABCDEF";
    for byte in bytes {
        out.push(DIGITS[(byte >> 4) as usize] as char);
        out.push(DIGITS[(byte & 0x0F) as usize] as char);
    }
}

#[cfg(test)]
mod tests;
