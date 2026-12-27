use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, SegmentedDesc, TextStyle, ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_core::autosave::{RecoveryAction, RecoveryCandidate};
use unbound_daw_core::diff::DiffOverlaySnapshot;
use unbound_daw_core::preview::PreviewSlot;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::viewmodel::WorkspaceAction;

pub const MIN_BOTTOM_DRAWER_HEIGHT_PX: f32 = 140.0;
pub const MAX_BOTTOM_DRAWER_HEIGHT_PX: f32 = 460.0;
pub const DEFAULT_BOTTOM_DRAWER_HEIGHT_PX: f32 = 240.0;
pub const BOTTOM_DRAWER_RESIZE_HANDLE_PX: f32 = 6.0;
pub const MIN_TRACK_HEADER_WIDTH_PX: f32 = 180.0;
pub const MAX_TRACK_HEADER_WIDTH_PX: f32 = 340.0;
pub const DEFAULT_TRACK_HEADER_WIDTH_PX: f32 = 236.0;
pub const DEFAULT_RIGHT_METER_WIDTH_PX: f32 = 196.0;
pub const DEFAULT_TOAST_MAX_CHARS: usize = 44;
pub const MIN_TOAST_MAX_CHARS: usize = 18;
pub const TOAST_CHAR_WIDTH_ESTIMATE_PX: f32 = 7.8;

pub const KEY_BOTTOM_DRAWER_ROOT: u64 = 0xD2A0_0001;
pub const KEY_BOTTOM_DRAWER_TABS: u64 = 0xD2A0_0002;
pub const KEY_BOTTOM_DRAWER_TOGGLE: u64 = 0xD2A0_0003;
pub const KEY_RIGHT_INSPECTOR_TOGGLE: u64 = 0xD2A0_0004;
pub const KEY_COLLAB_DIFF_BTN: u64 = 0xD2A0_0005;
pub const KEY_COLLAB_AB_BTN: u64 = 0xD2A0_0006;
pub const KEY_COLLAB_ROLLBACK_BTN: u64 = 0xD2A0_0007;
pub const KEY_BOTTOM_DRAWER_RESIZE_HANDLE: u64 = 0xD2A0_0008;
pub const KEY_BOTTOM_DRAWER_SOUND_MATCH_BTN: u64 = 0xD2A0_0009;
pub const KEY_RECOVERY_BANNER: u64 = 0xD2A0_000A;
pub const KEY_RECOVERY_RESTORE_BTN: u64 = 0xD2A0_000B;
pub const KEY_RECOVERY_DISCARD_BTN: u64 = 0xD2A0_000C;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum BottomDrawerTab {
    #[default]
    PianoRoll,
    Mixer,
    Whitebox,
}

impl BottomDrawerTab {
    pub const ALL: [Self; 3] = [Self::PianoRoll, Self::Mixer, Self::Whitebox];

