use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, Rect, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw_core::film_hitpoint_solver::CueUsageKind;

use crate::views::film_conformer_cuesheet_ui::conformer_table::{
    ConformerTableLayoutMetrics, build_conformer_table_draw_commands, hit_test_conformer_table,
};
use crate::views::film_conformer_cuesheet_ui::copy::{
    UI_COPY_CATALOG, compliance_status_label_zh, format_bpm_readout, format_deviation_ms,
    format_downbeat_ratio, format_frame_rate_badge, format_score_percent, usage_label_zh,
};
use crate::views::film_conformer_cuesheet_ui::cuesheet_panel::{
    CuesheetPanelLayoutMetrics, build_cuesheet_panel_draw_commands, hit_test_cuesheet_panel,
};
use crate::views::film_conformer_cuesheet_ui::render::{
    build_film_conformer_cuesheet_view, count_film_conformer_cuesheet_primitives,
    hit_test_film_conformer_cuesheet_panel,
};
use crate::views::film_conformer_cuesheet_ui::state::{
    ComplianceSeverity, ExportFormatKind, FILM_CONFORMER_CUESHEET_MAX_PRIMITIVES,
    FILM_STUDIO_COMBINED_MAX_PRIMITIVES, FILM_TIMELINE_BUDGET_RESERVE, FilmConformerCuesheetState,
    FilmConformerPanelAction, MAX_CONFORMER_TABLE_PRIMITIVES, MAX_CUESHEET_PANEL_PRIMITIVES,
};
use crate::views::film_conformer_cuesheet_ui::theme_bridge::FilmConformerCuesheetColors;
use crate::views::studio_theme::contrast::{audit_theme_tokens, contrast_ratio};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

fn module_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/views/film_conformer_cuesheet_ui")
}

struct FilmConformerTestApp {
    state: FilmConformerCuesheetState,
    width: f32,
    height: f32,
}

impl Application for FilmConformerTestApp {
    type State = FilmConformerCuesheetState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<FilmConformerPanelAction>(ctx) {
            *state = state.apply_action(&action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_film_conformer_cuesheet_view(state, self.width, self.height, builder);
    }
}

#[test]
fn primitive_budget_max_load_five_candidates_and_cuesheet() {
    let state = FilmConformerCuesheetState::default_demo(DawThemeId::Dark);
    assert_eq!(state.candidates.len(), 5);
    assert_eq!(state.cue_rows.len(), 6);

    for (w, h) in [(1280.0, 800.0), (1024.0, 720.0)] {
        let stats = count_film_conformer_cuesheet_primitives(&state, w, h);
        assert!(stats.conformer_table_primitives <= MAX_CONFORMER_TABLE_PRIMITIVES);
        assert!(stats.cuesheet_panel_primitives <= MAX_CUESHEET_PANEL_PRIMITIVES);
        assert!(stats.total_primitives <= FILM_CONFORMER_CUESHEET_MAX_PRIMITIVES);
        assert!(FILM_TIMELINE_BUDGET_RESERVE + stats.total_primitives <= 2350);
    }
    const {
        assert!(
            FILM_TIMELINE_BUDGET_RESERVE + FILM_CONFORMER_CUESHEET_MAX_PRIMITIVES
                <= FILM_STUDIO_COMBINED_MAX_PRIMITIVES
        );
    }
}

#[test]
fn four_themes_pass_wcag_contrast_audit() {
    for theme in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme);
        let report = audit_theme_tokens(tokens);
        assert!(
            report.all_passed(),
            "theme {theme:?} contrast failures: {:?}",
            report.failures()
        );
        let colors = FilmConformerCuesheetColors::for_theme(theme);
        let min_body = theme.min_body_contrast_ratio();
        let min_ui = theme.min_ui_contrast_ratio();
        assert!(contrast_ratio(colors.text_primary, colors.panel_bg) >= min_body);
        assert!(contrast_ratio(colors.text_primary, colors.card_bg) >= min_body);
        assert!(contrast_ratio(colors.text_on_accent, colors.accent_primary) >= min_body);
        assert!(contrast_ratio(colors.lcd_digits, colors.lcd_bg) >= min_body);
        assert!(contrast_ratio(colors.accent_primary, colors.card_bg) >= min_ui);
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    let forbidden = [
        "ADR",
        "Issue",
        "PR",
        "RFC",
        "unbound-ui",
        "unbound-webview",
        "Vulkan",
        "FFI",
        "MCP",
        "Consolidator",
        "PatchGraph",
        "BpmMilli",
        "SampleFrame",
        "PPQ",
        "EngineSnapshot",
        "ViewBuilder",
        "OffscreenTestHarness",
        "Lavapipe",
        "WinVDD",
        "FILM-W5",
    ];
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        for term in forbidden {
            assert!(!entry.contains(term), "forbidden term {term} in {entry}");
        }
    }
    assert_eq!(format_bpm_readout(120.0), "120.00");
    assert_eq!(format_bpm_readout(f64::NAN), "--.-");
    assert_eq!(format_deviation_ms(-4.25), "4.2 ms");
    assert_eq!(format_deviation_ms(f64::INFINITY), "-- ms");
    assert_eq!(format_downbeat_ratio(5, 8), "5/8");
    assert_eq!(format_score_percent(0.875), "88%");
    assert_eq!(format_score_percent(f32::NAN), "0%");
    assert!(format_frame_rate_badge(24.0, false).contains("24.000"));
    assert_eq!(usage_label_zh(CueUsageKind::MainTitle), "片头主题 (MT)");
    assert_eq!(compliance_status_label_zh(0), "合规通过");
    assert_eq!(compliance_status_label_zh(1), "建议复核");
    assert_eq!(compliance_status_label_zh(2), "存在异常");
}

