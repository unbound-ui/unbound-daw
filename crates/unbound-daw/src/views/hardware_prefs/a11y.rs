use unbound_app::prelude::{BadgeDesc, Dim, RawNodeDesc, Role, TextStyle};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::theme::Token;

use crate::views::hardware_prefs::copy::COPY_HW_A11Y_NAV_HINT;
use crate::views::hardware_prefs::types::{
    HardwarePrefsNavKey, KEY_HW_PREFS_A11Y_BAR, KEY_HW_PREFS_REFRESH_BTN, KEY_HW_PREFS_RESET_BTN,
    KEY_HW_PREFS_SAVE_BTN, KEY_HW_PREFS_TONE_TRIGGER_BTN, hw_prefs_key,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HardwarePrefsFocusRing {
    ordered_keys: Vec<u64>,
    active_index: usize,
}

impl Default for HardwarePrefsFocusRing {
    fn default() -> Self {
        Self::new(vec![
            KEY_HW_PREFS_REFRESH_BTN,
            KEY_HW_PREFS_TONE_TRIGGER_BTN,
            KEY_HW_PREFS_SAVE_BTN,
            KEY_HW_PREFS_RESET_BTN,
        ])
    }
}

impl HardwarePrefsFocusRing {
    pub fn new(ordered_keys: Vec<u64>) -> Self {
        Self {
            ordered_keys,
            active_index: 0,
        }
    }

    pub fn active_widget_key(&self) -> Option<u64> {
        self.ordered_keys.get(self.active_index).copied()
    }

    pub fn focus_widget(&mut self, widget_key: u64) -> bool {
        if let Some(pos) = self.ordered_keys.iter().position(|&k| k == widget_key) {
            self.active_index = pos;
            true
        } else {
            false
        }
    }

    pub fn navigate(&mut self, nav: HardwarePrefsNavKey) -> Option<u64> {
        if self.ordered_keys.is_empty() {
            return None;
        }
        let len = self.ordered_keys.len();
        match nav {
            HardwarePrefsNavKey::Tab => {
                self.active_index = (self.active_index + 1) % len;
            }
            HardwarePrefsNavKey::ShiftTab => {
                self.active_index = if self.active_index == 0 {
                    len - 1
                } else {
                    self.active_index - 1
                };
            }
            HardwarePrefsNavKey::Escape => {
                self.active_index = 0;
            }
            HardwarePrefsNavKey::Enter | HardwarePrefsNavKey::Space => {}
        }
        self.active_widget_key()
    }
}

pub fn build_hardware_prefs_a11y_bar(
    ring: &HardwarePrefsFocusRing,
    narrow: bool,
    view: &mut ViewBuilder<'_>,
) {
    let bar_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_SUNKEN.raw())
        .padding(Edges::ltrb(
            if narrow { 6.0 } else { 10.0 },
            4.0,
            if narrow { 6.0 } else { 10.0 },
            4.0,
        ))
        .gap(8.0);
    view.container(KEY_HW_PREFS_A11Y_BAR, bar_desc, |bar| {
        bar.text(
            hw_prefs_key("daw_hw_prefs_a11y_hint_text"),
            COPY_HW_A11Y_NAV_HINT,
            TextStyle::sized(10.0),
        );
        let focus_badge = format!(
            "焦点序号 {}/{}",
            ring.active_index + 1,
            ring.ordered_keys.len().max(1)
        );
        bar.badge(
            hw_prefs_key("daw_hw_prefs_a11y_index_badge"),
            BadgeDesc::label(focus_badge),
        );
    });
    view.declare_semantic(KEY_HW_PREFS_A11Y_BAR, Role::Group, COPY_HW_A11Y_NAV_HINT);
}
