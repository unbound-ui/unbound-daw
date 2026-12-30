use unbound_ui::math::Rect;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::ssot::DawThemeId;

use super::copy::{UI_COPY_CATALOG, lookup_copy};
use super::render::ForensicWatermarkHudView;
use super::state::{
    FORENSIC_HUD_MAX_PRIMITIVES, FORENSIC_SCORE_HISTORY_LEN, ForensicIntegrityTier,
    ForensicWatermarkHudState,
};

fn sample_locked_state() -> ForensicWatermarkHudState {
    let mut scores = [0.0f32; FORENSIC_SCORE_HISTORY_LEN];
    for (idx, slot) in scores.iter_mut().enumerate() {
        *slot = (0.45 + idx as f32 * 0.017).clamp(0.0, 0.99);
    }
    ForensicWatermarkHudState {
        frame_locked: true,
        confidence_ratio: 0.94,
        estimated_snr_db: 31.5,
        bit_error_rate: 0.008,
        matched_isrc: Some("CN-A01-26-00042".to_owned()),
        recent_scores: scores,
    }
}

fn assert_no_rgba_colors(cmds: &[Draw2dCommand]) {
    for cmd in cmds {
        match cmd {
            Draw2dCommand::Rect { fill, stroke, .. }
            | Draw2dCommand::RoundedRect { fill, stroke, .. }
            | Draw2dCommand::Circle { fill, stroke, .. } => {
                assert!(matches!(fill, Draw2dColor::Token(_)));
                assert!(matches!(stroke, Draw2dColor::Token(_)));
            }
            Draw2dCommand::Line { color, .. }
            | Draw2dCommand::Polyline { color, .. }
            | Draw2dCommand::Glyph { color, .. }
            | Draw2dCommand::Text { color, .. } => {
                assert!(matches!(color, Draw2dColor::Token(_)));
            }
            Draw2dCommand::SolidRectRgba { .. }
            | Draw2dCommand::SolidRectRgbaRadii { .. }
            | Draw2dCommand::FillPolygon { .. }
            | Draw2dCommand::GradientRect { .. }
            | Draw2dCommand::CheckerboardRect { .. } => {
                let forbidden_rgba_cmd = true;
                assert!(!forbidden_rgba_cmd);
            }
            Draw2dCommand::ExternalImage { .. } | Draw2dCommand::AssetImage { .. } => {}
        }
    }
}

fn contains_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
}

#[test]
fn render_all_four_themes_within_budget_and_no_rgba() {
    let state = sample_locked_state();
    let bounds = Rect::new(0.0, 0.0, 720.0, 420.0);

    for theme_id in DawThemeId::ALL {
        let mut cmds = Vec::new();
        let count = ForensicWatermarkHudView::render(&state, theme_id, bounds, &mut cmds);
        assert!(count > 0);
        assert_eq!(count, cmds.len());
        assert!(count <= FORENSIC_HUD_MAX_PRIMITIVES);
        assert_no_rgba_colors(&cmds);
    }
}

#[test]
fn render_unlocked_and_degenerate_bounds_are_safe() {
    let unlocked = ForensicWatermarkHudState {
        frame_locked: false,
        confidence_ratio: f32::NAN,
        estimated_snr_db: f32::INFINITY,
        bit_error_rate: -0.5,
        matched_isrc: None,
        recent_scores: [f32::NAN; FORENSIC_SCORE_HISTORY_LEN],
    };

    assert_eq!(unlocked.clamped_confidence(), 0.0);
    assert_eq!(unlocked.clamped_snr_db(), 0.0);
    assert_eq!(unlocked.clamped_ber(), 0.0);
    assert_eq!(unlocked.integrity_tier(), ForensicIntegrityTier::Pending);

    let mut empty_cmds = Vec::new();
    let zero_count = ForensicWatermarkHudView::render(
        &unlocked,
        DawThemeId::Dark,
        Rect::new(0.0, 0.0, 0.0, 0.0),
        &mut empty_cmds,
    );
    assert_eq!(zero_count, 0);
    assert!(empty_cmds.is_empty());

    let mut cmds = Vec::new();
    let count = ForensicWatermarkHudView::render(
        &unlocked,
        DawThemeId::HighContrast,
        Rect::new(12.0, 12.0, 560.0, 320.0),
        &mut cmds,
    );
    assert!(count > 0 && count <= FORENSIC_HUD_MAX_PRIMITIVES);
    assert_no_rgba_colors(&cmds);
}

#[test]
fn integrity_tier_transitions() {
    let verified = sample_locked_state();
    assert_eq!(verified.integrity_tier(), ForensicIntegrityTier::Verified);

    let warning = ForensicWatermarkHudState {
        frame_locked: false,
        confidence_ratio: 0.72,
        estimated_snr_db: 22.0,
        bit_error_rate: 0.05,
        matched_isrc: Some("CN-A01-26-00042".to_owned()),
        recent_scores: [0.72; FORENSIC_SCORE_HISTORY_LEN],
    };
    assert_eq!(warning.integrity_tier(), ForensicIntegrityTier::Warning);

    let pending = ForensicWatermarkHudState::default();
    assert_eq!(pending.integrity_tier(), ForensicIntegrityTier::Pending);
}

#[test]
fn ui_copy_catalog_is_simplified_chinese_and_clean() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let traditional_only = ['權', '鑑', '證', '測', '頻', '誤', '碼', '鎖', '態', '號', '導', '請', '動'];
    let forbidden_dev_tokens = ["ADR-", "RFC", "PR#", "crates/", ".rs", "TODO", "FIXME"];

    for &(key, value) in UI_COPY_CATALOG {
        assert!(!key.is_empty());
        assert!(!value.is_empty());
        assert!(contains_cjk(value));
        assert_eq!(lookup_copy(key), value);
        for ch in traditional_only {
            assert!(!value.contains(ch));
        }
        for token in forbidden_dev_tokens {
            assert!(!value.contains(token));
        }
    }
}
