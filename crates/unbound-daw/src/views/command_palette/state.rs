use unbound_app::prelude::{AppRuntime, Application};
use unbound_daw_core::model::Project;
use unbound_daw_core::preset_library::PresetSummary;
use unbound_ui::theme::ThemeKind;

use crate::views::command_palette::copy::{
    COPY_STATUS_CHEATSHEET_OPENED, COPY_STATUS_CLOSED, COPY_STATUS_EXECUTED,
    COPY_STATUS_PALETTE_OPENED, COPY_STATUS_READY,
};
use crate::views::command_palette::fuzzy::{fuzzy_match_text, parse_scoped_query, score_command};
use crate::views::command_palette::registry::{
    build_cheatsheet_entries, build_command_registry, build_default_command_registry,
};
use crate::views::command_palette::types::{
    CheatsheetCategory, CheatsheetEntry, CommandEntry, CommandPaletteAction, CommandPaletteMode,
    CommandPaletteOutcome, CommandPaletteTarget, CommandScopeFilter, PaletteFocusEffect,
    PaletteKeyInput, PaletteKeyModifiers, RankedCommand, SelectionMove, palette_key,
};
use crate::views::shortcuts::{
    FocusTransitionOutcome, NativeFocusEvent, TextInputFieldKind, TextInputFocusTracker,
};

pub const KEY_PALETTE_SEARCH_INPUT: u64 = palette_key("daw_command_palette_search_input");
pub const KEY_CHEATSHEET_SEARCH_INPUT: u64 = palette_key("daw_shortcut_cheatsheet_search_input");

const MAX_MRU_ENTRIES: usize = 16;
const PAGE_JUMP_STRIDE: usize = 6;

pub const fn resolve_palette_text_input_field_kind(widget_key: u64) -> Option<TextInputFieldKind> {
    if widget_key == KEY_PALETTE_SEARCH_INPUT || widget_key == KEY_CHEATSHEET_SEARCH_INPUT {
        Some(TextInputFieldKind::SearchFilter)
    } else {
        None
    }
}

#[derive(Debug, Clone)]
pub struct CommandPaletteState {
    pub mode: CommandPaletteMode,
    pub query: String,
    pub explicit_scope: CommandScopeFilter,
    pub selected_index: usize,
    pub mru_ids: Vec<String>,
    pub cheatsheet_query: String,
    pub cheatsheet_category: Option<CheatsheetCategory>,
    pub theme: ThemeKind,
    pub status_message: String,
    pub revision: u64,
    pub entries: Vec<CommandEntry>,
    pub cheatsheet_entries: Vec<CheatsheetEntry>,
}

impl Default for CommandPaletteState {
    fn default() -> Self {
        Self::new(ThemeKind::Dark)
    }
}

impl CommandPaletteState {
    pub fn new(theme: ThemeKind) -> Self {
        Self {
            mode: CommandPaletteMode::Closed,
            query: String::new(),
            explicit_scope: CommandScopeFilter::All,
            selected_index: 0,
            mru_ids: Vec::new(),
            cheatsheet_query: String::new(),
            cheatsheet_category: None,
            theme,
            status_message: COPY_STATUS_READY.to_string(),
            revision: 0,
            entries: build_default_command_registry(),
            cheatsheet_entries: build_cheatsheet_entries(),
        }
    }

    pub fn with_workspace_data(
        theme: ThemeKind,
        project: Option<&Project>,
        presets: &[PresetSummary],
    ) -> Self {
        let mut state = Self::new(theme);
        state.refresh_workspace_data(project, presets);
        state
    }

    pub fn refresh_workspace_data(&mut self, project: Option<&Project>, presets: &[PresetSummary]) {
        self.entries = build_command_registry(project, presets);
        self.clamp_selection();
        self.bump_revision();
    }

    pub const fn is_open(&self) -> bool {
        !matches!(self.mode, CommandPaletteMode::Closed)
    }

