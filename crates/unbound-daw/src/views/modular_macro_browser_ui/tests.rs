use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};

use crate::views::modular_macro_browser_ui::copy::{
    UI_COPY_CATALOG, format_added_feedback, format_checksum_readout, format_diff_counts,
    format_diff_header, format_located_route, format_macro_slot_title, format_match_count,
    format_module_meta, format_percent, format_range_span, format_route_summary,
    format_signed_depth,
};
use crate::views::modular_macro_browser_ui::{
    BROWSER_PANEL_MAX_PRIMITIVES, DIFF_PANEL_MAX_PRIMITIVES, HEADER_BAR_MAX_PRIMITIVES,
    KEY_MODULAR_MACRO_BROWSER_CANVAS, KEY_MODULAR_MACRO_BROWSER_ROOT, MACRO_PANEL_MAX_PRIMITIVES,
    MODULAR_MACRO_BROWSER_MAX_PRIMITIVES, MODULAR_PATCHBAY_BUDGET_PRIMITIVES,
    MODULAR_STUDIO_COMBINED_MAX_PRIMITIVES, MacroCurveMode, ModularMacroBrowserAction,
    ModularMacroBrowserColors, ModularMacroBrowserLayoutMetrics, ModularMacroBrowserState,
    ModularMacroBrowserView, ModuleCategory, PresetIntegrityStatus, ROUTING_PANEL_MAX_PRIMITIVES,
    apply_modular_macro_browser_action, build_modular_macro_browser_commands,
    build_modular_macro_browser_view, compute_fnv1a_64, hit_test_action,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

struct ModularMacroBrowserTestApp {
    state: ModularMacroBrowserState,
    width: f32,
    height: f32,
}

impl ModularMacroBrowserTestApp {
    fn new(state: ModularMacroBrowserState, width: f32, height: f32) -> Self {
        Self {
            state,
            width,
            height,
        }
    }
}

impl Application for ModularMacroBrowserTestApp {
    type State = ModularMacroBrowserState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<ModularMacroBrowserAction>(ctx) {
            apply_modular_macro_browser_action(state, &action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let _ =
            build_modular_macro_browser_view(state, Vec2::new(self.width, self.height), builder);
    }
}

fn panel_source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir
        .join("src")
        .join("views")
        .join("modular_macro_browser_ui");
    let mut files = Vec::new();
    for entry in fs::read_dir(&dir).expect("read modular macro browser ui dir") {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|s| s.to_str()) == Some("rs") {
            files.push(path);
        }
    }
    files.sort();
    files
}

