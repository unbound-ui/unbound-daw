use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::mastering_dashboard_ui::copy::{
    ALLOWED_AUDIO_UNITS, UI_COPY_CATALOG, format_correlation, format_db_value, format_dbtp_value,
    format_freq_tick, format_issue_count_header, format_loudness_target, format_lu_value,
    format_pass_rate_badge, format_percent, format_platform_targets, format_reference_label,
    format_width_percent,
};
use crate::views::mastering_dashboard_ui::{
    KEY_MASTERING_DASHBOARD_CANVAS, KEY_MASTERING_DASHBOARD_ROOT, MASTERING_ALBUM_BUDGET_REF,
    MASTERING_COMBINED_MAX_PRIMITIVES, MASTERING_DASHBOARD_MAX_PRIMITIVES,
    MAX_VISIBLE_QC_ISSUE_ROWS, MasteringDashboardColors, MasteringDashboardLayoutMetrics,
    MasteringDashboardUiAction, MasteringDashboardUiState, MasteringDashboardViewportMetrics,
    PLATFORM_CARD_COUNT, PlatformComplianceStatus, THIRD_OCTAVE_BAND_COUNT,
    apply_mastering_dashboard_action, build_mastering_dashboard_commands,
    build_mastering_dashboard_view, hit_test_mastering_dashboard,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;

struct MasteringDashboardTestApp {
    state: MasteringDashboardUiState,
    metrics: MasteringDashboardViewportMetrics,
}

impl MasteringDashboardTestApp {
    fn new(state: MasteringDashboardUiState, metrics: MasteringDashboardViewportMetrics) -> Self {
        Self { state, metrics }
    }
}

impl Application for MasteringDashboardTestApp {
    type State = MasteringDashboardUiState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<MasteringDashboardUiAction>(ctx) {
            apply_mastering_dashboard_action(state, &action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let _ = build_mastering_dashboard_view(state, self.metrics, builder);
    }
}

fn module_source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir
        .join("src")
        .join("views")
        .join("mastering_dashboard_ui");
    let mut files = Vec::new();
    for entry in fs::read_dir(&dir).expect("read mastering_dashboard_ui dir") {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|s| s.to_str()) == Some("rs") {
            files.push(path);
        }
    }
    files.sort();
    files
}

fn rect_center(rect: Rect) -> Vec2 {
    Vec2::new(
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    )
}

#[test]
fn full_load_primitive_budget_and_combined_limit() {
    let metrics = MasteringDashboardViewportMetrics {
        width_px: 1280.0,
        height_px: 800.0,
        scale_factor: 1.0,
    };
    for theme_id in DawThemeId::ALL {
        let state = MasteringDashboardUiState::full_load_fixture(theme_id);
        let (cmds, stats) = build_mastering_dashboard_commands(&state, metrics, theme_id);
        assert_eq!(cmds.len(), stats.primitive_count);
        assert_eq!(stats.drawn_bands, THIRD_OCTAVE_BAND_COUNT);
        assert_eq!(stats.drawn_issue_rows, MAX_VISIBLE_QC_ISSUE_ROWS);
        assert!(
            stats.primitive_count <= MASTERING_DASHBOARD_MAX_PRIMITIVES,
            "theme {:?} used {} primitives, exceeding limit {}",
            theme_id,
            stats.primitive_count,
            MASTERING_DASHBOARD_MAX_PRIMITIVES
        );
        assert!(
            stats.primitive_count + MASTERING_ALBUM_BUDGET_REF <= MASTERING_COMBINED_MAX_PRIMITIVES,
            "combined budget exceeded: {} + {} > {}",
            stats.primitive_count,
            MASTERING_ALBUM_BUDGET_REF,
            MASTERING_COMBINED_MAX_PRIMITIVES
        );
    }
}

