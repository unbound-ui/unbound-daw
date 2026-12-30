use unbound_app::prelude::{BadgeDesc, Dim, RawNodeDesc, Role, TextStyle};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_core::vocal_harmony_model::{
    HarmonyDriveMode, MAX_DRY_WET_Q12, MAX_FORMANT_DRIFT_CENTS, MAX_FORMANT_SHIFT_CENTS,
    MAX_GAIN_DBFS_Q8, MAX_HARMONY_VOICES, MAX_MICRO_DELAY_MS_Q4, MAX_PAN_Q12,
    MAX_PITCH_CENTS_SPREAD, MAX_THROAT_LENGTH_RATIO_Q12, MAX_TIMING_MS_SPREAD,
    MIN_FORMANT_SHIFT_CENTS, MIN_GAIN_DBFS_Q8, MIN_PAN_Q12, MIN_THROAT_LENGTH_RATIO_Q12,
};
use unbound_daw_dsp::vocal_harmony_engine_dsp::SILENCE_FLOOR_DB;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::vocal_harmony_mixer_ui::copy::{
    COPY_ACC_MAIN_CANVAS, COPY_ACC_PANEL_ROOT, COPY_BADGE_READY, COPY_FOOTER_HINT,
    COPY_HUMANIZE_BREATH_GUARD, COPY_HUMANIZE_BYPASS_LIVE, COPY_HUMANIZE_FORMANT_DRIFT,
    COPY_HUMANIZE_PITCH_SPREAD, COPY_HUMANIZE_SIBILANCE_SENS, COPY_HUMANIZE_TIMING_SPREAD,
    COPY_KEYBOARD_HARMONY_LEGEND, COPY_KEYBOARD_LEAD_LEGEND, COPY_KEYBOARD_NONE_ACTIVE,
    COPY_LABEL_DRIVE_MODE, COPY_LABEL_DRY_WET, COPY_LABEL_LEAD_DRY, COPY_LABEL_PRESETS,
    COPY_LABEL_ROOT_NOTE, COPY_LABEL_SCALE_MODE, COPY_MODE_AUTO_SATB, COPY_MODE_FIXED_INTERVAL,
    COPY_MODE_MIDI_CHORD, COPY_MODE_SCALE_LOCK, COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE,
    COPY_PRESET_FORMANT_SWAP, COPY_PRESET_POP_DOUBLE, COPY_PRESET_SATB, COPY_PRESET_WIDE_CHOIR,
    COPY_SECTION_HUMANIZE_BAR, COPY_SECTION_KEYBOARD_BAR, COPY_STATE_OFF, COPY_STATE_ON,
    COPY_VOICE_BTN_ENABLE, COPY_VOICE_BTN_MUTE, COPY_VOICE_BTN_SOLO, COPY_VOICE_PARAM_DELAY,
    COPY_VOICE_PARAM_FORMANT, COPY_VOICE_PARAM_GAIN, COPY_VOICE_PARAM_PAN, COPY_VOICE_PARAM_THROAT,
    format_dry_wet_percent, format_formant_semitones, format_gain_db, format_interval_semitones,
    format_micro_delay_ms, format_midi_note_name, format_pan_label, format_percent_q8,
    format_throat_ratio, root_pitch_class_name,
};
use crate::views::vocal_harmony_mixer_ui::state::{
    KEYBOARD_KEY_COUNT, KEYBOARD_START_MIDI, VocalHarmonyMixerAction, VocalHarmonyMixerRenderStats,
    VocalHarmonyMixerState,
};
use crate::views::vocal_harmony_mixer_ui::theme::VocalHarmonyMixerColors;

