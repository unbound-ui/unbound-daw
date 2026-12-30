use unbound_daw_core::drum_groove_extractor::{
    DrumPieceKind as ExtractorPieceKind, TransientHitEvent,
};
use unbound_daw_core::drum_trigger_model::{
    DrumTriggerChannel, PhaseAlignMode as ModelPhaseAlignMode,
    RoundRobinMode as ModelRoundRobinMode, TriggerSampleSlot,
};
use unbound_daw_core::drum_trigger_studio_bridge::map_model_piece_to_extractor;

use crate::drum_trigger_engine_dsp::{
    BleedGateConfig, DrumTriggerEngine, DrumTriggerEngineConfig, DrumTriggerError,
    DrumTriggerTelemetryFrame, MAX_AUX_BLEED_CHANNELS, MAX_TRIGGER_SLOTS, MultibandDetectorConfig,
    PhaseAlignConfig, PhaseAlignMode, SampleBuffer, TELEMETRY_HIT_RING_CAPACITY,
    TriggerRoundRobinMode, TriggerSlotConfig,
};
use crate::numeric_stability::sanitize_and_flush_f32;
use crate::{BLOCK_FRAMES, RenderSeed};

const fn fnv1a_64_const(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut idx = 0usize;
    while idx < bytes.len() {
        hash ^= bytes[idx] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        idx += 1;
    }
    hash
}

const HASH_BLEED_ENABLED: u64 = fnv1a_64_const(b"bleed_enabled");
const HASH_THRESHOLD_DB: u64 = fnv1a_64_const(b"threshold_db");
const HASH_HYSTERESIS_DB: u64 = fnv1a_64_const(b"hysteresis_db");
const HASH_BLEED_REJECTION_DB: u64 = fnv1a_64_const(b"bleed_rejection_db");
const HASH_RETRIGGER_HOLDOFF_MS: u64 = fnv1a_64_const(b"retrigger_holdoff_ms");
const HASH_RETRIGGER_SLOPE: u64 = fnv1a_64_const(b"retrigger_slope_db_ms");
const HASH_LOW_CROSSOVER_HZ: u64 = fnv1a_64_const(b"low_crossover_hz");
const HASH_HIGH_CROSSOVER_HZ: u64 = fnv1a_64_const(b"high_crossover_hz");
const HASH_PHASE_ALIGN_MODE: u64 = fnv1a_64_const(b"phase_align_mode");
const HASH_MANUAL_OFFSET: u64 = fnv1a_64_const(b"manual_offset_samples");
const HASH_MASTER_POLARITY: u64 = fnv1a_64_const(b"master_polarity_inverted");
const HASH_DRY_WET_MIX: u64 = fnv1a_64_const(b"dry_wet_mix");
const HASH_MIX: u64 = fnv1a_64_const(b"mix");
const HASH_DYNAMICS_PRESERVE: u64 = fnv1a_64_const(b"dynamics_preserve");
const HASH_OUTPUT_GAIN_DB: u64 = fnv1a_64_const(b"output_gain_db");
const HASH_BYPASS: u64 = fnv1a_64_const(b"bypass");

#[must_use]
pub const fn map_model_phase_mode(mode: ModelPhaseAlignMode) -> PhaseAlignMode {
    match mode {
        ModelPhaseAlignMode::AutoCrossCorr => PhaseAlignMode::AutoCrossCorr,
        ModelPhaseAlignMode::ManualSamples => PhaseAlignMode::ManualSamples,
        ModelPhaseAlignMode::Disabled => PhaseAlignMode::Disabled,
    }
}

#[must_use]
pub const fn map_model_rr_mode(mode: ModelRoundRobinMode) -> TriggerRoundRobinMode {
    match mode {
        ModelRoundRobinMode::Sequential => TriggerRoundRobinMode::Sequential,
        ModelRoundRobinMode::NoRepeatDeterministic => TriggerRoundRobinMode::NoRepeatDeterministic,
        ModelRoundRobinMode::AlternatingLeftRight => TriggerRoundRobinMode::AlternatingLeftRight,
        ModelRoundRobinMode::WeightedCycle => TriggerRoundRobinMode::WeightedCycle,
    }
}

