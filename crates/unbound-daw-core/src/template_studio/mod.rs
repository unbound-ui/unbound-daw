pub mod commercial;
pub mod sanitize;
pub mod store;
pub mod types;
pub mod wizard;

pub use commercial::{
    CommercialGroupBusSpec, CommercialReturnBusSpec, CommercialTemplateDescriptor,
    CommercialTrackSpec, build_commercial_template_project, commercial_template_catalog,
    commercial_template_descriptor, verify_bus_topology_integrity,
};
pub use sanitize::sanitize_project_for_template;
pub use store::{SaveTemplateRequest, TemplateStoreIndex, UserTemplateLibrary};
pub use types::{
    CommercialTemplateId, LoudnessScenario, MAX_TEMPLATE_TAGS, MAX_WIZARD_BPM_MILLI,
    MIN_WIZARD_BPM_MILLI, MusicalKey, MusicalScale, SanitizeOptions, SanitizeReport,
    TEMPLATE_FILE_EXTENSION, TEMPLATE_INDEX_FILE_NAME, TEMPLATE_STUDIO_META_KEY,
    TEMPLATE_STUDIO_SCHEMA_VERSION_V1, TemplateCategory, TemplateFilterQuery, TemplateLoadWarning,
    TemplateMetadata, TemplateStudioError, TopologySummary, UserTemplateRecord, normalize_tags,
    slugify_template_id, validate_template_id,
};
pub use wizard::{
    QuickStartWizardConfig, WizardBusPreviewItem, WizardPreviewSummary, WizardTrackPreviewItem,
    generate_quick_start_project, preview_quick_start,
};
