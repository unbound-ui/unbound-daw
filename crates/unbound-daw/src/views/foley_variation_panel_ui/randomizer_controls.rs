use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::foley_variation_panel_ui::copy::{
    COPY_AUDITION_BTN, COPY_BYPASSED_BADGE, COPY_CURRENT_LAYER_LABEL, COPY_ENABLED_BADGE,
    COPY_LOCK_SEED_BTN, COPY_REROLL_BTN, COPY_SECTION_RANDOMIZER, COPY_UNLOCK_SEED_BTN,
    format_seed_badge,
};
use crate::views::foley_variation_panel_ui::state::{
    FoleyVariationPanelAction, FoleyVariationPanelState,
};
use crate::views::foley_variation_panel_ui::theme_bridge::FoleyVariationColors;

pub const MAX_RANDOMIZER_PRIMITIVES: usize = 260;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RandomizerLayoutMetrics {
    pub width: f32,
    pub height: f32,
    pub header_y: f32,
    pub buttons_y: f32,
    pub button_h: f32,
    pub slider_start_y: f32,
    pub slider_row_h: f32,
    pub track_x: f32,
    pub track_w: f32,
}

impl RandomizerLayoutMetrics {
    #[must_use]
    pub fn new(width: f32, height: f32) -> Self {
        let w = width.max(280.0);
        let h = height.max(180.0);
        let pad = 10.0;
        let header_y = pad;
        let buttons_y = header_y + 22.0;
        let button_h = 24.0;
        let slider_start_y = buttons_y + button_h + 10.0;
        let avail_h = (h - slider_start_y - pad).max(96.0);
        let slider_row_h = (avail_h / 4.0).max(24.0);
        let track_x = pad + 82.0;
        let track_w = (w - track_x - pad - 102.0).max(72.0);
        Self {
            width: w,
            height: h,
            header_y,
            buttons_y,
            button_h,
            slider_start_y,
            slider_row_h,
            track_x,
            track_w,
        }
    }

    #[must_use]
    pub fn control_button_rect(&self, index: usize) -> Rect {
        let pad = 10.0;
        let gap = 6.0;
        let bw = ((self.width - pad * 2.0 - gap * 2.0) / 3.0).max(60.0);
        let x = pad + (index.min(2) as f32) * (bw + gap);
        Rect::new(x, self.buttons_y, bw, self.button_h)
    }

    #[must_use]
    pub fn slider_track_rect(&self, slot: usize) -> Rect {
        let row_y = self.slider_start_y + (slot.min(3) as f32) * self.slider_row_h;
        let track_h = 6.0;
        let y = row_y + (self.slider_row_h - track_h) * 0.5;
        Rect::new(self.track_x, y, self.track_w, track_h)
    }
}

fn contains_point(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}

