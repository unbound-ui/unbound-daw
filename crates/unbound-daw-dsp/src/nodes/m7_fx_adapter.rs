use crate::BLOCK_FRAMES;
use crate::fx_delay_mod::{
    ChorusVoiceCount, DelayRoutingMode, DelaySyncMode, FeedbackPolarity, FlangerMode,
    MultiStagePhaser, NoteDivision, PhaserStages, PingPongTapeDelay, StereoChorusEnsemble,
    StereoFlanger,
};
use crate::fx_mastering_dynamics::{
    AnalogSaturator, LoFiBitcrusher, MidSideEq, MultibandCompressor, MultibandMode,
    OversamplingFactor, SaturationMode, TransientShaper,
};
use crate::fx_pitch_correct::{NoteRoot, PitchCorrector, ScalePreset};
use crate::fx_reverb_suite::{ReverbAlgorithm, ReverbSuite, ShimmerInterval};
use crate::smoother::param_key_hash;

const HASH_MIX: u64 = param_key_hash("mix");
const HASH_DRY_WET: u64 = param_key_hash("dry_wet");

const HASH_DELAY_TIME_MS: u64 = param_key_hash("delay_time_ms");
const HASH_SYNC_MODE: u64 = param_key_hash("sync_mode");
const HASH_ROUTING_MODE: u64 = param_key_hash("routing_mode");
const HASH_FEEDBACK: u64 = param_key_hash("feedback");
const HASH_TAPE_DRIVE: u64 = param_key_hash("tape_drive");
const HASH_TAPE_BIAS: u64 = param_key_hash("tape_bias");
const HASH_WOW_DEPTH_MS: u64 = param_key_hash("wow_depth_ms");
const HASH_FLUTTER_DEPTH_MS: u64 = param_key_hash("flutter_depth_ms");
const HASH_LOW_CUT_HZ: u64 = param_key_hash("low_cut_hz");
const HASH_HIGH_CUT_HZ: u64 = param_key_hash("high_cut_hz");

const HASH_VOICE_COUNT: u64 = param_key_hash("voice_count");
const HASH_BASE_DELAY_MS: u64 = param_key_hash("base_delay_ms");
const HASH_RATE_HZ: u64 = param_key_hash("rate_hz");
const HASH_DEPTH_MS: u64 = param_key_hash("depth_ms");
const HASH_STEREO_SPREAD: u64 = param_key_hash("stereo_spread");
const HASH_HPF_HZ: u64 = param_key_hash("hpf_hz");

const HASH_MODE: u64 = param_key_hash("mode");
const HASH_FEEDBACK_POLARITY: u64 = param_key_hash("feedback_polarity");
const HASH_MANUAL_MS: u64 = param_key_hash("manual_ms");
const HASH_STEREO_PHASE_DEG: u64 = param_key_hash("stereo_phase_deg");

const HASH_STAGES: u64 = param_key_hash("stages");
const HASH_CENTER_HZ: u64 = param_key_hash("center_hz");
const HASH_DEPTH: u64 = param_key_hash("depth");

const HASH_ALGORITHM: u64 = param_key_hash("algorithm");
const HASH_PRE_DELAY_MS: u64 = param_key_hash("pre_delay_ms");
const HASH_DECAY_SECONDS: u64 = param_key_hash("decay_seconds");
const HASH_DAMPING_HZ: u64 = param_key_hash("damping_hz");
const HASH_MOD_RATE_HZ: u64 = param_key_hash("mod_rate_hz");
const HASH_MOD_DEPTH: u64 = param_key_hash("mod_depth");
const HASH_FREEZE: u64 = param_key_hash("freeze");
const HASH_SHIMMER_INTERVAL: u64 = param_key_hash("shimmer_interval");
const HASH_SHIMMER_MIX: u64 = param_key_hash("shimmer_mix");
const HASH_SHIMMER_FEEDBACK_LPF_HZ: u64 = param_key_hash("shimmer_feedback_lpf_hz");

