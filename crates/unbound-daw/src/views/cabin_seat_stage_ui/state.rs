use unbound_ui::math::Rect;

use crate::views::cabin_seat_stage_ui::copy::{
    COPY_MODE_DRIVER_SWEET_SPOT, COPY_ZONE_DRIVER, COPY_ZONE_FRONT_PASSENGER, COPY_ZONE_REAR_LEFT,
    COPY_ZONE_REAR_RIGHT, COPY_ZONE_THIRD_LEFT, COPY_ZONE_THIRD_RIGHT,
};

pub const CABIN_SEAT_STAGE_DRAW2D_BUDGET: usize = 1150;
pub const MAX_STAGE_ZONES: usize = 6;
pub const MAX_STAGE_SPEAKERS: usize = 24;
pub const MIN_TRIM_DB: f32 = -24.0;
pub const MAX_TRIM_DB: f32 = 12.0;
pub const MAX_AUTO_DELAY_MS: f32 = 30.0;
pub const SPEED_OF_SOUND_M_PER_S: f32 = 343.2;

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

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CabinStageLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub stage_card_rect: Rect,
    pub cabin_rect: Rect,
    pub inspector_card_rect: Rect,
    pub footer_action_rect: Rect,
}

impl CabinStageLayout {
    #[must_use]
    pub fn compute(viewport_w: f32, viewport_h: f32) -> Self {
        let w = if viewport_w.is_finite() {
            viewport_w.max(320.0)
        } else {
            1280.0
        };
        let h = if viewport_h.is_finite() {
            viewport_h.max(240.0)
        } else {
            800.0
        };
        let pad = 12.0;
        let header_h = 44.0;
        let body_y = pad + header_h + 10.0;
        let body_h = (h - body_y - pad).max(120.0);
        let inspector_w = (w * 0.30).clamp(220.0, 360.0);
        let stage_w = (w - pad * 2.0 - inspector_w - 10.0).max(180.0);

        let stage_card_rect = Rect::new(pad, body_y, stage_w, body_h);
        let cabin_pad_x = (stage_w * 0.14).clamp(18.0, 96.0);
        let cabin_pad_y = (body_h * 0.10).clamp(26.0, 56.0);
        let cabin_rect = Rect::new(
            stage_card_rect.origin.x + cabin_pad_x,
            stage_card_rect.origin.y + cabin_pad_y,
            (stage_card_rect.size.x - cabin_pad_x * 2.0).max(100.0),
            (stage_card_rect.size.y - cabin_pad_y * 2.0).max(120.0),
        );

        let inspector_card_rect = Rect::new(
            stage_card_rect.origin.x + stage_card_rect.size.x + 10.0,
            body_y,
            inspector_w,
            body_h,
        );
        let footer_action_rect = Rect::new(
            inspector_card_rect.origin.x + 12.0,
            inspector_card_rect.origin.y + inspector_card_rect.size.y - 44.0,
            (inspector_card_rect.size.x - 24.0).max(80.0),
            32.0,
        );

        Self {
            root_rect: Rect::new(0.0, 0.0, w, h),
            header_rect: Rect::new(pad, pad, w - pad * 2.0, header_h),
            stage_card_rect,
            cabin_rect,
            inspector_card_rect,
            footer_action_rect,
        }
    }
}

