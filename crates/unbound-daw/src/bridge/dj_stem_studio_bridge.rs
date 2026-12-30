use std::f32::consts::TAU;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use unbound_daw_core::dj_deck_model::{
    BeatFxType as CoreBeatFxType, CrossfaderAssign as CoreCrossfaderAssign,
    CrossfaderCurve as CoreCrossfaderCurve, DeckSlot as CoreDeckSlot, DeckTransportState,
    DjDeckModelError, DjStemStudioState, StemKind as CoreStemKind,
};
use unbound_daw_core::dj_stem_studio_bridge::save_project_dj_stem_state;
use unbound_daw_core::model::Project;
use unbound_daw_dsp::dj_stem_remix_dsp::{
    DJ_STEM_COUNT as DSP_STEM_COUNT, DjDeckTelemetry, DjEngineTelemetry, MAX_DJ_DSP_DECKS,
};
use unbound_daw_dsp::nodes::dj_stem_studio::DjStemStudioProcessor;

use crate::views::dj_stem_mixer_ui::{
    BeatFxKind as MixerBeatFxKind, CrossfaderAssign as MixerCrossfaderAssign,
    CrossfaderCurve as MixerCrossfaderCurve, DeckSlot as MixerDeckSlot, DjStemMixerState,
    DjStemMixerUiAction, EqBand, StemKind as MixerStemKind, apply_dj_stem_mixer_action,
};
use crate::views::dj_turntable_deck_ui::{
    DeckId, DeckViewMode, DjTurntableDeckState, DjTurntableUiAction, apply_turntable_action,
};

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

const HASH_CROSSFADER_POSITION: u64 = fnv1a_64_const(b"crossfader_position");
const HASH_CROSSFADER_CURVE: u64 = fnv1a_64_const(b"crossfader_curve");
const HASH_CUE_MASTER_MIX: u64 = fnv1a_64_const(b"cue_master_mix");
const HASH_MASTER_BPM: u64 = fnv1a_64_const(b"master_bpm");
const HASH_DECK_A_FADER: u64 = fnv1a_64_const(b"deck_a_fader");
const HASH_DECK_B_FADER: u64 = fnv1a_64_const(b"deck_b_fader");
const HASH_DECK_A_STEM_DRUMS: u64 = fnv1a_64_const(b"deck_a_stem_drums");
const HASH_DECK_A_STEM_BASS: u64 = fnv1a_64_const(b"deck_a_stem_bass");
const HASH_DECK_A_STEM_VOCALS: u64 = fnv1a_64_const(b"deck_a_stem_vocals");
const HASH_DECK_A_STEM_OTHER: u64 = fnv1a_64_const(b"deck_a_stem_other");
const HASH_BEAT_FX_KIND: u64 = fnv1a_64_const(b"beat_fx_kind");
const HASH_BEAT_FX_WET: u64 = fnv1a_64_const(b"beat_fx_wet");

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DjPerformanceAction {
    ToggleDeckPlay(CoreDeckSlot),
    ToggleDeckSync(CoreDeckSlot),
    ToggleDeckKeyLock(CoreDeckSlot),
    ToggleDeckQuantize(CoreDeckSlot),
    ToggleDeckSlipMode(CoreDeckSlot),
    TriggerHotCue {
        deck: CoreDeckSlot,
        cue_index: u8,
    },
    SetDeckPitchPercent {
        deck: CoreDeckSlot,
        delta_percent: f32,
    },
    SetDeckChannelFader {
        deck: CoreDeckSlot,
        value: f32,
    },
    ToggleDeckPflCue(CoreDeckSlot),
    SetDeckStemGain {
        deck: CoreDeckSlot,
        stem: CoreStemKind,
        gain: f32,
    },
    ToggleDeckStemKill {
        deck: CoreDeckSlot,
        stem: CoreStemKind,
    },
    SetCrossfaderPosition(f32),
    SetCrossfaderCurve(CoreCrossfaderCurve),
    SetCueMasterMix(f32),
    SetBeatFxWet(f32),
    ToggleBeatFxActive,
    TriggerAutoTransition,
    SetViewMode(DeckViewMode),
}

pub struct DjStemStudioLockFreeBridge {
    param_gen: AtomicU64,
    applied_gen: AtomicU64,
    crossfader_position: AtomicU32,
    crossfader_curve: AtomicU32,
    cue_master_mix: AtomicU32,
    master_bpm: AtomicU32,
    deck_a_fader: AtomicU32,
    deck_b_fader: AtomicU32,
    deck_a_stem_drums: AtomicU32,
    deck_a_stem_bass: AtomicU32,
    deck_a_stem_vocals: AtomicU32,
    deck_a_stem_other: AtomicU32,
    beat_fx_kind: AtomicU32,
    beat_fx_wet: AtomicU32,
    telemetry_gen: AtomicU64,
    tel_master_peak_l: AtomicU32,
    tel_master_peak_r: AtomicU32,
    tel_cue_peak_l: AtomicU32,
    tel_cue_peak_r: AtomicU32,
    tel_xfader_gain_a: AtomicU32,
    tel_xfader_gain_b: AtomicU32,
    tel_deck_playhead: [AtomicU64; MAX_DJ_DSP_DECKS],
    tel_deck_slip: [AtomicU64; MAX_DJ_DSP_DECKS],
    tel_deck_bpm: [AtomicU32; MAX_DJ_DSP_DECKS],
    tel_deck_phase_err: [AtomicU32; MAX_DJ_DSP_DECKS],
    tel_deck_peak_l: [AtomicU32; MAX_DJ_DSP_DECKS],
    tel_deck_peak_r: [AtomicU32; MAX_DJ_DSP_DECKS],
    tel_deck_loop_active: [AtomicU32; MAX_DJ_DSP_DECKS],
    tel_deck_stem_rms: [[AtomicU32; DSP_STEM_COUNT]; MAX_DJ_DSP_DECKS],
}

impl Default for DjStemStudioLockFreeBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl DjStemStudioLockFreeBridge {
    #[must_use]
    pub fn new() -> Self {
        let state = DjStemStudioState::default();
        let bridge = Self {
            param_gen: AtomicU64::new(0),
            applied_gen: AtomicU64::new(0),
            crossfader_position: AtomicU32::new(state.crossfader_position.to_bits()),
            crossfader_curve: AtomicU32::new(core_curve_to_u32(state.crossfader_curve)),
            cue_master_mix: AtomicU32::new(state.cue_master_mix.to_bits()),
            master_bpm: AtomicU32::new(
                ((f64::from(state.master_bpm_milli) / 1000.0) as f32).to_bits(),
            ),
            deck_a_fader: AtomicU32::new(1.0_f32.to_bits()),
            deck_b_fader: AtomicU32::new(1.0_f32.to_bits()),
            deck_a_stem_drums: AtomicU32::new(1.0_f32.to_bits()),
            deck_a_stem_bass: AtomicU32::new(1.0_f32.to_bits()),
            deck_a_stem_vocals: AtomicU32::new(1.0_f32.to_bits()),
            deck_a_stem_other: AtomicU32::new(1.0_f32.to_bits()),
            beat_fx_kind: AtomicU32::new(0),
            beat_fx_wet: AtomicU32::new(0.0_f32.to_bits()),
            telemetry_gen: AtomicU64::new(0),
            tel_master_peak_l: AtomicU32::new(0.0_f32.to_bits()),
            tel_master_peak_r: AtomicU32::new(0.0_f32.to_bits()),
            tel_cue_peak_l: AtomicU32::new(0.0_f32.to_bits()),
            tel_cue_peak_r: AtomicU32::new(0.0_f32.to_bits()),
            tel_xfader_gain_a: AtomicU32::new(0.5_f32.to_bits()),
            tel_xfader_gain_b: AtomicU32::new(0.5_f32.to_bits()),
            tel_deck_playhead: std::array::from_fn(|_| AtomicU64::new(0.0_f64.to_bits())),
            tel_deck_slip: std::array::from_fn(|_| AtomicU64::new(0.0_f64.to_bits())),
            tel_deck_bpm: std::array::from_fn(|_| AtomicU32::new(128.0_f32.to_bits())),
            tel_deck_phase_err: std::array::from_fn(|_| AtomicU32::new(0.0_f32.to_bits())),
            tel_deck_peak_l: std::array::from_fn(|_| AtomicU32::new(0.0_f32.to_bits())),
            tel_deck_peak_r: std::array::from_fn(|_| AtomicU32::new(0.0_f32.to_bits())),
            tel_deck_loop_active: std::array::from_fn(|_| AtomicU32::new(0)),
            tel_deck_stem_rms: std::array::from_fn(|_| {
                std::array::from_fn(|_| AtomicU32::new(0.0_f32.to_bits()))
            }),
        };
        let _ = bridge.publish_state(&state);
        bridge
    }

