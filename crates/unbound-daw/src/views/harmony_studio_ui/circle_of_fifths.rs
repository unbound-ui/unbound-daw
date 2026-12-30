use std::f32::consts::{FRAC_PI_2, TAU};

use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role, TextStyle};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::harmony_studio_ui::copy::{
    COPY_ACC_CIRCLE_CANVAS, COPY_RING_INNER_MINOR, COPY_RING_OUTER_MAJOR,
    COPY_SECTION_CIRCLE_OF_FIFTHS, format_voice_summary_line,
};
use crate::views::harmony_studio_ui::state::{
    CIRCLE_FIFTHS_COUNT, HarmonyStudioState, KeyMode, KeySignature, PitchClass, VOICING_MAX_MIDI,
    VOICING_MIN_MIDI,
};
use crate::views::harmony_studio_ui::theme_bridge::HarmonyStudioColors;

pub const MAX_CIRCLE_OF_FIFTHS_PRIMITIVES: usize = 420;
pub const CIRCLE_KEY_COUNT: usize = 24;

const fn circle_key(name: &str) -> u64 {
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

pub const KEY_HARMONY_CIRCLE_PANEL: u64 = circle_key("daw_harmony_circle_panel");
pub const KEY_HARMONY_CIRCLE_CANVAS: u64 = circle_key("daw_harmony_circle_canvas");

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CircleOfFifthsMetrics {
    pub width: f32,
    pub height: f32,
    pub center: Vec2,
    pub outer_radius: f32,
    pub mid_radius: f32,
    pub inner_radius: f32,
    pub hub_radius: f32,
    pub voice_strip_rect: Rect,
}

impl CircleOfFifthsMetrics {
    pub fn new(width: f32, height: f32) -> Self {
        let w = width.max(320.0);
        let h = height.max(340.0);
        let strip_h = 84.0f32.min(h * 0.25).max(68.0);
        let top_area_h = (h - strip_h - 32.0).max(200.0);
        let max_r = (w.min(top_area_h) * 0.45).clamp(84.0, 190.0);
        let center = Vec2::new(w * 0.5, 22.0 + top_area_h * 0.5);
        let outer_radius = max_r;
        let mid_radius = max_r * 0.72;
        let inner_radius = max_r * 0.46;
        let hub_radius = max_r * 0.34;
        let voice_strip_rect = Rect::new(12.0, h - strip_h - 10.0, (w - 24.0).max(160.0), strip_h);
        Self {
            width: w,
            height: h,
            center,
            outer_radius,
            mid_radius,
            inner_radius,
            hub_radius,
            voice_strip_rect,
        }
    }

    pub fn sector_angle(&self, fifth_index: usize) -> f32 {
        -FRAC_PI_2 + (fifth_index % CIRCLE_FIFTHS_COUNT) as f32 * (TAU / CIRCLE_FIFTHS_COUNT as f32)
    }

    pub fn outer_node_center(&self, fifth_index: usize) -> Vec2 {
        let angle = self.sector_angle(fifth_index);
        let r = (self.outer_radius + self.mid_radius) * 0.5;
        Vec2::new(
            self.center.x + r * angle.cos(),
            self.center.y + r * angle.sin(),
        )
    }

    pub fn inner_node_center(&self, fifth_index: usize) -> Vec2 {
        let angle = self.sector_angle(fifth_index);
        let r = (self.mid_radius + self.inner_radius) * 0.5;
        Vec2::new(
            self.center.x + r * angle.cos(),
            self.center.y + r * angle.sin(),
        )
    }

    pub fn hub_anchor(&self, fifth_index: usize) -> Vec2 {
        let angle = self.sector_angle(fifth_index);
        let r = self.hub_radius * 0.72;
        Vec2::new(
            self.center.x + r * angle.cos(),
            self.center.y + r * angle.sin(),
        )
    }
}

pub fn hit_test_circle_sector(metrics: CircleOfFifthsMetrics, pos: Vec2) -> Option<KeySignature> {
    let dx = pos.x - metrics.center.x;
    let dy = pos.y - metrics.center.y;
    let dist = (dx * dx + dy * dy).sqrt();
    if dist < metrics.inner_radius || dist > metrics.outer_radius {
        return None;
    }
    let sector_span = TAU / CIRCLE_FIFTHS_COUNT as f32;
    let mut angle = dy.atan2(dx) + FRAC_PI_2 + sector_span * 0.5;
    while angle < 0.0 {
        angle += TAU;
    }
    while angle >= TAU {
        angle -= TAU;
    }
    let index = ((angle / sector_span).floor() as usize) % CIRCLE_FIFTHS_COUNT;
    let major_pc = PitchClass::from_fifth_index(index);
    if dist >= metrics.mid_radius {
        Some(KeySignature::new(major_pc, KeyMode::Major))
    } else {
        Some(KeySignature::new(major_pc.relative_minor(), KeyMode::Minor))
    }
}

pub fn build_circle_of_fifths_draw_commands(
    state: &HarmonyStudioState,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let metrics = CircleOfFifthsMetrics::new(width, height);
    let colors = HarmonyStudioColors::for_theme(state.theme_id);
    let diatonic = state.key.diatonic_fifth_indices();
    let mut cmds = Vec::with_capacity(192);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, metrics.width, metrics.height),
        radii: [10.0; 4],
        fill: HarmonyStudioColors::draw2d(colors.canvas_bg),
        stroke: HarmonyStudioColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(12.0, 8.0, 120.0, 16.0),
        COPY_RING_OUTER_MAJOR,
        10.5,
        HarmonyStudioColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new((metrics.width - 108.0).max(120.0), 8.0, 96.0, 16.0),
        COPY_RING_INNER_MINOR,
        10.5,
        HarmonyStudioColors::draw2d(colors.text_secondary),
    ));

    cmds.push(Draw2dCommand::Circle {
        center: metrics.center,
        radius: metrics.outer_radius,
        fill: HarmonyStudioColors::draw2d(colors.circle_ring_outer),
        stroke: HarmonyStudioColors::draw2d(colors.border_strong),
        stroke_width: 1.25,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: metrics.center,
        radius: metrics.mid_radius,
        fill: HarmonyStudioColors::draw2d(colors.circle_ring_inner),
        stroke: HarmonyStudioColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: metrics.center,
        radius: metrics.inner_radius,
        fill: HarmonyStudioColors::draw2d(colors.lcd_bg),
        stroke: HarmonyStudioColors::draw2d(colors.lcd_border),
        stroke_width: 1.25,
        opacity: 1.0,
    });

    let half_span = TAU / (CIRCLE_FIFTHS_COUNT as f32 * 2.0);
    for idx in 0..CIRCLE_FIFTHS_COUNT {
        let boundary_angle = metrics.sector_angle(idx) - half_span;
        let cos_a = boundary_angle.cos();
        let sin_a = boundary_angle.sin();
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(
                metrics.center.x + metrics.inner_radius * cos_a,
                metrics.center.y + metrics.inner_radius * sin_a,
            ),
            end: Vec2::new(
                metrics.center.x + metrics.outer_radius * cos_a,
                metrics.center.y + metrics.outer_radius * sin_a,
            ),
            color: HarmonyStudioColors::draw2d(colors.border_subtle),
            width: 1.0,
            opacity: 0.75,
        });
    }

    let outer_badge_r = ((metrics.outer_radius - metrics.mid_radius) * 0.40).clamp(11.0, 18.0);
    let inner_badge_r = ((metrics.mid_radius - metrics.inner_radius) * 0.38).clamp(9.5, 15.0);

    for idx in 0..CIRCLE_FIFTHS_COUNT {
        let major_pc = PitchClass::from_fifth_index(idx);
        let minor_pc = major_pc.relative_minor();
        let is_diatonic = diatonic.contains(&idx);
        let is_selected_major = state.key == KeySignature::new(major_pc, KeyMode::Major);
        let is_selected_minor = state.key == KeySignature::new(minor_pc, KeyMode::Minor);

        let outer_center = metrics.outer_node_center(idx);
        let outer_fill = if is_selected_major {
            colors.circle_selected_fill
        } else if is_diatonic {
            colors.circle_diatonic_fill
        } else {
            colors.card_bg
        };
        let outer_stroke = if is_selected_major {
            colors.focus_ring
        } else if is_diatonic {
            colors.circle_selected_border
        } else {
            colors.border_subtle
        };
        let outer_text = if is_selected_major {
            colors.text_on_accent
        } else {
            colors.text_primary
        };

        cmds.push(Draw2dCommand::Circle {
            center: outer_center,
            radius: outer_badge_r,
            fill: HarmonyStudioColors::draw2d(outer_fill),
            stroke: HarmonyStudioColors::draw2d(outer_stroke),
            stroke_width: if is_selected_major { 1.75 } else { 1.0 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                outer_center.x - outer_badge_r + 2.0,
                outer_center.y - 6.5,
                outer_badge_r * 2.0 - 4.0,
                14.0,
            ),
            major_pc.symbol_flat_friendly(),
            10.5,
            HarmonyStudioColors::draw2d(outer_text),
        ));

        let inner_center = metrics.inner_node_center(idx);
        let inner_fill = if is_selected_minor {
            colors.circle_selected_fill
        } else if is_diatonic {
            colors.circle_diatonic_fill
        } else {
            colors.overlay_bg
        };
        let inner_stroke = if is_selected_minor {
            colors.focus_ring
        } else if is_diatonic {
            colors.circle_selected_border
        } else {
            colors.border_subtle
        };
        let inner_text = if is_selected_minor {
            colors.text_on_accent
        } else {
            colors.text_secondary
        };

        cmds.push(Draw2dCommand::Circle {
            center: inner_center,
            radius: inner_badge_r,
            fill: HarmonyStudioColors::draw2d(inner_fill),
            stroke: HarmonyStudioColors::draw2d(inner_stroke),
            stroke_width: if is_selected_minor { 1.75 } else { 1.0 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                inner_center.x - inner_badge_r + 1.0,
                inner_center.y - 6.0,
                inner_badge_r * 2.0 - 2.0,
                13.0,
            ),
            minor_pc.symbol_minor_ring(),
            9.0,
            HarmonyStudioColors::draw2d(inner_text),
        ));
    }

    let mut path_points = Vec::new();
    for &pad_idx in &state.recent_progression {
        if let Some(pad) = state.pads.get(pad_idx) {
            let fifth_idx = pad.chord.root.fifth_index();
            path_points.push(metrics.hub_anchor(fifth_idx));
        }
    }
    if path_points.len() >= 2 {
        cmds.push(Draw2dCommand::Polyline {
            points: path_points.clone(),
            color: HarmonyStudioColors::draw2d(colors.voice_line_active),
            width: 2.0,
            closed: false,
            opacity: 0.9,
        });
    }
    for pt in path_points {
        cmds.push(Draw2dCommand::Circle {
            center: pt,
            radius: 3.5,
            fill: HarmonyStudioColors::draw2d(colors.voice_node_fill),
            stroke: HarmonyStudioColors::draw2d(colors.lcd_bg),
            stroke_width: 1.0,
            opacity: 1.0,
        });
    }

    let active_symbol = state
        .active_pad()
        .map(|p| p.chord.symbol())
        .unwrap_or_else(|| state.key.tonic.symbol_flat_friendly().to_string());
    cmds.push(Draw2dCommand::text(
        Rect::new(metrics.center.x - 36.0, metrics.center.y - 14.0, 72.0, 18.0),
        active_symbol.clone(),
        14.0,
        HarmonyStudioColors::draw2d(colors.lcd_digits),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(metrics.center.x - 42.0, metrics.center.y + 4.0, 84.0, 14.0),
        format!(
            "{} {}",
            state.key.tonic.symbol_flat_friendly(),
            state.key.mode.label_zh()
        ),
        9.5,
        HarmonyStudioColors::draw2d(colors.lcd_label),
    ));

    let strip = metrics.voice_strip_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: strip,
        radii: [8.0; 4],
        fill: HarmonyStudioColors::draw2d(colors.lcd_bg),
        stroke: HarmonyStudioColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            strip.origin.x + 10.0,
            strip.origin.y + 6.0,
            (strip.size.x - 20.0).max(80.0),
            15.0,
        ),
        format_voice_summary_line(
            &active_symbol,
            state.last_voice_leading.total_semitone_distance,
            state.last_voice_leading.common_tones,
            state.last_voice_leading.avoided_parallels,
        ),
        10.0,
        HarmonyStudioColors::draw2d(colors.lcd_digits),
    ));

    let vl_left = strip.origin.x + 18.0;
    let vl_right = strip.origin.x + strip.size.x - 18.0;
    let vl_top = strip.origin.y + 26.0;
    let vl_h = (strip.size.y - 34.0).max(24.0);
    let midi_span = (VOICING_MAX_MIDI - VOICING_MIN_MIDI) as f32;

    for link in &state.last_voice_leading.links {
        let norm_from =
            ((link.from_midi.saturating_sub(VOICING_MIN_MIDI)) as f32 / midi_span).clamp(0.0, 1.0);
        let norm_to =
            ((link.to_midi.saturating_sub(VOICING_MIN_MIDI)) as f32 / midi_span).clamp(0.0, 1.0);
        let y_from = vl_top + vl_h * (1.0 - norm_from);
        let y_to = vl_top + vl_h * (1.0 - norm_to);
        let line_color = if link.is_common_tone {
            colors.voice_line_common
        } else {
            colors.voice_line_active
        };

        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(vl_left, y_from),
            end: Vec2::new(vl_right, y_to),
            color: HarmonyStudioColors::draw2d(line_color),
            width: if link.is_common_tone { 2.0 } else { 1.75 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(vl_left, y_from),
            radius: 3.0,
            fill: HarmonyStudioColors::draw2d(colors.lcd_label),
            stroke: HarmonyStudioColors::draw2d(colors.lcd_bg),
            stroke_width: 0.75,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(vl_right, y_to),
            radius: 3.5,
            fill: HarmonyStudioColors::draw2d(line_color),
            stroke: HarmonyStudioColors::draw2d(colors.lcd_bg),
            stroke_width: 0.75,
            opacity: 1.0,
        });
    }

    cmds
}

