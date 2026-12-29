use std::collections::BTreeMap;
use std::sync::Arc;

use unbound_daw_core::id::{ClipId, NoteId, TrackId};
use unbound_daw_core::model::{
    BusTarget, GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, Pan, Project, Track,
};
use unbound_daw_core::patch::{NonEmptyString, PatchGraph};
use unbound_daw_core::preset_library::factory_instruments::{
    PreviewNoteEvent, build_factory_instrument_specs,
};
use unbound_daw_core::preset_library::{PresetPayload, validate_preset_envelope};
use unbound_daw_core::sampler_mastering::{SamplerFilterKind, SamplerMatrixSpec};
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, SampleFrame, SampleRate, Tick, TickDuration, TimeSignature, Timebase,
};
use unbound_daw_dsp::{
    AudioAssetStore, ChokeGroupId, CompiledSamplerMatrix, DetailedAcousticReport, DspNodeRegistry,
    KeyVelocityZone, NoteSource, OfflineRenderer, RenderSeed, RoundRobinGroup, RoundRobinMode,
    SamplerAdsrConfig, SamplerFilterConfig, SamplerFilterMode, SamplerMatrixEngine,
    SamplerMatrixPatch, SamplerNoteEvent, SamplerNoteEventKind, SamplerPitchTune, SamplerSlot,
    SamplerSlotSource, WhiteboxDrumKind, analyze_stereo_slices_detailed,
};

fn build_midi_clip(notes: &[PreviewNoteEvent]) -> MidiClip {
    let mut map = BTreeMap::new();
    let mut max_end = 960_u64 * 4;
    for (idx, n) in notes.iter().enumerate() {
        let nid = NoteId::new((idx + 1) as u64);
        max_end = max_end.max(n.start_tick + n.duration_ticks + 480);
        map.insert(
            nid,
            MidiNote {
                id: nid,
                start_offset: Tick::new(n.start_tick),
                duration: TickDuration::new(n.duration_ticks).unwrap(),
                pitch: MidiPitch::new(n.pitch).unwrap(),
                velocity: MidiVelocity::new(n.velocity).unwrap(),
                extra_fields: BTreeMap::new(),
            },
        );
    }
    MidiClip {
        id: ClipId::new(1),
        name: NonEmptyString::new("Preview").unwrap(),
        start: Tick::ZERO,
        duration: TickDuration::new(max_end).unwrap(),
        notes: map,
        extra_fields: BTreeMap::new(),
    }
}

fn build_single_track_project(
    name: &str,
    patch: PatchGraph,
    notes: &[PreviewNoteEvent],
) -> Arc<Project> {
    let clip = build_midi_clip(notes);
    let mut clips = BTreeMap::new();
    clips.insert(clip.id, clip);
    let track = Track {
        id: TrackId::new(1),
        name: NonEmptyString::new(name).unwrap(),
        color_index: 0,
        mute: false,
        solo: false,
        gain_db: GainDb::new(0.0).unwrap(),
        pan: Pan::new(0.0).unwrap(),
        output_target: BusTarget::Master,
        sends: BTreeMap::new(),
        record_arm: Default::default(),
        clips,
        audio_clips: BTreeMap::new(),
        patch,
        freeze_state: Default::default(),
        extra_fields: BTreeMap::new(),
    };
    let mut project = Project::new(
        NonEmptyString::new("Factory Preset Acoustic Gate").unwrap(),
        Timebase::new(
            BpmMilli::new(120_000).unwrap(),
            TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
        ),
    );
    project.tracks.insert(TrackId::new(1), track);
    project.id_allocator.ensure_above(10_000).unwrap();
    Arc::new(project)
}

fn map_key_to_whitebox_drum(key: u8) -> WhiteboxDrumKind {
    match key {
        36 => WhiteboxDrumKind::Kick,
        37 => WhiteboxDrumKind::Rim,
        38 => WhiteboxDrumKind::Snare,
        39 => WhiteboxDrumKind::Clap,
        42 => WhiteboxDrumKind::ClosedHat,
        45 => WhiteboxDrumKind::LowTom,
        46 => WhiteboxDrumKind::OpenHat,
        47 => WhiteboxDrumKind::MidTom,
        50 => WhiteboxDrumKind::HighTom,
        _ => WhiteboxDrumKind::Ride,
    }
}

