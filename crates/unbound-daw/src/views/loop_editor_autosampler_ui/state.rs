use std::collections::BTreeMap;

use unbound_ui::math::Rect;

use crate::views::loop_editor_autosampler_ui::copy::{
    COPY_PHASE_CANCELLED, COPY_PHASE_CAPTURING, COPY_PHASE_COMPLETED, COPY_PHASE_CONFIGURING,
    COPY_PHASE_TRIMMING, COPY_STATUS_DEFAULT_JOB, COPY_STATUS_DEFAULT_ZONE,
    COPY_STATUS_EXPORT_READY,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const LOOP_EDITOR_AUTOSAMPLER_MAX_PRIMITIVES: usize = 1050;
pub const KEYZONE_MAPPER_MAX_PRIMITIVES_BUDGET: usize = 1300;
pub const INSTRUMENT_BUILDER_COMBINED_MAX_PRIMITIVES: usize = 2400;
pub const SEAM_WAVE_POINTS: usize = 64;
pub const OVERVIEW_MAX_BINS: usize = 64;
pub const FILTER_MODE_COUNT: u8 = 5;
pub const MACRO_PARAM_COUNT: u8 = 8;
pub const MIN_LOOP_SPAN_NORM: f32 = 0.04;
pub const MAX_CROSSFADE_MS: f32 = 250.0;

#[must_use]
pub const fn autosamp_ui_key(tag: &str) -> u64 {
    let bytes = tag.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const KEY_AUTOSAMP_ROOT: u64 = autosamp_ui_key("daw_loop_autosamp_root");
pub const KEY_AUTOSAMP_HEADER: u64 = autosamp_ui_key("daw_loop_autosamp_header");
pub const KEY_AUTOSAMP_CANVAS: u64 = autosamp_ui_key("daw_loop_autosamp_canvas");
pub const KEY_AUTOSAMP_FOOTER: u64 = autosamp_ui_key("daw_loop_autosamp_footer");
pub const KEY_AUTOSAMP_BEST_LOOP_BTN: u64 = autosamp_ui_key("daw_loop_autosamp_best_loop_btn");
pub const KEY_AUTOSAMP_YIN_TUNE_BTN: u64 = autosamp_ui_key("daw_loop_autosamp_yin_tune_btn");
pub const KEY_AUTOSAMP_START_BTN: u64 = autosamp_ui_key("daw_loop_autosamp_start_btn");
pub const KEY_AUTOSAMP_CANCEL_BTN: u64 = autosamp_ui_key("daw_loop_autosamp_cancel_btn");
pub const KEY_AUTOSAMP_EXPORT_BTN: u64 = autosamp_ui_key("daw_loop_autosamp_export_btn");
pub const KEY_AUTOSAMP_LEGATO_BTN: u64 = autosamp_ui_key("daw_loop_autosamp_legato_btn");

#[must_use]
pub fn sanitize_unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[must_use]
pub fn sanitize_signed_unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoSamplerWizardPhase {
    Configuring,
    Capturing,
    TrimmingAndTuning,
    Completed,
    Cancelled,
}

impl AutoSamplerWizardPhase {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Configuring => COPY_PHASE_CONFIGURING,
            Self::Capturing => COPY_PHASE_CAPTURING,
            Self::TrimmingAndTuning => COPY_PHASE_TRIMMING,
            Self::Completed => COPY_PHASE_COMPLETED,
            Self::Cancelled => COPY_PHASE_CANCELLED,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoopSeamEditorVm {
    pub zone_label_zh: String,
    pub overview_peaks: Vec<f32>,
    pub loop_start_norm: f32,
    pub loop_end_norm: f32,
    pub crossfade_ms: f32,
    pub seam_correlation: f32,
    pub detected_pitch_label_zh: String,
    pub fine_tune_cents: i16,
    pub pre_seam_wave: [f32; SEAM_WAVE_POINTS],
    pub post_seam_wave: [f32; SEAM_WAVE_POINTS],
    pub blended_seam_wave: [f32; SEAM_WAVE_POINTS],
}

impl LoopSeamEditorVm {
    #[must_use]
    pub fn sanitized_loop_bounds(&self) -> (f32, f32) {
        let mut s = sanitize_unit(self.loop_start_norm);
        let mut e = sanitize_unit(self.loop_end_norm);
        if e < s {
            std::mem::swap(&mut s, &mut e);
        }
        if e - s < MIN_LOOP_SPAN_NORM {
            if s + MIN_LOOP_SPAN_NORM <= 1.0 {
                e = s + MIN_LOOP_SPAN_NORM;
            } else {
                e = 1.0;
                s = (1.0 - MIN_LOOP_SPAN_NORM).max(0.0);
            }
        }
        (s, e)
    }

    #[must_use]
    pub fn seam_discontinuity(&self) -> f32 {
        let mid = SEAM_WAVE_POINTS / 2;
        let left = sanitize_signed_unit(self.pre_seam_wave[mid.saturating_sub(1)]);
        let right = sanitize_signed_unit(self.post_seam_wave[mid]);
        (right - left).abs()
    }

    pub fn recompute_blended_seam(&mut self) {
        let xf_factor =
            (self.crossfade_ms.clamp(0.0, MAX_CROSSFADE_MS) / MAX_CROSSFADE_MS).clamp(0.15, 1.0);
        for i in 0..SEAM_WAVE_POINTS {
            let u = (i as f32 + 0.5) / (SEAM_WAVE_POINTS as f32);
            let angle = std::f32::consts::FRAC_PI_2 * u;
            let g_out = angle.cos();
            let g_in = angle.sin();
            let pre = sanitize_signed_unit(self.pre_seam_wave[i]);
            let post = sanitize_signed_unit(self.post_seam_wave[i]);
            let blended = (g_out * pre + g_in * post) * (0.85 + 0.15 * xf_factor);
            self.blended_seam_wave[i] = blended.clamp(-1.0, 1.0);
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutoSamplerWizardVm {
    pub phase: AutoSamplerWizardPhase,
    pub low_key_label: String,
    pub high_key_label: String,
    pub pitch_step_semitones: u8,
    pub velocity_layer_count: u8,
    pub round_robin_takes: u8,
    pub sustain_ms: u32,
    pub tail_ms: u32,
    pub auto_trim_db: f32,
    pub completed_jobs: u16,
    pub total_jobs: u16,
    pub current_job_summary_zh: String,
}

impl AutoSamplerWizardVm {
    #[must_use]
    pub fn progress_norm(&self) -> f32 {
        if self.total_jobs == 0 {
            return 0.0;
        }
        (f32::from(self.completed_jobs.min(self.total_jobs)) / f32::from(self.total_jobs))
            .clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SynthMacroControlVm {
    pub attack_norm: f32,
    pub hold_norm: f32,
    pub decay_norm: f32,
    pub sustain_norm: f32,
    pub release_norm: f32,
    pub filter_mode_index: u8,
    pub cutoff_norm: f32,
    pub resonance_norm: f32,
    pub legato_enabled: bool,
    pub glide_norm: f32,
}

impl SynthMacroControlVm {
    #[must_use]
    pub fn macro_value(&self, param_index: u8) -> f32 {
        match param_index {
            0 => sanitize_unit(self.attack_norm),
            1 => sanitize_unit(self.hold_norm),
            2 => sanitize_unit(self.decay_norm),
            3 => sanitize_unit(self.sustain_norm),
            4 => sanitize_unit(self.release_norm),
            5 => sanitize_unit(self.cutoff_norm),
            6 => sanitize_unit(self.resonance_norm),
            _ => sanitize_unit(self.glide_norm),
        }
    }

    pub fn set_macro_value(&mut self, param_index: u8, value_norm: f32) -> bool {
        let clamped = sanitize_unit(value_norm);
        let slot = match param_index {
            0 => &mut self.attack_norm,
            1 => &mut self.hold_norm,
            2 => &mut self.decay_norm,
            3 => &mut self.sustain_norm,
            4 => &mut self.release_norm,
            5 => &mut self.cutoff_norm,
            6 => &mut self.resonance_norm,
            7 => &mut self.glide_norm,
            _ => return false,
        };
        if (*slot - clamped).abs() < 1e-5 {
            return false;
        }
        *slot = clamped;
        true
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoopEditorAutoSamplerUiState {
    pub theme_id: DawThemeId,
    pub loop_editor: LoopSeamEditorVm,
    pub wizard: AutoSamplerWizardVm,
    pub synth_macro: SynthMacroControlVm,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LoopEditorAutoSamplerAction {
    SetLoopBoundsNorm { start_norm: f32, end_norm: f32 },
    SetCrossfadeMs(f32),
    TriggerAutoBestLoop,
    TriggerYinAutoTune,
    StartAutoSamplerCapture,
    CancelAutoSamplerCapture,
    TriggerExportSfz2,
    SetMacroParam { param_index: u8, value_norm: f32 },
    SelectFilterMode(u8),
    ToggleLegatoGlide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopAutoSamplerRenderStats {
    pub total_primitives: usize,
    pub seam_editor_primitives: usize,
    pub wizard_primitives: usize,
    pub macro_panel_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoopEditorCanvasLayout {
    pub outer: Rect,
    pub seam_section: Rect,
    pub overview_rect: Rect,
    pub zoom_rect: Rect,
    pub wizard_section: Rect,
    pub macro_section: Rect,
    pub filter_mode_rects: [Rect; FILTER_MODE_COUNT as usize],
    pub macro_slider_rects: [Rect; MACRO_PARAM_COUNT as usize],
    pub wizard_start_btn: Rect,
    pub wizard_cancel_btn: Rect,
    pub wizard_export_btn: Rect,
    pub legato_toggle_btn: Rect,
}

impl LoopEditorAutoSamplerUiState {
    #[must_use]
    pub fn new_full_load_sample(theme_id: DawThemeId) -> Self {
        let mut overview_peaks = Vec::with_capacity(OVERVIEW_MAX_BINS);
        for i in 0..OVERVIEW_MAX_BINS {
            let t = i as f32 / OVERVIEW_MAX_BINS as f32;
            let attack = (t * 14.0).min(1.0);
            let decay = (-t * 1.15).exp();
            let ripple = 0.72 + 0.28 * (t * 37.0).sin().abs();
            overview_peaks.push((attack * decay * ripple).clamp(0.08, 0.98));
        }

        let mut pre_seam_wave = [0.0_f32; SEAM_WAVE_POINTS];
        let mut post_seam_wave = [0.0_f32; SEAM_WAVE_POINTS];
        for i in 0..SEAM_WAVE_POINTS {
            let phase = (i as f32 / SEAM_WAVE_POINTS as f32) * std::f32::consts::TAU * 2.0;
            let pre = 0.68 * phase.sin() + 0.24 * (phase * 2.0 + 0.18).sin();
            let post = 0.66 * (phase + 0.05).sin() + 0.23 * (phase * 2.0 + 0.22).sin();
            pre_seam_wave[i] = pre.clamp(-1.0, 1.0);
            post_seam_wave[i] = post.clamp(-1.0, 1.0);
        }

        let mut loop_editor = LoopSeamEditorVm {
            zone_label_zh: COPY_STATUS_DEFAULT_ZONE.to_string(),
            overview_peaks,
            loop_start_norm: 0.24,
            loop_end_norm: 0.78,
            crossfade_ms: 42.5,
            seam_correlation: 0.992,
            detected_pitch_label_zh: "A3 · 220.0 赫兹".to_string(),
            fine_tune_cents: -4,
            pre_seam_wave,
            post_seam_wave,
            blended_seam_wave: [0.0; SEAM_WAVE_POINTS],
        };
        loop_editor.recompute_blended_seam();

        let wizard = AutoSamplerWizardVm {
            phase: AutoSamplerWizardPhase::Capturing,
            low_key_label: "C2".to_string(),
            high_key_label: "C6".to_string(),
            pitch_step_semitones: 3,
            velocity_layer_count: 4,
            round_robin_takes: 2,
            sustain_ms: 2400,
            tail_ms: 1200,
            auto_trim_db: -60.0,
            completed_jobs: 54,
            total_jobs: 96,
            current_job_summary_zh: COPY_STATUS_DEFAULT_JOB.to_string(),
        };

        let synth_macro = SynthMacroControlVm {
            attack_norm: 0.14,
            hold_norm: 0.18,
            decay_norm: 0.42,
            sustain_norm: 0.72,
            release_norm: 0.36,
            filter_mode_index: 0,
            cutoff_norm: 0.68,
            resonance_norm: 0.28,
            legato_enabled: true,
            glide_norm: 0.24,
        };

        Self {
            theme_id,
            loop_editor,
            wizard,
            synth_macro,
        }
    }

    pub fn apply_action(&mut self, action: LoopEditorAutoSamplerAction) -> bool {
        match action {
            LoopEditorAutoSamplerAction::SetLoopBoundsNorm {
                start_norm,
                end_norm,
            } => {
                let mut s = sanitize_unit(start_norm);
                let mut e = sanitize_unit(end_norm);
                if e < s {
                    std::mem::swap(&mut s, &mut e);
                }
                if e - s < MIN_LOOP_SPAN_NORM {
                    if s + MIN_LOOP_SPAN_NORM <= 1.0 {
                        e = s + MIN_LOOP_SPAN_NORM;
                    } else {
                        e = 1.0;
                        s = (1.0 - MIN_LOOP_SPAN_NORM).max(0.0);
                    }
                }
                let changed = (self.loop_editor.loop_start_norm - s).abs() > 1e-5
                    || (self.loop_editor.loop_end_norm - e).abs() > 1e-5;
                self.loop_editor.loop_start_norm = s;
                self.loop_editor.loop_end_norm = e;
                changed
            }
            LoopEditorAutoSamplerAction::SetCrossfadeMs(ms) => {
                let clamped = if ms.is_finite() {
                    ms.clamp(0.0, MAX_CROSSFADE_MS)
                } else {
                    0.0
                };
                if (self.loop_editor.crossfade_ms - clamped).abs() < 1e-4 {
                    return false;
                }
                self.loop_editor.crossfade_ms = clamped;
                self.loop_editor.recompute_blended_seam();
                true
            }
            LoopEditorAutoSamplerAction::TriggerAutoBestLoop => {
                self.loop_editor.loop_start_norm = 0.25;
                self.loop_editor.loop_end_norm = 0.77;
                self.loop_editor.seam_correlation = 0.996;
                for i in 0..SEAM_WAVE_POINTS {
                    let phase = (i as f32 / SEAM_WAVE_POINTS as f32) * std::f32::consts::TAU * 2.0;
                    let pre = 0.70 * phase.sin() + 0.22 * (phase * 2.0).sin();
                    let post = 0.70 * (phase + 0.01).sin() + 0.22 * (phase * 2.0 + 0.02).sin();
                    self.loop_editor.pre_seam_wave[i] = pre.clamp(-1.0, 1.0);
                    self.loop_editor.post_seam_wave[i] = post.clamp(-1.0, 1.0);
                }
                self.loop_editor.recompute_blended_seam();
                true
            }
            LoopEditorAutoSamplerAction::TriggerYinAutoTune => {
                self.loop_editor.fine_tune_cents = 0;
                self.loop_editor.detected_pitch_label_zh = "A3 · 220.0 赫兹 · 已校准".to_string();
                true
            }
            LoopEditorAutoSamplerAction::StartAutoSamplerCapture => {
                self.wizard.phase = AutoSamplerWizardPhase::Capturing;
                self.wizard.completed_jobs = self.wizard.completed_jobs.min(self.wizard.total_jobs);
                self.wizard.current_job_summary_zh = COPY_STATUS_DEFAULT_JOB.to_string();
                true
            }
            LoopEditorAutoSamplerAction::CancelAutoSamplerCapture => {
                self.wizard.phase = AutoSamplerWizardPhase::Cancelled;
                self.wizard.current_job_summary_zh =
                    "已中止采样队列，可保留当前已录制素材".to_string();
                true
            }
            LoopEditorAutoSamplerAction::TriggerExportSfz2 => {
                self.wizard.phase = AutoSamplerWizardPhase::Completed;
                self.wizard.completed_jobs = self.wizard.total_jobs;
                self.wizard.current_job_summary_zh = COPY_STATUS_EXPORT_READY.to_string();
                true
            }
            LoopEditorAutoSamplerAction::SetMacroParam {
                param_index,
                value_norm,
            } => self.synth_macro.set_macro_value(param_index, value_norm),
            LoopEditorAutoSamplerAction::SelectFilterMode(mode_index) => {
                let safe = mode_index.min(FILTER_MODE_COUNT.saturating_sub(1));
                if self.synth_macro.filter_mode_index == safe {
                    return false;
                }
                self.synth_macro.filter_mode_index = safe;
                true
            }
            LoopEditorAutoSamplerAction::ToggleLegatoGlide => {
                self.synth_macro.legato_enabled = !self.synth_macro.legato_enabled;
                true
            }
        }
    }

    #[must_use]
    pub fn macro_summary_map(&self) -> BTreeMap<&'static str, f32> {
        let mut map = BTreeMap::new();
        map.insert("attack", sanitize_unit(self.synth_macro.attack_norm));
        map.insert("hold", sanitize_unit(self.synth_macro.hold_norm));
        map.insert("decay", sanitize_unit(self.synth_macro.decay_norm));
        map.insert("sustain", sanitize_unit(self.synth_macro.sustain_norm));
        map.insert("release", sanitize_unit(self.synth_macro.release_norm));
        map.insert("cutoff", sanitize_unit(self.synth_macro.cutoff_norm));
        map.insert("resonance", sanitize_unit(self.synth_macro.resonance_norm));
        map.insert("glide", sanitize_unit(self.synth_macro.glide_norm));
        map
    }
}
