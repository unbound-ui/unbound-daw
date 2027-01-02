use super::*;

fn append_le_chunk(dst: &mut Vec<u8>, id: [u8; 4], payload: &[u8]) {
    dst.extend_from_slice(&id);
    dst.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    dst.extend_from_slice(payload);
    if payload.len() % 2 == 1 {
        dst.push(0);
    }
}

fn append_be_chunk_local(dst: &mut Vec<u8>, id: [u8; 4], payload: &[u8]) {
    dst.extend_from_slice(&id);
    dst.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    dst.extend_from_slice(payload);
    if payload.len() % 2 == 1 {
        dst.push(0);
    }
}

fn build_wav_fixture(
    sample_rate: u32,
    channels: u16,
    bit_depth: u16,
    total_frames: u32,
    acid: Option<&AcidMetadata>,
    strc: Option<&StrcMetadata>,
) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(b"WAVE");
    let block_align = channels * bit_depth.div_ceil(8);
    let byte_rate = sample_rate * u32::from(block_align);
    let mut fmt = Vec::with_capacity(16);
    fmt.extend_from_slice(&1u16.to_le_bytes());
    fmt.extend_from_slice(&channels.to_le_bytes());
    fmt.extend_from_slice(&sample_rate.to_le_bytes());
    fmt.extend_from_slice(&byte_rate.to_le_bytes());
    fmt.extend_from_slice(&block_align.to_le_bytes());
    fmt.extend_from_slice(&bit_depth.to_le_bytes());
    append_le_chunk(&mut body, *b"fmt ", &fmt);

    if let Some(a) = acid {
        let acid_bytes = encode_acid_chunk(a);
        append_le_chunk(&mut body, *b"acid", &acid_bytes);
    }
    if let Some(s) = strc {
        let strc_bytes = encode_strc_chunk(s);
        append_le_chunk(&mut body, *b"strc", &strc_bytes);
    }
    let data_len = total_frames as usize * usize::from(block_align);
    let data = vec![0u8; data_len];
    append_le_chunk(&mut body, *b"data", &data);

    let mut out = Vec::with_capacity(8 + body.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend_from_slice(&body);
    out
}

fn build_aiff_fixture(
    sample_rate: f64,
    channels: u16,
    bit_depth: u16,
    total_frames: u32,
    tags: &BTreeMap<String, String>,
    basc_payload: Option<&[u8]>,
    cate_text: Option<&str>,
    mark_payload: Option<&[u8]>,
    trns_markers: Option<&[SliceMarker]>,
) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(b"AIFF");
    let mut comm = Vec::with_capacity(18);
    comm.extend_from_slice(&channels.to_be_bytes());
    comm.extend_from_slice(&total_frames.to_be_bytes());
    comm.extend_from_slice(&bit_depth.to_be_bytes());
    comm.extend_from_slice(&encode_ieee80_extended_be(sample_rate));
    append_be_chunk_local(&mut body, *b"COMM", &comm);
    if let Some(b) = basc_payload {
        append_be_chunk_local(&mut body, *b"basc", b);
    }
    if let Some(c) = cate_text {
        append_be_chunk_local(&mut body, *b"cate", c.as_bytes());
    }
    if !tags.is_empty() {
        append_be_chunk_local(&mut body, *b"INFO", &encode_caf_info_chunk(tags));
    }
    if let Some(m) = mark_payload {
        append_be_chunk_local(&mut body, *b"MARK", m);
    }
    if let Some(t) = trns_markers {
        append_be_chunk_local(&mut body, *b"trns", &encode_apple_trns_chunk(t));
    }
    let mut out = Vec::with_capacity(8 + body.len());
    out.extend_from_slice(b"FORM");
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    out.extend_from_slice(&body);
    out
}

