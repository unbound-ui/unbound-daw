use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::views::a11y_visual_guard::contrast_matrix::adjust_color_for_surfaces;
use crate::views::a11y_visual_guard::copy::{
    COPY_METER_CLIP_LABEL, COPY_METER_CLIP_SHORT, COPY_METER_GREEN_LABEL, COPY_METER_GREEN_SHORT,
    COPY_METER_RED_LABEL, COPY_METER_RED_SHORT, COPY_METER_YELLOW_LABEL, COPY_METER_YELLOW_SHORT,
    COPY_TRACK_ARM_LABEL, COPY_TRACK_ARM_SHORT, COPY_TRACK_CLIP_LABEL, COPY_TRACK_CLIP_SHORT,
    COPY_TRACK_MUTE_LABEL, COPY_TRACK_MUTE_SHORT, COPY_TRACK_SHORT_TAGS, COPY_TRACK_SOLO_LABEL,
    COPY_TRACK_SOLO_SHORT,
};
use crate::views::a11y_visual_guard::cvd_sim::{CvdSimulationMode, delta_e_under_cvd};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, SSOT_TRACK_SWATCH_COUNT, StudioThemeTokens};

pub const METER_ADJACENT_MIN_DELTA_E: f64 = 18.0;
pub const STATUS_PAIR_MIN_DELTA_E: f64 = 20.0;
pub const TRACK_COLLISION_DELTA_E_THRESHOLD: f64 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NonColorPattern {
    Solid,
    HorizontalBars,
    DiagonalHatch,
    CrossHatch,
    Dotted,
    DoubleBorder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GeometryGlyph {
    Circle,
    Triangle,
    Diamond,
    Square,
    Cross,
    Ring,
    ChevronUp,
    AlertTriangle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RedundantVisualCue {
    pub pattern: NonColorPattern,
    pub glyph: GeometryGlyph,
    pub short_label: &'static str,
    pub accessible_name: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MeterSegmentRole {
    Green,
    Yellow,
    Red,
    Clip,
}

impl MeterSegmentRole {
    pub const ALL: [Self; 4] = [Self::Green, Self::Yellow, Self::Red, Self::Clip];

    #[must_use]
    pub const fn redundant_cue(self) -> RedundantVisualCue {
        match self {
            Self::Green => RedundantVisualCue {
                pattern: NonColorPattern::Solid,
                glyph: GeometryGlyph::Circle,
                short_label: COPY_METER_GREEN_SHORT,
                accessible_name: COPY_METER_GREEN_LABEL,
            },
            Self::Yellow => RedundantVisualCue {
                pattern: NonColorPattern::HorizontalBars,
                glyph: GeometryGlyph::Diamond,
                short_label: COPY_METER_YELLOW_SHORT,
                accessible_name: COPY_METER_YELLOW_LABEL,
            },
            Self::Red => RedundantVisualCue {
                pattern: NonColorPattern::DiagonalHatch,
                glyph: GeometryGlyph::Triangle,
                short_label: COPY_METER_RED_SHORT,
                accessible_name: COPY_METER_RED_LABEL,
            },
            Self::Clip => RedundantVisualCue {
                pattern: NonColorPattern::CrossHatch,
                glyph: GeometryGlyph::AlertTriangle,
                short_label: COPY_METER_CLIP_SHORT,
                accessible_name: COPY_METER_CLIP_LABEL,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrackControlRole {
    Mute,
    Solo,
    RecordArm,
    ClipWarning,
}

impl TrackControlRole {
    pub const ALL: [Self; 4] = [Self::Mute, Self::Solo, Self::RecordArm, Self::ClipWarning];

    #[must_use]
    pub const fn redundant_cue(self) -> RedundantVisualCue {
        match self {
            Self::Mute => RedundantVisualCue {
                pattern: NonColorPattern::HorizontalBars,
                glyph: GeometryGlyph::Square,
                short_label: COPY_TRACK_MUTE_SHORT,
                accessible_name: COPY_TRACK_MUTE_LABEL,
            },
            Self::Solo => RedundantVisualCue {
                pattern: NonColorPattern::DiagonalHatch,
                glyph: GeometryGlyph::Diamond,
                short_label: COPY_TRACK_SOLO_SHORT,
                accessible_name: COPY_TRACK_SOLO_LABEL,
            },
            Self::RecordArm => RedundantVisualCue {
                pattern: NonColorPattern::DoubleBorder,
                glyph: GeometryGlyph::Circle,
                short_label: COPY_TRACK_ARM_SHORT,
                accessible_name: COPY_TRACK_ARM_LABEL,
            },
            Self::ClipWarning => RedundantVisualCue {
                pattern: NonColorPattern::CrossHatch,
                glyph: GeometryGlyph::AlertTriangle,
                short_label: COPY_TRACK_CLIP_SHORT,
                accessible_name: COPY_TRACK_CLIP_LABEL,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SafeMeterPalette {
    pub track_bg: Rgba8,
    pub green: Rgba8,
    pub yellow: Rgba8,
    pub red: Rgba8,
    pub clip: Rgba8,
    pub peak_hold: Rgba8,
}

impl SafeMeterPalette {
    #[must_use]
    pub const fn color_for_role(self, role: MeterSegmentRole) -> Rgba8 {
        match role {
            MeterSegmentRole::Green => self.green,
            MeterSegmentRole::Yellow => self.yellow,
            MeterSegmentRole::Red => self.red,
            MeterSegmentRole::Clip => self.clip,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SafeStatusPalette {
    pub success: Rgba8,
    pub warning: Rgba8,
    pub error: Rgba8,
    pub collab_diff: Rgba8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SafeTrackSwatch {
    pub index: usize,
    pub name: &'static str,
    pub fill: Rgba8,
    pub accent_bar: Rgba8,
    pub border: Rgba8,
    pub label_on_fill: Rgba8,
    pub cue: RedundantVisualCue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SafePalette {
    pub theme_id: DawThemeId,
    pub cvd_safe_enabled: bool,
    pub meter: SafeMeterPalette,
    pub status: SafeStatusPalette,
    pub tracks: [SafeTrackSwatch; SSOT_TRACK_SWATCH_COUNT],
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeltaEPairCheck {
    pub pair_name: &'static str,
    pub first: Rgba8,
    pub second: Rgba8,
    pub delta_e: f64,
    pub min_required: f64,
    pub passed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CvdModeAuditSummary {
    pub mode: CvdSimulationMode,
    pub meter_checks: Vec<DeltaEPairCheck>,
    pub status_checks: Vec<DeltaEPairCheck>,
    pub min_meter_delta_e: f64,
    pub min_status_delta_e: f64,
    pub track_collision_pairs: usize,
    pub track_mean_delta_e: f64,
    pub meter_passed: bool,
    pub status_passed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CvdPaletteAuditReport {
    pub theme_id: DawThemeId,
    pub cvd_safe_enabled: bool,
    pub by_mode: BTreeMap<CvdSimulationMode, CvdModeAuditSummary>,
    pub min_meter_delta_e_across_cvd: f64,
    pub min_status_delta_e_across_cvd: f64,
    pub all_meter_passed: bool,
    pub all_status_passed: bool,
}

impl CvdPaletteAuditReport {
    #[must_use]
    pub const fn all_passed(&self) -> bool {
        self.all_meter_passed && self.all_status_passed
    }
}

const TRACK_PATTERNS: [NonColorPattern; SSOT_TRACK_SWATCH_COUNT] = [
    NonColorPattern::Solid,
    NonColorPattern::HorizontalBars,
    NonColorPattern::DiagonalHatch,
    NonColorPattern::CrossHatch,
    NonColorPattern::Dotted,
    NonColorPattern::DoubleBorder,
    NonColorPattern::Solid,
    NonColorPattern::HorizontalBars,
    NonColorPattern::DiagonalHatch,
    NonColorPattern::CrossHatch,
    NonColorPattern::Dotted,
    NonColorPattern::DoubleBorder,
];

const TRACK_GLYPHS: [GeometryGlyph; SSOT_TRACK_SWATCH_COUNT] = [
    GeometryGlyph::Circle,
    GeometryGlyph::Triangle,
    GeometryGlyph::Diamond,
    GeometryGlyph::Square,
    GeometryGlyph::Cross,
    GeometryGlyph::Ring,
    GeometryGlyph::ChevronUp,
    GeometryGlyph::AlertTriangle,
    GeometryGlyph::Circle,
    GeometryGlyph::Triangle,
    GeometryGlyph::Diamond,
    GeometryGlyph::Square,
];

fn mix_rgb(a: Rgba8, b: Rgba8, weight_b: f64) -> Rgba8 {
    let wb = weight_b.clamp(0.0, 1.0);
    let wa = 1.0 - wb;
    let r = (f64::from(a.r) * wa + f64::from(b.r) * wb)
        .round()
        .clamp(0.0, 255.0) as u8;
    let g = (f64::from(a.g) * wa + f64::from(b.g) * wb)
        .round()
        .clamp(0.0, 255.0) as u8;
    let bl = (f64::from(a.b) * wa + f64::from(b.b) * wb)
        .round()
        .clamp(0.0, 255.0) as u8;
    Rgba8::rgb(r, g, bl)
}

fn best_label_for_fill(fill: Rgba8, tokens: &StudioThemeTokens) -> Rgba8 {
    let body_min = tokens.id.min_body_contrast_ratio();
    let light_ink = Rgba8::rgb(252, 254, 255);
    let dark_ink = Rgba8::rgb(8, 12, 18);
    let prefer_light = contrast_ratio(light_ink, fill) >= contrast_ratio(dark_ink, fill);
    let base = if prefer_light { light_ink } else { dark_ink };
    adjust_color_for_surfaces(base, &[fill], body_min, prefer_light)
}

fn derive_safe_meter(tokens: &StudioThemeTokens) -> SafeMeterPalette {
    let track_bg = tokens.acoustic_meter.track_bg;
    let ui_min = tokens.id.min_ui_contrast_ratio();
    let prefer_lighten = tokens.id.is_dark();

    let (raw_green, raw_yellow, raw_red, raw_clip) = match tokens.id {
        DawThemeId::Dark | DawThemeId::WarmAnalog => (
            mix_rgb(tokens.acoustic_meter.green, Rgba8::rgb(0, 148, 255), 0.85),
            mix_rgb(tokens.acoustic_meter.yellow, Rgba8::rgb(255, 224, 68), 0.85),
            mix_rgb(tokens.acoustic_meter.red, Rgba8::rgb(214, 70, 48), 0.85),
            mix_rgb(tokens.acoustic_meter.clip, Rgba8::rgb(255, 228, 255), 0.88),
        ),
        DawThemeId::HighContrast => (
            mix_rgb(tokens.acoustic_meter.green, Rgba8::rgb(48, 198, 255), 0.85),
            mix_rgb(tokens.acoustic_meter.yellow, Rgba8::rgb(255, 246, 92), 0.90),
            mix_rgb(tokens.acoustic_meter.red, Rgba8::rgb(255, 118, 72), 0.85),
            mix_rgb(tokens.acoustic_meter.clip, Rgba8::rgb(255, 232, 255), 0.92),
        ),
        DawThemeId::Light => (
            mix_rgb(tokens.acoustic_meter.green, Rgba8::rgb(0, 96, 196), 0.88),
            mix_rgb(tokens.acoustic_meter.yellow, Rgba8::rgb(174, 118, 0), 0.88),
            mix_rgb(tokens.acoustic_meter.red, Rgba8::rgb(184, 24, 104), 0.88),
            mix_rgb(tokens.acoustic_meter.clip, Rgba8::rgb(32, 16, 54), 0.90),
        ),
    };

    SafeMeterPalette {
        track_bg,
        green: adjust_color_for_surfaces(raw_green, &[track_bg], ui_min, prefer_lighten),
        yellow: adjust_color_for_surfaces(raw_yellow, &[track_bg], ui_min, prefer_lighten),
        red: adjust_color_for_surfaces(raw_red, &[track_bg], ui_min, prefer_lighten),
        clip: adjust_color_for_surfaces(raw_clip, &[track_bg], ui_min, prefer_lighten),
        peak_hold: adjust_color_for_surfaces(
            tokens.acoustic_meter.peak_hold,
            &[track_bg],
            ui_min,
            prefer_lighten,
        ),
    }
}

fn derive_safe_status(tokens: &StudioThemeTokens) -> SafeStatusPalette {
    let card_bg = tokens.surface.card;
    let ui_min = tokens.id.min_ui_contrast_ratio();
    let prefer_lighten = tokens.id.is_dark();

    let (raw_success, raw_warning, raw_error) = match tokens.id {
        DawThemeId::Dark | DawThemeId::WarmAnalog => (
            mix_rgb(tokens.status.success, Rgba8::rgb(18, 176, 255), 0.88),
            mix_rgb(tokens.status.warning, Rgba8::rgb(255, 226, 72), 0.88),
            mix_rgb(tokens.status.error, Rgba8::rgb(228, 72, 128), 0.88),
        ),
        DawThemeId::HighContrast => (
            mix_rgb(tokens.status.success, Rgba8::rgb(64, 206, 255), 0.88),
            mix_rgb(tokens.status.warning, Rgba8::rgb(255, 246, 98), 0.90),
            mix_rgb(tokens.status.error, Rgba8::rgb(255, 114, 156), 0.88),
        ),
        DawThemeId::Light => (
            mix_rgb(tokens.status.success, Rgba8::rgb(0, 96, 198), 0.90),
            mix_rgb(tokens.status.warning, Rgba8::rgb(172, 116, 0), 0.90),
            mix_rgb(tokens.status.error, Rgba8::rgb(154, 18, 78), 0.90),
        ),
    };

    SafeStatusPalette {
        success: adjust_color_for_surfaces(raw_success, &[card_bg], ui_min, prefer_lighten),
        warning: adjust_color_for_surfaces(raw_warning, &[card_bg], ui_min, prefer_lighten),
        error: adjust_color_for_surfaces(raw_error, &[card_bg], ui_min, prefer_lighten),
        collab_diff: adjust_color_for_surfaces(
            tokens.status.collab_diff,
            &[card_bg],
            ui_min,
            prefer_lighten,
        ),
    }
}

const SAFE_TRACK_ANCHORS_DARK: [Rgba8; SSOT_TRACK_SWATCH_COUNT] = [
    Rgba8::rgb(0, 114, 178),
    Rgba8::rgb(230, 159, 0),
    Rgba8::rgb(86, 180, 233),
    Rgba8::rgb(204, 121, 167),
    Rgba8::rgb(213, 94, 0),
    Rgba8::rgb(0, 158, 115),
    Rgba8::rgb(240, 228, 66),
    Rgba8::rgb(112, 48, 160),
    Rgba8::rgb(34, 68, 118),
    Rgba8::rgb(168, 36, 62),
    Rgba8::rgb(186, 206, 224),
    Rgba8::rgb(118, 86, 44),
];

const SAFE_TRACK_ANCHORS_LIGHT: [Rgba8; SSOT_TRACK_SWATCH_COUNT] = [
    Rgba8::rgb(0, 92, 168),
    Rgba8::rgb(196, 126, 0),
    Rgba8::rgb(36, 148, 208),
    Rgba8::rgb(168, 72, 134),
    Rgba8::rgb(186, 66, 0),
    Rgba8::rgb(0, 128, 92),
    Rgba8::rgb(228, 208, 42),
    Rgba8::rgb(96, 36, 148),
    Rgba8::rgb(22, 48, 92),
    Rgba8::rgb(142, 18, 48),
    Rgba8::rgb(154, 178, 202),
    Rgba8::rgb(96, 64, 28),
];

fn derive_safe_tracks(tokens: &StudioThemeTokens) -> [SafeTrackSwatch; SSOT_TRACK_SWATCH_COUNT] {
    let anchors = if tokens.id.is_dark() {
        &SAFE_TRACK_ANCHORS_DARK
    } else {
        &SAFE_TRACK_ANCHORS_LIGHT
    };
    let body_min = tokens.id.min_body_contrast_ratio();
    let white = Rgba8::rgb(255, 255, 255);
    let black = Rgba8::rgb(0, 0, 0);

    std::array::from_fn(|idx| {
        let base = tokens.tracks[idx];
        let raw_fill = mix_rgb(base.fill, anchors[idx], 0.88);
        let fill = if contrast_ratio(white, raw_fill) >= contrast_ratio(black, raw_fill) {
            adjust_color_for_surfaces(raw_fill, &[white], body_min, false)
        } else {
            adjust_color_for_surfaces(raw_fill, &[black], body_min, true)
        };
        let label_on_fill = best_label_for_fill(fill, tokens);
        let border_prefer_light = tokens.id.is_dark();
        let border = adjust_color_for_surfaces(
            mix_rgb(fill, label_on_fill, 0.35),
            &[tokens.surface.canvas],
            tokens.id.min_ui_contrast_ratio(),
            border_prefer_light,
        );
        let accent_bar = mix_rgb(fill, label_on_fill, 0.22);

        SafeTrackSwatch {
            index: idx,
            name: base.name,
            fill,
            accent_bar,
            border,
            label_on_fill,
            cue: RedundantVisualCue {
                pattern: TRACK_PATTERNS[idx],
                glyph: TRACK_GLYPHS[idx],
                short_label: COPY_TRACK_SHORT_TAGS[idx],
                accessible_name: base.name,
            },
        }
    })
}

fn build_baseline_tracks(tokens: &StudioThemeTokens) -> [SafeTrackSwatch; SSOT_TRACK_SWATCH_COUNT] {
    std::array::from_fn(|idx| {
        let base = tokens.tracks[idx];
        SafeTrackSwatch {
            index: idx,
            name: base.name,
            fill: base.fill,
            accent_bar: base.accent_bar,
            border: base.border,
            label_on_fill: base.label_on_fill,
            cue: RedundantVisualCue {
                pattern: TRACK_PATTERNS[idx],
                glyph: TRACK_GLYPHS[idx],
                short_label: COPY_TRACK_SHORT_TAGS[idx],
                accessible_name: base.name,
            },
        }
    })
}

#[must_use]
pub fn build_safe_palette(theme_id: DawThemeId, cvd_safe_enabled: bool) -> SafePalette {
    let tokens = StudioThemeTokens::for_theme(theme_id);
    if !cvd_safe_enabled {
        return SafePalette {
            theme_id,
            cvd_safe_enabled: false,
            meter: SafeMeterPalette {
                track_bg: tokens.acoustic_meter.track_bg,
                green: tokens.acoustic_meter.green,
                yellow: tokens.acoustic_meter.yellow,
                red: tokens.acoustic_meter.red,
                clip: tokens.acoustic_meter.clip,
                peak_hold: tokens.acoustic_meter.peak_hold,
            },
            status: SafeStatusPalette {
                success: tokens.status.success,
                warning: tokens.status.warning,
                error: tokens.status.error,
                collab_diff: tokens.status.collab_diff,
            },
            tracks: build_baseline_tracks(tokens),
        };
    }

    SafePalette {
        theme_id,
        cvd_safe_enabled: true,
        meter: derive_safe_meter(tokens),
        status: derive_safe_status(tokens),
        tracks: derive_safe_tracks(tokens),
    }
}

fn check_pair(
    pair_name: &'static str,
    first: Rgba8,
    second: Rgba8,
    mode: CvdSimulationMode,
    min_required: f64,
) -> DeltaEPairCheck {
    let delta_e = delta_e_under_cvd(first, second, mode);
    DeltaEPairCheck {
        pair_name,
        first,
        second,
        delta_e,
        min_required,
        passed: delta_e >= min_required,
    }
}

#[must_use]
pub fn audit_safe_palette(palette: &SafePalette) -> CvdPaletteAuditReport {
    let mut by_mode: BTreeMap<CvdSimulationMode, CvdModeAuditSummary> = BTreeMap::new();
    let mut min_meter_cvd = f64::INFINITY;
    let mut min_status_cvd = f64::INFINITY;
    let mut all_meter_passed = true;
    let mut all_status_passed = true;

    for mode in CvdSimulationMode::CVD_ONLY {
        let meter_checks = vec![
            check_pair(
                "电平绿/黄",
                palette.meter.green,
                palette.meter.yellow,
                mode,
                METER_ADJACENT_MIN_DELTA_E,
            ),
            check_pair(
                "电平黄/红",
                palette.meter.yellow,
                palette.meter.red,
                mode,
                METER_ADJACENT_MIN_DELTA_E,
            ),
            check_pair(
                "电平红/削波",
                palette.meter.red,
                palette.meter.clip,
                mode,
                METER_ADJACENT_MIN_DELTA_E,
            ),
            check_pair(
                "电平绿/红",
                palette.meter.green,
                palette.meter.red,
                mode,
                METER_ADJACENT_MIN_DELTA_E,
            ),
        ];

        let status_checks = vec![
            check_pair(
                "状态成功/告警",
                palette.status.success,
                palette.status.warning,
                mode,
                STATUS_PAIR_MIN_DELTA_E,
            ),
            check_pair(
                "状态告警/错误",
                palette.status.warning,
                palette.status.error,
                mode,
                STATUS_PAIR_MIN_DELTA_E,
            ),
            check_pair(
                "状态成功/错误",
                palette.status.success,
                palette.status.error,
                mode,
                STATUS_PAIR_MIN_DELTA_E,
            ),
        ];

        let min_meter = meter_checks
            .iter()
            .map(|c| c.delta_e)
            .fold(f64::INFINITY, f64::min);
        let min_status = status_checks
            .iter()
            .map(|c| c.delta_e)
            .fold(f64::INFINITY, f64::min);
        let meter_ok = meter_checks.iter().all(|c| c.passed);
        let status_ok = status_checks.iter().all(|c| c.passed);

        if min_meter < min_meter_cvd {
            min_meter_cvd = min_meter;
        }
        if min_status < min_status_cvd {
            min_status_cvd = min_status;
        }
        if !meter_ok {
            all_meter_passed = false;
        }
        if !status_ok {
            all_status_passed = false;
        }

        let mut collision_pairs = 0usize;
        let mut pair_sum = 0.0_f64;
        let mut pair_count = 0usize;
        for i in 0..SSOT_TRACK_SWATCH_COUNT {
            for j in (i + 1)..SSOT_TRACK_SWATCH_COUNT {
                let de = delta_e_under_cvd(palette.tracks[i].fill, palette.tracks[j].fill, mode);
                pair_sum += de;
                pair_count += 1;
                if de < TRACK_COLLISION_DELTA_E_THRESHOLD {
                    collision_pairs += 1;
                }
            }
        }
        let mean_de = if pair_count == 0 {
            0.0
        } else {
            pair_sum / (pair_count as f64)
        };

        by_mode.insert(
            mode,
            CvdModeAuditSummary {
                mode,
                meter_checks,
                status_checks,
                min_meter_delta_e: min_meter,
                min_status_delta_e: min_status,
                track_collision_pairs: collision_pairs,
                track_mean_delta_e: mean_de,
                meter_passed: meter_ok,
                status_passed: status_ok,
            },
        );
    }

    CvdPaletteAuditReport {
        theme_id: palette.theme_id,
        cvd_safe_enabled: palette.cvd_safe_enabled,
        by_mode,
        min_meter_delta_e_across_cvd: min_meter_cvd,
        min_status_delta_e_across_cvd: min_status_cvd,
        all_meter_passed,
        all_status_passed,
    }
}
