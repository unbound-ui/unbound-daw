use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::app::theme_host::{
    DAW_THEME_HOST_STATE_SCHEMA_VERSION, DawThemeHost, DawThemeHostState,
};
use unbound_daw::views::studio_theme::contrast::{
    audit_theme_tokens, contrast_ratio, relative_luminance,
};
use unbound_daw::views::studio_theme::copy::UI_COPY_CATALOG;
use unbound_daw::views::studio_theme::palette::{Rgba8, TOKEN_MAPPING_COUNT};
use unbound_daw::views::studio_theme::preview_view::{
    KEY_THEME_SSOT_CANVAS, KEY_THEME_SSOT_SHOWCASE_ROOT, ThemeShowcaseAction,
    build_theme_ssot_canvas_commands, build_theme_ssot_showcase,
};
use unbound_daw::views::studio_theme::ssot::{DawThemeId, SSOT_TRACK_SWATCH_COUNT, tokens_for};
use unbound_daw::views::studio_theme::switcher_view::StudioThemeViewportMetrics;
use unbound_daw::views::viewmodel::palette::{
    PAD_CYAN_COLOR_INDEX, PAD_CYAN_DARK_RGBA, PAD_CYAN_LIGHT_RGBA, TRACK_COLOR_COUNT,
    track_accent_bar_draw_for_theme, track_color_draw, track_color_draw_for_theme,
    track_color_label, track_label_on_fill_for_theme,
};
use unbound_ui::math::Rect;
use unbound_ui::theme::{SurfaceStyle, ThemeKind, Token};
use unbound_ui::widgets::Draw2dColor;

fn unique_test_dir(tag: &str) -> PathBuf {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "unbound_daw_m9_theme_ssot_{tag}_{}_{seq}",
        std::process::id()
    ))
}

struct ThemeSsotShowcaseApp {
    active_theme: DawThemeId,
    metrics: StudioThemeViewportMetrics,
}

impl ThemeSsotShowcaseApp {
    fn new(active_theme: DawThemeId, width: f32, height: f32, scale: f32) -> Self {
        Self {
            active_theme,
            metrics: StudioThemeViewportMetrics::from_viewport(width, height, scale),
        }
    }
}

impl Application for ThemeSsotShowcaseApp {
    type State = DawThemeId;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.active_theme
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<ThemeShowcaseAction>(ctx) {
            let next = match action {
                ThemeShowcaseAction::SelectDawTheme(id) => id,
                ThemeShowcaseAction::SelectDawThemeByIndex(idx) => {
                    DawThemeId::from_index(idx).unwrap_or(*state)
                }
            };
            if next != *state {
                *state = next;
                ctx.set_theme(next.theme_kind());
                return EventOutcome::new(DirtyFlags::THEME_LUT | DirtyFlags::PAINT);
            }
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_theme_ssot_showcase(*state, self.metrics, builder);
    }
}

#[test]
fn m9_theme_ssot_four_themes_wcag_aa_and_high_contrast_aaa_audit() {
    assert!((relative_luminance(Rgba8::rgb(0, 0, 0)) - 0.0).abs() < 1e-6);
    assert!((relative_luminance(Rgba8::rgb(255, 255, 255)) - 1.0).abs() < 1e-6);
    assert!((contrast_ratio(Rgba8::rgb(255, 255, 255), Rgba8::rgb(0, 0, 0)) - 21.0).abs() < 1e-6);

    for id in DawThemeId::ALL {
        let tokens = tokens_for(id);
        let report = audit_theme_tokens(tokens);
        assert!(
            report.all_passed(),
            "theme {:?} contrast audit failed: {:?}",
            id,
            report.failures()
        );
        match id {
            DawThemeId::Dark | DawThemeId::Light | DawThemeId::WarmAnalog => {
                assert!(
                    report.min_observed_primary_text_ratio >= 4.5,
                    "primary text ratio < 4.5 for {:?}: {}",
                    id,
                    report.min_observed_primary_text_ratio
                );
                assert!(report.min_observed_body_ratio >= 4.5);
                assert!(report.min_observed_ui_ratio >= 3.0);
            }
            DawThemeId::HighContrast => {
                assert!(
                    report.min_observed_primary_text_ratio >= 7.0,
                    "high contrast primary text ratio < 7.0: {}",
                    report.min_observed_primary_text_ratio
                );
                assert!(
                    report.min_observed_body_ratio >= 7.0,
                    "high contrast body ratio < 7.0: {}",
                    report.min_observed_body_ratio
                );
                assert!(
                    report.min_observed_control_border_ratio >= 7.0,
                    "high contrast control border ratio < 7.0: {}",
                    report.min_observed_control_border_ratio
                );
                assert!(report.min_observed_ui_ratio >= 7.0);
            }
        }
    }
}