#[test]
fn source_hygiene_guard() {
    let files = panel_source_files();
    assert_eq!(files.len(), 6);
    let line_comment = concat!("/", "/");
    let block_comment = concat!("/", "*");
    let unsafe_kw = concat!("un", "safe ");
    let extern_kw = concat!("ex", "tern ");
    let hash_map = concat!("Hash", "Map");
    let hash_set = concat!("Hash", "Set");
    let unwrap_call = concat!(".un", "wrap(");
    let expect_call = concat!(".ex", "pect(");
    let panic_macro = concat!("pa", "nic!(");
    let todo_macro = concat!("to", "do!(");
    let unimpl_macro = concat!("unimple", "mented!(");
    let hardcoded_rgba = concat!("Draw2d", "Color::", "Rgba");
    let hardcoded_from_rgba = concat!("Draw2d", "Color::", "from_rgba");
    let hardcoded_rgba8 = concat!("Rgba8", "::", "new(");

    for path in files {
        let content = fs::read_to_string(&path).expect("read source");
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        assert!(
            !content.contains(line_comment),
            "line comment found in {file_name}"
        );
        assert!(
            !content.contains(block_comment),
            "block comment found in {file_name}"
        );
        assert!(
            !content.contains(unsafe_kw),
            "forbidden kw u found in {file_name}"
        );
        assert!(
            !content.contains(extern_kw),
            "forbidden kw e found in {file_name}"
        );
        assert!(
            !content.contains(hash_map),
            "forbidden map found in {file_name}"
        );
        assert!(
            !content.contains(hash_set),
            "forbidden set found in {file_name}"
        );
        assert!(
            !content.contains(hardcoded_rgba),
            "hardcoded rgba found in {file_name}"
        );
        assert!(
            !content.contains(hardcoded_from_rgba),
            "hardcoded from_rgba found in {file_name}"
        );
        assert!(
            !content.contains(hardcoded_rgba8),
            "hardcoded rgba8 constructor found in {file_name}"
        );
        if file_name != "tests.rs" {
            assert!(
                !content.contains(unwrap_call),
                "unwrap found in {file_name}"
            );
            assert!(
                !content.contains(expect_call),
                "expect found in {file_name}"
            );
            assert!(!content.contains(panic_macro), "panic found in {file_name}");
            assert!(!content.contains(todo_macro), "todo found in {file_name}");
            assert!(
                !content.contains(unimpl_macro),
                "unimplemented found in {file_name}"
            );
        }
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let forbidden_jargon = [
        "MODULAR-W1",
        "MODULAR-W2",
        "MODULAR-W3",
        "MODULAR-W4",
        "MODULAR-W5",
        "Draw2d",
        "ViewBuilder",
        "BTreeMap",
        "BTreeSet",
        "NaN",
        "RFC",
        "ADR",
        "JSON",
        "CSV",
        "DSP",
        "OffscreenTestHarness",
        "StudioThemeTokens",
        "Rgba",
        "FNV-1a",
        "VCO",
        "VCF",
        "LFO",
        "VCA",
        "CV",
        "Diff",
        "HP",
    ];
    let mut seen = BTreeSet::new();
    for &entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)),
            "copy must contain Simplified Chinese: {entry}"
        );
        for term in forbidden_jargon {
            assert!(
                !entry.contains(term),
                "forbidden jargon `{term}` in copy: {entry}"
            );
        }
        seen.insert(entry);
    }
    assert_eq!(seen.len(), UI_COPY_CATALOG.len());

    assert_eq!(format_module_meta(12, 3, 2), "12 单位宽 · 3 入 / 2 出");
    assert_eq!(format_match_count(4, 9), "匹配 4/9 项");
    assert_eq!(format_macro_slot_title(0, "截止频率"), "宏 1 · 截止频率");
    assert_eq!(format_percent(0.64), "64%");
    assert_eq!(format_percent(f32::NAN), "0%");
    assert_eq!(format_range_span(0.15, 0.92), "15% – 92%");
    assert_eq!(format_signed_depth(0.68), "+68%");
    assert_eq!(format_signed_depth(-0.42), "-42%");
    assert_eq!(format_route_summary(5, 2), "共 5 条路由 · 反馈环 2 处");
    assert_eq!(
        format_checksum_readout(0x0123_4567_89AB_CDEF),
        "摘要 0123456789ABCDEF"
    );
    assert_eq!(format_diff_header("基线三", "快照四"), "基线三 → 快照四");
    assert_eq!(format_diff_counts(2, 2, 2), "模块 2 · 跳线 2 · 宏 2");
    assert_eq!(
        format_added_feedback("双核锯齿振荡器"),
        "已请求加入机架：双核锯齿振荡器"
    );
    assert_eq!(
        format_located_route("梯形滤波", "双核振荡"),
        "已定位连线：梯形滤波 → 双核振荡"
    );
}

#[test]
fn modular_macro_browser_all_four_themes_contrast_audit() {
    for theme_id in DawThemeId::ALL {
        let colors = ModularMacroBrowserColors::for_theme(theme_id);
        assert_eq!(colors.theme_id, theme_id);

        let min_text_ratio = if theme_id == DawThemeId::HighContrast {
            7.0
        } else {
            4.5
        };
        assert!(contrast_ratio(colors.text_primary, colors.canvas_bg) >= min_text_ratio);
        assert!(contrast_ratio(colors.text_primary, colors.panel_bg) >= min_text_ratio);
        assert!(contrast_ratio(colors.text_primary, colors.card_bg) >= min_text_ratio);
        assert!(contrast_ratio(colors.text_primary, colors.overlay_bg) >= min_text_ratio);
        assert!(contrast_ratio(colors.lcd_digits, colors.lcd_bg) >= 4.5);
        assert!(contrast_ratio(colors.text_on_accent, colors.accent_primary) >= 3.0);

        let mut distinct = BTreeSet::new();
        for cat in ModuleCategory::FIVE_GROUPS {
            let c = colors.category_accent(cat);
            distinct.insert((c.r, c.g, c.b));
        }
        assert!(distinct.len() >= 4);
    }

    for legacy_id in [
        StudioThemeId::MidnightStudio,
        StudioThemeId::WarmAnalog,
        StudioThemeId::DaylightHighContrast,
    ] {
        let bridged = ModularMacroBrowserColors::for_studio_theme(legacy_id);
        assert!(contrast_ratio(bridged.text_primary, bridged.card_bg) >= 4.5);
    }
}

