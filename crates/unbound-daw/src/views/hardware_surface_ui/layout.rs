use unbound_ui::math::Rect;

use crate::views::hardware_surface_ui::state::HARDWARE_SURFACE_STRIP_COUNT;

#[derive(Debug, Clone, PartialEq)]
pub struct HardwareSurfaceLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub tab_rects: [Rect; 3],
    pub heartbeat_badge_rect: Rect,
    pub bank_prev_rect: Rect,
    pub bank_next_rect: Rect,
    pub bank_readout_rect: Rect,
    pub scribble_rect: Rect,
    pub scribble_cell_rects: [Rect; HARDWARE_SURFACE_STRIP_COUNT],
    pub matrix_rect: Rect,
    pub strip_rects: [Rect; HARDWARE_SURFACE_STRIP_COUNT],
    pub fader_track_rects: [Rect; HARDWARE_SURFACE_STRIP_COUNT],
    pub calibration_card_rect: Rect,
    pub calibration_ruler_rect: Rect,
    pub calibration_start_rect: Rect,
    pub calibration_min_rect: Rect,
    pub calibration_unity_rect: Rect,
    pub calibration_max_rect: Rect,
    pub calibration_sweep_rect: Rect,
    pub dezipper_card_rect: Rect,
    pub smoothing_slider_rect: Rect,
    pub takeover_mode_rects: [Rect; 3],
    pub footer_rect: Rect,
}

