pub mod builder;
pub mod catalog;
pub mod error;
pub mod persistence;
pub mod types;
pub mod validator;

#[cfg(test)]
mod tests;

pub use builder::instantiate_template_blueprint;
pub use catalog::{FactoryTemplateCatalog, build_factory_templates};
pub use error::TemplateFoundryError;
pub use persistence::{
    encode_template_metadata_canonical, load_template_metadata, save_template_metadata,
};
pub use types::{
    InstantiatedBus, InstantiatedTemplatePlan, InstantiatedTrack, MAX_CUSTOM_TEMPLATES,
    MAX_ESTIMATED_BARS, MAX_TEMPLATE_BPM_MILLI, MAX_TEMPLATE_BUSES, MAX_TEMPLATE_GAIN_DB,
    MAX_TEMPLATE_ID_LEN, MAX_TEMPLATE_PAN, MAX_TEMPLATE_TRACKS, MIN_TEMPLATE_BPM_MILLI,
    MIN_TEMPLATE_GAIN_DB, MIN_TEMPLATE_PAN, ProjectTemplateCatalog, ProjectTemplateSpec,
    TEMPLATE_FOUNDRY_EXT_KEY, TEMPLATE_FOUNDRY_SCHEMA_V1, TemplateBusBlueprint, TemplateCategory,
    TemplateFoundryMetadata, TemplateTrackBlueprint,
};
pub use validator::{validate_template_metadata, validate_template_spec};
