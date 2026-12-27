use std::path::PathBuf;

use serde::Deserialize;
use serde_json::{Value, json};
use unbound_daw_core::arrangement::{ReferenceAcousticProfile, ReferenceSectionEnvelope};
use unbound_daw_core::id::AudioAssetId;
use unbound_daw_core::timebase::SampleRate;
use unbound_daw_dsp::{ReferenceWavImportConfig, decode_audio_asset_wav, import_reference_wav};

use crate::error::McpError;
use crate::service::McpSessionHost;
use crate::telemetry_gate::analyze_stereo_detailed_report;
use crate::tools::arrangement::spectral_profile_from_report;
use crate::tools::parse_args;

const MIN_SECTION_BARS: u32 = 1;
const MAX_SECTION_BARS: u32 = 16;
const DEFAULT_SECTION_BARS: u32 = 4;
const MAX_INLINE_DURATION_SECS: f64 = 120.0;

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum ReferenceSourceInput {
    WavPath {
        path: String,
    },
    ProjectAssetId {
        asset_id: AudioAssetId,
    },
    InlinePcm {
        left: Vec<f32>,
        right: Vec<f32>,
        sample_rate_hz: u32,
    },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReferenceAnalyzeProfileArgs {
    source: ReferenceSourceInput,
    #[serde(default = "default_section_bars")]
    section_bars: u32,
    #[serde(default)]
    bpm_milli: Option<u32>,
}

fn default_section_bars() -> u32 {
    DEFAULT_SECTION_BARS
}

fn compute_pcm_fnv1a_hash(left: &[f32], right: &[f32], sample_rate_hz: u32) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let prime: u64 = 0x0100_0000_01b3;
    let mut mix = |bytes: &[u8]| {
        for &byte in bytes {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(prime);
        }
    };
    mix(&sample_rate_hz.to_le_bytes());
    mix(&(left.len() as u64).to_le_bytes());
    for (&l, &r) in left.iter().zip(right.iter()) {
        mix(&l.to_bits().to_le_bytes());
        mix(&r.to_bits().to_le_bytes());
    }
    format!("{hash:016x}")
}

fn compute_section_density_milli(left: &[f32], right: &[f32], sample_rate_hz: u32) -> u16 {
    let win = ((sample_rate_hz as usize) / 50).max(64);
    if left.len() < win * 2 {
        return 0;
    }
    let mut prev_rms = 0.0_f64;
    let mut flux_sum = 0.0_f64;
    let mut windows = 0usize;
    let mut idx = 0usize;
    while idx + win <= left.len() {
        let mut energy = 0.0_f64;
        for i in idx..(idx + win) {
            let mono = 0.5 * (f64::from(left[i]) + f64::from(right[i]));
            energy += mono * mono;
        }
        let rms = (energy / (win as f64)).sqrt();
        if windows > 0 && rms > prev_rms {
            flux_sum += rms - prev_rms;
        }
        prev_rms = rms;
        windows += 1;
        idx += win;
    }
    if windows <= 1 {
        return 0;
    }
    let avg_flux = flux_sum / ((windows - 1) as f64);
    ((avg_flux * 4_000.0).round().clamp(0.0, 1_000.0)) as u16
}

fn estimate_bpm_milli(left: &[f32], right: &[f32], sample_rate_hz: u32) -> Option<u32> {
    let hop = ((sample_rate_hz as usize) / 100).max(64);
    let num_frames = left.len() / hop;
    if num_frames < 80 {
        return None;
    }
    let mut env = Vec::with_capacity(num_frames);
    let mut prev = 0.0_f64;
    for f in 0..num_frames {
        let start = f * hop;
        let end = (start + hop).min(left.len());
        let mut sum_sq = 0.0_f64;
        for i in start..end {
            let m = 0.5 * (f64::from(left[i]) + f64::from(right[i]));
            sum_sq += m * m;
        }
        let rms = (sum_sq / ((end - start) as f64)).sqrt();
        env.push((rms - prev).max(0.0));
        prev = rms;
    }
    let env_rate = (sample_rate_hz as f64) / (hop as f64);
    let min_lag = ((60.0 / 180.0) * env_rate).round().max(1.0) as usize;
    let max_lag = ((60.0 / 70.0) * env_rate)
        .round()
        .min((num_frames / 2) as f64) as usize;
    if max_lag <= min_lag {
        return None;
    }
    let mut best_lag = min_lag;
    let mut best_corr = 0.0_f64;
    for lag in min_lag..=max_lag {
        let mut corr = 0.0_f64;
        for i in 0..(num_frames - lag) {
            corr += env[i] * env[i + lag];
        }
        if corr > best_corr {
            best_corr = corr;
            best_lag = lag;
        }
    }
    if best_corr <= 1e-9 {
        return None;
    }
    let bpm = 60.0 * env_rate / (best_lag as f64);
    let bpm_milli = (bpm * 1_000.0).round().clamp(60_000.0, 200_000.0) as u32;
    Some(bpm_milli)
}

