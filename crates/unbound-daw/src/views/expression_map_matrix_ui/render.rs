use unbound_app::prelude::{BadgeDesc, Dim, RawNodeDesc, Role, TextStyle};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::expression_map_matrix_ui::copy::{
    COPY_ACC_MAIN_CANVAS, COPY_ACC_PANEL_ROOT, COPY_BADGE_BUILTIN, COPY_BADGE_CUSTOM,
    COPY_BADGE_VERIFIED, COPY_BTN_ADD_SLOT, COPY_BTN_DUPLICATE_PRESET, COPY_BTN_EXPORT_MAP,
    COPY_BTN_IMPORT_MAP, COPY_BTN_MOVE_DOWN, COPY_BTN_MOVE_UP, COPY_BTN_NEW_PRESET,
    COPY_BTN_REMOVE_SLOT, COPY_COL_DYNAMIC, COPY_COL_GROUP, COPY_COL_LOOKAHEAD, COPY_COL_MODE,
    COPY_COL_SLOT_NAME, COPY_COL_SYMBOL, COPY_COL_TRIGGERS, COPY_EMPTY_PRESETS, COPY_EMPTY_SLOTS,
    COPY_FILTER_ALL, COPY_FOOTER_HINT, COPY_INSPECTOR_KS_LEAD, COPY_INSPECTOR_LEGATO,
    COPY_INSPECTOR_LOOKAHEAD, COPY_INSPECTOR_SELECTED_SLOT, COPY_INSPECTOR_SET_DEFAULT,
    COPY_INSPECTOR_SMOOTH, COPY_METER_CC1, COPY_METER_CC11, COPY_METER_CC21, COPY_PANEL_SUBTITLE,
    COPY_PANEL_TITLE, COPY_REMOTE_ACTIVE_LABEL, COPY_REMOTE_OUTPUT_LABEL, COPY_SEARCH_PLACEHOLDER,
    COPY_SECTION_MATRIX_TABLE, COPY_SECTION_MUTEX_INSPECTOR, COPY_SECTION_PRESET_BROWSER,
    COPY_SECTION_REMOTE_PADS, COPY_STATE_DISABLED, COPY_STATE_ENABLED, format_cc_percent,
    format_lookahead_readout, format_midi_note_name, format_smooth_ms,
};
use crate::views::expression_map_matrix_ui::state::{
    ArticulationModeKind, EXPMAP_MATRIX_MAX_PRIMITIVES, ExpressionMapMatrixAction,
    ExpressionMapMatrixState, ExpressionMapRenderStats, MAX_MUTEX_GROUPS, MAX_VISIBLE_MATRIX_ROWS,
    MAX_VISIBLE_PRESETS, MAX_VISIBLE_REMOTE_PADS, OrchestralSectionKind,
};
use crate::views::expression_map_matrix_ui::theme::ExpressionMapMatrixColors;

const fn panel_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const KEY_EXPMAP_MATRIX_ROOT: u64 = panel_key("daw_expmap_matrix_root");
pub const KEY_EXPMAP_MATRIX_HEADER: u64 = panel_key("daw_expmap_matrix_header");
pub const KEY_EXPMAP_MATRIX_CANVAS: u64 = panel_key("daw_expmap_matrix_canvas");
pub const KEY_EXPMAP_MATRIX_FOOTER: u64 = panel_key("daw_expmap_matrix_footer");

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MatrixWorkspaceLayout {
    pub canvas_w: f32,
    pub canvas_h: f32,
    pub left_rect: Rect,
    pub center_rect: Rect,
    pub right_rect: Rect,
    pub bottom_rect: Rect,
}

impl MatrixWorkspaceLayout {
    #[must_use]
    pub fn from_viewport(width_px: f32, height_px: f32) -> Self {
        let w = width_px.max(800.0);
        let h = height_px.max(600.0);
        let canvas_w = (w - 20.0).max(780.0);
        let canvas_h = (h - 86.0).max(514.0);
        let gap = 8.0;
        let bottom_h = if h < 740.0 { 126.0 } else { 138.0 };
        let top_h = (canvas_h - bottom_h - gap).max(340.0);
        let left_w = (canvas_w * 0.22).clamp(214.0, 276.0);
        let right_w = (canvas_w * 0.24).clamp(234.0, 298.0);
        let center_w = (canvas_w - left_w - right_w - gap * 2.0).max(320.0);

        let left_rect = Rect::new(0.0, 0.0, left_w, top_h);
        let center_rect = Rect::new(left_w + gap, 0.0, center_w, top_h);
        let right_rect = Rect::new(left_w + gap + center_w + gap, 0.0, right_w, top_h);
        let bottom_rect = Rect::new(0.0, top_h + gap, canvas_w, bottom_h);

        Self {
            canvas_w,
            canvas_h,
            left_rect,
            center_rect,
            right_rect,
            bottom_rect,
        }
    }

    #[must_use]
    pub fn filter_chip_rect(&self, index: usize) -> Rect {
        let pad = 10.0;
        let gap = 4.0;
        let inner_w = (self.left_rect.size.x - pad * 2.0).max(120.0);
        let chip_w = (inner_w - gap * 2.0) / 3.0;
        let row = (index / 3).min(1) as f32;
        let col = (index % 3) as f32;
        let y = self.left_rect.origin.y + 32.0 + row * 24.0;
        let x = self.left_rect.origin.x + pad + col * (chip_w + gap);
        Rect::new(x, y, chip_w, 20.0)
    }

    #[must_use]
    pub fn preset_card_rect(&self, visible_idx: usize) -> Rect {
        let pad = 10.0;
        let list_top = self.left_rect.origin.y + 112.0;
        let footer_reserve = 58.0;
        let avail_h = (self.left_rect.size.y - 112.0 - footer_reserve).max(180.0);
        let gap = 5.0;
        let card_h = ((avail_h - gap * 5.0) / 6.0).clamp(32.0, 52.0);
        let idx = visible_idx.min(MAX_VISIBLE_PRESETS.saturating_sub(1)) as f32;
        Rect::new(
            self.left_rect.origin.x + pad,
            list_top + idx * (card_h + gap),
            self.left_rect.size.x - pad * 2.0,
            card_h,
        )
    }

    #[must_use]
    pub fn preset_action_button_rect(&self, button_index: usize) -> Rect {
        let pad = 10.0;
        let gap = 6.0;
        let inner_w = self.left_rect.size.x - pad * 2.0;
        let btn_w = (inner_w - gap) * 0.5;
        let base_y = self.left_rect.origin.y + self.left_rect.size.y - 52.0;
        let row = (button_index / 2).min(1) as f32;
        let col = (button_index % 2) as f32;
        Rect::new(
            self.left_rect.origin.x + pad + col * (btn_w + gap),
            base_y + row * 23.0,
            btn_w,
            19.0,
        )
    }

    #[must_use]
    pub fn matrix_toolbar_button_rect(&self, button_index: usize) -> Rect {
        let pad = 10.0;
        let btn_w = 56.0;
        let gap = 4.0;
        let total_w = btn_w * 4.0 + gap * 3.0;
        let start_x = self.center_rect.origin.x + self.center_rect.size.x - pad - total_w;
        let idx = button_index.min(3) as f32;
        Rect::new(
            start_x + idx * (btn_w + gap),
            self.center_rect.origin.y + 8.0,
            btn_w,
            20.0,
        )
    }

