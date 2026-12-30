use unbound_app::prelude::{BadgeDesc, Dim, RawNodeDesc, Role, TextStyle, ui_key};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::{ThemeKind, Token};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::cache::LayeredDrawCache;
use super::copy::{
    CACHE_PREVIEW_ACCESSIBLE_NAME, CACHE_PREVIEW_TITLE, LAYER_LABEL_DYNAMIC_OVERLAY,
    LAYER_LABEL_STATIC_BACKGROUND, LAYER_LABEL_STATIC_GEOMETRY,
};
use super::fingerprint::{CacheFingerprint, CacheFingerprintInput};

const KEY_PREVIEW_CANVAS_ID: u64 = 0x524C_4350_0000_0001;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayerCachePreviewState {
    pub theme: ThemeKind,
    pub project_revision: u64,
    pub playhead_ratio: f32,
    pub meter_levels: [f32; 8],
    pub scale_factor: f32,
}

impl Default for LayerCachePreviewState {
    fn default() -> Self {
        Self {
            theme: ThemeKind::Dark,
            project_revision: 1,
            playhead_ratio: 0.36,
            meter_levels: [0.72, 0.58, 0.84, 0.45, 0.66, 0.78, 0.52, 0.61],
            scale_factor: 1.0,
        }
    }
}

pub fn build_layer_cache_preview_view(
    cache: &mut LayeredDrawCache,
    state: &LayerCachePreviewState,
    width_px: f32,
    height_px: f32,
    view: &mut ViewBuilder<'_>,
) {
    let clamped_w = width_px.max(480.0);
    let clamped_h = height_px.max(300.0);
    let canvas_w = (clamped_w - 32.0).max(320.0);
    let canvas_h = (clamped_h - 84.0).max(180.0);
    let canvas_bounds = Rect::new(0.0, 0.0, canvas_w, canvas_h);

    let theme_id = match state.theme {
        ThemeKind::Dark => 0,
        ThemeKind::Light => 1,
        ThemeKind::HighContrast => 2,
    };
    let fingerprint = CacheFingerprint::from_input(CacheFingerprintInput {
        project_revision: state.project_revision,
        scroll_x: 0.0,
        scroll_y: 0.0,
        zoom: 1.0,
        width_px: canvas_w,
        height_px: canvas_h,
        scale_factor: state.scale_factor,
        theme_id,
        lod_tier: 0,
    });

    cache.resolve_frame(
        KEY_PREVIEW_CANVAS_ID,
        fingerprint,
        canvas_bounds,
        |bg| build_preview_static_background(canvas_w, canvas_h, bg),
        |geo| build_preview_static_geometry(canvas_w, canvas_h, geo),
        |dyn_layer| build_preview_dynamic_overlay(canvas_w, canvas_h, state, dyn_layer),
    );

    let commands = cache.compose_canvas_owned(KEY_PREVIEW_CANVAS_ID);
    let summary_text = cache.stats().format_status_summary();

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(clamped_w))
        .height(Dim::px(clamped_h))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(16.0, 12.0, 16.0, 12.0))
        .gap(10.0);

    view.container(
        ui_key!("render_layer_cache_preview_root"),
        root_desc,
        |root| {
            let header_desc = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .fill(Token::SURFACE_RAISED.raw())
                .padding(Edges::ltrb(12.0, 8.0, 12.0, 8.0))
                .gap(8.0);
            root.container(
                ui_key!("render_layer_cache_preview_header"),
                header_desc,
                |hdr| {
                    hdr.text(
                        ui_key!("render_layer_cache_preview_title"),
                        CACHE_PREVIEW_TITLE,
                        TextStyle::sized(15.0),
                    );
                    hdr.badge(
                        ui_key!("render_layer_cache_preview_bg_badge"),
                        BadgeDesc::label(LAYER_LABEL_STATIC_BACKGROUND),
                    );
                    hdr.badge(
                        ui_key!("render_layer_cache_preview_geo_badge"),
                        BadgeDesc::label(LAYER_LABEL_STATIC_GEOMETRY),
                    );
                    hdr.badge(
                        ui_key!("render_layer_cache_preview_dyn_badge"),
                        BadgeDesc::label(LAYER_LABEL_DYNAMIC_OVERLAY),
                    );
                    hdr.badge(
                        ui_key!("render_layer_cache_preview_stats"),
                        BadgeDesc::label(summary_text),
                    );
                },
            );

            root.canvas_draw_list(
                ui_key!("render_layer_cache_preview_canvas"),
                Some(Vec2::new(canvas_w, canvas_h)),
                commands,
            );
            root.declare_semantic(
                ui_key!("render_layer_cache_preview_canvas"),
                Role::Canvas,
                CACHE_PREVIEW_ACCESSIBLE_NAME,
            );
        },
    );
}

