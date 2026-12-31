use super::copy::COPY_BADGE_PEST_FREE;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SiloPestMonitorTab {
    SpectrumDistribution,
    ProbeCoverageGrid,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SiloPestViewport {
    pub width: f32,
    pub height: f32,
}

impl SiloPestViewport {
    pub fn default_desktop() -> Self {
        Self {
            width: 1280.0,
            height: 760.0,
        }
    }

    pub fn sanitized(self) -> Self {
        let width = if self.width.is_finite() {
            self.width.clamp(640.0, 4096.0)
        } else {
            1280.0
        };
        let height = if self.height.is_finite() {
            self.height.clamp(420.0, 2160.0)
        } else {
            760.0
        };
        Self { width, height }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SiloProbeBadgeVm {
    pub probe_id: u16,
    pub zone_label_zh: String,
    pub pulses_per_min: f32,
    pub density_label_zh: String,
    pub over_alert_threshold: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SiloPestMonitorViewState {
    pub silo_name_zh: String,
    pub active_tab: SiloPestMonitorTab,
    pub chew_pulse_rate_per_min: f32,
    pub estimated_insects_per_kg: f32,
    pub moisture_pct: f32,
    pub effective_radius_m: f32,
    pub grade_label_zh: String,
    pub spectrum_bins_norm: Vec<f32>,
    pub probes: Vec<SiloProbeBadgeVm>,
}

impl SiloPestMonitorViewState {
    pub fn empty() -> Self {
        Self {
            silo_name_zh: String::new(),
            active_tab: SiloPestMonitorTab::SpectrumDistribution,
            chew_pulse_rate_per_min: 0.0,
            estimated_insects_per_kg: 0.0,
            moisture_pct: 0.0,
            effective_radius_m: 0.0,
            grade_label_zh: String::from(COPY_BADGE_PEST_FREE),
            spectrum_bins_norm: Vec::new(),
            probes: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SiloPestRenderStats {
    pub total_commands: usize,
    pub spectrum_bars_rendered: usize,
    pub probes_rendered: usize,
    pub within_budget: bool,
}