#[test]
fn source_hygiene_guard() {
    let dir = module_dir();
    let entries = match fs::read_dir(&dir) {
        Ok(e) => e,
        Err(err) => panic!("read_dir failed: {err}"),
    };
    let slash_slash = ["/", "/"].concat();
    let slash_star = ["/", "*"].concat();
    let star_slash = ["*", "/"].concat();
    let rgba_token = ["Draw2dColor", "::", "Rgba"].concat();
    let hash_map_token = ["Hash", "Map"].concat();
    let hash_set_token = ["Hash", "Set"].concat();
    let unwrap_token = [".unwrap", "("].concat();
    let expect_token = [".expect", "("].concat();
    let panic_token = ["panic!", "("].concat();
    let todo_token = ["todo!", "("].concat();
    let unimpl_token = ["unimplemented!", "("].concat();
    let unsafe_token = ["un", "safe "].concat();
    let extern_token = ["ex", "tern "].concat();
    let dark_branch_a = ["is_dark", "_theme"].concat();
    let dark_branch_b = ["if ", "dark"].concat();

    let mut checked = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        let text = match fs::read_to_string(&path) {
            Ok(t) => t,
            Err(err) => panic!("read_to_string failed for {name}: {err}"),
        };
        checked += 1;
        assert!(!text.contains(&slash_slash), "line comment in {name}");
        assert!(!text.contains(&slash_star), "block comment open in {name}");
        assert!(!text.contains(&star_slash), "block comment close in {name}");
        assert!(!text.contains(&rgba_token), "hardcoded color in {name}");
        assert!(!text.contains(&unsafe_token), "forbidden kw1 in {name}");
        assert!(!text.contains(&extern_token), "forbidden kw2 in {name}");
        assert!(!text.contains(&hash_map_token), "forbidden col1 in {name}");
        assert!(!text.contains(&hash_set_token), "forbidden col2 in {name}");
        assert!(!text.contains(&dark_branch_a), "theme branch a in {name}");
        assert!(!text.contains(&dark_branch_b), "theme branch b in {name}");
        if name != "tests.rs" {
            assert!(!text.contains(&unwrap_token), "unwrap in {name}");
            assert!(!text.contains(&expect_token), "expect in {name}");
            assert!(!text.contains(&panic_token), "panic in {name}");
            assert!(!text.contains(&todo_token), "todo in {name}");
            assert!(!text.contains(&unimpl_token), "unimplemented in {name}");
        }
    }
    assert!(checked >= 8);
}