const fn panel_key(name: &str) -> u64 {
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

pub const KEY_VOCAL_HARMONY_MIXER_ROOT: u64 = panel_key("daw_vocal_harmony_mixer_root");
pub const KEY_VOCAL_HARMONY_MIXER_HEADER: u64 = panel_key("daw_vocal_harmony_mixer_header");
pub const KEY_VOCAL_HARMONY_MIXER_CANVAS: u64 = panel_key("daw_vocal_harmony_mixer_canvas");
pub const KEY_VOCAL_HARMONY_MIXER_FOOTER: u64 = panel_key("daw_vocal_harmony_mixer_footer");

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VocalHarmonyMixerLayout {
    pub canvas_w: f32,
    pub canvas_h: f32,
    pub rule_bar_rect: Rect,
    pub mixer_rect: Rect,
    pub humanize_rect: Rect,
    pub keyboard_rect: Rect,
}

impl VocalHarmonyMixerLayout {
    #[must_use]
    pub fn from_viewport(width_px: f32, height_px: f32) -> Self {
        let w = width_px.max(800.0);
        let h = height_px.max(600.0);
        let canvas_w = (w - 20.0).max(780.0);
        let canvas_h = (h - 86.0).max(514.0);
        let gap = 7.0;
        let compact = h < 740.0;
        let rule_h = if compact { 74.0 } else { 82.0 };
        let humanize_h = if compact { 58.0 } else { 64.0 };
        let keyboard_h = if compact { 92.0 } else { 104.0 };
        let mixer_h = (canvas_h - rule_h - humanize_h - keyboard_h - gap * 3.0).max(260.0);

        let rule_bar_rect = Rect::new(0.0, 0.0, canvas_w, rule_h);
        let mixer_rect = Rect::new(0.0, rule_h + gap, canvas_w, mixer_h);
        let humanize_rect = Rect::new(0.0, rule_h + gap + mixer_h + gap, canvas_w, humanize_h);
        let keyboard_rect = Rect::new(
            0.0,
            rule_h + gap + mixer_h + gap + humanize_h + gap,
            canvas_w,
            keyboard_h,
        );

        Self {
            canvas_w,
            canvas_h,
            rule_bar_rect,
            mixer_rect,
            humanize_rect,
            keyboard_rect,
        }
    }

    #[must_use]
    pub fn drive_mode_chip_rect(&self, index: usize) -> Rect {
        let pad = 10.0;
        let label_w = 56.0;
        let gap = 5.0;
        let mode_area_w = (self.rule_bar_rect.size.x * 0.50).max(360.0);
        let chip_w = (mode_area_w - gap * 3.0) / 4.0;
        let idx = index.min(3) as f32;
        Rect::new(
            self.rule_bar_rect.origin.x + pad + label_w + idx * (chip_w + gap),
            self.rule_bar_rect.origin.y + 8.0,
            chip_w,
            24.0,
        )
    }

    #[must_use]
    pub fn root_prev_rect(&self) -> Rect {
        let start_x = self.rule_bar_rect.origin.x + self.rule_bar_rect.size.x * 0.58;
        Rect::new(
            start_x + 34.0,
            self.rule_bar_rect.origin.y + 8.0,
            22.0,
            24.0,
        )
    }

    #[must_use]
    pub fn root_value_rect(&self) -> Rect {
        let prev = self.root_prev_rect();
        Rect::new(prev.origin.x + prev.size.x + 2.0, prev.origin.y, 38.0, 24.0)
    }

    #[must_use]
    pub fn root_next_rect(&self) -> Rect {
        let val = self.root_value_rect();
        Rect::new(val.origin.x + val.size.x + 2.0, val.origin.y, 22.0, 24.0)
    }

    #[must_use]
    pub fn scale_prev_rect(&self) -> Rect {
        let root_next = self.root_next_rect();
        Rect::new(
            root_next.origin.x + root_next.size.x + 48.0,
            root_next.origin.y,
            22.0,
            24.0,
        )
    }

    #[must_use]
    pub fn scale_value_rect(&self) -> Rect {
        let prev = self.scale_prev_rect();
        let right_edge = self.rule_bar_rect.origin.x + self.rule_bar_rect.size.x - 10.0;
        let val_w = (right_edge - prev.origin.x - prev.size.x - 26.0).max(70.0);
        Rect::new(
            prev.origin.x + prev.size.x + 2.0,
            prev.origin.y,
            val_w,
            24.0,
        )
    }

    #[must_use]
    pub fn scale_next_rect(&self) -> Rect {
        let val = self.scale_value_rect();
        Rect::new(val.origin.x + val.size.x + 2.0, val.origin.y, 22.0, 24.0)
    }

    #[must_use]
    pub fn preset_chip_rect(&self, index: usize) -> Rect {
        let pad = 10.0;
        let label_w = 56.0;
        let gap = 5.0;
        let row2_y = self.rule_bar_rect.origin.y + self.rule_bar_rect.size.y - 31.0;
        let preset_area_w = (self.rule_bar_rect.size.x * 0.56).max(400.0);
        let chip_w = (preset_area_w - gap * 3.0) / 4.0;
        let idx = index.min(3) as f32;
        Rect::new(
            self.rule_bar_rect.origin.x + pad + label_w + idx * (chip_w + gap),
            row2_y,
            chip_w,
            23.0,
        )
    }

    #[must_use]
    pub fn lead_dry_toggle_rect(&self) -> Rect {
        let row2_y = self.rule_bar_rect.origin.y + self.rule_bar_rect.size.y - 31.0;
        let x = self.rule_bar_rect.origin.x + self.rule_bar_rect.size.x * 0.65;
        Rect::new(x, row2_y, 96.0, 23.0)
    }

    #[must_use]
    pub fn dry_wet_track_rect(&self) -> Rect {
        let toggle = self.lead_dry_toggle_rect();
        let x = toggle.origin.x + toggle.size.x + 56.0;
        let right_edge = self.rule_bar_rect.origin.x + self.rule_bar_rect.size.x - 12.0;
        let w = (right_edge - x).max(60.0);
        Rect::new(x, toggle.origin.y + 7.0, w, 10.0)
    }

    #[must_use]
    pub fn voice_strip_rect(&self, slot: usize) -> Rect {
        let pad = 8.0;
        let gap = 6.0;
        let inner_w = (self.mixer_rect.size.x - pad * 2.0 - gap * 7.0).max(560.0);
        let strip_w = inner_w / 8.0;
        let idx = slot.min(MAX_HARMONY_VOICES - 1) as f32;
        Rect::new(
            self.mixer_rect.origin.x + pad + idx * (strip_w + gap),
            self.mixer_rect.origin.y + pad,
            strip_w,
            (self.mixer_rect.size.y - pad * 2.0).max(240.0),
        )
    }

    #[must_use]
    pub fn voice_role_badge_rect(&self, slot: usize) -> Rect {
        let s = self.voice_strip_rect(slot);
        Rect::new(s.origin.x + s.size.x - 52.0, s.origin.y + 10.0, 44.0, 18.0)
    }

    #[must_use]
    pub fn voice_ems_button_rect(&self, slot: usize, btn_index: usize) -> Rect {
        let s = self.voice_strip_rect(slot);
        let pad = 7.0;
        let gap = 4.0;
        let btn_w = (s.size.x - pad * 2.0 - gap * 2.0) / 3.0;
        let idx = btn_index.min(2) as f32;
        Rect::new(
            s.origin.x + pad + idx * (btn_w + gap),
            s.origin.y + 32.0,
            btn_w,
            19.0,
        )
    }

    #[must_use]
    pub fn voice_interval_minus_rect(&self, slot: usize) -> Rect {
        let s = self.voice_strip_rect(slot);
        Rect::new(s.origin.x + 7.0, s.origin.y + 56.0, 19.0, 19.0)
    }

    #[must_use]
    pub fn voice_interval_plus_rect(&self, slot: usize) -> Rect {
        let s = self.voice_strip_rect(slot);
        Rect::new(s.origin.x + s.size.x - 26.0, s.origin.y + 56.0, 19.0, 19.0)
    }

    #[must_use]
    pub fn voice_formant_track_rect(&self, slot: usize) -> Rect {
        let s = self.voice_strip_rect(slot);
        Rect::new(s.origin.x + 7.0, s.origin.y + 96.0, s.size.x - 14.0, 8.0)
    }

    #[must_use]
    pub fn voice_throat_track_rect(&self, slot: usize) -> Rect {
        let s = self.voice_strip_rect(slot);
        Rect::new(s.origin.x + 7.0, s.origin.y + 123.0, s.size.x - 14.0, 8.0)
    }

    #[must_use]
    pub fn voice_delay_track_rect(&self, slot: usize) -> Rect {
        let s = self.voice_strip_rect(slot);
        Rect::new(s.origin.x + 7.0, s.origin.y + 150.0, s.size.x - 14.0, 8.0)
    }

    #[must_use]
    pub fn voice_pan_track_rect(&self, slot: usize) -> Rect {
        let s = self.voice_strip_rect(slot);
        Rect::new(s.origin.x + 7.0, s.origin.y + 177.0, s.size.x - 14.0, 8.0)
    }

    #[must_use]
    pub fn voice_fader_track_rect(&self, slot: usize) -> Rect {
        let s = self.voice_strip_rect(slot);
        let top = s.origin.y + 206.0;
        let bottom = s.origin.y + s.size.y - 24.0;
        let h = (bottom - top).max(52.0);
        let x = s.origin.x + s.size.x * 0.24;
        Rect::new(x, top, 14.0, h)
    }

    #[must_use]
    pub fn voice_meter_track_rect(&self, slot: usize) -> Rect {
        let s = self.voice_strip_rect(slot);
        let fader = self.voice_fader_track_rect(slot);
        let x = s.origin.x + s.size.x * 0.62;
        Rect::new(x, fader.origin.y, 12.0, fader.size.y)
    }

    #[must_use]
    pub fn breath_toggle_rect(&self) -> Rect {
        Rect::new(
            self.humanize_rect.origin.x + 10.0,
            self.humanize_rect.origin.y + 28.0,
            106.0,
            22.0,
        )
    }

    #[must_use]
    pub fn humanize_slider_track_rect(&self, index: usize) -> Rect {
        let left_reserve = 132.0;
        let right_reserve = 130.0;
        let gap = 14.0;
        let avail_w =
            (self.humanize_rect.size.x - left_reserve - right_reserve - gap * 3.0).max(360.0);
        let slot_w = avail_w / 4.0;
        let idx = index.min(3) as f32;
        let x = self.humanize_rect.origin.x + left_reserve + idx * (slot_w + gap);
        let y = self.humanize_rect.origin.y + self.humanize_rect.size.y - 20.0;
        Rect::new(x, y, slot_w, 9.0)
    }

    #[must_use]
    pub fn keyboard_area_rect(&self) -> Rect {
        Rect::new(
            self.keyboard_rect.origin.x + 10.0,
            self.keyboard_rect.origin.y + 26.0,
            (self.keyboard_rect.size.x - 20.0).max(400.0),
            (self.keyboard_rect.size.y - 34.0).max(48.0),
        )
    }

    #[must_use]
    pub fn keyboard_key_rect(&self, midi: u8) -> Option<Rect> {
        if !(KEYBOARD_START_MIDI..KEYBOARD_START_MIDI + KEYBOARD_KEY_COUNT).contains(&midi) {
            return None;
        }
        let area = self.keyboard_area_rect();
        let total_white_keys = 28.0;
        let white_w = area.size.x / total_white_keys;
        let rel = midi - KEYBOARD_START_MIDI;
        let octave = rel / 12;
        let pc = rel % 12;
        let white_before = usize::from(octave) * 7 + white_index_in_octave(pc);
        if is_black_key(pc) {
            let black_w = white_w * 0.64;
            let x = area.origin.x + (white_before as f32) * white_w - black_w * 0.5;
            Some(Rect::new(x, area.origin.y, black_w, area.size.y * 0.60))
        } else {
            let x = area.origin.x + (white_before as f32) * white_w;
            Some(Rect::new(
                x,
                area.origin.y,
                (white_w - 1.0).max(6.0),
                area.size.y,
            ))
        }
    }
}

const fn is_black_key(pc: u8) -> bool {
    matches!(pc % 12, 1 | 3 | 6 | 8 | 10)
}

const fn white_index_in_octave(pc: u8) -> usize {
    match pc % 12 {
        0 => 0,
        1 | 2 => 1,
        3 | 4 => 2,
        5 => 3,
        6 | 7 => 4,
        8 | 9 => 5,
        _ => 6,
    }
}

fn contains_point(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}

fn push_rule_bar(
    cmds: &mut Vec<Draw2dCommand>,
    state: &VocalHarmonyMixerState,
    layout: &VocalHarmonyMixerLayout,
    colors: &VocalHarmonyMixerColors,
) {
    let r = layout.rule_bar_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: r,
        radii: [8.0; 4],
        fill: VocalHarmonyMixerColors::draw2d(colors.card_bg),
        stroke: VocalHarmonyMixerColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(r.origin.x + 10.0, r.origin.y + 13.0, 54.0, 15.0),
        COPY_LABEL_DRIVE_MODE.to_owned(),
        11.0,
        VocalHarmonyMixerColors::draw2d(colors.text_secondary),
    ));

    let modes = [
        (HarmonyDriveMode::FixedInterval, COPY_MODE_FIXED_INTERVAL),
        (HarmonyDriveMode::ScaleLock, COPY_MODE_SCALE_LOCK),
        (HarmonyDriveMode::MidiChordFollow, COPY_MODE_MIDI_CHORD),
        (HarmonyDriveMode::AutoSatbSolver, COPY_MODE_AUTO_SATB),
    ];
    for (idx, (mode, label)) in modes.into_iter().enumerate() {
        let chip = layout.drive_mode_chip_rect(idx);
        let active = state.studio.drive_mode == mode;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: chip,
            radii: [5.0; 4],
            fill: VocalHarmonyMixerColors::draw2d(if active {
                colors.accent_primary
            } else {
                colors.panel_bg
            }),
            stroke: VocalHarmonyMixerColors::draw2d(if active {
                colors.accent_selection_border
            } else {
                colors.control_border
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                chip.origin.x + 6.0,
                chip.origin.y + 5.0,
                chip.size.x - 12.0,
                15.0,
            ),
            label.to_owned(),
            10.5,
            VocalHarmonyMixerColors::draw2d(if active {
                colors.text_on_accent
            } else {
                colors.text_primary
            }),
        ));
    }

    let root_prev = layout.root_prev_rect();
    let root_val = layout.root_value_rect();
    let root_next = layout.root_next_rect();
    cmds.push(Draw2dCommand::text(
        Rect::new(
            root_prev.origin.x - 32.0,
            root_prev.origin.y + 5.0,
            30.0,
            15.0,
        ),
        COPY_LABEL_ROOT_NOTE.to_owned(),
        11.0,
        VocalHarmonyMixerColors::draw2d(colors.text_secondary),
    ));
    for (rect, label, is_val) in [
        (root_prev, "<".to_owned(), false),
        (
            root_val,
            root_pitch_class_name(state.studio.scale.root_pc).to_owned(),
            true,
        ),
        (root_next, ">".to_owned(), false),
    ] {
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [4.0; 4],
            fill: VocalHarmonyMixerColors::draw2d(if is_val {
                colors.lcd_bg
            } else {
                colors.panel_bg
            }),
            stroke: VocalHarmonyMixerColors::draw2d(if is_val {
                colors.lcd_border
            } else {
                colors.control_border
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 6.0,
                rect.origin.y + 5.0,
                rect.size.x - 10.0,
                15.0,
            ),
            label,
            11.0,
            VocalHarmonyMixerColors::draw2d(if is_val {
                colors.lcd_digits
            } else {
                colors.text_primary
            }),
        ));
    }

    let scale_prev = layout.scale_prev_rect();
    let scale_val = layout.scale_value_rect();
    let scale_next = layout.scale_next_rect();
    cmds.push(Draw2dCommand::text(
        Rect::new(
            scale_prev.origin.x - 34.0,
            scale_prev.origin.y + 5.0,
            32.0,
            15.0,
        ),
        COPY_LABEL_SCALE_MODE.to_owned(),
        11.0,
        VocalHarmonyMixerColors::draw2d(colors.text_secondary),
    ));
    for (rect, label, is_val) in [
        (scale_prev, "<".to_owned(), false),
        (scale_val, state.scale_kind().label_zh().to_owned(), true),
        (scale_next, ">".to_owned(), false),
    ] {
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [4.0; 4],
            fill: VocalHarmonyMixerColors::draw2d(if is_val {
                colors.lcd_bg
            } else {
                colors.panel_bg
            }),
            stroke: VocalHarmonyMixerColors::draw2d(if is_val {
                colors.lcd_border
            } else {
                colors.control_border
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 6.0,
                rect.origin.y + 5.0,
                rect.size.x - 10.0,
                15.0,
            ),
            label,
            10.5,
            VocalHarmonyMixerColors::draw2d(if is_val {
                colors.lcd_digits
            } else {
                colors.text_primary
            }),
        ));
    }

    let row2_y = r.origin.y + r.size.y - 26.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(r.origin.x + 10.0, row2_y, 54.0, 15.0),
        COPY_LABEL_PRESETS.to_owned(),
        11.0,
        VocalHarmonyMixerColors::draw2d(colors.text_secondary),
    ));

    let preset_labels = [
        COPY_PRESET_SATB,
        COPY_PRESET_POP_DOUBLE,
        COPY_PRESET_WIDE_CHOIR,
        COPY_PRESET_FORMANT_SWAP,
    ];
    for (idx, label) in preset_labels.into_iter().enumerate() {
        let chip = layout.preset_chip_rect(idx);
        let active = state.active_preset_index == Some(idx);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: chip,
            radii: [5.0; 4],
            fill: VocalHarmonyMixerColors::draw2d(if active {
                colors.accent_selection_fill
            } else {
                colors.panel_bg
            }),
            stroke: VocalHarmonyMixerColors::draw2d(if active {
                colors.accent_selection_border
            } else {
                colors.control_border
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                chip.origin.x + 6.0,
                chip.origin.y + 4.0,
                chip.size.x - 12.0,
                15.0,
            ),
            label.to_owned(),
            10.5,
            VocalHarmonyMixerColors::draw2d(colors.text_primary),
        ));
    }

    let lead_btn = layout.lead_dry_toggle_rect();
    let lead_on = state.studio.lead_dry_passthrough;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: lead_btn,
        radii: [5.0; 4],
        fill: VocalHarmonyMixerColors::draw2d(if lead_on {
            colors.status_pass_soft
        } else {
            colors.panel_bg
        }),
        stroke: VocalHarmonyMixerColors::draw2d(if lead_on {
            colors.status_pass
        } else {
            colors.control_border
        }),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            lead_btn.origin.x + 6.0,
            lead_btn.origin.y + 4.0,
            lead_btn.size.x - 10.0,
            15.0,
        ),
        format!(
            "{} {}",
            COPY_LABEL_LEAD_DRY,
            if lead_on {
                COPY_STATE_ON
            } else {
                COPY_STATE_OFF
            }
        ),
        10.0,
        VocalHarmonyMixerColors::draw2d(colors.text_primary),
    ));

    let dw_track = layout.dry_wet_track_rect();
    cmds.push(Draw2dCommand::text(
        Rect::new(
            dw_track.origin.x - 52.0,
            dw_track.origin.y - 3.0,
            50.0,
            15.0,
        ),
        format!(
            "{} {}",
            COPY_LABEL_DRY_WET,
            format_dry_wet_percent(state.studio.dry_wet_q12)
        ),
        10.0,
        VocalHarmonyMixerColors::draw2d(colors.text_secondary),
    ));
    let dw_ratio =
        (f32::from(state.studio.dry_wet_q12) / f32::from(MAX_DRY_WET_Q12)).clamp(0.0, 1.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: dw_track,
        radii: [4.0; 4],
        fill: VocalHarmonyMixerColors::draw2d(colors.meter_track),
        stroke: VocalHarmonyMixerColors::draw2d(colors.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            dw_track.origin.x,
            dw_track.origin.y,
            (dw_track.size.x * dw_ratio).max(4.0),
            dw_track.size.y,
        ),
        radii: [4.0; 4],
        fill: VocalHarmonyMixerColors::draw2d(colors.accent_primary),
        stroke: VocalHarmonyMixerColors::draw2d(colors.accent_primary),
        stroke_width: 0.0,
        opacity: 1.0,
    });
}

