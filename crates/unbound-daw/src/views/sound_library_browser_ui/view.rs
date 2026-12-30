use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::sound_library_browser_ui::copy::{
    COPY_BADGE_LOOP, COPY_BADGE_MISSING, COPY_BADGE_ONESHOT, COPY_BADGE_PINNED, COPY_CLEAR_FILTERS,
    COPY_COL_BPM, COPY_COL_DURATION, COPY_COL_KEY, COPY_COL_LOUDNESS, COPY_COL_NAME,
    COPY_COL_RATING, COPY_COL_TYPE, COPY_COL_WAVEFORM, COPY_EMPTY_STATE, COPY_FACET_TREE_TITLE,
    COPY_FAVORITES_ONLY, COPY_KEYBOARD_HINT, COPY_SEARCH_PLACEHOLDER, COPY_SMART_COLLECTIONS,
    COPY_SORT_ASC, COPY_SORT_DESC, COPY_TAG_CAPSULES_TITLE, format_bpm_range, format_drag_badge,
    format_footer_status, format_key_filter, loop_kind_label, sort_order_label,
};
use crate::views::sound_library_browser_ui::layout::{BrowserLayoutGeometry, LIST_ROW_HEIGHT};
use crate::views::sound_library_browser_ui::state::SoundLibraryBrowserState;
use crate::views::sound_library_browser_ui::types::LoopKindFilter;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub const MAX_BROWSER_FRAME_PRIMITIVES: usize = 1350;
const MAX_WAVEFORM_BARS_PER_ROW: usize = 6;
const MAX_TAG_CAPSULES: usize = 10;
const MAX_SMART_COLLECTIONS: usize = 6;
const MAX_FACET_OPTIONS_PER_GROUP: usize = 4;

fn transparent_color() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
}

fn push_rect(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    stroke_width: f32,
    opacity: f32,
) {
    cmds.push(Draw2dCommand::Rect {
        rect,
        fill,
        stroke,
        stroke_width,
        opacity,
    });
}

fn push_rounded_rect(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    radius: f32,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    stroke_width: f32,
    opacity: f32,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [radius; 4],
        fill,
        stroke,
        stroke_width,
        opacity,
    });
}

fn push_text(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    text: String,
    font_size: f32,
    color: Draw2dColor,
) {
    cmds.push(Draw2dCommand::text(rect, text, font_size, color));
}

pub fn build_sound_library_browser_view(
    state: &SoundLibraryBrowserState,
    rect: Rect,
    theme: DawThemeId,
) -> Vec<Draw2dCommand> {
    let tokens = StudioThemeTokens::for_theme(theme);
    let geom = BrowserLayoutGeometry::compute(rect);
    let mut cmds = Vec::with_capacity(512);

    push_rect(
        &mut cmds,
        geom.root_rect,
        tokens.surface.canvas.to_draw2d(),
        transparent_color(),
        0.0,
        1.0,
    );

    build_toolbar(&mut cmds, state, &geom, tokens);
    build_tag_strip(&mut cmds, state, &geom, tokens);
    build_sidebar(&mut cmds, state, &geom, tokens);
    build_sample_list(&mut cmds, state, &geom, tokens);
    build_footer(&mut cmds, state, &geom, tokens);
    build_drag_preview(&mut cmds, state, &geom, tokens);

    cmds
}