const HASH_OTT_DEPTH: u64 = param_key_hash("ott_depth");
const HASH_LOW_MID_HZ: u64 = param_key_hash("low_mid_hz");
const HASH_MID_HIGH_HZ: u64 = param_key_hash("mid_high_hz");
const HASH_OUTPUT_GAIN_DB: u64 = param_key_hash("output_gain_db");

const HASH_ATTACK_AMOUNT: u64 = param_key_hash("attack_amount");
const HASH_SUSTAIN_AMOUNT: u64 = param_key_hash("sustain_amount");
const HASH_OUTPUT_CLIP_PROTECT: u64 = param_key_hash("output_clip_protect");

const HASH_MID_GAIN_DB: u64 = param_key_hash("mid_gain_db");
const HASH_SIDE_GAIN_DB: u64 = param_key_hash("side_gain_db");
const HASH_SIDE_HPF_ENABLED: u64 = param_key_hash("side_hpf_enabled");
const HASH_SIDE_HPF_HZ: u64 = param_key_hash("side_hpf_hz");

const HASH_OVERSAMPLING: u64 = param_key_hash("oversampling");
const HASH_DRIVE_DB: u64 = param_key_hash("drive_db");
const HASH_BIAS: u64 = param_key_hash("bias");
const HASH_TONE: u64 = param_key_hash("tone");
const HASH_AUTO_GAIN: u64 = param_key_hash("auto_gain");

const HASH_BIT_DEPTH: u64 = param_key_hash("bit_depth");
const HASH_DITHER_ENABLED: u64 = param_key_hash("dither_enabled");
const HASH_DOWNSAMPLE_FACTOR: u64 = param_key_hash("downsample_factor");
const HASH_VINTAGE_LPF_ENABLED: u64 = param_key_hash("vintage_lpf_enabled");
const HASH_LOWPASS_HZ: u64 = param_key_hash("lowpass_hz");
const HASH_LOWPASS_Q: u64 = param_key_hash("lowpass_q");

const HASH_ROOT: u64 = param_key_hash("root");
const HASH_SCALE: u64 = param_key_hash("scale");
const HASH_RETUNE_SPEED_MS: u64 = param_key_hash("retune_speed_ms");
const HASH_HUMANIZE: u64 = param_key_hash("humanize");
const HASH_CORRECTION_AMOUNT: u64 = param_key_hash("correction_amount");
const HASH_TRANSPOSE_SEMITONES: u64 = param_key_hash("transpose_semitones");
const HASH_DETUNE_CENTS: u64 = param_key_hash("detune_cents");
const HASH_PRESERVE_FORMANTS: u64 = param_key_hash("preserve_formants");
const HASH_FORMANT_SHIFT_SEMITONES: u64 = param_key_hash("formant_shift_semitones");

pub(crate) fn sync_mode_from_index(index: u16) -> DelaySyncMode {
    match index {
        0 => DelaySyncMode::FreeMs,
        1 => DelaySyncMode::TempoSync(NoteDivision::Whole),
        2 => DelaySyncMode::TempoSync(NoteDivision::Half),
        3 => DelaySyncMode::TempoSync(NoteDivision::Quarter),
        4 => DelaySyncMode::TempoSync(NoteDivision::Eighth),
        5 => DelaySyncMode::TempoSync(NoteDivision::Sixteenth),
        6 => DelaySyncMode::TempoSync(NoteDivision::ThirtySecond),
        7 => DelaySyncMode::TempoSync(NoteDivision::DottedHalf),
        8 => DelaySyncMode::TempoSync(NoteDivision::DottedQuarter),
        9 => DelaySyncMode::TempoSync(NoteDivision::DottedEighth),
        10 => DelaySyncMode::TempoSync(NoteDivision::DottedSixteenth),
        11 => DelaySyncMode::TempoSync(NoteDivision::TripletHalf),
        12 => DelaySyncMode::TempoSync(NoteDivision::TripletQuarter),
        13 => DelaySyncMode::TempoSync(NoteDivision::TripletEighth),
        _ => DelaySyncMode::TempoSync(NoteDivision::TripletSixteenth),
    }
}

