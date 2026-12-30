use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::studio_theme::ssot::DawThemeId;

use super::copy::{copy_text, format_scene_label, format_track_label, state_label};
use super::model::{
    SCENE_GRID_MAX_DRAW_PRIMITIVES, SCENE_GRID_VISIBLE_SCENE_CAP, SCENE_GRID_VISIBLE_TRACK_CAP,
    SceneGridRenderReport, SceneGridSnapshot, SceneGridUiError, canonical_state_key,
    clamp_countdown,
};
use super::theme::SceneGridThemeTokens;

struct ReportCounters {
    rect_count: usize,
    text_count: usize,
    progress_count: usize,
    theme_token_refs: usize,
}

impl ReportCounters {
    fn new() -> Self {
        Self {
            rect_count: 0,
            text_count: 0,
            progress_count: 0,
            theme_token_refs: 0,
        }
    }

    fn record_rect(&mut self, token_refs: usize) {
        self.rect_count = self.rect_count.saturating_add(1);
        self.theme_token_refs = self.theme_token_refs.saturating_add(token_refs);
    }

    fn record_text(&mut self) {
        self.text_count = self.text_count.saturating_add(1);
        self.theme_token_refs = self.theme_token_refs.saturating_add(1);
    }

    fn record_progress(&mut self, token_refs: usize) {
        self.progress_count = self.progress_count.saturating_add(1);
        self.theme_token_refs = self.theme_token_refs.saturating_add(token_refs);
    }

    fn finish(self, primitive_count: usize, rgba_literal_count: usize) -> SceneGridRenderReport {
        SceneGridRenderReport {
            primitive_count,
            rect_count: self.rect_count,
            text_count: self.text_count,
            progress_count: self.progress_count,
            theme_token_refs: self.theme_token_refs,
            rgba_literal_count,
        }
    }
}