#[must_use]
pub fn build_randomizer_draw_commands(
    state: &FoleyVariationPanelState,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let metrics = RandomizerLayoutMetrics::new(width, height);
    let colors = FoleyVariationColors::for_theme(state.theme_id);
    let mut cmds = Vec::with_capacity(48);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, metrics.width, metrics.height),
        radii: [8.0; 4],
        fill: FoleyVariationColors::draw2d(colors.card_bg),
        stroke: FoleyVariationColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(10.0, metrics.header_y, metrics.width * 0.48, 16.0),
        format!(
            "{COPY_SECTION_RANDOMIZER} · {COPY_CURRENT_LAYER_LABEL}：{}",
            state.selected_layer_label_zh
        ),
        11.0,
        FoleyVariationColors::draw2d(colors.text_primary),
    ));

    let badge_w = 132.0_f32.min(metrics.width * 0.42);
    let badge_rect = Rect::new(
        metrics.width - badge_w - 10.0,
        metrics.header_y - 1.0,
        badge_w,
        18.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [4.0; 4],
        fill: FoleyVariationColors::draw2d(colors.lcd_bg),
        stroke: FoleyVariationColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 6.0,
            badge_rect.origin.y + 2.5,
            badge_rect.size.x - 12.0,
            14.0,
        ),
        format_seed_badge(state.master_seed),
        9.0,
        FoleyVariationColors::draw2d(colors.lcd_digits),
    ));

    let lock_label = if state.layer_seed_locked {
        COPY_UNLOCK_SEED_BTN
    } else {
        COPY_LOCK_SEED_BTN
    };
    let buttons = [
        (lock_label, state.layer_seed_locked, true),
        (COPY_REROLL_BTN, false, false),
        (COPY_AUDITION_BTN, true, false),
    ];

    for (idx, (label, active, is_lock)) in buttons.into_iter().enumerate() {
        let rect = metrics.control_button_rect(idx);
        let fill = if active && is_lock {
            colors.seed_locked_soft
        } else if active {
            colors.accent_primary
        } else {
            colors.panel_bg
        };
        let stroke = if active && is_lock {
            colors.seed_locked_accent
        } else if active {
            colors.focus_ring
        } else {
            colors.control_border
        };
        let text_color = if active && is_lock {
            colors.text_primary
        } else if active {
            colors.text_on_accent
        } else {
            colors.text_primary
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [5.0; 4],
            fill: FoleyVariationColors::draw2d(fill),
            stroke: FoleyVariationColors::draw2d(stroke),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 6.0,
                rect.origin.y + 5.0,
                rect.size.x - 12.0,
                14.0,
            ),
            label,
            9.5,
            FoleyVariationColors::draw2d(text_color),
        ));
    }

    for slot in 0u8..4u8 {
        let slider = state.slider_by_slot(slot);
        let track = metrics.slider_track_rect(usize::from(slot));
        let (lo, hi) = slider.clamped_bounds();
        let accent = if slider.enabled {
            colors.slider_accent(usize::from(slot))
        } else {
            colors.slider_disabled
        };
        let text_color = if slider.enabled {
            colors.text_primary
        } else {
            colors.text_disabled
        };

        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(15.0, track.origin.y + track.size.y * 0.5),
            radius: 3.0,
            fill: FoleyVariationColors::draw2d(accent),
            stroke: FoleyVariationColors::draw2d(colors.card_bg),
            stroke_width: 0.5,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(22.0, track.origin.y - 4.0, 56.0, 14.0),
            slider.label_zh,
            9.5,
            FoleyVariationColors::draw2d(text_color),
        ));
        cmds.push(Draw2dCommand::RoundedRect {
            rect: track,
            radii: [3.0; 4],
            fill: FoleyVariationColors::draw2d(colors.slider_track),
            stroke: FoleyVariationColors::draw2d(colors.border_subtle),
            stroke_width: 0.75,
            opacity: 1.0,
        });

        let x_lo = track.origin.x + lo * track.size.x;
        let x_hi = track.origin.x + hi * track.size.x;
        let span_w = (x_hi - x_lo).max(4.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x_lo, track.origin.y, span_w, track.size.y),
            radii: [3.0; 4],
            fill: FoleyVariationColors::draw2d(accent),
            stroke: FoleyVariationColors::draw2d(accent),
            stroke_width: 0.5,
            opacity: 1.0,
        });

        let cy = track.origin.y + track.size.y * 0.5;
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(x_lo, cy),
            radius: 5.5,
            fill: FoleyVariationColors::draw2d(colors.slider_thumb),
            stroke: FoleyVariationColors::draw2d(accent),
            stroke_width: 1.5,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(x_hi, cy),
            radius: 5.5,
            fill: FoleyVariationColors::draw2d(colors.slider_thumb),
            stroke: FoleyVariationColors::draw2d(accent),
            stroke_width: 1.5,
            opacity: 1.0,
        });

        let summary_text = if slider.enabled {
            slider.value_summary_zh.as_str()
        } else {
            COPY_BYPASSED_BADGE
        };
        let state_suffix = if slider.enabled {
            COPY_ENABLED_BADGE
        } else {
            COPY_BYPASSED_BADGE
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(
                track.origin.x + track.size.x + 10.0,
                track.origin.y - 4.0,
                92.0,
                14.0,
            ),
            if slider.enabled {
                summary_text
            } else {
                state_suffix
            },
            9.0,
            FoleyVariationColors::draw2d(if slider.enabled {
                colors.text_secondary
            } else {
                colors.text_disabled
            }),
        ));
    }

    cmds
}

#[must_use]
pub fn hit_test_randomizer_controls(
    state: &FoleyVariationPanelState,
    width: f32,
    height: f32,
    pointer_x: f32,
    pointer_y: f32,
) -> Option<FoleyVariationPanelAction> {
    let metrics = RandomizerLayoutMetrics::new(width, height);
    if contains_point(metrics.control_button_rect(0), pointer_x, pointer_y) {
        return Some(FoleyVariationPanelAction::ToggleLayerSeedLock);
    }
    if contains_point(metrics.control_button_rect(1), pointer_x, pointer_y) {
        return Some(FoleyVariationPanelAction::RerollUnlockedVariations);
    }
    if contains_point(metrics.control_button_rect(2), pointer_x, pointer_y) {
        return Some(FoleyVariationPanelAction::AuditionNextVariation);
    }
    for slot in 0u8..4u8 {
        let track = metrics.slider_track_rect(usize::from(slot));
        let hit_rect = Rect::new(
            track.origin.x - 6.0,
            track.origin.y - 8.0,
            track.size.x + 12.0,
            track.size.y + 16.0,
        );
        if contains_point(hit_rect, pointer_x, pointer_y) {
            let norm = ((pointer_x - track.origin.x) / track.size.x).clamp(0.0, 1.0);
            let slider = state.slider_by_slot(slot);
            let (lo, hi) = slider.clamped_bounds();
            let (next_lo, next_hi) = if (norm - lo).abs() <= (norm - hi).abs() {
                (norm.min(hi), hi)
            } else {
                (lo, norm.max(lo))
            };
            return Some(FoleyVariationPanelAction::UpdateRangeSlider {
                param_slot: slot,
                min_norm: next_lo,
                max_norm: next_hi,
            });
        }
    }
    None
}
