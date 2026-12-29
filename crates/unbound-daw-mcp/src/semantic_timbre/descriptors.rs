use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use unbound_daw_core::id::{ClipId, NoteId, TrackId};
use unbound_daw_core::model::{MidiClip, MidiNote, MidiPitch, MidiVelocity, Project, Track};
use unbound_daw_core::patch::{NonEmptyString, ParamKey, ParamValue, PatchNode};
use unbound_daw_core::timebase::{RoundingMode, SampleRate, Tick, TickDuration, TickRange};
use unbound_daw_dsp::registry::{
    DspNodeRegistry, NODE_KIND_DRUM_KIT, NODE_KIND_FX_COMPRESSOR, NODE_KIND_FX_PARAMETRIC_EQ,
    NODE_KIND_FX_REVERB, NODE_KIND_FX_SOFT_LIMITER, NODE_KIND_FX_STEREO_CHORUS,
    NODE_KIND_FX_STEREO_DELAY, NODE_KIND_FX_STEREO_IMAGER, NODE_KIND_FX_SVF_FILTER,
    NODE_KIND_SYNTH_BASS, NODE_KIND_SYNTH_LEAD, NODE_KIND_SYNTH_PAD, NODE_KIND_SYNTH_PLUCK,
    NODE_KIND_SYNTH_POLY, NODE_KIND_SYNTH_WIND, NodeCategory,
};
use unbound_daw_dsp::{OfflineRenderer, RenderSeed, TempoIntegrator};

use crate::error::McpError;
use crate::semantic_timbre::lexicon::supported_semantic_node_kinds;
use crate::telemetry_gate::analyze_stereo_detailed_report;
use crate::tools::ExecutionMode;

pub const DEFAULT_AUDITION_DURATION_TICKS: u64 = 1920;
pub const DEFAULT_MAX_AUDITION_SECS: f64 = 6.0;
const AUDIBLE_RMS_THRESHOLD_DBFS: f64 = -78.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SemanticDimensions {
    pub warmth: f64,
    pub brightness: f64,
    pub punch: f64,
    pub width: f64,
    pub density: f64,
    pub air: f64,
}

impl SemanticDimensions {
    pub fn get(&self, name: &str) -> Option<f64> {
        match name {
            "warmth" => Some(self.warmth),
            "brightness" => Some(self.brightness),
            "punch" => Some(self.punch),
            "width" => Some(self.width),
            "density" => Some(self.density),
            "air" => Some(self.air),
            _ => None,
        }
    }

