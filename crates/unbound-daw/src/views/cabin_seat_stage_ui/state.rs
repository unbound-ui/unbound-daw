pub const CABIN_SEAT_STAGE_DRAW2D_BUDGET: usize = 1150;
pub const MIN_TRIM_DB: f32 = -24.0;
pub const MAX_TRIM_DB: f32 = 12.0;
pub const MAX_VIEW_ZONES: usize = 6;
pub const MAX_VIEW_SPEAKERS: usize = 24;
const SPEED_OF_SOUND_M_PER_S: f32 = 343.2;
const CABIN_LENGTH_M: f32 = 3.2;
const CABIN_WIDTH_M: f32 = 1.65;

#[derive(Debug, Clone, PartialEq)]
pub struct CabinStageSpeakerNodeVm {
    pub channel_index: u8,
    pub label: String,
    pub norm_x: f32,
    pub norm_y: f32,
    pub auto_delay_ms: f32,
    pub trim_db: f32,
    pub polarity_inverted: bool,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CabinStageZoneVm {
    pub zone_label: String,
    pub norm_x: f32,
    pub norm_y: f32,
    pub isolation_db: f32,
    pub is_selected: bool,
    pub is_muted: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CabinSeatStageViewState {
    pub vehicle_profile_name: String,
    pub focus_mode_label: String,
    pub selected_channel: Option<u8>,
    pub zones: Vec<CabinStageZoneVm>,
    pub speakers: Vec<CabinStageSpeakerNodeVm>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CabinSeatStageUiEvent {
    SelectChannel(u8),
    ToggleChannelPolarity(u8),
    AdjustChannelTrimDb { channel_index: u8, trim_db: f32 },
    RequestAutoTimeAlignment,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CabinSeatStageRenderStats {
    pub primitive_count: usize,
    pub within_budget: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CabinSeatStageEventOutcome {
    pub state_changed: bool,
    pub aligned_channel_count: usize,
}

pub fn clamp_norm(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.5
    }
}

pub fn clamp_trim_db(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(MIN_TRIM_DB, MAX_TRIM_DB)
    } else {
        0.0
    }
}

pub fn trim_db_to_ratio(trim_db: f32) -> f32 {
    let clamped = clamp_trim_db(trim_db);
    (clamped - MIN_TRIM_DB) / (MAX_TRIM_DB - MIN_TRIM_DB)
}

pub fn isolation_db_to_ratio(isolation_db: f32) -> f32 {
    let safe = if isolation_db.is_finite() {
        isolation_db
    } else {
        0.0
    };
    (safe / 24.0).clamp(0.0, 1.0)
}

impl CabinSeatStageViewState {
    pub fn full_load_preset() -> Self {
        let zones = vec![
            CabinStageZoneVm {
                zone_label: "主驾".to_string(),
                norm_x: 0.30,
                norm_y: 0.30,
                isolation_db: 18.5,
                is_selected: true,
                is_muted: false,
            },
            CabinStageZoneVm {
                zone_label: "副驾".to_string(),
                norm_x: 0.70,
                norm_y: 0.30,
                isolation_db: 17.8,
                is_selected: false,
                is_muted: false,
            },
            CabinStageZoneVm {
                zone_label: "后左".to_string(),
                norm_x: 0.30,
                norm_y: 0.58,
                isolation_db: 15.2,
                is_selected: false,
                is_muted: false,
            },
            CabinStageZoneVm {
                zone_label: "后右".to_string(),
                norm_x: 0.70,
                norm_y: 0.58,
                isolation_db: 15.0,
                is_selected: false,
                is_muted: false,
            },
            CabinStageZoneVm {
                zone_label: "三左".to_string(),
                norm_x: 0.32,
                norm_y: 0.84,
                isolation_db: 12.6,
                is_selected: false,
                is_muted: false,
            },
            CabinStageZoneVm {
                zone_label: "三右".to_string(),
                norm_x: 0.68,
                norm_y: 0.84,
                isolation_db: 12.4,
                is_selected: false,
                is_muted: true,
            },
        ];

        let speaker_defs: [(u8, &str, f32, f32, f32, bool); MAX_VIEW_SPEAKERS] = [
            (0, "仪表左高音", 0.14, 0.10, -1.5, false),
            (1, "仪表中置", 0.50, 0.08, -2.0, false),
            (2, "仪表右高音", 0.86, 0.10, -1.0, false),
            (3, "前左门低音", 0.06, 0.28, 0.0, false),
            (4, "前右门低音", 0.94, 0.28, 0.5, false),
            (5, "主驾头枕左", 0.23, 0.26, -3.0, false),
            (6, "主驾头枕右", 0.37, 0.26, -3.0, false),
            (7, "副驾头枕左", 0.63, 0.26, -2.5, false),
            (8, "副驾头枕右", 0.77, 0.26, -2.5, false),
            (9, "前左顶棚", 0.22, 0.38, -4.0, false),
            (10, "前右顶棚", 0.78, 0.38, -4.0, false),
            (11, "中左门低音", 0.06, 0.56, 0.0, false),
            (12, "中右门低音", 0.94, 0.56, 0.0, false),
            (13, "后左头枕左", 0.23, 0.54, -2.0, false),
            (14, "后左头枕右", 0.37, 0.54, -2.0, false),
            (15, "后右头枕左", 0.63, 0.54, -2.0, false),
            (16, "后右头枕右", 0.77, 0.54, -2.0, false),
            (17, "中左顶棚", 0.22, 0.66, -3.5, false),
            (18, "中右顶棚", 0.78, 0.66, -3.5, false),
            (19, "三左环绕", 0.08, 0.82, -1.0, false),
            (20, "三右环绕", 0.92, 0.82, -1.0, false),
            (21, "后左顶棚", 0.26, 0.88, -3.0, false),
            (22, "后右顶棚", 0.74, 0.88, -3.0, false),
            (23, "后备箱低音炮", 0.50, 0.95, 2.5, true),
        ];

        let mut speakers = Vec::with_capacity(MAX_VIEW_SPEAKERS);
        for (channel_index, label, norm_x, norm_y, trim_db, polarity_inverted) in speaker_defs {
            speakers.push(CabinStageSpeakerNodeVm {
                channel_index,
                label: label.to_string(),
                norm_x,
                norm_y,
                auto_delay_ms: 0.0,
                trim_db,
                polarity_inverted,
                enabled: true,
            });
        }

        let mut state = Self {
            vehicle_profile_name: "六座智能电动旗舰车（24 路）".to_string(),
            focus_mode_label: "主驾皇帝位".to_string(),
            selected_channel: Some(0),
            zones,
            speakers,
        };
        let _ = state.apply_event(CabinSeatStageUiEvent::RequestAutoTimeAlignment);
        state
    }

    pub fn active_zone_center(&self) -> (f32, f32) {
        if let Some(zone) = self.zones.iter().find(|z| z.is_selected) {
            return (clamp_norm(zone.norm_x), clamp_norm(zone.norm_y));
        }
        if let Some(zone) = self.zones.first() {
            return (clamp_norm(zone.norm_x), clamp_norm(zone.norm_y));
        }
        (0.5, 0.5)
    }

    pub fn selected_speaker(&self) -> Option<&CabinStageSpeakerNodeVm> {
        let selected = self.selected_channel?;
        self.speakers
            .iter()
            .find(|speaker| speaker.channel_index == selected)
    }

    pub fn apply_event(&mut self, event: CabinSeatStageUiEvent) -> CabinSeatStageEventOutcome {
        match event {
            CabinSeatStageUiEvent::SelectChannel(channel_index) => {
                if self
                    .speakers
                    .iter()
                    .any(|speaker| speaker.channel_index == channel_index)
                {
                    let changed = self.selected_channel != Some(channel_index);
                    self.selected_channel = Some(channel_index);
                    CabinSeatStageEventOutcome {
                        state_changed: changed,
                        aligned_channel_count: 0,
                    }
                } else {
                    CabinSeatStageEventOutcome {
                        state_changed: false,
                        aligned_channel_count: 0,
                    }
                }
            }
            CabinSeatStageUiEvent::ToggleChannelPolarity(channel_index) => {
                if let Some(speaker) = self
                    .speakers
                    .iter_mut()
                    .find(|speaker| speaker.channel_index == channel_index)
                {
                    speaker.polarity_inverted = !speaker.polarity_inverted;
                    CabinSeatStageEventOutcome {
                        state_changed: true,
                        aligned_channel_count: 0,
                    }
                } else {
                    CabinSeatStageEventOutcome {
                        state_changed: false,
                        aligned_channel_count: 0,
                    }
                }
            }
            CabinSeatStageUiEvent::AdjustChannelTrimDb {
                channel_index,
                trim_db,
            } => {
                if let Some(speaker) = self
                    .speakers
                    .iter_mut()
                    .find(|speaker| speaker.channel_index == channel_index)
                {
                    let clamped = clamp_trim_db(trim_db);
                    let changed = (speaker.trim_db - clamped).abs() > 1e-4;
                    speaker.trim_db = clamped;
                    CabinSeatStageEventOutcome {
                        state_changed: changed,
                        aligned_channel_count: 0,
                    }
                } else {
                    CabinSeatStageEventOutcome {
                        state_changed: false,
                        aligned_channel_count: 0,
                    }
                }
            }
            CabinSeatStageUiEvent::RequestAutoTimeAlignment => {
                let (ref_x, ref_y) = self.active_zone_center();
                let mut max_dist_m = 0.0_f32;
                let mut distances = Vec::with_capacity(self.speakers.len());
                for speaker in &self.speakers {
                    let dx = (clamp_norm(speaker.norm_x) - ref_x) * CABIN_WIDTH_M;
                    let dy = (clamp_norm(speaker.norm_y) - ref_y) * CABIN_LENGTH_M;
                    let dist = (dx * dx + dy * dy).sqrt();
                    if dist > max_dist_m {
                        max_dist_m = dist;
                    }
                    distances.push(dist);
                }
                let mut changed = false;
                for (speaker, dist) in self.speakers.iter_mut().zip(distances.into_iter()) {
                    let delay_ms = ((max_dist_m - dist) / SPEED_OF_SOUND_M_PER_S) * 1000.0;
                    let safe_delay = if delay_ms.is_finite() {
                        delay_ms.max(0.0)
                    } else {
                        0.0
                    };
                    if (speaker.auto_delay_ms - safe_delay).abs() > 1e-4 {
                        changed = true;
                    }
                    speaker.auto_delay_ms = safe_delay;
                }
                CabinSeatStageEventOutcome {
                    state_changed: changed,
                    aligned_channel_count: self.speakers.len(),
                }
            }
        }
    }
}
