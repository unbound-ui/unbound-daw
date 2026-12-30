use std::f32::consts::PI;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::modular_patchbay_canvas_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_FEEDBACK_BADGE, COPY_FEEDBACK_SHORT, COPY_SCOPE_TITLE,
    COPY_VIEW_SUBTITLE, COPY_VIEW_TITLE, format_hp_badge_zh, format_rack_summary_zh,
    format_scope_stats_zh,
};
use crate::views::modular_patchbay_canvas_ui::state::{
    CABLE_BEZIER_SEGMENTS, CableVisualState, MODULAR_PATCHBAY_MAX_PRIMITIVES,
    ModularPatchbayIntent, ModularPatchbayLayout, ModularPatchbayRenderStats, ModularPatchbayState,
    ModuleKind, ModuleLayoutRect, ModulePanelState, PointerPhase, SignalDomain,
    compute_cable_bezier_points, hit_test_cable, hit_test_module, hit_test_port, rect_contains,
};
use crate::views::modular_patchbay_canvas_ui::theme_bridge::ModularPatchbayColors;
use crate::views::studio_theme::ssot::DawThemeId;

const fn canvas_key(name: &str) -> u64 {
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

pub const KEY_MODULAR_PATCHBAY_ROOT: u64 = canvas_key("daw_modular_patchbay_root");
pub const KEY_MODULAR_PATCHBAY_CANVAS: u64 = canvas_key("daw_modular_patchbay_canvas");

#[must_use]
pub fn build_modular_patchbay_commands_with_stats(
    state: &ModularPatchbayState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> (Vec<Draw2dCommand>, ModularPatchbayRenderStats) {
    let layout = ModularPatchbayLayout::compute(viewport_size, state);
    let colors = ModularPatchbayColors::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(640);

    let chrome_start = cmds.len();
    push_chrome(&mut cmds, state, &layout, &colors);
    let chrome_primitives = cmds.len().saturating_sub(chrome_start);

    let scope_start = cmds.len();
    push_mini_scope(&mut cmds, state, &layout, &colors);
    let scope_primitives = cmds.len().saturating_sub(scope_start);

    let rack_start = cmds.len();
    push_rack_rails(&mut cmds, &layout, &colors);
    let rack_primitives = cmds.len().saturating_sub(rack_start);

    let module_start = cmds.len();
    for module in &state.modules {
        if let Some(ml) = layout.module_rects.get(&module.module_id) {
            push_module_panel(&mut cmds, state, module, ml, &colors);
        }
    }
    let module_primitives = cmds.len().saturating_sub(module_start);

    let cable_start = cmds.len();
    push_patch_cables(&mut cmds, state, &layout, &colors);
    let cable_primitives = cmds.len().saturating_sub(cable_start);

    cmds.truncate(MODULAR_PATCHBAY_MAX_PRIMITIVES);
    let total_primitives = cmds.len();

    (
        cmds,
        ModularPatchbayRenderStats {
            chrome_primitives,
            rack_primitives,
            module_primitives,
            cable_primitives,
            scope_primitives,
            total_primitives,
        },
    )
}

#[must_use]
pub fn build_modular_patchbay_commands(
    state: &ModularPatchbayState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    build_modular_patchbay_commands_with_stats(state, viewport_size, theme_id).0
}

pub fn build_modular_patchbay_view(
    state: &ModularPatchbayState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let layout = ModularPatchbayLayout::compute(viewport_size, state);
    let colors = ModularPatchbayColors::for_theme(state.theme_id);
    let (cmds, stats) =
        build_modular_patchbay_commands_with_stats(state, viewport_size, state.theme_id);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_rect.size.x))
        .height(Dim::px(layout.root_rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_MODULAR_PATCHBAY_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_MODULAR_PATCHBAY_CANVAS,
            Some(Vec2::new(layout.root_rect.size.x, layout.root_rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_MODULAR_PATCHBAY_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_MODULAR_PATCHBAY_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}

#[must_use]
pub fn handle_pointer_event(
    state: &ModularPatchbayState,
    viewport_size: Vec2,
    pointer_pos: Vec2,
    phase: PointerPhase,
) -> Option<ModularPatchbayIntent> {
    let layout = ModularPatchbayLayout::compute(viewport_size, state);

    match phase {
        PointerPhase::Down => {
            if rect_contains(layout.feedback_badge_rect, pointer_pos.x, pointer_pos.y) {
                return Some(ModularPatchbayIntent::ToggleFeedbackHighlight);
            }
            if let Some((module_id, port_id)) = hit_test_port(&layout, pointer_pos) {
                let domain = state
                    .modules
                    .iter()
                    .find(|m| m.module_id == module_id)
                    .and_then(|m| m.ports.iter().find(|p| p.port_id == port_id))
                    .map_or(SignalDomain::Audio, |p| p.domain);
                return Some(ModularPatchbayIntent::StartCableDrag {
                    from_module: module_id,
                    from_port: port_id,
                    domain,
                    cursor: pointer_pos,
                });
            }
            if let Some(cable_id) = hit_test_cable(&layout, state, pointer_pos, 9.0) {
                return Some(ModularPatchbayIntent::SelectCable(cable_id));
            }
            if let Some(module_id) = hit_test_module(&layout, pointer_pos) {
                return Some(ModularPatchbayIntent::SelectModule(module_id));
            }
            None
        }
        PointerPhase::Move => {
            if state.drag_cable.is_some() {
                return Some(ModularPatchbayIntent::UpdateCableDrag(pointer_pos));
            }
            if let Some((module_id, port_id)) = hit_test_port(&layout, pointer_pos) {
                return Some(ModularPatchbayIntent::HoverPort { module_id, port_id });
            }
            if let Some(cable_id) = hit_test_cable(&layout, state, pointer_pos, 9.0) {
                return Some(ModularPatchbayIntent::HoverCable(cable_id));
            }
            None
        }
        PointerPhase::Up => {
            if state.drag_cable.is_some() {
                if let Some((to_module, to_port)) = hit_test_port(&layout, pointer_pos) {
                    return Some(ModularPatchbayIntent::CompleteCableDrag { to_module, to_port });
                }
                return Some(ModularPatchbayIntent::CancelCableDrag);
            }
            None
        }
    }
}

fn push_chrome(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ModularPatchbayState,
    layout: &ModularPatchbayLayout,
    colors: &ModularPatchbayColors,
) {
    cmds.push(Draw2dCommand::Rect {
        rect: layout.root_rect,
        fill: ModularPatchbayColors::draw2d(colors.canvas_bg),
        stroke: ModularPatchbayColors::draw2d(colors.canvas_bg),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let h = layout.header_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: h,
        radii: [8.0; 4],
        fill: ModularPatchbayColors::draw2d(colors.rack_rail_bg),
        stroke: ModularPatchbayColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(h.origin.x + 14.0, h.origin.y + 10.0, 220.0, 20.0),
        COPY_VIEW_TITLE,
        15.0,
        ModularPatchbayColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(h.origin.x + 14.0, h.origin.y + 32.0, 256.0, 14.0),
        COPY_VIEW_SUBTITLE,
        10.5,
        ModularPatchbayColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(h.origin.x + 14.0, h.origin.y + 49.0, 256.0, 14.0),
        format_rack_summary_zh(
            state.modules.len(),
            state.cables.len(),
            state.feedback_edge_count(),
        ),
        10.5,
        ModularPatchbayColors::draw2d(colors.accent_primary),
    ));

    let fb = layout.feedback_badge_rect;
    let fb_fill = if state.highlight_feedback_edges {
        colors.status_error_soft
    } else {
        colors.card_bg
    };
    let fb_stroke = if state.highlight_feedback_edges {
        colors.feedback_edge
    } else {
        colors.border_subtle
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: fb,
        radii: [6.0; 4],
        fill: ModularPatchbayColors::draw2d(fb_fill),
        stroke: ModularPatchbayColors::draw2d(fb_stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            fb.origin.x + 10.0,
            fb.origin.y + 5.0,
            fb.size.x - 16.0,
            14.0,
        ),
        COPY_FEEDBACK_BADGE,
        10.0,
        ModularPatchbayColors::draw2d(colors.text_primary),
    ));

    let lg = layout.legend_rect;
    let item_w = (lg.size.x / SignalDomain::ALL.len() as f32).max(58.0);
    for (idx, domain) in SignalDomain::ALL.iter().enumerate() {
        let ix = lg.origin.x + idx as f32 * item_w;
        let iy = lg.origin.y + 11.0;
        let color = colors.signal_color(*domain);
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(ix + 5.0, iy),
            radius: 4.5,
            fill: ModularPatchbayColors::draw2d(color),
            stroke: ModularPatchbayColors::draw2d(colors.border_strong),
            stroke_width: 0.7,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(ix + 13.0, lg.origin.y + 4.0, item_w - 14.0, 14.0),
            domain.label_zh(),
            9.5,
            ModularPatchbayColors::draw2d(colors.text_secondary),
        ));
    }

    let sb = layout.status_bar_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: sb,
        radii: [6.0; 4],
        fill: ModularPatchbayColors::draw2d(colors.rack_rail_bg),
        stroke: ModularPatchbayColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            sb.origin.x + 12.0,
            sb.origin.y + 9.0,
            sb.size.x - 24.0,
            16.0,
        ),
        state.status_message,
        10.5,
        ModularPatchbayColors::draw2d(colors.text_secondary),
    ));
}

