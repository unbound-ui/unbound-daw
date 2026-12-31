use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const SCHEMA_VERSION: u32 = 1;
const MAX_MANIFEST_FILES: usize = 512;
const MAX_PATH_LENGTH: usize = 240;
const MAX_PATH_DEPTH: usize = 16;
const MAX_FILE_SIZE_BYTES: u64 = 512 * 1024 * 1024;
const MAX_TOTAL_BUNDLE_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const MAX_REVOKED_CERT_IDS: usize = 4096;
const MAX_REVOKED_DIGESTS: usize = 4096;
const MAX_SEEN_NONCES: usize = 4096;
const DEFAULT_MAX_CLOCK_SKEW_SECS: u64 = 300;
const DEFAULT_MAX_REPLAY_WINDOW_SECS: u64 = 86_400;
const MAX_CERT_LIFETIME_SECS: u64 = 366 * 86_400 * 5;
const SHA256_HEX_LEN: usize = 64;
const PUBLIC_KEY_HEX_LEN: usize = 64;
const SIGNATURE_HEX_LEN: usize = 128;
const MIN_NONCE_LEN: usize = 16;
const MAX_NONCE_LEN: usize = 64;
const MAX_IDENTIFIER_LEN: usize = 128;
const DOMAIN_SEPARATOR_BUNDLE: &[u8] = b"UBDAW-EXT-BUNDLE-SIGN-V1\0";
const WINDOWS_RESERVED_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

