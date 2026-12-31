use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

pub const EXTENSION_LOCK_SCHEMA_VERSION: u32 = 1;
pub const EXTRA_KEY_EXTENSION_LOCK: &str = "daw_extension_lock_v1";
pub const DUAL_TIMEBASE_PPQ: u32 = 960;
pub const MAX_EXTENSION_LOCK_ENTRIES: usize = 256;
pub const MAX_LOCK_ID_BYTES: usize = 96;
pub const MAX_LOCK_VERSION_BYTES: usize = 64;
pub const MAX_KEY_ID_BYTES: usize = 64;
pub const SHA256_HEX_LEN: usize = 64;

pub const CAP_AUDIO_STEREO_IN_OUT: u32 = 1 << 0;
pub const CAP_AUDIO_SIDECHAIN_IN: u32 = 1 << 1;
pub const CAP_MIDI_EVENT_IN: u32 = 1 << 2;
pub const CAP_MIDI_EVENT_OUT: u32 = 1 << 3;
pub const CAP_TEMPO_SYNC_READ: u32 = 1 << 4;
pub const CAP_DETERMINISTIC_PRESET_STATE: u32 = 1 << 5;
pub const CAP_OFFLINE_RENDER_ONLY: u32 = 1 << 6;
pub const CAP_IO_MASK: u32 =
    CAP_AUDIO_STEREO_IN_OUT | CAP_AUDIO_SIDECHAIN_IN | CAP_MIDI_EVENT_IN | CAP_MIDI_EVENT_OUT;
pub const CAP_ALLOWED_MASK: u32 = (1 << 7) - 1;

const DOMAIN_EMPTY: &[u8] = b"UBDAW-EXTLOCK-EMPTY-V1\0";
const DOMAIN_LEAF: &[u8] = b"UBDAW-EXTLOCK-LEAF-V1\0";
const DOMAIN_NODE: &[u8] = b"UBDAW-EXTLOCK-NODE-V1\0";

const SHA256_INIT: [u32; 8] = [
    0x6a09_e667,
    0xbb67_ae85,
    0x3c6e_f372,
    0xa54f_f53a,
    0x510e_527f,
    0x9b05_688c,
    0x1f83_d9ab,
    0x5be0_cd19,
];

const SHA256_K: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct LockAbiVersion {
    pub major: u16,
    pub minor: u16,
    pub patch: u16,
}

