use std::collections::BTreeMap;
use std::f64::consts::TAU;

use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::groove_pool::{
    GrooveBinding, GrooveGrid, GrooveId, GrooveSourceKind, factory_groove_by_id,
};
use unbound_daw_core::id::{ClipId, NoteId};
use unbound_daw_core::model::{MidiClip, MidiNote, MidiPitch, MidiVelocity};
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::tempo_map::{TempoCurve, TempoMap, TempoPoint, TimeSignaturePoint};
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, PPQ, SampleRate, Tick, TickDuration, TimeSignature, Timebase,
};
use unbound_daw_dsp::groove_pool::{
    AudioGrooveExtractConfig, CompiledGrooveParams, CompiledGrooveTable, GrooveDspError,
    MidiGrooveExtractConfig, apply_groove_block_in_place, apply_groove_event_in_place,
    bake_midi_clip_with_groove, canonical_clip_groove_events, evaluate_clip_with_groove,
    extract_groove_from_midi_clip, extract_groove_from_stereo_audio,
};
use unbound_daw_dsp::stretch::TransientDetectorConfig;
use unbound_daw_dsp::tempo::TempoIntegrator;

fn build_swung_midi_clip(step_count: usize, swing_offset_ticks: u64) -> MidiClip {
    let step_ticks = GrooveGrid::Sixteenth.step_ticks();
    let mut notes = BTreeMap::new();
    for step in 0..step_count {
        let note_id = NoteId::new((step + 1) as u64);
        let offset = if step % 2 == 1 { swing_offset_ticks } else { 0 };
        let start = (step as u64) * step_ticks + offset;
        let vel = if step % 4 == 0 {
            120
        } else if step % 2 == 1 {
            72
        } else {
            96
        };
        let dur = if step % 2 == 1 { 180 } else { 240 };
        notes.insert(
            note_id,
            MidiNote {
                id: note_id,
                start_offset: Tick::new(start),
                duration: TickDuration::new(dur).unwrap(),
                pitch: MidiPitch::new(36 + (step as u8 % 8)).unwrap(),
                velocity: MidiVelocity::new(vel).unwrap(),
                extra_fields: BTreeMap::new(),
            },
        );
    }
    MidiClip {
        id: ClipId::new(1),
        name: NonEmptyString::new("SwungSource").unwrap(),
        start: Tick::ZERO,
        duration: TickDuration::new((step_count as u64) * step_ticks + 240).unwrap(),
        notes,
        extra_fields: BTreeMap::new(),
    }
}

fn synth_swung_drum_audio(
    tempo: &TempoIntegrator,
    total_steps: usize,
    swing_offset_ticks: f64,
    total_frames: usize,
) -> (Vec<f32>, Vec<f32>) {
    let sr = f64::from(tempo.sample_rate().get());
    let step_ticks = GrooveGrid::Sixteenth.step_ticks() as f64;
    let mut left = vec![0.0_f32; total_frames];
    let mut right = vec![0.0_f32; total_frames];
    let hit_len = (0.045 * sr) as usize;

    for step in 0..total_steps {
        let offset_ticks = if step % 2 == 1 {
            swing_offset_ticks
        } else {
            0.0
        };
        let tick = (step as f64) * step_ticks + offset_ticks;
        let beat = tick / (PPQ as f64);
        let onset = tempo.beat_to_sample(beat).round() as usize;
        let amp = if step % 4 == 0 {
            0.95_f64
        } else if step % 2 == 1 {
            0.42_f64
        } else {
            0.68_f64
        };
        for j in 0..hit_len {
            let idx = onset + j;
            if idx >= total_frames {
                break;
            }
            let t = (j as f64) / sr;
            let env = (-t * 140.0).exp();
            let click = (TAU * 3_400.0 * t).sin() * (-t * 420.0).exp();
            let body = (TAU * 180.0 * t).sin() * env;
            let sample = (amp * (0.55 * click + 0.45 * body)) as f32;
            left[idx] += sample;
            right[idx] += sample * 0.98;
        }
    }
    (left, right)
}

