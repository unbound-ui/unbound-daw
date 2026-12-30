use thiserror::Error;
use unbound_daw_core::model::Project;
use unbound_daw_core::vocal_harmony_model::{
    BreathProtection, HarmonyDriveMode, HarmonyVoiceConfig, HumanizeParams, MAX_DRY_WET_Q12,
    MAX_HARMONY_VOICES, ScaleConstraint, VocalHarmonyError, VocalHarmonyPreset,
    VocalHarmonyStudioState, builtin_presets, encode_vocal_harmony_json, find_builtin_preset,
    load_vocal_harmony_from_project, save_vocal_harmony_to_project, vocal_harmony_fingerprint,
};
use unbound_daw_core::vocal_voice_leading::{
    ChordSpan, KeyContext, LeadPitchPoint, VoiceLeadingDiagnostics, VoiceLeadingError,
    VoiceLeadingRequest, VoiceLeadingSolution, VoiceMode, VoicePart, VoiceWeights,
    solve_voice_leading,
};

pub const DEFAULT_LEAD_MIDI_NOTE: u8 = 60;
pub const DEFAULT_HISTORY_CAPACITY: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum VocalHarmonyBridgeError {
    #[error("人声和声模型错误：{0}")]
    Model(#[from] VocalHarmonyError),
    #[error("声部导进求解错误：{0}")]
    VoiceLeading(#[from] VoiceLeadingError),
    #[error("声部槽位超出范围：{slot}（有效范围 0..{max_voices}）")]
    InvalidVoiceSlot { slot: u8, max_voices: usize },
    #[error("未找到指定人声和声预设：{preset_id}")]
    UnknownPreset { preset_id: String },
    #[error("和弦进行不能为空")]
    EmptyChordProgression,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PitchMappingResult {
    pub raw_midi_note: u8,
    pub mapped_midi_note: u8,
    pub pitch_shift_cents: i32,
    pub quantized_by_scale: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BridgeVoiceSummary {
    pub slot: usize,
    pub role_label_zh: &'static str,
    pub role_short_label: &'static str,
    pub enabled: bool,
    pub mute: bool,
    pub solo: bool,
    pub audible: bool,
    pub raw_midi_note: u8,
    pub target_midi_note: u8,
    pub quantized_by_scale: bool,
    pub pitch_shift_cents: i32,
    pub formant_shift_cents: i16,
    pub throat_length_ratio: f32,
    pub pan: f32,
    pub depth: f32,
    pub gain_dbfs: f32,
    pub micro_delay_ms: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BridgeSnapshot {
    pub drive_mode_label_zh: &'static str,
    pub root_pc: u8,
    pub scale_mask_12: u16,
    pub active_voice_count: usize,
    pub dry_wet_ratio: f32,
    pub lead_dry_passthrough: bool,
    pub lead_dry_gain_dbfs: f32,
    pub reference_lead_midi: u8,
    pub undo_depth: usize,
    pub redo_depth: usize,
    pub fingerprint_fnv1a_64: u64,
    pub active_preset_id: Option<String>,
    pub last_message_zh: String,
    pub last_diagnostics: Option<VoiceLeadingDiagnostics>,
    pub voices: [BridgeVoiceSummary; MAX_HARMONY_VOICES],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BridgeSolvedProgression {
    pub mode: VoiceMode,
    pub voice_parts: Vec<VoicePart>,
    pub solution: VoiceLeadingSolution,
    pub applied_slots: Vec<u8>,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VocalHarmonyBridge {
    state: VocalHarmonyStudioState,
    reference_lead_midi: u8,
    undo_stack: Vec<VocalHarmonyStudioState>,
    redo_stack: Vec<VocalHarmonyStudioState>,
    max_history: usize,
    last_diagnostics: Option<VoiceLeadingDiagnostics>,
    last_message_zh: String,
}

#[must_use]
pub fn q12_to_unit_f32(q12: u16) -> f32 {
    (f32::from(q12.min(MAX_DRY_WET_Q12)) / 4096.0).clamp(0.0, 1.0)
}

#[must_use]
pub fn gain_q8_to_dbfs(gain_q8: i16) -> f32 {
    f32::from(gain_q8) / 256.0
}

#[must_use]
pub fn micro_delay_q4_to_ms(delay_q4: u16) -> f32 {
    f32::from(delay_q4) / 16.0
}

#[must_use]
pub fn voice_part_label_zh(part: VoicePart) -> &'static str {
    match part {
        VoicePart::SopranoHigh => "高女高音",
        VoicePart::Soprano => "女高音",
        VoicePart::Alto => "女低音",
        VoicePart::AltoLow => "低女低音",
        VoicePart::Tenor => "男高音",
        VoicePart::TenorLow => "低男高音",
        VoicePart::Bass => "男低音",
        VoicePart::BassLow => "低男低音",
    }
}

#[must_use]
pub fn map_voice_pitch(
    voice: &HarmonyVoiceConfig,
    drive_mode: HarmonyDriveMode,
    scale: ScaleConstraint,
    lead_midi: u8,
) -> PitchMappingResult {
    let clamped_lead = lead_midi.min(127);
    let raw_signed = i16::from(clamped_lead) + i16::from(voice.interval_semitones);
    let raw_midi = raw_signed.clamp(0, 127) as u8;
    let valid_scale = scale.clamped();
    let should_quantize = !matches!(drive_mode, HarmonyDriveMode::FixedInterval);
    let mapped_midi = if should_quantize {
        valid_scale.quantize_midi_note(raw_midi)
    } else {
        raw_midi
    };
    let quantized_by_scale = mapped_midi != raw_midi;
    let semitone_delta = i32::from(mapped_midi) - i32::from(clamped_lead);
    let pitch_shift_cents =
        (semitone_delta * 100 + i32::from(voice.detune_cents)).clamp(-2400, 2400);
    PitchMappingResult {
        raw_midi_note: raw_midi,
        mapped_midi_note: mapped_midi,
        pitch_shift_cents,
        quantized_by_scale,
    }
}

impl Default for VocalHarmonyBridge {
    fn default() -> Self {
        Self::new(VocalHarmonyStudioState::default())
    }
}

impl VocalHarmonyBridge {
    #[must_use]
    pub fn new(state: VocalHarmonyStudioState) -> Self {
        Self::with_history_capacity(state, DEFAULT_HISTORY_CAPACITY)
    }

    #[must_use]
    pub fn with_history_capacity(state: VocalHarmonyStudioState, max_history: usize) -> Self {
        Self {
            state: state.clamped(),
            reference_lead_midi: DEFAULT_LEAD_MIDI_NOTE,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_history: max_history.max(1),
            last_diagnostics: None,
            last_message_zh: "人声和声桥接已就绪".to_string(),
        }
    }

    #[must_use]
    pub fn state(&self) -> &VocalHarmonyStudioState {
        &self.state
    }

    #[must_use]
    pub fn reference_lead_midi(&self) -> u8 {
        self.reference_lead_midi
    }

    #[must_use]
    pub fn last_diagnostics(&self) -> Option<VoiceLeadingDiagnostics> {
        self.last_diagnostics
    }

    #[must_use]
    pub fn last_message_zh(&self) -> &str {
        &self.last_message_zh
    }

    #[must_use]
    pub fn undo_depth(&self) -> usize {
        self.undo_stack.len()
    }

    #[must_use]
    pub fn redo_depth(&self) -> usize {
        self.redo_stack.len()
    }

    #[must_use]
    pub fn available_presets() -> Vec<VocalHarmonyPreset> {
        builtin_presets()
    }

    fn push_undo(&mut self) {
        if self.undo_stack.len() >= self.max_history {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(self.state.clone());
        self.redo_stack.clear();
    }

    pub fn set_reference_lead_midi(&mut self, lead_midi: u8) {
        let clamped = lead_midi.min(127);
        self.reference_lead_midi = clamped;
        self.last_message_zh = format!("已更新主唱参考音高：MIDI {clamped}");
    }

    pub fn set_drive_mode(&mut self, mode: HarmonyDriveMode) {
        self.push_undo();
        self.state.set_drive_mode(mode);
        self.last_message_zh = format!("已切换和声驱动模式：{}", mode.label_zh());
    }

    pub fn set_scale(&mut self, scale: ScaleConstraint) {
        self.push_undo();
        self.state.scale = scale.clamped();
        self.last_message_zh = format!(
            "已更新调式约束：根音 {}，音级掩码 {:#06x}",
            self.state.scale.root_pc, self.state.scale.scale_mask_12
        );
    }

    pub fn set_humanize(&mut self, humanize: HumanizeParams) {
        self.push_undo();
        self.state.humanize = humanize.clamped();
        self.last_message_zh = "已更新人性化微调参数".to_string();
    }

    pub fn set_breath_protection(&mut self, breath: BreathProtection) {
        self.push_undo();
        self.state.breath_protection = breath.clamped();
        self.last_message_zh = if self.state.breath_protection.enabled {
            "已启用齿音与呼吸直通保护".to_string()
        } else {
            "已关闭齿音与呼吸直通保护".to_string()
        };
    }

    pub fn set_dry_wet_q12(&mut self, dry_wet_q12: u16) {
        self.push_undo();
        self.state.dry_wet_q12 = dry_wet_q12.min(MAX_DRY_WET_Q12);
        self.last_message_zh = format!(
            "已调整干湿比：{:.0}%",
            q12_to_unit_f32(self.state.dry_wet_q12) * 100.0
        );
    }

    pub fn set_voice(
        &mut self,
        slot: u8,
        config: HarmonyVoiceConfig,
    ) -> Result<(), VocalHarmonyBridgeError> {
        if usize::from(slot) >= MAX_HARMONY_VOICES {
            return Err(VocalHarmonyBridgeError::InvalidVoiceSlot {
                slot,
                max_voices: MAX_HARMONY_VOICES,
            });
        }
        self.push_undo();
        self.state.set_voice(slot, config)?;
        self.last_message_zh = format!("已更新声部 {slot} 参数");
        Ok(())
    }

    pub fn set_voice_mute(&mut self, slot: u8, mute: bool) -> Result<(), VocalHarmonyBridgeError> {
        if usize::from(slot) >= MAX_HARMONY_VOICES {
            return Err(VocalHarmonyBridgeError::InvalidVoiceSlot {
                slot,
                max_voices: MAX_HARMONY_VOICES,
            });
        }
        self.push_undo();
        self.state.set_voice_mute(slot, mute)?;
        self.last_message_zh = if mute {
            format!("已静音声部 {slot}")
        } else {
            format!("已取消静音声部 {slot}")
        };
        Ok(())
    }

    pub fn set_voice_solo(&mut self, slot: u8, solo: bool) -> Result<(), VocalHarmonyBridgeError> {
        if usize::from(slot) >= MAX_HARMONY_VOICES {
            return Err(VocalHarmonyBridgeError::InvalidVoiceSlot {
                slot,
                max_voices: MAX_HARMONY_VOICES,
            });
        }
        self.push_undo();
        self.state.set_voice_solo(slot, solo)?;
        self.last_message_zh = if solo {
            format!("已独奏声部 {slot}")
        } else {
            format!("已取消独奏声部 {slot}")
        };
        Ok(())
    }

    pub fn apply_builtin_preset(
        &mut self,
        preset_id_or_name: &str,
    ) -> Result<VocalHarmonyPreset, VocalHarmonyBridgeError> {
        let Some(preset) = find_builtin_preset(preset_id_or_name) else {
            return Err(VocalHarmonyBridgeError::UnknownPreset {
                preset_id: preset_id_or_name.to_string(),
            });
        };
        self.push_undo();
        self.state.apply_preset(&preset);
        self.last_message_zh = format!("已加载预设：{}", preset.name);
        Ok(preset)
    }

    pub fn undo(&mut self) -> bool {
        let Some(prev) = self.undo_stack.pop() else {
            return false;
        };
        let current = std::mem::replace(&mut self.state, prev);
        self.redo_stack.push(current);
        self.last_message_zh = "已撤销上一次和声编辑".to_string();
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo_stack.pop() else {
            return false;
        };
        let current = std::mem::replace(&mut self.state, next);
        self.undo_stack.push(current);
        self.last_message_zh = "已重做上一次和声编辑".to_string();
        true
    }

    pub fn save_to_project(&self, project: &mut Project) -> Result<u64, VocalHarmonyBridgeError> {
        Ok(save_vocal_harmony_to_project(project, &self.state)?)
    }

    pub fn load_from_project(&mut self, project: &Project) -> Result<u64, VocalHarmonyBridgeError> {
        let loaded = load_vocal_harmony_from_project(project)?;
        let fingerprint = vocal_harmony_fingerprint(&loaded)?;
        self.push_undo();
        self.state = loaded;
        self.last_message_zh = "已从工程读取人声和声配置".to_string();
        Ok(fingerprint)
    }

    pub fn encode_json(&self) -> Result<String, VocalHarmonyBridgeError> {
        Ok(encode_vocal_harmony_json(&self.state)?)
    }

    pub fn solve_progression(
        &mut self,
        mode: VoiceMode,
        chords: Vec<ChordSpan>,
        lead_pitch_track: Vec<LeadPitchPoint>,
        key: Option<KeyContext>,
        weights: Option<VoiceWeights>,
    ) -> Result<BridgeSolvedProgression, VocalHarmonyBridgeError> {
        if chords.is_empty() {
            return Err(VocalHarmonyBridgeError::EmptyChordProgression);
        }
        let mut request = VoiceLeadingRequest::new(mode, chords);
        if !lead_pitch_track.is_empty() {
            request = request.with_lead_pitch_track(lead_pitch_track);
        }
        if let Some(ctx) = key {
            request = request.with_key(ctx);
        }
        if let Some(w) = weights {
            request = request.with_weights(w);
        }
        let solution = solve_voice_leading(&request)?;
        let diagnostics = solution.diagnostics;
        self.last_diagnostics = Some(diagnostics);

        let mut applied_slots = Vec::new();
        if let Some(first_chord) = solution.voicings.first() {
            self.push_undo();
            self.state.set_drive_mode(HarmonyDriveMode::AutoSatbSolver);
            let lead = self.reference_lead_midi.min(127);
            for (idx, &note) in first_chord.midi_notes.iter().enumerate() {
                if idx >= MAX_HARMONY_VOICES {
                    break;
                }
                let slot = idx as u8;
                let mut voice = self.state.voice(slot).copied().unwrap_or_default();
                let delta = i16::from(note.min(127)) - i16::from(lead);
                voice.interval_semitones = delta.clamp(-24, 24) as i8;
                voice.enabled = true;
                voice.mute = false;
                self.state.set_voice(slot, voice)?;
                applied_slots.push(slot);
            }
            for slot in applied_slots.len()..MAX_HARMONY_VOICES {
                let slot_u8 = slot as u8;
                let mut voice = self.state.voice(slot_u8).copied().unwrap_or_default();
                voice.enabled = false;
                self.state.set_voice(slot_u8, voice)?;
            }
        }

        let summary_zh = format!(
            "已完成 {} 声部导进求解：{} 个和弦，平行五度 {}，平行八度 {}，声部交叉 {}，总移动 {} 半音",
            solution.voice_parts.len(),
            solution.voicings.len(),
            diagnostics.parallel_fifths,
            diagnostics.parallel_octaves,
            diagnostics.voice_crossings,
            diagnostics.total_movement_semitones
        );
        self.last_message_zh = summary_zh.clone();

        Ok(BridgeSolvedProgression {
            mode: solution.mode,
            voice_parts: solution.voice_parts.clone(),
            solution,
            applied_slots,
            summary_zh,
        })
    }

    pub fn snapshot(&self) -> Result<BridgeSnapshot, VocalHarmonyBridgeError> {
        let fingerprint = self.state.fingerprint_fnv1a_64()?;
        let default_voice = HarmonyVoiceConfig::default();
        let mut voices = [BridgeVoiceSummary {
            slot: 0,
            role_label_zh: default_voice.role.label_zh(),
            role_short_label: default_voice.role.short_label(),
            enabled: false,
            mute: false,
            solo: false,
            audible: false,
            raw_midi_note: self.reference_lead_midi,
            target_midi_note: self.reference_lead_midi,
            quantized_by_scale: false,
            pitch_shift_cents: 0,
            formant_shift_cents: 0,
            throat_length_ratio: 1.0,
            pan: 0.0,
            depth: 0.0,
            gain_dbfs: 0.0,
            micro_delay_ms: 0.0,
        }; MAX_HARMONY_VOICES];

        let mut active_voice_count = 0usize;
        for (slot, summary) in voices.iter_mut().enumerate() {
            let slot_u8 = slot as u8;
            let voice = self.state.voice(slot_u8).copied().unwrap_or_default();
            let audible = self.state.is_voice_audible(slot_u8);
            if audible {
                active_voice_count += 1;
            }
            let pitch = map_voice_pitch(
                &voice,
                self.state.drive_mode,
                self.state.scale,
                self.reference_lead_midi,
            );
            *summary = BridgeVoiceSummary {
                slot,
                role_label_zh: voice.role.label_zh(),
                role_short_label: voice.role.short_label(),
                enabled: voice.enabled,
                mute: voice.mute,
                solo: voice.solo,
                audible,
                raw_midi_note: pitch.raw_midi_note,
                target_midi_note: pitch.mapped_midi_note,
                quantized_by_scale: pitch.quantized_by_scale,
                pitch_shift_cents: pitch.pitch_shift_cents,
                formant_shift_cents: voice.formant_shift_cents,
                throat_length_ratio: voice.throat_ratio_f32(),
                pan: voice.pan_f32(),
                depth: voice.depth_f32(),
                gain_dbfs: gain_q8_to_dbfs(voice.gain_dbfs_q8),
                micro_delay_ms: micro_delay_q4_to_ms(voice.micro_delay_ms_q4),
            };
        }

        Ok(BridgeSnapshot {
            drive_mode_label_zh: self.state.drive_mode.label_zh(),
            root_pc: self.state.scale.root_pc,
            scale_mask_12: self.state.scale.scale_mask_12,
            active_voice_count,
            dry_wet_ratio: q12_to_unit_f32(self.state.dry_wet_q12),
            lead_dry_passthrough: self.state.lead_dry_passthrough,
            lead_dry_gain_dbfs: gain_q8_to_dbfs(self.state.lead_dry_gain_dbfs_q8),
            reference_lead_midi: self.reference_lead_midi,
            undo_depth: self.undo_stack.len(),
            redo_depth: self.redo_stack.len(),
            fingerprint_fnv1a_64: fingerprint,
            active_preset_id: self.state.active_preset_id.clone(),
            last_message_zh: self.last_message_zh.clone(),
            last_diagnostics: self.last_diagnostics,
            voices,
        })
    }
}
