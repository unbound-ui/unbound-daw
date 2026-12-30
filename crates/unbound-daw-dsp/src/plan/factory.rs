use crate::acoustic_drum_kit_dsp::AcousticDrumDspParams;
use crate::adaptive_music_rt_dsp::CrossfadeCurveKind as AdaptiveCrossfadeCurveKind;
use crate::channel_vocoder_talkbox_dsp::DspVocoderParams;
use crate::expression_map_rt_dsp::{CrossfadeLaw, DynamicLayerConfig, ExpressionMapRtConfig};
use crate::film_cue_audio_dsp::{CueAudioConfig, LtcFrameRate, SignalRouting};
use crate::fx_delay_mod::{
    ChorusVoiceCount, DelayRoutingMode, DelaySyncMode, FeedbackPolarity, FlangerMode,
    InterpolationMode, MultiStagePhaser, MultiStagePhaserConfig, NoteDivision, PhaserStages,
    PingPongTapeDelay, PingPongTapeDelayConfig, StereoChorusConfig, StereoChorusEnsemble,
    StereoFlanger, StereoFlangerConfig,
};
use crate::fx_mastering_dynamics::{
    AnalogSaturator, AnalogSaturatorConfig, LoFiBitcrusher, LoFiBitcrusherConfig, MidSideEq,
    MidSideEqConfig, MsEqBandConfig, MsEqBandKind, MultibandBandConfig, MultibandCompressor,
    MultibandCompressorConfig, MultibandMode, OversamplingFactor, SaturationMode, TransientShaper,
    TransientShaperConfig,
};
use crate::fx_pitch_correct::{NoteRoot, PitchCorrectConfig, PitchCorrector, ScalePreset};
use crate::fx_reverb_suite::{
    ReverbAlgorithm, ReverbSuite, ReverbSuiteConfig, ReverbSuiteParams, ShimmerInterval,
};
use crate::granular_morph_dsp::{GrainWindowKind, GranularMorphDspConfig, GranularMorphParamBlock};
use crate::guitar_strum_articulation_dsp::{
    ArticulationModulatorParams, PickDirection, StrumHumanizeParams,
};
use crate::multiband_adaa_saturator_dsp::{
    DspAdaaOrder, DspCrossoverMode, DspSaturatorParams, DspTopology,
};
use crate::nodes::acoustic_drum_studio_adapter::AcousticDrumStudioNode;
use crate::nodes::adaptive_music_studio_adapter::AdaptiveMusicStudioNode;
use crate::nodes::analog_filterbank_studio::AnalogFilterbankStudioProcessor;
use crate::nodes::broadcast_loudness_qc::BroadcastLoudnessQcProcessor;
use crate::nodes::channel_vocoder_studio_adapter::{
    ChannelVocoderStudioNodeState, dsp_carrier_from_u8, dsp_mode_from_u8, dsp_sibilance_from_u8,
};
use crate::nodes::control_room_monitor::ControlRoomMonitorProcessor;
use crate::nodes::control_surface_takeover::ControlSurfaceTakeoverProcessor;
use crate::nodes::dj_stem_studio::DjStemStudioProcessor;
use crate::nodes::drum_designer::{DrumDesigner, DrumDesignerParams, DrumRoundRobinMode};
use crate::nodes::drum_trigger_studio_adapter::DrumTriggerStudioNode;
use crate::nodes::electric_piano_studio::ElectricPianoStudioProcessor;
use crate::nodes::expression_map_studio_adapter::ExpressionMapStudioNode;
use crate::nodes::film_scoring_cue_adapter::FilmScoringCueNode;
use crate::nodes::fm_additive_studio::FmAdditiveStudioProcessor;
use crate::nodes::fm_synth::{FmAlgorithm, SynthFm4, SynthFm4Params};
use crate::nodes::granular::{GranularParams, GranularSynth, GranularWindowKind};
use crate::nodes::granular_morph_adapter::GranularMorphNode;
use crate::nodes::guitar_tab_studio_adapter::GuitarTabStudioNode;
use crate::nodes::microtonal_tuning_studio::MicrotonalTuningStudioProcessor;
use crate::nodes::multiband_saturator_adapter::MultibandSaturatorNodeState;
use crate::nodes::multisample_builder::MultisampleBuilderProcessor;
use crate::nodes::multitap_bbd_mod_adapter::MultiTapBbdModNode;
use crate::nodes::phys_model::SynthPhysModel;
use crate::nodes::physical_model_studio::PhysicalModelStudioProcessor;
use crate::nodes::session_launch_studio::SessionLaunchStudioProcessor;
use crate::nodes::spatial_studio_adapter::SpatialStudioNode;
use crate::nodes::spectral_dynamics_adapter::SpectralDynamicsNodeState;
use crate::nodes::sync_audition::SyncAuditionProcessor;
use crate::nodes::tonewheel_organ_studio::TonewheelOrganStudioProcessor;
use crate::nodes::vocal_pitch_harmony_adapter::VocalPitchHarmonyNodeState;
use crate::nodes::wavetable::{
    FilterRouting, SynthWavetable, SynthWavetableParams, WarpMode, WavetableBankKind,
    WavetableFilterMode,
};
use crate::nodes::{
    Compressor, CompressorParams, DrumKit, DrumKitParams, NodeProcessor, ParametricEq,
    ParametricEqParams, Reverb, ReverbParams, SoftLimiter, SoftLimiterParams, StereoChorus,
    StereoChorusParams, StereoDelay, StereoDelayParams, StereoImager, StereoImagerParams,
    SvfFilter, SvfMode, SvfParams, SynthBass, SynthBassParams, SynthLead, SynthLeadParams,
    SynthPad, SynthPadParams, SynthPluck, SynthPluckParams, SynthPoly, SynthPolyParams, SynthWind,
    SynthWindParams, Waveform, db_to_linear,
};
use crate::smoother::{ParamSmoother, param_key_hash};
use crate::spectral_dynamics_dsp::{
    AuditionListenMode, ResonanceCharacterMode, SpectralDynamicsDspParams,
};
use crate::tape_console_dsp::{
    ConsoleTopology, TapeConsoleDspConfig, TapeConsoleStudioProcessor, TapeEqStandard, TapeFormula,
    TapeSpeedIps,
};
use crate::vocal_formant_psola_dsp::VocalFormantPsolaParams;
use crate::{
    DspError, NODE_KIND_DRUM_DESIGNER, NODE_KIND_DRUM_KIT, NODE_KIND_FX_ADAPTIVE_MUSIC_STUDIO,
    NODE_KIND_FX_ANALOG_FILTERBANK_STUDIO, NODE_KIND_FX_ANALOG_SATURATOR,
    NODE_KIND_FX_BROADCAST_LOUDNESS_QC, NODE_KIND_FX_CHANNEL_VOCODER_STUDIO,
    NODE_KIND_FX_CHORUS_ENSEMBLE, NODE_KIND_FX_COMPRESSOR, NODE_KIND_FX_CONTROL_ROOM_MONITOR,
    NODE_KIND_FX_CONTROL_SURFACE_TAKEOVER, NODE_KIND_FX_DJ_STEM_STUDIO,
    NODE_KIND_FX_DRUM_TRIGGER_STUDIO, NODE_KIND_FX_EXPRESSION_MAP_STUDIO,
    NODE_KIND_FX_FILM_SCORING_CUE, NODE_KIND_FX_GUITAR_TAB_STUDIO, NODE_KIND_FX_LOFI_BITCRUSHER,
    NODE_KIND_FX_MID_SIDE_EQ, NODE_KIND_FX_MULTI_PHASER, NODE_KIND_FX_MULTIBAND_COMP,
    NODE_KIND_FX_MULTIBAND_SATURATOR_STUDIO, NODE_KIND_FX_MULTITAP_BBD_MOD,
    NODE_KIND_FX_PARAMETRIC_EQ, NODE_KIND_FX_PITCH_CORRECT, NODE_KIND_FX_REVERB,
    NODE_KIND_FX_REVERB_SUITE, NODE_KIND_FX_SESSION_LAUNCH_STUDIO, NODE_KIND_FX_SOFT_LIMITER,
    NODE_KIND_FX_SPATIAL_STUDIO, NODE_KIND_FX_SPECTRAL_DYNAMICS_STUDIO, NODE_KIND_FX_STEREO_CHORUS,
    NODE_KIND_FX_STEREO_DELAY, NODE_KIND_FX_STEREO_FLANGER, NODE_KIND_FX_STEREO_IMAGER,
    NODE_KIND_FX_SVF_FILTER, NODE_KIND_FX_SYNC_AUDITION, NODE_KIND_FX_TAPE_CONSOLE_STUDIO,
    NODE_KIND_FX_TAPE_DELAY, NODE_KIND_FX_TRANSIENT_SHAPER,
    NODE_KIND_FX_VOCAL_PITCH_HARMONY_STUDIO, NODE_KIND_INST_MULTISAMPLE_BUILDER, NODE_KIND_OUTPUT,
    NODE_KIND_SYNTH_ACOUSTIC_DRUM_STUDIO, NODE_KIND_SYNTH_BASS,
    NODE_KIND_SYNTH_ELECTRIC_PIANO_STUDIO, NODE_KIND_SYNTH_FM_ADDITIVE_STUDIO, NODE_KIND_SYNTH_FM4,
    NODE_KIND_SYNTH_GRANULAR, NODE_KIND_SYNTH_GRANULAR_MORPH, NODE_KIND_SYNTH_LEAD,
    NODE_KIND_SYNTH_MICROTONAL_TUNING_STUDIO, NODE_KIND_SYNTH_PAD, NODE_KIND_SYNTH_PHYS_MODEL,
    NODE_KIND_SYNTH_PHYS_MODEL_STUDIO, NODE_KIND_SYNTH_PLUCK, NODE_KIND_SYNTH_POLY,
    NODE_KIND_SYNTH_TONEWHEEL_ORGAN_STUDIO, NODE_KIND_SYNTH_WAVETABLE, NODE_KIND_SYNTH_WIND,
    RenderSeed,
};
use unbound_daw_core::patch::{ParamKey, ParamValue, PatchNode};

fn param_float(node: &PatchNode, key: &str, default: f64) -> Result<f64, DspError> {
    let param_key = ParamKey::new(key)?;
    match node.params.get(&param_key) {
        None => Ok(default),
        Some(ParamValue::Float(v)) => Ok(v.get()),
        Some(_) => Err(DspError::InvalidParamValue {
            node_id: node.id,
            param: key.to_owned(),
        }),
    }
}

fn param_mix(node: &PatchNode, default: f64) -> Result<f64, DspError> {
    let mix_key = ParamKey::new("mix")?;
    if let Some(val) = node.params.get(&mix_key) {
        return match val {
            ParamValue::Float(v) => Ok(v.get()),
            _ => Err(DspError::InvalidParamValue {
                node_id: node.id,
                param: "mix".to_owned(),
            }),
        };
    }
    let dry_wet_key = ParamKey::new("dry_wet")?;
    if let Some(val) = node.params.get(&dry_wet_key) {
        return match val {
            ParamValue::Float(v) => Ok(v.get()),
            _ => Err(DspError::InvalidParamValue {
                node_id: node.id,
                param: "dry_wet".to_owned(),
            }),
        };
    }
    Ok(default)
}

