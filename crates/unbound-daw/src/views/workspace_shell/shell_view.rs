use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, DividerDesc, RawNodeDesc, Role, TextStyle,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::Rect;
use unbound_ui::theme::Token;

use crate::views::tracks::is_dark_theme;
use crate::views::workspace_shell::browser_pane::build_browser_pane;
use crate::views::workspace_shell::copy::{
    COPY_ACC_BOTTOM_DRAWER, COPY_ACC_BOTTOM_NAV, COPY_ACC_CENTER_MAIN, COPY_ACC_SHELL_ROOT,
    COPY_ACC_TOP_BAR, COPY_BOTTOM_SLOT_HINT, COPY_BTN_RESET_LAYOUT, COPY_CENTER_SLOT_HINT,
    COPY_CENTER_SLOT_TITLE, COPY_SHELL_TITLE, COPY_TOGGLE_BOTTOM_HIDE, COPY_TOGGLE_BOTTOM_SHOW,
    COPY_TOGGLE_LEFT_HIDE, COPY_TOGGLE_LEFT_SHOW, COPY_TOGGLE_RIGHT_HIDE, COPY_TOGGLE_RIGHT_SHOW,
    bottom_group_label, preset_label,
};
use crate::views::workspace_shell::inspector_pane::build_inspector_pane;
use crate::views::workspace_shell::splitter::build_splitter_handle;
use crate::views::workspace_shell::state::WorkspaceShellState;
use crate::views::workspace_shell::types::{
    BottomDrawerGroup, KEY_WORKSPACE_BOTTOM_DRAWER, KEY_WORKSPACE_BOTTOM_GROUP_BASE,
    KEY_WORKSPACE_BOTTOM_NAV, KEY_WORKSPACE_BOTTOM_SLOT, KEY_WORKSPACE_CENTER_COL,
    KEY_WORKSPACE_CENTER_SLOT, KEY_WORKSPACE_MAIN_ROW, KEY_WORKSPACE_PRESET_BAR,
    KEY_WORKSPACE_PRESET_BTN_BASE, KEY_WORKSPACE_RESET_LAYOUT_BTN, KEY_WORKSPACE_SHELL_ROOT,
    KEY_WORKSPACE_STATUS_STRIP, KEY_WORKSPACE_TOGGLE_BOTTOM_BTN, KEY_WORKSPACE_TOGGLE_LEFT_BTN,
    KEY_WORKSPACE_TOGGLE_RIGHT_BTN, KEY_WORKSPACE_TOP_BAR, PaneGeometry, SHELL_OUTER_PADDING_PX,
    SplitterId, ViewportSpec, WorkspaceLayoutPreset, WorkspaceShellAction, indexed_shell_key,
    workspace_shell_key,
};

pub fn build_workspace_shell_view(
    state: &WorkspaceShellState,
    viewport: ViewportSpec,
    view: &mut ViewBuilder<'_>,
) -> PaneGeometry {
    build_workspace_shell_with_slots(
        state,
        viewport,
        view,
        |slot_view, _rect| {
            slot_view.text(
                workspace_shell_key("ws_default_center_title"),
                COPY_CENTER_SLOT_TITLE,
                TextStyle::sized(14.0),
            );
            slot_view.text(
                workspace_shell_key("ws_default_center_hint"),
                COPY_CENTER_SLOT_HINT,
                TextStyle::sized(12.0),
            );
        },
        |slot_view, group, _rect| {
            slot_view.text(
                workspace_shell_key("ws_default_bottom_title"),
                format!("{} · {COPY_BOTTOM_SLOT_HINT}", bottom_group_label(group)),
                TextStyle::sized(12.0),
            );
        },
    )
}