    pub fn publish_state(&self, state: &DjStemStudioState) -> u64 {
        let xf_pos = if state.crossfader_position.is_finite() {
            state.crossfader_position.clamp(0.0, 1.0)
        } else {
            0.5
        };
        let cue_mix = if state.cue_master_mix.is_finite() {
            state.cue_master_mix.clamp(0.0, 1.0)
        } else {
            0.5
        };
        let bpm = (f64::from(state.master_bpm_milli) / 1000.0).clamp(20.0, 300.0) as f32;

        self.crossfader_position
            .store(xf_pos.to_bits(), Ordering::Relaxed);
        self.crossfader_curve
            .store(core_curve_to_u32(state.crossfader_curve), Ordering::Relaxed);
        self.cue_master_mix
            .store(cue_mix.to_bits(), Ordering::Relaxed);
        self.master_bpm.store(bpm.to_bits(), Ordering::Relaxed);

        if let Some(deck_a) = state.decks.get(&CoreDeckSlot::A) {
            self.deck_a_fader.store(
                deck_a.mixer.channel_fader.clamp(0.0, 1.5).to_bits(),
                Ordering::Relaxed,
            );
            let stem_val = |kind: CoreStemKind| -> f32 {
                deck_a
                    .mixer
                    .stems
                    .get(&kind)
                    .map_or(1.0, |s| if s.kill || s.muted { 0.0 } else { s.gain })
                    .clamp(0.0, 2.0)
            };
            self.deck_a_stem_drums
                .store(stem_val(CoreStemKind::Drums).to_bits(), Ordering::Relaxed);
            self.deck_a_stem_bass
                .store(stem_val(CoreStemKind::Bass).to_bits(), Ordering::Relaxed);
            self.deck_a_stem_vocals
                .store(stem_val(CoreStemKind::Vocals).to_bits(), Ordering::Relaxed);
            self.deck_a_stem_other
                .store(stem_val(CoreStemKind::Other).to_bits(), Ordering::Relaxed);
            let fx_kind = if deck_a.mixer.beat_fx.enabled {
                core_beat_fx_to_u32(deck_a.mixer.beat_fx.effect)
            } else {
                0
            };
            self.beat_fx_kind.store(fx_kind, Ordering::Relaxed);
            self.beat_fx_wet.store(
                deck_a.mixer.beat_fx.wet_mix.clamp(0.0, 1.0).to_bits(),
                Ordering::Relaxed,
            );
        }

        if let Some(deck_b) = state.decks.get(&CoreDeckSlot::B) {
            self.deck_b_fader.store(
                deck_b.mixer.channel_fader.clamp(0.0, 1.5).to_bits(),
                Ordering::Relaxed,
            );
        }

        self.param_gen.fetch_add(1, Ordering::Release) + 1
    }

    pub fn apply_pending_params_rt(&self, processor: &mut DjStemStudioProcessor) -> bool {
        let latest = self.param_gen.load(Ordering::Acquire);
        let applied = self.applied_gen.load(Ordering::Relaxed);
        if latest == applied {
            return false;
        }
        let _ = processor.set_float_param_by_hash(
            HASH_CROSSFADER_POSITION,
            f64::from(f32::from_bits(
                self.crossfader_position.load(Ordering::Relaxed),
            )),
        );
        let _ = processor.set_enum_index_by_hash(
            HASH_CROSSFADER_CURVE,
            self.crossfader_curve.load(Ordering::Relaxed),
        );
        let _ = processor.set_float_param_by_hash(
            HASH_CUE_MASTER_MIX,
            f64::from(f32::from_bits(self.cue_master_mix.load(Ordering::Relaxed))),
        );
        let _ = processor.set_float_param_by_hash(
            HASH_MASTER_BPM,
            f64::from(f32::from_bits(self.master_bpm.load(Ordering::Relaxed))),
        );
        let _ = processor.set_float_param_by_hash(
            HASH_DECK_A_FADER,
            f64::from(f32::from_bits(self.deck_a_fader.load(Ordering::Relaxed))),
        );
        let _ = processor.set_float_param_by_hash(
            HASH_DECK_B_FADER,
            f64::from(f32::from_bits(self.deck_b_fader.load(Ordering::Relaxed))),
        );
        let _ = processor.set_float_param_by_hash(
            HASH_DECK_A_STEM_DRUMS,
            f64::from(f32::from_bits(
                self.deck_a_stem_drums.load(Ordering::Relaxed),
            )),
        );
        let _ = processor.set_float_param_by_hash(
            HASH_DECK_A_STEM_BASS,
            f64::from(f32::from_bits(
                self.deck_a_stem_bass.load(Ordering::Relaxed),
            )),
        );
        let _ = processor.set_float_param_by_hash(
            HASH_DECK_A_STEM_VOCALS,
            f64::from(f32::from_bits(
                self.deck_a_stem_vocals.load(Ordering::Relaxed),
            )),
        );
        let _ = processor.set_float_param_by_hash(
            HASH_DECK_A_STEM_OTHER,
            f64::from(f32::from_bits(
                self.deck_a_stem_other.load(Ordering::Relaxed),
            )),
        );
        let _ = processor
            .set_enum_index_by_hash(HASH_BEAT_FX_KIND, self.beat_fx_kind.load(Ordering::Relaxed));
        let _ = processor.set_float_param_by_hash(
            HASH_BEAT_FX_WET,
            f64::from(f32::from_bits(self.beat_fx_wet.load(Ordering::Relaxed))),
        );
        self.applied_gen.store(latest, Ordering::Release);
        true
    }

