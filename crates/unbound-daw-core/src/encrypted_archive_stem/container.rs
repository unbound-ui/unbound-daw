use std::collections::BTreeMap;

use crate::encrypted_archive_stem::crypto_primitives::{
    chacha20_poly1305_decrypt, chacha20_poly1305_encrypt, constant_time_eq, derive_chunk_nonce,
    hkdf_sha256, merkle_root_from_leaves, pbkdf2_hmac_sha256, sha256,
};

pub const ARCHIVE_MAGIC: [u8; 8] = *b"UDAWENC1";
pub const ARCHIVE_FORMAT_VERSION: u16 = 1;
pub const MIN_PASSPHRASE_LEN: usize = 8;
pub const MIN_KDF_ITERATIONS: u32 = 1_000;
pub const MAX_KDF_ITERATIONS: u32 = 2_000_000;
pub const HEADER_ENCODED_LEN: usize = 82;
const CEK_HKDF_INFO: &[u8] = b"UDAWENC1-CEK-V1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KdfProfile {
    Pbkdf2HmacSha256Standard { iterations: u32 },
    Pbkdf2HmacSha256HighSecurity { iterations: u32 },
}

impl KdfProfile {
    pub fn iterations(&self) -> u32 {
        match *self {
            Self::Pbkdf2HmacSha256Standard { iterations } => iterations,
            Self::Pbkdf2HmacSha256HighSecurity { iterations } => iterations,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveEntry {
    pub logical_path: String,
    pub payload: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncryptedContainerHeader {
    pub magic: [u8; 8],
    pub format_version: u16,
    pub kdf_iterations: u32,
    pub salt: [u8; 16],
    pub base_nonce: [u8; 12],
    pub chunk_size_bytes: u32,
    pub entry_count: u32,
    pub plaintext_merkle_root: [u8; 32],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArchiveCryptoError {
    InvalidMagic,
    UnsupportedFormatVersion(u16),
    AuthenticationTagMismatch,
    TruncatedContainer,
    InvalidPathTraversal(String),
    DuplicateLogicalPath(String),
    MerkleRootMismatch,
    WeakPassphrase { min_len: usize, actual_len: usize },
    InvalidKdfIterations(u32),
}

pub fn validate_logical_path(path: &str) -> Result<(), ArchiveCryptoError> {
    if path.is_empty()
        || path.contains('\0')
        || path.starts_with('/')
        || path.starts_with('\\')
        || has_drive_prefix(path)
    {
        return Err(ArchiveCryptoError::InvalidPathTraversal(path.to_string()));
    }
    for segment in path.split(['/', '\\']) {
        if segment.is_empty() || segment == "." || segment == ".." {
            return Err(ArchiveCryptoError::InvalidPathTraversal(path.to_string()));
        }
    }
    Ok(())
}

fn has_drive_prefix(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

fn encode_header(header: &EncryptedContainerHeader) -> [u8; HEADER_ENCODED_LEN] {
    let mut out = [0u8; HEADER_ENCODED_LEN];
    out[0..8].copy_from_slice(&header.magic);
    out[8..10].copy_from_slice(&header.format_version.to_be_bytes());
    out[10..14].copy_from_slice(&header.kdf_iterations.to_be_bytes());
    out[14..30].copy_from_slice(&header.salt);
    out[30..42].copy_from_slice(&header.base_nonce);
    out[42..46].copy_from_slice(&header.chunk_size_bytes.to_be_bytes());
    out[46..50].copy_from_slice(&header.entry_count.to_be_bytes());
    out[50..82].copy_from_slice(&header.plaintext_merkle_root);
    out
}

pub fn inspect_header_without_key(
    blob: &[u8],
) -> Result<EncryptedContainerHeader, ArchiveCryptoError> {
    if blob.len() < HEADER_ENCODED_LEN {
        return Err(ArchiveCryptoError::TruncatedContainer);
    }
    let mut magic = [0u8; 8];
    magic.copy_from_slice(&blob[0..8]);
    if magic != ARCHIVE_MAGIC {
        return Err(ArchiveCryptoError::InvalidMagic);
    }
    let format_version = u16::from_be_bytes([blob[8], blob[9]]);
    if format_version != ARCHIVE_FORMAT_VERSION {
        return Err(ArchiveCryptoError::UnsupportedFormatVersion(format_version));
    }
    let kdf_iterations = u32::from_be_bytes([blob[10], blob[11], blob[12], blob[13]]);
    if !(MIN_KDF_ITERATIONS..=MAX_KDF_ITERATIONS).contains(&kdf_iterations) {
        return Err(ArchiveCryptoError::InvalidKdfIterations(kdf_iterations));
    }
    let mut salt = [0u8; 16];
    salt.copy_from_slice(&blob[14..30]);
    let mut base_nonce = [0u8; 12];
    base_nonce.copy_from_slice(&blob[30..42]);
    let chunk_size_bytes = u32::from_be_bytes([blob[42], blob[43], blob[44], blob[45]]);
    let entry_count = u32::from_be_bytes([blob[46], blob[47], blob[48], blob[49]]);
    let mut plaintext_merkle_root = [0u8; 32];
    plaintext_merkle_root.copy_from_slice(&blob[50..82]);

    Ok(EncryptedContainerHeader {
        magic,
        format_version,
        kdf_iterations,
        salt,
        base_nonce,
        chunk_size_bytes,
        entry_count,
        plaintext_merkle_root,
    })
}

fn derive_cek(
    passphrase: &[u8],
    salt: &[u8; 16],
    kdf_iterations: u32,
) -> Result<[u8; 32], ArchiveCryptoError> {
    let master = pbkdf2_hmac_sha256(passphrase, salt, kdf_iterations, 32);
    let cek_vec = hkdf_sha256(salt, &master, CEK_HKDF_INFO, 32)?;
    let mut cek = [0u8; 32];
    if cek_vec.len() != 32 {
        return Err(ArchiveCryptoError::AuthenticationTagMismatch);
    }
    cek.copy_from_slice(&cek_vec);
    Ok(cek)
}

fn serialize_sorted_entries(
    entries: &[ArchiveEntry],
) -> Result<(Vec<u8>, [u8; 32]), ArchiveCryptoError> {
    let mut sorted: BTreeMap<&str, &[u8]> = BTreeMap::new();
    for entry in entries {
        validate_logical_path(&entry.logical_path)?;
        if sorted
            .insert(entry.logical_path.as_str(), entry.payload.as_slice())
            .is_some()
        {
            return Err(ArchiveCryptoError::DuplicateLogicalPath(
                entry.logical_path.clone(),
            ));
        }
    }

    let mut plaintext = Vec::new();
    let mut leaves = Vec::with_capacity(sorted.len());
    for (path, payload) in &sorted {
        let path_bytes = path.as_bytes();
        let path_len = path_bytes.len() as u32;
        let payload_len = payload.len() as u64;
        plaintext.extend_from_slice(&path_len.to_be_bytes());
        plaintext.extend_from_slice(path_bytes);
        plaintext.extend_from_slice(&payload_len.to_be_bytes());
        plaintext.extend_from_slice(payload);

        let payload_hash = sha256(payload);
        let mut leaf_input = Vec::with_capacity(4 + path_bytes.len() + 32);
        leaf_input.extend_from_slice(&path_len.to_be_bytes());
        leaf_input.extend_from_slice(path_bytes);
        leaf_input.extend_from_slice(&payload_hash);
        leaves.push(sha256(&leaf_input));
    }

    let merkle_root = merkle_root_from_leaves(&leaves);
    Ok((plaintext, merkle_root))
}

fn parse_entries_and_merkle(
    plaintext: &[u8],
    expected_entry_count: u32,
) -> Result<(Vec<ArchiveEntry>, [u8; 32]), ArchiveCryptoError> {
    let mut cursor = 0usize;
    let mut entries = Vec::with_capacity(expected_entry_count as usize);
    let mut seen: BTreeMap<String, ()> = BTreeMap::new();
    let mut leaves = Vec::with_capacity(expected_entry_count as usize);

    for _ in 0..expected_entry_count {
        if cursor + 4 > plaintext.len() {
            return Err(ArchiveCryptoError::TruncatedContainer);
        }
        let path_len = u32::from_be_bytes([
            plaintext[cursor],
            plaintext[cursor + 1],
            plaintext[cursor + 2],
            plaintext[cursor + 3],
        ]) as usize;
        cursor += 4;
        if cursor + path_len > plaintext.len() {
            return Err(ArchiveCryptoError::TruncatedContainer);
        }
        let path = String::from_utf8(plaintext[cursor..cursor + path_len].to_vec())
            .map_err(|_| ArchiveCryptoError::TruncatedContainer)?;
        cursor += path_len;
        validate_logical_path(&path)?;
        if seen.insert(path.clone(), ()).is_some() {
            return Err(ArchiveCryptoError::DuplicateLogicalPath(path));
        }

        if cursor + 8 > plaintext.len() {
            return Err(ArchiveCryptoError::TruncatedContainer);
        }
        let mut len_bytes = [0u8; 8];
        len_bytes.copy_from_slice(&plaintext[cursor..cursor + 8]);
        let payload_len = u64::from_be_bytes(len_bytes) as usize;
        cursor += 8;
        if cursor + payload_len > plaintext.len() {
            return Err(ArchiveCryptoError::TruncatedContainer);
        }
        let payload = plaintext[cursor..cursor + payload_len].to_vec();
        cursor += payload_len;

        let path_bytes = path.as_bytes();
        let payload_hash = sha256(&payload);
        let mut leaf_input = Vec::with_capacity(4 + path_bytes.len() + 32);
        leaf_input.extend_from_slice(&(path_bytes.len() as u32).to_be_bytes());
        leaf_input.extend_from_slice(path_bytes);
        leaf_input.extend_from_slice(&payload_hash);
        leaves.push(sha256(&leaf_input));

        entries.push(ArchiveEntry {
            logical_path: path,
            payload,
        });
    }

    if cursor != plaintext.len() {
        return Err(ArchiveCryptoError::TruncatedContainer);
    }
    let merkle_root = merkle_root_from_leaves(&leaves);
    Ok((entries, merkle_root))
}

fn build_chunk_aad(
    header_bytes: &[u8; HEADER_ENCODED_LEN],
    chunk_index: u64,
    total_chunks: u64,
) -> [u8; HEADER_ENCODED_LEN + 16] {
    let mut aad = [0u8; HEADER_ENCODED_LEN + 16];
    aad[0..HEADER_ENCODED_LEN].copy_from_slice(header_bytes);
    aad[HEADER_ENCODED_LEN..HEADER_ENCODED_LEN + 8].copy_from_slice(&chunk_index.to_be_bytes());
    aad[HEADER_ENCODED_LEN + 8..HEADER_ENCODED_LEN + 16]
        .copy_from_slice(&total_chunks.to_be_bytes());
    aad
}

pub fn seal_container(
    entries: &[ArchiveEntry],
    passphrase: &[u8],
    salt: [u8; 16],
    base_nonce: [u8; 12],
    kdf: KdfProfile,
    chunk_size_bytes: u32,
) -> Result<(EncryptedContainerHeader, Vec<u8>), ArchiveCryptoError> {
    if passphrase.len() < MIN_PASSPHRASE_LEN {
        return Err(ArchiveCryptoError::WeakPassphrase {
            min_len: MIN_PASSPHRASE_LEN,
            actual_len: passphrase.len(),
        });
    }
    let iterations = kdf.iterations();
    if !(MIN_KDF_ITERATIONS..=MAX_KDF_ITERATIONS).contains(&iterations) {
        return Err(ArchiveCryptoError::InvalidKdfIterations(iterations));
    }
    if chunk_size_bytes == 0 {
        return Err(ArchiveCryptoError::TruncatedContainer);
    }

    let (plaintext, merkle_root) = serialize_sorted_entries(entries)?;
    let header = EncryptedContainerHeader {
        magic: ARCHIVE_MAGIC,
        format_version: ARCHIVE_FORMAT_VERSION,
        kdf_iterations: iterations,
        salt,
        base_nonce,
        chunk_size_bytes,
        entry_count: entries.len() as u32,
        plaintext_merkle_root: merkle_root,
    };
    let header_bytes = encode_header(&header);
    let cek = derive_cek(passphrase, &salt, iterations)?;

    let chunk_size = chunk_size_bytes as usize;
    let total_chunks: u64 = if plaintext.is_empty() {
        1
    } else {
        plaintext.len().div_ceil(chunk_size) as u64
    };

    let mut blob =
        Vec::with_capacity(HEADER_ENCODED_LEN + 4 + plaintext.len() + (total_chunks as usize) * 20);
    blob.extend_from_slice(&header_bytes);
    blob.extend_from_slice(&(total_chunks as u32).to_be_bytes());

    for chunk_idx in 0..total_chunks {
        let slice = if plaintext.is_empty() {
            &[][..]
        } else {
            let start = (chunk_idx as usize) * chunk_size;
            let end = (start + chunk_size).min(plaintext.len());
            &plaintext[start..end]
        };
        let nonce = derive_chunk_nonce(&base_nonce, chunk_idx);
        let aad = build_chunk_aad(&header_bytes, chunk_idx, total_chunks);
        let (ciphertext, tag) = chacha20_poly1305_encrypt(&cek, &nonce, &aad, slice);
        blob.extend_from_slice(&(ciphertext.len() as u32).to_be_bytes());
        blob.extend_from_slice(&ciphertext);
        blob.extend_from_slice(&tag);
    }

    Ok((header, blob))
}

pub fn open_container(
    blob: &[u8],
    passphrase: &[u8],
) -> Result<(EncryptedContainerHeader, Vec<ArchiveEntry>), ArchiveCryptoError> {
    let header = inspect_header_without_key(blob)?;
    if blob.len() < HEADER_ENCODED_LEN + 4 {
        return Err(ArchiveCryptoError::TruncatedContainer);
    }
    let header_bytes = encode_header(&header);
    let total_chunks = u32::from_be_bytes([
        blob[HEADER_ENCODED_LEN],
        blob[HEADER_ENCODED_LEN + 1],
        blob[HEADER_ENCODED_LEN + 2],
        blob[HEADER_ENCODED_LEN + 3],
    ]) as u64;
    if total_chunks == 0 {
        return Err(ArchiveCryptoError::TruncatedContainer);
    }

    let cek = derive_cek(passphrase, &header.salt, header.kdf_iterations)?;
    let mut cursor = HEADER_ENCODED_LEN + 4;
    let mut plaintext = Vec::new();

    for chunk_idx in 0..total_chunks {
        if cursor + 4 > blob.len() {
            return Err(ArchiveCryptoError::TruncatedContainer);
        }
        let ct_len = u32::from_be_bytes([
            blob[cursor],
            blob[cursor + 1],
            blob[cursor + 2],
            blob[cursor + 3],
        ]) as usize;
        cursor += 4;
        if cursor + ct_len + 16 > blob.len() {
            return Err(ArchiveCryptoError::TruncatedContainer);
        }
        let ciphertext = &blob[cursor..cursor + ct_len];
        cursor += ct_len;
        let mut tag = [0u8; 16];
        tag.copy_from_slice(&blob[cursor..cursor + 16]);
        cursor += 16;

        let nonce = derive_chunk_nonce(&header.base_nonce, chunk_idx);
        let aad = build_chunk_aad(&header_bytes, chunk_idx, total_chunks);
        let chunk_plain = chacha20_poly1305_decrypt(&cek, &nonce, &aad, ciphertext, &tag)
            .ok_or(ArchiveCryptoError::AuthenticationTagMismatch)?;
        plaintext.extend_from_slice(&chunk_plain);
    }

    if cursor != blob.len() {
        return Err(ArchiveCryptoError::AuthenticationTagMismatch);
    }

    let (entries, merkle_root) = parse_entries_and_merkle(&plaintext, header.entry_count)?;
    if !constant_time_eq(&merkle_root, &header.plaintext_merkle_root) {
        return Err(ArchiveCryptoError::MerkleRootMismatch);
    }

    Ok((header, entries))
}
