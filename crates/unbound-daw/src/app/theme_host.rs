use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use unbound_app::capability::ThemeCapabilityService;
use unbound_app::theme_editor_window::{
    ThemeEditorAppFactory, ThemeEditorBridge, ThemeEditorHostEnv, apply_resolved_theme_to_context,
    enforce_safe_editor_theme_on_context, theme_dirty_flags_to_app_dirty_flags,
    theme_editor_window_config_for_locale,
};
use unbound_app::theme_persistence::{
    ThemeLoadOutcome, ThemePersistenceBridge, ThemePersistenceError, ThemeSaveReport,
};
use unbound_app::{
    AppContext, AppRuntime, CapabilityResult, DirtyFlags, HostProfile, InvocationContext, Locale,
};
use unbound_ui::platform::{WindowConfig, WindowId, WindowRole};
use unbound_ui::theme::{
    AccessibilityContext, CornerContext, FloatingSpacingPreset, FloatingTintPreset, ResolvedTheme,
    SurfaceStyle, TabActiveStyle, ThemeDiagnostics, ThemeDirtyFlags, ThemeFile, ThemeKind,
    ThemeMeta, ThemeResolveContext, ThemeRevision, ThemeSet, ThemeStore, ThemeStoreError,
    ThemeUpdateOutcome, apply_l2_accessibility_degradation, safe_theme_file,
};
use unbound_ui::theme_editor::create_theme_editor_app_factory;

use crate::app::DawApp;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens, tokens_for};

pub const ENV_UNBOUND_DAW_THEME_FILE: &str = "UNBOUND_DAW_THEME_FILE";
pub const DAW_APP_DISPLAY_TITLE: &str = "Unbound DAW";
pub const DAW_THEME_FILE_NAME: &str = "studio-theme.json";
pub const DAW_THEME_HOST_STATE_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DawThemeHostState {
    pub schema_version: u32,
    pub theme_id: DawThemeId,
    pub transparency_enabled: bool,
}

impl Default for DawThemeHostState {
    fn default() -> Self {
        Self {
            schema_version: DAW_THEME_HOST_STATE_SCHEMA_VERSION,
            theme_id: DawThemeId::Dark,
            transparency_enabled: true,
        }
    }
}

impl DawThemeHostState {
    #[must_use]
    pub const fn new(theme_id: DawThemeId, transparency_enabled: bool) -> Self {
        Self {
            schema_version: DAW_THEME_HOST_STATE_SCHEMA_VERSION,
            theme_id,
            transparency_enabled: if theme_id.is_high_contrast() {
                false
            } else {
                transparency_enabled
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DawThemePreset {
    MidnightStudio,
    DaylightStudio,
    FloatingGlass,
    HighContrastSafe,
}

impl DawThemePreset {
    pub const ALL: [Self; 4] = [
        Self::MidnightStudio,
        Self::DaylightStudio,
        Self::FloatingGlass,
        Self::HighContrastSafe,
    ];

    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::MidnightStudio => "daw-midnight-studio",
            Self::DaylightStudio => "daw-daylight-studio",
            Self::FloatingGlass => "daw-floating-glass",
            Self::HighContrastSafe => "daw-high-contrast-safe",
        }
    }

    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::MidnightStudio => "暗房工作室",
            Self::DaylightStudio => "日光工作室",
            Self::FloatingGlass => "悬浮玻璃工作室",
            Self::HighContrastSafe => "高对比度无障碍",
        }
    }

    #[must_use]
    pub const fn theme_kind(self) -> ThemeKind {
        match self {
            Self::MidnightStudio | Self::FloatingGlass => ThemeKind::Dark,
            Self::DaylightStudio => ThemeKind::Light,
            Self::HighContrastSafe => ThemeKind::HighContrast,
        }
    }

    #[must_use]
    pub const fn for_theme_kind(kind: ThemeKind) -> Self {
        match kind {
            ThemeKind::Dark => Self::MidnightStudio,
            ThemeKind::Light => Self::DaylightStudio,
            ThemeKind::HighContrast => Self::HighContrastSafe,
        }
    }

