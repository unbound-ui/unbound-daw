use unbound_ui::math::{Rect, Vec2};

use crate::views::drum_pad_slicer_ui::state::{BANK_COUNT, PADS_PER_BANK};

#[derive(Debug, Clone, PartialEq)]
pub struct DrumPadSlicerLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub bank_rects: [Rect; BANK_COUNT],
    pub pads_panel_rect: Rect,
    pub pad_rects: [Rect; PADS_PER_BANK],
    pub slicer_panel_rect: Rect,
    pub waveform_plot_rect: Rect,
    pub auto_slice_btn_rect: Rect,
    pub map_pads_btn_rect: Rect,
    pub export_midi_btn_rect: Rect,
    pub params_panel_rect: Rect,
    pub mute_btn_rect: Rect,
    pub solo_btn_rect: Rect,
    pub choke_btn_rect: Rect,
    pub round_robin_btn_rect: Rect,
    pub pitch_card_rect: Rect,
    pub decay_card_rect: Rect,
    pub transient_card_rect: Rect,
}

impl DrumPadSlicerLayout {
    #[must_use]
    pub fn compute(viewport_size: Vec2) -> Self {
        let width = viewport_size.x.max(640.0);
        let height = viewport_size.y.max(460.0);
        let pad = 14.0;
        let gap = 12.0;

        let root_rect = Rect::new(0.0, 0.0, width, height);
        let header_h = 54.0;
        let header_rect = Rect::new(pad, pad, width - pad * 2.0, header_h);

        let bank_w = 64.0;
        let bank_h = 28.0;
        let bank_gap = 6.0;
        let bank_total_w = bank_w * (BANK_COUNT as f32) + bank_gap * ((BANK_COUNT - 1) as f32);
        let bank_start_x = header_rect.origin.x + header_rect.size.x - bank_total_w - 14.0;
        let bank_y = header_rect.origin.y + (header_h - bank_h) * 0.5;
        let mut bank_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); BANK_COUNT];
        for (i, slot) in bank_rects.iter_mut().enumerate() {
            let x = bank_start_x + (i as f32) * (bank_w + bank_gap);
            *slot = Rect::new(x, bank_y, bank_w, bank_h);
        }

        let params_h = 92.0;
        let body_y = header_rect.origin.y + header_rect.size.y + gap;
        let body_h = (height - body_y - pad - params_h - gap).max(200.0);
        let inner_w = width - pad * 2.0;

        let pads_w = ((inner_w - gap) * 0.44).clamp(280.0, 560.0);
        let slicer_w = (inner_w - gap - pads_w).max(280.0);

        let pads_panel_rect = Rect::new(pad, body_y, pads_w, body_h);
        let slicer_panel_rect = Rect::new(pad + pads_w + gap, body_y, slicer_w, body_h);

        let grid_x = pads_panel_rect.origin.x + 12.0;
        let grid_y = pads_panel_rect.origin.y + 38.0;
        let grid_w = (pads_panel_rect.size.x - 24.0).max(160.0);
        let grid_h = (pads_panel_rect.size.y - 50.0).max(160.0);
        let cell_gap = 8.0;
        let cell_w = (grid_w - cell_gap * 3.0) / 4.0;
        let cell_h = (grid_h - cell_gap * 3.0) / 4.0;
        let mut pad_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); PADS_PER_BANK];
        for (i, slot) in pad_rects.iter_mut().enumerate() {
            let row = i / 4;
            let col = i % 4;
            let x = grid_x + (col as f32) * (cell_w + cell_gap);
            let y = grid_y + (row as f32) * (cell_h + cell_gap);
            *slot = Rect::new(x, y, cell_w, cell_h);
        }

        let toolbar_h = 34.0;
        let btn_h = 26.0;
        let btn_y = slicer_panel_rect.origin.y + slicer_panel_rect.size.y - toolbar_h - 6.0;
        let btn_gap = 8.0;
        let avail_btn_w = (slicer_panel_rect.size.x - 24.0 - btn_gap * 2.0).max(180.0);
        let btn_w = avail_btn_w / 3.0;
        let auto_slice_btn_rect = Rect::new(slicer_panel_rect.origin.x + 12.0, btn_y, btn_w, btn_h);
        let map_pads_btn_rect = Rect::new(
            auto_slice_btn_rect.origin.x + btn_w + btn_gap,
            btn_y,
            btn_w,
            btn_h,
        );
        let export_midi_btn_rect = Rect::new(
            map_pads_btn_rect.origin.x + btn_w + btn_gap,
            btn_y,
            btn_w,
            btn_h,
        );

        let plot_y = slicer_panel_rect.origin.y + 42.0;
        let plot_h = (btn_y - plot_y - 12.0).max(80.0);
        let waveform_plot_rect = Rect::new(
            slicer_panel_rect.origin.x + 12.0,
            plot_y,
            (slicer_panel_rect.size.x - 24.0).max(180.0),
            plot_h,
        );

        let params_y = body_y + body_h + gap;
        let params_panel_rect = Rect::new(pad, params_y, inner_w, params_h);

        let p_gap = 8.0;
        let p_x = params_panel_rect.origin.x + 12.0;
        let p_y = params_panel_rect.origin.y + 34.0;
        let p_h = 46.0;
        let toggle_w = 64.0;
        let card_count = 5.0;
        let cards_avail =
            (params_panel_rect.size.x - 24.0 - toggle_w * 2.0 - p_gap * 6.0).max(200.0);
        let card_w = cards_avail / card_count;

        let pitch_card_rect = Rect::new(p_x, p_y, card_w, p_h);
        let decay_card_rect = Rect::new(p_x + (card_w + p_gap), p_y, card_w, p_h);
        let transient_card_rect = Rect::new(p_x + (card_w + p_gap) * 2.0, p_y, card_w, p_h);
        let choke_btn_rect = Rect::new(p_x + (card_w + p_gap) * 3.0, p_y, card_w, p_h);
        let round_robin_btn_rect = Rect::new(p_x + (card_w + p_gap) * 4.0, p_y, card_w, p_h);
        let mute_btn_rect = Rect::new(p_x + (card_w + p_gap) * 5.0, p_y, toggle_w, p_h);
        let solo_btn_rect = Rect::new(
            mute_btn_rect.origin.x + toggle_w + p_gap,
            p_y,
            toggle_w,
            p_h,
        );

        Self {
            root_rect,
            header_rect,
            bank_rects,
            pads_panel_rect,
            pad_rects,
            slicer_panel_rect,
            waveform_plot_rect,
            auto_slice_btn_rect,
            map_pads_btn_rect,
            export_midi_btn_rect,
            params_panel_rect,
            mute_btn_rect,
            solo_btn_rect,
            choke_btn_rect,
            round_robin_btn_rect,
            pitch_card_rect,
            decay_card_rect,
            transient_card_rect,
        }
    }

    #[must_use]
    pub fn slice_x(&self, position_norm: f32) -> f32 {
        let clamped = position_norm.clamp(0.0, 1.0);
        self.waveform_plot_rect.origin.x + clamped * self.waveform_plot_rect.size.x
    }

    #[must_use]
    pub fn x_to_slice_norm(&self, x: f32) -> f32 {
        let w = self.waveform_plot_rect.size.x.max(1.0);
        ((x - self.waveform_plot_rect.origin.x) / w).clamp(0.02, 0.98)
    }

    #[must_use]
    pub fn slice_handle_rect(&self, position_norm: f32) -> Rect {
        let sx = self.slice_x(position_norm);
        Rect::new(sx - 8.0, self.waveform_plot_rect.origin.y, 16.0, 22.0)
    }
}

#[must_use]
pub fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}
