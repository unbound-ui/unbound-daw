use unbound_daw_core::dj_deck_model::{
    BeatFxType as CoreBeatFxType, CrossfaderAssign as CoreCrossfaderAssign,
    CrossfaderCurve as CoreCrossfaderCurve, DeckSlot, DeckTransportState, DjStemStudioState,
    StemKind,
};

use crate::BLOCK_FRAMES;
use crate::dj_stem_remix_dsp::{
    BeatFxKind, BeatFxParams, CrossfaderAssign, CrossfaderCurve, DeckLoopRange, DeckPlaybackMode,
    DeckTransportParams, DjDeckConfig, DjEngineTelemetry, DjOfflineRenderOutput, DjStemRemixEngine,
    IsolatorEqParams, MAX_DJ_DSP_DECKS, StemGains, StereoAudioBufferView,
};
use crate::smoother::flush_denormal;

const fn param_hash(name: &str) -> u64 {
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

const HASH_CROSSFADER_POSITION: u64 = param_hash("crossfader_position");
const HASH_CROSSFADER_CURVE: u64 = param_hash("crossfader_curve");
const HASH_CUE_MASTER_MIX: u64 = param_hash("cue_master_mix");
const HASH_MASTER_BPM: u64 = param_hash("master_bpm");
const HASH_DECK_A_FADER: u64 = param_hash("deck_a_fader");
const HASH_DECK_B_FADER: u64 = param_hash("deck_b_fader");
const HASH_DECK_A_STEM_DRUMS: u64 = param_hash("deck_a_stem_drums");
const HASH_DECK_A_STEM_BASS: u64 = param_hash("deck_a_stem_bass");
const HASH_DECK_A_STEM_VOCALS: u64 = param_hash("deck_a_stem_vocals");
const HASH_DECK_A_STEM_OTHER: u64 = param_hash("deck_a_stem_other");
const HASH_BEAT_FX_KIND: u64 = param_hash("beat_fx_kind");
const HASH_BEAT_FX_WET: u64 = param_hash("beat_fx_wet");

#[must_use]
pub const fn map_crossfader_assign(assign: CoreCrossfaderAssign) -> CrossfaderAssign {
    match assign {
        CoreCrossfaderAssign::SideA => CrossfaderAssign::SideA,
        CoreCrossfaderAssign::Thru => CrossfaderAssign::Thru,
        CoreCrossfaderAssign::SideB => CrossfaderAssign::SideB,
    }
}

#[must_use]
pub const fn map_crossfader_curve(curve: CoreCrossfaderCurve) -> CrossfaderCurve {
    match curve {
        CoreCrossfaderCurve::Linear => CrossfaderCurve::Linear,
        CoreCrossfaderCurve::ConstantPower => CrossfaderCurve::ConstantPower,
        CoreCrossfaderCurve::FastCutScratch => CrossfaderCurve::FastCutScratch,
        CoreCrossfaderCurve::CenterDip => CrossfaderCurve::CenterDip,
    }
}

#[must_use]
pub const fn map_beat_fx_kind(kind: CoreBeatFxType) -> BeatFxKind {
    match kind {
        CoreBeatFxType::Bypass => BeatFxKind::Bypass,
        CoreBeatFxType::BeatEcho => BeatFxKind::BeatEcho,
        CoreBeatFxType::BeatRoll => BeatFxKind::BeatRoll,
        CoreBeatFxType::StutterGate => BeatFxKind::StutterGate,
        CoreBeatFxType::SyncFlanger => BeatFxKind::SyncFlanger,
        CoreBeatFxType::WashReverb => BeatFxKind::WashReverb,
    }
}

fn db_to_linear(db: f32) -> f32 {
    if !db.is_finite() {
        1.0
    } else {
        10.0_f32.powf(db.clamp(-60.0, 24.0) / 20.0)
    }
}

#[derive(Debug, Clone)]
pub struct DjStemStudioProcessor {
    engine: DjStemRemixEngine,
    deck_configs: [DjDeckConfig; MAX_DJ_DSP_DECKS],
    crossfader_position: f32,
    crossfader_curve: CrossfaderCurve,
    cue_master_mix: f32,
    master_bpm: f32,
    master_beat_fx: BeatFxParams,
    scratch_in_l: [f32; BLOCK_FRAMES],
    scratch_in_r: [f32; BLOCK_FRAMES],
    scratch_master_l: [f32; BLOCK_FRAMES],
    scratch_master_r: [f32; BLOCK_FRAMES],
    scratch_cue_l: [f32; BLOCK_FRAMES],
    scratch_cue_r: [f32; BLOCK_FRAMES],
}

impl DjStemStudioProcessor {
    #[must_use]
    pub fn new(sample_rate_hz: f64) -> Self {
        let mut deck_configs = [DjDeckConfig::default(); MAX_DJ_DSP_DECKS];
        deck_configs[0].transport.playing = true;
        deck_configs[0].crossfader_assign = CrossfaderAssign::SideA;
        deck_configs[1].crossfader_assign = CrossfaderAssign::SideB;
        deck_configs[2].crossfader_assign = CrossfaderAssign::SideA;
        deck_configs[3].crossfader_assign = CrossfaderAssign::SideB;

        let mut engine = DjStemRemixEngine::new(sample_rate_hz);
        for (idx, cfg) in deck_configs.iter().enumerate() {
            engine.set_deck_config(idx, *cfg);
        }
        engine.set_crossfader(0.5, CrossfaderCurve::ConstantPower);
        engine.set_cue_master_mix(0.5);

        Self {
            engine,
            deck_configs,
            crossfader_position: 0.5,
            crossfader_curve: CrossfaderCurve::ConstantPower,
            cue_master_mix: 0.5,
            master_bpm: 128.0,
            master_beat_fx: BeatFxParams::default(),
            scratch_in_l: [0.0; BLOCK_FRAMES],
            scratch_in_r: [0.0; BLOCK_FRAMES],
            scratch_master_l: [0.0; BLOCK_FRAMES],
            scratch_master_r: [0.0; BLOCK_FRAMES],
            scratch_cue_l: [0.0; BLOCK_FRAMES],
            scratch_cue_r: [0.0; BLOCK_FRAMES],
        }
    }

    #[must_use]
    pub fn from_core_state(sample_rate_hz: f64, state: &DjStemStudioState) -> Self {
        let mut proc = Self::new(sample_rate_hz);
        proc.apply_core_state(state);
        proc
    }

    pub fn apply_core_state(&mut self, state: &DjStemStudioState) {
        self.crossfader_position = if state.crossfader_position.is_finite() {
            state.crossfader_position.clamp(0.0, 1.0)
        } else {
            0.5
        };
        self.crossfader_curve = map_crossfader_curve(state.crossfader_curve);
        self.cue_master_mix = if state.cue_master_mix.is_finite() {
            state.cue_master_mix.clamp(0.0, 1.0)
        } else {
            0.5
        };
        self.master_bpm = (f64::from(state.master_bpm_milli) / 1000.0).clamp(20.0, 300.0) as f32;

        self.engine
            .set_crossfader(self.crossfader_position, self.crossfader_curve);
        self.engine.set_cue_master_mix(self.cue_master_mix);

        for slot in DeckSlot::ALL {
            let idx = slot.index();
            let Some(deck) = state.decks.get(&slot) else {
                continue;
            };
            let base_bpm = deck
                .beatgrid
                .bpm_milli_at_sample(deck.playhead_sample)
                .map_or(self.master_bpm, |milli| (f64::from(milli) / 1000.0) as f32);
            let playing = matches!(
                deck.transport,
                DeckTransportState::Playing | DeckTransportState::CuePreview
            );
            let vinyl_brake = matches!(deck.transport, DeckTransportState::VinylBrake);
            let mode = if deck.key_lock_enabled {
                DeckPlaybackMode::KeyLock
            } else {
                DeckPlaybackMode::VinylVarispeed
            };
            let loop_range = if deck.cues_loops.auto_loop.active {
                DeckLoopRange {
                    start_sample: deck.cues_loops.auto_loop.start_sample as f64,
                    end_sample: deck.cues_loops.auto_loop.end_sample as f64,
                    active: true,
                }
            } else {
                DeckLoopRange::default()
            };

            let get_stem = |kind: StemKind| -> (f32, bool) {
                deck.mixer
                    .stems
                    .get(&kind)
                    .map_or((1.0, false), |s| (s.gain, s.muted || s.kill))
            };
            let (drums, drums_kill) = get_stem(StemKind::Drums);
            let (bass, bass_kill) = get_stem(StemKind::Bass);
            let (vocals, vocals_kill) = get_stem(StemKind::Vocals);
            let (other, other_kill) = get_stem(StemKind::Other);

            let eq = &deck.mixer.isolator_eq;
            let isolator_eq = IsolatorEqParams::from_db(
                if eq.low.full_kill {
                    None
                } else {
                    Some(eq.low.gain_db)
                },
                if eq.mid.full_kill {
                    None
                } else {
                    Some(eq.mid.gain_db)
                },
                if eq.high.full_kill {
                    None
                } else {
                    Some(eq.high.gain_db)
                },
            );

            let beat_div = f32::from(deck.mixer.beat_fx.beat_division_numerator.max(1))
                / f32::from(deck.mixer.beat_fx.beat_division_denominator.max(1));
            let beat_fx = BeatFxParams {
                kind: if deck.mixer.beat_fx.enabled {
                    map_beat_fx_kind(deck.mixer.beat_fx.effect)
                } else {
                    BeatFxKind::Bypass
                },
                wet_mix: deck.mixer.beat_fx.wet_mix.clamp(0.0, 1.0),
                beat_division: beat_div.clamp(0.125, 16.0),
                feedback: deck.mixer.beat_fx.depth.clamp(0.0, 0.95),
                bpm: self.master_bpm,
            };

            let cfg = DjDeckConfig {
                transport: DeckTransportParams {
                    playing,
                    reverse: false,
                    mode,
                    tempo_ratio: f64::from(deck.effective_playback_rate()).clamp(0.25, 4.0),
                    jog_nudge_delta: 0.0,
                    vinyl_brake_enabled: vinyl_brake,
                    vinyl_brake_tau_ms: 180.0,
                    slip_mode: deck.slip.enabled,
                    base_bpm,
                    phase_error_beats: 0.0,
                    loop_range,
                },
                stem_gains: StemGains {
                    drums,
                    bass,
                    vocals,
                    other,
                    drums_kill,
                    bass_kill,
                    vocals_kill,
                    other_kill,
                },
                stem_bass_crossover_hz: 180.0,
                isolator_eq,
                color_filter_position: if deck.mixer.color_filter.enabled {
                    deck.mixer.color_filter.bipolar_amount
                } else {
                    0.0
                },
                color_filter_resonance: deck.mixer.color_filter.resonance,
                beat_fx,
                trim_gain: db_to_linear(deck.mixer.trim_db),
                channel_fader: deck.mixer.channel_fader,
                crossfader_assign: map_crossfader_assign(deck.crossfader_assign),
                pfl_cue_enabled: deck.mixer.pfl_cue_enabled,
            };

            self.deck_configs[idx] = cfg;
            self.engine.set_deck_config(idx, cfg);
        }
    }

    pub fn set_deck_config(&mut self, deck_index: usize, config: DjDeckConfig) {
        if let Some(slot) = self.deck_configs.get_mut(deck_index) {
            *slot = config;
            self.engine.set_deck_config(deck_index, config);
        }
    }

    #[must_use]
    pub fn deck_config(&self, deck_index: usize) -> Option<DjDeckConfig> {
        self.deck_configs.get(deck_index).copied()
    }

    pub fn seek_deck(&mut self, deck_index: usize, sample_position: f64) {
        self.engine.seek_deck(deck_index, sample_position);
    }

    pub fn set_crossfader(&mut self, position: f32, curve: CrossfaderCurve) {
        if position.is_finite() {
            self.crossfader_position = position.clamp(0.0, 1.0);
        }
        self.crossfader_curve = curve;
        self.engine
            .set_crossfader(self.crossfader_position, self.crossfader_curve);
    }

    pub fn set_cue_master_mix(&mut self, mix: f32) {
        if mix.is_finite() {
            self.cue_master_mix = mix.clamp(0.0, 1.0);
            self.engine.set_cue_master_mix(self.cue_master_mix);
        }
    }

    pub fn set_master_beat_fx(&mut self, params: BeatFxParams) {
        self.master_beat_fx = params;
        self.engine.set_master_beat_fx(params);
    }

    pub fn set_tempo_bpm(&mut self, bpm: f64) {
        if !bpm.is_finite() {
            return;
        }
        self.master_bpm = bpm.clamp(20.0, 300.0) as f32;
        self.master_beat_fx.bpm = self.master_bpm;
        self.engine.set_master_beat_fx(self.master_beat_fx);
    }

    pub fn reset(&mut self) {
        self.engine.reset();
    }

    #[must_use]
    pub const fn last_telemetry(&self) -> DjEngineTelemetry {
        *self.engine.telemetry()
    }

    #[must_use]
    pub const fn sanitized_anomaly_count(&self) -> u64 {
        self.engine.sanitized_anomaly_count()
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        match param_hash {
            HASH_CROSSFADER_POSITION => {
                self.set_crossfader(value as f32, self.crossfader_curve);
                true
            }
            HASH_CUE_MASTER_MIX => {
                self.set_cue_master_mix(value as f32);
                true
            }
            HASH_MASTER_BPM => {
                self.set_tempo_bpm(value);
                true
            }
            HASH_DECK_A_FADER => {
                self.deck_configs[0].channel_fader = (value as f32).clamp(0.0, 1.5);
                self.engine.set_deck_config(0, self.deck_configs[0]);
                true
            }
            HASH_DECK_B_FADER => {
                self.deck_configs[1].channel_fader = (value as f32).clamp(0.0, 1.5);
                self.engine.set_deck_config(1, self.deck_configs[1]);
                true
            }
            HASH_DECK_A_STEM_DRUMS => {
                self.deck_configs[0].stem_gains.drums = (value as f32).clamp(0.0, 2.0);
                self.engine.set_deck_config(0, self.deck_configs[0]);
                true
            }
            HASH_DECK_A_STEM_BASS => {
                self.deck_configs[0].stem_gains.bass = (value as f32).clamp(0.0, 2.0);
                self.engine.set_deck_config(0, self.deck_configs[0]);
                true
            }
            HASH_DECK_A_STEM_VOCALS => {
                self.deck_configs[0].stem_gains.vocals = (value as f32).clamp(0.0, 2.0);
                self.engine.set_deck_config(0, self.deck_configs[0]);
                true
            }
            HASH_DECK_A_STEM_OTHER => {
                self.deck_configs[0].stem_gains.other = (value as f32).clamp(0.0, 2.0);
                self.engine.set_deck_config(0, self.deck_configs[0]);
                true
            }
            HASH_BEAT_FX_WET => {
                self.master_beat_fx.wet_mix = (value as f32).clamp(0.0, 1.0);
                self.engine.set_master_beat_fx(self.master_beat_fx);
                true
            }
            _ => false,
        }
    }

    pub fn set_enum_index_by_hash(&mut self, param_hash: u64, index: u32) -> bool {
        match param_hash {
            HASH_CROSSFADER_CURVE => {
                let curve = match index {
                    0 => CrossfaderCurve::Linear,
                    1 => CrossfaderCurve::ConstantPower,
                    2 => CrossfaderCurve::FastCutScratch,
                    3 => CrossfaderCurve::CenterDip,
                    _ => return false,
                };
                self.set_crossfader(self.crossfader_position, curve);
                true
            }
            HASH_BEAT_FX_KIND => {
                let kind = match index {
                    0 => BeatFxKind::Bypass,
                    1 => BeatFxKind::BeatEcho,
                    2 => BeatFxKind::BeatRoll,
                    3 => BeatFxKind::StutterGate,
                    4 => BeatFxKind::SyncFlanger,
                    5 => BeatFxKind::WashReverb,
                    _ => return false,
                };
                self.master_beat_fx.kind = kind;
                self.engine.set_master_beat_fx(self.master_beat_fx);
                true
            }
            _ => false,
        }
    }

    pub fn process_dual_bus_block(
        &mut self,
        sources: &[Option<StereoAudioBufferView<'_>>; MAX_DJ_DSP_DECKS],
        master_l: &mut [f32],
        master_r: &mut [f32],
        cue_l: &mut [f32],
        cue_r: &mut [f32],
    ) -> DjEngineTelemetry {
        self.engine
            .process_block(sources, master_l, master_r, cue_l, cue_r);
        *self.engine.telemetry()
    }

    pub fn render_offline_dual_bus(
        &mut self,
        sources: &[Option<StereoAudioBufferView<'_>>; MAX_DJ_DSP_DECKS],
        total_frames: usize,
    ) -> DjOfflineRenderOutput {
        self.engine.render_offline(sources, total_frames)
    }

    pub fn process_range(
        &mut self,
        in_l: &[f64],
        in_r: &[f64],
        out_l: &mut [f64],
        out_r: &mut [f64],
        start: usize,
        end: usize,
    ) {
        let clamped_end = end
            .min(in_l.len())
            .min(in_r.len())
            .min(out_l.len())
            .min(out_r.len());
        if start >= clamped_end {
            return;
        }
        let mut cursor = start;
        while cursor < clamped_end {
            let chunk = (clamped_end - cursor).min(BLOCK_FRAMES);
            for i in 0..chunk {
                let s_l = in_l[cursor + i];
                let s_r = in_r[cursor + i];
                self.scratch_in_l[i] = if s_l.is_finite() {
                    flush_denormal(s_l) as f32
                } else {
                    0.0
                };
                self.scratch_in_r[i] = if s_r.is_finite() {
                    flush_denormal(s_r) as f32
                } else {
                    0.0
                };
            }
            self.engine.seek_deck(0, 0.0);
            let view = StereoAudioBufferView::new(
                &self.scratch_in_l[..chunk],
                &self.scratch_in_r[..chunk],
            );
            let sources = [Some(view), None, None, None];
            self.engine.process_block(
                &sources,
                &mut self.scratch_master_l[..chunk],
                &mut self.scratch_master_r[..chunk],
                &mut self.scratch_cue_l[..chunk],
                &mut self.scratch_cue_r[..chunk],
            );
            for i in 0..chunk {
                out_l[cursor + i] = flush_denormal(f64::from(self.scratch_master_l[i]));
                out_r[cursor + i] = flush_denormal(f64::from(self.scratch_master_r[i]));
            }
            cursor += chunk;
        }
    }
}