    #[must_use]
    pub fn matrix_col_spans(&self) -> ([f32; 7], [f32; 7]) {
        let pad = 10.0;
        let inner_w = (self.center_rect.size.x - pad * 2.0).max(280.0);
        let ratios: [f32; 7] = [0.18, 0.09, 0.09, 0.09, 0.27, 0.13, 0.15];
        let mut xs = [0.0_f32; 7];
        let mut ws = [0.0_f32; 7];
        let mut cursor = self.center_rect.origin.x + pad;
        for i in 0..7 {
            xs[i] = cursor;
            ws[i] = inner_w * ratios[i];
            cursor += ws[i];
        }
        (xs, ws)
    }

    #[must_use]
    pub fn matrix_row_rect(&self, row_index: usize) -> Rect {
        let pad = 10.0;
        let rows_top = self.center_rect.origin.y + 62.0;
        let avail_h = (self.center_rect.size.y - 72.0).max(240.0);
        let gap = 5.0;
        let row_h = ((avail_h - gap * 7.0) / 8.0).clamp(28.0, 48.0);
        let idx = row_index.min(MAX_VISIBLE_MATRIX_ROWS.saturating_sub(1)) as f32;
        Rect::new(
            self.center_rect.origin.x + pad,
            rows_top + idx * (row_h + gap),
            self.center_rect.size.x - pad * 2.0,
            row_h,
        )
    }

    #[must_use]
    pub fn mutex_group_cell_rect(&self, group_index: usize) -> Rect {
        let pad = 10.0;
        let gap = 5.0;
        let inner_w = (self.right_rect.size.x - pad * 2.0).max(160.0);
        let cell_w = (inner_w - gap) * 0.5;
        let cell_h = 34.0;
        let idx = group_index.min(MAX_MUTEX_GROUPS - 1);
        let row = (idx / 2) as f32;
        let col = (idx % 2) as f32;
        Rect::new(
            self.right_rect.origin.x + pad + col * (cell_w + gap),
            self.right_rect.origin.y + 34.0 + row * (cell_h + gap),
            cell_w,
            cell_h,
        )
    }

    #[must_use]
    pub fn inspector_card_rect(&self) -> Rect {
        let pad = 10.0;
        let top = self.right_rect.origin.y + 196.0;
        let h = (self.right_rect.origin.y + self.right_rect.size.y - top - pad).max(160.0);
        Rect::new(
            self.right_rect.origin.x + pad,
            top,
            self.right_rect.size.x - pad * 2.0,
            h,
        )
    }

    #[must_use]
    pub fn inspector_set_default_btn_rect(&self) -> Rect {
        let card = self.inspector_card_rect();
        Rect::new(
            card.origin.x + card.size.x - 84.0,
            card.origin.y + 8.0,
            76.0,
            19.0,
        )
    }

    #[must_use]
    pub fn inspector_lookahead_minus_rect(&self) -> Rect {
        let card = self.inspector_card_rect();
        Rect::new(card.origin.x + 8.0, card.origin.y + 62.0, 22.0, 18.0)
    }

    #[must_use]
    pub fn inspector_lookahead_plus_rect(&self) -> Rect {
        let card = self.inspector_card_rect();
        Rect::new(
            card.origin.x + card.size.x - 30.0,
            card.origin.y + 62.0,
            22.0,
            18.0,
        )
    }

    #[must_use]
    pub fn inspector_unit_btn_rect(&self) -> Rect {
        let card = self.inspector_card_rect();
        Rect::new(
            card.origin.x + card.size.x - 56.0,
            card.origin.y + 40.0,
            48.0,
            17.0,
        )
    }

    #[must_use]
    pub fn inspector_legato_btn_rect(&self) -> Rect {
        let card = self.inspector_card_rect();
        Rect::new(
            card.origin.x + card.size.x - 66.0,
            card.origin.y + 104.0,
            58.0,
            18.0,
        )
    }

    #[must_use]
    pub fn inspector_smooth_minus_rect(&self) -> Rect {
        let card = self.inspector_card_rect();
        Rect::new(card.origin.x + 8.0, card.origin.y + 146.0, 22.0, 18.0)
    }

    #[must_use]
    pub fn inspector_smooth_plus_rect(&self) -> Rect {
        let card = self.inspector_card_rect();
        Rect::new(
            card.origin.x + card.size.x - 30.0,
            card.origin.y + 146.0,
            22.0,
            18.0,
        )
    }

    #[must_use]
    pub fn remote_pad_rect(&self, pad_index: usize) -> Rect {
        let pad = 10.0;
        let pads_area_w = (self.bottom_rect.size.x * 0.62 - pad * 1.5).max(380.0);
        let gap = 6.0;
        let cell_w = (pads_area_w - gap * 3.0) / 4.0;
        let top = self.bottom_rect.origin.y + 30.0;
        let avail_h = (self.bottom_rect.size.y - 38.0).max(76.0);
        let cell_h = (avail_h - gap) * 0.5;
        let idx = pad_index.min(MAX_VISIBLE_REMOTE_PADS - 1);
        let row = (idx / 4) as f32;
        let col = (idx % 4) as f32;
        Rect::new(
            self.bottom_rect.origin.x + pad + col * (cell_w + gap),
            top + row * (cell_h + gap),
            cell_w,
            cell_h,
        )
    }

    #[must_use]
    pub fn remote_meter_track_rect(&self, meter_index: usize) -> Rect {
        let pad = 10.0;
        let right_x = self.bottom_rect.origin.x + self.bottom_rect.size.x * 0.62 + 8.0;
        let right_w =
            (self.bottom_rect.origin.x + self.bottom_rect.size.x - right_x - pad).max(200.0);
        let track_x = right_x + 76.0;
        let track_w = (right_w - 144.0).max(60.0);
        let idx = meter_index.min(2) as f32;
        let y = self.bottom_rect.origin.y + 56.0 + idx * 22.0;
        Rect::new(track_x, y, track_w, 12.0)
    }
}

fn contains_point(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}