#[must_use]
pub fn core_slot_to_dsp_slot_config(slot: &TriggerSampleSlot) -> TriggerSlotConfig {
    TriggerSlotConfig {
        enabled: slot.enabled,
        gain_db: f64::from(slot.gain_db_milli) / 1000.0,
        pan: f64::from(slot.pan_milli) / 1000.0,
        polarity_inverted: slot.polarity_inverted,
        fine_delay_samples: f64::from(slot.fine_delay_samples),
        tune_semitones: f64::from(slot.tune_semitones_milli) / 1000.0,
        attack_ms: f64::from(slot.attack_ms),
        decay_ms: f64::from(slot.decay_ms),
        sustain_level: f64::from(slot.sustain_level),
        release_ms: 40.0,
        mute: slot.mute,
        solo: slot.solo,
        rr_mode: map_model_rr_mode(slot.rr_mode),
    }
}

#[must_use]
pub fn core_channel_to_dsp_config(
    channel: &DrumTriggerChannel,
    sample_rate_hz: f64,
    seed: RenderSeed,
) -> DrumTriggerEngineConfig {
    let mut aux_weights = [1.0_f64; MAX_AUX_BLEED_CHANNELS];
    for (idx, (_, weight)) in channel
        .bleed_config
        .sidechain_channel_ids
        .iter()
        .take(MAX_AUX_BLEED_CHANNELS)
        .enumerate()
    {
        aux_weights[idx] = f64::from(*weight).clamp(0.0, 2.0);
    }

    let open_db = f64::from(channel.bleed_config.threshold_db).clamp(-72.0, 0.0);
    let hyst = f64::from(channel.bleed_config.hysteresis_db).clamp(0.0, 24.0);
    let close_db = (open_db - hyst).clamp(-96.0, open_db);

    let band_weights = [
        f64::from(channel.bleed_config.band_filter.low_weight).clamp(0.0, 4.0),
        f64::from(channel.bleed_config.band_filter.mid_weight).clamp(0.0, 4.0),
        f64::from(channel.bleed_config.band_filter.high_weight).clamp(0.0, 4.0),
    ];

    DrumTriggerEngineConfig {
        sample_rate_hz,
        seed,
        detector: MultibandDetectorConfig {
            low_crossover_hz: f64::from(channel.bleed_config.band_filter.low_cutoff_hz)
                .clamp(40.0, 1_500.0),
            high_crossover_hz: f64::from(channel.bleed_config.band_filter.high_cutoff_hz)
                .clamp(800.0, 12_000.0),
            band_weights,
            retrigger_holdoff_ms: f64::from(channel.retrigger_holdoff_ms).clamp(0.5, 200.0),
            retrigger_mask_slope_db_per_ms: f64::from(channel.retrigger_mask_slope_db_per_ms)
                .clamp(0.0, 6.0),
            ..MultibandDetectorConfig::default()
        },
        bleed_gate: BleedGateConfig {
            enabled: channel.bleed_config.enabled,
            open_db,
            close_db,
            bleed_rejection_ratio_db: f64::from(channel.bleed_config.bleed_rejection_ratio_db)
                .clamp(0.0, 48.0),
            aux_weights,
            band_weights,
            ..BleedGateConfig::default()
        },
        phase_align: PhaseAlignConfig {
            mode: map_model_phase_mode(channel.phase_config.mode),
            max_search_samples: usize::from(channel.phase_config.max_search_samples).clamp(16, 256),
            manual_offset_samples: f64::from(channel.phase_config.manual_offset_samples)
                .clamp(-256.0, 256.0),
            ..PhaseAlignConfig::default()
        },
        dry_wet_mix: f64::from(channel.phase_config.dry_wet_mix).clamp(0.0, 1.0),
        dynamics_preserve: f64::from(channel.phase_config.dynamics_preserve).clamp(0.0, 1.0),
        master_polarity_inverted: channel.phase_config.master_polarity_inverted,
        output_gain_db: 0.0,
    }
}

pub fn apply_core_channel_to_engine(
    channel: &DrumTriggerChannel,
    engine: &mut DrumTriggerEngine,
    seed: RenderSeed,
) {
    let cfg = core_channel_to_dsp_config(channel, engine.sample_rate_hz(), seed);
    engine.set_detector_config(cfg.detector);
    engine.set_bleed_gate_config(cfg.bleed_gate);
    engine.set_phase_align_config(cfg.phase_align);
    engine.set_dry_wet_mix(cfg.dry_wet_mix);
    engine.set_dynamics_preserve(cfg.dynamics_preserve);
    engine.set_master_polarity_inverted(cfg.master_polarity_inverted);
    engine.set_output_gain_db(cfg.output_gain_db);
    for slot in &channel.slots {
        let idx = usize::from(slot.slot_index);
        if idx < MAX_TRIGGER_SLOTS {
            let _ = engine.set_slot_config(idx, core_slot_to_dsp_slot_config(slot));
        }
    }
}

