use thiserror::Error;
use unbound_daw_core::model::Project;
use unbound_daw_core::vocal_harmony_model::{
    BreathProtection, HarmonyDriveMode, HarmonyVoiceConfig, HumanizeParams, MAX_HARMONY_VOICES,
    ScaleConstraint, VocalHarmonyError as CoreVocalHarmonyError, VocalHarmonyStudioState,
    load_vocal_harmony_from_project, save_vocal_harmony_to_project,
};
use unbound_daw_dsp::RenderSeed;
use unbound_daw_dsp::vocal_harmony_engine_dsp::{
    BreathProtectionConfig, DEFAULT_LPC_ORDER, HumanizeConfig, MAX_BREATH_FLOOR_DBFS,
    MAX_FORMANT_SHIFT_CENTS, MAX_MICRO_DELAY_MS, MAX_PITCH_SHIFT_CENTS, MAX_THROAT_RATIO,
    MAX_VOICE_GAIN_DB, MIN_BREATH_FLOOR_DBFS, MIN_FORMANT_SHIFT_CENTS, MIN_PITCH_SHIFT_CENTS,
    MIN_THROAT_RATIO, MIN_VOICE_GAIN_DB, VocalHarmonyConfig, VocalHarmonyEngine,
    VocalHarmonyError as DspVocalHarmonyError, VocalHarmonyTelemetrySnapshot, VoiceParams,
};

