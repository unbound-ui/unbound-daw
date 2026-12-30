use super::error::ExtensionSdkError;

pub const WHITEBOX_SDK_API_VERSION: u32 = 1;
pub const SHA256_HEX_LEN: usize = 64;
pub const ED25519_SIGNATURE_HEX_LEN: usize = 128;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExtensionManifest {
    pub extension_id: String,
    pub display_name_zh_cn: String,
    pub version: String,
    pub sdk_api_version: u32,
    pub author: String,
    pub payload_sha256_hex: String,
    pub key_id: String,
    pub signature_hex: String,
    pub param_count: u16,
}

pub fn is_hex_string_of_len(value: &str, expected_len: usize) -> bool {
    value.len() == expected_len && value.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn is_valid_extension_id(extension_id: &str) -> bool {
    if extension_id.is_empty() || extension_id.contains("..") {
        return false;
    }
    extension_id
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b'-')
}

pub fn validate_extension_manifest(
    manifest: &ExtensionManifest,
    actual_param_count: usize,
) -> Result<(), ExtensionSdkError> {
    if manifest.extension_id.trim().is_empty() {
        return Err(ExtensionSdkError::EmptyExtensionId);
    }
    if !is_valid_extension_id(&manifest.extension_id) {
        return Err(ExtensionSdkError::InvalidExtensionId(
            manifest.extension_id.clone(),
        ));
    }
    if manifest.display_name_zh_cn.trim().is_empty() {
        return Err(ExtensionSdkError::EmptyDisplayName);
    }
    if manifest.version.trim().is_empty() {
        return Err(ExtensionSdkError::EmptyVersion);
    }
    if manifest.author.trim().is_empty() {
        return Err(ExtensionSdkError::EmptyAuthor);
    }
    if manifest.sdk_api_version != WHITEBOX_SDK_API_VERSION {
        return Err(ExtensionSdkError::UnsupportedApiVersion {
            found: manifest.sdk_api_version,
            expected: WHITEBOX_SDK_API_VERSION,
        });
    }
    if !is_hex_string_of_len(&manifest.payload_sha256_hex, SHA256_HEX_LEN) {
        return Err(ExtensionSdkError::InvalidPayloadDigest);
    }
    if manifest.key_id.trim().is_empty() {
        return Err(ExtensionSdkError::EmptyKeyId);
    }
    if !is_hex_string_of_len(&manifest.signature_hex, ED25519_SIGNATURE_HEX_LEN) {
        return Err(ExtensionSdkError::InvalidSignatureHex);
    }
    if usize::from(manifest.param_count) != actual_param_count {
        return Err(ExtensionSdkError::ParamCountMismatch {
            manifest: usize::from(manifest.param_count),
            actual: actual_param_count,
        });
    }

    Ok(())
}
