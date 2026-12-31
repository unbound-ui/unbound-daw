use crate::views::motorized_fader_bank_ui::copy::{
    COPY_PROTOCOL_DEFAULT, COPY_TRACK_BASS, COPY_TRACK_CHOIR, COPY_TRACK_GUITAR, COPY_TRACK_KEYS,
    COPY_TRACK_KICK, COPY_TRACK_MASTER, COPY_TRACK_SNARE, COPY_TRACK_VOCAL,
};

pub const FADER_BANK_PRIMITIVE_BUDGET: usize = 1150;
pub const FADER_BANK_STRIP_COUNT: usize = 8;
pub const FADER_14BIT_MAX: u16 = 16_383;
pub const VPOT_LED_COUNT: usize = 11;
pub const FADER_SCALE_TICK_COUNT: usize = 5;

pub(crate) const CHROME_PRIMITIVE_COUNT: usize = 7;
pub(crate) const STRIP_BASE_PRIMITIVE_COUNT: usize = 33;
pub(crate) const STRIP_GHOST_PRIMITIVE_COUNT: usize = 1;
pub(crate) const STRIP_BADGE_PRIMITIVE_COUNT: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FaderStripViewItem {
    pub strip_index: u8,
    pub track_label_zh: &'static str,
    pub fader_14bit: u16,
    pub target_14bit: u16,
    pub vpot_value_0_to_11: u8,
    pub mute: bool,
    pub solo: bool,
    pub rec_arm: bool,
    pub selected: bool,
    pub touch_locked: bool,
    pub feedback_pending: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FaderBankViewState {
    pub bank_offset: u16,
    pub protocol_label_zh: &'static str,
    pub strips: [FaderStripViewItem; 8],
    pub show_target_ghost: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FaderBankDrawBudget {
    pub max_primitives: usize,
    pub estimated_primitives: usize,
}

impl FaderBankDrawBudget {
    #[must_use]
    pub const fn is_within_budget(self) -> bool {
        self.estimated_primitives <= self.max_primitives
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FaderBankRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub strip_index: u8,
    pub kind: FaderBankHitKind,
}

impl FaderBankRect {
    #[must_use]
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaderBankHitKind {
    ScribbleStrip,
    VPotRing,
    FaderTrack,
    MuteButton,
    SoloButton,
    RecArmButton,
    SelectButton,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct StripSlotGeometry {
    pub outer: (f32, f32, f32, f32),
    pub scribble: (f32, f32, f32, f32),
    pub vpot_center: (f32, f32),
    pub vpot_radius: f32,
    pub vpot_box: (f32, f32, f32, f32),
    pub badge: (f32, f32, f32, f32),
    pub fader_track: (f32, f32, f32, f32),
    pub mute_btn: (f32, f32, f32, f32),
    pub solo_btn: (f32, f32, f32, f32),
    pub rec_arm_btn: (f32, f32, f32, f32),
    pub select_btn: (f32, f32, f32, f32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct BankPanelGeometry {
    pub bounds: (f32, f32, f32, f32),
    pub header: (f32, f32, f32, f32),
    pub footer: (f32, f32, f32, f32),
    pub strips: [StripSlotGeometry; FADER_BANK_STRIP_COUNT],
}

#[must_use]
pub fn default_demo_state() -> FaderBankViewState {
    let labels = [
        COPY_TRACK_KICK,
        COPY_TRACK_SNARE,
        COPY_TRACK_BASS,
        COPY_TRACK_KEYS,
        COPY_TRACK_GUITAR,
        COPY_TRACK_VOCAL,
        COPY_TRACK_CHOIR,
        COPY_TRACK_MASTER,
    ];
    let faders: [u16; 8] = [
        12_400, 11_800, 10_950, 9_600, 10_240, 13_100, 8_900, 12_288,
    ];
    let targets: [u16; 8] = [
        12_800, 11_800, 11_600, 9_600, 10_240, 12_100, 9_400, 12_288,
    ];
    let vpots: [u8; 8] = [6, 5, 6, 4, 8, 6, 9, 6];
    let mut strips = [FaderStripViewItem {
        strip_index: 0,
        track_label_zh: COPY_TRACK_KICK,
        fader_14bit: 12_288,
        target_14bit: 12_288,
        vpot_value_0_to_11: 6,
        mute: false,
        solo: false,
        rec_arm: false,
        selected: false,
        touch_locked: false,
        feedback_pending: false,
    }; 8];

    let mut idx = 0usize;
    while idx < FADER_BANK_STRIP_COUNT {
        strips[idx] = FaderStripViewItem {
            strip_index: idx as u8,
            track_label_zh: labels[idx],
            fader_14bit: faders[idx],
            target_14bit: targets[idx],
            vpot_value_0_to_11: vpots[idx],
            mute: idx == 3,
            solo: idx == 5,
            rec_arm: idx == 5,
            selected: idx == 5,
            touch_locked: idx == 5,
            feedback_pending: idx == 0 || idx == 2 || idx == 6,
        };
        idx += 1;
    }

    FaderBankViewState {
        bank_offset: 0,
        protocol_label_zh: COPY_PROTOCOL_DEFAULT,
        strips,
        show_target_ghost: true,
    }
}

#[must_use]
pub fn fader_14bit_to_norm(value: u16) -> f32 {
    (value.min(FADER_14BIT_MAX) as f32) / (FADER_14BIT_MAX as f32)
}

#[must_use]
pub fn fader_norm_to_14bit(norm: f32) -> u16 {
    let clamped = if norm.is_finite() {
        norm.clamp(0.0, 1.0)
    } else {
        0.0
    };
    (clamped * (FADER_14BIT_MAX as f32)).round() as u16
}

#[must_use]
pub fn estimate_fader_bank_primitives(state: &FaderBankViewState) -> FaderBankDrawBudget {
    let mut estimated = CHROME_PRIMITIVE_COUNT;
    for strip in &state.strips {
        estimated += STRIP_BASE_PRIMITIVE_COUNT;
        if state.show_target_ghost {
            estimated += STRIP_GHOST_PRIMITIVE_COUNT;
        }
        if strip.touch_locked || strip.feedback_pending {
            estimated += STRIP_BADGE_PRIMITIVE_COUNT;
        }
    }
    FaderBankDrawBudget {
        max_primitives: FADER_BANK_PRIMITIVE_BUDGET,
        estimated_primitives: estimated,
    }
}

#[must_use]
pub(crate) fn compute_bank_geometry(bounds: (f32, f32, f32, f32)) -> BankPanelGeometry {
    let bx = if bounds.0.is_finite() { bounds.0 } else { 0.0 };
    let by = if bounds.1.is_finite() { bounds.1 } else { 0.0 };
    let bw = if bounds.2.is_finite() && bounds.2 > 64.0 {
        bounds.2
    } else {
        64.0
    };
    let bh = if bounds.3.is_finite() && bounds.3 > 160.0 {
        bounds.3
    } else {
        160.0
    };

    let pad = 8.0_f32.min(bw * 0.02);
    let header_h = (bh * 0.11).clamp(28.0, 42.0);
    let footer_h = (bh * 0.07).clamp(20.0, 28.0);
    let gap = 6.0_f32.min(bw * 0.01);

    let header = (bx + pad, by + pad, (bw - pad * 2.0).max(16.0), header_h);
    let footer = (
        bx + pad,
        by + bh - pad - footer_h,
        (bw - pad * 2.0).max(16.0),
        footer_h,
    );

    let content_y = header.1 + header.3 + gap;
    let content_h = (footer.1 - gap - content_y).max(96.0);
    let content_w = (bw - pad * 2.0).max(64.0);
    let strip_w = ((content_w - gap * ((FADER_BANK_STRIP_COUNT - 1) as f32))
        / (FADER_BANK_STRIP_COUNT as f32))
        .max(1.0);

    let empty_slot = StripSlotGeometry {
        outer: (bx, by, strip_w, content_h),
        scribble: (bx, by, strip_w, 28.0),
        vpot_center: (bx + strip_w * 0.5, by + 48.0),
        vpot_radius: 12.0,
        vpot_box: (bx, by + 32.0, strip_w, 32.0),
        badge: (bx, by + 68.0, strip_w, 16.0),
        fader_track: (bx, by + 88.0, strip_w, 40.0),
        mute_btn: (bx, by + 132.0, strip_w * 0.5, 16.0),
        solo_btn: (bx + strip_w * 0.5, by + 132.0, strip_w * 0.5, 16.0),
        rec_arm_btn: (bx, by + 150.0, strip_w * 0.5, 16.0),
        select_btn: (bx + strip_w * 0.5, by + 150.0, strip_w * 0.5, 16.0),
    };
    let mut strips = [empty_slot; FADER_BANK_STRIP_COUNT];

    let mut i = 0usize;
    while i < FADER_BANK_STRIP_COUNT {
        let sx = bx + pad + (i as f32) * (strip_w + gap);
        let sy = content_y;
        let inner_pad = (strip_w * 0.08).clamp(2.0, 6.0);
        let inner_x = sx + inner_pad;
        let inner_w = (strip_w - inner_pad * 2.0).max(1.0);
        let v_gap = (content_h * 0.015).clamp(2.0, 5.0);

        let scribble_h = (content_h * 0.14).clamp(28.0, 48.0);
        let scribble_y = sy + inner_pad;

        let vpot_box_h = (content_h * 0.17).clamp(32.0, 64.0);
        let vpot_box_y = scribble_y + scribble_h + v_gap;
        let vpot_radius = (inner_w.min(vpot_box_h) * 0.34).clamp(6.0, 22.0);
        let vpot_cx = sx + strip_w * 0.5;
        let vpot_cy = vpot_box_y + vpot_box_h * 0.46;

        let badge_h = (content_h * 0.055).clamp(12.0, 20.0);
        let badge_y = vpot_box_y + vpot_box_h + v_gap;

        let btn_row_h = (content_h * 0.075).clamp(14.0, 26.0);
        let btn_gap = (inner_w * 0.06).clamp(1.0, 4.0);
        let half_btn_w = ((inner_w - btn_gap) * 0.5).max(0.5);

        let row2_y = sy + content_h - inner_pad - btn_row_h;
        let row1_y = row2_y - v_gap - btn_row_h;

        let fader_y = badge_y + badge_h + v_gap;
        let fader_h = (row1_y - v_gap - fader_y).max(24.0);

        strips[i] = StripSlotGeometry {
            outer: (sx, sy, strip_w, content_h),
            scribble: (inner_x, scribble_y, inner_w, scribble_h),
            vpot_center: (vpot_cx, vpot_cy),
            vpot_radius,
            vpot_box: (inner_x, vpot_box_y, inner_w, vpot_box_h),
            badge: (inner_x, badge_y, inner_w, badge_h),
            fader_track: (inner_x, fader_y, inner_w, fader_h),
            mute_btn: (inner_x, row1_y, half_btn_w, btn_row_h),
            solo_btn: (inner_x + half_btn_w + btn_gap, row1_y, half_btn_w, btn_row_h),
            rec_arm_btn: (inner_x, row2_y, half_btn_w, btn_row_h),
            select_btn: (inner_x + half_btn_w + btn_gap, row2_y, half_btn_w, btn_row_h),
        };
        i += 1;
    }

    BankPanelGeometry {
        bounds: (bx, by, bw, bh),
        header,
        footer,
        strips,
    }
}

#[must_use]
pub fn layout_fader_bank_hit_rects(
    state: &FaderBankViewState,
    bounds: (f32, f32, f32, f32),
) -> Vec<FaderBankRect> {
    let geom = compute_bank_geometry(bounds);
    let mut rects = Vec::with_capacity(FADER_BANK_STRIP_COUNT * 7);

    let mut i = 0usize;
    while i < FADER_BANK_STRIP_COUNT {
        let strip_idx = state.strips[i].strip_index;
        let slot = &geom.strips[i];
        let entries = [
            (slot.scribble, FaderBankHitKind::ScribbleStrip),
            (slot.vpot_box, FaderBankHitKind::VPotRing),
            (slot.fader_track, FaderBankHitKind::FaderTrack),
            (slot.mute_btn, FaderBankHitKind::MuteButton),
            (slot.solo_btn, FaderBankHitKind::SoloButton),
            (slot.rec_arm_btn, FaderBankHitKind::RecArmButton),
            (slot.select_btn, FaderBankHitKind::SelectButton),
        ];
        for (r, kind) in entries {
            rects.push(FaderBankRect {
                x: r.0,
                y: r.1,
                w: r.2,
                h: r.3,
                strip_index: strip_idx,
                kind,
            });
        }
        i += 1;
    }

    rects
}

#[must_use]
pub fn hit_test_fader_bank(
    state: &FaderBankViewState,
    bounds: (f32, f32, f32, f32),
    px: f32,
    py: f32,
) -> Option<(u8, FaderBankHitKind)> {
    let rects = layout_fader_bank_hit_rects(state, bounds);
    for rect in rects {
        if rect.contains(px, py) {
            return Some((rect.strip_index, rect.kind));
        }
    }
    None
}