#[test]
fn modular_macro_browser_full_load_primitive_budget_four_themes_dual_res() {
    const {
        assert!(MODULAR_STUDIO_COMBINED_MAX_PRIMITIVES <= 2400);
        assert!(
            MODULAR_MACRO_BROWSER_MAX_PRIMITIVES + MODULAR_PATCHBAY_BUDGET_PRIMITIVES
                <= MODULAR_STUDIO_COMBINED_MAX_PRIMITIVES
        );
    }

    for theme_id in DawThemeId::ALL {
        let theme = StudioThemeTokens::for_theme(theme_id);
        let state = ModularMacroBrowserState::demo_full_load(theme_id);
        for (w, h) in [(1280.0f32, 800.0f32), (1024.0f32, 720.0f32)] {
            let mut cmds = Vec::new();
            let stats = ModularMacroBrowserView::render_with_stats(
                &mut cmds,
                Rect::new(0.0, 0.0, w, h),
                theme,
                &state,
            );
            assert!(stats.header_primitives <= HEADER_BAR_MAX_PRIMITIVES);
            assert!(stats.browser_primitives <= BROWSER_PANEL_MAX_PRIMITIVES);
            assert!(stats.macro_primitives <= MACRO_PANEL_MAX_PRIMITIVES);
            assert!(stats.routing_primitives <= ROUTING_PANEL_MAX_PRIMITIVES);
            assert!(stats.diff_primitives <= DIFF_PANEL_MAX_PRIMITIVES);
            assert!(stats.total_primitives <= MODULAR_MACRO_BROWSER_MAX_PRIMITIVES);
            assert_eq!(stats.total_primitives, cmds.len());
            assert!(
                stats.total_primitives + MODULAR_PATCHBAY_BUDGET_PRIMITIVES
                    <= MODULAR_STUDIO_COMBINED_MAX_PRIMITIVES
            );

            let via_fn = build_modular_macro_browser_commands(&state, Vec2::new(w, h), theme_id);
            assert_eq!(via_fn.len(), cmds.len());
        }
    }
}