fn build_caf_fixture(
    sample_rate: f64,
    channels: u32,
    bit_depth: u32,
    data_bytes: usize,
    tags: &BTreeMap<String, String>,
    cate_text: Option<&str>,
    trns_markers: Option<&[SliceMarker]>,
) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"caff");
    out.extend_from_slice(&1u16.to_be_bytes());
    out.extend_from_slice(&0u16.to_be_bytes());

    let mut desc = Vec::with_capacity(32);
    desc.extend_from_slice(&sample_rate.to_be_bytes());
    desc.extend_from_slice(b"lpcm");
    desc.extend_from_slice(&0u32.to_be_bytes());
    let bpp = channels * (bit_depth / 8);
    desc.extend_from_slice(&bpp.to_be_bytes());
    desc.extend_from_slice(&1u32.to_be_bytes());
    desc.extend_from_slice(&channels.to_be_bytes());
    desc.extend_from_slice(&bit_depth.to_be_bytes());
    out.extend_from_slice(b"desc");
    out.extend_from_slice(&(desc.len() as i64).to_be_bytes());
    out.extend_from_slice(&desc);

    if !tags.is_empty() {
        let info = encode_caf_info_chunk(tags);
        out.extend_from_slice(b"info");
        out.extend_from_slice(&(info.len() as i64).to_be_bytes());
        out.extend_from_slice(&info);
    }
    if let Some(c) = cate_text {
        out.extend_from_slice(b"cate");
        out.extend_from_slice(&(c.len() as i64).to_be_bytes());
        out.extend_from_slice(c.as_bytes());
    }
    if let Some(t) = trns_markers {
        let trns = encode_apple_trns_chunk(t);
        out.extend_from_slice(b"trns");
        out.extend_from_slice(&(trns.len() as i64).to_be_bytes());
        out.extend_from_slice(&trns);
    }
    let mut data_payload = Vec::with_capacity(4 + data_bytes);
    data_payload.extend_from_slice(&0u32.to_be_bytes());
    data_payload.resize(4 + data_bytes, 0u8);
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data_payload.len() as i64).to_be_bytes());
    out.extend_from_slice(&data_payload);
    out
}

fn sample_rex2_fixture() -> Rex2Metadata {
    let mut tags = BTreeMap::new();
    tags.insert("key".to_string(), "D minor".to_string());
    tags.insert("category".to_string(), "Drums".to_string());
    tags.insert("title".to_string(), "Breakbeat 125".to_string());
    Rex2Metadata {
        header: Rex2Header {
            version: 2,
            channels: 2,
            sample_rate: 44_100,
            bit_depth: 16,
            tempo_bpm: 125.0,
            time_signature: TimeSignature::four_four(),
            bars: 2,
            beats: 8,
            ppq_resolution: 15_360,
            total_frames: 169_344,
            slice_count: 4,
        },
        slices: vec![
            Rex2SliceEntry {
                index: 0,
                start_frame: 0,
                end_frame: 21_168,
                length_frames: 21_168,
                ppq_position: 0,
                beat_position: 0.0,
                pitch_offset_cents: 0,
                gain_db: 0.0,
                is_downbeat: true,
            },
            Rex2SliceEntry {
                index: 1,
                start_frame: 21_168,
                end_frame: 42_336,
                length_frames: 21_168,
                ppq_position: 15_360,
                beat_position: 1.0,
                pitch_offset_cents: 0,
                gain_db: -1.5,
                is_downbeat: false,
            },
            Rex2SliceEntry {
                index: 2,
                start_frame: 63_504,
                end_frame: 84_672,
                length_frames: 21_168,
                ppq_position: 46_080,
                beat_position: 3.0,
                pitch_offset_cents: 25,
                gain_db: 0.5,
                is_downbeat: false,
            },
            Rex2SliceEntry {
                index: 3,
                start_frame: 84_672,
                end_frame: 105_840,
                length_frames: 21_168,
                ppq_position: 61_440,
                beat_position: 4.0,
                pitch_offset_cents: 0,
                gain_db: 0.0,
                is_downbeat: true,
            },
        ],
        tags,
    }
}