fn draw_preset_browser(
    state: &ExpressionMapMatrixState,
    layout: &MatrixWorkspaceLayout,
    colors: &ExpressionMapMatrixColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let r = layout.left_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: r,
        radii: [8.0; 4],
        fill: ExpressionMapMatrixColors::draw2d(colors.card_bg),
        stroke: ExpressionMapMatrixColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(r.origin.x + 10.0, r.origin.y + 8.0, r.size.x - 74.0, 18.0),
        COPY_SECTION_PRESET_BROWSER.to_owned(),
        12.5,
        ExpressionMapMatrixColors::draw2d(colors.text_primary),
    ));
    let filtered = state.filtered_preset_indices();
    cmds.push(Draw2dCommand::text(
        Rect::new(r.origin.x + r.size.x - 62.0, r.origin.y + 9.0, 52.0, 16.0),
        format!("{} 套", filtered.len()),
        10.5,
        ExpressionMapMatrixColors::draw2d(colors.text_secondary),
    ));

    let filter_labels = [
        (None, COPY_FILTER_ALL),
        (
            Some(OrchestralSectionKind::Strings),
            OrchestralSectionKind::Strings.label_zh(),
        ),
        (
            Some(OrchestralSectionKind::Woodwinds),
            OrchestralSectionKind::Woodwinds.label_zh(),
        ),
        (
            Some(OrchestralSectionKind::Brass),
            OrchestralSectionKind::Brass.label_zh(),
        ),
        (
            Some(OrchestralSectionKind::Percussion),
            OrchestralSectionKind::Percussion.label_zh(),
        ),
        (
            Some(OrchestralSectionKind::ChoirAndHarp),
            OrchestralSectionKind::ChoirAndHarp.label_zh(),
        ),
    ];
    for (idx, (section_opt, label)) in filter_labels.iter().enumerate() {
        let chip = layout.filter_chip_rect(idx);
        let active = state.section_filter == *section_opt;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: chip,
            radii: [4.0; 4],
            fill: ExpressionMapMatrixColors::draw2d(if active {
                colors.accent_primary
            } else {
                colors.panel_bg
            }),
            stroke: ExpressionMapMatrixColors::draw2d(if active {
                colors.accent_primary
            } else {
                colors.border_subtle
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                chip.origin.x + 5.0,
                chip.origin.y + 3.0,
                chip.size.x - 10.0,
                14.0,
            ),
            (*label).to_owned(),
            10.0,
            ExpressionMapMatrixColors::draw2d(if active {
                colors.text_on_accent
            } else {
                colors.text_primary
            }),
        ));
    }

    let search_rect = Rect::new(r.origin.x + 10.0, r.origin.y + 84.0, r.size.x - 20.0, 22.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: search_rect,
        radii: [4.0; 4],
        fill: ExpressionMapMatrixColors::draw2d(colors.panel_bg),
        stroke: ExpressionMapMatrixColors::draw2d(colors.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let search_text = if state.search_query.trim().is_empty() {
        COPY_SEARCH_PLACEHOLDER.to_owned()
    } else {
        state.search_query.clone()
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(
            search_rect.origin.x + 8.0,
            search_rect.origin.y + 4.0,
            search_rect.size.x - 14.0,
            14.0,
        ),
        search_text,
        10.0,
        ExpressionMapMatrixColors::draw2d(if state.search_query.trim().is_empty() {
            colors.text_secondary
        } else {
            colors.text_primary
        }),
    ));

    if filtered.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(r.origin.x + 12.0, r.origin.y + 132.0, r.size.x - 24.0, 24.0),
            COPY_EMPTY_PRESETS.to_owned(),
            10.5,
            ExpressionMapMatrixColors::draw2d(colors.text_secondary),
        ));
    } else {
        for (vis_idx, &preset_idx) in filtered.iter().take(MAX_VISIBLE_PRESETS).enumerate() {
            if let Some(preset) = state.presets.get(preset_idx) {
                let card = layout.preset_card_rect(vis_idx);
                let selected = preset_idx == state.selected_preset_index;
                cmds.push(Draw2dCommand::RoundedRect {
                    rect: card,
                    radii: [5.0; 4],
                    fill: ExpressionMapMatrixColors::draw2d(if selected {
                        colors.accent_selection_fill
                    } else {
                        colors.panel_bg
                    }),
                    stroke: ExpressionMapMatrixColors::draw2d(if selected {
                        colors.accent_selection_border
                    } else {
                        colors.border_subtle
                    }),
                    stroke_width: if selected { 1.5 } else { 1.0 },
                    opacity: 1.0,
                });
                cmds.push(Draw2dCommand::RoundedRect {
                    rect: Rect::new(
                        card.origin.x + 2.0,
                        card.origin.y + 4.0,
                        3.0,
                        card.size.y - 8.0,
                    ),
                    radii: [2.0; 4],
                    fill: ExpressionMapMatrixColors::draw2d(
                        colors.section_accent(preset.section.index()),
                    ),
                    stroke: ExpressionMapMatrixColors::draw2d(
                        colors.section_accent(preset.section.index()),
                    ),
                    stroke_width: 0.0,
                    opacity: 1.0,
                });
                cmds.push(Draw2dCommand::text(
                    Rect::new(
                        card.origin.x + 10.0,
                        card.origin.y + 4.0,
                        card.size.x - 16.0,
                        15.0,
                    ),
                    preset.name.clone(),
                    11.0,
                    ExpressionMapMatrixColors::draw2d(colors.text_primary),
                ));
                let origin_tag = if preset.is_builtin {
                    COPY_BADGE_BUILTIN
                } else {
                    COPY_BADGE_CUSTOM
                };
                let short_hash = preset.fnv1a_hex.get(..6).unwrap_or("000000");
                cmds.push(Draw2dCommand::text(
                    Rect::new(
                        card.origin.x + 10.0,
                        card.origin.y + 20.0,
                        card.size.x - 16.0,
                        14.0,
                    ),
                    format!(
                        "{} · {} 槽位 · {} · #{short_hash}",
                        preset.section.label_zh(),
                        preset.slots.len(),
                        origin_tag
                    ),
                    9.5,
                    ExpressionMapMatrixColors::draw2d(colors.text_secondary),
                ));
            }
        }
    }

    let action_buttons = [
        (COPY_BTN_NEW_PRESET, false),
        (COPY_BTN_DUPLICATE_PRESET, false),
        (COPY_BTN_IMPORT_MAP, false),
        (COPY_BTN_EXPORT_MAP, true),
    ];
    for (idx, (label, is_primary)) in action_buttons.iter().enumerate() {
        let btn = layout.preset_action_button_rect(idx);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: btn,
            radii: [4.0; 4],
            fill: ExpressionMapMatrixColors::draw2d(if *is_primary {
                colors.accent_primary
            } else {
                colors.panel_bg
            }),
            stroke: ExpressionMapMatrixColors::draw2d(if *is_primary {
                colors.accent_primary
            } else {
                colors.control_border
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                btn.origin.x + 6.0,
                btn.origin.y + 2.5,
                btn.size.x - 12.0,
                14.0,
            ),
            (*label).to_owned(),
            10.0,
            ExpressionMapMatrixColors::draw2d(if *is_primary {
                colors.text_on_accent
            } else {
                colors.text_primary
            }),
        ));
    }
}