    pub fn push_dsp_telemetry_rt(&self, telemetry: &DjEngineTelemetry) {
        self.tel_master_peak_l
            .store(telemetry.master_peak_l.to_bits(), Ordering::Relaxed);
        self.tel_master_peak_r
            .store(telemetry.master_peak_r.to_bits(), Ordering::Relaxed);
        self.tel_cue_peak_l
            .store(telemetry.cue_peak_l.to_bits(), Ordering::Relaxed);
        self.tel_cue_peak_r
            .store(telemetry.cue_peak_r.to_bits(), Ordering::Relaxed);
        self.tel_xfader_gain_a.store(
            telemetry.active_crossfader_gain_a.to_bits(),
            Ordering::Relaxed,
        );
        self.tel_xfader_gain_b.store(
            telemetry.active_crossfader_gain_b.to_bits(),
            Ordering::Relaxed,
        );
        for (idx, deck) in telemetry.decks.iter().enumerate() {
            self.tel_deck_playhead[idx].store(deck.playhead_sample.to_bits(), Ordering::Relaxed);
            self.tel_deck_slip[idx].store(deck.slip_sample.to_bits(), Ordering::Relaxed);
            self.tel_deck_bpm[idx].store(deck.effective_bpm.to_bits(), Ordering::Relaxed);
            self.tel_deck_phase_err[idx].store(deck.phase_error_beats.to_bits(), Ordering::Relaxed);
            self.tel_deck_peak_l[idx].store(deck.channel_peak_l.to_bits(), Ordering::Relaxed);
            self.tel_deck_peak_r[idx].store(deck.channel_peak_r.to_bits(), Ordering::Relaxed);
            self.tel_deck_loop_active[idx].store(u32::from(deck.loop_active), Ordering::Relaxed);
            for (stem_idx, &rms) in deck.stem_rms.iter().enumerate() {
                self.tel_deck_stem_rms[idx][stem_idx].store(rms.to_bits(), Ordering::Relaxed);
            }
        }
        self.telemetry_gen.fetch_add(1, Ordering::Release);
    }

    #[must_use]
    pub fn telemetry_generation(&self) -> u64 {
        self.telemetry_gen.load(Ordering::Acquire)
    }

    #[must_use]
    pub fn pull_ui_telemetry(&self) -> DjEngineTelemetry {
        let _ = self.telemetry_gen.load(Ordering::Acquire);
        let decks = std::array::from_fn(|idx| {
            let stem_rms = std::array::from_fn(|s_idx| {
                f32::from_bits(self.tel_deck_stem_rms[idx][s_idx].load(Ordering::Relaxed))
            });
            DjDeckTelemetry {
                playhead_sample: f64::from_bits(
                    self.tel_deck_playhead[idx].load(Ordering::Relaxed),
                ),
                slip_sample: f64::from_bits(self.tel_deck_slip[idx].load(Ordering::Relaxed)),
                effective_bpm: f32::from_bits(self.tel_deck_bpm[idx].load(Ordering::Relaxed)),
                phase_error_beats: f32::from_bits(
                    self.tel_deck_phase_err[idx].load(Ordering::Relaxed),
                ),
                channel_peak_l: f32::from_bits(self.tel_deck_peak_l[idx].load(Ordering::Relaxed)),
                channel_peak_r: f32::from_bits(self.tel_deck_peak_r[idx].load(Ordering::Relaxed)),
                stem_rms,
                loop_active: self.tel_deck_loop_active[idx].load(Ordering::Relaxed) != 0,
            }
        });
        DjEngineTelemetry {
            decks,
            master_peak_l: f32::from_bits(self.tel_master_peak_l.load(Ordering::Relaxed)),
            master_peak_r: f32::from_bits(self.tel_master_peak_r.load(Ordering::Relaxed)),
            cue_peak_l: f32::from_bits(self.tel_cue_peak_l.load(Ordering::Relaxed)),
            cue_peak_r: f32::from_bits(self.tel_cue_peak_r.load(Ordering::Relaxed)),
            active_crossfader_gain_a: f32::from_bits(
                self.tel_xfader_gain_a.load(Ordering::Relaxed),
            ),
            active_crossfader_gain_b: f32::from_bits(
                self.tel_xfader_gain_b.load(Ordering::Relaxed),
            ),
        }
    }
}

