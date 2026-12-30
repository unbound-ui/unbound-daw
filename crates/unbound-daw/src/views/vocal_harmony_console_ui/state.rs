use unbound_ui::math::{Rect, Vec2};

use crate::views::studio_theme::ssot::DawThemeId;

pub const VOCAL_CONSOLE_MAX_PRIMITIVES: usize = 1050;
pub const VOCAL_CONSOLE_VOICE_COUNT: usize = 4;

pub const RETUNE_SPEED_MIN_MS: u16 = 0;
pub const RETUNE_SPEED_MAX_MS: u16 = 200;
pub const VOICE_INTERVAL_MIN_ST: i8 = -12;
pub const VOICE_INTERVAL_MAX_ST: i8 = 12;
pub const VOICE_FORMANT_MIN_CENTS: i16 = -1200;
pub const VOICE_FORMANT_MAX_CENTS: i16 = 1200;
pub const VOICE_GAIN_MIN_DB: f32 = -24.0;
pub const VOICE_GAIN_MAX_DB: f32 = 6.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConsoleScalePreset {
    #[default]
    Major,
    NaturalMinor,
    PentatonicMajor,
    Dorian,
    Chromatic,
}

impl ConsoleScalePreset {
    pub const ALL: [Self; 5] = [
        Self::Major,
        Self::NaturalMinor,
        Self::PentatonicMajor,
        Self::Dorian,
        Self::Chromatic,
    ];

    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Major => Self::NaturalMinor,
            Self::NaturalMinor => Self::PentatonicMajor,
            Self::PentatonicMajor => Self::Dorian,
            Self::Dorian => Self::Chromatic,
            Self::Chromatic => Self::Major,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AlignAuditionMode {
    Original,
    Aligned,
    #[default]
    SplitCompare,
}

impl AlignAuditionMode {
    pub const ALL: [Self; 3] = [Self::Original, Self::Aligned, Self::SplitCompare];
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConsoleVoiceStripState {
    pub voice_index: u8,
    pub enabled: bool,
    pub mute: bool,
    pub solo: bool,
    pub interval_semitones: i8,
    pub formant_shift_cents: i16,
    pub gain_db: f32,
    pub pan: f32,
    pub meter_level: f32,
}

impl ConsoleVoiceStripState {
    #[must_use]
    pub fn clamped(mut self) -> Self {
        self.interval_semitones = self
            .interval_semitones
            .clamp(VOICE_INTERVAL_MIN_ST, VOICE_INTERVAL_MAX_ST);
        self.formant_shift_cents = self
            .formant_shift_cents
            .clamp(VOICE_FORMANT_MIN_CENTS, VOICE_FORMANT_MAX_CENTS);
        self.gain_db = if self.gain_db.is_finite() {
            self.gain_db.clamp(VOICE_GAIN_MIN_DB, VOICE_GAIN_MAX_DB)
        } else {
            0.0
        };
        self.pan = if self.pan.is_finite() {
            self.pan.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        self.meter_level = if self.meter_level.is_finite() {
            self.meter_level.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MultitrackAlignPanelState {
    pub guide_track_index: usize,
    pub follow_track_index: usize,
    pub track_count: usize,
    pub time_tightness_pct: u8,
    pub pitch_tightness_pct: u8,
    pub mean_before_ms: f32,
    pub mean_after_ms: f32,
    pub audition_mode: AlignAuditionMode,
    pub aligned_ready: bool,
    pub transient_offsets_before: [f32; 16],
    pub transient_offsets_after: [f32; 16],
}

impl MultitrackAlignPanelState {
    #[must_use]
    pub fn showcase() -> Self {
        let before = [
            -32.0, 26.5, -19.0, 38.0, -28.5, 22.0, 41.5, -35.0, 18.5, -27.0, 33.0, -24.5, 29.0,
            -31.0, 21.5, -26.0,
        ];
        let after = [
            -3.2, 2.4, -1.8, 3.6, -2.5, 1.9, 4.1, -3.4, 1.5, -2.3, 3.1, -2.0, 2.6, -2.9, 1.7, -2.1,
        ];
        Self {
            guide_track_index: 0,
            follow_track_index: 1,
            track_count: 6,
            time_tightness_pct: 86,
            pitch_tightness_pct: 74,
            mean_before_ms: 28.4,
            mean_after_ms: 2.6,
            audition_mode: AlignAuditionMode::SplitCompare,
            aligned_ready: true,
            transient_offsets_before: before,
            transient_offsets_after: after,
        }
    }

    pub fn recompute_alignment(&mut self) {
        let tightness = f32::from(self.time_tightness_pct.min(100)) / 100.0;
        let residual_scale = 1.0 - tightness * 0.90;
        let mut sum_before = 0.0_f32;
        let mut sum_after = 0.0_f32;
        for idx in 0..16 {
            let b = if self.transient_offsets_before[idx].is_finite() {
                self.transient_offsets_before[idx].clamp(-60.0, 60.0)
            } else {
                0.0
            };
            self.transient_offsets_before[idx] = b;
            let a = b * residual_scale;
            self.transient_offsets_after[idx] = a;
            sum_before += b.abs();
            sum_after += a.abs();
        }
        self.mean_before_ms = sum_before / 16.0;
        self.mean_after_ms = sum_after / 16.0;
        self.aligned_ready = true;
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VocalHarmonyConsoleState {
    pub theme_id: DawThemeId,
    pub root_pc: u8,
    pub scale_preset: ConsoleScalePreset,
    pub correction_strength_pct: u8,
    pub retune_speed_ms: u16,
    pub vibrato_preserve_pct: u8,
    pub natural_drift_pct: u8,
    pub sibilance_sensitivity_pct: u8,
    pub lead_dry_gain_db: f32,
    pub lead_meter_level: f32,
    pub voices: [ConsoleVoiceStripState; VOCAL_CONSOLE_VOICE_COUNT],
    pub align_panel: MultitrackAlignPanelState,
}

impl VocalHarmonyConsoleState {
    #[must_use]
    pub fn full_load_showcase(theme_id: DawThemeId) -> Self {
        Self {
            theme_id,
            root_pc: 0,
            scale_preset: ConsoleScalePreset::Major,
            correction_strength_pct: 82,
            retune_speed_ms: 28,
            vibrato_preserve_pct: 68,
            natural_drift_pct: 42,
            sibilance_sensitivity_pct: 75,
            lead_dry_gain_db: 0.0,
            lead_meter_level: 0.78,
            voices: [
                ConsoleVoiceStripState {
                    voice_index: 0,
                    enabled: true,
                    mute: false,
                    solo: false,
                    interval_semitones: 4,
                    formant_shift_cents: 120,
                    gain_db: -3.5,
                    pan: -0.45,
                    meter_level: 0.68,
                },
                ConsoleVoiceStripState {
                    voice_index: 1,
                    enabled: true,
                    mute: false,
                    solo: true,
                    interval_semitones: 7,
                    formant_shift_cents: 45,
                    gain_db: -4.2,
                    pan: 0.42,
                    meter_level: 0.62,
                },
                ConsoleVoiceStripState {
                    voice_index: 2,
                    enabled: true,
                    mute: false,
                    solo: false,
                    interval_semitones: -5,
                    formant_shift_cents: -85,
                    gain_db: -5.0,
                    pan: -0.22,
                    meter_level: 0.54,
                },
                ConsoleVoiceStripState {
                    voice_index: 3,
                    enabled: true,
                    mute: true,
                    solo: false,
                    interval_semitones: -12,
                    formant_shift_cents: -210,
                    gain_db: -7.5,
                    pan: 0.18,
                    meter_level: 0.36,
                },
            ],
            align_panel: MultitrackAlignPanelState::showcase(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum VocalHarmonyConsoleAction {
    CycleRootPitchClass,
    CycleScalePreset,
    SetCorrectionStrength(u8),
    SetRetuneSpeedMs(u16),
    SetVibratoPreserve(u8),
    SetNaturalDrift(u8),
    SetSibilanceSensitivity(u8),
    SnapAllToScale,
    ToggleVoiceEnabled(u8),
    ToggleVoiceMute(u8),
    ToggleVoiceSolo(u8),
    NudgeVoiceInterval { voice_index: u8, delta: i8 },
    SetVoiceGainDb { voice_index: u8, gain_db: f32 },
    SetVoicePan { voice_index: u8, pan: f32 },
    SetAlignTimeTightness(u8),
    SetAlignPitchTightness(u8),
    RunMultitrackAlign,
    SetAlignAuditionMode(AlignAuditionMode),
}

pub fn apply_console_action(
    state: &mut VocalHarmonyConsoleState,
    action: &VocalHarmonyConsoleAction,
) {
    match action {
        VocalHarmonyConsoleAction::CycleRootPitchClass => {
            state.root_pc = (state.root_pc + 1) % 12;
        }
        VocalHarmonyConsoleAction::CycleScalePreset => {
            state.scale_preset = state.scale_preset.next();
        }
        VocalHarmonyConsoleAction::SetCorrectionStrength(pct) => {
            state.correction_strength_pct = (*pct).min(100);
        }
        VocalHarmonyConsoleAction::SetRetuneSpeedMs(ms) => {
            state.retune_speed_ms = (*ms).clamp(RETUNE_SPEED_MIN_MS, RETUNE_SPEED_MAX_MS);
        }
        VocalHarmonyConsoleAction::SetVibratoPreserve(pct) => {
            state.vibrato_preserve_pct = (*pct).min(100);
        }
        VocalHarmonyConsoleAction::SetNaturalDrift(pct) => {
            state.natural_drift_pct = (*pct).min(100);
        }
        VocalHarmonyConsoleAction::SetSibilanceSensitivity(pct) => {
            state.sibilance_sensitivity_pct = (*pct).min(100);
        }
        VocalHarmonyConsoleAction::SnapAllToScale => {
            state.correction_strength_pct = 100;
            if state.retune_speed_ms > 20 {
                state.retune_speed_ms = 15;
            }
        }
        VocalHarmonyConsoleAction::ToggleVoiceEnabled(idx) => {
            if let Some(voice) = state.voices.get_mut(*idx as usize) {
                voice.enabled = !voice.enabled;
            }
        }
        VocalHarmonyConsoleAction::ToggleVoiceMute(idx) => {
            if let Some(voice) = state.voices.get_mut(*idx as usize) {
                voice.mute = !voice.mute;
            }
        }
        VocalHarmonyConsoleAction::ToggleVoiceSolo(idx) => {
            if let Some(voice) = state.voices.get_mut(*idx as usize) {
                voice.solo = !voice.solo;
            }
        }
        VocalHarmonyConsoleAction::NudgeVoiceInterval { voice_index, delta } => {
            if let Some(voice) = state.voices.get_mut(*voice_index as usize) {
                let next = i16::from(voice.interval_semitones) + i16::from(*delta);
                voice.interval_semitones = next.clamp(
                    i16::from(VOICE_INTERVAL_MIN_ST),
                    i16::from(VOICE_INTERVAL_MAX_ST),
                ) as i8;
            }
        }
        VocalHarmonyConsoleAction::SetVoiceGainDb {
            voice_index,
            gain_db,
        } => {
            if gain_db.is_finite()
                && let Some(voice) = state.voices.get_mut(*voice_index as usize)
            {
                voice.gain_db = gain_db.clamp(VOICE_GAIN_MIN_DB, VOICE_GAIN_MAX_DB);
            }
        }
        VocalHarmonyConsoleAction::SetVoicePan { voice_index, pan } => {
            if pan.is_finite()
                && let Some(voice) = state.voices.get_mut(*voice_index as usize)
            {
                voice.pan = pan.clamp(-1.0, 1.0);
            }
        }
        VocalHarmonyConsoleAction::SetAlignTimeTightness(pct) => {
            state.align_panel.time_tightness_pct = (*pct).min(100);
        }
        VocalHarmonyConsoleAction::SetAlignPitchTightness(pct) => {
            state.align_panel.pitch_tightness_pct = (*pct).min(100);
        }
        VocalHarmonyConsoleAction::RunMultitrackAlign => {
            state.align_panel.recompute_alignment();
        }
        VocalHarmonyConsoleAction::SetAlignAuditionMode(mode) => {
            state.align_panel.audition_mode = *mode;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VoiceStripLayout {
    pub card_rect: Rect,
    pub enable_btn: Rect,
    pub mute_btn: Rect,
    pub solo_btn: Rect,
    pub interval_dec_btn: Rect,
    pub interval_inc_btn: Rect,
    pub formant_bar_rect: Rect,
    pub pan_track_rect: Rect,
    pub meter_rect: Rect,
    pub fader_track_rect: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VocalHarmonyConsoleLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub macro_panel_rect: Rect,
    pub root_btn_rect: Rect,
    pub scale_btn_rect: Rect,
    pub snap_btn_rect: Rect,
    pub macro_slider_tracks: [Rect; 5],
    pub mixer_panel_rect: Rect,
    pub lead_card_rect: Rect,
    pub lead_meter_rect: Rect,
    pub lead_fader_rect: Rect,
    pub voice_strips: [VoiceStripLayout; VOCAL_CONSOLE_VOICE_COUNT],
    pub align_panel_rect: Rect,
    pub align_time_track: Rect,
    pub align_pitch_track: Rect,
    pub align_run_btn: Rect,
    pub align_audition_btns: [Rect; 3],
    pub align_chart_rect: Rect,
}

impl VocalHarmonyConsoleLayout {
    #[must_use]
    pub fn compute(width: f32, height: f32) -> Self {
        let w = width.max(640.0);
        let h = height.max(520.0);
        let pad = 12.0_f32;
        let gap = 10.0_f32;
        let inner_w = (w - pad * 2.0).max(200.0);

        let header_h = 48.0_f32;
        let macro_h = 134.0_f32;
        let align_h = 208.0_f32;
        let mixer_h = (h - pad * 2.0 - header_h - macro_h - align_h - gap * 3.0).max(180.0);

        let root_rect = Rect::new(0.0, 0.0, w, h);
        let header_rect = Rect::new(pad, pad, inner_w, header_h);
        let macro_y = header_rect.origin.y + header_h + gap;
        let macro_panel_rect = Rect::new(pad, macro_y, inner_w, macro_h);
        let mixer_y = macro_y + macro_h + gap;
        let mixer_panel_rect = Rect::new(pad, mixer_y, inner_w, mixer_h);
        let align_y = mixer_y + mixer_h + gap;
        let align_panel_rect = Rect::new(pad, align_y, inner_w, align_h);

        let left_w = (inner_w * 0.27).clamp(240.0, 320.0);
        let selector_y = macro_y + 34.0;
        let half_btn_w = (left_w - 28.0 - 8.0) * 0.5;
        let root_btn_rect = Rect::new(pad + 14.0, selector_y, half_btn_w, 34.0);
        let scale_btn_rect = Rect::new(
            root_btn_rect.origin.x + half_btn_w + 8.0,
            selector_y,
            half_btn_w,
            34.0,
        );
        let snap_btn_rect = Rect::new(pad + 14.0, selector_y + 44.0, left_w - 28.0, 38.0);

        let sliders_x = pad + left_w + 10.0;
        let sliders_w = (inner_w - left_w - 24.0).max(200.0);
        let col3_w = (sliders_w - 20.0) / 3.0;
        let col2_w = (sliders_w - 10.0) * 0.5;
        let row1_track_y = macro_y + 56.0;
        let row2_track_y = macro_y + 104.0;

        let macro_slider_tracks = [
            Rect::new(sliders_x + 8.0, row1_track_y, col3_w - 16.0, 8.0),
            Rect::new(
                sliders_x + col3_w + 10.0 + 8.0,
                row1_track_y,
                col3_w - 16.0,
                8.0,
            ),
            Rect::new(
                sliders_x + (col3_w + 10.0) * 2.0 + 8.0,
                row1_track_y,
                col3_w - 16.0,
                8.0,
            ),
            Rect::new(sliders_x + 8.0, row2_track_y, col2_w - 16.0, 8.0),
            Rect::new(
                sliders_x + col2_w + 10.0 + 8.0,
                row2_track_y,
                col2_w - 16.0,
                8.0,
            ),
        ];

        let strip_top = mixer_y + 34.0;
        let strip_h = (mixer_h - 46.0).max(120.0);
        let strip_gap = 10.0_f32;
        let total_strips = 5.0_f32;
        let strip_w =
            ((inner_w - 28.0 - strip_gap * (total_strips - 1.0)) / total_strips).max(90.0);
        let strip_start_x = pad + 14.0;

        let lead_card_rect = Rect::new(strip_start_x, strip_top, strip_w, strip_h);
        let lead_body_y = strip_top + 66.0;
        let lead_body_h = (strip_h - 104.0).max(52.0);
        let lead_meter_rect = Rect::new(strip_start_x + 22.0, lead_body_y, 26.0, lead_body_h);
        let lead_fader_rect = Rect::new(
            strip_start_x + strip_w - 50.0,
            lead_body_y,
            10.0,
            lead_body_h,
        );

        let mut voice_strips = [VoiceStripLayout {
            card_rect: Rect::new(0.0, 0.0, 1.0, 1.0),
            enable_btn: Rect::new(0.0, 0.0, 1.0, 1.0),
            mute_btn: Rect::new(0.0, 0.0, 1.0, 1.0),
            solo_btn: Rect::new(0.0, 0.0, 1.0, 1.0),
            interval_dec_btn: Rect::new(0.0, 0.0, 1.0, 1.0),
            interval_inc_btn: Rect::new(0.0, 0.0, 1.0, 1.0),
            formant_bar_rect: Rect::new(0.0, 0.0, 1.0, 1.0),
            pan_track_rect: Rect::new(0.0, 0.0, 1.0, 1.0),
            meter_rect: Rect::new(0.0, 0.0, 1.0, 1.0),
            fader_track_rect: Rect::new(0.0, 0.0, 1.0, 1.0),
        }; VOCAL_CONSOLE_VOICE_COUNT];

        for (idx, strip) in voice_strips.iter_mut().enumerate() {
            let x = strip_start_x + (idx as f32 + 1.0) * (strip_w + strip_gap);
            let card_rect = Rect::new(x, strip_top, strip_w, strip_h);
            let inner_x = x + 10.0;
            let inner_card_w = (strip_w - 20.0).max(60.0);
            let btn_gap = 6.0_f32;
            let badge_w = ((inner_card_w - btn_gap * 2.0) / 3.0).max(20.0);
            let badge_y = strip_top + 32.0;

            let enable_btn = Rect::new(inner_x, badge_y, badge_w, 22.0);
            let mute_btn = Rect::new(inner_x + badge_w + btn_gap, badge_y, badge_w, 22.0);
            let solo_btn = Rect::new(inner_x + (badge_w + btn_gap) * 2.0, badge_y, badge_w, 22.0);

            let interval_y = badge_y + 30.0;
            let interval_dec_btn = Rect::new(inner_x, interval_y, 24.0, 22.0);
            let interval_inc_btn = Rect::new(inner_x + inner_card_w - 24.0, interval_y, 24.0, 22.0);

            let formant_bar_rect = Rect::new(inner_x, interval_y + 44.0, inner_card_w, 6.0);
            let pan_track_rect = Rect::new(inner_x, interval_y + 72.0, inner_card_w, 8.0);

            let lower_y = interval_y + 92.0;
            let lower_h = (strip_top + strip_h - lower_y - 32.0).max(46.0);
            let meter_rect = Rect::new(inner_x + 12.0, lower_y, 22.0, lower_h);
            let fader_track_rect = Rect::new(inner_x + inner_card_w - 38.0, lower_y, 10.0, lower_h);

            *strip = VoiceStripLayout {
                card_rect,
                enable_btn,
                mute_btn,
                solo_btn,
                interval_dec_btn,
                interval_inc_btn,
                formant_bar_rect,
                pan_track_rect,
                meter_rect,
                fader_track_rect,
            };
        }

        let align_left_w = (inner_w * 0.37).clamp(320.0, 440.0);
        let align_left_x = pad + 14.0;
        let align_track_w = (align_left_w - 28.0).max(160.0);
        let align_time_track = Rect::new(align_left_x, align_y + 84.0, align_track_w, 8.0);
        let align_pitch_track = Rect::new(align_left_x, align_y + 122.0, align_track_w, 8.0);

        let align_btn_y = align_y + 150.0;
        let run_w = (align_track_w * 0.34).max(90.0);
        let align_run_btn = Rect::new(align_left_x, align_btn_y, run_w, 38.0);

        let aud_x = align_left_x + run_w + 10.0;
        let aud_total_w = (align_track_w - run_w - 10.0).max(120.0);
        let aud_gap = 6.0_f32;
        let aud_w = ((aud_total_w - aud_gap * 2.0) / 3.0).max(36.0);
        let align_audition_btns = [
            Rect::new(aud_x, align_btn_y, aud_w, 38.0),
            Rect::new(aud_x + aud_w + aud_gap, align_btn_y, aud_w, 38.0),
            Rect::new(aud_x + (aud_w + aud_gap) * 2.0, align_btn_y, aud_w, 38.0),
        ];

        let chart_x = pad + align_left_w + 12.0;
        let chart_w = (inner_w - align_left_w - 26.0).max(200.0);
        let align_chart_rect = Rect::new(chart_x, align_y + 66.0, chart_w, align_h - 94.0);

        Self {
            root_rect,
            header_rect,
            macro_panel_rect,
            root_btn_rect,
            scale_btn_rect,
            snap_btn_rect,
            macro_slider_tracks,
            mixer_panel_rect,
            lead_card_rect,
            lead_meter_rect,
            lead_fader_rect,
            voice_strips,
            align_panel_rect,
            align_time_track,
            align_pitch_track,
            align_run_btn,
            align_audition_btns,
            align_chart_rect,
        }
    }

    #[must_use]
    pub fn rect_contains(rect: Rect, pt: Vec2) -> bool {
        pt.x >= rect.origin.x
            && pt.x <= rect.origin.x + rect.size.x
            && pt.y >= rect.origin.y
            && pt.y <= rect.origin.y + rect.size.y
    }
}