pub(crate) fn tape_delay_set_float(
    node: &mut PingPongTapeDelay,
    param_hash: u64,
    value: f64,
) -> bool {
    if !value.is_finite() {
        return false;
    }
    match param_hash {
        HASH_DELAY_TIME_MS => node.set_delay_time_ms(value.clamp(1.0, 2_000.0)).is_ok(),
        HASH_SYNC_MODE => {
            node.set_sync_mode(sync_mode_from_index(value.round().clamp(0.0, 14.0) as u16));
            true
        }
        HASH_ROUTING_MODE => {
            let mode = if value >= 0.5 {
                DelayRoutingMode::PingPong
            } else {
                DelayRoutingMode::Stereo
            };
            node.set_routing_mode(mode);
            true
        }
        HASH_FEEDBACK => node.set_feedback(value.clamp(0.0, 0.98)).is_ok(),
        HASH_TAPE_DRIVE => node.set_tape_drive(value.clamp(0.0, 1.0)).is_ok(),
        HASH_TAPE_BIAS => node.set_tape_bias(value.clamp(-1.0, 1.0)).is_ok(),
        HASH_WOW_DEPTH_MS => node.set_wow_depth_ms(value.clamp(0.0, 8.0)).is_ok(),
        HASH_FLUTTER_DEPTH_MS => node.set_flutter_depth_ms(value.clamp(0.0, 2.5)).is_ok(),
        HASH_LOW_CUT_HZ => node
            .set_filter_cutoffs(value.clamp(20.0, 2_000.0), 6_500.0)
            .is_ok(),
        HASH_HIGH_CUT_HZ => node
            .set_filter_cutoffs(120.0, value.clamp(400.0, 20_000.0))
            .is_ok(),
        HASH_MIX | HASH_DRY_WET => node.set_dry_wet(value.clamp(0.0, 1.0)).is_ok(),
        _ => false,
    }
}

pub(crate) fn tape_delay_set_enum(
    node: &mut PingPongTapeDelay,
    param_hash: u64,
    index: u16,
) -> bool {
    match param_hash {
        HASH_SYNC_MODE => {
            node.set_sync_mode(sync_mode_from_index(index));
            true
        }
        HASH_ROUTING_MODE => {
            let mode = if index == 0 {
                DelayRoutingMode::Stereo
            } else {
                DelayRoutingMode::PingPong
            };
            node.set_routing_mode(mode);
            true
        }
        _ => false,
    }
}

pub(crate) fn chorus_ensemble_set_float(
    node: &mut StereoChorusEnsemble,
    param_hash: u64,
    value: f64,
) -> bool {
    if !value.is_finite() {
        return false;
    }
    match param_hash {
        HASH_VOICE_COUNT => {
            let voices = match value.round().clamp(0.0, 2.0) as u16 {
                0 => ChorusVoiceCount::Two,
                1 => ChorusVoiceCount::Three,
                _ => ChorusVoiceCount::Four,
            };
            node.set_voices(voices);
            true
        }
        HASH_BASE_DELAY_MS => node.set_base_delay_ms(value.clamp(3.0, 30.0)).is_ok(),
        HASH_RATE_HZ => node.set_rate_hz(value.clamp(0.05, 8.0)).is_ok(),
        HASH_DEPTH_MS => node.set_depth_ms(value.clamp(0.0, 12.0)).is_ok(),
        HASH_STEREO_SPREAD => node.set_stereo_spread(value.clamp(0.0, 1.0)).is_ok(),
        HASH_FEEDBACK => node.set_feedback(value.clamp(-0.85, 0.85)).is_ok(),
        HASH_HPF_HZ => node.set_high_pass_hz(value.clamp(20.0, 1_000.0)).is_ok(),
        HASH_MIX | HASH_DRY_WET => node.set_dry_wet(value.clamp(0.0, 1.0)).is_ok(),
        _ => false,
    }
}

pub(crate) fn chorus_ensemble_set_enum(
    node: &mut StereoChorusEnsemble,
    param_hash: u64,
    index: u16,
) -> bool {
    if param_hash == HASH_VOICE_COUNT {
        let voices = match index {
            0 => ChorusVoiceCount::Two,
            1 => ChorusVoiceCount::Three,
            _ => ChorusVoiceCount::Four,
        };
        node.set_voices(voices);
        return true;
    }
    false
}