#[test]
fn test_container_detection_and_errors() {
    let empty_err = detect_container_kind(&[]);
    assert!(matches!(empty_err, Err(MetadataError::EmptyInput)));
    assert!(
        empty_err
            .err()
            .is_some_and(|e| e.to_string().contains("空"))
    );

    assert!(matches!(
        detect_container_kind(b"RI"),
        Err(MetadataError::TruncatedData { .. })
    ));
    assert!(matches!(
        detect_container_kind(b"ABCD1234EFGH"),
        Err(MetadataError::InvalidContainerSignature { .. })
    ));
    assert_eq!(
        detect_container_kind(b"RIFF\0\0\0\0WAVE"),
        Ok(AudioContainerKind::Wav)
    );
    assert_eq!(
        detect_container_kind(b"RF64\0\0\0\0WAVE"),
        Ok(AudioContainerKind::Wav)
    );
    assert_eq!(
        detect_container_kind(b"FORM\0\0\0\0AIFF"),
        Ok(AudioContainerKind::Aiff)
    );
    assert_eq!(
        detect_container_kind(b"FORM\0\0\0\0AIFC"),
        Ok(AudioContainerKind::Aifc)
    );
    assert_eq!(
        detect_container_kind(b"caff\x00\x01\x00\x00"),
        Ok(AudioContainerKind::Caf)
    );
    assert_eq!(
        detect_container_kind(b"CAT \0\0\0\0REX2"),
        Ok(AudioContainerKind::Rex2)
    );
    assert_eq!(
        AudioContainerKind::Wav.byte_order(),
        ByteOrder::LittleEndian
    );
    assert_eq!(AudioContainerKind::Rex2.byte_order(), ByteOrder::BigEndian);
}

#[test]
fn test_ieee80_extended_float_roundtrip() {
    for sr in [8_000.0_f64, 44_100.0, 48_000.0, 96_000.0, 192_000.0] {
        let encoded = encode_ieee80_extended_be(sr);
        let decoded = decode_ieee80_extended_be(encoded);
        assert!((decoded - sr).abs() < 0.01);
    }
    assert_eq!(
        decode_ieee80_extended_be(encode_ieee80_extended_be(0.0)),
        0.0
    );
}

#[test]
fn test_pitch_class_and_key_signature_math() {
    assert_eq!(PitchClass::from_midi(60), Ok(PitchClass::C));
    assert_eq!(PitchClass::from_midi(69), Ok(PitchClass::A));
    assert!(matches!(
        PitchClass::from_midi(128),
        Err(MetadataError::InvalidMidiNote { note: 128 })
    ));
    assert_eq!(PitchClass::from_name("F#"), Ok(PitchClass::FSharp));
    assert_eq!(PitchClass::from_name("Bb"), Ok(PitchClass::ASharp));
    assert_eq!(PitchClass::C.shortest_delta_to(PitchClass::B), -1);
    assert_eq!(PitchClass::C.shortest_delta_to(PitchClass::D), 2);
    assert_eq!(PitchClass::G.transpose(5), PitchClass::C);
    assert_eq!(PitchClass::CSharp.enharmonic_flat_name(), "Db");

    let k1 = KeySignature::parse_tag("C major");
    assert!(k1.is_ok());
    if let Ok(key) = k1 {
        assert_eq!(key.root, PitchClass::C);
        assert_eq!(key.mode, MusicalScaleMode::Major);
        assert!(!key.is_minor());
    }
    let k2 = KeySignature::parse_tag("Am");
    assert!(k2.is_ok());
    if let Ok(key) = k2 {
        assert_eq!(key.root, PitchClass::A);
        assert_eq!(key.mode, MusicalScaleMode::Minor);
        assert!(key.is_minor());
        assert_eq!(key.relative_major_root(), PitchClass::C);
    }
    assert!(matches!(
        KeySignature::parse_tag("H major"),
        Err(MetadataError::InvalidKeyTag { .. })
    ));
    let src = KeySignature::new(PitchClass::A, MusicalScaleMode::Minor, 0.9);
    let dst = KeySignature::new(PitchClass::C, MusicalScaleMode::Major, 0.9);
    assert_eq!(src.shortest_semitone_delta(&dst), 0);
}

#[test]
fn test_time_signature_and_stream_info() {
    let ts44 = TimeSignature::new(4, 4);
    assert!(ts44.is_ok());
    if let Ok(ts) = ts44 {
        assert!((ts.quarter_beats_per_bar() - 4.0).abs() < 1e-6);
        assert!((ts.bar_duration_sec(120.0) - 2.0).abs() < 1e-6);
    }
    let ts68 = TimeSignature::new(6, 8);
    assert!(ts68.is_ok());
    if let Ok(ts) = ts68 {
        assert!((ts.quarter_beats_per_bar() - 3.0).abs() < 1e-6);
    }
    assert!(matches!(
        TimeSignature::new(4, 3),
        Err(MetadataError::InvalidTimeSignature { .. })
    ));
    assert!(matches!(
        AudioStreamInfo::new(4_000, 2, 16, 100),
        Err(MetadataError::InvalidSampleRate { .. })
    ));
    assert!(matches!(
        AudioStreamInfo::new(44_100, 0, 16, 100),
        Err(MetadataError::InvalidChannelCount { .. })
    ));
}