#[test]
fn midi_groove_extraction_recovers_swing_and_accent_without_mutating_clip() {
    let clip = build_swung_midi_clip(32, 48);
    let snapshot = clip.clone();

    let config = MidiGrooveExtractConfig {
        id: GrooveId::new("extracted_midi_swing").unwrap(),
        name: NonEmptyString::new("Extracted MIDI Swing").unwrap(),
        grid: GrooveGrid::Sixteenth,
        step_count: 16,
    };
    let template = extract_groove_from_midi_clip(&clip, &config).unwrap();

    assert_eq!(clip, snapshot);
    assert_eq!(template.source, GrooveSourceKind::ExtractedMidi);
    assert_eq!(template.step_count(), 16);

    for step in 0..16 {
        let point = template.point_at_step(step).unwrap();
        if step % 2 == 1 {
            assert!((point.timing_offset_ticks - 48).abs() <= 1);
            assert!(point.velocity_scale < 0.9);
            assert!((point.duration_scale - 0.75).abs() < 1e-6);
        } else {
            assert_eq!(point.timing_offset_ticks, 0);
            assert!((point.duration_scale - 1.0).abs() < 1e-6);
        }
    }
    assert!(
        template.point_at_step(0).unwrap().velocity_scale
            > template.point_at_step(1).unwrap().velocity_scale
    );

    let empty_clip = MidiClip {
        notes: BTreeMap::new(),
        ..clip
    };
    assert!(matches!(
        extract_groove_from_midi_clip(&empty_clip, &config),
        Err(GrooveDspError::EmptyMidiClip)
    ));
}

#[test]
fn audio_transient_groove_extraction_recovers_swing_and_preserves_pcm() {
    let sr_hz = 48_000_u32;
    let tempo_map = TempoMap::constant(Timebase::new(
        BpmMilli::new(120_000).unwrap(),
        TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
    ));
    let tempo = TempoIntegrator::compile(tempo_map, SampleRate::new(sr_hz).unwrap()).unwrap();
    let total_frames = sr_hz as usize * 5;
    let (left, right) = synth_swung_drum_audio(&tempo, 32, 45.0, total_frames);
    let left_snapshot = left.clone();
    let right_snapshot = right.clone();

    let mut detector = TransientDetectorConfig::new(sr_hz).unwrap();
    detector.min_gap_ms = 60.0;
    detector.sensitivity = 1.8;

    let config = AudioGrooveExtractConfig {
        id: GrooveId::new("extracted_audio_swing").unwrap(),
        name: NonEmptyString::new("Extracted Audio Swing").unwrap(),
        grid: GrooveGrid::Sixteenth,
        step_count: 16,
        clip_start_tick: Tick::ZERO,
        transient_config: detector,
    };
    let template = extract_groove_from_stereo_audio(&left, &right, &tempo, &config).unwrap();

    assert_eq!(left, left_snapshot);
    assert_eq!(right, right_snapshot);
    assert_eq!(template.source, GrooveSourceKind::ExtractedAudio);
    assert_eq!(template.step_count(), 16);

    let mut even_sum = 0_i64;
    let mut odd_sum = 0_i64;
    for step in 0..16 {
        let offset = template.point_at_step(step).unwrap().timing_offset_ticks;
        if step % 2 == 0 {
            even_sum += offset;
            assert!(offset.abs() <= 12, "even step {step} offset={offset}");
        } else {
            odd_sum += offset;
            assert!(
                (offset - 45).abs() <= 12,
                "odd step {step} offset={offset}, expected ~45"
            );
        }
    }
    let avg_even = (even_sum as f64) / 8.0;
    let avg_odd = (odd_sum as f64) / 8.0;
    assert!((avg_odd - avg_even - 45.0).abs() <= 10.0);

    let silence = vec![0.0_f32; 8_192];
    assert!(matches!(
        extract_groove_from_stereo_audio(&silence, &silence, &tempo, &config),
        Err(GrooveDspError::NoTransientsDetected)
    ));

    let mismatched_sr =
        TempoIntegrator::compile(tempo.tempo_map().clone(), SampleRate::new(44_100).unwrap())
            .unwrap();
    assert!(matches!(
        extract_groove_from_stereo_audio(&left, &right, &mismatched_sr, &config),
        Err(GrooveDspError::SampleRateMismatch { .. })
    ));

    let ramp_map = TempoMap::new(
        vec![
            TempoPoint {
                tick: Tick::ZERO,
                bpm_milli: BpmMilli::new(110_000).unwrap(),
                curve: TempoCurve::Linear,
            },
            TempoPoint {
                tick: Tick::new(PPQ * 8),
                bpm_milli: BpmMilli::new(130_000).unwrap(),
                curve: TempoCurve::Step,
            },
        ],
        vec![TimeSignaturePoint {
            tick: Tick::ZERO,
            time_signature: TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
        }],
    )
    .unwrap();
    let ramp_tempo = TempoIntegrator::compile(ramp_map, SampleRate::new(sr_hz).unwrap()).unwrap();
    let (ramp_l, ramp_r) = synth_swung_drum_audio(&ramp_tempo, 16, 40.0, sr_hz as usize * 5);
    let ramp_tpl =
        extract_groove_from_stereo_audio(&ramp_l, &ramp_r, &ramp_tempo, &config).unwrap();
    let ramp_odd_avg: f64 = (1..16)
        .step_by(2)
        .map(|s| ramp_tpl.point_at_step(s).unwrap().timing_offset_ticks as f64)
        .sum::<f64>()
        / 8.0;
    assert!(
        (ramp_odd_avg - 40.0).abs() <= 12.0,
        "ramp_odd_avg={ramp_odd_avg}"
    );
}