impl CabinSeatStageViewState {
    #[must_use]
    pub fn full_load_24ch_showcase() -> Self {
        let zones = vec![
            CabinStageZoneVm {
                zone_label: COPY_ZONE_DRIVER.to_string(),
                norm_x: 0.30,
                norm_y: 0.34,
                isolation_db: 18.4,
                is_selected: true,
                is_muted: false,
            },
            CabinStageZoneVm {
                zone_label: COPY_ZONE_FRONT_PASSENGER.to_string(),
                norm_x: 0.70,
                norm_y: 0.34,
                isolation_db: 16.8,
                is_selected: false,
                is_muted: false,
            },
            CabinStageZoneVm {
                zone_label: COPY_ZONE_REAR_LEFT.to_string(),
                norm_x: 0.30,
                norm_y: 0.62,
                isolation_db: 15.2,
                is_selected: false,
                is_muted: false,
            },
            CabinStageZoneVm {
                zone_label: COPY_ZONE_REAR_RIGHT.to_string(),
                norm_x: 0.70,
                norm_y: 0.62,
                isolation_db: 15.0,
                is_selected: false,
                is_muted: true,
            },
            CabinStageZoneVm {
                zone_label: COPY_ZONE_THIRD_LEFT.to_string(),
                norm_x: 0.32,
                norm_y: 0.84,
                isolation_db: 13.6,
                is_selected: false,
                is_muted: false,
            },
            CabinStageZoneVm {
                zone_label: COPY_ZONE_THIRD_RIGHT.to_string(),
                norm_x: 0.68,
                norm_y: 0.84,
                isolation_db: 13.4,
                is_selected: false,
                is_muted: false,
            },
        ];

        let speaker_coords: [(f32, f32, &str); MAX_STAGE_SPEAKERS] = [
            (0.50, 0.08, "中置高音"),
            (0.20, 0.12, "前左高音"),
            (0.80, 0.12, "前右高音"),
            (0.10, 0.24, "前左中音"),
            (0.90, 0.24, "前右中音"),
            (0.08, 0.36, "前左低音"),
            (0.92, 0.36, "前右低音"),
            (0.23, 0.32, "主驾左枕"),
            (0.37, 0.32, "主驾右枕"),
            (0.63, 0.32, "副驾左枕"),
            (0.77, 0.32, "副驾右枕"),
            (0.30, 0.22, "前左顶棚"),
            (0.70, 0.22, "前右顶棚"),
            (0.08, 0.56, "中左门低"),
            (0.92, 0.56, "中右门低"),
            (0.12, 0.66, "中左环绕"),
            (0.88, 0.66, "中右环绕"),
            (0.30, 0.56, "中左顶棚"),
            (0.70, 0.56, "中右顶棚"),
            (0.16, 0.80, "后左环绕"),
            (0.84, 0.80, "后右环绕"),
            (0.34, 0.88, "后左低音"),
            (0.66, 0.88, "后右低音"),
            (0.50, 0.94, "后备箱重低"),
        ];

        let speakers = speaker_coords
            .iter()
            .enumerate()
            .map(|(idx, &(norm_x, norm_y, label))| CabinStageSpeakerNodeVm {
                channel_index: (idx + 1) as u8,
                label: label.to_string(),
                norm_x,
                norm_y,
                auto_delay_ms: (idx as f32 * 0.22).min(MAX_AUTO_DELAY_MS),
                trim_db: if idx % 5 == 0 { -1.5 } else { 0.0 },
                polarity_inverted: idx == 23,
                enabled: idx != 20,
            })
            .collect();

        let mut state = Self {
            vehicle_profile_name: "纯电六座旗舰 SUV 声学舱".to_string(),
            focus_mode_label: COPY_MODE_DRIVER_SWEET_SPOT.to_string(),
            selected_channel: Some(1),
            zones,
            speakers,
        };
        apply_cabin_seat_stage_event(&mut state, CabinSeatStageUiEvent::RequestAutoTimeAlignment);
        state
    }
}

pub fn apply_cabin_seat_stage_event(
    state: &mut CabinSeatStageViewState,
    event: CabinSeatStageUiEvent,
) -> bool {
    match event {
        CabinSeatStageUiEvent::SelectChannel(channel_index) => {
            let exists = state
                .speakers
                .iter()
                .any(|sp| sp.channel_index == channel_index);
            if exists && state.selected_channel != Some(channel_index) {
                state.selected_channel = Some(channel_index);
                true
            } else {
                false
            }
        }
        CabinSeatStageUiEvent::ToggleChannelPolarity(channel_index) => {
            if let Some(sp) = state
                .speakers
                .iter_mut()
                .find(|sp| sp.channel_index == channel_index)
            {
                sp.polarity_inverted = !sp.polarity_inverted;
                true
            } else {
                false
            }
        }
        CabinSeatStageUiEvent::AdjustChannelTrimDb {
            channel_index,
            trim_db,
        } => {
            if let Some(sp) = state
                .speakers
                .iter_mut()
                .find(|sp| sp.channel_index == channel_index)
            {
                let clamped = if trim_db.is_finite() {
                    trim_db.clamp(MIN_TRIM_DB, MAX_TRIM_DB)
                } else {
                    sp.trim_db
                };
                if (sp.trim_db - clamped).abs() > 1e-6 {
                    sp.trim_db = clamped;
                    true
                } else {
                    false
                }
            } else {
                false
            }
        }
        CabinSeatStageUiEvent::RequestAutoTimeAlignment => recompute_auto_delays(state),
    }
}

fn recompute_auto_delays(state: &mut CabinSeatStageViewState) -> bool {
    let reference = match state
        .zones
        .iter()
        .find(|z| z.is_selected)
        .or_else(|| state.zones.first())
    {
        Some(z) => (z.norm_x, z.norm_y),
        None => (0.30, 0.34),
    };

    let cabin_width_m = 1.65_f32;
    let cabin_length_m = 3.20_f32;

    let distances: Vec<f32> = state
        .speakers
        .iter()
        .map(|sp| {
            let dx = (sp.norm_x - reference.0) * cabin_width_m;
            let dy = (sp.norm_y - reference.1) * cabin_length_m;
            (dx * dx + dy * dy).sqrt()
        })
        .collect();

    let max_dist = distances.iter().copied().fold(0.0_f32, f32::max);
    let mut changed = false;

    for (sp, dist) in state.speakers.iter_mut().zip(distances.into_iter()) {
        let delay_ms =
            (((max_dist - dist) / SPEED_OF_SOUND_M_PER_S) * 1000.0).clamp(0.0, MAX_AUTO_DELAY_MS);
        if (sp.auto_delay_ms - delay_ms).abs() > 1e-5 {
            sp.auto_delay_ms = delay_ms;
            changed = true;
        }
    }
    changed
}
