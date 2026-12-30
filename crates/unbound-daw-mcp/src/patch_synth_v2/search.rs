use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use unbound_app::control_plane::{CancellationToken, JobProgressReporter};
use unbound_daw_core::bus::Command;
use unbound_daw_core::id::{IdAllocator, TrackId};
use unbound_daw_core::model::{
    BusTarget, GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, Pan, Project, Track,
};
use unbound_daw_core::patch::{
    FiniteF64, NodeKindId, NonEmptyString, ParamKey, ParamSpec, ParamValue, PatchEdge, PatchGraph,
    PatchNode, PortName, PortRef,
};
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, PPQ, SampleFrame, SampleRate, Tick, TickDuration, TimeSignature, Timebase,
};
use unbound_daw_dsp::audio_clip::AudioAssetStore;
use unbound_daw_dsp::offline::OfflineRenderer;
use unbound_daw_dsp::registry::{DspNodeDescriptor, DspNodeRegistry, ParamCurve};
use unbound_daw_dsp::{NODE_KIND_OUTPUT, PORT_AUDIO_IN, PORT_AUDIO_OUT, RenderSeed};

use crate::error::McpError;
use crate::patch_synth_v2::catalog::{EngineFamily, inventory_engines};
use crate::patch_synth_v2::features::{
    AudioFeatureVector, ResidualBreakdown, compute_feature_residuals, extract_audio_features,
};
use crate::patch_synth_v2::selector::rank_candidate_engines;
use crate::service::McpSessionHost;
use crate::tools::ExecutionMode;

