use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::Rect;

use crate::views::design_system::canvas_palette::{
    CanvasSemanticPalette, EQ_SEMANTIC_CHANNEL_COUNT, MIN_GRID_CONTRAST_RATIO,
    MIN_TEXT_CONTRAST_RATIO_HIGH_CONTRAST, MIN_TEXT_CONTRAST_RATIO_STANDARD,
};
use crate::views::design_system::layout_tokens::{
    ElevationCard, RadiusScale, SpacingScale, SurfaceElevation,
};
use crate::views::design_system::micro_interactions::{
    FineDragAnchor, HoverTooltipController, HoverTooltipDesc, PEAK_DECAY_RATE_DB_PER_SEC,
    PEAK_FLOOR_DB, PEAK_HOLD_DURATION_MS, PeakHoldBallistics, SHIFT_FINE_SCALE,
    TOOLTIP_SHOW_DELAY_MS, apply_shift_fine_delta,
};
use crate::views::design_system::showcase::{
    DESIGN_SYSTEM_UI_COPY_CATALOG, DesignSystemShowcaseState, KEY_DS_BALLISTICS_CANVAS,
    KEY_DS_ELEVATION_CARD, KEY_DS_PALETTE_CANVAS, KEY_DS_SHOWCASE_ROOT, KEY_DS_TOOLTIP_OVERLAY,
    KEY_DS_TYPOGRAPHY_CARD, build_design_system_showcase,
};
use crate::views::design_system::typography::{
    TypographyRole, format_db_tabular, format_hz_tabular, format_lufs_tabular, tabular_text_style,
    text_style, truncate_with_ellipsis,
};
use crate::views::studio_theme::preset::StudioThemeId;

struct DesignSystemShowcaseApp {
    state: DesignSystemShowcaseState,
    width: f32,
    height: f32,
}

impl DesignSystemShowcaseApp {
    fn new(theme_id: StudioThemeId, width: f32, height: f32) -> Self {
        Self {
            state: DesignSystemShowcaseState::for_theme(theme_id),
            width,
            height,
        }
    }
}

impl Application for DesignSystemShowcaseApp {
    type State = DesignSystemShowcaseState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        _state: &mut Self::State,
        _event: AppEvent,
        _ctx: &mut AppContext,
    ) -> EventOutcome {
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_design_system_showcase(state, self.width, self.height, builder);
    }
}

#[test]
fn typography_six_roles_and_tabular_nums_formatting() {
    let expected_sizes = [
        (TypographyRole::DisplayStage, 18.0_f32),
        (TypographyRole::PanelTitle, 14.0),
        (TypographyRole::SectionTitle, 13.0),
        (TypographyRole::Body, 12.0),
        (TypographyRole::CaptionLabel, 11.0),
        (TypographyRole::MicroReadout, 10.5),
    ];
    for (role, size) in expected_sizes {
        assert!((role.font_size_px() - size).abs() < f32::EPSILON);
        let style = text_style(role);
        assert!((style.font_size - size).abs() < f32::EPSILON);
        let tab = tabular_text_style(role);
        assert_eq!(tab.family.as_deref(), Some("monospace"));
        assert!((tab.font_size - size).abs() < f32::EPSILON);
    }
    assert_eq!(
        text_style(TypographyRole::MicroReadout).family.as_deref(),
        Some("monospace")
    );
    assert_eq!(format_db_tabular(-3.2), "-3.2 dB");
    assert_eq!(format_db_tabular(0.01), "0.0 dB");
    assert_eq!(format_db_tabular(-120.0), "-∞ dB");
    assert_eq!(format_hz_tabular(80.0), "80.0 Hz");
    assert_eq!(format_hz_tabular(1250.0), "1.25 kHz");
    assert_eq!(format_lufs_tabular(-14.0), "-14.0 LUFS");
    assert_eq!(
        truncate_with_ellipsis("主总线混响母带轨道名称", 6),
        "主总线混响…"
    );
    assert_eq!(truncate_with_ellipsis("短名", 6), "短名");
}

