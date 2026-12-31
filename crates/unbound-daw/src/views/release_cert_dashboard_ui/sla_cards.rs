use unbound_ui::math::Rect;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::release_cert_dashboard_ui::copy::COPY_SECTION_SLA_GRID;
use crate::views::release_cert_dashboard_ui::state::{
    RELEASE_CERT_SLA_CARD_COUNT, ReleaseGateVerdict, SlaComplianceCard,
};
use crate::views::release_cert_dashboard_ui::theme_bridge::ReleaseCertThemeBridge;

#[must_use]
fn snap_edge(value: f32, scale: f32) -> f32 {
    if scale > 0.0 && scale.is_finite() {
        (value * scale).round() / scale
    } else {
        value.round()
    }
}

#[must_use]
fn snap_rect(rect: Rect, scale: f32) -> Rect {
    let x0 = snap_edge(rect.origin.x, scale);
    let y0 = snap_edge(rect.origin.y, scale);
    let x1 = snap_edge(rect.origin.x + rect.size.x, scale);
    let y1 = snap_edge(rect.origin.y + rect.size.y, scale);
    Rect::new(x0, y0, (x1 - x0).max(1.0), (y1 - y0).max(1.0))
}

#[must_use]
fn verdict_color(bridge: &ReleaseCertThemeBridge, verdict: ReleaseGateVerdict) -> Draw2dColor {
    match verdict {
        ReleaseGateVerdict::Approved => ReleaseCertThemeBridge::draw(bridge.status_ok),
        ReleaseGateVerdict::DegradedWarning => ReleaseCertThemeBridge::draw(bridge.status_warn),
        ReleaseGateVerdict::Blocked => ReleaseCertThemeBridge::draw(bridge.status_error),
    }
}

pub fn render_sla_grid(
    cards: &[SlaComplianceCard; RELEASE_CERT_SLA_CARD_COUNT],
    bridge: &ReleaseCertThemeBridge,
    bounds: Rect,
    scale: f32,
    compact: bool,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let header_h = if compact { 20.0 } else { 22.0 };
    cmds.push(Draw2dCommand::text(
        Rect::new(
            bounds.origin.x,
            snap_edge(bounds.origin.y, scale),
            bounds.size.x,
            header_h,
        ),
        COPY_SECTION_SLA_GRID,
        if compact { 12.0 } else { 13.0 },
        ReleaseCertThemeBridge::draw(bridge.text_primary),
    ));

    let cols = 3usize;
    let rows = 2usize;
    let gap = if compact { 8.0 } else { 12.0 };
    let grid_top = bounds.origin.y + header_h + 4.0;
    let grid_h = (bounds.size.y - header_h - 4.0).max(120.0);
    let card_w = ((bounds.size.x - gap * (cols as f32 - 1.0)) / cols as f32).max(120.0);
    let card_h = ((grid_h - gap * (rows as f32 - 1.0)) / rows as f32).max(56.0);

    for (idx, card) in cards.iter().enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        let cx = bounds.origin.x + (col as f32) * (card_w + gap);
        let cy = grid_top + (row as f32) * (card_h + gap);
        let card_rect = snap_rect(Rect::new(cx, cy, card_w, card_h), scale);
        let status_color = verdict_color(bridge, card.verdict);

        cmds.push(Draw2dCommand::RoundedRect {
            rect: card_rect,
            radii: [8.0; 4],
            fill: ReleaseCertThemeBridge::draw(bridge.card_bg),
            stroke: ReleaseCertThemeBridge::draw(bridge.control_border),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let accent_bar = snap_rect(
            Rect::new(
                card_rect.origin.x + 1.0,
                card_rect.origin.y + 8.0,
                3.0,
                (card_rect.size.y - 16.0).max(12.0),
            ),
            scale,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: accent_bar,
            radii: [2.0; 4],
            fill: status_color,
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let pad_x = 12.0;
        let inner_w = (card_rect.size.x - pad_x - 10.0).max(60.0);

        cmds.push(Draw2dCommand::text(
            Rect::new(
                card_rect.origin.x + pad_x,
                snap_edge(card_rect.origin.y + 8.0, scale),
                inner_w * 0.68,
                16.0,
            ),
            card.title,
            if compact { 10.5 } else { 11.5 },
            ReleaseCertThemeBridge::draw(bridge.text_secondary),
        ));

        cmds.push(Draw2dCommand::text(
            Rect::new(
                card_rect.origin.x + pad_x + inner_w * 0.64,
                snap_edge(card_rect.origin.y + 8.0, scale),
                inner_w * 0.36,
                16.0,
            ),
            card.verdict.label(),
            if compact { 9.5 } else { 10.5 },
            status_color,
        ));

        cmds.push(Draw2dCommand::text(
            Rect::new(
                card_rect.origin.x + pad_x,
                snap_edge(
                    card_rect.origin.y + if compact { 26.0 } else { 30.0 },
                    scale,
                ),
                inner_w * 0.58,
                22.0,
            ),
            &card.measured_display,
            if compact { 14.0 } else { 16.5 },
            ReleaseCertThemeBridge::draw(bridge.text_primary),
        ));

        cmds.push(Draw2dCommand::text(
            Rect::new(
                card_rect.origin.x + pad_x + inner_w * 0.56,
                snap_edge(
                    card_rect.origin.y + if compact { 29.0 } else { 34.0 },
                    scale,
                ),
                inner_w * 0.44,
                16.0,
            ),
            card.threshold_display,
            if compact { 9.5 } else { 10.5 },
            ReleaseCertThemeBridge::draw(bridge.text_secondary),
        ));

        let bar_y = snap_edge(card_rect.origin.y + card_rect.size.y - 12.0, scale);
        let track_rect = snap_rect(
            Rect::new(card_rect.origin.x + pad_x, bar_y, inner_w, 5.0),
            scale,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: track_rect,
            radii: [2.5; 4],
            fill: ReleaseCertThemeBridge::draw(bridge.bar_track_bg),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let fill_w = (track_rect.size.x * card.utilization_ratio.clamp(0.04, 1.0)).max(4.0);
        let fill_rect = snap_rect(
            Rect::new(track_rect.origin.x, track_rect.origin.y, fill_w, 5.0),
            scale,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: fill_rect,
            radii: [2.5; 4],
            fill: status_color,
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }
}