fn draw_matrix_table(
    state: &ExpressionMapMatrixState,
    layout: &MatrixWorkspaceLayout,
    colors: &ExpressionMapMatrixColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let r = layout.center_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: r,
        radii: [8.0; 4],
        fill: ExpressionMapMatrixColors::draw2d(colors.card_bg),
        stroke: ExpressionMapMatrixColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let preset_title = state
        .current_preset()
        .map_or(COPY_SECTION_MATRIX_TABLE, |p| p.name.as_str());
    cmds.push(Draw2dCommand::text(
        Rect::new(
            r.origin.x + 10.0,
            r.origin.y + 9.0,
            (r.size.x - 260.0).max(120.0),
            18.0,
        ),
        format!("{COPY_SECTION_MATRIX_TABLE} · {preset_title}"),
        12.5,
        ExpressionMapMatrixColors::draw2d(colors.text_primary),
    ));

    let toolbar_labels = [
        (COPY_BTN_ADD_SLOT, true),
        (COPY_BTN_MOVE_UP, false),
        (COPY_BTN_MOVE_DOWN, false),
        (COPY_BTN_REMOVE_SLOT, false),
    ];
    for (idx, (label, primary)) in toolbar_labels.iter().enumerate() {
        let btn = layout.matrix_toolbar_button_rect(idx);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: btn,
            radii: [4.0; 4],
            fill: ExpressionMapMatrixColors::draw2d(if *primary {
                colors.accent_primary
            } else {
                colors.panel_bg
            }),
            stroke: ExpressionMapMatrixColors::draw2d(if *primary {
                colors.accent_primary
            } else {
                colors.control_border
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                btn.origin.x + 5.0,
                btn.origin.y + 3.0,
                btn.size.x - 10.0,
                14.0,
            ),
            (*label).to_owned(),
            9.5,
            ExpressionMapMatrixColors::draw2d(if *primary {
                colors.text_on_accent
            } else {
                colors.text_primary
            }),
        ));
    }

    let (col_x, col_w) = layout.matrix_col_spans();
    let hdr_y = r.origin.y + 36.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(r.origin.x + 10.0, hdr_y, r.size.x - 20.0, 20.0),
        radii: [4.0; 4],
        fill: ExpressionMapMatrixColors::draw2d(colors.panel_bg),
        stroke: ExpressionMapMatrixColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let headers = [
        COPY_COL_SLOT_NAME,
        COPY_COL_SYMBOL,
        COPY_COL_MODE,
        COPY_COL_GROUP,
        COPY_COL_TRIGGERS,
        COPY_COL_LOOKAHEAD,
        COPY_COL_DYNAMIC,
    ];
    for (idx, label) in headers.iter().enumerate() {
        cmds.push(Draw2dCommand::text(
            Rect::new(col_x[idx] + 4.0, hdr_y + 3.0, col_w[idx] - 6.0, 14.0),
            (*label).to_owned(),
            10.0,
            ExpressionMapMatrixColors::draw2d(colors.text_secondary),
        ));
    }

    let Some(preset) = state.current_preset() else {
        return;
    };
    if preset.slots.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(r.origin.x + 16.0, r.origin.y + 84.0, r.size.x - 32.0, 22.0),
            COPY_EMPTY_SLOTS.to_owned(),
            11.0,
            ExpressionMapMatrixColors::draw2d(colors.text_secondary),
        ));
        return;
    }

    for (row_idx, slot) in preset
        .slots
        .iter()
        .take(MAX_VISIBLE_MATRIX_ROWS)
        .enumerate()
    {
        let row = layout.matrix_row_rect(row_idx);
        let selected = row_idx == state.selected_slot_index;
        let is_live_active = slot.id == state.telemetry.active_slot_id;
        let group_color = colors.group_accent(slot.group_id);

        cmds.push(Draw2dCommand::RoundedRect {
            rect: row,
            radii: [5.0; 4],
            fill: ExpressionMapMatrixColors::draw2d(if selected {
                colors.accent_selection_fill
            } else {
                colors.panel_bg
            }),
            stroke: ExpressionMapMatrixColors::draw2d(if is_live_active {
                colors.accent_primary
            } else if selected {
                colors.accent_selection_border
            } else {
                colors.border_subtle
            }),
            stroke_width: if is_live_active || selected { 1.5 } else { 1.0 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                row.origin.x + 2.0,
                row.origin.y + 4.0,
                3.0,
                row.size.y - 8.0,
            ),
            radii: [2.0; 4],
            fill: ExpressionMapMatrixColors::draw2d(group_color),
            stroke: ExpressionMapMatrixColors::draw2d(group_color),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let text_y = row.origin.y + (row.size.y - 14.0) * 0.5;
        cmds.push(Draw2dCommand::text(
            Rect::new(col_x[0] + 8.0, text_y, col_w[0] - 10.0, 15.0),
            slot.name.clone(),
            11.0,
            ExpressionMapMatrixColors::draw2d(colors.text_primary),
        ));

        let sym_rect = Rect::new(
            col_x[1] + 2.0,
            row.origin.y + (row.size.y - 18.0) * 0.5,
            (col_w[1] - 8.0).max(34.0),
            18.0,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: sym_rect,
            radii: [4.0; 4],
            fill: ExpressionMapMatrixColors::draw2d(colors.lcd_bg),
            stroke: ExpressionMapMatrixColors::draw2d(colors.lcd_border),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                sym_rect.origin.x + 4.0,
                sym_rect.origin.y + 2.0,
                sym_rect.size.x - 8.0,
                14.0,
            ),
            slot.score_symbol.clone(),
            9.5,
            ExpressionMapMatrixColors::draw2d(colors.lcd_digits),
        ));

        let mode_fill = match slot.mode {
            ArticulationModeKind::Direction => colors.direction_badge,
            ArticulationModeKind::Attribute => colors.attribute_badge,
        };
        let mode_rect = Rect::new(
            col_x[2] + 2.0,
            row.origin.y + (row.size.y - 18.0) * 0.5,
            (col_w[2] - 8.0).max(34.0),
            18.0,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: mode_rect,
            radii: [4.0; 4],
            fill: ExpressionMapMatrixColors::draw2d(mode_fill),
            stroke: ExpressionMapMatrixColors::draw2d(mode_fill),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                mode_rect.origin.x + 5.0,
                mode_rect.origin.y + 2.0,
                mode_rect.size.x - 8.0,
                14.0,
            ),
            slot.mode.label_zh().to_owned(),
            9.5,
            ExpressionMapMatrixColors::draw2d(colors.text_on_accent),
        ));

        let grp_rect = Rect::new(
            col_x[3] + 2.0,
            row.origin.y + (row.size.y - 18.0) * 0.5,
            (col_w[3] - 8.0).max(34.0),
            18.0,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: grp_rect,
            radii: [4.0; 4],
            fill: ExpressionMapMatrixColors::draw2d(colors.card_bg),
            stroke: ExpressionMapMatrixColors::draw2d(group_color),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                grp_rect.origin.x + 5.0,
                grp_rect.origin.y + 2.0,
                grp_rect.size.x - 8.0,
                14.0,
            ),
            format!("组 {}", slot.group_id),
            9.5,
            ExpressionMapMatrixColors::draw2d(colors.text_primary),
        ));

        let capsule_gap = 4.0;
        let max_caps = slot.triggers.len().min(2);
        let cap_w = ((col_w[4] - 8.0 - capsule_gap) * 0.5).max(52.0);
        for (c_idx, action) in slot.triggers.iter().take(max_caps).enumerate() {
            let cx = col_x[4] + 2.0 + (c_idx as f32) * (cap_w + capsule_gap);
            let cap_rect = Rect::new(cx, row.origin.y + (row.size.y - 18.0) * 0.5, cap_w, 18.0);
            cmds.push(Draw2dCommand::RoundedRect {
                rect: cap_rect,
                radii: [4.0; 4],
                fill: ExpressionMapMatrixColors::draw2d(colors.overlay_bg),
                stroke: ExpressionMapMatrixColors::draw2d(colors.border_strong),
                stroke_width: 1.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    cap_rect.origin.x + 4.0,
                    cap_rect.origin.y + 2.0,
                    cap_rect.size.x - 6.0,
                    14.0,
                ),
                action.short_capsule_label(),
                9.5,
                ExpressionMapMatrixColors::draw2d(colors.text_primary),
            ));
        }

        cmds.push(Draw2dCommand::text(
            Rect::new(col_x[5] + 4.0, text_y, col_w[5] - 6.0, 14.0),
            format_lookahead_readout(slot.lookahead_value, slot.lookahead_unit.code()),
            10.0,
            ExpressionMapMatrixColors::draw2d(if slot.lookahead_value >= 80.0 {
                colors.status_warn
            } else {
                colors.text_primary
            }),
        ));

        let dyn_w = ((col_w[6] - 10.0) * 0.5).max(28.0);
        let dyn_flags = [
            ("CC1", slot.velocity_to_cc1),
            ("CC11", slot.velocity_to_cc11),
        ];
        for (d_idx, (tag, enabled)) in dyn_flags.iter().enumerate() {
            let dx = col_x[6] + 2.0 + (d_idx as f32) * (dyn_w + 4.0);
            let d_rect = Rect::new(dx, row.origin.y + (row.size.y - 18.0) * 0.5, dyn_w, 18.0);
            cmds.push(Draw2dCommand::RoundedRect {
                rect: d_rect,
                radii: [4.0; 4],
                fill: ExpressionMapMatrixColors::draw2d(if *enabled {
                    colors.status_pass_soft
                } else {
                    colors.card_bg
                }),
                stroke: ExpressionMapMatrixColors::draw2d(if *enabled {
                    colors.status_pass
                } else {
                    colors.border_subtle
                }),
                stroke_width: 1.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    d_rect.origin.x + 3.0,
                    d_rect.origin.y + 2.5,
                    d_rect.size.x - 4.0,
                    13.0,
                ),
                (*tag).to_owned(),
                9.0,
                ExpressionMapMatrixColors::draw2d(if *enabled {
                    colors.text_primary
                } else {
                    colors.text_disabled
                }),
            ));
        }
    }
}