fn param_bool(node: &PatchNode, key: &str, default: bool) -> Result<bool, DspError> {
    let param_key = ParamKey::new(key)?;
    match node.params.get(&param_key) {
        None => Ok(default),
        Some(ParamValue::Bool(v)) => Ok(*v),
        Some(_) => Err(DspError::InvalidParamValue {
            node_id: node.id,
            param: key.to_owned(),
        }),
    }
}

fn param_enum<'a>(node: &'a PatchNode, key: &str, default: &'a str) -> Result<&'a str, DspError> {
    let param_key = ParamKey::new(key)?;
    match node.params.get(&param_key) {
        None => Ok(default),
        Some(ParamValue::Enum(v)) => Ok(v.as_str()),
        Some(_) => Err(DspError::InvalidParamValue {
            node_id: node.id,
            param: key.to_owned(),
        }),
    }
}

fn parse_waveform(node: &PatchNode, default: &str) -> Result<Waveform, DspError> {
    match param_enum(node, "waveform", default)? {
        "sine" => Ok(Waveform::Sine),
        "saw" => Ok(Waveform::Saw),
        "square" => Ok(Waveform::Square),
        "triangle" => Ok(Waveform::Triangle),
        _ => Err(DspError::InvalidParamValue {
            node_id: node.id,
            param: "waveform".to_owned(),
        }),
    }
}

fn apply_float_and_bool_params(node: &PatchNode, processor: &mut NodeProcessor) {
    for (key, value) in &node.params {
        let hash = param_key_hash(key.as_str());
        match value {
            ParamValue::Float(v) => {
                let _ = processor.set_float_param_by_hash(hash, v.get());
            }
            ParamValue::Int(i) => {
                let _ = processor.set_float_param_by_hash(hash, *i as f64);
            }
            ParamValue::Bool(b) => {
                let _ = processor.set_float_param_by_hash(hash, if *b { 1.0 } else { 0.0 });
            }
            ParamValue::Enum(_) => {}
        }
    }
}

fn parse_wavetable_bank(s: &str) -> Option<WavetableBankKind> {
    WavetableBankKind::ALL
        .iter()
        .copied()
        .find(|bank| bank.as_str() == s)
}

fn parse_warp_mode(s: &str) -> Option<WarpMode> {
    WarpMode::from_name(s)
}

fn parse_wavetable_filter_mode(s: &str) -> Option<WavetableFilterMode> {
    match s {
        "bypass" => Some(WavetableFilterMode::Bypass),
        "lp12" => Some(WavetableFilterMode::Lp12),
        "lp24" => Some(WavetableFilterMode::Lp24),
        "hp12" => Some(WavetableFilterMode::Hp12),
        "bp12" => Some(WavetableFilterMode::Bp12),
        "notch" => Some(WavetableFilterMode::Notch),
        _ => None,
    }
}

fn parse_sync_mode(s: &str) -> Option<DelaySyncMode> {
    match s {
        "free_ms" => Some(DelaySyncMode::FreeMs),
        "whole" => Some(DelaySyncMode::TempoSync(NoteDivision::Whole)),
        "half" => Some(DelaySyncMode::TempoSync(NoteDivision::Half)),
        "quarter" => Some(DelaySyncMode::TempoSync(NoteDivision::Quarter)),
        "eighth" => Some(DelaySyncMode::TempoSync(NoteDivision::Eighth)),
        "sixteenth" => Some(DelaySyncMode::TempoSync(NoteDivision::Sixteenth)),
        "thirty_second" => Some(DelaySyncMode::TempoSync(NoteDivision::ThirtySecond)),
        "dotted_half" => Some(DelaySyncMode::TempoSync(NoteDivision::DottedHalf)),
        "dotted_quarter" => Some(DelaySyncMode::TempoSync(NoteDivision::DottedQuarter)),
        "dotted_eighth" => Some(DelaySyncMode::TempoSync(NoteDivision::DottedEighth)),
        "dotted_sixteenth" => Some(DelaySyncMode::TempoSync(NoteDivision::DottedSixteenth)),
        "triplet_half" => Some(DelaySyncMode::TempoSync(NoteDivision::TripletHalf)),
        "triplet_quarter" => Some(DelaySyncMode::TempoSync(NoteDivision::TripletQuarter)),
        "triplet_eighth" => Some(DelaySyncMode::TempoSync(NoteDivision::TripletEighth)),
        "triplet_sixteenth" => Some(DelaySyncMode::TempoSync(NoteDivision::TripletSixteenth)),
        _ => None,
    }
}

fn parse_note_root(s: &str) -> Option<NoteRoot> {
    match s {
        "c" => Some(NoteRoot::C),
        "cs" => Some(NoteRoot::Cs),
        "d" => Some(NoteRoot::D),
        "ds" => Some(NoteRoot::Ds),
        "e" => Some(NoteRoot::E),
        "f" => Some(NoteRoot::F),
        "fs" => Some(NoteRoot::Fs),
        "g" => Some(NoteRoot::G),
        "gs" => Some(NoteRoot::Gs),
        "a" => Some(NoteRoot::A),
        "as" => Some(NoteRoot::As),
        "b" => Some(NoteRoot::B),
        _ => None,
    }
}

fn parse_scale_preset(s: &str) -> Option<ScalePreset> {
    match s {
        "chromatic" => Some(ScalePreset::Chromatic),
        "major" => Some(ScalePreset::Major),
        "natural_minor" => Some(ScalePreset::NaturalMinor),
        "harmonic_minor" => Some(ScalePreset::HarmonicMinor),
        "pentatonic" => Some(ScalePreset::Pentatonic),
        "dorian" => Some(ScalePreset::Dorian),
        "mixolydian" => Some(ScalePreset::Mixolydian),
        _ => None,
    }
}

fn invalid_param(node: &PatchNode, param: &str) -> DspError {
    DspError::InvalidParamValue {
        node_id: node.id,
        param: param.to_owned(),
    }
}

#[inline(never)]
fn build_dj_stem_studio_node(
    node: &PatchNode,
    sample_rate_hz: f64,
) -> Result<NodeProcessor, DspError> {
    let mut processor =
        NodeProcessor::DjStemStudio(Box::new(DjStemStudioProcessor::new(sample_rate_hz)));
    apply_float_and_bool_params(node, &mut processor);
    Ok(processor)
}

