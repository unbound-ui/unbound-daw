use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const FORENSIC_CUSTODY_SCHEMA_KEY: &str = "forensic_custody_case_model_v1";
pub const FORENSIC_CUSTODY_SCHEMA_VERSION: u32 = 1;
pub const MAX_EVIDENCE_EXHIBITS: usize = 32;
pub const MAX_CUSTODY_EVENTS: usize = 512;

pub(crate) const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub(crate) const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CustodyActionKind {
    ExhibitIngested,
    WorkingCopyDerived,
    HashVerified,
    FilterRecipeApplied,
    CustodyTransferred,
    CourtReportSealed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ForensicVerificationStatus {
    VerifiedIntact,
    HashMismatchAlert,
    ChainBrokenAlert,
    SealedForCourt,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenceExhibitRecord {
    pub exhibit_id: String,
    pub exhibit_label: String,
    pub source_device_info: String,
    pub sample_rate_hz: u32,
    pub channel_count: u8,
    pub duration_ms: u64,
    pub original_payload_fnv1a_64: u64,
    pub read_only_locked: bool,
    pub tags: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EnhancementRecipeSnapshot {
    pub nominal_grid_hz: u16,
    pub notch_harmonics: u8,
    pub notch_depth_db: f64,
    pub bandpass_low_hz: f64,
    pub bandpass_high_hz: f64,
    pub presence_boost_db: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustodyLedgerEvent {
    pub seq_index: u32,
    pub exhibit_id: String,
    pub timestamp_epoch_s: u64,
    pub operator_badge_id: String,
    pub action: CustodyActionKind,
    pub summary_zh: String,
    pub observed_payload_fnv1a_64: u64,
    pub recipe_snapshot: Option<EnhancementRecipeSnapshot>,
    pub prev_link_hash: u64,
    pub link_hash: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustodyChainAuditReport {
    pub case_number: String,
    pub total_exhibits: usize,
    pub total_events: usize,
    pub chain_intact: bool,
    pub all_originals_read_only: bool,
    pub first_broken_seq: Option<u32>,
    pub status: ForensicVerificationStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ForensicCustodyCasePlan {
    pub schema_version: u32,
    pub case_number: String,
    pub laboratory_name: String,
    pub lead_examiner: String,
    pub sealed: bool,
    pub exhibits: BTreeMap<String, EvidenceExhibitRecord>,
    pub ledger: Vec<CustodyLedgerEvent>,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Error, Clone, PartialEq)]
pub enum ForensicCustodyError {
    #[error("案件编号、鉴定机构或主检人名称不能为空")]
    EmptyCaseMetadata,
    #[error("检材数量非法：必须在 1 至 32 份之间")]
    InvalidExhibitCount,
    #[error("保管链事件数量超出上限（最多 512 条）")]
    LedgerCapacityExceeded,
    #[error("检材 {exhibit_id} 的采样率或声道参数非法")]
    InvalidExhibitAudioSpec { exhibit_id: String },
    #[error("检材 {exhibit_id} 处于只读保护之外，违反司法原件保全规范")]
    ExhibitReadOnlyViolation { exhibit_id: String },
    #[error("审计事件引用了未登记的检材编号：{exhibit_id}")]
    UnknownExhibit { exhibit_id: String },
    #[error("案件保管链已封存，禁止追加或修改审计记录")]
    CaseAlreadySealed,
    #[error("保管链时间戳发生倒退：序号 {seq_index} 早于前序记录")]
    NonMonotonicTimestamp { seq_index: u32 },
    #[error("保管链第 {seq_index} 条记录哈希断裂，检测到篡改风险")]
    ChainLinkBroken { seq_index: u32 },
    #[error("检材 {exhibit_id} 哈希核验不匹配：期望 {expected}，实测 {actual}")]
    ExhibitHashMismatch {
        exhibit_id: String,
        expected: u64,
        actual: u64,
    },
    #[error("司法保管链模型版本号不受支持：期望 {expected}，实际 {actual}")]
    UnsupportedSchemaVersion { expected: u32, actual: u32 },
    #[error("司法保管链模型校验和不匹配：期望 {expected}，实际 {actual}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("司法保管链模型序列化或反序列化失败：{detail}")]
    CodecFailed { detail: String },
}

pub(crate) fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
}

pub(crate) fn hash_u8(hash: &mut u64, value: u8) {
    fnv1a_update(hash, &[value]);
}

pub(crate) fn hash_bool(hash: &mut u64, value: bool) {
    hash_u8(hash, u8::from(value));
}

pub(crate) fn hash_u16(hash: &mut u64, value: u16) {
    fnv1a_update(hash, &value.to_le_bytes());
}

pub(crate) fn hash_u32(hash: &mut u64, value: u32) {
    fnv1a_update(hash, &value.to_le_bytes());
}

pub(crate) fn hash_u64(hash: &mut u64, value: u64) {
    fnv1a_update(hash, &value.to_le_bytes());
}

pub(crate) fn hash_f64(hash: &mut u64, value: f64) {
    let normalized = if value == 0.0 { 0.0_f64 } else { value };
    fnv1a_update(hash, &normalized.to_bits().to_le_bytes());
}

pub(crate) fn hash_str(hash: &mut u64, value: &str) {
    hash_u64(hash, value.len() as u64);
    fnv1a_update(hash, value.as_bytes());
}

pub(crate) fn hash_recipe_snapshot(hash: &mut u64, snapshot: &Option<EnhancementRecipeSnapshot>) {
    match snapshot {
        Some(recipe) => {
            hash_u8(hash, 1);
            hash_u16(hash, recipe.nominal_grid_hz);
            hash_u8(hash, recipe.notch_harmonics);
            hash_f64(hash, recipe.notch_depth_db);
            hash_f64(hash, recipe.bandpass_low_hz);
            hash_f64(hash, recipe.bandpass_high_hz);
            hash_f64(hash, recipe.presence_boost_db);
        }
        None => {
            hash_u8(hash, 0);
        }
    }
}

pub(crate) fn action_kind_code(action: CustodyActionKind) -> u8 {
    match action {
        CustodyActionKind::ExhibitIngested => 1,
        CustodyActionKind::WorkingCopyDerived => 2,
        CustodyActionKind::HashVerified => 3,
        CustodyActionKind::FilterRecipeApplied => 4,
        CustodyActionKind::CustodyTransferred => 5,
        CustodyActionKind::CourtReportSealed => 6,
    }
}

pub(crate) fn action_kind_label_zh(action: CustodyActionKind) -> &'static str {
    match action {
        CustodyActionKind::ExhibitIngested => "原始检材登记",
        CustodyActionKind::WorkingCopyDerived => "派生只读工作副本",
        CustodyActionKind::HashVerified => "检材哈希完整性核验",
        CustodyActionKind::FilterRecipeApplied => "应用非破坏性滤波配方",
        CustodyActionKind::CustodyTransferred => "证据保管权移交",
        CustodyActionKind::CourtReportSealed => "法庭质证报告封存",
    }
}

pub fn default_forensic_custody_case_plan(
    case_number: impl Into<String>,
    laboratory_name: impl Into<String>,
    lead_examiner: impl Into<String>,
) -> ForensicCustodyCasePlan {
    let mut tags = BTreeSet::new();
    tags.insert("原始检材".to_string());
    tags.insert("只读锁定".to_string());

    let default_exhibit_id = "EX-001".to_string();
    let default_exhibit = EvidenceExhibitRecord {
        exhibit_id: default_exhibit_id.clone(),
        exhibit_label: "一号原始录音检材".to_string(),
        source_device_info: "待补充采集设备信息".to_string(),
        sample_rate_hz: 48_000,
        channel_count: 1,
        duration_ms: 0,
        original_payload_fnv1a_64: FNV1A_64_OFFSET_BASIS,
        read_only_locked: true,
        tags,
    };

    let mut exhibits = BTreeMap::new();
    exhibits.insert(default_exhibit_id, default_exhibit);

    let mut plan = ForensicCustodyCasePlan {
        schema_version: FORENSIC_CUSTODY_SCHEMA_VERSION,
        case_number: case_number.into(),
        laboratory_name: laboratory_name.into(),
        lead_examiner: lead_examiner.into(),
        sealed: false,
        exhibits,
        ledger: Vec::new(),
        checksum_fnv1a_64: 0,
    };
    plan.checksum_fnv1a_64 =
        crate::forensic_custody_case_model::codec::compute_custody_plan_checksum(&plan);
    plan
}
