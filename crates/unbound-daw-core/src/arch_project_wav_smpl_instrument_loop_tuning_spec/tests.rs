use super::{
    InstChunk, LoopDirection, SampleLoop, SmplChunk, SmpteFormat, SmpteOffset,
    TuningSourcePriority, WavFmtSummary, WavLoopType, WavSamplerError, WavSamplerWarning,
    encode_inst_chunk, encode_smpl_chunk, encode_wav_sampler_container, parse_inst_chunk,
    parse_smpl_chunk, parse_wav_sampler_spec, resolve_sample_loop_cursor,
};

fn sample_fmt_44100_mono_16() -> WavFmtSummary {
    WavFmtSummary {
        audio_format: 1,
        channels: 1,
        sample_rate_hz: 44_100,
        byte_rate: 88_200,
        block_align: 2,
        bits_per_sample: 16,
    }
}

fn sample_smpl_all_loops() -> SmplChunk {
    SmplChunk {
        manufacturer: 0x0000_0043,
        product: 0x0000_0007,
        sample_period_ns: 22_675,
        midi_unity_note: 60,
        midi_pitch_fraction: 0x4000_0000,
        smpte_format: SmpteFormat::Fps30,
        smpte_offset: SmpteOffset {
            hours: 1,
            minutes: 2,
            seconds: 3,
            frames: 4,
        },
        loops: vec![
            SampleLoop {
                cue_point_id: 1,
                loop_type: WavLoopType::Forward,
                start_frame: 10,
                end_frame: 13,
                fraction: 0,
                play_count: 0,
            },
            SampleLoop {
                cue_point_id: 2,
                loop_type: WavLoopType::PingPong,
                start_frame: 20,
                end_frame: 23,
                fraction: 128,
                play_count: 4,
            },
            SampleLoop {
                cue_point_id: 3,
                loop_type: WavLoopType::Reverse,
                start_frame: 30,
                end_frame: 33,
                fraction: 0,
                play_count: 2,
            },
        ],
        sampler_data: vec![0xAA, 0xBB, 0xCC],
    }
}

fn sample_inst_c4_plus_25() -> InstChunk {
    InstChunk {
        unshifted_note: 60,
        fine_tune_cents: 25,
        gain_db: -3,
        low_note: 36,
        high_note: 84,
        low_velocity: 1,
        high_velocity: 127,
    }
}

#[test]
fn roundtrip_smpl_and_inst_container_succeeds() -> Result<(), WavSamplerError> {
    let fmt = sample_fmt_44100_mono_16();
    let data = vec![0u8; 200];
    let smpl = sample_smpl_all_loops();
    let inst = sample_inst_c4_plus_25();

    let wav = encode_wav_sampler_container(Some(&fmt), Some(&data), Some(&smpl), Some(&inst))?;
    let parsed = parse_wav_sampler_spec(&wav)?;

    assert_eq!(parsed.fmt, Some(fmt));
    assert_eq!(parsed.total_frames, Some(100));
    assert_eq!(parsed.smpl, Some(smpl));
    assert_eq!(parsed.inst, Some(inst));
    assert!(parsed.warnings.is_empty());
    assert!(parsed.chunk_index.contains_key("fmt "));
    assert!(parsed.chunk_index.contains_key("data"));
    assert!(parsed.chunk_index.contains_key("smpl"));
    assert!(parsed.chunk_index.contains_key("inst"));
    Ok(())
}

#[test]
fn parse_and_resolve_loop_modes() {
    let smpl = sample_smpl_all_loops();

    let fwd = &smpl.loops[0];
    let seq_fwd: Vec<(u32, LoopDirection, u64)> = (0..6)
        .map(|s| {
            let c = resolve_sample_loop_cursor(fwd, s);
            (c.frame, c.direction, c.iteration)
        })
        .collect();
    assert_eq!(
        seq_fwd,
        vec![
            (10, LoopDirection::Forward, 0),
            (11, LoopDirection::Forward, 0),
            (12, LoopDirection::Forward, 0),
            (13, LoopDirection::Forward, 0),
            (10, LoopDirection::Forward, 1),
            (11, LoopDirection::Forward, 1),
        ]
    );

    let pp = &smpl.loops[1];
    let seq_pp: Vec<(u32, LoopDirection, u64)> = (0..8)
        .map(|s| {
            let c = resolve_sample_loop_cursor(pp, s);
            (c.frame, c.direction, c.iteration)
        })
        .collect();
    assert_eq!(
        seq_pp,
        vec![
            (20, LoopDirection::Forward, 0),
            (21, LoopDirection::Forward, 0),
            (22, LoopDirection::Forward, 0),
            (23, LoopDirection::Reverse, 1),
            (22, LoopDirection::Reverse, 1),
            (21, LoopDirection::Reverse, 1),
            (20, LoopDirection::Forward, 2),
            (21, LoopDirection::Forward, 2),
        ]
    );

    let rev = &smpl.loops[2];
    let seq_rev: Vec<(u32, LoopDirection, u64)> = (0..6)
        .map(|s| {
            let c = resolve_sample_loop_cursor(rev, s);
            (c.frame, c.direction, c.iteration)
        })
        .collect();
    assert_eq!(
        seq_rev,
        vec![
            (33, LoopDirection::Reverse, 0),
            (32, LoopDirection::Reverse, 0),
            (31, LoopDirection::Reverse, 0),
            (30, LoopDirection::Reverse, 0),
            (33, LoopDirection::Reverse, 1),
            (32, LoopDirection::Reverse, 1),
        ]
    );
}