pub(super) fn build_node_processor(
    node: &PatchNode,
    sample_rate_hz: f64,
    seed: RenderSeed,
    salt: u64,
) -> Result<NodeProcessor, DspError> {
    match node.kind.as_str() {
        NODE_KIND_OUTPUT => {
            let gain_db = param_float(node, "gain_db", 0.0)?;
            Ok(NodeProcessor::Output {
                gain_smoother: ParamSmoother::new(db_to_linear(gain_db), 8.0, sample_rate_hz),
            })
        }
        NODE_KIND_SYNTH_POLY => {
            let waveform = parse_waveform(node, "saw")?;
            let params = SynthPolyParams {
                waveform,
                attack_ms: param_float(node, "attack_ms", 8.0)?,
                decay_ms: param_float(node, "decay_ms", 180.0)?,
                sustain: param_float(node, "sustain", 0.65)?,
                release_ms: param_float(node, "release_ms", 160.0)?,
                detune_cents: param_float(node, "detune_cents", 8.0)?,
                gain: param_float(node, "gain", 1.0)?,
            };
            Ok(NodeProcessor::SynthPoly(Box::new(SynthPoly::new(
                params,
                sample_rate_hz,
            ))))
        }
        NODE_KIND_SYNTH_BASS => {
            let waveform = parse_waveform(node, "saw")?;
            let params = SynthBassParams {
                waveform,
                sub_mix: param_float(node, "sub_mix", 0.55)?,
                glide_ms: param_float(node, "glide_ms", 0.0)?,
                cutoff_hz: param_float(node, "cutoff_hz", 320.0)?,
                resonance: param_float(node, "resonance", 2.0)?,
                env_amount_hz: param_float(node, "env_amount_hz", 1_400.0)?,
                decay_ms: param_float(node, "decay_ms", 220.0)?,
                drive: param_float(node, "drive", 2.2)?,
                gain: param_float(node, "gain", 1.0)?,
            };
            Ok(NodeProcessor::SynthBass(Box::new(SynthBass::new(
                params,
                sample_rate_hz,
            ))))
        }
        NODE_KIND_DRUM_KIT => {
            let params = DrumKitParams {
                kick_decay_ms: param_float(node, "kick_decay_ms", 240.0)?,
                kick_pitch_hz: param_float(node, "kick_pitch_hz", 46.0)?,
                snare_tone: param_float(node, "snare_tone", 0.65)?,
                snare_decay_ms: param_float(node, "snare_decay_ms", 140.0)?,
                hat_decay_ms: param_float(node, "hat_decay_ms", 180.0)?,
                tom_tune_hz: param_float(node, "tom_tune_hz", 110.0)?,
                gain: param_float(node, "gain", 1.0)?,
            };
            Ok(NodeProcessor::DrumKit(Box::new(DrumKit::new(
                params,
                sample_rate_hz,
                seed,
                salt,
            ))))
        }
        NODE_KIND_SYNTH_LEAD => {
            let waveform = parse_waveform(node, "saw")?;
            let params = SynthLeadParams {
                waveform,
                osc_mix: param_float(node, "osc_mix", 0.5)?,
                detune_cents: param_float(node, "detune_cents", 12.0)?,
                pulse_width: param_float(node, "pulse_width", 0.5)?,
                glide_ms: param_float(node, "glide_ms", 25.0)?,
                vibrato_rate_hz: param_float(node, "vibrato_rate_hz", 5.5)?,
                vibrato_depth_cents: param_float(node, "vibrato_depth_cents", 8.0)?,
                cutoff_hz: param_float(node, "cutoff_hz", 2_800.0)?,
                resonance: param_float(node, "resonance", 1.6)?,
                filter_env_hz: param_float(node, "filter_env_hz", 2_400.0)?,
                attack_ms: param_float(node, "attack_ms", 6.0)?,
                decay_ms: param_float(node, "decay_ms", 220.0)?,
                sustain: param_float(node, "sustain", 0.7)?,
                release_ms: param_float(node, "release_ms", 140.0)?,
                drive: param_float(node, "drive", 1.8)?,
                gain: param_float(node, "gain", 0.9)?,
            };
            Ok(NodeProcessor::SynthLead(Box::new(SynthLead::new(
                params,
                sample_rate_hz,
            ))))
        }
        NODE_KIND_SYNTH_PAD => {
            let waveform = parse_waveform(node, "saw")?;
            let params = SynthPadParams {
                waveform,
                unison_spread_cents: param_float(node, "unison_spread_cents", 16.0)?,
                stereo_width: param_float(node, "stereo_width", 0.85)?,
                cutoff_hz: param_float(node, "cutoff_hz", 1_800.0)?,
                resonance: param_float(node, "resonance", 0.9)?,
                filter_lfo_rate_hz: param_float(node, "filter_lfo_rate_hz", 0.35)?,
                filter_lfo_depth_hz: param_float(node, "filter_lfo_depth_hz", 600.0)?,
                attack_ms: param_float(node, "attack_ms", 320.0)?,
                decay_ms: param_float(node, "decay_ms", 600.0)?,
                sustain: param_float(node, "sustain", 0.78)?,
                release_ms: param_float(node, "release_ms", 900.0)?,
                gain: param_float(node, "gain", 0.85)?,
            };
            Ok(NodeProcessor::SynthPad(Box::new(SynthPad::new(
                params,
                sample_rate_hz,
            ))))
        }
        NODE_KIND_SYNTH_PLUCK => {
            let params = SynthPluckParams {
                damping: param_float(node, "damping", 0.35)?,
                brightness: param_float(node, "brightness", 0.75)?,
                decay_factor: param_float(node, "decay_factor", 0.992)?,
                pick_position: param_float(node, "pick_position", 0.22)?,
                body_resonance: param_float(node, "body_resonance", 0.0)?,
                inharmonicity: param_float(node, "inharmonicity", 0.0)?,
                mute_amount: param_float(node, "mute_amount", 0.0)?,
                stereo_spread: param_float(node, "stereo_spread", 0.5)?,
                gain: param_float(node, "gain", 0.95)?,
            };
            Ok(NodeProcessor::SynthPluck(Box::new(SynthPluck::new(
                params,
                sample_rate_hz,
                seed,
                salt,
            ))))
        }
        NODE_KIND_SYNTH_WIND => {
            let params = SynthWindParams {
                breath_pressure: param_float(node, "breath_pressure", 0.75)?,
                reed_stiffness: param_float(node, "reed_stiffness", 0.45)?,
                blow_noise: param_float(node, "blow_noise", 0.12)?,
                bore_damping: param_float(node, "bore_damping", 0.35)?,
                attack_ms: param_float(node, "attack_ms", 45.0)?,
                release_ms: param_float(node, "release_ms", 160.0)?,
                vibrato_rate_hz: param_float(node, "vibrato_rate_hz", 5.0)?,
                vibrato_depth_cents: param_float(node, "vibrato_depth_cents", 10.0)?,
                gain: param_float(node, "gain", 0.85)?,
            };
            Ok(NodeProcessor::SynthWind(Box::new(SynthWind::new(
                params,
                sample_rate_hz,
                seed,
                salt,
            ))))
        }
        NODE_KIND_SYNTH_WAVETABLE => {
            let mut params = SynthWavetableParams::default();
            params.osc_a.bank =
                parse_wavetable_bank(param_enum(node, "osc_a_bank", "basic_analog")?)
                    .ok_or_else(|| invalid_param(node, "osc_a_bank"))?;
            params.osc_a.warp_mode = parse_warp_mode(param_enum(node, "osc_a_warp_mode", "none")?)
                .ok_or_else(|| invalid_param(node, "osc_a_warp_mode"))?;
            params.osc_b.bank =
                parse_wavetable_bank(param_enum(node, "osc_b_bank", "harmonic_series")?)
                    .ok_or_else(|| invalid_param(node, "osc_b_bank"))?;
            params.osc_b.warp_mode = parse_warp_mode(param_enum(node, "osc_b_warp_mode", "none")?)
                .ok_or_else(|| invalid_param(node, "osc_b_warp_mode"))?;
            params.filter_routing = match param_enum(node, "filter_routing", "serial")? {
                "serial" => FilterRouting::Serial,
                "parallel" => FilterRouting::Parallel,
                _ => return Err(invalid_param(node, "filter_routing")),
            };
            params.filter1_mode =
                parse_wavetable_filter_mode(param_enum(node, "filter1_mode", "lp24")?)
                    .ok_or_else(|| invalid_param(node, "filter1_mode"))?;
            params.filter2_mode =
                parse_wavetable_filter_mode(param_enum(node, "filter2_mode", "bypass")?)
                    .ok_or_else(|| invalid_param(node, "filter2_mode"))?;
            let mut processor = NodeProcessor::SynthWavetable(Box::new(SynthWavetable::new(
                params,
                sample_rate_hz,
                seed,
            )));
            apply_float_and_bool_params(node, &mut processor);
            Ok(processor)
        }
        NODE_KIND_SYNTH_FM4 => {
            let mut params = SynthFm4Params::default();
            if let Some(alg) = param_enum(node, "algorithm", "alg1")
                .ok()
                .and_then(|s| s.strip_prefix("alg"))
                .and_then(|n| n.parse::<usize>().ok())
                .and_then(|n| n.checked_sub(1))
                .and_then(FmAlgorithm::from_index)
            {
                params.algorithm = alg;
            }
            let mut processor = NodeProcessor::SynthFm4(Box::new(SynthFm4::with_seed(
                params,
                sample_rate_hz,
                seed,
            )));
            apply_float_and_bool_params(node, &mut processor);
            Ok(processor)
        }
        NODE_KIND_SYNTH_GRANULAR => {
            let window_kind = match param_enum(node, "window_kind", "hann")? {
                "hann" => GranularWindowKind::Hann,
                "tukey" => GranularWindowKind::Tukey,
                "gaussian" => GranularWindowKind::Gaussian,
                "triangle" => GranularWindowKind::Triangle,
                _ => return Err(invalid_param(node, "window_kind")),
            };
            let params = GranularParams {
                density_hz: param_float(node, "density_hz", 24.0)?,
                grain_size_ms: param_float(node, "grain_size_ms", 80.0)?,
                position: param_float(node, "position", 0.25)?,
                scan_speed: param_float(node, "scan_speed", 0.0)?,
                pitch_semitones: param_float(node, "pitch_semitones", 0.0)?,
                spray_pos: param_float(node, "spray_pos", 0.08)?,
                spray_pitch_cents: param_float(node, "spray_pitch_cents", 12.0)?,
                spray_pan: param_float(node, "spray_pan", 0.45)?,
                reverse_prob: param_float(node, "reverse_prob", 0.0)?,
                freeze: param_bool(node, "freeze", false)?,
                window_kind,
                attack_ms: param_float(node, "attack_ms", 40.0)?,
                decay_ms: param_float(node, "decay_ms", 200.0)?,
                sustain: param_float(node, "sustain", 0.85)?,
                release_ms: param_float(node, "release_ms", 260.0)?,
                stereo_width: param_float(node, "stereo_width", 0.85)?,
                gain: param_float(node, "gain", 0.85)?,
            };
            Ok(NodeProcessor::GranularSynth(Box::new(GranularSynth::new(
                params,
                sample_rate_hz,
                seed,
            ))))
        }
        NODE_KIND_SYNTH_PHYS_MODEL => Ok(NodeProcessor::SynthPhysModel(Box::new(
            SynthPhysModel::from_patch_params(&node.params, sample_rate_hz, seed, salt),
        ))),
        NODE_KIND_SYNTH_PHYS_MODEL_STUDIO => {
            let mut processor = NodeProcessor::PhysicalModelStudio(Box::new(
                PhysicalModelStudioProcessor::new(sample_rate_hz, seed),
            ));
            apply_float_and_bool_params(node, &mut processor);
            Ok(processor)
        }
        NODE_KIND_SYNTH_FM_ADDITIVE_STUDIO => {
            let mut processor = NodeProcessor::FmAdditiveStudio(Box::new(
                FmAdditiveStudioProcessor::new(sample_rate_hz, seed),
            ));
            apply_float_and_bool_params(node, &mut processor);
            Ok(processor)
        }
        NODE_KIND_SYNTH_ELECTRIC_PIANO_STUDIO => {
            let mut processor = NodeProcessor::ElectricPianoStudio(Box::new(
                ElectricPianoStudioProcessor::new(sample_rate_hz, seed),
            ));
            apply_float_and_bool_params(node, &mut processor);
            Ok(processor)
        }
        NODE_KIND_SYNTH_TONEWHEEL_ORGAN_STUDIO => {
            let mut processor = NodeProcessor::TonewheelOrganStudio(Box::new(
                TonewheelOrganStudioProcessor::new(sample_rate_hz),
            ));
            apply_float_and_bool_params(node, &mut processor);
            Ok(processor)
        }
        NODE_KIND_SYNTH_ACOUSTIC_DRUM_STUDIO => {
            build_acoustic_drum_studio_node(node, sample_rate_hz)
        }
        NODE_KIND_FX_GUITAR_TAB_STUDIO => build_guitar_tab_studio_node(node, sample_rate_hz),
        NODE_KIND_FX_EXPRESSION_MAP_STUDIO => {
            build_expression_map_studio_node(node, sample_rate_hz)
        }
        NODE_KIND_FX_FILM_SCORING_CUE => build_film_scoring_cue_node(node, sample_rate_hz),
        NODE_KIND_FX_ADAPTIVE_MUSIC_STUDIO => {
            build_adaptive_music_studio_node(node, sample_rate_hz)
        }
        NODE_KIND_FX_DJ_STEM_STUDIO => build_dj_stem_studio_node(node, sample_rate_hz),
        NODE_KIND_FX_ANALOG_FILTERBANK_STUDIO => {
            let mut processor = NodeProcessor::AnalogFilterbankStudio(Box::new(
                AnalogFilterbankStudioProcessor::new(sample_rate_hz),
            ));
            apply_float_and_bool_params(node, &mut processor);
            Ok(processor)
        }
        NODE_KIND_FX_CONTROL_SURFACE_TAKEOVER => {
            let mut processor = NodeProcessor::ControlSurfaceTakeover(
                ControlSurfaceTakeoverProcessor::new_boxed(sample_rate_hz),
            );
            apply_float_and_bool_params(node, &mut processor);
            Ok(processor)
        }
        NODE_KIND_FX_BROADCAST_LOUDNESS_QC => {
            let mut processor = NodeProcessor::BroadcastLoudnessQc(Box::new(
                BroadcastLoudnessQcProcessor::new(sample_rate_hz),
            ));
            apply_float_and_bool_params(node, &mut processor);
            Ok(processor)
        }
        NODE_KIND_FX_SESSION_LAUNCH_STUDIO => {
            let mut processor = NodeProcessor::SessionLaunchStudio(
                SessionLaunchStudioProcessor::new_boxed(sample_rate_hz),
            );
            apply_float_and_bool_params(node, &mut processor);
            Ok(processor)
        }
        NODE_KIND_SYNTH_MICROTONAL_TUNING_STUDIO => {
            let mut processor = NodeProcessor::MicrotonalTuningStudio(
                MicrotonalTuningStudioProcessor::new_boxed(sample_rate_hz),
            );
            apply_float_and_bool_params(node, &mut processor);
            Ok(processor)
        }
        NODE_KIND_INST_MULTISAMPLE_BUILDER => {
            let mut processor = NodeProcessor::MultisampleBuilder(
                MultisampleBuilderProcessor::new_boxed(sample_rate_hz, seed),
            );
            apply_float_and_bool_params(node, &mut processor);
            Ok(processor)
        }
        NODE_KIND_FX_CONTROL_ROOM_MONITOR => {
            let mut processor = NodeProcessor::ControlRoomMonitor(
                ControlRoomMonitorProcessor::new_boxed(sample_rate_hz),
            );
            apply_float_and_bool_params(node, &mut processor);
            Ok(processor)
        }
        NODE_KIND_FX_SYNC_AUDITION => {
            let mut processor =
                NodeProcessor::SyncAudition(SyncAuditionProcessor::new_boxed(sample_rate_hz));
            apply_float_and_bool_params(node, &mut processor);
            Ok(processor)
        }
        NODE_KIND_FX_SPATIAL_STUDIO => {
            let mut processor =
                NodeProcessor::SpatialStudio(SpatialStudioNode::new_boxed(sample_rate_hz));
            apply_float_and_bool_params(node, &mut processor);
            Ok(processor)
        }
        NODE_KIND_DRUM_DESIGNER => {
            let round_robin_mode = match param_enum(node, "round_robin_mode", "sequential")? {
                "sequential" => DrumRoundRobinMode::Sequential,
                "deterministic_random" => DrumRoundRobinMode::DeterministicRandom,
                "no_repeat" => DrumRoundRobinMode::NoRepeat,
                _ => return Err(invalid_param(node, "round_robin_mode")),
            };
            let params = DrumDesignerParams {
                round_robin_mode,
                ..DrumDesignerParams::default()
            };
            let mut processor = NodeProcessor::DrumDesigner(Box::new(DrumDesigner::new(
                params,
                sample_rate_hz,
                seed,
                salt,
            )));
            apply_float_and_bool_params(node, &mut processor);
            Ok(processor)
        }
        NODE_KIND_FX_PARAMETRIC_EQ => {
            let params = ParametricEqParams {
                low_freq_hz: param_float(node, "low_freq_hz", 100.0)?,
                low_gain_db: param_float(node, "low_gain_db", 0.0)?,
                mid_freq_hz: param_float(node, "mid_freq_hz", 1_000.0)?,
                mid_gain_db: param_float(node, "mid_gain_db", 0.0)?,
                mid_q: param_float(node, "mid_q", 1.0)?,
                high_freq_hz: param_float(node, "high_freq_hz", 8_000.0)?,
                high_gain_db: param_float(node, "high_gain_db", 0.0)?,
                output_gain_db: param_float(node, "output_gain_db", 0.0)?,
                mix: param_mix(node, 1.0)?,
            };
            Ok(NodeProcessor::ParametricEq(Box::new(ParametricEq::new(
                params,
                sample_rate_hz,
            ))))
        }
        NODE_KIND_FX_SVF_FILTER => {
            let mode = match param_enum(node, "mode", "lowpass")? {
                "lowpass" => SvfMode::Lowpass,
                "highpass" => SvfMode::Highpass,
                "bandpass" => SvfMode::Bandpass,
                "notch" => SvfMode::Notch,
                _ => return Err(invalid_param(node, "mode")),
            };
            let params = SvfParams {
                mode,
                cutoff_hz: param_float(node, "cutoff_hz", 4_000.0)?,
                q: param_float(node, "q", 0.707)?,
                mix: param_mix(node, 1.0)?,
            };
            Ok(NodeProcessor::SvfFilter(Box::new(SvfFilter::new(
                params,
                sample_rate_hz,
            ))))
        }
        NODE_KIND_FX_COMPRESSOR => {
            let params = CompressorParams {
                threshold_db: param_float(node, "threshold_db", -18.0)?,
                ratio: param_float(node, "ratio", 4.0)?,
                knee_db: param_float(node, "knee_db", 6.0)?,
                attack_ms: param_float(node, "attack_ms", 10.0)?,
                release_ms: param_float(node, "release_ms", 120.0)?,
                makeup_gain_db: param_float(node, "makeup_gain_db", 0.0)?,
                mix: param_mix(node, 1.0)?,
            };
            Ok(NodeProcessor::Compressor(Box::new(Compressor::new(
                params,
                sample_rate_hz,
            ))))
        }
        NODE_KIND_FX_SOFT_LIMITER => {
            let params = SoftLimiterParams {
                threshold_db: param_float(node, "threshold_db", -1.5)?,
                drive_db: param_float(node, "drive_db", 0.0)?,
                output_gain_db: param_float(node, "output_gain_db", 0.0)?,
            };
            Ok(NodeProcessor::SoftLimiter(Box::new(
                SoftLimiter::new_with_sample_rate(params, sample_rate_hz),
            )))
        }
        NODE_KIND_FX_STEREO_DELAY => {
            let params = StereoDelayParams {
                delay_l_ms: param_float(node, "delay_l_ms", 250.0)?,
                delay_r_ms: param_float(node, "delay_r_ms", 375.0)?,
                feedback: param_float(node, "feedback", 0.35)?,
                ping_pong: param_bool(node, "ping_pong", false)?,
                damping_hz: param_float(node, "damping_hz", 6_000.0)?,
                mix: param_mix(node, 0.25)?,
            };
            Ok(NodeProcessor::StereoDelay(Box::new(StereoDelay::new(
                params,
                sample_rate_hz,
            ))))
        }
        NODE_KIND_FX_STEREO_CHORUS => {
            let params = StereoChorusParams {
                rate_hz: param_float(node, "rate_hz", 0.8)?,
                depth_ms: param_float(node, "depth_ms", 4.0)?,
                delay_ms: param_float(node, "delay_ms", 10.0)?,
                feedback: param_float(node, "feedback", 0.15)?,
                stereo_width: param_float(node, "stereo_width", 1.0)?,
                mix: param_mix(node, 0.35)?,
            };
            Ok(NodeProcessor::StereoChorus(Box::new(StereoChorus::new(
                params,
                sample_rate_hz,
            ))))
        }
        NODE_KIND_FX_STEREO_IMAGER => {
            let params = StereoImagerParams {
                mono_bass_hz: param_float(node, "mono_bass_hz", 120.0)?,
                width: param_float(node, "width", 1.0)?,
                balance: param_float(node, "balance", 0.0)?,
                output_gain_db: param_float(node, "output_gain_db", 0.0)?,
            };
            Ok(NodeProcessor::StereoImager(Box::new(StereoImager::new(
                params,
                sample_rate_hz,
            ))))
        }
        NODE_KIND_FX_REVERB => {
            let params = ReverbParams {
                room_size: param_float(node, "room_size", 0.72)?,
                damping: param_float(node, "damping", 0.45)?,
                pre_delay_ms: param_float(node, "pre_delay_ms", 15.0)?,
                width: param_float(node, "width", 0.85)?,
                low_cut_hz: param_float(node, "low_cut_hz", 80.0)?,
                mix: param_mix(node, 0.25)?,
            };
            Ok(NodeProcessor::Reverb(Box::new(Reverb::new(
                params,
                sample_rate_hz,
            ))))
        }
        NODE_KIND_FX_TAPE_DELAY => {
            let sync_mode = parse_sync_mode(param_enum(node, "sync_mode", "free_ms")?)
                .ok_or_else(|| invalid_param(node, "sync_mode"))?;
            let routing_mode = match param_enum(node, "routing_mode", "ping_pong")? {
                "stereo" => DelayRoutingMode::Stereo,
                "ping_pong" => DelayRoutingMode::PingPong,
                _ => return Err(invalid_param(node, "routing_mode")),
            };
            let cfg = PingPongTapeDelayConfig {
                delay_time_ms: param_float(node, "delay_time_ms", 375.0)?,
                sync_mode,
                bpm: 120.0,
                routing_mode,
                interpolation: InterpolationMode::Hermite,
                feedback: param_float(node, "feedback", 0.42)?,
                tape_drive: param_float(node, "tape_drive", 0.25)?,
                tape_bias: param_float(node, "tape_bias", 0.0)?,
                wow_rate_hz: param_float(node, "wow_rate_hz", 0.65)?,
                wow_depth_ms: param_float(node, "wow_depth_ms", 0.6)?,
                flutter_rate_hz: param_float(node, "flutter_rate_hz", 7.2)?,
                flutter_depth_ms: param_float(node, "flutter_depth_ms", 0.15)?,
                low_cut_hz: param_float(node, "low_cut_hz", 120.0)?,
                high_cut_hz: param_float(node, "high_cut_hz", 6_500.0)?,
                dry_wet: param_mix(node, 0.35)?,
                smoothing_tau_ms: 8.0,
            };
            let delay = PingPongTapeDelay::new(cfg, sample_rate_hz)
                .map_err(|_| invalid_param(node, NODE_KIND_FX_TAPE_DELAY))?;
            Ok(NodeProcessor::TapeDelay(Box::new(delay)))
        }
        NODE_KIND_FX_CHORUS_ENSEMBLE => {
            let voices = match param_enum(node, "voice_count", "three")? {
                "two" => ChorusVoiceCount::Two,
                "three" => ChorusVoiceCount::Three,
                "four" => ChorusVoiceCount::Four,
                _ => return Err(invalid_param(node, "voice_count")),
            };
            let cfg = StereoChorusConfig {
                voices,
                rate_hz: param_float(node, "rate_hz", 0.75)?,
                depth_ms: param_float(node, "depth_ms", 3.2)?,
                base_delay_ms: param_float(node, "base_delay_ms", 11.0)?,
                stereo_spread: param_float(node, "stereo_spread", 0.85)?,
                feedback: param_float(node, "feedback", 0.12)?,
                high_pass_hz: param_float(node, "hpf_hz", 120.0)?,
                dry_wet: param_mix(node, 0.45)?,
                smoothing_tau_ms: 8.0,
            };
            let chorus = StereoChorusEnsemble::new(cfg, sample_rate_hz)
                .map_err(|_| invalid_param(node, NODE_KIND_FX_CHORUS_ENSEMBLE))?;
            Ok(NodeProcessor::ChorusEnsemble(Box::new(chorus)))
        }
        NODE_KIND_FX_STEREO_FLANGER => {
            let mode = match param_enum(node, "mode", "classic")? {
                "classic" => FlangerMode::Classic,
                "through_zero" => FlangerMode::ThroughZero,
                _ => return Err(invalid_param(node, "mode")),
            };
            let polarity = match param_enum(node, "feedback_polarity", "positive")? {
                "positive" => FeedbackPolarity::Positive,
                "negative" => FeedbackPolarity::Negative,
                _ => return Err(invalid_param(node, "feedback_polarity")),
            };
            let cfg = StereoFlangerConfig {
                mode,
                polarity,
                rate_hz: param_float(node, "rate_hz", 0.45)?,
                depth_ms: param_float(node, "depth_ms", 1.8)?,
                manual_delay_ms: param_float(node, "manual_ms", 2.5)?,
                feedback: param_float(node, "feedback", 0.45)?,
                stereo_phase_deg: param_float(node, "stereo_phase_deg", 90.0)?,
                dry_wet: param_mix(node, 0.5)?,
                smoothing_tau_ms: 8.0,
            };
            let flanger = StereoFlanger::new(cfg, sample_rate_hz)
                .map_err(|_| invalid_param(node, NODE_KIND_FX_STEREO_FLANGER))?;
            Ok(NodeProcessor::StereoFlanger(Box::new(flanger)))
        }
        NODE_KIND_FX_MULTI_PHASER => {
            let stages = match param_enum(node, "stages", "six")? {
                "four" => PhaserStages::Four,
                "six" => PhaserStages::Six,
                "eight" => PhaserStages::Eight,
                _ => return Err(invalid_param(node, "stages")),
            };
            let cfg = MultiStagePhaserConfig {
                stages,
                center_freq_hz: param_float(node, "center_hz", 900.0)?,
                rate_hz: param_float(node, "rate_hz", 0.5)?,
                depth: param_float(node, "depth", 0.7)?,
                feedback: param_float(node, "feedback", 0.45)?,
                stereo_phase_deg: param_float(node, "stereo_phase_deg", 90.0)?,
                dry_wet: param_mix(node, 0.5)?,
                smoothing_tau_ms: 8.0,
            };
            let phaser = MultiStagePhaser::new(cfg, sample_rate_hz)
                .map_err(|_| invalid_param(node, NODE_KIND_FX_MULTI_PHASER))?;
            Ok(NodeProcessor::MultiPhaser(Box::new(phaser)))
        }
        NODE_KIND_FX_REVERB_SUITE => {
            let algorithm = match param_enum(node, "algorithm", "hall")? {
                "plate" => ReverbAlgorithm::Plate,
                "hall" => ReverbAlgorithm::Hall,
                "room" => ReverbAlgorithm::Room,
                "shimmer" => ReverbAlgorithm::Shimmer,
                _ => return Err(invalid_param(node, "algorithm")),
            };
            let shimmer_interval = match param_enum(node, "shimmer_interval", "octave_up")? {
                "octave_up" => ShimmerInterval::OctaveUp,
                "fifth_up" => ShimmerInterval::FifthUp,
                _ => return Err(invalid_param(node, "shimmer_interval")),
            };
            let params = ReverbSuiteParams {
                algorithm,
                pre_delay_ms: param_float(node, "pre_delay_ms", 12.0)?,
                decay_seconds: param_float(node, "decay_seconds", 2.4)?,
                damping_hz: param_float(node, "damping_hz", 6_500.0)?,
                mod_rate_hz: param_float(node, "mod_rate_hz", 0.65)?,
                mod_depth: param_float(node, "mod_depth", 0.35)?,
                freeze: param_bool(node, "freeze", false)?,
                low_cut_hz: param_float(node, "low_cut_hz", 80.0)?,
                high_cut_hz: param_float(node, "high_cut_hz", 12_000.0)?,
                dry_wet: param_mix(node, 0.35)?,
                shimmer_interval,
                shimmer_mix: param_float(node, "shimmer_mix", 0.45)?,
                shimmer_feedback_lpf_hz: param_float(node, "shimmer_feedback_lpf_hz", 5_500.0)?,
            };
            let cfg = ReverbSuiteConfig {
                sample_rate_hz: sample_rate_hz.round().clamp(8_000.0, 384_000.0) as u32,
                smoothing_tau_ms: 8.0,
            };
            let suite = ReverbSuite::new(cfg, params)
                .map_err(|_| invalid_param(node, NODE_KIND_FX_REVERB_SUITE))?;
            Ok(NodeProcessor::ReverbSuite(Box::new(suite)))
        }
        NODE_KIND_FX_MULTIBAND_COMP => {
            let mode = match param_enum(node, "mode", "standard")? {
                "standard" => MultibandMode::Standard,
                "ott" => MultibandMode::Ott,
                _ => return Err(invalid_param(node, "mode")),
            };
            let mut bands = [MultibandBandConfig::default(); 3];
            for (idx, prefix) in ["low", "mid", "high"].into_iter().enumerate() {
                bands[idx] = MultibandBandConfig {
                    threshold_db: param_float(node, &format!("{prefix}_threshold_db"), -18.0)?,
                    ratio: param_float(node, &format!("{prefix}_ratio"), 3.0)?,
                    upward_threshold_db: param_float(
                        node,
                        &format!("{prefix}_upward_threshold_db"),
                        -36.0,
                    )?,
                    upward_ratio: param_float(node, &format!("{prefix}_upward_ratio"), 3.0)?,
                    max_upward_gain_db: 18.0,
                    attack_ms: param_float(node, &format!("{prefix}_attack_ms"), 10.0)?,
                    release_ms: param_float(node, &format!("{prefix}_release_ms"), 100.0)?,
                    knee_db: param_float(node, &format!("{prefix}_knee_db"), 6.0)?,
                    makeup_gain_db: param_float(node, &format!("{prefix}_makeup_gain_db"), 0.0)?,
                    bypass: param_bool(node, &format!("{prefix}_bypass"), false)?,
                };
            }
            let cfg = MultibandCompressorConfig {
                low_mid_hz: param_float(node, "low_mid_hz", 200.0)?,
                mid_high_hz: param_float(node, "mid_high_hz", 2_500.0)?,
                mode,
                ott_depth: param_float(node, "ott_depth", 0.5)?,
                bands,
                output_gain_db: param_float(node, "output_gain_db", 0.0)?,
                dry_wet: param_mix(node, 1.0)?,
                smoothing_tau_ms: 8.0,
            };
            let comp = MultibandCompressor::new(cfg, sample_rate_hz)
                .map_err(|_| invalid_param(node, NODE_KIND_FX_MULTIBAND_COMP))?;
            Ok(NodeProcessor::MultibandCompressor(Box::new(comp)))
        }
        NODE_KIND_FX_TRANSIENT_SHAPER => {
            let release_ms = param_float(node, "release_ms", 250.0)?;
            let cfg = TransientShaperConfig {
                attack_amount: param_float(node, "attack_amount", 0.0)?,
                sustain_amount: param_float(node, "sustain_amount", 0.0)?,
                fast_attack_ms: param_float(node, "fast_attack_ms", 1.0)?,
                fast_release_ms: (release_ms * 0.4).clamp(10.0, 500.0),
                slow_attack_ms: param_float(node, "slow_attack_ms", 40.0)?,
                slow_release_ms: release_ms,
                output_clip_protect: param_bool(node, "output_clip_protect", true)?,
                output_gain_db: param_float(node, "output_gain_db", 0.0)?,
                dry_wet: param_mix(node, 1.0)?,
                smoothing_tau_ms: 8.0,
            };
            let shaper = TransientShaper::new(cfg, sample_rate_hz)
                .map_err(|_| invalid_param(node, NODE_KIND_FX_TRANSIENT_SHAPER))?;
            Ok(NodeProcessor::TransientShaper(Box::new(shaper)))
        }
        NODE_KIND_FX_MID_SIDE_EQ => {
            let mut cfg = MidSideEqConfig {
                mid_gain_db: param_float(node, "mid_gain_db", 0.0)?,
                side_gain_db: param_float(node, "side_gain_db", 0.0)?,
                side_hpf_enabled: param_bool(node, "side_hpf_enabled", false)?,
                side_hpf_hz: param_float(node, "side_hpf_hz", 120.0)?,
                ..MidSideEqConfig::default()
            };
            cfg.mid_bands[0] = MsEqBandConfig {
                kind: MsEqBandKind::LowShelf,
                freq_hz: param_float(node, "mid_low_freq_hz", 120.0)?,
                q: 0.707,
                gain_db: param_float(node, "mid_low_gain_db", 0.0)?,
                enabled: true,
            };
            cfg.mid_bands[1] = MsEqBandConfig {
                kind: MsEqBandKind::HighShelf,
                freq_hz: param_float(node, "mid_high_freq_hz", 6_000.0)?,
                q: 0.707,
                gain_db: param_float(node, "mid_high_gain_db", 0.0)?,
                enabled: true,
            };
            cfg.side_bands[0] = MsEqBandConfig {
                kind: MsEqBandKind::HighShelf,
                freq_hz: param_float(node, "side_high_freq_hz", 8_000.0)?,
                q: 0.707,
                gain_db: param_float(node, "side_high_gain_db", 0.0)?,
                enabled: true,
            };
            cfg.output_gain_db = param_float(node, "output_gain_db", 0.0)?;
            cfg.dry_wet = param_mix(node, 1.0)?;
            let eq = MidSideEq::new(cfg, sample_rate_hz)
                .map_err(|_| invalid_param(node, NODE_KIND_FX_MID_SIDE_EQ))?;
            Ok(NodeProcessor::MidSideEq(Box::new(eq)))
        }
        NODE_KIND_FX_ANALOG_SATURATOR => {
            let mode = match param_enum(node, "mode", "tape")? {
                "tape" => SaturationMode::Tape,
                "tube" => SaturationMode::Tube,
                _ => return Err(invalid_param(node, "mode")),
            };
            let oversampling = match param_enum(node, "oversampling", "x2")? {
                "x1" => OversamplingFactor::X1,
                "x2" => OversamplingFactor::X2,
                "x4" => OversamplingFactor::X4,
                _ => return Err(invalid_param(node, "oversampling")),
            };
            let cfg = AnalogSaturatorConfig {
                mode,
                oversampling,
                drive_db: param_float(node, "drive_db", 6.0)?,
                bias: param_float(node, "bias", 0.0)?,
                tone: param_float(node, "tone", 0.0)?,
                auto_gain: param_bool(node, "auto_gain", true)?,
                output_gain_db: param_float(node, "output_gain_db", 0.0)?,
                dry_wet: param_mix(node, 1.0)?,
                smoothing_tau_ms: 8.0,
            };
            let sat = AnalogSaturator::new(cfg, sample_rate_hz)
                .map_err(|_| invalid_param(node, NODE_KIND_FX_ANALOG_SATURATOR))?;
            Ok(NodeProcessor::AnalogSaturator(Box::new(sat)))
        }
        NODE_KIND_FX_TAPE_CONSOLE_STUDIO => {
            let formula = match param_enum(node, "formula", "456")? {
                "456" => TapeFormula::Formula456,
                "900" => TapeFormula::Formula900,
                "gp9" => TapeFormula::FormulaGp9,
                "250" => TapeFormula::Formula250,
                _ => return Err(invalid_param(node, "formula")),
            };
            let speed = match param_enum(node, "speed", "15ips")? {
                "7.5ips" => TapeSpeedIps::Ips7_5,
                "15ips" => TapeSpeedIps::Ips15,
                "30ips" => TapeSpeedIps::Ips30,
                _ => return Err(invalid_param(node, "speed")),
            };
            let eq_standard = match param_enum(node, "eq_standard", "nab")? {
                "nab" => TapeEqStandard::Nab,
                "ccir" => TapeEqStandard::Ccir,
                "aes" => TapeEqStandard::Aes,
                _ => return Err(invalid_param(node, "eq_standard")),
            };
            let topology = match param_enum(node, "topology", "british_vca")? {
                "british_vca" => ConsoleTopology::BritishVca,
                "american_discrete" => ConsoleTopology::AmericanDiscrete,
                "tube_bus" => ConsoleTopology::TubeBus,
                _ => return Err(invalid_param(node, "topology")),
            };
            let cfg = TapeConsoleDspConfig {
                sample_rate_hz,
                seed,
                formula,
                speed,
                eq_standard,
                topology,
                input_drive_db: param_float(node, "input_drive_db", 0.0)?,
                output_trim_db: param_float(node, "output_trim_db", 0.0)?,
                bias_trim_db: param_float(node, "bias_trim_db", 0.0)?,
                head_gap_um: param_float(node, "head_gap_um", 3.0)?,
                head_bump_amount: param_float(node, "head_bump_amount", 1.0)?,
                wow_depth: param_float(node, "wow_depth", 0.15)?,
                flutter_depth: param_float(node, "flutter_depth", 0.10)?,
                noise_amount: param_float(node, "noise_amount", 0.15)?,
                console_drive_db: param_float(node, "console_drive_db", 0.0)?,
                crosstalk_amount: param_float(node, "crosstalk_amount", 0.25)?,
                dry_wet_mix: param_mix(node, 1.0)?,
                bypass: param_bool(node, "bypass", false)?,
                ..TapeConsoleDspConfig::default()
            };
            let processor = TapeConsoleStudioProcessor::new(cfg)
                .map_err(|_| invalid_param(node, NODE_KIND_FX_TAPE_CONSOLE_STUDIO))?;
            Ok(NodeProcessor::TapeConsoleStudio(Box::new(processor)))
        }
        NODE_KIND_SYNTH_GRANULAR_MORPH => {
            let window_kind = match param_enum(node, "window_kind", "hann")? {
                "hann" => GrainWindowKind::Hann,
                "tukey" => GrainWindowKind::Tukey,
                "blackman" => GrainWindowKind::Blackman,
                "gaussian" => GrainWindowKind::Gaussian,
                _ => return Err(invalid_param(node, "window_kind")),
            };
            let cfg = GranularMorphDspConfig {
                sample_rate: sample_rate_hz,
                seed,
                ..GranularMorphDspConfig::default()
            };
            let params = GranularMorphParamBlock {
                wavetable_pos: param_float(node, "wavetable_pos", 0.25)? as f32,
                density_hz: param_float(node, "density_hz", 24.0)? as f32,
                grain_size_ms: param_float(node, "grain_size_ms", 140.0)? as f32,
                position_spray: param_float(node, "position_spray", 0.08)? as f32,
                pitch_semitones: param_float(node, "pitch_semitones", 0.0)? as f32,
                pitch_spray_cents: param_float(node, "pitch_spray_cents", 6.0)? as f32,
                pan_spread: param_float(node, "pan_spread", 0.45)? as f32,
                reverse_prob: param_float(node, "reverse_prob", 0.0)? as f32,
                window_kind,
                window_shape: param_float(node, "window_shape", 0.5)? as f32,
                formant_enabled: param_bool(node, "formant_enabled", true)?,
                formant_shift_semitones: param_float(node, "formant_shift_semitones", 0.0)? as f32,
                formant_preserve_strength: param_float(node, "formant_preserve_strength", 0.85)?
                    as f32,
                energy_norm_strength: param_float(node, "energy_norm_strength", 1.0)? as f32,
                output_gain: param_float(node, "output_gain", 0.85)? as f32,
                ..GranularMorphParamBlock::default()
            };
            Ok(NodeProcessor::GranularMorph(Box::new(
                GranularMorphNode::new(cfg, params),
            )))
        }
        NODE_KIND_FX_SPECTRAL_DYNAMICS_STUDIO => build_spectral_dynamics_node(node, sample_rate_hz),
        NODE_KIND_FX_MULTITAP_BBD_MOD => build_multitap_bbd_mod_node(node, sample_rate_hz, seed),
        NODE_KIND_FX_VOCAL_PITCH_HARMONY_STUDIO => {
            build_vocal_pitch_harmony_node(node, sample_rate_hz, seed)
        }
        NODE_KIND_FX_DRUM_TRIGGER_STUDIO => {
            build_drum_trigger_studio_node(node, sample_rate_hz, seed)
        }
        NODE_KIND_FX_MULTIBAND_SATURATOR_STUDIO => {
            build_multiband_saturator_node(node, sample_rate_hz)
        }
        NODE_KIND_FX_CHANNEL_VOCODER_STUDIO => {
            build_channel_vocoder_studio_node(node, sample_rate_hz)
        }
        NODE_KIND_FX_LOFI_BITCRUSHER => {
            let cfg = LoFiBitcrusherConfig {
                bit_depth: param_float(node, "bit_depth", 12.0)?,
                dither_enabled: param_bool(node, "dither_enabled", true)?,
                downsample_factor: param_float(node, "downsample_factor", 1.0)?,
                vintage_lpf_enabled: param_bool(node, "vintage_lpf_enabled", false)?,
                vintage_lpf_hz: param_float(node, "lowpass_hz", 8_000.0)?,
                vintage_lpf_q: param_float(node, "lowpass_q", 0.707)?,
                output_gain_db: param_float(node, "output_gain_db", 0.0)?,
                dry_wet: param_mix(node, 1.0)?,
                smoothing_tau_ms: 8.0,
            };
            let lofi = LoFiBitcrusher::new(cfg, sample_rate_hz, seed)
                .map_err(|_| invalid_param(node, NODE_KIND_FX_LOFI_BITCRUSHER))?;
            Ok(NodeProcessor::LoFiBitcrusher(Box::new(lofi)))
        }
        NODE_KIND_FX_PITCH_CORRECT => {
            let root = parse_note_root(param_enum(node, "root", "c")?)
                .ok_or_else(|| invalid_param(node, "root"))?;
            let scale = parse_scale_preset(param_enum(node, "scale", "chromatic")?)
                .ok_or_else(|| invalid_param(node, "scale"))?;
            let mut cfg =
                PitchCorrectConfig::new(sample_rate_hz.round().clamp(8_000.0, 384_000.0) as u32);
            cfg.root = root;
            cfg.scale = scale;
            cfg.reference_a4_hz = param_float(node, "reference_a4_hz", 440.0)?;
            cfg.retune_speed_ms = param_float(node, "retune_speed_ms", 15.0)?;
            cfg.humanize = param_float(node, "humanize", 0.0)?;
            cfg.correction_amount = param_float(node, "correction_amount", 1.0)?;
            cfg.transpose_semitones = param_float(node, "transpose_semitones", 0.0)?;
            cfg.detune_cents = param_float(node, "detune_cents", 0.0)?;
            cfg.preserve_formants = param_bool(node, "preserve_formants", true)?;
            cfg.formant_shift_semitones = param_float(node, "formant_shift_semitones", 0.0)?;
            cfg.mix = param_mix(node, 1.0)?;
            let pitch = PitchCorrector::new(cfg)
                .map_err(|_| invalid_param(node, NODE_KIND_FX_PITCH_CORRECT))?;
            Ok(NodeProcessor::PitchCorrector(Box::new(pitch)))
        }
        other => Err(DspError::UnsupportedNodeKind(other.to_owned())),
    }
}