pub(crate) fn flanger_set_float(node: &mut StereoFlanger, param_hash: u64, value: f64) -> bool {
    if !value.is_finite() {
        return false;
    }
    match param_hash {
        HASH_MODE => {
            let mode = if value >= 0.5 {
                FlangerMode::ThroughZero
            } else {
                FlangerMode::Classic
            };
            node.set_mode(mode);
            true
        }
        HASH_FEEDBACK_POLARITY => {
            let pol = if value >= 0.5 {
                FeedbackPolarity::Negative
            } else {
                FeedbackPolarity::Positive
            };
            node.set_polarity(pol);
            true
        }
        HASH_MANUAL_MS => node.set_manual_delay_ms(value.clamp(0.2, 15.0)).is_ok(),
        HASH_RATE_HZ => node.set_rate_hz(value.clamp(0.05, 10.0)).is_ok(),
        HASH_DEPTH_MS => node.set_depth_ms(value.clamp(0.0, 10.0)).is_ok(),
        HASH_FEEDBACK => node.set_feedback(value.clamp(0.0, 0.95)).is_ok(),
        HASH_STEREO_PHASE_DEG => node.set_stereo_phase_deg(value.clamp(0.0, 180.0)).is_ok(),
        HASH_MIX | HASH_DRY_WET => node.set_dry_wet(value.clamp(0.0, 1.0)).is_ok(),
        _ => false,
    }
}

pub(crate) fn flanger_set_enum(node: &mut StereoFlanger, param_hash: u64, index: u16) -> bool {
    match param_hash {
        HASH_MODE => {
            node.set_mode(if index == 0 {
                FlangerMode::Classic
            } else {
                FlangerMode::ThroughZero
            });
            true
        }
        HASH_FEEDBACK_POLARITY => {
            node.set_polarity(if index == 0 {
                FeedbackPolarity::Positive
            } else {
                FeedbackPolarity::Negative
            });
            true
        }
        _ => false,
    }
}

pub(crate) fn phaser_set_float(node: &mut MultiStagePhaser, param_hash: u64, value: f64) -> bool {
    if !value.is_finite() {
        return false;
    }
    match param_hash {
        HASH_STAGES => {
            let stages = match value.round().clamp(0.0, 2.0) as u16 {
                0 => PhaserStages::Four,
                1 => PhaserStages::Six,
                _ => PhaserStages::Eight,
            };
            node.set_stages(stages);
            true
        }
        HASH_CENTER_HZ => node.set_center_freq_hz(value.clamp(80.0, 8_000.0)).is_ok(),
        HASH_RATE_HZ => node.set_rate_hz(value.clamp(0.05, 10.0)).is_ok(),
        HASH_DEPTH => node.set_depth(value.clamp(0.0, 1.0)).is_ok(),
        HASH_FEEDBACK => node.set_feedback(value.clamp(-0.95, 0.95)).is_ok(),
        HASH_STEREO_PHASE_DEG => node.set_stereo_phase_deg(value.clamp(0.0, 180.0)).is_ok(),
        HASH_MIX | HASH_DRY_WET => node.set_dry_wet(value.clamp(0.0, 1.0)).is_ok(),
        _ => false,
    }
}

pub(crate) fn phaser_set_enum(node: &mut MultiStagePhaser, param_hash: u64, index: u16) -> bool {
    if param_hash == HASH_STAGES {
        let stages = match index {
            0 => PhaserStages::Four,
            1 => PhaserStages::Six,
            _ => PhaserStages::Eight,
        };
        node.set_stages(stages);
        return true;
    }
    false
}

