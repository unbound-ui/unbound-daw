use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, Rect, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;

use crate::views::studio_theme::contrast::{audit_theme_tokens, contrast_ratio};
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};
use crate::views::surround_matrix_ui::binaural_panel::{
    BinauralPanelLayoutMetrics, hit_test_binaural_panel,
};
use crate::views::surround_matrix_ui::copy::{
    UI_COPY_CATALOG, format_active_channels_badge, format_angle_pair, format_crossover_hz,
    format_db_readout, format_ext_ratio, format_flatness_db, format_ild_db, format_itd_us,
    format_meter_peak_short, format_phase_correlation, phase_status_label_zh,
};
use crate::views::surround_matrix_ui::lfe_panel::{LfePanelLayoutMetrics, hit_test_lfe_panel};
use crate::views::surround_matrix_ui::speaker_matrix::{
    SpeakerMatrixLayoutMetrics, hit_test_speaker_matrix,
};
use crate::views::surround_matrix_ui::{
    BedLayoutMode, DownmixTargetMode, LfeCrossoverHz, MAX_BINAURAL_PANEL_PRIMITIVES,
    MAX_LFE_PANEL_PRIMITIVES, MAX_SPEAKER_MATRIX_PRIMITIVES, MonitorOutputMode,
    SPATIAL_STUDIO_COMBINED_MAX_PRIMITIVES, SPATIAL_W4_BUDGET_RESERVE,
    SURROUND_MATRIX_MAX_PRIMITIVES, SpeakerSlotId, SurroundMatrixAction, SurroundMatrixColors,
    SurroundMatrixState, build_surround_matrix_view, count_surround_matrix_primitives,
    hit_test_surround_matrix_panel,
};

fn module_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/views/surround_matrix_ui")
}

struct SurroundMatrixTestApp {
    state: SurroundMatrixState,
    width: f32,
    height: f32,
}