#[test]
fn test_wav_acid_and_strc_roundtrip() {
    let acid = AcidMetadata {
        flags: AcidChunkFlags {
            one_shot: false,
            root_note_set: true,
            stretch_enabled: true,
            disk_based: false,
            high_octave: false,
        },
        root_note: 62,
        root_pitch_class: Some(PitchClass::D),
        raw_unknown_u16: 0,
        raw_reserved_f32: 0.0,
        num_beats: 8,
        meter: TimeSignature::four_four(),
        tempo_bpm: 120.0,
    };
    let strc = StrcMetadata {
        header: StrcHeader {
            version: 2,
            slice_count: 3,
            flags: 0,
            reserved: 0,
            sample_rate_hint: Some(44_100),
            tempo_bpm_hint: Some(120.0),
        },
        slices: vec![
            StrcSliceEntry {
                id: 1,
                sample_offset: 0,
                length_samples: 22_050,
                slice_type: 1,
                data_position: 0,
                confidence: 0.95,
            },
            StrcSliceEntry {
                id: 2,
                sample_offset: 22_050,
                length_samples: 22_050,
                slice_type: 0,
                data_position: 1,
                confidence: 0.88,
            },
            StrcSliceEntry {
                id: 3,
                sample_offset: 44_100,
                length_samples: 22_050,
                slice_type: 0,
                data_position: 2,
                confidence: 0.91,
            },
        ],
    };
    let wav = build_wav_fixture(44_100, 2, 16, 176_400, Some(&acid), Some(&strc));
    let parsed = parse_audio_clip_metadata(&wav);
    assert!(parsed.is_ok());
    if let Ok(meta) = parsed {
        assert_eq!(meta.container, AudioContainerKind::Wav);
        assert_eq!(meta.loop_kind, LoopPlaybackKind::TempoLocked);
        assert_eq!(meta.tempo_bpm, Some(120.0));
        assert_eq!(meta.beat_count, Some(8.0));
        assert_eq!(meta.root_midi_note, Some(62));
        assert_eq!(meta.slices.len(), 3);
        assert!(meta.source_chunks.contains("acid"));
        assert!(meta.source_chunks.contains("strc"));
        let report = build_quality_report(&meta);
        assert!(report.has_tempo);
        assert!(report.has_key);
        assert!(report.has_slices);
        assert!(report.is_monotonic_slices);
        assert!((report.readiness_score - 1.0).abs() < 1e-6);
    }
}

#[test]
fn test_wav_strc_error_cases() {
    let stream_res = AudioStreamInfo::new(44_100, 2, 16, 10_000);
    assert!(stream_res.is_ok());
    let stream = match stream_res {
        Ok(s) => s,
        Err(_) => return,
    };
    let bad_oob = StrcMetadata {
        header: StrcHeader {
            version: 1,
            slice_count: 1,
            flags: 0,
            reserved: 0,
            sample_rate_hint: Some(44_100),
            tempo_bpm_hint: Some(120.0),
        },
        slices: vec![StrcSliceEntry {
            id: 1,
            sample_offset: 20_000,
            length_samples: 1_000,
            slice_type: 0,
            data_position: 0,
            confidence: 0.5,
        }],
    };
    assert!(matches!(
        parse_strc_chunk(&encode_strc_chunk(&bad_oob), &stream),
        Err(MetadataError::SliceOutOfBounds { .. })
    ));

    let bad_mono = StrcMetadata {
        header: StrcHeader {
            version: 1,
            slice_count: 2,
            flags: 0,
            reserved: 0,
            sample_rate_hint: None,
            tempo_bpm_hint: None,
        },
        slices: vec![
            StrcSliceEntry {
                id: 1,
                sample_offset: 5_000,
                length_samples: 100,
                slice_type: 0,
                data_position: 0,
                confidence: 0.8,
            },
            StrcSliceEntry {
                id: 2,
                sample_offset: 2_000,
                length_samples: 100,
                slice_type: 0,
                data_position: 1,
                confidence: 0.8,
            },
        ],
    };
    assert!(matches!(
        parse_strc_chunk(&encode_strc_chunk(&bad_mono), &stream),
        Err(MetadataError::NonMonotonicSlices { .. })
    ));
}

