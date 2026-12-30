pub mod copy;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::mod_matrix_editor_ui::copy::{
    COPY_BTN_CLEAR_ALL, COPY_BTN_DELETE, COPY_BTN_INVERT, COPY_BTN_INVERTED, COPY_BTN_NEXT_PAGE,
    COPY_BTN_PREV_PAGE, COPY_BTN_RESET_DEFAULT, COPY_COL_ACTIONS, COPY_COL_CURVE, COPY_COL_DEPTH,
    COPY_COL_ENABLE, COPY_COL_POLARITY, COPY_COL_SLOT, COPY_COL_SOURCE, COPY_COL_TARGET,
    COPY_CURVE_EXPONENTIAL, COPY_CURVE_LINEAR, COPY_CURVE_LOGARITHMIC, COPY_CURVE_S_CURVE,
    COPY_CURVE_STEPPED, COPY_EMPTY_HINT, COPY_EMPTY_TITLE, COPY_FILTER_ACTIVE, COPY_FILTER_ALL,
    COPY_FILTER_MUTED, COPY_FOOTER_RANGE_MINUS, COPY_FOOTER_RANGE_PLUS, COPY_FOOTER_RANGE_ZERO,
    COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, COPY_POLARITY_BIPOLAR, COPY_POLARITY_UNIPOLAR,
    COPY_SRC_AFTERTOUCH, COPY_SRC_ENVELOPE, COPY_SRC_LFO, COPY_SRC_MACRO_KNOB, COPY_SRC_MOD_WHEEL,
    COPY_SRC_SIDECHAIN, COPY_SRC_VELOCITY, COPY_STATE_ENABLED, COPY_STATE_MUTED, COPY_THEME_DARK,
    COPY_THEME_HIGH_CONTRAST, COPY_THEME_LIGHT, COPY_THEME_WARM, format_budget_readout,
    format_page_indicator, format_signed_depth_percent, format_slot_number, format_source_label,
    format_summary_counts,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub const MAX_MOD_MATRIX_SLOTS: usize = 64;
pub const MOD_MATRIX_PAGE_SIZE: usize = 8;
pub const MOD_MATRIX_EDITOR_MAX_PRIMITIVES: usize = 1150;
pub const MIN_VIEWPORT_WIDTH: f32 = 320.0;
pub const MIN_VIEWPORT_HEIGHT: f32 = 240.0;
const SUBNORMAL_THRESHOLD: f32 = 1.0e-20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModSourceKind {
    Lfo,
    Envelope,
    MacroKnob,
    Velocity,
    Aftertouch,
    ModWheel,
    SidechainFollower,
}

impl ModSourceKind {
    pub const ALL: [Self; 7] = [
        Self::Lfo,
        Self::Envelope,
        Self::MacroKnob,
        Self::Velocity,
        Self::Aftertouch,
        Self::ModWheel,
        Self::SidechainFollower,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Lfo => COPY_SRC_LFO,
            Self::Envelope => COPY_SRC_ENVELOPE,
            Self::MacroKnob => COPY_SRC_MACRO_KNOB,
            Self::Velocity => COPY_SRC_VELOCITY,
            Self::Aftertouch => COPY_SRC_AFTERTOUCH,
            Self::ModWheel => COPY_SRC_MOD_WHEEL,
            Self::SidechainFollower => COPY_SRC_SIDECHAIN,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModPolarity {
    Unipolar,
    Bipolar,
}

impl ModPolarity {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Unipolar => COPY_POLARITY_UNIPOLAR,
            Self::Bipolar => COPY_POLARITY_BIPOLAR,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModCurveShape {
    Linear,
    Exponential,
    Logarithmic,
    SCurve,
    Stepped,
}

impl ModCurveShape {
    pub const ALL: [Self; 5] = [
        Self::Linear,
        Self::Exponential,
        Self::Logarithmic,
        Self::SCurve,
        Self::Stepped,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Linear => COPY_CURVE_LINEAR,
            Self::Exponential => COPY_CURVE_EXPONENTIAL,
            Self::Logarithmic => COPY_CURVE_LOGARITHMIC,
            Self::SCurve => COPY_CURVE_S_CURVE,
            Self::Stepped => COPY_CURVE_STEPPED,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ModSlotFilter {
    #[default]
    All,
    ActiveOnly,
    MutedOnly,
}

impl ModSlotFilter {
    pub const ALL: [Self; 3] = [Self::All, Self::ActiveOnly, Self::MutedOnly];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::All => COPY_FILTER_ALL,
            Self::ActiveOnly => COPY_FILTER_ACTIVE,
            Self::MutedOnly => COPY_FILTER_MUTED,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModMatrixSlotSnapshot {
    pub slot_id: u32,
    pub source_kind: ModSourceKind,
    pub source_index: u16,
    pub target_label: String,
    pub depth: f32,
    pub polarity: ModPolarity,
    pub curve: ModCurveShape,
    pub muted: bool,
    pub inverted: bool,
    pub live_value: f32,
}

impl ModMatrixSlotSnapshot {
    #[must_use]
    pub fn effective_depth(&self) -> f32 {
        let base = sanitize_depth(self.depth);
        if self.inverted { -base } else { base }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModMatrixViewSnapshot {
    pub slots: Vec<ModMatrixSlotSnapshot>,
    pub filter: ModSlotFilter,
    pub page_index: usize,
    pub selected_slot_id: Option<u32>,
}

impl Default for ModMatrixViewSnapshot {
    fn default() -> Self {
        Self {
            slots: Vec::new(),
            filter: ModSlotFilter::All,
            page_index: 0,
            selected_slot_id: None,
        }
    }
}

impl ModMatrixViewSnapshot {
    #[must_use]
    pub fn active_count(&self) -> usize {
        self.slots
            .iter()
            .take(MAX_MOD_MATRIX_SLOTS)
            .filter(|slot| !slot.muted)
            .count()
    }

    #[must_use]
    pub fn muted_count(&self) -> usize {
        self.slots
            .iter()
            .take(MAX_MOD_MATRIX_SLOTS)
            .filter(|slot| slot.muted)
            .count()
    }

    #[must_use]
    pub fn filtered_slots(&self) -> Vec<&ModMatrixSlotSnapshot> {
        self.slots
            .iter()
            .take(MAX_MOD_MATRIX_SLOTS)
            .filter(|slot| match self.filter {
                ModSlotFilter::All => true,
                ModSlotFilter::ActiveOnly => !slot.muted,
                ModSlotFilter::MutedOnly => slot.muted,
            })
            .collect()
    }

    #[must_use]
    pub fn total_pages(&self) -> usize {
        let count = self.filtered_slots().len();
        if count == 0 {
            1
        } else {
            count.div_ceil(MOD_MATRIX_PAGE_SIZE)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModMatrixHitTarget {
    FilterTab(ModSlotFilter),
    PrevPage,
    NextPage,
    ClearAll,
    ResetDefault,
    SlotRow(u32),
    ToggleMute(u32),
    SourcePicker(u32),
    TargetPicker(u32),
    DepthBar(u32),
    TogglePolarity(u32),
    CycleCurve(u32),
    ToggleInvert(u32),
    RemoveSlot(u32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModMatrixHitRegion {
    pub target: ModMatrixHitTarget,
    pub rect: Rect,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModMatrixRenderOutput {
    pub commands: Vec<Draw2dCommand>,
    pub hit_regions: Vec<ModMatrixHitRegion>,
    pub primitive_count: usize,
    pub visible_slot_count: usize,
    pub total_pages: usize,
    pub page_index: usize,
    pub active_count: usize,
    pub muted_count: usize,
    pub theme_id: DawThemeId,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct ColumnBounds {
    slot_x: f32,
    slot_w: f32,
    mute_x: f32,
    mute_w: f32,
    src_x: f32,
    src_w: f32,
    tgt_x: f32,
    tgt_w: f32,
    depth_x: f32,
    depth_w: f32,
    pol_x: f32,
    pol_w: f32,
    curve_x: f32,
    curve_w: f32,
    act_x: f32,
    act_w: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct EditorLayout {
    root: Rect,
    header: Rect,
    toolbar: Rect,
    table_header: Rect,
    body: Rect,
    footer: Rect,
    cols: ColumnBounds,
}

#[must_use]
pub fn sanitize_depth(value: f32) -> f32 {
    if !value.is_finite() || value.abs() < SUBNORMAL_THRESHOLD {
        0.0
    } else {
        value.clamp(-1.0, 1.0)
    }
}

#[must_use]
pub fn sanitize_viewport(viewport: Vec2) -> Vec2 {
    let w = if viewport.x.is_finite() {
        viewport.x.max(MIN_VIEWPORT_WIDTH)
    } else {
        MIN_VIEWPORT_WIDTH
    };
    let h = if viewport.y.is_finite() {
        viewport.y.max(MIN_VIEWPORT_HEIGHT)
    } else {
        MIN_VIEWPORT_HEIGHT
    };
    Vec2::new(w, h)
}

#[must_use]
pub fn rect_contains(rect: Rect, point: Vec2) -> bool {
    point.x >= rect.origin.x
        && point.x <= rect.origin.x + rect.size.x
        && point.y >= rect.origin.y
        && point.y <= rect.origin.y + rect.size.y
}

#[must_use]
pub fn hit_test(regions: &[ModMatrixHitRegion], point: Vec2) -> Option<ModMatrixHitTarget> {
    if !point.x.is_finite() || !point.y.is_finite() {
        return None;
    }
    for region in regions.iter().rev() {
        if rect_contains(region.rect, point) {
            return Some(region.target);
        }
    }
    None
}

#[must_use]
pub fn depth_from_bar_point(bar_rect: Rect, point_x: f32) -> Option<f32> {
    if !point_x.is_finite() || bar_rect.size.x <= 0.0 {
        return None;
    }
    let ratio = ((point_x - bar_rect.origin.x) / bar_rect.size.x).clamp(0.0, 1.0);
    Some(sanitize_depth(ratio * 2.0 - 1.0))
}

#[must_use]
pub const fn theme_label(theme_id: DawThemeId) -> &'static str {
    match theme_id {
        DawThemeId::Dark => COPY_THEME_DARK,
        DawThemeId::Light => COPY_THEME_LIGHT,
        DawThemeId::WarmAnalog => COPY_THEME_WARM,
        DawThemeId::HighContrast => COPY_THEME_HIGH_CONTRAST,
    }
}

fn transparent_stroke() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
}

fn compute_layout(viewport: Vec2) -> EditorLayout {
    let safe = sanitize_viewport(viewport);
    let pad = 12.0;
    let gap = 8.0;
    let inner_w = (safe.x - pad * 2.0).max(200.0);
    let header_h = 46.0;
    let toolbar_h = 34.0;
    let table_h = 26.0;
    let footer_h = 34.0;

    let header = Rect::new(pad, pad, inner_w, header_h);
    let toolbar = Rect::new(pad, header.origin.y + header_h + gap, inner_w, toolbar_h);
    let table_header = Rect::new(pad, toolbar.origin.y + toolbar_h + gap, inner_w, table_h);
    let body_y = table_header.origin.y + table_h + 2.0;
    let footer_y = (safe.y - pad - footer_h).max(body_y + 40.0);
    let body_h = (footer_y - gap - body_y).max(40.0);
    let body = Rect::new(pad, body_y, inner_w, body_h);
    let footer = Rect::new(pad, footer_y, inner_w, footer_h);

    let x0 = body.origin.x + 8.0;
    let usable = (body.size.x - 16.0).max(180.0);
    let slot_w = (usable * 0.065).max(34.0);
    let mute_w = (usable * 0.068).max(36.0);
    let src_w = (usable * 0.145).max(58.0);
    let tgt_w = (usable * 0.165).max(60.0);
    let pol_w = (usable * 0.068).max(34.0);
    let curve_w = (usable * 0.068).max(34.0);
    let act_w = (usable * 0.125).max(56.0);
    let col_gap = 6.0;
    let fixed = slot_w + mute_w + src_w + tgt_w + pol_w + curve_w + act_w + col_gap * 7.0;
    let depth_w = (usable - fixed).max(64.0);

    let slot_x = x0;
    let mute_x = slot_x + slot_w + col_gap;
    let src_x = mute_x + mute_w + col_gap;
    let tgt_x = src_x + src_w + col_gap;
    let depth_x = tgt_x + tgt_w + col_gap;
    let pol_x = depth_x + depth_w + col_gap;
    let curve_x = pol_x + pol_w + col_gap;
    let act_x = curve_x + curve_w + col_gap;

    EditorLayout {
        root: Rect::new(0.0, 0.0, safe.x, safe.y),
        header,
        toolbar,
        table_header,
        body,
        footer,
        cols: ColumnBounds {
            slot_x,
            slot_w,
            mute_x,
            mute_w,
            src_x,
            src_w,
            tgt_x,
            tgt_w,
            depth_x,
            depth_w,
            pol_x,
            pol_w,
            curve_x,
            curve_w,
            act_x,
            act_w,
        },
    }
}

fn push_pill(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    text_color: Draw2dColor,
    font_size: f32,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill,
        stroke,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let text_y = rect.origin.y + ((rect.size.y - font_size) * 0.38).max(2.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 6.0,
            text_y,
            (rect.size.x - 10.0).max(8.0),
            font_size + 5.0,
        ),
        label,
        font_size,
        text_color,
    ));
}

fn push_header(
    cmds: &mut Vec<Draw2dCommand>,
    layout: &EditorLayout,
    tokens: &StudioThemeTokens,
    active_count: usize,
    muted_count: usize,
    total_count: usize,
) {
    let rect = layout.header;
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 8.0, 220.0, 18.0),
        COPY_PANEL_TITLE,
        14.5,
        tokens.text.primary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 27.0, 260.0, 14.0),
        COPY_PANEL_SUBTITLE,
        10.5,
        tokens.text.secondary.to_draw2d(),
    ));

    let badge_text = format_summary_counts(active_count, muted_count, total_count);
    let badge_w = 166.0;
    let theme_w = 64.0;
    let theme_rect = Rect::new(
        rect.origin.x + rect.size.x - theme_w - 10.0,
        rect.origin.y + 11.0,
        theme_w,
        24.0,
    );
    let badge_rect = Rect::new(
        theme_rect.origin.x - badge_w - 8.0,
        rect.origin.y + 11.0,
        badge_w,
        24.0,
    );
    push_pill(
        cmds,
        badge_rect,
        &badge_text,
        tokens.surface.card.to_draw2d(),
        tokens.border.control_border.to_draw2d(),
        tokens.text.primary.to_draw2d(),
        10.5,
    );
    push_pill(
        cmds,
        theme_rect,
        theme_label(tokens.id),
        tokens.accent.soft.to_draw2d(),
        tokens.accent.primary.to_draw2d(),
        tokens.text.primary.to_draw2d(),
        10.5,
    );
}

fn push_toolbar(
    cmds: &mut Vec<Draw2dCommand>,
    hit_regions: &mut Vec<ModMatrixHitRegion>,
    layout: &EditorLayout,
    tokens: &StudioThemeTokens,
    active_filter: ModSlotFilter,
) {
    let rect = layout.toolbar;
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let mut fx = rect.origin.x + 8.0;
    let fw = 76.0;
    let fh = 22.0;
    let fy = rect.origin.y + 6.0;
    for filter in ModSlotFilter::ALL {
        let is_selected = filter == active_filter;
        let tab_rect = Rect::new(fx, fy, fw, fh);
        let fill = if is_selected {
            tokens.accent.selection_fill.to_draw2d()
        } else {
            tokens.surface.card.to_draw2d()
        };
        let stroke = if is_selected {
            tokens.accent.selection_border.to_draw2d()
        } else {
            tokens.border.control_border.to_draw2d()
        };
        let text_col = if is_selected {
            tokens.text.primary.to_draw2d()
        } else {
            tokens.text.secondary.to_draw2d()
        };
        push_pill(cmds, tab_rect, filter.label(), fill, stroke, text_col, 10.5);
        hit_regions.push(ModMatrixHitRegion {
            target: ModMatrixHitTarget::FilterTab(filter),
            rect: tab_rect,
        });
        fx += fw + 6.0;
    }

    let btn_w = 72.0;
    let reset_rect = Rect::new(rect.origin.x + rect.size.x - btn_w - 8.0, fy, btn_w, fh);
    let clear_rect = Rect::new(reset_rect.origin.x - btn_w - 6.0, fy, btn_w, fh);
    push_pill(
        cmds,
        clear_rect,
        COPY_BTN_CLEAR_ALL,
        tokens.status.error_soft.to_draw2d(),
        tokens.status.error.to_draw2d(),
        tokens.text.primary.to_draw2d(),
        10.5,
    );
    hit_regions.push(ModMatrixHitRegion {
        target: ModMatrixHitTarget::ClearAll,
        rect: clear_rect,
    });
    push_pill(
        cmds,
        reset_rect,
        COPY_BTN_RESET_DEFAULT,
        tokens.surface.card.to_draw2d(),
        tokens.border.control_border.to_draw2d(),
        tokens.text.primary.to_draw2d(),
        10.5,
    );
    hit_regions.push(ModMatrixHitRegion {
        target: ModMatrixHitTarget::ResetDefault,
        rect: reset_rect,
    });
}

fn push_table_header(
    cmds: &mut Vec<Draw2dCommand>,
    layout: &EditorLayout,
    tokens: &StudioThemeTokens,
) {
    let rect = layout.table_header;
    let c = &layout.cols;
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [4.0; 4],
        fill: tokens.timeline.ruler_bg.to_draw2d(),
        stroke: transparent_stroke(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    let y = rect.origin.y + 6.0;
    let col_color = tokens.timeline.ruler_text.to_draw2d();
    let headers = [
        (c.slot_x, c.slot_w, COPY_COL_SLOT),
        (c.mute_x, c.mute_w, COPY_COL_ENABLE),
        (c.src_x, c.src_w, COPY_COL_SOURCE),
        (c.tgt_x, c.tgt_w, COPY_COL_TARGET),
        (c.depth_x, c.depth_w, COPY_COL_DEPTH),
        (c.pol_x, c.pol_w, COPY_COL_POLARITY),
        (c.curve_x, c.curve_w, COPY_COL_CURVE),
        (c.act_x, c.act_w, COPY_COL_ACTIONS),
    ];
    for (x, w, label) in headers {
        cmds.push(Draw2dCommand::text(
            Rect::new(x + 2.0, y, w, 14.0),
            label,
            10.5,
            col_color,
        ));
    }
}

fn push_slot_row(
    cmds: &mut Vec<Draw2dCommand>,
    hit_regions: &mut Vec<ModMatrixHitRegion>,
    layout: &EditorLayout,
    tokens: &StudioThemeTokens,
    slot: &ModMatrixSlotSnapshot,
    row_rect: Rect,
    selected: bool,
) {
    let c = &layout.cols;
    let row_fill = if selected {
        tokens.accent.selection_fill.to_draw2d()
    } else if slot.muted {
        tokens.surface.canvas.to_draw2d()
    } else {
        tokens.surface.card.to_draw2d()
    };
    let row_stroke = if selected {
        tokens.accent.selection_border.to_draw2d()
    } else {
        tokens.border.subtle.to_draw2d()
    };
    let opacity = if slot.muted { 0.62 } else { 1.0 };

    cmds.push(Draw2dCommand::RoundedRect {
        rect: row_rect,
        radii: [5.0; 4],
        fill: row_fill,
        stroke: row_stroke,
        stroke_width: 1.0,
        opacity,
    });
    hit_regions.push(ModMatrixHitRegion {
        target: ModMatrixHitTarget::SlotRow(slot.slot_id),
        rect: row_rect,
    });

    let pill_h = (row_rect.size.y - 10.0).clamp(18.0, 26.0);
    let pill_y = row_rect.origin.y + (row_rect.size.y - pill_h) * 0.5;
    let text_primary = if slot.muted {
        tokens.text.disabled.to_draw2d()
    } else {
        tokens.text.primary.to_draw2d()
    };

    let slot_text = format_slot_number(slot.slot_id);
    cmds.push(Draw2dCommand::text(
        Rect::new(c.slot_x + 2.0, pill_y + 4.0, c.slot_w - 2.0, 16.0),
        &slot_text,
        10.5,
        text_primary,
    ));

    let mute_rect = Rect::new(c.mute_x, pill_y, c.mute_w, pill_h);
    let (mute_label, mute_fill, mute_stroke) = if slot.muted {
        (
            COPY_STATE_MUTED,
            tokens.status.warning_soft.to_draw2d(),
            tokens.status.warning.to_draw2d(),
        )
    } else {
        (
            COPY_STATE_ENABLED,
            tokens.status.success_soft.to_draw2d(),
            tokens.status.success.to_draw2d(),
        )
    };
    push_pill(
        cmds,
        mute_rect,
        mute_label,
        mute_fill,
        mute_stroke,
        tokens.text.primary.to_draw2d(),
        10.0,
    );
    hit_regions.push(ModMatrixHitRegion {
        target: ModMatrixHitTarget::ToggleMute(slot.slot_id),
        rect: mute_rect,
    });

    let src_rect = Rect::new(c.src_x, pill_y, c.src_w, pill_h);
    let src_text = format_source_label(slot.source_kind.label(), slot.source_index);
    push_pill(
        cmds,
        src_rect,
        &src_text,
        tokens.surface.overlay.to_draw2d(),
        tokens.border.control_border.to_draw2d(),
        text_primary,
        10.0,
    );
    hit_regions.push(ModMatrixHitRegion {
        target: ModMatrixHitTarget::SourcePicker(slot.slot_id),
        rect: src_rect,
    });

    let tgt_rect = Rect::new(c.tgt_x, pill_y, c.tgt_w, pill_h);
    push_pill(
        cmds,
        tgt_rect,
        &slot.target_label,
        tokens.surface.overlay.to_draw2d(),
        tokens.border.control_border.to_draw2d(),
        text_primary,
        10.0,
    );
    hit_regions.push(ModMatrixHitRegion {
        target: ModMatrixHitTarget::TargetPicker(slot.slot_id),
        rect: tgt_rect,
    });

    let bar_h = (pill_h - 4.0).max(14.0);
    let bar_y = row_rect.origin.y + (row_rect.size.y - bar_h) * 0.5;
    let value_w = 42.0;
    let track_w = (c.depth_w - value_w - 6.0).max(24.0);
    let bar_rect = Rect::new(c.depth_x, bar_y, track_w, bar_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bar_rect,
        radii: [4.0; 4],
        fill: tokens.acoustic_meter.track_bg.to_draw2d(),
        stroke: tokens.border.control_border.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let mid_x = bar_rect.origin.x + bar_rect.size.x * 0.5;
    let effective = slot.effective_depth();
    let half_w = bar_rect.size.x * 0.5;
    if effective.abs() > 0.001 {
        let fill_w = (effective.abs() * half_w).max(2.0);
        let fill_x = if effective >= 0.0 {
            mid_x
        } else {
            mid_x - fill_w
        };
        let fill_color = if slot.muted {
            tokens.text.disabled.to_draw2d()
        } else if effective >= 0.0 {
            tokens.accent.primary.to_draw2d()
        } else {
            tokens.status.collab_diff.to_draw2d()
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                fill_x,
                bar_rect.origin.y + 2.0,
                fill_w,
                bar_rect.size.y - 4.0,
            ),
            radii: [3.0; 4],
            fill: fill_color,
            stroke: transparent_stroke(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(mid_x, bar_rect.origin.y),
        end: Vec2::new(mid_x, bar_rect.origin.y + bar_rect.size.y),
        color: tokens.border.strong.to_draw2d(),
        width: 1.5,
        opacity: 1.0,
    });
    hit_regions.push(ModMatrixHitRegion {
        target: ModMatrixHitTarget::DepthBar(slot.slot_id),
        rect: bar_rect,
    });

    let depth_text = format_signed_depth_percent(effective);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            bar_rect.origin.x + bar_rect.size.x + 6.0,
            pill_y + 4.0,
            value_w,
            16.0,
        ),
        &depth_text,
        10.0,
        text_primary,
    ));

    let pol_rect = Rect::new(c.pol_x, pill_y, c.pol_w, pill_h);
    push_pill(
        cmds,
        pol_rect,
        slot.polarity.label(),
        tokens.surface.overlay.to_draw2d(),
        tokens.border.control_border.to_draw2d(),
        text_primary,
        10.0,
    );
    hit_regions.push(ModMatrixHitRegion {
        target: ModMatrixHitTarget::TogglePolarity(slot.slot_id),
        rect: pol_rect,
    });

    let curve_rect = Rect::new(c.curve_x, pill_y, c.curve_w, pill_h);
    push_pill(
        cmds,
        curve_rect,
        slot.curve.label(),
        tokens.surface.overlay.to_draw2d(),
        tokens.border.control_border.to_draw2d(),
        text_primary,
        10.0,
    );
    hit_regions.push(ModMatrixHitRegion {
        target: ModMatrixHitTarget::CycleCurve(slot.slot_id),
        rect: curve_rect,
    });

    let half_act = ((c.act_w - 4.0) * 0.5).max(24.0);
    let inv_rect = Rect::new(c.act_x, pill_y, half_act, pill_h);
    let (inv_label, inv_fill, inv_stroke) = if slot.inverted {
        (
            COPY_BTN_INVERTED,
            tokens.accent.soft.to_draw2d(),
            tokens.accent.primary.to_draw2d(),
        )
    } else {
        (
            COPY_BTN_INVERT,
            tokens.surface.overlay.to_draw2d(),
            tokens.border.control_border.to_draw2d(),
        )
    };
    push_pill(
        cmds,
        inv_rect,
        inv_label,
        inv_fill,
        inv_stroke,
        text_primary,
        10.0,
    );
    hit_regions.push(ModMatrixHitRegion {
        target: ModMatrixHitTarget::ToggleInvert(slot.slot_id),
        rect: inv_rect,
    });

    let del_rect = Rect::new(inv_rect.origin.x + half_act + 4.0, pill_y, half_act, pill_h);
    push_pill(
        cmds,
        del_rect,
        COPY_BTN_DELETE,
        tokens.status.error_soft.to_draw2d(),
        tokens.status.error.to_draw2d(),
        tokens.text.primary.to_draw2d(),
        10.0,
    );
    hit_regions.push(ModMatrixHitRegion {
        target: ModMatrixHitTarget::RemoveSlot(slot.slot_id),
        rect: del_rect,
    });
}

fn push_footer(
    cmds: &mut Vec<Draw2dCommand>,
    hit_regions: &mut Vec<ModMatrixHitRegion>,
    layout: &EditorLayout,
    tokens: &StudioThemeTokens,
    page_index: usize,
    total_pages: usize,
    estimated_primitives: usize,
) {
    let rect = layout.footer;
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let py = rect.origin.y + 6.0;
    let prev_rect = Rect::new(rect.origin.x + 8.0, py, 64.0, 22.0);
    let page_rect = Rect::new(prev_rect.origin.x + 70.0, py, 82.0, 22.0);
    let next_rect = Rect::new(page_rect.origin.x + 88.0, py, 64.0, 22.0);
    let page_text = format_page_indicator(page_index, total_pages);

    push_pill(
        cmds,
        prev_rect,
        COPY_BTN_PREV_PAGE,
        tokens.surface.card.to_draw2d(),
        tokens.border.control_border.to_draw2d(),
        tokens.text.primary.to_draw2d(),
        10.5,
    );
    hit_regions.push(ModMatrixHitRegion {
        target: ModMatrixHitTarget::PrevPage,
        rect: prev_rect,
    });
    push_pill(
        cmds,
        page_rect,
        &page_text,
        tokens.surface.overlay.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        tokens.text.primary.to_draw2d(),
        10.5,
    );
    push_pill(
        cmds,
        next_rect,
        COPY_BTN_NEXT_PAGE,
        tokens.surface.card.to_draw2d(),
        tokens.border.control_border.to_draw2d(),
        tokens.text.primary.to_draw2d(),
        10.5,
    );
    hit_regions.push(ModMatrixHitRegion {
        target: ModMatrixHitTarget::NextPage,
        rect: next_rect,
    });

    let legend =
        format!("{COPY_FOOTER_RANGE_MINUS} · {COPY_FOOTER_RANGE_ZERO} · {COPY_FOOTER_RANGE_PLUS}");
    let budget_text = format_budget_readout(estimated_primitives, MOD_MATRIX_EDITOR_MAX_PRIMITIVES);
    let budget_x = (rect.origin.x + rect.size.x - 126.0).max(next_rect.origin.x + 76.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(budget_x - 134.0, py + 4.0, 128.0, 16.0),
        &legend,
        10.0,
        tokens.text.secondary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(budget_x, py + 4.0, 118.0, 16.0),
        &budget_text,
        10.0,
        tokens.lcd.primary_digits.to_draw2d(),
    ));
}

#[must_use]
pub fn render_mod_matrix_editor(
    snapshot: &ModMatrixViewSnapshot,
    viewport: Vec2,
    theme_id: DawThemeId,
) -> ModMatrixRenderOutput {
    let tokens = StudioThemeTokens::for_theme(theme_id);
    let layout = compute_layout(viewport);
    let filtered = snapshot.filtered_slots();
    let total_pages = if filtered.is_empty() {
        1
    } else {
        filtered.len().div_ceil(MOD_MATRIX_PAGE_SIZE)
    };
    let page_index = snapshot.page_index.min(total_pages.saturating_sub(1));
    let start = page_index * MOD_MATRIX_PAGE_SIZE;
    let end = (start + MOD_MATRIX_PAGE_SIZE).min(filtered.len());
    let visible = if start < end {
        &filtered[start..end]
    } else {
        &[]
    };
    let active_count = snapshot.active_count();
    let muted_count = snapshot.muted_count();

    let mut commands = Vec::with_capacity(220);
    let mut hit_regions = Vec::with_capacity(96);

    commands.push(Draw2dCommand::RoundedRect {
        rect: layout.root,
        radii: [0.0; 4],
        fill: tokens.surface.canvas.to_draw2d(),
        stroke: transparent_stroke(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    push_header(
        &mut commands,
        &layout,
        tokens,
        active_count,
        muted_count,
        snapshot.slots.len().min(MAX_MOD_MATRIX_SLOTS),
    );
    push_toolbar(
        &mut commands,
        &mut hit_regions,
        &layout,
        tokens,
        snapshot.filter,
    );
    push_table_header(&mut commands, &layout, tokens);

    commands.push(Draw2dCommand::RoundedRect {
        rect: layout.body,
        radii: [6.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    if visible.is_empty() {
        commands.push(Draw2dCommand::text(
            Rect::new(
                layout.body.origin.x + 20.0,
                layout.body.origin.y + layout.body.size.y * 0.36,
                (layout.body.size.x - 40.0).max(120.0),
                20.0,
            ),
            COPY_EMPTY_TITLE,
            13.0,
            tokens.text.primary.to_draw2d(),
        ));
        commands.push(Draw2dCommand::text(
            Rect::new(
                layout.body.origin.x + 20.0,
                layout.body.origin.y + layout.body.size.y * 0.36 + 24.0,
                (layout.body.size.x - 40.0).max(120.0),
                18.0,
            ),
            COPY_EMPTY_HINT,
            11.0,
            tokens.text.secondary.to_draw2d(),
        ));
    } else {
        let row_gap = 4.0;
        let max_row_h =
            ((layout.body.size.y - 12.0 - row_gap * (MOD_MATRIX_PAGE_SIZE as f32 - 1.0))
                / MOD_MATRIX_PAGE_SIZE as f32)
                .clamp(24.0, 46.0);
        let mut ry = layout.body.origin.y + 6.0;
        for slot in visible {
            let row_rect = Rect::new(
                layout.body.origin.x + 6.0,
                ry,
                (layout.body.size.x - 12.0).max(180.0),
                max_row_h,
            );
            let selected = snapshot.selected_slot_id == Some(slot.slot_id);
            push_slot_row(
                &mut commands,
                &mut hit_regions,
                &layout,
                tokens,
                slot,
                row_rect,
                selected,
            );
            ry += max_row_h + row_gap;
        }
    }

    let projected = commands.len() + 10;
    push_footer(
        &mut commands,
        &mut hit_regions,
        &layout,
        tokens,
        page_index,
        total_pages,
        projected,
    );

    let primitive_count = commands.len();
    ModMatrixRenderOutput {
        commands,
        hit_regions,
        primitive_count,
        visible_slot_count: visible.len(),
        total_pages,
        page_index,
        active_count,
        muted_count,
        theme_id,
    }
}

#[must_use]
pub fn build_sample_snapshot(count: usize) -> ModMatrixViewSnapshot {
    let bounded = count.min(MAX_MOD_MATRIX_SLOTS);
    let mut slots = Vec::with_capacity(bounded);
    let targets = [
        "滤波截止",
        "共振强度",
        "音高偏移",
        "立体声像",
        "失真驱动",
        "混响干湿",
        "波表位置",
        "输出增益",
    ];
    for idx in 0..bounded {
        let kind = ModSourceKind::ALL[idx % ModSourceKind::ALL.len()];
        let curve = ModCurveShape::ALL[idx % ModCurveShape::ALL.len()];
        let polarity = if idx % 3 == 0 {
            ModPolarity::Unipolar
        } else {
            ModPolarity::Bipolar
        };
        let signed = if idx % 2 == 0 { 1.0 } else { -1.0 };
        let mag = 0.15 + ((idx % 8) as f32) * 0.1;
        slots.push(ModMatrixSlotSnapshot {
            slot_id: (idx as u32) + 1,
            source_kind: kind,
            source_index: (idx % 4) as u16,
            target_label: targets[idx % targets.len()].to_string(),
            depth: sanitize_depth(signed * mag),
            polarity,
            curve,
            muted: idx % 5 == 0,
            inverted: idx % 4 == 2,
            live_value: sanitize_depth(signed * (mag * 0.5)),
        });
    }
    ModMatrixViewSnapshot {
        slots,
        filter: ModSlotFilter::All,
        page_index: 0,
        selected_slot_id: if bounded > 0 { Some(1) } else { None },
    }
}
