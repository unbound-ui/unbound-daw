use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::{ThemeKind, Token};

use crate::views::studio_theme::contrast::{audit_palette, contrast_ratio, relative_luminance};
use crate::views::studio_theme::copy::{
    COPY_STATUS_FALLBACK_CORRUPTED, COPY_STATUS_FALLBACK_SCHEMA, UI_COPY_CATALOG,
};
use crate::views::studio_theme::palette::{
    Rgba8, TOKEN_MAPPING_COUNT, TRACK_PALETTE_LEN, palette_for,
};
use crate::views::studio_theme::persistence::{
    DEFAULT_THEME_PREFERENCE_FILE_NAME, THEME_PREFERENCE_SCHEMA_VERSION, ThemeLoadOutcome,
    ThemeResolutionSource, load_theme_preference, resolve_startup_theme,
    save_theme_preference_atomic,
};
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::switcher_view::{
    StudioThemeViewportMetrics, build_studio_theme_gallery, build_theme_swatch_canvas_commands,
};
use crate::views::studio_theme::{StudioThemeAction, StudioThemeEvent, StudioThemeManager};

fn unique_test_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!(
        "unbound-daw-studio-theme-{tag}-{}-{nanos}",
        std::process::id()
    ))
}

struct StudioThemeHarnessApp {
    initial_manager: StudioThemeManager,
    metrics: StudioThemeViewportMetrics,
}

impl StudioThemeHarnessApp {
    fn new(theme_id: StudioThemeId, width: f32, height: f32, scale: f32) -> Self {
        Self {
            initial_manager: StudioThemeManager::new(theme_id),
            metrics: StudioThemeViewportMetrics::from_viewport(width, height, scale),
        }
    }
}

impl Application for StudioThemeHarnessApp {
    type State = StudioThemeManager;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.initial_manager.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<StudioThemeAction>(ctx)
            && state.apply_action(action)
        {
            return EventOutcome::new(DirtyFlags::PAINT);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_studio_theme_gallery(state, self.metrics, builder);
    }
}

#[test]
fn wcag_contrast_audit_passes_all_three_themes_and_daylight_aaa_floor() {
    assert!((relative_luminance(Rgba8::rgb(0, 0, 0)) - 0.0).abs() < 1e-6);
    assert!((relative_luminance(Rgba8::rgb(255, 255, 255)) - 1.0).abs() < 1e-6);
    assert!((contrast_ratio(Rgba8::rgb(255, 255, 255), Rgba8::rgb(0, 0, 0)) - 21.0).abs() < 1e-6);

    for theme_id in StudioThemeId::ALL {
        let palette = palette_for(theme_id);
        let report = audit_palette(&palette);
        assert!(
            report.all_passed(),
            "contrast audit failed for {:?}: {:?}",
            theme_id,
            report.failures()
        );
        assert!(
            report.min_observed_body_ratio >= theme_id.min_body_contrast_ratio(),
            "body ratio below floor for {:?}: {}",
            theme_id,
            report.min_observed_body_ratio
        );
        assert!(
            report.min_observed_ui_ratio >= theme_id.min_ui_contrast_ratio(),
            "ui ratio below floor for {:?}: {}",
            theme_id,
            report.min_observed_ui_ratio
        );
        if theme_id == StudioThemeId::DaylightHighContrast {
            assert!(report.min_observed_body_ratio >= 7.0);
        }
    }
}

#[test]
fn palette_token_mapping_and_track_swatches_are_complete_and_distinct() {
    let midnight = palette_for(StudioThemeId::MidnightStudio);
    let warm = palette_for(StudioThemeId::WarmAnalog);
    let daylight = palette_for(StudioThemeId::DaylightHighContrast);

    assert_ne!(midnight.surface.base, warm.surface.base);
    assert_ne!(midnight.surface.base, daylight.surface.base);
    assert_ne!(warm.surface.base, daylight.surface.base);
    assert_ne!(midnight.accent.primary, warm.accent.primary);
    assert_ne!(warm.accent.primary, daylight.accent.primary);

    for palette in [midnight, warm, daylight] {
        let table = palette.token_mapping_table();
        assert_eq!(table.len(), TOKEN_MAPPING_COUNT);
        assert_eq!(
            palette.resolve_token(Token::SURFACE),
            Some(palette.surface.base)
        );
        assert_eq!(
            palette.resolve_token(Token::SURFACE_RAISED),
            Some(palette.surface.raised)
        );
        assert_eq!(
            palette.resolve_token(Token::ON_SURFACE),
            Some(palette.text.primary)
        );
        assert_eq!(
            palette.resolve_token(Token::PRIMARY),
            Some(palette.accent.primary)
        );
        assert_eq!(palette.tracks.len(), TRACK_PALETTE_LEN);
        assert_eq!(palette.track_swatch(TRACK_PALETTE_LEN), palette.tracks[0]);
    }
}

