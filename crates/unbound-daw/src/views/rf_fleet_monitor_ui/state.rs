use unbound_ui::widgets::Draw2dCommand;

pub const RF_FLEET_UI_MAX_PRIMITIVES: usize = 950;
pub const RF_COMBINED_UI_MAX_PRIMITIVES: usize = 2400;
pub const RF_SPECTRUM_UI_BUDGET_REF: usize = 1150;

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

impl FleetSlotCardVm {
    #[must_use]
    pub fn has_any_alert(&self) -> bool {
        self.squelch_muted || self.pilot_lost || self.rf_overload || self.critical_alert
    }

    #[must_use]
    pub fn clamped_rssi_a(&self) -> f32 {
        sanitize_unit_interval(self.rssi_a_norm)
    }

    #[must_use]
    pub fn clamped_rssi_b(&self) -> f32 {
        sanitize_unit_interval(self.rssi_b_norm)
    }

    #[must_use]
    pub fn clamped_audio_peak(&self) -> f32 {
        sanitize_unit_interval(self.audio_peak_norm)
    }

    #[must_use]
    pub fn clamped_battery_norm(&self) -> f32 {
        f32::from(self.battery_percent.min(100)) / 100.0
    }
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
    #[must_use]
    pub fn has_critical_alert(&self) -> bool {
        self.critical_count > 0 || self.cards.iter().any(|card| card.critical_alert)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RfFleetRenderStats {
    pub primitive_count: usize,
    pub within_budget: bool,
    pub rendered_cards: usize,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Draw2dScene {
    commands: Vec<Draw2dCommand>,
}

impl Draw2dScene {
    #[must_use]
    pub fn new() -> Self {
        Self {
            commands: Vec::new(),
        }
    }

    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            commands: Vec::with_capacity(capacity),
        }
    }

    pub fn push(&mut self, command: Draw2dCommand) {
        self.commands.push(command);
    }

    #[must_use]
    pub fn commands(&self) -> &[Draw2dCommand] {
        &self.commands
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.commands.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }

    pub fn clear(&mut self) {
        self.commands.clear();
    }
}

#[must_use]
pub(crate) fn sanitize_unit_interval(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[must_use]
pub(crate) fn sanitize_dimension(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value > 1.0 {
        value
    } else {
        fallback
    }
}

#[must_use]
pub(crate) fn format_freq_mhz(freq_khz: u32) -> String {
    let mhz_whole = freq_khz / 1000;
    let mhz_frac = freq_khz % 1000;
    format!("{mhz_whole}.{mhz_frac:03}")
}