pub const DEFAULT_LEAD_MIDI_NOTE: u8 = 60;
pub const DEFAULT_UNDO_CAPACITY: usize = 64;
pub const DEFAULT_BRIDGE_SAMPLE_RATE_HZ: f64 = 48_000.0;
pub const DEFAULT_BRIDGE_MAX_BLOCK_FRAMES: usize = 512;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum VocalHarmonyBridgeError {
    #[error("人声和声模型错误：{0}")]
    Core(#[from] CoreVocalHarmonyError),
    #[error("人声和声 DSP 引擎错误：{0}")]
    Dsp(#[from] DspVocalHarmonyError),
    #[error("声部槽位超出范围：{slot}（有效范围 0..{max_voices}）")]
    InvalidVoiceSlot { slot: u8, max_voices: usize },
    #[error("未找到指定人声和声预设：{preset_id}")]
    UnknownPreset { preset_id: String },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PitchMappingResult {
    pub raw_midi_note: u8,
    pub mapped_midi_note: u8,
    pub pitch_shift_cents: f64,
    pub quantized_by_scale: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VoiceSyncSummary {
    pub slot: usize,
    pub role_label_zh: &'static str,
    pub audible: bool,
    pub target_midi_note: u8,
    pub pitch_shift_cents: f64,
    pub formant_shift_cents: f64,
    pub throat_length_ratio: f64,
    pub gain_db: f64,
    pub pan: f64,
    pub micro_delay_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VocalHarmonyBridgeStatus {
    pub drive_mode_label_zh: &'static str,
    pub root_pc: u8,
    pub scale_mask_12: u16,
    pub active_voice_count: usize,
    pub formant_preserve: bool,
    pub reference_lead_midi: u8,
    pub undo_depth: usize,
    pub redo_depth: usize,
    pub fingerprint_fnv1a_64: u64,
    pub active_preset_id: Option<String>,
    pub last_message_zh: String,
    pub voices: [VoiceSyncSummary; MAX_HARMONY_VOICES],
}

pub struct VocalHarmonyBridge {
    state: VocalHarmonyStudioState,
    dsp_config: VocalHarmonyConfig,
    engine: VocalHarmonyEngine,
    reference_lead_midi: u8,
    formant_preserve: bool,
    undo_stack: Vec<VocalHarmonyStudioState>,
    redo_stack: Vec<VocalHarmonyStudioState>,
    max_history: usize,
    last_message_zh: String,
}

#[must_use]
pub fn q12_to_unit_f64(q12: u16) -> f64 {
    (f64::from(q12.min(4096)) / 4096.0).clamp(0.0, 1.0)
}

#[must_use]
pub fn db_q8_to_f64(db_q8: i16) -> f64 {
    f64::from(db_q8) / 256.0
}

#[must_use]
pub fn ms_q4_to_f64(ms_q4: u16) -> f64 {
    f64::from(ms_q4) / 16.0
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
    let semitone_delta = f64::from(i16::from(mapped_midi) - i16::from(clamped_lead));
    let pitch_shift_cents = (semitone_delta * 100.0 + f64::from(voice.detune_cents))
        .clamp(MIN_PITCH_SHIFT_CENTS, MAX_PITCH_SHIFT_CENTS);
    PitchMappingResult {
        raw_midi_note: raw_midi,
        mapped_midi_note: mapped_midi,
        pitch_shift_cents,
        quantized_by_scale,
    }
}

#[must_use]
pub fn voice_config_to_dsp_params(
    voice: &HarmonyVoiceConfig,
    drive_mode: HarmonyDriveMode,
    scale: ScaleConstraint,
    lead_midi: u8,
    formant_preserve: bool,
) -> VoiceParams {
    let valid_voice = voice.clamped();
    let pitch_map = map_voice_pitch(&valid_voice, drive_mode, scale, lead_midi);
    let base_formant = f64::from(valid_voice.formant_shift_cents);
    let formant_shift_cents = if formant_preserve {
        base_formant.clamp(MIN_FORMANT_SHIFT_CENTS, MAX_FORMANT_SHIFT_CENTS)
    } else {
        (base_formant + pitch_map.pitch_shift_cents * 0.5)
            .clamp(MIN_FORMANT_SHIFT_CENTS, MAX_FORMANT_SHIFT_CENTS)
    };
    let throat_length_ratio = if formant_preserve {
        (f64::from(valid_voice.throat_length_ratio_q12) / 4096.0)
            .clamp(MIN_THROAT_RATIO, MAX_THROAT_RATIO)
    } else {
        let ratio_scale = 2.0_f64.powf(-pitch_map.pitch_shift_cents / 2400.0);
        ((f64::from(valid_voice.throat_length_ratio_q12) / 4096.0) * ratio_scale)
            .clamp(MIN_THROAT_RATIO, MAX_THROAT_RATIO)
    };
    let pan = (f64::from(valid_voice.pan_q12) / 4096.0).clamp(-1.0, 1.0);
    let depth = q12_to_unit_f64(valid_voice.depth_q12);
    let gain_db =
        db_q8_to_f64(valid_voice.gain_dbfs_q8).clamp(MIN_VOICE_GAIN_DB, MAX_VOICE_GAIN_DB);
    let micro_delay_ms = ms_q4_to_f64(valid_voice.micro_delay_ms_q4).clamp(0.0, MAX_MICRO_DELAY_MS);
    VoiceParams {
        enabled: valid_voice.enabled,
        mute: valid_voice.mute,
        solo: valid_voice.solo,
        pitch_shift_cents: pitch_map.pitch_shift_cents,
        formant_shift_cents,
        throat_length_ratio,
        pan,
        depth,
        gain_db,
        micro_delay_ms,
        target_midi_note: pitch_map.mapped_midi_note,
    }
}

#[must_use]
pub fn breath_protection_to_dsp(bp: BreathProtection) -> BreathProtectionConfig {
    let valid = bp.clamped();
    BreathProtectionConfig {
        enabled: valid.enabled,
        sibilance_bypass_amount: (f64::from(valid.sibilance_bypass_q8) / 255.0).clamp(0.0, 1.0),
        sibilance_threshold: 0.32,
        breath_floor_dbfs: db_q8_to_f64(valid.breath_floor_dbfs_q8)
            .clamp(MIN_BREATH_FLOOR_DBFS, MAX_BREATH_FLOOR_DBFS),
        unvoiced_dry_mix: (f64::from(valid.unvoiced_dry_mix_q8) / 255.0).clamp(0.0, 1.0),
    }
}

#[must_use]
pub fn humanize_to_dsp(h: HumanizeParams) -> HumanizeConfig {
    let valid = h.clamped();
    HumanizeConfig {
        pitch_cents_spread: f64::from(valid.pitch_cents_spread).clamp(0.0, 50.0),
        timing_ms_spread: f64::from(valid.timing_ms_spread).clamp(0.0, 20.0),
        formant_drift_cents: f64::from(valid.formant_drift_cents).clamp(0.0, 150.0),
        mod_rate_hz: 0.85,
        seed: RenderSeed::new(valid.seed),
    }
}

#[must_use]
pub fn build_dsp_config_from_state(
    state: &VocalHarmonyStudioState,
    sample_rate_hz: f64,
    max_block_frames: usize,
    lead_midi: u8,
    formant_preserve: bool,
) -> VocalHarmonyConfig {
    let valid_state = state.clamped();
    let wet_mix = q12_to_unit_f64(valid_state.dry_wet_q12);
    let dry_base = (1.0 - wet_mix).clamp(0.0, 1.0);
    let dry_gain_lin = if valid_state.lead_dry_passthrough {
        10.0_f64.powf(db_q8_to_f64(valid_state.lead_dry_gain_dbfs_q8).clamp(-60.0, 12.0) * 0.05)
    } else {
        0.0
    };
    let dry_mix = if valid_state.lead_dry_passthrough {
        (dry_base.max(0.5) * dry_gain_lin).clamp(0.0, 2.0)
    } else {
        dry_base
    };
    let mut voices = [VoiceParams::default(); MAX_HARMONY_VOICES];
    for (slot, dst) in voices.iter_mut().enumerate() {
        if let Some(cfg) = valid_state.voices.get(&(slot as u8)) {
            *dst = voice_config_to_dsp_params(
                cfg,
                valid_state.drive_mode,
                valid_state.scale,
                lead_midi,
                formant_preserve,
            );
        }
    }
    VocalHarmonyConfig {
        sample_rate_hz,
        max_block_frames,
        dry_mix,
        wet_mix,
        lead_dry_protect: valid_state.lead_dry_passthrough,
        lpc_order: DEFAULT_LPC_ORDER,
        breath_protection: breath_protection_to_dsp(valid_state.breath_protection),
        humanize: humanize_to_dsp(valid_state.humanize),
        voices,
    }
}

impl VocalHarmonyBridge {
    pub fn new(
        sample_rate_hz: f64,
        max_block_frames: usize,
    ) -> Result<Self, VocalHarmonyBridgeError> {
        let state = VocalHarmonyStudioState::default().clamped();
        let dsp_config = build_dsp_config_from_state(
            &state,
            sample_rate_hz,
            max_block_frames,
            DEFAULT_LEAD_MIDI_NOTE,
            true,
        );
        let engine = VocalHarmonyEngine::new(dsp_config.clone())?;
        Ok(Self {
            state,
            dsp_config,
            engine,
            reference_lead_midi: DEFAULT_LEAD_MIDI_NOTE,
            formant_preserve: true,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_history: DEFAULT_UNDO_CAPACITY,
            last_message_zh: "人声和声桥接器已就绪".to_string(),
        })
    }

    pub fn default_48k() -> Result<Self, VocalHarmonyBridgeError> {
        Self::new(
            DEFAULT_BRIDGE_SAMPLE_RATE_HZ,
            DEFAULT_BRIDGE_MAX_BLOCK_FRAMES,
        )
    }

    #[must_use]
    pub const fn state(&self) -> &VocalHarmonyStudioState {
        &self.state
    }

    #[must_use]
    pub const fn dsp_config(&self) -> &VocalHarmonyConfig {
        &self.dsp_config
    }

    #[must_use]
    pub const fn engine(&self) -> &VocalHarmonyEngine {
        &self.engine
    }

    pub fn engine_mut(&mut self) -> &mut VocalHarmonyEngine {
        &mut self.engine
    }

    #[must_use]
    pub const fn reference_lead_midi(&self) -> u8 {
        self.reference_lead_midi
    }

    #[must_use]
    pub const fn formant_preserve(&self) -> bool {
        self.formant_preserve
    }

    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    #[must_use]
    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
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
    pub fn last_message_zh(&self) -> &str {
        &self.last_message_zh
    }

    #[must_use]
    pub fn telemetry_snapshot(&self) -> VocalHarmonyTelemetrySnapshot {
        self.engine.telemetry_snapshot()
    }

    pub fn map_voice_pitch_for_slot(
        &self,
        slot: u8,
    ) -> Result<PitchMappingResult, VocalHarmonyBridgeError> {
        let Some(voice) = self.state.voice(slot) else {
            return Err(VocalHarmonyBridgeError::InvalidVoiceSlot {
                slot,
                max_voices: MAX_HARMONY_VOICES,
            });
        };
        Ok(map_voice_pitch(
            voice,
            self.state.drive_mode,
            self.state.scale,
            self.reference_lead_midi,
        ))
    }

    #[must_use]
    pub fn status(&self) -> VocalHarmonyBridgeStatus {
        let mut voices = [VoiceSyncSummary {
            slot: 0,
            role_label_zh: "自定义声部",
            audible: false,
            target_midi_note: DEFAULT_LEAD_MIDI_NOTE,
            pitch_shift_cents: 0.0,
            formant_shift_cents: 0.0,
            throat_length_ratio: 1.0,
            gain_db: 0.0,
            pan: 0.0,
            micro_delay_ms: 0.0,
        }; MAX_HARMONY_VOICES];
        let mut active_voice_count = 0usize;
        for (slot, dst) in voices.iter_mut().enumerate() {
            let slot_u8 = slot as u8;
            let audible = self.state.is_voice_audible(slot_u8);
            if audible {
                active_voice_count += 1;
            }
            let dsp = self.dsp_config.voices[slot];
            let role_label_zh = self
                .state
                .voice(slot_u8)
                .map_or("自定义声部", |v| v.role.label_zh());
            *dst = VoiceSyncSummary {
                slot,
                role_label_zh,
                audible,
                target_midi_note: dsp.target_midi_note,
                pitch_shift_cents: dsp.pitch_shift_cents,
                formant_shift_cents: dsp.formant_shift_cents,
                throat_length_ratio: dsp.throat_length_ratio,
                gain_db: dsp.gain_db,
                pan: dsp.pan,
                micro_delay_ms: dsp.micro_delay_ms,
            };
        }
        let fingerprint_fnv1a_64 = self.state.fingerprint_fnv1a_64().unwrap_or(0);
        VocalHarmonyBridgeStatus {
            drive_mode_label_zh: self.state.drive_mode.label_zh(),
            root_pc: self.state.scale.root_pc,
            scale_mask_12: self.state.scale.scale_mask_12,
            active_voice_count,
            formant_preserve: self.formant_preserve,
            reference_lead_midi: self.reference_lead_midi,
            undo_depth: self.undo_stack.len(),
            redo_depth: self.redo_stack.len(),
            fingerprint_fnv1a_64,
            active_preset_id: self.state.active_preset_id.clone(),
            last_message_zh: self.last_message_zh.clone(),
            voices,
        }
    }

    pub fn set_reference_lead_midi(
        &mut self,
        midi_note: u8,
    ) -> Result<(), VocalHarmonyBridgeError> {
        let clamped = midi_note.min(127);
        self.reference_lead_midi = clamped;
        self.sync_to_engine()?;
        self.last_message_zh = format!("已更新主唱参考音高：MIDI {clamped}");
        Ok(())
    }

    pub fn set_formant_preserve(&mut self, preserve: bool) -> Result<(), VocalHarmonyBridgeError> {
        self.formant_preserve = preserve;
        self.sync_to_engine()?;
        self.last_message_zh = if preserve {
            "已开启共振峰独立保持模式".to_string()
        } else {
            "已切换为音高联动共振峰模式".to_string()
        };
        Ok(())
    }

    pub fn set_drive_mode(
        &mut self,
        mode: HarmonyDriveMode,
    ) -> Result<(), VocalHarmonyBridgeError> {
        if self.state.drive_mode == mode {
            return Ok(());
        }
        self.push_undo_snapshot();
        self.state.set_drive_mode(mode);
        self.sync_to_engine()?;
        self.last_message_zh = format!("已切换和声驱动模式：{}", mode.label_zh());
        Ok(())
    }

    pub fn set_scale_constraint(
        &mut self,
        scale: ScaleConstraint,
    ) -> Result<(), VocalHarmonyBridgeError> {
        let clamped = scale.clamped();
        if self.state.scale == clamped {
            return Ok(());
        }
        self.push_undo_snapshot();
        self.state.scale = clamped;
        self.sync_to_engine()?;
        self.last_message_zh = format!(
            "已更新调式约束：根音 {}，掩码 0x{:03X}",
            clamped.root_pc, clamped.scale_mask_12
        );
        Ok(())
    }

    pub fn set_dry_wet_q12(&mut self, dry_wet_q12: u16) -> Result<(), VocalHarmonyBridgeError> {
        let clamped = dry_wet_q12.min(4096);
        if self.state.dry_wet_q12 == clamped {
            return Ok(());
        }
        self.push_undo_snapshot();
        self.state.dry_wet_q12 = clamped;
        self.sync_to_engine()?;
        self.last_message_zh = "已更新干湿比混合参数".to_string();
        Ok(())
    }

    pub fn set_lead_dry_passthrough(
        &mut self,
        passthrough: bool,
        gain_dbfs_q8: i16,
    ) -> Result<(), VocalHarmonyBridgeError> {
        let mut next = self.state.clone();
        next.lead_dry_passthrough = passthrough;
        next.lead_dry_gain_dbfs_q8 = gain_dbfs_q8;
        next.clamp_valid();
        if self.state.lead_dry_passthrough == next.lead_dry_passthrough
            && self.state.lead_dry_gain_dbfs_q8 == next.lead_dry_gain_dbfs_q8
        {
            return Ok(());
        }
        self.push_undo_snapshot();
        self.state.lead_dry_passthrough = next.lead_dry_passthrough;
        self.state.lead_dry_gain_dbfs_q8 = next.lead_dry_gain_dbfs_q8;
        self.sync_to_engine()?;
        self.last_message_zh = if passthrough {
            "已开启主唱干声直通保护".to_string()
        } else {
            "已关闭主唱干声直通保护".to_string()
        };
        Ok(())
    }

    pub fn set_breath_protection(
        &mut self,
        breath: BreathProtection,
    ) -> Result<(), VocalHarmonyBridgeError> {
        let clamped = breath.clamped();
        if self.state.breath_protection == clamped {
            return Ok(());
        }
        self.push_undo_snapshot();
        self.state.breath_protection = clamped;
        self.sync_to_engine()?;
        self.last_message_zh = "已同步呼吸与齿音保护参数".to_string();
        Ok(())
    }

    pub fn set_humanize(
        &mut self,
        humanize: HumanizeParams,
    ) -> Result<(), VocalHarmonyBridgeError> {
        let clamped = humanize.clamped();
        if self.state.humanize == clamped {
            return Ok(());
        }
        self.push_undo_snapshot();
        self.state.humanize = clamped;
        self.sync_to_engine()?;
        self.last_message_zh = "已同步声部人性化抖动参数".to_string();
        Ok(())
    }

    pub fn update_voice(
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
        let clamped = config.clamped();
        self.push_undo_snapshot();
        self.state.set_voice(slot, clamped)?;
        self.sync_voice_to_engine(slot)?;
        self.last_message_zh = format!("已同步声部 {slot}（{}）参数", clamped.role.label_zh());
        Ok(())
    }

    pub fn set_voice_mute(&mut self, slot: u8, mute: bool) -> Result<(), VocalHarmonyBridgeError> {
        if usize::from(slot) >= MAX_HARMONY_VOICES {
            return Err(VocalHarmonyBridgeError::InvalidVoiceSlot {
                slot,
                max_voices: MAX_HARMONY_VOICES,
            });
        }
        self.push_undo_snapshot();
        self.state.set_voice_mute(slot, mute)?;
        self.sync_voice_to_engine(slot)?;
        self.last_message_zh = if mute {
            format!("已静音声部 {slot}")
        } else {
            format!("已解除声部 {slot} 静音")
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
        self.push_undo_snapshot();
        self.state.set_voice_solo(slot, solo)?;
        self.sync_voice_to_engine(slot)?;
        self.last_message_zh = if solo {
            format!("已独奏声部 {slot}")
        } else {
            format!("已取消声部 {slot} 独奏")
        };
        Ok(())
    }

    pub fn set_voice_formant(
        &mut self,
        slot: u8,
        formant_shift_cents: i16,
        throat_length_ratio_q12: u16,
    ) -> Result<(), VocalHarmonyBridgeError> {
        let Some(existing) = self.state.voice(slot).copied() else {
            return Err(VocalHarmonyBridgeError::InvalidVoiceSlot {
                slot,
                max_voices: MAX_HARMONY_VOICES,
            });
        };
        let mut next = existing;
        next.formant_shift_cents = formant_shift_cents;
        next.throat_length_ratio_q12 = throat_length_ratio_q12;
        next.clamp_valid();
        self.push_undo_snapshot();
        self.state.set_voice(slot, next)?;
        self.sync_voice_to_engine(slot)?;
        self.last_message_zh = format!("已更新声部 {slot} 共振峰与咽喉长度参数");
        Ok(())
    }

    pub fn apply_builtin_preset(
        &mut self,
        preset_id_or_name: &str,
    ) -> Result<(), VocalHarmonyBridgeError> {
        let mut next = self.state.clone();
        next.apply_builtin_preset(preset_id_or_name)
            .map_err(|err| match err {
                CoreVocalHarmonyError::UnknownPreset { preset_id } => {
                    VocalHarmonyBridgeError::UnknownPreset { preset_id }
                }
                other => VocalHarmonyBridgeError::Core(other),
            })?;
        self.push_undo_snapshot();
        self.state = next;
        self.sync_to_engine()?;
        self.last_message_zh = format!("已载入人声和声预设：{preset_id_or_name}");
        Ok(())
    }

    pub fn apply_state(
        &mut self,
        next_state: VocalHarmonyStudioState,
    ) -> Result<(), VocalHarmonyBridgeError> {
        let clamped = next_state.clamped();
        if self.state == clamped {
            return Ok(());
        }
        self.push_undo_snapshot();
        self.state = clamped;
        self.sync_to_engine()?;
        self.last_message_zh = "已应用新的人声和声编排状态".to_string();
        Ok(())
    }

    pub fn undo(&mut self) -> Result<bool, VocalHarmonyBridgeError> {
        let Some(prev) = self.undo_stack.pop() else {
            self.last_message_zh = "没有可撤销的人声和声操作".to_string();
            return Ok(false);
        };
        let current = std::mem::replace(&mut self.state, prev);
        self.redo_stack.push(current);
        self.sync_to_engine()?;
        self.last_message_zh = "已撤销上一步人声和声操作".to_string();
        Ok(true)
    }

    pub fn redo(&mut self) -> Result<bool, VocalHarmonyBridgeError> {
        let Some(next) = self.redo_stack.pop() else {
            self.last_message_zh = "没有可重做的人声和声操作".to_string();
            return Ok(false);
        };
        let current = std::mem::replace(&mut self.state, next);
        self.undo_stack.push(current);
        self.sync_to_engine()?;
        self.last_message_zh = "已重做人声和声操作".to_string();
        Ok(true)
    }

    pub fn sync_to_engine(&mut self) -> Result<(), VocalHarmonyBridgeError> {
        let next_cfg = build_dsp_config_from_state(
            &self.state,
            self.dsp_config.sample_rate_hz,
            self.dsp_config.max_block_frames,
            self.reference_lead_midi,
            self.formant_preserve,
        );
        self.engine
            .set_dry_wet_mix(next_cfg.dry_mix, next_cfg.wet_mix);
        self.engine
            .set_breath_protection(next_cfg.breath_protection);
        self.engine.set_humanize(next_cfg.humanize);
        for (slot, voice_params) in next_cfg.voices.iter().enumerate() {
            self.engine.set_voice_params(slot, *voice_params)?;
        }
        self.dsp_config = next_cfg;
        Ok(())
    }

    pub fn save_to_project(&self, project: &mut Project) -> Result<u64, VocalHarmonyBridgeError> {
        let fingerprint = save_vocal_harmony_to_project(project, &self.state)?;
        Ok(fingerprint)
    }

    pub fn load_from_project(&mut self, project: &Project) -> Result<(), VocalHarmonyBridgeError> {
        let loaded = load_vocal_harmony_from_project(project)?;
        self.push_undo_snapshot();
        self.state = loaded.clamped();
        self.sync_to_engine()?;
        self.last_message_zh = "已从工程加载人声和声状态".to_string();
        Ok(())
    }

    fn sync_voice_to_engine(&mut self, slot: u8) -> Result<(), VocalHarmonyBridgeError> {
        let Some(cfg) = self.state.voice(slot) else {
            return Err(VocalHarmonyBridgeError::InvalidVoiceSlot {
                slot,
                max_voices: MAX_HARMONY_VOICES,
            });
        };
        let params = voice_config_to_dsp_params(
            cfg,
            self.state.drive_mode,
            self.state.scale,
            self.reference_lead_midi,
            self.formant_preserve,
        );
        let slot_idx = usize::from(slot);
        self.engine.set_voice_params(slot_idx, params)?;
        self.dsp_config.voices[slot_idx] = params;
        Ok(())
    }

    fn push_undo_snapshot(&mut self) {
        if self.undo_stack.len() >= self.max_history {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(self.state.clone());
        self.redo_stack.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use unbound_daw_core::patch::NonEmptyString;
    use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
    use unbound_daw_core::vocal_harmony_model::{
        MAJOR_SCALE_MASK_12, PRESET_ID_GENDER_FORMANT_SWAP, PRESET_ID_SATB_CHORALE, VoiceRole,
    };

    fn sample_project() -> Result<Project, Box<dyn std::error::Error>> {
        let title = NonEmptyString::new("人声和声测试工程")?;
        let bpm = BpmMilli::new(120_000)?;
        let sig = TimeSignature::new(4, BeatUnit::Quarter)?;
        Ok(Project::new(title, Timebase::new(bpm, sig)))
    }

    #[test]
    fn bridge_initializes_with_valid_defaults() -> Result<(), VocalHarmonyBridgeError> {
        let bridge = VocalHarmonyBridge::default_48k()?;
        let status = bridge.status();
        assert_eq!(status.drive_mode_label_zh, "调式锁轨");
        assert_eq!(status.active_voice_count, 0);
        assert!(status.formant_preserve);
        assert_eq!(status.reference_lead_midi, DEFAULT_LEAD_MIDI_NOTE);
        assert!(!bridge.can_undo());
        assert!(!bridge.can_redo());
        Ok(())
    }

    #[test]
    fn voice_config_syncs_to_dsp_engine() -> Result<(), VocalHarmonyBridgeError> {
        let mut bridge = VocalHarmonyBridge::default_48k()?;
        let voice = HarmonyVoiceConfig {
            enabled: true,
            role: VoiceRole::Soprano,
            interval_semitones: 4,
            detune_cents: 12,
            formant_shift_cents: 180,
            throat_length_ratio_q12: 3891,
            pan_q12: -2048,
            depth_q12: 1024,
            gain_dbfs_q8: -1024,
            micro_delay_ms_q4: 160,
            mute: false,
            solo: false,
        };
        bridge.update_voice(0, voice)?;
        let synced = bridge.engine().config().voices[0];
        assert!(synced.enabled);
        assert_eq!(synced.target_midi_note, 64);
        assert!((synced.pitch_shift_cents - 412.0).abs() < 1e-6);
        assert!((synced.formant_shift_cents - 180.0).abs() < 1e-6);
        assert!((synced.gain_db - (-4.0)).abs() < 1e-6);
        assert!((synced.micro_delay_ms - 10.0).abs() < 1e-6);
        assert_eq!(bridge.status().active_voice_count, 1);
        Ok(())
    }

    #[test]
    fn scale_lock_quantizes_out_of_scale_harmony_note() -> Result<(), VocalHarmonyBridgeError> {
        let mut bridge = VocalHarmonyBridge::default_48k()?;
        bridge.set_drive_mode(HarmonyDriveMode::ScaleLock)?;
        bridge.set_scale_constraint(ScaleConstraint::new(0, MAJOR_SCALE_MASK_12))?;
        bridge.update_voice(
            0,
            HarmonyVoiceConfig {
                enabled: true,
                role: VoiceRole::Alto,
                interval_semitones: 1,
                detune_cents: 0,
                ..HarmonyVoiceConfig::default()
            },
        )?;
        let mapping = bridge.map_voice_pitch_for_slot(0)?;
        assert_eq!(mapping.raw_midi_note, 61);
        assert_eq!(mapping.mapped_midi_note, 60);
        assert!(mapping.quantized_by_scale);
        assert!((mapping.pitch_shift_cents - 0.0).abs() < 1e-6);
        Ok(())
    }

    #[test]
    fn fixed_interval_bypasses_scale_quantization() -> Result<(), VocalHarmonyBridgeError> {
        let mut bridge = VocalHarmonyBridge::default_48k()?;
        bridge.set_drive_mode(HarmonyDriveMode::FixedInterval)?;
        bridge.set_scale_constraint(ScaleConstraint::new(0, MAJOR_SCALE_MASK_12))?;
        bridge.update_voice(
            1,
            HarmonyVoiceConfig {
                enabled: true,
                role: VoiceRole::Tenor,
                interval_semitones: 1,
                detune_cents: -5,
                ..HarmonyVoiceConfig::default()
            },
        )?;
        let mapping = bridge.map_voice_pitch_for_slot(1)?;
        assert_eq!(mapping.raw_midi_note, 61);
        assert_eq!(mapping.mapped_midi_note, 61);
        assert!(!mapping.quantized_by_scale);
        assert!((mapping.pitch_shift_cents - 95.0).abs() < 1e-6);
        Ok(())
    }

    #[test]
    fn formant_preservation_decouples_formant_from_pitch() -> Result<(), VocalHarmonyBridgeError> {
        let mut bridge = VocalHarmonyBridge::default_48k()?;
        bridge.update_voice(
            0,
            HarmonyVoiceConfig {
                enabled: true,
                role: VoiceRole::Soprano,
                interval_semitones: 12,
                formant_shift_cents: 100,
                throat_length_ratio_q12: 4096,
                ..HarmonyVoiceConfig::default()
            },
        )?;
        let preserved = bridge.engine().config().voices[0];
        assert!((preserved.formant_shift_cents - 100.0).abs() < 1e-6);
        assert!((preserved.throat_length_ratio - 1.0).abs() < 1e-6);

        bridge.set_formant_preserve(false)?;
        let coupled = bridge.engine().config().voices[0];
        assert!(coupled.formant_shift_cents > preserved.formant_shift_cents);
        assert!(coupled.throat_length_ratio < preserved.throat_length_ratio);
        Ok(())
    }

    #[test]
    fn mute_and_solo_rules_sync_to_status_and_engine() -> Result<(), VocalHarmonyBridgeError> {
        let mut bridge = VocalHarmonyBridge::default_48k()?;
        bridge.apply_builtin_preset(PRESET_ID_SATB_CHORALE)?;
        assert_eq!(bridge.status().active_voice_count, 4);

        bridge.set_voice_mute(0, true)?;
        assert_eq!(bridge.status().active_voice_count, 3);
        assert!(bridge.engine().config().voices[0].mute);

        bridge.set_voice_solo(2, true)?;
        assert_eq!(bridge.status().active_voice_count, 1);
        assert!(bridge.engine().config().voices[2].solo);
        assert!(bridge.status().voices[2].audible);
        assert!(!bridge.status().voices[1].audible);
        Ok(())
    }

    #[test]
    fn undo_and_redo_restore_exact_state_and_dsp_config() -> Result<(), VocalHarmonyBridgeError> {
        let mut bridge = VocalHarmonyBridge::default_48k()?;
        let initial_fp = bridge.status().fingerprint_fnv1a_64;
        bridge.set_drive_mode(HarmonyDriveMode::FixedInterval)?;
        bridge.set_voice_formant(0, 350, 3400)?;
        let edited_fp = bridge.status().fingerprint_fnv1a_64;
        assert_ne!(initial_fp, edited_fp);
        assert_eq!(bridge.undo_depth(), 2);

        assert!(bridge.undo()?);
        assert_eq!(bridge.redo_depth(), 1);
        assert!((bridge.engine().config().voices[0].formant_shift_cents - 0.0).abs() < 1e-6);

        assert!(bridge.undo()?);
        assert_eq!(bridge.status().fingerprint_fnv1a_64, initial_fp);

        assert!(bridge.redo()?);
        assert!(bridge.redo()?);
        assert_eq!(bridge.status().fingerprint_fnv1a_64, edited_fp);
        assert!((bridge.engine().config().voices[0].formant_shift_cents - 350.0).abs() < 1e-6);
        assert!(!bridge.redo()?);
        Ok(())
    }

    #[test]
    fn undo_history_respects_capacity_and_clears_redo_on_new_edit()
    -> Result<(), VocalHarmonyBridgeError> {
        let mut bridge = VocalHarmonyBridge::default_48k()?;
        for step in 0..(DEFAULT_UNDO_CAPACITY + 10) {
            let dry_wet = ((step % 100) * 40) as u16;
            bridge.set_dry_wet_q12(dry_wet)?;
        }
        assert_eq!(bridge.undo_depth(), DEFAULT_UNDO_CAPACITY);
        assert!(bridge.undo()?);
        assert_eq!(bridge.redo_depth(), 1);

        bridge.set_dry_wet_q12(3000)?;
        assert_eq!(bridge.redo_depth(), 0);
        Ok(())
    }

    #[test]
    fn builtin_preset_switch_and_project_roundtrip_preserve_fingerprint()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut bridge = VocalHarmonyBridge::default_48k()?;
        bridge.apply_builtin_preset(PRESET_ID_GENDER_FORMANT_SWAP)?;
        let fp_before = bridge.status().fingerprint_fnv1a_64;

        let mut project = sample_project()?;
        let saved_fp = bridge.save_to_project(&mut project)?;
        assert_eq!(saved_fp, fp_before);

        let mut restored = VocalHarmonyBridge::default_48k()?;
        restored.load_from_project(&project)?;
        assert_eq!(restored.status().fingerprint_fnv1a_64, fp_before);
        assert_eq!(
            restored.status().active_preset_id.as_deref(),
            Some(PRESET_ID_GENDER_FORMANT_SWAP)
        );
        Ok(())
    }

    #[test]
    fn invalid_slot_and_sample_rate_return_typed_chinese_errors() {
        let bad_sr = VocalHarmonyBridge::new(100.0, 512);
        assert!(matches!(bad_sr, Err(VocalHarmonyBridgeError::Dsp(_))));
        if let Err(err) = bad_sr {
            assert!(err.to_string().contains("DSP"));
        }

        if let Ok(mut bridge) = VocalHarmonyBridge::default_48k() {
            let bad_slot = bridge.set_voice_mute(9, true);
            assert!(matches!(
                bad_slot,
                Err(VocalHarmonyBridgeError::InvalidVoiceSlot { slot: 9, .. })
            ));
            if let Err(err) = bad_slot {
                assert!(err.to_string().contains("声部槽位超出范围"));
            }
            let bad_preset = bridge.apply_builtin_preset("missing_preset_id");
            assert!(matches!(
                bad_preset,
                Err(VocalHarmonyBridgeError::UnknownPreset { .. })
            ));
            if let Err(err) = bad_preset {
                assert!(err.to_string().contains("未找到指定人声和声预设"));
            }
        }
    }
}