    pub const fn active_search_input_key(&self) -> Option<u64> {
        match self.mode {
            CommandPaletteMode::Closed => None,
            CommandPaletteMode::CommandSearch => Some(KEY_PALETTE_SEARCH_INPUT),
            CommandPaletteMode::ShortcutCheatsheet => Some(KEY_CHEATSHEET_SEARCH_INPUT),
        }
    }

    pub fn effective_scope_and_term(&self) -> (CommandScopeFilter, &str) {
        let (prefix_scope, term) = parse_scoped_query(&self.query);
        let scope = prefix_scope.unwrap_or(self.explicit_scope);
        (scope, term)
    }

    pub fn visible_results(&self) -> Vec<RankedCommand> {
        let (scope, term) = self.effective_scope_and_term();
        let mut ranked: Vec<RankedCommand> = self
            .entries
            .iter()
            .filter(|entry| scope.matches_category(entry.category))
            .filter_map(|entry| {
                let mru_rank = self.mru_rank(&entry.id);
                let matched = score_command(entry, term, mru_rank)?;
                Some(RankedCommand {
                    entry: entry.clone(),
                    score: matched.score,
                    matched_spans: matched.matched_spans,
                    is_recent: mru_rank.is_some(),
                })
            })
            .collect();

        if term.is_empty() && scope == CommandScopeFilter::All {
            ranked.sort_by(|a, b| {
                let a_mru = self.mru_rank(&a.entry.id).unwrap_or(usize::MAX);
                let b_mru = self.mru_rank(&b.entry.id).unwrap_or(usize::MAX);
                a_mru
                    .cmp(&b_mru)
                    .then_with(|| b.entry.recommended.cmp(&a.entry.recommended))
                    .then_with(|| a.entry.category.cmp(&b.entry.category))
                    .then_with(|| a.entry.id.cmp(&b.entry.id))
            });
        } else {
            ranked.sort_by(|a, b| {
                b.score
                    .cmp(&a.score)
                    .then_with(|| b.is_recent.cmp(&a.is_recent))
                    .then_with(|| a.entry.category.cmp(&b.entry.category))
                    .then_with(|| a.entry.id.cmp(&b.entry.id))
            });
        }

        ranked
    }

    pub fn filtered_cheatsheet_groups(&self) -> Vec<(CheatsheetCategory, Vec<CheatsheetEntry>)> {
        let term = self.cheatsheet_query.trim();
        let mut groups = Vec::new();

        for category in CheatsheetCategory::ALL {
            if let Some(selected_cat) = self.cheatsheet_category
                && selected_cat != category
            {
                continue;
            }
            let items: Vec<CheatsheetEntry> = self
                .cheatsheet_entries
                .iter()
                .filter(|item| item.category == category)
                .filter(|item| {
                    if term.is_empty() {
                        return true;
                    }
                    fuzzy_match_text(&item.label, term).is_some()
                        || fuzzy_match_text(&item.key_hint, term).is_some()
                        || item
                            .keywords
                            .iter()
                            .any(|kw| fuzzy_match_text(kw, term).is_some())
                })
                .cloned()
                .collect();
            if !items.is_empty() {
                groups.push((category, items));
            }
        }

        groups
    }

    pub fn record_recent(&mut self, command_id: &str) {
        self.mru_ids.retain(|id| id != command_id);
        self.mru_ids.insert(0, command_id.to_string());
        if self.mru_ids.len() > MAX_MRU_ENTRIES {
            self.mru_ids.truncate(MAX_MRU_ENTRIES);
        }
    }

    pub fn mru_rank(&self, command_id: &str) -> Option<usize> {
        self.mru_ids.iter().position(|id| id == command_id)
    }