#[test]
fn layout_tokens_spacing_integer_radius_and_elevation_cards() {
    assert_eq!(SpacingScale::Compact.horizontal_px(), 6.0);
    assert_eq!(SpacingScale::Compact.vertical_px(), 4.0);
    assert_eq!(SpacingScale::Standard.horizontal_px(), 8.0);
    assert_eq!(SpacingScale::Standard.vertical_px(), 6.0);
    assert_eq!(SpacingScale::Card.horizontal_px(), 10.0);
    assert_eq!(SpacingScale::Card.vertical_px(), 8.0);
    assert_eq!(SpacingScale::Modal.horizontal_px(), 12.0);
    assert_eq!(SpacingScale::Modal.vertical_px(), 10.0);

    for radius in RadiusScale::ALL {
        assert!(radius.is_integer_px());
    }
    assert_eq!(RadiusScale::Micro.px(), 2.0);
    assert_eq!(RadiusScale::Control.px(), 4.0);
    assert_eq!(RadiusScale::Card.px(), 6.0);
    assert_eq!(RadiusScale::Overlay.px(), 8.0);

    for elev in SurfaceElevation::ALL {
        let card = ElevationCard::new(elev).with_theme(StudioThemeId::MidnightStudio);
        let raw = card.to_raw_node_desc();
        assert_eq!(raw.padding, elev.default_spacing().edges());
        let card_desc = card.to_card_desc();
        assert_eq!(card_desc.radius, elev.default_radius().px());
    }
}

#[test]
fn canvas_palette_wcag_contrast_audit_all_three_themes() {
    for theme_id in StudioThemeId::ALL {
        let palette = CanvasSemanticPalette::from_theme(theme_id);
        let report = palette.audit_contrast();
        assert!(
            report.all_passed(),
            "theme {:?} failed contrast checks: {:?}",
            theme_id,
            report.failures()
        );
        assert_eq!(palette.eq_band_channels.len(), EQ_SEMANTIC_CHANNEL_COUNT);

        let min_text = match theme_id {
            StudioThemeId::DaylightHighContrast => MIN_TEXT_CONTRAST_RATIO_HIGH_CONTRAST,
            StudioThemeId::MidnightStudio | StudioThemeId::WarmAnalog => {
                MIN_TEXT_CONTRAST_RATIO_STANDARD
            }
        };
        for check in &report.checks {
            if check.slot_name.contains("text") {
                assert!(check.observed_ratio >= min_text);
            } else {
                assert!(check.observed_ratio >= MIN_GRID_CONTRAST_RATIO);
            }
        }
    }

    let warm = CanvasSemanticPalette::from_theme(StudioThemeId::WarmAnalog);
    assert!(warm.canvas_bg.r > warm.canvas_bg.b);
    assert!(warm.surface_base.r > warm.surface_base.b);
}

#[test]
fn shift_fine_drag_anchor_reanchors_without_jump() {
    assert!((SHIFT_FINE_SCALE - 0.1).abs() < f32::EPSILON);
    assert!((apply_shift_fine_delta(10.0, false) - 10.0).abs() < 1e-6);
    assert!((apply_shift_fine_delta(10.0, true) - 1.0).abs() < 1e-6);

    let mut drag = FineDragAnchor::begin(100.0, 0.0, -24.0, 24.0, 0.5, false);
    let v1 = drag.update(120.0, false);
    assert!((v1 - 10.0).abs() < 1e-5);

    let v_toggle = drag.update(120.0, true);
    assert!((v_toggle - 10.0).abs() < 1e-5);
    assert!(drag.is_fine_mode());

    let v_fine = drag.update(140.0, true);
    assert!((v_fine - 11.0).abs() < 1e-5);

    let v_release = drag.update(140.0, false);
    assert!((v_release - 11.0).abs() < 1e-5);
    let v_coarse = drag.update(150.0, false);
    assert!((v_coarse - 16.0).abs() < 1e-5);
}

#[test]
fn hover_tooltip_350ms_delay_and_continuous_switching() {
    assert_eq!(TOOLTIP_SHOW_DELAY_MS, 350);
    let mut ctrl = HoverTooltipController::new();
    ctrl.on_pointer_enter(10, HoverTooltipDesc::new("低切频率", "80.0 Hz"));
    assert!(!ctrl.is_visible());
    assert!(ctrl.active_desc().is_none());

    assert!(!ctrl.tick(200));
    assert!(!ctrl.is_visible());
    assert!(!ctrl.tick(149));
    assert!(!ctrl.is_visible());
    assert!(ctrl.tick(1));
    assert!(ctrl.is_visible());
    assert_eq!(
        ctrl.active_desc().map(|d| d.formatted_value.as_str()),
        Some("80.0 Hz")
    );

    ctrl.on_value_changed("92.5 Hz");
    assert_eq!(
        ctrl.active_desc().map(|d| d.formatted_value.as_str()),
        Some("92.5 Hz")
    );

    ctrl.on_pointer_enter(20, HoverTooltipDesc::new("增益", "+2.4 dB"));
    assert!(ctrl.is_visible());
    assert_eq!(ctrl.active_target_key(), Some(20));

    ctrl.on_pointer_leave();
    assert!(!ctrl.is_visible());
    assert!(ctrl.active_desc().is_none());
}