#[inline(never)]
fn build_spectral_dynamics_node(
    node: &PatchNode,
    sample_rate_hz: f64,
) -> Result<NodeProcessor, DspError> {
    let character = match param_enum(node, "resonance_character", "soft")? {
        "soft" => ResonanceCharacterMode::Soft,
        "hard" => ResonanceCharacterMode::Hard,
        _ => return Err(invalid_param(node, "resonance_character")),
    };
    let listen_mode = match param_enum(node, "listen_mode", "program")? {
        "program" => AuditionListenMode::Program,
        "resonance_delta" => AuditionListenMode::ResonanceDelta,
        "transient_delta" => AuditionListenMode::TransientDelta,
        "sustain_delta" => AuditionListenMode::SustainDelta,
        "external_sidechain" => AuditionListenMode::ExternalSidechain,
        _ => return Err(invalid_param(node, "listen_mode")),
    };
    let mut params = SpectralDynamicsDspParams {
        use_slot_b: param_bool(node, "use_slot_b", false)?,
        auto_gain_match: param_bool(node, "auto_gain_match", false)?,
        bypass: param_bool(node, "bypass", false)?,
        listen_mode,
        ..SpectralDynamicsDspParams::default()
    };
    let slot = &mut params.slot_a;
    slot.resonance.enabled = param_bool(node, "resonance_enabled", false)?;
    slot.resonance.character = character;
    slot.resonance.depth = param_float(node, "resonance_depth", 3.0)?;
    slot.resonance.sharpness = param_float(node, "resonance_sharpness", 5.0)?;
    slot.resonance.selectivity = param_float(node, "resonance_selectivity", 3.0)?;
    slot.resonance.wet_mix = param_float(node, "resonance_wet_mix", 1.0)?;
    slot.transient.enabled = param_bool(node, "transient_enabled", false)?;
    slot.transient.wet_mix = param_float(node, "transient_wet_mix", 1.0)?;
    slot.transient.bands[0].transient_gain_db = param_float(node, "low_transient_db", 0.0)?;
    slot.transient.bands[0].sustain_gain_db = param_float(node, "low_sustain_db", 0.0)?;
    slot.transient.bands[1].transient_gain_db = param_float(node, "mid_transient_db", 0.0)?;
    slot.transient.bands[3].transient_gain_db = param_float(node, "high_transient_db", 0.0)?;
    slot.output_trim_db = param_float(node, "output_trim_db", 0.0)?;
    params.slot_b = params.slot_a;
    let state = SpectralDynamicsNodeState::new(sample_rate_hz, params)
        .map_err(|_| invalid_param(node, NODE_KIND_FX_SPECTRAL_DYNAMICS_STUDIO))?;
    Ok(NodeProcessor::SpectralDynamicsStudio(Box::new(state)))
}