fn draw_mutex_and_inspector(
    state: &ExpressionMapMatrixState,
    layout: &MatrixWorkspaceLayout,
    colors: &ExpressionMapMatrixColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let r = layout.right_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: r,
        radii: [8.0; 4],
        fill: ExpressionMapMatrixColors::draw2d(colors.card_bg),
        stroke: ExpressionMapMatrixColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(r.origin.x + 10.0, r.origin.y + 8.0, r.size.x - 20.0, 18.0),
        format!("{COPY_SECTION_MUTEX_INSPECTOR}（8 互斥组）"),
        12.5,
        ExpressionMapMatrixColors::draw2d(colors.text_primary),
    ));

    if let Some(preset) = state.current_preset() {
        for (idx, group) in preset.groups.iter().enumerate() {
            let cell = layout.mutex_group_cell_rect(idx);
            let selected = group.group_id == state.selected_group_id;
            let accent = colors.group_accent(group.group_id);
            cmds.push(Draw2dCommand::RoundedRect {
                rect: cell,
                radii: [5.0; 4],
                fill: ExpressionMapMatrixColors::draw2d(if selected {
                    colors.accent_selection_fill
                } else {
                    colors.panel_bg
                }),
                stroke: ExpressionMapMatrixColors::draw2d(if selected {
                    accent
                } else {
                    colors.border_subtle
                }),
                stroke_width: if selected { 1.5 } else { 1.0 },
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(
                    cell.origin.x + 4.0,
                    cell.origin.y + 6.0,
                    3.0,
                    cell.size.y - 12.0,
                ),
                radii: [1.5; 4],
                fill: ExpressionMapMatrixColors::draw2d(accent),
                stroke: ExpressionMapMatrixColors::draw2d(accent),
                stroke_width: 0.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    cell.origin.x + 11.0,
                    cell.origin.y + 3.0,
                    cell.size.x - 14.0,
                    14.0,
                ),
                format!("G{} {}", group.group_id, group.name),
                9.5,
                ExpressionMapMatrixColors::draw2d(colors.text_primary),
            ));
            let active_label = group
                .active_slot_id
                .or(group.default_slot_id)
                .and_then(|sid| preset.slots.iter().find(|s| s.id == sid))
                .map_or("空闲", |s| s.short_label.as_str());
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    cell.origin.x + 11.0,
                    cell.origin.y + 17.0,
                    cell.size.x - 14.0,
                    13.0,
                ),
                format!("状态：{active_label}"),
                9.0,
                ExpressionMapMatrixColors::draw2d(colors.text_secondary),
            ));
        }
    }

    let card = layout.inspector_card_rect();
    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [6.0; 4],
        fill: ExpressionMapMatrixColors::draw2d(colors.panel_bg),
        stroke: ExpressionMapMatrixColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            card.origin.x + 8.0,
            card.origin.y + 8.0,
            card.size.x - 96.0,
            16.0,
        ),
        COPY_INSPECTOR_SELECTED_SLOT.to_owned(),
        11.0,
        ExpressionMapMatrixColors::draw2d(colors.text_primary),
    ));

    let def_btn = layout.inspector_set_default_btn_rect();
    cmds.push(Draw2dCommand::RoundedRect {
        rect: def_btn,
        radii: [4.0; 4],
        fill: ExpressionMapMatrixColors::draw2d(colors.card_bg),
        stroke: ExpressionMapMatrixColors::draw2d(colors.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            def_btn.origin.x + 6.0,
            def_btn.origin.y + 2.5,
            def_btn.size.x - 10.0,
            13.0,
        ),
        COPY_INSPECTOR_SET_DEFAULT.to_owned(),
        9.0,
        ExpressionMapMatrixColors::draw2d(colors.text_primary),
    ));

    if let Some(slot) = state.current_slot() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                card.origin.x + 8.0,
                card.origin.y + 26.0,
                card.size.x - 16.0,
                14.0,
            ),
            format!(
                "{} · 互斥组 {} · {}",
                slot.name,
                slot.group_id,
                slot.mode.label_zh()
            ),
            10.0,
            ExpressionMapMatrixColors::draw2d(colors.accent_primary),
        ));

        cmds.push(Draw2dCommand::text(
            Rect::new(
                card.origin.x + 8.0,
                card.origin.y + 42.0,
                card.size.x - 72.0,
                14.0,
            ),
            format!(
                "{COPY_INSPECTOR_LOOKAHEAD}：{}",
                format_lookahead_readout(slot.lookahead_value, slot.lookahead_unit.code())
            ),
            9.5,
            ExpressionMapMatrixColors::draw2d(colors.text_secondary),
        ));

        let unit_btn = layout.inspector_unit_btn_rect();
        cmds.push(Draw2dCommand::RoundedRect {
            rect: unit_btn,
            radii: [4.0; 4],
            fill: ExpressionMapMatrixColors::draw2d(colors.card_bg),
            stroke: ExpressionMapMatrixColors::draw2d(colors.control_border),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                unit_btn.origin.x + 8.0,
                unit_btn.origin.y + 2.0,
                unit_btn.size.x - 12.0,
                13.0,
            ),
            slot.lookahead_unit.label_zh().to_owned(),
            9.0,
            ExpressionMapMatrixColors::draw2d(colors.text_primary),
        ));

        let minus_r = layout.inspector_lookahead_minus_rect();
        let plus_r = layout.inspector_lookahead_plus_rect();
        let bar_x = minus_r.origin.x + minus_r.size.x + 6.0;
        let bar_w = (plus_r.origin.x - bar_x - 6.0).max(40.0);
        let ratio = (slot.lookahead_value as f32 / 250.0).clamp(0.0, 1.0);
        draw_stepper_bar(
            minus_r,
            plus_r,
            bar_x,
            bar_w,
            ratio,
            colors.accent_primary,
            colors,
            cmds,
        );

        cmds.push(Draw2dCommand::text(
            Rect::new(
                card.origin.x + 8.0,
                card.origin.y + 84.0,
                card.size.x - 16.0,
                14.0,
            ),
            format!(
                "{COPY_INSPECTOR_KS_LEAD}：{:.1} 毫秒",
                slot.keyswitch_lead_ms
            ),
            9.5,
            ExpressionMapMatrixColors::draw2d(colors.text_secondary),
        ));

        cmds.push(Draw2dCommand::text(
            Rect::new(
                card.origin.x + 8.0,
                card.origin.y + 106.0,
                card.size.x - 80.0,
                14.0,
            ),
            COPY_INSPECTOR_LEGATO.to_owned(),
            9.5,
            ExpressionMapMatrixColors::draw2d(colors.text_primary),
        ));
        let leg_btn = layout.inspector_legato_btn_rect();
        cmds.push(Draw2dCommand::RoundedRect {
            rect: leg_btn,
            radii: [4.0; 4],
            fill: ExpressionMapMatrixColors::draw2d(if slot.legato_eligible {
                colors.status_pass_soft
            } else {
                colors.card_bg
            }),
            stroke: ExpressionMapMatrixColors::draw2d(if slot.legato_eligible {
                colors.status_pass
            } else {
                colors.control_border
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                leg_btn.origin.x + 8.0,
                leg_btn.origin.y + 2.5,
                leg_btn.size.x - 12.0,
                13.0,
            ),
            if slot.legato_eligible {
                COPY_STATE_ENABLED.to_owned()
            } else {
                COPY_STATE_DISABLED.to_owned()
            },
            9.0,
            ExpressionMapMatrixColors::draw2d(colors.text_primary),
        ));

        cmds.push(Draw2dCommand::text(
            Rect::new(
                card.origin.x + 8.0,
                card.origin.y + 128.0,
                card.size.x - 16.0,
                14.0,
            ),
            format!(
                "{COPY_INSPECTOR_SMOOTH}：{}",
                format_smooth_ms(state.telemetry.cc_smooth_ms)
            ),
            9.5,
            ExpressionMapMatrixColors::draw2d(colors.text_secondary),
        ));
        let sm_minus = layout.inspector_smooth_minus_rect();
        let sm_plus = layout.inspector_smooth_plus_rect();
        let sm_bar_x = sm_minus.origin.x + sm_minus.size.x + 6.0;
        let sm_bar_w = (sm_plus.origin.x - sm_bar_x - 6.0).max(40.0);
        let sm_ratio = ((state.telemetry.cc_smooth_ms - 2.0) / 48.0).clamp(0.0, 1.0);
        draw_stepper_bar(
            sm_minus,
            sm_plus,
            sm_bar_x,
            sm_bar_w,
            sm_ratio,
            colors.meter_cc11,
            colors,
            cmds,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_stepper_bar(
    minus_r: Rect,
    plus_r: Rect,
    bar_x: f32,
    bar_w: f32,
    ratio: f32,
    fill_color: crate::views::studio_theme::palette::Rgba8,
    colors: &ExpressionMapMatrixColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    for (rect, glyph) in [(minus_r, "-"), (plus_r, "+")] {
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [4.0; 4],
            fill: ExpressionMapMatrixColors::draw2d(colors.card_bg),
            stroke: ExpressionMapMatrixColors::draw2d(colors.control_border),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 7.0,
                rect.origin.y + 1.5,
                rect.size.x - 10.0,
                14.0,
            ),
            glyph.to_owned(),
            11.0,
            ExpressionMapMatrixColors::draw2d(colors.text_primary),
        ));
    }
    let track_rect = Rect::new(bar_x, minus_r.origin.y + 4.0, bar_w, 10.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: track_rect,
        radii: [4.0; 4],
        fill: ExpressionMapMatrixColors::draw2d(colors.meter_track),
        stroke: ExpressionMapMatrixColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let fill_w = (bar_w * ratio).max(4.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(bar_x, minus_r.origin.y + 4.0, fill_w, 10.0),
        radii: [4.0; 4],
        fill: ExpressionMapMatrixColors::draw2d(fill_color),
        stroke: ExpressionMapMatrixColors::draw2d(fill_color),
        stroke_width: 0.0,
        opacity: 1.0,
    });
}

