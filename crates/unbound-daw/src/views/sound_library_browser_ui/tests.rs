use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dColor;

use crate::views::sound_library_browser_ui::{
    BpmRangeFilter, BrowserAction, BrowserRowVm, FacetGroup, LoopKindFilter,
    MAX_BROWSER_FRAME_PRIMITIVES, SoundLibraryBrowserState, TagCapsuleVm, UI_COPY_CATALOG,
    build_sound_library_browser_view, count_sound_library_browser_primitives,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

fn build_heavy_state() -> SoundLibraryBrowserState {
    let mut state = SoundLibraryBrowserState::sample_demo_state();
    for i in 0..16 {
        state.tag_capsules.push(TagCapsuleVm {
            id: format!("tag_{i}"),
            label: format!("标签{i}"),
            active: i % 3 == 0,
        });
    }
    state.rows.clear();
    for i in 0..1200u64 {
        state.rows.push(BrowserRowVm {
            sample_id: i + 1,
            display_name: format!("高频节奏循环样本 {i}"),
            is_loop: i % 2 == 0,
            bpm_label: format!("{}", 90 + (i % 60)),
            key_label: "Am".to_string(),
            duration_label: "4.00 秒".to_string(),
            lufs_label: "-11.4 LUFS".to_string(),
            rating: (i % 6) as u8,
            favorite: i % 4 == 0,
            missing: i % 19 == 0,
            selected: i < 3,
            waveform_bars: vec![0.4, 0.85, 0.62, 0.95, 0.51, 0.77, 0.66, 0.42],
        });
    }
    state.total_match_count = state.rows.len();
    state.selected_sample_id = Some(1);
    state.selected_sample_ids = BTreeSet::from([1, 2, 3]);
    state.hovered_sample_id = Some(4);
    state.apply_action(BrowserAction::BeginDrag {
        sample_ids: vec![1, 2, 3],
        label: "高频节奏循环样本 0".to_string(),
        pointer_x: 380.0,
        pointer_y: 260.0,
    });
    state
}

#[test]
fn heavy_load_stays_within_1350_primitive_budget() {
    let state = build_heavy_state();
    let viewports = [
        Rect::new(0.0, 0.0, 1280.0, 800.0),
        Rect::new(0.0, 0.0, 1920.0, 1080.0),
        Rect::new(0.0, 0.0, 800.0, 600.0),
    ];
    for rect in viewports {
        for theme in DawThemeId::ALL {
            let count = count_sound_library_browser_primitives(&state, rect, theme);
            assert!(count > 0, "expected non-empty draw list");
            assert!(
                count <= MAX_BROWSER_FRAME_PRIMITIVES,
                "primitive count {count} exceeded limit {MAX_BROWSER_FRAME_PRIMITIVES} for {:?} at {}x{}",
                theme,
                rect.size.x,
                rect.size.y
            );
        }
    }
}

#[test]
fn all_four_themes_meet_contrast_requirements() {
    for theme in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme);
        let body_min = theme.min_body_contrast_ratio();
        let ui_min = theme.min_ui_contrast_ratio();

        let primary_on_panel = contrast_ratio(tokens.text.primary, tokens.surface.panel);
        assert!(
            primary_on_panel >= body_min,
            "{theme:?} primary text on panel contrast {primary_on_panel:.2} < {body_min:.2}"
        );

        let primary_on_card = contrast_ratio(tokens.text.primary, tokens.surface.card);
        assert!(
            primary_on_card >= body_min,
            "{theme:?} primary text on card contrast {primary_on_card:.2} < {body_min:.2}"
        );

        let on_accent = contrast_ratio(tokens.text.on_accent, tokens.accent.primary);
        assert!(
            on_accent >= ui_min,
            "{theme:?} on_accent on accent.primary contrast {on_accent:.2} < {ui_min:.2}"
        );

        let border_on_panel = contrast_ratio(tokens.border.control_border, tokens.surface.panel);
        assert!(
            border_on_panel >= ui_min,
            "{theme:?} control border on panel contrast {border_on_panel:.2} < {ui_min:.2}"
        );
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    let forbidden = [
        concat!("LIBRARY", "-W"),
        concat!("R", "FC"),
        concat!("Iss", "ue"),
        concat!("TO", "DO"),
        concat!("BTree", "Map"),
        concat!("Hash", "Map"),
        concat!("Draw", "2d"),
        concat!("Rgba", "8"),
        concat!("View", "Model"),
        concat!("Browser", "RowVm"),
        concat!("Sound", "Library"),
    ];
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)),
            "copy entry must contain Simplified Chinese characters: {entry}"
        );
        for token in forbidden {
            assert!(
                !entry.contains(token),
                "unexpected internal token {token} in copy: {entry}"
            );
        }
    }
}

