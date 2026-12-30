use std::collections::BTreeMap;

use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, SSOT_TRACK_SWATCH_COUNT, StudioThemeTokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum A11yContrastSlot {
    BorderSubtle,
    BorderDivider,
    BorderControl,
    BorderStrong,
    BorderFocusRing,
    TextDisabled,
    TextPrimary,
    TextSecondary,
    TrackLabel(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct A11yTokenOverride {
    pub theme_id: DawThemeId,
    pub border_subtle: Rgba8,
    pub border_divider: Rgba8,
    pub border_control: Rgba8,
    pub border_strong: Rgba8,
    pub border_focus_ring: Rgba8,
    pub text_disabled: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub track_labels: [Rgba8; SSOT_TRACK_SWATCH_COUNT],
}

#[derive(Debug, Clone, PartialEq)]
pub struct A11yContrastMatrixEntry {
    pub slot: A11yContrastSlot,
    pub surface_name: &'static str,
    pub foreground: Rgba8,
    pub background: Rgba8,
    pub ratio: f64,
    pub min_required: f64,
    pub passed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct A11yContrastMatrixReport {
    pub theme_id: DawThemeId,
    pub override_applied: bool,
    pub entries: Vec<A11yContrastMatrixEntry>,
    pub min_ratio_by_slot: BTreeMap<A11yContrastSlot, f64>,
}

impl A11yContrastMatrixReport {
    #[must_use]
    pub fn total_count(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub fn passed_count(&self) -> usize {
        self.entries.iter().filter(|entry| entry.passed).count()
    }

    #[must_use]
    pub fn failed_count(&self) -> usize {
        self.total_count().saturating_sub(self.passed_count())
    }

    #[must_use]
    pub fn all_passed(&self) -> bool {
        self.entries.iter().all(|entry| entry.passed)
    }

    #[must_use]
    pub fn failures(&self) -> Vec<&A11yContrastMatrixEntry> {
        self.entries.iter().filter(|entry| !entry.passed).collect()
    }
}

fn lerp_channel(from: u8, to: u8, t: f64) -> u8 {
    let f = f64::from(from);
    let target = f64::from(to);
    (f + (target - f) * t).round().clamp(0.0, 255.0) as u8
}

fn blend_toward(color: Rgba8, target: Rgba8, t: f64) -> Rgba8 {
    Rgba8::new(
        lerp_channel(color.r, target.r, t),
        lerp_channel(color.g, target.g, t),
        lerp_channel(color.b, target.b, t),
        color.a,
    )
}

fn min_contrast_over_surfaces(color: Rgba8, surfaces: &[Rgba8]) -> f64 {
    surfaces
        .iter()
        .map(|&bg| contrast_ratio(color, bg))
        .fold(f64::INFINITY, f64::min)
}

fn search_toward_pole(
    base: Rgba8,
    surfaces: &[Rgba8],
    min_ratio: f64,
    pole: Rgba8,
) -> (Rgba8, f64) {
    let target_with_margin = min_ratio + 0.08;
    let mut lo = 0.0_f64;
    let mut hi = 1.0_f64;
    let mut best = pole;
    let mut best_ratio = min_contrast_over_surfaces(pole, surfaces);

    for _ in 0..18 {
        let mid = 0.5 * (lo + hi);
        let candidate = blend_toward(base, pole, mid);
        let ratio = min_contrast_over_surfaces(candidate, surfaces);
        if ratio >= target_with_margin {
            best = candidate;
            best_ratio = ratio;
            hi = mid;
        } else {
            lo = mid;
        }
    }

    (best, best_ratio)
}

#[must_use]
pub fn adjust_color_for_surfaces(
    base: Rgba8,
    surfaces: &[Rgba8],
    min_ratio: f64,
    prefer_lighten: bool,
) -> Rgba8 {
    if min_contrast_over_surfaces(base, surfaces) >= min_ratio {
        return base;
    }

    let light_pole = Rgba8::rgb(255, 255, 255);
    let dark_pole = Rgba8::rgb(0, 0, 0);
    let (primary_pole, fallback_pole) = if prefer_lighten {
        (light_pole, dark_pole)
    } else {
        (dark_pole, light_pole)
    };

    let (primary_candidate, primary_ratio) =
        search_toward_pole(base, surfaces, min_ratio, primary_pole);
    if primary_ratio >= min_ratio {
        return primary_candidate;
    }

    let (fallback_candidate, fallback_ratio) =
        search_toward_pole(base, surfaces, min_ratio, fallback_pole);
    if fallback_ratio >= primary_ratio {
        fallback_candidate
    } else {
        primary_candidate
    }
}

#[must_use]
pub fn compute_a11y_token_override(theme_id: DawThemeId) -> A11yTokenOverride {
    let tokens = StudioThemeTokens::for_theme(theme_id);
    let surfaces = [
        tokens.surface.canvas,
        tokens.surface.panel,
        tokens.surface.card,
        tokens.surface.overlay,
    ];
    let prefer_lighten = theme_id.is_dark();
    let ui_min = theme_id.min_ui_contrast_ratio();
    let body_min = theme_id.min_body_contrast_ratio();

    let border_subtle =
        adjust_color_for_surfaces(tokens.border.subtle, &surfaces, ui_min, prefer_lighten);
    let border_divider =
        adjust_color_for_surfaces(tokens.border.divider, &surfaces, ui_min, prefer_lighten);
    let border_control = adjust_color_for_surfaces(
        tokens.border.control_border,
        &surfaces,
        ui_min,
        prefer_lighten,
    );
    let border_strong =
        adjust_color_for_surfaces(tokens.border.strong, &surfaces, ui_min, prefer_lighten);
    let border_focus_ring =
        adjust_color_for_surfaces(tokens.border.focus_ring, &surfaces, ui_min, prefer_lighten);
    let text_disabled =
        adjust_color_for_surfaces(tokens.text.disabled, &surfaces, body_min, prefer_lighten);
    let text_primary =
        adjust_color_for_surfaces(tokens.text.primary, &surfaces, body_min, prefer_lighten);
    let text_secondary =
        adjust_color_for_surfaces(tokens.text.secondary, &surfaces, body_min, prefer_lighten);

    let mut track_labels = [tokens.text.primary; SSOT_TRACK_SWATCH_COUNT];
    for (idx, swatch) in tokens.tracks.iter().enumerate() {
        let label_prefers_light = contrast_ratio(Rgba8::rgb(255, 255, 255), swatch.fill)
            >= contrast_ratio(Rgba8::rgb(0, 0, 0), swatch.fill);
        track_labels[idx] = adjust_color_for_surfaces(
            swatch.label_on_fill,
            &[swatch.fill],
            body_min,
            label_prefers_light,
        );
    }

    A11yTokenOverride {
        theme_id,
        border_subtle,
        border_divider,
        border_control,
        border_strong,
        border_focus_ring,
        text_disabled,
        text_primary,
        text_secondary,
        track_labels,
    }
}

#[must_use]
pub fn apply_token_override(
    tokens: &StudioThemeTokens,
    override_table: &A11yTokenOverride,
) -> StudioThemeTokens {
    let mut patched = *tokens;
    patched.border.subtle = override_table.border_subtle;
    patched.border.divider = override_table.border_divider;
    patched.border.control_border = override_table.border_control;
    patched.border.strong = override_table.border_strong;
    patched.border.focus_ring = override_table.border_focus_ring;
    patched.text.disabled = override_table.text_disabled;
    patched.text.primary = override_table.text_primary;
    patched.text.secondary = override_table.text_secondary;
    for (idx, swatch) in patched.tracks.iter_mut().enumerate() {
        swatch.label_on_fill = override_table.track_labels[idx];
    }
    patched
}

#[must_use]
pub fn audit_contrast_matrix(
    theme_id: DawThemeId,
    apply_override: bool,
) -> A11yContrastMatrixReport {
    let base_tokens = StudioThemeTokens::for_theme(theme_id);
    let effective = if apply_override {
        let override_table = compute_a11y_token_override(theme_id);
        apply_token_override(base_tokens, &override_table)
    } else {
        *base_tokens
    };

    let ui_min = theme_id.min_ui_contrast_ratio();
    let body_min = theme_id.min_body_contrast_ratio();

    let surfaces = [
        ("画布底层", effective.surface.canvas),
        ("面板背景", effective.surface.panel),
        ("卡片表面", effective.surface.card),
        ("浮层表面", effective.surface.overlay),
    ];

    let mut entries = Vec::with_capacity(48);
    let mut min_ratio_by_slot: BTreeMap<A11yContrastSlot, f64> = BTreeMap::new();

    let mut record = |slot: A11yContrastSlot,
                      surface_name: &'static str,
                      fg: Rgba8,
                      bg: Rgba8,
                      min_required: f64| {
        let ratio = contrast_ratio(fg, bg);
        min_ratio_by_slot
            .entry(slot)
            .and_modify(|current| {
                if ratio < *current {
                    *current = ratio;
                }
            })
            .or_insert(ratio);
        entries.push(A11yContrastMatrixEntry {
            slot,
            surface_name,
            foreground: fg,
            background: bg,
            ratio,
            min_required,
            passed: ratio >= min_required,
        });
    };

    for (surface_name, bg) in surfaces {
        record(
            A11yContrastSlot::BorderSubtle,
            surface_name,
            effective.border.subtle,
            bg,
            ui_min,
        );
        record(
            A11yContrastSlot::BorderDivider,
            surface_name,
            effective.border.divider,
            bg,
            ui_min,
        );
        record(
            A11yContrastSlot::BorderControl,
            surface_name,
            effective.border.control_border,
            bg,
            ui_min,
        );
        record(
            A11yContrastSlot::BorderStrong,
            surface_name,
            effective.border.strong,
            bg,
            ui_min,
        );
        record(
            A11yContrastSlot::BorderFocusRing,
            surface_name,
            effective.border.focus_ring,
            bg,
            ui_min,
        );
        record(
            A11yContrastSlot::TextDisabled,
            surface_name,
            effective.text.disabled,
            bg,
            body_min,
        );
        record(
            A11yContrastSlot::TextPrimary,
            surface_name,
            effective.text.primary,
            bg,
            body_min,
        );
        record(
            A11yContrastSlot::TextSecondary,
            surface_name,
            effective.text.secondary,
            bg,
            body_min,
        );
    }

    for (idx, swatch) in effective.tracks.iter().enumerate() {
        record(
            A11yContrastSlot::TrackLabel(idx),
            swatch.name,
            swatch.label_on_fill,
            swatch.fill,
            body_min,
        );
    }

    A11yContrastMatrixReport {
        theme_id,
        override_applied: apply_override,
        entries,
        min_ratio_by_slot,
    }
}
