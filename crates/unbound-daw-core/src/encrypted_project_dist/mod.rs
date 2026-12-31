use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const DIST_ARCHIVE_MAGIC: [u8; 8] = *b"UBDAWPK1";
pub const DIST_ARCHIVE_FORMAT_VERSION: u16 = 1;
pub const EXTRA_KEY_ARCHIVE_DIST: &str = "daw_archive_dist_v1";
pub const DOMAIN_ARCHIVE_V1: &[u8] = b"UBDAW-ARC-SIGN-V1\0";

const PAYLOAD_MAGIC: [u8; 4] = *b"UDPL";
const PAYLOAD_PROJECT_PATH: &str = "project.json";
const PAYLOAD_BUNDLE_MANIFEST_PATH: &str = "bundle_manifest.json";
const PAYLOAD_EXT_LOCK_PATH: &str = "extension_lock.json";
const ASSETS_PREFIX: &str = "assets/";

const ALLOWED_EXTENSIONS: &[&str] = &["json", "wav", "flac", "mid", "midi", "preset", "svg"];

const WINDOWS_RESERVED_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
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

const SHA256_H0: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DistError {
    EmptyPassphrase,
    InvalidMagic,
    UnsupportedFormatVersion(u16),
    TruncatedArchive,
    TrailingBytes,
    InvalidHeader(String),
    InvalidKdfIterations(u32),
    InvalidSignatureHex,
    AuthenticationFailed,
    MerkleMismatch,
    ExtensionLockDigestMismatch,
    UnsafePath { path: String, reason: &'static str },
    UnsafeSvgAsset { path: String, reason: &'static str },
    SymlinkForbidden(String),
    LimitExceeded(&'static str),
    MalformedPayload(&'static str),
    MissingRequiredEntry(&'static str),
    InvalidStateTransition { from: String, to: String },
    Io(String),
}

impl fmt::Display for DistError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPassphrase => write!(f, "归档口令不能为空"),
            Self::InvalidMagic => write!(f, "归档魔数无效，不是受支持的加密工程分发包"),
            Self::UnsupportedFormatVersion(ver) => {
                write!(f, "不支持的归档格式版本：{ver}")
            }
            Self::TruncatedArchive => write!(f, "归档数据被截断，长度不足"),
            Self::TrailingBytes => write!(f, "归档末尾存在未认证的多余字节"),
            Self::InvalidHeader(reason) => write!(f, "归档认证头无效：{reason}"),
            Self::InvalidKdfIterations(iter) => {
                write!(f, "密钥派生迭代次数不合规：{iter}")
            }
            Self::InvalidSignatureHex => write!(f, "签名十六进制编码格式无效"),
            Self::AuthenticationFailed => {
                write!(f, "归档认证失败：口令错误、认证头被篡改或密文损坏")
            }
            Self::MerkleMismatch => write!(f, "载荷默克尔根摘要校验不匹配"),
            Self::ExtensionLockDigestMismatch => write!(f, "扩展锁表摘要校验不匹配"),
            Self::UnsafePath { path, reason } => {
                write!(f, "检测到不安全路径「{path}」：{reason}")
            }
            Self::UnsafeSvgAsset { path, reason } => {
                write!(f, "矢量图资源「{path}」未通过安全检查：{reason}")
            }
            Self::SymlinkForbidden(path) => {
                write!(f, "拒绝处理符号链接路径：{path}")
            }
            Self::LimitExceeded(what) => write!(f, "超出安全限额：{what}"),
            Self::MalformedPayload(reason) => write!(f, "载荷结构损坏：{reason}"),
            Self::MissingRequiredEntry(name) => write!(f, "缺少必需的工程条目：{name}"),
            Self::InvalidStateTransition { from, to } => {
                write!(f, "非法的解包状态转换：从「{from}」到「{to}」")
            }
            Self::Io(msg) => write!(f, "文件系统操作失败：{msg}"),
        }
    }
}

impl std::error::Error for DistError {}

impl From<io::Error> for DistError {
    fn from(value: io::Error) -> Self {
        Self::Io(value.to_string())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DistLimits {
    pub max_header_bytes: usize,
    pub max_files: usize,
    pub max_file_bytes: usize,
    pub max_total_payload_bytes: usize,
    pub max_path_len: usize,
    pub max_path_depth: usize,
    pub min_kdf_iterations: u32,
    pub max_kdf_iterations: u32,
}

impl Default for DistLimits {
    fn default() -> Self {
        Self {
            max_header_bytes: 64 * 1024,
            max_files: 2048,
            max_file_bytes: 64 * 1024 * 1024,
            max_total_payload_bytes: 256 * 1024 * 1024,
            max_path_len: 192,
            max_path_depth: 12,
            min_kdf_iterations: 1000,
            max_kdf_iterations: 5_000_000,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KdfProfile {
    Pbkdf2HmacSha256 { iterations: u32, salt: [u8; 32] },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DistArchiveHeader {
    pub magic: [u8; 8],
    pub format_version: u16,
    pub archive_id: String,
    pub kdf_profile: KdfProfile,
    pub nonce: [u8; 12],
    pub signer_key_id: String,
    pub signature_hex: String,
    pub payload_merkle_root_hex: String,
    pub ext_lock_sha256_hex: String,
    pub created_at_unix_s: u64,
    pub entry_count: u32,
    pub plaintext_len: u64,
    pub ciphertext_len: u64,
    pub tag: [u8; 16],
}

impl DistArchiveHeader {
    pub fn to_aad_bytes(&self) -> Vec<u8> {
        let mut buf = Vec::with_capacity(256);
        buf.extend_from_slice(&self.magic);
        buf.extend_from_slice(&self.format_version.to_be_bytes());
        write_len_prefixed_str(&mut buf, &self.archive_id);
        match &self.kdf_profile {
            KdfProfile::Pbkdf2HmacSha256 { iterations, salt } => {
                buf.push(1);
                buf.extend_from_slice(&iterations.to_be_bytes());
                buf.extend_from_slice(salt);
            }
        }
        buf.extend_from_slice(&self.nonce);
        write_len_prefixed_str(&mut buf, &self.signer_key_id);
        write_len_prefixed_str(&mut buf, &self.signature_hex);
        write_len_prefixed_str(&mut buf, &self.payload_merkle_root_hex);
        write_len_prefixed_str(&mut buf, &self.ext_lock_sha256_hex);
        buf.extend_from_slice(&self.created_at_unix_s.to_be_bytes());
        buf.extend_from_slice(&self.entry_count.to_be_bytes());
        buf.extend_from_slice(&self.plaintext_len.to_be_bytes());
        buf
    }

    pub fn header_sha256_hex(&self) -> String {
        let digest = sha256(&self.to_aad_bytes());
        hex_encode_lower(&digest)
    }

    pub fn signing_message(&self) -> Vec<u8> {
        let header_hash = sha256(&self.to_aad_bytes());
        let mut msg = Vec::with_capacity(DOMAIN_ARCHIVE_V1.len() + 256);
        msg.extend_from_slice(DOMAIN_ARCHIVE_V1);
        write_len_prefixed_str(&mut msg, &self.archive_id);
        msg.extend_from_slice(&self.format_version.to_be_bytes());
        match &self.kdf_profile {
            KdfProfile::Pbkdf2HmacSha256 { iterations, salt } => {
                msg.push(1);
                msg.extend_from_slice(&iterations.to_be_bytes());
                msg.extend_from_slice(salt);
            }
        }
        msg.extend_from_slice(&self.nonce);
        msg.extend_from_slice(&header_hash);
        write_len_prefixed_str(&mut msg, &self.payload_merkle_root_hex);
        write_len_prefixed_str(&mut msg, &self.ext_lock_sha256_hex);
        msg
    }

    pub fn to_extra_field_json(&self) -> String {
        let kdf_name = match self.kdf_profile {
            KdfProfile::Pbkdf2HmacSha256 { .. } => "pbkdf2-hmac-sha256",
        };
        format!(
            "{{\"archive_id\":\"{}\",\"kdf_profile\":\"{}\",\"signer_key_id\":\"{}\",\"created_at_unix_s\":{},\"ext_lock_merkle_root\":\"{}\"}}",
            json_escape(&self.archive_id),
            kdf_name,
            json_escape(&self.signer_key_id),
            self.created_at_unix_s,
            json_escape(&self.ext_lock_sha256_hex),
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DistSealOptions {
    pub archive_id: String,
    pub passphrase: String,
    pub kdf_iterations: u32,
    pub salt: [u8; 32],
    pub nonce: [u8; 12],
    pub signer_key_id: String,
    pub signature_hex: String,
    pub created_at_unix_s: u64,
    pub limits: DistLimits,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DistProjectPayload {
    pub project_json: Vec<u8>,
    pub bundle_manifest_json: Vec<u8>,
    pub extension_lock_json: Vec<u8>,
    pub assets: BTreeMap<String, Vec<u8>>,
}

impl DistProjectPayload {
    pub fn sorted_entries(&self) -> Vec<(&str, &[u8])> {
        let mut entries = Vec::with_capacity(3 + self.assets.len());
        entries.push((
            PAYLOAD_BUNDLE_MANIFEST_PATH,
            self.bundle_manifest_json.as_slice(),
        ));
        entries.push((PAYLOAD_EXT_LOCK_PATH, self.extension_lock_json.as_slice()));
        entries.push((PAYLOAD_PROJECT_PATH, self.project_json.as_slice()));
        for (rel_path, data) in &self.assets {
            entries.push((rel_path.as_str(), data.as_slice()));
        }
        entries.sort_by(|a, b| a.0.cmp(b.0));
        entries
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnpackState {
    Idle,
    HeaderVerified,
    DecryptedVerified,
    Staging,
    Swapping,
    Committed,
    RolledBack { reason: String },
}

impl UnpackState {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::HeaderVerified => "认证头已校验",
            Self::DecryptedVerified => "载荷已解密校验",
            Self::Staging => "隔离暂存中",
            Self::Swapping => "原子替换中",
            Self::Committed => "已提交",
            Self::RolledBack { .. } => "已回滚",
        }
    }

    fn can_transition_to(&self, next: &Self) -> bool {
        match (self, next) {
            (Self::Idle, Self::HeaderVerified) => true,
            (Self::HeaderVerified, Self::DecryptedVerified) => true,
            (Self::DecryptedVerified, Self::Staging) => true,
            (Self::Staging, Self::Swapping) => true,
            (Self::Swapping, Self::Committed) => true,
            (Self::Committed, _) => false,
            (Self::RolledBack { .. }, _) => false,
            (_, Self::RolledBack { .. }) => true,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnpackJournal {
    state: UnpackState,
    history: Vec<UnpackState>,
}

impl Default for UnpackJournal {
    fn default() -> Self {
        Self::new()
    }
}

impl UnpackJournal {
    pub fn new() -> Self {
        Self {
            state: UnpackState::Idle,
            history: vec![UnpackState::Idle],
        }
    }

    pub fn state(&self) -> &UnpackState {
        &self.state
    }

    pub fn history(&self) -> &[UnpackState] {
        &self.history
    }

    pub fn transition(&mut self, next: UnpackState) -> Result<(), DistError> {
        if !self.state.can_transition_to(&next) {
            return Err(DistError::InvalidStateTransition {
                from: self.state.label().to_string(),
                to: next.label().to_string(),
            });
        }
        self.history.push(next.clone());
        self.state = next;
        Ok(())
    }

    pub fn rollback(&mut self, reason: impl Into<String>) {
        let next = UnpackState::RolledBack {
            reason: reason.into(),
        };
        if self.state.can_transition_to(&next) {
            self.history.push(next.clone());
            self.state = next;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnpackOutcome {
    pub header: DistArchiveHeader,
    pub written_files: Vec<PathBuf>,
    pub journal: UnpackJournal,
}

pub fn validate_dist_rel_path(rel_path: &str, limits: &DistLimits) -> Result<(), DistError> {
    if rel_path.is_empty() || rel_path.len() > limits.max_path_len {
        return Err(DistError::UnsafePath {
            path: rel_path.to_string(),
            reason: "路径为空或超过长度上限",
        });
    }
    if rel_path.contains('\0') {
        return Err(DistError::UnsafePath {
            path: rel_path.to_string(),
            reason: "禁止包含空字符",
        });
    }
    if rel_path.contains('\\') {
        return Err(DistError::UnsafePath {
            path: rel_path.to_string(),
            reason: "禁止使用反斜杠分隔符",
        });
    }
    if rel_path.starts_with('/') || rel_path.ends_with('/') {
        return Err(DistError::UnsafePath {
            path: rel_path.to_string(),
            reason: "禁止绝对路径或末尾斜杠",
        });
    }
    if rel_path.contains(':') {
        return Err(DistError::UnsafePath {
            path: rel_path.to_string(),
            reason: "禁止盘符或备用数据流冒号",
        });
    }

    let segments: Vec<&str> = rel_path.split('/').collect();
    if segments.len() > limits.max_path_depth {
        return Err(DistError::UnsafePath {
            path: rel_path.to_string(),
            reason: "目录层级超出上限",
        });
    }

    for seg in &segments {
        if seg.is_empty() || *seg == "." || *seg == ".." {
            return Err(DistError::UnsafePath {
                path: rel_path.to_string(),
                reason: "禁止路径穿越或空路径段",
            });
        }
        if seg.ends_with(' ') || seg.ends_with('.') {
            return Err(DistError::UnsafePath {
                path: rel_path.to_string(),
                reason: "路径段末尾禁止空格或点号",
            });
        }
        let stem_upper = seg.split('.').next().unwrap_or("").to_ascii_uppercase();
        if WINDOWS_RESERVED_NAMES.contains(&stem_upper.as_str()) {
            return Err(DistError::UnsafePath {
                path: rel_path.to_string(),
                reason: "禁止使用系统保留设备名",
            });
        }
    }

    let file_name = segments.last().copied().unwrap_or("");
    let ext = file_name
        .rsplit('.')
        .next()
        .filter(|e| file_name.contains('.') && !e.is_empty())
        .map(str::to_ascii_lowercase);
    match ext.as_deref() {
        Some(e) if ALLOWED_EXTENSIONS.contains(&e) => Ok(()),
        _ => Err(DistError::UnsafePath {
            path: rel_path.to_string(),
            reason: "文件扩展名不在允许白名单内",
        }),
    }
}

pub fn validate_svg_asset(path: &str, payload: &[u8]) -> Result<(), DistError> {
    let text = std::str::from_utf8(payload).map_err(|_| DistError::UnsafeSvgAsset {
        path: path.to_string(),
        reason: "不是有效的文本编码",
    })?;
    let lower = text.to_ascii_lowercase();
    if !lower.contains("<svg") {
        return Err(DistError::UnsafeSvgAsset {
            path: path.to_string(),
            reason: "缺少根标签",
        });
    }
    for forbidden in [
        "<script",
        "javascript:",
        "onload=",
        "onerror=",
        "http:",
        "https:",
        "xlink:href",
        "<foreignobject",
    ] {
        if lower.contains(forbidden) {
            return Err(DistError::UnsafeSvgAsset {
                path: path.to_string(),
                reason: "包含被禁止的脚本或外部引用",
            });
        }
    }
    Ok(())
}

pub fn compute_payload_merkle_root(entries: &[(&str, &[u8])]) -> [u8; 32] {
    let mut leaves = Vec::with_capacity(entries.len());
    for (rel_path, data) in entries {
        let mut buf = Vec::with_capacity(rel_path.len() + 1 + data.len());
        buf.extend_from_slice(rel_path.as_bytes());
        buf.push(0);
        buf.extend_from_slice(data);
        leaves.push(sha256(&buf));
    }
    merkle_root_from_leaves(&leaves)
}

pub fn seal_project_distribution(
    payload: &DistProjectPayload,
    options: &DistSealOptions,
) -> Result<Vec<u8>, DistError> {
    if options.passphrase.is_empty() {
        return Err(DistError::EmptyPassphrase);
    }
    if options.archive_id.is_empty() {
        return Err(DistError::InvalidHeader("归档标识不能为空".to_string()));
    }
    validate_kdf_iterations(options.kdf_iterations, &options.limits)?;
    if !options.signature_hex.is_empty() && hex_decode_fixed::<64>(&options.signature_hex).is_none()
    {
        return Err(DistError::InvalidSignatureHex);
    }

    let entries = payload.sorted_entries();
    if entries.len() > options.limits.max_files {
        return Err(DistError::LimitExceeded("归档文件数量超出上限"));
    }

    let mut total_bytes: usize = 0;
    for (rel_path, data) in &entries {
        validate_dist_rel_path(rel_path, &options.limits)?;
        if *rel_path != PAYLOAD_PROJECT_PATH
            && *rel_path != PAYLOAD_BUNDLE_MANIFEST_PATH
            && *rel_path != PAYLOAD_EXT_LOCK_PATH
            && !rel_path.starts_with(ASSETS_PREFIX)
        {
            return Err(DistError::UnsafePath {
                path: (*rel_path).to_string(),
                reason: "资产文件必须位于资源目录前缀下",
            });
        }
        if data.len() > options.limits.max_file_bytes {
            return Err(DistError::LimitExceeded("单个文件体积超出上限"));
        }
        total_bytes = total_bytes
            .checked_add(data.len())
            .ok_or(DistError::LimitExceeded("载荷总字节数溢出"))?;
        if total_bytes > options.limits.max_total_payload_bytes {
            return Err(DistError::LimitExceeded("载荷总体积超出上限"));
        }
        if rel_path.to_ascii_lowercase().ends_with(".svg") {
            validate_svg_asset(rel_path, data)?;
        }
    }

    let plaintext = encode_payload(&entries)?;
    let merkle_root = compute_payload_merkle_root(&entries);
    let ext_lock_hash = sha256(&payload.extension_lock_json);

    let mut header = DistArchiveHeader {
        magic: DIST_ARCHIVE_MAGIC,
        format_version: DIST_ARCHIVE_FORMAT_VERSION,
        archive_id: options.archive_id.clone(),
        kdf_profile: KdfProfile::Pbkdf2HmacSha256 {
            iterations: options.kdf_iterations,
            salt: options.salt,
        },
        nonce: options.nonce,
        signer_key_id: options.signer_key_id.clone(),
        signature_hex: options.signature_hex.clone(),
        payload_merkle_root_hex: hex_encode_lower(&merkle_root),
        ext_lock_sha256_hex: hex_encode_lower(&ext_lock_hash),
        created_at_unix_s: options.created_at_unix_s,
        entry_count: entries.len() as u32,
        plaintext_len: plaintext.len() as u64,
        ciphertext_len: 0,
        tag: [0u8; 16],
    };

    let aad = header.to_aad_bytes();
    if aad.len() > options.limits.max_header_bytes {
        return Err(DistError::LimitExceeded("认证头体积超出上限"));
    }

    let mut key = derive_archive_key(
        options.passphrase.as_bytes(),
        &options.salt,
        options.kdf_iterations,
    );
    let (ciphertext, tag) = chacha20_poly1305_encrypt(&key, &options.nonce, &aad, &plaintext);
    key.fill(0);

    header.ciphertext_len = ciphertext.len() as u64;
    header.tag = tag;

    let mut out = Vec::with_capacity(aad.len() + 4 + 8 + 16 + ciphertext.len());
    out.extend_from_slice(&aad);
    out.extend_from_slice(&header.ciphertext_len.to_be_bytes());
    out.extend_from_slice(&header.tag);
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

pub fn inspect_distribution_header(
    archive_bytes: &[u8],
    limits: &DistLimits,
) -> Result<DistArchiveHeader, DistError> {
    let (header, _) = parse_header_and_ciphertext(archive_bytes, limits)?;
    Ok(header)
}

pub fn open_project_distribution(
    archive_bytes: &[u8],
    passphrase: &str,
    limits: &DistLimits,
) -> Result<(DistArchiveHeader, DistProjectPayload), DistError> {
    if passphrase.is_empty() {
        return Err(DistError::EmptyPassphrase);
    }
    let (header, ct_slice) = parse_header_and_ciphertext(archive_bytes, limits)?;
    let (iterations, salt) = match &header.kdf_profile {
        KdfProfile::Pbkdf2HmacSha256 { iterations, salt } => (*iterations, salt),
    };
    let aad = header.to_aad_bytes();
    let mut key = derive_archive_key(passphrase.as_bytes(), salt, iterations);
    let plaintext = chacha20_poly1305_decrypt(&key, &header.nonce, &aad, ct_slice, &header.tag)
        .ok_or(DistError::AuthenticationFailed)?;
    key.fill(0);

    if plaintext.len() as u64 != header.plaintext_len {
        return Err(DistError::MalformedPayload("明文长度与认证头记录不一致"));
    }

    let entries = decode_payload(&plaintext, &header, limits)?;
    let ref_entries: Vec<(&str, &[u8])> = entries
        .iter()
        .map(|(p, d)| (p.as_str(), d.as_slice()))
        .collect();
    let computed_merkle = hex_encode_lower(&compute_payload_merkle_root(&ref_entries));
    if !constant_time_eq(
        computed_merkle.as_bytes(),
        header.payload_merkle_root_hex.as_bytes(),
    ) {
        return Err(DistError::MerkleMismatch);
    }

    let mut project_json: Option<Vec<u8>> = None;
    let mut bundle_manifest_json: Option<Vec<u8>> = None;
    let mut extension_lock_json: Option<Vec<u8>> = None;
    let mut assets = BTreeMap::new();

    for (rel_path, data) in entries {
        if rel_path == PAYLOAD_PROJECT_PATH {
            project_json = Some(data);
        } else if rel_path == PAYLOAD_BUNDLE_MANIFEST_PATH {
            bundle_manifest_json = Some(data);
        } else if rel_path == PAYLOAD_EXT_LOCK_PATH {
            extension_lock_json = Some(data);
        } else {
            if !rel_path.starts_with(ASSETS_PREFIX) {
                return Err(DistError::UnsafePath {
                    path: rel_path,
                    reason: "未授权的根目录条目",
                });
            }
            if rel_path.to_ascii_lowercase().ends_with(".svg") {
                validate_svg_asset(&rel_path, &data)?;
            }
            assets.insert(rel_path, data);
        }
    }

    let project_json = project_json.ok_or(DistError::MissingRequiredEntry(PAYLOAD_PROJECT_PATH))?;
    let bundle_manifest_json = bundle_manifest_json.ok_or(DistError::MissingRequiredEntry(
        PAYLOAD_BUNDLE_MANIFEST_PATH,
    ))?;
    let extension_lock_json =
        extension_lock_json.ok_or(DistError::MissingRequiredEntry(PAYLOAD_EXT_LOCK_PATH))?;

    let ext_lock_hash = hex_encode_lower(&sha256(&extension_lock_json));
    if !constant_time_eq(
        ext_lock_hash.as_bytes(),
        header.ext_lock_sha256_hex.as_bytes(),
    ) {
        return Err(DistError::ExtensionLockDigestMismatch);
    }

    Ok((
        header,
        DistProjectPayload {
            project_json,
            bundle_manifest_json,
            extension_lock_json,
            assets,
        },
    ))
}

pub fn unpack_distribution_atomic(
    archive_bytes: &[u8],
    passphrase: &str,
    limits: &DistLimits,
    staging_dir: &Path,
    target_dir: &Path,
) -> Result<UnpackOutcome, DistError> {
    let mut journal = UnpackJournal::new();

    if let Err(err) = inspect_distribution_header(archive_bytes, limits) {
        journal.rollback(err.to_string());
        return Err(err);
    }
    journal.transition(UnpackState::HeaderVerified)?;

    let (header, payload) = match open_project_distribution(archive_bytes, passphrase, limits) {
        Ok(val) => val,
        Err(err) => {
            journal.rollback(err.to_string());
            return Err(err);
        }
    };
    journal.transition(UnpackState::DecryptedVerified)?;

    if let Err(err) = prepare_clean_staging_dir(staging_dir) {
        journal.rollback(err.to_string());
        return Err(err);
    }
    journal.transition(UnpackState::Staging)?;

    let staged_rel_paths = match write_payload_to_staging(staging_dir, &payload, limits) {
        Ok(paths) => paths,
        Err(err) => {
            cleanup_dir_silent(staging_dir);
            journal.rollback(err.to_string());
            return Err(err);
        }
    };

    journal.transition(UnpackState::Swapping)?;
    if let Err(err) = swap_staging_into_target(staging_dir, target_dir) {
        cleanup_dir_silent(staging_dir);
        journal.rollback(err.to_string());
        return Err(err);
    }

    journal.transition(UnpackState::Committed)?;
    let written_files = staged_rel_paths
        .into_iter()
        .map(|rel| target_dir.join(rel))
        .collect();

    Ok(UnpackOutcome {
        header,
        written_files,
        journal,
    })
}

fn prepare_clean_staging_dir(staging_dir: &Path) -> Result<(), DistError> {
    if staging_dir.exists() || fs::symlink_metadata(staging_dir).is_ok() {
        let meta = fs::symlink_metadata(staging_dir)?;
        if meta.file_type().is_symlink() {
            return Err(DistError::SymlinkForbidden(
                staging_dir.display().to_string(),
            ));
        }
        fs::remove_dir_all(staging_dir)?;
    }
    fs::create_dir_all(staging_dir)?;
    Ok(())
}

fn write_payload_to_staging(
    staging_dir: &Path,
    payload: &DistProjectPayload,
    limits: &DistLimits,
) -> Result<Vec<PathBuf>, DistError> {
    let entries = payload.sorted_entries();
    let mut staged = Vec::with_capacity(entries.len());
    for (rel_path, data) in entries {
        validate_dist_rel_path(rel_path, limits)?;
        let dest = staging_dir.join(rel_path);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
            let meta = fs::symlink_metadata(parent)?;
            if meta.file_type().is_symlink() {
                return Err(DistError::SymlinkForbidden(parent.display().to_string()));
            }
        }
        fs::write(&dest, data)?;
        staged.push(PathBuf::from(rel_path));
    }
    Ok(staged)
}

fn swap_staging_into_target(staging_dir: &Path, target_dir: &Path) -> Result<(), DistError> {
    if target_dir.exists() || fs::symlink_metadata(target_dir).is_ok() {
        let meta = fs::symlink_metadata(target_dir)?;
        if meta.file_type().is_symlink() {
            return Err(DistError::SymlinkForbidden(
                target_dir.display().to_string(),
            ));
        }
    }
    if let Some(parent) = target_dir.parent() {
        fs::create_dir_all(parent)?;
    }

    let backup_dir = build_backup_path(target_dir);
    let had_existing = target_dir.exists();
    if had_existing {
        cleanup_dir_silent(&backup_dir);
        fs::rename(target_dir, &backup_dir)?;
    }

    match fs::rename(staging_dir, target_dir) {
        Ok(()) => {
            if had_existing {
                cleanup_dir_silent(&backup_dir);
            }
            Ok(())
        }
        Err(err) => {
            if had_existing {
                let _ = fs::rename(&backup_dir, target_dir);
            }
            Err(DistError::Io(err.to_string()))
        }
    }
}

fn build_backup_path(target_dir: &Path) -> PathBuf {
    let mut name = target_dir
        .file_name()
        .map(|s| s.to_os_string())
        .unwrap_or_else(|| "target".into());
    name.push(".udawpkg_backup");
    target_dir.with_file_name(name)
}

fn cleanup_dir_silent(dir: &Path) {
    if let Ok(meta) = fs::symlink_metadata(dir) {
        if meta.file_type().is_symlink() || meta.is_file() {
            let _ = fs::remove_file(dir);
        } else {
            let _ = fs::remove_dir_all(dir);
        }
    }
}

fn validate_kdf_iterations(iterations: u32, limits: &DistLimits) -> Result<(), DistError> {
    if iterations < limits.min_kdf_iterations || iterations > limits.max_kdf_iterations {
        return Err(DistError::InvalidKdfIterations(iterations));
    }
    Ok(())
}

fn parse_header_and_ciphertext<'a>(
    bytes: &'a [u8],
    limits: &DistLimits,
) -> Result<(DistArchiveHeader, &'a [u8]), DistError> {
    if bytes.len() < DIST_ARCHIVE_MAGIC.len() + 2 {
        return Err(DistError::TruncatedArchive);
    }
    let mut cursor = 0usize;
    let mut magic = [0u8; 8];
    magic.copy_from_slice(&bytes[cursor..cursor + 8]);
    cursor += 8;
    if magic != DIST_ARCHIVE_MAGIC {
        return Err(DistError::InvalidMagic);
    }

    let format_version = read_u16_be(bytes, &mut cursor)?;
    if format_version != DIST_ARCHIVE_FORMAT_VERSION {
        return Err(DistError::UnsupportedFormatVersion(format_version));
    }

    let archive_id = read_len_prefixed_str(bytes, &mut cursor, limits.max_header_bytes)?;
    if archive_id.is_empty() {
        return Err(DistError::InvalidHeader("归档标识不能为空".to_string()));
    }

    let kdf_kind = read_u8(bytes, &mut cursor)?;
    if kdf_kind != 1 {
        return Err(DistError::InvalidHeader("不支持的密钥派生算法".to_string()));
    }
    let iterations = read_u32_be(bytes, &mut cursor)?;
    validate_kdf_iterations(iterations, limits)?;
    let salt = read_fixed::<32>(bytes, &mut cursor)?;
    let nonce = read_fixed::<12>(bytes, &mut cursor)?;

    let signer_key_id = read_len_prefixed_str(bytes, &mut cursor, limits.max_header_bytes)?;
    let signature_hex = read_len_prefixed_str(bytes, &mut cursor, limits.max_header_bytes)?;
    if !signature_hex.is_empty() && hex_decode_fixed::<64>(&signature_hex).is_none() {
        return Err(DistError::InvalidSignatureHex);
    }

    let payload_merkle_root_hex =
        read_len_prefixed_str(bytes, &mut cursor, limits.max_header_bytes)?;
    if hex_decode_fixed::<32>(&payload_merkle_root_hex).is_none() {
        return Err(DistError::InvalidHeader(
            "默克尔根十六进制格式无效".to_string(),
        ));
    }
    let ext_lock_sha256_hex = read_len_prefixed_str(bytes, &mut cursor, limits.max_header_bytes)?;
    if hex_decode_fixed::<32>(&ext_lock_sha256_hex).is_none() {
        return Err(DistError::InvalidHeader("扩展锁表摘要格式无效".to_string()));
    }

    let created_at_unix_s = read_u64_be(bytes, &mut cursor)?;
    let entry_count = read_u32_be(bytes, &mut cursor)?;
    let plaintext_len = read_u64_be(bytes, &mut cursor)?;

    if cursor > limits.max_header_bytes {
        return Err(DistError::LimitExceeded("认证头体积超出上限"));
    }
    if entry_count as usize > limits.max_files {
        return Err(DistError::LimitExceeded("归档文件数量超出上限"));
    }

    let ciphertext_len = read_u64_be(bytes, &mut cursor)?;
    let tag = read_fixed::<16>(bytes, &mut cursor)?;

    let ct_len_usize = usize::try_from(ciphertext_len)
        .map_err(|_| DistError::LimitExceeded("密文长度超出平台上限"))?;
    let expected_end = cursor
        .checked_add(ct_len_usize)
        .ok_or(DistError::TruncatedArchive)?;
    if bytes.len() < expected_end {
        return Err(DistError::TruncatedArchive);
    }
    if bytes.len() > expected_end {
        return Err(DistError::TrailingBytes);
    }

    let header = DistArchiveHeader {
        magic,
        format_version,
        archive_id,
        kdf_profile: KdfProfile::Pbkdf2HmacSha256 { iterations, salt },
        nonce,
        signer_key_id,
        signature_hex,
        payload_merkle_root_hex,
        ext_lock_sha256_hex,
        created_at_unix_s,
        entry_count,
        plaintext_len,
        ciphertext_len,
        tag,
    };

    Ok((header, &bytes[cursor..expected_end]))
}

fn encode_payload(entries: &[(&str, &[u8])]) -> Result<Vec<u8>, DistError> {
    let mut out = Vec::new();
    out.extend_from_slice(&PAYLOAD_MAGIC);
    out.extend_from_slice(&(entries.len() as u32).to_be_bytes());
    for (rel_path, data) in entries {
        write_len_prefixed_str(&mut out, rel_path);
        out.extend_from_slice(&(data.len() as u64).to_be_bytes());
        out.extend_from_slice(data);
    }
    Ok(out)
}

fn decode_payload(
    plaintext: &[u8],
    header: &DistArchiveHeader,
    limits: &DistLimits,
) -> Result<Vec<(String, Vec<u8>)>, DistError> {
    let mut cursor = 0usize;
    let magic = read_fixed::<4>(plaintext, &mut cursor)
        .map_err(|_| DistError::MalformedPayload("载荷魔数缺失"))?;
    if magic != PAYLOAD_MAGIC {
        return Err(DistError::MalformedPayload("载荷魔数不匹配"));
    }
    let count = read_u32_be(plaintext, &mut cursor)
        .map_err(|_| DistError::MalformedPayload("载荷条目数量缺失"))?;
    if count != header.entry_count {
        return Err(DistError::MalformedPayload("载荷条目数量与认证头不一致"));
    }
    if count as usize > limits.max_files {
        return Err(DistError::LimitExceeded("归档文件数量超出上限"));
    }

    let mut out = Vec::with_capacity(count as usize);
    let mut seen = std::collections::BTreeSet::new();
    let mut total_bytes: usize = 0;

    for _ in 0..count {
        let rel_path = read_len_prefixed_str(plaintext, &mut cursor, limits.max_path_len)
            .map_err(|_| DistError::MalformedPayload("载荷路径读取失败"))?;
        validate_dist_rel_path(&rel_path, limits)?;
        if !seen.insert(rel_path.clone()) {
            return Err(DistError::MalformedPayload("载荷中存在重复路径"));
        }
        let len_u64 = read_u64_be(plaintext, &mut cursor)
            .map_err(|_| DistError::MalformedPayload("载荷条目长度读取失败"))?;
        let data_len = usize::try_from(len_u64)
            .map_err(|_| DistError::LimitExceeded("单个文件体积超出平台上限"))?;
        if data_len > limits.max_file_bytes {
            return Err(DistError::LimitExceeded("单个文件体积超出上限"));
        }
        total_bytes = total_bytes
            .checked_add(data_len)
            .ok_or(DistError::LimitExceeded("载荷总字节数溢出"))?;
        if total_bytes > limits.max_total_payload_bytes {
            return Err(DistError::LimitExceeded("载荷总体积超出上限"));
        }
        let end = cursor
            .checked_add(data_len)
            .ok_or(DistError::MalformedPayload("载荷条目越界"))?;
        if plaintext.len() < end {
            return Err(DistError::MalformedPayload("载荷条目数据被截断"));
        }
        let data = plaintext[cursor..end].to_vec();
        cursor = end;
        out.push((rel_path, data));
    }

    if cursor != plaintext.len() {
        return Err(DistError::MalformedPayload("载荷末尾存在多余字节"));
    }
    Ok(out)
}

fn write_len_prefixed_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u32).to_be_bytes());
    out.extend_from_slice(s.as_bytes());
}

fn read_u8(bytes: &[u8], cursor: &mut usize) -> Result<u8, DistError> {
    if *cursor + 1 > bytes.len() {
        return Err(DistError::TruncatedArchive);
    }
    let val = bytes[*cursor];
    *cursor += 1;
    Ok(val)
}

fn read_u16_be(bytes: &[u8], cursor: &mut usize) -> Result<u16, DistError> {
    let raw = read_fixed::<2>(bytes, cursor)?;
    Ok(u16::from_be_bytes(raw))
}

fn read_u32_be(bytes: &[u8], cursor: &mut usize) -> Result<u32, DistError> {
    let raw = read_fixed::<4>(bytes, cursor)?;
    Ok(u32::from_be_bytes(raw))
}

fn read_u64_be(bytes: &[u8], cursor: &mut usize) -> Result<u64, DistError> {
    let raw = read_fixed::<8>(bytes, cursor)?;
    Ok(u64::from_be_bytes(raw))
}

fn read_fixed<const N: usize>(bytes: &[u8], cursor: &mut usize) -> Result<[u8; N], DistError> {
    let end = cursor.checked_add(N).ok_or(DistError::TruncatedArchive)?;
    if bytes.len() < end {
        return Err(DistError::TruncatedArchive);
    }
    let mut out = [0u8; N];
    out.copy_from_slice(&bytes[*cursor..end]);
    *cursor = end;
    Ok(out)
}

fn read_len_prefixed_str(
    bytes: &[u8],
    cursor: &mut usize,
    max_len: usize,
) -> Result<String, DistError> {
    let len = read_u32_be(bytes, cursor)? as usize;
    if len > max_len {
        return Err(DistError::LimitExceeded("字段长度超出上限"));
    }
    let end = cursor.checked_add(len).ok_or(DistError::TruncatedArchive)?;
    if bytes.len() < end {
        return Err(DistError::TruncatedArchive);
    }
    let text = std::str::from_utf8(&bytes[*cursor..end])
        .map_err(|_| DistError::InvalidHeader("文本字段不是有效编码".to_string()))?;
    *cursor = end;
    Ok(text.to_string())
}

fn json_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

fn derive_archive_key(passphrase: &[u8], salt: &[u8; 32], iterations: u32) -> [u8; 32] {
    let mut derived = pbkdf2_hmac_sha256(passphrase, salt, iterations, 32);
    let mut key = [0u8; 32];
    key.copy_from_slice(&derived[..32]);
    derived.fill(0);
    key
}

fn sha256(data: &[u8]) -> [u8; 32] {
    let mut state = SHA256_H0;
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0x00);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    let mut w = [0u32; 64];
    let mut offset = 0;
    while offset < padded.len() {
        let block = &padded[offset..offset + 64];
        for i in 0..16 {
            let b0 = u32::from(block[i * 4]);
            let b1 = u32::from(block[i * 4 + 1]);
            let b2 = u32::from(block[i * 4 + 2]);
            let b3 = u32::from(block[i * 4 + 3]);
            w[i] = (b0 << 24) | (b1 << 16) | (b2 << 8) | b3;
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let mut a = state[0];
        let mut b = state[1];
        let mut c = state[2];
        let mut d = state[3];
        let mut e = state[4];
        let mut f = state[5];
        let mut g = state[6];
        let mut h = state[7];

        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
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
    for (i, word) in state.iter().enumerate() {
        let bytes = word.to_be_bytes();
        out[i * 4..i * 4 + 4].copy_from_slice(&bytes);
    }
    out
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut key_block = [0u8; 64];
    if key.len() > 64 {
        let hashed = sha256(key);
        key_block[..32].copy_from_slice(&hashed);
    } else {
        key_block[..key.len()].copy_from_slice(key);
    }

    let mut inner = Vec::with_capacity(64 + data.len());
    let mut outer = [0u8; 64 + 32];
    for i in 0..64 {
        inner.push(key_block[i] ^ 0x36);
        outer[i] = key_block[i] ^ 0x5c;
    }
    inner.extend_from_slice(data);
    let inner_hash = sha256(&inner);
    outer[64..96].copy_from_slice(&inner_hash);
    sha256(&outer)
}

fn pbkdf2_hmac_sha256(password: &[u8], salt: &[u8], iterations: u32, dk_len: usize) -> Vec<u8> {
    let block_count = dk_len.div_ceil(32);
    let mut dk = Vec::with_capacity(dk_len);
    for block_idx in 1..=block_count {
        let mut salt_block = Vec::with_capacity(salt.len() + 4);
        salt_block.extend_from_slice(salt);
        salt_block.extend_from_slice(&(block_idx as u32).to_be_bytes());
        let mut u = hmac_sha256(password, &salt_block);
        let mut t = u;
        for _ in 1..iterations {
            u = hmac_sha256(password, &u);
            for i in 0..32 {
                t[i] ^= u[i];
            }
        }
        let remaining = dk_len - dk.len();
        let take = remaining.min(32);
        dk.extend_from_slice(&t[..take]);
    }
    dk
}

fn read_u32_le(bytes: &[u8], offset: usize) -> u32 {
    let b0 = u32::from(bytes[offset]);
    let b1 = u32::from(bytes[offset + 1]);
    let b2 = u32::from(bytes[offset + 2]);
    let b3 = u32::from(bytes[offset + 3]);
    b0 | (b1 << 8) | (b2 << 16) | (b3 << 24)
}

fn quarter_round(state: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize) {
    state[a] = state[a].wrapping_add(state[b]);
    state[d] ^= state[a];
    state[d] = state[d].rotate_left(16);

    state[c] = state[c].wrapping_add(state[d]);
    state[b] ^= state[c];
    state[b] = state[b].rotate_left(12);

    state[a] = state[a].wrapping_add(state[b]);
    state[d] ^= state[a];
    state[d] = state[d].rotate_left(8);

    state[c] = state[c].wrapping_add(state[d]);
    state[b] ^= state[c];
    state[b] = state[b].rotate_left(7);
}

fn chacha20_block(key: &[u8; 32], counter: u32, nonce: &[u8; 12]) -> [u8; 64] {
    let initial: [u32; 16] = [
        0x61707865,
        0x3320646e,
        0x79622d32,
        0x6b206574,
        read_u32_le(key, 0),
        read_u32_le(key, 4),
        read_u32_le(key, 8),
        read_u32_le(key, 12),
        read_u32_le(key, 16),
        read_u32_le(key, 20),
        read_u32_le(key, 24),
        read_u32_le(key, 28),
        counter,
        read_u32_le(nonce, 0),
        read_u32_le(nonce, 4),
        read_u32_le(nonce, 8),
    ];
    let mut state = initial;
    for _ in 0..10 {
        quarter_round(&mut state, 0, 4, 8, 12);
        quarter_round(&mut state, 1, 5, 9, 13);
        quarter_round(&mut state, 2, 6, 10, 14);
        quarter_round(&mut state, 3, 7, 11, 15);
        quarter_round(&mut state, 0, 5, 10, 15);
        quarter_round(&mut state, 1, 6, 11, 12);
        quarter_round(&mut state, 2, 7, 8, 13);
        quarter_round(&mut state, 3, 4, 9, 14);
    }
    let mut out = [0u8; 64];
    for i in 0..16 {
        let word = state[i].wrapping_add(initial[i]);
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_le_bytes());
    }
    out
}

fn chacha20_xor(key: &[u8; 32], initial_counter: u32, nonce: &[u8; 12], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    let mut counter = initial_counter;
    let mut offset = 0;
    while offset < data.len() {
        let keystream = chacha20_block(key, counter, nonce);
        let chunk_len = (data.len() - offset).min(64);
        for i in 0..chunk_len {
            out.push(data[offset + i] ^ keystream[i]);
        }
        offset += chunk_len;
        counter = counter.wrapping_add(1);
    }
    out
}

fn poly1305_mac(key: &[u8; 32], msg: &[u8]) -> [u8; 16] {
    let r0 = read_u32_le(key, 0) & 0x3ffffff;
    let r1 = (read_u32_le(key, 3) >> 2) & 0x3ffff03;
    let r2 = (read_u32_le(key, 6) >> 4) & 0x3ffc0ff;
    let r3 = (read_u32_le(key, 9) >> 6) & 0x3f03fff;
    let r4 = (read_u32_le(key, 12) >> 8) & 0x00fffff;

    let s1 = r1 * 5;
    let s2 = r2 * 5;
    let s3 = r3 * 5;
    let s4 = r4 * 5;

    let mut h0: u32 = 0;
    let mut h1: u32 = 0;
    let mut h2: u32 = 0;
    let mut h3: u32 = 0;
    let mut h4: u32 = 0;

    let mut offset = 0;
    while offset < msg.len() {
        let mut block = [0u8; 17];
        let take = (msg.len() - offset).min(16);
        block[..take].copy_from_slice(&msg[offset..offset + take]);
        block[take] = 1;

        let t0 = read_u32_le(&block, 0);
        let t1 = read_u32_le(&block, 4);
        let t2 = read_u32_le(&block, 8);
        let t3 = read_u32_le(&block, 12);
        let t4 = u32::from(block[16]);

        h0 = h0.wrapping_add(t0 & 0x3ffffff);
        h1 = h1.wrapping_add(((t0 >> 26) | (t1 << 6)) & 0x3ffffff);
        h2 = h2.wrapping_add(((t1 >> 20) | (t2 << 12)) & 0x3ffffff);
        h3 = h3.wrapping_add(((t2 >> 14) | (t3 << 18)) & 0x3ffffff);
        h4 = h4.wrapping_add((t3 >> 8) | (t4 << 24));

        let d0 = u64::from(h0) * u64::from(r0)
            + u64::from(h1) * u64::from(s4)
            + u64::from(h2) * u64::from(s3)
            + u64::from(h3) * u64::from(s2)
            + u64::from(h4) * u64::from(s1);
        let mut d1 = u64::from(h0) * u64::from(r1)
            + u64::from(h1) * u64::from(r0)
            + u64::from(h2) * u64::from(s4)
            + u64::from(h3) * u64::from(s3)
            + u64::from(h4) * u64::from(s2);
        let mut d2 = u64::from(h0) * u64::from(r2)
            + u64::from(h1) * u64::from(r1)
            + u64::from(h2) * u64::from(r0)
            + u64::from(h3) * u64::from(s4)
            + u64::from(h4) * u64::from(s3);
        let mut d3 = u64::from(h0) * u64::from(r3)
            + u64::from(h1) * u64::from(r2)
            + u64::from(h2) * u64::from(r1)
            + u64::from(h3) * u64::from(r0)
            + u64::from(h4) * u64::from(s4);
        let mut d4 = u64::from(h0) * u64::from(r4)
            + u64::from(h1) * u64::from(r3)
            + u64::from(h2) * u64::from(r2)
            + u64::from(h3) * u64::from(r1)
            + u64::from(h4) * u64::from(r0);

        let mut c = (d0 >> 26) as u32;
        h0 = (d0 as u32) & 0x3ffffff;
        d1 += u64::from(c);
        c = (d1 >> 26) as u32;
        h1 = (d1 as u32) & 0x3ffffff;
        d2 += u64::from(c);
        c = (d2 >> 26) as u32;
        h2 = (d2 as u32) & 0x3ffffff;
        d3 += u64::from(c);
        c = (d3 >> 26) as u32;
        h3 = (d3 as u32) & 0x3ffffff;
        d4 += u64::from(c);
        c = (d4 >> 26) as u32;
        h4 = (d4 as u32) & 0x3ffffff;
        h0 = h0.wrapping_add(c.wrapping_mul(5));
        c = h0 >> 26;
        h0 &= 0x3ffffff;
        h1 = h1.wrapping_add(c);

        offset += take;
    }

    let mut c = h1 >> 26;
    h1 &= 0x3ffffff;
    h2 = h2.wrapping_add(c);
    c = h2 >> 26;
    h2 &= 0x3ffffff;
    h3 = h3.wrapping_add(c);
    c = h3 >> 26;
    h3 &= 0x3ffffff;
    h4 = h4.wrapping_add(c);
    c = h4 >> 26;
    h4 &= 0x3ffffff;
    h0 = h0.wrapping_add(c.wrapping_mul(5));
    c = h0 >> 26;
    h0 &= 0x3ffffff;
    h1 = h1.wrapping_add(c);

    let mut g0 = h0.wrapping_add(5);
    c = g0 >> 26;
    g0 &= 0x3ffffff;
    let mut g1 = h1.wrapping_add(c);
    c = g1 >> 26;
    g1 &= 0x3ffffff;
    let mut g2 = h2.wrapping_add(c);
    c = g2 >> 26;
    g2 &= 0x3ffffff;
    let mut g3 = h3.wrapping_add(c);
    c = g3 >> 26;
    g3 &= 0x3ffffff;
    let g4 = h4.wrapping_add(c).wrapping_sub(1 << 26);

    let mask = (g4 >> 31).wrapping_sub(1);
    g0 &= mask;
    g1 &= mask;
    g2 &= mask;
    g3 &= mask;
    let g4_masked = g4 & mask;
    let inv_mask = !mask;
    h0 = (h0 & inv_mask) | g0;
    h1 = (h1 & inv_mask) | g1;
    h2 = (h2 & inv_mask) | g2;
    h3 = (h3 & inv_mask) | g3;
    h4 = (h4 & inv_mask) | g4_masked;

    let mut f0 = (h0 | (h1 << 26)) as u64;
    let mut f1 = ((h1 >> 6) | (h2 << 20)) as u64;
    let mut f2 = ((h2 >> 12) | (h3 << 14)) as u64;
    let mut f3 = ((h3 >> 18) | (h4 << 8)) as u64;

    f0 += u64::from(read_u32_le(key, 16));
    f1 += (f0 >> 32) + u64::from(read_u32_le(key, 20));
    f2 += (f1 >> 32) + u64::from(read_u32_le(key, 24));
    f3 += (f2 >> 32) + u64::from(read_u32_le(key, 28));

    let mut out = [0u8; 16];
    out[0..4].copy_from_slice(&(f0 as u32).to_le_bytes());
    out[4..8].copy_from_slice(&(f1 as u32).to_le_bytes());
    out[8..12].copy_from_slice(&(f2 as u32).to_le_bytes());
    out[12..16].copy_from_slice(&(f3 as u32).to_le_bytes());
    out
}

fn pad16_into(buf: &mut Vec<u8>, len: usize) {
    let rem = len % 16;
    if rem != 0 {
        let pad = 16 - rem;
        buf.resize(buf.len() + pad, 0);
    }
}

fn poly1305_aead_input(aad: &[u8], ciphertext: &[u8]) -> Vec<u8> {
    let mut mac_data = Vec::with_capacity(aad.len() + ciphertext.len() + 48);
    mac_data.extend_from_slice(aad);
    pad16_into(&mut mac_data, aad.len());
    mac_data.extend_from_slice(ciphertext);
    pad16_into(&mut mac_data, ciphertext.len());
    mac_data.extend_from_slice(&(aad.len() as u64).to_le_bytes());
    mac_data.extend_from_slice(&(ciphertext.len() as u64).to_le_bytes());
    mac_data
}

fn chacha20_poly1305_encrypt(
    key: &[u8; 32],
    nonce: &[u8; 12],
    aad: &[u8],
    plaintext: &[u8],
) -> (Vec<u8>, [u8; 16]) {
    let poly_block = chacha20_block(key, 0, nonce);
    let mut poly_key = [0u8; 32];
    poly_key.copy_from_slice(&poly_block[..32]);
    let ciphertext = chacha20_xor(key, 1, nonce, plaintext);
    let mac_data = poly1305_aead_input(aad, &ciphertext);
    let tag = poly1305_mac(&poly_key, &mac_data);
    poly_key.fill(0);
    (ciphertext, tag)
}

fn chacha20_poly1305_decrypt(
    key: &[u8; 32],
    nonce: &[u8; 12],
    aad: &[u8],
    ciphertext: &[u8],
    tag: &[u8; 16],
) -> Option<Vec<u8>> {
    let poly_block = chacha20_block(key, 0, nonce);
    let mut poly_key = [0u8; 32];
    poly_key.copy_from_slice(&poly_block[..32]);
    let mac_data = poly1305_aead_input(aad, ciphertext);
    let expected = poly1305_mac(&poly_key, &mac_data);
    poly_key.fill(0);
    if !constant_time_eq(&expected, tag) {
        return None;
    }
    Some(chacha20_xor(key, 1, nonce, ciphertext))
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff: u8 = 0;
    for i in 0..a.len() {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

fn merkle_root_from_leaves(leaves: &[[u8; 32]]) -> [u8; 32] {
    if leaves.is_empty() {
        return sha256(b"UDAW_MERKLE_EMPTY");
    }
    let mut level: Vec<[u8; 32]> = Vec::with_capacity(leaves.len());
    for leaf in leaves {
        let mut buf = [0u8; 33];
        buf[0] = 0x00;
        buf[1..33].copy_from_slice(leaf);
        level.push(sha256(&buf));
    }
    while level.len() > 1 {
        let mut next = Vec::with_capacity(level.len().div_ceil(2));
        let mut i = 0;
        while i < level.len() {
            let left = level[i];
            let right = if i + 1 < level.len() {
                level[i + 1]
            } else {
                level[i]
            };
            let mut buf = [0u8; 65];
            buf[0] = 0x01;
            buf[1..33].copy_from_slice(&left);
            buf[33..65].copy_from_slice(&right);
            next.push(sha256(&buf));
            i += 2;
        }
        level = next;
    }
    level[0]
}

fn hex_encode_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(char::from(HEX[(b >> 4) as usize]));
        out.push(char::from(HEX[(b & 0x0f) as usize]));
    }
    out
}

fn hex_decode_fixed<const N: usize>(hex: &str) -> Option<[u8; N]> {
    let bytes = hex.as_bytes();
    if bytes.len() != N * 2 {
        return None;
    }
    let mut out = [0u8; N];
    for i in 0..N {
        let hi = hex_nibble(bytes[i * 2])?;
        let lo = hex_nibble(bytes[i * 2 + 1])?;
        out[i] = (hi << 4) | lo;
    }
    Some(out)
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
