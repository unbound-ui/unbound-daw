use unbound_app::prelude::{AppRuntime, Application};
use unbound_ui::theme::ThemeKind;

use crate::views::welcome_hub::copy::{
    COPY_STATUS_BLANK_REQUESTED, COPY_STATUS_DEMO_OPEN_REQUESTED, COPY_STATUS_DEMO_PLAY_REQUESTED,
    COPY_STATUS_DISMISSED, COPY_STATUS_FILTER_UPDATED, COPY_STATUS_OPEN_DIALOG_REQUESTED,
    COPY_STATUS_READY, COPY_STATUS_RECENT_MISSING, COPY_STATUS_RECENT_OPEN_REQUESTED,
    COPY_STATUS_RECENT_PIN_TOGGLED, COPY_STATUS_RECENT_PRUNED, COPY_STATUS_RECENT_REMOVED,
    COPY_STATUS_STARTUP_PREF_OFF, COPY_STATUS_STARTUP_PREF_ON, COPY_STATUS_TAB_SWITCHED,
    COPY_STATUS_TEMPLATE_REQUESTED,
};
use crate::views::welcome_hub::recent_store::RecentProjectStore;
use crate::views::welcome_hub::templates::{
    ProjectTemplateDescriptor, TemplateCategory, filter_templates,
};
use crate::views::welcome_hub::types::{
    WelcomeHubAction, WelcomeHubError, WelcomeHubEvent, WelcomeHubTab,
};

#[derive(Debug, Clone)]
pub struct WelcomeHubState {
    pub visible: bool,
    pub theme: ThemeKind,
    pub active_tab: WelcomeHubTab,
    pub recent_store: RecentProjectStore,
    pub active_category: Option<TemplateCategory>,
    pub search_query: String,
    pub now_unix_secs: u64,
    pub status_message: String,
    pub revision: u64,
    pending_events: Vec<WelcomeHubEvent>,
}

impl Default for WelcomeHubState {
    fn default() -> Self {
        Self::new(ThemeKind::Dark, RecentProjectStore::new(), 1_767_000_000)
    }
}

impl WelcomeHubState {
    pub fn new(theme: ThemeKind, recent_store: RecentProjectStore, now_unix_secs: u64) -> Self {
        Self {
            visible: true,
            theme,
            active_tab: WelcomeHubTab::QuickStart,
            recent_store,
            active_category: None,
            search_query: String::new(),
            now_unix_secs,
            status_message: COPY_STATUS_READY.to_string(),
            revision: 1,
            pending_events: Vec::new(),
        }
    }

    pub fn show_on_startup(&self) -> bool {
        self.recent_store.show_on_startup
    }