pub(crate) fn reverb_suite_set_float(node: &mut ReverbSuite, param_hash: u64, value: f64) -> bool {
    if !value.is_finite() {
        return false;
    }
    let mut params = node.params();
    match param_hash {
        HASH_ALGORITHM => {
            params.algorithm = match value.round().clamp(0.0, 3.0) as u16 {
                0 => ReverbAlgorithm::Plate,
                1 => ReverbAlgorithm::Hall,
                2 => ReverbAlgorithm::Room,
                _ => ReverbAlgorithm::Shimmer,
            };
        }
        HASH_PRE_DELAY_MS => params.pre_delay_ms = value,
        HASH_DECAY_SECONDS => params.decay_seconds = value,
        HASH_DAMPING_HZ => params.damping_hz = value,
        HASH_MOD_RATE_HZ => params.mod_rate_hz = value,
        HASH_MOD_DEPTH => params.mod_depth = value,
        HASH_FREEZE => {
            node.set_freeze(value >= 0.5);
            return true;
        }
        HASH_LOW_CUT_HZ => params.low_cut_hz = value,
        HASH_HIGH_CUT_HZ => params.high_cut_hz = value,
        HASH_SHIMMER_INTERVAL => {
            params.shimmer_interval = if value >= 0.5 {
                ShimmerInterval::FifthUp
            } else {
                ShimmerInterval::OctaveUp
            };
        }
        HASH_SHIMMER_MIX => params.shimmer_mix = value,
        HASH_SHIMMER_FEEDBACK_LPF_HZ => params.shimmer_feedback_lpf_hz = value,
        HASH_MIX | HASH_DRY_WET => params.dry_wet = value,
        _ => return false,
    }
    node.set_params(params);
    true
}

pub(crate) fn reverb_suite_set_enum(node: &mut ReverbSuite, param_hash: u64, index: u16) -> bool {
    let mut params = node.params();
    match param_hash {
        HASH_ALGORITHM => {
            params.algorithm = match index {
                0 => ReverbAlgorithm::Plate,
                1 => ReverbAlgorithm::Hall,
                2 => ReverbAlgorithm::Room,
                _ => ReverbAlgorithm::Shimmer,
            };
        }
        HASH_SHIMMER_INTERVAL => {
            params.shimmer_interval = if index == 0 {
                ShimmerInterval::OctaveUp
            } else {
                ShimmerInterval::FifthUp
            };
        }
        _ => return false,
    }
    node.set_params(params);
    true
}

pub(crate) fn multiband_comp_set_float(
    node: &mut MultibandCompressor,
    param_hash: u64,
    value: f64,
) -> bool {
    if !value.is_finite() {
        return false;
    }
    match param_hash {
        HASH_MODE => {
            node.set_mode(if value >= 0.5 {
                MultibandMode::Ott
            } else {
                MultibandMode::Standard
            });
            true
        }
        HASH_OTT_DEPTH => node.set_ott_depth(value.clamp(0.0, 1.0)).is_ok(),
        HASH_LOW_MID_HZ => {
            let mid_high = node.config().mid_high_hz;
            node.set_crossovers(value.clamp(40.0, (mid_high - 50.0).max(40.0)), mid_high)
                .is_ok()
        }
        HASH_MID_HIGH_HZ => {
            let low_mid = node.config().low_mid_hz;
            node.set_crossovers(low_mid, value.clamp(low_mid + 50.0, 12_000.0))
                .is_ok()
        }
        HASH_OUTPUT_GAIN_DB => node.set_output_gain_db(value.clamp(-24.0, 24.0)).is_ok(),
        HASH_MIX | HASH_DRY_WET => node.set_dry_wet(value.clamp(0.0, 1.0)).is_ok(),
        _ => false,
    }
}

pub(crate) fn multiband_comp_set_enum(
    node: &mut MultibandCompressor,
    param_hash: u64,
    index: u16,
) -> bool {
    if param_hash == HASH_MODE {
        node.set_mode(if index == 0 {
            MultibandMode::Standard
        } else {
            MultibandMode::Ott
        });
        return true;
    }
    false
}

pub(crate) fn transient_shaper_set_float(
    node: &mut TransientShaper,
    param_hash: u64,
    value: f64,
) -> bool {
    if !value.is_finite() {
        return false;
    }
    match param_hash {
        HASH_ATTACK_AMOUNT => node.set_attack_amount(value.clamp(-1.0, 1.0)).is_ok(),
        HASH_SUSTAIN_AMOUNT => node.set_sustain_amount(value.clamp(-1.0, 1.0)).is_ok(),
        HASH_OUTPUT_CLIP_PROTECT => {
            node.set_output_clip_protect(value >= 0.5);
            true
        }
        HASH_OUTPUT_GAIN_DB => node.set_output_gain_db(value.clamp(-24.0, 24.0)).is_ok(),
        HASH_MIX | HASH_DRY_WET => node.set_dry_wet(value.clamp(0.0, 1.0)).is_ok(),
        _ => false,
    }
}