fn push_voice_strips(
    cmds: &mut Vec<Draw2dCommand>,
    state: &VocalHarmonyMixerState,
    layout: &VocalHarmonyMixerLayout,
    colors: &VocalHarmonyMixerColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.mixer_rect,
        radii: [8.0; 4],
        fill: VocalHarmonyMixerColors::draw2d(colors.panel_bg),
        stroke: VocalHarmonyMixerColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for slot in 0..MAX_HARMONY_VOICES {
        let s = layout.voice_strip_rect(slot);
        let slot_u8 = slot as u8;
        let voice = state.voice_config(slot_u8);
        let audible = state.studio.is_voice_audible(slot_u8);
        let selected = state.selected_voice_slot == slot_u8;
        let accent = colors.voice_accent(slot);
        let strip_opacity = if voice.enabled { 1.0 } else { 0.65 };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: s,
            radii: [6.0; 4],
            fill: VocalHarmonyMixerColors::draw2d(if selected {
                colors.overlay_bg
            } else {
                colors.card_bg
            }),
            stroke: VocalHarmonyMixerColors::draw2d(if selected {
                colors.accent_selection_border
            } else {
                colors.border_subtle
            }),
            stroke_width: if selected { 1.5 } else { 1.0 },
            opacity: strip_opacity,
        });

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(s.origin.x + 1.0, s.origin.y + 1.0, s.size.x - 2.0, 4.0),
            radii: [4.0, 4.0, 0.0, 0.0],
            fill: VocalHarmonyMixerColors::draw2d(if audible {
                accent
            } else {
                colors.border_strong
            }),
            stroke: VocalHarmonyMixerColors::draw2d(accent),
            stroke_width: 0.0,
            opacity: strip_opacity,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(s.origin.x + 7.0, s.origin.y + 11.0, s.size.x - 62.0, 16.0),
            format!("声部 {}", slot + 1),
            11.0,
            VocalHarmonyMixerColors::draw2d(colors.text_primary),
        ));

        let badge = layout.voice_role_badge_rect(slot);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: badge,
            radii: [4.0; 4],
            fill: VocalHarmonyMixerColors::draw2d(if audible { accent } else { colors.panel_bg }),
            stroke: VocalHarmonyMixerColors::draw2d(colors.control_border),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                badge.origin.x + 5.0,
                badge.origin.y + 2.0,
                badge.size.x - 8.0,
                14.0,
            ),
            voice.role.short_label().to_owned(),
            10.0,
            VocalHarmonyMixerColors::draw2d(if audible {
                colors.text_on_accent
            } else {
                colors.text_secondary
            }),
        ));

        let ems_defs = [
            (COPY_VOICE_BTN_ENABLE, voice.enabled, colors.status_pass),
            (COPY_VOICE_BTN_MUTE, voice.mute, colors.mute_active),
            (COPY_VOICE_BTN_SOLO, voice.solo, colors.solo_active),
        ];
        for (btn_idx, (label, active, active_color)) in ems_defs.into_iter().enumerate() {
            let btn = layout.voice_ems_button_rect(slot, btn_idx);
            cmds.push(Draw2dCommand::RoundedRect {
                rect: btn,
                radii: [4.0; 4],
                fill: VocalHarmonyMixerColors::draw2d(if active {
                    active_color
                } else {
                    colors.panel_bg
                }),
                stroke: VocalHarmonyMixerColors::draw2d(if active {
                    active_color
                } else {
                    colors.control_border
                }),
                stroke_width: 1.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    btn.origin.x + 5.0,
                    btn.origin.y + 3.0,
                    btn.size.x - 8.0,
                    14.0,
                ),
                label.to_owned(),
                10.0,
                VocalHarmonyMixerColors::draw2d(if active {
                    colors.text_on_accent
                } else {
                    colors.text_secondary
                }),
            ));
        }

        let minus_r = layout.voice_interval_minus_rect(slot);
        let plus_r = layout.voice_interval_plus_rect(slot);
        let val_r = Rect::new(
            minus_r.origin.x + minus_r.size.x + 2.0,
            minus_r.origin.y,
            (plus_r.origin.x - (minus_r.origin.x + minus_r.size.x) - 4.0).max(36.0),
            minus_r.size.y,
        );
        for (rect, label, is_val) in [
            (minus_r, "-".to_owned(), false),
            (
                val_r,
                format_interval_semitones(voice.interval_semitones),
                true,
            ),
            (plus_r, "+".to_owned(), false),
        ] {
            cmds.push(Draw2dCommand::RoundedRect {
                rect,
                radii: [4.0; 4],
                fill: VocalHarmonyMixerColors::draw2d(if is_val {
                    colors.lcd_bg
                } else {
                    colors.panel_bg
                }),
                stroke: VocalHarmonyMixerColors::draw2d(if is_val {
                    colors.lcd_border
                } else {
                    colors.control_border
                }),
                stroke_width: 1.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    rect.origin.x + 4.0,
                    rect.origin.y + 3.0,
                    rect.size.x - 6.0,
                    14.0,
                ),
                label,
                9.5,
                VocalHarmonyMixerColors::draw2d(if is_val {
                    colors.lcd_digits
                } else {
                    colors.text_primary
                }),
            ));
        }

        let fmt_track = layout.voice_formant_track_rect(slot);
        let fmt_norm = (f32::from(voice.formant_shift_cents - MIN_FORMANT_SHIFT_CENTS)
            / f32::from(MAX_FORMANT_SHIFT_CENTS - MIN_FORMANT_SHIFT_CENTS))
        .clamp(0.0, 1.0);
        push_bipolar_bar(
            cmds,
            fmt_track,
            COPY_VOICE_PARAM_FORMANT,
            &format_formant_semitones(voice.formant_shift_cents),
            fmt_norm,
            accent,
            colors,
        );

        let thr_track = layout.voice_throat_track_rect(slot);
        let thr_norm = (f32::from(voice.throat_length_ratio_q12 - MIN_THROAT_LENGTH_RATIO_Q12)
            / f32::from(MAX_THROAT_LENGTH_RATIO_Q12 - MIN_THROAT_LENGTH_RATIO_Q12))
        .clamp(0.0, 1.0);
        push_unipolar_bar(
            cmds,
            thr_track,
            COPY_VOICE_PARAM_THROAT,
            &format_throat_ratio(voice.throat_length_ratio_q12),
            thr_norm,
            colors.throat_bar_fill,
            colors,
        );

        let dly_track = layout.voice_delay_track_rect(slot);
        let dly_norm =
            (f32::from(voice.micro_delay_ms_q4) / f32::from(MAX_MICRO_DELAY_MS_Q4)).clamp(0.0, 1.0);
        push_unipolar_bar(
            cmds,
            dly_track,
            COPY_VOICE_PARAM_DELAY,
            &format_micro_delay_ms(voice.micro_delay_ms_q4),
            dly_norm,
            colors.status_pass,
            colors,
        );

        let pan_track = layout.voice_pan_track_rect(slot);
        let pan_norm = (f32::from(voice.pan_q12 - MIN_PAN_Q12)
            / f32::from(MAX_PAN_Q12 - MIN_PAN_Q12))
        .clamp(0.0, 1.0);
        push_bipolar_bar(
            cmds,
            pan_track,
            COPY_VOICE_PARAM_PAN,
            &format_pan_label(voice.pan_q12),
            pan_norm,
            colors.accent_primary,
            colors,
        );

        let fader_track = layout.voice_fader_track_rect(slot);
        let meter_track = layout.voice_meter_track_rect(slot);
        cmds.push(Draw2dCommand::text(
            Rect::new(
                s.origin.x + 7.0,
                fader_track.origin.y - 16.0,
                s.size.x - 14.0,
                14.0,
            ),
            format!("{} {}", COPY_VOICE_PARAM_GAIN, voice.role.label_zh()),
            9.5,
            VocalHarmonyMixerColors::draw2d(colors.text_secondary),
        ));

        let gain_norm = (f32::from(voice.gain_dbfs_q8 - MIN_GAIN_DBFS_Q8)
            / f32::from(MAX_GAIN_DBFS_Q8 - MIN_GAIN_DBFS_Q8))
        .clamp(0.0, 1.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: fader_track,
            radii: [4.0; 4],
            fill: VocalHarmonyMixerColors::draw2d(colors.meter_track),
            stroke: VocalHarmonyMixerColors::draw2d(colors.control_border),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        let fader_fill_h = (fader_track.size.y * gain_norm).max(3.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                fader_track.origin.x + 2.0,
                fader_track.origin.y + fader_track.size.y - fader_fill_h,
                fader_track.size.x - 4.0,
                fader_fill_h,
            ),
            radii: [3.0; 4],
            fill: VocalHarmonyMixerColors::draw2d(accent),
            stroke: VocalHarmonyMixerColors::draw2d(accent),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        let thumb_y = (fader_track.origin.y + fader_track.size.y * (1.0 - gain_norm) - 5.0).clamp(
            fader_track.origin.y,
            fader_track.origin.y + fader_track.size.y - 10.0,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                fader_track.origin.x - 4.0,
                thumb_y,
                fader_track.size.x + 8.0,
                10.0,
            ),
            radii: [3.0; 4],
            fill: VocalHarmonyMixerColors::draw2d(colors.text_primary),
            stroke: VocalHarmonyMixerColors::draw2d(colors.panel_bg),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let rms_db = state.telemetry.voice_rms_db[slot];
        let meter_norm = if audible {
            ((rms_db - SILENCE_FLOOR_DB) / (0.0 - SILENCE_FLOOR_DB)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: meter_track,
            radii: [4.0; 4],
            fill: VocalHarmonyMixerColors::draw2d(colors.meter_track),
            stroke: VocalHarmonyMixerColors::draw2d(colors.control_border),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        if meter_norm > 0.02 {
            let meter_h = (meter_track.size.y * meter_norm).max(3.0);
            let meter_color = if meter_norm > 0.90 {
                colors.meter_clip
            } else if meter_norm > 0.72 {
                colors.meter_warn
            } else {
                colors.meter_safe
            };
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(
                    meter_track.origin.x + 2.0,
                    meter_track.origin.y + meter_track.size.y - meter_h,
                    meter_track.size.x - 4.0,
                    meter_h,
                ),
                radii: [3.0; 4],
                fill: VocalHarmonyMixerColors::draw2d(meter_color),
                stroke: VocalHarmonyMixerColors::draw2d(meter_color),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }

        cmds.push(Draw2dCommand::text(
            Rect::new(
                s.origin.x + 7.0,
                s.origin.y + s.size.y - 19.0,
                s.size.x - 14.0,
                14.0,
            ),
            format_gain_db(voice.gain_dbfs_q8),
            9.5,
            VocalHarmonyMixerColors::draw2d(colors.text_primary),
        ));
    }
}

fn push_unipolar_bar(
    cmds: &mut Vec<Draw2dCommand>,
    track: Rect,
    label: &str,
    value_text: &str,
    norm: f32,
    fill_color: crate::views::studio_theme::palette::Rgba8,
    colors: &VocalHarmonyMixerColors,
) {
    cmds.push(Draw2dCommand::text(
        Rect::new(track.origin.x, track.origin.y - 14.0, track.size.x, 13.0),
        format!("{label} {value_text}"),
        9.5,
        VocalHarmonyMixerColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::RoundedRect {
        rect: track,
        radii: [3.0; 4],
        fill: VocalHarmonyMixerColors::draw2d(colors.meter_track),
        stroke: VocalHarmonyMixerColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            track.origin.x,
            track.origin.y,
            (track.size.x * norm.clamp(0.0, 1.0)).max(3.0),
            track.size.y,
        ),
        radii: [3.0; 4],
        fill: VocalHarmonyMixerColors::draw2d(fill_color),
        stroke: VocalHarmonyMixerColors::draw2d(fill_color),
        stroke_width: 0.0,
        opacity: 1.0,
    });
}

fn push_bipolar_bar(
    cmds: &mut Vec<Draw2dCommand>,
    track: Rect,
    label: &str,
    value_text: &str,
    norm: f32,
    fill_color: crate::views::studio_theme::palette::Rgba8,
    colors: &VocalHarmonyMixerColors,
) {
    cmds.push(Draw2dCommand::text(
        Rect::new(track.origin.x, track.origin.y - 14.0, track.size.x, 13.0),
        format!("{label} {value_text}"),
        9.5,
        VocalHarmonyMixerColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::RoundedRect {
        rect: track,
        radii: [3.0; 4],
        fill: VocalHarmonyMixerColors::draw2d(colors.meter_track),
        stroke: VocalHarmonyMixerColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let mid_x = track.origin.x + track.size.x * 0.5;
    let val_x = track.origin.x + track.size.x * norm.clamp(0.0, 1.0);
    let fill_x = mid_x.min(val_x);
    let fill_w = (val_x - mid_x).abs().max(3.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(fill_x, track.origin.y, fill_w, track.size.y),
        radii: [3.0; 4],
        fill: VocalHarmonyMixerColors::draw2d(fill_color),
        stroke: VocalHarmonyMixerColors::draw2d(fill_color),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(mid_x - 0.5, track.origin.y - 1.0, 1.5, track.size.y + 2.0),
        radii: [0.0; 4],
        fill: VocalHarmonyMixerColors::draw2d(colors.text_secondary),
        stroke: VocalHarmonyMixerColors::draw2d(colors.text_secondary),
        stroke_width: 0.0,
        opacity: 1.0,
    });
}

fn push_humanize_bar(
    cmds: &mut Vec<Draw2dCommand>,
    state: &VocalHarmonyMixerState,
    layout: &VocalHarmonyMixerLayout,
    colors: &VocalHarmonyMixerColors,
) {
    let r = layout.humanize_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: r,
        radii: [8.0; 4],
        fill: VocalHarmonyMixerColors::draw2d(colors.card_bg),
        stroke: VocalHarmonyMixerColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(r.origin.x + 10.0, r.origin.y + 7.0, 118.0, 15.0),
        COPY_SECTION_HUMANIZE_BAR.to_owned(),
        11.0,
        VocalHarmonyMixerColors::draw2d(colors.text_primary),
    ));

    let breath_btn = layout.breath_toggle_rect();
    let breath_on = state.studio.breath_protection.enabled;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: breath_btn,
        radii: [5.0; 4],
        fill: VocalHarmonyMixerColors::draw2d(if breath_on {
            colors.status_pass_soft
        } else {
            colors.panel_bg
        }),
        stroke: VocalHarmonyMixerColors::draw2d(if breath_on {
            colors.status_pass
        } else {
            colors.control_border
        }),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            breath_btn.origin.x + 6.0,
            breath_btn.origin.y + 4.0,
            breath_btn.size.x - 10.0,
            14.0,
        ),
        format!(
            "{} {}",
            COPY_HUMANIZE_BREATH_GUARD,
            if breath_on {
                COPY_STATE_ON
            } else {
                COPY_STATE_OFF
            }
        ),
        10.0,
        VocalHarmonyMixerColors::draw2d(colors.text_primary),
    ));

    let sliders = [
        (
            COPY_HUMANIZE_PITCH_SPREAD,
            format!("±{} 音分", state.studio.humanize.pitch_cents_spread),
            (f32::from(state.studio.humanize.pitch_cents_spread)
                / f32::from(MAX_PITCH_CENTS_SPREAD))
            .clamp(0.0, 1.0),
            colors.accent_primary,
        ),
        (
            COPY_HUMANIZE_TIMING_SPREAD,
            format!("±{} 毫秒", state.studio.humanize.timing_ms_spread),
            (f32::from(state.studio.humanize.timing_ms_spread) / f32::from(MAX_TIMING_MS_SPREAD))
                .clamp(0.0, 1.0),
            colors.status_pass,
        ),
        (
            COPY_HUMANIZE_FORMANT_DRIFT,
            format!("±{} 音分", state.studio.humanize.formant_drift_cents),
            (f32::from(state.studio.humanize.formant_drift_cents)
                / f32::from(MAX_FORMANT_DRIFT_CENTS))
            .clamp(0.0, 1.0),
            colors.throat_bar_fill,
        ),
        (
            COPY_HUMANIZE_SIBILANCE_SENS,
            format_percent_q8(state.studio.breath_protection.sibilance_bypass_q8),
            (f32::from(state.studio.breath_protection.sibilance_bypass_q8) / 255.0).clamp(0.0, 1.0),
            colors.status_warn,
        ),
    ];

    for (idx, (label, val_txt, norm, fill)) in sliders.into_iter().enumerate() {
        let track = layout.humanize_slider_track_rect(idx);
        cmds.push(Draw2dCommand::text(
            Rect::new(track.origin.x, r.origin.y + 12.0, track.size.x, 15.0),
            format!("{label}  {val_txt}"),
            10.5,
            VocalHarmonyMixerColors::draw2d(colors.text_primary),
        ));
        cmds.push(Draw2dCommand::RoundedRect {
            rect: track,
            radii: [4.0; 4],
            fill: VocalHarmonyMixerColors::draw2d(colors.meter_track),
            stroke: VocalHarmonyMixerColors::draw2d(colors.control_border),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                track.origin.x,
                track.origin.y,
                (track.size.x * norm).max(4.0),
                track.size.y,
            ),
            radii: [4.0; 4],
            fill: VocalHarmonyMixerColors::draw2d(fill),
            stroke: VocalHarmonyMixerColors::draw2d(fill),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    let sib_x = r.origin.x + r.size.x - 118.0;
    let sib_pct = (state.telemetry.sibilance_bypass_active.clamp(0.0, 1.0) * 100.0).round() as u32;
    cmds.push(Draw2dCommand::text(
        Rect::new(sib_x, r.origin.y + 12.0, 110.0, 15.0),
        format!("{COPY_HUMANIZE_BYPASS_LIVE} {sib_pct}%"),
        10.0,
        VocalHarmonyMixerColors::draw2d(colors.text_secondary),
    ));
    let sib_track = Rect::new(sib_x, r.origin.y + r.size.y - 20.0, 106.0, 9.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: sib_track,
        radii: [4.0; 4],
        fill: VocalHarmonyMixerColors::draw2d(colors.meter_track),
        stroke: VocalHarmonyMixerColors::draw2d(colors.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let sib_w =
        (sib_track.size.x * state.telemetry.sibilance_bypass_active.clamp(0.0, 1.0)).max(3.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            sib_track.origin.x,
            sib_track.origin.y,
            sib_w,
            sib_track.size.y,
        ),
        radii: [4.0; 4],
        fill: VocalHarmonyMixerColors::draw2d(colors.status_pass),
        stroke: VocalHarmonyMixerColors::draw2d(colors.status_pass),
        stroke_width: 0.0,
        opacity: 1.0,
    });
}

fn push_keyboard_strip(
    cmds: &mut Vec<Draw2dCommand>,
    state: &VocalHarmonyMixerState,
    layout: &VocalHarmonyMixerLayout,
    colors: &VocalHarmonyMixerColors,
) {
    let r = layout.keyboard_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: r,
        radii: [8.0; 4],
        fill: VocalHarmonyMixerColors::draw2d(colors.card_bg),
        stroke: VocalHarmonyMixerColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let harmony_notes = state.computed_harmony_midi_notes();
    let mut note_labels = Vec::new();
    for (slot, maybe_midi) in harmony_notes.into_iter().enumerate() {
        if let Some(midi) = maybe_midi {
            note_labels.push(format!("V{}:{}", slot + 1, format_midi_note_name(midi)));
        }
    }
    let summary = if note_labels.is_empty() {
        COPY_KEYBOARD_NONE_ACTIVE.to_owned()
    } else {
        note_labels.join("  ")
    };

    cmds.push(Draw2dCommand::text(
        Rect::new(r.origin.x + 10.0, r.origin.y + 6.0, 140.0, 15.0),
        COPY_SECTION_KEYBOARD_BAR.to_owned(),
        11.0,
        VocalHarmonyMixerColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(r.origin.x + 156.0, r.origin.y + 6.0, 150.0, 15.0),
        format!(
            "{}：{}",
            COPY_KEYBOARD_LEAD_LEGEND,
            format_midi_note_name(state.lead_reference_midi)
        ),
        10.5,
        VocalHarmonyMixerColors::draw2d(colors.accent_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(r.origin.x + 312.0, r.origin.y + 6.0, r.size.x - 324.0, 15.0),
        format!(
            "{COPY_KEYBOARD_HARMONY_LEGEND}（{} 声部）：{summary}",
            note_labels.len()
        ),
        10.0,
        VocalHarmonyMixerColors::draw2d(colors.text_secondary),
    ));

    let end_midi = KEYBOARD_START_MIDI + KEYBOARD_KEY_COUNT;

    for midi in KEYBOARD_START_MIDI..end_midi {
        if is_black_key(midi % 12) {
            continue;
        }
        if let Some(key_rect) = layout.keyboard_key_rect(midi) {
            let fill = resolve_key_fill(
                midi,
                false,
                state.lead_reference_midi,
                &harmony_notes,
                colors,
            );
            cmds.push(Draw2dCommand::RoundedRect {
                rect: key_rect,
                radii: [0.0, 0.0, 3.0, 3.0],
                fill: VocalHarmonyMixerColors::draw2d(fill),
                stroke: VocalHarmonyMixerColors::draw2d(colors.key_border),
                stroke_width: 1.0,
                opacity: 1.0,
            });
            if midi % 12 == 0 {
                cmds.push(Draw2dCommand::text(
                    Rect::new(
                        key_rect.origin.x + 3.0,
                        key_rect.origin.y + key_rect.size.y - 14.0,
                        key_rect.size.x - 4.0,
                        12.0,
                    ),
                    format_midi_note_name(midi),
                    8.5,
                    VocalHarmonyMixerColors::draw2d(colors.text_secondary),
                ));
            }
        }
    }

    for midi in KEYBOARD_START_MIDI..end_midi {
        if !is_black_key(midi % 12) {
            continue;
        }
        if let Some(key_rect) = layout.keyboard_key_rect(midi) {
            let fill = resolve_key_fill(
                midi,
                true,
                state.lead_reference_midi,
                &harmony_notes,
                colors,
            );
            cmds.push(Draw2dCommand::RoundedRect {
                rect: key_rect,
                radii: [0.0, 0.0, 2.0, 2.0],
                fill: VocalHarmonyMixerColors::draw2d(fill),
                stroke: VocalHarmonyMixerColors::draw2d(colors.border_strong),
                stroke_width: 1.0,
                opacity: 1.0,
            });
        }
    }

    if let Some(lead_rect) = layout.keyboard_key_rect(state.lead_reference_midi) {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                lead_rect.origin.x + lead_rect.size.x * 0.5 - 5.0,
                lead_rect.origin.y + 4.0,
                10.0,
                10.0,
            ),
            radii: [5.0; 4],
            fill: VocalHarmonyMixerColors::draw2d(colors.text_on_accent),
            stroke: VocalHarmonyMixerColors::draw2d(colors.lead_key_fill),
            stroke_width: 1.5,
            opacity: 1.0,
        });
    }
}

