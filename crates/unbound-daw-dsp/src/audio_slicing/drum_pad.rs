use std::collections::BTreeMap;

use unbound_daw_core::audio_clip::{
    MAX_AUDIO_ASSET_SAMPLE_RATE_HZ, MIN_AUDIO_ASSET_SAMPLE_RATE_HZ,
};
use unbound_daw_core::audio_slicing::{
    AudioSlicePlan, AudioSlicingError, MAX_DRUM_PAD_SLICES, SliceToDrumPadSpec,
    validate_slice_to_drum_pad_spec,
};
use unbound_daw_core::id::{ClipId, NoteId};
use unbound_daw_core::model::{MidiClip, MidiNote, MidiPitch, MidiVelocity};
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::sampler_mastering::{
    SamplerFilterAdsr, SamplerFilterKind, SamplerKeyRange, SamplerMatrixSpec, SamplerVelocityRange,
    SamplerZoneId, SamplerZoneSpec, validate_sampler_matrix,
};
use unbound_daw_core::timebase::{
    RoundingMode, SampleFrame, SampleRate, Tick, TickDuration, Timebase,
};

use super::slicer::AudioSlicingDspError;

#[derive(Debug, Clone, PartialEq)]
pub struct DrumPadSliceOutput {
    pub matrix: SamplerMatrixSpec,
    pub midi_clip: MidiClip,
}

pub fn slice_to_drum_pad(
    plan: &AudioSlicePlan,
    spec: &SliceToDrumPadSpec,
    sample_rate_hz: u32,
    timebase: Timebase,
    clip_id: ClipId,
    clip_start: Tick,
    clip_name: NonEmptyString,
) -> Result<DrumPadSliceOutput, AudioSlicingDspError> {
    if !(MIN_AUDIO_ASSET_SAMPLE_RATE_HZ..=MAX_AUDIO_ASSET_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
    {
        return Err(AudioSlicingDspError::InvalidSampleRate { sample_rate_hz });
    }
    validate_slice_to_drum_pad_spec(spec)?;
    if plan.markers.is_empty() {
        return Err(AudioSlicingError::EmptySliceMarkers.into());
    }

    let sr = SampleRate::new(sample_rate_hz)?;
    let pad_count = usize::from(spec.max_pads)
        .min(MAX_DRUM_PAD_SLICES)
        .min(plan.markers.len());

    let mut zones = Vec::with_capacity(pad_count);
    let mut notes = BTreeMap::new();
    let mut max_end_tick = 1_u64;
    let velocity = MidiVelocity::new(spec.midi_velocity)?;

    for (idx, marker) in plan.markers.iter().take(pad_count).enumerate() {
        let midi_key = spec.base_midi_key + idx as u8;
        let zone_id = SamplerZoneId::new((idx as u64) + 1)?;
        let zone_name = NonEmptyString::new(format!("Slice {:02}", idx + 1))?;

        zones.push(SamplerZoneSpec {
            zone_id,
            name: zone_name,
            asset_id: plan.asset_id,
            key_range: SamplerKeyRange::new(midi_key, midi_key)?,
            root_key: midi_key,
            velocity_range: SamplerVelocityRange::new(1, 127)?,
            start_frame: marker.start_frame,
            end_frame: marker.end_frame,
            loop_range: None,
            pitch_semitones: 0,
            pitch_cents: 0.0,
            gain_db: 0.0,
            pan: 0.0,
            filter_adsr: SamplerFilterAdsr {
                filter_kind: SamplerFilterKind::LowPass,
                cutoff_hz: 20_000.0,
                resonance: 0.0,
                attack_ms: spec.edge_fade_ms,
                decay_ms: 0.0,
                sustain: 1.0,
                release_ms: spec.edge_fade_ms.max(5.0),
                envelope_amount: 0.0,
            },
            round_robin_group: None,
            round_robin_order: 0,
            choke_group: spec.choke_group,
        });

        let start_tick = timebase.sample_to_tick(
            SampleFrame::new(marker.start_frame),
            sr,
            RoundingMode::Nearest,
        )?;
        let end_tick = timebase.sample_to_tick(
            SampleFrame::new(marker.end_frame),
            sr,
            RoundingMode::Nearest,
        )?;
        let duration_ticks = end_tick.get().saturating_sub(start_tick.get()).max(1);
        let note_end = start_tick.get().saturating_add(duration_ticks);
        if note_end > max_end_tick {
            max_end_tick = note_end;
        }

        let note_id = NoteId::new((idx as u64) + 1);
        notes.insert(
            note_id,
            MidiNote {
                id: note_id,
                start_offset: start_tick,
                duration: TickDuration::new(duration_ticks)?,
                pitch: MidiPitch::new(midi_key)?,
                velocity,
                extra_fields: BTreeMap::new(),
            },
        );
    }

    let matrix = SamplerMatrixSpec {
        track_id: spec.target_track_id,
        name: spec.kit_name.clone(),
        max_polyphony: spec.max_polyphony,
        choke_fade_ms: spec.choke_fade_ms,
        zones,
    };
    validate_sampler_matrix(&matrix, None)?;

    let midi_clip = MidiClip {
        id: clip_id,
        name: clip_name,
        start: clip_start,
        duration: TickDuration::new(max_end_tick)?,
        notes,
        extra_fields: BTreeMap::new(),
    };

    Ok(DrumPadSliceOutput { matrix, midi_clip })
}