pub const DEFAULT_MAX_BUDGET_EVALS: usize = 36;
pub const HARD_MAX_BUDGET_EVALS: usize = 256;
pub const DEFAULT_TOP_K_ENGINES: usize = 3;
pub const HARD_TOP_K_ENGINES: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DomainFit {
    InDomain,
    PartialFit,
    OutOfDomain,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OutOfDomainDiagnostic {
    pub domain_fit: DomainFit,
    pub confidence: f64,
    pub residuals: ResidualBreakdown,
    pub reasons: Vec<String>,
    pub suggested_next_steps: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EngineSearchCandidate {
    pub engine_kind: String,
    pub family: EngineFamily,
    pub prior_score: f64,
    pub best_distance: f64,
    pub evaluations: usize,
    pub best_params: BTreeMap<String, ParamValue>,
    pub residuals: ResidualBreakdown,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatchAudioOptions {
    pub sample_rate_hz: u32,
    pub seed: u64,
    pub max_budget_evals: usize,
    pub top_k_engines: usize,
    pub allowed_families: Vec<EngineFamily>,
    pub note_pitch_override: Option<u8>,
    pub note_velocity: u8,
    pub render_duration_secs: Option<f64>,
    pub apply_to_track_id: Option<TrackId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MatchAudioResult {
    pub best_engine_kind: String,
    pub best_engine_family: EngineFamily,
    pub best_params: BTreeMap<String, ParamValue>,
    pub best_distance: f64,
    pub total_evaluations: usize,
    pub seed: u64,
    pub detected_midi_pitch: u8,
    pub target_features: AudioFeatureVector,
    pub matched_features: AudioFeatureVector,
    pub domain_diagnostic: OutOfDomainDiagnostic,
    pub candidate_ranking: Vec<EngineSearchCandidate>,
    pub patch_graph: PatchGraph,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub apply_to_track_id: Option<TrackId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub apply_command: Option<Command>,
}

struct DetRng {
    state: u64,
}

impl DetRng {
    fn new(seed: u64) -> Self {
        Self {
            state: seed ^ 0x9E37_79B9_7F4A_7C15,
        }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / ((1u64 << 53) as f64)
    }
}

fn check_cancelled(cancel: Option<&CancellationToken>) -> Result<(), McpError> {
    if cancel.is_some_and(CancellationToken::is_cancelled) {
        return Err(McpError::Cancelled(
            "patch_v2_match_audio job cancelled".to_string(),
        ));
    }
    Ok(())
}

fn hz_to_midi_pitch(freq_hz: f64) -> u8 {
    if !freq_hz.is_finite() || freq_hz <= 20.0 {
        return 60;
    }
    let midi = 69.0 + 12.0 * (freq_hz / 440.0).log2();
    midi.round().clamp(24.0, 108.0) as u8
}

pub fn build_single_instrument_patch(
    engine_kind: &str,
    params: &BTreeMap<String, ParamValue>,
    alloc: &mut IdAllocator,
) -> Result<PatchGraph, McpError> {
    let inst_id = alloc
        .allocate_patch_node()
        .map_err(|err| McpError::Bus(err.into()))?;
    let out_id = alloc
        .allocate_patch_node()
        .map_err(|err| McpError::Bus(err.into()))?;
    let edge_id = alloc
        .allocate_patch_edge()
        .map_err(|err| McpError::Bus(err.into()))?;

    let mut parsed_params = BTreeMap::new();
    for (k, v) in params {
        let key = ParamKey::new(k.as_str())
            .map_err(|err| McpError::invalid_field("params", err.to_string()))?;
        parsed_params.insert(key, v.clone());
    }

    let out_node = PatchNode {
        id: out_id,
        kind: NodeKindId::new(NODE_KIND_OUTPUT)?,
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    };
    let inst_node = PatchNode {
        id: inst_id,
        kind: NodeKindId::new(engine_kind)?,
        bypass: false,
        params: parsed_params,
        extra_fields: BTreeMap::new(),
    };
    let edge = PatchEdge {
        id: edge_id,
        from: PortRef {
            node_id: inst_id,
            port: PortName::new(PORT_AUDIO_OUT)?,
        },
        to: PortRef {
            node_id: out_id,
            port: PortName::new(PORT_AUDIO_IN)?,
        },
        extra_fields: BTreeMap::new(),
    };

    let mut graph = PatchGraph::new(out_node);
    graph.nodes.insert(inst_id, inst_node);
    graph.edges.insert(edge_id, edge);
    Ok(graph)
}

pub fn apply_matched_patch_to_track(
    host: &mut McpSessionHost,
    track_id: TrackId,
    patch: PatchGraph,
    label: Option<String>,
    mode: ExecutionMode,
) -> Result<Value, McpError> {
    let tx_label = NonEmptyString::new(
        label.unwrap_or_else(|| format!("Apply Audio-to-Patch v2 to track {}", track_id.get())),
    )
    .map_err(|err| McpError::invalid_field("label", err.to_string()))?;
    host.execute_commands(
        tx_label,
        vec![Command::ReplaceTrackPatch { track_id, patch }],
        None,
        mode,
    )
}

struct CandidateRenderEnv<'a> {
    sample_rate: SampleRate,
    seed: u64,
    registry: &'a DspNodeRegistry,
    assets: &'a AudioAssetStore,
}

fn render_candidate_audio(
    engine_kind: &str,
    params: &BTreeMap<String, ParamValue>,
    midi_pitch: u8,
    velocity: u8,
    duration_secs: f64,
    env: &CandidateRenderEnv<'_>,
) -> Result<Vec<f32>, McpError> {
    let timebase = Timebase::new(
        BpmMilli::new(120_000)?,
        TimeSignature::new(4, BeatUnit::Quarter)?,
    );
    let mut project = Project::new(NonEmptyString::new("PatchV2Eval")?, timebase);
    let track_id = project
        .id_allocator
        .allocate_track()
        .map_err(|err| McpError::Bus(err.into()))?;
    let clip_id = project
        .id_allocator
        .allocate_clip()
        .map_err(|err| McpError::Bus(err.into()))?;
    let note_id = project
        .id_allocator
        .allocate_note()
        .map_err(|err| McpError::Bus(err.into()))?;
    let patch = build_single_instrument_patch(engine_kind, params, &mut project.id_allocator)?;

    let total_ticks = ((duration_secs * 2.0 * PPQ as f64).round() as u64).max(PPQ);
    let note_ticks = ((total_ticks as f64 * 0.72).round() as u64).max(PPQ / 2);

    let mut notes = BTreeMap::new();
    notes.insert(
        note_id,
        MidiNote {
            id: note_id,
            start_offset: Tick::ZERO,
            duration: TickDuration::new(note_ticks)?,
            pitch: MidiPitch::new(midi_pitch)?,
            velocity: MidiVelocity::new(velocity)?,
            extra_fields: BTreeMap::new(),
        },
    );

    let mut clips = BTreeMap::new();
    clips.insert(
        clip_id,
        MidiClip {
            id: clip_id,
            name: NonEmptyString::new("Eval")?,
            start: Tick::ZERO,
            duration: TickDuration::new(total_ticks)?,
            notes,
            extra_fields: BTreeMap::new(),
        },
    );

    project.tracks.insert(
        track_id,
        Track {
            id: track_id,
            name: NonEmptyString::new("EvalTrack")?,
            mute: false,
            solo: false,
            gain_db: GainDb::new(0.0)?,
            pan: Pan::new(0.0)?,
            color_index: 0,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: Default::default(),
            patch,
            clips,
            audio_clips: BTreeMap::new(),
            freeze_state: Default::default(),
            extra_fields: BTreeMap::new(),
        },
    );

    let frames = ((duration_secs * f64::from(env.sample_rate.get())).round() as u64).max(512);
    let arc_project = Arc::new(project);
    let rendered = OfflineRenderer::render_buffer_with_assets(
        &arc_project,
        env.sample_rate,
        RenderSeed::new(env.seed),
        SampleFrame::new(0),
        SampleFrame::new(frames),
        env.registry,
        env.assets,
    )?;

    let mut mono = Vec::with_capacity(rendered.left.len());
    for (&l, &r) in rendered.left.iter().zip(rendered.right.iter()) {
        mono.push(0.5 * (l + r));
    }
    Ok(mono)
}

fn encode_norm(value: f64, min: f64, max: f64, curve: ParamCurve) -> f64 {
    if max <= min {
        return 0.0;
    }
    let clamped = value.clamp(min, max);
    match curve {
        ParamCurve::Logarithmic if min > 0.0 => {
            ((clamped / min).ln() / (max / min).ln()).clamp(0.0, 1.0)
        }
        _ => ((clamped - min) / (max - min)).clamp(0.0, 1.0),
    }
}

fn decode_norm(u: f64, min: f64, max: f64, curve: ParamCurve) -> f64 {
    let t = u.clamp(0.0, 1.0);
    match curve {
        ParamCurve::Logarithmic if min > 0.0 => min * (max / min).powf(t),
        _ => min + t * (max - min),
    }
}

fn initial_params_from_target(
    desc: &DspNodeDescriptor,
    target: &AudioFeatureVector,
) -> BTreeMap<String, ParamValue> {
    let mut map = BTreeMap::new();
    for meta in &desc.params {
        let key = meta.key.as_str();
        let mut val = meta.default_value.clone();
        if let ParamSpec::Float { min, max, .. } = meta.value_spec {
            let lo = min.get();
            let hi = max.get();
            let suggested = match key {
                "attack_ms" => Some(target.attack_time_ms.clamp(lo, hi)),
                "decay_ms" => Some(target.decay_time_ms.clamp(lo, hi)),
                "sustain" => Some(target.sustain_ratio.clamp(lo, hi)),
                "cutoff_hz" => Some((target.spectral_centroid_hz * 1.6).clamp(lo, hi)),
                "brightness" => Some((target.spectral_centroid_hz / 4_500.0).clamp(lo, hi)),
                "damping" => Some((1.0 - (target.spectral_centroid_hz / 5_000.0)).clamp(lo, hi)),
                "gain" => Some(0.85_f64.clamp(lo, hi)),
                _ => None,
            };
            if let Some(f) = suggested.and_then(|s| FiniteF64::new(s).ok()) {
                val = ParamValue::Float(f);
            }
        }
        map.insert(key.to_string(), val);
    }
    map
}

fn perturb_params(
    desc: &DspNodeDescriptor,
    base: &BTreeMap<String, ParamValue>,
    radius: f64,
    rng: &mut DetRng,
) -> BTreeMap<String, ParamValue> {
    let mut next = base.clone();
    for meta in &desc.params {
        let key = meta.key.as_str();
        if key == "gain" {
            continue;
        }
        match &meta.value_spec {
            ParamSpec::Float { min, max, .. } => {
                let lo = min.get();
                let hi = max.get();
                let cur = match base.get(key) {
                    Some(ParamValue::Float(f)) => f.get(),
                    _ => match &meta.default_value {
                        ParamValue::Float(f) => f.get(),
                        _ => lo,
                    },
                };
                let cur_u = encode_norm(cur, lo, hi, meta.curve);
                let delta = (rng.next_unit() * 2.0 - 1.0) * radius;
                let new_u = (cur_u + delta).clamp(0.0, 1.0);
                let new_val = decode_norm(new_u, lo, hi, meta.curve);
                if let Ok(f) = FiniteF64::new(new_val) {
                    next.insert(key.to_string(), ParamValue::Float(f));
                }
            }
            ParamSpec::Enum { variants, .. } if !variants.is_empty() => {
                if rng.next_unit() < radius.min(0.45) {
                    let idx = (rng.next_u64() as usize) % variants.len();
                    next.insert(key.to_string(), ParamValue::Enum(variants[idx].clone()));
                }
            }
            ParamSpec::Bool { .. } => {
                if rng.next_unit() < radius * 0.35 {
                    let cur = matches!(base.get(key), Some(ParamValue::Bool(true)));
                    next.insert(key.to_string(), ParamValue::Bool(!cur));
                }
            }
            _ => {}
        }
    }
    next
}

fn diagnose_domain_fit(
    target: &AudioFeatureVector,
    residuals: &ResidualBreakdown,
) -> OutOfDomainDiagnostic {
    let mut reasons = Vec::new();
    let mut next_steps = Vec::new();

    let broadband_noise = target.spectral_flatness > 0.52 && target.harmonic_ratio < 0.32;
    let weak_pitch = target.fundamental_hz.is_none() || target.fundamental_confidence < 0.25;

    if broadband_noise {
        reasons.push(format!(
            "target signal is predominantly broadband or inharmonic noise (flatness {:.2}, harmonic_ratio {:.2}) outside pitched synthesizer domains",
            target.spectral_flatness, target.harmonic_ratio
        ));
    }
    if weak_pitch && target.harmonic_ratio < 0.35 {
        reasons.push(
            "no stable pitched fundamental detected; target behaves like non-pitched percussion, noise, or speech texture"
                .to_string(),
        );
    }
    if residuals.spectral_residual > 0.45 {
        reasons.push(format!(
            "spectral residual ({:.3}) remains elevated after multi-engine optimization",
            residuals.spectral_residual
        ));
    }
    if residuals.envelope_residual > 0.45 {
        reasons.push(format!(
            "envelope residual ({:.3}) indicates transient or contour dynamics beyond single-voice envelope shaping",
            residuals.envelope_residual
        ));
    }
    if residuals.harmonic_residual > 0.42 {
        reasons.push(format!(
            "harmonic/inharmonicity residual ({:.3}) exceeds single-engine tonal match threshold",
            residuals.harmonic_residual
        ));
    }

    let domain_fit = if broadband_noise || residuals.total_distance > 0.48 {
        next_steps.push(
            "consider sampler-based reproduction or layering percussive/noise FX rather than a single pitched synth"
                .to_string(),
        );
        DomainFit::OutOfDomain
    } else if residuals.total_distance > 0.26 || !reasons.is_empty() {
        next_steps.push(
            "add post-synth EQ, filter, or saturation FX nodes or increase max_budget_evals for finer convergence"
                .to_string(),
        );
        DomainFit::PartialFit
    } else {
        reasons.push("all acoustic residuals are within in-domain synthesis bounds".to_string());
        next_steps.push(
            "run daw.patch_v2_verify_playability before committing to the target track".to_string(),
        );
        DomainFit::InDomain
    };

    let confidence = (1.0 - residuals.total_distance).clamp(0.0, 1.0);

    OutOfDomainDiagnostic {
        domain_fit,
        confidence,
        residuals: residuals.clone(),
        reasons,
        suggested_next_steps: next_steps,
    }
}

pub fn run_multi_engine_patch_match(
    target_mono: &[f32],
    sample_rate: SampleRate,
    registry: &DspNodeRegistry,
    options: &MatchAudioOptions,
    cancel: Option<&CancellationToken>,
    progress: Option<&JobProgressReporter>,
) -> Result<MatchAudioResult, McpError> {
    check_cancelled(cancel)?;
    if target_mono.is_empty() {
        return Err(McpError::invalid_params("target audio must not be empty"));
    }

    if let Some(reporter) = progress {
        reporter.report(
            0.05,
            Some("extracting_features".to_string()),
            Some("extracting multi-dimensional target audio features".to_string()),
        );
    }

    let target_features = extract_audio_features(target_mono, sample_rate);
    let detected_midi_pitch = options
        .note_pitch_override
        .unwrap_or_else(|| target_features.fundamental_hz.map_or(60, hz_to_midi_pitch));

    let catalog = inventory_engines(registry, None);
    let allowed = if options.allowed_families.is_empty() {
        None
    } else {
        Some(options.allowed_families.as_slice())
    };
    let top_k = options.top_k_engines.clamp(1, HARD_TOP_K_ENGINES);
    let ranked_priors = rank_candidate_engines(&catalog, &target_features, allowed, top_k);
    if ranked_priors.is_empty() {
        return Err(McpError::invalid_params(
            "no matching instrument engines available in registry",
        ));
    }

    let total_budget = options.max_budget_evals.clamp(4, HARD_MAX_BUDGET_EVALS);
    let eval_duration = options
        .render_duration_secs
        .unwrap_or_else(|| target_features.duration_secs.clamp(0.35, 1.10))
        .clamp(0.20, 2.50);

    let assets = AudioAssetStore::new();
    let mut rng = DetRng::new(options.seed);
    let mut total_evals = 0usize;
    let mut candidates = Vec::with_capacity(ranked_priors.len());

    let mut global_best_engine = String::new();
    let mut global_best_family = EngineFamily::Subtractive;
    let mut global_best_params = BTreeMap::new();
    let mut global_best_distance = f64::INFINITY;
    let mut global_best_features = target_features.clone();
    let mut global_best_residuals = ResidualBreakdown {
        total_distance: 1.0,
        spectral_residual: 1.0,
        envelope_residual: 1.0,
        harmonic_residual: 1.0,
        pitch_residual: 1.0,
        temporal_residual: 1.0,
    };

    let n_engines = ranked_priors.len();
    let base_per_engine = (total_budget / n_engines).max(2);
    let extra_budget = total_budget.saturating_sub(base_per_engine * n_engines);

    for (eng_idx, prior) in ranked_priors.iter().enumerate() {
        check_cancelled(cancel)?;
        let Some(desc) = registry.descriptor_by_str(&prior.engine_kind) else {
            continue;
        };
        let eng_budget = base_per_engine + usize::from(eng_idx < extra_budget);
        let init_params = initial_params_from_target(desc, &target_features);

        let mut best_params = init_params.clone();
        let mut best_dist = f64::INFINITY;
        let mut best_res = global_best_residuals.clone();
        let mut best_feat = target_features.clone();
        let mut eng_evals = 0usize;

        for step in 0..eng_budget {
            check_cancelled(cancel)?;
            let candidate_params = if step == 0 {
                init_params.clone()
            } else if step * 2 < eng_budget {
                perturb_params(desc, &init_params, 0.75, &mut rng)
            } else {
                let refine_progress =
                    (step - eng_budget / 2) as f64 / (eng_budget - eng_budget / 2).max(1) as f64;
                let radius = (0.35 * (1.0 - 0.85 * refine_progress)).max(0.05);
                perturb_params(desc, &best_params, radius, &mut rng)
            };

            let render_env = CandidateRenderEnv {
                sample_rate,
                seed: options.seed,
                registry,
                assets: &assets,
            };
            let mono = render_candidate_audio(
                &prior.engine_kind,
                &candidate_params,
                detected_midi_pitch,
                options.note_velocity,
                eval_duration,
                &render_env,
            )?;
            let feat = extract_audio_features(&mono, sample_rate);
            let res = compute_feature_residuals(&target_features, &feat);
            eng_evals += 1;
            total_evals += 1;

            if res.total_distance < best_dist {
                best_dist = res.total_distance;
                best_params = candidate_params;
                best_res = res;
                best_feat = feat;
            }

            if let Some(reporter) = progress {
                let ratio =
                    0.10 + 0.85 * (total_evals as f32 / total_budget.max(1) as f32).min(1.0);
                reporter.report(
                    ratio,
                    Some("optimizing_engines".to_string()),
                    Some(format!(
                        "evaluated {total_evals}/{total_budget} ({} best={:.3})",
                        prior.engine_kind, best_dist
                    )),
                );
            }
        }

        if best_dist < global_best_distance {
            global_best_distance = best_dist;
            global_best_engine = prior.engine_kind.clone();
            global_best_family = prior.family;
            global_best_params = best_params.clone();
            global_best_features = best_feat;
            global_best_residuals = best_res.clone();
        }

        candidates.push(EngineSearchCandidate {
            engine_kind: prior.engine_kind.clone(),
            family: prior.family,
            prior_score: prior.prior_score,
            best_distance: best_dist,
            evaluations: eng_evals,
            best_params,
            residuals: best_res,
        });
    }

    candidates.sort_by(|a, b| {
        a.best_distance
            .total_cmp(&b.best_distance)
            .then_with(|| a.engine_kind.cmp(&b.engine_kind))
    });

    let mut alloc = IdAllocator::new();
    let patch_graph =
        build_single_instrument_patch(&global_best_engine, &global_best_params, &mut alloc)?;
    let apply_command = options
        .apply_to_track_id
        .map(|track_id| Command::ReplaceTrackPatch {
            track_id,
            patch: patch_graph.clone(),
        });
    let domain_diagnostic = diagnose_domain_fit(&target_features, &global_best_residuals);

    if let Some(reporter) = progress {
        reporter.report(
            1.0,
            Some("completed".to_string()),
            Some(format!(
                "best engine {global_best_engine} (distance={global_best_distance:.3})"
            )),
        );
    }

    Ok(MatchAudioResult {
        best_engine_kind: global_best_engine,
        best_engine_family: global_best_family,
        best_params: global_best_params,
        best_distance: global_best_distance,
        total_evaluations: total_evals,
        seed: options.seed,
        detected_midi_pitch,
        target_features,
        matched_features: global_best_features,
        domain_diagnostic,
        candidate_ranking: candidates,
        patch_graph,
        apply_to_track_id: options.apply_to_track_id,
        apply_command,
    })
}