fn resolve_key_fill(
    midi: u8,
    black_key: bool,
    lead_midi: u8,
    harmony_notes: &[Option<u8>; MAX_HARMONY_VOICES],
    colors: &VocalHarmonyMixerColors,
) -> crate::views::studio_theme::palette::Rgba8 {
    if midi == lead_midi {
        return colors.lead_key_fill;
    }
    for (slot, maybe_note) in harmony_notes.iter().enumerate() {
        if *maybe_note == Some(midi) {
            return colors.voice_accent(slot);
        }
    }
    if black_key {
        colors.black_key_fill
    } else {
        colors.white_key_fill
    }
}

#[must_use]
pub fn build_vocal_harmony_mixer_draw_commands(
    state: &VocalHarmonyMixerState,
    width_px: f32,
    height_px: f32,
) -> (Vec<Draw2dCommand>, VocalHarmonyMixerRenderStats) {
    let layout = VocalHarmonyMixerLayout::from_viewport(width_px, height_px);
    let colors = VocalHarmonyMixerColors::for_theme(state.theme_id);
    let mut cmds = Vec::with_capacity(640);

    let before_rule = cmds.len();
    push_rule_bar(&mut cmds, state, &layout, &colors);
    let rule_bar_primitives = cmds.len() - before_rule;

    let before_strips = cmds.len();
    push_voice_strips(&mut cmds, state, &layout, &colors);
    let voice_strips_primitives = cmds.len() - before_strips;

    let before_humanize = cmds.len();
    push_humanize_bar(&mut cmds, state, &layout, &colors);
    let humanize_bar_primitives = cmds.len() - before_humanize;

    let before_keyboard = cmds.len();
    push_keyboard_strip(&mut cmds, state, &layout, &colors);
    let keyboard_primitives = cmds.len() - before_keyboard;

    let stats = VocalHarmonyMixerRenderStats {
        total_primitives: cmds.len(),
        rule_bar_primitives,
        voice_strips_primitives,
        humanize_bar_primitives,
        keyboard_primitives,
    };
    (cmds, stats)
}