impl Application for SurroundMatrixTestApp {
    type State = SurroundMatrixState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<SurroundMatrixAction>(ctx) {
            *state = state.apply_action(&action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_surround_matrix_view(state, self.width, self.height, builder);
    }
}

#[test]
fn primitive_budget_max_load_four_themes_two_viewports() {
    for theme in DawThemeId::ALL {
        let mut state = SurroundMatrixState::default_demo(theme);
        state.bed_layout = BedLayoutMode::Atmos714;
        for ch in state.channels.values_mut() {
            ch.peak_db = -1.2;
            ch.peak_hold_db = -0.3;
            ch.energy_norm = 0.96;
            ch.clipped = true;
        }
        for (w, h) in [(1280.0_f32, 800.0_f32), (1024.0_f32, 720.0_f32)] {
            let stats = count_surround_matrix_primitives(&state, w, h);
            assert!(
                stats.speaker_matrix_primitives <= MAX_SPEAKER_MATRIX_PRIMITIVES,
                "speaker_matrix {} > {} for {theme:?} {w}x{h}",
                stats.speaker_matrix_primitives,
                MAX_SPEAKER_MATRIX_PRIMITIVES
            );
            assert!(
                stats.binaural_panel_primitives <= MAX_BINAURAL_PANEL_PRIMITIVES,
                "binaural_panel {} > {} for {theme:?} {w}x{h}",
                stats.binaural_panel_primitives,
                MAX_BINAURAL_PANEL_PRIMITIVES
            );
            assert!(
                stats.lfe_panel_primitives <= MAX_LFE_PANEL_PRIMITIVES,
                "lfe_panel {} > {} for {theme:?} {w}x{h}",
                stats.lfe_panel_primitives,
                MAX_LFE_PANEL_PRIMITIVES
            );
            assert!(
                stats.total_primitives <= SURROUND_MATRIX_MAX_PRIMITIVES,
                "total {} > {} for {theme:?} {w}x{h}",
                stats.total_primitives,
                SURROUND_MATRIX_MAX_PRIMITIVES
            );
            assert!(
                SPATIAL_W4_BUDGET_RESERVE + stats.total_primitives <= 2350,
                "combined {} > 2350",
                SPATIAL_W4_BUDGET_RESERVE + stats.total_primitives
            );
        }
    }
    const {
        assert!(
            SPATIAL_W4_BUDGET_RESERVE + SURROUND_MATRIX_MAX_PRIMITIVES
                <= SPATIAL_STUDIO_COMBINED_MAX_PRIMITIVES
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
        let colors = SurroundMatrixColors::for_theme(theme);
        let min_body = theme.min_body_contrast_ratio();
        let min_ui = theme.min_ui_contrast_ratio();
        assert!(contrast_ratio(colors.text_primary, colors.panel_bg) >= min_body);
        assert!(contrast_ratio(colors.text_primary, colors.card_bg) >= min_body);
        assert!(contrast_ratio(colors.text_on_accent, colors.accent_primary) >= min_body);
        assert!(contrast_ratio(colors.lcd_digits, colors.lcd_bg) >= min_body);
        assert!(contrast_ratio(colors.accent_primary, colors.card_bg) >= min_ui);
    }
    let bridged = SurroundMatrixColors::for_studio_theme(StudioThemeId::WarmAnalog);
    assert_eq!(bridged.theme_id, DawThemeId::WarmAnalog);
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
        "SPATIAL-W5",
    ];
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        for term in forbidden {
            assert!(!entry.contains(term), "forbidden term {term} in {entry}");
        }
    }
    assert_eq!(format_db_readout(-6.5), "-6.5 dB");
    assert_eq!(format_db_readout(f32::NAN), "-∞ dB");
    assert_eq!(format_meter_peak_short(-8.2), "-8");
    assert_eq!(format_meter_peak_short(-90.0), "-∞");
    assert_eq!(format_itd_us(640.0), "+640 μs");
    assert_eq!(format_itd_us(f32::NAN), "-- μs");
    assert_eq!(format_ild_db(6.5), "+6.5 dB");
    assert_eq!(format_ild_db(f32::INFINITY), "-- dB");
    assert!(format_ext_ratio(0.24, 0.62).contains("24%"));
    assert_eq!(format_ext_ratio(f32::NAN, 0.5), "--");
    assert_eq!(format_phase_correlation(0.84), "+0.84");
    assert_eq!(format_phase_correlation(f32::NAN), "--");
    assert_eq!(phase_status_label_zh(0.8), "相位稳定");
    assert_eq!(phase_status_label_zh(0.2), "相位偏宽");
    assert_eq!(phase_status_label_zh(-0.4), "反相预警");
    assert_eq!(format_crossover_hz(80), "80 Hz");
    assert_eq!(format_flatness_db(0.02), "±0.02 dB");
    assert_eq!(format_active_channels_badge(12, 12), "活跃 12/12 路");
    assert!(format_angle_pair(45, 45).contains("+45°"));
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
    assert_eq!(checked, 8);
}

