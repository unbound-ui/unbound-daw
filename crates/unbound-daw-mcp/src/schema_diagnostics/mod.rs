pub mod error_advisor;
pub mod repair_catalog;
pub mod schema_auditor;

#[cfg(test)]
mod tests;

pub use error_advisor::{StructuredErrorAdvisor, StructuredErrorHint};
pub use repair_catalog::{RepairTemplate, all_repair_catalog_entries, lookup_repair_template};
pub use schema_auditor::{
    SchemaAuditReport, SchemaViolation, SchemaViolationKind, audit_schema_strictness,
};