fn draw_remote_pads_and_meters(
    state: &ExpressionMapMatrixState,
    layout: &MatrixWorkspaceLayout,
    colors: &ExpressionMapMatrixColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let r = layout.bottom_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: r,
        radii: [8.0; 4],
        fill: ExpressionMapMatrixColors::draw2d(colors.card_bg),
        stroke: ExpressionMapMatrixColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(r.origin.x + 10.0, r.origin.y + 7.0, 260.0, 18.0),
        format!(
            "{COPY_SECTION_REMOTE_PADS} · 试奏计数 {}",
            state.telemetry.audition_count
        ),
        12.0,
        ExpressionMapMatrixColors::draw2d(colors.text_primary),
    ));

    if let Some(preset) = state.current_preset() {
        for (idx, slot) in preset
            .slots
            .iter()
            .take(MAX_VISIBLE_REMOTE_PADS)
            .enumerate()
        {
            let pad = layout.remote_pad_rect(idx);
            let active = slot.id == state.telemetry.active_slot_id;
            let group_accent = colors.group_accent(slot.group_id);
            cmds.push(Draw2dCommand::RoundedRect {
                rect: pad,
                radii: [6.0; 4],
                fill: ExpressionMapMatrixColors::draw2d(if active {
                    colors.accent_primary
                } else {
                    colors.panel_bg
                }),
                stroke: ExpressionMapMatrixColors::draw2d(if active {
                    colors.focus_ring
                } else {
                    group_accent
                }),
                stroke_width: if active { 2.0 } else { 1.0 },
                opacity: 1.0,
            });
            let ks_name = format_midi_note_name(slot.primary_keyswitch_pitch().unwrap_or(24));
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    pad.origin.x + 8.0,
                    pad.origin.y + 4.0,
                    pad.size.x - 52.0,
                    15.0,
                ),
                slot.short_label.clone(),
                11.0,
                ExpressionMapMatrixColors::draw2d(if active {
                    colors.text_on_accent
                } else {
                    colors.text_primary
                }),
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    pad.origin.x + pad.size.x - 42.0,
                    pad.origin.y + 4.0,
                    36.0,
                    14.0,
                ),
                ks_name,
                9.5,
                ExpressionMapMatrixColors::draw2d(if active {
                    colors.text_on_accent
                } else {
                    colors.accent_primary
                }),
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    pad.origin.x + 8.0,
                    pad.origin.y + 21.0,
                    pad.size.x - 16.0,
                    13.0,
                ),
                format!("{} · 组{}", slot.score_symbol, slot.group_id),
                9.0,
                ExpressionMapMatrixColors::draw2d(if active {
                    colors.text_on_accent
                } else {
                    colors.text_secondary
                }),
            ));
        }
    }

    let right_x = r.origin.x + r.size.x * 0.62 + 8.0;
    let right_w = (r.origin.x + r.size.x - right_x - 10.0).max(200.0);
    let lcd_rect = Rect::new(right_x, r.origin.y + 8.0, right_w, 38.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: lcd_rect,
        radii: [6.0; 4],
        fill: ExpressionMapMatrixColors::draw2d(colors.lcd_bg),
        stroke: ExpressionMapMatrixColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            lcd_rect.origin.x + 8.0,
            lcd_rect.origin.y + 4.0,
            lcd_rect.size.x - 16.0,
            14.0,
        ),
        format!(
            "{COPY_REMOTE_ACTIVE_LABEL}：{}",
            state.telemetry.active_slot_name
        ),
        10.5,
        ExpressionMapMatrixColors::draw2d(colors.lcd_digits),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            lcd_rect.origin.x + 8.0,
            lcd_rect.origin.y + 20.0,
            lcd_rect.size.x - 16.0,
            14.0,
        ),
        format!(
            "{COPY_REMOTE_OUTPUT_LABEL}：{} 键切换 · 通道 {} · 连奏阈值 {} 刻度",
            format_midi_note_name(state.telemetry.last_keyswitch_pitch),
            u16::from(state.telemetry.active_channel) + 1,
            state.telemetry.legato_overlap_ticks
        ),
        9.5,
        ExpressionMapMatrixColors::draw2d(colors.lcd_label),
    ));

    let meters = [
        (COPY_METER_CC1, state.telemetry.cc1_value, colors.meter_cc1),
        (
            COPY_METER_CC11,
            state.telemetry.cc11_value,
            colors.meter_cc11,
        ),
        (
            COPY_METER_CC21,
            state.telemetry.cc21_value,
            colors.meter_cc21,
        ),
    ];
    for (idx, (label, value, fill_color)) in meters.iter().enumerate() {
        let track = layout.remote_meter_track_rect(idx);
        cmds.push(Draw2dCommand::text(
            Rect::new(right_x, track.origin.y - 1.0, 72.0, 14.0),
            (*label).to_owned(),
            9.5,
            ExpressionMapMatrixColors::draw2d(colors.text_secondary),
        ));
        cmds.push(Draw2dCommand::RoundedRect {
            rect: track,
            radii: [4.0; 4],
            fill: ExpressionMapMatrixColors::draw2d(colors.meter_track),
            stroke: ExpressionMapMatrixColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        let ratio = (f32::from((*value).min(127)) / 127.0).clamp(0.0, 1.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                track.origin.x,
                track.origin.y,
                (track.size.x * ratio).max(4.0),
                track.size.y,
            ),
            radii: [4.0; 4],
            fill: ExpressionMapMatrixColors::draw2d(*fill_color),
            stroke: ExpressionMapMatrixColors::draw2d(*fill_color),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                track.origin.x + track.size.x + 6.0,
                track.origin.y - 1.0,
                62.0,
                14.0,
            ),
            format_cc_percent(*value),
            9.5,
            ExpressionMapMatrixColors::draw2d(colors.text_primary),
        ));
    }
}