pub(crate) fn mid_side_eq_set_float(node: &mut MidSideEq, param_hash: u64, value: f64) -> bool {
    if !value.is_finite() {
        return false;
    }
    match param_hash {
        HASH_MID_GAIN_DB => node.set_mid_gain_db(value.clamp(-24.0, 24.0)).is_ok(),
        HASH_SIDE_GAIN_DB => node.set_side_gain_db(value.clamp(-24.0, 24.0)).is_ok(),
        HASH_SIDE_HPF_ENABLED => {
            let hz = node.config().side_hpf_hz;
            node.set_side_hpf(value >= 0.5, hz).is_ok()
        }
        HASH_SIDE_HPF_HZ => {
            let enabled = node.config().side_hpf_enabled;
            node.set_side_hpf(enabled, value.clamp(20.0, 1_000.0))
                .is_ok()
        }
        HASH_OUTPUT_GAIN_DB => node.set_output_gain_db(value.clamp(-24.0, 24.0)).is_ok(),
        HASH_MIX | HASH_DRY_WET => node.set_dry_wet(value.clamp(0.0, 1.0)).is_ok(),
        _ => false,
    }
}

pub(crate) fn analog_saturator_set_float(
    node: &mut AnalogSaturator,
    param_hash: u64,
    value: f64,
) -> bool {
    if !value.is_finite() {
        return false;
    }
    match param_hash {
        HASH_MODE => {
            node.set_mode(if value >= 0.5 {
                SaturationMode::Tube
            } else {
                SaturationMode::Tape
            });
            true
        }
        HASH_OVERSAMPLING => {
            let os = match value.round().clamp(0.0, 2.0) as u16 {
                0 => OversamplingFactor::X1,
                1 => OversamplingFactor::X2,
                _ => OversamplingFactor::X4,
            };
            node.set_oversampling(os);
            true
        }
        HASH_DRIVE_DB => node.set_drive_db(value.clamp(0.0, 30.0)).is_ok(),
        HASH_BIAS => node.set_bias(value.clamp(-1.0, 1.0)).is_ok(),
        HASH_TONE => node.set_tone(value.clamp(-1.0, 1.0)).is_ok(),
        HASH_AUTO_GAIN => {
            node.set_auto_gain(value >= 0.5);
            true
        }
        HASH_OUTPUT_GAIN_DB => node.set_output_gain_db(value.clamp(-24.0, 24.0)).is_ok(),
        HASH_MIX | HASH_DRY_WET => node.set_dry_wet(value.clamp(0.0, 1.0)).is_ok(),
        _ => false,
    }
}

pub(crate) fn analog_saturator_set_enum(
    node: &mut AnalogSaturator,
    param_hash: u64,
    index: u16,
) -> bool {
    match param_hash {
        HASH_MODE => {
            node.set_mode(if index == 0 {
                SaturationMode::Tape
            } else {
                SaturationMode::Tube
            });
            true
        }
        HASH_OVERSAMPLING => {
            let os = match index {
                0 => OversamplingFactor::X1,
                1 => OversamplingFactor::X2,
                _ => OversamplingFactor::X4,
            };
            node.set_oversampling(os);
            true
        }
        _ => false,
    }
}