#[inline(never)]
fn build_multitap_bbd_mod_node(
    node: &PatchNode,
    sample_rate_hz: f64,
    seed: RenderSeed,
) -> Result<NodeProcessor, DspError> {
    let sr = sample_rate_hz.round().clamp(8_000.0, 384_000.0) as u32;
    let mut inner = MultiTapBbdModNode::new(sr, seed)
        .map_err(|_| invalid_param(node, NODE_KIND_FX_MULTITAP_BBD_MOD))?;
    let color_idx = match param_enum(node, "color_mode", "analog_tape")? {
        "clean_digital" => 0,
        "vintage_bbd" => 1,
        "analog_tape" => 2,
        "tube_drive" => 3,
        _ => return Err(invalid_param(node, "color_mode")),
    };
    let _ = inner.set_enum_index_by_hash(param_key_hash("color_mode"), color_idx);
    let bbd_idx = match param_enum(node, "bbd_stages", "2048")? {
        "512" => 0,
        "1024" => 1,
        "2048" => 2,
        "4096" => 3,
        _ => return Err(invalid_param(node, "bbd_stages")),
    };
    let _ = inner.set_enum_index_by_hash(param_key_hash("bbd_stages"), bbd_idx);
    let fb_idx = match param_enum(node, "feedback_topology", "ping_pong")? {
        "parallel_sum" => 0,
        "serial_cascade" => 1,
        "ping_pong" => 2,
        "cross_coupled" => 3,
        _ => return Err(invalid_param(node, "feedback_topology")),
    };
    let _ = inner.set_enum_index_by_hash(param_key_hash("feedback_topology"), fb_idx);
    let mod1_kind = match param_enum(node, "mod1_kind", "bbd_chorus")? {
        "bbd_chorus" => 0,
        "tzf_flanger" => 1,
        "allpass_phaser" => 2,
        "rotary_speaker" => 3,
        "freq_shifter" => 4,
        _ => return Err(invalid_param(node, "mod1_kind")),
    };
    let _ = inner.set_enum_index_by_hash(param_key_hash("mod1_kind"), mod1_kind);
    let mod1_ins = match param_enum(node, "mod1_insertion", "post_delay")? {
        "pre_delay" => 0,
        "in_feedback_loop" => 1,
        "post_delay" => 2,
        _ => return Err(invalid_param(node, "mod1_insertion")),
    };
    let _ = inner.set_enum_index_by_hash(param_key_hash("mod1_insertion"), mod1_ins);
    let mod2_kind = match param_enum(node, "mod2_kind", "allpass_phaser")? {
        "bbd_chorus" => 0,
        "tzf_flanger" => 1,
        "allpass_phaser" => 2,
        "rotary_speaker" => 3,
        "freq_shifter" => 4,
        _ => return Err(invalid_param(node, "mod2_kind")),
    };
    let _ = inner.set_enum_index_by_hash(param_key_hash("mod2_kind"), mod2_kind);
    let mod2_ins = match param_enum(node, "mod2_insertion", "in_feedback_loop")? {
        "pre_delay" => 0,
        "in_feedback_loop" => 1,
        "post_delay" => 2,
        _ => return Err(invalid_param(node, "mod2_insertion")),
    };
    let _ = inner.set_enum_index_by_hash(param_key_hash("mod2_insertion"), mod2_ins);
    let mut processor = NodeProcessor::MultiTapBbdMod(Box::new(inner));
    apply_float_and_bool_params(node, &mut processor);
    Ok(processor)
}

