pub mod acoustic_drum_studio_adapter;
pub mod adaptive_music_studio_adapter;
pub mod analog_filterbank_studio;
pub mod broadcast_loudness_qc;
pub mod channel_vocoder_studio_adapter;
pub mod compressor;
pub mod control_room_monitor;
pub mod control_surface_takeover;
pub mod dj_stem_studio;
pub mod drum_designer;
pub mod drum_kit;
pub mod drum_trigger_studio_adapter;
pub mod electric_piano_studio;
pub mod expression_map_studio_adapter;
pub mod film_scoring_cue_adapter;
pub mod fm_additive_studio;
pub mod fm_synth;
pub mod granular;
pub mod granular_morph_adapter;
pub mod guitar_tab_studio_adapter;
pub(crate) mod m7_fx_adapter;
pub mod microtonal_tuning_studio;
pub mod multiband_saturator_adapter;
pub mod multisample_builder;
pub mod multitap_bbd_mod_adapter;
pub mod parametric_eq;
pub mod phys_model;
pub mod physical_model_studio;
pub mod reverb;
pub mod session_launch_studio;
pub mod soft_limiter;
pub mod spatial_studio_adapter;
pub mod spectral_dynamics_adapter;
pub mod stereo_chorus;
pub mod stereo_delay;
pub mod stereo_imager;
pub mod svf_filter;
pub mod sync_audition;
pub mod synth_bass;
pub mod synth_lead;
pub mod synth_pad;
pub mod synth_pluck;
pub mod synth_poly;
pub mod synth_wind;
pub(crate) mod tape_console_adapter;
pub mod tonewheel_organ_studio;
pub mod vocal_pitch_harmony_adapter;
pub mod wavetable;

use crate::BLOCK_FRAMES;
use crate::acoustic_drum_kit_dsp::AcousticDrumMeterSnapshot;
use crate::adaptive_music_rt_dsp::RtAdaptiveMusicTelemetry;
use crate::channel_vocoder_talkbox_dsp::VocoderMeterSnapshot;
use crate::drum_trigger_engine_dsp::DrumTriggerTelemetryFrame;
use crate::expression_map_rt_dsp::BlockProcessTelemetry;
use crate::film_cue_audio_dsp::CueBlockTelemetry;
use crate::fx_delay_mod::{
    MultiStagePhaser, PingPongTapeDelay, StereoChorusEnsemble, StereoFlanger,
};
use crate::fx_mastering_dynamics::{
    AnalogSaturator, LoFiBitcrusher, MidSideEq, MultibandCompressor, TransientShaper,
};
use crate::fx_pitch_correct::{PitchCorrectTelemetry, PitchCorrector};
use crate::fx_reverb_suite::ReverbSuite;
use crate::granular_morph_dsp::GranMorphTelemetrySnapshot;
use crate::guitar_strum_articulation_dsp::GuitarDspTelemetry;
use crate::multiband_adaa_saturator_dsp::SaturatorMeterSnapshot;
use crate::multitap_bbd_mod_dsp::ModFxTelemetrySnapshot;
use crate::smoother::{ParamSmoother, param_key_hash};
use crate::spectral_dynamics_dsp::SpectralDynamicsTelemetrySnapshot;
use crate::tape_console_dsp::{TapeConsoleStudioProcessor, TapeConsoleTelemetryFrame};
use crate::vocal_formant_psola_dsp::VocalFormantTelemetry;

pub use acoustic_drum_studio_adapter::AcousticDrumStudioNode;
pub use adaptive_music_studio_adapter::AdaptiveMusicStudioNode;
pub use analog_filterbank_studio::AnalogFilterbankStudioProcessor;
pub use broadcast_loudness_qc::{BroadcastLoudnessQcProcessor, BroadcastLoudnessTelemetrySnapshot};
pub use compressor::{Compressor, CompressorParams};
pub use control_room_monitor::{ControlRoomMonitorProcessor, ControlRoomMonitorTelemetrySnapshot};
pub use control_surface_takeover::ControlSurfaceTakeoverProcessor;
pub use dj_stem_studio::DjStemStudioProcessor;
pub use drum_designer::DrumDesigner;
pub use drum_kit::{DrumKit, DrumKitParams};
pub use drum_trigger_studio_adapter::DrumTriggerStudioNode;
pub use electric_piano_studio::ElectricPianoStudioProcessor;
pub use expression_map_studio_adapter::ExpressionMapStudioNode;
pub use film_scoring_cue_adapter::FilmScoringCueNode;
pub use fm_additive_studio::FmAdditiveStudioProcessor;
pub use fm_synth::SynthFm4;
pub use granular::GranularSynth;
pub use granular_morph_adapter::GranularMorphNode;
pub use guitar_tab_studio_adapter::GuitarTabStudioNode;
pub use microtonal_tuning_studio::MicrotonalTuningStudioProcessor;
pub use multisample_builder::MultisampleBuilderProcessor;
pub use multitap_bbd_mod_adapter::MultiTapBbdModNode;
pub use parametric_eq::{ParametricEq, ParametricEqParams};
pub use phys_model::SynthPhysModel;
pub use physical_model_studio::{
    PhysicalModelEngineRoute, PhysicalModelStudioProcessor, PhysicalModelStudioTelemetry,
};
pub use reverb::{Reverb, ReverbParams};
pub use session_launch_studio::SessionLaunchStudioProcessor;
pub use soft_limiter::{SoftLimiter, SoftLimiterParams};
pub use spatial_studio_adapter::{SpatialStudioNode, SpatialStudioTelemetrySnapshot};
pub use stereo_chorus::{StereoChorus, StereoChorusParams};
pub use stereo_delay::{StereoDelay, StereoDelayParams};
pub use stereo_imager::{StereoImager, StereoImagerParams};
pub use svf_filter::{SvfFilter, SvfMode, SvfParams};
pub use sync_audition::SyncAuditionProcessor;
pub use synth_bass::{SynthBass, SynthBassParams};
pub use synth_lead::{LEAD_MAX_VOICES, SynthLead, SynthLeadParams};
pub use synth_pad::{PAD_MAX_VOICES, SynthPad, SynthPadParams};
pub use synth_pluck::{PLUCK_MAX_VOICES, SynthPluck, SynthPluckParams};
pub use synth_poly::{POLY_MAX_VOICES, SynthPoly, SynthPolyParams, Waveform};
pub use synth_wind::{SynthWind, SynthWindParams, WIND_MAX_VOICES};
pub use tonewheel_organ_studio::TonewheelOrganStudioProcessor;
pub use wavetable::SynthWavetable;

pub const BYPASS_CROSSFADE_FRAMES: usize = 64;