fn build_toolbar(
    cmds: &mut Vec<Draw2dCommand>,
    state: &SoundLibraryBrowserState,
    geom: &BrowserLayoutGeometry,
    tokens: &StudioThemeTokens,
) {
    push_rounded_rect(
        cmds,
        geom.toolbar_rect,
        5.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
        1.0,
    );

    let search_text = if state.search_text.trim().is_empty() {
        COPY_SEARCH_PLACEHOLDER.to_string()
    } else {
        state.search_text.clone()
    };
    let search_color = if state.search_text.trim().is_empty() {
        tokens.text.secondary.to_draw2d()
    } else {
        tokens.text.primary.to_draw2d()
    };
    push_rounded_rect(
        cmds,
        geom.search_rect,
        4.0,
        tokens.surface.canvas.to_draw2d(),
        tokens.border.control_border.to_draw2d(),
        1.0,
        1.0,
    );
    push_text(
        cmds,
        Rect::new(
            geom.search_rect.origin.x + 8.0,
            geom.search_rect.origin.y + 4.0,
            (geom.search_rect.size.x - 16.0).max(40.0),
            geom.search_rect.size.y - 6.0,
        ),
        search_text,
        11.5,
        search_color,
    );

    let bpm_active = state.bpm_filter.is_active();
    push_rounded_rect(
        cmds,
        geom.bpm_rect,
        4.0,
        if bpm_active {
            tokens.accent.soft.to_draw2d()
        } else {
            tokens.surface.card.to_draw2d()
        },
        if bpm_active {
            tokens.accent.selection_border.to_draw2d()
        } else {
            tokens.border.subtle.to_draw2d()
        },
        1.0,
        1.0,
    );
    push_text(
        cmds,
        Rect::new(
            geom.bpm_rect.origin.x + 6.0,
            geom.bpm_rect.origin.y + 4.0,
            (geom.bpm_rect.size.x - 12.0).max(32.0),
            geom.bpm_rect.size.y - 6.0,
        ),
        format_bpm_range(state.bpm_filter.min, state.bpm_filter.max),
        10.5,
        tokens.text.primary.to_draw2d(),
    );

    let key_active = state.key_filter.is_some();
    push_rounded_rect(
        cmds,
        geom.key_rect,
        4.0,
        if key_active {
            tokens.accent.soft.to_draw2d()
        } else {
            tokens.surface.card.to_draw2d()
        },
        if key_active {
            tokens.accent.selection_border.to_draw2d()
        } else {
            tokens.border.subtle.to_draw2d()
        },
        1.0,
        1.0,
    );
    push_text(
        cmds,
        Rect::new(
            geom.key_rect.origin.x + 6.0,
            geom.key_rect.origin.y + 4.0,
            (geom.key_rect.size.x - 12.0).max(28.0),
            geom.key_rect.size.y - 6.0,
        ),
        format_key_filter(state.key_filter.as_deref()),
        10.5,
        tokens.text.primary.to_draw2d(),
    );

    let seg_w = (geom.loop_toggle_rect.size.x / 3.0).max(32.0);
    let kinds = [
        LoopKindFilter::All,
        LoopKindFilter::OneShot,
        LoopKindFilter::Loop,
    ];
    for (idx, kind) in kinds.iter().enumerate() {
        let seg_rect = Rect::new(
            geom.loop_toggle_rect.origin.x + idx as f32 * seg_w,
            geom.loop_toggle_rect.origin.y,
            seg_w - 2.0,
            geom.loop_toggle_rect.size.y,
        );
        let active = state.loop_kind_filter == *kind;
        push_rounded_rect(
            cmds,
            seg_rect,
            3.5,
            if active {
                tokens.accent.primary.to_draw2d()
            } else {
                tokens.surface.card.to_draw2d()
            },
            if active {
                tokens.accent.selection_border.to_draw2d()
            } else {
                tokens.border.subtle.to_draw2d()
            },
            1.0,
            1.0,
        );
        push_text(
            cmds,
            Rect::new(
                seg_rect.origin.x + 3.0,
                seg_rect.origin.y + 4.0,
                (seg_rect.size.x - 6.0).max(20.0),
                seg_rect.size.y - 6.0,
            ),
            loop_kind_label(*kind).to_string(),
            9.5,
            if active {
                tokens.text.on_accent.to_draw2d()
            } else {
                tokens.text.secondary.to_draw2d()
            },
        );
    }

    push_rounded_rect(
        cmds,
        geom.sort_rect,
        4.0,
        tokens.surface.card.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
        1.0,
    );
    let dir_label = if state.sort_desc {
        COPY_SORT_DESC
    } else {
        COPY_SORT_ASC
    };
    push_text(
        cmds,
        Rect::new(
            geom.sort_rect.origin.x + 5.0,
            geom.sort_rect.origin.y + 4.0,
            (geom.sort_rect.size.x - 10.0).max(28.0),
            geom.sort_rect.size.y - 6.0,
        ),
        format!("{} {}", sort_order_label(state.sort_order), dir_label),
        9.5,
        tokens.text.primary.to_draw2d(),
    );

    let has_filters = state.active_filter_count() > 0;
    push_rounded_rect(
        cmds,
        geom.clear_rect,
        4.0,
        if has_filters {
            tokens.status.warning_soft.to_draw2d()
        } else {
            tokens.surface.card.to_draw2d()
        },
        if has_filters {
            tokens.status.warning.to_draw2d()
        } else {
            tokens.border.subtle.to_draw2d()
        },
        1.0,
        1.0,
    );
    push_text(
        cmds,
        Rect::new(
            geom.clear_rect.origin.x + 6.0,
            geom.clear_rect.origin.y + 4.0,
            (geom.clear_rect.size.x - 12.0).max(24.0),
            geom.clear_rect.size.y - 6.0,
        ),
        COPY_CLEAR_FILTERS.to_string(),
        10.0,
        if has_filters {
            tokens.text.primary.to_draw2d()
        } else {
            tokens.text.disabled.to_draw2d()
        },
    );
}