const SHA256_INIT: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignatureAlgorithm {
    Ed25519,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BundleFileEntry {
    pub relative_path: String,
    pub size_bytes: u64,
    pub sha256_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertificateInfo {
    pub cert_id: String,
    pub issuer_id: String,
    pub not_before_unix_s: u64,
    pub not_after_unix_s: u64,
    pub public_key_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BundleSignatureManifest {
    pub schema_version: u32,
    pub bundle_id: String,
    pub bundle_version: String,
    pub algorithm: SignatureAlgorithm,
    pub certificate: CertificateInfo,
    pub signed_at_unix_s: u64,
    pub nonce_hex: String,
    pub files: Vec<BundleFileEntry>,
    pub merkle_root_hex: String,
    pub signature_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevocationList {
    pub sequence: u64,
    pub issued_at_unix_s: u64,
    pub next_update_unix_s: u64,
    pub revoked_cert_ids: BTreeSet<String>,
    pub revoked_bundle_digests: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerificationPolicy {
    pub now_unix_s: u64,
    pub max_clock_skew_s: u64,
    pub max_replay_window_s: u64,
    pub min_crl_sequence: u64,
    pub require_fresh_crl: bool,
    pub seen_nonces: BTreeSet<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RevocationStatus {
    Active,
    RevokedByCertificate,
    RevokedByDigest,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerificationReport {
    pub bundle_id: String,
    pub cert_id: String,
    pub file_count: usize,
    pub total_bytes: u64,
    pub merkle_root_hex: String,
    pub revocation_status: RevocationStatus,
    pub remaining_validity_s: u64,
    pub crl_sequence: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BundleSignatureError {
    UnsupportedSchemaVersion(u32),
    InvalidBundleId,
    InvalidBundleVersion,
    EmptyFileManifest,
    TooManyFiles { count: usize, limit: usize },
    BundleTooLarge { total_bytes: u64, limit: u64 },
    FileTooLarge { size_bytes: u64, limit: u64 },
    InvalidPath { path: String },
    DuplicatePath { path: String },
    InvalidDigestFormat { field: &'static str },
    DigestMismatch { path: String },
    MissingActualFile { path: String },
    UnlistedExtraFile { path: String },
    MerkleRootMismatch,
    InvalidSignatureFormat,
    InvalidCertificateId,
    InvalidIssuerId,
    InvalidPublicKeyFormat,
    InvalidCertificateWindow,
    CertificateLifetimeTooLong,
    CertificateNotYetValid,
    CertificateExpired,
    InvalidNonce,
    ReplayNonceDetected,
    NonceStoreFull,
    SignatureFromFuture,
    SignatureExpiredReplayWindow,
    CrlTooLarge,
    CrlSequenceRollback { current: u64, minimum: u64 },
    CrlInvalidWindow,
    CrlStale,
    CertificateRevoked { cert_id: String },
    BundleDigestRevoked,
}

impl fmt::Display for BundleSignatureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSchemaVersion(version) => {
                write!(f, "不支持的签名清单规范版本：{version}")
            }
            Self::InvalidBundleId => write!(f, "扩展包标识为空或格式非法"),
            Self::InvalidBundleVersion => write!(f, "扩展包版本号为空或格式非法"),
            Self::EmptyFileManifest => write!(f, "签名清单中未包含任何文件条目"),
            Self::TooManyFiles { count, limit } => {
                write!(f, "文件条目数量超出上限：{count}，上限为 {limit}")
            }
            Self::BundleTooLarge { total_bytes, limit } => {
                write!(f, "扩展包总字节数超出上限：{total_bytes}，上限为 {limit}")
            }
            Self::FileTooLarge { size_bytes, limit } => {
                write!(f, "单个文件字节数超出上限：{size_bytes}，上限为 {limit}")
            }
            Self::InvalidPath { path } => {
                write!(f, "文件路径未通过安全校验：{path}")
            }
            Self::DuplicatePath { path } => {
                write!(f, "签名清单存在重复文件路径：{path}")
            }
            Self::InvalidDigestFormat { field } => {
                write!(f, "摘要字段格式非法：{field}")
            }
            Self::DigestMismatch { path } => {
                write!(f, "文件哈希摘要或大小与清单不一致：{path}")
            }
            Self::MissingActualFile { path } => {
                write!(f, "缺少清单声明的扩展包文件：{path}")
            }
            Self::UnlistedExtraFile { path } => {
                write!(f, "检测到清单之外的未授权文件：{path}")
            }
            Self::MerkleRootMismatch => write!(f, "文件清单聚合根摘要校验失败"),
            Self::InvalidSignatureFormat => write!(f, "数字签名长度或十六进制格式非法"),
            Self::InvalidCertificateId => write!(f, "签名证书标识为空或格式非法"),
            Self::InvalidIssuerId => write!(f, "签发机构标识为空或格式非法"),
            Self::InvalidPublicKeyFormat => write!(f, "证书公钥长度或十六进制格式非法"),
            Self::InvalidCertificateWindow => write!(f, "证书生效与失效时间窗口非法"),
            Self::CertificateLifetimeTooLong => write!(f, "证书有效时长超出安全上限"),
            Self::CertificateNotYetValid => write!(f, "签名证书尚未到达生效时间"),
            Self::CertificateExpired => write!(f, "签名证书已超过有效期限"),
            Self::InvalidNonce => write!(f, "防重放随机数长度或十六进制格式非法"),
            Self::ReplayNonceDetected => write!(f, "检测到已使用过的防重放随机数"),
            Self::NonceStoreFull => write!(f, "防重放随机数记录容量已达上限"),
            Self::SignatureFromFuture => write!(f, "签名时间超出允许的未来时钟偏差"),
            Self::SignatureExpiredReplayWindow => write!(f, "签名时间超出允许的重放时间窗口"),
            Self::CrlTooLarge => write!(f, "吊销列表条目数量超出安全上限"),
            Self::CrlSequenceRollback { current, minimum } => {
                write!(
                    f,
                    "吊销列表序号发生回滚：当前为 {current}，最小要求 {minimum}"
                )
            }
            Self::CrlInvalidWindow => write!(f, "吊销列表签发与下次更新时间窗口非法"),
            Self::CrlStale => write!(f, "吊销列表已过期，无法确认最新吊销状态"),
            Self::CertificateRevoked { cert_id } => {
                write!(f, "签名证书已被吊销：{cert_id}")
            }
            Self::BundleDigestRevoked => write!(f, "该扩展包摘要已被列入吊销名单"),
        }
    }
}

impl std::error::Error for BundleSignatureError {}

pub fn default_policy(now_unix_s: u64) -> VerificationPolicy {
    VerificationPolicy {
        now_unix_s,
        max_clock_skew_s: DEFAULT_MAX_CLOCK_SKEW_SECS,
        max_replay_window_s: DEFAULT_MAX_REPLAY_WINDOW_SECS,
        min_crl_sequence: 1,
        require_fresh_crl: true,
        seen_nonces: BTreeSet::new(),
    }
}

fn byte_at(bytes: &[u8], index: usize) -> u8 {
    match bytes.get(index) {
        Some(&value) => value,
        None => 0,
    }
}

pub fn sha256_bytes(data: &[u8]) -> [u8; 32] {
    let mut state = SHA256_INIT;
    let bit_len = (data.len() as u64).wrapping_mul(8);

    let mut padded = Vec::with_capacity(data.len().saturating_add(72));
    padded.extend_from_slice(data);
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    let mut offset = 0usize;
    while offset + 64 <= padded.len() {
        let mut w = [0u32; 64];
        let mut i = 0usize;
        while i < 16 {
            let base = offset + i * 4;
            w[i] = u32::from_be_bytes([
                byte_at(&padded, base),
                byte_at(&padded, base + 1),
                byte_at(&padded, base + 2),
                byte_at(&padded, base + 3),
            ]);
            i += 1;
        }
        while i < 64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
            i += 1;
        }

        let mut a = state[0];
        let mut b = state[1];
        let mut c = state[2];
        let mut d = state[3];
        let mut e = state[4];
        let mut f = state[5];
        let mut g = state[6];
        let mut h = state[7];

        let mut j = 0usize;
        while j < 64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[j])
                .wrapping_add(w[j]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
            j += 1;
        }

        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);
        offset += 64;
    }

    let mut out = [0u8; 32];
    let mut k = 0usize;
    while k < 8 {
        let bytes = state[k].to_be_bytes();
        out[k * 4] = bytes[0];
        out[k * 4 + 1] = bytes[1];
        out[k * 4 + 2] = bytes[2];
        out[k * 4 + 3] = bytes[3];
        k += 1;
    }
    out
}

pub fn sha256_hex(data: &[u8]) -> String {
    bytes_to_lower_hex(&sha256_bytes(data))
}

fn bytes_to_lower_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(char::from(HEX[(b >> 4) as usize]));
        out.push(char::from(HEX[(b & 0x0f) as usize]));
    }
    out
}

fn is_lower_hex_with_len(value: &str, target_len: usize) -> bool {
    value.len() == target_len
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn is_valid_identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_IDENTIFIER_LEN
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

fn is_valid_nonce(value: &str) -> bool {
    value.len() >= MIN_NONCE_LEN
        && value.len() <= MAX_NONCE_LEN
        && value.len() % 2 == 0
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn is_windows_reserved_stem(segment: &str) -> bool {
    let stem = match segment.split('.').next() {
        Some(head) => head,
        None => segment,
    };
    WINDOWS_RESERVED_NAMES
        .iter()
        .any(|reserved| stem.eq_ignore_ascii_case(reserved))
}

pub fn validate_relative_path(path: &str) -> Result<(), BundleSignatureError> {
    if path.is_empty() || path.len() > MAX_PATH_LENGTH {
        return Err(BundleSignatureError::InvalidPath {
            path: path.to_owned(),
        });
    }
    if path.starts_with('/') || path.ends_with('/') {
        return Err(BundleSignatureError::InvalidPath {
            path: path.to_owned(),
        });
    }
    if path
        .bytes()
        .any(|b| b == b'\\' || b == 0 || b < 0x20 || b == 0x7f)
    {
        return Err(BundleSignatureError::InvalidPath {
            path: path.to_owned(),
        });
    }
    let bytes = path.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return Err(BundleSignatureError::InvalidPath {
            path: path.to_owned(),
        });
    }

    let mut depth = 0usize;
    for segment in path.split('/') {
        depth += 1;
        if depth > MAX_PATH_DEPTH {
            return Err(BundleSignatureError::InvalidPath {
                path: path.to_owned(),
            });
        }
        if segment.is_empty() || segment == "." || segment == ".." {
            return Err(BundleSignatureError::InvalidPath {
                path: path.to_owned(),
            });
        }
        if segment.ends_with('.') || segment.ends_with(' ') {
            return Err(BundleSignatureError::InvalidPath {
                path: path.to_owned(),
            });
        }
        if is_windows_reserved_stem(segment) {
            return Err(BundleSignatureError::InvalidPath {
                path: path.to_owned(),
            });
        }
    }
    Ok(())
}

pub fn compute_manifest_merkle_root(
    files: &[BundleFileEntry],
) -> Result<String, BundleSignatureError> {
    if files.is_empty() {
        return Err(BundleSignatureError::EmptyFileManifest);
    }
    if files.len() > MAX_MANIFEST_FILES {
        return Err(BundleSignatureError::TooManyFiles {
            count: files.len(),
            limit: MAX_MANIFEST_FILES,
        });
    }

    let mut sorted: BTreeMap<&str, (u64, &str)> = BTreeMap::new();
    for entry in files {
        validate_relative_path(&entry.relative_path)?;
        if !is_lower_hex_with_len(&entry.sha256_hex, SHA256_HEX_LEN) {
            return Err(BundleSignatureError::InvalidDigestFormat {
                field: "文件哈希摘要",
            });
        }
        if entry.size_bytes > MAX_FILE_SIZE_BYTES {
            return Err(BundleSignatureError::FileTooLarge {
                size_bytes: entry.size_bytes,
                limit: MAX_FILE_SIZE_BYTES,
            });
        }
        if sorted
            .insert(
                entry.relative_path.as_str(),
                (entry.size_bytes, entry.sha256_hex.as_str()),
            )
            .is_some()
        {
            return Err(BundleSignatureError::DuplicatePath {
                path: entry.relative_path.clone(),
            });
        }
    }

    let mut level: Vec<[u8; 32]> = Vec::with_capacity(sorted.len());
    for (path, (size_bytes, digest_hex)) in sorted {
        let mut buf = Vec::with_capacity(
            DOMAIN_SEPARATOR_BUNDLE.len() + path.len() + 1 + 8 + digest_hex.len(),
        );
        buf.extend_from_slice(DOMAIN_SEPARATOR_BUNDLE);
        buf.extend_from_slice(path.as_bytes());
        buf.push(0);
        buf.extend_from_slice(&size_bytes.to_le_bytes());
        buf.extend_from_slice(digest_hex.as_bytes());
        level.push(sha256_bytes(&buf));
    }

    while level.len() > 1 {
        let mut next = Vec::with_capacity(level.len().div_ceil(2));
        let mut idx = 0usize;
        while idx < level.len() {
            let left = level[idx];
            let right = if idx + 1 < level.len() {
                level[idx + 1]
            } else {
                left
            };
            let mut combined = [0u8; 64];
            let mut pos = 0usize;
            while pos < 32 {
                combined[pos] = left[pos];
                combined[pos + 32] = right[pos];
                pos += 1;
            }
            next.push(sha256_bytes(&combined));
            idx += 2;
        }
        level = next;
    }

    match level.first() {
        Some(root) => Ok(bytes_to_lower_hex(root)),
        None => Err(BundleSignatureError::EmptyFileManifest),
    }
}

pub fn check_revocation_status(
    cert_id: &str,
    bundle_digest_hex: &str,
    crl: &RevocationList,
) -> RevocationStatus {
    if crl.revoked_cert_ids.contains(cert_id) {
        return RevocationStatus::RevokedByCertificate;
    }
    if crl.revoked_bundle_digests.contains(bundle_digest_hex) {
        return RevocationStatus::RevokedByDigest;
    }
    RevocationStatus::Active
}

pub fn record_verified_nonce(
    policy: &mut VerificationPolicy,
    nonce_hex: &str,
) -> Result<(), BundleSignatureError> {
    if !is_valid_nonce(nonce_hex) {
        return Err(BundleSignatureError::InvalidNonce);
    }
    if policy.seen_nonces.contains(nonce_hex) {
        return Err(BundleSignatureError::ReplayNonceDetected);
    }
    if policy.seen_nonces.len() >= MAX_SEEN_NONCES {
        return Err(BundleSignatureError::NonceStoreFull);
    }
    policy.seen_nonces.insert(nonce_hex.to_owned());
    Ok(())
}

fn validate_certificate(
    cert: &CertificateInfo,
    policy: &VerificationPolicy,
) -> Result<u64, BundleSignatureError> {
    if !is_valid_identifier(&cert.cert_id) {
        return Err(BundleSignatureError::InvalidCertificateId);
    }
    if !is_valid_identifier(&cert.issuer_id) {
        return Err(BundleSignatureError::InvalidIssuerId);
    }
    if !is_lower_hex_with_len(&cert.public_key_hex, PUBLIC_KEY_HEX_LEN) {
        return Err(BundleSignatureError::InvalidPublicKeyFormat);
    }
    if cert.not_before_unix_s >= cert.not_after_unix_s {
        return Err(BundleSignatureError::InvalidCertificateWindow);
    }
    let lifetime = cert.not_after_unix_s.saturating_sub(cert.not_before_unix_s);
    if lifetime > MAX_CERT_LIFETIME_SECS {
        return Err(BundleSignatureError::CertificateLifetimeTooLong);
    }
    let latest_allowed_start = policy.now_unix_s.saturating_add(policy.max_clock_skew_s);
    if cert.not_before_unix_s > latest_allowed_start {
        return Err(BundleSignatureError::CertificateNotYetValid);
    }
    let earliest_allowed_end = policy.now_unix_s.saturating_sub(policy.max_clock_skew_s);
    if cert.not_after_unix_s < earliest_allowed_end {
        return Err(BundleSignatureError::CertificateExpired);
    }
    Ok(cert.not_after_unix_s.saturating_sub(policy.now_unix_s))
}

fn validate_crl(
    crl: &RevocationList,
    policy: &VerificationPolicy,
) -> Result<(), BundleSignatureError> {
    if crl.revoked_cert_ids.len() > MAX_REVOKED_CERT_IDS
        || crl.revoked_bundle_digests.len() > MAX_REVOKED_DIGESTS
    {
        return Err(BundleSignatureError::CrlTooLarge);
    }
    if crl.sequence < policy.min_crl_sequence {
        return Err(BundleSignatureError::CrlSequenceRollback {
            current: crl.sequence,
            minimum: policy.min_crl_sequence,
        });
    }
    if crl.issued_at_unix_s >= crl.next_update_unix_s {
        return Err(BundleSignatureError::CrlInvalidWindow);
    }
    if policy.require_fresh_crl {
        let max_valid_time = crl
            .next_update_unix_s
            .saturating_add(policy.max_clock_skew_s);
        if policy.now_unix_s > max_valid_time {
            return Err(BundleSignatureError::CrlStale);
        }
    }
    Ok(())
}

fn validate_replay_window(
    signed_at_unix_s: u64,
    nonce_hex: &str,
    policy: &VerificationPolicy,
) -> Result<(), BundleSignatureError> {
    if !is_valid_nonce(nonce_hex) {
        return Err(BundleSignatureError::InvalidNonce);
    }
    if policy.seen_nonces.contains(nonce_hex) {
        return Err(BundleSignatureError::ReplayNonceDetected);
    }
    let latest_allowed_sign = policy.now_unix_s.saturating_add(policy.max_clock_skew_s);
    if signed_at_unix_s > latest_allowed_sign {
        return Err(BundleSignatureError::SignatureFromFuture);
    }
    let earliest_allowed_sign = policy.now_unix_s.saturating_sub(policy.max_replay_window_s);
    if signed_at_unix_s < earliest_allowed_sign {
        return Err(BundleSignatureError::SignatureExpiredReplayWindow);
    }
    Ok(())
}

pub fn verify_bundle_manifest(
    manifest: &BundleSignatureManifest,
    actual_file_hashes: &BTreeMap<String, (u64, String)>,
    crl: &RevocationList,
    policy: &VerificationPolicy,
) -> Result<VerificationReport, BundleSignatureError> {
    if manifest.schema_version != SCHEMA_VERSION {
        return Err(BundleSignatureError::UnsupportedSchemaVersion(
            manifest.schema_version,
        ));
    }
    if !is_valid_identifier(&manifest.bundle_id) {
        return Err(BundleSignatureError::InvalidBundleId);
    }
    if !is_valid_identifier(&manifest.bundle_version) {
        return Err(BundleSignatureError::InvalidBundleVersion);
    }
    match manifest.algorithm {
        SignatureAlgorithm::Ed25519 => {
            if !is_lower_hex_with_len(&manifest.signature_hex, SIGNATURE_HEX_LEN) {
                return Err(BundleSignatureError::InvalidSignatureFormat);
            }
        }
    }
    if !is_lower_hex_with_len(&manifest.merkle_root_hex, SHA256_HEX_LEN) {
        return Err(BundleSignatureError::InvalidDigestFormat {
            field: "清单聚合根摘要",
        });
    }

    let remaining_validity_s = validate_certificate(&manifest.certificate, policy)?;
    validate_crl(crl, policy)?;

    let revocation_status = check_revocation_status(
        &manifest.certificate.cert_id,
        &manifest.merkle_root_hex,
        crl,
    );
    match revocation_status {
        RevocationStatus::RevokedByCertificate => {
            return Err(BundleSignatureError::CertificateRevoked {
                cert_id: manifest.certificate.cert_id.clone(),
            });
        }
        RevocationStatus::RevokedByDigest => {
            return Err(BundleSignatureError::BundleDigestRevoked);
        }
        RevocationStatus::Active => {}
    }

    validate_replay_window(manifest.signed_at_unix_s, &manifest.nonce_hex, policy)?;

    let computed_root = compute_manifest_merkle_root(&manifest.files)?;
    if computed_root != manifest.merkle_root_hex {
        return Err(BundleSignatureError::MerkleRootMismatch);
    }

    let mut manifest_paths: BTreeSet<&str> = BTreeSet::new();
    let mut total_bytes = 0u64;
    for entry in &manifest.files {
        manifest_paths.insert(entry.relative_path.as_str());
        total_bytes = match total_bytes.checked_add(entry.size_bytes) {
            Some(sum) => sum,
            None => {
                return Err(BundleSignatureError::BundleTooLarge {
                    total_bytes: u64::MAX,
                    limit: MAX_TOTAL_BUNDLE_BYTES,
                });
            }
        };
        if total_bytes > MAX_TOTAL_BUNDLE_BYTES {
            return Err(BundleSignatureError::BundleTooLarge {
                total_bytes,
                limit: MAX_TOTAL_BUNDLE_BYTES,
            });
        }
        match actual_file_hashes.get(&entry.relative_path) {
            Some((actual_size, actual_hash)) => {
                if !is_lower_hex_with_len(actual_hash, SHA256_HEX_LEN) {
                    return Err(BundleSignatureError::InvalidDigestFormat {
                        field: "实际文件哈希摘要",
                    });
                }
                if *actual_size != entry.size_bytes || actual_hash != &entry.sha256_hex {
                    return Err(BundleSignatureError::DigestMismatch {
                        path: entry.relative_path.clone(),
                    });
                }
            }
            None => {
                return Err(BundleSignatureError::MissingActualFile {
                    path: entry.relative_path.clone(),
                });
            }
        }
    }

    for actual_path in actual_file_hashes.keys() {
        validate_relative_path(actual_path)?;
        if !manifest_paths.contains(actual_path.as_str()) {
            return Err(BundleSignatureError::UnlistedExtraFile {
                path: actual_path.clone(),
            });
        }
    }

    Ok(VerificationReport {
        bundle_id: manifest.bundle_id.clone(),
        cert_id: manifest.certificate.cert_id.clone(),
        file_count: manifest.files.len(),
        total_bytes,
        merkle_root_hex: computed_root,
        revocation_status,
        remaining_validity_s,
        crl_sequence: crl.sequence,
    })
}

#[cfg(test)]
mod tests;
