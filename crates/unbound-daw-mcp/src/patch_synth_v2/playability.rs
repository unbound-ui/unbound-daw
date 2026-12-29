use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use unbound_daw_core::model::{
    BusTarget, GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, Pan, Project, Track,
};
use unbound_daw_core::patch::{NonEmptyString, PatchGraph};
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, PPQ, SampleFrame, SampleRate, Tick, TickDuration, TimeSignature, Timebase,
};
use unbound_daw_dsp::RenderSeed;
use unbound_daw_dsp::audio_clip::AudioAssetStore;
use unbound_daw_dsp::offline::OfflineRenderer;
use unbound_daw_dsp::registry::{DspNodeRegistry, NodeCategory};
use unbound_daw_dsp::telemetry::{analyze_stereo_slices_detailed, linear_to_dbfs};

use crate::error::McpError;

const MIN_AUDIBLE_RMS_DBFS: f64 = -56.0;
const MAX_SAFE_TRUE_PEAK_DBTP: f64 = 0.2;
const MAX_SAFE_DC_OFFSET: f64 = 0.03;
const MAX_PITCH_ERROR_CENTS: f64 = 160.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayabilityCheckPoint {
    pub name: String,
    pub midi_pitches: Vec<u8>,
    pub velocity: u8,
    pub rms_dbfs: f64,
    pub peak_dbfs: f64,
    pub true_peak_dbtp: f64,
    pub dc_offset_max: f64,
    pub clip_sample_count: u64,
    pub nan_inf_count: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detected_fundamental_hz: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pitch_error_cents: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tail_rms_dbfs: Option<f64>,
    pub passed: bool,
    pub findings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayabilityReport {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub engine_kind: Option<String>,
    pub sample_rate_hz: u32,
    pub passed: bool,
    pub checks_passed: usize,
    pub checks_total: usize,
    pub velocity_monotonic: bool,
    pub checkpoints: Vec<PlayabilityCheckPoint>,
    pub summary_findings: Vec<String>,
}

fn midi_to_hz(pitch: u8) -> f64 {
    440.0 * 2.0_f64.powf((f64::from(pitch) - 69.0) / 12.0)
}

fn pitch_error_mod_octave_cents(detected_hz: f64, expected_hz: f64) -> f64 {
    if !detected_hz.is_finite() || detected_hz <= 0.0 || expected_hz <= 0.0 {
        return 0.0;
    }
    let octaves = (detected_hz / expected_hz).log2();
    let wrapped = (octaves - octaves.round()).abs();
    wrapped * 1_200.0
}

struct ProbeRenderEnv<'a> {
    sample_rate: SampleRate,
    seed: u64,
    registry: &'a DspNodeRegistry,
    assets: &'a AudioAssetStore,
}

fn render_patch_probe(
    patch: &PatchGraph,
    pitches: &[u8],
    velocity: u8,
    note_duration_secs: f64,
    total_duration_secs: f64,
    env: &ProbeRenderEnv<'_>,
) -> Result<(Vec<f32>, Vec<f32>), McpError> {
    let timebase = Timebase::new(
        BpmMilli::new(120_000)?,
        TimeSignature::new(4, BeatUnit::Quarter)?,
    );
    let mut project = Project::new(NonEmptyString::new("PlayabilityProbe")?, timebase);
    let track_id = project
        .id_allocator
        .allocate_track()
        .map_err(|err| McpError::Bus(err.into()))?;
    let clip_id = project
        .id_allocator
        .allocate_clip()
        .map_err(|err| McpError::Bus(err.into()))?;

    let total_ticks = ((total_duration_secs * 2.0 * PPQ as f64).round() as u64).max(PPQ);
    let note_ticks =
        ((note_duration_secs * 2.0 * PPQ as f64).round() as u64).clamp(PPQ / 4, total_ticks);

    let mut notes = BTreeMap::new();
    for &pitch in pitches {
        let note_id = project
            .id_allocator
            .allocate_note()
            .map_err(|err| McpError::Bus(err.into()))?;
        notes.insert(
            note_id,
            MidiNote {
                id: note_id,
                start_offset: Tick::ZERO,
                duration: TickDuration::new(note_ticks)?,
                pitch: MidiPitch::new(pitch)?,
                velocity: MidiVelocity::new(velocity)?,
                extra_fields: BTreeMap::new(),
            },
        );
    }

    let mut clips = BTreeMap::new();
    clips.insert(
        clip_id,
        MidiClip {
            id: clip_id,
            name: NonEmptyString::new("Probe")?,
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
            name: NonEmptyString::new("ProbeTrack")?,
            mute: false,
            solo: false,
            gain_db: GainDb::new(0.0)?,
            pan: Pan::new(0.0)?,
            color_index: 0,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: Default::default(),
            patch: patch.clone(),
            clips,
            audio_clips: BTreeMap::new(),
            freeze_state: Default::default(),
            extra_fields: BTreeMap::new(),
        },
    );

    let frames = ((total_duration_secs * f64::from(env.sample_rate.get())).round() as u64).max(512);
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
    Ok((rendered.left, rendered.right))
}

