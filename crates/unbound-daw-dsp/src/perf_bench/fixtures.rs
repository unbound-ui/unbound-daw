use std::collections::BTreeMap;
use std::f64::consts::TAU;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use unbound_daw_core::audio_clip::{AudioAssetRef, AudioClip, AudioFadeCurve};
use unbound_daw_core::id::{
    AudioAssetId, AudioClipId, BusId, ClipId, NoteId, PatchEdgeId, PatchNodeId, SendId, TrackId,
};
use unbound_daw_core::model::{
    BusKind, BusSend, BusTarget, GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, MixerBus,
    Pan, Project, SendTap, Track,
};
use unbound_daw_core::patch::{
    FiniteF64, NodeKindId, NonEmptyString, ParamKey, ParamValue, PatchEdge, PatchGraph, PatchNode,
    PortName, PortRef,
};
use unbound_daw_core::tempo_map::{AudioStretchMode, StretchRatioMilli};
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, PPQ, SampleRate, Tick, TickDuration, TimeSignature, Timebase,
};

use crate::audio_clip::{AudioAssetStore, DecodedAudioAsset};
use crate::mastering_chain::MasteringPresetKind;
use crate::nodes::NoteSource;
use crate::sampler_matrix::{
    ChokeGroupId, KeyVelocityZone, RoundRobinGroup, RoundRobinMode, SamplerAdsrConfig,
    SamplerFilterConfig, SamplerFilterMode, SamplerMatrixPatch, SamplerNoteEvent,
    SamplerNoteEventKind, SamplerPitchTune, SamplerSlot, SamplerSlotSource, WhiteboxDrumKind,
};
use crate::stretch::{
    ElasticStretchConfig, TransientDetectorConfig, TransientMarker, WarpMap, detect_transients,
};
use crate::{
    DeterministicRng, DspError, DspNodeRegistry, NODE_KIND_DRUM_KIT, NODE_KIND_FX_COMPRESSOR,
    NODE_KIND_FX_PARAMETRIC_EQ, NODE_KIND_FX_REVERB, NODE_KIND_FX_STEREO_DELAY,
    NODE_KIND_FX_SVF_FILTER, NODE_KIND_OUTPUT, NODE_KIND_SYNTH_BASS, NODE_KIND_SYNTH_LEAD,
    NODE_KIND_SYNTH_PAD, NODE_KIND_SYNTH_PLUCK, PORT_AUDIO_IN, PORT_AUDIO_OUT, RenderSeed,
};

use super::PerfBenchError;

pub const DEFAULT_BENCH_SEED: RenderSeed = RenderSeed::new(0x5045_5246_0000_0215);
pub const SUPPORTED_SAMPLE_RATES_HZ: [u32; 2] = [44_100, 48_000];
pub const COMMERCIAL_SAMPLE_RATES_HZ: [u32; 3] = [44_100, 48_000, 96_000];
pub const SUPPORTED_BLOCK_SIZES: [usize; 4] = [64, 128, 256, 512];
const BENCH_BARS: u64 = 4;
const BENCH_TOTAL_TICKS: u64 = PPQ * 4 * BENCH_BARS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StressProfile {
    Smoke16Mixed,
    Tracks32Mixed,
    Tracks64Mixed,
    Tracks128Heavy,
}

impl StressProfile {
    pub const fn track_count(self) -> usize {
        match self {
            Self::Smoke16Mixed => 16,
            Self::Tracks32Mixed => 32,
            Self::Tracks64Mixed => 64,
            Self::Tracks128Heavy => 128,
        }
    }

    pub const fn sampler_matrix_count(self) -> usize {
        match self {
            Self::Smoke16Mixed => 1,
            Self::Tracks32Mixed => 2,
            Self::Tracks64Mixed => 2,
            Self::Tracks128Heavy => 4,
        }
    }

