use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_daw::views::studio_theme::{
    ALL_STUDIO_THEMES, MIN_BODY_TEXT_CONTRAST, MIN_HIGH_CONTRAST_BODY_TEXT,
    MIN_LARGE_OR_STROKE_CONTRAST, StudioThemeAction, StudioThemeId, StudioThemeManager,
    StudioThemeSource, StudioThemeViewportMetrics, ThemeLoadOutcome, UI_COPY_CATALOG,
    apply_studio_theme_action, audit_palette_contrast, build_studio_theme_compact_strip,
    build_studio_theme_preview_panel, build_theme_swatch_canvas_commands, load_theme_preference,
    palette_for_theme, resolve_theme_with_precedence, token_mapping_table,
};
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

static INTEG_DIR_SEQ: AtomicU64 = AtomicU64::new(1);

fn temp_pref_file(label: &str) -> PathBuf {
    let seq = INTEG_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    std::env::temp_dir()
        .join(format!("unbound_daw_m5_studio_theme_{label}_{pid}_{seq}"))
        .join("studio_theme.json")
}

struct ThemePreviewIntegrationApp {
    manager: StudioThemeManager,
    metrics: StudioThemeViewportMetrics,
}

impl ThemePreviewIntegrationApp {
    fn new(manager: StudioThemeManager, width: f32, height: f32, scale: f32) -> Self {
        Self {
            manager,
            metrics: StudioThemeViewportMetrics::from_viewport(width, height, scale),
        }
    }
}

impl Application for ThemePreviewIntegrationApp {
    type State = StudioThemeManager;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.manager.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<StudioThemeAction>(ctx) {
            let _ = state.apply_action(action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_studio_theme_compact_strip(state, builder);
        build_studio_theme_preview_panel(state, self.metrics, builder);
    }
}

#[test]
fn m5_studio_theme_end_to_end_persistence_precedence_and_hot_switch() {
    let pref_path = temp_pref_file("e2e");
    let parent = pref_path.parent().expect("temp parent").to_path_buf();

    let mut manager = StudioThemeManager::from_sources(None, None, Some(pref_path.clone()));
    assert_eq!(manager.active_theme(), StudioThemeId::MidnightStudio);
    assert_eq!(manager.active_theme_kind(), ThemeKind::Dark);
    assert_eq!(manager.source(), StudioThemeSource::DefaultFallback);

    let app = ThemePreviewIntegrationApp::new(manager.clone(), 1280.0, 800.0, 1.5);
    let mut runtime = AppRuntime::new(app, Vec2::new(1280.0, 800.0));

    let switched_warm = apply_studio_theme_action(
        &mut manager,
        &mut runtime,
        StudioThemeAction::SelectTheme(StudioThemeId::WarmAnalog),
    )
    .expect("switch to warm analog");
    assert!(switched_warm);
    assert_eq!(manager.active_theme(), StudioThemeId::WarmAnalog);
    assert_eq!(manager.revision(), 1);
    assert!(manager.take_repaint_requested());
    assert_eq!(
        load_theme_preference(&pref_path),
        ThemeLoadOutcome::Loaded(StudioThemeId::WarmAnalog)
    );

    let reloaded = StudioThemeManager::from_sources(None, None, Some(pref_path.clone()));
    assert_eq!(reloaded.active_theme(), StudioThemeId::WarmAnalog);
    assert_eq!(reloaded.source(), StudioThemeSource::PersistedPreference);

    let (env_theme, env_src) =
        resolve_theme_with_precedence(None, Some("daylight_high_contrast"), Some(&pref_path));
    assert_eq!(env_theme, StudioThemeId::DaylightHighContrast);
    assert_eq!(env_src, StudioThemeSource::EnvironmentOverride);

    let (arg_theme, arg_src) = resolve_theme_with_precedence(
        Some("midnight_studio"),
        Some("daylight_high_contrast"),
        Some(&pref_path),
    );
    assert_eq!(arg_theme, StudioThemeId::MidnightStudio);
    assert_eq!(arg_src, StudioThemeSource::ExplicitArg);

    let switched_daylight = apply_studio_theme_action(
        &mut manager,
        &mut runtime,
        StudioThemeAction::SelectTheme(StudioThemeId::DaylightHighContrast),
    )
    .expect("switch to daylight");
    assert!(switched_daylight);
    assert_eq!(manager.active_theme(), StudioThemeId::DaylightHighContrast);
    assert_eq!(manager.active_theme_kind(), ThemeKind::HighContrast);
    assert_eq!(manager.revision(), 2);

    fs::write(&pref_path, "corrupted_payload").expect("corrupt pref file");
    let recovered = StudioThemeManager::from_sources(None, None, Some(pref_path.clone()));
    assert_eq!(recovered.active_theme(), StudioThemeId::MidnightStudio);
    assert_eq!(
        recovered.source(),
        StudioThemeSource::CorruptedPreferenceFallback
    );

    let _ = fs::remove_dir_all(&parent);
}

#[test]
fn m5_studio_theme_all_presets_contrast_tokens_and_offscreen_render() {
    assert!(token_mapping_table().len() >= 29);
    assert!(!UI_COPY_CATALOG.is_empty());

    for theme_id in ALL_STUDIO_THEMES {
        let palette = palette_for_theme(theme_id);
        let report = audit_palette_contrast(theme_id, palette);
        assert!(report.all_passed);
        if theme_id == StudioThemeId::DaylightHighContrast {
            assert!(report.min_body_ratio >= MIN_HIGH_CONTRAST_BODY_TEXT);
        } else {
            assert!(report.min_body_ratio >= MIN_BODY_TEXT_CONTRAST);
        }
        assert!(report.min_large_or_stroke_ratio >= MIN_LARGE_OR_STROKE_CONTRAST);

        let swatch_cmds = build_theme_swatch_canvas_commands(palette, 300.0, 92.0);
        assert!(!swatch_cmds.is_empty());

        for (w, h, scale) in [(1280.0_f32, 800.0_f32, 1.5_f32), (1024.0, 720.0, 1.5)] {
            let mgr = StudioThemeManager::new(theme_id);
            let app = ThemePreviewIntegrationApp::new(mgr, w, h, scale);
            let _rt = AppRuntime::new(app, Vec2::new(w, h));
        }
    }
}