fn push_mini_scope(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ModularPatchbayState,
    layout: &ModularPatchbayLayout,
    colors: &ModularPatchbayColors,
) {
    let sc = layout.scope_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: sc,
        radii: [6.0; 4],
        fill: ModularPatchbayColors::draw2d(colors.rack_well_bg),
        stroke: ModularPatchbayColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(sc.origin.x + 8.0, sc.origin.y + 4.0, 96.0, 12.0),
        COPY_SCOPE_TITLE,
        9.5,
        ModularPatchbayColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            sc.origin.x + sc.size.x - 142.0,
            sc.origin.y + 4.0,
            134.0,
            12.0,
        ),
        format_scope_stats_zh(state.scope.peak, state.scope.rms),
        9.0,
        ModularPatchbayColors::draw2d(colors.status_success),
    ));

    let wave_x = sc.origin.x + 8.0;
    let wave_y = sc.origin.y + 18.0;
    let wave_w = sc.size.x - 16.0;
    let wave_h = sc.size.y - 24.0;
    let mid_y = wave_y + wave_h * 0.5;

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(wave_x, mid_y),
        end: Vec2::new(wave_x + wave_w, mid_y),
        color: ModularPatchbayColors::draw2d(colors.border_subtle),
        width: 0.8,
        opacity: 0.7,
    });

    if state.scope.samples.len() >= 2 {
        let count = state.scope.samples.len();
        let mut pts = Vec::with_capacity(count);
        for (i, &sample) in state.scope.samples.iter().enumerate() {
            let t = i as f32 / (count - 1) as f32;
            let px = wave_x + t * wave_w;
            let py = mid_y - sample.clamp(-1.0, 1.0) * (wave_h * 0.44);
            pts.push(Vec2::new(px, py));
        }
        cmds.push(Draw2dCommand::Polyline {
            points: pts,
            color: ModularPatchbayColors::draw2d(colors.meter_green),
            width: 1.75,
            closed: false,
            opacity: 0.95,
        });
    }
}

