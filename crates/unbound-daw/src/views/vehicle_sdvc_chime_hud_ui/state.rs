use crate::views::vehicle_sdvc_chime_hud_ui::copy::{
    COPY_DEFAULT_ALERT_PREFIX, COPY_DEFAULT_ROAD_SURFACE, COPY_TEST_ALERT_NAME,
};

pub const VEHICLE_SDVC_CHIME_HUD_DRAW2D_BUDGET: usize = 950;
pub const W4_CABIN_STAGE_BUDGET_REF: usize = 1150;
pub const W4_W5_COMBINED_DRAW2D_BUDGET: usize = 2400;
pub const MAX_SDVC_CURVE_SAMPLES: usize = 16;
pub const MAX_ADAS_ALERTS_VISIBLE: usize = 8;
pub const MIN_SIMULATED_SPEED_KMH: f32 = 0.0;
pub const MAX_SIMULATED_SPEED_KMH: f32 = 260.0;
pub const DEFAULT_TEST_ALERT_DUCK_DB: f32 = -12.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SdvcCurveSampleVm {
    pub speed_kmh: f32,
    pub low_boost_db: f32,
    pub mid_boost_db: f32,
    pub high_boost_db: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdasActiveAlertVm {
    pub rule_id: String,
    pub display_name: String,
    pub priority_rank: u8,
    pub sector_index: u8,
    pub duck_db: f32,
    pub is_winning: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VehicleSdvcChimeHudState {
    pub simulated_speed_kmh: f32,
    pub road_surface_label: String,
    pub estimated_cabin_noise_dba: f32,
    pub current_music_duck_db: f32,
    pub curve_samples: Vec<SdvcCurveSampleVm>,
    pub active_alerts: Vec<AdasActiveAlertVm>,
}

impl Default for VehicleSdvcChimeHudState {
    fn default() -> Self {
        Self {
            simulated_speed_kmh: 60.0,
            road_surface_label: COPY_DEFAULT_ROAD_SURFACE.to_owned(),
            estimated_cabin_noise_dba: 58.0,
            current_music_duck_db: 0.0,
            curve_samples: Vec::new(),
            active_alerts: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum VehicleSdvcChimeHudEvent {
    SetSimulatedSpeedKmh(f32),
    SelectRoadSurface(String),
    TriggerTestAlert(String),
    ClearTestAlerts,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VehicleSdvcChimeHudRenderStats {
    pub primitive_count: usize,
    pub within_budget: bool,
}

pub fn clamp_speed_kmh(raw_speed: f32) -> f32 {
    if !raw_speed.is_finite() {
        return MIN_SIMULATED_SPEED_KMH;
    }
    raw_speed.clamp(MIN_SIMULATED_SPEED_KMH, MAX_SIMULATED_SPEED_KMH)
}

pub fn sanitize_finite(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

pub fn recompute_alert_arbitration(state: &mut VehicleSdvcChimeHudState) {
    let mut best_index: Option<usize> = None;
    for (idx, alert) in state.active_alerts.iter().enumerate() {
        let replace = match best_index {
            None => true,
            Some(curr) => {
                let winner = &state.active_alerts[curr];
                alert.priority_rank > winner.priority_rank
                    || (alert.priority_rank == winner.priority_rank
                        && alert.rule_id < winner.rule_id)
            }
        };
        if replace {
            best_index = Some(idx);
        }
    }

    let mut active_duck_db = 0.0_f32;
    for (idx, alert) in state.active_alerts.iter_mut().enumerate() {
        let is_winner = best_index == Some(idx);
        alert.is_winning = is_winner;
        if is_winner {
            active_duck_db = sanitize_finite(alert.duck_db, 0.0).min(0.0);
        }
    }
    state.current_music_duck_db = active_duck_db;
}

pub fn apply_vehicle_sdvc_chime_hud_event(
    state: &mut VehicleSdvcChimeHudState,
    event: VehicleSdvcChimeHudEvent,
) {
    match event {
        VehicleSdvcChimeHudEvent::SetSimulatedSpeedKmh(raw_speed) => {
            state.simulated_speed_kmh = clamp_speed_kmh(raw_speed);
        }
        VehicleSdvcChimeHudEvent::SelectRoadSurface(surface) => {
            let trimmed = surface.trim();
            if !trimmed.is_empty() {
                state.road_surface_label = trimmed.to_owned();
            }
        }
        VehicleSdvcChimeHudEvent::TriggerTestAlert(rule_id) => {
            let trimmed = rule_id.trim();
            if trimmed.is_empty() {
                return;
            }
            if !state
                .active_alerts
                .iter()
                .any(|item| item.rule_id == trimmed)
            {
                let sector = (state.active_alerts.len() % MAX_ADAS_ALERTS_VISIBLE) as u8;
                let (display_name, priority_rank, duck_db) = test_alert_defaults(trimmed);
                state.active_alerts.push(AdasActiveAlertVm {
                    rule_id: trimmed.to_owned(),
                    display_name,
                    priority_rank,
                    sector_index: sector,
                    duck_db,
                    is_winning: false,
                });
            }
            recompute_alert_arbitration(state);
        }
        VehicleSdvcChimeHudEvent::ClearTestAlerts => {
            state.active_alerts.clear();
            state.current_music_duck_db = 0.0;
        }
    }
}

fn test_alert_defaults(rule_id: &str) -> (String, u8, f32) {
    if rule_id.contains("collision") || rule_id.contains("fcw") || rule_id.contains("aeb") {
        (COPY_TEST_ALERT_NAME.to_owned(), 4, -18.0)
    } else if rule_id.contains("lane") || rule_id.contains("ldw") {
        (COPY_TEST_ALERT_NAME.to_owned(), 3, -12.0)
    } else if rule_id.contains("blind") || rule_id.contains("bsw") {
        (COPY_TEST_ALERT_NAME.to_owned(), 2, -9.0)
    } else if rule_id.contains("nav") {
        (COPY_TEST_ALERT_NAME.to_owned(), 1, -6.0)
    } else {
        (
            format!("{COPY_DEFAULT_ALERT_PREFIX} {rule_id}"),
            1,
            DEFAULT_TEST_ALERT_DUCK_DB,
        )
    }
}