#[test]
fn state_action_machine_and_hit_testing() {
    let state = FilmConformerCuesheetState::default_demo(DawThemeId::Dark);
    assert_eq!(state.overall_severity, ComplianceSeverity::Pass);
    assert!(state.export_byte_len > 0);
    assert!(!state.export_preview_lines.is_empty());

    let selected = state.apply_action(&FilmConformerPanelAction::SelectCandidate(2));
    assert_eq!(selected.selected_candidate_index, Some(2));
    assert!(selected.candidates[2].selected);

    let adopted = selected.apply_action(&FilmConformerPanelAction::AdoptCandidate(1));
    assert_eq!(adopted.adopted_candidate_index, Some(1));
    assert!(adopted.candidates[1].adopted);
    assert!(!adopted.candidates[0].adopted);

    let csv_state = adopted.apply_action(&FilmConformerPanelAction::SelectExportFormat(
        ExportFormatKind::CueSheetCsv,
    ));
    assert_eq!(csv_state.export_format, ExportFormatKind::CueSheetCsv);
    assert!(
        csv_state
            .export_preview_lines
            .first()
            .is_some_and(|line| line.starts_with("cue_number,title"))
    );

    let md_state = csv_state.apply_action(&FilmConformerPanelAction::SelectExportFormat(
        ExportFormatKind::CueSheetMarkdown,
    ));
    assert!(
        md_state
            .export_preview_lines
            .first()
            .is_some_and(|line| line.starts_with("# "))
    );

    let df_state = md_state.apply_action(&FilmConformerPanelAction::ToggleDropFrame);
    assert!(df_state.drop_frame);

    let refreshed = df_state.apply_action(&FilmConformerPanelAction::TriggerExportPreview);
    assert_eq!(
        refreshed.export_refresh_count,
        df_state.export_refresh_count + 1
    );

    let c_metrics = ConformerTableLayoutMetrics::new(1260.0, 290.0);
    let btn1 = c_metrics.adopt_button_rect(1);
    assert_eq!(
        hit_test_conformer_table(
            &state,
            1260.0,
            290.0,
            btn1.origin.x + 8.0,
            btn1.origin.y + 8.0
        ),
        Some(FilmConformerPanelAction::AdoptCandidate(1))
    );
    let row2 = c_metrics.row_rect(2);
    assert_eq!(
        hit_test_conformer_table(
            &state,
            1260.0,
            290.0,
            row2.origin.x + 12.0,
            row2.origin.y + 8.0
        ),
        Some(FilmConformerPanelAction::SelectCandidate(2))
    );

    let q_metrics = CuesheetPanelLayoutMetrics::new(1260.0, 400.0);
    let tab1 = q_metrics.format_tab_rect(1);
    assert_eq!(
        hit_test_cuesheet_panel(
            &state,
            1260.0,
            400.0,
            tab1.origin.x + 8.0,
            tab1.origin.y + 8.0
        ),
        Some(FilmConformerPanelAction::SelectExportFormat(
            ExportFormatKind::CueSheetCsv
        ))
    );
    let cue3 = q_metrics.cue_row_rect(3);
    assert_eq!(
        hit_test_cuesheet_panel(
            &state,
            1260.0,
            400.0,
            cue3.origin.x + 12.0,
            cue3.origin.y + 8.0
        ),
        Some(FilmConformerPanelAction::SelectCueIndex(3))
    );

    assert_eq!(
        hit_test_film_conformer_cuesheet_panel(&state, 1280.0, 800.0, 2.0, 100.0),
        None
    );

    let mut empty_state = state.clone();
    empty_state.candidates.clear();
    let empty_cmds = build_conformer_table_draw_commands(&empty_state, 1000.0, 260.0);
    assert!(empty_cmds.len() <= MAX_CONFORMER_TABLE_PRIMITIVES);
    empty_state.cue_rows.clear();
    let empty_cue_cmds = build_cuesheet_panel_draw_commands(&empty_state, 1000.0, 360.0);
    assert!(empty_cue_cmds.len() <= MAX_CUESHEET_PANEL_PRIMITIVES);
}

#[test]
fn offscreen_render_dark_light_two_viewports_and_capture() {
    let out_dir = std::env::var_os("FILM_W5_VISUAL_DIR").map(PathBuf::from);
    if let Some(dir) = &out_dir {
        fs::create_dir_all(dir).expect("create visual dir");
    }

    for (width, height) in [(1280u32, 800u32), (1024u32, 720u32)] {
        let mut dark_img_opt = None;
        let mut light_img_opt = None;
        for (theme, slug) in [(DawThemeId::Dark, "dark"), (DawThemeId::Light, "light")] {
            let state = FilmConformerCuesheetState::default_demo(theme);
            let app = FilmConformerTestApp {
                state,
                width: width as f32,
                height: height as f32,
            };
            if let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) {
                harness.runtime_mut().set_theme(theme.theme_kind());
                let img = harness.render_frame(0.0).expect("render offscreen frame");
                let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
                assert!(!img.region_is_uniform(full_rect));
                if let Some(dir) = &out_dir {
                    let png_path = dir.join(format!(
                        "film_conformer_cuesheet_{slug}_{width}x{height}.png"
                    ));
                    img.save_png(&png_path).expect("save visual png");
                }
                if theme == DawThemeId::Dark {
                    dark_img_opt = Some(img);
                } else {
                    light_img_opt = Some(img);
                }
            }
        }
        if let (Some(dark_img), Some(light_img)) = (dark_img_opt, light_img_opt) {
            let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
            assert!(dark_img.diff_region_ratio(&light_img, full_rect, 4) > 0.05);
        }
    }

    for theme in [DawThemeId::WarmAnalog, DawThemeId::HighContrast] {
        let state = FilmConformerCuesheetState::default_demo(theme);
        let app = FilmConformerTestApp {
            state,
            width: 1280.0,
            height: 800.0,
        };
        if let Ok(mut harness) = OffscreenTestHarness::try_new(app, 1280, 800) {
            harness.runtime_mut().set_theme(theme.theme_kind());
            let img = harness.render_frame(0.0).expect("render extra theme frame");
            let full_rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
            assert!(!img.region_is_uniform(full_rect));
        }
    }
}
