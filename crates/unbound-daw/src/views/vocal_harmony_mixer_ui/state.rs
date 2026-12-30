use unbound_daw_core::vocal_harmony_model::{
    CHROMATIC_SCALE_MASK_12, DORIAN_SCALE_MASK_12, HARMONIC_MINOR_SCALE_MASK_12, HarmonyDriveMode,
    HarmonyVoiceConfig, MAJOR_SCALE_MASK_12, MAX_DRY_WET_Q12, MAX_FORMANT_DRIFT_CENTS,
    MAX_FORMANT_SHIFT_CENTS, MAX_GAIN_DBFS_Q8, MAX_HARMONY_VOICES, MAX_INTERVAL_SEMITONES,
    MAX_MICRO_DELAY_MS_Q4, MAX_PAN_Q12, MAX_PITCH_CENTS_SPREAD, MAX_THROAT_LENGTH_RATIO_Q12,
    MAX_TIMING_MS_SPREAD, MIN_DRY_WET_Q12, MIN_FORMANT_DRIFT_CENTS, MIN_FORMANT_SHIFT_CENTS,
    MIN_GAIN_DBFS_Q8, MIN_INTERVAL_SEMITONES, MIN_MICRO_DELAY_MS_Q4, MIN_PAN_Q12,
    MIN_PITCH_CENTS_SPREAD, MIN_THROAT_LENGTH_RATIO_Q12, MIN_TIMING_MS_SPREAD,
    NATURAL_MINOR_SCALE_MASK_12, PENTATONIC_MAJOR_SCALE_MASK_12, VocalHarmonyPreset,
    VocalHarmonyStudioState, VoiceRole, builtin_presets,
};
use unbound_daw_dsp::vocal_harmony_engine_dsp::{SILENCE_FLOOR_DB, VocalHarmonyTelemetrySnapshot};

use crate::views::studio_theme::ssot::DawThemeId;
use crate::views::vocal_harmony_mixer_ui::copy::{
    COPY_SCALE_CHROMATIC, COPY_SCALE_DORIAN, COPY_SCALE_HARMONIC_MINOR, COPY_SCALE_MAJOR,
    COPY_SCALE_NATURAL_MINOR, COPY_SCALE_PENTATONIC_MAJOR, root_pitch_class_name,
};

pub const VOCALHARM_STAGE_BUDGET_RESERVE: usize = 1300;
pub const VOCALHARM_MIXER_MAX_PRIMITIVES: usize = 1050;
pub const VOCALHARM_STUDIO_TARGET_COMBINED_PRIMITIVES: usize = 2350;
pub const VOCALHARM_STUDIO_COMBINED_MAX_PRIMITIVES: usize = 2400;

pub const KEYBOARD_START_MIDI: u8 = 36;
pub const KEYBOARD_KEY_COUNT: u8 = 48;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScaleKind {
    Major,
    NaturalMinor,
    HarmonicMinor,
    Dorian,
    PentatonicMajor,
    Chromatic,
}

impl ScaleKind {
    pub const ALL: [Self; 6] = [
        Self::Major,
        Self::NaturalMinor,
        Self::HarmonicMinor,
        Self::Dorian,
        Self::PentatonicMajor,
        Self::Chromatic,
    ];

    #[must_use]
    pub const fn mask_12(self) -> u16 {
        match self {
            Self::Major => MAJOR_SCALE_MASK_12,
            Self::NaturalMinor => NATURAL_MINOR_SCALE_MASK_12,
            Self::HarmonicMinor => HARMONIC_MINOR_SCALE_MASK_12,
            Self::Dorian => DORIAN_SCALE_MASK_12,
            Self::PentatonicMajor => PENTATONIC_MAJOR_SCALE_MASK_12,
            Self::Chromatic => CHROMATIC_SCALE_MASK_12,
        }
    }