#[test]
fn m9_theme_ssot_tokens_distinctness_palette_sync_and_host_state_roundtrip() {
    assert_eq!(TRACK_COLOR_COUNT, SSOT_TRACK_SWATCH_COUNT);
    assert_eq!(DawThemeId::ALL.len(), 4);

    let dark = tokens_for(DawThemeId::Dark);
    let light = tokens_for(DawThemeId::Light);
    let warm = tokens_for(DawThemeId::WarmAnalog);
    let hc = tokens_for(DawThemeId::HighContrast);

    assert_ne!(dark.surface.canvas, light.surface.canvas);
    assert_ne!(dark.surface.canvas, warm.surface.canvas);
    assert_ne!(dark.surface.canvas, hc.surface.canvas);
    assert_ne!(warm.accent.primary, dark.accent.primary);
    assert_ne!(hc.accent.primary, dark.accent.primary);

    for id in DawThemeId::ALL {
        let tokens = tokens_for(id);
        assert_eq!(tokens.token_mapping_table().len(), TOKEN_MAPPING_COUNT);
        assert_eq!(
            tokens.resolve_token(Token::SURFACE),
            Some(tokens.surface.panel)
        );
        assert_eq!(
            tokens.resolve_token(Token::SURFACE_SUNKEN),
            Some(tokens.surface.canvas)
        );
        assert_eq!(
            tokens.resolve_token(Token::SURFACE_RAISED),
            Some(tokens.surface.card)
        );
        assert_eq!(
            tokens.resolve_token(Token::ON_SURFACE),
            Some(tokens.text.primary)
        );
        assert_eq!(
            tokens.resolve_token(Token::PRIMARY),
            Some(tokens.accent.primary)
        );
        assert_eq!(DawThemeId::parse(id.slug()), Some(id));
        assert_eq!(DawThemeId::from_index(id.index()), Some(id));
        for idx in 0..TRACK_COLOR_COUNT {
            let draw = track_color_draw_for_theme(idx as u8, id);
            let bar = track_accent_bar_draw_for_theme(idx as u8, id);
            let label = track_label_on_fill_for_theme(idx as u8, id);
            assert_eq!(draw, tokens.track_swatch(idx).fill_draw2d());
            assert_eq!(bar, tokens.track_swatch(idx).accent_bar_draw2d());
            assert_eq!(label, tokens.track_swatch(idx).label_draw2d());
            assert!(!track_color_label(idx as u8).is_empty());
        }
    }

    assert_eq!(
        track_color_draw(PAD_CYAN_COLOR_INDEX, true),
        Draw2dColor::Rgba(PAD_CYAN_DARK_RGBA)
    );
    assert_eq!(
        track_color_draw(PAD_CYAN_COLOR_INDEX, false),
        Draw2dColor::Rgba(PAD_CYAN_LIGHT_RGBA)
    );

    let dir = unique_test_dir("host_roundtrip");
    let path = dir.join("studio-theme.json");
    let _ = fs::remove_dir_all(&dir);

    let mut host = DawThemeHost::new(ThemeKind::Dark, &path);
    for id in DawThemeId::ALL {
        let (_outcome, dirty) = host.apply_daw_theme(id).expect("apply daw theme");
        assert!(dirty.contains(DirtyFlags::PAINT));
        assert_eq!(host.active_daw_theme(), id);
        assert_eq!(host.active_tokens().id, id);

        let exported = host.export_host_state();
        assert_eq!(exported.schema_version, DAW_THEME_HOST_STATE_SCHEMA_VERSION);
        assert_eq!(exported.theme_id, id);
        if id.is_high_contrast() {
            assert!(!exported.transparency_enabled);
            let resolved = host.resolved_theme().expect("resolved high contrast");
            assert_eq!(resolved.theme_kind, ThemeKind::HighContrast);
            assert_eq!(resolved.surface.effective_style, SurfaceStyle::Solid);
        }

        let json_str = serde_json::to_string(&exported).expect("serialize host state");
        let parsed: DawThemeHostState =
            serde_json::from_str(&json_str).expect("deserialize host state");
        assert_eq!(parsed, exported);

        let mut restored_host = DawThemeHost::new(ThemeKind::Dark, &path);
        let _ = restored_host
            .restore_host_state(&parsed)
            .expect("restore host state");
        assert_eq!(restored_host.active_daw_theme(), id);
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn m9_theme_ssot_offscreen_render_four_themes_and_export_screenshots() {
    let dump_dir = std::env::var("UNBOUND_THEME_SSOT_DUMP_DIR")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from);
    if let Some(dir) = &dump_dir {
        fs::create_dir_all(dir).expect("create screenshot dump dir");
    }

    let cases = [
        (
            "theme_ssot_dark_1280x800",
            DawThemeId::Dark,
            1280u32,
            800u32,
        ),
        (
            "theme_ssot_light_1280x800",
            DawThemeId::Light,
            1280u32,
            800u32,
        ),
        (
            "theme_ssot_warm_analog_1280x800",
            DawThemeId::WarmAnalog,
            1280u32,
            800u32,
        ),
        (
            "theme_ssot_high_contrast_1024x720",
            DawThemeId::HighContrast,
            1024u32,
            720u32,
        ),
    ];

    let mut dark_img = None;
    let mut light_img = None;
    let mut warm_img = None;

    for (name, theme_id, w, h) in cases {
        let tokens = tokens_for(theme_id);
        let cmds = build_theme_ssot_canvas_commands(tokens, (w - 32) as f32, (h - 178) as f32);
        assert!(cmds.len() >= 60);

        let app = ThemeSsotShowcaseApp::new(theme_id, w as f32, h as f32, 1.0);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, w, h) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness.render_frame(0.0).expect("render theme ssot frame");

        let root_rect = harness
            .runtime_mut()
            .widget_rect(KEY_THEME_SSOT_SHOWCASE_ROOT)
            .expect("showcase root rect");
        let canvas_rect = harness
            .runtime_mut()
            .widget_rect(KEY_THEME_SSOT_CANVAS)
            .expect("showcase canvas rect");
        assert!(root_rect.size.x >= 900.0);
        assert!(canvas_rect.size.x >= 800.0);
        assert!(canvas_rect.size.y >= 400.0);

        let full = Rect::new(0.0, 0.0, w as f32, h as f32);
        assert!(!img.region_is_uniform(full));

        if let Some(dir) = &dump_dir {
            img.save_png(dir.join(format!("{name}.png")))
                .expect("save theme ssot screenshot png");
        }

        match theme_id {
            DawThemeId::Dark => dark_img = Some(img),
            DawThemeId::Light => light_img = Some(img),
            DawThemeId::WarmAnalog => warm_img = Some(img),
            DawThemeId::HighContrast => {}
        }
    }

    if let (Some(dark), Some(light), Some(warm)) = (&dark_img, &light_img, &warm_img) {
        let full = Rect::new(0.0, 0.0, 1280.0, 800.0);
        assert!(dark.diff_region_ratio(light, full, 4) > 0.05);
        assert!(dark.diff_region_ratio(warm, full, 4) > 0.01);
        assert!(light.diff_region_ratio(warm, full, 4) > 0.05);
    }
}

#[test]
fn m9_theme_ssot_chinese_copy_natural_guard() {
    for id in DawThemeId::ALL {
        for text in [
            id.display_name(),
            id.short_name(),
            id.tagline(),
            id.recommended_environment(),
        ] {
            assert!(!text.trim().is_empty());
            assert!(
                text.chars()
                    .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch)),
                "expected natural Chinese text: {text}"
            );
        }
    }
    assert!(UI_COPY_CATALOG.len() >= 60);
}
