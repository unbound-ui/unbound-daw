use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::audio_clip::{
    MAX_AUDIO_ASSET_CHANNELS, MAX_AUDIO_ASSET_SAMPLE_RATE_HZ, MIN_AUDIO_ASSET_CHANNELS,
    MIN_AUDIO_ASSET_SAMPLE_RATE_HZ,
};
use crate::autosave::fnv1a_64;
use crate::bundle::sha256_hex;
use crate::id::AudioAssetId;
use crate::model::Project;
use crate::project_archive::archive::{MissingAssetDescriptor, compute_duration_ms};
use crate::project_archive::error::ProjectArchiveError;

pub const MAX_SCAN_DEPTH: usize = 16;
pub const MAX_SCANNED_FILES: usize = 4_096;
pub const MIN_HEURISTIC_CANDIDATE_SCORE: u16 = 400;
pub const EXACT_SHA256_SCORE: u16 = 1_000;
pub const CONFLICT_SCORE_MARGIN: u16 = 50;
pub const MAX_SILENT_PLACEHOLDER_FRAMES: u64 = 48_000 * 600;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WavHeaderInfo {
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub bits_per_sample: u16,
    pub frame_count: u64,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RelocationMatchKind {
    ExactSha256,
    HeuristicFilenameAndAudio,
    HeuristicAudioOnly,
    ManualPath,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelocationCandidate {
    pub path: PathBuf,
    pub file_name: String,
    pub sha256_hex: String,
    pub byte_len: u64,
    pub wav_info: Option<WavHeaderInfo>,
    pub match_kind: RelocationMatchKind,
    pub score: u16,
    pub match_reasons: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissingAssetScanEntry {
    pub descriptor: MissingAssetDescriptor,
    pub candidates: Vec<RelocationCandidate>,
    pub has_conflict: bool,
    pub recommended_index: Option<usize>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelocationScanReport {
    pub searched_dirs: Vec<PathBuf>,
    pub scanned_file_count: usize,
    pub entries: Vec<MissingAssetScanEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RelocationResolution {
    AutoBest,
    CandidateIndex(usize),
    ManualReplace(PathBuf),
    SilentPlaceholder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RelocationOutcomeKind {
    RelocatedExact,
    RelocatedHeuristic,
    ReplacedManually,
    SilentPlaceholder,
    Unresolved,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelocationAssetOutcome {
    pub asset_id: AudioAssetId,
    pub outcome: RelocationOutcomeKind,
    pub resolved_path: Option<PathBuf>,
    pub new_sha256: Option<String>,
    pub byte_len: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelocationApplyReport {
    pub outcomes: Vec<RelocationAssetOutcome>,
    pub relocated_count: usize,
    pub placeholder_count: usize,
    pub unresolved_count: usize,
}

pub fn parse_wav_header(bytes: &[u8]) -> Option<WavHeaderInfo> {
    if bytes.len() < 44 {
        return None;
    }
    if &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return None;
    }
    let mut offset = 12usize;
    let mut channels = 0_u16;
    let mut sample_rate_hz = 0_u32;
    let mut bits_per_sample = 0_u16;
    let mut block_align = 0_u16;
    let mut data_bytes = 0_u64;
    let mut found_fmt = false;
    let mut found_data = false;

    while offset + 8 <= bytes.len() {
        let chunk_id = &bytes[offset..offset + 4];
        let chunk_size = u32::from_le_bytes([
            bytes[offset + 4],
            bytes[offset + 5],
            bytes[offset + 6],
            bytes[offset + 7],
        ]) as usize;
        let payload_start = offset + 8;
        let payload_end = payload_start.saturating_add(chunk_size).min(bytes.len());
        if chunk_id == b"fmt " && payload_end.saturating_sub(payload_start) >= 16 {
            channels = u16::from_le_bytes([bytes[payload_start + 2], bytes[payload_start + 3]]);
            sample_rate_hz = u32::from_le_bytes([
                bytes[payload_start + 4],
                bytes[payload_start + 5],
                bytes[payload_start + 6],
                bytes[payload_start + 7],
            ]);
            block_align =
                u16::from_le_bytes([bytes[payload_start + 12], bytes[payload_start + 13]]);
            bits_per_sample =
                u16::from_le_bytes([bytes[payload_start + 14], bytes[payload_start + 15]]);
            found_fmt = true;
        } else if chunk_id == b"data" {
            data_bytes = (payload_end.saturating_sub(payload_start)) as u64;
            found_data = true;
        }
        let step = chunk_size.saturating_add(chunk_size & 1);
        offset = payload_start.saturating_add(step);
        if found_fmt && found_data {
            break;
        }
    }

    if !found_fmt || channels == 0 || sample_rate_hz == 0 {
        return None;
    }
    let bytes_per_frame = if block_align > 0 {
        u64::from(block_align)
    } else {
        let bytes_per_sample = u64::from(bits_per_sample.max(8) / 8).max(1);
        u64::from(channels).saturating_mul(bytes_per_sample)
    };
    let frame_count = data_bytes.checked_div(bytes_per_frame).unwrap_or(0);
    let duration_ms = compute_duration_ms(frame_count, sample_rate_hz);
    Some(WavHeaderInfo {
        sample_rate_hz,
        channels,
        bits_per_sample,
        frame_count,
        duration_ms,
    })
}

pub fn generate_silent_pcm16_wav_bytes(
    sample_rate_hz: u32,
    channels: u16,
    frame_count: u64,
) -> Vec<u8> {
    let sr = sample_rate_hz.clamp(
        MIN_AUDIO_ASSET_SAMPLE_RATE_HZ,
        MAX_AUDIO_ASSET_SAMPLE_RATE_HZ,
    );
    let ch = channels.clamp(MIN_AUDIO_ASSET_CHANNELS, MAX_AUDIO_ASSET_CHANNELS);
    let frames = frame_count.clamp(1, MAX_SILENT_PLACEHOLDER_FRAMES) as usize;
    let block_align = ch.saturating_mul(2);
    let byte_rate = sr.saturating_mul(u32::from(block_align));
    let data_bytes = (frames.saturating_mul(usize::from(block_align))) as u32;
    let riff_size = 36_u32.saturating_add(data_bytes);

    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16_u32.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&ch.to_le_bytes());
    out.extend_from_slice(&sr.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&16_u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    out.resize(44 + data_bytes as usize, 0);
    out
}

#[derive(Debug, Clone)]
struct ScannedFile {
    path: PathBuf,
    file_name: String,
    stem_normalized: String,
    sha256_hex: String,
    byte_len: u64,
    wav_info: Option<WavHeaderInfo>,
}

fn is_candidate_audio_extension(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|s| s.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "wav" | "wave" | "aif" | "aiff" | "flac" | "ogg" | "mp3"
    )
}

fn normalize_stem(name: &str) -> String {
    let stem = Path::new(name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(name);
    let mut out = String::with_capacity(stem.len());
    for ch in stem.chars() {
        if ch.is_alphanumeric() {
            for lower in ch.to_lowercase() {
                out.push(lower);
            }
        }
    }
    out
}

fn collect_scanned_files(
    dir: &Path,
    depth: usize,
    visited_dirs: &mut BTreeSet<PathBuf>,
    out: &mut Vec<ScannedFile>,
) {
    if depth > MAX_SCAN_DEPTH || out.len() >= MAX_SCANNED_FILES {
        return;
    }
    let canonical = fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    if !visited_dirs.insert(canonical) {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|v| v.path())).collect();
    paths.sort();

    for path in paths {
        if out.len() >= MAX_SCANNED_FILES {
            break;
        }
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            collect_scanned_files(&path, depth + 1, visited_dirs, out);
            continue;
        }
        if !meta.is_file() || !is_candidate_audio_extension(&path) {
            continue;
        }
        let Ok(bytes) = fs::read(&path) else {
            continue;
        };
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_owned();
        let stem_normalized = normalize_stem(&file_name);
        let sha = sha256_hex(&bytes);
        let wav_info = parse_wav_header(&bytes);
        out.push(ScannedFile {
            path,
            file_name,
            stem_normalized,
            sha256_hex: sha,
            byte_len: bytes.len() as u64,
            wav_info,
        });
    }
}

fn score_candidate(
    descriptor: &MissingAssetDescriptor,
    file: &ScannedFile,
) -> Option<RelocationCandidate> {
    if !descriptor.expected_sha256.is_empty() && file.sha256_hex == descriptor.expected_sha256 {
        return Some(RelocationCandidate {
            path: file.path.clone(),
            file_name: file.file_name.clone(),
            sha256_hex: file.sha256_hex.clone(),
            byte_len: file.byte_len,
            wav_info: file.wav_info,
            match_kind: RelocationMatchKind::ExactSha256,
            score: EXACT_SHA256_SCORE,
            match_reasons: vec!["exact_content_checksum".to_owned()],
        });
    }

    let expected_stem = normalize_stem(&descriptor.original_name);
    let mut score: u16 = 0;
    let mut filename_matched = false;
    let mut reasons = Vec::new();

    if !descriptor.original_name.is_empty()
        && file
            .file_name
            .eq_ignore_ascii_case(&descriptor.original_name)
    {
        score = score.saturating_add(360);
        filename_matched = true;
        reasons.push("exact_filename".to_owned());
    } else if !expected_stem.is_empty() && file.stem_normalized == expected_stem {
        score = score.saturating_add(260);
        filename_matched = true;
        reasons.push("normalized_stem".to_owned());
    } else if !expected_stem.is_empty()
        && expected_stem.len() >= 3
        && (file.stem_normalized.contains(&expected_stem)
            || expected_stem.contains(&file.stem_normalized))
    {
        score = score.saturating_add(140);
        filename_matched = true;
        reasons.push("partial_filename".to_owned());
    }

    if let Some(wav) = file.wav_info {
        if descriptor.expected_sample_rate_hz > 0
            && wav.sample_rate_hz == descriptor.expected_sample_rate_hz
        {
            score = score.saturating_add(150);
            reasons.push("sample_rate_match".to_owned());
        }
        if descriptor.expected_channels > 0 && wav.channels == descriptor.expected_channels {
            score = score.saturating_add(100);
            reasons.push("channel_count_match".to_owned());
        }
        if descriptor.expected_duration_ms > 0 && wav.duration_ms > 0 {
            let diff = wav.duration_ms.abs_diff(descriptor.expected_duration_ms);
            let tight_tol = (descriptor.expected_duration_ms / 100).max(25);
            if diff <= tight_tol {
                score = score.saturating_add(220);
                reasons.push("duration_match".to_owned());
            } else if diff <= 150 {
                score = score.saturating_add(100);
                reasons.push("duration_near".to_owned());
            }
        }
    }

    if descriptor.expected_byte_len > 0 && file.byte_len == descriptor.expected_byte_len {
        score = score.saturating_add(80);
        reasons.push("byte_len_match".to_owned());
    }

    if score < MIN_HEURISTIC_CANDIDATE_SCORE {
        return None;
    }

    let match_kind = if filename_matched {
        RelocationMatchKind::HeuristicFilenameAndAudio
    } else {
        RelocationMatchKind::HeuristicAudioOnly
    };

    Some(RelocationCandidate {
        path: file.path.clone(),
        file_name: file.file_name.clone(),
        sha256_hex: file.sha256_hex.clone(),
        byte_len: file.byte_len,
        wav_info: file.wav_info,
        match_kind,
        score,
        match_reasons: reasons,
    })
}

pub fn scan_relocation_candidates(
    missing: &[MissingAssetDescriptor],
    search_dirs: &[PathBuf],
) -> Result<RelocationScanReport, ProjectArchiveError> {
    let mut visited_dirs = BTreeSet::new();
    let mut scanned = Vec::new();
    for dir in search_dirs {
        if dir.is_dir() {
            collect_scanned_files(dir, 0, &mut visited_dirs, &mut scanned);
        }
    }

    let mut entries = Vec::with_capacity(missing.len());
    for descriptor in missing {
        let mut candidates: Vec<RelocationCandidate> = scanned
            .iter()
            .filter_map(|file| score_candidate(descriptor, file))
            .collect();
        candidates.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.path.cmp(&b.path)));

        let has_conflict = if candidates.len() >= 2 {
            let first = &candidates[0];
            let second = &candidates[1];
            first.score.saturating_sub(second.score) <= CONFLICT_SCORE_MARGIN
        } else {
            false
        };
        let recommended_index = if candidates.is_empty() {
            None
        } else if !has_conflict || candidates[0].match_kind == RelocationMatchKind::ExactSha256 {
            Some(0)
        } else {
            None
        };

        entries.push(MissingAssetScanEntry {
            descriptor: descriptor.clone(),
            candidates,
            has_conflict,
            recommended_index,
        });
    }

    Ok(RelocationScanReport {
        searched_dirs: search_dirs.to_vec(),
        scanned_file_count: scanned.len(),
        entries,
    })
}

fn update_project_asset_ref(
    project: &mut Project,
    asset_id: AudioAssetId,
    bytes: &[u8],
    new_rel_path: String,
) {
    let fnv = fnv1a_64(bytes);
    let wav = parse_wav_header(bytes);
    if let Some(asset_ref) = project.audio_assets.get_mut(&asset_id) {
        asset_ref.relative_path = new_rel_path;
        asset_ref.content_fnv1a_64 = fnv;
        if let Some(info) = wav {
            if info.sample_rate_hz >= MIN_AUDIO_ASSET_SAMPLE_RATE_HZ
                && info.sample_rate_hz <= MAX_AUDIO_ASSET_SAMPLE_RATE_HZ
            {
                asset_ref.sample_rate_hz = info.sample_rate_hz;
            }
            if info.channels >= MIN_AUDIO_ASSET_CHANNELS
                && info.channels <= MAX_AUDIO_ASSET_CHANNELS
            {
                asset_ref.channels = info.channels;
            }
            if info.frame_count > 0 {
                asset_ref.frame_count = info.frame_count;
            }
        }
    }
}

pub fn apply_relocations(
    project: &mut Project,
    loaded_assets: &mut BTreeMap<AudioAssetId, Vec<u8>>,
    missing: &[MissingAssetDescriptor],
    scan_report: Option<&RelocationScanReport>,
    resolutions: &BTreeMap<AudioAssetId, RelocationResolution>,
) -> Result<RelocationApplyReport, ProjectArchiveError> {
    let mut report = RelocationApplyReport::default();

    for descriptor in missing {
        let Some(resolution) = resolutions.get(&descriptor.asset_id) else {
            report.unresolved_count = report.unresolved_count.saturating_add(1);
            report.outcomes.push(RelocationAssetOutcome {
                asset_id: descriptor.asset_id,
                outcome: RelocationOutcomeKind::Unresolved,
                resolved_path: None,
                new_sha256: None,
                byte_len: 0,
            });
            continue;
        };

        let scan_entry = scan_report.and_then(|r| {
            r.entries
                .iter()
                .find(|e| e.descriptor.asset_id == descriptor.asset_id)
        });

        match resolution {
            RelocationResolution::AutoBest => {
                let Some(entry) = scan_entry else {
                    report.unresolved_count = report.unresolved_count.saturating_add(1);
                    report.outcomes.push(RelocationAssetOutcome {
                        asset_id: descriptor.asset_id,
                        outcome: RelocationOutcomeKind::Unresolved,
                        resolved_path: None,
                        new_sha256: None,
                        byte_len: 0,
                    });
                    continue;
                };
                let Some(best_idx) = entry.recommended_index else {
                    report.unresolved_count = report.unresolved_count.saturating_add(1);
                    report.outcomes.push(RelocationAssetOutcome {
                        asset_id: descriptor.asset_id,
                        outcome: RelocationOutcomeKind::Unresolved,
                        resolved_path: None,
                        new_sha256: None,
                        byte_len: 0,
                    });
                    continue;
                };
                let candidate = &entry.candidates[best_idx];
                let bytes =
                    fs::read(&candidate.path).map_err(|source| ProjectArchiveError::Io {
                        path: candidate.path.clone(),
                        source,
                    })?;
                let sha = sha256_hex(&bytes);
                let byte_len = bytes.len() as u64;
                let rel_path = format!("assets/{sha}.wav");
                update_project_asset_ref(project, descriptor.asset_id, &bytes, rel_path);
                loaded_assets.insert(descriptor.asset_id, bytes);
                report.relocated_count = report.relocated_count.saturating_add(1);
                let kind = if candidate.match_kind == RelocationMatchKind::ExactSha256 {
                    RelocationOutcomeKind::RelocatedExact
                } else {
                    RelocationOutcomeKind::RelocatedHeuristic
                };
                report.outcomes.push(RelocationAssetOutcome {
                    asset_id: descriptor.asset_id,
                    outcome: kind,
                    resolved_path: Some(candidate.path.clone()),
                    new_sha256: Some(sha),
                    byte_len,
                });
            }
            RelocationResolution::CandidateIndex(idx) => {
                let candidate =
                    scan_entry
                        .and_then(|e| e.candidates.get(*idx))
                        .ok_or_else(|| ProjectArchiveError::InvalidRelocationCandidate {
                            asset_id: descriptor.asset_id,
                            reason: format!("candidate index {idx} out of bounds"),
                        })?;
                let bytes =
                    fs::read(&candidate.path).map_err(|source| ProjectArchiveError::Io {
                        path: candidate.path.clone(),
                        source,
                    })?;
                let sha = sha256_hex(&bytes);
                let byte_len = bytes.len() as u64;
                let rel_path = format!("assets/{sha}.wav");
                update_project_asset_ref(project, descriptor.asset_id, &bytes, rel_path);
                loaded_assets.insert(descriptor.asset_id, bytes);
                report.relocated_count = report.relocated_count.saturating_add(1);
                let kind = if candidate.match_kind == RelocationMatchKind::ExactSha256 {
                    RelocationOutcomeKind::RelocatedExact
                } else {
                    RelocationOutcomeKind::RelocatedHeuristic
                };
                report.outcomes.push(RelocationAssetOutcome {
                    asset_id: descriptor.asset_id,
                    outcome: kind,
                    resolved_path: Some(candidate.path.clone()),
                    new_sha256: Some(sha),
                    byte_len,
                });
            }
            RelocationResolution::ManualReplace(manual_path) => {
                if !manual_path.is_file() {
                    return Err(ProjectArchiveError::InvalidRelocationCandidate {
                        asset_id: descriptor.asset_id,
                        reason: format!(
                            "manual replacement path '{}' does not exist",
                            manual_path.display()
                        ),
                    });
                }
                let bytes = fs::read(manual_path).map_err(|source| ProjectArchiveError::Io {
                    path: manual_path.clone(),
                    source,
                })?;
                let sha = sha256_hex(&bytes);
                let byte_len = bytes.len() as u64;
                let rel_path = format!("assets/{sha}.wav");
                update_project_asset_ref(project, descriptor.asset_id, &bytes, rel_path);
                loaded_assets.insert(descriptor.asset_id, bytes);
                report.relocated_count = report.relocated_count.saturating_add(1);
                report.outcomes.push(RelocationAssetOutcome {
                    asset_id: descriptor.asset_id,
                    outcome: RelocationOutcomeKind::ReplacedManually,
                    resolved_path: Some(manual_path.clone()),
                    new_sha256: Some(sha),
                    byte_len,
                });
            }
            RelocationResolution::SilentPlaceholder => {
                let sr = descriptor.expected_sample_rate_hz.max(44_100);
                let ch = descriptor.expected_channels.max(2);
                let frames = descriptor.expected_frame_count.max(1_024);
                let bytes = generate_silent_pcm16_wav_bytes(sr, ch, frames);
                let sha = sha256_hex(&bytes);
                let byte_len = bytes.len() as u64;
                let rel_path = format!("assets/{sha}.wav");
                update_project_asset_ref(project, descriptor.asset_id, &bytes, rel_path);
                loaded_assets.insert(descriptor.asset_id, bytes);
                report.placeholder_count = report.placeholder_count.saturating_add(1);
                report.outcomes.push(RelocationAssetOutcome {
                    asset_id: descriptor.asset_id,
                    outcome: RelocationOutcomeKind::SilentPlaceholder,
                    resolved_path: None,
                    new_sha256: Some(sha),
                    byte_len,
                });
            }
        }
    }

    Ok(report)
}
