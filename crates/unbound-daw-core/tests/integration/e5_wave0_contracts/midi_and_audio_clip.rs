use std::collections::BTreeMap;

use unbound_daw_core::audio_clip::{
    AudioAssetRef, AudioClip, AudioFadeCurve, WAVEFORM_PYRAMID_BUCKET_SIZES, WaveformPeakBucket,
    WaveformPeakLevel, WaveformPeaks,
};
use unbound_daw_core::id::{AudioAssetId, AudioClipId, AutoMixSessionId, IdAllocator};
use unbound_daw_core::midi_record::{
    CountInBars, MidiInputDeviceSelection, MidiPortDescriptor, MidiQuantizeGrid, MidiRecordError,
    MidiRecordMode, MidiRecordSessionState, MidiRecordingSnapshot, RecordedMidiNote,
    TrackRecordArm, quantize_recorded_notes,
};
use unbound_daw_core::model::{GainDb, MidiPitch, MidiVelocity, ModelError};
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::{PPQ, Tick, TickDuration, TickRange};

#[test]
fn id_allocator_supports_e5_identifiers() {
    let mut alloc = IdAllocator::new();
    let asset_id: AudioAssetId = alloc.allocate_audio_asset().unwrap();
    let clip_id: AudioClipId = alloc.allocate_audio_clip().unwrap();
    let session_id: AutoMixSessionId = alloc.allocate_automix_session().unwrap();
    assert_eq!(asset_id.get(), 1);
    assert_eq!(clip_id.get(), 2);
    assert_eq!(session_id.get(), 3);
    assert_eq!(alloc.peek_next(), 4);
}

#[test]
fn midi_record_contracts_quantize_and_roundtrip() {
    assert_eq!(MidiQuantizeGrid::Off.step_ticks(), None);
    assert_eq!(MidiQuantizeGrid::Quarter.step_ticks(), Some(PPQ));
    assert_eq!(MidiQuantizeGrid::Eighth.step_ticks(), Some(480));
    assert_eq!(MidiQuantizeGrid::Sixteenth.step_ticks(), Some(240));
    assert_eq!(MidiQuantizeGrid::ThirtySecond.step_ticks(), Some(120));
    assert_eq!(MidiQuantizeGrid::TripletEighth.step_ticks(), Some(320));

    assert_eq!(CountInBars::default().get(), 1);
    assert_eq!(CountInBars::new(4).unwrap().get(), 4);
    assert_eq!(
        CountInBars::new(5).unwrap_err(),
        MidiRecordError::InvalidCountInBars(5)
    );
    assert!(serde_json::from_str::<CountInBars>("5").is_err());

    let port = MidiPortDescriptor {
        port_id: NonEmptyString::new("virtual:loopback-0").unwrap(),
        name: NonEmptyString::new("Virtual MIDI Loopback 1").unwrap(),
        is_virtual: true,
        connected: true,
    };
    assert_eq!(port.display_name(), "Virtual MIDI Loopback 1");
    assert!(port.is_virtual_loopback());

    let snapshot = MidiRecordingSnapshot {
        selected_device: MidiInputDeviceSelection::VirtualLoopback,
        active_port: Some(port.clone()),
        available_ports: vec![port],
        state: MidiRecordSessionState::Recording {
            start_tick: Tick::new(960),
            active_note_count: 1,
            recorded_note_count: 3,
        },
        mode: MidiRecordMode::Overdub,
        quantize: MidiQuantizeGrid::Sixteenth,
        count_in_bars: CountInBars::new(2).unwrap(),
        count_in_remaining_beats: 0,
        count_in_total_beats: 8,
        input_pulse_counter: 12,
        active_note_count: 1,
        recorded_note_count: 3,
    };
    assert!(snapshot.is_recording());
    assert!(!snapshot.is_counting_in());
    let json = serde_json::to_string(&snapshot).unwrap();
    let decoded: MidiRecordingSnapshot = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded, snapshot);

    let take_range = TickRange::new(Tick::new(0), Tick::new(960)).unwrap();
    let raw_notes = vec![RecordedMidiNote {
        abs_start_tick: Tick::new(230),
        duration: TickDuration::new(250).unwrap(),
        pitch: MidiPitch::new(60).unwrap(),
        velocity: MidiVelocity::new(100).unwrap(),
    }];
    let quantized = quantize_recorded_notes(&raw_notes, MidiQuantizeGrid::Sixteenth, take_range);
    assert_eq!(quantized.len(), 1);
    assert_eq!(quantized[0].abs_start_tick, Tick::new(240));
    assert_eq!(quantized[0].duration, TickDuration::new(250).unwrap());

    let invalid_arm = TrackRecordArm {
        armed: true,
        monitor_input: true,
        input_channel: Some(16),
        input_device: MidiInputDeviceSelection::None,
    };
    assert_eq!(
        invalid_arm.validate().unwrap_err(),
        ModelError::InvalidInputMidiChannel(16)
    );
}

#[test]
fn audio_clip_waveform_peaks_and_validation() {
    assert_eq!(WAVEFORM_PYRAMID_BUCKET_SIZES, [64, 256, 1024, 4096]);

    let asset = AudioAssetRef {
        id: AudioAssetId::new(10),
        name: NonEmptyString::new("vocal_take.wav").unwrap(),
        relative_path: "audio/vocal_take.wav".to_string(),
        sample_rate_hz: 48_000,
        channels: 2,
        frame_count: 96_000,
        content_fnv1a_64: 0x1234_5678,
        extra_fields: BTreeMap::new(),
    };
    assert!(asset.validate().is_ok());

    let mut bad_asset = asset.clone();
    bad_asset.frame_count = 0;
    assert!(matches!(
        bad_asset.validate(),
        Err(ModelError::InvalidAudioAssetMeta { .. })
    ));

    let clip = AudioClip {
        id: AudioClipId::new(11),
        asset_id: asset.id,
        name: NonEmptyString::new("Chorus Vocal").unwrap(),
        start: Tick::new(0),
        duration: TickDuration::new(1_920).unwrap(),
        source_offset_frames: 1_024,
        gain_db: GainDb::new(-3.0).unwrap(),
        fade_in_ticks: 240,
        fade_out_ticks: 480,
        fade_curve: AudioFadeCurve::EqualPower,
        muted: false,
        stretch_mode: Default::default(),
        stretch_ratio_milli: Default::default(),
        source_bpm_milli: None,
        extra_fields: BTreeMap::new(),
    };
    assert!(clip.validate(&asset).is_ok());

    let mut bad_fades = clip.clone();
    bad_fades.fade_in_ticks = 1_500;
    bad_fades.fade_out_ticks = 500;
    assert!(matches!(
        bad_fades.validate(&asset),
        Err(ModelError::InvalidAudioClipFades { .. })
    ));

    let mut bad_offset = clip.clone();
    bad_offset.source_offset_frames = 96_000;
    assert!(matches!(
        bad_offset.validate(&asset),
        Err(ModelError::AudioClipSourceOffsetOutOfBounds { .. })
    ));

    let bucket = WaveformPeakBucket {
        min_l: -0.4,
        max_l: 0.6,
        min_r: -0.8,
        max_r: 0.3,
    };
    assert_eq!(bucket.mono_min_max(), (-0.8, 0.6));

    let peaks = WaveformPeaks {
        source_sample_rate_hz: 48_000,
        source_frame_count: 128,
        channels: 2,
        levels: vec![WaveformPeakLevel {
            frames_per_bucket: 64,
            buckets: vec![bucket, bucket],
        }],
    };
    assert!(!peaks.is_empty());
}