fn build_tag_strip(
    cmds: &mut Vec<Draw2dCommand>,
    state: &SoundLibraryBrowserState,
    geom: &BrowserLayoutGeometry,
    tokens: &StudioThemeTokens,
) {
    push_text(
        cmds,
        Rect::new(
            geom.tag_strip_rect.origin.x + 2.0,
            geom.tag_strip_rect.origin.y + 5.0,
            58.0,
            16.0,
        ),
        COPY_TAG_CAPSULES_TITLE.to_string(),
        10.5,
        tokens.text.secondary.to_draw2d(),
    );

    let mut x = geom.tag_strip_rect.origin.x + 64.0;
    let max_x = geom.tag_strip_rect.origin.x + geom.tag_strip_rect.size.x - 10.0;
    for tag in state.tag_capsules.iter().take(MAX_TAG_CAPSULES) {
        let chip_w = ((tag.label.chars().count() as f32) * 11.5 + 20.0).clamp(44.0, 120.0);
        if x + chip_w > max_x {
            break;
        }
        let chip_rect = Rect::new(x, geom.tag_strip_rect.origin.y + 2.0, chip_w, 22.0);
        push_rounded_rect(
            cmds,
            chip_rect,
            11.0,
            if tag.active {
                tokens.accent.selection_fill.to_draw2d()
            } else {
                tokens.surface.panel.to_draw2d()
            },
            if tag.active {
                tokens.accent.selection_border.to_draw2d()
            } else {
                tokens.border.subtle.to_draw2d()
            },
            1.0,
            1.0,
        );
        push_text(
            cmds,
            Rect::new(x + 9.0, chip_rect.origin.y + 4.0, chip_w - 18.0, 14.0),
            tag.label.clone(),
            10.0,
            if tag.active {
                tokens.text.primary.to_draw2d()
            } else {
                tokens.text.secondary.to_draw2d()
            },
        );
        x += chip_w + 6.0;
    }
}