pub fn sync_views_from_core_state(
    core_state: &DjStemStudioState,
    turntable: &mut DjTurntableDeckState,
    mixer: &mut DjStemMixerState,
) {
    let master_slot = core_state.master_deck.unwrap_or(CoreDeckSlot::A);
    turntable.master_deck = core_slot_to_deck_id(master_slot);
    turntable.master_bpm_milli = core_state.master_bpm_milli;
    mixer.master_bpm_milli = core_state.master_bpm_milli;
    mixer.crossfader_position = if core_state.crossfader_position.is_finite() {
        core_state.crossfader_position.clamp(0.0, 1.0)
    } else {
        0.5
    };
    mixer.crossfader_curve = core_curve_to_mixer(core_state.crossfader_curve);
    mixer.cue_master_mix = if core_state.cue_master_mix.is_finite() {
        core_state.cue_master_mix.clamp(0.0, 1.0)
    } else {
        0.5
    };

    for slot in CoreDeckSlot::ALL {
        let idx = slot.index();
        let Some(core_deck) = core_state.decks.get(&slot) else {
            continue;
        };
        let t_deck = &mut turntable.decks[idx];
        t_deck.playing = matches!(
            core_deck.transport,
            DeckTransportState::Playing | DeckTransportState::CuePreview
        );
        t_deck.is_master = slot == master_slot;
        t_deck.sync_enabled = core_deck.sync_enabled;
        t_deck.key_lock_enabled = core_deck.key_lock_enabled;
        t_deck.quantize_enabled = core_deck.quantize_enabled;
        t_deck.slip_mode_enabled = core_deck.slip.enabled;
        t_deck.pitch_percent =
            ((core_deck.effective_playback_rate() - 1.0) * 100.0).clamp(-50.0, 50.0);
        t_deck.bpm_milli = core_deck
            .effective_bpm_milli()
            .unwrap_or(core_state.master_bpm_milli);

        let m_ch = &mut mixer.channels[idx];
        m_ch.bpm_milli = t_deck.bpm_milli;
        m_ch.trim_db = core_deck.mixer.trim_db;
        m_ch.kill_high = core_deck.mixer.isolator_eq.high.full_kill;
        m_ch.kill_mid = core_deck.mixer.isolator_eq.mid.full_kill;
        m_ch.kill_low = core_deck.mixer.isolator_eq.low.full_kill;
        m_ch.color_filter = core_deck.mixer.color_filter.bipolar_amount;
        m_ch.fader = core_deck.mixer.channel_fader.clamp(0.0, 1.0);
        m_ch.crossfader_assign = core_assign_to_mixer(core_deck.crossfader_assign);
        m_ch.pfl_cue = core_deck.mixer.pfl_cue_enabled;

        for (stem_idx, core_stem_kind) in CoreStemKind::ALL.iter().enumerate() {
            if let Some(stem_lane) = core_deck.mixer.stems.get(core_stem_kind) {
                m_ch.stems[stem_idx].gain = stem_lane.gain.clamp(0.0, 1.0);
                m_ch.stems[stem_idx].killed = stem_lane.kill || stem_lane.muted;
                m_ch.stems[stem_idx].fx_send = stem_lane.fx_send_enabled;
            }
        }
    }

    if let Some(deck_a) = core_state.decks.get(&CoreDeckSlot::A) {
        mixer.beat_fx.active = deck_a.mixer.beat_fx.enabled;
        mixer.beat_fx.wet_depth = deck_a.mixer.beat_fx.wet_mix.clamp(0.0, 1.0);
        if let Some(kind) = core_beat_fx_to_mixer(deck_a.mixer.beat_fx.effect) {
            mixer.beat_fx.kind = kind;
        }
    }
}

pub fn feed_telemetry_to_views(
    telemetry: &DjEngineTelemetry,
    turntable: &mut DjTurntableDeckState,
    mixer: &mut DjStemMixerState,
) {
    mixer.master_peak_l = sanitize_unit(telemetry.master_peak_l);
    mixer.master_peak_r = sanitize_unit(telemetry.master_peak_r);
    for idx in 0..MAX_DJ_DSP_DECKS {
        let src = telemetry.decks[idx];
        let t_deck = &mut turntable.decks[idx];
        if src.effective_bpm.is_finite() && src.effective_bpm >= 20.0 {
            t_deck.bpm_milli = (src.effective_bpm * 1000.0)
                .round()
                .clamp(20_000.0, 300_000.0) as u32;
        }
        if src.phase_error_beats.is_finite() {
            t_deck.phase_error_beats = src.phase_error_beats.clamp(-0.5, 0.5);
        }
        if src.playhead_sample.is_finite() && src.playhead_sample >= 0.0 {
            let secs = (src.playhead_sample / 48_000.0) as f32;
            t_deck.elapsed_seconds = secs;
            t_deck.platter_angle_rad = (secs * 3.49).rem_euclid(TAU);
        }
        if src.slip_sample.is_finite() && src.slip_sample >= 0.0 {
            let slip_secs = (src.slip_sample / 48_000.0) as f32;
            t_deck.slip_angle_rad = (slip_secs * 3.49).rem_euclid(TAU);
        }
        t_deck.loop_region.enabled = src.loop_active;

        let m_ch = &mut mixer.channels[idx];
        m_ch.vu_left = sanitize_unit(src.channel_peak_l);
        m_ch.vu_right = sanitize_unit(src.channel_peak_r);
        for s_idx in 0..DSP_STEM_COUNT {
            m_ch.stems[s_idx].level = sanitize_unit(src.stem_rms[s_idx]);
        }
    }
}

pub fn dispatch_turntable_action_bridged(
    project: &mut Project,
    core_state: &mut DjStemStudioState,
    turntable: &mut DjTurntableDeckState,
    mixer: &mut DjStemMixerState,
    bridge: &DjStemStudioLockFreeBridge,
    action: &DjTurntableUiAction,
) -> Result<u64, DjDeckModelError> {
    apply_turntable_action(turntable, action);
    core_state.master_deck = Some(deck_id_to_core_slot(turntable.master_deck));
    core_state.master_bpm_milli = turntable.master_bpm_milli;
    for slot in CoreDeckSlot::ALL {
        let idx = slot.index();
        let t_deck = &turntable.decks[idx];
        if let Some(core_deck) = core_state.decks.get_mut(&slot) {
            core_deck.transport = if t_deck.playing {
                DeckTransportState::Playing
            } else {
                DeckTransportState::Paused
            };
            core_deck.sync_enabled = t_deck.sync_enabled;
            core_deck.key_lock_enabled = t_deck.key_lock_enabled;
            core_deck.quantize_enabled = t_deck.quantize_enabled;
            core_deck.slip.enabled = t_deck.slip_mode_enabled;
            let range = f32::from(t_deck.pitch_range_percent).max(8.0);
            core_deck.pitch_fader_normalized = (t_deck.pitch_percent / range).clamp(-1.0, 1.0);
        }
    }
    sync_views_from_core_state(core_state, turntable, mixer);
    let _ = bridge.publish_state(core_state);
    save_project_dj_stem_state(project, core_state)
}