#[test]
fn test_caf_and_aiff_apple_loops_parsing() {
    let mut tags = BTreeMap::new();
    tags.insert("tempo".to_string(), "128".to_string());
    tags.insert("key signature".to_string(), "F# minor".to_string());
    tags.insert("time signature".to_string(), "4/4".to_string());
    tags.insert("descriptors".to_string(), "Warm,Analog,Groove".to_string());

    let markers = vec![
        SliceMarker {
            index: 0,
            sample_offset: 0,
            end_sample_offset: None,
            confidence: 0.99,
            beat_position: 0.0,
            label: "down".to_string(),
            slice_kind: SliceKind::Downbeat,
        },
        SliceMarker {
            index: 1,
            sample_offset: 22_050,
            end_sample_offset: None,
            confidence: 0.82,
            beat_position: 1.0,
            label: "hit".to_string(),
            slice_kind: SliceKind::AppleTransient,
        },
    ];

    let caf = build_caf_fixture(
        44_100.0,
        2,
        16,
        176_400 * 4,
        &tags,
        Some("Synth;Warm Pad"),
        Some(&markers),
    );
    let caf_res = parse_audio_clip_metadata(&caf);
    assert!(caf_res.is_ok());
    if let Ok(meta) = caf_res {
        assert_eq!(meta.container, AudioContainerKind::Caf);
        assert_eq!(meta.tempo_bpm, Some(128.0));
        assert_eq!(meta.category, AppleLoopCategory::Synth);
        assert_eq!(meta.slices.len(), 2);
        if let Some(k) = &meta.key_signature {
            assert_eq!(k.root, PitchClass::FSharp);
            assert_eq!(k.mode, MusicalScaleMode::Minor);
        }
    }

    let mut basc = Vec::new();
    basc.extend_from_slice(&1u32.to_be_bytes());
    basc.extend_from_slice(&8u32.to_be_bytes());
    basc.extend_from_slice(&4u16.to_be_bytes());
    basc.extend_from_slice(&4u16.to_be_bytes());
    basc.extend_from_slice(&0u16.to_be_bytes());
    basc.extend_from_slice(&1u16.to_be_bytes());
    basc.extend_from_slice(&64u16.to_be_bytes());

    let aiff = build_aiff_fixture(
        48_000.0,
        2,
        24,
        192_000,
        &BTreeMap::new(),
        Some(&basc),
        Some("Bass"),
        None,
        Some(&markers),
    );
    let aiff_res = parse_audio_clip_metadata(&aiff);
    assert!(aiff_res.is_ok());
    if let Ok(meta) = aiff_res {
        assert_eq!(meta.container, AudioContainerKind::Aiff);
        assert_eq!(meta.stream.sample_rate, 48_000);
        assert_eq!(meta.beat_count, Some(8.0));
        assert_eq!(meta.category, AppleLoopCategory::Bass);
        if let Some(k) = &meta.key_signature {
            assert_eq!(k.root, PitchClass::E);
            assert_eq!(k.mode, MusicalScaleMode::Minor);
        }
    }
}

#[test]
fn test_rex2_roundtrip_and_auto_dispatch() {
    let fixture = sample_rex2_fixture();
    let bytes = encode_rex2_fixture(&fixture);
    let parsed = parse_audio_clip_metadata(&bytes);
    assert!(parsed.is_ok());
    if let Ok(meta) = parsed {
        assert_eq!(meta.container, AudioContainerKind::Rex2);
        assert_eq!(meta.tempo_bpm, Some(125.0));
        assert_eq!(meta.slices.len(), 4);
        assert_eq!(meta.slices[0].slice_kind, SliceKind::Downbeat);
        assert_eq!(meta.slices[3].slice_kind, SliceKind::Downbeat);
        assert_eq!(meta.category, AppleLoopCategory::Drums);
    }
}

