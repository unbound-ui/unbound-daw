use std::sync::Arc;

use unbound_daw_core::acoustic::SpectralBandProfile;
use unbound_daw_core::automix::{
    AutoMixMaskingFinding, AutoMixTrackRole, AutoMixTrackStemSummary, SpectralBandKind,
};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::{SampleFrame, SampleRate};
use unbound_daw_dsp::{DspNodeRegistry, OfflineRenderer, RenderSeed};

use crate::error::McpError;

pub const MASKING_ENERGY_FLOOR_DBFS: f64 = -48.0;
pub const MASKING_FINDING_THRESHOLD: f64 = 0.25;

pub const ALL_SPECTRAL_BANDS: [SpectralBandKind; 6] = [
    SpectralBandKind::SubBass,
    SpectralBandKind::Bass,
    SpectralBandKind::LowMid,
    SpectralBandKind::HighMid,
    SpectralBandKind::Presence,
    SpectralBandKind::Brilliance,
];

pub fn band_energy(profile: &SpectralBandProfile, band: SpectralBandKind) -> f64 {
    match band {
        SpectralBandKind::SubBass => profile.sub_bass_dbfs,
        SpectralBandKind::Bass => profile.bass_dbfs,
        SpectralBandKind::LowMid => profile.low_mid_dbfs,
        SpectralBandKind::HighMid => profile.high_mid_dbfs,
        SpectralBandKind::Presence => profile.presence_dbfs,
        SpectralBandKind::Brilliance => profile.brilliance_dbfs,
    }
}

pub const fn role_priority(role: AutoMixTrackRole) -> u8 {
    match role {
        AutoMixTrackRole::Vocal => 7,
        AutoMixTrackRole::Lead => 6,
        AutoMixTrackRole::Drums => 5,
        AutoMixTrackRole::Bass => 4,
        AutoMixTrackRole::Harmony => 3,
        AutoMixTrackRole::Pad => 2,
        AutoMixTrackRole::Fx => 1,
        AutoMixTrackRole::Other => 0,
    }
}

pub fn role_band_weight(
    role_a: AutoMixTrackRole,
    role_b: AutoMixTrackRole,
    band: SpectralBandKind,
) -> f64 {
    let pair = (role_a, role_b);
    let has_pair = |x: AutoMixTrackRole, y: AutoMixTrackRole| {
        (pair.0 == x && pair.1 == y) || (pair.0 == y && pair.1 == x)
    };
    let is_low = matches!(band, SpectralBandKind::SubBass | SpectralBandKind::Bass);
    let is_mid_presence = matches!(
        band,
        SpectralBandKind::LowMid | SpectralBandKind::HighMid | SpectralBandKind::Presence
    );

    if is_low && has_pair(AutoMixTrackRole::Bass, AutoMixTrackRole::Drums) {
        return 1.5;
    }
    if is_mid_presence
        && (has_pair(AutoMixTrackRole::Lead, AutoMixTrackRole::Harmony)
            || has_pair(AutoMixTrackRole::Lead, AutoMixTrackRole::Pad)
            || has_pair(AutoMixTrackRole::Vocal, AutoMixTrackRole::Harmony)
            || has_pair(AutoMixTrackRole::Vocal, AutoMixTrackRole::Pad))
    {
        return 1.4;
    }
    if is_mid_presence && has_pair(AutoMixTrackRole::Lead, AutoMixTrackRole::Vocal) {
        return 1.45;
    }
    if is_low
        && (pair.0 == AutoMixTrackRole::Bass || pair.1 == AutoMixTrackRole::Bass)
        && (pair.0 != AutoMixTrackRole::Fx && pair.1 != AutoMixTrackRole::Fx)
    {
        return 1.25;
    }
    if is_low && (pair.0 == AutoMixTrackRole::Fx || pair.1 == AutoMixTrackRole::Fx) {
        return 0.8;
    }
    1.0
}

pub fn build_isolated_stem_project(project: &Project, target_track_id: TrackId) -> Project {
    let mut isolated = project.clone();
    for (&track_id, track) in &mut isolated.tracks {
        track.mute = track_id != target_track_id;
        track.solo = false;
    }
    isolated
}

#[expect(clippy::too_many_arguments)]
pub fn render_track_stem(
    project: &Project,
    track_id: TrackId,
    role: AutoMixTrackRole,
    sample_rate: SampleRate,
    render_seed: RenderSeed,
    start: SampleFrame,
    end: SampleFrame,
    registry: &DspNodeRegistry,
) -> Result<AutoMixTrackStemSummary, McpError> {
    let isolated = Arc::new(build_isolated_stem_project(project, track_id));
    let rendered = OfflineRenderer::render_buffer_detailed(
        &isolated,
        sample_rate,
        render_seed,
        start,
        end,
        registry,
    )?;
    Ok(AutoMixTrackStemSummary {
        track_id,
        role,
        integrated_lufs: rendered.report.integrated_lufs,
        spectral_bands: rendered.report.spectral_bands,
    })
}

pub fn compute_spectral_masking(
    stems: &[AutoMixTrackStemSummary],
) -> (f64, Vec<AutoMixMaskingFinding>) {
    let mut ordered: Vec<&AutoMixTrackStemSummary> = stems.iter().collect();
    ordered.sort_by_key(|stem| stem.track_id);

    let mut total_masking = 0.0_f64;
    let mut findings = Vec::new();

    for i in 0..ordered.len() {
        for j in (i + 1)..ordered.len() {
            let stem_a = ordered[i];
            let stem_b = ordered[j];
            for band in ALL_SPECTRAL_BANDS {
                let e_a = band_energy(&stem_a.spectral_bands, band);
                let e_b = band_energy(&stem_b.spectral_bands, band);
                if !e_a.is_finite() || !e_b.is_finite() {
                    continue;
                }
                let min_e = e_a.min(e_b);
                if min_e <= MASKING_ENERGY_FLOOR_DBFS {
                    continue;
                }
                let overlap_db = (e_a - e_b).abs();
                let w_prox = (-overlap_db / 6.0).exp();
                let w_level = ((min_e + 48.0) / 36.0).clamp(0.0, 1.0);
                let w_role = role_band_weight(stem_a.role, stem_b.role, band);
                let severity = (w_prox * w_level * w_role).clamp(0.0, 1.0);
                total_masking += severity;
                if severity >= MASKING_FINDING_THRESHOLD {
                    findings.push(AutoMixMaskingFinding {
                        track_a: stem_a.track_id,
                        track_b: stem_b.track_id,
                        band,
                        severity,
                        overlap_db,
                        track_a_energy_dbfs: e_a,
                        track_b_energy_dbfs: e_b,
                    });
                }
            }
        }
    }

    findings.sort_by(|a, b| {
        b.severity
            .total_cmp(&a.severity)
            .then_with(|| a.track_a.cmp(&b.track_a))
            .then_with(|| a.track_b.cmp(&b.track_b))
            .then_with(|| a.band.cmp(&b.band))
    });

    (total_masking, findings)
}
