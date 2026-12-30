use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role, TextStyle};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::headphone_cue_ui::copy::{
    COPY_ACC_CUE_MATRIX, COPY_CUE_CLICK_OFF, COPY_CUE_CLICK_ON, COPY_CUE_MIX_LABEL, COPY_CUE_MUTE,
    COPY_CUE_OFF, COPY_CUE_ON, COPY_CUE_PAN_LABEL, COPY_CUE_POST, COPY_CUE_PRE, COPY_CUE_SOLO,
    COPY_CUE_TALKBACK_LIVE, COPY_CUE_TALKBACK_OFF, COPY_CUE_TALKBACK_ON, COPY_SECTION_CUE_MATRIX,
    cue_bus_title, format_db_compact, format_mix_percent, format_pan_readout,
};
use crate::views::headphone_cue_ui::theme_bridge::HeadphoneCueColors;
use crate::views::headphone_cue_ui::view_model::{
    CUE_BUS_COUNT, CUE_LEVEL_MAX_DB, CUE_LEVEL_MIN_DB, HeadphoneCueState,
};

pub const MAX_CUE_MATRIX_PRIMITIVES: usize = 420;

const fn cue_key(name: &str) -> u64 {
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

pub const KEY_HEADPHONE_CUE_MATRIX_PANEL: u64 = cue_key("daw_headphone_cue_matrix_panel");
pub const KEY_HEADPHONE_CUE_MATRIX_CANVAS: u64 = cue_key("daw_headphone_cue_matrix_canvas");

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CueMatrixMetrics {
    pub width: f32,
    pub height: f32,
    pub padding: f32,
    pub gap: f32,
}

impl CueMatrixMetrics {
    #[must_use]
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            width: width.max(360.0),
            height: height.max(340.0),
            padding: 10.0,
            gap: 8.0,
        }
    }

    #[must_use]
    pub fn strip_rect(&self, cue_index: usize) -> Option<Rect> {
        if cue_index >= CUE_BUS_COUNT {
            return None;
        }
        let inner_w = (self.width - self.padding * 2.0).max(280.0);
        let strip_w =
            ((inner_w - self.gap * (CUE_BUS_COUNT as f32 - 1.0)) / CUE_BUS_COUNT as f32).max(68.0);
        let strip_h = (self.height - self.padding * 2.0).max(300.0);
        let x = self.padding + cue_index as f32 * (strip_w + self.gap);
        Some(Rect::new(x, self.padding, strip_w, strip_h))
    }

    #[must_use]
    pub fn fader_track_rect(&self, cue_index: usize) -> Option<Rect> {
        let strip = self.strip_rect(cue_index)?;
        let top = strip.origin.y + 162.0;
        let bottom = (strip.origin.y + strip.size.y - 44.0).max(top + 72.0);
        let x = strip.origin.x + 18.0;
        Some(Rect::new(x, top, 24.0, bottom - top))
    }
}

#[must_use]
pub fn hit_test_cue_strip(metrics: CueMatrixMetrics, pos: Vec2) -> Option<usize> {
    for idx in 0..CUE_BUS_COUNT {
        if let Some(rect) = metrics.strip_rect(idx) {
            let inside_x = pos.x >= rect.origin.x && pos.x <= rect.origin.x + rect.size.x;
            let inside_y = pos.y >= rect.origin.y && pos.y <= rect.origin.y + rect.size.y;
            if inside_x && inside_y {
                return Some(idx);
            }
        }
    }
    None
}

#[must_use]
pub fn hit_test_cue_fader_db(metrics: CueMatrixMetrics, pos: Vec2) -> Option<(usize, f32)> {
    for idx in 0..CUE_BUS_COUNT {
        if let Some(track) = metrics.fader_track_rect(idx) {
            let inside_x =
                pos.x >= track.origin.x - 6.0 && pos.x <= track.origin.x + track.size.x + 6.0;
            let inside_y = pos.y >= track.origin.y && pos.y <= track.origin.y + track.size.y;
            if inside_x && inside_y {
                let norm = (1.0 - (pos.y - track.origin.y) / track.size.y.max(1.0)).clamp(0.0, 1.0);
                let db = CUE_LEVEL_MIN_DB + norm * (CUE_LEVEL_MAX_DB - CUE_LEVEL_MIN_DB);
                return Some((idx, db));
            }
        }
    }
    None
}