fn convert_sampler_spec_to_whitebox_patch(spec: &SamplerMatrixSpec) -> SamplerMatrixPatch {
    let mut rr_groups = BTreeMap::new();
    let mut zones = Vec::with_capacity(spec.zones.len());

    for z in &spec.zones {
        if let Some(rr) = z.round_robin_group {
            rr_groups.entry(rr.get()).or_insert(RoundRobinGroup {
                group_id: rr.get() as u32,
                mode: RoundRobinMode::Sequential,
            });
        }
        let filter_mode = match z.filter_adsr.filter_kind {
            SamplerFilterKind::LowPass => SamplerFilterMode::Lowpass,
            SamplerFilterKind::HighPass => SamplerFilterMode::Highpass,
            SamplerFilterKind::BandPass => SamplerFilterMode::Bandpass,
        };
        let duration_ms = ((z.end_frame as f64) / 48.0).clamp(40.0, 750.0);
        let choke = z
            .choke_group
            .and_then(|c| ChokeGroupId::new(c.get() as u16).ok());
        zones.push(KeyVelocityZone {
            zone_id: z.zone_id.get() as u32,
            key_min: z.key_range.low,
            key_max: z.key_range.high,
            root_key: z.root_key,
            pitch_track: false,
            vel_min: z.velocity_range.low,
            vel_max: z.velocity_range.high,
            round_robin_group_id: z.round_robin_group.map(|g| g.get() as u32),
            choke_group: choke,
            slots: vec![SamplerSlot {
                slot_id: z.zone_id.get() as u32,
                source: SamplerSlotSource::WhiteboxPercussion {
                    kind: map_key_to_whitebox_drum(z.root_key),
                    duration_ms,
                },
                sample_start_frame: z.start_frame,
                sample_end_frame: z.end_frame,
                loop_range: None,
                pitch_tune: SamplerPitchTune {
                    semitones: z.pitch_semitones,
                    cents: z.pitch_cents,
                },
                gain_db: z.gain_db,
                pan: z.pan,
                amp_adsr: SamplerAdsrConfig {
                    attack_ms: z.filter_adsr.attack_ms.max(0.5),
                    decay_ms: z.filter_adsr.decay_ms.max(10.0),
                    sustain_level: z.filter_adsr.sustain.clamp(0.1, 1.0),
                    release_ms: z.filter_adsr.release_ms.max(15.0),
                },
                filter: SamplerFilterConfig {
                    enabled: true,
                    mode: filter_mode,
                    cutoff_hz: z.filter_adsr.cutoff_hz,
                    resonance_q: 0.707 + z.filter_adsr.resonance * 2.0,
                    env_depth_hz: 0.0,
                    env_adsr: SamplerAdsrConfig {
                        attack_ms: 1.0,
                        decay_ms: 60.0,
                        sustain_level: 0.5,
                        release_ms: 40.0,
                    },
                },
                output_sends: vec![],
            }],
        });
    }

    SamplerMatrixPatch {
        name: spec.name.as_str().to_string(),
        master_gain_db: -3.5,
        choke_fade_ms: spec.choke_fade_ms,
        dc_block_enabled: true,
        safety_limiter_enabled: true,
        send_bus_count: 0,
        round_robin_groups: rr_groups.into_values().collect(),
        zones,
    }
}

fn render_sampler_kit_report(
    spec: &SamplerMatrixSpec,
    notes: &[PreviewNoteEvent],
    sr: SampleRate,
    seed: RenderSeed,
) -> DetailedAcousticReport {
    let patch = convert_sampler_spec_to_whitebox_patch(spec);
    let assets = AudioAssetStore::new();
    let compiled = CompiledSamplerMatrix::compile(&patch, sr, &assets, seed).unwrap();
    let mut engine = SamplerMatrixEngine::new(compiled);

    let mut events = Vec::with_capacity(notes.len());
    for n in notes {
        let frame = (n.start_tick * u64::from(sr.get())) / 1920;
        events.push(SamplerNoteEvent {
            sample_frame: frame,
            kind: SamplerNoteEventKind::NoteOn {
                pitch: n.pitch,
                velocity: n.velocity,
                source: NoteSource::Sequence,
            },
        });
    }
    let rendered = engine.render_offline(&events, 72_000).unwrap();
    analyze_stereo_slices_detailed(&rendered.left, &rendered.right, sr)
}

#[derive(Debug, Clone)]
struct AcousticSignature {
    id: String,
    centroid_hz: f64,
    low_dbfs: f64,
    mid_dbfs: f64,
    high_dbfs: f64,
}

