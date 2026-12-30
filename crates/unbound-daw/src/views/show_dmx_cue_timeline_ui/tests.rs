use unbound_ui::widgets::Draw2dColor;

use super::copy::UI_COPY_CATALOG;
use super::render::{
    SHOW_DMX_TIMELINE_PRIMITIVE_BUDGET, TimelineDrawOp, build_timeline_draw_plan,
    build_timeline_draw_plan_with_theme, estimate_timeline_primitives, resolve_timeline_theme,
};
use super::state::{CueTimelineRowVm, ShowDmxCueTimelineViewModel, clamp_unit};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

fn sample_row(idx: u32, is_active: bool, is_selected: bool) -> CueTimelineRowVm {
    CueTimelineRowVm {
        cue_id: idx + 1,
        number_label: format!("{}.0", idx + 1),
        name: format!("主舞台场景 {}", idx + 1),
        start_ratio: ((idx % 10) as f32) * 0.08,
        duration_ratio: 0.25,
        fade_in_ratio: 0.2,
        fade_out_ratio: 0.25,
        curve_label: UI_COPY_CATALOG.curve_s_curve,
        is_active,
        is_selected,
    }
}

fn sample_vm(count: usize) -> ShowDmxCueTimelineViewModel {
    let mut rows = Vec::with_capacity(count);
    let mut idx = 0;
    while idx < count {
        rows.push(sample_row(idx as u32, idx == 0, idx == 1));
        idx += 1;
    }
    ShowDmxCueTimelineViewModel {
        title: UI_COPY_CATALOG.panel_title.to_string(),
        playhead_ratio: 0.35,
        total_cues: count,
        rows,
    }
}

fn contains_cjk(text: &str) -> bool {
    text.chars().any(|ch| {
        let code = ch as u32;
        (0x4E00..=0x9FFF).contains(&code) || (0x3400..=0x4DBF).contains(&code)
    })
}

fn is_token_color(color: &Draw2dColor) -> bool {
    matches!(color, Draw2dColor::Token(_))
}

#[test]
fn primitive_budget_holds_across_viewports_and_row_counts() {
    let viewports = [
        (0.0, 0.0),
        (320.0, 120.0),
        (1280.0, 720.0),
        (3840.0, 2160.0),
        (f32::NAN, f32::INFINITY),
    ];
    let counts = [0usize, 1, 16, 107, 108, 500, 2000];

    for count in counts {
        let vm = sample_vm(count);
        let est = estimate_timeline_primitives(&vm);
        assert!(est <= SHOW_DMX_TIMELINE_PRIMITIVE_BUDGET);
        for (w, h) in viewports {
            let ops = build_timeline_draw_plan(&vm, w, h);
            assert!(ops.len() <= SHOW_DMX_TIMELINE_PRIMITIVE_BUDGET);
            assert!(!ops.is_empty());
        }
    }
}

#[test]
fn renders_all_four_daw_themes_with_token_colors_only() {
    let vm = sample_vm(6);
    let mut seen_canvas = Vec::new();
    for theme_id in DawThemeId::ALL {
        let expected_tokens = StudioThemeTokens::for_theme(theme_id);
        let palette = resolve_timeline_theme(theme_id);
        assert_eq!(palette.theme_id, theme_id);
        assert_eq!(palette.canvas_bg, expected_tokens.surface.canvas);
        assert_eq!(palette.accent_primary, expected_tokens.accent.primary);
        seen_canvas.push(palette.canvas_bg);

        let ops = build_timeline_draw_plan_with_theme(&vm, 1280.0, 720.0, theme_id);
        assert!(!ops.is_empty());
        assert!(ops.len() <= SHOW_DMX_TIMELINE_PRIMITIVE_BUDGET);

        for op in &ops {
            match op {
                TimelineDrawOp::Rect { fill, stroke, .. } => {
                    assert!(is_token_color(fill));
                    assert!(is_token_color(stroke));
                }
                TimelineDrawOp::Line { color, .. }
                | TimelineDrawOp::Polyline { color, .. }
                | TimelineDrawOp::Text { color, .. } => {
                    assert!(is_token_color(color));
                }
                TimelineDrawOp::Badge {
                    fill, text_color, ..
                } => {
                    assert!(is_token_color(fill));
                    assert!(is_token_color(text_color));
                }
            }
        }
    }
    assert_eq!(seen_canvas.len(), 4);
}

#[test]
fn ui_copy_catalog_is_simplified_chinese() {
    for entry in UI_COPY_CATALOG.all_entries() {
        assert!(!entry.trim().is_empty());
        assert!(contains_cjk(entry));
    }
}

#[test]
fn empty_state_renders_prompt_and_clamps_invalid_ratios() {
    let mut vm = ShowDmxCueTimelineViewModel::empty(String::new());
    vm.playhead_ratio = f32::NAN;
    let ops = build_timeline_draw_plan(&vm, 960.0, 480.0);
    assert!(ops.len() <= SHOW_DMX_TIMELINE_PRIMITIVE_BUDGET);
    assert!(ops.iter().any(|op| {
        matches!(op, TimelineDrawOp::Text { text, .. } if text == UI_COPY_CATALOG.empty_title)
    }));
    assert!(ops.iter().any(|op| {
        matches!(op, TimelineDrawOp::Text { text, .. } if text == UI_COPY_CATALOG.empty_hint)
    }));
    assert_eq!(clamp_unit(-0.5), 0.0);
    assert_eq!(clamp_unit(1.5), 1.0);
    assert_eq!(clamp_unit(f32::INFINITY), 0.0);
}