const HASH_GAIN_DB: u64 = param_key_hash("gain_db");
const HASH_MIX: u64 = param_key_hash("mix");
const HASH_DRY_WET: u64 = param_key_hash("dry_wet");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteSource {
    Sequence,
    Live,
}

#[derive(Debug, Clone)]
pub enum NodeProcessor {
    Output { gain_smoother: ParamSmoother },
    SynthPoly(Box<SynthPoly>),
    SynthBass(Box<SynthBass>),
    DrumKit(Box<DrumKit>),
    SynthLead(Box<SynthLead>),
    SynthPad(Box<SynthPad>),
    SynthPluck(Box<SynthPluck>),
    SynthWind(Box<SynthWind>),
    SynthWavetable(Box<SynthWavetable>),
    SynthFm4(Box<SynthFm4>),
    GranularSynth(Box<GranularSynth>),
    GranularMorph(Box<GranularMorphNode>),
    SynthPhysModel(Box<SynthPhysModel>),
    PhysicalModelStudio(Box<PhysicalModelStudioProcessor>),
    FmAdditiveStudio(Box<FmAdditiveStudioProcessor>),
    ElectricPianoStudio(Box<ElectricPianoStudioProcessor>),
    TonewheelOrganStudio(Box<TonewheelOrganStudioProcessor>),
    AcousticDrumStudio(Box<AcousticDrumStudioNode>),
    ExpressionMapStudio(Box<ExpressionMapStudioNode>),
    FilmScoringCue(Box<FilmScoringCueNode>),
    MicrotonalTuningStudio(Box<MicrotonalTuningStudioProcessor>),
    AdaptiveMusicStudio(Box<AdaptiveMusicStudioNode>),
    DrumDesigner(Box<DrumDesigner>),
    ParametricEq(Box<ParametricEq>),
    SvfFilter(Box<SvfFilter>),
    Compressor(Box<Compressor>),
    SoftLimiter(Box<SoftLimiter>),
    StereoDelay(Box<StereoDelay>),
    StereoChorus(Box<StereoChorus>),
    StereoImager(Box<StereoImager>),
    Reverb(Box<Reverb>),
    TapeDelay(Box<PingPongTapeDelay>),
    ChorusEnsemble(Box<StereoChorusEnsemble>),
    StereoFlanger(Box<StereoFlanger>),
    MultiPhaser(Box<MultiStagePhaser>),
    ReverbSuite(Box<ReverbSuite>),
    MultibandCompressor(Box<MultibandCompressor>),
    TransientShaper(Box<TransientShaper>),
    MidSideEq(Box<MidSideEq>),
    AnalogSaturator(Box<AnalogSaturator>),
    LoFiBitcrusher(Box<LoFiBitcrusher>),
    PitchCorrector(Box<PitchCorrector>),
    TapeConsoleStudio(Box<TapeConsoleStudioProcessor>),
    SpectralDynamicsStudio(Box<spectral_dynamics_adapter::SpectralDynamicsNodeState>),
    MultiTapBbdMod(Box<MultiTapBbdModNode>),
    VocalPitchHarmonyStudio(Box<vocal_pitch_harmony_adapter::VocalPitchHarmonyNodeState>),
    DrumTriggerStudio(Box<DrumTriggerStudioNode>),
    DjStemStudio(Box<DjStemStudioProcessor>),
    MultibandSaturatorStudio(Box<multiband_saturator_adapter::MultibandSaturatorNodeState>),
    ChannelVocoderStudio(Box<channel_vocoder_studio_adapter::ChannelVocoderStudioNodeState>),
    AnalogFilterbankStudio(Box<AnalogFilterbankStudioProcessor>),
    ControlSurfaceTakeover(Box<ControlSurfaceTakeoverProcessor>),
    BroadcastLoudnessQc(Box<BroadcastLoudnessQcProcessor>),
    SessionLaunchStudio(Box<SessionLaunchStudioProcessor>),
    GuitarTabStudio(Box<GuitarTabStudioNode>),
    ControlRoomMonitor(Box<ControlRoomMonitorProcessor>),
    SyncAudition(Box<SyncAuditionProcessor>),
    SpatialStudio(Box<SpatialStudioNode>),
    MultisampleBuilder(Box<MultisampleBuilderProcessor>),
}

impl NodeProcessor {
    pub fn active_voice_count(&self) -> usize {
        match self {
            Self::SynthPoly(node) => node.active_voice_count(),
            Self::SynthBass(node) => node.active_voice_count(),
            Self::DrumKit(node) => node.active_voice_count(),
            Self::SynthLead(node) => node.active_voice_count(),
            Self::SynthPad(node) => node.active_voice_count(),
            Self::SynthPluck(node) => node.active_voice_count(),
            Self::SynthWind(node) => node.active_voice_count(),
            Self::SynthWavetable(node) => node.active_voice_count(),
            Self::SynthFm4(node) => node.active_voice_count(),
            Self::GranularSynth(node) => node.active_voice_count(),
            Self::GranularMorph(node) => node.active_voice_count(),
            Self::SynthPhysModel(node) => node.active_voice_count(),
            Self::PhysicalModelStudio(node) => node.active_voice_count(),
            Self::FmAdditiveStudio(node) => node.active_voice_count(),
            Self::ElectricPianoStudio(node) => node.active_voice_count(),
            Self::TonewheelOrganStudio(node) => node.active_voice_count(),
            Self::AcousticDrumStudio(node) => node.active_voice_count(),
            Self::MicrotonalTuningStudio(node) => node.active_voice_count(),
            Self::MultisampleBuilder(node) => node.active_voice_count(),
            Self::DrumDesigner(node) => node.active_voice_count(),
            _ => 0,
        }
    }

    pub fn is_instrument(&self) -> bool {
        matches!(
            self,
            Self::SynthPoly(_)
                | Self::SynthBass(_)
                | Self::DrumKit(_)
                | Self::SynthLead(_)
                | Self::SynthPad(_)
                | Self::SynthPluck(_)
                | Self::SynthWind(_)
                | Self::SynthWavetable(_)
                | Self::SynthFm4(_)
                | Self::GranularSynth(_)
                | Self::GranularMorph(_)
                | Self::SynthPhysModel(_)
                | Self::PhysicalModelStudio(_)
                | Self::FmAdditiveStudio(_)
                | Self::ElectricPianoStudio(_)
                | Self::TonewheelOrganStudio(_)
                | Self::AcousticDrumStudio(_)
                | Self::MicrotonalTuningStudio(_)
                | Self::MultisampleBuilder(_)
                | Self::DrumDesigner(_)
        )
    }

