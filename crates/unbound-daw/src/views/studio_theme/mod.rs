pub mod contrast;
pub mod copy;
pub mod palette;
pub mod persistence;
pub mod preset;
pub mod switcher_view;

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

use unbound_app::prelude::{AppRuntime, Application};
use unbound_ui::theme::ThemeKind;

pub use contrast::{
    ContrastCheckEntry, ContrastCheckReport, ContrastRequirement, MIN_BODY_TEXT_CONTRAST,
    MIN_HIGH_CONTRAST_BODY_TEXT, MIN_LARGE_OR_STROKE_CONTRAST, audit_palette_contrast,
    contrast_ratio, relative_luminance,
};
pub use copy::UI_COPY_CATALOG;
pub use palette::{
    DAYLIGHT_HIGH_CONTRAST_PALETTE, MIDNIGHT_STUDIO_PALETTE, RgbaColor, STUDIO_TOKEN_MAPPING_TABLE,
    StudioBorderPalette, StudioLcdPalette, StudioMeterPalette, StudioStatusPalette,
    StudioSurfaceTier, StudioTextPalette, StudioThemePalette, StudioTimelinePalette,
    StudioWaveformPalette, TokenMappingEntry, WARM_ANALOG_PALETTE, palette_for_theme,
    token_mapping_table,
};
pub use persistence::{
    STUDIO_THEME_ENV_KEY, STUDIO_THEME_PREF_VERSION, StudioThemeError, StudioThemePreferenceRecord,
    StudioThemeSource, ThemeLoadOutcome, load_theme_preference, resolve_theme_with_precedence,
    save_theme_preference_atomic,
};
pub use preset::{ALL_STUDIO_THEMES, StudioThemeId};
pub use switcher_view::{
    StudioThemeViewportMetrics, build_studio_theme_compact_strip, build_studio_theme_preview_panel,
    build_theme_swatch_canvas_commands,
};

use copy::{
    COPY_STATUS_PERSIST_FALLBACK, COPY_STATUS_READY, COPY_STATUS_UNCHANGED,
    format_theme_switched_status,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StudioThemeAction {
    SelectTheme(StudioThemeId),
    CycleNextTheme,
    CyclePrevTheme,
    ResetDefault,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StudioThemeSnapshot {
    pub theme_id: StudioThemeId,
    pub theme_kind: ThemeKind,
    pub palette: &'static StudioThemePalette,
    pub revision: u64,
}

#[derive(Debug, Clone)]
pub struct StudioThemeManager {
    snapshot: StudioThemeSnapshot,
    source: StudioThemeSource,
    persistence_path: Option<PathBuf>,
    repaint_requested: bool,
    status_message: String,
}

impl Default for StudioThemeManager {
    fn default() -> Self {
        Self::new(StudioThemeId::default())
    }
}

impl StudioThemeManager {
    pub fn new(theme_id: StudioThemeId) -> Self {
        Self {
            snapshot: StudioThemeSnapshot {
                theme_id,
                theme_kind: theme_id.theme_kind(),
                palette: palette_for_theme(theme_id),
                revision: 0,
            },
            source: StudioThemeSource::DefaultFallback,
            persistence_path: None,
            repaint_requested: false,
            status_message: COPY_STATUS_READY.to_string(),
        }
    }

    pub fn from_sources(
        explicit_arg: Option<&str>,
        env_override: Option<&str>,
        persistence_path: Option<PathBuf>,
    ) -> Self {
        let (theme_id, source) =
            resolve_theme_with_precedence(explicit_arg, env_override, persistence_path.as_deref());
        let status_message = if source == StudioThemeSource::CorruptedPreferenceFallback {
            COPY_STATUS_PERSIST_FALLBACK.to_string()
        } else {
            COPY_STATUS_READY.to_string()
        };
        Self {
            snapshot: StudioThemeSnapshot {
                theme_id,
                theme_kind: theme_id.theme_kind(),
                palette: palette_for_theme(theme_id),
                revision: 0,
            },
            source,
            persistence_path,
            repaint_requested: false,
            status_message,
        }
    }

    pub fn with_persistence_path(mut self, path: PathBuf) -> Self {
        self.persistence_path = Some(path);
        self
    }

    pub fn persistence_path(&self) -> Option<&Path> {
        self.persistence_path.as_deref()
    }

    pub fn snapshot(&self) -> StudioThemeSnapshot {
        self.snapshot
    }

    pub fn active_theme(&self) -> StudioThemeId {
        self.snapshot.theme_id
    }

    pub fn active_theme_kind(&self) -> ThemeKind {
        self.snapshot.theme_kind
    }

    pub fn active_palette(&self) -> &'static StudioThemePalette {
        self.snapshot.palette
    }

    pub fn source(&self) -> StudioThemeSource {
        self.source
    }

    pub fn revision(&self) -> u64 {
        self.snapshot.revision
    }

    pub fn repaint_requested(&self) -> bool {
        self.repaint_requested
    }

    pub fn take_repaint_requested(&mut self) -> bool {
        std::mem::replace(&mut self.repaint_requested, false)
    }

    pub fn status_message(&self) -> &str {
        &self.status_message
    }

    pub fn switch_to(&mut self, target: StudioThemeId) -> Result<bool, StudioThemeError> {
        if self.snapshot.theme_id == target {
            self.status_message = COPY_STATUS_UNCHANGED.to_string();
            return Ok(false);
        }

        let next_snapshot = StudioThemeSnapshot {
            theme_id: target,
            theme_kind: target.theme_kind(),
            palette: palette_for_theme(target),
            revision: self.snapshot.revision.saturating_add(1),
        };

        if let Some(path) = self.persistence_path.as_deref() {
            save_theme_preference_atomic(path, target)?;
        }

        self.snapshot = next_snapshot;
        self.source = StudioThemeSource::PersistedPreference;
        self.repaint_requested = true;
        self.status_message = format_theme_switched_status(target.display_name());
        Ok(true)
    }

    pub fn apply_action(&mut self, action: StudioThemeAction) -> Result<bool, StudioThemeError> {
        match action {
            StudioThemeAction::SelectTheme(target) => self.switch_to(target),
            StudioThemeAction::CycleNextTheme => self.switch_to(self.snapshot.theme_id.next()),
            StudioThemeAction::CyclePrevTheme => self.switch_to(self.snapshot.theme_id.prev()),
            StudioThemeAction::ResetDefault => self.switch_to(StudioThemeId::default()),
        }
    }
}

pub fn apply_studio_theme_action<A: Application>(
    manager: &mut StudioThemeManager,
    runtime: &mut AppRuntime<A>,
    action: StudioThemeAction,
) -> Result<bool, StudioThemeError> {
    let changed = manager.apply_action(action)?;
    if changed {
        runtime.invalidate();
    }
    Ok(changed)
}
