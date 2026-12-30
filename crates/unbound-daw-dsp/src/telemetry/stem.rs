use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::sync::Arc;

use unbound_daw_core::freeze::{StemTelemetryReport, TrackFreezeState};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::{Project, Track};
use unbound_daw_core::timebase::{SampleFrame, SampleRate};

use crate::audio_clip::AudioAssetStore;
use crate::kernel::{BlockOutput, RenderKernel};
use crate::plan::CompiledRenderPlan;
use crate::registry::{
    DspNodeRegistry, NODE_KIND_DRUM_DESIGNER, NODE_KIND_DRUM_KIT,
    NODE_KIND_FX_ADAPTIVE_MUSIC_STUDIO, NODE_KIND_FX_ANALOG_FILTERBANK_STUDIO,
    NODE_KIND_FX_ANALOG_SATURATOR, NODE_KIND_FX_BROADCAST_LOUDNESS_QC,
    NODE_KIND_FX_CHANNEL_VOCODER_STUDIO, NODE_KIND_FX_CHORUS_ENSEMBLE, NODE_KIND_FX_COMPRESSOR,
    NODE_KIND_FX_CONTROL_ROOM_MONITOR, NODE_KIND_FX_CONTROL_SURFACE_TAKEOVER,
    NODE_KIND_FX_DJ_STEM_STUDIO, NODE_KIND_FX_DRUM_TRIGGER_STUDIO,
    NODE_KIND_FX_EXPRESSION_MAP_STUDIO, NODE_KIND_FX_FILM_SCORING_CUE,
    NODE_KIND_FX_GUITAR_TAB_STUDIO, NODE_KIND_FX_LOFI_BITCRUSHER, NODE_KIND_FX_MID_SIDE_EQ,
    NODE_KIND_FX_MULTI_PHASER, NODE_KIND_FX_MULTIBAND_COMP,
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
};
use crate::telemetry::analyze_stereo_slices_detailed;
use crate::{BLOCK_FRAMES, DspError, RenderSeed};

pub const STEM_CPU_BASE_WEIGHT: f64 = 1.0;
pub const STEM_CPU_SAVING_RATIO_MAX: f64 = 0.95;
pub const STEM_FREEZE_RECOMMEND_MIN_NODES: u32 = 3;
pub const STEM_FREEZE_RECOMMEND_MIN_SAVING_RATIO: f32 = 0.35;