    pub const fn elastic_stretch_count(self) -> usize {
        match self {
            Self::Smoke16Mixed => 1,
            Self::Tracks32Mixed => 2,
            Self::Tracks64Mixed => 2,
            Self::Tracks128Heavy => 4,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Smoke16Mixed => "smoke_16_mixed",
            Self::Tracks32Mixed => "tracks_32_mixed",
            Self::Tracks64Mixed => "tracks_64_mixed",
            Self::Tracks128Heavy => "tracks_128_heavy",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PerfBenchConfig {
    pub profile: StressProfile,
    pub sample_rate_hz: u32,
    pub block_frames: usize,
    pub block_count: usize,
    pub seed: RenderSeed,
    pub mastering_preset: MasteringPresetKind,
}

impl PerfBenchConfig {
    pub fn new(
        profile: StressProfile,
        sample_rate_hz: u32,
        block_frames: usize,
        block_count: usize,
        seed: RenderSeed,
        mastering_preset: MasteringPresetKind,
    ) -> Result<Self, PerfBenchError> {
        let cfg = Self {
            profile,
            sample_rate_hz,
            block_frames,
            block_count,
            seed,
            mastering_preset,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), PerfBenchError> {
        if !COMMERCIAL_SAMPLE_RATES_HZ.contains(&self.sample_rate_hz) {
            return Err(PerfBenchError::UnsupportedSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !SUPPORTED_BLOCK_SIZES.contains(&self.block_frames) {
            return Err(PerfBenchError::UnsupportedBlockSize {
                block_frames: self.block_frames,
            });
        }
        if self.block_count == 0 {
            return Err(PerfBenchError::InvalidBlockCount {
                block_count: self.block_count,
            });
        }
        Ok(())
    }

    pub fn sample_rate(&self) -> Result<SampleRate, PerfBenchError> {
        SampleRate::new(self.sample_rate_hz).map_err(|e| PerfBenchError::Dsp(DspError::from(e)))
    }

    pub const fn total_frames(&self) -> usize {
        self.block_frames * self.block_count
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubsystemTrackCounts {
    pub synth_tracks: usize,
    pub audio_stretch_tracks: usize,
    pub group_buses: usize,
    pub return_buses: usize,
    pub sampler_matrices: usize,
    pub elastic_stretch_engines: usize,
}

#[derive(Debug, Clone)]
pub struct ElasticStretchFixture {
    pub config: ElasticStretchConfig,
    pub warp_map: WarpMap,
    pub transients: Vec<TransientMarker>,
    pub source_left: Arc<[f32]>,
    pub source_right: Arc<[f32]>,
    pub gain_linear: f32,
}

#[derive(Debug, Clone)]
pub struct StressFixture {
    pub config: PerfBenchConfig,
    pub project: Arc<Project>,
    pub assets: AudioAssetStore,
    pub sampler_patches: Vec<SamplerMatrixPatch>,
    pub sampler_events: Vec<SamplerNoteEvent>,
    pub stretch_fixtures: Vec<ElasticStretchFixture>,
    pub subsystem_counts: SubsystemTrackCounts,
}

struct BenchBuses {
    drum_group: BusId,
    bass_group: BusId,
    synth_group: BusId,
    audio_group: BusId,
    reverb_return: BusId,
    delay_return: BusId,
}

pub fn build_stress_fixture(config: PerfBenchConfig) -> Result<StressFixture, PerfBenchError> {
    config.validate()?;
    let mut rng = DeterministicRng::from_seed(config.seed);

    let timebase = Timebase::new(
        BpmMilli::new(124_000).map_err(DspError::from)?,
        TimeSignature::new(4, BeatUnit::Quarter).map_err(DspError::from)?,
    );
    let mut project = Project::new(
        NonEmptyString::new(format!("PerfBench {}", config.profile.as_str()))
            .map_err(DspError::from)?,
        timebase,
    );

    let buses = create_bench_buses(&mut project)?;
    let (assets, shared_asset_id) = build_bench_assets(&mut project, config.sample_rate_hz)?;

    let total_tracks = config.profile.track_count();
    let per_track_base_db = -10.0 * (total_tracks as f64).log10() - 6.0;
    let mut synth_tracks = 0usize;
    let mut audio_stretch_tracks = 0usize;

    for idx in 0..total_tracks {
        let pan_val = (((idx % 9) as f64) / 4.0 - 1.0) * 0.65;
        let gain_jitter = rng.next_f64_bipolar() * 1.5;
        let track_gain_db = (per_track_base_db + gain_jitter).clamp(-48.0, -6.0);

        match idx % 6 {
            0 => {
                add_drum_track(
                    &mut project,
                    idx,
                    buses.drum_group,
                    buses.reverb_return,
                    track_gain_db,
                    pan_val,
                )?;
                synth_tracks += 1;
            }
            1 => {
                add_bass_track(
                    &mut project,
                    idx,
                    buses.bass_group,
                    track_gain_db,
                    pan_val * 0.25,
                )?;
                synth_tracks += 1;
            }
            2 => {
                add_lead_track(
                    &mut project,
                    idx,
                    buses.synth_group,
                    buses.delay_return,
                    track_gain_db,
                    pan_val,
                )?;
                synth_tracks += 1;
            }
            3 => {
                add_pad_track(
                    &mut project,
                    idx,
                    buses.synth_group,
                    buses.reverb_return,
                    track_gain_db,
                    pan_val,
                )?;
                synth_tracks += 1;
            }
            4 => {
                add_pluck_track(
                    &mut project,
                    idx,
                    buses.synth_group,
                    buses.delay_return,
                    track_gain_db,
                    pan_val,
                )?;
                synth_tracks += 1;
            }
            _ => {
                add_audio_stretch_track(
                    &mut project,
                    idx,
                    shared_asset_id,
                    buses.audio_group,
                    track_gain_db,
                    pan_val,
                )?;
                audio_stretch_tracks += 1;
            }
        }
    }

    project.master_fx = Some(build_master_fx(&mut project)?);

    let registry = DspNodeRegistry::new();
    project.validate(&registry).map_err(DspError::from)?;

    let sampler_count = config.profile.sampler_matrix_count();
    let mut sampler_patches = Vec::with_capacity(sampler_count);
    for idx in 0..sampler_count {
        sampler_patches.push(build_sampler_patch(
            idx,
            shared_asset_id,
            config.sample_rate_hz,
        ));
    }
    let sampler_events = build_sampler_events(config.sample_rate_hz, config.total_frames());

    let stretch_count = config.profile.elastic_stretch_count();
    let stretch_fixtures = build_stretch_fixtures(
        config.sample_rate_hz,
        config.total_frames(),
        stretch_count,
        &mut rng,
    )?;

    let subsystem_counts = SubsystemTrackCounts {
        synth_tracks,
        audio_stretch_tracks,
        group_buses: 4,
        return_buses: 2,
        sampler_matrices: sampler_count,
        elastic_stretch_engines: stretch_count,
    };

    Ok(StressFixture {
        config,
        project: Arc::new(project),
        assets,
        sampler_patches,
        sampler_events,
        stretch_fixtures,
        subsystem_counts,
    })
}

fn create_bench_buses(project: &mut Project) -> Result<BenchBuses, DspError> {
    let drum_group = add_group_bus(project, "Perf Drum Bus", -2.0)?;
    let bass_group = add_group_bus(project, "Perf Bass Bus", -2.5)?;
    let synth_group = add_group_bus(project, "Perf Synth Bus", -3.0)?;
    let audio_group = add_group_bus(project, "Perf Audio Bus", -3.0)?;
    let reverb_return = add_reverb_return_bus(project)?;
    let delay_return = add_delay_return_bus(project)?;
    Ok(BenchBuses {
        drum_group,
        bass_group,
        synth_group,
        audio_group,
        reverb_return,
        delay_return,
    })
}

fn build_bench_assets(
    project: &mut Project,
    sample_rate_hz: u32,
) -> Result<(AudioAssetStore, AudioAssetId), DspError> {
    let asset_id = project
        .id_allocator
        .allocate_audio_asset()
        .map_err(|e| DspError::Wav(e.to_string()))?;
    let frames = (sample_rate_hz as usize / 4).max(4_096);
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    for i in 0..frames {
        let t = (i as f64) / f64::from(sample_rate_hz);
        let beat = (t * 2.0).fract();
        let env = (-beat * 8.0).exp();
        let l = 0.24 * (TAU * 220.0 * t).sin() * env + 0.12 * (TAU * 440.0 * t).sin();
        let r = 0.24 * (TAU * 221.0 * t + 0.3).sin() * env + 0.12 * (TAU * 330.0 * t).sin();
        left.push(l as f32);
        right.push(r as f32);
    }
    let decoded = Arc::new(DecodedAudioAsset::from_stereo_samples(
        asset_id,
        sample_rate_hz,
        2,
        left,
        right,
        0xBEEF_0215,
    ));
    project.audio_assets.insert(
        asset_id,
        AudioAssetRef {
            id: asset_id,
            name: NonEmptyString::new("PerfBench Loop Asset")?,
            relative_path: "perf_bench_loop.wav".to_string(),
            sample_rate_hz,
            channels: 2,
            frame_count: decoded.frame_count(),
            content_fnv1a_64: decoded.content_fnv1a_64,
            extra_fields: BTreeMap::new(),
        },
    );
    let mut store = AudioAssetStore::new();
    store.insert(decoded);
    Ok((store, asset_id))
}

fn build_sampler_patch(
    idx: usize,
    asset_id: AudioAssetId,
    sample_rate_hz: u32,
) -> SamplerMatrixPatch {
    let adsr = SamplerAdsrConfig {
        attack_ms: 1.5,
        decay_ms: 45.0,
        sustain_level: 0.7,
        release_ms: 85.0,
    };
    let filter = SamplerFilterConfig {
        enabled: true,
        mode: SamplerFilterMode::Lowpass,
        cutoff_hz: 6_500.0 + ((idx % 4) as f64) * 900.0,
        resonance_q: 1.1,
        env_depth_hz: 1_200.0,
        env_adsr: adsr,
    };
    let tune = SamplerPitchTune {
        semitones: 0,
        cents: 0.0,
    };
    let kick_frames = ((0.180 * f64::from(sample_rate_hz)).floor() as u64).max(128);
    let snare_frames = ((0.140 * f64::from(sample_rate_hz)).floor() as u64).max(128);
    let hat_frames = ((0.090 * f64::from(sample_rate_hz)).floor() as u64).max(128);
    let kick_slot = SamplerSlot {
        slot_id: 1,
        source: SamplerSlotSource::WhiteboxPercussion {
            kind: WhiteboxDrumKind::Kick,
            duration_ms: 180.0,
        },
        sample_start_frame: 0,
        sample_end_frame: kick_frames,
        loop_range: None,
        pitch_tune: tune,
        gain_db: -6.0,
        pan: 0.0,
        amp_adsr: adsr,
        filter,
        output_sends: Vec::new(),
    };
    let snare_slot = SamplerSlot {
        slot_id: 2,
        source: SamplerSlotSource::WhiteboxPercussion {
            kind: WhiteboxDrumKind::Snare,
            duration_ms: 140.0,
        },
        sample_start_frame: 0,
        sample_end_frame: snare_frames,
        loop_range: None,
        pitch_tune: tune,
        gain_db: -8.0,
        pan: 0.1,
        amp_adsr: adsr,
        filter,
        output_sends: Vec::new(),
    };
    let hat_slot = SamplerSlot {
        slot_id: 3,
        source: SamplerSlotSource::WhiteboxPercussion {
            kind: WhiteboxDrumKind::ClosedHat,
            duration_ms: 90.0,
        },
        sample_start_frame: 0,
        sample_end_frame: hat_frames,
        loop_range: None,
        pitch_tune: tune,
        gain_db: -10.0,
        pan: -0.15,
        amp_adsr: adsr,
        filter,
        output_sends: Vec::new(),
    };
    let melodic_slot = SamplerSlot {
        slot_id: 4,
        source: SamplerSlotSource::AudioAsset { asset_id },
        sample_start_frame: 0,
        sample_end_frame: 4_096,
        loop_range: None,
        pitch_tune: tune,
        gain_db: -12.0,
        pan: 0.0,
        amp_adsr: adsr,
        filter,
        output_sends: Vec::new(),
    };

    SamplerMatrixPatch {
        name: format!("PerfSamplerMatrix_{idx}"),
        master_gain_db: -12.0,
        choke_fade_ms: 4.0,
        dc_block_enabled: true,
        safety_limiter_enabled: true,
        send_bus_count: 0,
        round_robin_groups: vec![RoundRobinGroup {
            group_id: 1,
            mode: RoundRobinMode::Sequential,
        }],
        zones: vec![
            KeyVelocityZone {
                zone_id: 1,
                key_min: 36,
                key_max: 36,
                root_key: 36,
                pitch_track: false,
                vel_min: 1,
                vel_max: 127,
                round_robin_group_id: None,
                choke_group: None,
                slots: vec![kick_slot],
            },
            KeyVelocityZone {
                zone_id: 2,
                key_min: 38,
                key_max: 38,
                root_key: 38,
                pitch_track: false,
                vel_min: 1,
                vel_max: 127,
                round_robin_group_id: Some(1),
                choke_group: None,
                slots: vec![snare_slot],
            },
            KeyVelocityZone {
                zone_id: 3,
                key_min: 42,
                key_max: 46,
                root_key: 42,
                pitch_track: false,
                vel_min: 1,
                vel_max: 127,
                round_robin_group_id: None,
                choke_group: ChokeGroupId::new(1).ok(),
                slots: vec![hat_slot],
            },
            KeyVelocityZone {
                zone_id: 4,
                key_min: 48,
                key_max: 84,
                root_key: 60,
                pitch_track: true,
                vel_min: 1,
                vel_max: 127,
                round_robin_group_id: None,
                choke_group: None,
                slots: vec![melodic_slot],
            },
        ],
    }
}

fn build_sampler_events(sample_rate_hz: u32, total_frames: usize) -> Vec<SamplerNoteEvent> {
    let step_frames = ((sample_rate_hz as u64) / 8).max(256);
    let max_frame = total_frames as u64;
    let mut events = Vec::new();
    let mut step = 0u64;
    let mut frame = 0u64;
    while frame < max_frame {
        let pitch = match step % 4 {
            0 => 36,
            1 => 42,
            2 => 38,
            _ => 60,
        };
        events.push(SamplerNoteEvent {
            sample_frame: frame,
            kind: SamplerNoteEventKind::NoteOn {
                pitch,
                velocity: 100,
                source: NoteSource::Sequence,
            },
        });
        let off_frame = frame.saturating_add(step_frames / 2);
        if off_frame < max_frame {
            events.push(SamplerNoteEvent {
                sample_frame: off_frame,
                kind: SamplerNoteEventKind::NoteOff {
                    pitch,
                    source: NoteSource::Sequence,
                },
            });
        }
        step += 1;
        frame = frame.saturating_add(step_frames);
    }
    events.sort_by_key(|e| e.sample_frame);
    events
}

fn build_stretch_fixtures(
    sample_rate_hz: u32,
    total_frames: usize,
    count: usize,
    rng: &mut DeterministicRng,
) -> Result<Vec<ElasticStretchFixture>, PerfBenchError> {
    let src_frames = total_frames.max(2_048);
    let mut out = Vec::with_capacity(count);
    let gain_linear = (0.16 / (count.max(1) as f64).sqrt()) as f32;
    for idx in 0..count {
        let base_freq = 165.0 + (idx as f64) * 55.0 + rng.next_f64_unit() * 12.0;
        let mut src_l = Vec::with_capacity(src_frames);
        let mut src_r = Vec::with_capacity(src_frames);
        for i in 0..src_frames {
            let t = (i as f64) / f64::from(sample_rate_hz);
            let pulse = (t * 4.0).fract();
            let env = (-pulse * 6.0).exp();
            let l = (0.35 * (TAU * base_freq * t).sin() + 0.18 * (TAU * base_freq * 1.5 * t).sin())
                * (0.3 + 0.7 * env);
            let r = (0.35 * (TAU * (base_freq + 1.5) * t + 0.25).sin()
                + 0.18 * (TAU * base_freq * 1.5 * t + 0.5).sin())
                * (0.3 + 0.7 * env);
            src_l.push(l as f32);
            src_r.push(r as f32);
        }
        let ratio = 1.05 + (idx as f64) * 0.05;
        let config = ElasticStretchConfig::new(sample_rate_hz)?;
        let warp_map = WarpMap::from_uniform_ratio(src_frames, ratio)?;
        let td_cfg = TransientDetectorConfig::new(sample_rate_hz)?;
        let transients = detect_transients(&src_l, &src_r, &td_cfg)?;
        out.push(ElasticStretchFixture {
            config,
            warp_map,
            transients,
            source_left: Arc::from(src_l),
            source_right: Arc::from(src_r),
            gain_linear,
        });
    }
    Ok(out)
}

fn add_group_bus(project: &mut Project, name: &str, gain_db: f64) -> Result<BusId, DspError> {
    let bus_id = allocate_bus(project)?;
    let eq_id = allocate_node(project)?;
    let comp_id = allocate_node(project)?;
    let out_id = allocate_node(project)?;
    let edge_a = allocate_edge(project)?;
    let edge_b = allocate_edge(project)?;

    let mut eq_params = BTreeMap::new();
    eq_params.insert(
        ParamKey::new("low_freq_hz")?,
        ParamValue::Float(FiniteF64::new(110.0)?),
    );
    eq_params.insert(
        ParamKey::new("low_gain_db")?,
        ParamValue::Float(FiniteF64::new(-1.5)?),
    );
    eq_params.insert(
        ParamKey::new("high_freq_hz")?,
        ParamValue::Float(FiniteF64::new(8_500.0)?),
    );
    eq_params.insert(
        ParamKey::new("high_gain_db")?,
        ParamValue::Float(FiniteF64::new(1.0)?),
    );

    let mut comp_params = BTreeMap::new();
    comp_params.insert(
        ParamKey::new("threshold_db")?,
        ParamValue::Float(FiniteF64::new(-14.0)?),
    );
    comp_params.insert(
        ParamKey::new("ratio")?,
        ParamValue::Float(FiniteF64::new(2.2)?),
    );
    comp_params.insert(
        ParamKey::new("attack_ms")?,
        ParamValue::Float(FiniteF64::new(12.0)?),
    );
    comp_params.insert(
        ParamKey::new("release_ms")?,
        ParamValue::Float(FiniteF64::new(120.0)?),
    );

    let mut graph = PatchGraph::new(make_node(out_id, NODE_KIND_OUTPUT, BTreeMap::new())?);
    graph.nodes.insert(
        eq_id,
        make_node(eq_id, NODE_KIND_FX_PARAMETRIC_EQ, eq_params)?,
    );
    graph.nodes.insert(
        comp_id,
        make_node(comp_id, NODE_KIND_FX_COMPRESSOR, comp_params)?,
    );
    graph
        .edges
        .insert(edge_a, make_audio_edge(edge_a, eq_id, comp_id)?);
    graph
        .edges
        .insert(edge_b, make_audio_edge(edge_b, comp_id, out_id)?);

    project.buses.insert(
        bus_id,
        MixerBus {
            id: bus_id,
            name: NonEmptyString::new(name)?,
            kind: BusKind::Group,
            mute: false,
            solo: false,
            gain_db: GainDb::new(gain_db)?,
            pan: Pan::new(0.0)?,
            output_target: BusTarget::Master,
            fx_chain: graph,
            extra_fields: BTreeMap::new(),
        },
    );
    Ok(bus_id)
}

fn add_reverb_return_bus(project: &mut Project) -> Result<BusId, DspError> {
    let bus_id = allocate_bus(project)?;
    let rev_id = allocate_node(project)?;
    let out_id = allocate_node(project)?;
    let edge_a = allocate_edge(project)?;

    let mut rev_params = BTreeMap::new();
    rev_params.insert(
        ParamKey::new("room_size")?,
        ParamValue::Float(FiniteF64::new(0.72)?),
    );
    rev_params.insert(
        ParamKey::new("damping")?,
        ParamValue::Float(FiniteF64::new(0.45)?),
    );
    rev_params.insert(
        ParamKey::new("mix")?,
        ParamValue::Float(FiniteF64::new(1.0)?),
    );

    let mut graph = PatchGraph::new(make_node(out_id, NODE_KIND_OUTPUT, BTreeMap::new())?);
    graph
        .nodes
        .insert(rev_id, make_node(rev_id, NODE_KIND_FX_REVERB, rev_params)?);
    graph
        .edges
        .insert(edge_a, make_audio_edge(edge_a, rev_id, out_id)?);

    project.buses.insert(
        bus_id,
        MixerBus {
            id: bus_id,
            name: NonEmptyString::new("Perf Reverb Return")?,
            kind: BusKind::Return,
            mute: false,
            solo: false,
            gain_db: GainDb::new(-12.0)?,
            pan: Pan::new(0.0)?,
            output_target: BusTarget::Master,
            fx_chain: graph,
            extra_fields: BTreeMap::new(),
        },
    );
    Ok(bus_id)
}

fn add_delay_return_bus(project: &mut Project) -> Result<BusId, DspError> {
    let bus_id = allocate_bus(project)?;
    let delay_id = allocate_node(project)?;
    let out_id = allocate_node(project)?;
    let edge_a = allocate_edge(project)?;

    let mut delay_params = BTreeMap::new();
    delay_params.insert(
        ParamKey::new("delay_l_ms")?,
        ParamValue::Float(FiniteF64::new(240.0)?),
    );
    delay_params.insert(
        ParamKey::new("delay_r_ms")?,
        ParamValue::Float(FiniteF64::new(360.0)?),
    );
    delay_params.insert(
        ParamKey::new("feedback")?,
        ParamValue::Float(FiniteF64::new(0.28)?),
    );
    delay_params.insert(
        ParamKey::new("mix")?,
        ParamValue::Float(FiniteF64::new(1.0)?),
    );

    let mut graph = PatchGraph::new(make_node(out_id, NODE_KIND_OUTPUT, BTreeMap::new())?);
    graph.nodes.insert(
        delay_id,
        make_node(delay_id, NODE_KIND_FX_STEREO_DELAY, delay_params)?,
    );
    graph
        .edges
        .insert(edge_a, make_audio_edge(edge_a, delay_id, out_id)?);

    project.buses.insert(
        bus_id,
        MixerBus {
            id: bus_id,
            name: NonEmptyString::new("Perf Delay Return")?,
            kind: BusKind::Return,
            mute: false,
            solo: false,
            gain_db: GainDb::new(-14.0)?,
            pan: Pan::new(0.0)?,
            output_target: BusTarget::Master,
            fx_chain: graph,
            extra_fields: BTreeMap::new(),
        },
    );
    Ok(bus_id)
}

fn build_master_fx(project: &mut Project) -> Result<PatchGraph, DspError> {
    let eq_id = allocate_node(project)?;
    let out_id = allocate_node(project)?;
    let edge_a = allocate_edge(project)?;

    let mut eq_params = BTreeMap::new();
    eq_params.insert(
        ParamKey::new("low_freq_hz")?,
        ParamValue::Float(FiniteF64::new(60.0)?),
    );
    eq_params.insert(
        ParamKey::new("low_gain_db")?,
        ParamValue::Float(FiniteF64::new(0.0)?),
    );

    let mut graph = PatchGraph::new(make_node(out_id, NODE_KIND_OUTPUT, BTreeMap::new())?);
    graph.nodes.insert(
        eq_id,
        make_node(eq_id, NODE_KIND_FX_PARAMETRIC_EQ, eq_params)?,
    );
    graph
        .edges
        .insert(edge_a, make_audio_edge(edge_a, eq_id, out_id)?);
    Ok(graph)
}

fn add_drum_track(
    project: &mut Project,
    idx: usize,
    group_bus: BusId,
    reverb_bus: BusId,
    gain_db: f64,
    pan: f64,
) -> Result<(), DspError> {
    let track_id = allocate_track(project)?;
    let drum_id = allocate_node(project)?;
    let out_id = allocate_node(project)?;
    let edge_id = allocate_edge(project)?;

    let mut params = BTreeMap::new();
    params.insert(
        ParamKey::new("gain")?,
        ParamValue::Float(FiniteF64::new(0.75)?),
    );

    let mut graph = PatchGraph::new(make_node(out_id, NODE_KIND_OUTPUT, BTreeMap::new())?);
    graph
        .nodes
        .insert(drum_id, make_node(drum_id, NODE_KIND_DRUM_KIT, params)?);
    graph
        .edges
        .insert(edge_id, make_audio_edge(edge_id, drum_id, out_id)?);

    let mut notes = BTreeMap::new();
    let step = PPQ / 4;
    for bar in 0..BENCH_BARS {
        let bar_start = bar * PPQ * 4;
        for beat in 0..4 {
            let t = bar_start + beat * PPQ;
            push_note(project, &mut notes, t, step, 36, 108)?;
            if beat == 1 || beat == 3 {
                push_note(project, &mut notes, t, step, 38, 96)?;
            }
            push_note(project, &mut notes, t + PPQ / 2, step, 42, 76)?;
        }
    }

    let clip_id = allocate_clip(project)?;
    let mut clips = BTreeMap::new();
    clips.insert(
        clip_id,
        MidiClip {
            id: clip_id,
            name: NonEmptyString::new(format!("DrumClip_{idx}"))?,
            start: Tick::new(0),
            duration: TickDuration::new(BENCH_TOTAL_TICKS)?,
            notes,
            extra_fields: BTreeMap::new(),
        },
    );

    let send_id = allocate_send(project)?;
    let mut sends = BTreeMap::new();
    sends.insert(
        send_id,
        BusSend {
            id: send_id,
            target_bus: reverb_bus,
            gain_db: GainDb::new(-18.0)?,
            tap: SendTap::PostFader,
            enabled: true,
            extra_fields: BTreeMap::new(),
        },
    );

    insert_track(
        project,
        track_id,
        format!("Drum_{idx:03}"),
        gain_db,
        pan,
        BusTarget::Bus(group_bus),
        sends,
        graph,
        clips,
        BTreeMap::new(),
    )
}

fn add_bass_track(
    project: &mut Project,
    idx: usize,
    group_bus: BusId,
    gain_db: f64,
    pan: f64,
) -> Result<(), DspError> {
    let track_id = allocate_track(project)?;
    let bass_id = allocate_node(project)?;
    let filter_id = allocate_node(project)?;
    let out_id = allocate_node(project)?;
    let edge_a = allocate_edge(project)?;
    let edge_b = allocate_edge(project)?;

    let mut bass_params = BTreeMap::new();
    bass_params.insert(
        ParamKey::new("cutoff_hz")?,
        ParamValue::Float(FiniteF64::new(620.0)?),
    );
    bass_params.insert(
        ParamKey::new("gain")?,
        ParamValue::Float(FiniteF64::new(0.75)?),
    );

    let mut svf_params = BTreeMap::new();
    svf_params.insert(
        ParamKey::new("cutoff_hz")?,
        ParamValue::Float(FiniteF64::new(900.0)?),
    );

    let mut graph = PatchGraph::new(make_node(out_id, NODE_KIND_OUTPUT, BTreeMap::new())?);
    graph.nodes.insert(
        bass_id,
        make_node(bass_id, NODE_KIND_SYNTH_BASS, bass_params)?,
    );
    graph.nodes.insert(
        filter_id,
        make_node(filter_id, NODE_KIND_FX_SVF_FILTER, svf_params)?,
    );
    graph
        .edges
        .insert(edge_a, make_audio_edge(edge_a, bass_id, filter_id)?);
    graph
        .edges
        .insert(edge_b, make_audio_edge(edge_b, filter_id, out_id)?);

    let bass_notes: [u8; 4] = [36, 38, 41, 43];
    let mut notes = BTreeMap::new();
    for bar in 0..BENCH_BARS {
        let pitch = bass_notes[((bar as usize) + idx) % bass_notes.len()];
        let bar_start = bar * PPQ * 4;
        for beat in 0..4 {
            push_note(
                project,
                &mut notes,
                bar_start + beat * PPQ,
                PPQ * 3 / 4,
                pitch,
                96,
            )?;
        }
    }

    let clip_id = allocate_clip(project)?;
    let mut clips = BTreeMap::new();
    clips.insert(
        clip_id,
        MidiClip {
            id: clip_id,
            name: NonEmptyString::new(format!("BassClip_{idx}"))?,
            start: Tick::new(0),
            duration: TickDuration::new(BENCH_TOTAL_TICKS)?,
            notes,
            extra_fields: BTreeMap::new(),
        },
    );

    insert_track(
        project,
        track_id,
        format!("Bass_{idx:03}"),
        gain_db,
        pan,
        BusTarget::Bus(group_bus),
        BTreeMap::new(),
        graph,
        clips,
        BTreeMap::new(),
    )
}

fn add_lead_track(
    project: &mut Project,
    idx: usize,
    group_bus: BusId,
    delay_bus: BusId,
    gain_db: f64,
    pan: f64,
) -> Result<(), DspError> {
    let track_id = allocate_track(project)?;
    let lead_id = allocate_node(project)?;
    let eq_id = allocate_node(project)?;
    let out_id = allocate_node(project)?;
    let edge_a = allocate_edge(project)?;
    let edge_b = allocate_edge(project)?;

    let mut lead_params = BTreeMap::new();
    lead_params.insert(
        ParamKey::new("cutoff_hz")?,
        ParamValue::Float(FiniteF64::new(3_400.0)?),
    );
    lead_params.insert(
        ParamKey::new("gain")?,
        ParamValue::Float(FiniteF64::new(0.72)?),
    );

    let mut graph = PatchGraph::new(make_node(out_id, NODE_KIND_OUTPUT, BTreeMap::new())?);
    graph.nodes.insert(
        lead_id,
        make_node(lead_id, NODE_KIND_SYNTH_LEAD, lead_params)?,
    );
    graph.nodes.insert(
        eq_id,
        make_node(eq_id, NODE_KIND_FX_PARAMETRIC_EQ, BTreeMap::new())?,
    );
    graph
        .edges
        .insert(edge_a, make_audio_edge(edge_a, lead_id, eq_id)?);
    graph
        .edges
        .insert(edge_b, make_audio_edge(edge_b, eq_id, out_id)?);

    let scale: [u8; 5] = [60, 62, 64, 67, 69];
    let mut notes = BTreeMap::new();
    for step in 0..(BENCH_BARS * 8) {
        let pitch = scale[((step as usize) + idx) % scale.len()];
        push_note(project, &mut notes, step * (PPQ / 2), PPQ / 3, pitch, 88)?;
    }

    let clip_id = allocate_clip(project)?;
    let mut clips = BTreeMap::new();
    clips.insert(
        clip_id,
        MidiClip {
            id: clip_id,
            name: NonEmptyString::new(format!("LeadClip_{idx}"))?,
            start: Tick::new(0),
            duration: TickDuration::new(BENCH_TOTAL_TICKS)?,
            notes,
            extra_fields: BTreeMap::new(),
        },
    );

    let send_id = allocate_send(project)?;
    let mut sends = BTreeMap::new();
    sends.insert(
        send_id,
        BusSend {
            id: send_id,
            target_bus: delay_bus,
            gain_db: GainDb::new(-16.0)?,
            tap: SendTap::PostFader,
            enabled: true,
            extra_fields: BTreeMap::new(),
        },
    );

    insert_track(
        project,
        track_id,
        format!("Lead_{idx:03}"),
        gain_db,
        pan,
        BusTarget::Bus(group_bus),
        sends,
        graph,
        clips,
        BTreeMap::new(),
    )
}

fn add_pad_track(
    project: &mut Project,
    idx: usize,
    group_bus: BusId,
    reverb_bus: BusId,
    gain_db: f64,
    pan: f64,
) -> Result<(), DspError> {
    let track_id = allocate_track(project)?;
    let pad_id = allocate_node(project)?;
    let out_id = allocate_node(project)?;
    let edge_a = allocate_edge(project)?;

    let mut pad_params = BTreeMap::new();
    pad_params.insert(
        ParamKey::new("cutoff_hz")?,
        ParamValue::Float(FiniteF64::new(1_800.0)?),
    );
    pad_params.insert(
        ParamKey::new("gain")?,
        ParamValue::Float(FiniteF64::new(0.7)?),
    );

    let mut graph = PatchGraph::new(make_node(out_id, NODE_KIND_OUTPUT, BTreeMap::new())?);
    graph
        .nodes
        .insert(pad_id, make_node(pad_id, NODE_KIND_SYNTH_PAD, pad_params)?);
    graph
        .edges
        .insert(edge_a, make_audio_edge(edge_a, pad_id, out_id)?);

    let chords: [[u8; 3]; 4] = [[60, 64, 67], [57, 60, 64], [53, 57, 60], [55, 59, 62]];
    let mut notes = BTreeMap::new();
    for bar in 0..BENCH_BARS {
        let chord = chords[((bar as usize) + idx) % chords.len()];
        let bar_start = bar * PPQ * 4;
        for &pitch in &chord {
            push_note(project, &mut notes, bar_start, PPQ * 3 + PPQ / 2, pitch, 78)?;
        }
    }

    let clip_id = allocate_clip(project)?;
    let mut clips = BTreeMap::new();
    clips.insert(
        clip_id,
        MidiClip {
            id: clip_id,
            name: NonEmptyString::new(format!("PadClip_{idx}"))?,
            start: Tick::new(0),
            duration: TickDuration::new(BENCH_TOTAL_TICKS)?,
            notes,
            extra_fields: BTreeMap::new(),
        },
    );

    let send_id = allocate_send(project)?;
    let mut sends = BTreeMap::new();
    sends.insert(
        send_id,
        BusSend {
            id: send_id,
            target_bus: reverb_bus,
            gain_db: GainDb::new(-16.0)?,
            tap: SendTap::PostFader,
            enabled: true,
            extra_fields: BTreeMap::new(),
        },
    );

    insert_track(
        project,
        track_id,
        format!("Pad_{idx:03}"),
        gain_db,
        pan,
        BusTarget::Bus(group_bus),
        sends,
        graph,
        clips,
        BTreeMap::new(),
    )
}

fn add_pluck_track(
    project: &mut Project,
    idx: usize,
    group_bus: BusId,
    delay_bus: BusId,
    gain_db: f64,
    pan: f64,
) -> Result<(), DspError> {
    let track_id = allocate_track(project)?;
    let pluck_id = allocate_node(project)?;
    let out_id = allocate_node(project)?;
    let edge_a = allocate_edge(project)?;

    let mut pluck_params = BTreeMap::new();
    pluck_params.insert(
        ParamKey::new("gain")?,
        ParamValue::Float(FiniteF64::new(0.72)?),
    );

    let mut graph = PatchGraph::new(make_node(out_id, NODE_KIND_OUTPUT, BTreeMap::new())?);
    graph.nodes.insert(
        pluck_id,
        make_node(pluck_id, NODE_KIND_SYNTH_PLUCK, pluck_params)?,
    );
    graph
        .edges
        .insert(edge_a, make_audio_edge(edge_a, pluck_id, out_id)?);

    let arp: [u8; 4] = [60, 64, 67, 72];
    let mut notes = BTreeMap::new();
    for step in 0..(BENCH_BARS * 8) {
        let pitch = arp[((step as usize) + idx) % arp.len()];
        push_note(project, &mut notes, step * (PPQ / 2), PPQ / 4, pitch, 84)?;
    }

    let clip_id = allocate_clip(project)?;
    let mut clips = BTreeMap::new();
    clips.insert(
        clip_id,
        MidiClip {
            id: clip_id,
            name: NonEmptyString::new(format!("PluckClip_{idx}"))?,
            start: Tick::new(0),
            duration: TickDuration::new(BENCH_TOTAL_TICKS)?,
            notes,
            extra_fields: BTreeMap::new(),
        },
    );

    let send_id = allocate_send(project)?;
    let mut sends = BTreeMap::new();
    sends.insert(
        send_id,
        BusSend {
            id: send_id,
            target_bus: delay_bus,
            gain_db: GainDb::new(-18.0)?,
            tap: SendTap::PostFader,
            enabled: true,
            extra_fields: BTreeMap::new(),
        },
    );

    insert_track(
        project,
        track_id,
        format!("Pluck_{idx:03}"),
        gain_db,
        pan,
        BusTarget::Bus(group_bus),
        sends,
        graph,
        clips,
        BTreeMap::new(),
    )
}

fn add_audio_stretch_track(
    project: &mut Project,
    idx: usize,
    asset_id: AudioAssetId,
    group_bus: BusId,
    gain_db: f64,
    pan: f64,
) -> Result<(), DspError> {
    let track_id = allocate_track(project)?;
    let out_id = allocate_node(project)?;
    let graph = PatchGraph::new(make_node(out_id, NODE_KIND_OUTPUT, BTreeMap::new())?);

    let clip_id = allocate_audio_clip(project)?;
    let mut audio_clips = BTreeMap::new();
    audio_clips.insert(
        clip_id,
        AudioClip {
            id: clip_id,
            asset_id,
            name: NonEmptyString::new(format!("AudioStretch_{idx}"))?,
            start: Tick::new(0),
            duration: TickDuration::new(PPQ)?,
            source_offset_frames: 0,
            gain_db: GainDb::new(-3.0)?,
            fade_in_ticks: PPQ / 8,
            fade_out_ticks: PPQ / 8,
            fade_curve: AudioFadeCurve::EqualPower,
            muted: false,
            stretch_mode: AudioStretchMode::Wsola,
            stretch_ratio_milli: StretchRatioMilli::new(1_100)?,
            source_bpm_milli: None,
            extra_fields: BTreeMap::new(),
        },
    );

    insert_track(
        project,
        track_id,
        format!("AudioStretch_{idx:03}"),
        gain_db,
        pan,
        BusTarget::Bus(group_bus),
        BTreeMap::new(),
        graph,
        BTreeMap::new(),
        audio_clips,
    )
}

#[allow(clippy::too_many_arguments)]
fn insert_track(
    project: &mut Project,
    id: TrackId,
    name: String,
    gain_db: f64,
    pan: f64,
    output_target: BusTarget,
    sends: BTreeMap<SendId, BusSend>,
    patch: PatchGraph,
    clips: BTreeMap<ClipId, MidiClip>,
    audio_clips: BTreeMap<AudioClipId, AudioClip>,
) -> Result<(), DspError> {
    project.tracks.insert(
        id,
        Track {
            id,
            name: NonEmptyString::new(name)?,
            mute: false,
            solo: false,
            gain_db: GainDb::new(gain_db)?,
            pan: Pan::new(pan)?,
            color_index: 0,
            output_target,
            sends,
            record_arm: Default::default(),
            patch,
            clips,
            audio_clips,
            freeze_state: Default::default(),
            extra_fields: BTreeMap::new(),
        },
    );
    Ok(())
}

fn make_node(
    id: PatchNodeId,
    kind: &str,
    params: BTreeMap<ParamKey, ParamValue>,
) -> Result<PatchNode, DspError> {
    Ok(PatchNode {
        id,
        kind: NodeKindId::new(kind)?,
        bypass: false,
        params,
        extra_fields: BTreeMap::new(),
    })
}

fn make_audio_edge(
    id: PatchEdgeId,
    from_node: PatchNodeId,
    to_node: PatchNodeId,
) -> Result<PatchEdge, DspError> {
    Ok(PatchEdge {
        id,
        from: PortRef {
            node_id: from_node,
            port: PortName::new(PORT_AUDIO_OUT)?,
        },
        to: PortRef {
            node_id: to_node,
            port: PortName::new(PORT_AUDIO_IN)?,
        },
        extra_fields: BTreeMap::new(),
    })
}

fn push_note(
    project: &mut Project,
    notes: &mut BTreeMap<NoteId, MidiNote>,
    start: u64,
    duration: u64,
    pitch: u8,
    velocity: u8,
) -> Result<(), DspError> {
    let id = project
        .id_allocator
        .allocate_note()
        .map_err(|e| DspError::Wav(e.to_string()))?;
    notes.insert(
        id,
        MidiNote {
            id,
            start_offset: Tick::new(start),
            duration: TickDuration::new(duration)?,
            pitch: MidiPitch::new(pitch)?,
            velocity: MidiVelocity::new(velocity)?,
            extra_fields: BTreeMap::new(),
        },
    );
    Ok(())
}

fn allocate_track(project: &mut Project) -> Result<TrackId, DspError> {
    project
        .id_allocator
        .allocate_track()
        .map_err(|e| DspError::Wav(e.to_string()))
}

fn allocate_bus(project: &mut Project) -> Result<BusId, DspError> {
    project
        .id_allocator
        .allocate_bus()
        .map_err(|e| DspError::Wav(e.to_string()))
}

fn allocate_clip(project: &mut Project) -> Result<ClipId, DspError> {
    project
        .id_allocator
        .allocate_clip()
        .map_err(|e| DspError::Wav(e.to_string()))
}

fn allocate_audio_clip(project: &mut Project) -> Result<AudioClipId, DspError> {
    project
        .id_allocator
        .allocate_audio_clip()
        .map_err(|e| DspError::Wav(e.to_string()))
}

fn allocate_send(project: &mut Project) -> Result<SendId, DspError> {
    project
        .id_allocator
        .allocate_send()
        .map_err(|e| DspError::Wav(e.to_string()))
}

fn allocate_node(project: &mut Project) -> Result<PatchNodeId, DspError> {
    project
        .id_allocator
        .allocate_patch_node()
        .map_err(|e| DspError::Wav(e.to_string()))
}

fn allocate_edge(project: &mut Project) -> Result<PatchEdgeId, DspError> {
    project
        .id_allocator
        .allocate_patch_edge()
        .map_err(|e| DspError::Wav(e.to_string()))
}
