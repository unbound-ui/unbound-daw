pub mod codec;
pub mod ledger;
pub mod types;

#[cfg(test)]
mod tests;

pub use codec::{compute_custody_plan_checksum, deserialize_custody_plan, serialize_custody_plan};
pub use ledger::{
    append_custody_event, audit_custody_chain, compute_ledger_link_hash, export_custody_court_csv,
};
pub use types::{
    CustodyActionKind, CustodyChainAuditReport, CustodyLedgerEvent, EnhancementRecipeSnapshot,
    EvidenceExhibitRecord, FORENSIC_CUSTODY_SCHEMA_KEY, FORENSIC_CUSTODY_SCHEMA_VERSION,
    ForensicCustodyCasePlan, ForensicCustodyError, ForensicVerificationStatus, MAX_CUSTODY_EVENTS,
    MAX_EVIDENCE_EXHIBITS, default_forensic_custody_case_plan,
};
