use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

pub const WATERFALL_DEFAULT_PRIMITIVE_BUDGET: usize = 96;

#[derive(Debug, Clone, PartialEq)]
pub struct WaterfallHoverReadout {
    pub norm_x: f32,
    pub norm_y: f32,
    pub label: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaterfallLodConfig {
    pub target_bands: usize,
    pub max_history_rows: usize,
    pub primitive_budget: usize,
    pub min_db: f32,
    pub max_db: f32,
}

impl Default for WaterfallLodConfig {
    fn default() -> Self {
        Self {
            target_bands: 24,
            max_history_rows: 16,
            primitive_budget: WATERFALL_DEFAULT_PRIMITIVE_BUDGET,
            min_db: -96.0,
            max_db: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaterfallBandCell {
    pub row_index: usize,
    pub band_index: usize,
    pub peak_db: f32,
    pub avg_db: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WaterfallLodMetrics {
    pub input_rows: usize,
    pub input_bins: usize,
    pub output_rows: usize,
    pub output_bands: usize,
    pub cell_commands: usize,
    pub protected_commands: usize,
    pub total_commands: usize,
}

#[derive(Debug, Clone)]
pub struct WaterfallLodOutput {
    pub commands: Vec<Draw2dCommand>,
    pub cells: Vec<WaterfallBandCell>,
    pub metrics: WaterfallLodMetrics,
}

pub struct WaterfallBandLod;

impl WaterfallBandLod {
    #[must_use]
    pub fn downsample_row_log_bands(
        bins: &[f32],
        target_bands: usize,
        min_db: f32,
    ) -> Vec<(f32, f32)> {
        if bins.is_empty() || target_bands == 0 {
            return Vec::new();
        }
        let bands = target_bands.min(bins.len()).max(1);
        let max_bin = (bins.len() - 1) as f32;
        let mut out = Vec::with_capacity(bands);

        for b in 0..bands {
            let t0 = b as f32 / bands as f32;
            let t1 = (b + 1) as f32 / bands as f32;
            let idx0 = ((max_bin + 1.0).powf(t0) - 1.0).floor().max(0.0) as usize;
            let idx1 = (((max_bin + 1.0).powf(t1) - 1.0).ceil() as usize)
                .max(idx0 + 1)
                .min(bins.len());

            let mut peak = min_db;
            let mut sum = 0.0_f32;
            let mut count = 0_usize;
            for &val in &bins[idx0..idx1] {
                if val.is_finite() {
                    if val > peak {
                        peak = val;
                    }
                    sum += val;
                    count += 1;
                }
            }
            let avg = if count > 0 {
                sum / count as f32
            } else {
                min_db
            };
            out.push((peak, avg));
        }
        out
    }

    #[must_use]
    pub fn build_draw_commands(
        plot_rect: Rect,
        history_rows: &[Vec<f32>],
        live_spectrum_db: &[f32],
        peak_hold_db: Option<&[f32]>,
        hover: Option<&WaterfallHoverReadout>,
        config: &WaterfallLodConfig,
    ) -> WaterfallLodOutput {
        let protected_slots = compute_protected_slots(live_spectrum_db, peak_hold_db, hover);
        let effective_budget = config.primitive_budget.max(protected_slots);
        let content_budget = effective_budget.saturating_sub(protected_slots);
        let mut cmds = Vec::with_capacity(effective_budget);

        if cmds.len() < content_budget {
            cmds.push(Draw2dCommand::RoundedRect {
                rect: plot_rect,
                radii: [4.0; 4],
                fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
                stroke: Draw2dColor::Token(Token::OUTLINE),
                stroke_width: 1.0,
                opacity: 1.0,
            });
        }

        let input_rows = history_rows.len();
        let input_bins = history_rows
            .first()
            .map_or(live_spectrum_db.len(), Vec::len);
        let cell_budget = content_budget.saturating_sub(cmds.len());

        let (output_rows, output_bands) = plan_waterfall_grid(
            input_rows,
            config.max_history_rows,
            config.target_bands,
            cell_budget,
        );

        let mut cells = Vec::with_capacity(output_rows * output_bands);
        let cell_start = cmds.len();
        let db_span = (config.max_db - config.min_db).max(1.0);

        if output_rows > 0 && output_bands > 0 && plot_rect.size.x > 2.0 && plot_rect.size.y > 2.0 {
            let row_h = (plot_rect.size.y / output_rows as f32).max(1.0);
            let band_w = (plot_rect.size.x / output_bands as f32).max(1.0);

            for r in 0..output_rows {
                let src_row_idx = r * input_rows / output_rows;
                let downsampled = Self::downsample_row_log_bands(
                    &history_rows[src_row_idx],
                    output_bands,
                    config.min_db,
                );
                for (b, &(peak_db, avg_db)) in downsampled.iter().enumerate() {
                    if cmds.len() >= content_budget {
                        break;
                    }
                    cells.push(WaterfallBandCell {
                        row_index: r,
                        band_index: b,
                        peak_db,
                        avg_db,
                    });
                    let norm = ((peak_db - config.min_db) / db_span).clamp(0.0, 1.0);
                    let token = if norm >= 0.8 {
                        Token::ERROR
                    } else if norm >= 0.55 {
                        Token::WARNING
                    } else if norm >= 0.3 {
                        Token::PRIMARY
                    } else {
                        Token::SURFACE_RAISED
                    };
                    cmds.push(Draw2dCommand::Rect {
                        rect: Rect::new(
                            plot_rect.origin.x + b as f32 * band_w,
                            plot_rect.origin.y + r as f32 * row_h,
                            band_w,
                            row_h,
                        ),
                        fill: Draw2dColor::Token(token),
                        stroke: Draw2dColor::Token(Token::NONE),
                        stroke_width: 0.0,
                        opacity: 0.25 + norm * 0.65,
                    });
                }
            }
        }
        let cell_commands = cmds.len().saturating_sub(cell_start);

        let protected_start = cmds.len();
        push_protected_spectrum_and_hover(
            &mut cmds,
            plot_rect,
            live_spectrum_db,
            peak_hold_db,
            hover,
            config,
        );
        let protected_commands = cmds.len().saturating_sub(protected_start);

        let metrics = WaterfallLodMetrics {
            input_rows,
            input_bins,
            output_rows,
            output_bands,
            cell_commands,
            protected_commands,
            total_commands: cmds.len(),
        };

        WaterfallLodOutput {
            commands: cmds,
            cells,
            metrics,
        }
    }
}

fn compute_protected_slots(
    live_spectrum_db: &[f32],
    peak_hold_db: Option<&[f32]>,
    hover: Option<&WaterfallHoverReadout>,
) -> usize {
    let mut slots = 0_usize;
    if live_spectrum_db.len() >= 2 {
        slots += 1;
    }
    if peak_hold_db.is_some_and(|p| p.len() >= 2) {
        slots += 1;
    }
    if hover.is_some() {
        slots += 5;
    }
    slots
}

fn plan_waterfall_grid(
    input_rows: usize,
    max_history_rows: usize,
    target_bands: usize,
    cell_budget: usize,
) -> (usize, usize) {
    if input_rows == 0 || max_history_rows == 0 || target_bands == 0 || cell_budget == 0 {
        return (0, 0);
    }
    let mut rows = input_rows.min(max_history_rows).max(1);
    let mut bands = target_bands.max(1);
    while rows.saturating_mul(bands) > cell_budget {
        if rows > bands && rows > 1 {
            rows -= 1;
        } else if bands > 4 {
            bands -= 1;
        } else if rows > 1 {
            rows -= 1;
        } else {
            bands = cell_budget.max(1);
            break;
        }
    }
    (rows, bands)
}

fn build_spectrum_polyline(
    plot_rect: Rect,
    bins: &[f32],
    target_bands: usize,
    min_db: f32,
    max_db: f32,
) -> Vec<Vec2> {
    let sampled = WaterfallBandLod::downsample_row_log_bands(bins, target_bands.max(2), min_db);
    let count = sampled.len();
    if count < 2 {
        return Vec::new();
    }
    let db_span = (max_db - min_db).max(1.0);
    let mut pts = Vec::with_capacity(count);
    for (idx, &(peak_db, _)) in sampled.iter().enumerate() {
        let frac = idx as f32 / (count - 1) as f32;
        let norm = ((peak_db - min_db) / db_span).clamp(0.0, 1.0);
        let x = plot_rect.origin.x + frac * plot_rect.size.x;
        let y = plot_rect.origin.y + (1.0 - norm) * plot_rect.size.y;
        pts.push(Vec2::new(x, y));
    }
    pts
}

fn push_protected_spectrum_and_hover(
    cmds: &mut Vec<Draw2dCommand>,
    plot_rect: Rect,
    live_spectrum_db: &[f32],
    peak_hold_db: Option<&[f32]>,
    hover: Option<&WaterfallHoverReadout>,
    config: &WaterfallLodConfig,
) {
    if let Some(peak_bins) = peak_hold_db {
        let peak_pts = build_spectrum_polyline(
            plot_rect,
            peak_bins,
            config.target_bands.max(16),
            config.min_db,
            config.max_db,
        );
        if peak_pts.len() >= 2 {
            cmds.push(Draw2dCommand::Polyline {
                points: peak_pts,
                color: Draw2dColor::Token(Token::WARNING),
                width: 1.25,
                closed: false,
                opacity: 0.88,
            });
        }
    }

    let live_pts = build_spectrum_polyline(
        plot_rect,
        live_spectrum_db,
        config.target_bands.max(16),
        config.min_db,
        config.max_db,
    );
    if live_pts.len() >= 2 {
        cmds.push(Draw2dCommand::Polyline {
            points: live_pts,
            color: Draw2dColor::Token(Token::PRIMARY),
            width: 2.0,
            closed: false,
            opacity: 0.98,
        });
    }

    if let Some(cursor) = hover {
        let nx = if cursor.norm_x.is_finite() {
            cursor.norm_x.clamp(0.0, 1.0)
        } else {
            0.5
        };
        let ny = if cursor.norm_y.is_finite() {
            cursor.norm_y.clamp(0.0, 1.0)
        } else {
            0.5
        };
        let cx = plot_rect.origin.x + nx * plot_rect.size.x;
        let cy = plot_rect.origin.y + ny * plot_rect.size.y;

        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(cx, plot_rect.origin.y),
            end: Vec2::new(cx, plot_rect.origin.y + plot_rect.size.y),
            color: Draw2dColor::Token(Token::OUTLINE_STRONG),
            width: 1.0,
            opacity: 0.85,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot_rect.origin.x, cy),
            end: Vec2::new(plot_rect.origin.x + plot_rect.size.x, cy),
            color: Draw2dColor::Token(Token::OUTLINE_STRONG),
            width: 1.0,
            opacity: 0.85,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, cy),
            radius: 3.5,
            fill: Draw2dColor::Token(Token::PRIMARY),
            stroke: Draw2dColor::Token(Token::ON_SURFACE),
            stroke_width: 1.2,
            opacity: 1.0,
        });

        let box_w = 132.0_f32.min(plot_rect.size.x.max(24.0));
        let box_x = (cx + 8.0)
            .min(plot_rect.origin.x + plot_rect.size.x - box_w)
            .max(plot_rect.origin.x);
        let box_y = (cy - 22.0).max(plot_rect.origin.y + 2.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(box_x, box_y, box_w, 18.0),
            radii: [4.0; 4],
            fill: Draw2dColor::Token(Token::SURFACE_RAISED),
            stroke: Draw2dColor::Token(Token::PRIMARY),
            stroke_width: 1.0,
            opacity: 0.94,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(box_x + 4.0, box_y + 2.0, (box_w - 8.0).max(8.0), 14.0),
            cursor.label.clone(),
            10.0,
            Draw2dColor::Token(Token::ON_SURFACE),
        ));
    }
}
