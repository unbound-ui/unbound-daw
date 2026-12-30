use unbound_daw_core::vocal_harmony_model::{
    HarmonyDriveMode, MAX_HARMONY_VOICES, VocalHarmonyStudioState, VoiceRole,
};
use unbound_daw_dsp::vocal_harmony_engine_dsp::{
    TELEMETRY_ENV_BINS, VocalHarmonyTelemetrySnapshot,
};
use unbound_ui::math::{Rect, Vec2};

use crate::views::studio_theme::ssot::DawThemeId;
use crate::views::vocal_choir_stage_ui::copy::{
    COPY_PRESET_EIGHT_VOICE, COPY_PRESET_EMPTY, COPY_PRESET_SATB,
};

pub const MAX_CHOIR_VOICES: usize = MAX_HARMONY_VOICES;
pub const FORMANT_ENVELOPE_BINS: usize = TELEMETRY_ENV_BINS;

pub const VOCAL_CHOIR_STAGE_MAX_PRIMITIVES: usize = 1300;
pub const STAGE_DISC_MAX_PRIMITIVES: usize = 520;
pub const FORMANT_CURVE_MAX_PRIMITIVES: usize = 560;
pub const PROTECTION_PANEL_MAX_PRIMITIVES: usize = 160;

#[derive(Debug, Clone, PartialEq)]
pub struct ChoirVoiceNodeVm {
    pub slot: u8,
    pub role: VoiceRole,
    pub role_short: &'static str,
    pub name_zh: String,
    pub enabled: bool,
    pub muted: bool,
    pub soloed: bool,
    pub pan_norm: f32,
    pub depth_norm: f32,
    pub rms_db: f32,
    pub rms_norm: f32,
    pub formant_shift_semitones: f32,
    pub throat_length_ratio: f32,
    pub interval_semitones: i8,
    pub micro_delay_ms: f32,
    pub active_midi_note: u8,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BreathProtectionStatusVm {
    pub enabled: bool,
    pub sibilance_bypass_active: f32,
    pub sibilance_threshold_norm: f32,
    pub breath_floor_dbfs: f32,
    pub unvoiced_dry_mix_norm: f32,
    pub lead_dry_passthrough: bool,
}

impl Default for BreathProtectionStatusVm {
    fn default() -> Self {
        Self {
            enabled: true,
            sibilance_bypass_active: 0.42,
            sibilance_threshold_norm: 0.32,
            breath_floor_dbfs: -45.0,
            unvoiced_dry_mix_norm: 0.88,
            lead_dry_passthrough: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VocalChoirStageUiState {
    pub theme_id: DawThemeId,
    pub drive_mode_label_zh: String,
    pub preset_name_zh: String,
    pub lead_rms_norm: f32,
    pub voices: Vec<ChoirVoiceNodeVm>,
    pub selected_voice_slot: Option<u8>,
    pub dry_formant_env: [f32; FORMANT_ENVELOPE_BINS],
    pub shifted_formant_env: [f32; FORMANT_ENVELOPE_BINS],
    pub protection: BreathProtectionStatusVm,
}

#[derive(Debug, Clone, PartialEq)]
pub enum VocalChoirStageAction {
    SelectVoice(u8),
    SelectLeadCenter,
    MoveVoiceStage {
        slot: u8,
        pan_norm: f32,
        depth_norm: f32,
    },
    ToggleBreathProtection,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VocalChoirStageRenderStats {
    pub chrome_primitives: usize,
    pub stage_primitives: usize,
    pub formant_primitives: usize,
    pub protection_primitives: usize,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VocalChoirStageLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub stage_panel_rect: Rect,
    pub stage_disc_center: Vec2,
    pub stage_disc_radius: f32,
    pub stage_footer_rect: Rect,
    pub formant_panel_rect: Rect,
    pub formant_plot_rect: Rect,
    pub protection_panel_rect: Rect,
    pub protection_toggle_rect: Rect,
    pub protection_meter_rect: Rect,
}

impl VocalChoirStageLayout {
    #[must_use]
    pub fn compute(viewport_size: Vec2) -> Self {
        let width = if viewport_size.x.is_finite() {
            viewport_size.x.max(640.0)
        } else {
            1024.0
        };
        let height = if viewport_size.y.is_finite() {
            viewport_size.y.max(480.0)
        } else {
            720.0
        };

        let pad = 12.0;
        let gap = 12.0;
        let header_h = 44.0;

        let root_rect = Rect::new(0.0, 0.0, width, height);
        let header_rect = Rect::new(pad, pad, width - pad * 2.0, header_h);

        let content_top = header_rect.origin.y + header_rect.size.y + gap;
        let content_h = (height - content_top - pad).max(320.0);
        let content_w = (width - pad * 2.0).max(580.0);

        let stage_w = ((content_w - gap) * 0.47).clamp(280.0, 580.0);
        let right_w = (content_w - gap - stage_w).max(280.0);

        let stage_panel_rect = Rect::new(pad, content_top, stage_w, content_h);
        let stage_footer_h = 56.0;
        let stage_footer_rect = Rect::new(
            stage_panel_rect.origin.x + 12.0,
            stage_panel_rect.origin.y + stage_panel_rect.size.y - stage_footer_h - 10.0,
            stage_panel_rect.size.x - 24.0,
            stage_footer_h,
        );

        let disc_area_top = stage_panel_rect.origin.y + 52.0;
        let disc_area_bottom = stage_footer_rect.origin.y - 18.0;
        let disc_area_h = (disc_area_bottom - disc_area_top).max(160.0);
        let disc_area_w = (stage_panel_rect.size.x - 36.0).max(160.0);
        let stage_disc_radius = (disc_area_w.min(disc_area_h) * 0.45).max(72.0);
        let stage_disc_center = Vec2::new(
            stage_panel_rect.origin.x + stage_panel_rect.size.x * 0.5,
            disc_area_top + disc_area_h * 0.52,
        );

        let right_x = stage_panel_rect.origin.x + stage_panel_rect.size.x + gap;
        let protection_h = (content_h * 0.29).clamp(146.0, 196.0);
        let formant_h = (content_h - gap - protection_h).max(180.0);

        let formant_panel_rect = Rect::new(right_x, content_top, right_w, formant_h);
        let formant_plot_rect = Rect::new(
            formant_panel_rect.origin.x + 48.0,
            formant_panel_rect.origin.y + 74.0,
            (formant_panel_rect.size.x - 66.0).max(120.0),
            (formant_panel_rect.size.y - 110.0).max(90.0),
        );

        let protection_panel_rect = Rect::new(
            right_x,
            formant_panel_rect.origin.y + formant_panel_rect.size.y + gap,
            right_w,
            protection_h,
        );
        let protection_toggle_rect = Rect::new(
            protection_panel_rect.origin.x + protection_panel_rect.size.x - 108.0,
            protection_panel_rect.origin.y + 12.0,
            94.0,
            24.0,
        );
        let protection_meter_rect = Rect::new(
            protection_panel_rect.origin.x + 14.0,
            protection_panel_rect.origin.y + 58.0,
            (protection_panel_rect.size.x - 28.0).max(120.0),
            24.0,
        );

        Self {
            root_rect,
            header_rect,
            stage_panel_rect,
            stage_disc_center,
            stage_disc_radius,
            stage_footer_rect,
            formant_panel_rect,
            formant_plot_rect,
            protection_panel_rect,
            protection_toggle_rect,
            protection_meter_rect,
        }
    }

    #[must_use]
    pub fn lead_center_pos(&self) -> Vec2 {
        Vec2::new(
            self.stage_disc_center.x,
            self.stage_disc_center.y + self.stage_disc_radius * 0.62,
        )
    }

    #[must_use]
    pub fn stage_point_for_voice(&self, pan_norm: f32, depth_norm: f32) -> Vec2 {
        let pan = if pan_norm.is_finite() {
            pan_norm.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let depth = if depth_norm.is_finite() {
            depth_norm.clamp(0.0, 1.0)
        } else {
            0.0
        };

        let angle = pan * 1.22;
        let radial = (0.18 + depth * 0.72) * self.stage_disc_radius;
        let anchor = self.lead_center_pos();
        let raw = Vec2::new(
            anchor.x + angle.sin() * radial,
            anchor.y - angle.cos() * radial * 1.08,
        );
        self.clamp_point_inside_disc(raw)
    }

    #[must_use]
    pub fn clamp_point_inside_disc(&self, point: Vec2) -> Vec2 {
        let dx = point.x - self.stage_disc_center.x;
        let dy = point.y - self.stage_disc_center.y;
        let max_r = (self.stage_disc_radius - 16.0).max(12.0);
        let dist = (dx * dx + dy * dy).sqrt();
        if dist > max_r && dist > 1e-4 {
            let scale = max_r / dist;
            Vec2::new(
                self.stage_disc_center.x + dx * scale,
                self.stage_disc_center.y + dy * scale,
            )
        } else {
            point
        }
    }

    #[must_use]
    pub fn stage_point_to_pan_depth(&self, point: Vec2) -> (f32, f32) {
        let anchor = self.lead_center_pos();
        let dx = point.x - anchor.x;
        let dy = (anchor.y - point.y) / 1.08;
        let radial = (dx * dx + dy * dy).sqrt();
        let angle = dx.atan2(dy.max(1.0));
        let pan = (angle / 1.22).clamp(-1.0, 1.0);
        let norm_r = radial / self.stage_disc_radius.max(1.0);
        let depth = ((norm_r - 0.18) / 0.72).clamp(0.0, 1.0);
        (pan, depth)
    }
}

impl VocalChoirStageUiState {
    #[must_use]
    pub fn enabled_voice_count(&self) -> usize {
        self.voices.iter().filter(|v| v.enabled).count()
    }

    #[must_use]
    pub fn selected_voice(&self) -> Option<&ChoirVoiceNodeVm> {
        let slot = self.selected_voice_slot?;
        self.voices.iter().find(|v| v.slot == slot && v.enabled)
    }

    #[must_use]
    pub fn from_studio_state_and_telemetry(
        theme_id: DawThemeId,
        studio: &VocalHarmonyStudioState,
        telemetry: &VocalHarmonyTelemetrySnapshot,
        selected_slot: Option<u8>,
    ) -> Self {
        let mut voices = Vec::with_capacity(MAX_CHOIR_VOICES);
        for slot in 0..MAX_CHOIR_VOICES as u8 {
            if let Some(cfg) = studio.voice(slot) {
                let rms_db = telemetry.voice_rms_db[usize::from(slot)];
                voices.push(ChoirVoiceNodeVm {
                    slot,
                    role: cfg.role,
                    role_short: cfg.role.short_label(),
                    name_zh: cfg.role.label_zh().to_string(),
                    enabled: cfg.enabled,
                    muted: cfg.mute,
                    soloed: cfg.solo,
                    pan_norm: cfg.pan_f32().clamp(-1.0, 1.0),
                    depth_norm: cfg.depth_f32().clamp(0.0, 1.0),
                    rms_db,
                    rms_norm: rms_db_to_norm(rms_db),
                    formant_shift_semitones: f32::from(cfg.formant_shift_cents) / 100.0,
                    throat_length_ratio: cfg.throat_ratio_f32().clamp(0.5, 2.0),
                    interval_semitones: cfg.interval_semitones,
                    micro_delay_ms: cfg.micro_delay_ms_f32(),
                    active_midi_note: telemetry.active_midi_notes[usize::from(slot)],
                });
            }
        }

        let resolved_selection = selected_slot
            .filter(|s| voices.iter().any(|v| v.slot == *s && v.enabled))
            .or_else(|| voices.iter().find(|v| v.enabled).map(|v| v.slot));

        let preset_name_zh = studio
            .active_preset_id
            .as_deref()
            .map(preset_display_name)
            .unwrap_or_else(|| COPY_PRESET_SATB.to_string());

        Self {
            theme_id,
            drive_mode_label_zh: studio.drive_mode.label_zh().to_string(),
            preset_name_zh,
            lead_rms_norm: 0.72,
            voices,
            selected_voice_slot: resolved_selection,
            dry_formant_env: sanitize_envelope(telemetry.dry_formant_env),
            shifted_formant_env: sanitize_envelope(telemetry.shifted_formant_env),
            protection: BreathProtectionStatusVm {
                enabled: studio.breath_protection.enabled,
                sibilance_bypass_active: if telemetry.sibilance_bypass_active.is_finite() {
                    telemetry.sibilance_bypass_active.clamp(0.0, 1.0)
                } else {
                    0.0
                },
                sibilance_threshold_norm: f32::from(studio.breath_protection.sibilance_bypass_q8)
                    / 255.0,
                breath_floor_dbfs: f32::from(studio.breath_protection.breath_floor_dbfs_q8) / 256.0,
                unvoiced_dry_mix_norm: f32::from(studio.breath_protection.unvoiced_dry_mix_q8)
                    / 255.0,
                lead_dry_passthrough: studio.lead_dry_passthrough,
            },
        }
    }

    #[must_use]
    pub fn empty_stage(theme_id: DawThemeId) -> Self {
        let dry = synthesize_vocal_envelope(0.0, 1.0);
        Self {
            theme_id,
            drive_mode_label_zh: HarmonyDriveMode::ScaleLock.label_zh().to_string(),
            preset_name_zh: COPY_PRESET_EMPTY.to_string(),
            lead_rms_norm: 0.45,
            voices: Vec::new(),
            selected_voice_slot: None,
            dry_formant_env: dry,
            shifted_formant_env: dry,
            protection: BreathProtectionStatusVm {
                enabled: true,
                sibilance_bypass_active: 0.12,
                sibilance_threshold_norm: 0.32,
                breath_floor_dbfs: -48.0,
                unvoiced_dry_mix_norm: 0.90,
                lead_dry_passthrough: true,
            },
        }
    }

    #[must_use]
    pub fn satb_quartet_showcase(theme_id: DawThemeId) -> Self {
        let specs: [DemoVoiceSpec; 4] = [
            (
                0,
                VoiceRole::Soprano,
                -0.58,
                0.32,
                -8.5,
                2.4,
                0.86,
                4,
                8.5,
                68,
            ),
            (
                1,
                VoiceRole::Alto,
                -0.22,
                0.48,
                -10.2,
                0.8,
                0.96,
                0,
                11.0,
                64,
            ),
            (
                2,
                VoiceRole::Tenor,
                0.24,
                0.50,
                -11.0,
                -1.6,
                1.12,
                -5,
                13.5,
                59,
            ),
            (
                3,
                VoiceRole::Bass,
                0.62,
                0.68,
                -12.4,
                -3.5,
                1.28,
                -12,
                16.0,
                52,
            ),
        ];

        let voices: Vec<ChoirVoiceNodeVm> = specs
            .into_iter()
            .map(
                |(slot, role, pan, depth, rms_db, formant_st, throat, interval, delay, midi)| {
                    ChoirVoiceNodeVm {
                        slot,
                        role,
                        role_short: role.short_label(),
                        name_zh: role.label_zh().to_string(),
                        enabled: true,
                        muted: false,
                        soloed: false,
                        pan_norm: pan,
                        depth_norm: depth,
                        rms_db,
                        rms_norm: rms_db_to_norm(rms_db),
                        formant_shift_semitones: formant_st,
                        throat_length_ratio: throat,
                        interval_semitones: interval,
                        micro_delay_ms: delay,
                        active_midi_note: midi,
                    }
                },
            )
            .collect();

        let dry = synthesize_vocal_envelope(0.0, 1.0);
        let shifted = synthesize_vocal_envelope(2.4, 0.86);

        Self {
            theme_id,
            drive_mode_label_zh: HarmonyDriveMode::AutoSatbSolver.label_zh().to_string(),
            preset_name_zh: COPY_PRESET_SATB.to_string(),
            lead_rms_norm: 0.78,
            voices,
            selected_voice_slot: Some(0),
            dry_formant_env: dry,
            shifted_formant_env: shifted,
            protection: BreathProtectionStatusVm {
                enabled: true,
                sibilance_bypass_active: 0.56,
                sibilance_threshold_norm: 0.34,
                breath_floor_dbfs: -44.0,
                unvoiced_dry_mix_norm: 0.88,
                lead_dry_passthrough: true,
            },
        }
    }

    #[must_use]
    pub fn eight_voice_choir_showcase(theme_id: DawThemeId) -> Self {
        let specs: [DemoVoiceSpec; 8] = [
            (
                0,
                VoiceRole::Soprano,
                -0.78,
                0.30,
                -7.8,
                2.8,
                0.84,
                7,
                7.5,
                71,
            ),
            (
                1,
                VoiceRole::Alto,
                -0.44,
                0.44,
                -9.4,
                1.2,
                0.94,
                4,
                10.5,
                68,
            ),
            (
                2,
                VoiceRole::Tenor,
                0.42,
                0.46,
                -10.1,
                -1.8,
                1.14,
                -5,
                13.0,
                59,
            ),
            (
                3,
                VoiceRole::Bass,
                0.76,
                0.62,
                -11.8,
                -3.6,
                1.30,
                -12,
                16.5,
                52,
            ),
            (
                4,
                VoiceRole::DoubleHigh,
                -0.58,
                0.72,
                -13.2,
                3.8,
                0.78,
                12,
                19.0,
                76,
            ),
            (
                5,
                VoiceRole::DoubleLow,
                0.56,
                0.82,
                -14.0,
                -4.4,
                1.38,
                -12,
                22.5,
                48,
            ),
            (
                6,
                VoiceRole::Custom(6),
                -0.18,
                0.68,
                -12.6,
                0.6,
                1.02,
                3,
                15.0,
                67,
            ),
            (
                7,
                VoiceRole::Custom(7),
                0.18,
                0.78,
                -13.5,
                -0.9,
                1.08,
                -3,
                18.0,
                61,
            ),
        ];

        let voices: Vec<ChoirVoiceNodeVm> = specs
            .into_iter()
            .map(
                |(slot, role, pan, depth, rms_db, formant_st, throat, interval, delay, midi)| {
                    ChoirVoiceNodeVm {
                        slot,
                        role,
                        role_short: role.short_label(),
                        name_zh: role.label_zh().to_string(),
                        enabled: true,
                        muted: false,
                        soloed: false,
                        pan_norm: pan,
                        depth_norm: depth,
                        rms_db,
                        rms_norm: rms_db_to_norm(rms_db),
                        formant_shift_semitones: formant_st,
                        throat_length_ratio: throat,
                        interval_semitones: interval,
                        micro_delay_ms: delay,
                        active_midi_note: midi,
                    }
                },
            )
            .collect();

        let dry = synthesize_vocal_envelope(0.0, 1.0);
        let shifted = synthesize_vocal_envelope(2.8, 0.84);

        Self {
            theme_id,
            drive_mode_label_zh: HarmonyDriveMode::AutoSatbSolver.label_zh().to_string(),
            preset_name_zh: COPY_PRESET_EIGHT_VOICE.to_string(),
            lead_rms_norm: 0.82,
            voices,
            selected_voice_slot: Some(0),
            dry_formant_env: dry,
            shifted_formant_env: shifted,
            protection: BreathProtectionStatusVm {
                enabled: true,
                sibilance_bypass_active: 0.68,
                sibilance_threshold_norm: 0.32,
                breath_floor_dbfs: -42.0,
                unvoiced_dry_mix_norm: 0.92,
                lead_dry_passthrough: true,
            },
        }
    }

    pub fn refresh_shifted_envelope_from_selection(&mut self) {
        if let Some(voice) = self.selected_voice().cloned() {
            self.shifted_formant_env =
                synthesize_vocal_envelope(voice.formant_shift_semitones, voice.throat_length_ratio);
        } else {
            self.shifted_formant_env = self.dry_formant_env;
        }
    }
}

pub fn apply_stage_action(state: &mut VocalChoirStageUiState, action: &VocalChoirStageAction) {
    match *action {
        VocalChoirStageAction::SelectVoice(slot) => {
            if state.voices.iter().any(|v| v.slot == slot && v.enabled) {
                state.selected_voice_slot = Some(slot);
                state.refresh_shifted_envelope_from_selection();
            }
        }
        VocalChoirStageAction::SelectLeadCenter => {
            state.selected_voice_slot = None;
            state.refresh_shifted_envelope_from_selection();
        }
        VocalChoirStageAction::MoveVoiceStage {
            slot,
            pan_norm,
            depth_norm,
        } => {
            if let Some(voice) = state.voices.iter_mut().find(|v| v.slot == slot) {
                voice.pan_norm = if pan_norm.is_finite() {
                    pan_norm.clamp(-1.0, 1.0)
                } else {
                    voice.pan_norm
                };
                voice.depth_norm = if depth_norm.is_finite() {
                    depth_norm.clamp(0.0, 1.0)
                } else {
                    voice.depth_norm
                };
                state.selected_voice_slot = Some(slot);
            }
        }
        VocalChoirStageAction::ToggleBreathProtection => {
            state.protection.enabled = !state.protection.enabled;
        }
    }
}

#[must_use]
pub fn rms_db_to_norm(rms_db: f32) -> f32 {
    if !rms_db.is_finite() {
        return 0.0;
    }
    ((rms_db + 60.0) / 60.0).clamp(0.0, 1.0)
}

#[must_use]
pub fn synthesize_vocal_envelope(
    formant_shift_semitones: f32,
    throat_length_ratio: f32,
) -> [f32; FORMANT_ENVELOPE_BINS] {
    let shift_ratio = 2.0_f32.powf(formant_shift_semitones.clamp(-12.0, 12.0) / 12.0);
    let throat = throat_length_ratio.clamp(0.5, 2.0);
    let warp = (shift_ratio / throat).clamp(0.42, 2.4);

    let peaks: [(f32, f32, f32); 4] = [
        (0.18, 0.86, 0.075),
        (0.41, 0.78, 0.085),
        (0.64, 0.62, 0.090),
        (0.84, 0.44, 0.095),
    ];

    let mut out = [0.0_f32; FORMANT_ENVELOPE_BINS];
    for (idx, slot) in out.iter_mut().enumerate() {
        let x = idx as f32 / (FORMANT_ENVELOPE_BINS.saturating_sub(1)) as f32;
        let warped_x = (x / warp).clamp(0.0, 1.25);
        let mut energy = 0.10 + 0.06 * (1.0 - x);
        for (center, amp, sigma) in peaks {
            let d = (warped_x - center) / sigma;
            energy += amp * (-0.5 * d * d).exp();
        }
        *slot = energy.clamp(0.04, 0.98);
    }
    out
}

#[must_use]
fn sanitize_envelope(raw: [f32; FORMANT_ENVELOPE_BINS]) -> [f32; FORMANT_ENVELOPE_BINS] {
    let mut out = [0.0_f32; FORMANT_ENVELOPE_BINS];
    let mut max_val = 0.0_f32;
    for (idx, &v) in raw.iter().enumerate() {
        let clean = if v.is_finite() { v.max(0.0) } else { 0.0 };
        out[idx] = clean;
        if clean > max_val {
            max_val = clean;
        }
    }
    if max_val > 1.0 {
        for v in &mut out {
            *v = (*v / max_val).clamp(0.0, 1.0);
        }
    }
    out
}

type DemoVoiceSpec = (u8, VoiceRole, f32, f32, f32, f32, f32, i8, f32, u8);

#[must_use]
fn preset_display_name(preset_id: &str) -> String {
    match preset_id {
        "satb_chorale" => COPY_PRESET_SATB.to_string(),
        "eight_voice_wide_choir" => COPY_PRESET_EIGHT_VOICE.to_string(),
        "modern_pop_double" => "现代流行双轨加厚".to_string(),
        "gender_formant_swap" => "男女声部共振峰互换".to_string(),
        _ => COPY_PRESET_SATB.to_string(),
    }
}
