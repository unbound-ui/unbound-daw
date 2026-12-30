pub mod catalog_en_us;
pub mod catalog_zh_cn;
pub mod engine;
pub mod formatters;
pub mod glossary;
pub mod keys;
pub mod locale;
pub mod state;
pub mod view;

#[cfg(test)]
mod tests;

pub use engine::{
    CatalogAuditReport, FormatError, PlaceholderSyntaxError, Translator, audit_catalog_integrity,
    extract_placeholders, format_message, lookup_raw, lookup_with_fallback,
};
pub use formatters::{
    format_bpm, format_bpm_milli, format_db, format_dbtp, format_duration_ms, format_hz,
    format_latency_summary, format_loudness_target, format_lufs, format_ms, format_tempo_signature,
};
pub use glossary::{
    AUDIO_GLOSSARY, GlossaryCategory, GlossaryEntry, glossary_for_category, search_glossary,
};
pub use keys::MessageKey;
pub use locale::Locale;
pub use state::{AcousticPreviewMetrics, AcousticPreviewPreset, I18nAction, I18nState};
pub use view::{I18nViewportMetrics, build_i18n_panel};