#[must_use]
pub fn count_vocal_harmony_mixer_primitives(
    state: &VocalHarmonyMixerState,
    width_px: f32,
    height_px: f32,
) -> VocalHarmonyMixerRenderStats {
    build_vocal_harmony_mixer_draw_commands(state, width_px, height_px).1
}

pub fn build_vocal_harmony_mixer_view(
    state: &VocalHarmonyMixerState,
    width_px: f32,
    height_px: f32,
    view: &mut ViewBuilder<'_>,
) -> VocalHarmonyMixerRenderStats {
    let layout = VocalHarmonyMixerLayout::from_viewport(width_px, height_px);
    let colors = VocalHarmonyMixerColors::for_theme(state.theme_id);
    let (cmds, stats) = build_vocal_harmony_mixer_draw_commands(state, width_px, height_px);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(width_px.max(800.0)))
        .height(Dim::px(height_px.max(600.0)))
        .fill_rgba(colors.panel_bg.to_rgba_array())
        .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
        .gap(6.0);

    view.container(KEY_VOCAL_HARMONY_MIXER_ROOT, root_desc, |root| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill_rgba(colors.card_bg.to_rgba_array())
            .padding(Edges::ltrb(10.0, 6.0, 10.0, 6.0))
            .gap(10.0);

        root.container(KEY_VOCAL_HARMONY_MIXER_HEADER, header_desc, |header| {
            header.text(
                panel_key("daw_vocal_harm_title"),
                COPY_PANEL_TITLE,
                TextStyle::sized(14.5),
            );
            header.text(
                panel_key("daw_vocal_harm_subtitle"),
                COPY_PANEL_SUBTITLE,
                TextStyle::sized(10.5),
            );
            header.badge(
                panel_key("daw_vocal_harm_ready_badge"),
                BadgeDesc::label(COPY_BADGE_READY),
            );
            header.badge(
                panel_key("daw_vocal_harm_status_badge"),
                BadgeDesc::label(state.status_notice.clone()),
            );
        });

        root.canvas_draw_list(
            KEY_VOCAL_HARMONY_MIXER_CANVAS,
            Some(Vec2::new(layout.canvas_w, layout.canvas_h)),
            cmds,
        );
        root.declare_semantic(
            KEY_VOCAL_HARMONY_MIXER_CANVAS,
            Role::Group,
            COPY_ACC_MAIN_CANVAS,
        );

        let footer_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill_rgba(colors.card_bg.to_rgba_array())
            .padding(Edges::ltrb(10.0, 5.0, 10.0, 5.0))
            .gap(10.0);

        root.container(KEY_VOCAL_HARMONY_MIXER_FOOTER, footer_desc, |footer| {
            footer.text(
                panel_key("daw_vocal_harm_footer_hint"),
                COPY_FOOTER_HINT,
                TextStyle::sized(10.0),
            );
            footer.badge(
                panel_key("daw_vocal_harm_active_voices"),
                BadgeDesc::label(format!("活跃声部 {}/8", state.active_voice_count())),
            );
            footer.badge(
                panel_key("daw_vocal_harm_theme_badge"),
                BadgeDesc::label(state.theme_id.display_name()),
            );
        });

        root.declare_semantic(
            KEY_VOCAL_HARMONY_MIXER_ROOT,
            Role::Group,
            COPY_ACC_PANEL_ROOT,
        );
    });

    stats
}

