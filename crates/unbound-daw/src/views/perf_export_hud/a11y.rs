use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::Rect;
use unbound_ui::theme::Token;

use crate::views::perf_export_hud::copy::{
    COPY_A11Y_FOCUS_NEXT, COPY_A11Y_FOCUS_PREV, COPY_A11Y_HINT_FREEZE_HOTSPOT,
    COPY_A11Y_HINT_PRESET_LOAD, COPY_A11Y_HINT_START_EXPORT, COPY_A11Y_HINT_TAB_ORDER,
    COPY_A11Y_HINT_TOGGLE_HUD, COPY_A11Y_SECTION_TITLE, COPY_ACC_A11Y_BAR,
    COPY_EXPORT_BTN_BACKUP_NOW, COPY_EXPORT_BTN_RECOVER_NOW, COPY_EXPORT_BTN_START,
    COPY_HUD_BTN_RESET_XRUN, COPY_HUD_BTN_SUGGEST_FREEZE, COPY_HUD_TOGGLE_EXPAND,
    format_focus_indicator,
};
use crate::views::perf_export_hud::types::{
    A11yNavKey, ExportAudioFormat, ExportScope, KEY_A11Y_BAR, KEY_A11Y_NEXT_BTN, KEY_A11Y_PREV_BTN,
    KEY_EXPORT_BACKUP_BTN, KEY_EXPORT_CEILING_DOWN_BTN, KEY_EXPORT_CEILING_UP_BTN,
    KEY_EXPORT_FORMAT_BTN_BASE, KEY_EXPORT_LOUDNESS_BTN_BASE, KEY_EXPORT_RECOVER_BTN,
    KEY_EXPORT_SCOPE_BTN_BASE, KEY_EXPORT_START_BTN, KEY_HUD_FREEZE_HOTSPOT_BTN,
    KEY_HUD_RESET_XRUN_BTN, KEY_HUD_TOGGLE_MODE_BTN, KEY_PRESET_LOAD_BTN_BASE, LoudnessTarget,
    PerfExportHudAction, PresetRowItem, indexed_perf_key,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum A11ySection {
    PerfHud,
    ExportWizard,
    PresetRows,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FocusControlEntry {
    pub widget_key: u64,
    pub tab_index: usize,
    pub section: A11ySection,
    pub accessible_label: String,
    pub shortcut_hint: &'static str,
    pub preset_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct A11yFocusRing {
    entries: Vec<FocusControlEntry>,
    active_index: usize,
}

impl A11yFocusRing {
    pub fn build(presets: &[PresetRowItem]) -> Self {
        let mut entries = Vec::with_capacity(24 + presets.len());
        let mut next_tab = 1usize;

        let mut push_entry = |widget_key: u64,
                              section: A11ySection,
                              label: String,
                              hint: &'static str,
                              preset_id: Option<String>| {
            entries.push(FocusControlEntry {
                widget_key,
                tab_index: next_tab,
                section,
                accessible_label: label,
                shortcut_hint: hint,
                preset_id,
            });
            next_tab += 1;
        };

        push_entry(
            KEY_HUD_TOGGLE_MODE_BTN,
            A11ySection::PerfHud,
            COPY_HUD_TOGGLE_EXPAND.to_string(),
            COPY_A11Y_HINT_TOGGLE_HUD,
            None,
        );
        push_entry(
            KEY_HUD_FREEZE_HOTSPOT_BTN,
            A11ySection::PerfHud,
            COPY_HUD_BTN_SUGGEST_FREEZE.to_string(),
            COPY_A11Y_HINT_FREEZE_HOTSPOT,
            None,
        );
        push_entry(
            KEY_HUD_RESET_XRUN_BTN,
            A11ySection::PerfHud,
            COPY_HUD_BTN_RESET_XRUN.to_string(),
            COPY_A11Y_HINT_TAB_ORDER,
            None,
        );

        for (idx, _) in ExportAudioFormat::ALL.iter().enumerate() {
            push_entry(
                indexed_perf_key(KEY_EXPORT_FORMAT_BTN_BASE, idx),
                A11ySection::ExportWizard,
                format!("音频格式选项 {}", idx + 1),
                COPY_A11Y_HINT_TAB_ORDER,
                None,
            );
        }
        for (idx, _) in ExportScope::ALL.iter().enumerate() {
            push_entry(
                indexed_perf_key(KEY_EXPORT_SCOPE_BTN_BASE, idx),
                A11ySection::ExportWizard,
                format!("导出范围选项 {}", idx + 1),
                COPY_A11Y_HINT_TAB_ORDER,
                None,
            );
        }
        for (idx, _) in LoudnessTarget::ALL.iter().enumerate() {
            push_entry(
                indexed_perf_key(KEY_EXPORT_LOUDNESS_BTN_BASE, idx),
                A11ySection::ExportWizard,
                format!("响度目标选项 {}", idx + 1),
                COPY_A11Y_HINT_TAB_ORDER,
                None,
            );
        }

        push_entry(
            KEY_EXPORT_CEILING_DOWN_BTN,
            A11ySection::ExportWizard,
            "下调真峰值安全上限".to_string(),
            COPY_A11Y_HINT_TAB_ORDER,
            None,
        );
        push_entry(
            KEY_EXPORT_CEILING_UP_BTN,
            A11ySection::ExportWizard,
            "上调真峰值安全上限".to_string(),
            COPY_A11Y_HINT_TAB_ORDER,
            None,
        );
        push_entry(
            KEY_EXPORT_START_BTN,
            A11ySection::ExportWizard,
            COPY_EXPORT_BTN_START.to_string(),
            COPY_A11Y_HINT_START_EXPORT,
            None,
        );
        push_entry(
            KEY_EXPORT_BACKUP_BTN,
            A11ySection::ExportWizard,
            COPY_EXPORT_BTN_BACKUP_NOW.to_string(),
            COPY_A11Y_HINT_TAB_ORDER,
            None,
        );
        push_entry(
            KEY_EXPORT_RECOVER_BTN,
            A11ySection::ExportWizard,
            COPY_EXPORT_BTN_RECOVER_NOW.to_string(),
            COPY_A11Y_HINT_TAB_ORDER,
            None,
        );

        for (idx, item) in presets.iter().enumerate() {
            push_entry(
                indexed_perf_key(KEY_PRESET_LOAD_BTN_BASE, idx),
                A11ySection::PresetRows,
                format!("载入预设 {}", item.display_name),
                COPY_A11Y_HINT_PRESET_LOAD,
                Some(item.preset_id.clone()),
            );
        }

        Self {
            entries,
            active_index: 0,
        }
    }

    pub fn entries(&self) -> &[FocusControlEntry] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn active_entry(&self) -> Option<&FocusControlEntry> {
        self.entries.get(self.active_index)
    }

    pub fn active_widget_key(&self) -> Option<u64> {
        self.active_entry().map(|e| e.widget_key)
    }

    pub fn move_next(&mut self) -> bool {
        if self.entries.is_empty() {
            return false;
        }
        let next = (self.active_index + 1) % self.entries.len();
        let changed = next != self.active_index;
        self.active_index = next;
        changed
    }

    pub fn move_prev(&mut self) -> bool {
        if self.entries.is_empty() {
            return false;
        }
        let prev = if self.active_index == 0 {
            self.entries.len() - 1
        } else {
            self.active_index - 1
        };
        let changed = prev != self.active_index;
        self.active_index = prev;
        changed
    }

    pub fn focus_widget(&mut self, widget_key: u64) -> bool {
        if let Some(pos) = self
            .entries
            .iter()
            .position(|entry| entry.widget_key == widget_key)
        {
            let changed = pos != self.active_index;
            self.active_index = pos;
            return changed;
        }
        false
    }

    pub fn focused_preset_id(&self) -> Option<&str> {
        self.active_entry()
            .and_then(|entry| entry.preset_id.as_deref())
    }
}

pub fn build_a11y_focus_bar(focus_ring: &A11yFocusRing, narrow: bool, view: &mut ViewBuilder<'_>) {
    let bar_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_SUNKEN.raw())
        .padding(Edges::ltrb(10.0, 5.0, 10.0, 5.0))
        .gap(if narrow { 6.0 } else { 10.0 });

    view.container(KEY_A11Y_BAR, bar_desc, |bar| {
        bar.text(
            crate::views::perf_export_hud::types::perf_hud_key("daw_perf_a11y_title"),
            COPY_A11Y_SECTION_TITLE,
            TextStyle::sized(if narrow { 11.0 } else { 12.0 }),
        );

        let prev_btn = ButtonDesc::new(Rect::ZERO, COPY_A11Y_FOCUS_PREV)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(COPY_A11Y_FOCUS_PREV);
        bar.button_action(
            KEY_A11Y_PREV_BTN,
            prev_btn,
            PerfExportHudAction::NavigateFocus(A11yNavKey::ShiftTab),
        );
        bar.declare_semantic(KEY_A11Y_PREV_BTN, Role::Button, COPY_A11Y_FOCUS_PREV);

        let next_btn = ButtonDesc::new(Rect::ZERO, COPY_A11Y_FOCUS_NEXT)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(COPY_A11Y_FOCUS_NEXT);
        bar.button_action(
            KEY_A11Y_NEXT_BTN,
            next_btn,
            PerfExportHudAction::NavigateFocus(A11yNavKey::Tab),
        );
        bar.declare_semantic(KEY_A11Y_NEXT_BTN, Role::Button, COPY_A11Y_FOCUS_NEXT);

        if let Some(active) = focus_ring.active_entry() {
            bar.badge(
                crate::views::perf_export_hud::types::perf_hud_key("daw_perf_a11y_focus_badge"),
                BadgeDesc::label(format_focus_indicator(
                    active.tab_index,
                    focus_ring.len(),
                    &active.accessible_label,
                )),
            );
            if !narrow {
                bar.text(
                    crate::views::perf_export_hud::types::perf_hud_key("daw_perf_a11y_hint_text"),
                    active.shortcut_hint,
                    TextStyle::sized(11.0),
                );
            }
        }
    });
    view.declare_semantic(KEY_A11Y_BAR, Role::Group, COPY_ACC_A11Y_BAR);
}
