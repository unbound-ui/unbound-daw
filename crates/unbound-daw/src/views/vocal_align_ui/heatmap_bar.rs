use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::vocal_align_ui::palette::VocalAlignPalette;

pub fn push_offset_heatmap_bar(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    offset_ms_bins: &[f32],
    palette: &VocalAlignPalette,
    max_bins: usize,
    primitive_budget_limit: usize,
) -> usize {
    if offset_ms_bins.is_empty()
        || max_bins == 0
        || rect.size.x <= 1.0
        || rect.size.y <= 1.0
        || cmds.len() >= primitive_budget_limit
    {
        return 0;
    }

    let available = primitive_budget_limit.saturating_sub(cmds.len());
    let target_bins = offset_ms_bins.len().min(max_bins).min(available);
    if target_bins == 0 {
        return 0;
    }

    let bin_w = rect.size.x / target_bins as f32;
    let mut emitted = 0_usize;

    for i in 0..target_bins {
        let start_idx = i * offset_ms_bins.len() / target_bins;
        let end_idx = ((i + 1) * offset_ms_bins.len() / target_bins).max(start_idx + 1);
        let mut worst_abs_ms = 0.0_f32;
        for &val in &offset_ms_bins[start_idx..end_idx.min(offset_ms_bins.len())] {
            if val.is_finite() {
                let abs_v = val.abs();
                if abs_v > worst_abs_ms {
                    worst_abs_ms = abs_v;
                }
            }
        }
        let color = palette.heatmap_color_for_offset_ms(worst_abs_ms);
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(
                rect.origin.x + bin_w * i as f32,
                rect.origin.y,
                (bin_w - 0.5).max(1.0),
                rect.size.y,
            ),
            fill: VocalAlignPalette::draw2d(color),
            stroke: VocalAlignPalette::draw2d(color),
            stroke_width: 0.0,
            opacity: 0.9,
        });
        emitted += 1;
    }

    emitted
}