pub fn dispatch_mixer_action_bridged(
    project: &mut Project,
    core_state: &mut DjStemStudioState,
    turntable: &mut DjTurntableDeckState,
    mixer: &mut DjStemMixerState,
    bridge: &DjStemStudioLockFreeBridge,
    action: &DjStemMixerUiAction,
) -> Result<u64, DjDeckModelError> {
    apply_dj_stem_mixer_action(mixer, action);
    core_state.crossfader_position = mixer.crossfader_position.clamp(0.0, 1.0);
    core_state.crossfader_curve = mixer_curve_to_core(mixer.crossfader_curve);
    core_state.cue_master_mix = mixer.cue_master_mix.clamp(0.0, 1.0);

    for slot in CoreDeckSlot::ALL {
        let idx = slot.index();
        let m_ch = &mixer.channels[idx];
        if let Some(core_deck) = core_state.decks.get_mut(&slot) {
            core_deck.mixer.channel_fader = m_ch.fader.clamp(0.0, 1.0);
            core_deck.mixer.pfl_cue_enabled = m_ch.pfl_cue;
            core_deck.crossfader_assign = mixer_assign_to_core(m_ch.crossfader_assign);
            core_deck.mixer.isolator_eq.high.full_kill = m_ch.kill_high;
            core_deck.mixer.isolator_eq.mid.full_kill = m_ch.kill_mid;
            core_deck.mixer.isolator_eq.low.full_kill = m_ch.kill_low;
            for (stem_idx, core_stem_kind) in CoreStemKind::ALL.iter().enumerate() {
                if let Some(stem_lane) = core_deck.mixer.stems.get_mut(core_stem_kind) {
                    stem_lane.gain = m_ch.stems[stem_idx].gain.clamp(0.0, 1.0);
                    stem_lane.kill = m_ch.stems[stem_idx].killed;
                    stem_lane.fx_send_enabled = m_ch.stems[stem_idx].fx_send;
                }
            }
        }
    }

    if let Some(deck_a) = core_state.decks.get_mut(&CoreDeckSlot::A) {
        deck_a.mixer.beat_fx.enabled = mixer.beat_fx.active;
        deck_a.mixer.beat_fx.wet_mix = mixer.beat_fx.wet_depth.clamp(0.0, 1.0);
        deck_a.mixer.beat_fx.effect = mixer_beat_fx_to_core(mixer.beat_fx.kind);
    }

    sync_views_from_core_state(core_state, turntable, mixer);
    let _ = bridge.publish_state(core_state);
    save_project_dj_stem_state(project, core_state)
}

