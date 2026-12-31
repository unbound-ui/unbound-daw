use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

pub const DOMAIN_EXTENSION_V1: &[u8] = b"UBDAW-EXT-SIGN-V1\0";
pub const DOMAIN_ARCHIVE_V1: &[u8] = b"UBDAW-ARC-SIGN-V1\0";
pub const DOMAIN_REVOCATION_V1: &[u8] = b"UBDAW-CRL-SIGN-V1\0";

pub const MAX_KEY_ID_LEN: usize = 64;
pub const MAX_TRUSTED_KEYS: usize = 256;
pub const MAX_REVOKED_KEYS: usize = 1024;
pub const MAX_REVOKED_DIGESTS: usize = 4096;
pub const SHA256_HEX_LEN: usize = 64;
pub const ED25519_SIG_HEX_LEN: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TrustDomain {
    ExtensionV1,
    ArchiveV1,
    RevocationV1,
}

impl TrustDomain {
    #[must_use]
    pub const fn as_bytes(self) -> &'static [u8] {
        match self {
            Self::ExtensionV1 => DOMAIN_EXTENSION_V1,
            Self::ArchiveV1 => DOMAIN_ARCHIVE_V1,
            Self::RevocationV1 => DOMAIN_REVOCATION_V1,
        }
    }

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::ExtensionV1 => "白盒扩展",
            Self::ArchiveV1 => "工程归档",
            Self::RevocationV1 => "吊销列表",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum KeyTrustTier {
    OfficialRoot,
    PublisherVerified,
    UserPinned,
}

