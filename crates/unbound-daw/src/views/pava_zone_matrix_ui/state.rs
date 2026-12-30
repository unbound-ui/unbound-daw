use super::copy::{
    COPY_PHASE_ALL_CLEAR, COPY_PHASE_EVACUATE, COPY_PHASE_NORMAL, COPY_PRIORITY_BGM,
    COPY_PRIORITY_FIREMAN, COPY_SOURCE_FIREMAN_MIC, COPY_SOURCE_IDLE, COPY_STATUS_FAILOVER,
    COPY_STATUS_FAULT, COPY_STATUS_NOMINAL,
};

pub const PAVA_ZONE_MATRIX_MAX_VISIBLE_ZONES: usize = 16;

#[derive(Debug, Clone, PartialEq)]
pub struct PavaZoneCardVm {
    pub zone_id: String,
    pub zone_name: String,
    pub active_source_label_zh: String,
    pub priority_badge_zh: String,
    pub line_status_zh: String,
    pub emergency_active: bool,
    pub failover_engaged: bool,
    pub fault_detected: bool,
    pub muted: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PavaZoneMatrixState {
    pub facility_name: String,
    pub phase_label_zh: String,
    pub emergency_banner_active: bool,
    pub faulted_zone_count: usize,
    pub failover_zone_count: usize,
    pub fireman_override_engaged: bool,
    pub selected_zone_index: Option<usize>,
    pub zones: Vec<PavaZoneCardVm>,
}

impl PavaZoneMatrixState {
    pub fn recompute_counters(&mut self) {
        self.faulted_zone_count = self.zones.iter().filter(|zone| zone.fault_detected).count();
        self.failover_zone_count = self
            .zones
            .iter()
            .filter(|zone| zone.failover_engaged)
            .count();
    }

    #[must_use]
    pub fn visible_zones(&self) -> &[PavaZoneCardVm] {
        let count = self.zones.len().min(PAVA_ZONE_MATRIX_MAX_VISIBLE_ZONES);
        &self.zones[..count]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PavaZoneMatrixAction {
    SelectZone(usize),
    ToggleZoneMute(usize),
    EngageFiremanOverride,
    TriggerAllClear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PavaZoneMatrixRenderStats {
    pub primitive_count: usize,
    pub rendered_zones: usize,
    pub within_budget: bool,
}

pub fn reduce_pava_zone_matrix_action(
    state: &mut PavaZoneMatrixState,
    action: PavaZoneMatrixAction,
) {
    match action {
        PavaZoneMatrixAction::SelectZone(index) => {
            if index < state.zones.len() && index < PAVA_ZONE_MATRIX_MAX_VISIBLE_ZONES {
                state.selected_zone_index = Some(index);
            }
        }
        PavaZoneMatrixAction::ToggleZoneMute(index) => {
            if let Some(zone) = state.zones.get_mut(index) {
                if !zone.emergency_active && !state.fireman_override_engaged {
                    zone.muted = !zone.muted;
                }
            }
        }
        PavaZoneMatrixAction::EngageFiremanOverride => {
            state.fireman_override_engaged = true;
            state.emergency_banner_active = true;
            state.phase_label_zh = COPY_PHASE_EVACUATE.to_string();
            for zone in &mut state.zones {
                zone.emergency_active = true;
                zone.muted = false;
                zone.active_source_label_zh = COPY_SOURCE_FIREMAN_MIC.to_string();
                zone.priority_badge_zh = COPY_PRIORITY_FIREMAN.to_string();
            }
            state.recompute_counters();
        }
        PavaZoneMatrixAction::TriggerAllClear => {
            state.fireman_override_engaged = false;
            state.emergency_banner_active = false;
            state.phase_label_zh = COPY_PHASE_ALL_CLEAR.to_string();
            for zone in &mut state.zones {
                zone.emergency_active = false;
                zone.active_source_label_zh = COPY_SOURCE_IDLE.to_string();
                zone.priority_badge_zh = COPY_PRIORITY_BGM.to_string();
            }
            state.recompute_counters();
        }
    }
}

#[must_use]
pub fn default_pava_zone_matrix_state(facility_name: impl Into<String>) -> PavaZoneMatrixState {
    let mut zones = Vec::with_capacity(4);
    for idx in 0..4 {
        let failover_engaged = idx == 2;
        let fault_detected = idx == 3;
        let line_status_zh = if fault_detected {
            COPY_STATUS_FAULT
        } else if failover_engaged {
            COPY_STATUS_FAILOVER
        } else {
            COPY_STATUS_NOMINAL
        };
        zones.push(PavaZoneCardVm {
            zone_id: format!("分区{}", idx + 1),
            zone_name: format!("航站楼分区 {}", idx + 1),
            active_source_label_zh: COPY_SOURCE_IDLE.to_string(),
            priority_badge_zh: COPY_PRIORITY_BGM.to_string(),
            line_status_zh: line_status_zh.to_string(),
            emergency_active: false,
            failover_engaged,
            fault_detected,
            muted: false,
        });
    }
    let mut state = PavaZoneMatrixState {
        facility_name: facility_name.into(),
        phase_label_zh: COPY_PHASE_NORMAL.to_string(),
        emergency_banner_active: false,
        faulted_zone_count: 0,
        failover_zone_count: 0,
        fireman_override_engaged: false,
        selected_zone_index: Some(0),
        zones,
    };
    state.recompute_counters();
    state
}