#[inline(never)]
fn build_vocal_pitch_harmony_node(
    node: &PatchNode,
    sample_rate_hz: f64,
    seed: RenderSeed,
) -> Result<NodeProcessor, DspError> {
    let mut params = VocalFormantPsolaParams {
        lead_pitch_shift_cents: param_float(node, "lead_pitch_shift_cents", 0.0)? as f32,
        lead_formant_shift_cents: param_float(node, "lead_formant_shift_cents", 0.0)? as f32,
        formant_preserve_amount: param_float(node, "formant_preserve_amount", 1.0)? as f32,
        unvoiced_passthrough_amount: param_float(node, "unvoiced_passthrough_amount", 0.85)? as f32,
        sibilance_zcr_threshold: param_float(node, "sibilance_zcr_threshold", 0.16)? as f32,
        sibilance_hfr_threshold: param_float(node, "sibilance_hfr_threshold", 0.32)? as f32,
        lead_gain_linear: param_float(node, "lead_gain_linear", 1.0)? as f32,
        dry_wet: param_mix(node, 1.0)? as f32,
        ..VocalFormantPsolaParams::default()
    };
    params.voices[0].enabled = param_bool(node, "voice1_enabled", false)?;
    params.voices[0].pitch_shift_cents = param_float(node, "voice1_pitch_cents", 400.0)? as f32;
    params.voices[0].formant_shift_cents = param_float(node, "voice1_formant_cents", 80.0)? as f32;
    params.voices[0].gain_linear = param_float(node, "voice1_gain_linear", 0.5)? as f32;
    params.voices[0].pan = param_float(node, "voice1_pan", -0.4)? as f32;
    params.voices[1].enabled = param_bool(node, "voice2_enabled", false)?;
    params.voices[1].pitch_shift_cents = param_float(node, "voice2_pitch_cents", 700.0)? as f32;
    params.voices[2].enabled = param_bool(node, "voice3_enabled", false)?;
    params.voices[2].pitch_shift_cents = param_float(node, "voice3_pitch_cents", -500.0)? as f32;
    params.voices[3].enabled = param_bool(node, "voice4_enabled", false)?;
    params.voices[3].pitch_shift_cents = param_float(node, "voice4_pitch_cents", -1200.0)? as f32;
    let choir_bypass = param_bool(node, "choir_bypass", true)?;
    let mut choir_config = crate::vocal_harmony_engine_dsp::VocalHarmonyConfig::default();
    choir_config.humanize.seed = seed;
    choir_config.dry_mix = param_float(node, "choir_dry_mix", 0.85)?;
    choir_config.wet_mix = param_float(node, "choir_wet_mix", 0.75)?;
    choir_config.breath_protection.enabled = param_bool(node, "choir_breath_protect", true)?;
    let bypass = param_bool(node, "bypass", false)?;
    let state = VocalPitchHarmonyNodeState::new_with_choir(
        sample_rate_hz,
        seed,
        params,
        choir_config,
        bypass,
        choir_bypass,
    );
    Ok(NodeProcessor::VocalPitchHarmonyStudio(Box::new(state)))
}

