pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::{UI_COPY_CATALOG, copy_text};
pub use render::{
    FORENSIC_CUSTODY_AUDIT_DRAW2D_BUDGET, FORENSIC_CUSTODY_MAX_VISIBLE_EVENTS,
    FORENSIC_ENF_COMBINED_DRAW2D_BUDGET, build_forensic_custody_audit_commands,
};
pub use state::{
    CustodyEventRowVm, ForensicCustodyAuditAction, ForensicCustodyAuditRenderStats,
    ForensicCustodyAuditState, PRESENCE_BOOST_MAX_DB, PRESENCE_BOOST_MIN_DB,
    reduce_forensic_custody_audit_action,
};