fn build_sidebar(
    cmds: &mut Vec<Draw2dCommand>,
    state: &SoundLibraryBrowserState,
    geom: &BrowserLayoutGeometry,
    tokens: &StudioThemeTokens,
) {
    push_rounded_rect(
        cmds,
        geom.sidebar_rect,
        6.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
        1.0,
    );

    let sx = geom.sidebar_rect.origin.x + 8.0;
    let sw = (geom.sidebar_rect.size.x - 16.0).max(80.0);
    let max_y = geom.sidebar_rect.origin.y + geom.sidebar_rect.size.y - 8.0;
    let mut y = geom.sidebar_rect.origin.y + 8.0;

    push_text(
        cmds,
        Rect::new(sx, y, sw, 16.0),
        COPY_SMART_COLLECTIONS.to_string(),
        11.0,
        tokens.text.secondary.to_draw2d(),
    );
    y += 20.0;

    let fav_rect = Rect::new(sx, y, sw, 22.0);
    push_rounded_rect(
        cmds,
        fav_rect,
        4.0,
        if state.favorites_only {
            tokens.accent.selection_fill.to_draw2d()
        } else {
            tokens.surface.card.to_draw2d()
        },
        if state.favorites_only {
            tokens.accent.selection_border.to_draw2d()
        } else {
            transparent_color()
        },
        1.0,
        1.0,
    );
    push_text(
        cmds,
        Rect::new(sx + 8.0, y + 4.0, sw - 16.0, 14.0),
        format!("★ {COPY_FAVORITES_ONLY}"),
        10.5,
        tokens.text.primary.to_draw2d(),
    );
    y += 26.0;

    for col in state.smart_collections.iter().take(MAX_SMART_COLLECTIONS) {
        if y + 22.0 > max_y {
            break;
        }
        let col_rect = Rect::new(sx, y, sw, 22.0);
        push_rounded_rect(
            cmds,
            col_rect,
            4.0,
            if col.active {
                tokens.accent.selection_fill.to_draw2d()
            } else {
                tokens.surface.card.to_draw2d()
            },
            if col.active {
                tokens.accent.selection_border.to_draw2d()
            } else {
                transparent_color()
            },
            1.0,
            1.0,
        );
        let prefix = if col.pinned {
            format!("[{COPY_BADGE_PINNED}] ")
        } else {
            String::new()
        };
        push_text(
            cmds,
            Rect::new(sx + 8.0, y + 4.0, (sw - 48.0).max(40.0), 14.0),
            format!("{prefix}{}", col.name),
            10.5,
            tokens.text.primary.to_draw2d(),
        );
        push_text(
            cmds,
            Rect::new(sx + sw - 38.0, y + 4.0, 32.0, 14.0),
            col.count.to_string(),
            9.5,
            tokens.text.secondary.to_draw2d(),
        );
        y += 25.0;
    }

    if y + 24.0 <= max_y {
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(sx, y + 2.0),
            end: Vec2::new(sx + sw, y + 2.0),
            color: tokens.border.divider.to_draw2d(),
            width: 1.0,
            opacity: 1.0,
        });
        y += 10.0;
        push_text(
            cmds,
            Rect::new(sx, y, sw, 16.0),
            COPY_FACET_TREE_TITLE.to_string(),
            11.0,
            tokens.text.secondary.to_draw2d(),
        );
        y += 20.0;
    }

    for facet in &state.facets {
        if y + 20.0 > max_y {
            break;
        }
        let expanded = state.expanded_facets.contains(&facet.group);
        let arrow = if expanded { "▾" } else { "▸" };
        push_rounded_rect(
            cmds,
            Rect::new(sx, y, sw, 20.0),
            3.0,
            tokens.surface.card.to_draw2d(),
            transparent_color(),
            0.0,
            1.0,
        );
        push_text(
            cmds,
            Rect::new(sx + 6.0, y + 3.0, sw - 12.0, 14.0),
            format!("{arrow} {}", facet.label),
            10.5,
            tokens.text.primary.to_draw2d(),
        );
        y += 22.0;

        if expanded {
            for opt in facet.options.iter().take(MAX_FACET_OPTIONS_PER_GROUP) {
                if y + 18.0 > max_y {
                    break;
                }
                if opt.selected {
                    push_rounded_rect(
                        cmds,
                        Rect::new(sx + 10.0, y, sw - 12.0, 18.0),
                        3.0,
                        tokens.accent.soft.to_draw2d(),
                        tokens.accent.selection_border.to_draw2d(),
                        0.8,
                        1.0,
                    );
                }
                push_text(
                    cmds,
                    Rect::new(sx + 16.0, y + 2.0, (sw - 58.0).max(36.0), 14.0),
                    opt.label.clone(),
                    10.0,
                    if opt.selected {
                        tokens.text.primary.to_draw2d()
                    } else {
                        tokens.text.secondary.to_draw2d()
                    },
                );
                push_text(
                    cmds,
                    Rect::new(sx + sw - 38.0, y + 2.0, 32.0, 14.0),
                    opt.count.to_string(),
                    9.5,
                    tokens.text.secondary.to_draw2d(),
                );
                y += 19.0;
            }
        }
    }
}

struct ColumnLayout {
    name_x: f32,
    name_w: f32,
    type_x: f32,
    type_w: f32,
    bpm_x: f32,
    bpm_w: f32,
    key_x: f32,
    key_w: f32,
    dur_x: f32,
    dur_w: f32,
    lufs_x: f32,
    lufs_w: f32,
    wave_x: f32,
    wave_w: f32,
    rating_x: f32,
    rating_w: f32,
}