fn push_rack_rails(
    cmds: &mut Vec<Draw2dCommand>,
    layout: &ModularPatchbayLayout,
    colors: &ModularPatchbayColors,
) {
    for row in &layout.rack_row_rects {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: *row,
            radii: [6.0; 4],
            fill: ModularPatchbayColors::draw2d(colors.rack_rail_bg),
            stroke: ModularPatchbayColors::draw2d(colors.border_strong),
            stroke_width: 1.2,
            opacity: 1.0,
        });

        let top_rail = Rect::new(
            row.origin.x + 4.0,
            row.origin.y + 3.0,
            row.size.x - 8.0,
            6.0,
        );
        let bot_rail = Rect::new(
            row.origin.x + 4.0,
            row.origin.y + row.size.y - 9.0,
            row.size.x - 8.0,
            6.0,
        );
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(top_rail.origin.x, top_rail.origin.y + 3.0),
            end: Vec2::new(top_rail.origin.x + top_rail.size.x, top_rail.origin.y + 3.0),
            color: ModularPatchbayColors::draw2d(colors.border_subtle),
            width: 1.5,
            opacity: 0.85,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(bot_rail.origin.x, bot_rail.origin.y + 3.0),
            end: Vec2::new(bot_rail.origin.x + bot_rail.size.x, bot_rail.origin.y + 3.0),
            color: ModularPatchbayColors::draw2d(colors.border_subtle),
            width: 1.5,
            opacity: 0.85,
        });

        let screw_count = 6usize;
        for i in 0..screw_count {
            let t = (i as f32 + 0.5) / screw_count as f32;
            let sx = row.origin.x + 20.0 + t * (row.size.x - 40.0);
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(sx, row.origin.y + 6.0),
                radius: 2.3,
                fill: ModularPatchbayColors::draw2d(colors.jack_socket),
                stroke: ModularPatchbayColors::draw2d(colors.control_border),
                stroke_width: 0.8,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(sx, row.origin.y + row.size.y - 6.0),
                radius: 2.3,
                fill: ModularPatchbayColors::draw2d(colors.jack_socket),
                stroke: ModularPatchbayColors::draw2d(colors.control_border),
                stroke_width: 0.8,
                opacity: 1.0,
            });
        }
    }
}

