use unbound_daw_core::model::Project;
use unbound_daw_core::preset_library::PresetCatalog;
use unbound_ui::theme::ThemeKind;

use crate::views::command_palette::copy::{
    COPY_STATUS_CANCELLED, COPY_STATUS_CHEATSHEET_CLOSED, COPY_STATUS_CHEATSHEET_OPENED,
    COPY_STATUS_OPENED, COPY_STATUS_READY, format_executed_status,
};
use crate::views::command_palette::fuzzy::parse_prefix;
use crate::views::command_palette::registry::{CommandRegistry, build_cheatsheet_items};
use crate::views::command_palette::types::{
    CommandKeyInput, CommandMatch, CommandPaletteAction, CommandPaletteOutcome,
    CommandPaletteTarget, DEFAULT_MAX_RESULTS, DEFAULT_PAGE_SIZE, KEY_CHEATSHEET_FILTER_INPUT,
    KEY_PALETTE_SEARCH_INPUT, MAX_MRU_ENTRIES, SearchPrefix, ShortcutCategory,
    ShortcutCheatsheetItem,
};
use crate::views::shortcuts::{TextInputFieldKind, TextInputFocusTracker};

#[derive(Debug, Clone)]
pub struct CommandPaletteState {
    pub is_open: bool,
    pub cheatsheet_open: bool,
    pub query: String,
    pub prefix: SearchPrefix,
    pub selected_index: usize,
    pub scroll_offset: usize,
    pub page_size: usize,
    pub max_results: usize,
    pub mru_ids: Vec<String>,
    pub previous_focus_key: Option<u64>,
    pub previous_focus_kind: Option<TextInputFieldKind>,
    pub cheatsheet_filter: String,
    pub cheatsheet_category: Option<ShortcutCategory>,
    pub theme: ThemeKind,
    pub registry: CommandRegistry,
    pub cheatsheet_items: Vec<ShortcutCheatsheetItem>,
    pub cached_matches: Vec<CommandMatch>,
    pub status_message: String,
}

impl Default for CommandPaletteState {
    fn default() -> Self {
        Self::new(ThemeKind::Dark, CommandRegistry::with_builtins(None))
    }
}

impl CommandPaletteState {
    pub fn new(theme: ThemeKind, registry: CommandRegistry) -> Self {
        let mut state = Self {
            is_open: false,
            cheatsheet_open: false,
            query: String::new(),
            prefix: SearchPrefix::All,
            selected_index: 0,
            scroll_offset: 0,
            page_size: DEFAULT_PAGE_SIZE,
            max_results: DEFAULT_MAX_RESULTS,
            mru_ids: Vec::new(),
            previous_focus_key: None,
            previous_focus_kind: None,
            cheatsheet_filter: String::new(),
            cheatsheet_category: None,
            theme,
            registry,
            cheatsheet_items: build_cheatsheet_items(),
            cached_matches: Vec::new(),
            status_message: COPY_STATUS_READY.to_string(),
        };
        state.refresh_matches();
        state
    }

    pub fn from_sources(
        theme: ThemeKind,
        project: Option<&Project>,
        catalog: Option<&PresetCatalog>,
    ) -> Self {
        Self::new(theme, CommandRegistry::from_sources(project, catalog))
    }

    pub fn rebuild_index(&mut self, project: Option<&Project>, catalog: Option<&PresetCatalog>) {
        self.registry = CommandRegistry::from_sources(project, catalog);
        self.refresh_matches();
    }

    pub fn refresh_matches(&mut self) {
        let (prefix, _) = parse_prefix(&self.query);
        self.prefix = prefix;
        self.cached_matches = self
            .registry
            .search(&self.query, &self.mru_ids, self.max_results);
        if self.cached_matches.is_empty() {
            self.selected_index = 0;
            self.scroll_offset = 0;
        } else if self.selected_index >= self.cached_matches.len() {
            self.selected_index = self.cached_matches.len() - 1;
            self.clamp_scroll_offset();
        } else {
            self.clamp_scroll_offset();
        }
    }

    pub fn filtered_cheatsheet(&self) -> Vec<&ShortcutCheatsheetItem> {
        let filter_lower = self.cheatsheet_filter.trim().to_lowercase();
        self.cheatsheet_items
            .iter()
            .filter(|item| {
                if let Some(cat) = self.cheatsheet_category
                    && item.category != cat
                {
                    return false;
                }
                if filter_lower.is_empty() {
                    return true;
                }
                item.label_lower.contains(&filter_lower)
                    || item.key_hint_lower.contains(&filter_lower)
            })
            .collect()
    }

    pub fn open(&mut self, focus: &mut TextInputFocusTracker) {
        if !self.is_open {
            self.previous_focus_key = focus.active_input_key();
            self.previous_focus_kind = focus.active_field_kind();
        }
        self.is_open = true;
        self.cheatsheet_open = false;
        self.selected_index = 0;
        self.scroll_offset = 0;
        self.status_message = COPY_STATUS_OPENED.to_string();
        let _ = focus.focus(KEY_PALETTE_SEARCH_INPUT, TextInputFieldKind::SearchFilter);
        self.refresh_matches();
    }

