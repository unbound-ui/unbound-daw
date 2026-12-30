use std::collections::BTreeMap;

use unbound_daw_core::drum_trigger_model::{
    DrumPieceKind, DrumTriggerChannel, DrumTriggerCommand, DrumTriggerError, DrumTriggerHistory,
    DrumTriggerStudioState, MAX_ATTACK_MS, MAX_BLEED_REJECTION_DB, MAX_DECAY_MS, MAX_DRY_WET_MIX,
    MAX_DYNAMICS_PRESERVE, MAX_FINE_DELAY_SAMPLES, MAX_GAIN_DB_MILLI, MAX_HYSTERESIS_DB,
    MAX_MANUAL_OFFSET_SAMPLES, MAX_PAN_MILLI, MAX_RETRIGGER_HOLDOFF_MS,
    MAX_RETRIGGER_SLOPE_DB_PER_MS, MAX_THRESHOLD_DB, MAX_VELOCITY, MAX_VELOCITY_LAYERS,
    MIN_BLEED_REJECTION_DB, MIN_DRY_WET_MIX, MIN_DYNAMICS_PRESERVE, MIN_FINE_DELAY_SAMPLES,
    MIN_GAIN_DB_MILLI, MIN_HYSTERESIS_DB, MIN_MANUAL_OFFSET_SAMPLES, MIN_PAN_MILLI,
    MIN_RETRIGGER_HOLDOFF_MS, MIN_RETRIGGER_SLOPE_DB_PER_MS, MIN_THRESHOLD_DB, MIN_VELOCITY,
    PhaseAlignMode as CorePhaseAlignMode, RoundRobinMode, TriggerSampleSlot, VelocityLayerSlot,
    apply_drum_trigger_command, compute_state_fingerprint_fnv1a64,
};
use unbound_daw_core::id::AudioAssetId;
use unbound_daw_dsp::RenderSeed;
use unbound_daw_dsp::drum_trigger_engine_dsp::{
    BleedGateConfig, DrumTriggerEngineConfig, DrumTriggerTelemetryFrame, MAX_AUX_BLEED_CHANNELS,
    MAX_PHASE_SEARCH_SAMPLES, MultibandDetectorConfig, PhaseAlignConfig as DspPhaseAlignConfig,
    PhaseAlignMode as DspPhaseAlignMode, TELEMETRY_SLOT_COUNT,
};

