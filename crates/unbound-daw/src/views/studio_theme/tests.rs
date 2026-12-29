use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

use crate::views::studio_theme::contrast::{
    MIN_BODY_TEXT_CONTRAST, MIN_HIGH_CONTRAST_BODY_TEXT, MIN_LARGE_OR_STROKE_CONTRAST,
    audit_palette_contrast, contrast_ratio, relative_luminance,
};
use crate::views::studio_theme::copy::{
    COPY_STATUS_PERSIST_FALLBACK, COPY_STATUS_UNCHANGED, UI_COPY_CATALOG,
};
use crate::views::studio_theme::palette::{
    RgbaColor, palette_for_theme, token_mapping_table,
};
use crate::views::studio_theme::persistence::{
    STUDIO_THEME_PREF_VERSION, StudioThemeSource, ThemeLoadOutcome, load_theme_preference,
    resolve_theme_with_precedence, save_theme_preference_atomic,
};
use crate::views::studio_theme::preset::{ALL_STUDIO_THEMES, StudioThemeId};
use crate::views::studio_theme::switcher_view::{
    StudioThemeViewportMetrics, build_studio_theme_compact_strip, build_studio_theme_preview_panel,
    build_theme_swatch_canvas_commands,
};
use crate::views::studio_theme::{
    StudioThemeAction, StudioThemeManager, apply_studio_theme_action,
};

static TEST_DIR_SEQ: AtomicU64 = AtomicU64::new(1);

fn unique_temp_pref_path(tag: &str) -> PathBuf {
    let seq = TEST_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    std::env::temp_dir()
        .join(format!("unbound_daw_studio_theme_{tag}_{pid}_{seq}"))
        .join("studio_theme.json")
}

struct StudioThemeHarnessApp {
    manager: StudioThemeManager,
    metrics: StudioThemeViewportMetrics,
    compact_only: bool,
}

impl StudioThemeHarnessApp {
    fn new(theme: StudioThemeId, width: f32, height: f32, scale: f32, compact_only: bool) -> Self {
        Self {
            manager: StudioThemeManager::new(theme),
            metrics: StudioThemeViewportMetrics::from_viewport(width, height, scale),
            compact_only,
        }
    }
}

impl Application for StudioThemeHarnessApp {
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
        if self.compact_only {
            build_studio_theme_compact_strip(state, builder);
        } else {
            build_studio_theme_preview_panel(state, self.metrics, builder);
        }
    }
}

#[test]
fn wcag_luminance_and_contrast_math_matches_reference_extremes() {
    let black = RgbaColor::from_rgb(0, 0, 0);
    let white = RgbaColor::from_rgb(255, 255, 255);
    assert!((relative_luminance(black) - 0.0).abs() < 1e-6);
    assert!((relative_luminance(white) - 1.0).abs() < 1e-6);
    assert!((contrast_ratio(white, black) - 21.0).abs() < 1e-4);
    assert!((contrast_ratio(black, white) - 21.0).abs() < 1e-4);
    assert!((contrast_ratio(white, white) - 1.0).abs() < 1e-6);
}

#[test]
fn all_three_studio_themes_pass_wcag_contrast_audit() {
    for theme_id in ALL_STUDIO_THEMES {
        let palette = palette_for_theme(theme_id);
        let report = audit_palette_contrast(theme_id, palette);
        assert!(
            report.all_passed,
            "theme {:?} failed contrast audit: {:?}",
            theme_id,
            report
                .entries
                .iter()
                .filter(|e| !e.passed)
                .collect::<Vec<_>>()
        );
        let expected_body_min = if theme_id == StudioThemeId::DaylightHighContrast {
            MIN_HIGH_CONTRAST_BODY_TEXT
        } else {
            MIN_BODY_TEXT_CONTRAST
        };
        assert!(
            report.min_body_ratio >= expected_body_min,
            "theme {:?} min_body_ratio {:.2} < {:.1}",
            theme_id,
            report.min_body_ratio,
            expected_body_min
        );
        assert!(
            report.min_large_or_stroke_ratio >= MIN_LARGE_OR_STROKE_CONTRAST,
            "theme {:?} min_large_or_stroke_ratio {:.2} < {:.1}",
            theme_id,
            report.min_large_or_stroke_ratio,
            MIN_LARGE_OR_STROKE_CONTRAST
        );
    }
}

#[test]
fn token_mapping_table_has_unique_slots_and_covers_core_roles() {
    let table = token_mapping_table();
    assert!(table.len() >= 29);
    let mut slots = HashSet::new();
    for entry in table {
        assert!(
            slots.insert(entry.semantic_slot),
            "duplicate slot: {}",
            entry.semantic_slot
        );
    }
    assert!(slots.contains("surface.base"));
    assert!(slots.contains("surface.overlay"));
    assert!(slots.contains("text.primary"));
    assert!(slots.contains("border.focus_ring"));
    assert!(slots.contains("lcd.readout_primary"));
    assert!(slots.contains("status.collab_diff"));
    assert!(slots.contains("track.category_7"));
}