fn push_module_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ModularPatchbayState,
    module: &ModulePanelState,
    ml: &ModuleLayoutRect,
    colors: &ModularPatchbayColors,
) {
    let selected = state.selected_module == Some(module.module_id);
    let accent = module_kind_accent(module.kind, colors);
    let border_color = if selected {
        colors.focus_ring
    } else {
        colors.border_subtle
    };
    let border_w = if selected { 2.0 } else { 1.0 };

    cmds.push(Draw2dCommand::RoundedRect {
        rect: ml.rect,
        radii: [5.0; 4],
        fill: ModularPatchbayColors::draw2d(colors.panel_bg),
        stroke: ModularPatchbayColors::draw2d(border_color),
        stroke_width: border_w,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: ml.header_rect,
        radii: [4.0, 4.0, 0.0, 0.0],
        fill: ModularPatchbayColors::draw2d(colors.panel_header_bg),
        stroke: ModularPatchbayColors::draw2d(colors.border_subtle),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(
            ml.header_rect.origin.x + 1.0,
            ml.header_rect.origin.y + 1.0,
            4.0,
            24.0,
        ),
        fill: ModularPatchbayColors::draw2d(accent),
        stroke: ModularPatchbayColors::draw2d(accent),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            ml.header_rect.origin.x + 10.0,
            ml.header_rect.origin.y + 6.0,
            (ml.header_rect.size.x - 56.0).max(40.0),
            14.0,
        ),
        module.title,
        11.0,
        ModularPatchbayColors::draw2d(colors.text_primary),
    ));

    if ml.header_rect.size.x >= 130.0 {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                ml.header_rect.origin.x + ml.header_rect.size.x - 48.0,
                ml.header_rect.origin.y + 7.0,
                32.0,
                12.0,
            ),
            format_hp_badge_zh(module.hp_width),
            8.5,
            ModularPatchbayColors::draw2d(colors.text_secondary),
        ));
    }

    let led_color = if module.active_led {
        colors.status_success
    } else {
        colors.text_disabled
    };
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(
            ml.header_rect.origin.x + ml.header_rect.size.x - 10.0,
            ml.header_rect.origin.y + 13.0,
        ),
        radius: 3.3,
        fill: ModularPatchbayColors::draw2d(led_color),
        stroke: ModularPatchbayColors::draw2d(colors.border_strong),
        stroke_width: 0.7,
        opacity: 1.0,
    });

    push_module_glyph(cmds, module, ml, accent, colors);

    for knob in &module.knobs {
        let Some(&center) = ml.knob_centers.get(&knob.knob_id) else {
            continue;
        };
        cmds.push(Draw2dCommand::Circle {
            center,
            radius: ml.knob_radius,
            fill: ModularPatchbayColors::draw2d(colors.knob_body),
            stroke: ModularPatchbayColors::draw2d(colors.control_border),
            stroke_width: 1.4,
            opacity: 1.0,
        });
        let angle = (0.75 * PI) + knob.normalized.clamp(0.0, 1.0) * (1.5 * PI);
        let pointer_end = Vec2::new(
            center.x + angle.cos() * (ml.knob_radius - 2.5),
            center.y + angle.sin() * (ml.knob_radius - 2.5),
        );
        cmds.push(Draw2dCommand::Line {
            start: center,
            end: pointer_end,
            color: ModularPatchbayColors::draw2d(accent),
            width: 2.2,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(center.x - 24.0, center.y + ml.knob_radius + 2.0, 48.0, 12.0),
            knob.label,
            9.0,
            ModularPatchbayColors::draw2d(colors.text_secondary),
        ));
    }

    for port in &module.ports {
        let Some(&center) = ml.port_centers.get(&port.port_id) else {
            continue;
        };
        let domain_color = colors.signal_color(port.domain);
        let telemetry = state
            .port_telemetry
            .get(&(module.module_id, port.port_id))
            .copied()
            .unwrap_or_default();
        let is_hovered = state.hovered_port == Some((module.module_id, port.port_id));

        if telemetry.peak > 0.05 || is_hovered {
            let halo_r = ml.port_radius + 2.0 + telemetry.peak.clamp(0.0, 1.0) * 5.0;
            cmds.push(Draw2dCommand::Circle {
                center,
                radius: halo_r,
                fill: ModularPatchbayColors::draw2d(domain_color),
                stroke: ModularPatchbayColors::draw2d(domain_color),
                stroke_width: 0.0,
                opacity: if is_hovered { 0.42 } else { 0.22 },
            });
        }

        cmds.push(Draw2dCommand::Circle {
            center,
            radius: ml.port_radius,
            fill: ModularPatchbayColors::draw2d(colors.jack_socket),
            stroke: ModularPatchbayColors::draw2d(domain_color),
            stroke_width: if is_hovered { 2.6 } else { 2.0 },
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(center.x - 22.0, center.y + ml.port_radius + 3.0, 44.0, 12.0),
            port.label,
            8.5,
            ModularPatchbayColors::draw2d(colors.text_secondary),
        ));
    }
}