pub fn build_workspace_shell_with_slots<FCenter, FBottom>(
    state: &WorkspaceShellState,
    viewport: ViewportSpec,
    view: &mut ViewBuilder<'_>,
    render_center_slot: FCenter,
    render_bottom_slot: FBottom,
) -> PaneGeometry
where
    FCenter: FnOnce(&mut ViewBuilder<'_>, Rect),
    FBottom: FnOnce(&mut ViewBuilder<'_>, BottomDrawerGroup, Rect),
{
    let compact = viewport.is_compact();
    build_workspace_shell_with_chrome(
        state,
        viewport,
        view,
        |top_view, top_rect| build_top_preset_toolbar(state, top_rect, compact, top_view),
        render_center_slot,
        render_bottom_slot,
        |status_view, status_rect| build_status_strip(state, status_rect, status_view),
    )
}

pub fn build_workspace_shell_with_chrome<FTop, FCenter, FBottom, FStatus>(
    state: &WorkspaceShellState,
    viewport: ViewportSpec,
    view: &mut ViewBuilder<'_>,
    render_top_chrome: FTop,
    render_center_slot: FCenter,
    render_bottom_slot: FBottom,
    render_status_chrome: FStatus,
) -> PaneGeometry
where
    FTop: FnOnce(&mut ViewBuilder<'_>, Rect),
    FCenter: FnOnce(&mut ViewBuilder<'_>, Rect),
    FBottom: FnOnce(&mut ViewBuilder<'_>, BottomDrawerGroup, Rect),
    FStatus: FnOnce(&mut ViewBuilder<'_>, Rect),
{
    let geom = state.compute_pane_geometry(viewport);
    let dark = is_dark_theme(state.theme);
    let compact = viewport.is_compact();

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(viewport.width_px))
        .height(Dim::px(viewport.height_px))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(
            SHELL_OUTER_PADDING_PX,
            SHELL_OUTER_PADDING_PX,
            SHELL_OUTER_PADDING_PX,
            SHELL_OUTER_PADDING_PX,
        ))
        .gap(4.0);

    view.container(KEY_WORKSPACE_SHELL_ROOT, root_desc, |root| {
        render_top_chrome(root, geom.top_bar);
        root.divider(workspace_shell_key("ws_shell_top_div"), DividerDesc::rule());

        let main_row_h = geom.center_main.height()
            + geom.bottom_drawer.height()
            + geom.bottom_splitter.map_or(0.0, |r| r.height());
        let row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .height(Dim::px(main_row_h))
            .gap(0.0);

        root.container(KEY_WORKSPACE_MAIN_ROW, row_desc, |row| {
            if let Some(left_rect) = geom.left_browser {
                build_browser_pane(state, left_rect, compact, row);
            }
            if let Some(left_split) = geom.left_splitter {
                build_splitter_handle(
                    SplitterId::LeftBrowser,
                    left_split,
                    state.splitter_visual_state(SplitterId::LeftBrowser),
                    dark,
                    row,
                );
            }

            let center_col_desc = RawNodeDesc::container()
                .column()
                .width(Dim::px(geom.center_main.width()))
                .height(Dim::px(main_row_h))
                .gap(0.0);
            row.container(KEY_WORKSPACE_CENTER_COL, center_col_desc, |col| {
                let center_slot_desc = RawNodeDesc::container()
                    .column()
                    .width(Dim::px(geom.center_main.width()))
                    .height(Dim::px(geom.center_main.height()))
                    .fill(Token::SURFACE_SUNKEN.raw())
                    .padding(Edges::ltrb(8.0, 8.0, 8.0, 8.0))
                    .gap(6.0);
                col.container(KEY_WORKSPACE_CENTER_SLOT, center_slot_desc, |center_view| {
                    render_center_slot(center_view, geom.center_main);
                });
                col.declare_semantic(KEY_WORKSPACE_CENTER_SLOT, Role::Group, COPY_ACC_CENTER_MAIN);

                if let Some(bottom_split) = geom.bottom_splitter {
                    build_splitter_handle(
                        SplitterId::BottomDrawer,
                        bottom_split,
                        state.splitter_visual_state(SplitterId::BottomDrawer),
                        dark,
                        col,
                    );
                }

                let drawer_desc = RawNodeDesc::container()
                    .column()
                    .width(Dim::px(geom.bottom_drawer.width()))
                    .height(Dim::px(geom.bottom_drawer.height()))
                    .fill(Token::SURFACE_RAISED.raw())
                    .padding(Edges::ltrb(6.0, 4.0, 6.0, 4.0))
                    .gap(4.0);
                col.container(KEY_WORKSPACE_BOTTOM_DRAWER, drawer_desc, |drawer| {
                    build_bottom_drawer_nav(state, drawer);
                    if state.bottom_drawer_open {
                        let slot_h = (geom.bottom_drawer.height() - 38.0).max(40.0);
                        let slot_rect = Rect::new(
                            geom.bottom_drawer.origin.x + 6.0,
                            geom.bottom_drawer.origin.y + 34.0,
                            (geom.bottom_drawer.width() - 12.0).max(80.0),
                            slot_h,
                        );
                        let slot_desc = RawNodeDesc::container()
                            .column()
                            .width(Dim::percent(100.0))
                            .height(Dim::px(slot_h))
                            .fill(Token::SURFACE_SUNKEN.raw())
                            .padding(Edges::ltrb(8.0, 6.0, 8.0, 6.0))
                            .gap(4.0);
                        drawer.container(KEY_WORKSPACE_BOTTOM_SLOT, slot_desc, |slot_view| {
                            render_bottom_slot(slot_view, state.active_bottom_group, slot_rect);
                        });
                    }
                });
                col.declare_semantic(
                    KEY_WORKSPACE_BOTTOM_DRAWER,
                    Role::Group,
                    COPY_ACC_BOTTOM_DRAWER,
                );
            });

            if let Some(right_split) = geom.right_splitter {
                build_splitter_handle(
                    SplitterId::RightInspector,
                    right_split,
                    state.splitter_visual_state(SplitterId::RightInspector),
                    dark,
                    row,
                );
            }
            if let Some(right_rect) = geom.right_inspector {
                build_inspector_pane(state, right_rect, compact, row);
            }
        });

        root.divider(
            workspace_shell_key("ws_shell_bottom_div"),
            DividerDesc::rule(),
        );
        render_status_chrome(root, geom.status_strip);
    });

    view.declare_semantic(KEY_WORKSPACE_SHELL_ROOT, Role::Group, COPY_ACC_SHELL_ROOT);
    geom
}

fn build_top_preset_toolbar(
    state: &WorkspaceShellState,
    rect: Rect,
    compact: bool,
    view: &mut ViewBuilder<'_>,
) {
    let bar_desc = RawNodeDesc::container()
        .row()
        .width(Dim::px(rect.width()))
        .height(Dim::px(rect.height()))
        .fill(Token::HEADER_BG.raw())
        .padding(Edges::ltrb(8.0, 4.0, 8.0, 4.0))
        .gap(if compact { 4.0 } else { 6.0 });

    view.container(KEY_WORKSPACE_TOP_BAR, bar_desc, |bar| {
        if !compact {
            bar.text(
                workspace_shell_key("ws_top_bar_title"),
                COPY_SHELL_TITLE,
                TextStyle::sized(13.0),
            );
        }

        let preset_row_desc = RawNodeDesc::container().row().gap(4.0);
        bar.container(KEY_WORKSPACE_PRESET_BAR, preset_row_desc, |presets| {
            for (idx, preset) in WorkspaceLayoutPreset::ALL.into_iter().enumerate() {
                let label = preset_label(preset);
                let active = state.active_preset == preset;
                let btn = ButtonDesc::toggle_button(label, active)
                    .compact()
                    .with_accessible_name(format!("切换至{label}工作区预设"));
                presets.button_action(
                    indexed_shell_key(KEY_WORKSPACE_PRESET_BTN_BASE, idx),
                    btn,
                    WorkspaceShellAction::ApplyPreset(preset),
                );
            }
        });
        bar.declare_semantic(KEY_WORKSPACE_PRESET_BAR, Role::TabList, COPY_ACC_TOP_BAR);

        let reset_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_RESET_LAYOUT)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name("重置工作区至默认编曲布局");
        bar.button_action(
            KEY_WORKSPACE_RESET_LAYOUT_BTN,
            reset_btn,
            WorkspaceShellAction::ResetDefaultLayout,
        );

        let left_label = if state.left_browser_open {
            COPY_TOGGLE_LEFT_HIDE
        } else {
            COPY_TOGGLE_LEFT_SHOW
        };
        let left_btn = ButtonDesc::toggle_button(left_label, state.left_browser_open)
            .compact()
            .with_accessible_name(left_label);
        bar.button_action(
            KEY_WORKSPACE_TOGGLE_LEFT_BTN,
            left_btn,
            WorkspaceShellAction::ToggleLeftBrowser,
        );

        let right_label = if state.right_inspector_open {
            COPY_TOGGLE_RIGHT_HIDE
        } else {
            COPY_TOGGLE_RIGHT_SHOW
        };
        let right_btn = ButtonDesc::toggle_button(right_label, state.right_inspector_open)
            .compact()
            .with_accessible_name(right_label);
        bar.button_action(
            KEY_WORKSPACE_TOGGLE_RIGHT_BTN,
            right_btn,
            WorkspaceShellAction::ToggleRightInspector,
        );

        let bottom_label = if state.bottom_drawer_open {
            COPY_TOGGLE_BOTTOM_HIDE
        } else {
            COPY_TOGGLE_BOTTOM_SHOW
        };
        let bottom_btn = ButtonDesc::toggle_button(bottom_label, state.bottom_drawer_open)
            .compact()
            .with_accessible_name(bottom_label);
        bar.button_action(
            KEY_WORKSPACE_TOGGLE_BOTTOM_BTN,
            bottom_btn,
            WorkspaceShellAction::ToggleBottomDrawer,
        );
    });
    view.declare_semantic(KEY_WORKSPACE_TOP_BAR, Role::Group, COPY_ACC_TOP_BAR);
}

fn build_bottom_drawer_nav(state: &WorkspaceShellState, view: &mut ViewBuilder<'_>) {
    let nav_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .height(Dim::px(28.0))
        .gap(4.0);
    view.container(KEY_WORKSPACE_BOTTOM_NAV, nav_desc, |nav| {
        for (idx, group) in BottomDrawerGroup::ALL.into_iter().enumerate() {
            let label = bottom_group_label(group);
            let active = state.bottom_drawer_open && state.active_bottom_group == group;
            let btn = ButtonDesc::toggle_button(label, active)
                .compact()
                .with_accessible_name(format!("切换至{label}抽屉分组"));
            nav.button_action(
                indexed_shell_key(KEY_WORKSPACE_BOTTOM_GROUP_BASE, idx),
                btn,
                WorkspaceShellAction::SelectBottomGroup(group),
            );
        }
    });
    view.declare_semantic(KEY_WORKSPACE_BOTTOM_NAV, Role::TabList, COPY_ACC_BOTTOM_NAV);
}

fn build_status_strip(state: &WorkspaceShellState, rect: Rect, view: &mut ViewBuilder<'_>) {
    let strip_desc = RawNodeDesc::container()
        .row()
        .width(Dim::px(rect.width()))
        .height(Dim::px(rect.height()))
        .fill(Token::HEADER_BG.raw())
        .padding(Edges::ltrb(8.0, 3.0, 8.0, 3.0))
        .gap(8.0);
    view.container(KEY_WORKSPACE_STATUS_STRIP, strip_desc, |strip| {
        strip.badge(
            workspace_shell_key("ws_status_preset_badge"),
            BadgeDesc::label(preset_label(state.active_preset)),
        );
        strip.text(
            workspace_shell_key("ws_status_message_text"),
            state.status_message.clone(),
            TextStyle::sized(11.5),
        );
    });
}