#[inline(never)]
fn build_drum_trigger_studio_node(
    node: &PatchNode,
    sample_rate_hz: f64,
    seed: RenderSeed,
) -> Result<NodeProcessor, DspError> {
    let mut inner = DrumTriggerStudioNode::new(sample_rate_hz, seed)
        .map_err(|_| invalid_param(node, NODE_KIND_FX_DRUM_TRIGGER_STUDIO))?;
    let phase_idx = match param_enum(node, "phase_align_mode", "auto_cross_corr")? {
        "auto_cross_corr" => 0,
        "manual_samples" => 1,
        "disabled" => 2,
        _ => return Err(invalid_param(node, "phase_align_mode")),
    };
    let _ = inner.set_enum_index_by_hash(param_key_hash("phase_align_mode"), phase_idx);
    let mut processor = NodeProcessor::DrumTriggerStudio(Box::new(inner));
    apply_float_and_bool_params(node, &mut processor);
    Ok(processor)
}

fn build_multiband_saturator_node(
    node: &PatchNode,
    sample_rate_hz: f64,
) -> Result<NodeProcessor, DspError> {
    let crossover_mode = match param_enum(node, "crossover_mode", "minimum_phase_lr4")? {
        "minimum_phase_lr4" => DspCrossoverMode::MinimumPhaseLr4,
        "linear_phase_fir_lr4" => DspCrossoverMode::LinearPhaseFirLr4,
        _ => return Err(invalid_param(node, "crossover_mode")),
    };
    let band_topology = match param_enum(node, "band_topology", "triode")? {
        "triode" => DspTopology::Triode,
        "pentode" => DspTopology::Pentode,
        "jfet" => DspTopology::Jfet,
        "transformer" => DspTopology::Transformer,
        "wavefolder" => DspTopology::Wavefolder,
        "bitcrusher" => DspTopology::Bitcrusher,
        _ => return Err(invalid_param(node, "band_topology")),
    };
    let band_adaa_order = match param_enum(node, "band_adaa_order", "second_order")? {
        "off" => DspAdaaOrder::Off,
        "first_order" => DspAdaaOrder::FirstOrder,
        "second_order" => DspAdaaOrder::SecondOrder,
        _ => return Err(invalid_param(node, "band_adaa_order")),
    };
    let mut params = DspSaturatorParams {
        split_hz: [
            param_float(node, "split_low_hz", 160.0)? as f32,
            param_float(node, "split_mid_hz", 1_200.0)? as f32,
            param_float(node, "split_high_hz", 5_600.0)? as f32,
        ],
        crossover_mode,
        auto_level_compensation: param_bool(node, "auto_level_compensation", false)?,
        input_trim_db: param_float(node, "input_trim_db", 0.0)? as f32,
        output_trim_db: param_float(node, "output_trim_db", 0.0)? as f32,
        global_mix: param_float(node, "global_mix", 1.0)? as f32,
        selected_band: param_float(node, "selected_band", 0.0)?
            .round()
            .clamp(0.0, 3.0) as u8,
        ..DspSaturatorParams::default()
    };
    let band_idx = usize::from(params.selected_band).min(3);
    let band = &mut params.bands[band_idx];
    band.topology = band_topology;
    band.adaa_order = band_adaa_order;
    band.drive_db = param_float(node, "band_drive_db", 0.0)? as f32;
    band.bias_dc = param_float(node, "band_bias_dc", 0.0)? as f32;
    band.dynamics_depth = param_float(node, "band_dynamics_depth", 0.0)? as f32;
    band.ms_ratio = param_float(node, "band_ms_ratio", 0.0)? as f32;
    band.band_mix = param_float(node, "band_mix", 1.0)? as f32;
    band.output_trim_db = param_float(node, "band_output_trim_db", 0.0)? as f32;
    band.solo = param_bool(node, "band_solo", false)?;
    band.mute = param_bool(node, "band_mute", false)?;
    band.bypass = param_bool(node, "band_bypass", false)?;
    let bypass = param_bool(node, "bypass", false)?;
    let state = MultibandSaturatorNodeState::new(sample_rate_hz, params, bypass);
    Ok(NodeProcessor::MultibandSaturatorStudio(Box::new(state)))
}

#[inline(never)]
fn build_channel_vocoder_studio_node(
    node: &PatchNode,
    sample_rate_hz: f64,
) -> Result<NodeProcessor, DspError> {
    let params = DspVocoderParams {
        mode: dsp_mode_from_u8(
            param_float(node, "engine_mode", 1.0)?
                .round()
                .clamp(0.0, 3.0) as u8,
        ),
        active_bands: param_float(node, "active_bands", 16.0)?
            .round()
            .clamp(8.0, 32.0) as usize,
        scale_mode: param_float(node, "scale_mode", 2.0)?
            .round()
            .clamp(0.0, 2.0) as u8,
        min_hz: param_float(node, "min_hz", 80.0)?.clamp(40.0, 500.0) as f32,
        max_hz: param_float(node, "max_hz", 12_000.0)?.clamp(2000.0, 16_000.0) as f32,
        env_attack_ms: param_float(node, "env_attack_ms", 8.0)?.clamp(0.5, 80.0) as f32,
        env_release_ms: param_float(node, "env_release_ms", 60.0)?.clamp(5.0, 400.0) as f32,
        formant_shift_semitones: param_float(node, "formant_shift_semitones", 0.0)?
            .clamp(-12.0, 12.0) as f32,
        bandwidth_scale: param_float(node, "bandwidth_scale", 1.0)?.clamp(0.25, 2.0) as f32,
        freeze_enabled: param_bool(node, "freeze_enabled", false)?,
        lpc_order: param_float(node, "lpc_order", 12.0)?
            .round()
            .clamp(8.0, 16.0) as usize,
        sibilance_mode: dsp_sibilance_from_u8(
            param_float(node, "sibilance_mode", 1.0)?
                .round()
                .clamp(0.0, 2.0) as u8,
        ),
        sibilance_sensitivity: param_float(node, "sibilance_sensitivity", 0.5)?.clamp(0.0, 1.0)
            as f32,
        sibilance_level_linear: param_float(node, "sibilance_level_linear", 0.35)?.clamp(0.0, 2.0)
            as f32,
        carrier_source: dsp_carrier_from_u8(
            param_float(node, "carrier_source", 0.0)?
                .round()
                .clamp(0.0, 4.0) as u8,
        ),
        carrier_octave_shift: param_float(node, "carrier_octave_shift", 0.0)?
            .round()
            .clamp(-2.0, 2.0) as i8,
        carrier_detune_cents: param_float(node, "carrier_detune_cents", 12.0)?.clamp(0.0, 50.0)
            as f32,
        carrier_pulse_width: param_float(node, "carrier_pulse_width", 0.5)?.clamp(0.05, 0.95)
            as f32,
        carrier_stereo_spread: param_float(node, "carrier_stereo_spread", 0.5)?.clamp(0.0, 1.0)
            as f32,
        carrier_chord_hold: param_bool(node, "carrier_chord_hold", false)?,
        carrier_level_linear: param_float(node, "carrier_level_linear", 0.8)?.clamp(0.0, 2.0)
            as f32,
        dry_wet_mix: param_mix(node, 1.0)? as f32,
        output_trim_linear: param_float(node, "output_trim_linear", 1.0)?.clamp(0.0, 2.0) as f32,
        ..DspVocoderParams::default()
    };
    let bypass = param_bool(node, "bypass", false)?;
    let state = ChannelVocoderStudioNodeState::new(sample_rate_hz, params, bypass);
    Ok(NodeProcessor::ChannelVocoderStudio(Box::new(state)))
}