pub fn node_kind_cpu_weight(kind: &str) -> f64 {
    match kind {
        NODE_KIND_OUTPUT => 0.0,
        NODE_KIND_SYNTH_GRANULAR => 0.90,
        NODE_KIND_SYNTH_WAVETABLE | NODE_KIND_FX_REVERB_SUITE => 0.85,
        NODE_KIND_SYNTH_PHYS_MODEL
        | NODE_KIND_SYNTH_PHYS_MODEL_STUDIO
        | NODE_KIND_SYNTH_FM_ADDITIVE_STUDIO
        | NODE_KIND_SYNTH_ELECTRIC_PIANO_STUDIO => 0.80,
        NODE_KIND_DRUM_DESIGNER | NODE_KIND_FX_PITCH_CORRECT => 0.75,
        NODE_KIND_FX_VOCAL_PITCH_HARMONY_STUDIO => 0.78,
        NODE_KIND_FX_CHANNEL_VOCODER_STUDIO => 0.76,
        NODE_KIND_SYNTH_FM4 => 0.70,
        NODE_KIND_FX_MULTITAP_BBD_MOD | NODE_KIND_FX_DRUM_TRIGGER_STUDIO => 0.72,
        NODE_KIND_FX_DJ_STEM_STUDIO => 0.82,
        NODE_KIND_SYNTH_TONEWHEEL_ORGAN_STUDIO => 0.76,
        NODE_KIND_FX_ANALOG_FILTERBANK_STUDIO => 0.74,
        NODE_KIND_FX_CONTROL_SURFACE_TAKEOVER => 0.18,
        NODE_KIND_FX_BROADCAST_LOUDNESS_QC => 0.58,
        NODE_KIND_FX_SESSION_LAUNCH_STUDIO => 0.78,
        NODE_KIND_FX_CONTROL_ROOM_MONITOR => 0.34,
        NODE_KIND_FX_SYNC_AUDITION => 0.42,
        NODE_KIND_SYNTH_MICROTONAL_TUNING_STUDIO => 0.32,
        NODE_KIND_FX_SPATIAL_STUDIO => 0.72,
        NODE_KIND_INST_MULTISAMPLE_BUILDER => 0.82,
        NODE_KIND_FX_SPECTRAL_DYNAMICS_STUDIO => 0.70,
        NODE_KIND_FX_MULTIBAND_SATURATOR_STUDIO => 0.62,
        NODE_KIND_SYNTH_ACOUSTIC_DRUM_STUDIO => 0.78,
        NODE_KIND_FX_GUITAR_TAB_STUDIO => 0.42,
        NODE_KIND_FX_EXPRESSION_MAP_STUDIO => 0.42,
        NODE_KIND_FX_FILM_SCORING_CUE => 0.38,
        NODE_KIND_FX_ADAPTIVE_MUSIC_STUDIO => 0.52,
        NODE_KIND_SYNTH_PAD | NODE_KIND_SYNTH_GRANULAR_MORPH => 0.65,
        NODE_KIND_FX_REVERB => 0.60,
        NODE_KIND_SYNTH_POLY | NODE_KIND_SYNTH_WIND | NODE_KIND_FX_MULTIBAND_COMP => 0.55,
        NODE_KIND_SYNTH_PLUCK
        | NODE_KIND_FX_ANALOG_SATURATOR
        | NODE_KIND_FX_TAPE_CONSOLE_STUDIO => 0.50,
        NODE_KIND_SYNTH_LEAD | NODE_KIND_DRUM_KIT => 0.45,
        NODE_KIND_SYNTH_BASS | NODE_KIND_FX_TAPE_DELAY => 0.40,
        NODE_KIND_FX_CHORUS_ENSEMBLE => 0.38,
        NODE_KIND_FX_STEREO_CHORUS | NODE_KIND_FX_STEREO_FLANGER | NODE_KIND_FX_MULTI_PHASER => {
            0.35
        }
        NODE_KIND_FX_MID_SIDE_EQ => 0.32,
        NODE_KIND_FX_STEREO_DELAY => 0.30,
        NODE_KIND_FX_TRANSIENT_SHAPER => 0.28,
        NODE_KIND_FX_COMPRESSOR => 0.25,
        NODE_KIND_FX_PARAMETRIC_EQ | NODE_KIND_FX_LOFI_BITCRUSHER => 0.22,
        NODE_KIND_FX_SOFT_LIMITER => 0.20,
        NODE_KIND_FX_SVF_FILTER => 0.15,
        NODE_KIND_FX_STEREO_IMAGER => 0.12,
        _ => 0.25,
    }
}

pub fn count_active_dsp_nodes(track: &Track) -> u32 {
    if matches!(track.freeze_state, TrackFreezeState::Frozen(_)) {
        return 0;
    }
    let count = track
        .patch
        .nodes
        .values()
        .filter(|node| !node.bypass && node.kind.as_str() != NODE_KIND_OUTPUT)
        .count();
    u32::try_from(count).unwrap_or(u32::MAX)
}

pub fn estimate_track_cpu_saving_ratio(track: &Track) -> f32 {
    if matches!(track.freeze_state, TrackFreezeState::Frozen(_)) {
        return 0.0;
    }
    let mut total_weight = 0.0_f64;
    for node in track.patch.nodes.values() {
        if !node.bypass {
            total_weight += node_kind_cpu_weight(node.kind.as_str());
        }
    }
    if total_weight <= 0.0 {
        return 0.0;
    }
    let ratio = (total_weight / (total_weight + STEM_CPU_BASE_WEIGHT))
        .clamp(0.0, STEM_CPU_SAVING_RATIO_MAX);
    ratio as f32
}

pub fn recommend_track_freeze(
    track: &Track,
    active_dsp_nodes: u32,
    estimated_cpu_saving_ratio: f32,
) -> bool {
    if matches!(track.freeze_state, TrackFreezeState::Frozen(_)) || active_dsp_nodes == 0 {
        return false;
    }
    active_dsp_nodes >= STEM_FREEZE_RECOMMEND_MIN_NODES
        || estimated_cpu_saving_ratio >= STEM_FREEZE_RECOMMEND_MIN_SAVING_RATIO
}

