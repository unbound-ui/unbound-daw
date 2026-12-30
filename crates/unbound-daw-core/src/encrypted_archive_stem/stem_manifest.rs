use std::collections::BTreeMap;

use crate::encrypted_archive_stem::container::{ArchiveCryptoError, validate_logical_path};
use crate::encrypted_archive_stem::crypto_primitives::{merkle_root_from_leaves, sha256};

pub const STEM_MANIFEST_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StemRole {
    Drums,
    Bass,
    Music,
    LeadVocal,
    BackingVocal,
    FxAndSfx,
    Dialogue,
    FullMixReference,
    Custom(u16),
}

impl StemRole {
    pub fn encode_bytes(&self, out: &mut Vec<u8>) {
        match *self {
            Self::Drums => out.push(0),
            Self::Bass => out.push(1),
            Self::Music => out.push(2),
            Self::LeadVocal => out.push(3),
            Self::BackingVocal => out.push(4),
            Self::FxAndSfx => out.push(5),
            Self::Dialogue => out.push(6),
            Self::FullMixReference => out.push(7),
            Self::Custom(code) => {
                out.push(255);
                out.extend_from_slice(&code.to_be_bytes());
            }
        }
    }

    pub fn from_code(tag: u8, custom_code: u16) -> Option<Self> {
        match tag {
            0 => Some(Self::Drums),
            1 => Some(Self::Bass),
            2 => Some(Self::Music),
            3 => Some(Self::LeadVocal),
            4 => Some(Self::BackingVocal),
            5 => Some(Self::FxAndSfx),
            6 => Some(Self::Dialogue),
            7 => Some(Self::FullMixReference),
            255 => Some(Self::Custom(custom_code)),
            _ => None,
        }
    }

    pub fn as_tag(&self) -> (u8, u16) {
        match *self {
            Self::Drums => (0, 0),
            Self::Bass => (1, 0),
            Self::Music => (2, 0),
            Self::LeadVocal => (3, 0),
            Self::BackingVocal => (4, 0),
            Self::FxAndSfx => (5, 0),
            Self::Dialogue => (6, 0),
            Self::FullMixReference => (7, 0),
            Self::Custom(code) => (255, code),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StemDescriptor {
    pub stem_id: String,
    pub display_name: String,
    pub role: StemRole,
    pub relative_path: String,
    pub sample_rate_hz: u32,
    pub bit_depth: u16,
    pub channel_count: u8,
    pub duration_frames: u64,
    pub integrated_lufs: f32,
    pub true_peak_dbtp: f32,
    pub payload_sha256: [u8; 32],
    pub payload_byte_len: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeterministicStemManifest {
    pub schema_version: u32,
    pub project_title: String,
    pub client_reference_code: String,
    pub delivery_timestamp_unix_s: u64,
    pub stems: BTreeMap<String, StemDescriptor>,
    pub extra_metadata: BTreeMap<String, String>,
    pub manifest_merkle_root: [u8; 32],
}

fn push_len_prefixed(out: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    out.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
    out.extend_from_slice(bytes);
}

fn stem_leaf_hash(stem: &StemDescriptor) -> [u8; 32] {
    let mut buf = Vec::with_capacity(128);
    buf.extend_from_slice(b"STEM");
    push_len_prefixed(&mut buf, &stem.stem_id);
    push_len_prefixed(&mut buf, &stem.display_name);
    stem.role.encode_bytes(&mut buf);
    push_len_prefixed(&mut buf, &stem.relative_path);
    buf.extend_from_slice(&stem.sample_rate_hz.to_be_bytes());
    buf.extend_from_slice(&stem.bit_depth.to_be_bytes());
    buf.push(stem.channel_count);
    buf.extend_from_slice(&stem.duration_frames.to_be_bytes());
    buf.extend_from_slice(&stem.integrated_lufs.to_bits().to_be_bytes());
    buf.extend_from_slice(&stem.true_peak_dbtp.to_bits().to_be_bytes());
    buf.extend_from_slice(&stem.payload_sha256);
    buf.extend_from_slice(&stem.payload_byte_len.to_be_bytes());
    sha256(&buf)
}

pub fn compute_manifest_merkle_root(
    schema_version: u32,
    project_title: &str,
    client_reference_code: &str,
    delivery_timestamp_unix_s: u64,
    stems: &BTreeMap<String, StemDescriptor>,
    extra_metadata: &BTreeMap<String, String>,
) -> [u8; 32] {
    let mut leaves = Vec::with_capacity(stems.len() + 2);

    let mut header_buf = Vec::with_capacity(64);
    header_buf.extend_from_slice(b"META");
    header_buf.extend_from_slice(&schema_version.to_be_bytes());
    push_len_prefixed(&mut header_buf, project_title);
    push_len_prefixed(&mut header_buf, client_reference_code);
    header_buf.extend_from_slice(&delivery_timestamp_unix_s.to_be_bytes());
    leaves.push(sha256(&header_buf));

    let mut extra_buf = Vec::with_capacity(64);
    extra_buf.extend_from_slice(b"EXTRA");
    extra_buf.extend_from_slice(&(extra_metadata.len() as u32).to_be_bytes());
    for (key, value) in extra_metadata {
        push_len_prefixed(&mut extra_buf, key);
        push_len_prefixed(&mut extra_buf, value);
    }
    leaves.push(sha256(&extra_buf));

    for stem in stems.values() {
        leaves.push(stem_leaf_hash(stem));
    }

    merkle_root_from_leaves(&leaves)
}

pub fn build_deterministic_stem_manifest(
    project_title: &str,
    client_reference_code: &str,
    delivery_timestamp_unix_s: u64,
    stems: Vec<StemDescriptor>,
    extra_metadata: BTreeMap<String, String>,
) -> Result<DeterministicStemManifest, ArchiveCryptoError> {
    let mut stem_map: BTreeMap<String, StemDescriptor> = BTreeMap::new();
    let mut seen_paths: BTreeMap<String, ()> = BTreeMap::new();
    for stem in stems {
        validate_logical_path(&stem.relative_path)?;
        if seen_paths.insert(stem.relative_path.clone(), ()).is_some() {
            return Err(ArchiveCryptoError::DuplicateLogicalPath(stem.relative_path));
        }
        if stem_map.insert(stem.stem_id.clone(), stem).is_some() {
            return Err(ArchiveCryptoError::DuplicateLogicalPath(
                "duplicate_stem_id".to_string(),
            ));
        }
    }

    let manifest_merkle_root = compute_manifest_merkle_root(
        STEM_MANIFEST_SCHEMA_VERSION,
        project_title,
        client_reference_code,
        delivery_timestamp_unix_s,
        &stem_map,
        &extra_metadata,
    );

    Ok(DeterministicStemManifest {
        schema_version: STEM_MANIFEST_SCHEMA_VERSION,
        project_title: project_title.to_string(),
        client_reference_code: client_reference_code.to_string(),
        delivery_timestamp_unix_s,
        stems: stem_map,
        extra_metadata,
        manifest_merkle_root,
    })
}