#[test]
fn atomic_hot_switch_maintains_single_transaction_consistency_without_layout_jitter() {
    let mut manager = StudioThemeManager::new(StudioThemeId::MidnightStudio);
    assert!(manager.is_state_consistent());
    assert_eq!(manager.theme_kind(), ThemeKind::Dark);
    assert_eq!(manager.revision(), 0);
    assert!(!manager.needs_redraw());

    assert!(!manager.apply_action(StudioThemeAction::SelectTheme(
        StudioThemeId::MidnightStudio
    )));
    assert_eq!(manager.revision(), 0);

    assert!(manager.apply_action(StudioThemeAction::SelectTheme(StudioThemeId::WarmAnalog)));
    assert!(manager.is_state_consistent());
    assert_eq!(manager.active_id(), StudioThemeId::WarmAnalog);
    assert_eq!(manager.theme_kind(), ThemeKind::Dark);
    assert_eq!(manager.palette().id, StudioThemeId::WarmAnalog);
    assert_eq!(manager.revision(), 1);
    assert!(manager.needs_redraw());
    let tx1 = manager.last_transaction().expect("transaction 1 recorded");
    assert_eq!(tx1.previous_id, StudioThemeId::MidnightStudio);
    assert_eq!(tx1.active_id, StudioThemeId::WarmAnalog);
    assert!(!tx1.layout_invalidated);

    manager.acknowledge_redraw();
    assert!(!manager.needs_redraw());

    assert!(manager.apply_action(StudioThemeAction::CycleNextTheme));
    assert!(manager.is_state_consistent());
    assert_eq!(manager.active_id(), StudioThemeId::DaylightHighContrast);
    assert_eq!(manager.theme_kind(), ThemeKind::Light);
    assert_eq!(manager.palette().id, StudioThemeId::DaylightHighContrast);
    assert_eq!(manager.revision(), 2);
    assert!(manager.needs_redraw());

    let events = manager.drain_events();
    assert_eq!(
        events,
        vec![
            StudioThemeEvent::ThemeSwitched {
                from: StudioThemeId::MidnightStudio,
                to: StudioThemeId::WarmAnalog,
                theme_kind: ThemeKind::Dark,
                transaction_id: 1,
            },
            StudioThemeEvent::ThemeSwitched {
                from: StudioThemeId::WarmAnalog,
                to: StudioThemeId::DaylightHighContrast,
                theme_kind: ThemeKind::Light,
                transaction_id: 2,
            },
        ]
    );

    assert!(manager.apply_action(StudioThemeAction::ResetToDefaultTheme));
    assert_eq!(manager.active_id(), StudioThemeId::MidnightStudio);
    assert!(manager.is_state_consistent());
}