impl KeyTrustTier {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::OfficialRoot => "官方根密钥",
            Self::PublisherVerified => "已认证发布者",
            Self::UserPinned => "用户本地信任",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicKeyEntry {
    pub key_id: String,
    pub publisher_name_zh: String,
    pub public_key: [u8; 32],
    pub tier: KeyTrustTier,
    pub not_before_unix_s: u64,
    pub not_after_unix_s: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedDomainEnvelope {
    pub domain: TrustDomain,
    pub key_id: String,
    pub issued_at_unix_s: u64,
    pub payload_sha256_hex: String,
    pub merkle_root_sha256_hex: String,
    pub signature_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedDomainReceipt {
    pub domain: TrustDomain,
    pub key_id: String,
    pub publisher_name_zh: String,
    pub tier: KeyTrustTier,
    pub payload_sha256_hex: String,
    pub merkle_root_sha256_hex: String,
    pub verified_at_unix_s: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevocationListPayload {
    pub crl_seq: u64,
    pub issued_at_unix_s: u64,
    pub revoked_key_ids: BTreeSet<String>,
    pub revoked_extension_digests: BTreeSet<String>,
}

impl RevocationListPayload {
    #[must_use]
    pub fn canonical_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(DOMAIN_REVOCATION_V1);
        out.extend_from_slice(&self.crl_seq.to_le_bytes());
        out.extend_from_slice(&self.issued_at_unix_s.to_le_bytes());
        let key_count = self.revoked_key_ids.len() as u64;
        out.extend_from_slice(&key_count.to_le_bytes());
        for key_id in &self.revoked_key_ids {
            push_len_prefixed(&mut out, key_id.as_bytes());
        }
        let digest_count = self.revoked_extension_digests.len() as u64;
        out.extend_from_slice(&digest_count.to_le_bytes());
        for digest in &self.revoked_extension_digests {
            push_len_prefixed(&mut out, digest.as_bytes());
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedRevocationList {
    pub payload: RevocationListPayload,
    pub envelope: SignedDomainEnvelope,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrustLedgerError {
    InvalidKeyId,
    InvalidValidityWindow,
    KeyCapacityExceeded,
    RevokedKeyCapacityExceeded,
    RevokedDigestCapacityExceeded,
    DuplicateKeyId,
    UnknownKeyId,
    KeyRevoked,
    KeyNotYetValid,
    KeyExpired,
    DigestRevoked,
    DomainMismatch,
    InvalidHexFormat,
    InvalidHexLength,
    PayloadHashMismatch,
    SignatureVerificationFailed,
    CrlSignerNotRoot,
    CrlRollbackRejected,
    CrlTimestampRollbackRejected,
    CrlSequenceZeroRejected,
}

impl TrustLedgerError {
    #[must_use]
    pub const fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidKeyId => "密钥标识格式无效或长度超出上限",
            Self::InvalidValidityWindow => "密钥有效期起止时间不合法",
            Self::KeyCapacityExceeded => "信任账本密钥数量已达上限",
            Self::RevokedKeyCapacityExceeded => "已吊销密钥集合超出容量上限",
            Self::RevokedDigestCapacityExceeded => "已吊销扩展摘要集合超出容量上限",
            Self::DuplicateKeyId => "密钥标识已在信任账本中存在",
            Self::UnknownKeyId => "未找到对应的受信任公钥",
            Self::KeyRevoked => "签名密钥已被吊销，拒绝加载",
            Self::KeyNotYetValid => "签名密钥尚未进入生效期",
            Self::KeyExpired => "签名密钥已超过有效期",
            Self::DigestRevoked => "目标内容摘要已被撤回或吊销",
            Self::DomainMismatch => "签名域标识与当前校验目标不匹配",
            Self::InvalidHexFormat => "十六进制字段包含非法字符",
            Self::InvalidHexLength => "十六进制字段长度不符合要求",
            Self::PayloadHashMismatch => "载荷摘要核验失败，内容可能已被篡改",
            Self::SignatureVerificationFailed => "数字签名验证未通过",
            Self::CrlSignerNotRoot => "吊销列表必须由官方根密钥签发",
            Self::CrlRollbackRejected => "检测到吊销列表版本回滚，已拒绝更新",
            Self::CrlTimestampRollbackRejected => "吊销列表签发时间早于当前已应用版本",
            Self::CrlSequenceZeroRejected => "吊销列表版本号必须大于零",
        }
    }
}

impl fmt::Display for TrustLedgerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for TrustLedgerError {}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrustedKeyLedger {
    keys: BTreeMap<String, PublicKeyEntry>,
    revoked_key_ids: BTreeSet<String>,
    revoked_extension_digests: BTreeSet<String>,
    latest_crl_seq: u64,
    latest_crl_issued_at_unix_s: u64,
}

impl TrustedKeyLedger {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_key(&mut self, entry: PublicKeyEntry) -> Result<(), TrustLedgerError> {
        validate_key_id(&entry.key_id)?;
        if entry.not_before_unix_s > entry.not_after_unix_s {
            return Err(TrustLedgerError::InvalidValidityWindow);
        }
        if self.keys.len() >= MAX_TRUSTED_KEYS {
            return Err(TrustLedgerError::KeyCapacityExceeded);
        }
        if self.keys.contains_key(&entry.key_id) {
            return Err(TrustLedgerError::DuplicateKeyId);
        }
        self.keys.insert(entry.key_id.clone(), entry);
        Ok(())
    }

    #[must_use]
    pub fn get_key(&self, key_id: &str) -> Option<&PublicKeyEntry> {
        self.keys.get(key_id)
    }

    #[must_use]
    pub fn is_key_revoked(&self, key_id: &str) -> bool {
        self.revoked_key_ids.contains(key_id)
    }

    #[must_use]
    pub fn is_digest_revoked(&self, digest_hex: &str) -> bool {
        self.revoked_extension_digests.contains(digest_hex)
    }

    #[must_use]
    pub fn latest_crl_seq(&self) -> u64 {
        self.latest_crl_seq
    }

    #[must_use]
    pub fn key_count(&self) -> usize {
        self.keys.len()
    }

    #[must_use]
    pub fn revoked_key_count(&self) -> usize {
        self.revoked_key_ids.len()
    }

    #[must_use]
    pub fn revoked_digest_count(&self) -> usize {
        self.revoked_extension_digests.len()
    }

    pub fn verify_digest_not_revoked(&self, digest_hex: &str) -> Result<(), TrustLedgerError> {
        validate_fixed_hex::<32>(digest_hex)?;
        if self.revoked_extension_digests.contains(digest_hex) {
            return Err(TrustLedgerError::DigestRevoked);
        }
        Ok(())
    }

    pub fn apply_signed_crl(
        &mut self,
        crl: &SignedRevocationList,
        now_unix_s: u64,
    ) -> Result<(), TrustLedgerError> {
        if crl.payload.crl_seq == 0 {
            return Err(TrustLedgerError::CrlSequenceZeroRejected);
        }
        if crl.payload.crl_seq <= self.latest_crl_seq {
            return Err(TrustLedgerError::CrlRollbackRejected);
        }
        if self.latest_crl_seq > 0
            && crl.payload.issued_at_unix_s < self.latest_crl_issued_at_unix_s
        {
            return Err(TrustLedgerError::CrlTimestampRollbackRejected);
        }

        let canonical = crl.payload.canonical_bytes();
        let receipt = verify_domain_envelope(
            self,
            TrustDomain::RevocationV1,
            &crl.envelope,
            &canonical,
            now_unix_s,
        )?;
        if receipt.tier != KeyTrustTier::OfficialRoot {
            return Err(TrustLedgerError::CrlSignerNotRoot);
        }

        for key_id in &crl.payload.revoked_key_ids {
            validate_key_id(key_id)?;
        }
        for digest in &crl.payload.revoked_extension_digests {
            validate_fixed_hex::<32>(digest)?;
        }

        let mut next_revoked_keys = self.revoked_key_ids.clone();
        for key_id in &crl.payload.revoked_key_ids {
            next_revoked_keys.insert(key_id.clone());
        }
        if next_revoked_keys.len() > MAX_REVOKED_KEYS {
            return Err(TrustLedgerError::RevokedKeyCapacityExceeded);
        }

        let mut next_revoked_digests = self.revoked_extension_digests.clone();
        for digest in &crl.payload.revoked_extension_digests {
            next_revoked_digests.insert(digest.clone());
        }
        if next_revoked_digests.len() > MAX_REVOKED_DIGESTS {
            return Err(TrustLedgerError::RevokedDigestCapacityExceeded);
        }

        self.revoked_key_ids = next_revoked_keys;
        self.revoked_extension_digests = next_revoked_digests;
        self.latest_crl_seq = crl.payload.crl_seq;
        self.latest_crl_issued_at_unix_s = crl.payload.issued_at_unix_s;
        Ok(())
    }
}

pub fn validate_key_id(key_id: &str) -> Result<(), TrustLedgerError> {
    if key_id.is_empty() || key_id.len() > MAX_KEY_ID_LEN {
        return Err(TrustLedgerError::InvalidKeyId);
    }
    if !key_id
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    {
        return Err(TrustLedgerError::InvalidKeyId);
    }
    Ok(())
}

fn push_len_prefixed(dst: &mut Vec<u8>, bytes: &[u8]) {
    dst.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
    dst.extend_from_slice(bytes);
}

#[must_use]
pub fn build_domain_signing_message(
    domain: TrustDomain,
    key_id: &str,
    issued_at_unix_s: u64,
    payload_sha256_hex: &str,
    merkle_root_sha256_hex: &str,
) -> Vec<u8> {
    let mut msg = Vec::new();
    msg.extend_from_slice(domain.as_bytes());
    push_len_prefixed(&mut msg, key_id.as_bytes());
    msg.extend_from_slice(&issued_at_unix_s.to_le_bytes());
    push_len_prefixed(&mut msg, payload_sha256_hex.as_bytes());
    push_len_prefixed(&mut msg, merkle_root_sha256_hex.as_bytes());
    msg
}

pub fn sign_domain_envelope(
    domain: TrustDomain,
    key_id: &str,
    seed: &[u8; 32],
    issued_at_unix_s: u64,
    payload: &[u8],
    merkle_root_sha256_hex: &str,
) -> Result<SignedDomainEnvelope, TrustLedgerError> {
    validate_key_id(key_id)?;
    validate_fixed_hex::<32>(merkle_root_sha256_hex)?;
    let payload_sha256_hex = sha256_hex(payload);
    let msg = build_domain_signing_message(
        domain,
        key_id,
        issued_at_unix_s,
        &payload_sha256_hex,
        merkle_root_sha256_hex,
    );
    let sig = ed25519_sign(seed, &msg);
    Ok(SignedDomainEnvelope {
        domain,
        key_id: key_id.to_string(),
        issued_at_unix_s,
        payload_sha256_hex,
        merkle_root_sha256_hex: merkle_root_sha256_hex.to_string(),
        signature_hex: hex_encode(&sig),
    })
}

pub fn sign_revocation_list(
    key_id: &str,
    seed: &[u8; 32],
    payload: RevocationListPayload,
) -> Result<SignedRevocationList, TrustLedgerError> {
    let canonical = payload.canonical_bytes();
    let merkle_root = sha256_hex(&canonical);
    let envelope = sign_domain_envelope(
        TrustDomain::RevocationV1,
        key_id,
        seed,
        payload.issued_at_unix_s,
        &canonical,
        &merkle_root,
    )?;
    Ok(SignedRevocationList { payload, envelope })
}

pub fn verify_domain_envelope(
    ledger: &TrustedKeyLedger,
    expected_domain: TrustDomain,
    envelope: &SignedDomainEnvelope,
    payload: &[u8],
    now_unix_s: u64,
) -> Result<VerifiedDomainReceipt, TrustLedgerError> {
    if envelope.domain != expected_domain {
        return Err(TrustLedgerError::DomainMismatch);
    }
    validate_key_id(&envelope.key_id)?;
    validate_fixed_hex::<32>(&envelope.payload_sha256_hex)?;
    validate_fixed_hex::<32>(&envelope.merkle_root_sha256_hex)?;
    let sig_bytes = validate_fixed_hex::<64>(&envelope.signature_hex)?;

    let actual_payload_hash = sha256_hex(payload);
    if !constant_time_eq_bytes(
        actual_payload_hash.as_bytes(),
        envelope.payload_sha256_hex.as_bytes(),
    ) {
        return Err(TrustLedgerError::PayloadHashMismatch);
    }

    if ledger.is_key_revoked(&envelope.key_id) {
        return Err(TrustLedgerError::KeyRevoked);
    }

    if expected_domain != TrustDomain::RevocationV1
        && ledger.is_digest_revoked(&envelope.payload_sha256_hex)
    {
        return Err(TrustLedgerError::DigestRevoked);
    }

    let entry = ledger
        .get_key(&envelope.key_id)
        .ok_or(TrustLedgerError::UnknownKeyId)?;

    if now_unix_s < entry.not_before_unix_s {
        return Err(TrustLedgerError::KeyNotYetValid);
    }
    if now_unix_s > entry.not_after_unix_s {
        return Err(TrustLedgerError::KeyExpired);
    }

    let msg = build_domain_signing_message(
        envelope.domain,
        &envelope.key_id,
        envelope.issued_at_unix_s,
        &envelope.payload_sha256_hex,
        &envelope.merkle_root_sha256_hex,
    );
    if !ed25519_verify(&entry.public_key, &msg, &sig_bytes) {
        return Err(TrustLedgerError::SignatureVerificationFailed);
    }

    Ok(VerifiedDomainReceipt {
        domain: envelope.domain,
        key_id: envelope.key_id.clone(),
        publisher_name_zh: entry.publisher_name_zh.clone(),
        tier: entry.tier,
        payload_sha256_hex: envelope.payload_sha256_hex.clone(),
        merkle_root_sha256_hex: envelope.merkle_root_sha256_hex.clone(),
        verified_at_unix_s: now_unix_s,
    })
}

fn constant_time_eq_bytes(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0_u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

#[must_use]
pub fn hex_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(TABLE[(b >> 4) as usize] as char);
        out.push(TABLE[(b & 0x0f) as usize] as char);
    }
    out
}

fn decode_hex_nibble(b: u8) -> Result<u8, TrustLedgerError> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        b'A'..=b'F' => Ok(b - b'A' + 10),
        _ => Err(TrustLedgerError::InvalidHexFormat),
    }
}

pub fn validate_fixed_hex<const N: usize>(hex: &str) -> Result<[u8; N], TrustLedgerError> {
    if hex.len() != N * 2 {
        return Err(TrustLedgerError::InvalidHexLength);
    }
    let raw = hex.as_bytes();
    let mut out = [0_u8; N];
    let mut i = 0_usize;
    while i < N {
        let hi = decode_hex_nibble(raw[i * 2])?;
        let lo = decode_hex_nibble(raw[i * 2 + 1])?;
        out[i] = (hi << 4) | lo;
        i += 1;
    }
    Ok(out)
}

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

fn compress_sha256_block(state: &mut [u32; 8], block: &[u8; 64]) {
    let mut w = [0_u32; 64];
    for (idx, word) in w.iter_mut().take(16).enumerate() {
        let base = idx * 4;
        *word = u32::from_be_bytes([
            block[base],
            block[base + 1],
            block[base + 2],
            block[base + 3],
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

    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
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
}

#[must_use]
pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut state = SHA256_INIT;
    let mut offset = 0_usize;
    while offset + 64 <= data.len() {
        let mut block = [0_u8; 64];
        block.copy_from_slice(&data[offset..offset + 64]);
        compress_sha256_block(&mut state, &block);
        offset += 64;
    }

    let rem = data.len() - offset;
    let mut pad = [0_u8; 128];
    pad[..rem].copy_from_slice(&data[offset..]);
    pad[rem] = 0x80;
    let total_pad_len = if rem < 56 { 64 } else { 128 };
    let bit_len = (data.len() as u64).wrapping_mul(8);
    pad[total_pad_len - 8..total_pad_len].copy_from_slice(&bit_len.to_be_bytes());

    let mut p_off = 0_usize;
    while p_off < total_pad_len {
        let mut block = [0_u8; 64];
        block.copy_from_slice(&pad[p_off..p_off + 64]);
        compress_sha256_block(&mut state, &block);
        p_off += 64;
    }

    let mut out = [0_u8; 32];
    for (idx, word) in state.iter().enumerate() {
        out[idx * 4..idx * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

#[must_use]
pub fn sha256_hex(data: &[u8]) -> String {
    hex_encode(&sha256(data))
}

#[must_use]
pub fn compute_merkle_root_sha256(leaf_hashes: &[(String, String)]) -> String {
    if leaf_hashes.is_empty() {
        return sha256_hex(b"UBDAW-EMPTY-MERKLE");
    }
    let mut sorted: Vec<(&str, &str)> = leaf_hashes
        .iter()
        .map(|(p, d)| (p.as_str(), d.as_str()))
        .collect();
    sorted.sort_unstable();

    let mut level: Vec<String> = sorted
        .iter()
        .map(|(path, digest)| {
            let mut leaf = Vec::with_capacity(path.len() + digest.len() + 2);
            leaf.push(0x00);
            leaf.extend_from_slice(path.as_bytes());
            leaf.push(0x00);
            leaf.extend_from_slice(digest.as_bytes());
            sha256_hex(&leaf)
        })
        .collect();

    while level.len() > 1 {
        let mut next = Vec::with_capacity(level.len().div_ceil(2));
        let mut idx = 0_usize;
        while idx < level.len() {
            let left = &level[idx];
            let right = if idx + 1 < level.len() {
                &level[idx + 1]
            } else {
                left
            };
            let mut node = Vec::with_capacity(left.len() + right.len() + 1);
            node.push(0x01);
            node.extend_from_slice(left.as_bytes());
            node.extend_from_slice(right.as_bytes());
            next.push(sha256_hex(&node));
            idx += 2;
        }
        level = next;
    }

    level.into_iter().next().unwrap_or_default()
}

const SHA512_K: [u64; 80] = [
    0x428a_2f98_d728_ae22,
    0x7137_4491_23ef_65cd,
    0xb5c0_fbcf_ec4d_3b2f,
    0xe9b5_dba5_8189_dbbc,
    0x3956_c25b_f348_b538,
    0x59f1_11f1_b605_d019,
    0x923f_82a4_af19_4f9b,
    0xab1c_5ed5_da6d_8118,
    0xd807_aa98_a303_0242,
    0x1283_5b01_4570_6fbe,
    0x2431_85be_4ee4_b28c,
    0x550c_7dc3_d5ff_b4e2,
    0x72be_5d74_f27b_896f,
    0x80de_b1fe_3b16_96b1,
    0x9bdc_06a7_25c7_1235,
    0xc19b_f174_cf69_2694,
    0xe49b_69c1_9ef1_4ad2,
    0xefbe_4786_384f_25e3,
    0x0fc1_9dc6_8b8c_d5b5,
    0x240c_a1cc_77ac_9c65,
    0x2de9_2c6f_592b_0275,
    0x4a74_84aa_6ea6_e483,
    0x5cb0_a9dc_bd41_fbd4,
    0x76f9_88da_8311_53b5,
    0x983e_5152_ee66_dfab,
    0xa831_c66d_2db4_3210,
    0xb003_27c8_98fb_213f,
    0xbf59_7fc7_beef_0ee4,
    0xc6e0_0bf3_3da8_8fc2,
    0xd5a7_9147_930a_a725,
    0x06ca_6351_e003_826f,
    0x1429_2967_0a0e_6e70,
    0x27b7_0a85_46d2_2ffc,
    0x2e1b_2138_5c26_c926,
    0x4d2c_6dfc_5ac4_2aed,
    0x5338_0d13_9d95_b3df,
    0x650a_7354_8baf_63de,
    0x766a_0abb_3c77_b2a8,
    0x81c2_c92e_47ed_aee6,
    0x9272_2c85_1482_353b,
    0xa2bf_e8a1_4cf1_0364,
    0xa81a_664b_bc42_3001,
    0xc24b_8b70_d0f8_9791,
    0xc76c_51a3_0654_be30,
    0xd192_e819_d6ef_5218,
    0xd699_0624_5565_a910,
    0xf40e_3585_5771_202a,
    0x106a_a070_32bb_d1b8,
    0x19a4_c116_b8d2_d0c8,
    0x1e37_6c08_5141_ab53,
    0x2748_774c_df8e_eb99,
    0x34b0_bcb5_e19b_48a8,
    0x391c_0cb3_c5c9_5a63,
    0x4ed8_aa4a_e341_8acb,
    0x5b9c_ca4f_7763_e373,
    0x682e_6ff3_d6b2_b8a3,
    0x748f_82ee_5def_b2fc,
    0x78a5_636f_4317_2f60,
    0x84c8_7814_a1f0_ab72,
    0x8cc7_0208_1a64_39ec,
    0x90be_fffa_2363_1e28,
    0xa450_6ceb_de82_bde9,
    0xbef9_a3f7_b2c6_7915,
    0xc671_78f2_e372_532b,
    0xca27_3ece_ea26_619c,
    0xd186_b8c7_21c0_c207,
    0xeada_7dd6_cde0_eb1e,
    0xf57d_4f7f_ee6e_d178,
    0x06f0_67aa_7217_6fba,
    0x0a63_7dc5_a2c8_98a6,
    0x113f_9804_bef9_0dae,
    0x1b71_0b35_131c_471b,
    0x28db_77f5_2304_7d84,
    0x32ca_ab7b_40c7_2493,
    0x3c9e_be0a_15c9_bebc,
    0x431d_67c4_9c10_0d4c,
    0x4cc5_d4be_cb3e_42b6,
    0x597f_299c_fc65_7e2a,
    0x5fcb_6fab_3ad6_faec,
    0x6c44_198c_4a47_5817,
];

const SHA512_INIT: [u64; 8] = [
    0x6a09_e667_f3bc_c908,
    0xbb67_ae85_84ca_a73b,
    0x3c6e_f372_fe94_f82b,
    0xa54f_f53a_5f1d_36f1,
    0x510e_527f_ade6_82d1,
    0x9b05_688c_2b3e_6c1f,
    0x1f83_d9ab_fb41_bd6b,
    0x5be0_cd19_137e_2179,
];

#[must_use]
pub fn sha512(chunks: &[&[u8]]) -> [u8; 64] {
    let mut state = SHA512_INIT;
    let mut buf = [0_u8; 128];
    let mut buf_len = 0_usize;
    let mut total_bytes: u128 = 0;

    for chunk in chunks {
        total_bytes = total_bytes.wrapping_add(chunk.len() as u128);
        let mut offset = 0_usize;
        if buf_len > 0 {
            let need = 128 - buf_len;
            let take = need.min(chunk.len());
            buf[buf_len..buf_len + take].copy_from_slice(&chunk[..take]);
            buf_len += take;
            offset += take;
            if buf_len == 128 {
                compress_sha512_block(&mut state, &buf);
                buf_len = 0;
            }
        }
        while offset + 128 <= chunk.len() {
            let mut block = [0_u8; 128];
            block.copy_from_slice(&chunk[offset..offset + 128]);
            compress_sha512_block(&mut state, &block);
            offset += 128;
        }
        if offset < chunk.len() {
            let rem = chunk.len() - offset;
            buf[..rem].copy_from_slice(&chunk[offset..]);
            buf_len = rem;
        }
    }

    let bit_len = total_bytes.wrapping_mul(8);
    let mut pad = [0_u8; 256];
    pad[..buf_len].copy_from_slice(&buf[..buf_len]);
    pad[buf_len] = 0x80;
    let total_pad_len = if buf_len < 112 { 128 } else { 256 };
    pad[total_pad_len - 16..total_pad_len].copy_from_slice(&bit_len.to_be_bytes());

    let mut p_off = 0_usize;
    while p_off < total_pad_len {
        let mut block = [0_u8; 128];
        block.copy_from_slice(&pad[p_off..p_off + 128]);
        compress_sha512_block(&mut state, &block);
        p_off += 128;
    }

    let mut out = [0_u8; 64];
    for (idx, word) in state.iter().enumerate() {
        out[idx * 8..idx * 8 + 8].copy_from_slice(&word.to_be_bytes());
    }
    out
}

fn compress_sha512_block(state: &mut [u64; 8], block: &[u8; 128]) {
    let mut w = [0_u64; 80];
    for (idx, word) in w.iter_mut().take(16).enumerate() {
        let base = idx * 8;
        *word = u64::from_be_bytes([
            block[base],
            block[base + 1],
            block[base + 2],
            block[base + 3],
            block[base + 4],
            block[base + 5],
            block[base + 6],
            block[base + 7],
        ]);
    }
    for i in 16..80 {
        let s0 = w[i - 15].rotate_right(1) ^ w[i - 15].rotate_right(8) ^ (w[i - 15] >> 7);
        let s1 = w[i - 2].rotate_right(19) ^ w[i - 2].rotate_right(61) ^ (w[i - 2] >> 6);
        w[i] = w[i - 16]
            .wrapping_add(s0)
            .wrapping_add(w[i - 7])
            .wrapping_add(s1);
    }

    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
    for i in 0..80 {
        let s1 = e.rotate_right(14) ^ e.rotate_right(18) ^ e.rotate_right(41);
        let ch = (e & f) ^ ((!e) & g);
        let temp1 = h
            .wrapping_add(s1)
            .wrapping_add(ch)
            .wrapping_add(SHA512_K[i])
            .wrapping_add(w[i]);
        let s0 = a.rotate_right(28) ^ a.rotate_right(34) ^ a.rotate_right(39);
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
}

type Fe = [i64; 16];

const FE_ZERO: Fe = [0; 16];
const FE_ONE: Fe = [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];

const FE_D: Fe = [
    0x78a3, 0x1359, 0x4dca, 0x75eb, 0xd8ab, 0x4141, 0x0a4d, 0x0070, 0xe898, 0x7779, 0x4079, 0x8cc7,
    0xfe73, 0x2b6f, 0x6cee, 0x5203,
];

const FE_D2: Fe = [
    0xf159, 0x26b2, 0x9b94, 0xebd6, 0xb156, 0x8283, 0x149a, 0x00e0, 0xd130, 0xeef3, 0x80f2, 0x198e,
    0xfce7, 0x56df, 0xd9dc, 0x2406,
];

const FE_SQRT_M1: Fe = [
    0xa0b0, 0x4a0e, 0x1b27, 0xc4ee, 0xe478, 0xad2f, 0x1806, 0x2f43, 0xd7a7, 0x3dfb, 0x0099, 0x2b4d,
    0xdf0b, 0x4fc1, 0x2480, 0x2b83,
];

const BASE_X: Fe = [
    0xd51a, 0x8f25, 0x2d60, 0xc956, 0xa7b2, 0x9525, 0xc760, 0x692c, 0xdc5c, 0xfdd6, 0xe231, 0xc0a4,
    0x53fe, 0xcd6e, 0x36d3, 0x2169,
];

const BASE_Y: Fe = [
    0x6658, 0x6666, 0x6666, 0x6666, 0x6666, 0x6666, 0x6666, 0x6666, 0x6666, 0x6666, 0x6666, 0x6666,
    0x6666, 0x6666, 0x6666, 0x6666,
];

const ORDER_L: [u8; 32] = [
    0xed, 0xd3, 0xf5, 0x5c, 0x1a, 0x63, 0x12, 0x58, 0xd6, 0x9c, 0xf7, 0xa2, 0xde, 0xf9, 0xde, 0x14,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10,
];

const FIELD_P_BYTES: [u8; 32] = [
    0xed, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x7f,
];

fn fe_add(a: &Fe, b: &Fe) -> Fe {
    let mut o = [0_i64; 16];
    for i in 0..16 {
        o[i] = a[i] + b[i];
    }
    o
}

fn fe_sub(a: &Fe, b: &Fe) -> Fe {
    let mut o = [0_i64; 16];
    for i in 0..16 {
        o[i] = a[i] - b[i];
    }
    o
}

fn fe_carry(o: &mut Fe) {
    for i in 0..16 {
        let c = o[i] >> 16;
        o[i] -= c << 16;
        if i < 15 {
            o[i + 1] += c;
        } else {
            o[0] += c * 38;
        }
    }
}

fn fe_mul(a: &Fe, b: &Fe) -> Fe {
    let mut t = [0_i128; 31];
    for i in 0..16 {
        for j in 0..16 {
            t[i + j] += i128::from(a[i]) * i128::from(b[j]);
        }
    }
    for i in 0..15 {
        t[i] += 38 * t[i + 16];
    }
    let mut o = [0_i128; 16];
    o.copy_from_slice(&t[..16]);
    for _ in 0..2 {
        for i in 0..16 {
            let c = o[i] >> 16;
            o[i] -= c << 16;
            if i < 15 {
                o[i + 1] += c;
            } else {
                o[0] += c * 38;
            }
        }
    }
    let mut out = [0_i64; 16];
    for i in 0..16 {
        out[i] = o[i] as i64;
    }
    out
}

fn fe_sq(a: &Fe) -> Fe {
    fe_mul(a, a)
}

fn fe_from_bytes(s: &[u8; 32]) -> Fe {
    let mut o = [0_i64; 16];
    for i in 0..16 {
        o[i] = i64::from(s[2 * i]) + (i64::from(s[2 * i + 1]) << 8);
    }
    o[15] &= 0x7fff;
    o
}

fn fe_to_bytes(n: &Fe) -> [u8; 32] {
    let mut t = *n;
    fe_carry(&mut t);
    fe_carry(&mut t);
    fe_carry(&mut t);

    let mut m = [0_i64; 16];
    for _ in 0..2 {
        m[0] = t[0] - 0xffed;
        for i in 1..15 {
            m[i] = t[i] - 0xffff - ((m[i - 1] >> 16) & 1);
            m[i - 1] &= 0xffff;
        }
        m[15] = t[15] - 0x7fff - ((m[14] >> 16) & 1);
        let borrow = (m[15] >> 16) & 1;
        m[14] &= 0xffff;
        let swap = 1 - borrow;
        for i in 0..16 {
            let diff = (t[i] ^ m[i]) & (-swap);
            t[i] ^= diff;
        }
    }

    let mut out = [0_u8; 32];
    for i in 0..16 {
        out[2 * i] = (t[i] & 0xff) as u8;
        out[2 * i + 1] = ((t[i] >> 8) & 0xff) as u8;
    }
    out
}

fn fe_invert(z: &Fe) -> Fe {
    let mut c = *z;
    for a in (0..=253).rev() {
        c = fe_sq(&c);
        if a != 2 && a != 4 {
            c = fe_mul(&c, z);
        }
    }
    c
}

fn fe_pow22523(z: &Fe) -> Fe {
    let mut c = *z;
    for a in (0..=250).rev() {
        c = fe_sq(&c);
        if a != 1 {
            c = fe_mul(&c, z);
        }
    }
    c
}

fn fe_is_nonzero(a: &Fe) -> bool {
    let bytes = fe_to_bytes(a);
    let mut acc = 0_u8;
    for b in bytes {
        acc |= b;
    }
    acc != 0
}

fn fe_is_negative(a: &Fe) -> bool {
    (fe_to_bytes(a)[0] & 1) == 1
}

#[derive(Clone, Copy)]
struct ExtendedPoint {
    x: Fe,
    y: Fe,
    z: Fe,
    t: Fe,
}

impl ExtendedPoint {
    fn identity() -> Self {
        Self {
            x: FE_ZERO,
            y: FE_ONE,
            z: FE_ONE,
            t: FE_ZERO,
        }
    }

    fn basepoint() -> Self {
        Self {
            x: BASE_X,
            y: BASE_Y,
            z: FE_ONE,
            t: fe_mul(&BASE_X, &BASE_Y),
        }
    }

    fn add(&self, q: &Self) -> Self {
        let a = fe_mul(&fe_sub(&self.y, &self.x), &fe_sub(&q.y, &q.x));
        let b = fe_mul(&fe_add(&self.y, &self.x), &fe_add(&q.y, &q.x));
        let c = fe_mul(&fe_mul(&self.t, &q.t), &FE_D2);
        let d = fe_mul(&self.z, &q.z);
        let d2 = fe_add(&d, &d);
        let e = fe_sub(&b, &a);
        let f = fe_sub(&d2, &c);
        let g = fe_add(&d2, &c);
        let h = fe_add(&b, &a);
        Self {
            x: fe_mul(&e, &f),
            y: fe_mul(&g, &h),
            z: fe_mul(&f, &g),
            t: fe_mul(&e, &h),
        }
    }

    fn scalar_mul(&self, scalar: &[u8; 32]) -> Self {
        let mut acc = Self::identity();
        let mut base = *self;
        for byte in scalar {
            for bit in 0..8 {
                if ((byte >> bit) & 1) == 1 {
                    acc = acc.add(&base);
                }
                base = base.add(&base);
            }
        }
        acc
    }

    fn compress(&self) -> [u8; 32] {
        let zi = fe_invert(&self.z);
        let tx = fe_mul(&self.x, &zi);
        let ty = fe_mul(&self.y, &zi);
        let mut out = fe_to_bytes(&ty);
        if fe_is_negative(&tx) {
            out[31] ^= 0x80;
        }
        out
    }

    fn decompress(bytes: &[u8; 32]) -> Option<Self> {
        let sign = (bytes[31] >> 7) == 1;
        let mut y_canonical = *bytes;
        y_canonical[31] &= 0x7f;
        if !bytes_lt_le(&y_canonical, &FIELD_P_BYTES) {
            return None;
        }
        let y = fe_from_bytes(bytes);
        let y2 = fe_sq(&y);
        let u = fe_sub(&y2, &FE_ONE);
        let v = fe_add(&fe_mul(&y2, &FE_D), &FE_ONE);
        let v2 = fe_sq(&v);
        let v3 = fe_mul(&v2, &v);
        let uv3 = fe_mul(&u, &v3);
        let v7 = fe_mul(&fe_sq(&v3), &v);
        let uv7 = fe_mul(&u, &v7);
        let mut x = fe_mul(&uv3, &fe_pow22523(&uv7));

        let check = fe_mul(&v, &fe_sq(&x));
        if fe_is_nonzero(&fe_sub(&check, &u)) {
            let neg_u = fe_sub(&FE_ZERO, &u);
            if fe_is_nonzero(&fe_sub(&check, &neg_u)) {
                return None;
            }
            x = fe_mul(&x, &FE_SQRT_M1);
        }

        if !fe_is_nonzero(&x) && sign {
            return None;
        }
        if fe_is_negative(&x) != sign {
            x = fe_sub(&FE_ZERO, &x);
        }

        Some(Self {
            x,
            y,
            z: FE_ONE,
            t: fe_mul(&x, &y),
        })
    }
}

fn bytes_lt_le(a: &[u8; 32], b: &[u8; 32]) -> bool {
    for i in (0..32).rev() {
        if a[i] != b[i] {
            return a[i] < b[i];
        }
    }
    false
}

fn reduce_mod_l(input: &[u8; 64]) -> [u8; 32] {
    let mut x = [0_i64; 64];
    for i in 0..64 {
        x[i] = i64::from(input[i]);
    }
    for i in (32..64).rev() {
        let mut carry = 0_i64;
        for j in (i - 32)..(i - 12) {
            x[j] += carry - 16 * x[i] * i64::from(ORDER_L[j - (i - 32)]);
            carry = (x[j] + 128) >> 8;
            x[j] -= carry << 8;
        }
        x[i - 12] += carry;
        x[i] = 0;
    }

    let mut carry = 0_i64;
    for j in 0..32 {
        x[j] += carry - (x[31] >> 4) * i64::from(ORDER_L[j]);
        carry = x[j] >> 8;
        x[j] &= 255;
    }
    for j in 0..32 {
        x[j] -= carry * i64::from(ORDER_L[j]);
    }

    let mut out = [0_u8; 32];
    for i in 0..32 {
        if i + 1 < 32 {
            x[i + 1] += x[i] >> 8;
        }
        out[i] = (x[i] & 255) as u8;
    }
    out
}

fn clamp_scalar(mut bytes: [u8; 32]) -> [u8; 32] {
    bytes[0] &= 248;
    bytes[31] &= 127;
    bytes[31] |= 64;
    bytes
}

#[must_use]
pub fn ed25519_public_key_from_seed(seed: &[u8; 32]) -> [u8; 32] {
    let h = sha512(&[seed]);
    let mut a_bytes = [0_u8; 32];
    a_bytes.copy_from_slice(&h[..32]);
    let a = clamp_scalar(a_bytes);
    ExtendedPoint::basepoint().scalar_mul(&a).compress()
}

#[must_use]
pub fn ed25519_sign(seed: &[u8; 32], message: &[u8]) -> [u8; 64] {
    let h = sha512(&[seed]);
    let mut a_bytes = [0_u8; 32];
    a_bytes.copy_from_slice(&h[..32]);
    let a = clamp_scalar(a_bytes);
    let prefix = &h[32..64];
    let public_key = ExtendedPoint::basepoint().scalar_mul(&a).compress();

    let r_hash = sha512(&[prefix, message]);
    let r = reduce_mod_l(&r_hash);
    let r_point = ExtendedPoint::basepoint().scalar_mul(&r).compress();

    let k_hash = sha512(&[&r_point, &public_key, message]);
    let k = reduce_mod_l(&k_hash);

    let mut prod = [0_u64; 64];
    for i in 0..32 {
        prod[i] = u64::from(r[i]);
    }
    for i in 0..32 {
        for j in 0..32 {
            prod[i + j] += u64::from(k[i]) * u64::from(a[j]);
        }
    }
    let mut s_wide = [0_u8; 64];
    let mut carry = 0_u64;
    for i in 0..64 {
        let sum = prod[i] + carry;
        s_wide[i] = (sum & 0xff) as u8;
        carry = sum >> 8;
    }
    let s = reduce_mod_l(&s_wide);

    let mut sig = [0_u8; 64];
    sig[..32].copy_from_slice(&r_point);
    sig[32..64].copy_from_slice(&s);
    sig
}

#[must_use]
pub fn ed25519_verify(public_key: &[u8; 32], message: &[u8], signature: &[u8; 64]) -> bool {
    let Some(a_point) = ExtendedPoint::decompress(public_key) else {
        return false;
    };
    let mut r_bytes = [0_u8; 32];
    r_bytes.copy_from_slice(&signature[..32]);
    let Some(r_point) = ExtendedPoint::decompress(&r_bytes) else {
        return false;
    };
    let mut s_bytes = [0_u8; 32];
    s_bytes.copy_from_slice(&signature[32..64]);
    if !bytes_lt_le(&s_bytes, &ORDER_L) {
        return false;
    }

    let k_hash = sha512(&[&r_bytes, public_key, message]);
    let k = reduce_mod_l(&k_hash);

    let lhs = ExtendedPoint::basepoint().scalar_mul(&s_bytes).compress();
    let rhs = r_point.add(&a_point.scalar_mul(&k)).compress();

    let mut diff = 0_u8;
    for i in 0..32 {
        diff |= lhs[i] ^ rhs[i];
    }
    diff == 0
}