    pub fn sync_focus_tracker(&self, focus: &mut TextInputFocusTracker) -> FocusTransitionOutcome {
        match self.active_search_input_key() {
            Some(widget_key) => focus.reduce_native_focus_event(
                NativeFocusEvent::Focus { widget_key },
                resolve_palette_text_input_field_kind,
            ),
            None => focus.reduce_native_focus_event(
                NativeFocusEvent::PointerDownOutside,
                resolve_palette_text_input_field_kind,
            ),
        }
    }

    pub fn apply_action(&mut self, action: CommandPaletteAction) -> CommandPaletteOutcome {
        match action {
            CommandPaletteAction::OpenPalette => {
                self.mode = CommandPaletteMode::CommandSearch;
                self.query.clear();
                self.explicit_scope = CommandScopeFilter::All;
                self.selected_index = 0;
                self.status_message = COPY_STATUS_PALETTE_OPENED.to_string();
                self.bump_revision();
                CommandPaletteOutcome {
                    changed: true,
                    executed: None,
                    focus_effect: PaletteFocusEffect {
                        should_focus_search_input: true,
                        should_restore_workspace_focus: false,
                        active_input_key: Some(KEY_PALETTE_SEARCH_INPUT),
                    },
                }
            }
            CommandPaletteAction::OpenCheatsheet => {
                self.mode = CommandPaletteMode::ShortcutCheatsheet;
                self.cheatsheet_query.clear();
                self.cheatsheet_category = None;
                self.status_message = COPY_STATUS_CHEATSHEET_OPENED.to_string();
                self.bump_revision();
                CommandPaletteOutcome {
                    changed: true,
                    executed: None,
                    focus_effect: PaletteFocusEffect {
                        should_focus_search_input: true,
                        should_restore_workspace_focus: false,
                        active_input_key: Some(KEY_CHEATSHEET_SEARCH_INPUT),
                    },
                }
            }
            CommandPaletteAction::Close => {
                if self.mode == CommandPaletteMode::Closed {
                    return CommandPaletteOutcome::default();
                }
                self.mode = CommandPaletteMode::Closed;
                self.status_message = COPY_STATUS_CLOSED.to_string();
                self.bump_revision();
                CommandPaletteOutcome {
                    changed: true,
                    executed: None,
                    focus_effect: PaletteFocusEffect {
                        should_focus_search_input: false,
                        should_restore_workspace_focus: true,
                        active_input_key: None,
                    },
                }
            }
            CommandPaletteAction::SetQuery(next_query) => {
                if self.query == next_query {
                    return CommandPaletteOutcome::default();
                }
                self.query = next_query;
                self.selected_index = 0;
                self.bump_revision();
                CommandPaletteOutcome {
                    changed: true,
                    executed: None,
                    focus_effect: PaletteFocusEffect {
                        should_focus_search_input: self.is_open(),
                        should_restore_workspace_focus: false,
                        active_input_key: self.active_search_input_key(),
                    },
                }
            }
            CommandPaletteAction::AppendQueryChar(ch) => {
                if self.mode == CommandPaletteMode::ShortcutCheatsheet {
                    self.cheatsheet_query.push(ch);
                } else {
                    self.query.push(ch);
                    self.selected_index = 0;
                }
                self.bump_revision();
                CommandPaletteOutcome {
                    changed: true,
                    executed: None,
                    focus_effect: PaletteFocusEffect {
                        should_focus_search_input: self.is_open(),
                        should_restore_workspace_focus: false,
                        active_input_key: self.active_search_input_key(),
                    },
                }
            }
            CommandPaletteAction::BackspaceQuery => {
                let popped = if self.mode == CommandPaletteMode::ShortcutCheatsheet {
                    self.cheatsheet_query.pop().is_some()
                } else {
                    let removed = self.query.pop().is_some();
                    if removed {
                        self.selected_index = 0;
                    }
                    removed
                };
                if !popped {
                    return CommandPaletteOutcome::default();
                }
                self.bump_revision();
                CommandPaletteOutcome {
                    changed: true,
                    executed: None,
                    focus_effect: PaletteFocusEffect {
                        should_focus_search_input: self.is_open(),
                        should_restore_workspace_focus: false,
                        active_input_key: self.active_search_input_key(),
                    },
                }
            }
            CommandPaletteAction::ClearQuery => {
                let was_empty =
                    self.query.is_empty() && self.explicit_scope == CommandScopeFilter::All;
                if was_empty
                    && self.cheatsheet_query.is_empty()
                    && self.cheatsheet_category.is_none()
                {
                    return CommandPaletteOutcome::default();
                }
                self.query.clear();
                self.explicit_scope = CommandScopeFilter::All;
                self.cheatsheet_query.clear();
                self.cheatsheet_category = None;
                self.selected_index = 0;
                self.bump_revision();
                CommandPaletteOutcome {
                    changed: true,
                    executed: None,
                    focus_effect: PaletteFocusEffect {
                        should_focus_search_input: self.is_open(),
                        should_restore_workspace_focus: false,
                        active_input_key: self.active_search_input_key(),
                    },
                }
            }
            CommandPaletteAction::SelectScopeFilter(scope) => {
                let (prefix_scope, rest) = parse_scoped_query(&self.query);
                if prefix_scope.is_some() {
                    self.query = rest.to_string();
                }
                if self.explicit_scope == scope && prefix_scope.is_none() {
                    return CommandPaletteOutcome::default();
                }
                self.explicit_scope = scope;
                self.selected_index = 0;
                self.bump_revision();
                CommandPaletteOutcome {
                    changed: true,
                    executed: None,
                    focus_effect: PaletteFocusEffect {
                        should_focus_search_input: self.is_open(),
                        should_restore_workspace_focus: false,
                        active_input_key: self.active_search_input_key(),
                    },
                }
            }
            CommandPaletteAction::MoveSelection(direction) => {
                let count = self.visible_results().len();
                if count == 0 {
                    return CommandPaletteOutcome::default();
                }
                let next_idx = match direction {
                    SelectionMove::Next => (self.selected_index + 1) % count,
                    SelectionMove::Prev => {
                        if self.selected_index == 0 {
                            count - 1
                        } else {
                            self.selected_index - 1
                        }
                    }
                    SelectionMove::PageDown => {
                        (self.selected_index + PAGE_JUMP_STRIDE).min(count - 1)
                    }
                    SelectionMove::PageUp => self.selected_index.saturating_sub(PAGE_JUMP_STRIDE),
                    SelectionMove::First => 0,
                    SelectionMove::Last => count - 1,
                };
                if next_idx == self.selected_index {
                    return CommandPaletteOutcome::default();
                }
                self.selected_index = next_idx;
                self.bump_revision();
                CommandPaletteOutcome {
                    changed: true,
                    executed: None,
                    focus_effect: PaletteFocusEffect {
                        should_focus_search_input: self.is_open(),
                        should_restore_workspace_focus: false,
                        active_input_key: self.active_search_input_key(),
                    },
                }
            }
            CommandPaletteAction::SelectIndex(idx) => {
                let count = self.visible_results().len();
                if count == 0 {
                    return CommandPaletteOutcome::default();
                }
                let clamped = idx.min(count - 1);
                if clamped == self.selected_index {
                    return CommandPaletteOutcome::default();
                }
                self.selected_index = clamped;
                self.bump_revision();
                CommandPaletteOutcome {
                    changed: true,
                    executed: None,
                    focus_effect: PaletteFocusEffect {
                        should_focus_search_input: self.is_open(),
                        should_restore_workspace_focus: false,
                        active_input_key: self.active_search_input_key(),
                    },
                }
            }
            CommandPaletteAction::ExecuteSelected => {
                let results = self.visible_results();
                let Some(chosen) = results.get(self.selected_index) else {
                    return CommandPaletteOutcome::default();
                };
                let entry_id = chosen.entry.id.clone();
                let target = chosen.entry.target.clone();
                self.complete_execution(&entry_id, target)
            }
            CommandPaletteAction::ExecuteById(command_id) => {
                let Some(entry) = self.entries.iter().find(|e| e.id == command_id).cloned() else {
                    return CommandPaletteOutcome::default();
                };
                self.complete_execution(&entry.id, entry.target)
            }
            CommandPaletteAction::SetCheatsheetQuery(next_query) => {
                if self.cheatsheet_query == next_query {
                    return CommandPaletteOutcome::default();
                }
                self.cheatsheet_query = next_query;
                self.bump_revision();
                CommandPaletteOutcome {
                    changed: true,
                    executed: None,
                    focus_effect: PaletteFocusEffect {
                        should_focus_search_input: self.is_open(),
                        should_restore_workspace_focus: false,
                        active_input_key: self.active_search_input_key(),
                    },
                }
            }
            CommandPaletteAction::SelectCheatsheetCategory(category) => {
                if self.cheatsheet_category == category {
                    return CommandPaletteOutcome::default();
                }
                self.cheatsheet_category = category;
                self.bump_revision();
                CommandPaletteOutcome {
                    changed: true,
                    executed: None,
                    focus_effect: PaletteFocusEffect {
                        should_focus_search_input: self.is_open(),
                        should_restore_workspace_focus: false,
                        active_input_key: self.active_search_input_key(),
                    },
                }
            }
            CommandPaletteAction::SetTheme(theme) => {
                if self.theme == theme {
                    return CommandPaletteOutcome::default();
                }
                self.theme = theme;
                self.bump_revision();
                CommandPaletteOutcome {
                    changed: true,
                    executed: None,
                    focus_effect: PaletteFocusEffect {
                        should_focus_search_input: self.is_open(),
                        should_restore_workspace_focus: false,
                        active_input_key: self.active_search_input_key(),
                    },
                }
            }
        }
    }