    #[must_use]
    pub const fn for_daw_theme(id: DawThemeId) -> Self {
        match id {
            DawThemeId::Dark | DawThemeId::WarmAnalog => Self::MidnightStudio,
            DawThemeId::Light => Self::DaylightStudio,
            DawThemeId::HighContrast => Self::HighContrastSafe,
        }
    }

    #[must_use]
    pub fn to_theme_file(self) -> ThemeFile {
        match self {
            Self::MidnightStudio => {
                let mut meta = ThemeMeta::new(self.slug(), self.display_name());
                meta.base_theme = Some(ThemeKind::Dark);
                let mut file = ThemeFile::new(meta);
                file.intents.theme_kind = Some(ThemeKind::Dark);
                file.intents.tint_preset = Some(FloatingTintPreset::Obsidian);
                file.intents.surface_style = Some(SurfaceStyle::Acrylic);
                file.intents.spacing_preset = Some(FloatingSpacingPreset::Compact);
                file.intents.tab_active_style = Some(TabActiveStyle::TranslucentAccentBorder);
                file.intents.accent_srgb = Some([0.19, 0.56, 0.96, 1.0]);
                file.overlays.surface_opacity = Some(0.84);
                file.overlays.blur_radius = Some(24.0);
                file.overlays.border_opacity = Some(0.18);
                file
            }
            Self::DaylightStudio => {
                let mut meta = ThemeMeta::new(self.slug(), self.display_name());
                meta.base_theme = Some(ThemeKind::Light);
                let mut file = ThemeFile::new(meta);
                file.intents.theme_kind = Some(ThemeKind::Light);
                file.intents.tint_preset = Some(FloatingTintPreset::WarmPaper);
                file.intents.surface_style = Some(SurfaceStyle::Acrylic);
                file.intents.spacing_preset = Some(FloatingSpacingPreset::Standard);
                file.intents.tab_active_style = Some(TabActiveStyle::SolidAccent);
                file.intents.accent_srgb = Some([0.08, 0.44, 0.84, 1.0]);
                file.overlays.surface_opacity = Some(0.88);
                file.overlays.blur_radius = Some(20.0);
                file.overlays.border_opacity = Some(0.16);
                file
            }
            Self::FloatingGlass => {
                let mut meta = ThemeMeta::new(self.slug(), self.display_name());
                meta.base_theme = Some(ThemeKind::Dark);
                let mut file = ThemeFile::new(meta);
                file.intents.theme_kind = Some(ThemeKind::Dark);
                file.intents.tint_preset = Some(FloatingTintPreset::DeepClear);
                file.intents.surface_style = Some(SurfaceStyle::Acrylic);
                file.intents.spacing_preset = Some(FloatingSpacingPreset::Compact);
                file.intents.tab_active_style = Some(TabActiveStyle::TranslucentAccentBorder);
                file.intents.accent_srgb = Some([0.24, 0.64, 0.98, 1.0]);
                file.overlays.surface_opacity = Some(0.76);
                file.overlays.blur_radius = Some(30.0);
                file.overlays.saturation = Some(1.25);
                file.overlays.luminosity_opacity = Some(0.32);
                file
            }
            Self::HighContrastSafe => {
                let mut file = safe_theme_file(ThemeKind::HighContrast);
                let mut meta = ThemeMeta::new(self.slug(), self.display_name());
                meta.base_theme = Some(ThemeKind::HighContrast);
                file.meta = meta;
                file.intents.theme_kind = Some(ThemeKind::HighContrast);
                file.intents.surface_style = Some(SurfaceStyle::Solid);
                file
            }
        }
    }
}