    pub fn filtered_templates(&self) -> Vec<&'static ProjectTemplateDescriptor> {
        filter_templates(self.active_category, &self.search_query)
    }

    pub fn drain_events(&mut self) -> Vec<WelcomeHubEvent> {
        std::mem::take(&mut self.pending_events)
    }

    pub fn apply_action(&mut self, action: WelcomeHubAction) -> Result<bool, WelcomeHubError> {
        match action {
            WelcomeHubAction::SelectTab(tab) => {
                if self.active_tab == tab {
                    return Ok(false);
                }
                self.active_tab = tab;
                self.status_message = COPY_STATUS_TAB_SWITCHED.to_string();
                self.bump_revision();
                Ok(true)
            }
            WelcomeHubAction::SelectTemplateCategory(category) => {
                self.active_category = category;
                self.active_tab = WelcomeHubTab::Templates;
                self.status_message = COPY_STATUS_FILTER_UPDATED.to_string();
                self.bump_revision();
                Ok(true)
            }
            WelcomeHubAction::SetSearchQuery(query) => {
                self.search_query = query;
                self.active_tab = WelcomeHubTab::Templates;
                self.status_message = COPY_STATUS_FILTER_UPDATED.to_string();
                self.bump_revision();
                Ok(true)
            }
            WelcomeHubAction::ClearSearchQuery => {
                if self.search_query.is_empty() && self.active_category.is_none() {
                    return Ok(false);
                }
                self.search_query.clear();
                self.active_category = None;
                self.status_message = COPY_STATUS_FILTER_UPDATED.to_string();
                self.bump_revision();
                Ok(true)
            }
            WelcomeHubAction::ToggleShowOnStartup => {
                let next = !self.recent_store.show_on_startup;
                self.recent_store.show_on_startup = next;
                self.status_message = if next {
                    COPY_STATUS_STARTUP_PREF_ON
                } else {
                    COPY_STATUS_STARTUP_PREF_OFF
                }
                .to_string();
                self.pending_events
                    .push(WelcomeHubEvent::StartupPreferenceChanged {
                        show_on_startup: next,
                    });
                self.bump_revision();
                Ok(true)
            }
            WelcomeHubAction::SetShowOnStartup(enabled) => {
                if self.recent_store.show_on_startup == enabled {
                    return Ok(false);
                }
                self.recent_store.show_on_startup = enabled;
                self.status_message = if enabled {
                    COPY_STATUS_STARTUP_PREF_ON
                } else {
                    COPY_STATUS_STARTUP_PREF_OFF
                }
                .to_string();
                self.pending_events
                    .push(WelcomeHubEvent::StartupPreferenceChanged {
                        show_on_startup: enabled,
                    });
                self.bump_revision();
                Ok(true)
            }
            WelcomeHubAction::CreateBlankProject => {
                self.status_message = COPY_STATUS_BLANK_REQUESTED.to_string();
                self.pending_events
                    .push(WelcomeHubEvent::CreateBlankProject);
                self.bump_revision();
                Ok(true)
            }
            WelcomeHubAction::CreateFromTemplate(template_id) => {
                self.status_message = COPY_STATUS_TEMPLATE_REQUESTED.to_string();
                self.pending_events
                    .push(WelcomeHubEvent::CreateFromTemplate(template_id));
                self.bump_revision();
                Ok(true)
            }
            WelcomeHubAction::OpenRecentProject(path) => {
                let is_missing = self
                    .recent_store
                    .entries()
                    .iter()
                    .find(|entry| entry.path == path)
                    .is_some_and(|entry| entry.missing);
                if is_missing {
                    self.status_message = COPY_STATUS_RECENT_MISSING.to_string();
                    self.bump_revision();
                    return Err(WelcomeHubError::MissingRecentPath(path));
                }
                self.status_message = COPY_STATUS_RECENT_OPEN_REQUESTED.to_string();
                self.pending_events
                    .push(WelcomeHubEvent::OpenRecentProject(path));
                self.bump_revision();
                Ok(true)
            }
            WelcomeHubAction::TogglePinRecent(path) => {
                if !self.recent_store.toggle_pin(&path) {
                    return Ok(false);
                }
                self.status_message = COPY_STATUS_RECENT_PIN_TOGGLED.to_string();
                self.pending_events.push(WelcomeHubEvent::RecentListChanged);
                self.bump_revision();
                Ok(true)
            }
            WelcomeHubAction::RemoveRecent(path) => {
                if !self.recent_store.remove(&path) {
                    return Ok(false);
                }
                self.status_message = COPY_STATUS_RECENT_REMOVED.to_string();
                self.pending_events.push(WelcomeHubEvent::RecentListChanged);
                self.bump_revision();
                Ok(true)
            }
            WelcomeHubAction::PruneMissingRecent => {
                if self.recent_store.prune_missing() == 0 {
                    return Ok(false);
                }
                self.status_message = COPY_STATUS_RECENT_PRUNED.to_string();
                self.pending_events.push(WelcomeHubEvent::RecentListChanged);
                self.bump_revision();
                Ok(true)
            }
            WelcomeHubAction::OpenLocalFileDialog => {
                self.status_message = COPY_STATUS_OPEN_DIALOG_REQUESTED.to_string();
                self.pending_events.push(WelcomeHubEvent::OpenFileDialog);
                self.bump_revision();
                Ok(true)
            }
            WelcomeHubAction::OpenDemoSong { id, autoplay } => {
                self.status_message = if autoplay {
                    COPY_STATUS_DEMO_PLAY_REQUESTED
                } else {
                    COPY_STATUS_DEMO_OPEN_REQUESTED
                }
                .to_string();
                self.pending_events
                    .push(WelcomeHubEvent::OpenDemoSong { id, autoplay });
                self.bump_revision();
                Ok(true)
            }
            WelcomeHubAction::DismissWelcomeHub => {
                self.visible = false;
                self.status_message = COPY_STATUS_DISMISSED.to_string();
                self.pending_events.push(WelcomeHubEvent::Dismiss {
                    show_on_startup: self.recent_store.show_on_startup,
                });
                self.bump_revision();
                Ok(true)
            }
            WelcomeHubAction::SetTheme(theme) => {
                if self.theme == theme {
                    return Ok(false);
                }
                self.theme = theme;
                self.bump_revision();
                Ok(true)
            }
        }
    }

    fn bump_revision(&mut self) {
        self.revision = self.revision.saturating_add(1);
    }
}

pub fn apply_welcome_hub_action<A: Application>(
    state: &mut WelcomeHubState,
    runtime: &mut AppRuntime<A>,
    action: WelcomeHubAction,
) -> Result<bool, WelcomeHubError> {
    let changed = state.apply_action(action)?;
    if changed {
        runtime.invalidate();
    }
    Ok(changed)
}