#[test]
fn all_100_plus_factory_instruments_pass_headless_acoustic_and_spectral_gates() {
    let specs = build_factory_instrument_specs().unwrap();
    assert!(specs.len() >= 100);

    let registry = DspNodeRegistry::new();
    let sr = SampleRate::new(48_000).unwrap();
    let seed = RenderSeed::new(0xFA07_0279);
    let render_end = SampleFrame::new(72_000);

    let mut by_category: BTreeMap<String, Vec<AcousticSignature>> = BTreeMap::new();

    for spec in &specs {
        let env = &spec.envelope;
        let id = env.metadata.id.as_str();
        validate_preset_envelope(env).unwrap();

        let report = match &env.payload {
            PresetPayload::SynthPatch(payload) => {
                payload.patch.validate(&registry).unwrap_or_else(|e| {
                    panic!("preset '{id}' failed DspNodeRegistry validation: {e:?}");
                });
                let project = build_single_track_project(
                    env.metadata.name.as_str(),
                    payload.patch.clone(),
                    &spec.preview_notes,
                );
                OfflineRenderer::render_buffer_detailed(
                    &project,
                    sr,
                    seed,
                    SampleFrame::ZERO,
                    render_end,
                    &registry,
                )
                .unwrap_or_else(|e| panic!("preset '{id}' failed OfflineRenderer: {e:?}"))
                .report
            }
            PresetPayload::DrumSamplerKit(payload) => {
                render_sampler_kit_report(&payload.matrix, &spec.preview_notes, sr, seed)
            }
            PresetPayload::MasteringChain(_) => {
                panic!("unexpected mastering chain in factory instrument pack: {id}");
            }
        };

        assert_eq!(
            report.core.nan_inf_count, 0,
            "preset '{id}' produced NaN/Inf samples"
        );
        assert_eq!(
            report.core.clip_sample_count, 0,
            "preset '{id}' clipped: peak={:.4}, true_peak_dbtp={:.2}",
            report.core.peak_abs, report.true_peak_dbtp
        );
        assert!(
            report.core.rms_dbfs >= -48.0,
            "preset '{id}' is too quiet/silent: rms_dbfs={:.2}",
            report.core.rms_dbfs
        );
        assert!(
            report.true_peak_dbtp <= -0.5,
            "preset '{id}' exceeded -0.5 dBTP ceiling: true_peak_dbtp={:.2}",
            report.true_peak_dbtp
        );
        assert!(
            report.core.dc_offset_l.abs() < 0.02 && report.core.dc_offset_r.abs() < 0.02,
            "preset '{id}' DC offset out of bounds: L={:.5}, R={:.5}",
            report.core.dc_offset_l,
            report.core.dc_offset_r
        );

        let centroid_hz = report
            .acoustic_features
            .map(|f| f.spectral_centroid_hz)
            .unwrap_or(0.0);
        assert!(
            centroid_hz.is_finite() && centroid_hz > 20.0,
            "preset '{id}' has invalid spectral centroid: {centroid_hz}"
        );

        by_category
            .entry(env.metadata.category.as_str().to_string())
            .or_default()
            .push(AcousticSignature {
                id: id.to_string(),
                centroid_hz,
                low_dbfs: report.core.band_energies.low_dbfs,
                mid_dbfs: report.core.band_energies.mid_dbfs,
                high_dbfs: report.core.band_energies.high_dbfs,
            });
    }

    let mean_centroid = |cat: &str| -> f64 {
        let items = by_category
            .get(cat)
            .unwrap_or_else(|| panic!("missing category '{cat}'"));
        items.iter().map(|s| s.centroid_hz).sum::<f64>() / (items.len() as f64)
    };

    let bass_centroid = mean_centroid("instruments/bass");
    let lead_centroid = mean_centroid("instruments/lead");
    let pluck_centroid = mean_centroid("instruments/pluck");
    let fm_centroid = mean_centroid("instruments/fm");

    assert!(
        lead_centroid > bass_centroid * 1.4,
        "Lead family spectral centroid ({lead_centroid:.1} Hz) must be clearly brighter than Bass ({bass_centroid:.1} Hz)"
    );
    assert!(
        pluck_centroid > bass_centroid * 1.3,
        "Pluck family spectral centroid ({pluck_centroid:.1} Hz) must be clearly brighter than Bass ({bass_centroid:.1} Hz)"
    );
    assert!(
        fm_centroid > bass_centroid * 1.3,
        "FM family spectral centroid ({fm_centroid:.1} Hz) must be clearly brighter than Bass ({bass_centroid:.1} Hz)"
    );

    for (cat, items) in &by_category {
        let min_c = items
            .iter()
            .map(|s| s.centroid_hz)
            .fold(f64::INFINITY, f64::min);
        let max_c = items.iter().map(|s| s.centroid_hz).fold(0.0_f64, f64::max);
        let spread = max_c - min_c;
        assert!(
            spread > 60.0,
            "category '{cat}' lacks intra-family spectral diversity (min={min_c:.1} Hz, max={max_c:.1} Hz)"
        );

        let mut distinct_band_profiles = 0usize;
        for pair in items.windows(2) {
            let a = &pair[0];
            let b = &pair[1];
            let delta = (a.low_dbfs - b.low_dbfs).abs()
                + (a.mid_dbfs - b.mid_dbfs).abs()
                + (a.high_dbfs - b.high_dbfs).abs()
                + (a.centroid_hz - b.centroid_hz).abs() * 0.01;
            if delta > 0.8 {
                distinct_band_profiles += 1;
            }
        }
        assert!(
            distinct_band_profiles >= items.len() / 2,
            "category '{cat}' has too few spectrally distinct adjacent presets: {distinct_band_profiles}/{}",
            items.len()
        );
        assert!(!items[0].id.is_empty());
    }
}
