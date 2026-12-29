use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, ScrollViewConfig, TextStyle,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::Rect;
use unbound_ui::theme::Token;

use crate::views::workspace_shell::copy::{
    COPY_ACC_BROWSER_FILTER, COPY_ACC_BROWSER_LIST, COPY_ACC_LEFT_BROWSER, COPY_BROWSER_BTN_LOAD,
    COPY_BROWSER_BTN_SELECTED, COPY_BROWSER_EMPTY, COPY_BROWSER_FILTER_CLEAR,
    COPY_BROWSER_FILTER_PLACEHOLDER, COPY_BROWSER_TITLE, browser_category_label,
    format_browser_count,
};
use crate::views::workspace_shell::state::WorkspaceShellState;
use crate::views::workspace_shell::types::{
    BrowserCategory, KEY_BROWSER_CATEGORY_BTN_BASE, KEY_BROWSER_CATEGORY_TABS,
    KEY_BROWSER_FILTER_BAR, KEY_BROWSER_FILTER_CLEAR_BTN, KEY_BROWSER_FILTER_INPUT,
    KEY_BROWSER_ITEM_ACTIVATE_BASE, KEY_BROWSER_ITEM_ROW_BASE, KEY_BROWSER_LIST_SCROLL,
    KEY_BROWSER_PANE, WorkspaceShellAction, indexed_shell_key, workspace_shell_key,
};