#[test]
fn state_action_machine_and_hit_testing() {
    let state = SurroundMatrixState::default_demo(DawThemeId::Dark);
    assert_eq!(state.bed_layout, BedLayoutMode::Atmos714);
    assert_eq!(state.active_audible_count(), 12);

    let s51 = state.apply_action(&SurroundMatrixAction::SelectBedLayout(
        BedLayoutMode::Surround51,
    ));
    assert_eq!(s51.active_audible_count(), 6);
    assert_eq!(s51.selected_speaker, SpeakerSlotId::L);

    let s20 = s51.apply_action(&SurroundMatrixAction::SelectBedLayout(
        BedLayoutMode::Stereo20,
    ));
    assert_eq!(s20.active_audible_count(), 2);

    let muted = state.apply_action(&SurroundMatrixAction::ToggleChannelMute(SpeakerSlotId::C));
    assert!(!muted.is_channel_audible(SpeakerSlotId::C));
    assert_eq!(muted.active_audible_count(), 11);

    let soloed = state.apply_action(&SurroundMatrixAction::ToggleChannelSolo(SpeakerSlotId::Ltf));
    assert_eq!(soloed.active_audible_count(), 1);
    assert!(soloed.is_channel_audible(SpeakerSlotId::Ltf));

    let side = state.apply_action(&SurroundMatrixAction::SelectSpeaker(SpeakerSlotId::Lss));
    let itd_90 = side.binaural.woodworth_itd_us();
    assert!(itd_90 > 600.0 && itd_90 < 700.0, "unexpected ITD: {itd_90}");
    let ild_90 = side.binaural.brown_duda_ild_db(4000.0);
    assert!(ild_90 >= 6.0, "unexpected ILD: {ild_90}");

    let front = state.apply_action(&SurroundMatrixAction::SelectSpeaker(SpeakerSlotId::C));
    assert!(front.binaural.woodworth_itd_us().abs() < 1.0);
    assert!(
        state.binaural.pinna_notch_n1_hz() > front.binaural.pinna_notch_n1_hz(),
        "higher elevation must raise N1 notch"
    );

    let dm = state.apply_action(&SurroundMatrixAction::SetMonitorMode(
        MonitorOutputMode::DownmixReference,
    ));
    assert_eq!(
        dm.binaural.monitor_mode,
        MonitorOutputMode::DownmixReference
    );

    let dm51 = dm.apply_action(&SurroundMatrixAction::SetDownmixTarget(
        DownmixTargetMode::Surround51,
    ));
    assert_eq!(dm51.binaural.downmix_target, DownmixTargetMode::Surround51);

    let ext = dm51.apply_action(&SurroundMatrixAction::ToggleExternalization);
    assert!(!ext.binaural.externalization_enabled);

    let xover = ext.apply_action(&SurroundMatrixAction::SetLfeCrossover(
        LfeCrossoverHz::Hz100,
    ));
    assert_eq!(xover.lfe.crossover, LfeCrossoverHz::Hz100);
    let gain = xover.apply_action(&SurroundMatrixAction::SetLfeSendGainDb(6.5));
    assert!((gain.lfe.send_gain_db - 6.5).abs() < 0.01);
    let bypassed = gain.apply_action(&SurroundMatrixAction::ToggleLfeBypass);
    assert!(bypassed.lfe.bypassed);
    let dm_inc = bypassed.apply_action(&SurroundMatrixAction::ToggleLfeDownmixInclude);
    assert!(!dm_inc.lfe.include_in_downmix);

    let sm = SpeakerMatrixLayoutMetrics::new(676.0, 560.0);
    let p1 = sm.layout_pills[1];
    assert_eq!(
        hit_test_speaker_matrix(676.0, 560.0, p1.origin.x + 8.0, p1.origin.y + 8.0),
        Some(SurroundMatrixAction::SelectBedLayout(
            BedLayoutMode::Surround51
        ))
    );
    let m0 = sm.mute_rects[0];
    assert_eq!(
        hit_test_speaker_matrix(676.0, 560.0, m0.origin.x + 4.0, m0.origin.y + 4.0),
        Some(SurroundMatrixAction::ToggleChannelMute(SpeakerSlotId::L))
    );

    let bm = BinauralPanelLayoutMetrics::new(576.0, 560.0);
    let b1 = bm.mode_pills[1];
    assert_eq!(
        hit_test_binaural_panel(576.0, 560.0, b1.origin.x + 8.0, b1.origin.y + 8.0),
        Some(SurroundMatrixAction::SetMonitorMode(
            MonitorOutputMode::DownmixReference
        ))
    );

    let lm = LfePanelLayoutMetrics::new(1260.0, 88.0);
    let f2 = lm.freq_pills[2];
    assert_eq!(
        hit_test_lfe_panel(1260.0, 88.0, f2.origin.x + 8.0, f2.origin.y + 8.0),
        Some(SurroundMatrixAction::SetLfeCrossover(LfeCrossoverHz::Hz100))
    );
    assert_eq!(
        hit_test_surround_matrix_panel(1280.0, 800.0, 2.0, 100.0),
        None
    );
}

#[test]
fn offscreen_render_dark_light_two_viewports_and_capture() {
    let out_dir = std::env::var_os("SPATIAL_W5_VISUAL_DIR").map(PathBuf::from);
    if let Some(dir) = &out_dir {
        fs::create_dir_all(dir).expect("create visual dir");
    }

    for (width, height) in [(1280u32, 800u32), (1024u32, 720u32)] {
        let mut dark_img_opt = None;
        let mut light_img_opt = None;
        for (theme, slug) in [(DawThemeId::Dark, "dark"), (DawThemeId::Light, "light")] {
            let state = SurroundMatrixState::default_demo(theme);
            let app = SurroundMatrixTestApp {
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
                    let png_path =
                        dir.join(format!("surround_matrix_ui_{slug}_{width}x{height}.png"));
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
        let state = SurroundMatrixState::default_demo(theme);
        let app = SurroundMatrixTestApp {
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