#[must_use]
pub fn build_expression_map_matrix_draw_commands(
    state: &ExpressionMapMatrixState,
    width_px: f32,
    height_px: f32,
) -> (Vec<Draw2dCommand>, ExpressionMapRenderStats) {
    let layout = MatrixWorkspaceLayout::from_viewport(width_px, height_px);
    let colors = ExpressionMapMatrixColors::for_theme(state.theme_id);
    let mut cmds = Vec::with_capacity(480);

    let c0 = cmds.len();
    draw_preset_browser(state, &layout, &colors, &mut cmds);
    let preset_browser_primitives = cmds.len() - c0;

    let c1 = cmds.len();
    draw_matrix_table(state, &layout, &colors, &mut cmds);
    let matrix_table_primitives = cmds.len() - c1;

    let c2 = cmds.len();
    draw_mutex_and_inspector(state, &layout, &colors, &mut cmds);
    let mutex_inspector_primitives = cmds.len() - c2;

    let c3 = cmds.len();
    draw_remote_pads_and_meters(state, &layout, &colors, &mut cmds);
    let remote_pads_primitives = cmds.len() - c3;

    if cmds.len() > EXPMAP_MATRIX_MAX_PRIMITIVES {
        cmds.truncate(EXPMAP_MATRIX_MAX_PRIMITIVES);
    }

    let stats = ExpressionMapRenderStats {
        total_primitives: cmds.len(),
        preset_browser_primitives,
        matrix_table_primitives,
        mutex_inspector_primitives,
        remote_pads_primitives,
    };
    (cmds, stats)
}

#[must_use]
pub fn count_expression_map_matrix_primitives(
    state: &ExpressionMapMatrixState,
    width_px: f32,
    height_px: f32,
) -> ExpressionMapRenderStats {
    build_expression_map_matrix_draw_commands(state, width_px, height_px).1
}

pub fn build_expression_map_matrix_view(
    state: &ExpressionMapMatrixState,
    width_px: f32,
    height_px: f32,
    view: &mut ViewBuilder<'_>,
) -> ExpressionMapRenderStats {
    let layout = MatrixWorkspaceLayout::from_viewport(width_px, height_px);
    let colors = ExpressionMapMatrixColors::for_theme(state.theme_id);
    let (cmds, stats) = build_expression_map_matrix_draw_commands(state, width_px, height_px);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(width_px.max(800.0)))
        .height(Dim::px(height_px.max(600.0)))
        .fill_rgba(colors.panel_bg.to_rgba_array())
        .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
        .gap(6.0);

    view.container(KEY_EXPMAP_MATRIX_ROOT, root_desc, |root| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill_rgba(colors.card_bg.to_rgba_array())
            .padding(Edges::ltrb(10.0, 6.0, 10.0, 6.0))
            .gap(10.0);

        root.container(KEY_EXPMAP_MATRIX_HEADER, header_desc, |header| {
            header.text(
                panel_key("daw_expmap_title"),
                COPY_PANEL_TITLE,
                TextStyle::sized(14.5),
            );
            header.text(
                panel_key("daw_expmap_subtitle"),
                COPY_PANEL_SUBTITLE,
                TextStyle::sized(10.5),
            );
            header.badge(
                panel_key("daw_expmap_verify_badge"),
                BadgeDesc::label(COPY_BADGE_VERIFIED),
            );
            header.badge(
                panel_key("daw_expmap_status_badge"),
                BadgeDesc::label(state.status_notice.clone()),
            );
        });

        root.canvas_draw_list(
            KEY_EXPMAP_MATRIX_CANVAS,
            Some(Vec2::new(layout.canvas_w, layout.canvas_h)),
            cmds,
        );
        root.declare_semantic(KEY_EXPMAP_MATRIX_CANVAS, Role::Group, COPY_ACC_MAIN_CANVAS);

        let footer_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill_rgba(colors.card_bg.to_rgba_array())
            .padding(Edges::ltrb(10.0, 5.0, 10.0, 5.0))
            .gap(10.0);

        root.container(KEY_EXPMAP_MATRIX_FOOTER, footer_desc, |footer| {
            footer.text(
                panel_key("daw_expmap_footer_hint"),
                COPY_FOOTER_HINT,
                TextStyle::sized(10.0),
            );
            footer.badge(
                panel_key("daw_expmap_theme_badge"),
                BadgeDesc::label(state.theme_id.display_name()),
            );
        });

        root.declare_semantic(KEY_EXPMAP_MATRIX_ROOT, Role::Group, COPY_ACC_PANEL_ROOT);
    });

    stats
}

