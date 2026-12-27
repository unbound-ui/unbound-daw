use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, SegmentedDesc, TextStyle, ui_key,
};
use unbound_ui::math::Rect;
use unbound_ui::theme::Token;

use crate::views::viewmodel::WorkspaceAction;

pub const MIN_BOTTOM_DRAWER_HEIGHT_PX: f32 = 140.0;
pub const MAX_BOTTOM_DRAWER_HEIGHT_PX: f32 = 460.0;
pub const DEFAULT_BOTTOM_DRAWER_HEIGHT_PX: f32 = 240.0;
pub const MIN_TRACK_HEADER_WIDTH_PX: f32 = 180.0;
pub const MAX_TRACK_HEADER_WIDTH_PX: f32 = 340.0;
pub const DEFAULT_TRACK_HEADER_WIDTH_PX: f32 = 236.0;
pub const DEFAULT_RIGHT_METER_WIDTH_PX: f32 = 180.0;

pub const KEY_BOTTOM_DRAWER_ROOT: u64 = 0xD2A0_0001;
pub const KEY_BOTTOM_DRAWER_TABS: u64 = 0xD2A0_0002;
pub const KEY_BOTTOM_DRAWER_TOGGLE: u64 = 0xD2A0_0003;
pub const KEY_RIGHT_INSPECTOR_TOGGLE: u64 = 0xD2A0_0004;
pub const KEY_COLLAB_DIFF_BTN: u64 = 0xD2A0_0005;
pub const KEY_COLLAB_AB_BTN: u64 = 0xD2A0_0006;
pub const KEY_COLLAB_ROLLBACK_BTN: u64 = 0xD2A0_0007;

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
        self.bottom_drawer_open = true;
    }

    pub fn resize_bottom_drawer(&mut self, next_height_px: f32) {
        if next_height_px.is_finite() {
            self.bottom_drawer_height_px =
                next_height_px.clamp(MIN_BOTTOM_DRAWER_HEIGHT_PX, MAX_BOTTOM_DRAWER_HEIGHT_PX);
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
        let timeline_h = (usable_h - drawer_h).max(120.0);
        let timeline_w = (viewport_width - right_w - 24.0).max(320.0);
        WorkspacePanelGeometry {
            timeline_width: timeline_w,
            timeline_height: timeline_h,
            bottom_drawer_height: drawer_h,
            right_meter_width: right_w,
        }
    }
}

pub fn build_bottom_drawer_header(layout: &WorkspaceLayoutState, view: &mut ViewBuilder<'_>) {
    let header_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .height(Dim::px(32.0))
        .fill(Token::SURFACE_RAISED.raw())
        .gap(8.0);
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
    let strip_desc = RawNodeDesc::container().row().gap(6.0);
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
    });
}

pub fn build_toast_capsule(notice: &ToastNotice, view: &mut ViewBuilder<'_>) {
    let row_desc = RawNodeDesc::container()
        .row()
        .fill(if notice.is_error {
            Token::ERROR_SOFT.raw()
        } else {
            Token::SURFACE_RAISED.raw()
        })
        .gap(8.0);
    view.container(ui_key!("daw_toast_capsule"), row_desc, |row| {
        row.text(
            ui_key!("daw_toast_msg"),
            notice.message.clone(),
            TextStyle::sized(12.0),
        );
        if let Some(detail) = &notice.detail {
            row.badge(
                ui_key!("daw_toast_detail"),
                BadgeDesc::label(detail.clone()),
            );
        }
    });
}