    pub fn handle_key_input(
        &mut self,
        key: PaletteKeyInput,
        modifiers: PaletteKeyModifiers,
        focus: &mut TextInputFocusTracker,
    ) -> CommandPaletteOutcome {
        if modifiers.primary && !modifiers.alt && matches!(key, PaletteKeyInput::Char('k' | 'K')) {
            let outcome = if self.mode == CommandPaletteMode::CommandSearch {
                self.apply_action(CommandPaletteAction::Close)
            } else {
                self.apply_action(CommandPaletteAction::OpenPalette)
            };
            let _ = self.sync_focus_tracker(focus);
            return outcome;
        }

        if self.mode == CommandPaletteMode::Closed {
            if !focus.is_text_input_focused()
                && ((key == PaletteKeyInput::F1 && !modifiers.primary && !modifiers.alt)
                    || (matches!(key, PaletteKeyInput::Char('?'))
                        && !modifiers.primary
                        && !modifiers.alt))
            {
                let outcome = self.apply_action(CommandPaletteAction::OpenCheatsheet);
                let _ = self.sync_focus_tracker(focus);
                return outcome;
            }
            return CommandPaletteOutcome::default();
        }

        let outcome = match self.mode {
            CommandPaletteMode::Closed => CommandPaletteOutcome::default(),
            CommandPaletteMode::CommandSearch => match key {
                PaletteKeyInput::Escape => self.apply_action(CommandPaletteAction::Close),
                PaletteKeyInput::Up => {
                    self.apply_action(CommandPaletteAction::MoveSelection(SelectionMove::Prev))
                }
                PaletteKeyInput::Down => {
                    self.apply_action(CommandPaletteAction::MoveSelection(SelectionMove::Next))
                }
                PaletteKeyInput::PageUp => {
                    self.apply_action(CommandPaletteAction::MoveSelection(SelectionMove::PageUp))
                }
                PaletteKeyInput::PageDown => {
                    self.apply_action(CommandPaletteAction::MoveSelection(SelectionMove::PageDown))
                }
                PaletteKeyInput::Home => {
                    self.apply_action(CommandPaletteAction::MoveSelection(SelectionMove::First))
                }
                PaletteKeyInput::End => {
                    self.apply_action(CommandPaletteAction::MoveSelection(SelectionMove::Last))
                }
                PaletteKeyInput::Enter => self.apply_action(CommandPaletteAction::ExecuteSelected),
                PaletteKeyInput::Backspace => {
                    self.apply_action(CommandPaletteAction::BackspaceQuery)
                }
                PaletteKeyInput::Tab => {
                    let next_scope = match self.explicit_scope {
                        CommandScopeFilter::All => CommandScopeFilter::CommandsOnly,
                        CommandScopeFilter::CommandsOnly => CommandScopeFilter::TracksOnly,
                        CommandScopeFilter::TracksOnly => CommandScopeFilter::PresetsOnly,
                        CommandScopeFilter::PresetsOnly => CommandScopeFilter::All,
                    };
                    self.apply_action(CommandPaletteAction::SelectScopeFilter(next_scope))
                }
                PaletteKeyInput::F1 => self.apply_action(CommandPaletteAction::OpenCheatsheet),
                PaletteKeyInput::Char(ch) if !modifiers.primary && !modifiers.alt => {
                    self.apply_action(CommandPaletteAction::AppendQueryChar(ch))
                }
                PaletteKeyInput::Char(_) => CommandPaletteOutcome::default(),
            },
            CommandPaletteMode::ShortcutCheatsheet => match key {
                PaletteKeyInput::Escape | PaletteKeyInput::F1 => {
                    self.apply_action(CommandPaletteAction::Close)
                }
                PaletteKeyInput::Backspace => {
                    self.apply_action(CommandPaletteAction::BackspaceQuery)
                }
                PaletteKeyInput::Char(ch) if !modifiers.primary && !modifiers.alt => {
                    self.apply_action(CommandPaletteAction::AppendQueryChar(ch))
                }
                _ => CommandPaletteOutcome::default(),
            },
        };

        let _ = self.sync_focus_tracker(focus);
        outcome
    }