    pub fn is_fx(&self) -> bool {
        matches!(
            self,
            Self::ParametricEq(_)
                | Self::FilmScoringCue(_)
                | Self::SvfFilter(_)
                | Self::Compressor(_)
                | Self::SoftLimiter(_)
                | Self::StereoDelay(_)
                | Self::StereoChorus(_)
                | Self::StereoImager(_)
                | Self::Reverb(_)
                | Self::TapeDelay(_)
                | Self::ChorusEnsemble(_)
                | Self::StereoFlanger(_)
                | Self::MultiPhaser(_)
                | Self::ReverbSuite(_)
                | Self::MultibandCompressor(_)
                | Self::TransientShaper(_)
                | Self::MidSideEq(_)
                | Self::AnalogSaturator(_)
                | Self::LoFiBitcrusher(_)
                | Self::PitchCorrector(_)
                | Self::TapeConsoleStudio(_)
                | Self::SpectralDynamicsStudio(_)
                | Self::MultiTapBbdMod(_)
                | Self::VocalPitchHarmonyStudio(_)
                | Self::DrumTriggerStudio(_)
                | Self::DjStemStudio(_)
                | Self::MultibandSaturatorStudio(_)
                | Self::ChannelVocoderStudio(_)
                | Self::AnalogFilterbankStudio(_)
                | Self::ControlSurfaceTakeover(_)
                | Self::BroadcastLoudnessQc(_)
                | Self::SessionLaunchStudio(_)
                | Self::GuitarTabStudio(_)
                | Self::ControlRoomMonitor(_)
                | Self::SyncAudition(_)
                | Self::SpatialStudio(_)
        )
    }

    pub fn latency_samples(&self) -> usize {
        match self {
            Self::PitchCorrector(node) => node.latency_samples(),
            Self::AnalogSaturator(node) => node.latency_samples(),
            Self::SpectralDynamicsStudio(node) => node.latency_samples(),
            Self::VocalPitchHarmonyStudio(node) => node.latency_samples(),
            Self::MultibandSaturatorStudio(node) => node.latency_samples(),
            Self::BroadcastLoudnessQc(node) => node.latency_samples(),
            _ => 0,
        }
    }

    pub fn gain_reduction_db(&self) -> f32 {
        match self {
            Self::Compressor(node) => node.gain_reduction_db(),
            Self::SoftLimiter(node) => node.gain_reduction_db(),
            Self::BroadcastLoudnessQc(node) => node.gain_reduction_db(),
            Self::MultibandCompressor(node) => {
                let bands = node.band_gain_reduction_db();
                let mut worst = 0.0_f64;
                for gr in bands {
                    if gr < worst {
                        worst = gr;
                    }
                }
                worst as f32
            }
            _ => 0.0,
        }
    }

    pub fn pitch_correct_telemetry(&self) -> Option<PitchCorrectTelemetry> {
        match self {
            Self::PitchCorrector(node) => Some(node.last_telemetry()),
            _ => None,
        }
    }

    pub fn tape_console_telemetry(&self) -> Option<TapeConsoleTelemetryFrame> {
        match self {
            Self::TapeConsoleStudio(node) => Some(node.telemetry()),
            _ => None,
        }
    }

    pub fn granular_morph_telemetry(&self) -> Option<GranMorphTelemetrySnapshot> {
        match self {
            Self::GranularMorph(node) => Some(node.telemetry()),
            _ => None,
        }
    }

    pub fn spectral_dynamics_telemetry(&self) -> Option<SpectralDynamicsTelemetrySnapshot> {
        match self {
            Self::SpectralDynamicsStudio(node) => Some(node.telemetry()),
            _ => None,
        }
    }

    pub fn physical_model_studio_telemetry(&self) -> Option<PhysicalModelStudioTelemetry> {
        match self {
            Self::PhysicalModelStudio(node) => Some(node.last_telemetry()),
            _ => None,
        }
    }

    pub fn multitap_bbd_mod_telemetry(&self) -> Option<ModFxTelemetrySnapshot> {
        match self {
            Self::MultiTapBbdMod(node) => Some(node.telemetry()),
            _ => None,
        }
    }

    pub fn fm_additive_studio_telemetry(
        &self,
    ) -> Option<crate::fm_additive_synth_dsp::FmAdditiveMeterSnapshot> {
        match self {
            Self::FmAdditiveStudio(node) => Some(node.last_telemetry()),
            _ => None,
        }
    }

    pub fn electric_piano_studio_telemetry(
        &self,
    ) -> Option<crate::electric_piano_dsp::ElectricPianoMeterSnapshot> {
        match self {
            Self::ElectricPianoStudio(node) => Some(node.last_telemetry()),
            _ => None,
        }
    }

    pub fn tonewheel_organ_studio_telemetry(
        &self,
    ) -> Option<crate::tonewheel_rotary_dsp::OrganRotaryMeterSnapshot> {
        match self {
            Self::TonewheelOrganStudio(node) => Some(node.last_telemetry()),
            _ => None,
        }
    }

    pub fn vocal_pitch_harmony_telemetry(&self) -> Option<VocalFormantTelemetry> {
        match self {
            Self::VocalPitchHarmonyStudio(node) => Some(node.telemetry()),
            _ => None,
        }
    }

    pub fn vocal_choir_harmony_telemetry(
        &self,
    ) -> Option<crate::vocal_harmony_engine_dsp::VocalHarmonyTelemetrySnapshot> {
        match self {
            Self::VocalPitchHarmonyStudio(node) => Some(node.choir_telemetry()),
            _ => None,
        }
    }

    pub fn drum_trigger_studio_telemetry(&self) -> Option<DrumTriggerTelemetryFrame> {
        match self {
            Self::DrumTriggerStudio(node) => Some(node.telemetry()),
            _ => None,
        }
    }

    pub fn dj_stem_studio_telemetry(&self) -> Option<crate::dj_stem_remix_dsp::DjEngineTelemetry> {
        match self {
            Self::DjStemStudio(node) => Some(node.last_telemetry()),
            _ => None,
        }
    }

    pub fn multiband_saturator_telemetry(&self) -> Option<SaturatorMeterSnapshot> {
        match self {
            Self::MultibandSaturatorStudio(node) => Some(node.telemetry()),
            _ => None,
        }
    }

    pub fn channel_vocoder_studio_telemetry(&self) -> Option<VocoderMeterSnapshot> {
        match self {
            Self::ChannelVocoderStudio(node) => Some(node.telemetry()),
            _ => None,
        }
    }

    pub fn analog_filterbank_studio_telemetry(
        &self,
    ) -> Option<crate::analog_filterbank_dsp::AnalogFilterMeterSnapshot> {
        match self {
            Self::AnalogFilterbankStudio(node) => Some(node.meter_snapshot()),
            _ => None,
        }
    }

    pub fn acoustic_drum_telemetry(&self) -> Option<AcousticDrumMeterSnapshot> {
        match self {
            Self::AcousticDrumStudio(node) => Some(node.last_telemetry()),
            _ => None,
        }
    }