fn push_module_glyph(
    cmds: &mut Vec<Draw2dCommand>,
    module: &ModulePanelState,
    ml: &ModuleLayoutRect,
    accent: crate::views::studio_theme::palette::Rgba8,
    colors: &ModularPatchbayColors,
) {
    let gx = ml.rect.origin.x + 12.0;
    let gy = ml.rect.origin.y + ml.rect.size.y - 72.0;
    let gw = (ml.rect.size.x - 24.0).max(28.0);
    let gh = 20.0;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(gx, gy, gw, gh),
        radii: [3.0; 4],
        fill: ModularPatchbayColors::draw2d(colors.rack_well_bg),
        stroke: ModularPatchbayColors::draw2d(colors.border_subtle),
        stroke_width: 0.7,
        opacity: 0.9,
    });

    let pts = match module.kind {
        ModuleKind::Vco | ModuleKind::Lfo => {
            let mut v = Vec::with_capacity(9);
            for i in 0..=8 {
                let t = i as f32 / 8.0;
                let px = gx + 4.0 + t * (gw - 8.0);
                let py = gy + gh * 0.5 - (t * PI * 2.0).sin() * (gh * 0.34);
                v.push(Vec2::new(px, py));
            }
            v
        }
        ModuleKind::Vcf => vec![
            Vec2::new(gx + 4.0, gy + 6.0),
            Vec2::new(gx + gw * 0.45, gy + 6.0),
            Vec2::new(gx + gw * 0.62, gy + 3.0),
            Vec2::new(gx + gw - 4.0, gy + gh - 3.0),
        ],
        ModuleKind::Adsr => vec![
            Vec2::new(gx + 4.0, gy + gh - 3.0),
            Vec2::new(gx + gw * 0.22, gy + 4.0),
            Vec2::new(gx + gw * 0.48, gy + 9.0),
            Vec2::new(gx + gw * 0.76, gy + 9.0),
            Vec2::new(gx + gw - 4.0, gy + gh - 3.0),
        ],
        ModuleKind::SampleAndHold => vec![
            Vec2::new(gx + 4.0, gy + 14.0),
            Vec2::new(gx + gw * 0.25, gy + 14.0),
            Vec2::new(gx + gw * 0.25, gy + 6.0),
            Vec2::new(gx + gw * 0.52, gy + 6.0),
            Vec2::new(gx + gw * 0.52, gy + 12.0),
            Vec2::new(gx + gw * 0.78, gy + 12.0),
            Vec2::new(gx + gw * 0.78, gy + 5.0),
            Vec2::new(gx + gw - 4.0, gy + 5.0),
        ],
        ModuleKind::Vca | ModuleKind::Mixer => vec![
            Vec2::new(gx + 4.0, gy + gh - 4.0),
            Vec2::new(gx + gw * 0.35, gy + gh * 0.62),
            Vec2::new(gx + gw * 0.72, gy + gh * 0.35),
            Vec2::new(gx + gw - 4.0, gy + 4.0),
        ],
    };

    cmds.push(Draw2dCommand::Polyline {
        points: pts,
        color: ModularPatchbayColors::draw2d(accent),
        width: 1.4,
        closed: false,
        opacity: 0.9,
    });
}

