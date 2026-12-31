use crate::views::podcast_denoise_breath_ui::copy::{
    COPY_STATUS_BATCH_TRIM_NONE, COPY_STATUS_FILTER_ALL_MARKERS, COPY_STATUS_FILTER_EXEMPT_ONLY,
    COPY_STATUS_MARKER_NOT_FOUND, COPY_STATUS_NOISE_CAPTURED, COPY_STATUS_NOISE_CAPTURE_NO_SPEAKER,
    COPY_STATUS_READY, format_batch_trim_applied, format_marker_exempt_changed,
    format_strength_updated,
};

pub const MAX_BAND_DISPLAY_COUNT: usize = 32;
pub const MAX_MARKER_DISPLAY_COUNT: usize = 16;
pub const MIN_STRENGTH_PERCENT: u8 = 0;
pub const MAX_STRENGTH_PERCENT: u8 = 100;
pub const MIN_REDUCTION_DB_DISPLAY: f32 = 0.0;
pub const MAX_REDUCTION_DB_DISPLAY: f32 = 36.0;
pub const MIN_NOISE_FLOOR_DB_DISPLAY: f32 = -96.0;
pub const MAX_NOISE_FLOOR_DB_DISPLAY: f32 = -12.0;

#[derive(Debug, Clone, PartialEq)]
pub struct DenoiseBandDisplay {
    pub center_hz: f32,
    pub noise_floor_db: f32,
    pub reduction_db: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BreathMarkerDisplay {
    pub marker_id: u64,
    pub speaker_label: String,
    pub time_label: String,
    pub kind_label: String,
    pub confidence: f32,
    pub exempt: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PodcastDenoiseBreathViewState {
    pub selected_speaker_id: String,
    pub strength_percent: u8,
    pub bands: Vec<DenoiseBandDisplay>,
    pub markers: Vec<BreathMarkerDisplay>,
    pub show_exempt_only: bool,
    pub status_message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DenoiseBreathAction {
    CaptureNoisePrint,
    ApplyBatchTrim,
    ToggleExempt(u64),
    ToggleFilterExemptOnly,
    AdjustStrength(i8),
}

impl Default for PodcastDenoiseBreathViewState {
    fn default() -> Self {
        Self {
            selected_speaker_id: String::new(),
            strength_percent: 60,
            bands: Vec::new(),
            markers: Vec::new(),
            show_exempt_only: false,
            status_message: COPY_STATUS_READY.to_string(),
        }
    }
}

impl PodcastDenoiseBreathViewState {
    #[must_use]
    pub fn visible_marker_count(&self) -> usize {
        self.markers
            .iter()
            .filter(|marker| !self.show_exempt_only || marker.exempt)
            .count()
    }

    #[must_use]
    pub fn pending_trim_count(&self) -> usize {
        self.markers.iter().filter(|marker| !marker.exempt).count()
    }

    #[must_use]
    pub fn exempt_marker_count(&self) -> usize {
        self.markers.iter().filter(|marker| marker.exempt).count()
    }
}

#[must_use]
pub fn clamp_strength_percent(current: u8, delta: i8) -> u8 {
    let next = i16::from(current).saturating_add(i16::from(delta));
    next.clamp(
        i16::from(MIN_STRENGTH_PERCENT),
        i16::from(MAX_STRENGTH_PERCENT),
    ) as u8
}

#[must_use]
pub fn normalize_reduction_ratio(reduction_db: f32, strength_percent: u8) -> f32 {
    if !reduction_db.is_finite() {
        return 0.0;
    }
    let scaled = reduction_db * (f32::from(strength_percent) / f32::from(MAX_STRENGTH_PERCENT));
    (scaled / MAX_REDUCTION_DB_DISPLAY).clamp(0.0, 1.0)
}

#[must_use]
pub fn normalize_noise_floor_ratio(noise_floor_db: f32) -> f32 {
    if !noise_floor_db.is_finite() {
        return 0.0;
    }
    let span = MAX_NOISE_FLOOR_DB_DISPLAY - MIN_NOISE_FLOOR_DB_DISPLAY;
    ((noise_floor_db - MIN_NOISE_FLOOR_DB_DISPLAY) / span).clamp(0.0, 1.0)
}

#[must_use]
pub fn normalize_confidence(confidence: f32) -> f32 {
    if !confidence.is_finite() {
        return 0.0;
    }
    confidence.clamp(0.0, 1.0)
}

pub fn reduce_denoise_breath_action(
    state: &mut PodcastDenoiseBreathViewState,
    action: DenoiseBreathAction,
) {
    match action {
        DenoiseBreathAction::CaptureNoisePrint => {
            if state.selected_speaker_id.trim().is_empty() {
                state.status_message = COPY_STATUS_NOISE_CAPTURE_NO_SPEAKER.to_string();
                return;
            }
            if state.bands.is_empty() {
                state.bands.push(DenoiseBandDisplay {
                    center_hz: 125.0,
                    noise_floor_db: -62.0,
                    reduction_db: 9.0,
                });
                state.bands.push(DenoiseBandDisplay {
                    center_hz: 500.0,
                    noise_floor_db: -66.0,
                    reduction_db: 12.0,
                });
                state.bands.push(DenoiseBandDisplay {
                    center_hz: 2000.0,
                    noise_floor_db: -68.0,
                    reduction_db: 14.0,
                });
                state.bands.push(DenoiseBandDisplay {
                    center_hz: 8000.0,
                    noise_floor_db: -70.0,
                    reduction_db: 10.0,
                });
            }
            state.status_message = COPY_STATUS_NOISE_CAPTURED.to_string();
        }
        DenoiseBreathAction::ApplyBatchTrim => {
            let pending = state.pending_trim_count();
            if pending == 0 {
                state.status_message = COPY_STATUS_BATCH_TRIM_NONE.to_string();
                return;
            }
            state.markers.retain(|marker| marker.exempt);
            state.status_message = format_batch_trim_applied(pending);
        }
        DenoiseBreathAction::ToggleExempt(marker_id) => {
            if let Some(marker) = state
                .markers
                .iter_mut()
                .find(|entry| entry.marker_id == marker_id)
            {
                marker.exempt = !marker.exempt;
                state.status_message = format_marker_exempt_changed(marker_id, marker.exempt);
            } else {
                state.status_message = COPY_STATUS_MARKER_NOT_FOUND.to_string();
            }
        }
        DenoiseBreathAction::ToggleFilterExemptOnly => {
            state.show_exempt_only = !state.show_exempt_only;
            state.status_message = if state.show_exempt_only {
                COPY_STATUS_FILTER_EXEMPT_ONLY.to_string()
            } else {
                COPY_STATUS_FILTER_ALL_MARKERS.to_string()
            };
        }
        DenoiseBreathAction::AdjustStrength(delta) => {
            let next = clamp_strength_percent(state.strength_percent, delta);
            state.strength_percent = next;
            state.status_message = format_strength_updated(next);
        }
    }
}