    pub fn microtonal_tuning_telemetry(
        &self,
    ) -> Option<crate::microtonal_synth_dsp::BeatMonitorSnapshot> {
        match self {
            Self::MicrotonalTuningStudio(node) => Some(node.telemetry_snapshot()),
            _ => None,
        }
    }

    pub fn control_surface_takeover_telemetry(
        &self,
    ) -> Option<
        [crate::surface_takeover_dsp::TakeoverTelemetry;
            crate::surface_takeover_dsp::MAX_SURFACE_CHANNELS],
    > {
        match self {
            Self::ControlSurfaceTakeover(node) => Some(node.telemetry_snapshot()),
            _ => None,
        }
    }

    pub fn broadcast_loudness_qc_telemetry(&self) -> Option<BroadcastLoudnessTelemetrySnapshot> {
        match self {
            Self::BroadcastLoudnessQc(node) => Some(node.telemetry_snapshot()),
            _ => None,
        }
    }

    pub fn session_launch_studio_telemetry(
        &self,
    ) -> Option<crate::session_launch_engine_dsp::RtSessionEngineTelemetry> {
        match self {
            Self::SessionLaunchStudio(node) => Some(node.telemetry()),
            _ => None,
        }
    }

    pub fn guitar_tab_telemetry(&self) -> Option<GuitarDspTelemetry> {
        match self {
            Self::GuitarTabStudio(node) => Some(node.last_telemetry()),
            _ => None,
        }
    }

    pub fn control_room_monitor_telemetry(&self) -> Option<ControlRoomMonitorTelemetrySnapshot> {
        match self {
            Self::ControlRoomMonitor(node) => Some(node.telemetry_snapshot()),
            _ => None,
        }
    }

    pub fn sync_audition_telemetry(&self) -> Option<crate::sync_audition_dsp::AuditionTelemetry> {
        match self {
            Self::SyncAudition(node) => Some(node.telemetry_snapshot()),
            _ => None,
        }
    }

    pub fn expression_map_telemetry(&self) -> Option<BlockProcessTelemetry> {
        match self {
            Self::ExpressionMapStudio(node) => Some(node.last_telemetry()),
            _ => None,
        }
    }

    pub fn film_scoring_cue_telemetry(&self) -> Option<CueBlockTelemetry> {
        match self {
            Self::FilmScoringCue(node) => Some(node.last_telemetry()),
            _ => None,
        }
    }

    pub fn spatial_studio_telemetry(&self) -> Option<SpatialStudioTelemetrySnapshot> {
        match self {
            Self::SpatialStudio(node) => Some(node.last_telemetry()),
            _ => None,
        }
    }

    pub fn multisample_builder_telemetry(
        &self,
    ) -> Option<crate::multisample_voice_dsp::VoiceEngineTelemetry> {
        match self {
            Self::MultisampleBuilder(node) => Some(node.telemetry_snapshot()),
            _ => None,
        }
    }

    pub fn adaptive_music_telemetry(&self) -> Option<RtAdaptiveMusicTelemetry> {
        match self {
            Self::AdaptiveMusicStudio(node) => Some(node.last_telemetry()),
            _ => None,
        }
    }

