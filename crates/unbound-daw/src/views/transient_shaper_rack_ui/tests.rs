use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};
use crate::views::transient_shaper_rack_ui::copy::{
    UI_COPY_CATALOG, format_applied_summary, format_auto_gain_badge, format_clarity_badge,
    format_confidence_badge, format_crossover_marker, format_freq_hz, format_freq_range,
    format_percent_norm, format_sidechain_hpf, format_sidechain_lpf, format_signed_db,
    listen_mode_label,
};
use crate::views::transient_shaper_rack_ui::{
    BAND_RACK_TOTAL_MAX_PRIMITIVES, CONTROL_BAR_MAX_PRIMITIVES, KEY_TRANSIENT_SHAPER_RACK_CANVAS,
    KEY_TRANSIENT_SHAPER_RACK_ROOT, SPECTRAL_DYNAMICS_STUDIO_COMBINED_MAX_PRIMITIVES,
    TRANSIENT_SHAPER_RACK_MAX_PRIMITIVES, TransientShaperRackAction, TransientShaperRackColors,
    TransientShaperRackController, TransientShaperRackLayout, TransientShaperRackUiState,
    TransientShaperRackView, apply_transient_shaper_action, build_transient_shaper_rack_commands,
    build_transient_shaper_rack_view,
};

struct TransientShaperRackTestApp {
    state: TransientShaperRackUiState,
    width: f32,
    height: f32,
}

impl TransientShaperRackTestApp {
    fn new(state: TransientShaperRackUiState, width: f32, height: f32) -> Self {
        Self {
            state,
            width,
            height,
        }
    }
}

impl Application for TransientShaperRackTestApp {
    type State = TransientShaperRackUiState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<TransientShaperRackAction>(ctx) {
            apply_transient_shaper_action(state, &action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let _ = build_transient_shaper_rack_view(state, self.width, self.height, builder);
    }
}

fn panel_source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir
        .join("src")
        .join("views")
        .join("transient_shaper_rack_ui");
    let mut files = Vec::new();
    for entry in fs::read_dir(&dir).expect("read transient shaper rack ui dir") {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|s| s.to_str()) == Some("rs") {
            files.push(path);
        }
    }
    files.sort();
    files
}

fn command_bounds(cmd: &Draw2dCommand) -> Option<Rect> {
    match cmd {
        Draw2dCommand::Rect { rect, .. }
        | Draw2dCommand::RoundedRect { rect, .. }
        | Draw2dCommand::SolidRectRgba { rect, .. }
        | Draw2dCommand::SolidRectRgbaRadii { rect, .. } => Some(*rect),
        Draw2dCommand::Line { start, end, .. } => {
            let min_x = start.x.min(end.x);
            let min_y = start.y.min(end.y);
            let max_x = start.x.max(end.x);
            let max_y = start.y.max(end.y);
            Some(Rect::new(min_x, min_y, max_x - min_x, max_y - min_y))
        }
        _ => None,
    }
}

#[test]
fn source_hygiene_guard() {
    let files = panel_source_files();
    assert_eq!(files.len(), 8);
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
        "SPECDYN-W1",
        "SPECDYN-W2",
        "SPECDYN-W3",
        "SPECDYN-W4",
        "SPECDYN-W5",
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
        "Wave-1",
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

    assert_eq!(listen_mode_label(0), "主输出");
    assert_eq!(listen_mode_label(4), "侧链聆听");
    assert_eq!(format_signed_db(0.0, -18.0, 18.0), "0.0 dB");
    assert_eq!(format_signed_db(4.5, -18.0, 18.0), "+4.5 dB");
    assert_eq!(format_signed_db(-3.2, -18.0, 18.0), "-3.2 dB");
    assert_eq!(format_signed_db(f32::NAN, -18.0, 18.0), "0.0 dB");
    assert_eq!(format_freq_hz(140.0), "140 Hz");
    assert_eq!(format_freq_hz(4_800.0), "4.8 kHz");
    assert_eq!(format_freq_range(140.0, 920.0), "140 Hz – 920 Hz");
    assert_eq!(format_percent_norm(0.68), "68%");
    assert_eq!(format_percent_norm(f32::INFINITY), "0%");
    assert_eq!(format_clarity_badge(86), "清晰度 86%");
    assert_eq!(format_auto_gain_badge(-0.8), "自动增益匹配 -0.8 dB");
    assert_eq!(format_confidence_badge(92), "置信度 92%");
    assert_eq!(format_applied_summary(1, 3), "已应用 1/3");
    assert_eq!(format_crossover_marker(0, 140.0), "分频一 140 Hz");
    assert_eq!(format_sidechain_hpf(90.0), "高通 90 Hz");
    assert_eq!(format_sidechain_lpf(8_500.0), "低通 8.5 kHz");
}