pub fn build_scene_grid_draw_commands(
    snapshot: &SceneGridSnapshot,
    viewport_w: u32,
    viewport_h: u32,
    theme_id: DawThemeId,
) -> Result<(Vec<Draw2dCommand>, SceneGridRenderReport), SceneGridUiError> {
    if viewport_w == 0 || viewport_h == 0 {
        return Err(SceneGridUiError::InvalidViewport {
            width: viewport_w,
            height: viewport_h,
        });
    }

    if snapshot.cells.len() > SCENE_GRID_MAX_DRAW_PRIMITIVES {
        return Err(SceneGridUiError::PrimitiveBudgetExceeded {
            count: snapshot.cells.len(),
            limit: SCENE_GRID_MAX_DRAW_PRIMITIVES,
        });
    }

    let theme = SceneGridThemeTokens::for_theme(theme_id);
    let width = viewport_w as f32;
    let height = viewport_h as f32;
    let header_h = 36.0_f32.min(height * 0.25).max(16.0);
    let scene_col_w = 88.0_f32.min(width * 0.22).max(32.0);
    let track_hdr_h = 32.0_f32.min((height - header_h) * 0.2).max(14.0);

    let visible_tracks = snapshot.track_count.min(SCENE_GRID_VISIBLE_TRACK_CAP);
    let visible_scenes = snapshot.scene_count.min(SCENE_GRID_VISIBLE_SCENE_CAP);
    let body_w = (width - scene_col_w).max(1.0);
    let body_h = (height - header_h - track_hdr_h).max(1.0);
    let cell_w = if visible_tracks > 0 {
        body_w / visible_tracks as f32
    } else {
        body_w
    };
    let cell_h = if visible_scenes > 0 {
        body_h / visible_scenes as f32
    } else {
        body_h
    };

    let mut cmds = Vec::with_capacity(
        4 + visible_tracks.saturating_mul(5)
            + visible_scenes.saturating_mul(2)
            + snapshot
                .cells
                .len()
                .min(visible_tracks.saturating_mul(visible_scenes))
                .saturating_mul(4),
    );
    let mut counters = ReportCounters::new();

    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, width, height),
        fill: theme.panel_fill,
        stroke: theme.border_default,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    counters.record_rect(2);

    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, width, header_h),
        fill: theme.header_fill,
        stroke: theme.border_none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    counters.record_rect(2);

    cmds.push(Draw2dCommand::text(
        Rect::new(
            10.0,
            6.0,
            (width * 0.55).max(1.0),
            (header_h - 10.0).max(8.0),
        ),
        copy_text(snapshot.title_key),
        14.0,
        theme.text_primary,
    ));
    counters.record_text();

    cmds.push(Draw2dCommand::text(
        Rect::new(
            (width - 96.0).max(10.0),
            6.0,
            86.0_f32.min(width),
            (header_h - 10.0).max(8.0),
        ),
        copy_text("stop_all"),
        12.0,
        theme.text_primary,
    ));
    counters.record_text();

    for track_idx in 0..visible_tracks {
        let tx = scene_col_w + track_idx as f32 * cell_w;
        let ty = header_h;
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(
                tx + 1.0,
                ty + 1.0,
                (cell_w - 2.0).max(1.0),
                (track_hdr_h - 2.0).max(1.0),
            ),
            fill: theme.track_header_fill,
            stroke: theme.border_none,
            stroke_width: 0.0,
            opacity: 1.0,
        });
        counters.record_rect(2);

        cmds.push(Draw2dCommand::text(
            Rect::new(tx + 4.0, ty + 3.0, (cell_w - 8.0).max(1.0), 14.0),
            format_track_label(track_idx),
            11.0,
            theme.text_primary,
        ));
        counters.record_text();

        let armed = snapshot
            .armed_tracks
            .get(track_idx)
            .copied()
            .unwrap_or(false);
        let muted = snapshot
            .muted_tracks
            .get(track_idx)
            .copied()
            .unwrap_or(false);
        let soloed = snapshot
            .soloed_tracks
            .get(track_idx)
            .copied()
            .unwrap_or(false);

        let ind_w = ((cell_w - 10.0) / 3.0).max(4.0);
        let ind_y = ty + (track_hdr_h - 7.0).max(2.0);
        let indicators = [
            (armed, theme.track_armed),
            (muted, theme.track_muted),
            (soloed, theme.track_soloed),
        ];
        for (slot_idx, (enabled, active_color)) in indicators.into_iter().enumerate() {
            let ix = tx + 4.0 + slot_idx as f32 * (ind_w + 1.0);
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(ix, ind_y, ind_w, 4.0),
                fill: if enabled {
                    active_color
                } else {
                    theme.indicator_inactive
                },
                stroke: theme.border_none,
                stroke_width: 0.0,
                opacity: 1.0,
            });
            counters.record_rect(2);
        }
    }

    for scene_idx in 0..visible_scenes {
        let sy = header_h + track_hdr_h + scene_idx as f32 * cell_h;
        let is_active = snapshot.active_scene_index == Some(scene_idx);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                2.0,
                sy + 1.0,
                (scene_col_w - 4.0).max(1.0),
                (cell_h - 2.0).max(1.0),
            ),
            radii: [4.0; 4],
            fill: if is_active {
                theme.scene_active_fill
            } else {
                theme.scene_header_fill
            },
            stroke: if is_active {
                theme.border_active
            } else {
                theme.border_none
            },
            stroke_width: if is_active { 1.0 } else { 0.0 },
            opacity: 1.0,
        });
        counters.record_rect(2);

        cmds.push(Draw2dCommand::text(
            Rect::new(
                6.0,
                sy + 4.0,
                (scene_col_w - 12.0).max(1.0),
                (cell_h - 6.0).max(8.0),
            ),
            format_scene_label(scene_idx),
            11.0,
            if is_active {
                theme.text_on_primary
            } else {
                theme.text_primary
            },
        ));
        counters.record_text();
    }

    for cell in &snapshot.cells {
        if cell.track_index >= visible_tracks || cell.scene_index >= visible_scenes {
            continue;
        }
        let cx = scene_col_w + cell.track_index as f32 * cell_w + 1.0;
        let cy = header_h + track_hdr_h + cell.scene_index as f32 * cell_h + 1.0;
        let cw = (cell_w - 2.0).max(1.0);
        let ch = (cell_h - 2.0).max(1.0);
        let canonical_key = canonical_state_key(cell.state_key);
        let countdown = clamp_countdown(cell.countdown_0_to_1);
        let is_highlighted = cell.active || cell.queued;

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(cx, cy, cw, ch),
            radii: [4.0; 4],
            fill: theme.fill_for_state(canonical_key),
            stroke: if is_highlighted {
                theme.border_active
            } else {
                theme.border_default
            },
            stroke_width: 1.0,
            opacity: 1.0,
        });
        counters.record_rect(2);

        let text_value = if cell.label.is_empty() {
            state_label(canonical_key)
        } else {
            cell.label.as_str()
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(
                cx + 4.0,
                cy + 3.0,
                (cw - 8.0).max(1.0),
                (ch - 10.0).max(8.0),
            ),
            text_value,
            11.0,
            if canonical_key == "state_recording" || canonical_key == "state_overdub" {
                theme.text_on_primary
            } else {
                theme.text_primary
            },
        ));
        counters.record_text();

        if countdown > 0.0 || cell.queued {
            let bar_y = cy + (ch - 5.0).max(2.0);
            let bar_w = (cw - 6.0).max(1.0);
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(cx + 3.0, bar_y, bar_w, 3.0),
                fill: theme.progress_track,
                stroke: theme.border_none,
                stroke_width: 0.0,
                opacity: 1.0,
            });
            counters.record_progress(2);

            let fill_ratio = if countdown > 0.0 { countdown } else { 0.0 };
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(cx + 3.0, bar_y, (bar_w * fill_ratio).max(0.0), 3.0),
                fill: theme.progress_for_state(canonical_key),
                stroke: theme.border_none,
                stroke_width: 0.0,
                opacity: 1.0,
            });
            counters.record_progress(2);
        }
    }

    let primitive_count = cmds.len();
    if primitive_count > SCENE_GRID_MAX_DRAW_PRIMITIVES {
        return Err(SceneGridUiError::PrimitiveBudgetExceeded {
            count: primitive_count,
            limit: SCENE_GRID_MAX_DRAW_PRIMITIVES,
        });
    }

    let report = counters.finish(primitive_count, theme.rgba_literal_count);
    Ok((cmds, report))
}

pub fn render_scene_grid_metrics(
    snapshot: &SceneGridSnapshot,
    viewport_w: u32,
    viewport_h: u32,
) -> Result<SceneGridRenderReport, SceneGridUiError> {
    let (_cmds, report) =
        build_scene_grid_draw_commands(snapshot, viewport_w, viewport_h, DawThemeId::Dark)?;
    Ok(report)
}
