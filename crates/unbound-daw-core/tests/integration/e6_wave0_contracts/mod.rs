mod bundle_and_record;
mod tempo_map_and_acoustic;

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use unbound_daw_core::acoustic::{
    AcousticReport, BandEnergies, DetailedAcousticReport, SpectralBandProfile,
};
use unbound_daw_core::audio_clip::AudioAssetRef;
use unbound_daw_core::id::AudioAssetId;
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

static TEST_DIR_SEQ: AtomicU64 = AtomicU64::new(0);

pub(super) fn unique_temp_dir(label: &str) -> PathBuf {
    let seq = TEST_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("unbound_daw_e6_w0_{label}_{pid}_{seq}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

pub(super) fn sample_project_with_assets() -> (Project, AudioAssetId, AudioAssetId) {
    let mut project = Project::new(
        NonEmptyString::new("Epoch 6 Bundle Project").unwrap(),
        Timebase::new(
            BpmMilli::new(120_000).unwrap(),
            TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
        ),
    );
    let id_a = project.id_allocator.allocate_audio_asset().unwrap();
    let id_b = project.id_allocator.allocate_audio_asset().unwrap();
    project.audio_assets.insert(
        id_a,
        AudioAssetRef {
            id: id_a,
            name: NonEmptyString::new("kick_a.wav").unwrap(),
            relative_path: "/abs/host/path/kick_a.wav".to_owned(),
            sample_rate_hz: 48_000,
            channels: 2,
            frame_count: 1_024,
            content_fnv1a_64: 1,
            extra_fields: BTreeMap::new(),
        },
    );
    project.audio_assets.insert(
        id_b,
        AudioAssetRef {
            id: id_b,
            name: NonEmptyString::new("kick_dup.wav").unwrap(),
            relative_path: "C:\\host\\kick_dup.wav".to_owned(),
            sample_rate_hz: 48_000,
            channels: 2,
            frame_count: 1_024,
            content_fnv1a_64: 1,
            extra_fields: BTreeMap::new(),
        },
    );
    (project, id_a, id_b)
}

pub(super) fn sample_detailed_report(
    lufs: f64,
    lufs_gated: bool,
    true_peak_dbtp: f64,
) -> DetailedAcousticReport {
    DetailedAcousticReport {
        core: AcousticReport {
            frame_count: 48_000,
            peak_abs: 0.5,
            peak_dbfs: -6.02,
            rms_abs: 0.14,
            rms_dbfs: -17.08,
            dc_offset_l: 0.0,
            dc_offset_r: 0.0,
            clip_sample_count: 0,
            nan_inf_count: 0,
            band_energies: BandEnergies {
                low_dbfs: -18.0,
                mid_dbfs: -16.0,
                high_dbfs: -20.0,
            },
            approx_lufs: -15.5,
            max_step_delta: 0.1,
        },
        sample_rate_hz: 48_000,
        integrated_lufs: lufs,
        lufs_gated,
        true_peak_abs: 0.52,
        true_peak_dbtp,
        clip_ratio: 0.0,
        spectral_bands: SpectralBandProfile::silence(),
        acoustic_features: None,
    }
}
