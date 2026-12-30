use std::collections::BTreeMap;

use super::bass_pocket::generate_bass_stream;
use super::euclidean::generate_drum_stream;
use super::harmony_voicing::{generate_harmony_bundle, synthesize_default_progression};
use super::types::{
    AccompRole, AccompanimentEnsemble, AccompanimentQualityReport, AccompanimentRequest,
    BassPattern, EmptyProgressionPolicy, HarmonyTexture, MAX_PROGRESSION_BARS, PitchClass,
    SymbolicAccompError, VariantProfile, VoiceLeadingMetrics,
};

pub fn generate_accompaniment(
    request: &AccompanimentRequest,
) -> Result<AccompanimentEnsemble, SymbolicAccompError> {
    generate_with_profile(request, VariantProfile::CleanGroove, 0)
}

pub fn generate_variants(
    request: &AccompanimentRequest,
    variant_count: usize,
) -> Result<Vec<AccompanimentEnsemble>, SymbolicAccompError> {
    if variant_count == 0 || variant_count > 3 {
        return Err(SymbolicAccompError::InvalidVariantCount(variant_count));
    }

    let profiles = [
        (
            VariantProfile::CleanGroove,
            0_i8,
            request.harmony_texture,
            request.bass_pattern,
            false,
        ),
        (
            VariantProfile::SyncopatedAdvance,
            1_i8,
            HarmonyTexture::CompingSyncopated,
            BassPattern::SyncopatedFunk,
            request.include_arpeggio_layer,
        ),
        (
            VariantProfile::LushTexture,
            2_i8,
            HarmonyTexture::ArpeggioUpDown,
            BassPattern::WalkingPassing,
            true,
        ),
    ];

    let mut variants = Vec::with_capacity(variant_count);
    for (idx, &(profile, density_delta, texture, bass_pattern, include_arp)) in
        profiles.iter().take(variant_count).enumerate()
    {
        let mut variant_req = request.clone();
        variant_req.seed = request
            .seed
            .wrapping_add((idx as u64).wrapping_mul(0x9E37_79B9));
        if idx > 0 {
            variant_req.harmony_texture = texture;
            variant_req.bass_pattern = bass_pattern;
            variant_req.include_arpeggio_layer = include_arp;
        }
        variants.push(generate_with_profile(&variant_req, profile, density_delta)?);
    }
    Ok(variants)
}

fn generate_with_profile(
    request: &AccompanimentRequest,
    profile: VariantProfile,
    density_delta: i8,
) -> Result<AccompanimentEnsemble, SymbolicAccompError> {
    if request.bars == 0 || request.bars > MAX_PROGRESSION_BARS {
        return Err(SymbolicAccompError::InvalidBarCount(request.bars));
    }

    let resolved_chords = if request.chord_progression.is_empty() {
        match request.empty_progression_policy {
            EmptyProgressionPolicy::Reject => {
                return Err(SymbolicAccompError::EmptyChordProgression);
            }
            EmptyProgressionPolicy::AutoSynthesize => synthesize_default_progression(
                request.tonic,
                request.scale_mode,
                request.style,
                request.time_signature,
                request.bars,
            )?,
        }
    } else {
        for chord in &request.chord_progression {
            if chord.duration_beats == 0 {
                return Err(SymbolicAccompError::InvalidChordDurationBeats(0));
            }
        }
        request.chord_progression.clone()
    };

    let drum_track = generate_drum_stream(
        request.time_signature,
        request.style,
        request.bars,
        request.seed,
        request.enable_phrase_fills,
        density_delta,
    )?;

    let harmony_bundle = generate_harmony_bundle(
        &resolved_chords,
        request.time_signature,
        request.style,
        request.harmony_texture,
        request.bars,
        request.seed,
        request.include_arpeggio_layer,
    )?;

    let bass_track = generate_bass_stream(
        &harmony_bundle.spans,
        &drum_track.kick_onset_ticks,
        request.tonic,
        request.scale_mode,
        request.time_signature,
        request.bass_pattern,
        request.seed,
    )?;

    let total_ticks = u64::from(request.bars)
        .checked_mul(request.time_signature.ticks_per_bar())
        .ok_or(SymbolicAccompError::TickOverflow)?;

    let mut total_pitched = 0_usize;
    let mut in_scale_pitched = 0_usize;
    for ev in bass_track
        .stream
        .events
        .iter()
        .chain(harmony_bundle.harmony_stream.events.iter())
        .chain(
            harmony_bundle
                .arpeggio_stream
                .iter()
                .flat_map(|s| s.events.iter()),
        )
    {
        total_pitched += 1;
        if request
            .scale_mode
            .contains(request.tonic, PitchClass::from_midi(ev.pitch))
        {
            in_scale_pitched += 1;
        }
    }
    let in_scale_ratio = if total_pitched == 0 {
        1.0
    } else {
        (in_scale_pitched as f64) / (total_pitched as f64)
    };

    let mut event_counts_by_role = BTreeMap::new();
    event_counts_by_role.insert(AccompRole::Drums, drum_track.stream.events.len());
    event_counts_by_role.insert(AccompRole::Bass, bass_track.stream.events.len());
    event_counts_by_role.insert(
        AccompRole::Harmony,
        harmony_bundle.harmony_stream.events.len(),
    );
    if let Some(arp) = &harmony_bundle.arpeggio_stream {
        event_counts_by_role.insert(AccompRole::Arpeggio, arp.events.len());
    }

    let quality = AccompanimentQualityReport {
        total_ticks,
        bars: request.bars,
        in_scale_ratio,
        kick_bass_alignment_ratio: bass_track.kick_bass_alignment_ratio,
        voice_leading: VoiceLeadingMetrics {
            average_semitone_movement: harmony_bundle.average_semitone_movement,
            max_semitone_movement: harmony_bundle.max_semitone_movement,
            voice_crossing_count: harmony_bundle.voice_crossing_count,
            harmony_bass_collision_count: bass_track.harmony_bass_collision_count,
            parallel_fifth_or_octave_violations: bass_track.parallel_fifth_or_octave_violations,
        },
        event_counts_by_role,
    };

    Ok(AccompanimentEnsemble {
        seed: request.seed,
        profile,
        resolved_chords,
        drums: drum_track.stream,
        bass: bass_track.stream,
        harmony: harmony_bundle.harmony_stream,
        arpeggio: harmony_bundle.arpeggio_stream,
        kick_onset_ticks: drum_track.kick_onset_ticks,
        quality,
    })
}
