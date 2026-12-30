use crate::views::ifb_tally_monitor_ui::copy::lookup_copy;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TallyBadgeKind {
    OffAir,
    PreviewGreen,
    OnAirRed,
    RehearsalAmber,
}

impl TallyBadgeKind {
    pub const fn label_key(self) -> &'static str {
        match self {
            Self::OffAir => "tally_off_air",
            Self::PreviewGreen => "tally_preview",
            Self::OnAirRed => "tally_on_air",
            Self::RehearsalAmber => "tally_rehearsal",
        }
    }

    pub fn label_zh(self) -> &'static str {
        lookup_copy(self.label_key())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct IfbMonitorCardVm {
    pub channel_id: String,
    pub talent_name: String,
    pub studio_room: String,
    pub active_interrupter_label: Option<String>,
    pub program_level_norm: f32,
    pub duck_reduction_norm: f32,
    pub tally: TallyBadgeKind,
    pub speaker_muted_by_tally: bool,
    pub interlock_blocked: bool,
    pub feedback_guard_active: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IfbTallyMonitorViewModel {
    pub show_name: String,
    pub on_air_count: usize,
    pub active_interrupt_count: usize,
    pub alert_count: usize,
    pub cards: Vec<IfbMonitorCardVm>,
    pub selected_channel_id: Option<String>,
}

impl Default for IfbTallyMonitorViewModel {
    fn default() -> Self {
        Self {
            show_name: String::new(),
            on_air_count: 0,
            active_interrupt_count: 0,
            alert_count: 0,
            cards: Vec::new(),
            selected_channel_id: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IfbTallyRenderStats {
    pub primitive_count: usize,
    pub within_budget: bool,
    pub rendered_cards: usize,
}

pub fn clamp_unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

pub fn sanitize_extent(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        fallback
    }
}