impl LockAbiVersion {
    pub const fn new(major: u16, minor: u16, patch: u16) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    pub const fn is_compatible_with_host(self, host: Self) -> bool {
        host.major == self.major && self.minor <= host.minor
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionLockEntry {
    pub extension_id: String,
    pub version: String,
    pub abi_version: LockAbiVersion,
    pub capability_bits: u32,
    pub payload_sha256_hex: String,
    pub key_id: String,
    pub preset_sha256_hex: String,
    pub timebase_ppq: u32,
    pub optional: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionLockManifest {
    pub schema_version: u32,
    pub timebase_ppq: u32,
    pub host_abi_version: LockAbiVersion,
    pub entries: BTreeMap<String, ExtensionLockEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockEntryDiffKind {
    Added,
    Removed,
    Changed {
        version_changed: bool,
        abi_changed: bool,
        capability_changed: bool,
        payload_digest_changed: bool,
        key_id_changed: bool,
        preset_digest_changed: bool,
        optional_changed: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionLockDiff {
    pub entries: BTreeMap<String, LockEntryDiffKind>,
}

impl ExtensionLockDiff {
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExtensionLockError {
    UnsupportedSchema {
        found: u32,
    },
    UnsupportedTimebasePpq {
        found: u32,
    },
    InvalidExtensionId {
        extension_id: String,
    },
    InvalidVersion {
        extension_id: String,
        version: String,
    },
    InvalidKeyId {
        extension_id: String,
        key_id: String,
    },
    MapKeyMismatch {
        map_key: String,
        entry_id: String,
    },
    DuplicateExtensionId {
        extension_id: String,
    },
    TooManyEntries {
        count: usize,
        limit: usize,
    },
    CapabilityBitsOutOfRange {
        extension_id: String,
        bits: u32,
        allowed: u32,
    },
    MissingIoCapability {
        extension_id: String,
    },
    InvalidDigestHex {
        extension_id: String,
        field: &'static str,
    },
    IncompatibleAbi {
        extension_id: String,
        host_major: u16,
        host_minor: u16,
        ext_major: u16,
        ext_minor: u16,
    },
    MissingExtraField {
        key: &'static str,
    },
    CodecError {
        message: String,
    },
}

impl fmt::Display for ExtensionLockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSchema { found } => {
                write!(f, "锁表架构版本不兼容：{found}")
            }
            Self::UnsupportedTimebasePpq { found } => {
                write!(
                    f,
                    "双时基分辨率不匹配：期望 {DUAL_TIMEBASE_PPQ}，实际 {found}"
                )
            }
            Self::InvalidExtensionId { extension_id } => {
                write!(f, "扩展标识非法：{extension_id}")
            }
            Self::InvalidVersion {
                extension_id,
                version,
            } => {
                write!(f, "扩展版本号非法：{extension_id} -> {version}")
            }
            Self::InvalidKeyId {
                extension_id,
                key_id,
            } => {
                write!(f, "签名密钥标识非法：{extension_id} -> {key_id}")
            }
            Self::MapKeyMismatch { map_key, entry_id } => {
                write!(f, "锁表键与条目扩展标识不一致：{map_key} != {entry_id}")
            }
            Self::DuplicateExtensionId { extension_id } => {
                write!(f, "扩展标识存在冲突重复项：{extension_id}")
            }
            Self::TooManyEntries { count, limit } => {
                write!(f, "扩展依赖数量超限：{count} > {limit}")
            }
            Self::CapabilityBitsOutOfRange {
                extension_id,
                bits,
                allowed,
            } => {
                write!(
                    f,
                    "扩展权限位掩码越界：{extension_id}（{bits} 超出允许范围 {allowed}）"
                )
            }
            Self::MissingIoCapability { extension_id } => {
                write!(
                    f,
                    "扩展缺少必要的音频或乐器事件输入输出权限：{extension_id}"
                )
            }
            Self::InvalidDigestHex {
                extension_id,
                field,
            } => {
                write!(f, "扩展摘要格式非法：{extension_id}（字段：{field}）")
            }
            Self::IncompatibleAbi {
                extension_id,
                host_major,
                host_minor,
                ext_major,
                ext_minor,
            } => {
                write!(
                    f,
                    "扩展接口版本不兼容：{extension_id}（宿主 {host_major}.{host_minor}，扩展 {ext_major}.{ext_minor}）"
                )
            }
            Self::MissingExtraField { key } => {
                write!(f, "工程扩展字段缺失：{key}")
            }
            Self::CodecError { message } => {
                write!(f, "锁表编解码失败：{message}")
            }
        }
    }
}

impl Error for ExtensionLockError {}

pub fn is_valid_extension_id(value: &str) -> bool {
    if value.is_empty() || value.len() > MAX_LOCK_ID_BYTES {
        return false;
    }
    if value.starts_with('.') || value.ends_with('.') || value.contains("..") {
        return false;
    }
    value
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_' || byte == b'.')
}

pub fn is_valid_key_id(value: &str) -> bool {
    if value.is_empty() || value.len() > MAX_KEY_ID_BYTES {
        return false;
    }
    value
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_' || byte == b'.')
}

pub fn is_valid_semver(value: &str) -> bool {
    if value.is_empty() || value.len() > MAX_LOCK_VERSION_BYTES {
        return false;
    }
    let (core, pre) = match value.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (value, None),
    };
    let mut parts = core.split('.');
    let Some(major) = parts.next() else {
        return false;
    };
    let Some(minor) = parts.next() else {
        return false;
    };
    let Some(patch) = parts.next() else {
        return false;
    };
    if parts.next().is_some() {
        return false;
    }
    for segment in [major, minor, patch] {
        if segment.is_empty() || !segment.bytes().all(|b| b.is_ascii_digit()) {
            return false;
        }
        if segment.len() > 1 && segment.starts_with('0') {
            return false;
        }
    }
    if let Some(prerelease) = pre {
        if prerelease.is_empty() {
            return false;
        }
        if !prerelease
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
        {
            return false;
        }
    }
    true
}

pub fn is_valid_sha256_hex(value: &str) -> bool {
    value.len() == SHA256_HEX_LEN
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub fn check_abi_compatible(host: LockAbiVersion, extension: LockAbiVersion) -> bool {
    extension.is_compatible_with_host(host)
}

pub fn validate_capability_bits(extension_id: &str, bits: u32) -> Result<(), ExtensionLockError> {
    if (bits & !CAP_ALLOWED_MASK) != 0 {
        return Err(ExtensionLockError::CapabilityBitsOutOfRange {
            extension_id: extension_id.to_string(),
            bits,
            allowed: CAP_ALLOWED_MASK,
        });
    }
    if (bits & CAP_IO_MASK) == 0 {
        return Err(ExtensionLockError::MissingIoCapability {
            extension_id: extension_id.to_string(),
        });
    }
    Ok(())
}

pub fn validate_lock_entry(
    entry: &ExtensionLockEntry,
    host_abi: LockAbiVersion,
) -> Result<(), ExtensionLockError> {
    if !is_valid_extension_id(&entry.extension_id) {
        return Err(ExtensionLockError::InvalidExtensionId {
            extension_id: entry.extension_id.clone(),
        });
    }
    if !is_valid_semver(&entry.version) {
        return Err(ExtensionLockError::InvalidVersion {
            extension_id: entry.extension_id.clone(),
            version: entry.version.clone(),
        });
    }
    if !is_valid_key_id(&entry.key_id) {
        return Err(ExtensionLockError::InvalidKeyId {
            extension_id: entry.extension_id.clone(),
            key_id: entry.key_id.clone(),
        });
    }
    if entry.timebase_ppq != DUAL_TIMEBASE_PPQ {
        return Err(ExtensionLockError::UnsupportedTimebasePpq {
            found: entry.timebase_ppq,
        });
    }
    if !check_abi_compatible(host_abi, entry.abi_version) {
        return Err(ExtensionLockError::IncompatibleAbi {
            extension_id: entry.extension_id.clone(),
            host_major: host_abi.major,
            host_minor: host_abi.minor,
            ext_major: entry.abi_version.major,
            ext_minor: entry.abi_version.minor,
        });
    }
    validate_capability_bits(&entry.extension_id, entry.capability_bits)?;
    if !is_valid_sha256_hex(&entry.payload_sha256_hex) {
        return Err(ExtensionLockError::InvalidDigestHex {
            extension_id: entry.extension_id.clone(),
            field: "载荷摘要",
        });
    }
    if !is_valid_sha256_hex(&entry.preset_sha256_hex) {
        return Err(ExtensionLockError::InvalidDigestHex {
            extension_id: entry.extension_id.clone(),
            field: "预设摘要",
        });
    }
    Ok(())
}

pub fn validate_extension_lock(manifest: &ExtensionLockManifest) -> Result<(), ExtensionLockError> {
    if manifest.schema_version != EXTENSION_LOCK_SCHEMA_VERSION {
        return Err(ExtensionLockError::UnsupportedSchema {
            found: manifest.schema_version,
        });
    }
    if manifest.timebase_ppq != DUAL_TIMEBASE_PPQ {
        return Err(ExtensionLockError::UnsupportedTimebasePpq {
            found: manifest.timebase_ppq,
        });
    }
    if manifest.entries.len() > MAX_EXTENSION_LOCK_ENTRIES {
        return Err(ExtensionLockError::TooManyEntries {
            count: manifest.entries.len(),
            limit: MAX_EXTENSION_LOCK_ENTRIES,
        });
    }
    for (map_key, entry) in &manifest.entries {
        if map_key != &entry.extension_id {
            return Err(ExtensionLockError::MapKeyMismatch {
                map_key: map_key.clone(),
                entry_id: entry.extension_id.clone(),
            });
        }
        validate_lock_entry(entry, manifest.host_abi_version)?;
    }
    Ok(())
}

pub fn build_deduped_lock_manifest(
    host_abi_version: LockAbiVersion,
    entries: Vec<ExtensionLockEntry>,
) -> Result<ExtensionLockManifest, ExtensionLockError> {
    let mut map: BTreeMap<String, ExtensionLockEntry> = BTreeMap::new();
    for entry in entries {
        validate_lock_entry(&entry, host_abi_version)?;
        if let Some(existing) = map.get(&entry.extension_id) {
            if existing != &entry {
                return Err(ExtensionLockError::DuplicateExtensionId {
                    extension_id: entry.extension_id,
                });
            }
            continue;
        }
        map.insert(entry.extension_id.clone(), entry);
    }
    if map.len() > MAX_EXTENSION_LOCK_ENTRIES {
        return Err(ExtensionLockError::TooManyEntries {
            count: map.len(),
            limit: MAX_EXTENSION_LOCK_ENTRIES,
        });
    }
    Ok(ExtensionLockManifest {
        schema_version: EXTENSION_LOCK_SCHEMA_VERSION,
        timebase_ppq: DUAL_TIMEBASE_PPQ,
        host_abi_version,
        entries: map,
    })
}

pub fn diff_extension_locks(
    base: &ExtensionLockManifest,
    target: &ExtensionLockManifest,
) -> Result<ExtensionLockDiff, ExtensionLockError> {
    validate_extension_lock(base)?;
    validate_extension_lock(target)?;
    let mut result = BTreeMap::new();
    for (id, base_entry) in &base.entries {
        match target.entries.get(id) {
            None => {
                result.insert(id.clone(), LockEntryDiffKind::Removed);
            }
            Some(target_entry) => {
                if base_entry != target_entry {
                    result.insert(
                        id.clone(),
                        LockEntryDiffKind::Changed {
                            version_changed: base_entry.version != target_entry.version,
                            abi_changed: base_entry.abi_version != target_entry.abi_version,
                            capability_changed: base_entry.capability_bits
                                != target_entry.capability_bits,
                            payload_digest_changed: base_entry.payload_sha256_hex
                                != target_entry.payload_sha256_hex,
                            key_id_changed: base_entry.key_id != target_entry.key_id,
                            preset_digest_changed: base_entry.preset_sha256_hex
                                != target_entry.preset_sha256_hex,
                            optional_changed: base_entry.optional != target_entry.optional,
                        },
                    );
                }
            }
        }
    }
    for id in target.entries.keys() {
        if !base.entries.contains_key(id) {
            result.insert(id.clone(), LockEntryDiffKind::Added);
        }
    }
    Ok(ExtensionLockDiff { entries: result })
}

struct Sha256 {
    state: [u32; 8],
    buffer: [u8; 64],
    buffer_len: usize,
    total_len: u64,
}

impl Sha256 {
    fn new() -> Self {
        Self {
            state: SHA256_INIT,
            buffer: [0u8; 64],
            buffer_len: 0,
            total_len: 0,
        }
    }

    fn update(&mut self, data: &[u8]) {
        self.total_len = self.total_len.wrapping_add(data.len() as u64);
        let mut offset = 0usize;
        if self.buffer_len > 0 {
            let take = (64 - self.buffer_len).min(data.len());
            self.buffer[self.buffer_len..self.buffer_len + take].copy_from_slice(&data[..take]);
            self.buffer_len += take;
            offset += take;
            if self.buffer_len == 64 {
                let block = self.buffer;
                self.compress(&block);
                self.buffer_len = 0;
            }
        }
        while offset + 64 <= data.len() {
            let mut block = [0u8; 64];
            block.copy_from_slice(&data[offset..offset + 64]);
            self.compress(&block);
            offset += 64;
        }
        if offset < data.len() {
            let rem = data.len() - offset;
            self.buffer[..rem].copy_from_slice(&data[offset..]);
            self.buffer_len = rem;
        }
    }

    fn update_len_prefixed(&mut self, bytes: &[u8]) {
        self.update(&(bytes.len() as u64).to_le_bytes());
        self.update(bytes);
    }

    fn compress(&mut self, block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for (i, word) in w.iter_mut().take(16).enumerate() {
            let start = i * 4;
            *word = u32::from_be_bytes([
                block[start],
                block[start + 1],
                block[start + 2],
                block[start + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let mut a = self.state[0];
        let mut b = self.state[1];
        let mut c = self.state[2];
        let mut d = self.state[3];
        let mut e = self.state[4];
        let mut f = self.state[5];
        let mut g = self.state[6];
        let mut h = self.state[7];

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

        self.state[0] = self.state[0].wrapping_add(a);
        self.state[1] = self.state[1].wrapping_add(b);
        self.state[2] = self.state[2].wrapping_add(c);
        self.state[3] = self.state[3].wrapping_add(d);
        self.state[4] = self.state[4].wrapping_add(e);
        self.state[5] = self.state[5].wrapping_add(f);
        self.state[6] = self.state[6].wrapping_add(g);
        self.state[7] = self.state[7].wrapping_add(h);
    }

    fn finalize(mut self) -> [u8; 32] {
        let bit_len = self.total_len.wrapping_mul(8);
        self.buffer[self.buffer_len] = 0x80;
        self.buffer_len += 1;
        if self.buffer_len > 56 {
            self.buffer[self.buffer_len..].fill(0);
            let block = self.buffer;
            self.compress(&block);
            self.buffer.fill(0);
        } else {
            self.buffer[self.buffer_len..56].fill(0);
        }
        self.buffer[56..64].copy_from_slice(&bit_len.to_be_bytes());
        let block = self.buffer;
        self.compress(&block);

        let mut out = [0u8; 32];
        for (i, word) in self.state.iter().enumerate() {
            out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
        }
        out
    }
}

pub fn sha256_bytes(data: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hasher.finalize()
}

pub fn encode_hex_lower(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        out.push(DIGITS[(byte >> 4) as usize] as char);
        out.push(DIGITS[(byte & 0x0f) as usize] as char);
    }
    out
}

fn hash_lock_entry(entry: &ExtensionLockEntry) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(DOMAIN_LEAF);
    hasher.update_len_prefixed(entry.extension_id.as_bytes());
    hasher.update_len_prefixed(entry.version.as_bytes());
    hasher.update(&entry.abi_version.major.to_le_bytes());
    hasher.update(&entry.abi_version.minor.to_le_bytes());
    hasher.update(&entry.abi_version.patch.to_le_bytes());
    hasher.update(&entry.capability_bits.to_le_bytes());
    hasher.update_len_prefixed(entry.payload_sha256_hex.as_bytes());
    hasher.update_len_prefixed(entry.key_id.as_bytes());
    hasher.update_len_prefixed(entry.preset_sha256_hex.as_bytes());
    hasher.update(&entry.timebase_ppq.to_le_bytes());
    hasher.update(&[u8::from(entry.optional)]);
    hasher.finalize()
}

fn hash_merkle_pair(left: &[u8; 32], right: &[u8; 32]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(DOMAIN_NODE);
    hasher.update(left);
    hasher.update(right);
    hasher.finalize()
}

pub fn compute_extension_lock_merkle(
    manifest: &ExtensionLockManifest,
) -> Result<String, ExtensionLockError> {
    validate_extension_lock(manifest)?;
    if manifest.entries.is_empty() {
        let mut hasher = Sha256::new();
        hasher.update(DOMAIN_EMPTY);
        hasher.update(&manifest.schema_version.to_le_bytes());
        hasher.update(&manifest.timebase_ppq.to_le_bytes());
        hasher.update(&manifest.host_abi_version.major.to_le_bytes());
        hasher.update(&manifest.host_abi_version.minor.to_le_bytes());
        hasher.update(&manifest.host_abi_version.patch.to_le_bytes());
        return Ok(encode_hex_lower(&hasher.finalize()));
    }

    let mut level: Vec<[u8; 32]> = manifest.entries.values().map(hash_lock_entry).collect();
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
            next.push(hash_merkle_pair(&left, &right));
            idx += 2;
        }
        level = next;
    }

    let mut root = Sha256::new();
    root.update(DOMAIN_NODE);
    root.update(&manifest.schema_version.to_le_bytes());
    root.update(&manifest.timebase_ppq.to_le_bytes());
    root.update(&manifest.host_abi_version.major.to_le_bytes());
    root.update(&manifest.host_abi_version.minor.to_le_bytes());
    root.update(&manifest.host_abi_version.patch.to_le_bytes());
    root.update(&level[0]);
    Ok(encode_hex_lower(&root.finalize()))
}

fn push_json_str(out: &mut String, value: &str) {
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let code = c as u32;
                out.push_str(&format!("\\u{code:04x}"));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn push_abi_json(out: &mut String, abi: LockAbiVersion) {
    out.push_str("{\"major\":");
    out.push_str(&abi.major.to_string());
    out.push_str(",\"minor\":");
    out.push_str(&abi.minor.to_string());
    out.push_str(",\"patch\":");
    out.push_str(&abi.patch.to_string());
    out.push('}');
}

fn push_entry_json(out: &mut String, entry: &ExtensionLockEntry) {
    out.push_str("{\"abi_version\":");
    push_abi_json(out, entry.abi_version);
    out.push_str(",\"capability_bits\":");
    out.push_str(&entry.capability_bits.to_string());
    out.push_str(",\"extension_id\":");
    push_json_str(out, &entry.extension_id);
    out.push_str(",\"key_id\":");
    push_json_str(out, &entry.key_id);
    out.push_str(",\"optional\":");
    out.push_str(if entry.optional { "true" } else { "false" });
    out.push_str(",\"payload_sha256_hex\":");
    push_json_str(out, &entry.payload_sha256_hex);
    out.push_str(",\"preset_sha256_hex\":");
    push_json_str(out, &entry.preset_sha256_hex);
    out.push_str(",\"timebase_ppq\":");
    out.push_str(&entry.timebase_ppq.to_string());
    out.push_str(",\"version\":");
    push_json_str(out, &entry.version);
    out.push('}');
}

pub fn encode_extension_lock_json(
    manifest: &ExtensionLockManifest,
) -> Result<String, ExtensionLockError> {
    validate_extension_lock(manifest)?;
    let mut out = String::new();
    out.push_str("{\"entries\":{");
    for (idx, (key, entry)) in manifest.entries.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        push_json_str(&mut out, key);
        out.push(':');
        push_entry_json(&mut out, entry);
    }
    out.push_str("},\"host_abi_version\":");
    push_abi_json(&mut out, manifest.host_abi_version);
    out.push_str(",\"schema_version\":");
    out.push_str(&manifest.schema_version.to_string());
    out.push_str(",\"timebase_ppq\":");
    out.push_str(&manifest.timebase_ppq.to_string());
    out.push('}');
    Ok(out)
}

struct JsonCursor<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonCursor<'a> {
    fn new(raw: &'a str) -> Self {
        Self {
            bytes: raw.as_bytes(),
            pos: 0,
        }
    }

    fn err(message: impl Into<String>) -> ExtensionLockError {
        ExtensionLockError::CodecError {
            message: message.into(),
        }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() {
            match self.bytes[self.pos] {
                b' ' | b'\n' | b'\r' | b'\t' => self.pos += 1,
                _ => break,
            }
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip_ws();
        self.bytes.get(self.pos).copied()
    }

    fn expect_byte(&mut self, expected: u8) -> Result<(), ExtensionLockError> {
        self.skip_ws();
        match self.bytes.get(self.pos).copied() {
            Some(actual) if actual == expected => {
                self.pos += 1;
                Ok(())
            }
            _ => Err(Self::err("输入格式与期望分隔符不匹配")),
        }
    }

    fn parse_hex4(&mut self) -> Result<u16, ExtensionLockError> {
        if self.pos + 4 > self.bytes.len() {
            return Err(Self::err("转义序列长度不足"));
        }
        let mut val = 0u16;
        for idx in 0..4 {
            let b = self.bytes[self.pos + idx];
            let digit = match b {
                b'0'..=b'9' => (b - b'0') as u16,
                b'a'..=b'f' => (b - b'a' + 10) as u16,
                b'A'..=b'F' => (b - b'A' + 10) as u16,
                _ => return Err(Self::err("转义序列包含非十六进制字符")),
            };
            val = (val << 4) | digit;
        }
        self.pos += 4;
        Ok(val)
    }

    fn parse_string(&mut self) -> Result<String, ExtensionLockError> {
        self.expect_byte(b'"')?;
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'"' {
                self.pos += 1;
                return Ok(out);
            }
            if b == b'\\' {
                self.pos += 1;
                let Some(&esc) = self.bytes.get(self.pos) else {
                    return Err(Self::err("字符串转义未闭合"));
                };
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{08}'),
                    b'f' => out.push('\u{0c}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let code = self.parse_hex4()?;
                        if (0xd800..=0xdbff).contains(&code) {
                            if self.pos + 2 > self.bytes.len()
                                || self.bytes[self.pos] != b'\\'
                                || self.bytes[self.pos + 1] != b'u'
                            {
                                return Err(Self::err("代理对转义不完整"));
                            }
                            self.pos += 2;
                            let low = self.parse_hex4()?;
                            if !(0xdc00..=0xdfff).contains(&low) {
                                return Err(Self::err("低代理项取值越界"));
                            }
                            let combined =
                                0x1_0000 + (((code - 0xd800) as u32) << 10) + (low - 0xdc00) as u32;
                            let Some(ch) = char::from_u32(combined) else {
                                return Err(Self::err("字符编码非法"));
                            };
                            out.push(ch);
                        } else {
                            let Some(ch) = char::from_u32(code as u32) else {
                                return Err(Self::err("字符编码非法"));
                            };
                            out.push(ch);
                        }
                    }
                    _ => return Err(Self::err("未知字符串转义字符")),
                }
                continue;
            }
            if b < 0x20 {
                return Err(Self::err("字符串包含未转义控制字符"));
            }
            let slice = std::str::from_utf8(&self.bytes[self.pos..])
                .map_err(|_| Self::err("输入包含非法字符编码"))?;
            let Some(ch) = slice.chars().next() else {
                return Err(Self::err("字符串未闭合"));
            };
            out.push(ch);
            self.pos += ch.len_utf8();
        }
        Err(Self::err("字符串未闭合"))
    }

    fn parse_u64(&mut self) -> Result<u64, ExtensionLockError> {
        self.skip_ws();
        let start = self.pos;
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
            self.pos += 1;
        }
        if self.pos == start {
            return Err(Self::err("期望非负整数"));
        }
        let digits = &self.bytes[start..self.pos];
        if digits.len() > 1 && digits[0] == b'0' {
            return Err(Self::err("整数禁止前导零"));
        }
        let text = std::str::from_utf8(digits).map_err(|_| Self::err("数字编码非法"))?;
        text.parse::<u64>()
            .map_err(|_| Self::err("整数数值超出范围"))
    }

    fn parse_u32(&mut self) -> Result<u32, ExtensionLockError> {
        let value = self.parse_u64()?;
        u32::try_from(value).map_err(|_| Self::err("整数超出三十二位无符号范围"))
    }

    fn parse_u16(&mut self) -> Result<u16, ExtensionLockError> {
        let value = self.parse_u64()?;
        u16::try_from(value).map_err(|_| Self::err("整数超出十六位无符号范围"))
    }

    fn parse_bool(&mut self) -> Result<bool, ExtensionLockError> {
        self.skip_ws();
        if self.bytes[self.pos..].starts_with(b"true") {
            self.pos += 4;
            return Ok(true);
        }
        if self.bytes[self.pos..].starts_with(b"false") {
            self.pos += 5;
            return Ok(false);
        }
        Err(Self::err("期望布尔值"))
    }

    fn parse_object<F>(&mut self, mut on_field: F) -> Result<(), ExtensionLockError>
    where
        F: FnMut(&mut Self, &str) -> Result<(), ExtensionLockError>,
    {
        self.expect_byte(b'{')?;
        let mut seen = BTreeSet::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(());
        }
        loop {
            let key = self.parse_string()?;
            if !seen.insert(key.clone()) {
                return Err(Self::err(format!("对象存在重复字段：{key}")));
            }
            self.expect_byte(b':')?;
            on_field(self, &key)?;
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(());
                }
                _ => return Err(Self::err("对象字段分隔符非法")),
            }
        }
    }

    fn parse_abi(&mut self) -> Result<LockAbiVersion, ExtensionLockError> {
        let mut major = None;
        let mut minor = None;
        let mut patch = None;
        self.parse_object(|cursor, key| match key {
            "major" => {
                major = Some(cursor.parse_u16()?);
                Ok(())
            }
            "minor" => {
                minor = Some(cursor.parse_u16()?);
                Ok(())
            }
            "patch" => {
                patch = Some(cursor.parse_u16()?);
                Ok(())
            }
            _ => Err(Self::err(format!("接口版本包含未知字段：{key}"))),
        })?;
        match (major, minor, patch) {
            (Some(maj), Some(min), Some(pat)) => Ok(LockAbiVersion {
                major: maj,
                minor: min,
                patch: pat,
            }),
            _ => Err(Self::err("接口版本缺少必填字段")),
        }
    }

    fn parse_entry(&mut self) -> Result<ExtensionLockEntry, ExtensionLockError> {
        let mut extension_id = None;
        let mut version = None;
        let mut abi_version = None;
        let mut capability_bits = None;
        let mut payload_sha256_hex = None;
        let mut key_id = None;
        let mut preset_sha256_hex = None;
        let mut timebase_ppq = None;
        let mut optional = None;

        self.parse_object(|cursor, key| match key {
            "extension_id" => {
                extension_id = Some(cursor.parse_string()?);
                Ok(())
            }
            "version" => {
                version = Some(cursor.parse_string()?);
                Ok(())
            }
            "abi_version" => {
                abi_version = Some(cursor.parse_abi()?);
                Ok(())
            }
            "capability_bits" => {
                capability_bits = Some(cursor.parse_u32()?);
                Ok(())
            }
            "payload_sha256_hex" => {
                payload_sha256_hex = Some(cursor.parse_string()?);
                Ok(())
            }
            "key_id" => {
                key_id = Some(cursor.parse_string()?);
                Ok(())
            }
            "preset_sha256_hex" => {
                preset_sha256_hex = Some(cursor.parse_string()?);
                Ok(())
            }
            "timebase_ppq" => {
                timebase_ppq = Some(cursor.parse_u32()?);
                Ok(())
            }
            "optional" => {
                optional = Some(cursor.parse_bool()?);
                Ok(())
            }
            _ => Err(Self::err(format!("扩展条目包含未知字段：{key}"))),
        })?;

        match (
            extension_id,
            version,
            abi_version,
            capability_bits,
            payload_sha256_hex,
            key_id,
            preset_sha256_hex,
            timebase_ppq,
            optional,
        ) {
            (
                Some(ext_id),
                Some(ver),
                Some(abi),
                Some(caps),
                Some(payload_hex),
                Some(kid),
                Some(preset_hex),
                Some(ppq),
                Some(opt),
            ) => Ok(ExtensionLockEntry {
                extension_id: ext_id,
                version: ver,
                abi_version: abi,
                capability_bits: caps,
                payload_sha256_hex: payload_hex,
                key_id: kid,
                preset_sha256_hex: preset_hex,
                timebase_ppq: ppq,
                optional: opt,
            }),
            _ => Err(Self::err("扩展条目缺少必填字段")),
        }
    }

    fn parse_entries(
        &mut self,
    ) -> Result<BTreeMap<String, ExtensionLockEntry>, ExtensionLockError> {
        let mut entries = BTreeMap::new();
        self.parse_object(|cursor, key| {
            let entry = cursor.parse_entry()?;
            entries.insert(key.to_string(), entry);
            Ok(())
        })?;
        Ok(entries)
    }

    fn parse_manifest(&mut self) -> Result<ExtensionLockManifest, ExtensionLockError> {
        let mut schema_version = None;
        let mut timebase_ppq = None;
        let mut host_abi_version = None;
        let mut entries = None;

        self.parse_object(|cursor, key| match key {
            "schema_version" => {
                schema_version = Some(cursor.parse_u32()?);
                Ok(())
            }
            "timebase_ppq" => {
                timebase_ppq = Some(cursor.parse_u32()?);
                Ok(())
            }
            "host_abi_version" => {
                host_abi_version = Some(cursor.parse_abi()?);
                Ok(())
            }
            "entries" => {
                entries = Some(cursor.parse_entries()?);
                Ok(())
            }
            _ => Err(Self::err(format!("锁表根对象包含未知字段：{key}"))),
        })?;

        self.skip_ws();
        if self.pos != self.bytes.len() {
            return Err(Self::err("输入尾部存在多余内容"));
        }

        match (schema_version, timebase_ppq, host_abi_version, entries) {
            (Some(schema), Some(ppq), Some(host_abi), Some(map)) => Ok(ExtensionLockManifest {
                schema_version: schema,
                timebase_ppq: ppq,
                host_abi_version: host_abi,
                entries: map,
            }),
            _ => Err(Self::err("锁表根对象缺少必填字段")),
        }
    }
}

pub fn decode_extension_lock_json(raw: &str) -> Result<ExtensionLockManifest, ExtensionLockError> {
    let mut cursor = JsonCursor::new(raw);
    let manifest = cursor.parse_manifest()?;
    validate_extension_lock(&manifest)?;
    Ok(manifest)
}

pub fn write_extension_lock_extra_field(
    extra_fields: &mut BTreeMap<String, String>,
    manifest: &ExtensionLockManifest,
) -> Result<(), ExtensionLockError> {
    let encoded = encode_extension_lock_json(manifest)?;
    extra_fields.insert(EXTRA_KEY_EXTENSION_LOCK.to_string(), encoded);
    Ok(())
}

pub fn read_extension_lock_extra_field(
    extra_fields: &BTreeMap<String, String>,
) -> Result<ExtensionLockManifest, ExtensionLockError> {
    let Some(raw) = extra_fields.get(EXTRA_KEY_EXTENSION_LOCK) else {
        return Err(ExtensionLockError::MissingExtraField {
            key: EXTRA_KEY_EXTENSION_LOCK,
        });
    };
    decode_extension_lock_json(raw)
}

#[cfg(test)]
mod tests;