pub fn build_circle_of_fifths_panel(
    state: &HarmonyStudioState,
    width: f32,
    height: f32,
    view: &mut ViewBuilder<'_>,
) {
    let colors = HarmonyStudioColors::for_theme(state.theme_id);
    let panel_w = width.max(320.0);
    let panel_h = height.max(340.0);
    let canvas_h = (panel_h - 32.0).max(300.0);

    let panel_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(panel_w))
        .height(Dim::px(panel_h))
        .fill_rgba(colors.card_bg.to_rgba_array())
        .gap(6.0);

    view.container(KEY_HARMONY_CIRCLE_PANEL, panel_desc, |panel| {
        panel.text(
            circle_key("daw_harmony_circle_heading"),
            COPY_SECTION_CIRCLE_OF_FIFTHS,
            TextStyle::sized(14.0),
        );
        let cmds = build_circle_of_fifths_draw_commands(state, panel_w, canvas_h);
        panel.canvas_draw_list(
            KEY_HARMONY_CIRCLE_CANVAS,
            Some(Vec2::new(panel_w, canvas_h)),
            cmds,
        );
        panel.declare_semantic(
            KEY_HARMONY_CIRCLE_CANVAS,
            Role::Group,
            COPY_ACC_CIRCLE_CANVAS,
        );
    });
}