#[must_use]
pub fn hit_test_vocal_harmony_mixer(
    _state: &VocalHarmonyMixerState,
    width_px: f32,
    height_px: f32,
    canvas_x: f32,
    canvas_y: f32,
) -> Option<VocalHarmonyMixerAction> {
    let layout = VocalHarmonyMixerLayout::from_viewport(width_px, height_px);

    let modes = HarmonyDriveMode::all();
    for (idx, mode) in modes.into_iter().enumerate() {
        if contains_point(layout.drive_mode_chip_rect(idx), canvas_x, canvas_y) {
            return Some(VocalHarmonyMixerAction::SetDriveMode(mode));
        }
    }

    if contains_point(layout.root_prev_rect(), canvas_x, canvas_y) {
        return Some(VocalHarmonyMixerAction::StepRootPitchClass(-1));
    }
    if contains_point(layout.root_next_rect(), canvas_x, canvas_y) {
        return Some(VocalHarmonyMixerAction::StepRootPitchClass(1));
    }
    if contains_point(layout.scale_prev_rect(), canvas_x, canvas_y) {
        return Some(VocalHarmonyMixerAction::CycleScaleKind(-1));
    }
    if contains_point(layout.scale_next_rect(), canvas_x, canvas_y) {
        return Some(VocalHarmonyMixerAction::CycleScaleKind(1));
    }

    for idx in 0..4 {
        if contains_point(layout.preset_chip_rect(idx), canvas_x, canvas_y) {
            return Some(VocalHarmonyMixerAction::ApplyBuiltinPreset(idx));
        }
    }

    if contains_point(layout.lead_dry_toggle_rect(), canvas_x, canvas_y) {
        return Some(VocalHarmonyMixerAction::ToggleLeadDryPassthrough);
    }

    let dw_track = layout.dry_wet_track_rect();
    if contains_point(dw_track, canvas_x, canvas_y) {
        let ratio = ((canvas_x - dw_track.origin.x) / dw_track.size.x.max(1.0)).clamp(0.0, 1.0);
        let q12 = (ratio * f32::from(MAX_DRY_WET_Q12)).round() as u16;
        return Some(VocalHarmonyMixerAction::SetDryWetQ12(q12));
    }

    for slot in 0..MAX_HARMONY_VOICES {
        let slot_u8 = slot as u8;
        if contains_point(layout.voice_role_badge_rect(slot), canvas_x, canvas_y) {
            return Some(VocalHarmonyMixerAction::CycleVoiceRole(slot_u8));
        }
        if contains_point(layout.voice_ems_button_rect(slot, 0), canvas_x, canvas_y) {
            return Some(VocalHarmonyMixerAction::ToggleVoiceEnabled(slot_u8));
        }
        if contains_point(layout.voice_ems_button_rect(slot, 1), canvas_x, canvas_y) {
            return Some(VocalHarmonyMixerAction::ToggleVoiceMute(slot_u8));
        }
        if contains_point(layout.voice_ems_button_rect(slot, 2), canvas_x, canvas_y) {
            return Some(VocalHarmonyMixerAction::ToggleVoiceSolo(slot_u8));
        }
        if contains_point(layout.voice_interval_minus_rect(slot), canvas_x, canvas_y) {
            return Some(VocalHarmonyMixerAction::StepVoiceInterval {
                slot: slot_u8,
                delta_semitones: -1,
            });
        }
        if contains_point(layout.voice_interval_plus_rect(slot), canvas_x, canvas_y) {
            return Some(VocalHarmonyMixerAction::StepVoiceInterval {
                slot: slot_u8,
                delta_semitones: 1,
            });
        }

        let fmt_track = layout.voice_formant_track_rect(slot);
        if contains_point(fmt_track, canvas_x, canvas_y) {
            let ratio =
                ((canvas_x - fmt_track.origin.x) / fmt_track.size.x.max(1.0)).clamp(0.0, 1.0);
            let span = f32::from(MAX_FORMANT_SHIFT_CENTS - MIN_FORMANT_SHIFT_CENTS);
            let cents = (f32::from(MIN_FORMANT_SHIFT_CENTS) + ratio * span).round() as i16;
            return Some(VocalHarmonyMixerAction::SetVoiceFormantShiftCents {
                slot: slot_u8,
                cents,
            });
        }

        let thr_track = layout.voice_throat_track_rect(slot);
        if contains_point(thr_track, canvas_x, canvas_y) {
            let ratio =
                ((canvas_x - thr_track.origin.x) / thr_track.size.x.max(1.0)).clamp(0.0, 1.0);
            let span = f32::from(MAX_THROAT_LENGTH_RATIO_Q12 - MIN_THROAT_LENGTH_RATIO_Q12);
            let ratio_q12 = (f32::from(MIN_THROAT_LENGTH_RATIO_Q12) + ratio * span).round() as u16;
            return Some(VocalHarmonyMixerAction::SetVoiceThroatLengthQ12 {
                slot: slot_u8,
                ratio_q12,
            });
        }

        let dly_track = layout.voice_delay_track_rect(slot);
        if contains_point(dly_track, canvas_x, canvas_y) {
            let ratio =
                ((canvas_x - dly_track.origin.x) / dly_track.size.x.max(1.0)).clamp(0.0, 1.0);
            let delay_ms_q4 = (ratio * f32::from(MAX_MICRO_DELAY_MS_Q4)).round() as u16;
            return Some(VocalHarmonyMixerAction::SetVoiceMicroDelayQ4 {
                slot: slot_u8,
                delay_ms_q4,
            });
        }

        let pan_track = layout.voice_pan_track_rect(slot);
        if contains_point(pan_track, canvas_x, canvas_y) {
            let ratio =
                ((canvas_x - pan_track.origin.x) / pan_track.size.x.max(1.0)).clamp(0.0, 1.0);
            let span = f32::from(MAX_PAN_Q12 - MIN_PAN_Q12);
            let pan_q12 = (f32::from(MIN_PAN_Q12) + ratio * span).round() as i16;
            return Some(VocalHarmonyMixerAction::SetVoicePanQ12 {
                slot: slot_u8,
                pan_q12,
            });
        }

        let fader_track = layout.voice_fader_track_rect(slot);
        if contains_point(fader_track, canvas_x, canvas_y) {
            let norm = (1.0 - (canvas_y - fader_track.origin.y) / fader_track.size.y.max(1.0))
                .clamp(0.0, 1.0);
            let span = f32::from(MAX_GAIN_DBFS_Q8 - MIN_GAIN_DBFS_Q8);
            let gain_dbfs_q8 = (f32::from(MIN_GAIN_DBFS_Q8) + norm * span).round() as i16;
            return Some(VocalHarmonyMixerAction::SetVoiceGainDbfsQ8 {
                slot: slot_u8,
                gain_dbfs_q8,
            });
        }

        if contains_point(layout.voice_strip_rect(slot), canvas_x, canvas_y) {
            return Some(VocalHarmonyMixerAction::SelectVoice(slot_u8));
        }
    }

    if contains_point(layout.breath_toggle_rect(), canvas_x, canvas_y) {
        return Some(VocalHarmonyMixerAction::ToggleBreathProtection);
    }

    for idx in 0..4 {
        let track = layout.humanize_slider_track_rect(idx);
        if contains_point(track, canvas_x, canvas_y) {
            let ratio = ((canvas_x - track.origin.x) / track.size.x.max(1.0)).clamp(0.0, 1.0);
            return match idx {
                0 => Some(VocalHarmonyMixerAction::SetHumanizePitchSpread(
                    (ratio * f32::from(MAX_PITCH_CENTS_SPREAD)).round() as i16,
                )),
                1 => Some(VocalHarmonyMixerAction::SetHumanizeTimingSpread(
                    (ratio * f32::from(MAX_TIMING_MS_SPREAD)).round() as u16,
                )),
                2 => Some(VocalHarmonyMixerAction::SetHumanizeFormantDrift(
                    (ratio * f32::from(MAX_FORMANT_DRIFT_CENTS)).round() as i16,
                )),
                _ => Some(VocalHarmonyMixerAction::SetSibilanceBypassQ8(
                    (ratio * 255.0).round() as u8,
                )),
            };
        }
    }

    let end_midi = KEYBOARD_START_MIDI + KEYBOARD_KEY_COUNT;
    for midi in KEYBOARD_START_MIDI..end_midi {
        if is_black_key(midi % 12)
            && let Some(rect) = layout.keyboard_key_rect(midi)
            && contains_point(rect, canvas_x, canvas_y)
        {
            return Some(VocalHarmonyMixerAction::SetLeadReferenceMidi(midi));
        }
    }
    for midi in KEYBOARD_START_MIDI..end_midi {
        if !is_black_key(midi % 12)
            && let Some(rect) = layout.keyboard_key_rect(midi)
            && contains_point(rect, canvas_x, canvas_y)
        {
            return Some(VocalHarmonyMixerAction::SetLeadReferenceMidi(midi));
        }
    }

    None
}