#[must_use]
pub fn build_cue_matrix_draw_commands(
    state: &HeadphoneCueState,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let metrics = CueMatrixMetrics::new(width, height);
    let colors = HeadphoneCueColors::for_theme(state.theme_id);
    let mut cmds = Vec::with_capacity(260);
    let any_solo = state.any_cue_solo();

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, metrics.width, metrics.height),
        radii: [10.0; 4],
        fill: HeadphoneCueColors::draw2d(colors.canvas_bg),
        stroke: HeadphoneCueColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for idx in 0..CUE_BUS_COUNT {
        let Some(strip) = metrics.strip_rect(idx) else {
            continue;
        };
        let cue = state.cues[idx];
        let accent = colors.cue_accent(idx);
        let audible = cue.enabled && !cue.mute && (!any_solo || cue.solo);
        let card_opacity = if audible { 1.0 } else { 0.72 };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: strip,
            radii: [8.0; 4],
            fill: HeadphoneCueColors::draw2d(colors.card_bg),
            stroke: HeadphoneCueColors::draw2d(if cue.solo {
                colors.status_warning
            } else if cue.enabled {
                colors.control_border
            } else {
                colors.border_subtle
            }),
            stroke_width: if cue.solo { 1.5 } else { 1.0 },
            opacity: card_opacity,
        });

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                strip.origin.x + 8.0,
                strip.origin.y + 6.0,
                strip.size.x - 16.0,
                4.0,
            ),
            radii: [2.0; 4],
            fill: HeadphoneCueColors::draw2d(if cue.enabled {
                accent
            } else {
                colors.border_subtle
            }),
            stroke: HeadphoneCueColors::draw2d(colors.card_bg),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(
                strip.origin.x + 8.0,
                strip.origin.y + 14.0,
                strip.size.x - 42.0,
                16.0,
            ),
            cue_bus_title(idx),
            11.5,
            HeadphoneCueColors::draw2d(colors.text_primary),
        ));

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                strip.origin.x + strip.size.x - 36.0,
                strip.origin.y + 14.0,
                28.0,
                16.0,
            ),
            radii: [4.0; 4],
            fill: HeadphoneCueColors::draw2d(if cue.enabled {
                colors.status_success_soft
            } else {
                colors.overlay_bg
            }),
            stroke: HeadphoneCueColors::draw2d(if cue.enabled {
                colors.status_success
            } else {
                colors.border_subtle
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                strip.origin.x + strip.size.x - 34.0,
                strip.origin.y + 15.5,
                24.0,
                13.0,
            ),
            if cue.enabled {
                COPY_CUE_ON
            } else {
                COPY_CUE_OFF
            },
            9.0,
            HeadphoneCueColors::draw2d(colors.text_primary),
        ));

        let tb_live = state.global_talkback_live && cue.receive_talkback;
        let tb_rect = Rect::new(
            strip.origin.x + 8.0,
            strip.origin.y + 34.0,
            strip.size.x - 16.0,
            18.0,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: tb_rect,
            radii: [4.0; 4],
            fill: HeadphoneCueColors::draw2d(if tb_live {
                colors.status_talkback
            } else if cue.receive_talkback {
                colors.status_talkback_soft
            } else {
                colors.overlay_bg
            }),
            stroke: HeadphoneCueColors::draw2d(if cue.receive_talkback {
                colors.status_talkback
            } else {
                colors.border_subtle
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                tb_rect.origin.x + 6.0,
                tb_rect.origin.y + 2.5,
                tb_rect.size.x - 12.0,
                14.0,
            ),
            if tb_live {
                COPY_CUE_TALKBACK_LIVE
            } else if cue.receive_talkback {
                COPY_CUE_TALKBACK_ON
            } else {
                COPY_CUE_TALKBACK_OFF
            },
            9.5,
            HeadphoneCueColors::draw2d(if tb_live {
                colors.text_on_accent
            } else {
                colors.text_primary
            }),
        ));

        let btn_y = strip.origin.y + 58.0;
        let half_w = ((strip.size.x - 20.0) * 0.5).max(26.0);
        let pre_rect = Rect::new(strip.origin.x + 8.0, btn_y, half_w, 18.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: pre_rect,
            radii: [4.0; 4],
            fill: HeadphoneCueColors::draw2d(if cue.pre_fader {
                colors.accent_soft
            } else {
                colors.overlay_bg
            }),
            stroke: HeadphoneCueColors::draw2d(if cue.pre_fader {
                colors.accent_primary
            } else {
                colors.border_subtle
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                pre_rect.origin.x + 4.0,
                pre_rect.origin.y + 2.5,
                pre_rect.size.x - 8.0,
                13.0,
            ),
            if cue.pre_fader {
                COPY_CUE_PRE
            } else {
                COPY_CUE_POST
            },
            9.0,
            HeadphoneCueColors::draw2d(colors.text_primary),
        ));

        let click_rect = Rect::new(strip.origin.x + 12.0 + half_w, btn_y, half_w, 18.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: click_rect,
            radii: [4.0; 4],
            fill: HeadphoneCueColors::draw2d(if cue.click_enabled {
                colors.accent_selection_fill
            } else {
                colors.overlay_bg
            }),
            stroke: HeadphoneCueColors::draw2d(if cue.click_enabled {
                colors.accent_selection_border
            } else {
                colors.border_subtle
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                click_rect.origin.x + 4.0,
                click_rect.origin.y + 2.5,
                click_rect.size.x - 8.0,
                13.0,
            ),
            if cue.click_enabled {
                COPY_CUE_CLICK_ON
            } else {
                COPY_CUE_CLICK_OFF
            },
            9.0,
            HeadphoneCueColors::draw2d(colors.text_primary),
        ));

        let sm_y = strip.origin.y + 80.0;
        let mute_rect = Rect::new(strip.origin.x + 8.0, sm_y, half_w, 18.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: mute_rect,
            radii: [4.0; 4],
            fill: HeadphoneCueColors::draw2d(if cue.mute {
                colors.status_error_soft
            } else {
                colors.overlay_bg
            }),
            stroke: HeadphoneCueColors::draw2d(if cue.mute {
                colors.status_error
            } else {
                colors.border_subtle
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                mute_rect.origin.x + 4.0,
                mute_rect.origin.y + 2.5,
                mute_rect.size.x - 8.0,
                13.0,
            ),
            COPY_CUE_MUTE,
            9.0,
            HeadphoneCueColors::draw2d(colors.text_primary),
        ));

        let solo_rect = Rect::new(strip.origin.x + 12.0 + half_w, sm_y, half_w, 18.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: solo_rect,
            radii: [4.0; 4],
            fill: HeadphoneCueColors::draw2d(if cue.solo {
                colors.status_warning_soft
            } else {
                colors.overlay_bg
            }),
            stroke: HeadphoneCueColors::draw2d(if cue.solo {
                colors.status_warning
            } else {
                colors.border_subtle
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                solo_rect.origin.x + 4.0,
                solo_rect.origin.y + 2.5,
                solo_rect.size.x - 8.0,
                13.0,
            ),
            COPY_CUE_SOLO,
            9.0,
            HeadphoneCueColors::draw2d(colors.text_primary),
        ));

        let mix_y = strip.origin.y + 104.0;
        cmds.push(Draw2dCommand::text(
            Rect::new(strip.origin.x + 8.0, mix_y, strip.size.x - 16.0, 13.0),
            format!("{COPY_CUE_MIX_LABEL} {}", format_mix_percent(cue.wet_mix)),
            9.0,
            HeadphoneCueColors::draw2d(colors.text_secondary),
        ));
        let mix_bar_w = (strip.size.x - 16.0).max(40.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(strip.origin.x + 8.0, mix_y + 14.0, mix_bar_w, 6.0),
            radii: [3.0; 4],
            fill: HeadphoneCueColors::draw2d(colors.meter_bg),
            stroke: HeadphoneCueColors::draw2d(colors.border_subtle),
            stroke_width: 0.75,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                strip.origin.x + 8.0,
                mix_y + 14.0,
                (mix_bar_w * cue.wet_mix.clamp(0.0, 1.0)).max(3.0),
                6.0,
            ),
            radii: [3.0; 4],
            fill: HeadphoneCueColors::draw2d(accent),
            stroke: HeadphoneCueColors::draw2d(accent),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let pan_y = strip.origin.y + 128.0;
        cmds.push(Draw2dCommand::text(
            Rect::new(strip.origin.x + 8.0, pan_y, strip.size.x - 16.0, 13.0),
            format!("{COPY_CUE_PAN_LABEL} {}", format_pan_readout(cue.pan)),
            9.0,
            HeadphoneCueColors::draw2d(colors.text_secondary),
        ));
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(strip.origin.x + 8.0, pan_y + 14.0, mix_bar_w, 6.0),
            radii: [3.0; 4],
            fill: HeadphoneCueColors::draw2d(colors.meter_bg),
            stroke: HeadphoneCueColors::draw2d(colors.border_subtle),
            stroke_width: 0.75,
            opacity: 1.0,
        });
        let pan_center_x = strip.origin.x + 8.0 + mix_bar_w * 0.5;
        let pan_knob_x =
            strip.origin.x + 8.0 + mix_bar_w * ((cue.pan.clamp(-1.0, 1.0) + 1.0) * 0.5);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(pan_center_x, pan_y + 13.0),
            end: Vec2::new(pan_center_x, pan_y + 21.0),
            color: HeadphoneCueColors::draw2d(colors.border_strong),
            width: 1.0,
            opacity: 0.85,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(pan_knob_x, pan_y + 17.0),
            radius: 4.0,
            fill: HeadphoneCueColors::draw2d(colors.accent_primary),
            stroke: HeadphoneCueColors::draw2d(colors.card_bg),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        if let Some(track) = metrics.fader_track_rect(idx) {
            let slot_x = track.origin.x + track.size.x * 0.5 - 3.0;
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(slot_x, track.origin.y, 6.0, track.size.y),
                radii: [3.0; 4],
                fill: HeadphoneCueColors::draw2d(colors.meter_bg),
                stroke: HeadphoneCueColors::draw2d(colors.border_subtle),
                stroke_width: 0.75,
                opacity: 1.0,
            });

            let norm = cue.normalized_fader();
            let fill_h = (track.size.y * norm).max(2.0);
            let knob_y = track.origin.y + track.size.y * (1.0 - norm);
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(slot_x, track.origin.y + track.size.y - fill_h, 6.0, fill_h),
                radii: [3.0; 4],
                fill: HeadphoneCueColors::draw2d(accent),
                stroke: HeadphoneCueColors::draw2d(accent),
                stroke_width: 0.0,
                opacity: 0.9,
            });

            let zero_norm = (0.0 - CUE_LEVEL_MIN_DB) / (CUE_LEVEL_MAX_DB - CUE_LEVEL_MIN_DB);
            let zero_y = track.origin.y + track.size.y * (1.0 - zero_norm);
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(track.origin.x, zero_y),
                end: Vec2::new(track.origin.x + track.size.x, zero_y),
                color: HeadphoneCueColors::draw2d(colors.border_strong),
                width: 1.0,
                opacity: 0.85,
            });

            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(track.origin.x + 1.0, knob_y - 7.0, track.size.x - 2.0, 14.0),
                radii: [3.0; 4],
                fill: HeadphoneCueColors::draw2d(colors.overlay_bg),
                stroke: HeadphoneCueColors::draw2d(colors.focus_ring),
                stroke_width: 1.25,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(track.origin.x + 4.0, knob_y),
                end: Vec2::new(track.origin.x + track.size.x - 4.0, knob_y),
                color: HeadphoneCueColors::draw2d(accent),
                width: 1.5,
                opacity: 1.0,
            });

            let meter_x =
                (track.origin.x + track.size.x + 10.0).min(strip.origin.x + strip.size.x - 24.0);
            for (ch, level) in [cue.meter_l, cue.meter_r].into_iter().enumerate() {
                let cx = meter_x + ch as f32 * 8.0;
                cmds.push(Draw2dCommand::RoundedRect {
                    rect: Rect::new(cx, track.origin.y, 6.0, track.size.y),
                    radii: [2.0; 4],
                    fill: HeadphoneCueColors::draw2d(colors.meter_bg),
                    stroke: HeadphoneCueColors::draw2d(colors.border_subtle),
                    stroke_width: 0.5,
                    opacity: 1.0,
                });
                let eff_level = if audible { level.clamp(0.0, 1.0) } else { 0.04 };
                let mh = (track.size.y * eff_level).max(2.0);
                let m_color = if eff_level > 0.88 {
                    colors.meter_red
                } else if eff_level > 0.70 {
                    colors.meter_amber
                } else {
                    colors.meter_green
                };
                cmds.push(Draw2dCommand::RoundedRect {
                    rect: Rect::new(cx, track.origin.y + track.size.y - mh, 6.0, mh),
                    radii: [2.0; 4],
                    fill: HeadphoneCueColors::draw2d(m_color),
                    stroke: HeadphoneCueColors::draw2d(m_color),
                    stroke_width: 0.0,
                    opacity: 1.0,
                });
            }
        }

        let lcd_rect = Rect::new(
            strip.origin.x + 8.0,
            strip.origin.y + strip.size.y - 32.0,
            strip.size.x - 16.0,
            24.0,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: lcd_rect,
            radii: [4.0; 4],
            fill: HeadphoneCueColors::draw2d(colors.lcd_bg),
            stroke: HeadphoneCueColors::draw2d(colors.lcd_border),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                lcd_rect.origin.x + 6.0,
                lcd_rect.origin.y + 5.0,
                lcd_rect.size.x - 12.0,
                14.0,
            ),
            format!("{} 分贝", format_db_compact(cue.send_level_db)),
            10.5,
            HeadphoneCueColors::draw2d(colors.lcd_digits),
        ));
    }

    cmds
}