fn push_patch_cables(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ModularPatchbayState,
    layout: &ModularPatchbayLayout,
    colors: &ModularPatchbayColors,
) {
    for cable in &state.cables {
        let Some(start) = layout.port_center(cable.from_module, cable.from_port) else {
            continue;
        };
        let Some(end) = layout.port_center(cable.to_module, cable.to_port) else {
            continue;
        };
        let is_fb = cable.feedback_delay_edge && state.highlight_feedback_edges;
        let base_color = if is_fb {
            colors.feedback_edge
        } else {
            colors.signal_color(cable.domain)
        };
        let grav = if cable.feedback_delay_edge { 1.25 } else { 1.0 };
        let pts = compute_cable_bezier_points(start, end, grav, CABLE_BEZIER_SEGMENTS);

        let (stroke_w, glow_opacity) = match cable.visual_state {
            CableVisualState::Selected => (3.8, 0.96),
            CableVisualState::Hovered => (3.3, 0.92),
            CableVisualState::Default => (2.5, 0.80),
        };

        cmds.push(Draw2dCommand::Polyline {
            points: pts.clone(),
            color: ModularPatchbayColors::draw2d(colors.cable_shadow),
            width: stroke_w + 2.4,
            closed: false,
            opacity: 0.32,
        });

        let mid = pts[pts.len() / 2];
        cmds.push(Draw2dCommand::Polyline {
            points: pts,
            color: ModularPatchbayColors::draw2d(base_color),
            width: stroke_w,
            closed: false,
            opacity: glow_opacity,
        });

        cmds.push(Draw2dCommand::Circle {
            center: start,
            radius: 4.5,
            fill: ModularPatchbayColors::draw2d(base_color),
            stroke: ModularPatchbayColors::draw2d(colors.border_strong),
            stroke_width: 0.8,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Circle {
            center: end,
            radius: 4.5,
            fill: ModularPatchbayColors::draw2d(base_color),
            stroke: ModularPatchbayColors::draw2d(colors.border_strong),
            stroke_width: 0.8,
            opacity: 1.0,
        });

        if is_fb {
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(mid.x - 24.0, mid.y - 9.0, 48.0, 18.0),
                radii: [5.0; 4],
                fill: ModularPatchbayColors::draw2d(colors.status_error_soft),
                stroke: ModularPatchbayColors::draw2d(colors.feedback_edge),
                stroke_width: 1.2,
                opacity: 0.96,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(mid.x - 20.0, mid.y - 6.0, 40.0, 12.0),
                COPY_FEEDBACK_SHORT,
                8.5,
                ModularPatchbayColors::draw2d(colors.text_primary),
            ));
        }
    }

    if let Some(drag) = state.drag_cable
        && let Some(start) = layout.port_center(drag.from_module, drag.from_port)
    {
        let pts = compute_cable_bezier_points(start, drag.cursor, 1.0, CABLE_BEZIER_SEGMENTS);
        let drag_color = colors.signal_color(drag.domain);
        cmds.push(Draw2dCommand::Polyline {
            points: pts,
            color: ModularPatchbayColors::draw2d(drag_color),
            width: 2.8,
            closed: false,
            opacity: 0.72,
        });
        cmds.push(Draw2dCommand::Circle {
            center: drag.cursor,
            radius: 5.0,
            fill: ModularPatchbayColors::draw2d(drag_color),
            stroke: ModularPatchbayColors::draw2d(colors.focus_ring),
            stroke_width: 1.2,
            opacity: 0.95,
        });
    }
}

const fn module_kind_accent(
    kind: ModuleKind,
    colors: &ModularPatchbayColors,
) -> crate::views::studio_theme::palette::Rgba8 {
    match kind {
        ModuleKind::Vco => colors.signal_domains.audio,
        ModuleKind::Vcf => colors.signal_domains.pitch_voct,
        ModuleKind::Adsr => colors.signal_domains.gate,
        ModuleKind::Lfo => colors.signal_domains.cv_unipolar,
        ModuleKind::Vca => colors.signal_domains.cv_bipolar,
        ModuleKind::SampleAndHold => colors.signal_domains.trigger,
        ModuleKind::Mixer => colors.accent_primary,
    }
}