#[test]
fn modular_macro_browser_interactions_and_state_transitions() {
    let mut state = ModularMacroBrowserState::demo_full_load(DawThemeId::Dark);
    let initial_digest = state.diff_summary.computed_checksum;
    assert_eq!(state.diff_summary.integrity, PresetIntegrityStatus::Valid);
    assert_eq!(initial_digest, state.diff_summary.expected_checksum);
    assert_eq!(compute_fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);

    for cat in ModuleCategory::FIVE_GROUPS {
        apply_modular_macro_browser_action(
            &mut state,
            &ModularMacroBrowserAction::SelectCategory(cat),
        );
        let filtered = state.filtered_catalog();
        assert!(!filtered.is_empty());
        assert!(filtered.iter().all(|m| m.category == cat));
    }

    apply_modular_macro_browser_action(
        &mut state,
        &ModularMacroBrowserAction::SelectCategory(ModuleCategory::All),
    );
    apply_modular_macro_browser_action(
        &mut state,
        &ModularMacroBrowserAction::SetSearchQuery(String::from("梯形")),
    );
    let filtered = state.filtered_catalog();
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].id, "mod_vcf_ladder");

    apply_modular_macro_browser_action(&mut state, &ModularMacroBrowserAction::ClearSearchQuery);
    assert_eq!(state.filtered_catalog().len(), state.catalog.len());

    apply_modular_macro_browser_action(
        &mut state,
        &ModularMacroBrowserAction::AddModuleToRack {
            module_id: String::from("mod_vco_dual"),
        },
    );
    assert_eq!(state.pending_add_module_id.as_deref(), Some("mod_vco_dual"));

    apply_modular_macro_browser_action(&mut state, &ModularMacroBrowserAction::SelectMacroSlot(2));
    assert_eq!(state.selected_macro, 2);

    apply_modular_macro_browser_action(
        &mut state,
        &ModularMacroBrowserAction::SetMacroRange {
            slot_index: 2,
            min_norm: 0.80,
            max_norm: 0.20,
        },
    );
    assert!((state.macros[2].min_norm - 0.20).abs() < 1e-6);
    assert!((state.macros[2].max_norm - 0.80).abs() < 1e-6);

    apply_modular_macro_browser_action(
        &mut state,
        &ModularMacroBrowserAction::SetMacroValue {
            slot_index: 2,
            value_norm: 0.50,
        },
    );
    apply_modular_macro_browser_action(
        &mut state,
        &ModularMacroBrowserAction::SetMacroCurve {
            slot_index: 2,
            curve: MacroCurveMode::Linear,
        },
    );
    assert!((state.macros[2].mapped_output() - 0.50).abs() < 1e-5);
    apply_modular_macro_browser_action(&mut state, &ModularMacroBrowserAction::CycleMacroCurve(2));
    assert_eq!(state.macros[2].curve, MacroCurveMode::Exponential);
    assert!((state.macros[2].mapped_output() - 0.35).abs() < 1e-5);
    apply_modular_macro_browser_action(&mut state, &ModularMacroBrowserAction::CycleMacroCurve(2));
    assert_eq!(state.macros[2].curve, MacroCurveMode::Logarithmic);
    assert!(state.macros[2].mapped_output() > 0.60);
    assert_eq!(
        state.diff_summary.integrity,
        PresetIntegrityStatus::Modified
    );

    apply_modular_macro_browser_action(
        &mut state,
        &ModularMacroBrowserAction::BindMacroTarget {
            slot_index: 7,
            module_name: String::from("混音工具"),
            param_name: String::from("总线电平"),
        },
    );
    assert_eq!(
        state.macros[7].target_display().as_deref(),
        Some("混音工具 · 总线电平")
    );

    assert_eq!(state.feedback_route_count(), 2);
    apply_modular_macro_browser_action(
        &mut state,
        &ModularMacroBrowserAction::LocateRoute {
            route_id: String::from("route_feedback_03"),
        },
    );
    assert_eq!(
        state.highlighted_route_id.as_deref(),
        Some("route_feedback_03")
    );

    let was_muted = state.routes[0].muted;
    apply_modular_macro_browser_action(
        &mut state,
        &ModularMacroBrowserAction::ToggleRouteMute {
            route_id: String::from("route_01"),
        },
    );
    assert_eq!(state.routes[0].muted, !was_muted);

    apply_modular_macro_browser_action(
        &mut state,
        &ModularMacroBrowserAction::SetIntegrityStatus(PresetIntegrityStatus::Corrupted),
    );
    assert_eq!(
        state.diff_summary.integrity,
        PresetIntegrityStatus::Corrupted
    );
    assert_ne!(
        state.diff_summary.expected_checksum,
        state.diff_summary.computed_checksum
    );

    apply_modular_macro_browser_action(&mut state, &ModularMacroBrowserAction::ReverifyChecksum);
    assert_eq!(state.diff_summary.integrity, PresetIntegrityStatus::Valid);
    assert_eq!(
        state.diff_summary.expected_checksum,
        state.diff_summary.computed_checksum
    );

    let rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
    let layout = ModularMacroBrowserLayoutMetrics::compute(rect);
    let cat_center = Vec2::new(
        layout.category_tab_rects[1].origin.x + 10.0,
        layout.category_tab_rects[1].origin.y + 10.0,
    );
    assert_eq!(
        hit_test_action(&state, rect, cat_center),
        Some(ModularMacroBrowserAction::SelectCategory(
            ModuleCategory::Oscillator
        ))
    );
    let curve_center = Vec2::new(
        layout.macro_curve_badge_rects[0].origin.x + 10.0,
        layout.macro_curve_badge_rects[0].origin.y + 8.0,
    );
    assert_eq!(
        hit_test_action(&state, rect, curve_center),
        Some(ModularMacroBrowserAction::CycleMacroCurve(0))
    );
    let reverify_center = Vec2::new(
        layout.reverify_btn_rect.origin.x + 10.0,
        layout.reverify_btn_rect.origin.y + 10.0,
    );
    assert_eq!(
        hit_test_action(&state, rect, reverify_center),
        Some(ModularMacroBrowserAction::ReverifyChecksum)
    );
}

#[test]
fn modular_macro_browser_offscreen_render_four_themes_visual_acceptance() {
    let capture_dir = std::env::var_os("MODULAR_MACRO_BROWSER_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create modular macro browser capture dir");
    }

    let cases = [
        (
            "modular_macro_browser_dark_1280x800",
            DawThemeId::Dark,
            ModularMacroBrowserState::demo_full_load(DawThemeId::Dark),
        ),
        (
            "modular_macro_browser_light_1280x800",
            DawThemeId::Light,
            ModularMacroBrowserState::demo_full_load(DawThemeId::Light),
        ),
        (
            "modular_macro_browser_warm_analog_1280x800",
            DawThemeId::WarmAnalog,
            ModularMacroBrowserState::demo_modified_preset(DawThemeId::WarmAnalog),
        ),
        (
            "modular_macro_browser_high_contrast_1280x800",
            DawThemeId::HighContrast,
            ModularMacroBrowserState::demo_corrupted_preset(DawThemeId::HighContrast),
        ),
    ];

    let width = 1280u32;
    let height = 800u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let mut rendered = Vec::new();

    for (name, theme_id, state) in cases {
        let app = ModularMacroBrowserTestApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render modular macro browser frame");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_MODULAR_MACRO_BROWSER_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_MODULAR_MACRO_BROWSER_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save modular macro browser png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[2], full_rect, 4) > 0.10);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.10);
    }
}
