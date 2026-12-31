use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub struct SpiralBandViewItem {
    pub track_id: String,
    pub label: String,
    pub start_radius_norm: f32,
    pub end_radius_norm: f32,
    pub pitch_lpi_norm: f32,
    pub inner_risk_score: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VinylGrooveSpiralState {
    pub active_side_key: String,
    pub utilization_ratio: f32,
    pub has_capacity_warning: bool,
    pub bands_by_side: BTreeMap<String, Vec<SpiralBandViewItem>>,
    pub selected_track_id: Option<String>,
}

impl Default for VinylGrooveSpiralState {
    fn default() -> Self {
        Self {
            active_side_key: String::from("A"),
            utilization_ratio: 0.0,
            has_capacity_warning: false,
            bands_by_side: BTreeMap::new(),
            selected_track_id: None,
        }
    }
}

impl VinylGrooveSpiralState {
    #[must_use]
    pub fn new(active_side_key: impl Into<String>) -> Self {
        Self {
            active_side_key: active_side_key.into(),
            ..Self::default()
        }
    }

    #[must_use]
    pub fn active_bands(&self) -> &[SpiralBandViewItem] {
        self.bands_by_side
            .get(self.active_side_key.as_str())
            .map_or(&[], Vec::as_slice)
    }

    #[must_use]
    pub fn clamped_utilization(&self) -> f32 {
        if self.utilization_ratio.is_finite() {
            self.utilization_ratio.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpiralViewError {
    EmptyCanvas,
    PrimitiveBudgetExceeded { used: usize, limit: usize },
}
