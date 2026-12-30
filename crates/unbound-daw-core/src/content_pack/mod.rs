pub mod codec;
pub mod crypto_ed25519;
pub mod sandbox;
pub mod types;

#[cfg(test)]
mod tests;

pub use codec::{build_signed_pack, parse_and_verify_pack, rle_decode_bounded, rle_encode};
pub use crypto_ed25519::{
    compute_merkle_root_sha256, compute_pack_signing_message, ed25519_public_key_from_seed,
    ed25519_sign, ed25519_verify, sha512,
};
pub use sandbox::{
    UnpackResult, unpack_verified_pack_to_dir, validate_pack_rel_path, validate_svg_asset,
};
pub use types::{
    ContentPackError, MAX_ENTRY_COUNT, MAX_EXPANSION_RATIO, MAX_KEY_ID_LEN, MAX_MANIFEST_BYTES,
    MAX_PACK_ARCHIVE_BYTES, MAX_PATH_DEPTH, MAX_PATH_LEN, MAX_SINGLE_ENTRY_BYTES,
    MAX_UNCOMPRESSED_TOTAL_BYTES, PACK_FORMAT_VERSION, PACK_HEADER_FIXED_LEN, PACK_MAGIC,
    PACK_SIGN_DOMAIN, PackAssetEntry, PackAssetInput, PackAssetKind, PackCategory, PackManifestV1,
    PackMetadataDraft, PackPayloadEncoding, PackUnpackLimits, PackVersion, SignatureTrustLevel,
    TrustedKeyEntry, TrustedKeyring, VerifiedPackArchive,
};
