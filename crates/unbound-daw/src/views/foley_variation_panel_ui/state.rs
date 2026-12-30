use crate::views::foley_variation_panel_ui::copy::{
    COPY_SLIDER_FILTER, COPY_SLIDER_GAIN, COPY_SLIDER_PITCH, COPY_SLIDER_TIME,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const FOLEY_VARIATION_PANEL_MAX_PRIMITIVES: usize = 1000;
pub const FOLEY_WORKBENCH_COMBINED_MAX_PRIMITIVES: usize = 2400;
pub const FOLEY_TIMELINE_BUDGET_RESERVE: usize = 1350;
pub const MAX_DISPLAYED_MATRIX_VARIATIONS: usize = 32;
pub const BATCH_COUNT_OPTIONS: [u16; 3] = [8, 16, 32];

#[derive(Debug, Clone, PartialEq)]
pub struct RangeSliderVm {
    pub min_norm: f32,
    pub max_norm: f32,
    pub enabled: bool,
    pub label_zh: &'static str,
    pub value_summary_zh: String,
}

impl RangeSliderVm {
    #[must_use]
    pub fn clamped_bounds(&self) -> (f32, f32) {
        let lo = if self.min_norm.is_finite() {
            self.min_norm.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let hi = if self.max_norm.is_finite() {
            self.max_norm.clamp(0.0, 1.0)
        } else {
            1.0
        };
        if lo <= hi { (lo, hi) } else { (hi, lo) }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VariationMatrixCellVm {
    pub variation_index: u16,
    pub filename_short: String,
    pub lufs_value: f32,
    pub true_peak_dbtp: f32,
    pub verdict_code: u8,
    pub is_playing: bool,
    pub selected: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FoleyVariationPanelState {
    pub theme_id: DawThemeId,
    pub selected_layer_label_zh: String,
    pub master_seed: u64,
    pub layer_seed_locked: bool,
    pub pitch_range: RangeSliderVm,
    pub gain_range: RangeSliderVm,
    pub time_range: RangeSliderVm,
    pub filter_range: RangeSliderVm,
    pub ucs_cat_id: String,
    pub ucs_category_label_zh: String,
    pub fx_name_preview: String,
    pub full_filename_preview: String,
    pub batch_count_option: u16,
    pub lufs_spread_lu: f32,
    pub max_true_peak_dbtp: f32,
    pub variations: Vec<VariationMatrixCellVm>,
}

impl Default for FoleyVariationPanelState {
    fn default() -> Self {
        let variations = (0u16..16)
            .map(|idx| VariationMatrixCellVm {
                variation_index: idx,
                filename_short: format!("v{:02}", idx + 1),
                lufs_value: -16.0 + (idx as f32 - 7.5) * 0.12,
                true_peak_dbtp: -1.4 + (idx % 4) as f32 * 0.1,
                verdict_code: if idx == 15 { 1 } else { 0 },
                is_playing: idx == 0,
                selected: idx == 0,
            })
            .collect();
        Self {
            theme_id: DawThemeId::Dark,
            selected_layer_label_zh: "起音瞬态".to_string(),
            master_seed: 0x000F_01E9_2026_0001,
            layer_seed_locked: false,
            pitch_range: RangeSliderVm {
                min_norm: 0.40,
                max_norm: 0.62,
                enabled: true,
                label_zh: COPY_SLIDER_PITCH,
                value_summary_zh: "-4.8 至 +5.8 半音".to_string(),
            },
            gain_range: RangeSliderVm {
                min_norm: 0.38,
                max_norm: 0.68,
                enabled: true,
                label_zh: COPY_SLIDER_GAIN,
                value_summary_zh: "-3.6 至 +2.4 分贝".to_string(),
            },
            time_range: RangeSliderVm {
                min_norm: 0.42,
                max_norm: 0.58,
                enabled: true,
                label_zh: COPY_SLIDER_TIME,
                value_summary_zh: "-6.4 至 +6.4 毫秒".to_string(),
            },
            filter_range: RangeSliderVm {
                min_norm: 0.35,
                max_norm: 0.66,
                enabled: true,
                label_zh: COPY_SLIDER_FILTER,
                value_summary_zh: "-0.9 至 +1.0 八度".to_string(),
            },
            ucs_cat_id: "WEAP".to_string(),
            ucs_category_label_zh: "武器".to_string(),
            fx_name_preview: "HeavyRifleShot".to_string(),
            full_filename_preview: "WEAP-HeavyRifleShot_UBD_FOLEY_v01.wav".to_string(),
            batch_count_option: 16,
            lufs_spread_lu: 1.8,
            max_true_peak_dbtp: -1.1,
            variations,
        }
    }
}

impl FoleyVariationPanelState {
    #[must_use]
    pub fn slider_by_slot(&self, slot: u8) -> &RangeSliderVm {
        match slot {
            0 => &self.pitch_range,
            1 => &self.gain_range,
            2 => &self.time_range,
            _ => &self.filter_range,
        }
    }

    #[must_use]
    pub fn normalized_batch_count(&self) -> u16 {
        match self.batch_count_option {
            8 => 8,
            16 => 16,
            _ => 32,
        }
    }

    #[must_use]
    pub fn visible_variation_count(&self) -> usize {
        self.variations
            .len()
            .min(MAX_DISPLAYED_MATRIX_VARIATIONS)
            .min(usize::from(self.normalized_batch_count()))
    }

    #[must_use]
    pub fn verdict_counts(&self) -> (usize, usize, usize) {
        let mut pass = 0usize;
        let mut warn = 0usize;
        let mut fail = 0usize;
        for cell in self.variations.iter().take(MAX_DISPLAYED_MATRIX_VARIATIONS) {
            match cell.verdict_code {
                0 => pass += 1,
                1 => warn += 1,
                _ => fail += 1,
            }
        }
        (pass, warn, fail)
    }

    #[must_use]
    pub fn apply_action(&self, action: &FoleyVariationPanelAction) -> Self {
        let mut next = self.clone();
        match action {
            FoleyVariationPanelAction::UpdateRangeSlider {
                param_slot,
                min_norm,
                max_norm,
            } => {
                let lo = min_norm.clamp(0.0, 1.0);
                let hi = max_norm.clamp(0.0, 1.0);
                let (lo, hi) = if lo <= hi { (lo, hi) } else { (hi, lo) };
                let target = match param_slot {
                    0 => &mut next.pitch_range,
                    1 => &mut next.gain_range,
                    2 => &mut next.time_range,
                    _ => &mut next.filter_range,
                };
                target.min_norm = lo;
                target.max_norm = hi;
            }
            FoleyVariationPanelAction::ToggleLayerSeedLock => {
                next.layer_seed_locked = !next.layer_seed_locked;
            }
            FoleyVariationPanelAction::RerollUnlockedVariations => {
                next.master_seed = next
                    .master_seed
                    .wrapping_add(0x9E37_79B9_7F4A_7C15)
                    .rotate_left(17);
            }
            FoleyVariationPanelAction::AuditionNextVariation => {
                if !next.variations.is_empty() {
                    let current = next
                        .variations
                        .iter()
                        .position(|c| c.is_playing)
                        .unwrap_or(0);
                    let target = (current + 1) % next.variations.len();
                    for (idx, cell) in next.variations.iter_mut().enumerate() {
                        cell.is_playing = idx == target;
                        cell.selected = idx == target;
                    }
                }
            }
            FoleyVariationPanelAction::AuditionVariationIndex(target_idx) => {
                for cell in &mut next.variations {
                    let active = cell.variation_index == *target_idx;
                    cell.is_playing = active;
                    cell.selected = active;
                }
            }
            FoleyVariationPanelAction::SelectUcsCategory(cat_id) => {
                next.ucs_cat_id = cat_id.clone();
                next.full_filename_preview = format!(
                    "{}-{}_UBD_FOLEY_v01.wav",
                    next.ucs_cat_id, next.fx_name_preview
                );
            }
            FoleyVariationPanelAction::SelectBatchCount(count) => {
                next.batch_count_option = match *count {
                    8 => 8,
                    16 => 16,
                    _ => 32,
                };
            }
            FoleyVariationPanelAction::TriggerBatchRenderExport => {}
        }
        next
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum FoleyVariationPanelAction {
    UpdateRangeSlider {
        param_slot: u8,
        min_norm: f32,
        max_norm: f32,
    },
    ToggleLayerSeedLock,
    RerollUnlockedVariations,
    AuditionNextVariation,
    AuditionVariationIndex(u16),
    SelectUcsCategory(String),
    SelectBatchCount(u16),
    TriggerBatchRenderExport,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FoleyVariationRenderStats {
    pub total_primitives: usize,
    pub randomizer_primitives: usize,
    pub ucs_selector_primitives: usize,
    pub matrix_primitives: usize,
}