#[derive(Debug, Clone)]
pub struct OfflineDrumReplacementBatchResult {
    pub out_l: Vec<f32>,
    pub out_r: Vec<f32>,
    pub detected_hits: Vec<TransientHitEvent>,
    pub telemetry: DrumTriggerTelemetryFrame,
}

pub fn run_offline_drum_replacement_batch(
    engine: &mut DrumTriggerEngine,
    channel_id: u32,
    piece: ExtractorPieceKind,
    target_mono: &[f32],
    aux_sidechains: &[&[f32]],
) -> Result<OfflineDrumReplacementBatchResult, DrumTriggerError> {
    let total = target_mono.len();
    let mut out_l = vec![0.0_f32; total];
    let mut out_r = vec![0.0_f32; total];
    let mut detected_hits = Vec::new();
    let mut last_hit_total = engine.telemetry().hit_total_count;

    let mut offset = 0usize;
    while offset < total {
        let end = (offset + BLOCK_FRAMES).min(total);
        let mut aux_slices = [&[][..]; MAX_AUX_BLEED_CHANNELS];
        let aux_count = aux_sidechains.len().min(MAX_AUX_BLEED_CHANNELS);
        for ch in 0..aux_count {
            let slice = aux_sidechains[ch];
            if slice.len() < end {
                return Err(DrumTriggerError::AuxBufferLengthMismatch {
                    channel_index: ch,
                    aux_len: slice.len(),
                    input_len: total,
                });
            }
            aux_slices[ch] = &slice[offset..end];
        }

        engine.process_block(
            &target_mono[offset..end],
            &aux_slices[..aux_count],
            &mut out_l[offset..end],
            &mut out_r[offset..end],
        )?;

        let tel = engine.telemetry();
        let new_hits = tel.hit_total_count.saturating_sub(last_hit_total) as usize;
        if new_hits > 0 {
            let cap = TELEMETRY_HIT_RING_CAPACITY;
            let mut collected = Vec::new();
            for marker in &tel.hit_ring {
                if !marker.suppressed_by_bleed
                    && marker.sample_pos >= offset as u64
                    && marker.sample_pos < end as u64
                    && marker.velocity > 0
                {
                    collected.push(TransientHitEvent {
                        sample_frame: marker.sample_pos,
                        peak_db: f64::from(marker.peak_dbfs),
                        piece,
                        channel_id,
                        confidence: f64::from(1.0 - marker.bleed_confidence).clamp(0.0, 1.0),
                        duration_ms: 0.0,
                    });
                }
            }
            collected.sort_by_key(|ev| ev.sample_frame);
            if collected.len() > cap {
                collected.truncate(cap);
            }
            detected_hits.extend(collected);
            last_hit_total = tel.hit_total_count;
        }
        offset = end;
    }

    Ok(OfflineDrumReplacementBatchResult {
        out_l,
        out_r,
        detected_hits,
        telemetry: engine.telemetry(),
    })
}

pub fn run_offline_channel_replacement(
    channel: &DrumTriggerChannel,
    sample_rate_hz: f64,
    seed: RenderSeed,
    samples: &[(usize, usize, usize, SampleBuffer)],
    target_mono: &[f32],
    aux_sidechains: &[&[f32]],
) -> Result<OfflineDrumReplacementBatchResult, DrumTriggerError> {
    let cfg = core_channel_to_dsp_config(channel, sample_rate_hz, seed);
    let mut engine = DrumTriggerEngine::new(cfg)?;
    apply_core_channel_to_engine(channel, &mut engine, seed);
    for (slot_idx, layer_idx, rr_idx, buf) in samples {
        let _ = engine.load_slot_sample(*slot_idx, *layer_idx, *rr_idx, buf.clone())?;
    }
    let piece = map_model_piece_to_extractor(channel.piece_kind);
    run_offline_drum_replacement_batch(
        &mut engine,
        channel.channel_id,
        piece,
        target_mono,
        aux_sidechains,
    )
}