pub fn build_cue_matrix_panel(
    state: &HeadphoneCueState,
    width: f32,
    height: f32,
    view: &mut ViewBuilder<'_>,
) {
    let colors = HeadphoneCueColors::for_theme(state.theme_id);
    let panel_w = width.max(360.0);
    let panel_h = height.max(360.0);
    let canvas_h = (panel_h - 30.0).max(320.0);

    let panel_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(panel_w))
        .height(Dim::px(panel_h))
        .fill_rgba(colors.card_bg.to_rgba_array())
        .gap(6.0);

    view.container(KEY_HEADPHONE_CUE_MATRIX_PANEL, panel_desc, |panel| {
        panel.text(
            cue_key("daw_headphone_cue_matrix_heading"),
            COPY_SECTION_CUE_MATRIX,
            TextStyle::sized(13.5),
        );
        let cmds = build_cue_matrix_draw_commands(state, panel_w, canvas_h);
        panel.canvas_draw_list(
            KEY_HEADPHONE_CUE_MATRIX_CANVAS,
            Some(Vec2::new(panel_w, canvas_h)),
            cmds,
        );
        panel.declare_semantic(
            KEY_HEADPHONE_CUE_MATRIX_CANVAS,
            Role::Group,
            COPY_ACC_CUE_MATRIX,
        );
    });
}