fn build_preview_static_background(width: f32, height: f32, out: &mut Vec<Draw2dCommand>) {
    out.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, width, height),
        radii: [6.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let ruler_h = 28.0;
    out.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, width, ruler_h),
        fill: Draw2dColor::Token(Token::HEADER_BG),
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let lane_count = 8;
    let lane_h = ((height - ruler_h) / lane_count as f32).max(16.0);
    for lane in 0..lane_count {
        let y = ruler_h + lane as f32 * lane_h;
        let fill = if lane % 2 == 0 {
            Token::SURFACE
        } else {
            Token::SURFACE_RAISED
        };
        out.push(Draw2dCommand::Rect {
            rect: Rect::new(1.0, y, (width - 2.0).max(1.0), lane_h),
            fill: Draw2dColor::Token(fill),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        out.push(Draw2dCommand::Line {
            start: Vec2::new(0.0, y),
            end: Vec2::new(width, y),
            color: Draw2dColor::Token(Token::DIVIDER),
            width: 1.0,
            opacity: 1.0,
        });
    }

    let bars = 16;
    let bar_w = width / bars as f32;
    for bar in 1..bars {
        let x = bar as f32 * bar_w;
        out.push(Draw2dCommand::Line {
            start: Vec2::new(x, 0.0),
            end: Vec2::new(x, height),
            color: Draw2dColor::Token(Token::GRID),
            width: 1.0,
            opacity: 0.75,
        });
    }
}

fn build_preview_static_geometry(width: f32, height: f32, out: &mut Vec<Draw2dCommand>) {
    let ruler_h = 28.0;
    let lane_count = 8;
    let lane_h = ((height - ruler_h) / lane_count as f32).max(16.0);
    let meter_gutter = 96.0;
    let track_span = (width - meter_gutter - 16.0).max(120.0);

    for lane in 0..lane_count {
        let y = ruler_h + lane as f32 * lane_h + 6.0;
        let clip_h = (lane_h - 12.0).max(8.0);
        for seg in 0..3 {
            let start_frac = ((lane * 3 + seg * 5) % 13) as f32 / 16.0;
            let seg_w = (track_span * 0.22).max(48.0);
            let x = 12.0 + start_frac * (track_span - seg_w).max(12.0);
            out.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(x, y, seg_w, clip_h),
                radii: [4.0; 4],
                fill: Draw2dColor::Token(Token::ACCENT_SOFT),
                stroke: Draw2dColor::Token(Token::PRIMARY),
                stroke_width: 1.0,
                opacity: 1.0,
            });
        }
    }
}

fn build_preview_dynamic_overlay(
    width: f32,
    height: f32,
    state: &LayerCachePreviewState,
    out: &mut Vec<Draw2dCommand>,
) {
    let ruler_h = 28.0;
    let meter_gutter = 96.0;
    let track_span = (width - meter_gutter - 16.0).max(120.0);
    let clamped_ratio = state.playhead_ratio.clamp(0.0, 1.0);
    let playhead_x = 12.0 + clamped_ratio * track_span;

    out.push(Draw2dCommand::Line {
        start: Vec2::new(playhead_x, 0.0),
        end: Vec2::new(playhead_x, height),
        color: Draw2dColor::Token(Token::WARNING),
        width: 2.0,
        opacity: 1.0,
    });

    let lane_count = state.meter_levels.len();
    let lane_h = ((height - ruler_h) / lane_count as f32).max(16.0);
    let meter_x = width - meter_gutter + 8.0;
    let meter_max_w = (meter_gutter - 20.0).max(24.0);

    for (lane, &level) in state.meter_levels.iter().enumerate() {
        let y = ruler_h + lane as f32 * lane_h + lane_h * 0.3;
        let bar_h = (lane_h * 0.4).max(6.0);
        let fill_w = meter_max_w * level.clamp(0.0, 1.0);
        let fill_token = if level > 0.8 {
            Token::ERROR
        } else if level > 0.65 {
            Token::WARNING
        } else {
            Token::PRIMARY
        };
        out.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(meter_x, y, meter_max_w, bar_h),
            radii: [2.0; 4],
            fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
            stroke: Draw2dColor::Token(Token::OUTLINE),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        if fill_w > 1.0 {
            out.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(meter_x, y, fill_w, bar_h),
                radii: [2.0; 4],
                fill: Draw2dColor::Token(fill_token),
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
    }
}
