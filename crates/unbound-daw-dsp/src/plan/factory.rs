use crate::nodes::{
    Compressor, CompressorParams, DrumKit, DrumKitParams, NodeProcessor, ParametricEq,
    ParametricEqParams, Reverb, ReverbParams, SoftLimiter, SoftLimiterParams, StereoChorus,
    StereoChorusParams, StereoDelay, StereoDelayParams, StereoImager, StereoImagerParams,
    SvfFilter, SvfMode, SvfParams, SynthBass, SynthBassParams, SynthLead, SynthLeadParams,
    SynthPad, SynthPadParams, SynthPluck, SynthPluckParams, SynthPoly, SynthPolyParams, SynthWind,
    SynthWindParams, Waveform, db_to_linear,
};
use crate::smoother::ParamSmoother;
use crate::{
    DspError, NODE_KIND_DRUM_KIT, NODE_KIND_FX_COMPRESSOR, NODE_KIND_FX_PARAMETRIC_EQ,
    NODE_KIND_FX_REVERB, NODE_KIND_FX_SOFT_LIMITER, NODE_KIND_FX_STEREO_CHORUS,
    NODE_KIND_FX_STEREO_DELAY, NODE_KIND_FX_STEREO_IMAGER, NODE_KIND_FX_SVF_FILTER,
    NODE_KIND_OUTPUT, NODE_KIND_SYNTH_BASS, NODE_KIND_SYNTH_LEAD, NODE_KIND_SYNTH_PAD,
    NODE_KIND_SYNTH_PLUCK, NODE_KIND_SYNTH_POLY, NODE_KIND_SYNTH_WIND, RenderSeed,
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
                mix: param_float(node, "mix", 1.0)?,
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
                _ => {
                    return Err(DspError::InvalidParamValue {
                        node_id: node.id,
                        param: "mode".to_owned(),
                    });
                }
            };
            let params = SvfParams {
                mode,
                cutoff_hz: param_float(node, "cutoff_hz", 4_000.0)?,
                q: param_float(node, "q", 0.707)?,
                mix: param_float(node, "mix", 1.0)?,
            };
            Ok(NodeProcessor::SvfFilter(SvfFilter::new(
                params,
                sample_rate_hz,
            )))
        }
        NODE_KIND_FX_COMPRESSOR => {
            let params = CompressorParams {
                threshold_db: param_float(node, "threshold_db", -18.0)?,
                ratio: param_float(node, "ratio", 4.0)?,
                knee_db: param_float(node, "knee_db", 6.0)?,
                attack_ms: param_float(node, "attack_ms", 10.0)?,
                release_ms: param_float(node, "release_ms", 120.0)?,
                makeup_gain_db: param_float(node, "makeup_gain_db", 0.0)?,
                mix: param_float(node, "mix", 1.0)?,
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
            Ok(NodeProcessor::SoftLimiter(
                SoftLimiter::new_with_sample_rate(params, sample_rate_hz),
            ))
        }
        NODE_KIND_FX_STEREO_DELAY => {
            let params = StereoDelayParams {
                delay_l_ms: param_float(node, "delay_l_ms", 250.0)?,
                delay_r_ms: param_float(node, "delay_r_ms", 375.0)?,
                feedback: param_float(node, "feedback", 0.35)?,
                ping_pong: param_bool(node, "ping_pong", false)?,
                damping_hz: param_float(node, "damping_hz", 6_000.0)?,
                mix: param_float(node, "mix", 0.25)?,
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
                mix: param_float(node, "mix", 0.35)?,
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
                mix: param_float(node, "mix", 0.25)?,
            };
            Ok(NodeProcessor::Reverb(Box::new(Reverb::new(
                params,
                sample_rate_hz,
            ))))
        }
        other => Err(DspError::UnsupportedNodeKind(other.to_owned())),
    }
}