#[test]
fn transient_shaper_rack_four_themes_wcag_contrast_audit() {
    for theme_id in DawThemeId::ALL {
        let colors = TransientShaperRackColors::for_theme(theme_id);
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
        assert!(contrast_ratio(colors.meter_green, colors.meter_track) >= 3.0);
        assert!(contrast_ratio(colors.meter_yellow, colors.meter_track) >= 3.0);

        let mut distinct = BTreeSet::new();
        for idx in 0..4 {
            let c = colors.band_accent(idx);
            distinct.insert((c.r, c.g, c.b));
        }
        assert!(distinct.len() >= 3);
    }

    for legacy_id in [
        StudioThemeId::MidnightStudio,
        StudioThemeId::WarmAnalog,
        StudioThemeId::DaylightHighContrast,
    ] {
        let bridged = TransientShaperRackColors::for_studio_theme(legacy_id);
        assert!(contrast_ratio(bridged.text_primary, bridged.card_bg) >= 4.5);
    }
}

#[test]
fn transient_shaper_rack_full_load_budget_and_narrow_screen_bounds() {
    let viewports = [
        (1280.0f32, 800.0f32),
        (1024.0f32, 720.0f32),
        (683.0f32, 480.0f32),
    ];

    for theme_id in DawThemeId::ALL {
        let theme = StudioThemeTokens::for_theme(theme_id);
        let state = TransientShaperRackUiState::demo_full_load(theme_id);
        for (w, h) in viewports {
            let root = Rect::new(0.0, 0.0, w, h);
            let layout = TransientShaperRackLayout::compute(root);

            assert!(layout.top_bar_rect.origin.x >= 0.0);
            assert!(layout.top_bar_rect.origin.x + layout.top_bar_rect.size.x <= w + 0.5);
            assert!(
                layout.top_bar_rect.origin.y + layout.top_bar_rect.size.y
                    <= layout.band_rack_rect.origin.y + 0.5
            );
            assert!(
                layout.band_rack_rect.origin.y + layout.band_rack_rect.size.y
                    <= layout.listen_bar_rect.origin.y + 0.5
            );
            assert!(
                layout.listen_bar_rect.origin.y + layout.listen_bar_rect.size.y
                    <= layout.suggestions_rect.origin.y + 0.5
            );
            assert!(layout.suggestions_rect.origin.y + layout.suggestions_rect.size.y <= h + 0.5);

            let mut cmds = Vec::new();
            let stats = TransientShaperRackView::render_with_stats(&mut cmds, root, theme, &state);

            assert!(stats.band_rack_primitives <= BAND_RACK_TOTAL_MAX_PRIMITIVES);
            assert!(stats.control_bar_primitives <= CONTROL_BAR_MAX_PRIMITIVES);
            assert!(stats.total_primitives <= 1030);
            assert!(stats.total_primitives <= TRANSIENT_SHAPER_RACK_MAX_PRIMITIVES);
            assert_eq!(stats.total_primitives, cmds.len());
            assert!(stats.total_primitives + 1300 <= 2350);
            assert!(
                stats.total_primitives + 1300 <= SPECTRAL_DYNAMICS_STUDIO_COMBINED_MAX_PRIMITIVES
            );

            for cmd in &cmds {
                if let Some(b) = command_bounds(cmd) {
                    assert!(b.origin.x.is_finite() && b.origin.y.is_finite());
                    assert!(b.size.x.is_finite() && b.size.y.is_finite());
                    assert!(b.origin.x >= -1.0, "left overflow: {b:?} at {w}x{h}");
                    assert!(
                        b.origin.x + b.size.x <= w + 1.0,
                        "right overflow: {b:?} at {w}x{h}"
                    );
                    assert!(b.origin.y >= -1.0, "top overflow: {b:?} at {w}x{h}");
                    assert!(
                        b.origin.y + b.size.y <= h + 1.0,
                        "bottom overflow: {b:?} at {w}x{h}"
                    );
                }
            }

            let via_fn = build_transient_shaper_rack_commands(&state, Vec2::new(w, h), theme_id);
            assert_eq!(via_fn.len(), cmds.len());
        }
    }
}