#[test]
fn single_frame_loop_stays_on_start_frame() {
    let single = SampleLoop {
        cue_point_id: 9,
        loop_type: WavLoopType::PingPong,
        start_frame: 42,
        end_frame: 42,
        fraction: 0,
        play_count: 0,
    };
    let cursor = resolve_sample_loop_cursor(&single, 7);
    assert_eq!(cursor.frame, 42);
    assert_eq!(cursor.direction, LoopDirection::Forward);
    assert_eq!(cursor.iteration, 7);
}

#[test]
fn tuning_resolution_a4_and_priority_policies() -> Result<(), WavSamplerError> {
    let smpl = SmplChunk {
        manufacturer: 0,
        product: 0,
        sample_period_ns: 22_675,
        midi_unity_note: 69,
        midi_pitch_fraction: 0,
        smpte_format: SmpteFormat::None,
        smpte_offset: SmpteOffset {
            hours: 0,
            minutes: 0,
            seconds: 0,
            frames: 0,
        },
        loops: Vec::new(),
        sampler_data: Vec::new(),
    };
    let inst_diff = InstChunk {
        unshifted_note: 69,
        fine_tune_cents: 12,
        gain_db: 0,
        low_note: 0,
        high_note: 127,
        low_velocity: 1,
        high_velocity: 127,
    };

    let wav = encode_wav_sampler_container(None, None, Some(&smpl), Some(&inst_diff))?;
    let spec = parse_wav_sampler_spec(&wav)?;
    assert!(
        spec.warnings
            .contains(&WavSamplerWarning::FineTuneMismatch {
                smpl_total_cents_rounded: 6900,
                inst_total_cents: 6912,
            })
    );

    let prefer_smpl = spec.resolve_tuning(TuningSourcePriority::PreferSmpl, 440.0)?;
    assert_eq!(prefer_smpl.source_label, "smpl");
    assert!((prefer_smpl.frequency_hz - 440.0).abs() < 1e-9);

    let prefer_inst = spec.resolve_tuning(TuningSourcePriority::PreferInst, 440.0)?;
    assert_eq!(prefer_inst.source_label, "inst");
    assert!(prefer_inst.frequency_hz > 443.0);

    let strict = spec.resolve_tuning(TuningSourcePriority::StrictMatch, 440.0);
    assert!(matches!(
        strict,
        Err(WavSamplerError::TuningMismatch {
            smpl_total_cents: 6900,
            inst_total_cents: 6912
        })
    ));
    Ok(())
}

#[test]
fn rejects_invalid_smpl_and_inst_fields() -> Result<(), WavSamplerError> {
    let mut bad_smpl = sample_smpl_all_loops();
    bad_smpl.loops[0].cue_point_id = 2;
    assert_eq!(
        encode_smpl_chunk(&bad_smpl),
        Err(WavSamplerError::DuplicateCuePointId { cue_point_id: 2 })
    );

    let mut raw_smpl = encode_smpl_chunk(&sample_smpl_all_loops())?;
    raw_smpl[36 + 4..36 + 8].copy_from_slice(&9u32.to_le_bytes());
    assert_eq!(
        parse_smpl_chunk(&raw_smpl),
        Err(WavSamplerError::InvalidLoopType { value: 9 })
    );

    let bad_inst_bytes = [60u8, 60u8, 0u8, 36u8, 84u8, 1u8, 127u8];
    assert_eq!(
        parse_inst_chunk(&bad_inst_bytes),
        Err(WavSamplerError::InvalidFineTune { value: 60 })
    );

    let bad_vel_bytes = [60u8, 0u8, 0u8, 36u8, 84u8, 80u8, 40u8];
    assert_eq!(
        parse_inst_chunk(&bad_vel_bytes),
        Err(WavSamplerError::InvalidVelocityRange { low: 80, high: 40 })
    );

    let bad_inst_struct = InstChunk {
        unshifted_note: 60,
        fine_tune_cents: 0,
        gain_db: 70,
        low_note: 36,
        high_note: 84,
        low_velocity: 1,
        high_velocity: 127,
    };
    assert_eq!(
        encode_inst_chunk(&bad_inst_struct),
        Err(WavSamplerError::InvalidGainDb { value: 70 })
    );
    Ok(())
}

#[test]
fn rejects_loop_out_of_bounds_against_data_chunk() -> Result<(), WavSamplerError> {
    let fmt = sample_fmt_44100_mono_16();
    let short_data = vec![0u8; 40];
    let smpl = sample_smpl_all_loops();
    let wav = encode_wav_sampler_container(Some(&fmt), Some(&short_data), Some(&smpl), None)?;
    assert_eq!(
        parse_wav_sampler_spec(&wav),
        Err(WavSamplerError::LoopOutOfBounds {
            cue_point_id: 2,
            end_frame: 23,
            total_frames: 20,
        })
    );
    Ok(())
}

#[test]
fn resolve_loop_frame_and_error_display_are_chinese() -> Result<(), WavSamplerError> {
    let fmt = sample_fmt_44100_mono_16();
    let data = vec![0u8; 200];
    let smpl = sample_smpl_all_loops();
    let wav = encode_wav_sampler_container(Some(&fmt), Some(&data), Some(&smpl), None)?;
    let spec = parse_wav_sampler_spec(&wav)?;

    let cursor = spec.resolve_loop_frame(1, 3)?;
    assert_eq!(cursor.frame, 23);
    assert_eq!(cursor.direction, LoopDirection::Reverse);
    assert_eq!(
        spec.smpl.as_ref().map(|s| s.estimated_sample_rate_hz()),
        Some(Some(1_000_000_000.0 / 22_675.0))
    );

    let err = spec.resolve_loop_frame(9, 0);
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("循环索引"));
    }
    assert!(WavLoopType::PingPong.label_zh().contains("乒乓"));
    Ok(())
}