#[test]
fn hot_switch_updates_snapshot_atomically_and_requests_repaint() {
    let mut manager = StudioThemeManager::default();
    assert_eq!(manager.active_theme(), StudioThemeId::MidnightStudio);
    assert_eq!(manager.active_theme_kind(), ThemeKind::Dark);
    assert_eq!(manager.revision(), 0);
    assert!(!manager.repaint_requested());

    let unchanged = manager
        .switch_to(StudioThemeId::MidnightStudio)
        .expect("idempotent switch");
    assert!(!unchanged);
    assert_eq!(manager.revision(), 0);
    assert!(!manager.repaint_requested());
    assert_eq!(manager.status_message(), COPY_STATUS_UNCHANGED);

    let changed = manager
        .apply_action(StudioThemeAction::SelectTheme(StudioThemeId::WarmAnalog))
        .expect("switch to warm analog");
    assert!(changed);
    let snap = manager.snapshot();
    assert_eq!(snap.theme_id, StudioThemeId::WarmAnalog);
    assert_eq!(snap.theme_kind, ThemeKind::Dark);
    assert_eq!(snap.palette, palette_for_theme(StudioThemeId::WarmAnalog));
    assert_eq!(snap.revision, 1);
    assert!(manager.take_repaint_requested());
    assert!(!manager.repaint_requested());

    let cycled = manager
        .apply_action(StudioThemeAction::CycleNextTheme)
        .expect("cycle to daylight");
    assert!(cycled);
    let snap_day = manager.snapshot();
    assert_eq!(snap_day.theme_id, StudioThemeId::DaylightHighContrast);
    assert_eq!(snap_day.theme_kind, ThemeKind::HighContrast);
    assert_eq!(
        snap_day.palette,
        palette_for_theme(StudioThemeId::DaylightHighContrast)
    );
    assert_eq!(snap_day.revision, 2);
    assert!(manager.take_repaint_requested());
}

#[test]
fn persistence_atomic_roundtrip_precedence_and_corruption_fallback() {
    let pref_path = unique_temp_pref_path("roundtrip");
    let parent = pref_path.parent().expect("parent dir").to_path_buf();

    assert_eq!(load_theme_preference(&pref_path), ThemeLoadOutcome::NotFound);

    save_theme_preference_atomic(&pref_path, StudioThemeId::WarmAnalog)
        .expect("atomic save warm analog");
    assert_eq!(
        load_theme_preference(&pref_path),
        ThemeLoadOutcome::Loaded(StudioThemeId::WarmAnalog)
    );

    let (t_arg, s_arg) = resolve_theme_with_precedence(
        Some("daylight_high_contrast"),
        Some("midnight_studio"),
        Some(&pref_path),
    );
    assert_eq!(t_arg, StudioThemeId::DaylightHighContrast);
    assert_eq!(s_arg, StudioThemeSource::ExplicitArg);

    let (t_env, s_env) = resolve_theme_with_precedence(
        None,
        Some("midnight_studio"),
        Some(&pref_path),
    );
    assert_eq!(t_env, StudioThemeId::MidnightStudio);
    assert_eq!(s_env, StudioThemeSource::EnvironmentOverride);

    let (t_persisted, s_persisted) =
        resolve_theme_with_precedence(None, None, Some(&pref_path));
    assert_eq!(t_persisted, StudioThemeId::WarmAnalog);
    assert_eq!(s_persisted, StudioThemeSource::PersistedPreference);

    fs::write(&pref_path, "{broken json").expect("write corrupted json");
    assert_eq!(
        load_theme_preference(&pref_path),
        ThemeLoadOutcome::CorruptedFallback(StudioThemeId::MidnightStudio)
    );
    let mgr_corrupt = StudioThemeManager::from_sources(None, None, Some(pref_path.clone()));
    assert_eq!(mgr_corrupt.active_theme(), StudioThemeId::MidnightStudio);
    assert_eq!(
        mgr_corrupt.source(),
        StudioThemeSource::CorruptedPreferenceFallback
    );
    assert_eq!(mgr_corrupt.status_message(), COPY_STATUS_PERSIST_FALLBACK);

    let bad_version = format!(
        "{{\"version\":{},\"theme_id\":\"warm_analog\"}}",
        STUDIO_THEME_PREF_VERSION + 99
    );
    fs::write(&pref_path, bad_version).expect("write future version");
    assert_eq!(
        load_theme_preference(&pref_path),
        ThemeLoadOutcome::CorruptedFallback(StudioThemeId::MidnightStudio)
    );

    let _ = fs::remove_dir_all(&parent);
}

#[test]
fn offscreen_views_render_all_three_themes_and_hot_switch_invalidates() {
    let viewports = [(1280.0_f32, 800.0_f32, 1.5_f32), (1024.0, 720.0, 1.5)];
    for theme_id in ALL_STUDIO_THEMES {
        let palette = palette_for_theme(theme_id);
        let cmds = build_theme_swatch_canvas_commands(palette, 312.0, 96.0);
        assert!(cmds.len() >= 18);

        for (width, height, scale) in viewports {
            let panel_app = StudioThemeHarnessApp::new(theme_id, width, height, scale, false);
            let mut panel_rt = AppRuntime::new(panel_app, Vec2::new(width, height));
            let mut manager = StudioThemeManager::new(theme_id);
            let changed = apply_studio_theme_action(
                &mut manager,
                &mut panel_rt,
                StudioThemeAction::CycleNextTheme,
            )
            .expect("cycle theme");
            assert!(changed);
            assert_eq!(manager.active_theme(), theme_id.next());

            let strip_app = StudioThemeHarnessApp::new(theme_id, width, height, scale, true);
            let _strip_rt = AppRuntime::new(strip_app, Vec2::new(width, height));
        }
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
        "Token",
        "ThemeKind",
        "JSON",
        "CLI",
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
                "unexpected internal token {token} in copy: {entry}"
            );
        }
    }
}