impl ColumnLayout {
    fn from_list_rect(rect: Rect, compact: bool) -> Self {
        let base_x = rect.origin.x + 8.0;
        let avail = (rect.size.x - 16.0).max(240.0);
        let type_w = 46.0;
        let bpm_w = 46.0;
        let key_w = 42.0;
        let dur_w = 56.0;
        let lufs_w = if compact { 0.0 } else { 70.0 };
        let wave_w = if compact { 44.0 } else { 64.0 };
        let rating_w = if compact { 58.0 } else { 82.0 };
        let fixed = type_w + bpm_w + key_w + dur_w + lufs_w + wave_w + rating_w;
        let name_w = (avail - fixed).max(90.0);
        let mut x = base_x;
        let name_x = x;
        x += name_w;
        let type_x = x;
        x += type_w;
        let bpm_x = x;
        x += bpm_w;
        let key_x = x;
        x += key_w;
        let dur_x = x;
        x += dur_w;
        let lufs_x = x;
        x += lufs_w;
        let wave_x = x;
        x += wave_w;
        let rating_x = x;
        Self {
            name_x,
            name_w,
            type_x,
            type_w,
            bpm_x,
            bpm_w,
            key_x,
            key_w,
            dur_x,
            dur_w,
            lufs_x,
            lufs_w,
            wave_x,
            wave_w,
            rating_x,
            rating_w,
        }
    }
}