    pub fn set_tempo_bpm(&mut self, bpm: f64) {
        if !bpm.is_finite() {
            return;
        }
        match self {
            Self::TapeDelay(node) => {
                let _ = node.set_bpm(bpm.clamp(20.0, 300.0));
            }
            Self::MultiTapBbdMod(node) => {
                node.set_tempo_bpm(bpm.clamp(20.0, 300.0));
            }
            Self::FmAdditiveStudio(node) => node.set_tempo_bpm(bpm),
            Self::DjStemStudio(node) => node.set_tempo_bpm(bpm),
            Self::AnalogFilterbankStudio(node) => node.set_tempo_bpm(bpm),
            Self::SessionLaunchStudio(node) => node.set_tempo_bpm(bpm),
            Self::SyncAudition(node) => node.set_tempo_bpm(bpm),
            Self::FilmScoringCue(node) => node.set_tempo_bpm(bpm),
            _ => {}
        }
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        let normalized_hash = if param_hash == HASH_DRY_WET {
            HASH_MIX
        } else {
            param_hash
        };
        match self {
            Self::Output { gain_smoother } => {
                if param_hash == HASH_GAIN_DB && value.is_finite() {
                    gain_smoother.set_target(db_to_linear(value.clamp(-96.0, 12.0)));
                    true
                } else {
                    false
                }
            }
            Self::SynthPoly(_) => false,
            Self::SynthBass(node) => node.set_float_param_by_hash(param_hash, value),
            Self::DrumKit(node) => node.set_float_param_by_hash(param_hash, value),
            Self::SynthLead(node) => node.set_float_param_by_hash(param_hash, value),
            Self::SynthPad(node) => node.set_float_param_by_hash(param_hash, value),
            Self::SynthPluck(node) => node.set_float_param_by_hash(param_hash, value),
            Self::SynthWind(node) => node.set_float_param_by_hash(param_hash, value),
            Self::SynthWavetable(node) => node.set_float_param_by_hash(param_hash, value),
            Self::SynthFm4(node) => node.set_float_param_by_hash(param_hash, value),
            Self::GranularSynth(node) => node.set_float_param_by_hash(param_hash, value),
            Self::SynthPhysModel(node) => node.set_float_param_by_hash(param_hash, value),
            Self::PhysicalModelStudio(node) => node.set_float_param_by_hash(param_hash, value),
            Self::FmAdditiveStudio(node) => node.set_float_param_by_hash(param_hash, value),
            Self::ElectricPianoStudio(node) => node.set_float_param_by_hash(param_hash, value),
            Self::TonewheelOrganStudio(node) => node.set_float_param_by_hash(param_hash, value),
            Self::AcousticDrumStudio(node) => node.set_float_param_by_hash(param_hash, value),
            Self::ExpressionMapStudio(node) => node.set_float_param_by_hash(param_hash, value),
            Self::FilmScoringCue(node) => node.set_float_param_by_hash(param_hash, value),
            Self::MicrotonalTuningStudio(node) => node.set_float_param_by_hash(param_hash, value),
            Self::AdaptiveMusicStudio(node) => node.set_float_param_by_hash(param_hash, value),
            Self::DrumDesigner(node) => node.set_float_param_by_hash(param_hash, value),
            Self::ParametricEq(node) => node.set_float_param_by_hash(normalized_hash, value),
            Self::SvfFilter(node) => node.set_float_param_by_hash(normalized_hash, value),
            Self::Compressor(node) => node.set_float_param_by_hash(normalized_hash, value),
            Self::SoftLimiter(node) => node.set_float_param_by_hash(normalized_hash, value),
            Self::StereoDelay(node) => node.set_float_param_by_hash(normalized_hash, value),
            Self::StereoChorus(node) => node.set_float_param_by_hash(normalized_hash, value),
            Self::StereoImager(node) => node.set_float_param_by_hash(normalized_hash, value),
            Self::Reverb(node) => node.set_float_param_by_hash(normalized_hash, value),
            Self::TapeDelay(node) => m7_fx_adapter::tape_delay_set_float(node, param_hash, value),
            Self::ChorusEnsemble(node) => {
                m7_fx_adapter::chorus_ensemble_set_float(node, param_hash, value)
            }
            Self::StereoFlanger(node) => m7_fx_adapter::flanger_set_float(node, param_hash, value),
            Self::MultiPhaser(node) => m7_fx_adapter::phaser_set_float(node, param_hash, value),
            Self::ReverbSuite(node) => {
                m7_fx_adapter::reverb_suite_set_float(node, param_hash, value)
            }
            Self::MultibandCompressor(node) => {
                m7_fx_adapter::multiband_comp_set_float(node, param_hash, value)
            }
            Self::TransientShaper(node) => {
                m7_fx_adapter::transient_shaper_set_float(node, param_hash, value)
            }
            Self::MidSideEq(node) => m7_fx_adapter::mid_side_eq_set_float(node, param_hash, value),
            Self::AnalogSaturator(node) => {
                m7_fx_adapter::analog_saturator_set_float(node, param_hash, value)
            }
            Self::LoFiBitcrusher(node) => {
                m7_fx_adapter::lofi_bitcrusher_set_float(node, param_hash, value)
            }
            Self::PitchCorrector(node) => {
                m7_fx_adapter::pitch_correct_set_float(node, param_hash, value)
            }
            Self::TapeConsoleStudio(node) => {
                tape_console_adapter::tape_console_set_float(node, param_hash, value)
            }
            Self::GranularMorph(node) => node.set_float_param_by_hash(param_hash, value),
            Self::SpectralDynamicsStudio(node) => {
                spectral_dynamics_adapter::spectral_dynamics_set_float(node, param_hash, value)
            }
            Self::MultiTapBbdMod(node) => node.set_float_param_by_hash(param_hash, value),
            Self::VocalPitchHarmonyStudio(node) => {
                vocal_pitch_harmony_adapter::vocal_pitch_harmony_set_float(node, param_hash, value)
            }
            Self::DrumTriggerStudio(node) => node.set_float_param_by_hash(param_hash, value),
            Self::DjStemStudio(node) => node.set_float_param_by_hash(param_hash, value),
            Self::MultibandSaturatorStudio(node) => {
                multiband_saturator_adapter::multiband_saturator_set_float(node, param_hash, value)
            }
            Self::ChannelVocoderStudio(node) => {
                channel_vocoder_studio_adapter::channel_vocoder_studio_set_float(
                    node, param_hash, value,
                )
            }
            Self::AnalogFilterbankStudio(node) => node.set_float_param_by_hash(param_hash, value),
            Self::ControlSurfaceTakeover(node) => node.set_float_param_by_hash(param_hash, value),
            Self::BroadcastLoudnessQc(node) => node.set_float_param_by_hash(param_hash, value),
            Self::SessionLaunchStudio(node) => node.set_float_param_by_hash(param_hash, value),
            Self::GuitarTabStudio(node) => node.set_float_param_by_hash(param_hash, value),
            Self::ControlRoomMonitor(node) => node.set_float_param_by_hash(param_hash, value),
            Self::SyncAudition(node) => node.set_float_param_by_hash(param_hash, value),
            Self::SpatialStudio(node) => node.set_float_param_by_hash(param_hash, value),
            Self::MultisampleBuilder(node) => node.set_float_param_by_hash(param_hash, value),
        }
    }

    pub fn set_enum_index_by_hash(&mut self, param_hash: u64, index: u16) -> bool {
        match self {
            Self::SynthFm4(node) => node.set_float_param_by_hash(param_hash, f64::from(index)),
            Self::GranularSynth(node) => node.set_float_param_by_hash(param_hash, f64::from(index)),
            Self::SynthPhysModel(node) => {
                node.set_float_param_by_hash(param_hash, f64::from(index))
            }
            Self::PhysicalModelStudio(node) => node.set_enum_index_by_hash(param_hash, index),
            Self::FmAdditiveStudio(node) => node.set_enum_index_by_hash(param_hash, index),
            Self::ElectricPianoStudio(node) => node.set_enum_index_by_hash(param_hash, index),
            Self::TonewheelOrganStudio(node) => node.set_enum_index_by_hash(param_hash, index),
            Self::AcousticDrumStudio(node) => node.set_enum_index_by_hash(param_hash, index),
            Self::ExpressionMapStudio(node) => node.set_enum_index_by_hash(param_hash, index),
            Self::FilmScoringCue(node) => node.set_enum_index_by_hash(param_hash, index),
            Self::MicrotonalTuningStudio(node) => {
                node.set_enum_index_by_hash(param_hash, usize::from(index))
            }
            Self::AdaptiveMusicStudio(node) => node.set_enum_index_by_hash(param_hash, index),
            Self::DrumDesigner(node) => node.set_float_param_by_hash(param_hash, f64::from(index)),
            Self::TapeDelay(node) => m7_fx_adapter::tape_delay_set_enum(node, param_hash, index),
            Self::ChorusEnsemble(node) => {
                m7_fx_adapter::chorus_ensemble_set_enum(node, param_hash, index)
            }
            Self::StereoFlanger(node) => m7_fx_adapter::flanger_set_enum(node, param_hash, index),
            Self::MultiPhaser(node) => m7_fx_adapter::phaser_set_enum(node, param_hash, index),
            Self::ReverbSuite(node) => {
                m7_fx_adapter::reverb_suite_set_enum(node, param_hash, index)
            }
            Self::MultibandCompressor(node) => {
                m7_fx_adapter::multiband_comp_set_enum(node, param_hash, index)
            }
            Self::AnalogSaturator(node) => {
                m7_fx_adapter::analog_saturator_set_enum(node, param_hash, index)
            }
            Self::PitchCorrector(node) => {
                m7_fx_adapter::pitch_correct_set_enum(node, param_hash, index)
            }
            Self::TapeConsoleStudio(node) => {
                tape_console_adapter::tape_console_set_enum(node, param_hash, index)
            }
            Self::GranularMorph(node) => node.set_enum_index_by_hash(param_hash, index),
            Self::SpectralDynamicsStudio(node) => {
                spectral_dynamics_adapter::spectral_dynamics_set_enum(node, param_hash, index)
            }
            Self::MultiTapBbdMod(node) => node.set_enum_index_by_hash(param_hash, index),
            Self::DrumTriggerStudio(node) => node.set_enum_index_by_hash(param_hash, index),
            Self::DjStemStudio(node) => node.set_enum_index_by_hash(param_hash, u32::from(index)),
            Self::MultibandSaturatorStudio(node) => {
                multiband_saturator_adapter::multiband_saturator_set_enum(node, param_hash, index)
            }
            Self::AnalogFilterbankStudio(node) => node.set_enum_index_by_hash(param_hash, index),
            Self::ControlSurfaceTakeover(node) => {
                node.set_enum_index_by_hash(param_hash, usize::from(index))
            }
            Self::BroadcastLoudnessQc(node) => node.set_enum_index_by_hash(param_hash, index),
            Self::SessionLaunchStudio(node) => node.set_enum_index_by_hash(param_hash, index),
            Self::GuitarTabStudio(node) => node.set_enum_index_by_hash(param_hash, index),
            Self::ControlRoomMonitor(node) => node.set_enum_index_by_hash(param_hash, index),
            Self::SyncAudition(node) => node.set_enum_index_by_hash(param_hash, index),
            Self::SpatialStudio(node) => node.set_enum_index_by_hash(param_hash, index),
            Self::MultisampleBuilder(node) => node.set_enum_index_by_hash(param_hash, index),
            _ => false,
        }
    }