pub fn build_browser_pane(
    state: &WorkspaceShellState,
    rect: Rect,
    compact: bool,
    view: &mut ViewBuilder<'_>,
) {
    let filtered = state.filtered_browser_items();
    let total_in_category = state.total_items_in_active_category();
    let pad = if compact { 6.0 } else { 8.0 };

    let pane_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(rect.width()))
        .height(Dim::px(rect.height()))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(pad, pad, pad, pad))
        .gap(6.0);

    view.container(KEY_BROWSER_PANE, pane_desc, |pane| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        pane.container(
            workspace_shell_key("ws_browser_header"),
            header_desc,
            |header| {
                header.text(
                    workspace_shell_key("ws_browser_title"),
                    COPY_BROWSER_TITLE,
                    TextStyle::sized(13.0),
                );
                header.badge(
                    workspace_shell_key("ws_browser_count_badge"),
                    BadgeDesc::label(format_browser_count(filtered.len(), total_in_category)),
                );
            },
        );

        let tabs_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(4.0);
        pane.container(KEY_BROWSER_CATEGORY_TABS, tabs_desc, |tabs| {
            for (idx, category) in BrowserCategory::ALL.into_iter().enumerate() {
                let label = browser_category_label(category);
                let active = state.browser_category == category;
                let btn = ButtonDesc::toggle_button(label, active)
                    .compact()
                    .with_accessible_name(format!("切换至{label}分类"));
                tabs.button_action(
                    indexed_shell_key(KEY_BROWSER_CATEGORY_BTN_BASE, idx),
                    btn,
                    WorkspaceShellAction::SelectBrowserCategory(category),
                );
            }
        });
        pane.declare_semantic(KEY_BROWSER_CATEGORY_TABS, Role::TabList, COPY_BROWSER_TITLE);

        let filter_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill(Token::SURFACE_SUNKEN.raw())
            .padding(Edges::ltrb(6.0, 4.0, 6.0, 4.0))
            .gap(4.0);
        pane.container(KEY_BROWSER_FILTER_BAR, filter_desc, |bar| {
            let filter_display = if state.browser_filter_query.trim().is_empty() {
                COPY_BROWSER_FILTER_PLACEHOLDER.to_string()
            } else {
                format!("筛选：{}", state.browser_filter_query.trim())
            };
            bar.text(
                KEY_BROWSER_FILTER_INPUT,
                filter_display,
                TextStyle::sized(11.5),
            );
            bar.declare_semantic(
                KEY_BROWSER_FILTER_INPUT,
                Role::Group,
                COPY_ACC_BROWSER_FILTER,
            );
            if !state.browser_filter_query.trim().is_empty() {
                let clear_btn = ButtonDesc::new(Rect::ZERO, COPY_BROWSER_FILTER_CLEAR)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name("清空浏览器筛选关键字");
                bar.button_action(
                    KEY_BROWSER_FILTER_CLEAR_BTN,
                    clear_btn,
                    WorkspaceShellAction::ClearBrowserFilter,
                );
            }
        });

        let scroll_cfg = ScrollViewConfig {
            desc: Some(
                RawNodeDesc::container()
                    .column()
                    .width(Dim::percent(100.0))
                    .flex_grow(1.0)
                    .gap(4.0),
            ),
            ..ScrollViewConfig::vertical()
        };
        pane.scroll_view(KEY_BROWSER_LIST_SCROLL, scroll_cfg, |list| {
            if filtered.is_empty() {
                list.text(
                    workspace_shell_key("ws_browser_empty_text"),
                    COPY_BROWSER_EMPTY,
                    TextStyle::sized(12.0),
                );
            } else {
                for (idx, item) in filtered.iter().enumerate() {
                    let selected =
                        state.selected_browser_item_id.as_deref() == Some(item.id.as_str());
                    let row_desc = RawNodeDesc::container()
                        .column()
                        .width(Dim::percent(100.0))
                        .fill(if selected {
                            Token::ACCENT_SOFT.raw()
                        } else {
                            Token::SURFACE_SUNKEN.raw()
                        })
                        .padding(Edges::ltrb(6.0, 5.0, 6.0, 5.0))
                        .gap(3.0);
                    let row_key = indexed_shell_key(KEY_BROWSER_ITEM_ROW_BASE, idx);
                    list.container(row_key, row_desc, |row| {
                        let top_line = RawNodeDesc::container()
                            .row()
                            .width(Dim::percent(100.0))
                            .gap(6.0);
                        row.container(
                            indexed_shell_key(workspace_shell_key("ws_browser_item_top"), idx),
                            top_line,
                            |line| {
                                line.badge(
                                    indexed_shell_key(
                                        workspace_shell_key("ws_browser_item_tag"),
                                        idx,
                                    ),
                                    BadgeDesc::label(item.tag.clone()),
                                );
                                line.text(
                                    indexed_shell_key(
                                        workspace_shell_key("ws_browser_item_title"),
                                        idx,
                                    ),
                                    item.title.clone(),
                                    TextStyle::sized(12.0),
                                );
                            },
                        );
                        let bottom_line = RawNodeDesc::container()
                            .row()
                            .width(Dim::percent(100.0))
                            .gap(6.0);
                        row.container(
                            indexed_shell_key(workspace_shell_key("ws_browser_item_bot"), idx),
                            bottom_line,
                            |line| {
                                line.text(
                                    indexed_shell_key(
                                        workspace_shell_key("ws_browser_item_sub"),
                                        idx,
                                    ),
                                    item.subtitle.clone(),
                                    TextStyle::sized(11.0),
                                );
                                let action_label = if selected {
                                    COPY_BROWSER_BTN_SELECTED
                                } else {
                                    COPY_BROWSER_BTN_LOAD
                                };
                                let load_btn = ButtonDesc::new(Rect::ZERO, action_label)
                                    .with_variant(if selected {
                                        ButtonVariant::Primary
                                    } else {
                                        ButtonVariant::Subtle
                                    })
                                    .compact()
                                    .with_accessible_name(format!("载入素材 {}", item.title));
                                line.button_action(
                                    indexed_shell_key(KEY_BROWSER_ITEM_ACTIVATE_BASE, idx),
                                    load_btn,
                                    WorkspaceShellAction::ActivateBrowserItem(item.id.clone()),
                                );
                            },
                        );
                    });
                }
            }
        });
        pane.declare_semantic(KEY_BROWSER_LIST_SCROLL, Role::Group, COPY_ACC_BROWSER_LIST);
    });

    view.declare_semantic(KEY_BROWSER_PANE, Role::Group, COPY_ACC_LEFT_BROWSER);
}