fn load_source_pcm(
    host: &McpSessionHost,
    source: ReferenceSourceInput,
) -> Result<(Vec<f32>, Vec<f32>, SampleRate), McpError> {
    match source {
        ReferenceSourceInput::WavPath { path } => {
            if path.trim().is_empty() {
                return Err(McpError::invalid_field(
                    "source.path",
                    "wav path must not be empty",
                ));
            }
            let imported =
                import_reference_wav(&PathBuf::from(&path), &ReferenceWavImportConfig::default())
                    .map_err(|err| {
                    McpError::TelemetryInvalid(format!("failed to import wav: {err}"))
                })?;
            let sr = SampleRate::new(imported.meta.analysis_sample_rate_hz).map_err(|err| {
                McpError::TelemetryInvalid(format!("invalid analyzed sample rate: {err}"))
            })?;
            let left = imported.mono_samples.clone();
            Ok((left, imported.mono_samples, sr))
        }
        ReferenceSourceInput::ProjectAssetId { asset_id } => {
            let snapshot = host.bus().snapshot();
            let asset = snapshot.audio_assets.get(&asset_id).ok_or_else(|| {
                McpError::EntityNotFound(format!("audio asset {} not found", asset_id.get()))
            })?;
            let decoded =
                decode_audio_asset_wav(asset.id, &PathBuf::from(asset.relative_path.as_str()))
                    .map_err(|err| {
                        McpError::TelemetryInvalid(format!("failed to decode audio asset: {err}"))
                    })?;
            let sr = SampleRate::new(decoded.sample_rate_hz).map_err(|err| {
                McpError::TelemetryInvalid(format!("invalid asset sample rate: {err}"))
            })?;
            Ok((decoded.left.to_vec(), decoded.right.to_vec(), sr))
        }
        ReferenceSourceInput::InlinePcm {
            left,
            right,
            sample_rate_hz,
        } => {
            if left.is_empty() || left.len() != right.len() {
                return Err(McpError::invalid_field(
                    "source",
                    "inline_pcm left and right must be non-empty and equal length",
                ));
            }
            if left.iter().chain(right.iter()).any(|s| !s.is_finite()) {
                return Err(McpError::invalid_field(
                    "source",
                    "inline_pcm samples must all be finite",
                ));
            }
            let sr = SampleRate::new(sample_rate_hz)
                .map_err(|err| McpError::invalid_field("source.sample_rate_hz", err.to_string()))?;
            let duration_secs = (left.len() as f64) / f64::from(sr.get());
            if duration_secs > MAX_INLINE_DURATION_SECS {
                return Err(McpError::TelemetryInvalid(format!(
                    "inline_pcm duration {duration_secs:.2}s exceeds {MAX_INLINE_DURATION_SECS:.1}s"
                )));
            }
            Ok((left, right, sr))
        }
    }
}

pub fn reference_analyze_profile(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let args: ReferenceAnalyzeProfileArgs = parse_args(arguments)?;
    if !(MIN_SECTION_BARS..=MAX_SECTION_BARS).contains(&args.section_bars) {
        return Err(McpError::invalid_field(
            "section_bars",
            format!("section_bars must be within {MIN_SECTION_BARS}..={MAX_SECTION_BARS}"),
        ));
    }

    let (left, right, sample_rate) = load_source_pcm(host, args.source)?;
    let full_report = analyze_stereo_detailed_report(&left, &right, sample_rate);
    let spectral_profile = spectral_profile_from_report(&full_report);
    let source_hash = compute_pcm_fnv1a_hash(&left, &right, sample_rate.get());
    let duration_secs = (left.len() as f64) / f64::from(sample_rate.get());

    let bpm_milli = args
        .bpm_milli
        .or_else(|| estimate_bpm_milli(&left, &right, sample_rate.get()))
        .unwrap_or_else(|| host.bus().snapshot().timebase.bpm_milli().get());
    let bpm = (f64::from(bpm_milli) / 1_000.0).clamp(20.0, 300.0);
    let bar_secs = (60.0 / bpm) * 4.0;
    let section_frames = ((bar_secs * f64::from(args.section_bars) * f64::from(sample_rate.get()))
        .round() as usize)
        .max(1);

    let mut sections = Vec::new();
    let mut lufs_values = Vec::new();
    let mut start_frame = 0usize;
    let mut current_bar = 1_u32;
    while start_frame < left.len() {
        let end_frame = (start_frame + section_frames).min(left.len());
        let slice_l = &left[start_frame..end_frame];
        let slice_r = &right[start_frame..end_frame];
        let sec_report = analyze_stereo_detailed_report(slice_l, slice_r, sample_rate);
        let rms_lufs = sec_report.integrated_lufs;
        let crest_db = (sec_report.core.peak_dbfs - sec_report.core.rms_dbfs).max(0.0);
        let density_score_milli =
            compute_section_density_milli(slice_l, slice_r, sample_rate.get());
        if rms_lufs.is_finite() {
            lufs_values.push(rms_lufs);
        }
        sections.push(ReferenceSectionEnvelope {
            start_bar: current_bar,
            end_bar: current_bar.saturating_add(args.section_bars),
            rms_lufs,
            crest_db,
            band_energies: sec_report.core.band_energies,
            density_score_milli,
        });
        current_bar = current_bar.saturating_add(args.section_bars);
        start_frame = end_frame;
    }

    let lra_lu = if lufs_values.len() >= 2 {
        let min_v = lufs_values.iter().copied().fold(f64::INFINITY, f64::min);
        let max_v = lufs_values
            .iter()
            .copied()
            .fold(f64::NEG_INFINITY, f64::max);
        (max_v - min_v).clamp(0.0, 40.0)
    } else {
        0.0
    };

    let profile = ReferenceAcousticProfile {
        source_hash: source_hash.clone(),
        sample_rate_hz: sample_rate.get(),
        duration_secs,
        integrated_lufs: full_report.integrated_lufs,
        true_peak_dbtp: full_report.true_peak_dbtp,
        lra_lu,
        spectral_profile,
        sections,
        estimated_bpm_milli: Some(bpm_milli),
    };

    host.store_reference_profile(profile.clone());

    Ok(json!({
        "reference_hash": source_hash,
        "profile": profile,
    }))
}