impl HardwareSurfaceLayout {
    #[must_use]
    pub fn compute(viewport_w: f32, viewport_h: f32) -> Self {
        let w = if viewport_w.is_finite() {
            viewport_w.max(640.0)
        } else {
            1280.0
        };
        let h = if viewport_h.is_finite() {
            viewport_h.max(480.0)
        } else {
            720.0
        };
        let pad = 16.0;
        let gap = 10.0;
        let inner_w = (w - pad * 2.0).max(608.0);

        let root_rect = Rect::new(0.0, 0.0, w, h);
        let header_h = 54.0;
        let header_rect = Rect::new(pad, pad, inner_w, header_h);

        let tab_w = 96.0;
        let tab_h = 28.0;
        let tab_y = header_rect.origin.y + 13.0;
        let tab_start_x = header_rect.origin.x + 250.0;
        let tab_rects = [
            Rect::new(tab_start_x, tab_y, tab_w, tab_h),
            Rect::new(tab_start_x + tab_w + 6.0, tab_y, tab_w, tab_h),
            Rect::new(tab_start_x + (tab_w + 6.0) * 2.0, tab_y, tab_w, tab_h),
        ];

        let bank_next_rect = Rect::new(header_rect.origin.x + inner_w - 84.0, tab_y, 72.0, tab_h);
        let bank_readout_rect = Rect::new(bank_next_rect.origin.x - 102.0, tab_y, 96.0, tab_h);
        let bank_prev_rect = Rect::new(bank_readout_rect.origin.x - 78.0, tab_y, 72.0, tab_h);
        let heartbeat_badge_rect = Rect::new(bank_prev_rect.origin.x - 166.0, tab_y, 158.0, tab_h);

        let scribble_y = header_rect.origin.y + header_h + gap;
        let scribble_h = 68.0;
        let scribble_rect = Rect::new(pad, scribble_y, inner_w, scribble_h);

        let cell_gap = 8.0;
        let cell_area_x = scribble_rect.origin.x + 12.0;
        let cell_area_w = (scribble_rect.size.x - 24.0).max(400.0);
        let cell_w = ((cell_area_w - cell_gap * 7.0) / 8.0).max(40.0);
        let mut scribble_cell_rects = [Rect::ZERO; HARDWARE_SURFACE_STRIP_COUNT];
        for (i, slot) in scribble_cell_rects.iter_mut().enumerate() {
            *slot = Rect::new(
                cell_area_x + i as f32 * (cell_w + cell_gap),
                scribble_rect.origin.y + 22.0,
                cell_w,
                38.0,
            );
        }

        let footer_h = 28.0;
        let footer_rect = Rect::new(pad, h - pad - footer_h, inner_w, footer_h);

        let bottom_h = 152.0;
        let bottom_y = footer_rect.origin.y - gap - bottom_h;
        let cal_w = (inner_w * 0.62).max(360.0);
        let dez_x = pad + cal_w + gap;
        let dez_w = (inner_w - cal_w - gap).max(200.0);

        let calibration_card_rect = Rect::new(pad, bottom_y, cal_w, bottom_h);
        let calibration_ruler_rect = Rect::new(
            calibration_card_rect.origin.x + 16.0,
            calibration_card_rect.origin.y + 62.0,
            calibration_card_rect.size.x - 32.0,
            26.0,
        );

        let btn_y = calibration_card_rect.origin.y + 104.0;
        let btn_h = 30.0;
        let btn_gap = 8.0;
        let btn_w = ((calibration_card_rect.size.x - 32.0 - btn_gap * 4.0) / 5.0).max(60.0);
        let btn_x0 = calibration_card_rect.origin.x + 16.0;
        let calibration_start_rect = Rect::new(btn_x0, btn_y, btn_w, btn_h);
        let calibration_min_rect = Rect::new(btn_x0 + (btn_w + btn_gap), btn_y, btn_w, btn_h);
        let calibration_unity_rect =
            Rect::new(btn_x0 + (btn_w + btn_gap) * 2.0, btn_y, btn_w, btn_h);
        let calibration_max_rect = Rect::new(btn_x0 + (btn_w + btn_gap) * 3.0, btn_y, btn_w, btn_h);
        let calibration_sweep_rect =
            Rect::new(btn_x0 + (btn_w + btn_gap) * 4.0, btn_y, btn_w, btn_h);

        let dezipper_card_rect = Rect::new(dez_x, bottom_y, dez_w, bottom_h);
        let smoothing_slider_rect = Rect::new(
            dezipper_card_rect.origin.x + 16.0,
            dezipper_card_rect.origin.y + 60.0,
            dezipper_card_rect.size.x - 32.0,
            22.0,
        );
        let mode_btn_gap = 8.0;
        let mode_btn_w = ((dezipper_card_rect.size.x - 32.0 - mode_btn_gap * 2.0) / 3.0).max(48.0);
        let mode_btn_x0 = dezipper_card_rect.origin.x + 16.0;
        let mode_btn_y = dezipper_card_rect.origin.y + 104.0;
        let takeover_mode_rects = [
            Rect::new(mode_btn_x0, mode_btn_y, mode_btn_w, btn_h),
            Rect::new(
                mode_btn_x0 + (mode_btn_w + mode_btn_gap),
                mode_btn_y,
                mode_btn_w,
                btn_h,
            ),
            Rect::new(
                mode_btn_x0 + (mode_btn_w + mode_btn_gap) * 2.0,
                mode_btn_y,
                mode_btn_w,
                btn_h,
            ),
        ];

        let matrix_y = scribble_rect.origin.y + scribble_h + gap;
        let matrix_h = (bottom_y - gap - matrix_y).max(160.0);
        let matrix_rect = Rect::new(pad, matrix_y, inner_w, matrix_h);

        let mut strip_rects = [Rect::ZERO; HARDWARE_SURFACE_STRIP_COUNT];
        let mut fader_track_rects = [Rect::ZERO; HARDWARE_SURFACE_STRIP_COUNT];
        let strip_h = (matrix_h - 38.0).max(120.0);
        let strip_y = matrix_rect.origin.y + 28.0;
        for i in 0..HARDWARE_SURFACE_STRIP_COUNT {
            let sx = cell_area_x + i as f32 * (cell_w + cell_gap);
            let sr = Rect::new(sx, strip_y, cell_w, strip_h);
            strip_rects[i] = sr;
            let track_h = (strip_h - 92.0).max(48.0);
            fader_track_rects[i] = Rect::new(
                sr.origin.x + (sr.size.x - 18.0) * 0.5,
                sr.origin.y + 38.0,
                18.0,
                track_h,
            );
        }

        Self {
            root_rect,
            header_rect,
            tab_rects,
            heartbeat_badge_rect,
            bank_prev_rect,
            bank_next_rect,
            bank_readout_rect,
            scribble_rect,
            scribble_cell_rects,
            matrix_rect,
            strip_rects,
            fader_track_rects,
            calibration_card_rect,
            calibration_ruler_rect,
            calibration_start_rect,
            calibration_min_rect,
            calibration_unity_rect,
            calibration_max_rect,
            calibration_sweep_rect,
            dezipper_card_rect,
            smoothing_slider_rect,
            takeover_mode_rects,
            footer_rect,
        }
    }
}
