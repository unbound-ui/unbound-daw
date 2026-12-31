pub const BIOACOUSTIC_SOUNDSCAPE_MAX_DRAW_COMMANDS: usize = 1150;
pub const BIOACOUSTIC_COMBINED_MAX_DRAW_COMMANDS: usize = 2100;
pub const MAX_VISIBLE_TIMELINE_MARKERS: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundscapePanelMode {
    Overview,
    Timeline,
    BandBalance,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BioacousticSoundscapeViewState {
    pub mode: SoundscapePanelMode,
    pub selected_site_id: Option<String>,
    pub aci_value: f32,
    pub adi_shannon: f32,
    pub ndsi_value: f32,
    pub biophony_index: f32,
    pub spectral_entropy_norm: f32,
    pub biophony_dbfs: f32,
    pub anthrophony_dbfs: f32,
    pub active_event_count: u32,
    pub dropped_event_count: u32,
}

impl Default for BioacousticSoundscapeViewState {
    fn default() -> Self {
        Self {
            mode: SoundscapePanelMode::Overview,
            selected_site_id: None,
            aci_value: 0.0,
            adi_shannon: 0.0,
            ndsi_value: 0.0,
            biophony_index: 0.0,
            spectral_entropy_norm: 0.0,
            biophony_dbfs: -90.0,
            anthrophony_dbfs: -90.0,
            active_event_count: 0,
            dropped_event_count: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BioacousticSoundscapeAction {
    SwitchMode(SoundscapePanelMode),
    ResetDetector,
    SelectNextSite,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoundscapeViewport {
    pub width: f32,
    pub height: f32,
}

impl Default for SoundscapeViewport {
    fn default() -> Self {
        Self {
            width: 1280.0,
            height: 760.0,
        }
    }
}

impl SoundscapeViewport {
    #[must_use]
    pub fn is_valid(self) -> bool {
        self.width.is_finite() && self.height.is_finite() && self.width > 0.0 && self.height > 0.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoundscapeRenderStats {
    pub total_commands: usize,
    pub markers_rendered: usize,
    pub within_budget: bool,
}

impl SoundscapeRenderStats {
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            total_commands: 0,
            markers_rendered: 0,
            within_budget: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundscapeHealthBand {
    Pristine,
    Healthy,
    ModerateDisturbance,
    HighDisturbance,
}

#[must_use]
pub fn classify_health_band(ndsi: f32, adi: f32, entropy_norm: f32) -> SoundscapeHealthBand {
    if ndsi >= 0.5 && adi >= 1.5 && entropy_norm >= 0.55 {
        SoundscapeHealthBand::Pristine
    } else if ndsi >= 0.1 && adi >= 1.0 {
        SoundscapeHealthBand::Healthy
    } else if ndsi >= -0.3 {
        SoundscapeHealthBand::ModerateDisturbance
    } else {
        SoundscapeHealthBand::HighDisturbance
    }
}

pub fn apply_soundscape_action(
    state: &mut BioacousticSoundscapeViewState,
    action: BioacousticSoundscapeAction,
    sites: &[&str],
) {
    match action {
        BioacousticSoundscapeAction::SwitchMode(mode) => {
            state.mode = mode;
        }
        BioacousticSoundscapeAction::ResetDetector => {
            state.active_event_count = 0;
            state.dropped_event_count = 0;
        }
        BioacousticSoundscapeAction::SelectNextSite => {
            if sites.is_empty() {
                state.selected_site_id = None;
                return;
            }
            let current_idx = state
                .selected_site_id
                .as_deref()
                .and_then(|cur| sites.iter().position(|entry| *entry == cur));
            let next_idx = match current_idx {
                Some(idx) => (idx + 1) % sites.len(),
                None => 0,
            };
            state.selected_site_id = Some(sites[next_idx].to_string());
        }
    }
}