#[test]
fn four_themes_render_and_wcag_contrast_compliance() {
    let metrics = MasteringDashboardViewportMetrics::default();
    for theme_id in DawThemeId::ALL {
        let colors = MasteringDashboardColors::for_theme(theme_id);
        let min_body = if theme_id == DawThemeId::HighContrast {
            7.0
        } else {
            4.5
        };

        let ratio_canvas = contrast_ratio(colors.text_primary, colors.canvas_bg);
        let ratio_panel = contrast_ratio(colors.text_primary, colors.panel_bg);
        let ratio_card = contrast_ratio(colors.text_primary, colors.card_bg);
        let ratio_plot = contrast_ratio(colors.text_primary, colors.plot_bg);

        assert!(
            ratio_canvas >= min_body,
            "theme {:?} canvas contrast {:.2} < {:.1}",
            theme_id,
            ratio_canvas,
            min_body
        );
        assert!(
            ratio_panel >= min_body,
            "theme {:?} panel contrast {:.2} < {:.1}",
            theme_id,
            ratio_panel,
            min_body
        );
        assert!(
            ratio_card >= min_body,
            "theme {:?} card contrast {:.2} < {:.1}",
            theme_id,
            ratio_card,
            min_body
        );
        assert!(
            ratio_plot >= min_body,
            "theme {:?} plot contrast {:.2} < {:.1}",
            theme_id,
            ratio_plot,
            min_body
        );

        let state = MasteringDashboardUiState::full_load_fixture(theme_id);
        let app = MasteringDashboardTestApp::new(state, metrics);
        if let Ok(mut harness) = OffscreenTestHarness::try_new(app, 1280, 760) {
            harness.runtime_mut().set_theme(theme_id.theme_kind());
            let img = harness.render_frame(0.0).expect("render dashboard frame");
            assert!(
                harness
                    .runtime_mut()
                    .widget_rect(KEY_MASTERING_DASHBOARD_ROOT)
                    .is_some()
            );
            assert!(
                harness
                    .runtime_mut()
                    .widget_rect(KEY_MASTERING_DASHBOARD_CANVAS)
                    .is_some()
            );
            assert!(!img.region_is_uniform(Rect::new(0.0, 0.0, 1280.0, 760.0)));
        }
    }
}

#[test]
fn narrow_viewport_responsive_zero_overflow() {
    let metrics = MasteringDashboardViewportMetrics {
        width_px: 1024.0,
        height_px: 720.0,
        scale_factor: 1.5,
    };
    let logical = metrics.logical_size();
    assert!((logical.x - 682.6667).abs() < 1.0);

    let state = MasteringDashboardUiState::full_load_fixture(DawThemeId::Dark);
    let root = Rect::new(0.0, 0.0, logical.x, logical.y);
    let layout = MasteringDashboardLayoutMetrics::compute(root, state.qc_issues.len());
    assert!(layout.compact);

    let (cmds, stats) = build_mastering_dashboard_commands(&state, metrics, DawThemeId::Dark);
    assert!(stats.primitive_count <= MASTERING_DASHBOARD_MAX_PRIMITIVES);
    assert_eq!(stats.drawn_bands, THIRD_OCTAVE_BAND_COUNT);

    let right_edge = logical.x + 2.0;
    for cmd in &cmds {
        if let Draw2dCommand::RoundedRect { rect, .. } = cmd {
            assert!(
                rect.origin.x >= -1.0 && rect.origin.x + rect.size.x <= right_edge,
                "horizontal overflow in narrow viewport: rect={:?}, logical_w={}",
                rect,
                logical.x
            );
        }
    }

    let app = MasteringDashboardTestApp::new(state, metrics);
    if let Ok(mut harness) = OffscreenTestHarness::try_new(app, 1024, 720) {
        harness
            .runtime_mut()
            .set_theme(DawThemeId::Dark.theme_kind());
        let _ = harness.render_frame(0.0).expect("render narrow frame");
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_MASTERING_DASHBOARD_CANVAS)
                .is_some()
        );
    }
}