    pub fn note_on(&mut self, pitch: u8, velocity: u8, source: NoteSource) {
        match self {
            Self::SynthPoly(node) => node.note_on(pitch, velocity, source),
            Self::SynthBass(node) => node.note_on(pitch, velocity, source),
            Self::DrumKit(node) => node.note_on(pitch, velocity, source),
            Self::SynthLead(node) => node.note_on(pitch, velocity, source),
            Self::SynthPad(node) => node.note_on(pitch, velocity, source),
            Self::SynthPluck(node) => node.note_on(pitch, velocity, source),
            Self::SynthWind(node) => node.note_on(pitch, velocity, source),
            Self::SynthWavetable(node) => node.note_on(pitch, velocity, source),
            Self::SynthFm4(node) => node.note_on(pitch, velocity, source),
            Self::GranularSynth(node) => node.note_on(pitch, velocity, source),
            Self::GranularMorph(node) => node.note_on(pitch, velocity, source),
            Self::SynthPhysModel(node) => node.note_on(pitch, velocity, source),
            Self::PhysicalModelStudio(node) => node.note_on(pitch, velocity),
            Self::FmAdditiveStudio(node) => node.note_on(pitch, velocity),
            Self::ElectricPianoStudio(node) => node.note_on(pitch, velocity),
            Self::TonewheelOrganStudio(node) => node.note_on(pitch, f64::from(velocity) / 127.0),
            Self::AcousticDrumStudio(node) => node.note_on(pitch, velocity),
            Self::ExpressionMapStudio(node) => node.note_on(pitch, velocity),
            Self::MicrotonalTuningStudio(node) => node.note_on(pitch, velocity),
            Self::MultisampleBuilder(node) => node.note_on(pitch, velocity),
            Self::DrumDesigner(node) => node.note_on(pitch, velocity, source),
            _ => {}
        }
    }

    pub fn note_off(&mut self, pitch: u8, source: NoteSource) {
        match self {
            Self::SynthPoly(node) => node.note_off(pitch, source),
            Self::SynthBass(node) => node.note_off(pitch, source),
            Self::SynthLead(node) => node.note_off(pitch, source),
            Self::SynthPad(node) => node.note_off(pitch, source),
            Self::SynthPluck(node) => node.note_off(pitch, source),
            Self::SynthWind(node) => node.note_off(pitch, source),
            Self::SynthWavetable(node) => node.note_off(pitch, source),
            Self::SynthFm4(node) => node.note_off(pitch, source),
            Self::GranularSynth(node) => node.note_off(pitch, source),
            Self::GranularMorph(node) => node.note_off(pitch, source),
            Self::SynthPhysModel(node) => node.note_off(pitch, source),
            Self::PhysicalModelStudio(node) => node.note_off(pitch),
            Self::FmAdditiveStudio(node) => node.note_off(pitch),
            Self::ElectricPianoStudio(node) => node.note_off(pitch),
            Self::TonewheelOrganStudio(node) => node.note_off(pitch),
            Self::AcousticDrumStudio(node) => node.note_off(pitch),
            Self::ExpressionMapStudio(node) => node.note_off(pitch),
            Self::MicrotonalTuningStudio(node) => node.note_off(pitch),
            Self::MultisampleBuilder(node) => node.note_off(pitch),
            Self::DrumDesigner(node) => node.note_off(pitch, source),
            _ => {}
        }
    }

    pub fn release_sequence_notes(&mut self) {
        match self {
            Self::SynthPoly(node) => node.release_sequence_notes(),
            Self::SynthBass(node) => node.release_sequence_notes(),
            Self::SynthLead(node) => node.release_sequence_notes(),
            Self::SynthPad(node) => node.release_sequence_notes(),
            Self::SynthPluck(node) => node.release_sequence_notes(),
            Self::SynthWind(node) => node.release_sequence_notes(),
            Self::SynthWavetable(node) => node.release_sequence_notes(),
            Self::SynthFm4(node) => node.release_sequence_notes(),
            Self::GranularSynth(node) => node.release_sequence_notes(),
            Self::GranularMorph(node) => node.release_sequence_notes(),
            Self::SynthPhysModel(node) => node.release_sequence_notes(),
            Self::DrumDesigner(node) => node.release_sequence_notes(),
            _ => {}
        }
    }

    pub fn all_notes_off(&mut self) {
        match self {
            Self::SynthPoly(node) => node.all_notes_off(),
            Self::SynthBass(node) => node.all_notes_off(),
            Self::DrumKit(node) => node.all_notes_off(),
            Self::SynthLead(node) => node.all_notes_off(),
            Self::SynthPad(node) => node.all_notes_off(),
            Self::SynthPluck(node) => node.all_notes_off(),
            Self::SynthWind(node) => node.all_notes_off(),
            Self::SynthWavetable(node) => node.all_notes_off(),
            Self::SynthFm4(node) => node.all_notes_off(),
            Self::GranularSynth(node) => node.all_notes_off(),
            Self::GranularMorph(node) => node.all_notes_off(),
            Self::SynthPhysModel(node) => node.all_notes_off(),
            Self::PhysicalModelStudio(node) => node.all_notes_off(),
            Self::FmAdditiveStudio(node) => node.all_notes_off(),
            Self::ElectricPianoStudio(node) => node.all_notes_off(),
            Self::TonewheelOrganStudio(node) => node.all_notes_off(),
            Self::AcousticDrumStudio(node) => node.all_notes_off(),
            Self::ExpressionMapStudio(node) => node.all_notes_off(),
            Self::MicrotonalTuningStudio(node) => node.all_notes_off(),
            Self::MultisampleBuilder(node) => node.all_notes_off(),
            Self::DrumDesigner(node) => node.all_notes_off(),
            _ => {}
        }
    }