    fn complete_execution(
        &mut self,
        command_id: &str,
        target: CommandPaletteTarget,
    ) -> CommandPaletteOutcome {
        self.record_recent(command_id);
        if target == CommandPaletteTarget::OpenShortcutCheatsheet {
            self.mode = CommandPaletteMode::ShortcutCheatsheet;
            self.cheatsheet_query.clear();
            self.cheatsheet_category = None;
            self.status_message = COPY_STATUS_CHEATSHEET_OPENED.to_string();
            self.bump_revision();
            return CommandPaletteOutcome {
                changed: true,
                executed: Some(target),
                focus_effect: PaletteFocusEffect {
                    should_focus_search_input: true,
                    should_restore_workspace_focus: false,
                    active_input_key: Some(KEY_CHEATSHEET_SEARCH_INPUT),
                },
            };
        }

        self.mode = CommandPaletteMode::Closed;
        self.status_message = COPY_STATUS_EXECUTED.to_string();
        self.bump_revision();
        CommandPaletteOutcome {
            changed: true,
            executed: Some(target),
            focus_effect: PaletteFocusEffect {
                should_focus_search_input: false,
                should_restore_workspace_focus: true,
                active_input_key: None,
            },
        }
    }

    fn clamp_selection(&mut self) {
        let count = self.visible_results().len();
        if count == 0 {
            self.selected_index = 0;
        } else if self.selected_index >= count {
            self.selected_index = count - 1;
        }
    }

    fn bump_revision(&mut self) {
        self.revision = self.revision.saturating_add(1);
    }
}

pub fn apply_command_palette_action<A: Application>(
    state: &mut CommandPaletteState,
    runtime: &mut AppRuntime<A>,
    action: CommandPaletteAction,
) -> CommandPaletteOutcome {
    let outcome = state.apply_action(action);
    if outcome.changed {
        runtime.invalidate();
    }
    outcome
}
