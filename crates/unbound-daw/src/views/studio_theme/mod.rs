pub mod contrast;
pub mod copy;
pub mod palette;
pub mod persistence;
pub mod preset;
pub mod preview_view;
pub mod ssot;
pub mod switcher_view;

pub use palette::TRANSPARENT;
pub use ssot::{
    AcousticMeterTokens, DARK_STUDIO_TOKENS, DawThemeId, HIGH_CONTRAST_STUDIO_TOKENS,
    LIGHT_STUDIO_TOKENS, SSOT_PAD_CYAN_INDEX, SSOT_TRACK_SWATCH_COUNT, StudioThemeTokens,
    ThemeBorderFocusTokens, ThemeSurfaceTokens, TrackTokenSwatch, WARM_ANALOG_STUDIO_TOKENS,
    tokens_for,
};

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

use unbound_app::prelude::{AppRuntime, Application};
use unbound_ui::theme::ThemeKind;

use crate::views::studio_theme::copy::{
    COPY_STATUS_READY, COPY_STATUS_RESET_DEFAULT, COPY_STATUS_SAVE_FAILED, format_switched_status,
};
use crate::views::studio_theme::palette::{StudioThemePalette, palette_for};
use crate::views::studio_theme::persistence::{
    ENV_LEGACY_THEME, ENV_STUDIO_THEME, ThemeResolutionSource, now_unix_ms, resolve_startup_theme,
    save_theme_preference_atomic,
};
use crate::views::studio_theme::preset::StudioThemeId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StudioThemeAction {
    SelectTheme(StudioThemeId),
    SelectThemeByIndex(usize),
    CycleNextTheme,
    CyclePreviousTheme,
    TogglePreviewPanel,
    ResetToDefaultTheme,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StudioThemeEvent {
    ThemeSwitched {
        from: StudioThemeId,
        to: StudioThemeId,
        theme_kind: ThemeKind,
        transaction_id: u64,
    },
    PreferenceSaved {
        theme_id: StudioThemeId,
        path: PathBuf,
    },
    PreferenceSaveFailed {
        theme_id: StudioThemeId,
        message: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StudioThemeTransaction {
    pub transaction_id: u64,
    pub previous_id: StudioThemeId,
    pub active_id: StudioThemeId,
    pub theme_kind: ThemeKind,
    pub requires_redraw: bool,
    pub layout_invalidated: bool,
}

#[derive(Debug, Clone)]
pub struct StudioThemeManager {
    active_id: StudioThemeId,
    theme_kind: ThemeKind,
    palette: StudioThemePalette,
    resolution_source: ThemeResolutionSource,
    preference_path: Option<PathBuf>,
    revision: u64,
    needs_redraw: bool,
    preview_panel_expanded: bool,
    status_message: String,
    last_transaction: Option<StudioThemeTransaction>,
    pending_events: Vec<StudioThemeEvent>,
}

impl Default for StudioThemeManager {
    fn default() -> Self {
        Self::new(StudioThemeId::default())
    }
}

impl StudioThemeManager {
    pub fn new(initial_id: StudioThemeId) -> Self {
        let palette = palette_for(initial_id);
        Self {
            active_id: initial_id,
            theme_kind: initial_id.theme_kind(),
            palette,
            resolution_source: ThemeResolutionSource::DefaultStudio,
            preference_path: None,
            revision: 0,
            needs_redraw: false,
            preview_panel_expanded: true,
            status_message: COPY_STATUS_READY.to_string(),
            last_transaction: None,
            pending_events: Vec::new(),
        }
    }

    pub fn from_startup(
        cli_override: Option<&str>,
        env_studio_override: Option<&str>,
        env_legacy_override: Option<&str>,
        preference_path: Option<PathBuf>,
    ) -> Self {
        let resolved = resolve_startup_theme(
            cli_override,
            env_studio_override,
            env_legacy_override,
            preference_path.as_deref(),
        );
        let mut manager = Self::new(resolved.theme_id);
        manager.resolution_source = resolved.source;
        manager.preference_path = preference_path;
        if let Some(notice) = resolved.fallback_notice {
            manager.status_message = notice;
        }
        manager
    }

    pub fn from_process_env(cli_override: Option<&str>, preference_path: Option<PathBuf>) -> Self {
        let env_studio = std::env::var(ENV_STUDIO_THEME).ok();
        let env_legacy = std::env::var(ENV_LEGACY_THEME).ok();
        Self::from_startup(
            cli_override,
            env_studio.as_deref(),
            env_legacy.as_deref(),
            preference_path,
        )
    }

    pub fn with_preference_path(mut self, path: PathBuf) -> Self {
        self.preference_path = Some(path);
        self
    }

    pub const fn active_id(&self) -> StudioThemeId {
        self.active_id
    }

    pub const fn theme_kind(&self) -> ThemeKind {
        self.theme_kind
    }

    pub const fn palette(&self) -> &StudioThemePalette {
        &self.palette
    }

    pub const fn resolution_source(&self) -> ThemeResolutionSource {
        self.resolution_source
    }

    pub fn preference_path(&self) -> Option<&Path> {
        self.preference_path.as_deref()
    }

    pub const fn revision(&self) -> u64 {
        self.revision
    }

    pub const fn needs_redraw(&self) -> bool {
        self.needs_redraw
    }

    pub const fn preview_panel_expanded(&self) -> bool {
        self.preview_panel_expanded
    }

    pub fn status_message(&self) -> &str {
        &self.status_message
    }

    pub const fn last_transaction(&self) -> Option<StudioThemeTransaction> {
        self.last_transaction
    }

    pub const fn is_state_consistent(&self) -> bool {
        self.palette.id as u8 == self.active_id as u8
            && matches!(
                (self.theme_kind, self.active_id.theme_kind()),
                (ThemeKind::Dark, ThemeKind::Dark) | (ThemeKind::Light, ThemeKind::Light)
            )
            && matches!(
                (self.palette.theme_kind, self.theme_kind),
                (ThemeKind::Dark, ThemeKind::Dark) | (ThemeKind::Light, ThemeKind::Light)
            )
    }

    pub fn acknowledge_redraw(&mut self) {
        self.needs_redraw = false;
    }

    pub fn drain_events(&mut self) -> Vec<StudioThemeEvent> {
        std::mem::take(&mut self.pending_events)
    }

    fn commit_theme_switch(&mut self, target_id: StudioThemeId, is_reset: bool) -> bool {
        if self.active_id == target_id {
            return false;
        }
        let previous_id = self.active_id;
        let next_palette = palette_for(target_id);
        let next_kind = target_id.theme_kind();
        let next_revision = self.revision.saturating_add(1);

        self.active_id = target_id;
        self.theme_kind = next_kind;
        self.palette = next_palette;
        self.revision = next_revision;
        self.needs_redraw = true;
        self.last_transaction = Some(StudioThemeTransaction {
            transaction_id: next_revision,
            previous_id,
            active_id: target_id,
            theme_kind: next_kind,
            requires_redraw: true,
            layout_invalidated: false,
        });

        self.pending_events.push(StudioThemeEvent::ThemeSwitched {
            from: previous_id,
            to: target_id,
            theme_kind: next_kind,
            transaction_id: next_revision,
        });

        let mut save_failed = false;
        if let Some(path) = self.preference_path.clone() {
            match save_theme_preference_atomic(&path, target_id, now_unix_ms()) {
                Ok(()) => {
                    self.resolution_source = ThemeResolutionSource::PersistedPreference;
                    self.pending_events.push(StudioThemeEvent::PreferenceSaved {
                        theme_id: target_id,
                        path,
                    });
                }
                Err(err) => {
                    save_failed = true;
                    self.pending_events
                        .push(StudioThemeEvent::PreferenceSaveFailed {
                            theme_id: target_id,
                            message: err.to_string(),
                        });
                }
            }
        }

        self.status_message = if save_failed {
            COPY_STATUS_SAVE_FAILED.to_string()
        } else if is_reset {
            COPY_STATUS_RESET_DEFAULT.to_string()
        } else {
            format_switched_status(target_id.display_name())
        };

        true
    }

    pub fn apply_action(&mut self, action: StudioThemeAction) -> bool {
        match action {
            StudioThemeAction::SelectTheme(target) => self.commit_theme_switch(target, false),
            StudioThemeAction::SelectThemeByIndex(index) => {
                if let Some(target) = StudioThemeId::from_index(index) {
                    self.commit_theme_switch(target, false)
                } else {
                    false
                }
            }
            StudioThemeAction::CycleNextTheme => {
                self.commit_theme_switch(self.active_id.next(), false)
            }
            StudioThemeAction::CyclePreviousTheme => {
                self.commit_theme_switch(self.active_id.previous(), false)
            }
            StudioThemeAction::TogglePreviewPanel => {
                self.preview_panel_expanded = !self.preview_panel_expanded;
                self.needs_redraw = true;
                true
            }
            StudioThemeAction::ResetToDefaultTheme => {
                self.commit_theme_switch(StudioThemeId::default(), true)
            }
        }
    }

    pub fn apply_to_runtime<A: Application>(
        &mut self,
        runtime: &mut AppRuntime<A>,
        action: StudioThemeAction,
    ) -> bool {
        let changed = self.apply_action(action);
        if changed {
            runtime.set_theme(self.theme_kind);
            runtime.invalidate();
        }
        changed
    }
}