    pub fn hard_fade(&mut self, fade_frames: usize) {
        match self {
            Self::SynthPoly(node) => node.hard_fade(fade_frames),
            Self::SynthBass(node) => node.hard_fade(fade_frames),
            Self::DrumKit(node) => node.hard_fade(fade_frames),
            Self::SynthLead(node) => node.hard_fade(fade_frames),
            Self::SynthPad(node) => node.hard_fade(fade_frames),
            Self::SynthPluck(node) => node.hard_fade(fade_frames),
            Self::SynthWind(node) => node.hard_fade(fade_frames),
            Self::SynthWavetable(node) => node.hard_fade(fade_frames),
            Self::SynthFm4(node) => node.hard_fade(fade_frames),
            Self::GranularSynth(node) => node.hard_fade(fade_frames),
            Self::SynthPhysModel(node) => node.hard_fade(fade_frames),
            Self::DrumDesigner(node) => node.hard_fade(fade_frames),
            _ => {}
        }
    }

    pub fn process_range(
        &mut self,
        in_l: &[f64; BLOCK_FRAMES],
        in_r: &[f64; BLOCK_FRAMES],
        out_l: &mut [f64; BLOCK_FRAMES],
        out_r: &mut [f64; BLOCK_FRAMES],
        range: std::ops::Range<usize>,
        bypass: bool,
    ) {
        let start = range.start;
        let end = range.end;
        if bypass {
            out_l[start..end].copy_from_slice(&in_l[start..end]);
            out_r[start..end].copy_from_slice(&in_r[start..end]);
            return;
        }
        match self {
            Self::Output { gain_smoother } => {
                for i in start..end {
                    let g = gain_smoother.next();
                    out_l[i] = in_l[i] * g;
                    out_r[i] = in_r[i] * g;
                }
            }
            Self::SynthPoly(node) => node.render_range(out_l, out_r, start, end),
            Self::SynthBass(node) => node.render_range(out_l, out_r, start, end),
            Self::DrumKit(node) => node.render_range(out_l, out_r, start, end),
            Self::SynthLead(node) => node.render_range(out_l, out_r, start, end),
            Self::SynthPad(node) => node.render_range(out_l, out_r, start, end),
            Self::SynthPluck(node) => node.render_range(out_l, out_r, start, end),
            Self::SynthWind(node) => node.render_range(out_l, out_r, start, end),
            Self::SynthWavetable(node) => node.render_range(out_l, out_r, start, end),
            Self::SynthFm4(node) => node.render_range(out_l, out_r, start, end),
            Self::GranularSynth(node) => node.render_range(out_l, out_r, start, end),
            Self::SynthPhysModel(node) => node.render_range(out_l, out_r, start, end),
            Self::PhysicalModelStudio(node) => node.process_range(out_l, out_r, start..end),
            Self::FmAdditiveStudio(node) => node.process_range(out_l, out_r, start..end),
            Self::ElectricPianoStudio(node) => node.process_range(out_l, out_r, start..end),
            Self::TonewheelOrganStudio(node) => node.process_range_f64(out_l, out_r, start..end),
            Self::AcousticDrumStudio(node) => node.process_range(out_l, out_r, start..end),
            Self::ExpressionMapStudio(node) => {
                node.process_range(in_l, in_r, out_l, out_r, start..end)
            }
            Self::FilmScoringCue(node) => {
                node.process_range(in_l, in_r, out_l, out_r, start, end);
            }
            Self::MicrotonalTuningStudio(node) => node.process_range(out_l, out_r, start..end),
            Self::MultisampleBuilder(node) => node.process_range(out_l, out_r, start..end),
            Self::AdaptiveMusicStudio(node) => {
                node.process_range(in_l, in_r, out_l, out_r, start..end)
            }
            Self::DrumDesigner(node) => node.render_range(out_l, out_r, start, end),
            Self::ParametricEq(node) => node.process_range(in_l, in_r, out_l, out_r, start, end),
            Self::SvfFilter(node) => node.process_range(in_l, in_r, out_l, out_r, start, end),
            Self::Compressor(node) => node.process_range(in_l, in_r, out_l, out_r, start, end),
            Self::SoftLimiter(node) => node.process_range(in_l, in_r, out_l, out_r, start, end),
            Self::StereoDelay(node) => node.process_range(in_l, in_r, out_l, out_r, start, end),
            Self::StereoChorus(node) => node.process_range(in_l, in_r, out_l, out_r, start, end),
            Self::StereoImager(node) => node.process_range(in_l, in_r, out_l, out_r, start, end),
            Self::Reverb(node) => node.process_range(in_l, in_r, out_l, out_r, start, end),
            Self::TapeDelay(node) => {
                m7_fx_adapter::process_sample_range(
                    in_l,
                    in_r,
                    out_l,
                    out_r,
                    start,
                    end,
                    |l, r| node.process_sample(l, r),
                );
            }
            Self::ChorusEnsemble(node) => {
                m7_fx_adapter::process_sample_range(
                    in_l,
                    in_r,
                    out_l,
                    out_r,
                    start,
                    end,
                    |l, r| node.process_sample(l, r),
                );
            }
            Self::StereoFlanger(node) => {
                m7_fx_adapter::process_sample_range(
                    in_l,
                    in_r,
                    out_l,
                    out_r,
                    start,
                    end,
                    |l, r| node.process_sample(l, r),
                );
            }
            Self::MultiPhaser(node) => {
                m7_fx_adapter::process_sample_range(
                    in_l,
                    in_r,
                    out_l,
                    out_r,
                    start,
                    end,
                    |l, r| node.process_sample(l, r),
                );
            }
            Self::ReverbSuite(node) => {
                m7_fx_adapter::process_sample_range(
                    in_l,
                    in_r,
                    out_l,
                    out_r,
                    start,
                    end,
                    |l, r| node.process_sample(l, r),
                );
            }
            Self::MultibandCompressor(node) => {
                m7_fx_adapter::process_sample_range(
                    in_l,
                    in_r,
                    out_l,
                    out_r,
                    start,
                    end,
                    |l, r| node.process_frame_f64(l, r),
                );
            }
            Self::TransientShaper(node) => {
                m7_fx_adapter::process_sample_range(
                    in_l,
                    in_r,
                    out_l,
                    out_r,
                    start,
                    end,
                    |l, r| node.process_frame_f64(l, r),
                );
            }
            Self::MidSideEq(node) => {
                m7_fx_adapter::process_sample_range(
                    in_l,
                    in_r,
                    out_l,
                    out_r,
                    start,
                    end,
                    |l, r| node.process_frame_f64(l, r),
                );
            }
            Self::AnalogSaturator(node) => {
                m7_fx_adapter::process_sample_range(
                    in_l,
                    in_r,
                    out_l,
                    out_r,
                    start,
                    end,
                    |l, r| node.process_frame_f64(l, r),
                );
            }
            Self::LoFiBitcrusher(node) => {
                m7_fx_adapter::process_sample_range(
                    in_l,
                    in_r,
                    out_l,
                    out_r,
                    start,
                    end,
                    |l, r| node.process_frame_f64(l, r),
                );
            }
            Self::PitchCorrector(node) => {
                out_l[start..end].copy_from_slice(&in_l[start..end]);
                out_r[start..end].copy_from_slice(&in_r[start..end]);
                node.process_block(&mut out_l[start..end], &mut out_r[start..end]);
            }
            Self::TapeConsoleStudio(node) => {
                let mut offset = start;
                let mut buf_l = [0.0_f32; crate::BLOCK_FRAMES];
                let mut buf_r = [0.0_f32; crate::BLOCK_FRAMES];
                while offset < end {
                    let chunk = (end - offset).min(crate::BLOCK_FRAMES);
                    for i in 0..chunk {
                        buf_l[i] = in_l[offset + i] as f32;
                        buf_r[i] = in_r[offset + i] as f32;
                    }
                    let _ = node.process_block_in_place(&mut buf_l[..chunk], &mut buf_r[..chunk]);
                    for i in 0..chunk {
                        out_l[offset + i] = f64::from(buf_l[i]);
                        out_r[offset + i] = f64::from(buf_r[i]);
                    }
                    offset += chunk;
                }
            }
            Self::GranularMorph(node) => {
                node.process_range(out_l, out_r, start..end);
            }
            Self::SpectralDynamicsStudio(node) => {
                let mut offset = start;
                let mut buf_l = [0.0_f32; crate::BLOCK_FRAMES];
                let mut buf_r = [0.0_f32; crate::BLOCK_FRAMES];
                while offset < end {
                    let chunk = (end - offset).min(crate::BLOCK_FRAMES);
                    for i in 0..chunk {
                        buf_l[i] = in_l[offset + i] as f32;
                        buf_r[i] = in_r[offset + i] as f32;
                    }
                    node.process_chunk_in_place(&mut buf_l[..chunk], &mut buf_r[..chunk]);
                    for i in 0..chunk {
                        out_l[offset + i] = f64::from(buf_l[i]);
                        out_r[offset + i] = f64::from(buf_r[i]);
                    }
                    offset += chunk;
                }
            }
            Self::MultiTapBbdMod(node) => {
                node.process_range(in_l, in_r, out_l, out_r, start, end);
            }
            Self::VocalPitchHarmonyStudio(node) => {
                let mut offset = start;
                let mut buf_l = [0.0_f32; crate::BLOCK_FRAMES];
                let mut buf_r = [0.0_f32; crate::BLOCK_FRAMES];
                while offset < end {
                    let chunk = (end - offset).min(crate::BLOCK_FRAMES);
                    for i in 0..chunk {
                        buf_l[i] = in_l[offset + i] as f32;
                        buf_r[i] = in_r[offset + i] as f32;
                    }
                    node.process_chunk_in_place(&mut buf_l[..chunk], &mut buf_r[..chunk]);
                    for i in 0..chunk {
                        out_l[offset + i] = f64::from(buf_l[i]);
                        out_r[offset + i] = f64::from(buf_r[i]);
                    }
                    offset += chunk;
                }
            }
            Self::DrumTriggerStudio(node) => {
                node.process_range(in_l, in_r, out_l, out_r, start, end);
            }
            Self::DjStemStudio(node) => {
                node.process_range(in_l, in_r, out_l, out_r, start, end);
            }
            Self::MultibandSaturatorStudio(node) => {
                let mut offset = start;
                let mut buf_l = [0.0_f32; crate::BLOCK_FRAMES];
                let mut buf_r = [0.0_f32; crate::BLOCK_FRAMES];
                while offset < end {
                    let chunk = (end - offset).min(crate::BLOCK_FRAMES);
                    for i in 0..chunk {
                        buf_l[i] = in_l[offset + i] as f32;
                        buf_r[i] = in_r[offset + i] as f32;
                    }
                    node.process_chunk_in_place(&mut buf_l[..chunk], &mut buf_r[..chunk]);
                    for i in 0..chunk {
                        out_l[offset + i] = f64::from(buf_l[i]);
                        out_r[offset + i] = f64::from(buf_r[i]);
                    }
                    offset += chunk;
                }
            }
            Self::ChannelVocoderStudio(node) => {
                let mut offset = start;
                let mut buf_l = [0.0_f32; crate::BLOCK_FRAMES];
                let mut buf_r = [0.0_f32; crate::BLOCK_FRAMES];
                while offset < end {
                    let chunk = (end - offset).min(crate::BLOCK_FRAMES);
                    for i in 0..chunk {
                        buf_l[i] = in_l[offset + i] as f32;
                        buf_r[i] = in_r[offset + i] as f32;
                    }
                    node.process_chunk_in_place(&mut buf_l[..chunk], &mut buf_r[..chunk]);
                    for i in 0..chunk {
                        out_l[offset + i] = f64::from(buf_l[i]);
                        out_r[offset + i] = f64::from(buf_r[i]);
                    }
                    offset += chunk;
                }
            }
            Self::AnalogFilterbankStudio(node) => {
                node.process_range(in_l, in_r, out_l, out_r, start, end);
            }
            Self::ControlSurfaceTakeover(node) => {
                node.process_range(in_l, in_r, out_l, out_r, start, end);
            }
            Self::BroadcastLoudnessQc(node) => {
                node.process_range(in_l, in_r, out_l, out_r, start, end);
            }
            Self::SessionLaunchStudio(node) => {
                node.process_range(in_l, in_r, out_l, out_r, start, end);
            }
            Self::GuitarTabStudio(node) => {
                node.process_range(in_l, in_r, out_l, out_r, start, end);
            }
            Self::ControlRoomMonitor(node) => {
                node.process_range(in_l, in_r, out_l, out_r, start, end);
            }
            Self::SyncAudition(node) => {
                node.process_range(in_l, in_r, out_l, out_r, start, end);
            }
            Self::SpatialStudio(node) => {
                node.process_range(in_l, in_r, out_l, out_r, start, end);
            }
        }
    }
}

pub fn midi_note_to_hz(pitch: u8) -> f64 {
    440.0 * 2.0_f64.powf((f64::from(pitch) - 69.0) / 12.0)
}

pub fn db_to_linear(db: f64) -> f64 {
    if db <= -96.0 {
        0.0
    } else {
        10.0_f64.powf(db / 20.0)
    }
}
