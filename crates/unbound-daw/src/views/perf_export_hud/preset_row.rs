use unbound_app::prelude::{
    AppRuntime, Application, BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role,
    TextStyle,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::Rect;
use unbound_ui::theme::Token;

use crate::views::perf_export_hud::copy::{
    COPY_ACC_PRESET_LIST, COPY_PRESET_BTN_LOAD, COPY_PRESET_BTN_LOADED, COPY_PRESET_EMPTY_LIST,
    COPY_PRESET_SECTION_TITLE, format_preset_load_accessible_name,
};
use crate::views::perf_export_hud::types::{
    A11yNavKey, KEY_PRESET_LIST_PANEL, KEY_PRESET_LOAD_BTN_BASE, KEY_PRESET_ROW_BASE,
    PresetRowAction, PresetRowItem, indexed_perf_key, perf_hud_key,
};

pub fn handle_preset_row_key_activation(
    focused_preset_id: Option<&str>,
    key: A11yNavKey,
) -> Option<PresetRowAction> {
    match key {
        A11yNavKey::Enter | A11yNavKey::Space => focused_preset_id
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .map(|id| PresetRowAction::LoadPreset(id.to_string())),
        _ => None,
    }
}

pub fn apply_preset_row_action<A, F>(
    rows: &mut [PresetRowItem],
    runtime: &mut AppRuntime<A>,
    action: PresetRowAction,
    mut on_load_preset: F,
) -> bool
where
    A: Application,
    F: FnMut(String),
{
    let target_id = action.into_preset_id();
    let exists = rows.iter().any(|row| row.preset_id == target_id);
    if !exists {
        return false;
    }
    for row in rows.iter_mut() {
        row.is_loaded = row.preset_id == target_id;
    }
    on_load_preset(target_id);
    runtime.invalidate();
    true
}

pub fn build_preset_load_row<A, F>(
    index: usize,
    item: &PresetRowItem,
    is_focused: bool,
    narrow: bool,
    map_action: &F,
    view: &mut ViewBuilder<'_>,
) where
    A: Clone + Send + Sync + 'static,
    F: Fn(String) -> A,
{
    let row_key = indexed_perf_key(KEY_PRESET_ROW_BASE, index);
    let btn_key = indexed_perf_key(KEY_PRESET_LOAD_BTN_BASE, index);
    let fill = if item.is_loaded || is_focused {
        Token::ACCENT_SOFT.raw()
    } else {
        Token::SURFACE_RAISED.raw()
    };
    let row_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .fill(fill)
        .padding(Edges::ltrb(
            if narrow { 6.0 } else { 10.0 },
            4.0,
            if narrow { 6.0 } else { 10.0 },
            4.0,
        ))
        .gap(if narrow { 6.0 } else { 10.0 });

    view.container(row_key, row_desc, |row| {
        row.badge(
            indexed_perf_key(perf_hud_key("daw_perf_preset_cat"), index),
            BadgeDesc::label(item.category_label.clone()),
        );
        row.text(
            indexed_perf_key(perf_hud_key("daw_perf_preset_name"), index),
            item.display_name.clone(),
            TextStyle::sized(if narrow { 11.0 } else { 12.0 }),
        );
        let btn_label = if item.is_loaded {
            COPY_PRESET_BTN_LOADED
        } else {
            COPY_PRESET_BTN_LOAD
        };
        let acc_name = format_preset_load_accessible_name(&item.display_name, item.is_loaded);
        let btn = ButtonDesc::new(Rect::ZERO, btn_label)
            .with_variant(if item.is_loaded {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Subtle
            })
            .compact()
            .with_accessible_name(acc_name.clone());
        row.button_action(btn_key, btn, map_action(item.preset_id.clone()));
        row.declare_semantic(btn_key, Role::Button, acc_name);
    });
}

pub fn build_preset_load_list<A, F>(
    items: &[PresetRowItem],
    focused_widget_key: Option<u64>,
    narrow: bool,
    map_action: F,
    view: &mut ViewBuilder<'_>,
) where
    A: Clone + Send + Sync + 'static,
    F: Fn(String) -> A,
{
    let panel_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_SUNKEN.raw())
        .padding(Edges::ltrb(
            if narrow { 8.0 } else { 12.0 },
            6.0,
            if narrow { 8.0 } else { 12.0 },
            6.0,
        ))
        .gap(5.0);

    view.container(KEY_PRESET_LIST_PANEL, panel_desc, |panel| {
        panel.text(
            perf_hud_key("daw_perf_preset_section_title"),
            COPY_PRESET_SECTION_TITLE,
            TextStyle::sized(12.0),
        );
        if items.is_empty() {
            panel.text(
                perf_hud_key("daw_perf_preset_empty"),
                COPY_PRESET_EMPTY_LIST,
                TextStyle::sized(11.0),
            );
        } else {
            for (idx, item) in items.iter().enumerate() {
                let btn_key = indexed_perf_key(KEY_PRESET_LOAD_BTN_BASE, idx);
                let is_focused = focused_widget_key == Some(btn_key);
                build_preset_load_row(idx, item, is_focused, narrow, &map_action, panel);
            }
        }
    });
    view.declare_semantic(KEY_PRESET_LIST_PANEL, Role::Group, COPY_ACC_PRESET_LIST);
}