    #[must_use]
    pub const fn from_mask_12(mask: u16) -> Self {
        match mask {
            MAJOR_SCALE_MASK_12 => Self::Major,
            NATURAL_MINOR_SCALE_MASK_12 => Self::NaturalMinor,
            HARMONIC_MINOR_SCALE_MASK_12 => Self::HarmonicMinor,
            DORIAN_SCALE_MASK_12 => Self::Dorian,
            PENTATONIC_MAJOR_SCALE_MASK_12 => Self::PentatonicMajor,
            _ => Self::Chromatic,
        }
    }

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Major => COPY_SCALE_MAJOR,
            Self::NaturalMinor => COPY_SCALE_NATURAL_MINOR,
            Self::HarmonicMinor => COPY_SCALE_HARMONIC_MINOR,
            Self::Dorian => COPY_SCALE_DORIAN,
            Self::PentatonicMajor => COPY_SCALE_PENTATONIC_MAJOR,
            Self::Chromatic => COPY_SCALE_CHROMATIC,
        }
    }

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Major => 0,
            Self::NaturalMinor => 1,
            Self::HarmonicMinor => 2,
            Self::Dorian => 3,
            Self::PentatonicMajor => 4,
            Self::Chromatic => 5,
        }
    }

    #[must_use]
    pub const fn stepped(self, delta: i8) -> Self {
        let len = Self::ALL.len() as i32;
        let next = (self.index() as i32 + delta as i32).rem_euclid(len) as usize;
        Self::ALL[next]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VocalHarmonyMixerRenderStats {
    pub total_primitives: usize,
    pub rule_bar_primitives: usize,
    pub voice_strips_primitives: usize,
    pub humanize_bar_primitives: usize,
    pub keyboard_primitives: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VocalHarmonyMixerAction {
    SetDriveMode(HarmonyDriveMode),
    StepRootPitchClass(i8),
    SetRootPitchClass(u8),
    CycleScaleKind(i8),
    SetScaleKind(ScaleKind),
    ApplyBuiltinPreset(usize),
    ToggleLeadDryPassthrough,
    SetDryWetQ12(u16),
    SelectVoice(u8),
    ToggleVoiceEnabled(u8),
    ToggleVoiceMute(u8),
    ToggleVoiceSolo(u8),
    CycleVoiceRole(u8),
    StepVoiceInterval { slot: u8, delta_semitones: i8 },
    SetVoiceFormantShiftCents { slot: u8, cents: i16 },
    SetVoiceThroatLengthQ12 { slot: u8, ratio_q12: u16 },
    SetVoiceMicroDelayQ4 { slot: u8, delay_ms_q4: u16 },
    SetVoicePanQ12 { slot: u8, pan_q12: i16 },
    SetVoiceGainDbfsQ8 { slot: u8, gain_dbfs_q8: i16 },
    SetHumanizePitchSpread(i16),
    SetHumanizeTimingSpread(u16),
    SetHumanizeFormantDrift(i16),
    SetSibilanceBypassQ8(u8),
    ToggleBreathProtection,
    SetLeadReferenceMidi(u8),
}

#[derive(Debug, Clone, PartialEq)]
pub struct VocalHarmonyMixerState {
    pub theme_id: DawThemeId,
    pub studio: VocalHarmonyStudioState,
    pub telemetry: VocalHarmonyTelemetrySnapshot,
    pub selected_voice_slot: u8,
    pub lead_reference_midi: u8,
    pub active_preset_index: Option<usize>,
    pub status_notice: String,
}

impl VocalHarmonyMixerState {
    #[must_use]
    pub fn default_demo(theme_id: DawThemeId) -> Self {
        Self::from_preset_index(theme_id, 2, 60)
    }

    #[must_use]
    pub fn satb_demo(theme_id: DawThemeId) -> Self {
        Self::from_preset_index(theme_id, 0, 60)
    }

    #[must_use]
    pub fn empty_demo(theme_id: DawThemeId) -> Self {
        let mut studio = VocalHarmonyStudioState::default();
        for slot in 0..MAX_HARMONY_VOICES as u8 {
            if let Some(voice) = studio.voices.get_mut(&slot) {
                voice.enabled = false;
            }
        }
        studio.clamp_valid();
        let mut state = Self {
            theme_id,
            studio,
            telemetry: VocalHarmonyTelemetrySnapshot::default(),
            selected_voice_slot: 0,
            lead_reference_midi: 60,
            active_preset_index: None,
            status_notice: "已清空全部和声声部，主唱直通待命".to_owned(),
        };
        state.refresh_demo_telemetry();
        state
    }

    #[must_use]
    pub fn from_preset_index(theme_id: DawThemeId, preset_index: usize, lead_midi: u8) -> Self {
        let presets = builtin_presets();
        let clamped_idx = preset_index.min(presets.len().saturating_sub(1));
        let (studio, notice) = match presets.get(clamped_idx) {
            Some(preset) => (
                preset.state.clamped(),
                format!("已载入预设：{}", preset.name),
            ),
            None => (
                VocalHarmonyStudioState::default(),
                "已载入默认和声配置".to_owned(),
            ),
        };
        let mut state = Self {
            theme_id,
            studio,
            telemetry: VocalHarmonyTelemetrySnapshot::default(),
            selected_voice_slot: 0,
            lead_reference_midi: lead_midi.clamp(
                KEYBOARD_START_MIDI,
                KEYBOARD_START_MIDI + KEYBOARD_KEY_COUNT - 1,
            ),
            active_preset_index: Some(clamped_idx),
            status_notice: notice,
        };
        state.refresh_demo_telemetry();
        state
    }

    #[must_use]
    pub fn presets(&self) -> Vec<VocalHarmonyPreset> {
        builtin_presets()
    }

    #[must_use]
    pub fn scale_kind(&self) -> ScaleKind {
        ScaleKind::from_mask_12(self.studio.scale.scale_mask_12)
    }

    #[must_use]
    pub fn voice_config(&self, slot: u8) -> HarmonyVoiceConfig {
        self.studio.voice(slot).copied().unwrap_or_default()
    }

    #[must_use]
    pub fn active_voice_count(&self) -> usize {
        self.studio.effective_audible_slots().len()
    }

    #[must_use]
    pub fn computed_harmony_midi_notes(&self) -> [Option<u8>; MAX_HARMONY_VOICES] {
        let mut notes = [None; MAX_HARMONY_VOICES];
        for slot in 0..MAX_HARMONY_VOICES as u8 {
            if !self.studio.is_voice_audible(slot) {
                continue;
            }
            let voice = self.voice_config(slot);
            let raw = (i16::from(self.lead_reference_midi) + i16::from(voice.interval_semitones))
                .clamp(0, 127) as u8;
            let resolved = match self.studio.drive_mode {
                HarmonyDriveMode::FixedInterval => raw,
                HarmonyDriveMode::ScaleLock
                | HarmonyDriveMode::MidiChordFollow
                | HarmonyDriveMode::AutoSatbSolver => self.studio.scale.quantize_midi_note(raw),
            };
            notes[usize::from(slot)] = Some(resolved);
        }
        notes
    }

    pub fn refresh_demo_telemetry(&mut self) {
        let notes = self.computed_harmony_midi_notes();
        let mut rms = [SILENCE_FLOOR_DB; MAX_HARMONY_VOICES];
        let mut midi_out = [0u8; MAX_HARMONY_VOICES];
        for slot in 0..MAX_HARMONY_VOICES {
            if let Some(midi) = notes[slot] {
                midi_out[slot] = midi;
                let voice = self.voice_config(slot as u8);
                let gain_db = voice.gain_dbfs_f32();
                let level = (gain_db - 6.0 - (slot as f32) * 1.1).clamp(SILENCE_FLOOR_DB, -1.5);
                rms[slot] = level;
            }
        }
        self.telemetry.voice_rms_db = rms;
        self.telemetry.active_midi_notes = midi_out;
        self.telemetry.sibilance_bypass_active = if self.studio.breath_protection.enabled {
            (f32::from(self.studio.breath_protection.sibilance_bypass_q8) / 255.0 * 0.68)
                .clamp(0.0, 1.0)
        } else {
            0.0
        };
    }

    #[must_use]
    pub fn apply_action(&self, action: &VocalHarmonyMixerAction) -> Self {
        let mut next = self.clone();
        match action {
            VocalHarmonyMixerAction::SetDriveMode(mode) => {
                next.studio.set_drive_mode(*mode);
                next.status_notice = format!("已切换驱动模式：{}", mode.label_zh());
            }
            VocalHarmonyMixerAction::StepRootPitchClass(delta) => {
                let current = i32::from(next.studio.scale.root_pc);
                let stepped = (current + i32::from(*delta)).rem_euclid(12) as u8;
                next.studio.scale.root_pc = stepped;
                next.studio.scale.clamp_valid();
                next.status_notice = format!(
                    "已调整调式根音为 {} {}",
                    root_pitch_class_name(stepped),
                    next.scale_kind().label_zh()
                );
            }
            VocalHarmonyMixerAction::SetRootPitchClass(root_pc) => {
                next.studio.scale.root_pc = (*root_pc).min(11);
                next.studio.scale.clamp_valid();
                next.status_notice = format!(
                    "已设定根音为 {}",
                    root_pitch_class_name(next.studio.scale.root_pc)
                );
            }
            VocalHarmonyMixerAction::CycleScaleKind(delta) => {
                let kind = next.scale_kind().stepped(*delta);
                next.studio.scale.scale_mask_12 = kind.mask_12();
                next.studio.scale.clamp_valid();
                next.status_notice = format!("已切换调式：{}", kind.label_zh());
            }
            VocalHarmonyMixerAction::SetScaleKind(kind) => {
                next.studio.scale.scale_mask_12 = kind.mask_12();
                next.studio.scale.clamp_valid();
                next.status_notice = format!("已切换调式：{}", kind.label_zh());
            }
            VocalHarmonyMixerAction::ApplyBuiltinPreset(index) => {
                let presets = builtin_presets();
                if let Some(preset) = presets.get(*index) {
                    next.studio.apply_preset(preset);
                    next.active_preset_index = Some(*index);
                    next.status_notice = format!("已载入预设：{}", preset.name);
                }
            }
            VocalHarmonyMixerAction::ToggleLeadDryPassthrough => {
                next.studio.lead_dry_passthrough = !next.studio.lead_dry_passthrough;
                next.status_notice = if next.studio.lead_dry_passthrough {
                    "已开启主唱直通保护".to_owned()
                } else {
                    "已关闭主唱直通保护".to_owned()
                };
            }
            VocalHarmonyMixerAction::SetDryWetQ12(val) => {
                next.studio.dry_wet_q12 = (*val).clamp(MIN_DRY_WET_Q12, MAX_DRY_WET_Q12);
                next.status_notice = "已更新全局干湿比".to_owned();
            }
            VocalHarmonyMixerAction::SelectVoice(slot) => {
                if usize::from(*slot) < MAX_HARMONY_VOICES {
                    next.selected_voice_slot = *slot;
                    let role = next.voice_config(*slot).role;
                    next.status_notice = format!("已选中声部 {}（{}）", slot + 1, role.label_zh());
                }
            }
            VocalHarmonyMixerAction::ToggleVoiceEnabled(slot) => {
                if let Some(voice) = next.studio.voices.get_mut(slot) {
                    voice.enabled = !voice.enabled;
                    next.selected_voice_slot = *slot;
                    next.active_preset_index = None;
                    next.status_notice = format!(
                        "声部 {} 已{}",
                        slot + 1,
                        if voice.enabled { "启用" } else { "关闭" }
                    );
                }
            }
            VocalHarmonyMixerAction::ToggleVoiceMute(slot) => {
                if let Some(voice) = next.studio.voices.get_mut(slot) {
                    voice.mute = !voice.mute;
                    next.selected_voice_slot = *slot;
                    next.status_notice = format!(
                        "声部 {} 已{}",
                        slot + 1,
                        if voice.mute { "静音" } else { "取消静音" }
                    );
                }
            }
            VocalHarmonyMixerAction::ToggleVoiceSolo(slot) => {
                if let Some(voice) = next.studio.voices.get_mut(slot) {
                    voice.solo = !voice.solo;
                    next.selected_voice_slot = *slot;
                    next.status_notice = format!(
                        "声部 {} 已{}",
                        slot + 1,
                        if voice.solo { "独奏" } else { "取消独奏" }
                    );
                }
            }
            VocalHarmonyMixerAction::CycleVoiceRole(slot) => {
                if let Some(voice) = next.studio.voices.get_mut(slot) {
                    voice.role = next_voice_role(voice.role, *slot);
                    next.selected_voice_slot = *slot;
                    next.active_preset_index = None;
                    next.status_notice =
                        format!("声部 {} 角色切换为{}", slot + 1, voice.role.label_zh());
                }
            }
            VocalHarmonyMixerAction::StepVoiceInterval {
                slot,
                delta_semitones,
            } => {
                if let Some(voice) = next.studio.voices.get_mut(slot) {
                    voice.interval_semitones = voice
                        .interval_semitones
                        .saturating_add(*delta_semitones)
                        .clamp(MIN_INTERVAL_SEMITONES, MAX_INTERVAL_SEMITONES);
                    next.selected_voice_slot = *slot;
                    next.active_preset_index = None;
                    next.status_notice = format!(
                        "声部 {} 音程调整为 {} 半音",
                        slot + 1,
                        voice.interval_semitones
                    );
                }
            }
            VocalHarmonyMixerAction::SetVoiceFormantShiftCents { slot, cents } => {
                if let Some(voice) = next.studio.voices.get_mut(slot) {
                    voice.formant_shift_cents =
                        (*cents).clamp(MIN_FORMANT_SHIFT_CENTS, MAX_FORMANT_SHIFT_CENTS);
                    next.selected_voice_slot = *slot;
                    next.active_preset_index = None;
                    next.status_notice = format!("已更新声部 {} 共振峰偏移", slot + 1);
                }
            }
            VocalHarmonyMixerAction::SetVoiceThroatLengthQ12 { slot, ratio_q12 } => {
                if let Some(voice) = next.studio.voices.get_mut(slot) {
                    voice.throat_length_ratio_q12 = (*ratio_q12)
                        .clamp(MIN_THROAT_LENGTH_RATIO_Q12, MAX_THROAT_LENGTH_RATIO_Q12);
                    next.selected_voice_slot = *slot;
                    next.active_preset_index = None;
                    next.status_notice = format!("已更新声部 {} 咽喉长度", slot + 1);
                }
            }
            VocalHarmonyMixerAction::SetVoiceMicroDelayQ4 { slot, delay_ms_q4 } => {
                if let Some(voice) = next.studio.voices.get_mut(slot) {
                    voice.micro_delay_ms_q4 =
                        (*delay_ms_q4).clamp(MIN_MICRO_DELAY_MS_Q4, MAX_MICRO_DELAY_MS_Q4);
                    next.selected_voice_slot = *slot;
                    next.active_preset_index = None;
                    next.status_notice = format!("已更新声部 {} 微延迟", slot + 1);
                }
            }
            VocalHarmonyMixerAction::SetVoicePanQ12 { slot, pan_q12 } => {
                if let Some(voice) = next.studio.voices.get_mut(slot) {
                    voice.pan_q12 = (*pan_q12).clamp(MIN_PAN_Q12, MAX_PAN_Q12);
                    next.selected_voice_slot = *slot;
                    next.active_preset_index = None;
                    next.status_notice = format!("已更新声部 {} 声像位置", slot + 1);
                }
            }
            VocalHarmonyMixerAction::SetVoiceGainDbfsQ8 { slot, gain_dbfs_q8 } => {
                if let Some(voice) = next.studio.voices.get_mut(slot) {
                    voice.gain_dbfs_q8 = (*gain_dbfs_q8).clamp(MIN_GAIN_DBFS_Q8, MAX_GAIN_DBFS_Q8);
                    next.selected_voice_slot = *slot;
                    next.active_preset_index = None;
                    next.status_notice = format!("已更新声部 {} 增益电平", slot + 1);
                }
            }
            VocalHarmonyMixerAction::SetHumanizePitchSpread(cents) => {
                next.studio.humanize.pitch_cents_spread =
                    (*cents).clamp(MIN_PITCH_CENTS_SPREAD, MAX_PITCH_CENTS_SPREAD);
                next.status_notice = "已更新人性化微音分散布".to_owned();
            }
            VocalHarmonyMixerAction::SetHumanizeTimingSpread(ms) => {
                next.studio.humanize.timing_ms_spread =
                    (*ms).clamp(MIN_TIMING_MS_SPREAD, MAX_TIMING_MS_SPREAD);
                next.status_notice = "已更新人性化微时序散布".to_owned();
            }
            VocalHarmonyMixerAction::SetHumanizeFormantDrift(cents) => {
                next.studio.humanize.formant_drift_cents =
                    (*cents).clamp(MIN_FORMANT_DRIFT_CENTS, MAX_FORMANT_DRIFT_CENTS);
                next.status_notice = "已更新共振峰微漂移".to_owned();
            }
            VocalHarmonyMixerAction::SetSibilanceBypassQ8(val) => {
                next.studio.breath_protection.sibilance_bypass_q8 = *val;
                next.status_notice = "已更新齿音旁通灵敏度".to_owned();
            }
            VocalHarmonyMixerAction::ToggleBreathProtection => {
                next.studio.breath_protection.enabled = !next.studio.breath_protection.enabled;
                next.status_notice = if next.studio.breath_protection.enabled {
                    "已开启呼吸与齿音旁通保护".to_owned()
                } else {
                    "已关闭呼吸与齿音旁通保护".to_owned()
                };
            }
            VocalHarmonyMixerAction::SetLeadReferenceMidi(midi) => {
                next.lead_reference_midi = (*midi).clamp(
                    KEYBOARD_START_MIDI,
                    KEYBOARD_START_MIDI + KEYBOARD_KEY_COUNT - 1,
                );
                next.status_notice = "已更新主唱参考音高".to_owned();
            }
        }
        next.studio.clamp_valid();
        next.refresh_demo_telemetry();
        next
    }
}

const fn next_voice_role(role: VoiceRole, slot: u8) -> VoiceRole {
    match role {
        VoiceRole::Soprano => VoiceRole::Alto,
        VoiceRole::Alto => VoiceRole::Tenor,
        VoiceRole::Tenor => VoiceRole::Bass,
        VoiceRole::Bass => VoiceRole::DoubleHigh,
        VoiceRole::DoubleHigh => VoiceRole::DoubleLow,
        VoiceRole::DoubleLow => VoiceRole::Custom(slot),
        VoiceRole::Custom(_) | VoiceRole::LeadDry => VoiceRole::Soprano,
    }
}