    pub fn open_cheatsheet(&mut self, focus: &mut TextInputFocusTracker) {
        if !self.cheatsheet_open && !self.is_open {
            self.previous_focus_key = focus.active_input_key();
            self.previous_focus_kind = focus.active_field_kind();
        }
        self.is_open = false;
        self.cheatsheet_open = true;
        self.status_message = COPY_STATUS_CHEATSHEET_OPENED.to_string();
        let _ = focus.focus(
            KEY_CHEATSHEET_FILTER_INPUT,
            TextInputFieldKind::SearchFilter,
        );
    }

    pub fn close_cancel(&mut self, focus: &mut TextInputFocusTracker) -> CommandPaletteOutcome {
        let was_cheatsheet = self.cheatsheet_open;
        let was_open = self.is_open || was_cheatsheet;
        self.is_open = false;
        self.cheatsheet_open = false;
        self.restore_previous_focus(focus);
        if was_cheatsheet {
            self.status_message = COPY_STATUS_CHEATSHEET_CLOSED.to_string();
        } else {
            self.status_message = COPY_STATUS_CANCELLED.to_string();
        }
        if was_open {
            CommandPaletteOutcome::Cancelled
        } else {
            CommandPaletteOutcome::None
        }
    }

    fn restore_previous_focus(&mut self, focus: &mut TextInputFocusTracker) {
        let prev_key = self.previous_focus_key.take();
        let prev_kind = self.previous_focus_kind.take();
        match (prev_key, prev_kind) {
            (Some(key), Some(kind)) => {
                let _ = focus.focus(key, kind);
            }
            _ => {
                let _ = focus.clear();
            }
        }
    }

    pub fn set_query(&mut self, query: impl Into<String>) {
        self.query = query.into();
        self.selected_index = 0;
        self.scroll_offset = 0;
        self.refresh_matches();
    }

    pub fn apply_prefix(&mut self, prefix: SearchPrefix) {
        let (_, stripped) = parse_prefix(&self.query);
        let rest = stripped.to_string();
        self.query = match prefix {
            SearchPrefix::All => rest,
            SearchPrefix::CommandOnly => format!(">{rest}"),
            SearchPrefix::TrackOnly => format!("@{rest}"),
            SearchPrefix::PresetOnly => format!("#{rest}"),
        };
        self.selected_index = 0;
        self.scroll_offset = 0;
        self.refresh_matches();
    }

    pub fn move_selection(&mut self, delta: i32) {
        let len = self.cached_matches.len();
        if len == 0 {
            self.selected_index = 0;
            self.scroll_offset = 0;
            return;
        }
        let len_i = len as isize;
        let next = (self.selected_index as isize + delta as isize).rem_euclid(len_i) as usize;
        self.selected_index = next;
        self.clamp_scroll_offset();
    }

    pub fn page_move(&mut self, delta_pages: i32) {
        let len = self.cached_matches.len();
        if len == 0 {
            return;
        }
        let step = (self.page_size.max(1) as isize) * (delta_pages as isize);
        let max_idx = (len - 1) as isize;
        let next = (self.selected_index as isize + step).clamp(0, max_idx) as usize;
        self.selected_index = next;
        self.clamp_scroll_offset();
    }

    fn clamp_scroll_offset(&mut self) {
        let page = self.page_size.max(1);
        if self.selected_index < self.scroll_offset {
            self.scroll_offset = self.selected_index;
        } else if self.selected_index >= self.scroll_offset + page {
            self.scroll_offset = self.selected_index + 1 - page;
        }
    }

    pub fn record_mru(&mut self, entry_id: &str) {
        self.mru_ids.retain(|id| id != entry_id);
        self.mru_ids.insert(0, entry_id.to_string());
        if self.mru_ids.len() > MAX_MRU_ENTRIES {
            self.mru_ids.truncate(MAX_MRU_ENTRIES);
        }
    }

    pub fn confirm_selection(
        &mut self,
        focus: &mut TextInputFocusTracker,
    ) -> CommandPaletteOutcome {
        let Some(matched) = self.cached_matches.get(self.selected_index) else {
            return CommandPaletteOutcome::None;
        };
        let Some(entry) = self.registry.get(matched.entry_index).cloned() else {
            return CommandPaletteOutcome::None;
        };
        self.execute_entry(&entry.id, &entry.title, entry.target, focus)
    }

    fn execute_entry(
        &mut self,
        entry_id: &str,
        title: &str,
        target: CommandPaletteTarget,
        focus: &mut TextInputFocusTracker,
    ) -> CommandPaletteOutcome {
        self.record_mru(entry_id);
        self.status_message = format_executed_status(title);

        match &target {
            CommandPaletteTarget::OpenShortcutsCheatsheet => {
                self.cheatsheet_category = None;
                self.open_cheatsheet(focus);
            }
            CommandPaletteTarget::ShowShortcutsCategory(cat) => {
                self.cheatsheet_category = Some(*cat);
                self.open_cheatsheet(focus);
            }
            CommandPaletteTarget::ToggleTheme(theme) => {
                self.theme = *theme;
                self.is_open = false;
                self.restore_previous_focus(focus);
            }
            _ => {
                self.is_open = false;
                self.restore_previous_focus(focus);
            }
        }

        CommandPaletteOutcome::Executed {
            entry_id: entry_id.to_string(),
            target,
        }
    }