#[test]
fn interactive_hit_testing_and_action_closure() {
    let metrics = MasteringDashboardViewportMetrics {
        width_px: 1280.0,
        height_px: 800.0,
        scale_factor: 1.0,
    };
    let mut state = MasteringDashboardUiState::full_load_fixture(DawThemeId::Dark);
    let layout = MasteringDashboardLayoutMetrics::compute(
        Rect::new(0.0, 0.0, 1280.0, 800.0),
        state.qc_issues.len(),
    );

    for idx in 0..PLATFORM_CARD_COUNT {
        let hit = hit_test_mastering_dashboard(
            &state,
            metrics,
            rect_center(layout.platform_card_rects[idx]),
        );
        assert_eq!(hit, Some(MasteringDashboardUiAction::SelectPlatform(idx)));
        if let Some(action) = hit {
            apply_mastering_dashboard_action(&mut state, &action);
        }
        assert_eq!(state.active_platform_index, idx);
    }

    let slider_mid = rect_center(layout.match_amount_slider_rect);
    let hit_slider = hit_test_mastering_dashboard(&state, metrics, slider_mid);
    match hit_slider {
        Some(MasteringDashboardUiAction::SetMatchAmount(val)) => {
            assert!((val - 0.5).abs() < 0.05);
            apply_mastering_dashboard_action(
                &mut state,
                &MasteringDashboardUiAction::SetMatchAmount(val),
            );
            assert!((state.match_amount - val).abs() < 1e-5);
        }
        other => panic!("expected SetMatchAmount, got {:?}", other),
    }

    let initial_match_on = state.match_eq_enabled;
    let hit_toggle_match =
        hit_test_mastering_dashboard(&state, metrics, rect_center(layout.toggle_match_btn));
    assert_eq!(
        hit_toggle_match,
        Some(MasteringDashboardUiAction::ToggleMatchEq)
    );
    apply_mastering_dashboard_action(&mut state, &MasteringDashboardUiAction::ToggleMatchEq);
    assert_eq!(state.match_eq_enabled, !initial_match_on);

    state.match_amount = 0.0;
    state.match_eq_curve_db = [0.0; THIRD_OCTAVE_BAND_COUNT];
    let hit_one_click =
        hit_test_mastering_dashboard(&state, metrics, rect_center(layout.one_click_match_btn));
    assert_eq!(
        hit_one_click,
        Some(MasteringDashboardUiAction::ApplyOneClickMatchEq)
    );
    apply_mastering_dashboard_action(
        &mut state,
        &MasteringDashboardUiAction::ApplyOneClickMatchEq,
    );
    assert!(state.match_eq_enabled);
    assert!(state.match_amount >= 0.5);
    assert!(state.match_eq_curve_db.iter().any(|v| v.abs() > 0.01));

    let initial_codec = state.codec_preview_enabled;
    let hit_codec =
        hit_test_mastering_dashboard(&state, metrics, rect_center(layout.toggle_codec_btn));
    assert_eq!(
        hit_codec,
        Some(MasteringDashboardUiAction::ToggleCodecPreview)
    );
    apply_mastering_dashboard_action(&mut state, &MasteringDashboardUiAction::ToggleCodecPreview);
    assert_eq!(state.codec_preview_enabled, !initial_codec);

    let hit_load_ref =
        hit_test_mastering_dashboard(&state, metrics, rect_center(layout.load_ref_btn));
    assert_eq!(
        hit_load_ref,
        Some(MasteringDashboardUiAction::LoadReferenceTrack)
    );

    let hit_scan = hit_test_mastering_dashboard(&state, metrics, rect_center(layout.run_scan_btn));
    assert_eq!(
        hit_scan,
        Some(MasteringDashboardUiAction::RunAlbumComplianceScan)
    );
    state.platform_cards[0].status = PlatformComplianceStatus::Pass;
    apply_mastering_dashboard_action(
        &mut state,
        &MasteringDashboardUiAction::RunAlbumComplianceScan,
    );
    assert!(state.album_pass_rate_percent >= 0.0 && state.album_pass_rate_percent <= 100.0);

    let hit_export =
        hit_test_mastering_dashboard(&state, metrics, rect_center(layout.export_report_btn));
    assert_eq!(
        hit_export,
        Some(MasteringDashboardUiAction::ExportComplianceReport)
    );

    for (idx, row_rect) in layout.qc_row_rects.iter().enumerate() {
        let hit_row = hit_test_mastering_dashboard(&state, metrics, rect_center(*row_rect));
        assert_eq!(
            hit_row,
            Some(MasteringDashboardUiAction::JumpToViolationFrame(
                state.qc_issues[idx].sample_frame
            ))
        );
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    let hash_map_tok = ["Hash", "Map"].concat();
    let hash_set_tok = ["Hash", "Set"].concat();
    let banned_tokens = [
        "Draw2d",
        "BTreeMap",
        "BTreeSet",
        hash_map_tok.as_str(),
        hash_set_tok.as_str(),
        "LUFS",
        "JSON",
        "MDCT",
        "FFT",
        "HIIR",
        "TODO",
        "FIXME",
        "Rgba",
        "Option<",
        "Vec<",
        "Result<",
    ];
    let allowed_units: BTreeSet<&str> = ALLOWED_AUDIO_UNITS.iter().copied().collect();
    assert!(allowed_units.contains("dB"));
    assert!(allowed_units.contains("Hz"));
    assert!(allowed_units.contains("kHz"));
    assert!(allowed_units.contains("LU"));
    assert!(allowed_units.contains("dBTP"));
    assert!(allowed_units.contains("%"));

    let mut samples: Vec<String> = UI_COPY_CATALOG.iter().map(|s| (*s).to_string()).collect();
    samples.push(format_db_value(-1.5));
    samples.push(format_loudness_target(-14.0));
    samples.push(format_dbtp_value(-1.0));
    samples.push(format_lu_value(7.2));
    samples.push(format_percent(85.0));
    samples.push(format_width_percent(0.45));
    samples.push(format_correlation(0.82));
    samples.push(format_freq_tick(1000.0));
    samples.push(format_freq_tick(250.0));
    samples.push(format_pass_rate_badge(80.0));
    samples.push(format_reference_label(Some("母带参考")));
    samples.push(format_reference_label(None));
    samples.push(format_platform_targets(-14.0, -1.0));
    samples.push(format_issue_count_header(12));

    for text in &samples {
        assert!(!text.trim().is_empty(), "empty copy string detected");
        for banned in banned_tokens {
            assert!(
                !text.contains(banned),
                "internal jargon '{}' leaked in UI copy '{}'",
                banned,
                text
            );
        }
    }
}

#[test]
fn source_hygiene_zero_hardcoded_rgba_comments_unsafe_and_panics() {
    let line_comment = ["/", "/"].concat();
    let block_comment = ["/", "*"].concat();
    let draw2d_rgba = ["Draw2dColor::", "Rgba"].concat();
    let rgba8_new = ["Rgba8::", "new("].concat();
    let rgba8_rgb = ["Rgba8::", "rgb("].concat();
    let unsafe_kw = ["unsafe", " {"].concat();
    let extern_kw = ["extern", " "].concat();
    let hash_map = ["Hash", "Map"].concat();
    let hash_set = ["Hash", "Set"].concat();
    let unwrap_call = [".unwrap", "("].concat();
    let expect_call = [".expect", "("].concat();
    let panic_macro = ["panic", "!("].concat();
    let todo_macro = ["todo", "!("].concat();
    let unimpl_macro = ["unimplemented", "!("].concat();

    let files = module_source_files();
    assert_eq!(files.len(), 7, "expected exactly 7 rs files in module");

    for path in files {
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        let src = fs::read_to_string(&path).expect("read rs source file");
        let is_test = file_name == "tests.rs";

        assert!(
            !src.contains(&line_comment),
            "line comment found in {}",
            file_name
        );
        assert!(
            !src.contains(&block_comment),
            "block comment found in {}",
            file_name
        );
        assert!(
            !src.contains(&unsafe_kw),
            "unsafe block found in {}",
            file_name
        );
        assert!(
            !src.contains(&extern_kw),
            "forbidden ffi keyword found in {}",
            file_name
        );
        assert!(
            !src.contains(&hash_map) && !src.contains(&hash_set),
            "forbidden unordered hash collection found in {}",
            file_name
        );

        if !is_test {
            assert!(
                !src.contains(&draw2d_rgba),
                "hardcoded Draw2dColor::Rgba found in {}",
                file_name
            );
            assert!(
                !src.contains(&rgba8_new) && !src.contains(&rgba8_rgb),
                "hardcoded Rgba8 constructor found in {}",
                file_name
            );
            assert!(
                !src.contains(&unwrap_call)
                    && !src.contains(&expect_call)
                    && !src.contains(&panic_macro)
                    && !src.contains(&todo_macro)
                    && !src.contains(&unimpl_macro),
                "forbidden panic/unwrap/expect found in prod file {}",
                file_name
            );
        }
    }
}