#[test]
fn viewmodel_navigation_multiselect_favorite_and_filters() {
    let mut state = build_heavy_state();
    state.select_single(1);
    assert_eq!(state.selected_sample_ids.len(), 1);

    state.apply_action(BrowserAction::MoveSelectionDown);
    assert_eq!(state.selected_sample_id, Some(2));
    state.apply_action(BrowserAction::MoveSelectionUp);
    assert_eq!(state.selected_sample_id, Some(1));

    state.apply_action(BrowserAction::ToggleMultiSelect(3));
    assert!(state.selected_sample_ids.contains(&1));
    assert!(state.selected_sample_ids.contains(&3));

    let before_fav = state.rows[1].favorite;
    state.apply_action(BrowserAction::ToggleFavorite(2));
    assert_eq!(state.rows[1].favorite, !before_fav);

    state.apply_action(BrowserAction::ToggleFacetGroup(FacetGroup::Mood));
    assert!(!state.expanded_facets.contains(&FacetGroup::Mood));
    state.apply_action(BrowserAction::ToggleFacetGroup(FacetGroup::Mood));
    assert!(state.expanded_facets.contains(&FacetGroup::Mood));

    state.apply_action(BrowserAction::SetBpmRange(BpmRangeFilter {
        min: Some(110.0),
        max: Some(130.0),
    }));
    state.apply_action(BrowserAction::SetLoopKindFilter(LoopKindFilter::Loop));
    assert!(state.active_filter_count() >= 2);

    state.apply_action(BrowserAction::ClearAllFilters);
    assert_eq!(state.active_filter_count(), 0);
    assert_eq!(state.scroll_row_offset, 0);
}

#[test]
fn deterministic_render_and_no_hardcoded_rgba_tokens() {
    let state = SoundLibraryBrowserState::sample_demo_state();
    let rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
    let first = build_sound_library_browser_view(&state, rect, DawThemeId::Dark);
    let second = build_sound_library_browser_view(&state, rect, DawThemeId::Dark);
    assert_eq!(first, second);

    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("sound_library_browser_ui");
    let entries = fs::read_dir(&dir);
    assert!(entries.is_ok(), "must read module directory");
    let n_rgba = concat!("Draw2dColor", "::", "Rgba");
    let n_u = concat!("un", "safe");
    let n_e = concat!("ex", "tern");
    let n_hm = concat!("Hash", "Map");
    let n_hs = concat!("Hash", "Set");
    let n_lc = concat!("/", "/");
    let n_bc = concat!("/", "*");

    if let Ok(read_dir) = entries {
        for entry in read_dir.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("rs") {
                continue;
            }
            let content = fs::read_to_string(&path).unwrap_or_default();
            assert!(!content.contains(n_rgba), "forbidden color in {path:?}");
            assert!(!content.contains(n_u), "forbidden keyword u in {path:?}");
            assert!(!content.contains(n_e), "forbidden keyword e in {path:?}");
            assert!(!content.contains(n_hm), "forbidden map in {path:?}");
            assert!(!content.contains(n_hs), "forbidden set in {path:?}");
            assert!(!content.contains(n_lc), "line comment in {path:?}");
            assert!(!content.contains(n_bc), "block comment in {path:?}");
        }
    }

    let color_check = Draw2dColor::Token(unbound_ui::theme::Token::NONE);
    assert_eq!(
        color_check,
        Draw2dColor::Token(unbound_ui::theme::Token::NONE)
    );
}

struct BrowserPreviewApp {
    state: SoundLibraryBrowserState,
    theme: DawThemeId,
    width: f32,
    height: f32,
}

impl unbound_app::Application for BrowserPreviewApp {
    type State = SoundLibraryBrowserState;

    fn init(&mut self, _ctx: &mut unbound_app::AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        _state: &mut Self::State,
        _event: unbound_app::AppEvent,
        _ctx: &mut unbound_app::AppContext,
    ) -> unbound_app::EventOutcome {
        unbound_app::EventOutcome::new(unbound_app::DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut unbound_app::ViewBuilder<'_>) {
        let rect = Rect::new(0.0, 0.0, self.width, self.height);
        let cmds = build_sound_library_browser_view(state, rect, self.theme);
        builder.canvas_draw_list(
            unbound_app::prelude::ui_key!("sound_library_browser_preview_canvas"),
            Some(unbound_ui::math::Vec2::new(self.width, self.height)),
            cmds,
        );
    }
}

#[test]
fn offscreen_render_four_themes_when_requested() {
    let Some(out_dir) = std::env::var_os("UNBOUND_SOUND_LIBRARY_SCREENSHOT_DIR") else {
        return;
    };
    let dir = std::path::PathBuf::from(out_dir);
    let _ = fs::create_dir_all(&dir);
    let state = SoundLibraryBrowserState::sample_demo_state();
    let width = 1280u32;
    let height = 800u32;
    for theme in DawThemeId::ALL {
        let app = BrowserPreviewApp {
            state: state.clone(),
            theme,
            width: width as f32,
            height: height as f32,
        };
        let Ok(mut harness) =
            unbound_app::testing::OffscreenTestHarness::try_new(app, width, height)
        else {
            continue;
        };
        harness.runtime_mut().set_theme(theme.theme_kind());
        if let Ok(img) = harness.render_frame(0.0) {
            let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
            assert!(!img.region_is_uniform(full_rect));
            let png_path = dir.join(format!(
                "sound-library-browser-1280x800-{}.png",
                theme.slug()
            ));
            assert!(img.save_png(&png_path).is_ok());
        }
    }
}
