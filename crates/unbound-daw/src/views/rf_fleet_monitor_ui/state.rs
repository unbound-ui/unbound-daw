#[derive(Debug, Clone, PartialEq)]
pub struct FleetSlotCardVm {
    pub slot_id: String,
    pub performer_name: String,
    pub freq_khz: u32,
    pub rssi_a_norm: f32,
    pub rssi_b_norm: f32,
    pub audio_peak_norm: f32,
    pub battery_percent: u8,
    pub squelch_muted: bool,
    pub pilot_lost: bool,
    pub rf_overload: bool,
    pub critical_alert: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RfFleetMonitorViewModel {
    pub venue_name: String,
    pub available_spares: usize,
    pub critical_count: usize,
    pub warning_count: usize,
    pub cards: Vec<FleetSlotCardVm>,
    pub selected_slot_id: Option<String>,
}

impl Default for RfFleetMonitorViewModel {
    fn default() -> Self {
        Self {
            venue_name: String::new(),
            available_spares: 0,
            critical_count: 0,
            warning_count: 0,
            cards: Vec::new(),
            selected_slot_id: None,
        }
    }
}

impl RfFleetMonitorViewModel {
    pub fn has_critical_alert(&self) -> bool {
        self.critical_count > 0 || self.cards.iter().any(|card| card.critical_alert)
    }

    pub fn active_warning_cards(&self) -> usize {
        self.cards
            .iter()
            .filter(|card| card.squelch_muted || card.pilot_lost || card.rf_overload)
            .count()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RfFleetRenderStats {
    pub primitive_count: usize,
    pub within_budget: bool,
    pub rendered_cards: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FleetGridLayout {
    pub columns: usize,
    pub rows: usize,
    pub card_width: f32,
    pub card_height: f32,
    pub gap: f32,
    pub origin_x: f32,
    pub origin_y: f32,
}

pub fn sanitize_extent(value: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        0.0
    }
}

pub fn clamp_unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

pub fn compute_grid_layout(
    width: f32,
    height: f32,
    header_height: f32,
    footer_height: f32,
    card_count: usize,
) -> FleetGridLayout {
    let padding = 12.0;
    let gap = 8.0;
    let usable_w = (width - padding * 2.0).max(0.0);
    let usable_h = (height - header_height - footer_height - padding * 2.0).max(0.0);
    if card_count == 0 || usable_w <= 0.0 || usable_h <= 0.0 {
        return FleetGridLayout {
            columns: 0,
            rows: 0,
            card_width: 0.0,
            card_height: 0.0,
            gap,
            origin_x: padding,
            origin_y: header_height + padding,
        };
    }
    let columns = if usable_w >= 1120.0 {
        8
    } else if usable_w >= 680.0 {
        4
    } else if usable_w >= 340.0 {
        2
    } else {
        1
    };
    let effective_cols = columns.min(card_count);
    let rows = card_count.div_ceil(effective_cols);
    let total_gap_x = gap * (effective_cols.saturating_sub(1) as f32);
    let total_gap_y = gap * (rows.saturating_sub(1) as f32);
    let card_width = ((usable_w - total_gap_x) / (effective_cols as f32)).max(0.0);
    let card_height = ((usable_h - total_gap_y) / (rows as f32)).max(0.0);
    FleetGridLayout {
        columns: effective_cols,
        rows,
        card_width,
        card_height,
        gap,
        origin_x: padding,
        origin_y: header_height + padding,
    }
}