#[allow(clippy::too_many_arguments)]
fn evaluate_checkpoint(
    name: &str,
    patch: &PatchGraph,
    pitches: &[u8],
    velocity: u8,
    note_duration_secs: f64,
    total_duration_secs: f64,
    check_pitch: bool,
    check_tail_decay: bool,
    sample_rate: SampleRate,
    seed: u64,
    registry: &DspNodeRegistry,
    assets: &AudioAssetStore,
) -> Result<PlayabilityCheckPoint, McpError> {
    let env = ProbeRenderEnv {
        sample_rate,
        seed,
        registry,
        assets,
    };
    let (left, right) = render_patch_probe(
        patch,
        pitches,
        velocity,
        note_duration_secs,
        total_duration_secs,
        &env,
    )?;
    let report = analyze_stereo_slices_detailed(&left, &right, sample_rate);
    let dc_offset_max = report
        .core
        .dc_offset_l
        .abs()
        .max(report.core.dc_offset_r.abs());

    let mut findings = Vec::new();
    if report.core.nan_inf_count > 0 {
        findings.push(format!(
            "detected {} NaN/Inf samples",
            report.core.nan_inf_count
        ));
    }
    if report.core.clip_sample_count > 0 {
        findings.push(format!(
            "detected {} clipped samples",
            report.core.clip_sample_count
        ));
    }
    if report.true_peak_dbtp > MAX_SAFE_TRUE_PEAK_DBTP {
        findings.push(format!(
            "true peak {:.2} dBTP exceeds safe limit {:.2} dBTP",
            report.true_peak_dbtp, MAX_SAFE_TRUE_PEAK_DBTP
        ));
    }
    if report.core.rms_dbfs < MIN_AUDIBLE_RMS_DBFS {
        findings.push(format!(
            "silent dead zone detected (RMS {:.2} dBFS < {:.2} dBFS)",
            report.core.rms_dbfs, MIN_AUDIBLE_RMS_DBFS
        ));
    }
    if dc_offset_max > MAX_SAFE_DC_OFFSET {
        findings.push(format!(
            "excessive DC offset ({:.4} > {:.4})",
            dc_offset_max, MAX_SAFE_DC_OFFSET
        ));
    }

    let detected_fundamental_hz = report
        .acoustic_features
        .and_then(|f| f.pitch_estimate.fundamental_hz);
    let pitch_error_cents = if check_pitch && pitches.len() == 1 {
        let confidence = report
            .acoustic_features
            .map_or(0.0, |f| f.pitch_estimate.confidence);
        match detected_fundamental_hz {
            Some(f0) if confidence >= 0.45 => {
                let err = pitch_error_mod_octave_cents(f0, midi_to_hz(pitches[0]));
                if err > MAX_PITCH_ERROR_CENTS {
                    findings.push(format!(
                        "pitch detuning {:.1} cents exceeds {:.1} cents tolerance",
                        err, MAX_PITCH_ERROR_CENTS
                    ));
                }
                Some(err)
            }
            _ => None,
        }
    } else {
        None
    };

    let tail_rms_dbfs = if check_tail_decay && left.len() >= 512 {
        let tail_len = ((0.12 * f64::from(sample_rate.get())) as usize).clamp(128, left.len() / 2);
        let start = left.len() - tail_len;
        let sum_sq: f64 = left[start..]
            .iter()
            .zip(right[start..].iter())
            .map(|(&l, &r)| {
                let m = 0.5 * (f64::from(l) + f64::from(r));
                m * m
            })
            .sum();
        let tail_rms = (sum_sq / tail_len as f64).sqrt();
        let tail_db = linear_to_dbfs(tail_rms);
        if tail_db > -28.0 && tail_db > report.core.peak_dbfs - 10.0 {
            findings.push(format!(
                "stuck envelope or excessive release tail (tail RMS {:.2} dBFS vs peak {:.2} dBFS)",
                tail_db, report.core.peak_dbfs
            ));
        }
        Some(tail_db)
    } else {
        None
    };

    let passed = findings.is_empty();
    Ok(PlayabilityCheckPoint {
        name: name.to_string(),
        midi_pitches: pitches.to_vec(),
        velocity,
        rms_dbfs: report.core.rms_dbfs,
        peak_dbfs: report.core.peak_dbfs,
        true_peak_dbtp: report.true_peak_dbtp,
        dc_offset_max,
        clip_sample_count: report.core.clip_sample_count,
        nan_inf_count: report.core.nan_inf_count,
        detected_fundamental_hz,
        pitch_error_cents,
        tail_rms_dbfs,
        passed,
        findings,
    })
}