#[derive(Debug, Clone)]
pub struct DrumTriggerStudioNode {
    sample_rate_hz: f64,
    seed: RenderSeed,
    config: DrumTriggerEngineConfig,
    engine: DrumTriggerEngine,
    bypass: bool,
    last_telemetry: DrumTriggerTelemetryFrame,
}

impl DrumTriggerStudioNode {
    pub fn new(sample_rate_hz: f64, seed: RenderSeed) -> Result<Self, DrumTriggerError> {
        let config = DrumTriggerEngineConfig {
            sample_rate_hz,
            seed,
            ..DrumTriggerEngineConfig::default()
        };
        let engine = DrumTriggerEngine::new(config)?;
        let last_telemetry = engine.telemetry();
        Ok(Self {
            sample_rate_hz,
            seed,
            config,
            engine,
            bypass: false,
            last_telemetry,
        })
    }

    pub fn from_core_channel(
        channel: &DrumTriggerChannel,
        sample_rate_hz: f64,
        seed: RenderSeed,
    ) -> Result<Self, DrumTriggerError> {
        let config = core_channel_to_dsp_config(channel, sample_rate_hz, seed);
        let mut engine = DrumTriggerEngine::new(config)?;
        apply_core_channel_to_engine(channel, &mut engine, seed);
        let last_telemetry = engine.telemetry();
        Ok(Self {
            sample_rate_hz,
            seed,
            config,
            engine,
            bypass: !channel.enabled,
            last_telemetry,
        })
    }

    pub fn load_slot_sample(
        &mut self,
        slot_index: usize,
        layer_index: usize,
        rr_index: usize,
        buffer: SampleBuffer,
    ) -> Result<usize, DrumTriggerError> {
        self.engine
            .load_slot_sample(slot_index, layer_index, rr_index, buffer)
    }

    pub fn reset(&mut self) {
        self.engine.reset();
        self.last_telemetry = self.engine.telemetry();
    }

    #[must_use]
    pub const fn telemetry(&self) -> DrumTriggerTelemetryFrame {
        self.last_telemetry
    }

    #[must_use]
    pub const fn engine(&self) -> &DrumTriggerEngine {
        &self.engine
    }

    pub fn engine_mut(&mut self) -> &mut DrumTriggerEngine {
        &mut self.engine
    }

    #[must_use]
    pub const fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    #[must_use]
    pub const fn seed(&self) -> RenderSeed {
        self.seed
    }