#[must_use]
pub fn default_theme_file_path() -> PathBuf {
    if let Ok(explicit) = std::env::var(ENV_UNBOUND_DAW_THEME_FILE) {
        let trimmed = explicit.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME")
        && !xdg.trim().is_empty()
    {
        return PathBuf::from(xdg)
            .join("unbound-daw")
            .join(DAW_THEME_FILE_NAME);
    }
    if let Ok(appdata) = std::env::var("APPDATA")
        && !appdata.trim().is_empty()
    {
        return PathBuf::from(appdata)
            .join("unbound-daw")
            .join(DAW_THEME_FILE_NAME);
    }
    if let Ok(home) = std::env::var("HOME")
        && !home.trim().is_empty()
    {
        return PathBuf::from(home)
            .join(".config")
            .join("unbound-daw")
            .join(DAW_THEME_FILE_NAME);
    }
    std::env::temp_dir()
        .join("unbound-daw")
        .join(DAW_THEME_FILE_NAME)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OwnedFloatingWindowKind {
    ThemeEditor,
    DetachedMixer,
    DetachedPianoRoll,
    Custom(u32),
}

impl OwnedFloatingWindowKind {
    #[must_use]
    pub const fn is_singleton(self) -> bool {
        matches!(
            self,
            Self::ThemeEditor | Self::DetachedMixer | Self::DetachedPianoRoll
        )
    }

    #[must_use]
    pub const fn default_chinese_title(self) -> &'static str {
        match self {
            Self::ThemeEditor => "主题编辑器",
            Self::DetachedMixer => "独立混音台",
            Self::DetachedPianoRoll => "独立钢琴卷帘",
            Self::Custom(_) => "独立工作区浮窗",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnedFloatingWindowSpec {
    pub kind: OwnedFloatingWindowKind,
    pub title: String,
    pub width: u32,
    pub height: u32,
    pub min_width: u32,
    pub min_height: u32,
    pub resizable: bool,
    pub decorations: bool,
    pub role: WindowRole,
}

impl OwnedFloatingWindowSpec {
    #[must_use]
    pub fn theme_editor() -> Self {
        let base = theme_editor_window_config_for_locale(DAW_APP_DISPLAY_TITLE, None, Locale::ZhCn);
        Self {
            kind: OwnedFloatingWindowKind::ThemeEditor,
            title: base.title,
            width: base.width,
            height: base.height,
            min_width: base.min_width,
            min_height: base.min_height,
            resizable: base.resizable,
            decorations: base.decorations,
            role: base.role,
        }
    }

    #[must_use]
    pub fn detached_mixer() -> Self {
        Self {
            kind: OwnedFloatingWindowKind::DetachedMixer,
            title: format!(
                "{} - {DAW_APP_DISPLAY_TITLE}",
                OwnedFloatingWindowKind::DetachedMixer.default_chinese_title()
            ),
            width: 1120,
            height: 520,
            min_width: 720,
            min_height: 360,
            resizable: true,
            decorations: false,
            role: WindowRole::Standard,
        }
    }

    #[must_use]
    pub fn detached_piano_roll() -> Self {
        Self {
            kind: OwnedFloatingWindowKind::DetachedPianoRoll,
            title: format!(
                "{} - {DAW_APP_DISPLAY_TITLE}",
                OwnedFloatingWindowKind::DetachedPianoRoll.default_chinese_title()
            ),
            width: 1160,
            height: 680,
            min_width: 760,
            min_height: 440,
            resizable: true,
            decorations: false,
            role: WindowRole::Standard,
        }
    }

    #[must_use]
    pub fn build_window_config(&self, owner: Option<WindowId>) -> WindowConfig {
        if self.kind == OwnedFloatingWindowKind::ThemeEditor {
            return theme_editor_window_config_for_locale(
                DAW_APP_DISPLAY_TITLE,
                owner,
                Locale::ZhCn,
            );
        }
        let raw = WindowConfig {
            title: self.title.clone(),
            width: self.width,
            height: self.height,
            resizable: self.resizable,
            decorations: self.decorations,
            min_width: self.min_width,
            min_height: self.min_height,
            visible: true,
            role: self.role,
            ..WindowConfig::default()
        }
        .with_owner(owner);
        HostProfile::DesktopApp
            .capabilities()
            .apply_to_window_config(raw)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OwnedWindowRegistration {
    pub kind: OwnedFloatingWindowKind,
    pub owner: Option<WindowId>,
    pub window_id: Option<WindowId>,
    pub config: WindowConfig,
}

#[derive(Debug, Default)]
pub struct OwnedWindowRegistry {
    entries: BTreeMap<OwnedFloatingWindowKind, OwnedWindowRegistration>,
}

impl OwnedWindowRegistry {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn request_open(
        &mut self,
        spec: &OwnedFloatingWindowSpec,
        owner: Option<WindowId>,
    ) -> (WindowConfig, bool) {
        if spec.kind.is_singleton()
            && let Some(existing) = self.entries.get(&spec.kind)
        {
            return (existing.config.clone(), false);
        }
        let config = spec.build_window_config(owner);
        self.entries.insert(
            spec.kind,
            OwnedWindowRegistration {
                kind: spec.kind,
                owner,
                window_id: None,
                config: config.clone(),
            },
        );
        (config, true)
    }

    pub fn attach_window_id(&mut self, kind: OwnedFloatingWindowKind, window_id: WindowId) -> bool {
        if let Some(entry) = self.entries.get_mut(&kind) {
            entry.window_id = Some(window_id);
            true
        } else {
            false
        }
    }

    pub fn mark_closed(&mut self, kind: OwnedFloatingWindowKind) -> bool {
        self.entries.remove(&kind).is_some()
    }

    #[must_use]
    pub fn is_open(&self, kind: OwnedFloatingWindowKind) -> bool {
        self.entries.contains_key(&kind)
    }

    #[must_use]
    pub fn get(&self, kind: OwnedFloatingWindowKind) -> Option<&OwnedWindowRegistration> {
        self.entries.get(&kind)
    }

    #[must_use]
    pub fn open_count(&self) -> usize {
        self.entries.len()
    }
}

pub struct DawThemeHost {
    store: ThemeStore,
    persistence: ThemePersistenceBridge,
    editor_bridge: ThemeEditorBridge,
    capability_service: ThemeCapabilityService,
    owned_windows: OwnedWindowRegistry,
    active_daw_theme: DawThemeId,
    mutation_pending: Arc<AtomicBool>,
    pending_theme_dirty: Arc<Mutex<ThemeDirtyFlags>>,
    synced_revision: Option<ThemeRevision>,
    synced_theme_kind: Option<ThemeKind>,
    synced_transparency: Option<bool>,
    last_load_outcome: Option<ThemeLoadOutcome>,
    clock_epoch: Instant,
}

impl DawThemeHost {
    #[must_use]
    pub fn new(initial_theme: ThemeKind, theme_file_path: impl Into<PathBuf>) -> Self {
        let path = theme_file_path.into();
        let initial_preset = DawThemePreset::for_theme_kind(initial_theme);
        let resolve_ctx = ThemeResolveContext::new(
            AccessibilityContext::new(initial_theme, true),
            CornerContext::default(),
            1.0,
        );
        let store = ThemeStore::new(
            ThemeSet::default_set(),
            initial_preset.to_theme_file(),
            resolve_ctx,
        );
        let mut persistence = ThemePersistenceBridge::with_default_debounce(path);
        let load_outcome = if persistence.path().exists() {
            let outcome = persistence.load_into_store(&store);
            let _ = store.set_resolve_context(resolve_ctx);
            let _ = store.update_file(None, |file| {
                file.intents.theme_kind = Some(initial_theme);
            });
            Some(outcome)
        } else {
            None
        };

        let initial_file = store
            .current_file()
            .unwrap_or_else(|_| initial_preset.to_theme_file());
        let host_env = ThemeEditorHostEnv {
            host_theme: initial_theme,
            a11y: AccessibilityContext::new(initial_theme, true),
            corner_ctx: CornerContext::default(),
            dpi_scale: 1.0,
            host_title: DAW_APP_DISPLAY_TITLE.to_owned(),
            locale: Locale::ZhCn,
        };
        let editor_bridge = ThemeEditorBridge::new(initial_file, host_env);

        let mutation_pending = Arc::new(AtomicBool::new(false));
        let pending_theme_dirty = Arc::new(Mutex::new(ThemeDirtyFlags::VISUAL_UNIFORM));
        let listener_flag = Arc::clone(&mutation_pending);
        let listener_dirty = Arc::clone(&pending_theme_dirty);
        let capability_service =
            ThemeCapabilityService::new(store.clone()).with_listener(Arc::new(move |evt| {
                if evt.changed {
                    listener_flag.store(true, Ordering::Release);
                    if let Ok(mut guard) = listener_dirty.lock() {
                        *guard |= evt.dirty_flags;
                    }
                }
            }));

        Self {
            store,
            persistence,
            editor_bridge,
            capability_service,
            owned_windows: OwnedWindowRegistry::new(),
            active_daw_theme: DawThemeId::from_theme_kind(initial_theme),
            mutation_pending,
            pending_theme_dirty,
            synced_revision: None,
            synced_theme_kind: None,
            synced_transparency: None,
            last_load_outcome: load_outcome,
            clock_epoch: Instant::now(),
        }
    }

    #[must_use]
    pub fn with_default_path(initial_theme: ThemeKind) -> Self {
        Self::new(initial_theme, default_theme_file_path())
    }

    #[must_use]
    pub fn store(&self) -> &ThemeStore {
        &self.store
    }

    #[must_use]
    pub fn persistence(&self) -> &ThemePersistenceBridge {
        &self.persistence
    }

    pub fn persistence_mut(&mut self) -> &mut ThemePersistenceBridge {
        &mut self.persistence
    }

    #[must_use]
    pub fn persistence_path(&self) -> &Path {
        self.persistence.path()
    }

    #[must_use]
    pub fn last_load_outcome(&self) -> Option<&ThemeLoadOutcome> {
        self.last_load_outcome.as_ref()
    }

    #[must_use]
    pub fn editor_bridge(&self) -> ThemeEditorBridge {
        self.editor_bridge.clone()
    }

    pub fn create_editor_factory() -> ThemeEditorAppFactory {
        create_theme_editor_app_factory()
    }

    #[must_use]
    pub fn capability_service(&self) -> &ThemeCapabilityService {
        &self.capability_service
    }

    #[must_use]
    pub fn owned_windows(&self) -> &OwnedWindowRegistry {
        &self.owned_windows
    }

    pub fn owned_windows_mut(&mut self) -> &mut OwnedWindowRegistry {
        &mut self.owned_windows
    }

    pub fn open_theme_editor(&mut self, owner: Option<WindowId>) -> (WindowConfig, bool) {
        let spec = OwnedFloatingWindowSpec::theme_editor();
        let (cfg, created) = self.owned_windows.request_open(&spec, owner);
        self.editor_bridge.request_open();
        (cfg, created)
    }

    pub fn close_theme_editor(&mut self) -> bool {
        self.editor_bridge.request_close();
        self.owned_windows
            .mark_closed(OwnedFloatingWindowKind::ThemeEditor)
    }

    #[must_use]
    pub fn is_theme_editor_open(&self) -> bool {
        self.editor_bridge.is_editor_open()
            || self
                .owned_windows
                .is_open(OwnedFloatingWindowKind::ThemeEditor)
    }

    pub fn set_force_active_preview(&self, enabled: bool) {
        self.editor_bridge.set_keep_host_active_preview(enabled);
    }

    #[must_use]
    pub fn force_active_preview(&self) -> bool {
        self.editor_bridge.keep_host_active_preview()
    }

    pub fn prepare_safe_editor_context(ctx: &mut AppContext, host_theme: ThemeKind) {
        enforce_safe_editor_theme_on_context(ctx, host_theme);
    }

    pub fn apply_preset(
        &mut self,
        preset: DawThemePreset,
    ) -> Result<ThemeUpdateOutcome, ThemeStoreError> {
        let target_kind = preset.theme_kind();
        self.active_daw_theme = DawThemeId::from_theme_kind(target_kind);
        let mut resolve_ctx = self.store.resolve_context()?;
        resolve_ctx.a11y.theme_kind = target_kind;
        let _ = self.store.set_resolve_context(resolve_ctx)?;
        let outcome = self.store.replace_file(preset.to_theme_file(), None)?;
        self.record_theme_dirty(outcome.dirty_flags);
        self.mark_persistence_dirty();
        Ok(outcome)
    }

    pub fn set_theme_kind(
        &mut self,
        kind: ThemeKind,
        transparency_enabled: bool,
    ) -> Result<ThemeUpdateOutcome, ThemeStoreError> {
        self.active_daw_theme = DawThemeId::from_theme_kind(kind);
        let mut resolve_ctx = self.store.resolve_context()?;
        resolve_ctx.a11y = AccessibilityContext::new(kind, transparency_enabled);
        let _ = self.store.set_resolve_context(resolve_ctx)?;
        let outcome = self.store.update_file(None, |file| {
            file.intents.theme_kind = Some(kind);
            if kind == ThemeKind::HighContrast {
                file.intents.surface_style = Some(SurfaceStyle::Solid);
            }
        })?;
        self.record_theme_dirty(outcome.dirty_flags);
        self.mark_persistence_dirty();
        Ok(outcome)
    }

    pub fn apply_color_only_patch(
        &mut self,
        accent_srgb: Option<[f32; 4]>,
        palette_overrides: BTreeMap<String, [f32; 4]>,
    ) -> Result<ThemeUpdateOutcome, ThemeStoreError> {
        let outcome = self.store.update_file(None, |file| {
            if let Some(accent) = accent_srgb {
                file.intents.accent_srgb = Some(accent);
            }
            for (token, rgba) in palette_overrides {
                file.palette_overrides.insert(token, rgba);
            }
        })?;
        self.record_theme_dirty(outcome.dirty_flags);
        self.mark_persistence_dirty();
        Ok(outcome)
    }

    #[must_use]
    pub const fn active_daw_theme(&self) -> DawThemeId {
        self.active_daw_theme
    }

    #[must_use]
    pub const fn active_tokens(&self) -> &'static StudioThemeTokens {
        tokens_for(self.active_daw_theme)
    }

    #[must_use]
    pub fn export_host_state(&self) -> DawThemeHostState {
        let transparency_enabled = self
            .store
            .resolve_context()
            .map(|ctx| ctx.a11y.system_transparency_enabled)
            .unwrap_or(!self.active_daw_theme.is_high_contrast());
        DawThemeHostState::new(self.active_daw_theme, transparency_enabled)
    }

    pub fn restore_host_state(
        &mut self,
        state: &DawThemeHostState,
    ) -> Result<(ThemeUpdateOutcome, DirtyFlags), ThemeStoreError> {
        let (outcome, dirty) = self.apply_daw_theme(state.theme_id)?;
        let mut resolve_ctx = self.store.resolve_context()?;
        resolve_ctx.a11y = AccessibilityContext::new(
            state.theme_id.theme_kind(),
            if state.theme_id.is_high_contrast() {
                false
            } else {
                state.transparency_enabled
            },
        );
        let _ = self.store.set_resolve_context(resolve_ctx)?;
        Ok((outcome, dirty))
    }

    pub fn apply_daw_theme(
        &mut self,
        id: DawThemeId,
    ) -> Result<(ThemeUpdateOutcome, DirtyFlags), ThemeStoreError> {
        let tokens = tokens_for(id);
        let current_kind = self
            .store
            .resolved()
            .map(|r| r.theme_kind)
            .unwrap_or(ThemeKind::Dark);
        let outcome = match id {
            DawThemeId::Dark => {
                if current_kind == ThemeKind::Dark {
                    self.apply_color_only_patch(Some(tokens.accent_srgb_f32()), BTreeMap::new())?
                } else {
                    self.apply_preset(DawThemePreset::MidnightStudio)?
                }
            }
            DawThemeId::Light => self.apply_preset(DawThemePreset::DaylightStudio)?,
            DawThemeId::WarmAnalog => {
                let mut overrides = BTreeMap::new();
                overrides.insert("surface".to_string(), tokens.surface_panel_srgb_f32());
                overrides.insert("surface_raised".to_string(), tokens.surface_card_srgb_f32());
                if current_kind == ThemeKind::Dark {
                    self.apply_color_only_patch(Some(tokens.accent_srgb_f32()), overrides)?
                } else {
                    let _ = self.apply_preset(DawThemePreset::MidnightStudio)?;
                    self.apply_color_only_patch(Some(tokens.accent_srgb_f32()), overrides)?
                }
            }
            DawThemeId::HighContrast => self.apply_preset(DawThemePreset::HighContrastSafe)?,
        };
        self.active_daw_theme = id;
        let dirty = if outcome
            .dirty_flags
            .contains(ThemeDirtyFlags::LAYOUT_METRICS)
        {
            Self::sync_dirty_flags_for_patch(outcome.dirty_flags)
        } else {
            DirtyFlags::THEME_LUT | DirtyFlags::PAINT
        };
        Ok((outcome, dirty))
    }

    pub fn apply_studio_theme_id(
        &mut self,
        id: crate::views::studio_theme::preset::StudioThemeId,
    ) -> Result<(ThemeUpdateOutcome, DirtyFlags), ThemeStoreError> {
        self.apply_daw_theme(DawThemeId::from_studio_theme_id(id))
    }

    pub fn invoke_theme_capability(
        &mut self,
        capability: &str,
        ctx: &InvocationContext,
        params: Value,
    ) -> CapabilityResult {
        let result = self.capability_service.invoke(capability, ctx, params)?;
        if self.mutation_pending.swap(false, Ordering::AcqRel) {
            self.mark_persistence_dirty();
        }
        Ok(result)
    }

    pub fn reload_from_disk(&mut self) -> ThemeLoadOutcome {
        let outcome = self.persistence.load_into_store(&self.store);
        self.last_load_outcome = Some(outcome.clone());
        self.synced_revision = None;
        outcome
    }

    pub fn save_now(&mut self) -> Result<ThemeSaveReport, ThemePersistenceError> {
        self.persistence.save_now(&self.store)
    }

    pub fn flush_persistence(&mut self) -> Result<Option<ThemeSaveReport>, ThemePersistenceError> {
        self.persistence.flush_save(&self.store)
    }

    pub fn poll_persistence_at(
        &mut self,
        now_ms: u64,
    ) -> Result<Option<ThemeSaveReport>, ThemePersistenceError> {
        self.persistence.poll_save(&self.store, now_ms)
    }

    pub fn resolved_theme(&self) -> Result<ResolvedTheme, ThemeStoreError> {
        self.store.resolved()
    }

    pub fn validate_current(&self) -> Result<ThemeDiagnostics, ThemeStoreError> {
        self.store.validate_current()
    }

    pub fn sync_to_context(&mut self, ctx: &mut AppContext) -> DirtyFlags {
        if self.mutation_pending.swap(false, Ordering::AcqRel) {
            self.mark_persistence_dirty();
        }

        if let Some(update) = self.editor_bridge.take_host_update() {
            if let Some(committed) = update.committed_file {
                let _ = self.store.replace_file(committed, None);
                self.mark_persistence_dirty();
            } else {
                let dirty =
                    apply_resolved_theme_to_context(ctx, &update.resolved, update.dirty_flags);
                return dirty;
            }
        }

        let theme_kind = ctx.theme();
        let transparency_enabled = ctx.transparency_enabled();
        let corner_ctx = ctx.corner_context();
        let dpi_scale = ctx.effective_scale();

        let env_changed = self.synced_theme_kind != Some(theme_kind)
            || self.synced_transparency != Some(transparency_enabled);
        let mut dirty_flags = ThemeDirtyFlags::NONE;
        if env_changed {
            let next_ctx = ThemeResolveContext::new(
                AccessibilityContext::new(theme_kind, transparency_enabled),
                corner_ctx,
                dpi_scale,
            );
            if let Ok(outcome) = self.store.set_resolve_context(next_ctx) {
                dirty_flags |= outcome.dirty_flags;
            }
        }

        let Ok(snapshot) = self.store.snapshot() else {
            return DirtyFlags::NONE;
        };

        let effective_kind = snapshot.resolved.theme_kind;
        if ctx.theme() != effective_kind {
            ctx.set_theme(effective_kind);
        }

        let needs_apply = self.synced_revision != Some(snapshot.revision)
            || env_changed
            || ctx.resolved_theme().is_none();

        let mut app_dirty = DirtyFlags::NONE;
        if needs_apply {
            let mut resolved = snapshot.resolved.clone();
            let a11y = AccessibilityContext::new(effective_kind, ctx.transparency_enabled());
            if a11y.forces_solid() {
                let mut diagnostics = ThemeDiagnostics::new();
                resolved.surface =
                    apply_l2_accessibility_degradation(resolved.surface, a11y, &mut diagnostics);
            }
            let queued_dirty = self.take_theme_dirty();
            let effective_flags = dirty_flags | queued_dirty;
            app_dirty |= apply_resolved_theme_to_context(ctx, &resolved, effective_flags);
            if a11y.forces_solid() && ctx.surface_style() != SurfaceStyle::Solid {
                ctx.set_surface_style(SurfaceStyle::Solid);
                app_dirty |= DirtyFlags::CHROME_PAINT | DirtyFlags::PAINT;
            }
            self.synced_revision = Some(snapshot.revision);
            self.synced_theme_kind = Some(effective_kind);
            self.synced_transparency = Some(ctx.transparency_enabled());
        }

        let env = ThemeEditorHostEnv {
            host_theme: ctx.theme(),
            a11y: AccessibilityContext::new(ctx.theme(), ctx.transparency_enabled()),
            corner_ctx: ctx.corner_context(),
            dpi_scale: ctx.effective_scale(),
            host_title: DAW_APP_DISPLAY_TITLE.to_owned(),
            locale: Locale::ZhCn,
        };
        let _ = self.editor_bridge.sync_host_environment(env);

        let elapsed_ms = self.clock_epoch.elapsed().as_millis() as u64;
        let _ = self.persistence.poll_save(&self.store, elapsed_ms);

        app_dirty
    }

    pub fn sync_runtime(&mut self, runtime: &mut AppRuntime<DawApp>) -> DirtyFlags {
        let desired_theme = runtime.state().theme;
        if runtime.context().theme() != desired_theme {
            let _ = self.set_theme_kind(desired_theme, runtime.context().transparency_enabled());
            let _ = runtime.set_theme(desired_theme);
        }

        let dirty = self.sync_to_context(runtime.context_mut());
        let resolved_kind = runtime.context().theme();
        if runtime.state().theme != resolved_kind {
            runtime.application_and_state_mut().1.theme = resolved_kind;
        }
        dirty
    }

    pub fn sync_dirty_flags_for_patch(flags: ThemeDirtyFlags) -> DirtyFlags {
        theme_dirty_flags_to_app_dirty_flags(flags)
    }

    fn record_theme_dirty(&self, flags: ThemeDirtyFlags) {
        if let Ok(mut guard) = self.pending_theme_dirty.lock() {
            *guard |= flags;
        }
    }

    fn take_theme_dirty(&self) -> ThemeDirtyFlags {
        if let Ok(mut guard) = self.pending_theme_dirty.lock() {
            std::mem::replace(&mut *guard, ThemeDirtyFlags::NONE)
        } else {
            ThemeDirtyFlags::NONE
        }
    }

    fn mark_persistence_dirty(&mut self) {
        let now_ms = self.clock_epoch.elapsed().as_millis() as u64;
        let _ = self.persistence.notify_store_changed(&self.store, now_ms);
    }
}