fn build_sample_list(
    cmds: &mut Vec<Draw2dCommand>,
    state: &SoundLibraryBrowserState,
    geom: &BrowserLayoutGeometry,
    tokens: &StudioThemeTokens,
) {
    push_rounded_rect(
        cmds,
        geom.list_rect,
        6.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
        1.0,
    );

    let cols = ColumnLayout::from_list_rect(geom.list_rect, geom.compact_mode);
    push_rect(
        cmds,
        geom.list_header_rect,
        tokens.surface.card.to_draw2d(),
        transparent_color(),
        0.0,
        1.0,
    );
    let hy = geom.list_header_rect.origin.y + 5.0;
    let hc = tokens.text.secondary.to_draw2d();
    push_text(
        cmds,
        Rect::new(cols.name_x, hy, cols.name_w, 14.0),
        COPY_COL_NAME.to_string(),
        10.0,
        hc,
    );
    push_text(
        cmds,
        Rect::new(cols.type_x, hy, cols.type_w, 14.0),
        COPY_COL_TYPE.to_string(),
        10.0,
        hc,
    );
    push_text(
        cmds,
        Rect::new(cols.bpm_x, hy, cols.bpm_w, 14.0),
        COPY_COL_BPM.to_string(),
        10.0,
        hc,
    );
    push_text(
        cmds,
        Rect::new(cols.key_x, hy, cols.key_w, 14.0),
        COPY_COL_KEY.to_string(),
        10.0,
        hc,
    );
    push_text(
        cmds,
        Rect::new(cols.dur_x, hy, cols.dur_w, 14.0),
        COPY_COL_DURATION.to_string(),
        10.0,
        hc,
    );
    if cols.lufs_w > 0.0 {
        push_text(
            cmds,
            Rect::new(cols.lufs_x, hy, cols.lufs_w, 14.0),
            COPY_COL_LOUDNESS.to_string(),
            10.0,
            hc,
        );
    }
    push_text(
        cmds,
        Rect::new(cols.wave_x, hy, cols.wave_w, 14.0),
        COPY_COL_WAVEFORM.to_string(),
        10.0,
        hc,
    );
    push_text(
        cmds,
        Rect::new(cols.rating_x, hy, cols.rating_w, 14.0),
        COPY_COL_RATING.to_string(),
        10.0,
        hc,
    );

    let (start, end) = state.visible_row_range(geom.max_visible_rows);
    if start == end {
        push_text(
            cmds,
            Rect::new(
                geom.list_body_rect.origin.x + 20.0,
                geom.list_body_rect.origin.y + 24.0,
                (geom.list_body_rect.size.x - 40.0).max(160.0),
                20.0,
            ),
            COPY_EMPTY_STATE.to_string(),
            11.5,
            tokens.text.secondary.to_draw2d(),
        );
        return;
    }

    for (vis_idx, row) in state.rows[start..end].iter().enumerate() {
        let ry = geom.list_body_rect.origin.y + vis_idx as f32 * LIST_ROW_HEIGHT;
        let row_rect = Rect::new(
            geom.list_body_rect.origin.x + 2.0,
            ry + 1.0,
            geom.list_body_rect.size.x - 4.0,
            LIST_ROW_HEIGHT - 2.0,
        );
        let is_selected = row.selected
            || state.selected_sample_id == Some(row.sample_id)
            || state.selected_sample_ids.contains(&row.sample_id);
        let is_hovered = state.hovered_sample_id == Some(row.sample_id);
        let row_bg = if is_selected {
            tokens.accent.selection_fill.to_draw2d()
        } else if is_hovered {
            tokens.accent.soft.to_draw2d()
        } else if vis_idx % 2 == 1 {
            tokens.surface.card.to_draw2d()
        } else {
            tokens.surface.panel.to_draw2d()
        };
        let row_border = if is_selected {
            tokens.accent.selection_border.to_draw2d()
        } else {
            transparent_color()
        };
        push_rounded_rect(
            cmds,
            row_rect,
            3.5,
            row_bg,
            row_border,
            if is_selected { 1.0 } else { 0.0 },
            1.0,
        );

        let name_text = if row.missing {
            format!("{} [{COPY_BADGE_MISSING}]", row.display_name)
        } else {
            row.display_name.clone()
        };
        let name_color = if row.missing {
            tokens.status.error.to_draw2d()
        } else {
            tokens.text.primary.to_draw2d()
        };
        push_text(
            cmds,
            Rect::new(cols.name_x, ry + 7.0, cols.name_w - 6.0, 14.0),
            name_text,
            10.5,
            name_color,
        );

        let badge_rect = Rect::new(cols.type_x, ry + 6.0, cols.type_w - 6.0, 16.0);
        let badge_bg = if row.is_loop {
            tokens.status.collab_diff_soft.to_draw2d()
        } else {
            tokens.surface.canvas.to_draw2d()
        };
        let badge_fg = if row.is_loop {
            tokens.status.collab_diff.to_draw2d()
        } else {
            tokens.text.secondary.to_draw2d()
        };
        push_rounded_rect(
            cmds,
            badge_rect,
            3.0,
            badge_bg,
            tokens.border.subtle.to_draw2d(),
            0.7,
            1.0,
        );
        push_text(
            cmds,
            Rect::new(
                badge_rect.origin.x + 5.0,
                badge_rect.origin.y + 2.0,
                badge_rect.size.x - 8.0,
                12.0,
            ),
            if row.is_loop {
                COPY_BADGE_LOOP.to_string()
            } else {
                COPY_BADGE_ONESHOT.to_string()
            },
            9.0,
            badge_fg,
        );

        let meta_color = tokens.text.secondary.to_draw2d();
        push_text(
            cmds,
            Rect::new(cols.bpm_x, ry + 7.0, cols.bpm_w - 4.0, 14.0),
            row.bpm_label.clone(),
            10.0,
            meta_color,
        );
        push_text(
            cmds,
            Rect::new(cols.key_x, ry + 7.0, cols.key_w - 4.0, 14.0),
            row.key_label.clone(),
            10.0,
            meta_color,
        );
        push_text(
            cmds,
            Rect::new(cols.dur_x, ry + 7.0, cols.dur_w - 4.0, 14.0),
            row.duration_label.clone(),
            10.0,
            meta_color,
        );
        if cols.lufs_w > 0.0 {
            push_text(
                cmds,
                Rect::new(cols.lufs_x, ry + 7.0, cols.lufs_w - 4.0, 14.0),
                row.lufs_label.clone(),
                9.5,
                meta_color,
            );
        }

        let bar_count = row.waveform_bars.len().min(MAX_WAVEFORM_BARS_PER_ROW);
        if bar_count > 0 {
            let slot_w = ((cols.wave_w - 8.0) / MAX_WAVEFORM_BARS_PER_ROW as f32).max(4.0);
            let center_y = ry + LIST_ROW_HEIGHT * 0.5;
            let wave_color = if row.missing {
                tokens.status.error.to_draw2d()
            } else if is_selected {
                tokens.accent.primary.to_draw2d()
            } else {
                tokens.waveform.fill.to_draw2d()
            };
            for (b_idx, &amp) in row.waveform_bars.iter().take(bar_count).enumerate() {
                let norm = amp.clamp(0.08, 1.0);
                let bh = norm * 16.0;
                let bx = cols.wave_x + b_idx as f32 * slot_w;
                push_rect(
                    cmds,
                    Rect::new(bx, center_y - bh * 0.5, (slot_w - 2.0).max(2.0), bh),
                    wave_color,
                    transparent_color(),
                    0.0,
                    1.0,
                );
            }
        }

        let clamped_rating = row.rating.min(5) as usize;
        let stars: String = (0..5)
            .map(|i| if i < clamped_rating { '★' } else { '☆' })
            .collect();
        let fav_mark = if row.favorite { "♥" } else { "♡" };
        push_text(
            cmds,
            Rect::new(cols.rating_x, ry + 7.0, cols.rating_w - 4.0, 14.0),
            format!("{fav_mark} {stars}"),
            10.0,
            if row.favorite {
                tokens.status.warning.to_draw2d()
            } else {
                tokens.text.secondary.to_draw2d()
            },
        );
    }
}

