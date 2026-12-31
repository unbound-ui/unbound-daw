pub mod catalog;
pub mod codec;
pub mod error;
pub mod manifest;
pub mod query;
pub mod state;

#[cfg(test)]
mod tests;

pub use catalog::{
    CatalogIndex, InstallState, TEMPLATE_MARKETPLACE_EXT_KEY, TemplateCategory, TemplateDependency,
    TemplateLicenseTier, TemplateListing,
};
pub use codec::{decode_marketplace_state, encode_marketplace_state};
pub use error::MarketplaceError;
pub use manifest::{
    SemverVersion, check_app_version_compatibility, compare_semver, compute_local_checksum_u64,
    detect_missing_dependencies, parse_semver, validate_identifier, validate_listing,
    validate_sha256_hex, validate_slug, verify_package_digest,
};
pub use query::{
    MarketplaceFacetSummary, MarketplaceQuery, MarketplaceSortKey, filter_and_sort,
    summarize_facets,
};
pub use state::{
    MarketplaceState, mark_update_available, pin_template, record_verified_install,
    transition_install_state, unpin_template,
};
