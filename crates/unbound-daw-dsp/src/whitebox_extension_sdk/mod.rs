pub mod error;
pub mod extension_trait;
pub mod manifest;
pub mod param_spec;
pub mod sandbox_harness;

#[cfg(test)]
mod tests;

pub use error::ExtensionSdkError;
pub use extension_trait::WhiteboxDspExtension;
pub use manifest::{
    ED25519_SIGNATURE_HEX_LEN, ExtensionManifest, SHA256_HEX_LEN, WHITEBOX_SDK_API_VERSION,
    is_hex_string_of_len, is_valid_extension_id, validate_extension_manifest,
};
pub use param_spec::{
    ExtensionParamSpec, MAX_EXTENSION_PARAMS, ParamCurve, denormalize_param_value,
    normalize_param_value, validate_param_specs,
};
pub use sandbox_harness::{MAX_RT_DEVIATION_EPS, SandboxCertReport, run_sandbox_certification};