pub fn verify_patch_playability(
    patch: &PatchGraph,
    registry: &DspNodeRegistry,
    sample_rate: SampleRate,
    seed: u64,
) -> Result<PlayabilityReport, McpError> {
    patch.validate(registry)?;
    let engine_kind = patch.nodes.values().find_map(|node| {
        registry
            .descriptor(&node.kind)
            .filter(|desc| desc.category == NodeCategory::Instrument)
            .map(|desc| desc.kind.as_str().to_string())
    });

    let assets = AudioAssetStore::new();
    let checkpoints = vec![
        evaluate_checkpoint(
            "register_c2",
            patch,
            &[36],
            90,
            0.35,
            0.50,
            true,
            false,
            sample_rate,
            seed,
            registry,
            &assets,
        )?,
        evaluate_checkpoint(
            "register_c4",
            patch,
            &[60],
            90,
            0.35,
            0.50,
            true,
            false,
            sample_rate,
            seed,
            registry,
            &assets,
        )?,
        evaluate_checkpoint(
            "register_c6",
            patch,
            &[84],
            90,
            0.35,
            0.50,
            true,
            false,
            sample_rate,
            seed,
            registry,
            &assets,
        )?,
        evaluate_checkpoint(
            "velocity_40",
            patch,
            &[60],
            40,
            0.30,
            0.45,
            false,
            false,
            sample_rate,
            seed,
            registry,
            &assets,
        )?,
        evaluate_checkpoint(
            "velocity_90",
            patch,
            &[60],
            90,
            0.30,
            0.45,
            false,
            false,
            sample_rate,
            seed,
            registry,
            &assets,
        )?,
        evaluate_checkpoint(
            "velocity_127",
            patch,
            &[60],
            127,
            0.30,
            0.45,
            false,
            false,
            sample_rate,
            seed,
            registry,
            &assets,
        )?,
        evaluate_checkpoint(
            "polyphony_4note",
            patch,
            &[60, 64, 67, 71],
            84,
            0.35,
            0.50,
            false,
            false,
            sample_rate,
            seed,
            registry,
            &assets,
        )?,
        evaluate_checkpoint(
            "release_tail",
            patch,
            &[60],
            90,
            0.20,
            1.10,
            false,
            true,
            sample_rate,
            seed,
            registry,
            &assets,
        )?,
    ];

    let vel_40_rms = checkpoints[3].rms_dbfs;
    let vel_127_rms = checkpoints[5].rms_dbfs;
    let velocity_monotonic = vel_127_rms >= vel_40_rms - 1.5;

    let mut summary_findings = Vec::new();
    for cp in &checkpoints {
        for finding in &cp.findings {
            summary_findings.push(format!("{}: {finding}", cp.name));
        }
    }
    if !velocity_monotonic {
        summary_findings.push(format!(
            "velocity dynamics inverted (vel 127 RMS {:.2} dBFS < vel 40 RMS {:.2} dBFS)",
            vel_127_rms, vel_40_rms
        ));
    }

    let checks_passed = checkpoints.iter().filter(|cp| cp.passed).count();
    let checks_total = checkpoints.len();
    let passed = checks_passed == checks_total && velocity_monotonic;

    Ok(PlayabilityReport {
        engine_kind,
        sample_rate_hz: sample_rate.get(),
        passed,
        checks_passed,
        checks_total,
        velocity_monotonic,
        checkpoints,
        summary_findings,
    })
}
