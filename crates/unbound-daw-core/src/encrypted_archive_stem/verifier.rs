use std::collections::BTreeMap;

use crate::encrypted_archive_stem::container::ArchiveCryptoError;
use crate::encrypted_archive_stem::crypto_primitives::{constant_time_eq, sha256};
use crate::encrypted_archive_stem::stem_manifest::{
    DeterministicStemManifest, compute_manifest_merkle_root,
};

pub fn verify_stem_bundle(
    manifest: &DeterministicStemManifest,
    payloads: &BTreeMap<String, Vec<u8>>,
) -> Result<BTreeMap<String, bool>, ArchiveCryptoError> {
    let expected_root = compute_manifest_merkle_root(
        manifest.schema_version,
        &manifest.project_title,
        &manifest.client_reference_code,
        manifest.delivery_timestamp_unix_s,
        &manifest.stems,
        &manifest.extra_metadata,
    );
    if !constant_time_eq(&expected_root, &manifest.manifest_merkle_root) {
        return Err(ArchiveCryptoError::MerkleRootMismatch);
    }

    let mut results = BTreeMap::new();
    for (stem_id, descriptor) in &manifest.stems {
        let valid = match payloads.get(stem_id) {
            Some(bytes) => {
                if bytes.len() as u64 != descriptor.payload_byte_len {
                    false
                } else {
                    let digest = sha256(bytes);
                    constant_time_eq(&digest, &descriptor.payload_sha256)
                }
            }
            None => false,
        };
        results.insert(stem_id.clone(), valid);
    }

    Ok(results)
}