    pub fn deltas_from(&self, before: &Self) -> BTreeMap<String, f64> {
        let mut map = BTreeMap::new();
        map.insert("warmth".to_string(), round4(self.warmth - before.warmth));
        map.insert(
            "brightness".to_string(),
            round4(self.brightness - before.brightness),
        );
        map.insert("punch".to_string(), round4(self.punch - before.punch));
        map.insert("width".to_string(), round4(self.width - before.width));
        map.insert("density".to_string(), round4(self.density - before.density));
        map.insert("air".to_string(), round4(self.air - before.air));
        map
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuditionMetrics {
    pub sample_rate_hz: u32,
    pub frame_count: u64,
    pub start_tick: u64,
    pub end_tick: u64,
    pub audible: bool,
    pub used_synthetic_audition_clip: bool,
    pub rms_dbfs: f64,
    pub peak_dbfs: f64,
    pub true_peak_dbtp: f64,
    pub integrated_lufs: f64,
    pub nan_inf_count: u64,
    pub clip_sample_count: u64,
    pub spectral_centroid_hz: f64,
    pub spectral_rolloff_85_hz: f64,
    pub spectral_rolloff_95_hz: f64,
    pub crest_factor_db: f64,
    pub attack_time_ms: f64,
    pub stereo_width_ratio: f64,
    pub stereo_correlation: f64,
    pub low_dbfs: f64,
    pub mid_dbfs: f64,
    pub high_dbfs: f64,
    pub brilliance_dbfs: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeWhiteboxSummary {
    pub node_id: u64,
    pub kind: String,
    pub category: String,
    pub bypass: bool,
    pub supported_for_semantic_macros: bool,
    pub explicit_param_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BottleneckHint {
    pub code: String,
    pub severity: String,
    pub message: String,
    pub suggested_macro: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SemanticTimbreDescription {
    pub track_id: u64,
    pub track_name: String,
    pub revision: u64,
    pub mode: ExecutionMode,
    pub dimensions: SemanticDimensions,
    pub summary_zh: String,
    pub summary_en: String,
    pub bottleneck_hints: Vec<BottleneckHint>,
    pub audition: AuditionMetrics,
    pub nodes: Vec<NodeWhiteboxSummary>,
}

#[derive(Debug, Clone, Copy)]
pub struct AuditionOptions {
    pub sample_rate: SampleRate,
    pub seed: RenderSeed,
    pub start_tick: Option<u64>,
    pub end_tick: Option<u64>,
    pub max_duration_secs: f64,
}

pub fn round4(val: f64) -> f64 {
    if !val.is_finite() {
        return 0.0;
    }
    (val * 10_000.0).round() / 10_000.0
}

fn clamp01(val: f64) -> f64 {
    if !val.is_finite() {
        return 0.5;
    }
    val.clamp(0.0, 1.0)
}

fn norm_range(val: f64, low: f64, high: f64) -> f64 {
    if !val.is_finite() || (high - low).abs() < 1e-12 {
        return 0.5;
    }
    ((val - low) / (high - low)).clamp(0.0, 1.0)
}

fn read_node_float_param(
    node: &PatchNode,
    param_key: &str,
    registry: &DspNodeRegistry,
) -> Option<f64> {
    if let Ok(key) = ParamKey::new(param_key)
        && let Some(ParamValue::Float(v)) = node.params.get(&key)
    {
        return Some(v.get());
    }
    let desc = registry.descriptor(&node.kind)?;
    let meta = desc.param(param_key)?;
    match meta.default_value {
        ParamValue::Float(v) => Some(v.get()),
        _ => None,
    }
}

fn compute_stereo_stats(left: &[f32], right: &[f32]) -> (f64, f64) {
    let n = left.len().min(right.len());
    if n == 0 {
        return (0.0, 1.0);
    }
    let mut mid_sq = 0.0_f64;
    let mut side_sq = 0.0_f64;
    let mut sum_lr = 0.0_f64;
    let mut sum_ll = 0.0_f64;
    let mut sum_rr = 0.0_f64;
    for i in 0..n {
        let l = f64::from(left[i]);
        let r = f64::from(right[i]);
        if !l.is_finite() || !r.is_finite() {
            continue;
        }
        let m = 0.5 * (l + r);
        let s = 0.5 * (l - r);
        mid_sq += m * m;
        side_sq += s * s;
        sum_lr += l * r;
        sum_ll += l * l;
        sum_rr += r * r;
    }
    let mid_rms = (mid_sq / (n as f64)).sqrt();
    let side_rms = (side_sq / (n as f64)).sqrt();
    let width_ratio = if mid_rms + side_rms > 1e-9 {
        (side_rms / (mid_rms + side_rms)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let denom = (sum_ll * sum_rr).sqrt();
    let correlation = if denom > 1e-12 {
        (sum_lr / denom).clamp(-1.0, 1.0)
    } else {
        1.0
    };
    (width_ratio, correlation)
}

fn track_has_instrument(track: &Track, registry: &DspNodeRegistry) -> bool {
    track.patch.nodes.values().any(|node| {
        !node.bypass
            && registry
                .descriptor(&node.kind)
                .is_some_and(|d| d.category == NodeCategory::Instrument)
    })
}

fn build_isolated_audition_project(
    project: &Project,
    track_id: TrackId,
    registry: &DspNodeRegistry,
    start_tick_opt: Option<u64>,
    end_tick_opt: Option<u64>,
) -> Result<(Arc<Project>, TickRange, bool), McpError> {
    let mut cloned = project.clone();
    for (&id, tr) in &mut cloned.tracks {
        if id == track_id {
            tr.mute = false;
            tr.solo = true;
        } else {
            tr.mute = true;
            tr.solo = false;
        }
    }

    let track = cloned
        .tracks
        .get_mut(&track_id)
        .ok_or_else(|| McpError::EntityNotFound(format!("track {} not found", track_id.get())))?;

    let mut used_synthetic = false;
    let mut inferred_start = u64::MAX;
    let mut inferred_end = 0_u64;

    for clip in track.clips.values() {
        let s = clip.start.get();
        let e = s.saturating_add(clip.duration.get());
        inferred_start = inferred_start.min(s);
        inferred_end = inferred_end.max(e);
    }
    for audio_clip in track.audio_clips.values() {
        let s = audio_clip.start.get();
        let e = s.saturating_add(audio_clip.duration.get());
        inferred_start = inferred_start.min(s);
        inferred_end = inferred_end.max(e);
    }

    if inferred_start == u64::MAX {
        inferred_start = 0;
        inferred_end = DEFAULT_AUDITION_DURATION_TICKS;
        if track_has_instrument(track, registry) {
            let clip_id = ClipId::new(900_001)
                .map_err(|err| McpError::Internal(format!("synthetic clip id: {err}")))?;
            let note_id = NoteId::new(900_001)
                .map_err(|err| McpError::Internal(format!("synthetic note id: {err}")))?;
            let mut notes = BTreeMap::new();
            let note = MidiNote {
                id: note_id,
                start_offset: Tick::new(0),
                duration: TickDuration::new(DEFAULT_AUDITION_DURATION_TICKS)
                    .map_err(|err| McpError::Internal(format!("synthetic duration: {err}")))?,
                pitch: MidiPitch::new(60)
                    .map_err(|err| McpError::Internal(format!("synthetic pitch: {err}")))?,
                velocity: MidiVelocity::new(100)
                    .map_err(|err| McpError::Internal(format!("synthetic velocity: {err}")))?,
                extra_fields: BTreeMap::new(),
            };
            notes.insert(note_id, note);
            let clip = MidiClip {
                id: clip_id,
                name: NonEmptyString::new("Semantic Audition Probe")
                    .map_err(|err| McpError::Internal(format!("synthetic clip name: {err}")))?,
                start: Tick::new(0),
                duration: TickDuration::new(DEFAULT_AUDITION_DURATION_TICKS)
                    .map_err(|err| McpError::Internal(format!("synthetic duration: {err}")))?,
                notes,
                extra_fields: BTreeMap::new(),
            };
            track.clips.insert(clip_id, clip);
            used_synthetic = true;
        }
    }

    let start = start_tick_opt.unwrap_or(inferred_start);
    let default_end = start
        .saturating_add(DEFAULT_AUDITION_DURATION_TICKS)
        .min(inferred_end.max(start.saturating_add(480)));
    let end = end_tick_opt.unwrap_or(default_end);
    let tick_range = TickRange::new(Tick::new(start), Tick::new(end))
        .map_err(|err| McpError::TelemetryInvalid(format!("invalid audition tick range: {err}")))?;

    Ok((Arc::new(cloned), tick_range, used_synthetic))
}

fn compute_whitebox_dimensions(track: &Track, registry: &DspNodeRegistry) -> SemanticDimensions {
    let mut warmth = 0.5_f64;
    let mut brightness = 0.5_f64;
    let mut punch = 0.5_f64;
    let mut width = 0.35_f64;
    let mut density = 0.45_f64;
    let mut air = 0.45_f64;

    for node in track.patch.nodes.values() {
        if node.bypass {
            continue;
        }
        match node.kind.as_str() {
            NODE_KIND_FX_PARAMETRIC_EQ => {
                let mix = read_node_float_param(node, "mix", registry).unwrap_or(1.0);
                let low = read_node_float_param(node, "low_gain_db", registry).unwrap_or(0.0);
                let mid = read_node_float_param(node, "mid_gain_db", registry).unwrap_or(0.0);
                let high = read_node_float_param(node, "high_gain_db", registry).unwrap_or(0.0);
                let high_freq =
                    read_node_float_param(node, "high_freq_hz", registry).unwrap_or(8000.0);
                warmth += mix * (low / 24.0 - high / 48.0);
                brightness += mix * (high / 22.0 + mid / 48.0);
                punch += mix * (low / 48.0 + mid / 48.0);
                density += mix * ((low + mid) / 36.0);
                air += mix * (high / 24.0 + norm_range(high_freq, 4000.0, 16000.0) * 0.12 - 0.06);
            }
            NODE_KIND_FX_SVF_FILTER => {
                let mix = read_node_float_param(node, "mix", registry).unwrap_or(1.0);
                let cutoff = read_node_float_param(node, "cutoff_hz", registry).unwrap_or(4000.0);
                let q = read_node_float_param(node, "q", registry).unwrap_or(0.707);
                let log_norm =
                    norm_range(cutoff.max(20.0).log2(), 20.0_f64.log2(), 20000.0_f64.log2());
                brightness += mix * (log_norm - 0.65) * 0.55;
                warmth += mix * (0.65 - log_norm) * 0.35;
                air += mix * (log_norm - 0.7) * 0.4;
                punch += mix * norm_range(q, 0.7, 6.0) * 0.12;
            }
            NODE_KIND_FX_COMPRESSOR => {
                let mix = read_node_float_param(node, "mix", registry).unwrap_or(1.0);
                let threshold =
                    read_node_float_param(node, "threshold_db", registry).unwrap_or(-18.0);
                let ratio = read_node_float_param(node, "ratio", registry).unwrap_or(4.0);
                let attack = read_node_float_param(node, "attack_ms", registry).unwrap_or(10.0);
                let release = read_node_float_param(node, "release_ms", registry).unwrap_or(120.0);
                let makeup = read_node_float_param(node, "makeup_gain_db", registry).unwrap_or(0.0);
                let comp_depth = norm_range(-threshold, 6.0, 36.0) * norm_range(ratio, 1.0, 12.0);
                density += mix * (comp_depth * 0.32 + makeup / 36.0);
                punch += mix
                    * (comp_depth * 0.18 + norm_range(attack, 4.0, 35.0) * 0.14
                        - norm_range(release, 120.0, 600.0) * 0.1);
            }
            NODE_KIND_FX_SOFT_LIMITER => {
                let drive = read_node_float_param(node, "drive_db", registry).unwrap_or(0.0);
                let threshold =
                    read_node_float_param(node, "threshold_db", registry).unwrap_or(-1.5);
                warmth += norm_range(drive, 0.0, 18.0) * 0.22;
                density +=
                    norm_range(drive, 0.0, 18.0) * 0.28 + norm_range(-threshold, 0.0, 18.0) * 0.15;
            }
            NODE_KIND_FX_STEREO_IMAGER => {
                let w = read_node_float_param(node, "width", registry).unwrap_or(1.0);
                width += (w - 1.0) * 0.45;
            }
            NODE_KIND_FX_STEREO_CHORUS => {
                let mix = read_node_float_param(node, "mix", registry).unwrap_or(0.35);
                let sw = read_node_float_param(node, "stereo_width", registry).unwrap_or(1.0);
                width += mix * sw * 0.35;
                density += mix * 0.14;
                warmth += mix * 0.08;
            }
            NODE_KIND_FX_REVERB => {
                let mix = read_node_float_param(node, "mix", registry).unwrap_or(0.25);
                let room = read_node_float_param(node, "room_size", registry).unwrap_or(0.72);
                let damping = read_node_float_param(node, "damping", registry).unwrap_or(0.45);
                let rw = read_node_float_param(node, "width", registry).unwrap_or(0.85);
                width += mix * rw * 0.32;
                air += mix * (room * 0.28 + (1.0 - damping) * 0.25);
                warmth += mix * damping * 0.12;
                punch -= mix * room * 0.15;
            }
            NODE_KIND_FX_STEREO_DELAY => {
                let mix = read_node_float_param(node, "mix", registry).unwrap_or(0.25);
                let damping_hz =
                    read_node_float_param(node, "damping_hz", registry).unwrap_or(6000.0);
                width += mix * 0.22;
                air += mix * norm_range(damping_hz, 2000.0, 14000.0) * 0.18;
            }
            NODE_KIND_SYNTH_BASS => {
                let cutoff = read_node_float_param(node, "cutoff_hz", registry).unwrap_or(320.0);
                let sub_mix = read_node_float_param(node, "sub_mix", registry).unwrap_or(0.55);
                let drive = read_node_float_param(node, "drive", registry).unwrap_or(2.2);
                let env_amt =
                    read_node_float_param(node, "env_amount_hz", registry).unwrap_or(1400.0);
                let log_c =
                    norm_range(cutoff.max(20.0).log2(), 20.0_f64.log2(), 12000.0_f64.log2());
                warmth += (sub_mix - 0.5) * 0.28
                    + norm_range(drive, 1.0, 8.0) * 0.18
                    + (0.5 - log_c) * 0.22;
                brightness += (log_c - 0.45) * 0.48;
                punch += norm_range(env_amt, 0.0, 6000.0) * 0.25;
                density += sub_mix * 0.18 + norm_range(drive, 1.0, 8.0) * 0.22;
            }
            NODE_KIND_SYNTH_LEAD => {
                let cutoff = read_node_float_param(node, "cutoff_hz", registry).unwrap_or(2800.0);
                let drive = read_node_float_param(node, "drive", registry).unwrap_or(1.8);
                let detune = read_node_float_param(node, "detune_cents", registry)
                    .unwrap_or(12.0)
                    .abs();
                let attack = read_node_float_param(node, "attack_ms", registry).unwrap_or(6.0);
                let env_amt =
                    read_node_float_param(node, "filter_env_hz", registry).unwrap_or(2400.0);
                let log_c =
                    norm_range(cutoff.max(20.0).log2(), 20.0_f64.log2(), 18000.0_f64.log2());
                brightness += (log_c - 0.6) * 0.45;
                warmth += (0.6 - log_c) * 0.22 + norm_range(drive, 1.0, 8.0) * 0.16;
                punch += (1.0 - norm_range(attack, 0.5, 120.0)) * 0.18
                    + norm_range(env_amt, 0.0, 8000.0) * 0.16;
                width += norm_range(detune, 0.0, 50.0) * 0.2;
                density += norm_range(drive, 1.0, 8.0) * 0.2 + norm_range(detune, 0.0, 50.0) * 0.12;
            }
            NODE_KIND_SYNTH_PAD => {
                let cutoff = read_node_float_param(node, "cutoff_hz", registry).unwrap_or(1800.0);
                let sw = read_node_float_param(node, "stereo_width", registry).unwrap_or(0.85);
                let spread =
                    read_node_float_param(node, "unison_spread_cents", registry).unwrap_or(16.0);
                let attack = read_node_float_param(node, "attack_ms", registry).unwrap_or(320.0);
                let log_c =
                    norm_range(cutoff.max(80.0).log2(), 80.0_f64.log2(), 16000.0_f64.log2());
                brightness += (log_c - 0.55) * 0.42;
                warmth += (0.55 - log_c) * 0.25;
                width += (sw - 0.5) * 0.45 + norm_range(spread, 0.0, 50.0) * 0.18;
                density += norm_range(spread, 0.0, 50.0) * 0.22;
                punch -= norm_range(attack, 20.0, 1000.0) * 0.22;
                air += (log_c - 0.5) * 0.2 + sw * 0.1;
            }
            NODE_KIND_SYNTH_POLY => {
                let attack = read_node_float_param(node, "attack_ms", registry).unwrap_or(8.0);
                let sustain = read_node_float_param(node, "sustain", registry).unwrap_or(0.65);
                let detune = read_node_float_param(node, "detune_cents", registry)
                    .unwrap_or(8.0)
                    .abs();
                punch += (1.0 - norm_range(attack, 0.5, 150.0)) * 0.2;
                density += (sustain - 0.5) * 0.25 + norm_range(detune, 0.0, 40.0) * 0.15;
                width += norm_range(detune, 0.0, 40.0) * 0.2;
            }
            NODE_KIND_SYNTH_PLUCK => {
                let bright = read_node_float_param(node, "brightness", registry).unwrap_or(0.75);
                let damp = read_node_float_param(node, "damping", registry).unwrap_or(0.35);
                let spread = read_node_float_param(node, "stereo_spread", registry).unwrap_or(0.5);
                let body = read_node_float_param(node, "body_resonance", registry).unwrap_or(0.0);
                brightness += (bright - 0.5) * 0.45 - (damp - 0.35) * 0.25;
                warmth += (damp - 0.35) * 0.25 + body * 0.25;
                width += (spread - 0.5) * 0.4;
                air += (bright - 0.5) * 0.25 - damp * 0.15;
            }
            NODE_KIND_SYNTH_WIND => {
                let damp = read_node_float_param(node, "bore_damping", registry).unwrap_or(0.35);
                let noise = read_node_float_param(node, "blow_noise", registry).unwrap_or(0.12);
                let pressure =
                    read_node_float_param(node, "breath_pressure", registry).unwrap_or(0.75);
                warmth += (damp - 0.35) * 0.3;
                brightness -= (damp - 0.35) * 0.35;
                air += norm_range(noise, 0.0, 0.5) * 0.45 - damp * 0.15;
                density += (pressure - 0.5) * 0.25;
            }
            NODE_KIND_DRUM_KIT => {
                let snare_tone =
                    read_node_float_param(node, "snare_tone", registry).unwrap_or(0.65);
                let kick_decay =
                    read_node_float_param(node, "kick_decay_ms", registry).unwrap_or(240.0);
                let hat_decay =
                    read_node_float_param(node, "hat_decay_ms", registry).unwrap_or(180.0);
                let kick_pitch =
                    read_node_float_param(node, "kick_pitch_hz", registry).unwrap_or(46.0);
                brightness += (snare_tone - 0.5) * 0.35;
                warmth += norm_range(kick_decay, 100.0, 600.0) * 0.2;
                punch += norm_range(kick_pitch, 35.0, 90.0) * 0.22;
                air += norm_range(hat_decay, 60.0, 500.0) * 0.25;
            }
            _ => {}
        }
    }

    SemanticDimensions {
        warmth: round4(clamp01(warmth)),
        brightness: round4(clamp01(brightness)),
        punch: round4(clamp01(punch)),
        width: round4(clamp01(width)),
        density: round4(clamp01(density)),
        air: round4(clamp01(air)),
    }
}

fn compute_acoustic_dimensions(metrics: &AuditionMetrics) -> SemanticDimensions {
    let low_vs_high = metrics.low_dbfs - metrics.high_dbfs;
    let warmth = clamp01(norm_range(low_vs_high, -12.0, 24.0));

    let centroid_score = norm_range(
        metrics.spectral_centroid_hz.max(60.0).log2(),
        120.0_f64.log2(),
        8000.0_f64.log2(),
    );
    let high_vs_low = norm_range(metrics.high_dbfs - metrics.low_dbfs, -24.0, 12.0);
    let brightness = clamp01(0.65 * centroid_score + 0.35 * high_vs_low);

    let crest_score = norm_range(metrics.crest_factor_db, 4.0, 20.0);
    let attack_score = 1.0 - norm_range(metrics.attack_time_ms, 2.0, 120.0);
    let punch = clamp01(0.65 * crest_score + 0.35 * attack_score);

    let corr_width = clamp01((1.0 - metrics.stereo_correlation) * 0.5);
    let width =
        clamp01(0.65 * norm_range(metrics.stereo_width_ratio, 0.0, 0.55) + 0.35 * corr_width);

    let lufs_score = norm_range(metrics.integrated_lufs, -36.0, -6.0);
    let sustain_score = 1.0 - norm_range(metrics.crest_factor_db, 4.0, 22.0);
    let density = clamp01(0.6 * lufs_score + 0.4 * sustain_score);

    let brilliance_rel = norm_range(metrics.brilliance_dbfs - metrics.mid_dbfs, -30.0, 6.0);
    let rolloff_score = norm_range(
        metrics.spectral_rolloff_95_hz.max(200.0).log2(),
        1000.0_f64.log2(),
        16000.0_f64.log2(),
    );
    let air = clamp01(0.55 * brilliance_rel + 0.45 * rolloff_score);

    SemanticDimensions {
        warmth: round4(warmth),
        brightness: round4(brightness),
        punch: round4(punch),
        width: round4(width),
        density: round4(density),
        air: round4(air),
    }
}

fn blend_dimensions(
    acoustic: SemanticDimensions,
    whitebox: SemanticDimensions,
    audible: bool,
) -> SemanticDimensions {
    if !audible {
        return whitebox;
    }
    let wa = 0.55;
    let ww = 0.45;
    SemanticDimensions {
        warmth: round4(clamp01(wa * acoustic.warmth + ww * whitebox.warmth)),
        brightness: round4(clamp01(wa * acoustic.brightness + ww * whitebox.brightness)),
        punch: round4(clamp01(wa * acoustic.punch + ww * whitebox.punch)),
        width: round4(clamp01(wa * acoustic.width + ww * whitebox.width)),
        density: round4(clamp01(wa * acoustic.density + ww * whitebox.density)),
        air: round4(clamp01(wa * acoustic.air + ww * whitebox.air)),
    }
}

fn build_bottleneck_hints(
    dimensions: &SemanticDimensions,
    audition: &AuditionMetrics,
    nodes: &[NodeWhiteboxSummary],
) -> Vec<BottleneckHint> {
    let mut hints = Vec::new();
    if !audition.audible {
        hints.push(BottleneckHint {
            code: "track_has_no_audible_signal".to_string(),
            severity: "warning".to_string(),
            message: "轨道试听区间内无有效声学信号，当前语义维度仅基于白盒参数估算".to_string(),
            suggested_macro: None,
        });
    }
    if audition.true_peak_dbtp > -1.0 {
        hints.push(BottleneckHint {
            code: "headroom_tight".to_string(),
            severity: "warning".to_string(),
            message: format!(
                "当前 True Peak 为 {:.2} dBTP，余量较紧，大幅增益类宏观调节可能触发安全回退",
                audition.true_peak_dbtp
            ),
            suggested_macro: Some("cleaner".to_string()),
        });
    }
    if dimensions.brightness < 0.30 {
        hints.push(BottleneckHint {
            code: "dark_timbre".to_string(),
            severity: "info".to_string(),
            message: "高频能量与频谱质心偏低，听感偏暗".to_string(),
            suggested_macro: Some("brighter".to_string()),
        });
    } else if dimensions.brightness > 0.80 {
        hints.push(BottleneckHint {
            code: "harsh_high_end".to_string(),
            severity: "info".to_string(),
            message: "高频亮度较高，可适度柔化或增加温暖感以防刺耳".to_string(),
            suggested_macro: Some("warmer".to_string()),
        });
    }
    if dimensions.width < 0.22 {
        hints.push(BottleneckHint {
            code: "narrow_stereo_image".to_string(),
            severity: "info".to_string(),
            message: "立体声声像较窄，接近单声道居中".to_string(),
            suggested_macro: Some("wider".to_string()),
        });
    }
    if dimensions.punch < 0.32 {
        hints.push(BottleneckHint {
            code: "low_transient_punch".to_string(),
            severity: "info".to_string(),
            message: "瞬态冲击感偏弱，起音较平缓".to_string(),
            suggested_macro: Some("punchier".to_string()),
        });
    }
    if !nodes
        .iter()
        .any(|n| !n.bypass && n.supported_for_semantic_macros)
    {
        hints.push(BottleneckHint {
            code: "no_supported_active_nodes".to_string(),
            severity: "warning".to_string(),
            message: "轨道中缺少可被语义宏观调节映射的激活 DSP 节点".to_string(),
            suggested_macro: None,
        });
    }
    hints
}

fn level_zh(value: f64, low: &str, mid: &str, high: &str) -> &'static str {
    if value < 0.35 {
        match low {
            "偏冷" => "偏冷",
            "偏暗" => "偏暗",
            "偏柔" => "偏柔",
            "偏窄" => "偏窄",
            "偏薄" => "偏薄",
            _ => "偏干",
        }
    } else if value > 0.65 {
        match high {
            "温暖" => "温暖",
            "明亮" => "明亮",
            "有冲击力" => "有冲击力",
            "宽广" => "宽广",
            "厚实" => "厚实",
            _ => "富有空气感",
        }
    } else {
        match mid {
            "均衡" => "均衡",
            _ => "适中",
        }
    }
}

fn build_summaries(track_name: &str, dim: &SemanticDimensions, audible: bool) -> (String, String) {
    let w_zh = level_zh(dim.warmth, "偏冷", "适中", "温暖");
    let b_zh = level_zh(dim.brightness, "偏暗", "均衡", "明亮");
    let p_zh = level_zh(dim.punch, "偏柔", "适中", "有冲击力");
    let s_zh = level_zh(dim.width, "偏窄", "适中", "宽广");
    let d_zh = level_zh(dim.density, "偏薄", "适中", "厚实");
    let a_zh = level_zh(dim.air, "偏干", "适中", "富有空气感");
    let source_zh = if audible {
        "白盒参数+离线试听"
    } else {
        "白盒参数估算"
    };
    let summary_zh = format!(
        "轨道「{track_name}」（{source_zh}）：温度{w_zh}({:.2})、亮度{b_zh}({:.2})、冲击力{p_zh}({:.2})、声场{s_zh}({:.2})、密度{d_zh}({:.2})、空气感{a_zh}({:.2})。",
        dim.warmth, dim.brightness, dim.punch, dim.width, dim.density, dim.air
    );
    let source_en = if audible {
        "whitebox+offline-audition"
    } else {
        "whitebox-estimate"
    };
    let summary_en = format!(
        "Track '{track_name}' ({source_en}): warmth={:.2}, brightness={:.2}, punch={:.2}, width={:.2}, density={:.2}, air={:.2}.",
        dim.warmth, dim.brightness, dim.punch, dim.width, dim.density, dim.air
    );
    (summary_zh, summary_en)
}

pub fn extract_track_semantic_description(
    project: &Project,
    track_id: TrackId,
    registry: &DspNodeRegistry,
    options: AuditionOptions,
    mode: ExecutionMode,
) -> Result<SemanticTimbreDescription, McpError> {
    let track = project
        .tracks
        .get(&track_id)
        .ok_or_else(|| McpError::EntityNotFound(format!("track {} not found", track_id.get())))?;

    if !options.max_duration_secs.is_finite() || options.max_duration_secs <= 0.0 {
        return Err(McpError::TelemetryInvalid(
            "max_duration_secs must be finite and greater than zero".to_string(),
        ));
    }

    let (isolated_project, tick_range, used_synthetic) = build_isolated_audition_project(
        project,
        track_id,
        registry,
        options.start_tick,
        options.end_tick,
    )?;

    let (start_sample, end_sample) = if let Some(tempo_map) = &isolated_project.tempo_map {
        let integrator = TempoIntegrator::compile(tempo_map.clone(), options.sample_rate)
            .map_err(|err| McpError::TelemetryInvalid(format!("invalid tempo map: {err}")))?;
        let s = integrator
            .tick_to_sample(tick_range.start(), RoundingMode::Nearest)
            .map_err(|err| McpError::TelemetryInvalid(format!("invalid tempo map: {err}")))?;
        let e = integrator
            .tick_to_sample(tick_range.end(), RoundingMode::Nearest)
            .map_err(|err| McpError::TelemetryInvalid(format!("invalid tempo map: {err}")))?;
        (s, e)
    } else {
        let sample_range = isolated_project.timebase.tick_range_to_sample_range(
            tick_range,
            options.sample_rate,
            RoundingMode::Nearest,
        )?;
        (sample_range.start(), sample_range.end())
    };

    let frame_count = end_sample.get().saturating_sub(start_sample.get());
    if frame_count == 0 {
        return Err(McpError::TelemetryInvalid(
            "audition sample range resolved to zero frames".to_string(),
        ));
    }
    let duration_secs = (frame_count as f64) / (options.sample_rate.get() as f64);
    if duration_secs > options.max_duration_secs {
        return Err(McpError::TelemetryInvalid(format!(
            "audition duration {duration_secs:.3}s exceeds limit {:.3}s",
            options.max_duration_secs
        )));
    }

    let buffer = OfflineRenderer::render_buffer(
        &isolated_project,
        options.sample_rate,
        options.seed,
        start_sample,
        end_sample,
        registry,
    )?;
    let report = analyze_stereo_detailed_report(&buffer.left, &buffer.right, options.sample_rate);
    let (stereo_width_ratio, stereo_correlation) =
        compute_stereo_stats(&buffer.left, &buffer.right);

    let (
        spectral_centroid_hz,
        spectral_rolloff_85_hz,
        spectral_rolloff_95_hz,
        crest_factor_db,
        attack_time_ms,
    ) = if let Some(ext) = &report.acoustic_features {
        (
            ext.spectral_centroid_hz,
            ext.spectral_rolloff_85_hz,
            ext.spectral_rolloff_95_hz,
            ext.envelope_profile.crest_factor_db,
            ext.envelope_profile.attack_time_ms,
        )
    } else {
        (0.0, 0.0, 0.0, 0.0, 0.0)
    };

    let audible =
        report.core.rms_dbfs > AUDIBLE_RMS_THRESHOLD_DBFS && report.core.nan_inf_count == 0;

    let audition = AuditionMetrics {
        sample_rate_hz: options.sample_rate.get(),
        frame_count: report.core.frame_count,
        start_tick: tick_range.start().get(),
        end_tick: tick_range.end().get(),
        audible,
        used_synthetic_audition_clip: used_synthetic,
        rms_dbfs: round4(report.core.rms_dbfs),
        peak_dbfs: round4(report.core.peak_dbfs),
        true_peak_dbtp: round4(report.true_peak_dbtp),
        integrated_lufs: round4(report.integrated_lufs),
        nan_inf_count: report.core.nan_inf_count,
        clip_sample_count: report.core.clip_sample_count,
        spectral_centroid_hz: round4(spectral_centroid_hz),
        spectral_rolloff_85_hz: round4(spectral_rolloff_85_hz),
        spectral_rolloff_95_hz: round4(spectral_rolloff_95_hz),
        crest_factor_db: round4(crest_factor_db),
        attack_time_ms: round4(attack_time_ms),
        stereo_width_ratio: round4(stereo_width_ratio),
        stereo_correlation: round4(stereo_correlation),
        low_dbfs: round4(report.core.band_energies.low_dbfs),
        mid_dbfs: round4(report.core.band_energies.mid_dbfs),
        high_dbfs: round4(report.core.band_energies.high_dbfs),
        brilliance_dbfs: round4(report.spectral_bands.brilliance_dbfs),
    };

    let supported_kinds = supported_semantic_node_kinds();
    let nodes: Vec<NodeWhiteboxSummary> = track
        .patch
        .nodes
        .values()
        .map(|node| {
            let category = registry
                .descriptor(&node.kind)
                .map(|d| match d.category {
                    NodeCategory::Instrument => "instrument",
                    NodeCategory::Fx => "fx",
                    NodeCategory::Utility => "utility",
                })
                .unwrap_or("unknown");
            NodeWhiteboxSummary {
                node_id: node.id.get(),
                kind: node.kind.as_str().to_string(),
                category: category.to_string(),
                bypass: node.bypass,
                supported_for_semantic_macros: supported_kinds.contains(&node.kind.as_str()),
                explicit_param_count: node.params.len(),
            }
        })
        .collect();

    let whitebox_dim = compute_whitebox_dimensions(track, registry);
    let acoustic_dim = compute_acoustic_dimensions(&audition);
    let dimensions = blend_dimensions(acoustic_dim, whitebox_dim, audible);
    let bottleneck_hints = build_bottleneck_hints(&dimensions, &audition, &nodes);
    let (summary_zh, summary_en) = build_summaries(track.name.as_str(), &dimensions, audible);

    Ok(SemanticTimbreDescription {
        track_id: track.id.get(),
        track_name: track.name.as_str().to_string(),
        revision: project.revision.get(),
        mode,
        dimensions,
        summary_zh,
        summary_en,
        bottleneck_hints,
        audition,
        nodes,
    })
}