    pub fn handle_key(
        &mut self,
        key: CommandKeyInput,
        focus: &mut TextInputFocusTracker,
    ) -> CommandPaletteOutcome {
        if key == CommandKeyInput::OpenPalette {
            if self.is_open {
                return self.close_cancel(focus);
            }
            self.open(focus);
            return CommandPaletteOutcome::Changed;
        }
        if key == CommandKeyInput::OpenCheatsheet {
            if self.cheatsheet_open {
                return self.close_cancel(focus);
            }
            self.open_cheatsheet(focus);
            return CommandPaletteOutcome::Changed;
        }

        if self.cheatsheet_open {
            return match key {
                CommandKeyInput::Escape => self.close_cancel(focus),
                CommandKeyInput::Backspace => {
                    self.cheatsheet_filter.pop();
                    CommandPaletteOutcome::Changed
                }
                CommandKeyInput::Char(ch) => {
                    self.cheatsheet_filter.push(ch);
                    CommandPaletteOutcome::Changed
                }
                _ => CommandPaletteOutcome::None,
            };
        }

        if !self.is_open {
            return CommandPaletteOutcome::None;
        }

        match key {
            CommandKeyInput::ArrowUp | CommandKeyInput::ShiftTab => {
                self.move_selection(-1);
                CommandPaletteOutcome::Changed
            }
            CommandKeyInput::ArrowDown | CommandKeyInput::Tab => {
                self.move_selection(1);
                CommandPaletteOutcome::Changed
            }
            CommandKeyInput::PageUp => {
                self.page_move(-1);
                CommandPaletteOutcome::Changed
            }
            CommandKeyInput::PageDown => {
                self.page_move(1);
                CommandPaletteOutcome::Changed
            }
            CommandKeyInput::Enter => self.confirm_selection(focus),
            CommandKeyInput::Escape => self.close_cancel(focus),
            CommandKeyInput::Backspace => {
                let mut q = self.query.clone();
                q.pop();
                self.set_query(q);
                CommandPaletteOutcome::Changed
            }
            CommandKeyInput::Char(ch) => {
                let mut q = self.query.clone();
                q.push(ch);
                self.set_query(q);
                CommandPaletteOutcome::Changed
            }
            CommandKeyInput::OpenPalette | CommandKeyInput::OpenCheatsheet => {
                CommandPaletteOutcome::None
            }
        }
    }

    pub fn apply_action(
        &mut self,
        action: CommandPaletteAction,
        focus: &mut TextInputFocusTracker,
    ) -> CommandPaletteOutcome {
        match action {
            CommandPaletteAction::Open => {
                self.open(focus);
                CommandPaletteOutcome::Changed
            }
            CommandPaletteAction::Close | CommandPaletteAction::CloseCheatsheet => {
                self.close_cancel(focus)
            }
            CommandPaletteAction::OpenCheatsheet => {
                self.open_cheatsheet(focus);
                CommandPaletteOutcome::Changed
            }
            CommandPaletteAction::UpdateQuery(q) => {
                self.set_query(q);
                CommandPaletteOutcome::Changed
            }
            CommandPaletteAction::ApplyPrefix(prefix) => {
                self.apply_prefix(prefix);
                CommandPaletteOutcome::Changed
            }
            CommandPaletteAction::MoveSelection(delta) => {
                self.move_selection(delta);
                CommandPaletteOutcome::Changed
            }
            CommandPaletteAction::PageMove(delta_pages) => {
                self.page_move(delta_pages);
                CommandPaletteOutcome::Changed
            }
            CommandPaletteAction::SelectIndex(idx) => {
                if idx < self.cached_matches.len() {
                    self.selected_index = idx;
                    self.clamp_scroll_offset();
                    return self.confirm_selection(focus);
                }
                CommandPaletteOutcome::None
            }
            CommandPaletteAction::ConfirmSelection => self.confirm_selection(focus),
            CommandPaletteAction::ExecuteTarget(target) => {
                let matched_entry = self
                    .registry
                    .entries()
                    .iter()
                    .find(|e| e.target == target)
                    .cloned();
                if let Some(entry) = matched_entry {
                    self.execute_entry(&entry.id, &entry.title, target, focus)
                } else {
                    self.is_open = false;
                    self.restore_previous_focus(focus);
                    CommandPaletteOutcome::Executed {
                        entry_id: String::new(),
                        target,
                    }
                }
            }
            CommandPaletteAction::UpdateCheatsheetFilter(filter) => {
                self.cheatsheet_filter = filter;
                CommandPaletteOutcome::Changed
            }
            CommandPaletteAction::SelectCheatsheetCategory(cat) => {
                self.cheatsheet_category = cat;
                CommandPaletteOutcome::Changed
            }
        }
    }
}