#[test]
fn test_auto_tempo_match_and_transposition_plans() {
    let fixture = sample_rex2_fixture();
    let bytes = encode_rex2_fixture(&fixture);
    let parsed = match parse_audio_clip_metadata(&bytes) {
        Ok(m) => m,
        Err(_) => return,
    };
    let policy = TempoMatchPolicy::default_daw();
    let project = match ProjectContext::new(
        130.0,
        TimeSignature::four_four(),
        Some(KeySignature::new(
            PitchClass::F,
            MusicalScaleMode::Minor,
            1.0,
        )),
        48_000,
        4.2,
    ) {
        Ok(p) => p,
        Err(_) => return,
    };

    let plan_res = compute_drop_placement_plan(&parsed, &project, &policy);
    assert!(plan_res.is_ok());
    if let Ok(plan) = plan_res {
        assert!((plan.tempo_plan.stretch_factor - (125.0 / 130.0)).abs() < 1e-4);
        assert_eq!(plan.tempo_plan.algorithm, StretchAlgorithm::TransientSlice);
        assert!((plan.tempo_plan.grid_snap_delta_beats - (-0.2)).abs() < 1e-6);
        assert!(plan.pitch_plan.is_none());
        assert_eq!(plan.remapped_slices.len(), 4);
        assert!(audit_drop_plan_constraints(&plan, &policy).is_empty());
        assert!(plan.warnings.iter().any(|w| w.contains("重采样")));
    }

    let mut melodic = parsed.clone();
    melodic.category = AppleLoopCategory::Vocals;
    let vocal_plan = compute_drop_placement_plan(&melodic, &project, &policy);
    assert!(vocal_plan.is_ok());
    if let Ok(plan) = vocal_plan {
        assert_eq!(
            plan.tempo_plan.algorithm,
            StretchAlgorithm::FormantPreserving
        );
        if let Some(pp) = &plan.pitch_plan {
            assert_eq!(pp.semitone_shift, 3);
            assert!(pp.requires_formant_preserve);
            assert!((pp.cents_shift - 300.0).abs() < 1e-6);
        }
    }
}

#[test]
fn test_half_and_double_time_matching() {
    let fixture = sample_rex2_fixture();
    let bytes = encode_rex2_fixture(&fixture);
    let mut meta = match parse_audio_clip_metadata(&bytes) {
        Ok(m) => m,
        Err(_) => return,
    };
    meta.tempo_bpm = Some(70.0);
    let policy = TempoMatchPolicy::default_daw();
    let fast_project =
        match ProjectContext::new(140.0, TimeSignature::four_four(), None, 44_100, 0.0) {
            Ok(p) => p,
            Err(_) => return,
        };
    let fast_plan = compute_auto_tempo_match(&meta, &fast_project, &policy);
    assert!(fast_plan.is_ok());
    if let Ok(p) = fast_plan {
        assert!(p.double_time_applied);
        assert!((p.stretch_factor - 1.0).abs() < 1e-6);
    }

    meta.tempo_bpm = Some(160.0);
    let slow_project =
        match ProjectContext::new(80.0, TimeSignature::four_four(), None, 44_100, 0.0) {
            Ok(p) => p,
            Err(_) => return,
        };
    let slow_plan = compute_auto_tempo_match(&meta, &slow_project, &policy);
    assert!(slow_plan.is_ok());
    if let Ok(p) = slow_plan {
        assert!(p.half_time_applied);
        assert!((p.stretch_factor - 1.0).abs() < 1e-6);
    }
}

#[test]
fn test_batch_drop_plans_and_error_limits() {
    let fixture = sample_rex2_fixture();
    let bytes = encode_rex2_fixture(&fixture);
    let meta = match parse_audio_clip_metadata(&bytes) {
        Ok(m) => m,
        Err(_) => return,
    };
    let policy = TempoMatchPolicy {
        allow_half_double_time: false,
        min_stretch_ratio: 0.9,
        max_stretch_ratio: 1.1,
        snap_to_bar_grid: true,
        prefer_slice_mode_for_drums: true,
        pitch_preserve: true,
        max_semitone_shift: 2,
    };
    let strict_proj =
        match ProjectContext::new(160.0, TimeSignature::four_four(), None, 44_100, 0.0) {
            Ok(p) => p,
            Err(_) => return,
        };
    assert!(matches!(
        compute_auto_tempo_match(&meta, &strict_proj, &policy),
        Err(MetadataError::InvalidStretchRatio { .. })
    ));

    let ok_proj = match ProjectContext::new(125.0, TimeSignature::four_four(), None, 44_100, 0.0) {
        Ok(p) => p,
        Err(_) => return,
    };
    let batch = build_batch_drop_plans(&[&meta, &meta], &ok_proj, &policy);
    assert!(batch.is_ok());
    if let Ok(items) = batch {
        assert_eq!(items.len(), 2);
    }
}