fn build_footer(
    cmds: &mut Vec<Draw2dCommand>,
    state: &SoundLibraryBrowserState,
    geom: &BrowserLayoutGeometry,
    tokens: &StudioThemeTokens,
) {
    push_rounded_rect(
        cmds,
        geom.footer_rect,
        4.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
        1.0,
    );
    let (start, end) = state.visible_row_range(geom.max_visible_rows);
    let selected_count = state
        .selected_sample_ids
        .len()
        .max(usize::from(state.selected_sample_id.is_some()));
    let status = format_footer_status(
        state.total_match_count.max(state.rows.len()),
        selected_count,
        if end > start { start + 1 } else { 0 },
        end,
    );
    push_text(
        cmds,
        Rect::new(
            geom.footer_rect.origin.x + 8.0,
            geom.footer_rect.origin.y + 5.0,
            (geom.footer_rect.size.x * 0.55).max(160.0),
            14.0,
        ),
        status,
        10.0,
        tokens.text.secondary.to_draw2d(),
    );
    if !geom.compact_mode {
        push_text(
            cmds,
            Rect::new(
                geom.footer_rect.origin.x + geom.footer_rect.size.x * 0.58,
                geom.footer_rect.origin.y + 5.0,
                geom.footer_rect.size.x * 0.40,
                14.0,
            ),
            COPY_KEYBOARD_HINT.to_string(),
            9.5,
            tokens.text.secondary.to_draw2d(),
        );
    }
}

fn build_drag_preview(
    cmds: &mut Vec<Draw2dCommand>,
    state: &SoundLibraryBrowserState,
    geom: &BrowserLayoutGeometry,
    tokens: &StudioThemeTokens,
) {
    if let Some(drag) = &state.drag_preview
        && drag.active
    {
        let bw = 230.0_f32.min((geom.root_rect.size.x - 24.0).max(140.0));
        let bh = 28.0;
        let max_x = (geom.root_rect.origin.x + geom.root_rect.size.x - bw - 6.0)
            .max(geom.root_rect.origin.x);
        let max_y = (geom.root_rect.origin.y + geom.root_rect.size.y - bh - 6.0)
            .max(geom.root_rect.origin.y);
        let bx = drag.pointer_x.clamp(geom.root_rect.origin.x + 6.0, max_x);
        let by = drag.pointer_y.clamp(geom.root_rect.origin.y + 6.0, max_y);
        let badge_rect = Rect::new(bx, by, bw, bh);
        push_rounded_rect(
            cmds,
            badge_rect,
            6.0,
            tokens.surface.overlay.to_draw2d(),
            tokens.accent.selection_border.to_draw2d(),
            1.5,
            0.96,
        );
        push_text(
            cmds,
            Rect::new(bx + 10.0, by + 7.0, bw - 20.0, 14.0),
            format_drag_badge(drag.sample_ids.len(), &drag.label),
            10.0,
            tokens.text.primary.to_draw2d(),
        );
    }
}