#[must_use]
pub fn hit_test_expression_map_matrix(
    state: &ExpressionMapMatrixState,
    width_px: f32,
    height_px: f32,
    canvas_x: f32,
    canvas_y: f32,
) -> Option<ExpressionMapMatrixAction> {
    let layout = MatrixWorkspaceLayout::from_viewport(width_px, height_px);

    let filters = [
        None,
        Some(OrchestralSectionKind::Strings),
        Some(OrchestralSectionKind::Woodwinds),
        Some(OrchestralSectionKind::Brass),
        Some(OrchestralSectionKind::Percussion),
        Some(OrchestralSectionKind::ChoirAndHarp),
    ];
    for (idx, filter) in filters.iter().enumerate() {
        if contains_point(layout.filter_chip_rect(idx), canvas_x, canvas_y) {
            return Some(ExpressionMapMatrixAction::SelectSectionFilter(*filter));
        }
    }

    let filtered = state.filtered_preset_indices();
    for (vis_idx, &preset_idx) in filtered.iter().take(MAX_VISIBLE_PRESETS).enumerate() {
        if contains_point(layout.preset_card_rect(vis_idx), canvas_x, canvas_y) {
            return Some(ExpressionMapMatrixAction::SelectPreset(preset_idx));
        }
    }

    let left_actions = [
        ExpressionMapMatrixAction::CreateCustomPreset,
        ExpressionMapMatrixAction::DuplicateCurrentPreset,
        ExpressionMapMatrixAction::TriggerImportMap,
        ExpressionMapMatrixAction::TriggerExportMap,
    ];
    for (idx, action) in left_actions.into_iter().enumerate() {
        if contains_point(layout.preset_action_button_rect(idx), canvas_x, canvas_y) {
            return Some(action);
        }
    }

    let toolbar_actions = [
        ExpressionMapMatrixAction::AddArticulationSlot,
        ExpressionMapMatrixAction::MoveSelectedSlotUp,
        ExpressionMapMatrixAction::MoveSelectedSlotDown,
        ExpressionMapMatrixAction::RemoveSelectedSlot,
    ];
    for (idx, action) in toolbar_actions.into_iter().enumerate() {
        if contains_point(layout.matrix_toolbar_button_rect(idx), canvas_x, canvas_y) {
            return Some(action);
        }
    }

    if let Some(preset) = state.current_preset() {
        let (col_x, col_w) = layout.matrix_col_spans();
        for row_idx in 0..preset.slots.len().min(MAX_VISIBLE_MATRIX_ROWS) {
            let row = layout.matrix_row_rect(row_idx);
            if contains_point(row, canvas_x, canvas_y) {
                if row_idx == state.selected_slot_index {
                    if canvas_x >= col_x[2] && canvas_x <= col_x[2] + col_w[2] {
                        return Some(ExpressionMapMatrixAction::ToggleSelectedSlotMode);
                    }
                    if canvas_x >= col_x[3] && canvas_x <= col_x[3] + col_w[3] {
                        return Some(ExpressionMapMatrixAction::CycleSelectedSlotGroup);
                    }
                    if canvas_x >= col_x[6] && canvas_x <= col_x[6] + col_w[6] * 0.5 {
                        return Some(ExpressionMapMatrixAction::ToggleSelectedSlotVelToCc1);
                    }
                    if canvas_x > col_x[6] + col_w[6] * 0.5 && canvas_x <= col_x[6] + col_w[6] {
                        return Some(ExpressionMapMatrixAction::ToggleSelectedSlotVelToCc11);
                    }
                }
                return Some(ExpressionMapMatrixAction::SelectSlot(row_idx));
            }
        }
    }

    for group_idx in 0..MAX_MUTEX_GROUPS {
        if contains_point(layout.mutex_group_cell_rect(group_idx), canvas_x, canvas_y) {
            return Some(ExpressionMapMatrixAction::SelectMutexGroup(
                (group_idx + 1) as u8,
            ));
        }
    }

    if contains_point(layout.inspector_set_default_btn_rect(), canvas_x, canvas_y) {
        return Some(ExpressionMapMatrixAction::SetGroupDefaultToSelectedSlot(
            state.selected_group_id,
        ));
    }
    if contains_point(layout.inspector_unit_btn_rect(), canvas_x, canvas_y) {
        return Some(ExpressionMapMatrixAction::CycleSelectedSlotLookaheadUnit);
    }
    if contains_point(layout.inspector_lookahead_minus_rect(), canvas_x, canvas_y) {
        return Some(ExpressionMapMatrixAction::AdjustSelectedSlotLookahead(-5));
    }
    if contains_point(layout.inspector_lookahead_plus_rect(), canvas_x, canvas_y) {
        return Some(ExpressionMapMatrixAction::AdjustSelectedSlotLookahead(5));
    }
    if contains_point(layout.inspector_legato_btn_rect(), canvas_x, canvas_y) {
        return Some(ExpressionMapMatrixAction::ToggleSelectedSlotLegato);
    }
    if contains_point(layout.inspector_smooth_minus_rect(), canvas_x, canvas_y) {
        return Some(ExpressionMapMatrixAction::AdjustCcSmoothMs(-2));
    }
    if contains_point(layout.inspector_smooth_plus_rect(), canvas_x, canvas_y) {
        return Some(ExpressionMapMatrixAction::AdjustCcSmoothMs(2));
    }

    if let Some(preset) = state.current_preset() {
        for pad_idx in 0..preset.slots.len().min(MAX_VISIBLE_REMOTE_PADS) {
            if contains_point(layout.remote_pad_rect(pad_idx), canvas_x, canvas_y) {
                return Some(ExpressionMapMatrixAction::AuditionPad(pad_idx));
            }
        }
    }

    let cc_controllers = [1u8, 11u8, 21u8];
    for (idx, controller) in cc_controllers.into_iter().enumerate() {
        let track = layout.remote_meter_track_rect(idx);
        if contains_point(track, canvas_x, canvas_y) {
            let ratio = ((canvas_x - track.origin.x) / track.size.x.max(1.0)).clamp(0.0, 1.0);
            let value = (ratio * 127.0).round() as u8;
            return Some(ExpressionMapMatrixAction::SetLiveCc { controller, value });
        }
    }

    None
}