    pub const fn label(self) -> &'static str {
        match self {
            Self::PianoRoll => "钢琴卷帘",
            Self::Mixer => "混音台",
            Self::Whitebox => "白盒参数",
        }
    }

    pub const fn index(self) -> usize {
        match self {
            Self::PianoRoll => 0,
            Self::Mixer => 1,
            Self::Whitebox => 2,
        }
    }

    pub const fn from_index(index: usize) -> Self {
        match index {
            0 => Self::PianoRoll,
            1 => Self::Mixer,
            _ => Self::Whitebox,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToastNotice {
    pub message: String,
    pub detail: Option<String>,
    pub is_error: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorkspacePanelGeometry {
    pub timeline_width: f32,
    pub timeline_height: f32,
    pub bottom_drawer_height: f32,
    pub right_meter_width: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WorkspaceLayoutState {
    pub bottom_drawer_open: bool,
    pub bottom_drawer_tab: BottomDrawerTab,
    pub sound_match_drawer_active: bool,
    pub bottom_drawer_height_px: f32,
    pub track_header_width_px: f32,
    pub right_inspector_open: bool,
    pub right_meter_width_px: f32,
    pub toast_notice: Option<ToastNotice>,
}

impl Default for WorkspaceLayoutState {
    fn default() -> Self {
        Self {
            bottom_drawer_open: true,
            bottom_drawer_tab: BottomDrawerTab::PianoRoll,
            sound_match_drawer_active: false,
            bottom_drawer_height_px: DEFAULT_BOTTOM_DRAWER_HEIGHT_PX,
            track_header_width_px: DEFAULT_TRACK_HEADER_WIDTH_PX,
            right_inspector_open: true,
            right_meter_width_px: DEFAULT_RIGHT_METER_WIDTH_PX,
            toast_notice: None,
        }
    }
}

impl WorkspaceLayoutState {
    pub fn toggle_bottom_drawer(&mut self) {
        self.bottom_drawer_open = !self.bottom_drawer_open;
    }

    pub fn select_bottom_tab(&mut self, tab: BottomDrawerTab) {
        self.bottom_drawer_tab = tab;
        self.sound_match_drawer_active = false;
        self.bottom_drawer_open = true;
    }

    pub fn select_sound_match_tab(&mut self) {
        self.sound_match_drawer_active = true;
        self.bottom_drawer_open = true;
    }

    pub fn resize_bottom_drawer(&mut self, next_height_px: f32) {
        if next_height_px.is_finite() {
            self.bottom_drawer_height_px =
                next_height_px.clamp(MIN_BOTTOM_DRAWER_HEIGHT_PX, MAX_BOTTOM_DRAWER_HEIGHT_PX);
        }
    }

    pub fn resize_bottom_drawer_for_viewport(
        &mut self,
        next_height_px: f32,
        viewport_height: f32,
    ) -> bool {
        if !next_height_px.is_finite() {
            return false;
        }
        let usable_h = (viewport_height - 112.0).max(200.0);
        let max_h = MAX_BOTTOM_DRAWER_HEIGHT_PX
            .min(usable_h * 0.55)
            .max(MIN_BOTTOM_DRAWER_HEIGHT_PX);
        let clamped = next_height_px.clamp(MIN_BOTTOM_DRAWER_HEIGHT_PX, max_h);
        if (clamped - self.bottom_drawer_height_px).abs() > 0.5 {
            self.bottom_drawer_height_px = clamped;
            true
        } else {
            false
        }
    }

    pub fn resize_track_header(&mut self, next_width_px: f32) {
        if next_width_px.is_finite() {
            self.track_header_width_px =
                next_width_px.clamp(MIN_TRACK_HEADER_WIDTH_PX, MAX_TRACK_HEADER_WIDTH_PX);
        }
    }

    pub fn toggle_right_inspector(&mut self) {
        self.right_inspector_open = !self.right_inspector_open;
    }

    pub fn compute_panel_rects(
        &self,
        viewport_width: f32,
        viewport_height: f32,
    ) -> WorkspacePanelGeometry {
        let chrome_height = 112.0;
        let usable_h = (viewport_height - chrome_height).max(200.0);
        let right_w = if self.right_inspector_open {
            self.right_meter_width_px
        } else {
            0.0
        };
        let drawer_h = if self.bottom_drawer_open {
            self.bottom_drawer_height_px.min(usable_h * 0.55)
        } else {
            34.0
        };
        let handle_h = if self.bottom_drawer_open {
            BOTTOM_DRAWER_RESIZE_HANDLE_PX
        } else {
            0.0
        };
        let timeline_h = (usable_h - drawer_h - handle_h).max(120.0);
        let timeline_w = (viewport_width - right_w - 24.0).max(320.0);
        WorkspacePanelGeometry {
            timeline_width: timeline_w,
            timeline_height: timeline_h,
            bottom_drawer_height: drawer_h,
            right_meter_width: right_w,
        }
    }
}

pub fn compute_toast_max_chars(avail_px: f32) -> usize {
    if !avail_px.is_finite() || avail_px <= 0.0 {
        return DEFAULT_TOAST_MAX_CHARS;
    }
    let usable = (avail_px - 20.0).max(120.0);
    let estimated = (usable / TOAST_CHAR_WIDTH_ESTIMATE_PX).floor() as usize;
    estimated.clamp(MIN_TOAST_MAX_CHARS, 72)
}

pub fn elide_middle_preserving_extension(text: &str, max_chars: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= max_chars || max_chars < 8 {
        return text.to_string();
    }

    if let Some((prefix, rest)) = text.split_once('：') {
        let prefix_len = prefix.chars().count() + 1;
        if prefix_len + 8 < max_chars {
            let inner_budget = max_chars - prefix_len;
            let elided = elide_filename_middle(rest, inner_budget);
            return format!("{prefix}：{elided}");
        }
    }

    elide_filename_middle(text, max_chars)
}

fn elide_filename_middle(name: &str, max_chars: usize) -> String {
    let chars: Vec<char> = name.chars().collect();
    if chars.len() <= max_chars || max_chars < 6 {
        return name.to_string();
    }

    let ext_dot = name.rfind('.');
    if let Some(dot_byte) = ext_dot {
        let stem = &name[..dot_byte];
        let ext = &name[dot_byte..];
        let ext_chars: Vec<char> = ext.chars().collect();
        let stem_chars: Vec<char> = stem.chars().collect();
        if !stem_chars.is_empty() && ext_chars.len() <= 8 && ext_chars.len() + 5 < max_chars {
            let budget_for_stem = max_chars - ext_chars.len() - 3;
            let head = (budget_for_stem * 2 / 3).max(1);
            let tail = budget_for_stem.saturating_sub(head);
            let head_str: String = stem_chars.iter().take(head).collect();
            let tail_str: String = if tail > 0 {
                stem_chars
                    .iter()
                    .skip(stem_chars.len().saturating_sub(tail))
                    .collect()
            } else {
                String::new()
            };
            return format!("{head_str}...{tail_str}{ext}");
        }
    }

    let keep = max_chars - 3;
    let head = (keep / 2).max(1);
    let tail = keep.saturating_sub(head);
    let head_str: String = chars.iter().take(head).collect();
    let tail_str: String = chars
        .iter()
        .skip(chars.len().saturating_sub(tail))
        .collect();
    format!("{head_str}...{tail_str}")
}

pub fn format_recovery_timestamp_label(saved_at_unix_ms: u64) -> String {
    let total_secs = saved_at_unix_ms / 1_000;
    let hours = (total_secs / 3_600) % 24;
    let mins = (total_secs / 60) % 60;
    format!("{hours:02}:{mins:02}")
}

pub fn build_recovery_banner(candidate: &RecoveryCandidate, view: &mut ViewBuilder<'_>) {
    let banner_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .padding(Edges::ltrb(8.0, 3.0, 8.0, 3.0))
        .fill(Token::WARNING_SOFT.raw())
        .gap(6.0);
    view.container(KEY_RECOVERY_BANNER, banner_desc, |row| {
        let time_label = format_recovery_timestamp_label(candidate.saved_at_unix_ms);
        let text = format!(
            "检测到未保存的工程快照 · {}（{}）",
            candidate.project_name, time_label
        );
        row.text(ui_key!("daw_recovery_msg"), text, TextStyle::sized(12.0));

        let restore_btn = ButtonDesc::new(Rect::ZERO, "恢复工程")
            .with_variant(ButtonVariant::Primary)
            .compact()
            .with_accessible_name("恢复自动保存的工程快照");
        row.button_action(
            KEY_RECOVERY_RESTORE_BTN,
            restore_btn,
            WorkspaceAction::TriggerRecoveryAction(RecoveryAction::Recover),
        );

        let discard_btn = ButtonDesc::new(Rect::ZERO, "忽略")
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name("忽略并清理自动保存快照");
        row.button_action(
            KEY_RECOVERY_DISCARD_BTN,
            discard_btn,
            WorkspaceAction::TriggerRecoveryAction(RecoveryAction::Discard),
        );
    });
}

pub fn build_bottom_drawer_resize_handle(width_px: f32, view: &mut ViewBuilder<'_>) {
    let w = width_px.max(120.0);
    let h = BOTTOM_DRAWER_RESIZE_HANDLE_PX;
    let grip_w = 48.0_f32.min(w * 0.25);
    let grip_x = (w - grip_w) * 0.5;
    let cmds = vec![
        Draw2dCommand::Rect {
            rect: Rect::new(0.0, 0.0, w, h),
            fill: Draw2dColor::Token(Token::SURFACE),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        },
        Draw2dCommand::Line {
            start: Vec2::new(0.0, h * 0.5),
            end: Vec2::new(w, h * 0.5),
            color: Draw2dColor::Token(Token::DIVIDER),
            width: 1.0,
            opacity: 0.7,
        },
        Draw2dCommand::RoundedRect {
            rect: Rect::new(grip_x, 1.5, grip_w, 3.0),
            radii: [1.5; 4],
            fill: Draw2dColor::Token(Token::OUTLINE_STRONG),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 0.9,
        },
    ];
    view.canvas_draw_list(KEY_BOTTOM_DRAWER_RESIZE_HANDLE, Some(Vec2::new(w, h)), cmds);
    view.declare_semantic(
        KEY_BOTTOM_DRAWER_RESIZE_HANDLE,
        Role::Slider,
        "调整底部面板高度",
    );
}

pub fn build_bottom_drawer_header(layout: &WorkspaceLayoutState, view: &mut ViewBuilder<'_>) {
    let header_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .height(Dim::px(32.0))
        .fill(Token::SURFACE_RAISED.raw())
        .gap(6.0);
    view.container(ui_key!("daw_drawer_header"), header_desc, |row| {
        let seg = SegmentedDesc::new(
            Rect::ZERO,
            &[
                BottomDrawerTab::PianoRoll.label(),
                BottomDrawerTab::Mixer.label(),
                BottomDrawerTab::Whitebox.label(),
            ],
        )
        .with_selected(layout.bottom_drawer_tab.index());
        row.segmented_action(KEY_BOTTOM_DRAWER_TABS, seg, |idx| {
            WorkspaceAction::SetBottomDrawerTab(BottomDrawerTab::from_index(idx))
        });
        row.declare_semantic(KEY_BOTTOM_DRAWER_TABS, Role::TabList, "底部工作区页签");

        let sm_btn = ButtonDesc::toggle_button("音色匹配", layout.sound_match_drawer_active)
            .compact()
            .with_accessible_name("打开音色匹配面板");
        row.button_action(
            KEY_BOTTOM_DRAWER_SOUND_MATCH_BTN,
            sm_btn,
            WorkspaceAction::SelectSoundMatchTab,
        );

        let toggle_label = if layout.bottom_drawer_open {
            "折叠面板"
        } else {
            "展开面板"
        };
        let toggle_btn = ButtonDesc::new(Rect::ZERO, toggle_label)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(toggle_label);
        row.button_action(
            KEY_BOTTOM_DRAWER_TOGGLE,
            toggle_btn,
            WorkspaceAction::ToggleBottomDrawer,
        );

        let right_label = if layout.right_inspector_open {
            "收起电平栏"
        } else {
            "展开电平栏"
        };
        let right_btn = ButtonDesc::new(Rect::ZERO, right_label)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(right_label);
        row.button_action(
            KEY_RIGHT_INSPECTOR_TOGGLE,
            right_btn,
            WorkspaceAction::ToggleRightInspector,
        );
    });
}

pub fn build_collab_strip(
    pending_changes: usize,
    ab_preview_active: bool,
    view: &mut ViewBuilder<'_>,
) {
    build_collab_strip_with_diff(pending_changes, ab_preview_active, None, view);
}

pub fn build_collab_strip_with_diff(
    pending_changes: usize,
    ab_preview_active: bool,
    diff_overlay: Option<&DiffOverlaySnapshot>,
    view: &mut ViewBuilder<'_>,
) {
    let strip_desc = RawNodeDesc::container().row().gap(3.0);
    view.container(ui_key!("daw_collab_strip"), strip_desc, |row| {
        let status_text = if pending_changes > 0 {
            format!("智能协同 · {} 项待审", pending_changes)
        } else {
            "智能协同 · 就绪".to_string()
        };
        row.badge(ui_key!("daw_collab_badge"), BadgeDesc::label(status_text));

        let diff_btn = ButtonDesc::new(Rect::ZERO, "变更对比")
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name("打开变更对比");
        row.button_action(
            KEY_COLLAB_DIFF_BTN,
            diff_btn,
            WorkspaceAction::OpenCollabDiff,
        );

        let ab_btn = ButtonDesc::toggle_button("A/B 试听", ab_preview_active)
            .compact()
            .with_accessible_name("切换 A/B 试听");
        row.button_action(
            KEY_COLLAB_AB_BTN,
            ab_btn,
            WorkspaceAction::ToggleCollabAbPreview,
        );

        let rollback_btn = ButtonDesc::new(Rect::ZERO, "一键回滚")
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name("一键回滚协同变更");
        row.button_action(
            KEY_COLLAB_ROLLBACK_BTN,
            rollback_btn,
            WorkspaceAction::RollbackLastCollab,
        );

        if let Some(overlay) = diff_overlay {
            let slot_label = match overlay.active_slot {
                Some(PreviewSlot::BaselineA) => "差异幽灵层 · 基线 A",
                Some(PreviewSlot::CandidateB) => "差异幽灵层 · 候选 B",
                None => "差异幽灵层 · 已开启",
            };
            row.badge(
                ui_key!("daw_collab_ghost_badge"),
                BadgeDesc::label(slot_label),
            );
        }
    });
}

pub fn build_toast_capsule(notice: &ToastNotice, view: &mut ViewBuilder<'_>) {
    build_toast_capsule_for_width(notice, 520.0, view);
}

pub fn build_toast_capsule_for_width(
    notice: &ToastNotice,
    avail_px: f32,
    view: &mut ViewBuilder<'_>,
) {
    let row_desc = RawNodeDesc::container()
        .row()
        .flex_grow(1.0)
        .padding(Edges::ltrb(6.0, 2.0, 6.0, 2.0))
        .fill(if notice.is_error {
            Token::ERROR_SOFT.raw()
        } else {
            Token::SURFACE_RAISED.raw()
        })
        .gap(4.0);
    let detail_reserve_px = notice
        .detail
        .as_ref()
        .map(|d| (d.chars().count() as f32 * 6.5 + 24.0).min(180.0))
        .unwrap_or(0.0);
    let max_chars = compute_toast_max_chars((avail_px - detail_reserve_px).max(160.0));
    let display_msg = elide_middle_preserving_extension(&notice.message, max_chars);
    view.container(ui_key!("daw_toast_capsule"), row_desc, |row| {
        let msg_wrap = RawNodeDesc::container().flex_grow(1.0);
        row.container(ui_key!("daw_toast_msg_wrap"), msg_wrap, |mw| {
            mw.text(
                ui_key!("daw_toast_msg"),
                display_msg,
                TextStyle::sized(12.0),
            );
        });
        if let Some(detail) = &notice.detail {
            row.badge(
                ui_key!("daw_toast_detail"),
                BadgeDesc::label(detail.clone()),
            );
        }
    });
}