#[inline(never)]
fn build_acoustic_drum_studio_node(
    node: &PatchNode,
    sample_rate_hz: f64,
) -> Result<NodeProcessor, DspError> {
    let shell_material_index = match param_enum(node, "shell_material", "maple")? {
        "maple" => 0,
        "birch" => 1,
        "mahogany" => 2,
        "brass" => 3,
        "steel" => 4,
        _ => return Err(invalid_param(node, "shell_material")),
    };
    let room_profile_index = match param_enum(node, "room_profile", "wood_studio")? {
        "dry_booth" => 0,
        "wood_studio" => 1,
        "stone_live_room" => 2,
        "concert_hall" => 3,
        _ => return Err(invalid_param(node, "room_profile")),
    };
    let mut params = AcousticDrumDspParams::default();
    let selected_piece = param_float(node, "selected_piece", 1.0)?
        .round()
        .clamp(0.0, 7.0) as usize;
    params.pieces[selected_piece].shell_material_index = shell_material_index;
    params.pieces[selected_piece].tuning_hz = param_float(node, "tuning_hz", 185.0)? as f32;
    params.pieces[selected_piece].damping = param_float(node, "damping", 0.35)? as f32;
    params.pieces[selected_piece].strike_radius = param_float(node, "strike_radius", 0.20)? as f32;
    params.pieces[1].snare_wire_tension = param_float(node, "snare_wire_tension", 0.65)? as f32;
    params.pieces[1].snare_sympathetic_gain =
        param_float(node, "snare_sympathetic_gain", 0.35)? as f32;
    params.pieces[2].hihat_openness = param_float(node, "hihat_openness", 0.15)? as f32;
    params.overhead_height_m = param_float(node, "overhead_height_m", 2.1)? as f32;
    params.overhead_spread_m = param_float(node, "overhead_spread_m", 1.4)? as f32;
    params.room_distance_m = param_float(node, "room_distance_m", 4.0)? as f32;
    params.room_width_m = param_float(node, "room_width_m", 3.2)? as f32;
    params.room_profile_index = room_profile_index;
    params.room_decay_s = param_float(node, "room_decay_s", 0.85)? as f32;
    params.global_bleed_scale = param_float(node, "global_bleed_scale", 0.65)? as f32;
    params.master_drive = 1.0 + (param_float(node, "master_drive", 0.15)? as f32).clamp(0.0, 2.0);
    let master_db = (param_float(node, "master_output_db", 0.0)? as f32).clamp(-36.0, 12.0);
    params.master_output_linear = 10.0_f32.powf(master_db / 20.0);
    params.mics[2].phase_invert = param_bool(node, "snare_bottom_phase_invert", true)?;
    let bypass = param_bool(node, "bypass", false)?;
    let mut processor = NodeProcessor::AcousticDrumStudio(Box::new(AcousticDrumStudioNode::new(
        sample_rate_hz,
        params,
        bypass,
    )));
    apply_float_and_bool_params(node, &mut processor);
    Ok(processor)
}

#[inline(never)]
fn build_guitar_tab_studio_node(
    node: &PatchNode,
    sample_rate_hz: f64,
) -> Result<NodeProcessor, DspError> {
    let pick_direction = match param_enum(node, "pick_direction", "downstroke")? {
        "downstroke" => PickDirection::Downstroke,
        "upstroke" => PickDirection::Upstroke,
        "alternate" => PickDirection::Alternate,
        "fingerstyle" => PickDirection::Fingerstyle,
        _ => return Err(invalid_param(node, "pick_direction")),
    };
    let strum_params = StrumHumanizeParams {
        strum_spread_ms: param_float(node, "strum_spread_ms", 24.0)? as f32,
        acceleration_curve: param_float(node, "acceleration_curve", 1.15)? as f32,
        timing_jitter_ms: param_float(node, "timing_jitter_ms", 1.5)? as f32,
        velocity_jitter: param_float(node, "velocity_jitter", 0.08)? as f32,
        pick_angle_brightness: param_float(node, "pick_angle_brightness", 0.55)? as f32,
        pick_direction,
    };
    let articulation_params = ArticulationModulatorParams {
        sympathetic_resonance_mix: param_float(node, "sympathetic_resonance_mix", 0.18)? as f32,
        sympathetic_decay_seconds: param_float(node, "sympathetic_decay_seconds", 1.8)? as f32,
        palm_mute_depth: param_float(node, "palm_mute_depth", 0.0)? as f32,
        bend_semitones: param_float(node, "bend_semitones", 0.0)? as f32,
        vibrato_depth_cents: param_float(node, "vibrato_depth_cents", 0.0)? as f32,
        vibrato_rate_hz: param_float(node, "vibrato_rate_hz", 5.5)? as f32,
        slide_glide_ms: param_float(node, "slide_glide_ms", 45.0)? as f32,
    };
    let bypass = param_bool(node, "bypass", false)?;
    let mut processor = NodeProcessor::GuitarTabStudio(Box::new(GuitarTabStudioNode::new(
        sample_rate_hz,
        strum_params,
        articulation_params,
        bypass,
    )));
    apply_float_and_bool_params(node, &mut processor);
    Ok(processor)
}

fn build_expression_map_studio_node(
    node: &PatchNode,
    sample_rate_hz: f64,
) -> Result<NodeProcessor, DspError> {
    let crossfade_law = match param_enum(node, "crossfade_law", "equal_power")? {
        "equal_power" => CrossfadeLaw::EqualPower,
        "linear" => CrossfadeLaw::Linear,
        _ => return Err(invalid_param(node, "crossfade_law")),
    };
    let layer_count = param_float(node, "dynamic_layers", 4.0)?
        .round()
        .clamp(1.0, 8.0) as usize;
    let config = ExpressionMapRtConfig {
        sample_rate_hz,
        cc1_tau_ms: param_float(node, "cc1_tau_ms", 14.0)?,
        cc11_tau_ms: param_float(node, "cc11_tau_ms", 14.0)?,
        cc21_tau_ms: param_float(node, "cc21_tau_ms", 18.0)?,
        layer_config: DynamicLayerConfig {
            layer_count,
            law: crossfade_law,
            min_expression_gain: 0.0,
            vibrato_depth_scale: 1.0,
        },
    };
    let bypass = param_bool(node, "bypass", false)?;
    let mut processor = NodeProcessor::ExpressionMapStudio(Box::new(ExpressionMapStudioNode::new(
        sample_rate_hz,
        config,
        bypass,
    )));
    apply_float_and_bool_params(node, &mut processor);
    Ok(processor)
}

fn build_film_scoring_cue_node(
    node: &PatchNode,
    sample_rate_hz: f64,
) -> Result<NodeProcessor, DspError> {
    let ltc_frame_rate = match param_enum(node, "ltc_frame_rate", "fps_24")? {
        "fps_24" => LtcFrameRate::Fps24,
        "fps_25" => LtcFrameRate::Fps25,
        "fps_29_97_df" => LtcFrameRate::Fps29_97Drop,
        "fps_30" => LtcFrameRate::Fps30,
        _ => return Err(invalid_param(node, "ltc_frame_rate")),
    };
    let ltc_routing = match param_enum(node, "ltc_routing", "left_only")? {
        "left_only" => SignalRouting::LeftOnly,
        "right_only" => SignalRouting::RightOnly,
        "both" => SignalRouting::Both,
        _ => return Err(invalid_param(node, "ltc_routing")),
    };
    let cue_routing = match param_enum(node, "cue_routing", "right_only")? {
        "left_only" => SignalRouting::LeftOnly,
        "right_only" => SignalRouting::RightOnly,
        "both" => SignalRouting::Both,
        _ => return Err(invalid_param(node, "cue_routing")),
    };
    let mut cfg = CueAudioConfig {
        sample_rate_hz,
        ltc_frame_rate,
        ltc_enabled: param_bool(node, "ltc_enabled", true)?,
        ltc_gain: param_float(node, "ltc_gain", 0.35)? as f32,
        ltc_routing,
        cue_routing,
        streamer_duration_ms: param_float(node, "streamer_duration_ms", 2_000.0)?,
        streamer_gain: param_float(node, "streamer_gain", 0.25)? as f32,
        two_pop_freq_hz: param_float(node, "two_pop_freq_hz", 1_000.0)?,
        two_pop_gain: param_float(node, "two_pop_gain", 0.50)? as f32,
        click_gain: param_float(node, "click_gain", 0.45)? as f32,
        ..CueAudioConfig::default()
    };
    cfg.metronome.enabled = param_bool(node, "click_enabled", true)?;
    cfg.metronome.bpm = param_float(node, "click_bpm", 120.0)?;
    let bypass = param_bool(node, "bypass", false)?;
    let mut processor = NodeProcessor::FilmScoringCue(Box::new(FilmScoringCueNode::new(
        sample_rate_hz,
        cfg,
        bypass,
    )));
    apply_float_and_bool_params(node, &mut processor);
    Ok(processor)
}

fn build_adaptive_music_studio_node(
    node: &PatchNode,
    sample_rate_hz: f64,
) -> Result<NodeProcessor, DspError> {
    let crossfade_curve = match param_enum(node, "crossfade_curve", "equal_power")? {
        "equal_power" => AdaptiveCrossfadeCurveKind::EqualPowerCosSin,
        "linear" => AdaptiveCrossfadeCurveKind::Linear,
        "logarithmic" => AdaptiveCrossfadeCurveKind::Logarithmic,
        "s_curve" => AdaptiveCrossfadeCurveKind::SCurve,
        _ => return Err(invalid_param(node, "crossfade_curve")),
    };
    let layer_smooth_ms = param_float(node, "layer_smooth_ms", 24.0)?;
    let duck_smooth_ms = param_float(node, "duck_smooth_ms", 18.0)?;
    let stinger_duck_db = param_float(node, "stinger_duck_db", -6.0)? as f32;
    let bypass = param_bool(node, "bypass", false)?;
    let studio_node = AdaptiveMusicStudioNode::new(
        sample_rate_hz,
        crate::RenderSeed::new(0xAD49_0650),
        crossfade_curve,
        layer_smooth_ms,
        duck_smooth_ms,
        stinger_duck_db,
        bypass,
    )
    .map_err(|_| invalid_param(node, "layer_smooth_ms"))?;
    let mut processor = NodeProcessor::AdaptiveMusicStudio(Box::new(studio_node));
    apply_float_and_bool_params(node, &mut processor);
    Ok(processor)
}