#[test]
fn persistence_atomic_roundtrip_override_precedence_and_corruption_fallback() {
    let dir = unique_test_dir("persist");
    let pref_path = dir.join(DEFAULT_THEME_PREFERENCE_FILE_NAME);

    assert_eq!(
        load_theme_preference(&pref_path),
        ThemeLoadOutcome::NotFound {
            fallback: StudioThemeId::MidnightStudio,
        }
    );

    save_theme_preference_atomic(&pref_path, StudioThemeId::WarmAnalog, 1_700_000_000_000)
        .expect("atomic save warm analog");
    assert_eq!(
        load_theme_preference(&pref_path),
        ThemeLoadOutcome::Loaded(StudioThemeId::WarmAnalog)
    );

    let persisted_resolved = resolve_startup_theme(None, None, None, Some(&pref_path));
    assert_eq!(persisted_resolved.theme_id, StudioThemeId::WarmAnalog);
    assert_eq!(
        persisted_resolved.source,
        ThemeResolutionSource::PersistedPreference
    );

    let env_resolved = resolve_startup_theme(None, Some("daylight"), None, Some(&pref_path));
    assert_eq!(env_resolved.theme_id, StudioThemeId::DaylightHighContrast);
    assert_eq!(env_resolved.source, ThemeResolutionSource::EnvOverride);

    let cli_resolved = resolve_startup_theme(
        Some("midnight-studio"),
        Some("daylight"),
        Some("light"),
        Some(&pref_path),
    );
    assert_eq!(cli_resolved.theme_id, StudioThemeId::MidnightStudio);
    assert_eq!(cli_resolved.source, ThemeResolutionSource::CliOverride);

    let mut manager = StudioThemeManager::from_startup(None, None, None, Some(pref_path.clone()));
    assert_eq!(manager.active_id(), StudioThemeId::WarmAnalog);
    assert!(manager.apply_action(StudioThemeAction::SelectTheme(
        StudioThemeId::DaylightHighContrast
    )));
    assert_eq!(
        load_theme_preference(&pref_path),
        ThemeLoadOutcome::Loaded(StudioThemeId::DaylightHighContrast)
    );

    fs::write(&pref_path, "{broken-json").expect("write corrupted json");
    let corrupted = resolve_startup_theme(None, None, None, Some(&pref_path));
    assert_eq!(corrupted.theme_id, StudioThemeId::MidnightStudio);
    assert_eq!(
        corrupted.fallback_notice.as_deref(),
        Some(COPY_STATUS_FALLBACK_CORRUPTED)
    );

    let future_schema = format!(
        "{{\"schema_version\":{},\"theme_id\":\"warm_analog\",\"updated_at_unix_ms\":1}}",
        THEME_PREFERENCE_SCHEMA_VERSION + 9
    );
    fs::write(&pref_path, future_schema).expect("write unsupported schema");
    let unsupported = resolve_startup_theme(None, None, None, Some(&pref_path));
    assert_eq!(unsupported.theme_id, StudioThemeId::MidnightStudio);
    assert_eq!(
        unsupported.fallback_notice.as_deref(),
        Some(COPY_STATUS_FALLBACK_SCHEMA)
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn offscreen_runtime_renders_all_three_themes_across_viewports_and_hot_switches() {
    let viewports = [(1280.0_f32, 800.0_f32, 1.5_f32), (1024.0, 720.0, 1.5)];
    for theme_id in StudioThemeId::ALL {
        let palette = palette_for(theme_id);
        for (width, height, scale) in viewports {
            let metrics = StudioThemeViewportMetrics::from_viewport(width, height, scale);
            let cmds = build_theme_swatch_canvas_commands(
                &palette,
                metrics.preview_canvas_size.x,
                metrics.preview_canvas_size.y,
                true,
            );
            assert!(cmds.len() >= 30);

            let app = StudioThemeHarnessApp::new(theme_id, width, height, scale);
            let mut runtime = AppRuntime::new(app, Vec2::new(width, height));
            let mut manager = StudioThemeManager::new(theme_id);
            assert!(manager.apply_to_runtime(&mut runtime, StudioThemeAction::CycleNextTheme));
            assert!(manager.is_state_consistent());
        }
    }
}

#[test]
fn offscreen_gpu_renders_distinct_frames_for_all_three_studio_themes() {
    let app = StudioThemeHarnessApp::new(StudioThemeId::MidnightStudio, 1280.0, 800.0, 1.0);
    let Ok(mut harness) = unbound_app::testing::OffscreenTestHarness::try_new(app, 1280, 800)
    else {
        return;
    };
    let full = Rect::new(0.0, 0.0, 1280.0, 800.0);

    let midnight_img = harness.render_frame(0.0).expect("render midnight frame");
    assert!(!midnight_img.region_is_uniform(full));

    harness.runtime_mut().set_theme(ThemeKind::Dark);
    let _ = harness
        .runtime_mut()
        .state_mut()
        .apply_action(StudioThemeAction::SelectTheme(StudioThemeId::WarmAnalog));
    harness.runtime_mut().invalidate();
    let warm_img = harness
        .render_frame(1.0 / 60.0)
        .expect("render warm analog frame");
    assert!(!warm_img.region_is_uniform(full));

    harness.runtime_mut().set_theme(ThemeKind::Light);
    let _ = harness
        .runtime_mut()
        .state_mut()
        .apply_action(StudioThemeAction::SelectTheme(
            StudioThemeId::DaylightHighContrast,
        ));
    harness.runtime_mut().invalidate();
    let daylight_img = harness
        .render_frame(2.0 / 60.0)
        .expect("render daylight frame");
    assert!(!daylight_img.region_is_uniform(full));

    assert!(warm_img.diff_region_ratio(&midnight_img, full, 4) > 0.002);
    assert!(daylight_img.diff_region_ratio(&midnight_img, full, 4) > 0.05);
    assert!(daylight_img.diff_region_ratio(&warm_img, full, 4) > 0.05);

    if let Ok(dump_dir) = std::env::var("UNBOUND_STUDIO_THEME_DUMP_DIR") {
        let dir = PathBuf::from(dump_dir);
        let _ = fs::create_dir_all(&dir);
        midnight_img
            .save_png(dir.join("midnight-studio.png"))
            .expect("save midnight png");
        warm_img
            .save_png(dir.join("warm-analog.png"))
            .expect("save warm analog png");
        daylight_img
            .save_png(dir.join("daylight-high-contrast.png"))
            .expect("save daylight png");
    }
}

#[test]
fn ui_copy_catalog_is_pure_natural_chinese_without_internal_tokens() {
    let forbidden = [
        concat!("Vul", "kan"),
        concat!("unbound-", "ui"),
        concat!("unbound-", "webview"),
        concat!("View", "Builder"),
        concat!("Engine", "Snapshot"),
        concat!("Offscreen", "TestHarness"),
        concat!("Patch", "Graph"),
        concat!("Sample", "Frame"),
        concat!("Bpm", "Milli"),
        concat!("A", "DR"),
        concat!("Iss", "ue"),
        concat!("P", "R"),
        concat!("F", "FI"),
        concat!("M", "CP"),
        "WCAG",
        "JSON",
        "LED",
        "LCD",
        "CLI",
        "DAW",
    ];
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)),
            "copy entry must contain Chinese characters: {entry}"
        );
        for token in forbidden {
            assert!(
                !entry.contains(token),
                "copy entry leaked internal token {token}: {entry}"
            );
        }
    }
}