pub fn dispatch_performance_action_bridged(
    project: &mut Project,
    core_state: &mut DjStemStudioState,
    turntable: &mut DjTurntableDeckState,
    mixer: &mut DjStemMixerState,
    bridge: &DjStemStudioLockFreeBridge,
    action: DjPerformanceAction,
) -> Result<u64, DjDeckModelError> {
    match action {
        DjPerformanceAction::ToggleDeckPlay(slot) => dispatch_turntable_action_bridged(
            project,
            core_state,
            turntable,
            mixer,
            bridge,
            &DjTurntableUiAction::TogglePlay(core_slot_to_deck_id(slot)),
        ),
        DjPerformanceAction::ToggleDeckSync(slot) => dispatch_turntable_action_bridged(
            project,
            core_state,
            turntable,
            mixer,
            bridge,
            &DjTurntableUiAction::ToggleSync(core_slot_to_deck_id(slot)),
        ),
        DjPerformanceAction::ToggleDeckKeyLock(slot) => dispatch_turntable_action_bridged(
            project,
            core_state,
            turntable,
            mixer,
            bridge,
            &DjTurntableUiAction::ToggleKeyLock(core_slot_to_deck_id(slot)),
        ),
        DjPerformanceAction::ToggleDeckQuantize(slot) => dispatch_turntable_action_bridged(
            project,
            core_state,
            turntable,
            mixer,
            bridge,
            &DjTurntableUiAction::ToggleQuantize(core_slot_to_deck_id(slot)),
        ),
        DjPerformanceAction::ToggleDeckSlipMode(slot) => dispatch_turntable_action_bridged(
            project,
            core_state,
            turntable,
            mixer,
            bridge,
            &DjTurntableUiAction::ToggleSlipMode(core_slot_to_deck_id(slot)),
        ),
        DjPerformanceAction::TriggerHotCue { deck, cue_index } => {
            dispatch_turntable_action_bridged(
                project,
                core_state,
                turntable,
                mixer,
                bridge,
                &DjTurntableUiAction::TriggerHotCue {
                    deck: core_slot_to_deck_id(deck),
                    cue_index,
                },
            )
        }
        DjPerformanceAction::SetDeckPitchPercent {
            deck,
            delta_percent,
        } => dispatch_turntable_action_bridged(
            project,
            core_state,
            turntable,
            mixer,
            bridge,
            &DjTurntableUiAction::AdjustPitchPercent {
                deck: core_slot_to_deck_id(deck),
                delta_percent,
            },
        ),
        DjPerformanceAction::SetDeckChannelFader { deck, value } => dispatch_mixer_action_bridged(
            project,
            core_state,
            turntable,
            mixer,
            bridge,
            &DjStemMixerUiAction::SetChannelFader {
                deck: core_slot_to_mixer_slot(deck),
                value,
            },
        ),
        DjPerformanceAction::ToggleDeckPflCue(deck) => dispatch_mixer_action_bridged(
            project,
            core_state,
            turntable,
            mixer,
            bridge,
            &DjStemMixerUiAction::TogglePflCue(core_slot_to_mixer_slot(deck)),
        ),
        DjPerformanceAction::SetDeckStemGain { deck, stem, gain } => {
            mixer.focused_deck = core_slot_to_mixer_slot(deck);
            dispatch_mixer_action_bridged(
                project,
                core_state,
                turntable,
                mixer,
                bridge,
                &DjStemMixerUiAction::SetStemGain {
                    stem_index: core_stem_to_mixer_stem(stem).index(),
                    value: gain,
                },
            )
        }
        DjPerformanceAction::ToggleDeckStemKill { deck, stem } => {
            mixer.focused_deck = core_slot_to_mixer_slot(deck);
            dispatch_mixer_action_bridged(
                project,
                core_state,
                turntable,
                mixer,
                bridge,
                &DjStemMixerUiAction::ToggleStemKill(core_stem_to_mixer_stem(stem).index()),
            )
        }
        DjPerformanceAction::SetCrossfaderPosition(pos) => dispatch_mixer_action_bridged(
            project,
            core_state,
            turntable,
            mixer,
            bridge,
            &DjStemMixerUiAction::SetCrossfaderPosition(pos),
        ),
        DjPerformanceAction::SetCrossfaderCurve(curve) => dispatch_mixer_action_bridged(
            project,
            core_state,
            turntable,
            mixer,
            bridge,
            &DjStemMixerUiAction::SetCrossfaderCurve(core_curve_to_mixer(curve)),
        ),
        DjPerformanceAction::SetCueMasterMix(mix) => dispatch_mixer_action_bridged(
            project,
            core_state,
            turntable,
            mixer,
            bridge,
            &DjStemMixerUiAction::SetCueMasterMix(mix),
        ),
        DjPerformanceAction::SetBeatFxWet(wet) => dispatch_mixer_action_bridged(
            project,
            core_state,
            turntable,
            mixer,
            bridge,
            &DjStemMixerUiAction::SetBeatFxWet(wet),
        ),
        DjPerformanceAction::ToggleBeatFxActive => dispatch_mixer_action_bridged(
            project,
            core_state,
            turntable,
            mixer,
            bridge,
            &DjStemMixerUiAction::ToggleBeatFxActive,
        ),
        DjPerformanceAction::TriggerAutoTransition => dispatch_mixer_action_bridged(
            project,
            core_state,
            turntable,
            mixer,
            bridge,
            &DjStemMixerUiAction::TriggerAutoTransition,
        ),
        DjPerformanceAction::SetViewMode(mode) => dispatch_turntable_action_bridged(
            project,
            core_state,
            turntable,
            mixer,
            bridge,
            &DjTurntableUiAction::SetViewMode(mode),
        ),
    }
}

pub fn toggle_eq_kill_bridged(
    project: &mut Project,
    core_state: &mut DjStemStudioState,
    turntable: &mut DjTurntableDeckState,
    mixer: &mut DjStemMixerState,
    bridge: &DjStemStudioLockFreeBridge,
    deck: CoreDeckSlot,
    band: EqBand,
) -> Result<u64, DjDeckModelError> {
    dispatch_mixer_action_bridged(
        project,
        core_state,
        turntable,
        mixer,
        bridge,
        &DjStemMixerUiAction::ToggleEqKill {
            deck: core_slot_to_mixer_slot(deck),
            band,
        },
    )
}