pub fn analyze_track_stem(
    track: &Track,
    left: &[f32],
    right: &[f32],
    sample_rate: SampleRate,
) -> StemTelemetryReport {
    let detailed = analyze_stereo_slices_detailed(left, right, sample_rate);
    let active_dsp_nodes = count_active_dsp_nodes(track);
    let estimated_cpu_saving_ratio = estimate_track_cpu_saving_ratio(track);
    let freeze_recommended =
        recommend_track_freeze(track, active_dsp_nodes, estimated_cpu_saving_ratio);

    StemTelemetryReport {
        track_id: track.id,
        rms_dbfs: detailed.core.rms_dbfs as f32,
        lufs_integrated: detailed.integrated_lufs as f32,
        true_peak_dbtp: detailed.true_peak_dbtp as f32,
        active_dsp_nodes,
        estimated_cpu_saving_ratio,
        freeze_recommended,
    }
}

pub fn analyze_project_stems(
    project: &Project,
    stems: &BTreeMap<TrackId, (Vec<f32>, Vec<f32>)>,
    sample_rate: SampleRate,
) -> Vec<StemTelemetryReport> {
    let mut reports = Vec::with_capacity(project.tracks.len());
    for track in project.tracks.values() {
        let (left, right) = match stems.get(&track.id) {
            Some((l, r)) => (l.as_slice(), r.as_slice()),
            None => (&[][..], &[][..]),
        };
        reports.push(analyze_track_stem(track, left, right, sample_rate));
    }
    reports
}

pub fn render_and_analyze_project_stems(
    project: &Arc<Project>,
    sample_rate: SampleRate,
    seed: RenderSeed,
    start: SampleFrame,
    end: SampleFrame,
    registry: &DspNodeRegistry,
    assets: &AudioAssetStore,
) -> Result<Vec<StemTelemetryReport>, DspError> {
    if end.get() <= start.get() {
        return Err(DspError::InvalidRenderRange {
            start: start.get(),
            end: end.get(),
        });
    }
    let total_frames =
        usize::try_from(end.get() - start.get()).map_err(|_| DspError::InvalidRenderRange {
            start: start.get(),
            end: end.get(),
        })?;

    let mut plan =
        CompiledRenderPlan::compile_with_assets(project, sample_rate, seed, registry, assets)?;
    let mut kernel = RenderKernel::new(start);
    let mut block = BlockOutput::zeroed();

    let mut stems: BTreeMap<TrackId, (Vec<f32>, Vec<f32>)> = BTreeMap::new();
    for track in &plan.tracks {
        stems.insert(
            track.id,
            (
                Vec::with_capacity(total_frames),
                Vec::with_capacity(total_frames),
            ),
        );
    }

    let mut rendered = 0usize;
    while rendered < total_frames {
        kernel.process_block(&mut plan, true, &[], &mut block);
        let take = (total_frames - rendered).min(BLOCK_FRAMES);
        for track in &plan.tracks {
            if let Some((buf_l, buf_r)) = stems.get_mut(&track.id) {
                let out_idx = track.output_buffer_idx;
                let src_l = &track.scratch_l[out_idx][..take];
                let src_r = &track.scratch_r[out_idx][..take];
                buf_l.extend(src_l.iter().map(|&v| v as f32));
                buf_r.extend(src_r.iter().map(|&v| v as f32));
            }
        }
        rendered += take;
    }

    Ok(analyze_project_stems(project, &stems, sample_rate))
}

pub fn sort_stem_freeze_recommendations(reports: &mut [StemTelemetryReport]) {
    reports.sort_by(|a, b| {
        b.freeze_recommended
            .cmp(&a.freeze_recommended)
            .then_with(|| {
                b.estimated_cpu_saving_ratio
                    .total_cmp(&a.estimated_cpu_saving_ratio)
            })
            .then_with(|| b.active_dsp_nodes.cmp(&a.active_dsp_nodes))
            .then_with(|| a.track_id.cmp(&b.track_id))
            .then(Ordering::Equal)
    });
}