#[test]
fn peak_hold_ballistics_attack_hold_decay_and_reset_within_0_01_db() {
    assert_eq!(PEAK_HOLD_DURATION_MS, 1500);
    assert!((PEAK_DECAY_RATE_DB_PER_SEC - 18.0).abs() < f32::EPSILON);

    let mut meter = PeakHoldBallistics::new();
    assert!((meter.peak_db() - PEAK_FLOOR_DB).abs() < 1e-4);

    let attack = meter.update(-3.0, 0.0);
    assert!((attack - (-3.0)).abs() < 0.01);
    assert!(meter.is_holding());

    let hold_mid = meter.update(-60.0, 750.0);
    assert!((hold_mid - (-3.0)).abs() < 0.01);
    let hold_end = meter.update(-60.0, 750.0);
    assert!((hold_end - (-3.0)).abs() < 0.01);

    let decay_500 = meter.update(-60.0, 500.0);
    assert!((decay_500 - (-12.0)).abs() < 0.01);

    let decay_1000 = meter.update(-60.0, 500.0);
    assert!((decay_1000 - (-21.0)).abs() < 0.01);

    let mut stepped = PeakHoldBallistics::new();
    stepped.update(-3.0, 0.0);
    for _ in 0..150 {
        stepped.update(-60.0, 10.0);
    }
    assert!((stepped.peak_db() - (-3.0)).abs() < 0.01);
    for _ in 0..100 {
        stepped.update(-60.0, 10.0);
    }
    assert!((stepped.peak_db() - (-21.0)).abs() < 0.01);

    meter.reset();
    assert!((meter.peak_db() - PEAK_FLOOR_DB).abs() < 0.01);
    assert!(!meter.is_holding());
}

#[test]
fn design_system_ui_copy_is_natural_chinese() {
    assert!(!DESIGN_SYSTEM_UI_COPY_CATALOG.is_empty());
    for &entry in DESIGN_SYSTEM_UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)),
            "copy must contain Chinese: {entry}"
        );
    }
}

#[test]
fn design_system_showcase_offscreen_render_three_themes_and_capture() {
    let capture_dir = std::env::var_os("DESIGN_SYSTEM_CAPTURE_DIR").map(std::path::PathBuf::from);
    if let Some(dir) = &capture_dir {
        std::fs::create_dir_all(dir).expect("create capture dir");
    }

    let cases = [
        (
            "design_system_midnight_studio",
            StudioThemeId::MidnightStudio,
        ),
        ("design_system_warm_analog", StudioThemeId::WarmAnalog),
        (
            "design_system_daylight_high_contrast",
            StudioThemeId::DaylightHighContrast,
        ),
    ];

    let width = 1280u32;
    let height = 800u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let mut rendered = Vec::with_capacity(3);

    for (name, theme_id) in cases {
        let app = DesignSystemShowcaseApp::new(theme_id, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness.render_frame(0.0).expect("render showcase frame");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_DS_SHOWCASE_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_DS_TYPOGRAPHY_CARD)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_DS_ELEVATION_CARD)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_DS_TOOLTIP_OVERLAY)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_DS_PALETTE_CANVAS)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_DS_BALLISTICS_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save showcase png");
        }
        rendered.push((name, img));
    }

    if rendered.len() == 3 {
        assert!(
            rendered[0]
                .1
                .diff_region_ratio(&rendered[1].1, full_rect, 4)
                > 0.05
        );
        assert!(
            rendered[0]
                .1
                .diff_region_ratio(&rendered[2].1, full_rect, 4)
                > 0.15
        );
        assert!(
            rendered[1]
                .1
                .diff_region_ratio(&rendered[2].1, full_rect, 4)
                > 0.15
        );
    }
}