#[test]
fn transient_shaper_rack_interactive_state_machine_full_loop() {
    let mut ctrl = TransientShaperRackController::new(TransientShaperRackUiState::demo_full_load(
        DawThemeId::Dark,
    ));

    ctrl.apply(&TransientShaperRackAction::SetBandTransientGain {
        band_index: 0,
        gain_db: 9.5,
    });
    assert!((ctrl.state.bands[0].transient_gain_db - 9.5).abs() < 1e-5);

    ctrl.apply(&TransientShaperRackAction::SetBandSustainGain {
        band_index: 0,
        gain_db: -25.0,
    });
    assert!((ctrl.state.bands[0].sustain_gain_db - (-18.0)).abs() < 1e-5);

    ctrl.apply(&TransientShaperRackAction::SetBandSensitivity {
        band_index: 1,
        sensitivity_norm: 0.9,
    });
    assert!((ctrl.state.bands[1].sensitivity_norm - 0.9).abs() < 1e-5);

    ctrl.apply(&TransientShaperRackAction::ToggleBandSolo(0));
    assert!(ctrl.state.bands[0].solo);
    assert!(!ctrl.state.bands[0].mute);

    ctrl.apply(&TransientShaperRackAction::ToggleBandMute(0));
    assert!(ctrl.state.bands[0].mute);
    assert!(!ctrl.state.bands[0].solo);

    ctrl.apply(&TransientShaperRackAction::ToggleBandEnabled(3));
    assert!(!ctrl.state.bands[3].enabled);

    ctrl.apply(&TransientShaperRackAction::SetCrossoverHz {
        crossover_index: 0,
        freq_hz: 180.0,
    });
    assert!((ctrl.state.crossover_hz[0] - 180.0).abs() < 1e-5);
    assert_eq!(ctrl.state.bands[0].freq_range_zh, "20 Hz – 180 Hz");

    ctrl.apply(&TransientShaperRackAction::SetListenMode(1));
    assert_eq!(ctrl.state.listen_mode_index, 1);
    ctrl.apply(&TransientShaperRackAction::CycleListenMode);
    assert_eq!(ctrl.state.listen_mode_index, 2);

    ctrl.apply(&TransientShaperRackAction::SetSidechainHpfHz(150.0));
    ctrl.apply(&TransientShaperRackAction::SetSidechainLpfHz(7_000.0));
    assert!((ctrl.state.sidechain_hpf_hz - 150.0).abs() < 1e-5);
    assert!((ctrl.state.sidechain_lpf_hz - 7_000.0).abs() < 1e-5);

    ctrl.apply(&TransientShaperRackAction::CopyActiveSlotToOther);
    ctrl.apply(&TransientShaperRackAction::SwitchAbSlot(true));
    assert!(ctrl.state.active_slot_b);
    assert!((ctrl.state.bands[0].transient_gain_db - 9.5).abs() < 1e-5);

    ctrl.apply(&TransientShaperRackAction::SetBandTransientGain {
        band_index: 0,
        gain_db: -4.0,
    });
    ctrl.apply(&TransientShaperRackAction::ToggleAbSlot);
    assert!(!ctrl.state.active_slot_b);
    assert!((ctrl.state.bands[0].transient_gain_db - 9.5).abs() < 1e-5);

    let prev_band1_t = ctrl.state.bands[1].transient_gain_db;
    let prev_clarity = ctrl.state.clarity_score_percent;
    ctrl.apply(&TransientShaperRackAction::ApplySuggestion(2));
    assert!(ctrl.state.suggestions[1].applied);
    assert!((ctrl.state.bands[1].transient_gain_db - (prev_band1_t + 3.0)).abs() < 1e-5);
    assert!(ctrl.state.clarity_score_percent >= prev_clarity);

    ctrl.apply(&TransientShaperRackAction::UndoSuggestion(2));
    assert!(!ctrl.state.suggestions[1].applied);
    assert!((ctrl.state.bands[1].transient_gain_db - prev_band1_t).abs() < 1e-5);
    assert_eq!(ctrl.state.clarity_score_percent, prev_clarity);

    ctrl.apply(&TransientShaperRackAction::ToggleBypass);
    assert!(ctrl.state.bypass);
    assert!(ctrl.state.live_auto_gain_comp_db.abs() < 1e-6);
    ctrl.apply(&TransientShaperRackAction::ToggleBypass);
    assert!(!ctrl.state.bypass);
}

#[test]
fn transient_shaper_rack_offscreen_render_four_themes_visual_acceptance() {
    let capture_dir = std::env::var_os("TRANSIENT_SHAPER_RACK_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create transient shaper rack capture dir");
    }

    let cases = [
        (
            "transient_shaper_rack_dark_1280x800",
            DawThemeId::Dark,
            TransientShaperRackUiState::demo_full_load(DawThemeId::Dark),
        ),
        (
            "transient_shaper_rack_light_1280x800",
            DawThemeId::Light,
            TransientShaperRackUiState::demo_full_load(DawThemeId::Light),
        ),
        (
            "transient_shaper_rack_warm_analog_1280x800",
            DawThemeId::WarmAnalog,
            TransientShaperRackUiState::demo_slot_b_sidechain(DawThemeId::WarmAnalog),
        ),
        (
            "transient_shaper_rack_high_contrast_1280x800",
            DawThemeId::HighContrast,
            TransientShaperRackUiState::demo_full_load(DawThemeId::HighContrast),
        ),
    ];

    let width = 1280u32;
    let height = 800u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let mut rendered = Vec::new();

    for (name, theme_id, state) in cases {
        let app = TransientShaperRackTestApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render transient shaper rack frame");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_TRANSIENT_SHAPER_RACK_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_TRANSIENT_SHAPER_RACK_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save transient shaper rack png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[2], full_rect, 4) > 0.10);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.10);
    }
}
