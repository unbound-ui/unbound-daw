pub const PRESENCE_BOOST_MIN_DB: f32 = -6.0;
pub const PRESENCE_BOOST_MAX_DB: f32 = 12.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustodyEventRowVm {
    pub seq_index: u32,
    pub action_label_zh: String,
    pub operator_badge_id: String,
    pub summary_zh: String,
    pub link_hash_short_hex: String,
    pub verified: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ForensicCustodyAuditState {
    pub case_number: String,
    pub laboratory_name: String,
    pub exhibit_readonly_locked: bool,
    pub chain_intact: bool,
    pub sealed: bool,
    pub notch_enabled: bool,
    pub notch_harmonics: u8,
    pub presence_boost_db: f32,
    pub selected_event_index: Option<usize>,
    pub events: Vec<CustodyEventRowVm>,
}

impl Default for ForensicCustodyAuditState {
    fn default() -> Self {
        Self {
            case_number: String::new(),
            laboratory_name: String::new(),
            exhibit_readonly_locked: true,
            chain_intact: true,
            sealed: false,
            notch_enabled: true,
            notch_harmonics: 4,
            presence_boost_db: 0.0,
            selected_event_index: None,
            events: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ForensicCustodyAuditAction {
    SelectEvent(usize),
    ToggleNotchFilter,
    AdjustPresenceBoostDb(f32),
    RequestHashReverify,
    RequestSealCase,
    RequestExportCourtReport,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ForensicCustodyAuditRenderStats {
    pub primitive_count: usize,
    pub rendered_events: usize,
    pub within_budget: bool,
}

pub fn reduce_forensic_custody_audit_action(
    state: &mut ForensicCustodyAuditState,
    action: ForensicCustodyAuditAction,
) {
    match action {
        ForensicCustodyAuditAction::SelectEvent(index) => {
            if index < state.events.len() {
                state.selected_event_index = Some(index);
            } else if state.events.is_empty() {
                state.selected_event_index = None;
            }
        }
        ForensicCustodyAuditAction::ToggleNotchFilter => {
            if !state.sealed {
                state.notch_enabled = !state.notch_enabled;
            }
        }
        ForensicCustodyAuditAction::AdjustPresenceBoostDb(delta_db) => {
            if !state.sealed && delta_db.is_finite() {
                let base = if state.presence_boost_db.is_finite() {
                    state.presence_boost_db
                } else {
                    0.0
                };
                state.presence_boost_db =
                    (base + delta_db).clamp(PRESENCE_BOOST_MIN_DB, PRESENCE_BOOST_MAX_DB);
            }
        }
        ForensicCustodyAuditAction::RequestHashReverify => {
            state.chain_intact = state.events.iter().all(|row| row.verified);
        }
        ForensicCustodyAuditAction::RequestSealCase => {
            if state.chain_intact && state.exhibit_readonly_locked {
                state.sealed = true;
            }
        }
        ForensicCustodyAuditAction::RequestExportCourtReport => {}
    }
}