pub(crate) fn lofi_bitcrusher_set_float(
    node: &mut LoFiBitcrusher,
    param_hash: u64,
    value: f64,
) -> bool {
    if !value.is_finite() {
        return false;
    }
    match param_hash {
        HASH_BIT_DEPTH => node.set_bit_depth(value.clamp(1.0, 24.0)).is_ok(),
        HASH_DITHER_ENABLED => {
            node.set_dither_enabled(value >= 0.5);
            true
        }
        HASH_DOWNSAMPLE_FACTOR => node.set_downsample_factor(value.clamp(1.0, 64.0)).is_ok(),
        HASH_VINTAGE_LPF_ENABLED => {
            let cfg = *node.config();
            node.set_vintage_lpf(value >= 0.5, cfg.vintage_lpf_hz, cfg.vintage_lpf_q)
                .is_ok()
        }
        HASH_LOWPASS_HZ => {
            let cfg = *node.config();
            node.set_vintage_lpf(
                cfg.vintage_lpf_enabled,
                value.clamp(200.0, 20_000.0),
                cfg.vintage_lpf_q,
            )
            .is_ok()
        }
        HASH_LOWPASS_Q => {
            let cfg = *node.config();
            node.set_vintage_lpf(
                cfg.vintage_lpf_enabled,
                cfg.vintage_lpf_hz,
                value.clamp(0.3, 8.0),
            )
            .is_ok()
        }
        HASH_OUTPUT_GAIN_DB => node.set_output_gain_db(value.clamp(-24.0, 24.0)).is_ok(),
        HASH_MIX | HASH_DRY_WET => node.set_dry_wet(value.clamp(0.0, 1.0)).is_ok(),
        _ => false,
    }
}

pub(crate) fn pitch_correct_set_float(
    node: &mut PitchCorrector,
    param_hash: u64,
    value: f64,
) -> bool {
    if !value.is_finite() {
        return false;
    }
    match param_hash {
        HASH_ROOT => {
            node.set_root(NoteRoot::from_semitone(value.round().clamp(0.0, 11.0) as u8));
            true
        }
        HASH_SCALE => {
            node.set_scale(scale_preset_from_index(value.round().clamp(0.0, 6.0) as u16));
            true
        }
        HASH_RETUNE_SPEED_MS => {
            node.set_retune_speed_ms(value.clamp(0.0, 2_000.0));
            true
        }
        HASH_HUMANIZE => {
            node.set_humanize(value.clamp(0.0, 1.0));
            true
        }
        HASH_CORRECTION_AMOUNT => {
            node.set_correction_amount(value.clamp(0.0, 1.0));
            true
        }
        HASH_TRANSPOSE_SEMITONES => {
            node.set_transpose_semitones(value.clamp(-24.0, 24.0));
            true
        }
        HASH_DETUNE_CENTS => {
            node.set_detune_cents(value.clamp(-100.0, 100.0));
            true
        }
        HASH_PRESERVE_FORMANTS => {
            node.set_preserve_formants(value >= 0.5);
            true
        }
        HASH_FORMANT_SHIFT_SEMITONES => {
            node.set_formant_shift_semitones(value.clamp(-12.0, 12.0));
            true
        }
        HASH_MIX | HASH_DRY_WET => {
            node.set_mix(value.clamp(0.0, 1.0));
            true
        }
        _ => false,
    }
}

pub(crate) fn pitch_correct_set_enum(
    node: &mut PitchCorrector,
    param_hash: u64,
    index: u16,
) -> bool {
    match param_hash {
        HASH_ROOT => {
            node.set_root(NoteRoot::from_semitone((index % 12) as u8));
            true
        }
        HASH_SCALE => {
            node.set_scale(scale_preset_from_index(index));
            true
        }
        _ => false,
    }
}

pub(crate) fn scale_preset_from_index(index: u16) -> ScalePreset {
    match index {
        0 => ScalePreset::Chromatic,
        1 => ScalePreset::Major,
        2 => ScalePreset::NaturalMinor,
        3 => ScalePreset::HarmonicMinor,
        4 => ScalePreset::Pentatonic,
        5 => ScalePreset::Dorian,
        _ => ScalePreset::Mixolydian,
    }
}

pub(crate) fn process_sample_range<F>(
    in_l: &[f64; BLOCK_FRAMES],
    in_r: &[f64; BLOCK_FRAMES],
    out_l: &mut [f64; BLOCK_FRAMES],
    out_r: &mut [f64; BLOCK_FRAMES],
    start: usize,
    end: usize,
    mut f: F,
) where
    F: FnMut(f64, f64) -> (f64, f64),
{
    for i in start..end {
        let (ol, or) = f(in_l[i], in_r[i]);
        out_l[i] = ol;
        out_r[i] = or;
    }
}