#[derive(Debug, Clone, PartialEq)]
pub struct VelocityLayerMapping {
    pub layer_index: usize,
    pub min_velocity: u8,
    pub max_velocity: u8,
    pub gain_db_milli: i32,
    pub tune_cents: i32,
    pub asset_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DrumTriggerTelemetrySnapshot {
    pub phase_correlation: f32,
    pub estimated_lag_samples: f32,
    pub phase_locked: bool,
    pub bleed_floor_db: f32,
    pub band_energies_db: [f32; 3],
    pub slot_levels_db: [f32; TELEMETRY_SLOT_COUNT],
    pub slot_active_layer: [u8; TELEMETRY_SLOT_COUNT],
    pub slot_active_rr: [u8; TELEMETRY_SLOT_COUNT],
    pub hit_total_count: u64,
    pub bleed_suppressed_count: u64,
}

impl Default for DrumTriggerTelemetrySnapshot {
    fn default() -> Self {
        Self {
            phase_correlation: 1.0,
            estimated_lag_samples: 0.0,
            phase_locked: false,
            bleed_floor_db: -60.0,
            band_energies_db: [-60.0; 3],
            slot_levels_db: [-60.0; TELEMETRY_SLOT_COUNT],
            slot_active_layer: [0; TELEMETRY_SLOT_COUNT],
            slot_active_rr: [0; TELEMETRY_SLOT_COUNT],
            hit_total_count: 0,
            bleed_suppressed_count: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DrumTriggerChannelSnapshot {
    pub channel_id: u32,
    pub name: String,
    pub piece_kind: DrumPieceKind,
    pub piece_label_zh: &'static str,
    pub enabled: bool,
    pub threshold_db: f32,
    pub hysteresis_db: f32,
    pub bleed_rejection_ratio_db: f32,
    pub bleed_enabled: bool,
    pub retrigger_holdoff_ms: f32,
    pub retrigger_mask_slope_db_per_ms: f32,
    pub phase_mode: CorePhaseAlignMode,
    pub phase_mode_label_zh: &'static str,
    pub manual_offset_samples: f32,
    pub master_polarity_inverted: bool,
    pub dry_wet_mix: f32,
    pub dynamics_preserve: f32,
    pub slot_count: usize,
    pub state_fingerprint: u64,
    pub undo_len: usize,
    pub redo_len: usize,
}

pub const DEFAULT_MIDI_EXPORT_BUFFER_CAPACITY: usize = 4096;
pub const DEFAULT_MIDI_EXPORT_CHANNEL: u8 = 9;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrumTriggerMidiExportEvent {
    pub channel_id: u32,
    pub piece_kind: DrumPieceKind,
    pub midi_channel: u8,
    pub note: u8,
    pub velocity: u8,
    pub sample_frame: u64,
    pub duration_samples: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DryWetAbSlot {
    A,
    B,
}

impl DryWetAbSlot {
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::A => Self::B,
            Self::B => Self::A,
        }
    }

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::A => "对比槽位 A",
            Self::B => "对比槽位 B",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DryWetAbState {
    pub active_slot: DryWetAbSlot,
    pub slot_a_mix: f32,
    pub slot_b_mix: f32,
}

impl Default for DryWetAbState {
    fn default() -> Self {
        Self::new_dry_wet()
    }
}

impl DryWetAbState {
    #[must_use]
    pub const fn new_dry_wet() -> Self {
        Self {
            active_slot: DryWetAbSlot::B,
            slot_a_mix: MIN_DRY_WET_MIX,
            slot_b_mix: MAX_DRY_WET_MIX,
        }
    }

    #[must_use]
    pub const fn active_mix(self) -> f32 {
        match self.active_slot {
            DryWetAbSlot::A => self.slot_a_mix,
            DryWetAbSlot::B => self.slot_b_mix,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DrumTriggerBridge {
    state: DrumTriggerStudioState,
    history: DrumTriggerHistory,
    active_channel_id: Option<u32>,
    telemetry: DrumTriggerTelemetrySnapshot,
    midi_export_buffer: Vec<DrumTriggerMidiExportEvent>,
    midi_export_capacity: usize,
    midi_export_channel: u8,
    midi_export_dropped_count: u64,
    piece_midi_note_overrides: BTreeMap<DrumPieceKind, u8>,
    ab_states: BTreeMap<u32, DryWetAbState>,
    status_message_zh: String,
}

impl Default for DrumTriggerBridge {
    fn default() -> Self {
        Self::new_standard_kit()
    }
}

impl DrumTriggerBridge {
    #[must_use]
    pub fn new(state: DrumTriggerStudioState) -> Self {
        let active_channel_id = state.channels.keys().next().copied();
        let status_message_zh = if active_channel_id.is_some() {
            "鼓组触发桥接器已就绪".to_owned()
        } else {
            "当前工程尚无鼓件触发通道".to_owned()
        };
        let mut ab_states = BTreeMap::new();
        for (&channel_id, channel) in &state.channels {
            let slot_b_mix = clamp_finite(
                channel.phase_config.dry_wet_mix,
                MIN_DRY_WET_MIX,
                MAX_DRY_WET_MIX,
            );
            ab_states.insert(
                channel_id,
                DryWetAbState {
                    active_slot: DryWetAbSlot::B,
                    slot_a_mix: MIN_DRY_WET_MIX,
                    slot_b_mix,
                },
            );
        }
        Self {
            state,
            history: DrumTriggerHistory::new(),
            active_channel_id,
            telemetry: DrumTriggerTelemetrySnapshot::default(),
            midi_export_buffer: Vec::new(),
            midi_export_capacity: DEFAULT_MIDI_EXPORT_BUFFER_CAPACITY,
            midi_export_channel: DEFAULT_MIDI_EXPORT_CHANNEL,
            midi_export_dropped_count: 0,
            piece_midi_note_overrides: BTreeMap::new(),
            ab_states,
            status_message_zh,
        }
    }

    #[must_use]
    pub fn new_standard_kit() -> Self {
        Self::new(DrumTriggerStudioState::with_standard_kit_preset())
    }

    #[must_use]
    pub fn state(&self) -> &DrumTriggerStudioState {
        &self.state
    }

    #[must_use]
    pub fn status_message_zh(&self) -> &str {
        &self.status_message_zh
    }

    #[must_use]
    pub fn telemetry(&self) -> &DrumTriggerTelemetrySnapshot {
        &self.telemetry
    }

    #[must_use]
    pub fn active_channel_id(&self) -> Option<u32> {
        self.active_channel_id
    }

    #[must_use]
    pub fn active_channel(&self) -> Option<&DrumTriggerChannel> {
        let id = self.active_channel_id?;
        self.state.channels.get(&id)
    }

    pub fn select_channel(&mut self, channel_id: u32) -> Result<(), DrumTriggerError> {
        if !self.state.channels.contains_key(&channel_id) {
            return Err(DrumTriggerError::ChannelNotFound { channel_id });
        }
        self.active_channel_id = Some(channel_id);
        self.status_message_zh = format!("已切换至鼓件通道 {channel_id}");
        Ok(())
    }

    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.history.undo_len() > 0
    }

    #[must_use]
    pub fn can_redo(&self) -> bool {
        self.history.redo_len() > 0
    }

    #[must_use]
    pub fn undo_len(&self) -> usize {
        self.history.undo_len()
    }

    #[must_use]
    pub fn redo_len(&self) -> usize {
        self.history.redo_len()
    }

    #[must_use]
    pub fn state_fingerprint_fnv1a64(&self) -> u64 {
        compute_state_fingerprint_fnv1a64(&self.state)
    }

    pub fn apply_command(&mut self, command: DrumTriggerCommand) -> Result<(), DrumTriggerError> {
        let patch = apply_drum_trigger_command(&mut self.state, command)?;
        self.history.push(patch);
        if let Some(id) = self.active_channel_id {
            if !self.state.channels.contains_key(&id) {
                self.active_channel_id = self.state.channels.keys().next().copied();
            }
        } else {
            self.active_channel_id = self.state.channels.keys().next().copied();
        }
        Ok(())
    }

    pub fn undo(&mut self) -> Result<bool, DrumTriggerError> {
        let changed = self.history.undo(&mut self.state)?;
        if changed {
            self.sync_active_channel_fallback();
            self.status_message_zh = "已撤销上一次鼓组触发编辑".to_owned();
        } else {
            self.status_message_zh = "当前没有可撤销的鼓组触发编辑".to_owned();
        }
        Ok(changed)
    }

    pub fn redo(&mut self) -> Result<bool, DrumTriggerError> {
        let changed = self.history.redo(&mut self.state)?;
        if changed {
            self.sync_active_channel_fallback();
            self.status_message_zh = "已重做鼓组触发编辑".to_owned();
        } else {
            self.status_message_zh = "当前没有可重做的鼓组触发编辑".to_owned();
        }
        Ok(changed)
    }

    pub fn set_transient_sensitivity(
        &mut self,
        channel_id: u32,
        threshold_db: f32,
        hysteresis_db: f32,
        bleed_rejection_ratio_db: f32,
    ) -> Result<(), DrumTriggerError> {
        let mut bleed = self
            .state
            .channels
            .get(&channel_id)
            .ok_or(DrumTriggerError::ChannelNotFound { channel_id })?
            .bleed_config
            .clone();
        bleed.threshold_db = clamp_finite(threshold_db, MIN_THRESHOLD_DB, MAX_THRESHOLD_DB);
        bleed.hysteresis_db = clamp_finite(hysteresis_db, MIN_HYSTERESIS_DB, MAX_HYSTERESIS_DB);
        bleed.bleed_rejection_ratio_db = clamp_finite(
            bleed_rejection_ratio_db,
            MIN_BLEED_REJECTION_DB,
            MAX_BLEED_REJECTION_DB,
        );
        self.apply_command(DrumTriggerCommand::UpdateBleedConfig {
            channel_id,
            bleed_config: Box::new(bleed),
        })?;
        self.status_message_zh = "已更新瞬态灵敏度与串音抑制阈值".to_owned();
        Ok(())
    }

    pub fn set_bleed_gate_enabled(
        &mut self,
        channel_id: u32,
        enabled: bool,
    ) -> Result<(), DrumTriggerError> {
        let mut bleed = self
            .state
            .channels
            .get(&channel_id)
            .ok_or(DrumTriggerError::ChannelNotFound { channel_id })?
            .bleed_config
            .clone();
        bleed.enabled = enabled;
        self.apply_command(DrumTriggerCommand::UpdateBleedConfig {
            channel_id,
            bleed_config: Box::new(bleed),
        })?;
        self.status_message_zh = if enabled {
            "已启用多麦串音抑制门".to_owned()
        } else {
            "已旁路多麦串音抑制门".to_owned()
        };
        Ok(())
    }

    pub fn set_retrigger_guard(
        &mut self,
        channel_id: u32,
        holdoff_ms: f32,
        mask_slope_db_per_ms: f32,
    ) -> Result<(), DrumTriggerError> {
        if !holdoff_ms.is_finite() {
            return Err(DrumTriggerError::NonFiniteParameter {
                field: "重触发防抖时长".to_owned(),
            });
        }
        if !(MIN_RETRIGGER_HOLDOFF_MS..=MAX_RETRIGGER_HOLDOFF_MS).contains(&holdoff_ms) {
            return Err(DrumTriggerError::OutOfRange {
                field: "重触发防抖时长".to_owned(),
                value: f64::from(holdoff_ms),
                min: f64::from(MIN_RETRIGGER_HOLDOFF_MS),
                max: f64::from(MAX_RETRIGGER_HOLDOFF_MS),
            });
        }
        if !mask_slope_db_per_ms.is_finite() {
            return Err(DrumTriggerError::NonFiniteParameter {
                field: "动态掩蔽斜率".to_owned(),
            });
        }
        if !(MIN_RETRIGGER_SLOPE_DB_PER_MS..=MAX_RETRIGGER_SLOPE_DB_PER_MS)
            .contains(&mask_slope_db_per_ms)
        {
            return Err(DrumTriggerError::OutOfRange {
                field: "动态掩蔽斜率".to_owned(),
                value: f64::from(mask_slope_db_per_ms),
                min: f64::from(MIN_RETRIGGER_SLOPE_DB_PER_MS),
                max: f64::from(MAX_RETRIGGER_SLOPE_DB_PER_MS),
            });
        }
        self.apply_command(DrumTriggerCommand::SetRetriggerGuard {
            channel_id,
            retrigger_holdoff_ms: holdoff_ms,
            retrigger_mask_slope_db_per_ms: mask_slope_db_per_ms,
        })?;
        self.status_message_zh = "已更新双触发防抖阈值".to_owned();
        Ok(())
    }

    pub fn set_slot_velocity_layers(
        &mut self,
        channel_id: u32,
        slot_index: u8,
        velocity_layers: Vec<VelocityLayerSlot>,
    ) -> Result<(), DrumTriggerError> {
        self.apply_command(DrumTriggerCommand::SetSlotVelocityLayers {
            channel_id,
            slot_index,
            velocity_layers,
        })?;
        self.status_message_zh = format!("已更新采样槽 {} 的力度层映射", slot_index + 1);
        Ok(())
    }

    pub fn map_even_velocity_layers(
        &mut self,
        channel_id: u32,
        slot_index: u8,
        layer_assets: &[Vec<AudioAssetId>],
    ) -> Result<(), DrumTriggerError> {
        if layer_assets.is_empty() {
            return Err(DrumTriggerError::EmptyField {
                field: "力度层采样列表".to_owned(),
            });
        }
        if layer_assets.len() > MAX_VELOCITY_LAYERS {
            return Err(DrumTriggerError::VelocityLayerLimitExceeded {
                channel_id,
                slot_index,
                count: layer_assets.len(),
                max: MAX_VELOCITY_LAYERS,
            });
        }
        let layers = build_even_velocity_layers(layer_assets);
        self.set_slot_velocity_layers(channel_id, slot_index, layers)
    }

    pub fn set_slot_mix_params(
        &mut self,
        channel_id: u32,
        slot_index: u8,
        gain_db_milli: i32,
        pan_milli: i16,
        polarity_inverted: bool,
        fine_delay_samples: f32,
        rr_mode: RoundRobinMode,
    ) -> Result<(), DrumTriggerError> {
        let mut slot = self.slot(channel_id, slot_index)?.clone();
        slot.gain_db_milli = gain_db_milli.clamp(MIN_GAIN_DB_MILLI, MAX_GAIN_DB_MILLI);
        slot.pan_milli = pan_milli.clamp(MIN_PAN_MILLI, MAX_PAN_MILLI);
        slot.polarity_inverted = polarity_inverted;
        slot.fine_delay_samples = clamp_finite(
            fine_delay_samples,
            MIN_FINE_DELAY_SAMPLES,
            MAX_FINE_DELAY_SAMPLES,
        );
        slot.attack_ms = clamp_finite(slot.attack_ms, 0.0, MAX_ATTACK_MS);
        slot.decay_ms = clamp_finite(slot.decay_ms, 1.0, MAX_DECAY_MS);
        slot.rr_mode = rr_mode;
        self.apply_command(DrumTriggerCommand::UpsertSlot {
            channel_id,
            slot: Box::new(slot),
        })?;
        self.status_message_zh = format!("已更新采样槽 {} 的混音与极性参数", slot_index + 1);
        Ok(())
    }

    pub fn set_slot_mute_solo(
        &mut self,
        channel_id: u32,
        slot_index: u8,
        mute: bool,
        solo: bool,
    ) -> Result<(), DrumTriggerError> {
        let mut slot = self.slot(channel_id, slot_index)?.clone();
        slot.mute = mute;
        slot.solo = solo;
        self.apply_command(DrumTriggerCommand::UpsertSlot {
            channel_id,
            slot: Box::new(slot),
        })?;
        self.status_message_zh = format!("已更新采样槽 {} 的静音与独奏状态", slot_index + 1);
        Ok(())
    }

    pub fn set_phase_alignment(
        &mut self,
        channel_id: u32,
        mode: CorePhaseAlignMode,
        manual_offset_samples: f32,
        master_polarity_inverted: bool,
        dry_wet_mix: f32,
        dynamics_preserve: f32,
    ) -> Result<(), DrumTriggerError> {
        let mut phase = self
            .state
            .channels
            .get(&channel_id)
            .ok_or(DrumTriggerError::ChannelNotFound { channel_id })?
            .phase_config
            .clone();
        phase.mode = mode;
        phase.manual_offset_samples = clamp_finite(
            manual_offset_samples,
            MIN_MANUAL_OFFSET_SAMPLES,
            MAX_MANUAL_OFFSET_SAMPLES,
        );
        phase.master_polarity_inverted = master_polarity_inverted;
        phase.dry_wet_mix = clamp_finite(dry_wet_mix, MIN_DRY_WET_MIX, MAX_DRY_WET_MIX);
        phase.dynamics_preserve = clamp_finite(
            dynamics_preserve,
            MIN_DYNAMICS_PRESERVE,
            MAX_DYNAMICS_PRESERVE,
        );
        self.apply_command(DrumTriggerCommand::UpdatePhaseConfig {
            channel_id,
            phase_config: phase,
        })?;
        self.status_message_zh = "已更新相位对齐偏移与干湿混合参数".to_owned();
        Ok(())
    }

    pub fn resolve_velocity_layer(
        &self,
        channel_id: u32,
        slot_index: u8,
        velocity: u8,
    ) -> Result<Option<VelocityLayerMapping>, DrumTriggerError> {
        let slot = self.slot(channel_id, slot_index)?;
        let clamped_vel = velocity.clamp(MIN_VELOCITY, MAX_VELOCITY);
        for (layer_index, layer) in slot.velocity_layers.iter().enumerate() {
            if clamped_vel >= layer.min_velocity && clamped_vel <= layer.max_velocity {
                return Ok(Some(VelocityLayerMapping {
                    layer_index,
                    min_velocity: layer.min_velocity,
                    max_velocity: layer.max_velocity,
                    gain_db_milli: layer.gain_db_milli,
                    tune_cents: layer.tune_cents,
                    asset_count: layer.rr_asset_ids.len(),
                }));
            }
        }
        Ok(None)
    }

    pub fn ingest_telemetry(&mut self, frame: &DrumTriggerTelemetryFrame) {
        let corr = sanitize_unit_bipolar(frame.phase_correlation);
        let lag = clamp_finite(
            frame.estimated_lag_samples,
            MIN_MANUAL_OFFSET_SAMPLES,
            MAX_MANUAL_OFFSET_SAMPLES,
        );
        let floor_db = sanitize_db(frame.bleed_floor_db);
        let band_energies_db = [
            sanitize_db(frame.band_energies_db[0]),
            sanitize_db(frame.band_energies_db[1]),
            sanitize_db(frame.band_energies_db[2]),
        ];
        let mut slot_levels_db = [-60.0; TELEMETRY_SLOT_COUNT];
        for idx in 0..TELEMETRY_SLOT_COUNT {
            slot_levels_db[idx] = sanitize_db(frame.slot_levels_db[idx]);
        }
        self.telemetry = DrumTriggerTelemetrySnapshot {
            phase_correlation: corr,
            estimated_lag_samples: lag,
            phase_locked: frame.phase_locked,
            bleed_floor_db: floor_db,
            band_energies_db,
            slot_levels_db,
            slot_active_layer: frame.slot_active_velocity_layer,
            slot_active_rr: frame.slot_active_rr_index,
            hit_total_count: frame.hit_total_count,
            bleed_suppressed_count: frame.bleed_suppressed_count,
        };
    }

    pub fn to_dsp_engine_config(
        &self,
        channel_id: u32,
        sample_rate_hz: f64,
        seed: RenderSeed,
    ) -> Result<DrumTriggerEngineConfig, DrumTriggerError> {
        let channel = self
            .state
            .channels
            .get(&channel_id)
            .ok_or(DrumTriggerError::ChannelNotFound { channel_id })?;
        let detector = MultibandDetectorConfig {
            low_crossover_hz: f64::from(channel.bleed_config.band_filter.low_cutoff_hz)
                .clamp(40.0, 2_000.0),
            high_crossover_hz: f64::from(channel.bleed_config.band_filter.high_cutoff_hz)
                .clamp(800.0, 16_000.0),
            band_weights: [
                f64::from(channel.bleed_config.band_filter.low_weight).clamp(0.0, 2.0),
                f64::from(channel.bleed_config.band_filter.mid_weight).clamp(0.0, 2.0),
                f64::from(channel.bleed_config.band_filter.high_weight).clamp(0.0, 2.0),
            ],
            retrigger_holdoff_ms: f64::from(channel.retrigger_holdoff_ms).clamp(
                f64::from(MIN_RETRIGGER_HOLDOFF_MS),
                f64::from(MAX_RETRIGGER_HOLDOFF_MS),
            ),
            retrigger_mask_slope_db_per_ms: f64::from(channel.retrigger_mask_slope_db_per_ms)
                .clamp(
                    f64::from(MIN_RETRIGGER_SLOPE_DB_PER_MS),
                    f64::from(MAX_RETRIGGER_SLOPE_DB_PER_MS),
                ),
            ..MultibandDetectorConfig::default()
        };
        let mut aux_weights = [0.0; MAX_AUX_BLEED_CHANNELS];
        for (idx, weight) in channel
            .bleed_config
            .sidechain_channel_ids
            .values()
            .take(MAX_AUX_BLEED_CHANNELS)
            .enumerate()
        {
            aux_weights[idx] = f64::from(*weight).clamp(0.0, 2.0);
        }
        let open_db = f64::from(channel.bleed_config.threshold_db).clamp(-96.0, 0.0);
        let hysteresis_db = f64::from(channel.bleed_config.hysteresis_db).clamp(0.0, 24.0);
        let bleed_gate = BleedGateConfig {
            enabled: channel.bleed_config.enabled,
            open_db,
            close_db: (open_db - hysteresis_db).clamp(-96.0, open_db),
            bleed_rejection_ratio_db: f64::from(channel.bleed_config.bleed_rejection_ratio_db)
                .clamp(0.0, 48.0),
            aux_weights,
            band_weights: detector.band_weights,
            ..BleedGateConfig::default()
        };
        let phase_align = DspPhaseAlignConfig {
            mode: map_phase_mode_to_dsp(channel.phase_config.mode),
            max_search_samples: usize::from(channel.phase_config.max_search_samples)
                .clamp(16, MAX_PHASE_SEARCH_SAMPLES),
            manual_offset_samples: f64::from(channel.phase_config.manual_offset_samples)
                .clamp(-256.0, 256.0),
            auto_polarity_invert: channel.phase_config.mode == CorePhaseAlignMode::AutoCrossCorr,
            ..DspPhaseAlignConfig::default()
        };
        Ok(DrumTriggerEngineConfig {
            sample_rate_hz: sample_rate_hz.clamp(8_000.0, 384_000.0),
            seed,
            detector,
            bleed_gate,
            phase_align,
            dry_wet_mix: f64::from(channel.phase_config.dry_wet_mix).clamp(0.0, 1.0),
            dynamics_preserve: f64::from(channel.phase_config.dynamics_preserve).clamp(0.0, 1.0),
            master_polarity_inverted: channel.phase_config.master_polarity_inverted,
            output_gain_db: 0.0,
        })
    }

    pub fn channel_snapshot(
        &self,
        channel_id: u32,
    ) -> Result<DrumTriggerChannelSnapshot, DrumTriggerError> {
        let channel = self
            .state
            .channels
            .get(&channel_id)
            .ok_or(DrumTriggerError::ChannelNotFound { channel_id })?;
        Ok(DrumTriggerChannelSnapshot {
            channel_id: channel.channel_id,
            name: channel.name.clone(),
            piece_kind: channel.piece_kind,
            piece_label_zh: channel.piece_kind.display_name_zh(),
            enabled: channel.enabled,
            threshold_db: channel.bleed_config.threshold_db,
            hysteresis_db: channel.bleed_config.hysteresis_db,
            bleed_rejection_ratio_db: channel.bleed_config.bleed_rejection_ratio_db,
            bleed_enabled: channel.bleed_config.enabled,
            retrigger_holdoff_ms: channel.retrigger_holdoff_ms,
            retrigger_mask_slope_db_per_ms: channel.retrigger_mask_slope_db_per_ms,
            phase_mode: channel.phase_config.mode,
            phase_mode_label_zh: phase_mode_label_zh(channel.phase_config.mode),
            manual_offset_samples: channel.phase_config.manual_offset_samples,
            master_polarity_inverted: channel.phase_config.master_polarity_inverted,
            dry_wet_mix: channel.phase_config.dry_wet_mix,
            dynamics_preserve: channel.phase_config.dynamics_preserve,
            slot_count: channel.slots.len(),
            state_fingerprint: self.state_fingerprint_fnv1a64(),
            undo_len: self.history.undo_len(),
            redo_len: self.history.redo_len(),
        })
    }

    #[must_use]
    pub fn channel_index_by_piece(&self) -> BTreeMap<DrumPieceKind, Vec<u32>> {
        let mut index: BTreeMap<DrumPieceKind, Vec<u32>> = BTreeMap::new();
        for (channel_id, channel) in &self.state.channels {
            index
                .entry(channel.piece_kind)
                .or_default()
                .push(*channel_id);
        }
        index
    }

    fn slot(
        &self,
        channel_id: u32,
        slot_index: u8,
    ) -> Result<&TriggerSampleSlot, DrumTriggerError> {
        let channel = self
            .state
            .channels
            .get(&channel_id)
            .ok_or(DrumTriggerError::ChannelNotFound { channel_id })?;
        channel
            .slots
            .iter()
            .find(|entry| entry.slot_index == slot_index)
            .ok_or(DrumTriggerError::SlotNotFound {
                channel_id,
                slot_index,
            })
    }

    #[must_use]
    pub fn midi_export_buffer(&self) -> &[DrumTriggerMidiExportEvent] {
        &self.midi_export_buffer
    }

    #[must_use]
    pub fn midi_export_len(&self) -> usize {
        self.midi_export_buffer.len()
    }

    #[must_use]
    pub fn midi_export_capacity(&self) -> usize {
        self.midi_export_capacity
    }

    #[must_use]
    pub fn midi_export_channel(&self) -> u8 {
        self.midi_export_channel
    }

    #[must_use]
    pub fn midi_export_dropped_count(&self) -> u64 {
        self.midi_export_dropped_count
    }

    pub fn set_midi_export_capacity(&mut self, capacity: usize) {
        let clamped = capacity.max(1);
        self.midi_export_capacity = clamped;
        if self.midi_export_buffer.len() > clamped {
            let overflow = self.midi_export_buffer.len() - clamped;
            self.midi_export_buffer.drain(0..overflow);
            self.midi_export_dropped_count = self
                .midi_export_dropped_count
                .saturating_add(overflow as u64);
        }
        self.status_message_zh = format!("已将导出事件缓冲容量设为 {clamped}");
    }

    pub fn set_midi_export_channel(&mut self, midi_channel: u8) {
        let clamped = midi_channel.min(15);
        self.midi_export_channel = clamped;
        self.status_message_zh = format!("已将导出音符通道设为 {}", clamped + 1);
    }

    pub fn set_piece_midi_note(&mut self, piece_kind: DrumPieceKind, note: u8) {
        let clamped = note.min(MAX_VELOCITY);
        self.piece_midi_note_overrides.insert(piece_kind, clamped);
        self.status_message_zh =
            format!("已将{}映射至音高 {clamped}", piece_kind.display_name_zh());
    }

    #[must_use]
    pub fn resolve_piece_midi_note(&self, piece_kind: DrumPieceKind) -> u8 {
        self.piece_midi_note_overrides
            .get(&piece_kind)
            .copied()
            .unwrap_or_else(|| piece_kind.default_midi_note())
            .min(MAX_VELOCITY)
    }

    pub fn record_midi_export_event(
        &mut self,
        channel_id: u32,
        sample_frame: u64,
        velocity: u8,
        duration_samples: u32,
    ) -> Result<DrumTriggerMidiExportEvent, DrumTriggerError> {
        let piece_kind = self
            .state
            .channels
            .get(&channel_id)
            .ok_or(DrumTriggerError::ChannelNotFound { channel_id })?
            .piece_kind;
        let event = DrumTriggerMidiExportEvent {
            channel_id,
            piece_kind,
            midi_channel: self.midi_export_channel,
            note: self.resolve_piece_midi_note(piece_kind),
            velocity: velocity.clamp(MIN_VELOCITY, MAX_VELOCITY),
            sample_frame,
            duration_samples: duration_samples.max(1),
        };
        if self.midi_export_buffer.len() >= self.midi_export_capacity {
            let overflow = self.midi_export_buffer.len() + 1 - self.midi_export_capacity;
            self.midi_export_buffer.drain(0..overflow);
            self.midi_export_dropped_count = self
                .midi_export_dropped_count
                .saturating_add(overflow as u64);
        }
        self.midi_export_buffer.push(event.clone());
        self.status_message_zh = format!(
            "已缓冲{}触发事件（共 {} 条）",
            piece_kind.display_name_zh(),
            self.midi_export_buffer.len()
        );
        Ok(event)
    }

    pub fn drain_midi_export_buffer(&mut self) -> Vec<DrumTriggerMidiExportEvent> {
        let mut drained = std::mem::take(&mut self.midi_export_buffer);
        drained.sort_by_key(|event| (event.sample_frame, event.channel_id, event.note));
        self.status_message_zh = format!("已导出并清空 {} 条鼓组触发事件", drained.len());
        drained
    }

    pub fn clear_midi_export_buffer(&mut self) {
        self.midi_export_buffer.clear();
        self.midi_export_dropped_count = 0;
        self.status_message_zh = "已清空鼓组触发导出事件缓冲".to_owned();
    }

    pub fn dry_wet_ab_state(&self, channel_id: u32) -> Result<DryWetAbState, DrumTriggerError> {
        let channel = self
            .state
            .channels
            .get(&channel_id)
            .ok_or(DrumTriggerError::ChannelNotFound { channel_id })?;
        if let Some(ab) = self.ab_states.get(&channel_id) {
            return Ok(*ab);
        }
        Ok(DryWetAbState {
            active_slot: DryWetAbSlot::B,
            slot_a_mix: MIN_DRY_WET_MIX,
            slot_b_mix: clamp_finite(
                channel.phase_config.dry_wet_mix,
                MIN_DRY_WET_MIX,
                MAX_DRY_WET_MIX,
            ),
        })
    }

    pub fn set_dry_wet_ab_mix(
        &mut self,
        channel_id: u32,
        slot: DryWetAbSlot,
        mix: f32,
    ) -> Result<f32, DrumTriggerError> {
        let mut ab = self.dry_wet_ab_state(channel_id)?;
        let clamped = clamp_finite(mix, MIN_DRY_WET_MIX, MAX_DRY_WET_MIX);
        match slot {
            DryWetAbSlot::A => ab.slot_a_mix = clamped,
            DryWetAbSlot::B => ab.slot_b_mix = clamped,
        }
        self.ab_states.insert(channel_id, ab);
        if ab.active_slot == slot {
            self.apply_dry_wet_mix_value(channel_id, clamped)?;
        }
        self.status_message_zh = format!("已更新{}的干湿混合比例", slot.label_zh());
        Ok(clamped)
    }

    pub fn select_dry_wet_ab_slot(
        &mut self,
        channel_id: u32,
        slot: DryWetAbSlot,
    ) -> Result<f32, DrumTriggerError> {
        let mut ab = self.dry_wet_ab_state(channel_id)?;
        let current_mix = self
            .state
            .channels
            .get(&channel_id)
            .ok_or(DrumTriggerError::ChannelNotFound { channel_id })?
            .phase_config
            .dry_wet_mix;
        match ab.active_slot {
            DryWetAbSlot::A => {
                ab.slot_a_mix = clamp_finite(current_mix, MIN_DRY_WET_MIX, MAX_DRY_WET_MIX);
            }
            DryWetAbSlot::B => {
                ab.slot_b_mix = clamp_finite(current_mix, MIN_DRY_WET_MIX, MAX_DRY_WET_MIX);
            }
        }
        ab.active_slot = slot;
        let target_mix = ab.active_mix();
        self.ab_states.insert(channel_id, ab);
        self.apply_dry_wet_mix_value(channel_id, target_mix)?;
        self.status_message_zh = format!("已切换至{}", slot.label_zh());
        Ok(target_mix)
    }

    pub fn toggle_dry_wet_ab(&mut self, channel_id: u32) -> Result<DryWetAbSlot, DrumTriggerError> {
        let next_slot = self.dry_wet_ab_state(channel_id)?.active_slot.toggled();
        self.select_dry_wet_ab_slot(channel_id, next_slot)?;
        Ok(next_slot)
    }

    fn apply_dry_wet_mix_value(
        &mut self,
        channel_id: u32,
        dry_wet_mix: f32,
    ) -> Result<(), DrumTriggerError> {
        let mut phase = self
            .state
            .channels
            .get(&channel_id)
            .ok_or(DrumTriggerError::ChannelNotFound { channel_id })?
            .phase_config
            .clone();
        phase.dry_wet_mix = clamp_finite(dry_wet_mix, MIN_DRY_WET_MIX, MAX_DRY_WET_MIX);
        self.apply_command(DrumTriggerCommand::UpdatePhaseConfig {
            channel_id,
            phase_config: phase,
        })
    }

    fn sync_active_channel_fallback(&mut self) {
        if let Some(id) = self.active_channel_id {
            if !self.state.channels.contains_key(&id) {
                self.active_channel_id = self.state.channels.keys().next().copied();
            }
        } else {
            self.active_channel_id = self.state.channels.keys().next().copied();
        }
    }
}

#[must_use]
pub const fn phase_mode_label_zh(mode: CorePhaseAlignMode) -> &'static str {
    match mode {
        CorePhaseAlignMode::AutoCrossCorr => "自动互相关对齐",
        CorePhaseAlignMode::ManualSamples => "手动采样偏移",
        CorePhaseAlignMode::Disabled => "关闭相位对齐",
    }
}

#[must_use]
pub const fn map_phase_mode_to_dsp(mode: CorePhaseAlignMode) -> DspPhaseAlignMode {
    match mode {
        CorePhaseAlignMode::AutoCrossCorr => DspPhaseAlignMode::AutoCrossCorr,
        CorePhaseAlignMode::ManualSamples => DspPhaseAlignMode::ManualSamples,
        CorePhaseAlignMode::Disabled => DspPhaseAlignMode::Disabled,
    }
}

#[must_use]
pub fn build_even_velocity_layers(layer_assets: &[Vec<AudioAssetId>]) -> Vec<VelocityLayerSlot> {
    let count = layer_assets.len();
    let total_span = usize::from(MAX_VELOCITY - MIN_VELOCITY) + 1;
    let mut layers = Vec::with_capacity(count);
    let mut cursor = usize::from(MIN_VELOCITY);
    for (idx, assets) in layer_assets.iter().enumerate() {
        let remaining_layers = count - idx;
        let remaining_span = total_span.saturating_sub(cursor - usize::from(MIN_VELOCITY));
        let width = remaining_span.div_ceil(remaining_layers).max(1);
        let max_vel = (cursor + width - 1).min(usize::from(MAX_VELOCITY));
        layers.push(VelocityLayerSlot {
            min_velocity: cursor as u8,
            max_velocity: max_vel as u8,
            rr_asset_ids: assets.clone(),
            gain_db_milli: 0,
            tune_cents: 0,
        });
        cursor = max_vel + 1;
    }
    layers
}

fn clamp_finite(value: f32, min: f32, max: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        0.0f32.clamp(min, max)
    }
}

fn sanitize_db(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(-60.0, 0.0)
    } else {
        -60.0
    }
}

fn sanitize_unit_bipolar(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_standard_kit_and_snapshot() -> Result<(), DrumTriggerError> {
        let bridge = DrumTriggerBridge::new_standard_kit();
        assert_eq!(bridge.active_channel_id(), Some(1));
        assert!(!bridge.can_undo());
        assert!(!bridge.can_redo());
        let snap = bridge.channel_snapshot(1)?;
        assert_eq!(snap.piece_kind, DrumPieceKind::Kick);
        assert_eq!(snap.piece_label_zh, "底鼓");
        assert_eq!(snap.slot_count, 8);
        assert_eq!(snap.phase_mode_label_zh, "自动互相关对齐");
        Ok(())
    }

    #[test]
    fn test_transient_sensitivity_and_threshold_clamping() -> Result<(), DrumTriggerError> {
        let mut bridge = DrumTriggerBridge::new_standard_kit();
        bridge.set_transient_sensitivity(1, -18.5, 5.5, 16.0)?;
        let snap = bridge.channel_snapshot(1)?;
        assert!((snap.threshold_db - (-18.5)).abs() < 1e-4);
        assert!((snap.hysteresis_db - 5.5).abs() < 1e-4);
        assert!((snap.bleed_rejection_ratio_db - 16.0).abs() < 1e-4);

        bridge.set_transient_sensitivity(1, -200.0, 99.0, -5.0)?;
        let clamped = bridge.channel_snapshot(1)?;
        assert!((clamped.threshold_db - MIN_THRESHOLD_DB).abs() < 1e-4);
        assert!((clamped.hysteresis_db - MAX_HYSTERESIS_DB).abs() < 1e-4);
        assert!((clamped.bleed_rejection_ratio_db - MIN_BLEED_REJECTION_DB).abs() < 1e-4);
        Ok(())
    }

    #[test]
    fn test_retrigger_guard_update_and_rejection() -> Result<(), DrumTriggerError> {
        let mut bridge = DrumTriggerBridge::new_standard_kit();
        bridge.set_retrigger_guard(2, 24.0, 0.8)?;
        let snap = bridge.channel_snapshot(2)?;
        assert!((snap.retrigger_holdoff_ms - 24.0).abs() < 1e-4);
        assert!((snap.retrigger_mask_slope_db_per_ms - 0.8).abs() < 1e-4);

        let nan_err = bridge.set_retrigger_guard(2, f32::NAN, 0.5);
        assert!(matches!(
            nan_err,
            Err(DrumTriggerError::NonFiniteParameter { .. })
        ));

        let range_err = bridge.set_retrigger_guard(2, 500.0, 0.5);
        assert!(matches!(
            range_err,
            Err(DrumTriggerError::OutOfRange { .. })
        ));
        Ok(())
    }

    #[test]
    fn test_bleed_gate_toggle() -> Result<(), DrumTriggerError> {
        let mut bridge = DrumTriggerBridge::new_standard_kit();
        bridge.set_bleed_gate_enabled(1, false)?;
        assert!(!bridge.channel_snapshot(1)?.bleed_enabled);
        assert!(bridge.status_message_zh().contains("旁路"));
        bridge.set_bleed_gate_enabled(1, true)?;
        assert!(bridge.channel_snapshot(1)?.bleed_enabled);
        assert!(bridge.status_message_zh().contains("启用"));
        Ok(())
    }

    #[test]
    fn test_velocity_layer_even_split_and_resolve() -> Result<(), DrumTriggerError> {
        let mut bridge = DrumTriggerBridge::new_standard_kit();
        let assets = vec![
            vec![AudioAssetId::new(101), AudioAssetId::new(102)],
            vec![AudioAssetId::new(201)],
            vec![
                AudioAssetId::new(301),
                AudioAssetId::new(302),
                AudioAssetId::new(303),
            ],
        ];
        bridge.map_even_velocity_layers(1, 0, &assets)?;

        let soft = bridge.resolve_velocity_layer(1, 0, 1)?;
        let mid = bridge.resolve_velocity_layer(1, 0, 64)?;
        let hard = bridge.resolve_velocity_layer(1, 0, 127)?;
        let (Some(soft_m), Some(mid_m), Some(hard_m)) = (soft, mid, hard) else {
            return Err(DrumTriggerError::EmptyField {
                field: "力度层解析结果".to_owned(),
            });
        };
        assert_eq!(soft_m.layer_index, 0);
        assert_eq!(soft_m.asset_count, 2);
        assert_eq!(mid_m.layer_index, 1);
        assert_eq!(mid_m.asset_count, 1);
        assert_eq!(hard_m.layer_index, 2);
        assert_eq!(hard_m.asset_count, 3);
        Ok(())
    }

    #[test]
    fn test_velocity_layer_overlap_and_gap_rejected() -> Result<(), DrumTriggerError> {
        let mut bridge = DrumTriggerBridge::new_standard_kit();
        let before = bridge.state_fingerprint_fnv1a64();
        let overlapping = vec![
            VelocityLayerSlot {
                min_velocity: 1,
                max_velocity: 70,
                rr_asset_ids: vec![AudioAssetId::new(1)],
                gain_db_milli: 0,
                tune_cents: 0,
            },
            VelocityLayerSlot {
                min_velocity: 60,
                max_velocity: 127,
                rr_asset_ids: vec![AudioAssetId::new(2)],
                gain_db_milli: 0,
                tune_cents: 0,
            },
        ];
        let err = bridge.set_slot_velocity_layers(1, 0, overlapping);
        assert!(matches!(
            err,
            Err(DrumTriggerError::OverlappingVelocityLayers { .. })
        ));
        assert_eq!(bridge.state_fingerprint_fnv1a64(), before);
        assert!(!bridge.can_undo());
        Ok(())
    }

    #[test]
    fn test_slot_mix_and_mute_solo_updates() -> Result<(), DrumTriggerError> {
        let mut bridge = DrumTriggerBridge::new_standard_kit();
        bridge.set_slot_mix_params(
            1,
            0,
            -3500,
            250,
            true,
            12.5,
            RoundRobinMode::AlternatingLeftRight,
        )?;
        bridge.set_slot_mute_solo(1, 0, false, true)?;
        let Some(channel) = bridge.active_channel() else {
            return Err(DrumTriggerError::ChannelNotFound { channel_id: 1 });
        };
        let slot = &channel.slots[0];
        assert_eq!(slot.gain_db_milli, -3500);
        assert_eq!(slot.pan_milli, 250);
        assert!(slot.polarity_inverted);
        assert!((slot.fine_delay_samples - 12.5).abs() < 1e-4);
        assert_eq!(slot.rr_mode, RoundRobinMode::AlternatingLeftRight);
        assert!(!slot.mute);
        assert!(slot.solo);
        Ok(())
    }

    #[test]
    fn test_phase_alignment_mode_and_offset() -> Result<(), DrumTriggerError> {
        let mut bridge = DrumTriggerBridge::new_standard_kit();
        bridge.set_phase_alignment(
            2,
            CorePhaseAlignMode::ManualSamples,
            17.35,
            true,
            0.72,
            0.65,
        )?;
        let snap = bridge.channel_snapshot(2)?;
        assert_eq!(snap.phase_mode, CorePhaseAlignMode::ManualSamples);
        assert_eq!(snap.phase_mode_label_zh, "手动采样偏移");
        assert!((snap.manual_offset_samples - 17.35).abs() < 1e-4);
        assert!(snap.master_polarity_inverted);
        assert!((snap.dry_wet_mix - 0.72).abs() < 1e-4);
        assert!((snap.dynamics_preserve - 0.65).abs() < 1e-4);
        Ok(())
    }

    #[test]
    fn test_undo_redo_state_roundtrip_and_fingerprint() -> Result<(), DrumTriggerError> {
        let mut bridge = DrumTriggerBridge::new_standard_kit();
        let fp0 = bridge.state_fingerprint_fnv1a64();

        bridge.set_transient_sensitivity(1, -15.0, 3.0, 10.0)?;
        let fp1 = bridge.state_fingerprint_fnv1a64();
        assert_ne!(fp0, fp1);
        assert_eq!(bridge.undo_len(), 1);
        assert_eq!(bridge.redo_len(), 0);

        bridge.set_phase_alignment(1, CorePhaseAlignMode::Disabled, 0.0, false, 1.0, 0.2)?;
        let fp2 = bridge.state_fingerprint_fnv1a64();
        assert_ne!(fp1, fp2);
        assert_eq!(bridge.undo_len(), 2);

        assert!(bridge.undo()?);
        assert_eq!(bridge.state_fingerprint_fnv1a64(), fp1);
        assert_eq!(bridge.redo_len(), 1);

        assert!(bridge.undo()?);
        assert_eq!(bridge.state_fingerprint_fnv1a64(), fp0);
        assert_eq!(bridge.redo_len(), 2);

        assert!(bridge.redo()?);
        assert_eq!(bridge.state_fingerprint_fnv1a64(), fp1);

        bridge.set_retrigger_guard(1, 30.0, 0.9)?;
        assert_eq!(bridge.redo_len(), 0);
        Ok(())
    }

    #[test]
    fn test_undo_redo_empty_returns_false() -> Result<(), DrumTriggerError> {
        let mut bridge = DrumTriggerBridge::new_standard_kit();
        assert!(!bridge.undo()?);
        assert!(!bridge.redo()?);
        Ok(())
    }

    #[test]
    fn test_dsp_engine_config_sync() -> Result<(), DrumTriggerError> {
        let mut bridge = DrumTriggerBridge::new_standard_kit();
        bridge.set_transient_sensitivity(2, -21.0, 6.0, 18.0)?;
        bridge.set_retrigger_guard(2, 22.0, 0.7)?;
        bridge.set_phase_alignment(2, CorePhaseAlignMode::ManualSamples, -8.5, true, 0.6, 0.9)?;

        let dsp = bridge.to_dsp_engine_config(2, 48_000.0, RenderSeed::new(42))?;
        assert!((dsp.sample_rate_hz - 48_000.0).abs() < 1e-6);
        assert!((dsp.detector.retrigger_holdoff_ms - 22.0).abs() < 1e-4);
        assert!((dsp.detector.retrigger_mask_slope_db_per_ms - 0.7).abs() < 1e-4);
        assert!((dsp.bleed_gate.open_db - (-21.0)).abs() < 1e-4);
        assert!((dsp.bleed_gate.close_db - (-27.0)).abs() < 1e-4);
        assert_eq!(dsp.phase_align.mode, DspPhaseAlignMode::ManualSamples);
        assert!((dsp.phase_align.manual_offset_samples - (-8.5)).abs() < 1e-4);
        assert!(dsp.master_polarity_inverted);
        assert!((dsp.dry_wet_mix - 0.6).abs() < 1e-4);
        Ok(())
    }

    #[test]
    fn test_telemetry_snapshot_sanitizes_non_finite() {
        let mut bridge = DrumTriggerBridge::new_standard_kit();
        let mut frame = DrumTriggerTelemetryFrame::default();
        frame.phase_correlation = f32::NAN;
        frame.estimated_lag_samples = f32::INFINITY;
        frame.bleed_floor_db = f32::NEG_INFINITY;
        frame.band_energies_db = [f32::NAN, -12.0, 5.0];
        frame.slot_levels_db[0] = f32::NAN;
        frame.slot_levels_db[1] = -9.5;
        frame.hit_total_count = 17;
        frame.bleed_suppressed_count = 4;
        frame.phase_locked = true;

        bridge.ingest_telemetry(&frame);
        let snap = bridge.telemetry();
        assert!((snap.phase_correlation - 0.0).abs() < 1e-6);
        assert!((snap.estimated_lag_samples - 0.0).abs() < 1e-6);
        assert!((snap.bleed_floor_db - (-60.0)).abs() < 1e-6);
        assert!((snap.band_energies_db[0] - (-60.0)).abs() < 1e-6);
        assert!((snap.band_energies_db[1] - (-12.0)).abs() < 1e-6);
        assert!((snap.band_energies_db[2] - 0.0).abs() < 1e-6);
        assert!((snap.slot_levels_db[0] - (-60.0)).abs() < 1e-6);
        assert!((snap.slot_levels_db[1] - (-9.5)).abs() < 1e-6);
        assert_eq!(snap.hit_total_count, 17);
        assert_eq!(snap.bleed_suppressed_count, 4);
        assert!(snap.phase_locked);
    }

    #[test]
    fn test_multi_channel_selection_and_invalid_channel() -> Result<(), DrumTriggerError> {
        let mut bridge = DrumTriggerBridge::new_standard_kit();
        bridge.select_channel(4)?;
        assert_eq!(bridge.active_channel_id(), Some(4));
        let err = bridge.select_channel(999);
        assert!(matches!(
            err,
            Err(DrumTriggerError::ChannelNotFound { channel_id: 999 })
        ));
        let index = bridge.channel_index_by_piece();
        assert!(index.contains_key(&DrumPieceKind::Kick));
        assert!(index.contains_key(&DrumPieceKind::SnareTop));
        Ok(())
    }

    #[test]
    fn test_midi_export_buffer_record_override_and_drain_sorted() -> Result<(), DrumTriggerError> {
        let mut bridge = DrumTriggerBridge::new_standard_kit();
        bridge.set_midi_export_channel(9);
        bridge.set_piece_midi_note(DrumPieceKind::Kick, 35);

        let ev_late = bridge.record_midi_export_event(1, 2400, 200, 512)?;
        let ev_early = bridge.record_midi_export_event(2, 480, 0, 0)?;

        assert_eq!(ev_late.note, 35);
        assert_eq!(ev_late.velocity, MAX_VELOCITY);
        assert_eq!(ev_late.midi_channel, 9);
        assert_eq!(ev_early.velocity, MIN_VELOCITY);
        assert_eq!(ev_early.duration_samples, 1);
        assert_eq!(bridge.midi_export_len(), 2);

        let drained = bridge.drain_midi_export_buffer();
        assert_eq!(drained.len(), 2);
        assert_eq!(drained[0].sample_frame, 480);
        assert_eq!(drained[1].sample_frame, 2400);
        assert_eq!(bridge.midi_export_len(), 0);
        Ok(())
    }

    #[test]
    fn test_midi_export_buffer_capacity_ring_drop_and_clear() -> Result<(), DrumTriggerError> {
        let mut bridge = DrumTriggerBridge::new_standard_kit();
        bridge.set_midi_export_capacity(2);
        bridge.record_midi_export_event(1, 100, 90, 64)?;
        bridge.record_midi_export_event(1, 200, 100, 64)?;
        bridge.record_midi_export_event(1, 300, 110, 64)?;

        assert_eq!(bridge.midi_export_len(), 2);
        assert_eq!(bridge.midi_export_dropped_count(), 1);
        assert_eq!(bridge.midi_export_buffer()[0].sample_frame, 200);
        assert_eq!(bridge.midi_export_buffer()[1].sample_frame, 300);

        bridge.clear_midi_export_buffer();
        assert_eq!(bridge.midi_export_len(), 0);
        assert_eq!(bridge.midi_export_dropped_count(), 0);
        Ok(())
    }

    #[test]
    fn test_dry_wet_ab_toggle_preserves_slot_mixes() -> Result<(), DrumTriggerError> {
        let mut bridge = DrumTriggerBridge::new_standard_kit();
        bridge.set_dry_wet_ab_mix(1, DryWetAbSlot::A, 0.15)?;
        bridge.set_dry_wet_ab_mix(1, DryWetAbSlot::B, 0.85)?;

        let slot_a = bridge.toggle_dry_wet_ab(1)?;
        assert_eq!(slot_a, DryWetAbSlot::A);
        assert!((bridge.channel_snapshot(1)?.dry_wet_mix - 0.15).abs() < 1e-4);

        let slot_b = bridge.toggle_dry_wet_ab(1)?;
        assert_eq!(slot_b, DryWetAbSlot::B);
        assert!((bridge.channel_snapshot(1)?.dry_wet_mix - 0.85).abs() < 1e-4);

        let state = bridge.dry_wet_ab_state(1)?;
        assert_eq!(state.active_slot.label_zh(), "对比槽位 B");
        assert!((state.slot_a_mix - 0.15).abs() < 1e-4);
        assert!((state.slot_b_mix - 0.85).abs() < 1e-4);
        Ok(())
    }

    #[test]
    fn test_dry_wet_ab_sanitizes_non_finite_and_rejects_missing_channel()
    -> Result<(), DrumTriggerError> {
        let mut bridge = DrumTriggerBridge::new_standard_kit();
        let sanitized = bridge.set_dry_wet_ab_mix(1, DryWetAbSlot::A, f32::NAN)?;
        assert!((sanitized - 0.0).abs() < 1e-6);

        let missing = bridge.toggle_dry_wet_ab(999);
        assert!(matches!(
            missing,
            Err(DrumTriggerError::ChannelNotFound { channel_id: 999 })
        ));
        Ok(())
    }
}
