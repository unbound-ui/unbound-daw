use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::studio_theme::ssot::DawThemeId;

pub type Draw2dContext = Vec<Draw2dCommand>;
pub type Draw2dRect = Rect;

pub const MAX_HEADPHONE_HUD_PRIMITIVES: usize = 950;
pub const MAX_HEADPHONE_EQ_BANDS: usize = 12;
pub const MAX_HEADPHONE_PROFILES: usize = 16;
pub const MIN_CURVE_FREQ_HZ: f32 = 20.0;
pub const MAX_CURVE_FREQ_HZ: f32 = 20_000.0;
pub const MIN_CURVE_DB: f32 = -18.0;
pub const MAX_CURVE_DB: f32 = 12.0;
pub const MIN_SAFE_PREAMP_DB: f32 = -24.0;
pub const LOW_HEADROOM_WARN_DB: f32 = 1.5;
pub const CRITICAL_HEADROOM_DB: f32 = 0.25;
pub const CURVE_SAMPLE_COUNT: usize = 48;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HeadphoneFilterKind {
    #[default]
    Peak,
    LowShelf,
    HighShelf,
    LowPass,
    HighPass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HeadphoneTargetCurveKind {
    #[default]
    HarmanOverEar,
    DiffuseField,
    StudioFlat,
    Custom,
}

impl HeadphoneTargetCurveKind {
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::HarmanOverEar => Self::DiffuseField,
            Self::DiffuseField => Self::StudioFlat,
            Self::StudioFlat => Self::Custom,
            Self::Custom => Self::HarmanOverEar,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeadroomSeverity {
    Safe,
    Warning,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeadphoneProfileOption {
    pub id: String,
    pub model_name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HeadphoneEqBandRow {
    pub band_index: u8,
    pub kind: HeadphoneFilterKind,
    pub freq_hz: f32,
    pub gain_db: f32,
    pub q: f32,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HeadphoneProfileHudState {
    pub theme_id: DawThemeId,
    pub profiles: Vec<HeadphoneProfileOption>,
    pub active_profile_index: usize,
    pub target_curve: HeadphoneTargetCurveKind,
    pub preamp_db: f32,
    pub headroom_db: f32,
    pub bypass: bool,
    pub ab_slot_b: bool,
    pub selected_band: usize,
    pub bands: Vec<HeadphoneEqBandRow>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeadphoneHudRenderStats {
    pub header_primitives: usize,
    pub curve_primitives: usize,
    pub meter_primitives: usize,
    pub band_table_primitives: usize,
    pub footer_primitives: usize,
    pub total_primitives: usize,
    pub budget_primitives: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum HeadphoneHudAction {
    SelectProfile(usize),
    SelectBand(usize),
    ToggleBandEnabled(usize),
    SetBandGainDb { index: usize, gain_db: f32 },
    ToggleBypass,
    ToggleAbSlot,
    CycleTargetCurve,
    SetTheme(DawThemeId),
    ResetProfile,
}

impl Default for HeadphoneProfileHudState {
    fn default() -> Self {
        Self::default_reference()
    }
}

impl HeadphoneProfileHudState {
    #[must_use]
    pub fn default_reference() -> Self {
        Self {
            theme_id: DawThemeId::Dark,
            profiles: vec![
                HeadphoneProfileOption {
                    id: String::from("ref-open-a"),
                    model_name: String::from("开放式参考耳机 甲型"),
                },
                HeadphoneProfileOption {
                    id: String::from("ref-closed-b"),
                    model_name: String::from("封闭式监听耳机 乙型"),
                },
            ],
            active_profile_index: 0,
            target_curve: HeadphoneTargetCurveKind::HarmanOverEar,
            preamp_db: -4.2,
            headroom_db: 2.8,
            bypass: false,
            ab_slot_b: false,
            selected_band: 0,
            bands: vec![
                HeadphoneEqBandRow {
                    band_index: 1,
                    kind: HeadphoneFilterKind::LowShelf,
                    freq_hz: 105.0,
                    gain_db: 3.5,
                    q: 0.71,
                    enabled: true,
                },
                HeadphoneEqBandRow {
                    band_index: 2,
                    kind: HeadphoneFilterKind::Peak,
                    freq_hz: 320.0,
                    gain_db: -2.1,
                    q: 1.40,
                    enabled: true,
                },
                HeadphoneEqBandRow {
                    band_index: 3,
                    kind: HeadphoneFilterKind::Peak,
                    freq_hz: 3_200.0,
                    gain_db: 4.0,
                    q: 2.10,
                    enabled: true,
                },
                HeadphoneEqBandRow {
                    band_index: 4,
                    kind: HeadphoneFilterKind::HighShelf,
                    freq_hz: 10_000.0,
                    gain_db: -1.8,
                    q: 0.71,
                    enabled: true,
                },
            ],
        }
    }

    #[must_use]
    pub fn full_load_fixture() -> Self {
        let freqs = [
            32.0, 64.0, 105.0, 200.0, 380.0, 750.0, 1_400.0, 2_600.0, 4_200.0, 6_500.0, 10_000.0,
            15_000.0,
        ];
        let gains = [
            4.0, 2.5, 1.8, -1.5, -2.2, -0.8, 1.2, 2.8, -3.5, 1.5, -2.0, 1.0,
        ];
        let mut bands = Vec::with_capacity(MAX_HEADPHONE_EQ_BANDS);
        for idx in 0..MAX_HEADPHONE_EQ_BANDS {
            let kind = match idx {
                0 => HeadphoneFilterKind::LowShelf,
                11 => HeadphoneFilterKind::HighShelf,
                _ => HeadphoneFilterKind::Peak,
            };
            bands.push(HeadphoneEqBandRow {
                band_index: (idx + 1) as u8,
                kind,
                freq_hz: freqs[idx],
                gain_db: gains[idx],
                q: 0.8 + (idx as f32) * 0.18,
                enabled: idx != 5,
            });
        }
        Self {
            theme_id: DawThemeId::Dark,
            profiles: (0..4)
                .map(|idx| HeadphoneProfileOption {
                    id: format!("profile-{idx}"),
                    model_name: format!("监听耳机校准档 {}", idx + 1),
                })
                .collect(),
            active_profile_index: 0,
            target_curve: HeadphoneTargetCurveKind::HarmanOverEar,
            preamp_db: -5.4,
            headroom_db: 1.1,
            bypass: false,
            ab_slot_b: true,
            selected_band: 2,
            bands,
        }
    }

    #[must_use]
    pub fn empty_bands_fixture() -> Self {
        Self {
            theme_id: DawThemeId::Light,
            profiles: Vec::new(),
            active_profile_index: 0,
            target_curve: HeadphoneTargetCurveKind::StudioFlat,
            preamp_db: 0.0,
            headroom_db: 6.0,
            bypass: false,
            ab_slot_b: false,
            selected_band: 0,
            bands: Vec::new(),
        }
    }

    #[must_use]
    pub fn active_profile_name(&self) -> &str {
        self.profiles
            .get(self.active_profile_index)
            .map_or("默认监听耳机档案", |p| p.model_name.as_str())
    }

    #[must_use]
    pub fn enabled_band_count(&self) -> usize {
        self.bands.iter().filter(|b| b.enabled).count()
    }

    #[must_use]
    pub fn headroom_severity(&self) -> HeadroomSeverity {
        if !self.headroom_db.is_finite() || self.headroom_db < CRITICAL_HEADROOM_DB {
            HeadroomSeverity::Critical
        } else if self.headroom_db < LOW_HEADROOM_WARN_DB {
            HeadroomSeverity::Warning
        } else {
            HeadroomSeverity::Safe
        }
    }

    #[must_use]
    pub fn recompute_safe_preamp_db(&self) -> f32 {
        if self.bypass {
            return 0.0;
        }
        let max_boost = self
            .bands
            .iter()
            .filter(|b| b.enabled && b.gain_db.is_finite())
            .fold(0.0_f32, |acc, b| acc.max(b.gain_db));
        (-max_boost).clamp(MIN_SAFE_PREAMP_DB, 0.0)
    }

    #[must_use]
    pub fn sample_target_curve(&self) -> Vec<(f32, f32)> {
        let mut pts = Vec::with_capacity(CURVE_SAMPLE_COUNT);
        let log_min = MIN_CURVE_FREQ_HZ.ln();
        let log_max = MAX_CURVE_FREQ_HZ.ln();
        for idx in 0..CURVE_SAMPLE_COUNT {
            let t = idx as f32 / (CURVE_SAMPLE_COUNT - 1) as f32;
            let freq = (log_min + t * (log_max - log_min)).exp();
            let db = match self.target_curve {
                HeadphoneTargetCurveKind::StudioFlat => 0.0,
                HeadphoneTargetCurveKind::HarmanOverEar => {
                    let bass = 4.5 * (-((freq / 75.0).ln() / 0.85).powi(2)).exp();
                    let pinna = 2.8 * (-((freq / 3_100.0).ln() / 0.65).powi(2)).exp();
                    let tilt = -0.6 * (freq / 1_000.0).ln().clamp(-2.5, 2.5);
                    (bass + pinna + tilt - 1.2).clamp(MIN_CURVE_DB, MAX_CURVE_DB)
                }
                HeadphoneTargetCurveKind::DiffuseField => {
                    let rise = 3.2 * (-((freq / 2_800.0).ln() / 0.72).powi(2)).exp();
                    let rolloff = -0.9 * (freq / 1_200.0).ln().max(0.0);
                    (rise + rolloff).clamp(MIN_CURVE_DB, MAX_CURVE_DB)
                }
                HeadphoneTargetCurveKind::Custom => {
                    let shelf = 2.0 * (-((freq / 120.0).ln() / 0.9).powi(2)).exp();
                    (shelf - 0.5).clamp(MIN_CURVE_DB, MAX_CURVE_DB)
                }
            };
            pts.push((freq, db));
        }
        pts
    }

    #[must_use]
    pub fn sample_response_curve(&self) -> Vec<(f32, f32)> {
        let mut pts = Vec::with_capacity(CURVE_SAMPLE_COUNT);
        let log_min = MIN_CURVE_FREQ_HZ.ln();
        let log_max = MAX_CURVE_FREQ_HZ.ln();
        let slot_offset = if self.ab_slot_b { 0.85 } else { 1.0 };

        for idx in 0..CURVE_SAMPLE_COUNT {
            let t = idx as f32 / (CURVE_SAMPLE_COUNT - 1) as f32;
            let freq = (log_min + t * (log_max - log_min)).exp();
            let mut db = if self.bypass { 0.0 } else { self.preamp_db };

            if !self.bypass {
                let log_f = freq.ln();
                for band in self.bands.iter().take(MAX_HEADPHONE_EQ_BANDS) {
                    if !band.enabled || !band.freq_hz.is_finite() || !band.gain_db.is_finite() {
                        continue;
                    }
                    let center = band.freq_hz.clamp(MIN_CURVE_FREQ_HZ, MAX_CURVE_FREQ_HZ);
                    let q = if band.q.is_finite() {
                        band.q.clamp(0.1, 20.0)
                    } else {
                        1.0
                    };
                    let dist = log_f - center.ln();
                    let gain = band.gain_db * slot_offset;
                    let contrib = match band.kind {
                        HeadphoneFilterKind::Peak => {
                            let width = (1.0 / q).clamp(0.08, 2.2);
                            gain * (-(dist / width).powi(2)).exp()
                        }
                        HeadphoneFilterKind::LowShelf => {
                            let s = (-dist * 2.2 * q.sqrt()).clamp(-12.0, 12.0);
                            gain / (1.0 + (-s).exp())
                        }
                        HeadphoneFilterKind::HighShelf => {
                            let s = (dist * 2.2 * q.sqrt()).clamp(-12.0, 12.0);
                            gain / (1.0 + (-s).exp())
                        }
                        HeadphoneFilterKind::LowPass => {
                            if dist > 0.0 {
                                -12.0 * dist
                            } else {
                                0.0
                            }
                        }
                        HeadphoneFilterKind::HighPass => {
                            if dist < 0.0 {
                                12.0 * dist
                            } else {
                                0.0
                            }
                        }
                    };
                    db += contrib;
                }
            }

            let clamped = if db.is_finite() {
                db.clamp(MIN_CURVE_DB, MAX_CURVE_DB)
            } else {
                0.0
            };
            pts.push((freq, clamped));
        }
        pts
    }
}

pub fn apply_headphone_hud_action(
    state: &mut HeadphoneProfileHudState,
    action: HeadphoneHudAction,
) -> bool {
    match action {
        HeadphoneHudAction::SelectProfile(index) => {
            if index < state.profiles.len() && state.active_profile_index != index {
                state.active_profile_index = index;
                true
            } else {
                false
            }
        }
        HeadphoneHudAction::SelectBand(index) => {
            if index < state.bands.len() && state.selected_band != index {
                state.selected_band = index;
                true
            } else {
                false
            }
        }
        HeadphoneHudAction::ToggleBandEnabled(index) => {
            if let Some(band) = state.bands.get_mut(index) {
                band.enabled = !band.enabled;
                state.preamp_db = state.recompute_safe_preamp_db();
                true
            } else {
                false
            }
        }
        HeadphoneHudAction::SetBandGainDb { index, gain_db } => {
            if !gain_db.is_finite() {
                return false;
            }
            if let Some(band) = state.bands.get_mut(index) {
                let next = gain_db.clamp(-18.0, 9.0);
                if (band.gain_db - next).abs() > 1.0e-4 {
                    band.gain_db = next;
                    state.preamp_db = state.recompute_safe_preamp_db();
                    true
                } else {
                    false
                }
            } else {
                false
            }
        }
        HeadphoneHudAction::ToggleBypass => {
            state.bypass = !state.bypass;
            true
        }
        HeadphoneHudAction::ToggleAbSlot => {
            state.ab_slot_b = !state.ab_slot_b;
            true
        }
        HeadphoneHudAction::CycleTargetCurve => {
            state.target_curve = state.target_curve.next();
            true
        }
        HeadphoneHudAction::SetTheme(theme_id) => {
            if state.theme_id != theme_id {
                state.theme_id = theme_id;
                true
            } else {
                false
            }
        }
        HeadphoneHudAction::ResetProfile => {
            let theme = state.theme_id;
            *state = HeadphoneProfileHudState::default_reference();
            state.theme_id = theme;
            true
        }
    }
}
