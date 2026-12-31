pub mod mapping;
pub mod schema;

#[cfg(test)]
mod tests;

use std::error::Error;
use std::fmt;

pub const BATCH_MASTER_DELIVERY_CONTRACT_VERSION: &str = "batch_master_delivery_contract_v1";
pub const MASTERING_ALBUM_EXTENSION_KEY: &str = "mastering_album_v1";
pub const MAX_BATCH_STEM_SLOTS: usize = 32;
pub const MAX_ALBUM_TRACKS: usize = 99;
pub const RED_BOOK_FPS: u32 = 75;

pub use mapping::{
    ALL_ALBUM_COMPLIANCE_PLATFORMS, ALL_DELIVERY_TARGET_PROFILES, ALL_SIGN_OFF_STATES,
    ALL_STREAMING_PLATFORM_TARGETS, AlbumCompliancePlatform, ComplianceVerdictKind,
    DeliveryTargetProfile, GateVerdictKind, QcIssueSeverityKind, SignOffStateKind,
    SignOffTransitionDecision, StreamingPlatformTargetKind, aggregate_verdict_from_severities,
    album_platform_for_target, can_seal_delivery_package, compliance_to_gate,
    compliance_to_severity, count_severities, delivery_profile_for_target,
    evaluate_sign_off_transition, gate_to_compliance, gate_to_severity,
    primary_target_for_album_platform, severity_to_compliance, severity_to_gate,
    targets_for_album_platform,
};
pub use schema::{
    BatchDeliverySealRecord, BatchDeliveryTrackBinding, DDP_FILE_CDTEXT, DDP_FILE_ID,
    DDP_FILE_IMAGE, DDP_FILE_MS, DDP_FILE_PQ, DDP_ID_SIZE, DDP_MS_RECORD_SIZE, DDP_PQ_RECORD_SIZE,
    DDP_VERSION_200, DdpFileDigestEntry, DdpHashRole, DdpManifestSnapshot, REQUIRED_DDP_FILES,
    build_sealed_record, compute_fnv1a64, compute_record_digests, fnv1a64_hex, from_canonical_json,
    sha256_hex, to_canonical_json, validate_ddp_manifest, validate_seal_record,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeliveryContractError {
    BlockedByQcIssues {
        blocker_count: usize,
    },
    SignOffRequired {
        current_state: SignOffStateKind,
    },
    InvalidSignOffTransition {
        from: SignOffStateKind,
        to: SignOffStateKind,
    },
    UnsupportedContractVersion {
        version: String,
    },
    EmptyRequiredField {
        field: &'static str,
    },
    TrackCountOutOfRange {
        count: usize,
    },
    DuplicateTrackSlotId {
        slot_id: u64,
    },
    DuplicateTrackNumber {
        track_number: u8,
    },
    InvalidTrackNumber {
        track_number: u8,
    },
    UnknownPlatformCode {
        code: String,
    },
    UnknownVerdictCode {
        code: String,
    },
    UnknownSeverityCode {
        code: String,
    },
    UnknownSignOffStateCode {
        code: String,
    },
    MissingRequiredDdpFile {
        file_name: &'static str,
    },
    InvalidDigestFormat {
        field: &'static str,
        expected_hex_len: usize,
    },
    DigestMismatch {
        field: &'static str,
        expected: String,
        actual: String,
    },
    JsonFormatError {
        reason: String,
    },
}

impl fmt::Display for DeliveryContractError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BlockedByQcIssues { blocker_count } => {
                write!(
                    f,
                    "存在 {blocker_count} 项阻断级质检问题，已硬阻断发行签核与交付封印"
                )
            }
            Self::SignOffRequired { current_state } => {
                write!(
                    f,
                    "当前签核状态为“{}”，尚未进入已批准发行状态，禁止封印交付包",
                    current_state.display_name_zh()
                )
            }
            Self::InvalidSignOffTransition { from, to } => {
                write!(
                    f,
                    "非法签核状态流转：不能从“{}”直接切换至“{}”",
                    from.display_name_zh(),
                    to.display_name_zh()
                )
            }
            Self::UnsupportedContractVersion { version } => {
                write!(f, "不支持的交付契约版本：{version}")
            }
            Self::EmptyRequiredField { field } => {
                write!(f, "必填字段“{field}”不能为空")
            }
            Self::TrackCountOutOfRange { count } => {
                write!(
                    f,
                    "曲目数量 {count} 超出合法范围（1 至 {MAX_ALBUM_TRACKS}）"
                )
            }
            Self::DuplicateTrackSlotId { slot_id } => {
                write!(f, "批量分轨队列槽位编号 {slot_id} 重复")
            }
            Self::DuplicateTrackNumber { track_number } => {
                write!(f, "专辑音轨序号 {track_number} 重复")
            }
            Self::InvalidTrackNumber { track_number } => {
                write!(
                    f,
                    "专辑音轨序号 {track_number} 超出合法范围（1 至 {MAX_ALBUM_TRACKS}）"
                )
            }
            Self::UnknownPlatformCode { code } => {
                write!(f, "未知平台目标编码：{code}")
            }
            Self::UnknownVerdictCode { code } => {
                write!(f, "未知合规裁决编码：{code}")
            }
            Self::UnknownSeverityCode { code } => {
                write!(f, "未知质检严重度编码：{code}")
            }
            Self::UnknownSignOffStateCode { code } => {
                write!(f, "未知签核状态编码：{code}")
            }
            Self::MissingRequiredDdpFile { file_name } => {
                write!(f, "DDP 2.00 清单缺少必需文件：{file_name}")
            }
            Self::InvalidDigestFormat {
                field,
                expected_hex_len,
            } => {
                write!(
                    f,
                    "字段“{field}”校验摘要格式无效，需要 {expected_hex_len} 位十六进制字符"
                )
            }
            Self::DigestMismatch {
                field,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "字段“{field}”校验摘要不一致：预期 {expected}，实际 {actual}"
                )
            }
            Self::JsonFormatError { reason } => {
                write!(f, "规范化交付记录解析失败：{reason}")
            }
        }
    }
}

impl Error for DeliveryContractError {}