#[test]
fn realtime_offline_parity_determinism_and_assert_no_alloc_gate() {
    let mut clip = build_swung_midi_clip(64, 0);
    for (idx, note) in clip.notes.values_mut().enumerate() {
        let drift = if idx % 3 == 0 { 17 } else { 0 };
        note.start_offset = Tick::new(note.start_offset.get() + drift);
    }
    let clip_snapshot = clip.clone();

    let template = factory_groove_by_id("mpc_16_swing_62").unwrap();
    let binding = GrooveBinding {
        groove_id: template.id.clone(),
        quantize_amount: 0.85,
        timing_amount: 0.9,
        velocity_amount: 0.75,
        humanize_timing_ticks: 18,
        humanize_velocity: 12,
        seed: 0xC0FF_EE42,
    };

    let offline_events = evaluate_clip_with_groove(&clip, &template, &binding).unwrap();
    assert_eq!(clip, clip_snapshot);

    let baked = bake_midi_clip_with_groove(
        &clip,
        &template,
        &binding,
        ClipId::new(99),
        NonEmptyString::new("BakedGroove").unwrap(),
    )
    .unwrap();
    assert_eq!(clip, clip_snapshot);
    assert_eq!(baked.notes.len(), offline_events.len());
    for event in &offline_events {
        let note = &baked.notes[&NoteId::new(event.note_id)];
        assert_eq!(note.start_offset.get(), event.start_tick);
        assert_eq!(note.duration.get(), event.duration_ticks);
        assert_eq!(note.pitch.get(), event.pitch);
        assert_eq!(note.velocity.get(), event.velocity);
    }

    let table = CompiledGrooveTable::compile(&template).unwrap();
    let params = CompiledGrooveParams::from_binding(&binding).unwrap();
    let raw_events = canonical_clip_groove_events(&clip);
    let mut rt_single = raw_events.clone();
    let mut rt_chunked = raw_events.clone();

    assert_no_alloc(|| {
        for _ in 0..512 {
            rt_single.copy_from_slice(&raw_events);
            for (idx, event) in rt_single.iter_mut().enumerate() {
                apply_groove_event_in_place(event, idx as u64, &table, &params);
            }

            rt_chunked.copy_from_slice(&raw_events);
            let mut offset = 0usize;
            while offset < rt_chunked.len() {
                let end = (offset + 7).min(rt_chunked.len());
                apply_groove_block_in_place(
                    &mut rt_chunked[offset..end],
                    offset as u64,
                    &table,
                    &params,
                );
                offset = end;
            }
        }
    });

    assert_eq!(rt_single, offline_events);
    assert_eq!(rt_chunked, offline_events);

    let alt_binding = GrooveBinding {
        seed: 0xDEAD_BEEF,
        ..binding
    };
    let alt_events = evaluate_clip_with_groove(&clip, &template, &alt_binding).unwrap();
    assert_ne!(alt_events, offline_events);
}