    pub fn process_block_with_sidechains(
        &mut self,
        target_mono: &[f32],
        aux_sidechains: &[&[f32]],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<DrumTriggerTelemetryFrame, DrumTriggerError> {
        let len = target_mono.len().min(out_l.len()).min(out_r.len());
        if self.bypass {
            for i in 0..len {
                let s = sanitize_and_flush_f32(target_mono[i]);
                out_l[i] = s;
                out_r[i] = s;
            }
            return Ok(self.last_telemetry);
        }
        self.engine.process_block(
            &target_mono[..len],
            aux_sidechains,
            &mut out_l[..len],
            &mut out_r[..len],
        )?;
        self.last_telemetry = self.engine.telemetry();
        Ok(self.last_telemetry)
    }

    pub fn process_range(
        &mut self,
        in_l: &[f64; BLOCK_FRAMES],
        in_r: &[f64; BLOCK_FRAMES],
        out_l: &mut [f64; BLOCK_FRAMES],
        out_r: &mut [f64; BLOCK_FRAMES],
        start: usize,
        end: usize,
    ) {
        let clamped_start = start.min(BLOCK_FRAMES);
        let clamped_end = end.min(BLOCK_FRAMES);
        if clamped_start >= clamped_end {
            return;
        }
        let len = clamped_end - clamped_start;
        let mut mono = [0.0_f32; BLOCK_FRAMES];
        let mut dst_l = [0.0_f32; BLOCK_FRAMES];
        let mut dst_r = [0.0_f32; BLOCK_FRAMES];
        for i in 0..len {
            let l = in_l[clamped_start + i];
            let r = in_r[clamped_start + i];
            mono[i] = (0.5 * (l + r)) as f32;
        }
        let _ = self.process_block_with_sidechains(
            &mono[..len],
            &[],
            &mut dst_l[..len],
            &mut dst_r[..len],
        );
        for i in 0..len {
            out_l[clamped_start + i] = f64::from(sanitize_and_flush_f32(dst_l[i]));
            out_r[clamped_start + i] = f64::from(sanitize_and_flush_f32(dst_r[i]));
        }
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        match param_hash {
            HASH_BLEED_ENABLED => {
                self.config.bleed_gate.enabled = value >= 0.5;
                self.engine.set_bleed_gate_config(self.config.bleed_gate);
                true
            }
            HASH_THRESHOLD_DB => {
                let open_db = value.clamp(-72.0, 0.0);
                let hyst = (self.config.bleed_gate.open_db - self.config.bleed_gate.close_db)
                    .clamp(0.0, 24.0);
                self.config.bleed_gate.open_db = open_db;
                self.config.bleed_gate.close_db = (open_db - hyst).clamp(-96.0, open_db);
                self.engine.set_bleed_gate_config(self.config.bleed_gate);
                true
            }
            HASH_HYSTERESIS_DB => {
                let hyst = value.clamp(0.0, 24.0);
                self.config.bleed_gate.close_db = (self.config.bleed_gate.open_db - hyst)
                    .clamp(-96.0, self.config.bleed_gate.open_db);
                self.engine.set_bleed_gate_config(self.config.bleed_gate);
                true
            }
            HASH_BLEED_REJECTION_DB => {
                self.config.bleed_gate.bleed_rejection_ratio_db = value.clamp(0.0, 48.0);
                self.engine.set_bleed_gate_config(self.config.bleed_gate);
                true
            }
            HASH_RETRIGGER_HOLDOFF_MS => {
                self.config.detector.retrigger_holdoff_ms = value.clamp(0.5, 200.0);
                self.engine.set_detector_config(self.config.detector);
                true
            }
            HASH_RETRIGGER_SLOPE => {
                self.config.detector.retrigger_mask_slope_db_per_ms = value.clamp(0.0, 6.0);
                self.engine.set_detector_config(self.config.detector);
                true
            }
            HASH_LOW_CROSSOVER_HZ => {
                self.config.detector.low_crossover_hz = value.clamp(40.0, 1_500.0);
                self.engine.set_detector_config(self.config.detector);
                true
            }
            HASH_HIGH_CROSSOVER_HZ => {
                self.config.detector.high_crossover_hz = value.clamp(800.0, 12_000.0);
                self.engine.set_detector_config(self.config.detector);
                true
            }
            HASH_PHASE_ALIGN_MODE => {
                self.config.phase_align.mode = match value.round().clamp(0.0, 2.0) as u16 {
                    0 => PhaseAlignMode::AutoCrossCorr,
                    1 => PhaseAlignMode::ManualSamples,
                    _ => PhaseAlignMode::Disabled,
                };
                self.engine.set_phase_align_config(self.config.phase_align);
                true
            }
            HASH_MANUAL_OFFSET => {
                self.config.phase_align.manual_offset_samples = value.clamp(-256.0, 256.0);
                self.engine.set_phase_align_config(self.config.phase_align);
                true
            }
            HASH_MASTER_POLARITY => {
                let inv = value >= 0.5;
                self.config.master_polarity_inverted = inv;
                self.engine.set_master_polarity_inverted(inv);
                true
            }
            HASH_DRY_WET_MIX | HASH_MIX => {
                let mix = value.clamp(0.0, 1.0);
                self.config.dry_wet_mix = mix;
                self.engine.set_dry_wet_mix(mix);
                true
            }
            HASH_DYNAMICS_PRESERVE => {
                let dyn_p = value.clamp(0.0, 1.0);
                self.config.dynamics_preserve = dyn_p;
                self.engine.set_dynamics_preserve(dyn_p);
                true
            }
            HASH_OUTPUT_GAIN_DB => {
                let gain = value.clamp(-24.0, 12.0);
                self.config.output_gain_db = gain;
                self.engine.set_output_gain_db(gain);
                true
            }
            HASH_BYPASS => {
                self.bypass = value >= 0.5;
                true
            }
            _ => false,
        }
    }

    pub fn set_enum_index_by_hash(&mut self, param_hash: u64, index: u16) -> bool {
        self.set_float_param_by_hash(param_hash, f64::from(index))
    }
}