fn sanitize_unit(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

const fn core_curve_to_u32(curve: CoreCrossfaderCurve) -> u32 {
    match curve {
        CoreCrossfaderCurve::Linear => 0,
        CoreCrossfaderCurve::ConstantPower => 1,
        CoreCrossfaderCurve::FastCutScratch => 2,
        CoreCrossfaderCurve::CenterDip => 3,
    }
}

const fn core_beat_fx_to_u32(kind: CoreBeatFxType) -> u32 {
    match kind {
        CoreBeatFxType::Bypass => 0,
        CoreBeatFxType::BeatEcho => 1,
        CoreBeatFxType::BeatRoll => 2,
        CoreBeatFxType::StutterGate => 3,
        CoreBeatFxType::SyncFlanger => 4,
        CoreBeatFxType::WashReverb => 5,
    }
}

const fn core_slot_to_deck_id(slot: CoreDeckSlot) -> DeckId {
    match slot {
        CoreDeckSlot::A => DeckId::A,
        CoreDeckSlot::B => DeckId::B,
        CoreDeckSlot::C => DeckId::C,
        CoreDeckSlot::D => DeckId::D,
    }
}

const fn deck_id_to_core_slot(id: DeckId) -> CoreDeckSlot {
    match id {
        DeckId::A => CoreDeckSlot::A,
        DeckId::B => CoreDeckSlot::B,
        DeckId::C => CoreDeckSlot::C,
        DeckId::D => CoreDeckSlot::D,
    }
}

const fn core_slot_to_mixer_slot(slot: CoreDeckSlot) -> MixerDeckSlot {
    match slot {
        CoreDeckSlot::A => MixerDeckSlot::A,
        CoreDeckSlot::B => MixerDeckSlot::B,
        CoreDeckSlot::C => MixerDeckSlot::C,
        CoreDeckSlot::D => MixerDeckSlot::D,
    }
}

const fn core_stem_to_mixer_stem(stem: CoreStemKind) -> MixerStemKind {
    match stem {
        CoreStemKind::Drums => MixerStemKind::Drums,
        CoreStemKind::Bass => MixerStemKind::Bass,
        CoreStemKind::Vocals => MixerStemKind::Vocals,
        CoreStemKind::Other => MixerStemKind::Other,
    }
}

const fn core_curve_to_mixer(curve: CoreCrossfaderCurve) -> MixerCrossfaderCurve {
    match curve {
        CoreCrossfaderCurve::Linear => MixerCrossfaderCurve::Linear,
        CoreCrossfaderCurve::ConstantPower => MixerCrossfaderCurve::ConstantPower,
        CoreCrossfaderCurve::FastCutScratch => MixerCrossfaderCurve::FastCutScratch,
        CoreCrossfaderCurve::CenterDip => MixerCrossfaderCurve::CenterDip,
    }
}

const fn mixer_curve_to_core(curve: MixerCrossfaderCurve) -> CoreCrossfaderCurve {
    match curve {
        MixerCrossfaderCurve::Linear => CoreCrossfaderCurve::Linear,
        MixerCrossfaderCurve::ConstantPower => CoreCrossfaderCurve::ConstantPower,
        MixerCrossfaderCurve::FastCutScratch => CoreCrossfaderCurve::FastCutScratch,
        MixerCrossfaderCurve::CenterDip => CoreCrossfaderCurve::CenterDip,
    }
}

const fn core_assign_to_mixer(assign: CoreCrossfaderAssign) -> MixerCrossfaderAssign {
    match assign {
        CoreCrossfaderAssign::SideA => MixerCrossfaderAssign::SideA,
        CoreCrossfaderAssign::Thru => MixerCrossfaderAssign::Thru,
        CoreCrossfaderAssign::SideB => MixerCrossfaderAssign::SideB,
    }
}

const fn mixer_assign_to_core(assign: MixerCrossfaderAssign) -> CoreCrossfaderAssign {
    match assign {
        MixerCrossfaderAssign::SideA => CoreCrossfaderAssign::SideA,
        MixerCrossfaderAssign::Thru => CoreCrossfaderAssign::Thru,
        MixerCrossfaderAssign::SideB => CoreCrossfaderAssign::SideB,
    }
}

const fn core_beat_fx_to_mixer(kind: CoreBeatFxType) -> Option<MixerBeatFxKind> {
    match kind {
        CoreBeatFxType::Bypass => None,
        CoreBeatFxType::BeatEcho => Some(MixerBeatFxKind::BeatEcho),
        CoreBeatFxType::BeatRoll => Some(MixerBeatFxKind::BeatRoll),
        CoreBeatFxType::StutterGate => Some(MixerBeatFxKind::StutterGate),
        CoreBeatFxType::SyncFlanger => Some(MixerBeatFxKind::SyncFlanger),
        CoreBeatFxType::WashReverb => Some(MixerBeatFxKind::WashReverb),
    }
}

const fn mixer_beat_fx_to_core(kind: MixerBeatFxKind) -> CoreBeatFxType {
    match kind {
        MixerBeatFxKind::BeatEcho => CoreBeatFxType::BeatEcho,
        MixerBeatFxKind::BeatRoll => CoreBeatFxType::BeatRoll,
        MixerBeatFxKind::StutterGate => CoreBeatFxType::StutterGate,
        MixerBeatFxKind::SyncFlanger => CoreBeatFxType::SyncFlanger,
        MixerBeatFxKind::WashReverb => CoreBeatFxType::WashReverb,
    }
}
