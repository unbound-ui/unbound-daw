use std::collections::BTreeSet;
use std::f64::consts::TAU;
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use crate::BLOCK_FRAMES;
use crate::film_cue_audio_dsp::{
    ClickKind, CueAudioConfig, FilmCueAudioEngine, FilmCueAudioError, LTC_BITS_PER_FRAME,
    LTC_SYNC_WORD, LtcDecodedFrame, LtcFrameBits, LtcFrameRate, LtcStreamDecoder, LtcTimecode,
    MAX_SCHEDULED_CLICKS, MAX_SCHEDULED_STREAMERS, MAX_SCHEDULED_TWO_POPS, MetronomeGridConfig,
    SignalRouting, encode_ltc_frame_bi_phase,
};

#[test]
fn ltc_120_frame_roundtrip_zero_ber_across_all_frame_rates() {
    let sample_rate = 48_000.0;
    let total_frames = 120_u64;

    for rate in LtcFrameRate::ALL {
        let start_frame = if rate.is_drop_frame() { 1_750 } else { 100 };
        let cfg = CueAudioConfig {
            sample_rate_hz: sample_rate,
            ltc_frame_rate: rate,
            ltc_enabled: true,
            ltc_start_frame: start_frame,
            ltc_gain: 0.6,
            ltc_routing: SignalRouting::LeftOnly,
            cue_routing: SignalRouting::RightOnly,
            ..CueAudioConfig::default()
        };
        let mut engine = FilmCueAudioEngine::new(cfg).ok().unwrap();
        let total_samples = ((total_frames as f64) * sample_rate / rate.fps_f64()).ceil() as usize;
        let rendered = engine.render_offline(0, total_samples).ok().unwrap();

        let mut decoder = LtcStreamDecoder::new(sample_rate, rate).ok().unwrap();
        let mut decoded = Vec::new();
        for &s in &rendered.left {
            if let Some(frame) = decoder.push_sample(s) {
                decoded.push(frame);
            }
        }
        if let Some(frame) = decoder.flush() {
            decoded.push(frame);
        }

        assert_eq!(
            decoded.len(),
            total_frames as usize,
            "expected {total_frames} decoded frames for {rate:?}, got {}",
            decoded.len()
        );

        let mut total_bit_errors = 0_u32;
        for (idx, frame) in decoded.iter().enumerate() {
            assert_eq!(frame.bits.sync_word(), LTC_SYNC_WORD);
            assert!(frame.bits.has_valid_sync_word());
            let expected_tc = rate.timecode_from_frame_index(start_frame + idx as u64);
            let expected_bits = LtcFrameBits::encode_timecode(expected_tc, rate, [0; 8])
                .ok()
                .unwrap();
            total_bit_errors += frame.bits.hamming_distance(expected_bits);
            assert_eq!(frame.timecode, expected_tc);
        }

        assert_eq!(
            total_bit_errors, 0,
            "expected 0% BER for {rate:?} across {total_frames} frames"
        );
        assert_eq!(decoder.decoded_frame_count(), total_frames);
    }
}

#[test]
fn ltc_single_frame_bi_phase_encode_decode_and_drop_frame_rules() {
    let tc_before = LtcFrameRate::Fps29_97Drop.timecode_from_frame_index(1_799);
    let tc_after = LtcFrameRate::Fps29_97Drop.timecode_from_frame_index(1_800);
    assert_eq!(
        (
            tc_before.hours,
            tc_before.minutes,
            tc_before.seconds,
            tc_before.frames
        ),
        (0, 0, 59, 29)
    );
    assert_eq!(
        (
            tc_after.hours,
            tc_after.minutes,
            tc_after.seconds,
            tc_after.frames
        ),
        (0, 1, 0, 2)
    );

    let tc_ten_min = LtcFrameRate::Fps29_97Drop.timecode_from_frame_index(17_982);
    assert_eq!(
        (
            tc_ten_min.hours,
            tc_ten_min.minutes,
            tc_ten_min.seconds,
            tc_ten_min.frames
        ),
        (0, 10, 0, 0)
    );

    let invalid_df = LtcTimecode {
        hours: 0,
        minutes: 1,
        seconds: 0,
        frames: 0,
        drop_frame: true,
        color_frame: false,
    };
    assert!(
        LtcFrameRate::Fps29_97Drop
            .frame_index_from_timecode(invalid_df)
            .is_err()
    );

    let user_bits = [1, 2, 3, 4, 5, 6, 7, 8];
    let tc = LtcTimecode {
        hours: 12,
        minutes: 34,
        seconds: 56,
        frames: 18,
        drop_frame: false,
        color_frame: true,
    };
    for rate in LtcFrameRate::ALL {
        let bits = LtcFrameBits::encode_timecode(tc, rate, user_bits)
            .ok()
            .unwrap();
        assert_eq!(bits.ones_count() % 2, 0);
        assert!(bits.has_valid_sync_word());
        assert_eq!(bits.decode_user_bits(), user_bits);
        let decoded_tc = bits.decode_timecode();
        assert_eq!(decoded_tc.hours, 12);
        assert_eq!(decoded_tc.minutes, 34);
        assert_eq!(decoded_tc.seconds, 56);
        assert_eq!(decoded_tc.frames, 18);
        assert!(decoded_tc.color_frame);

        let frame_samples = (48_000.0 / rate.fps_f64()).round() as usize;
        let mut wave = vec![0.0_f32; frame_samples];
        encode_ltc_frame_bi_phase(bits, 0.5, &mut wave);
        let mut decoder = LtcStreamDecoder::new(48_000.0, rate).ok().unwrap();
        let mut got = None;
        for &s in &wave {
            if let Some(f) = decoder.push_sample(s) {
                got = Some(f);
            }
        }
        if got.is_none() {
            got = decoder.flush();
        }
        let decoded = got.unwrap();
        assert_eq!(decoded.bits, bits);
        assert_eq!(decoded.bits.hamming_distance(bits), 0);
        assert_eq!(LTC_BITS_PER_FRAME, 80);
    }
}

#[test]
fn two_pop_50ms_duration_hann_envelope_and_1khz_tone() {
    let sr = 48_000.0;
    let trigger = 1_000_u64;
    let cfg = CueAudioConfig {
        sample_rate_hz: sr,
        ltc_enabled: false,
        cue_routing: SignalRouting::Both,
        two_pop_duration_ms: 50.0,
        two_pop_freq_hz: 1_000.0,
        two_pop_gain: 0.5,
        ..CueAudioConfig::default()
    };
    let mut engine = FilmCueAudioEngine::new(cfg).ok().unwrap();
    engine.schedule_two_pop(trigger).ok().unwrap();
    let out = engine.render_offline(0, 5_000).ok().unwrap();

    for &s in &out.left[..trigger as usize] {
        assert_eq!(s, 0.0);
    }
    let end = (trigger + 2_400) as usize;
    for &s in &out.left[end..] {
        assert_eq!(s, 0.0);
    }

    let pop_slice = &out.left[trigger as usize..end];
    assert_eq!(pop_slice.len(), 2_400);
    assert!(pop_slice[0].abs() < 1e-6);
    assert!(pop_slice[2_399].abs() < 1e-3);

    let peak = pop_slice.iter().fold(0.0_f32, |acc, &x| acc.max(x.abs()));
    assert!((peak - 0.5).abs() < 0.02);

    let mut cos_sum = 0.0_f64;
    let mut sin_sum = 0.0_f64;
    for (i, &s) in pop_slice.iter().enumerate() {
        let phase = TAU * 1_000.0 * (i as f64) / sr;
        cos_sum += f64::from(s) * phase.cos();
        sin_sum += f64::from(s) * phase.sin();
    }
    let mag_1khz = (cos_sum * cos_sum + sin_sum * sin_sum).sqrt();
    assert!(mag_1khz > 250.0);
}

#[test]
fn streamer_and_sample_accurate_click_and_count_in_onset() {
    let sr = 48_000.0;
    let click_sample = 2_401_u64;
    let hit_sample = 48_000_u64;
    let cfg = CueAudioConfig {
        sample_rate_hz: sr,
        ltc_enabled: false,
        cue_routing: SignalRouting::RightOnly,
        streamer_duration_ms: 500.0,
        click_gain: 0.4,
        ..CueAudioConfig::default()
    };
    let mut engine = FilmCueAudioEngine::new(cfg).ok().unwrap();
    engine
        .schedule_click(click_sample, ClickKind::Downbeat)
        .ok()
        .unwrap();
    engine.schedule_streamer(hit_sample).ok().unwrap();

    let out = engine.render_offline(0, 50_000).ok().unwrap();
    assert_eq!(out.right[(click_sample - 1) as usize], 0.0);
    assert!((out.right[click_sample as usize] - 0.4).abs() < 1e-5);

    let streamer_start = (hit_sample - 24_000) as usize;
    assert_eq!(out.right[streamer_start - 1], 0.0);
    let streamer_peak = out.right[streamer_start..hit_sample as usize]
        .iter()
        .fold(0.0_f32, |acc, &x| acc.max(x.abs()));
    assert!(streamer_peak > 0.2);
    assert_eq!(out.right[hit_sample as usize], 0.0);

    let grid_cfg = CueAudioConfig {
        sample_rate_hz: sr,
        ltc_enabled: false,
        cue_routing: SignalRouting::Both,
        click_gain: 0.5,
        metronome: MetronomeGridConfig {
            enabled: true,
            bpm: 120.0,
            beats_per_bar: 4,
            subdivisions_per_beat: 1,
            count_in_bars: 1,
            origin_sample: 512,
        },
        ..CueAudioConfig::default()
    };
    let mut grid_engine = FilmCueAudioEngine::new(grid_cfg).ok().unwrap();
    let grid_out = grid_engine.render_offline(0, 48_512).ok().unwrap();
    for beat_idx in 0..2_u64 {
        let exact_onset = (512 + beat_idx * 24_000) as usize;
        assert_eq!(grid_out.left[exact_onset - 1], 0.0);
        assert!(grid_out.left[exact_onset].abs() > 0.35);
    }
}

#[test]
fn rt_hot_path_zero_alloc_512_blocks_of_128_frames() {
    let cfg = CueAudioConfig {
        sample_rate_hz: 48_000.0,
        ltc_frame_rate: LtcFrameRate::Fps29_97Drop,
        ltc_enabled: true,
        ltc_start_frame: 1_790,
        ltc_routing: SignalRouting::LeftOnly,
        cue_routing: SignalRouting::RightOnly,
        metronome: MetronomeGridConfig {
            enabled: true,
            bpm: 120.0,
            beats_per_bar: 4,
            subdivisions_per_beat: 2,
            count_in_bars: 1,
            origin_sample: 0,
        },
        ..CueAudioConfig::default()
    };
    let mut engine = FilmCueAudioEngine::new(cfg).ok().unwrap();
    engine.schedule_two_pop(4_096).ok().unwrap();
    engine.schedule_streamer(48_000).ok().unwrap();
    engine
        .schedule_click(12_000, ClickKind::CountInAccent)
        .ok()
        .unwrap();

    let mut decoder = LtcStreamDecoder::new(48_000.0, LtcFrameRate::Fps29_97Drop)
        .ok()
        .unwrap();
    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];
    let mut decoded_scratch = [LtcDecodedFrame {
        bits: LtcFrameBits::ZERO,
        timecode: LtcTimecode::ZERO_NDF,
        sample_position: 0,
    }; 4];

    let mut total_decoded = 0_usize;
    assert_no_alloc(|| {
        for block_idx in 0..512_u64 {
            let start = block_idx * (BLOCK_FRAMES as u64);
            let tel = engine.process_block(start, &mut out_l, &mut out_r);
            assert_eq!(tel.frames_processed, BLOCK_FRAMES);
            assert!(tel.peak_l.is_finite() && tel.peak_r.is_finite());
            assert!(tel.peak_l <= cfg.master_ceiling + 1e-6);
            assert!(tel.peak_r <= cfg.master_ceiling + 1e-6);
            for i in 0..BLOCK_FRAMES {
                let l = out_l[i];
                let r = out_r[i];
                assert!(l.is_finite() && !l.is_subnormal());
                assert!(r.is_finite() && !r.is_subnormal());
                assert!(l.abs() <= cfg.master_ceiling + 1e-6);
                assert!(r.abs() <= cfg.master_ceiling + 1e-6);
            }
            total_decoded += decoder.decode_slice_into(&out_l, &mut decoded_scratch);
        }
    });

    assert!(total_decoded >= 35);
}

#[test]
fn rt_chunked_matches_offline_within_1e6_for_all_block_sizes() {
    let cfg = CueAudioConfig {
        sample_rate_hz: 48_000.0,
        ltc_frame_rate: LtcFrameRate::Fps24,
        ltc_enabled: true,
        ltc_start_frame: 42,
        ltc_routing: SignalRouting::Both,
        cue_routing: SignalRouting::Both,
        metronome: MetronomeGridConfig {
            enabled: true,
            bpm: 112.5,
            beats_per_bar: 3,
            subdivisions_per_beat: 2,
            count_in_bars: 1,
            origin_sample: 100,
        },
        ..CueAudioConfig::default()
    };

    let total_frames = 8_192_usize;
    let mut offline_engine = FilmCueAudioEngine::new(cfg).ok().unwrap();
    offline_engine.schedule_two_pop(1_024).ok().unwrap();
    offline_engine.schedule_streamer(6_400).ok().unwrap();
    offline_engine
        .schedule_click(2_048, ClickKind::Downbeat)
        .ok()
        .unwrap();
    let offline = offline_engine.render_offline(0, total_frames).ok().unwrap();

    for block_size in [32_usize, 64, 128, 256, 512] {
        let mut rt_engine = FilmCueAudioEngine::new(cfg).ok().unwrap();
        rt_engine.schedule_two_pop(1_024).ok().unwrap();
        rt_engine.schedule_streamer(6_400).ok().unwrap();
        rt_engine
            .schedule_click(2_048, ClickKind::Downbeat)
            .ok()
            .unwrap();

        let mut rt_l = vec![0.0_f32; total_frames];
        let mut rt_r = vec![0.0_f32; total_frames];
        let mut offset = 0_usize;
        while offset < total_frames {
            let chunk = block_size.min(total_frames - offset);
            let _ = rt_engine.process_block(
                offset as u64,
                &mut rt_l[offset..offset + chunk],
                &mut rt_r[offset..offset + chunk],
            );
            offset += chunk;
        }

        let mut max_diff = 0.0_f32;
        for i in 0..total_frames {
            let dl = (rt_l[i] - offline.left[i]).abs();
            let dr = (rt_r[i] - offline.right[i]).abs();
            max_diff = max_diff.max(dl).max(dr);
        }
        assert!(
            max_diff <= 1e-6,
            "block_size={block_size} exceeded tolerance: max_diff={max_diff}"
        );
    }
}

#[test]
fn validation_and_capacity_guards_return_typed_errors() {
    let bad_sr = CueAudioConfig {
        sample_rate_hz: f64::NAN,
        ..CueAudioConfig::default()
    };
    assert_eq!(
        FilmCueAudioEngine::new(bad_sr).err(),
        Some(FilmCueAudioError::InvalidSampleRate)
    );

    let bad_bpm = CueAudioConfig {
        metronome: MetronomeGridConfig {
            bpm: 0.0,
            ..MetronomeGridConfig::default()
        },
        ..CueAudioConfig::default()
    };
    assert!(FilmCueAudioEngine::new(bad_bpm).is_err());

    let mut engine = FilmCueAudioEngine::new(CueAudioConfig::default())
        .ok()
        .unwrap();
    assert_eq!(
        engine.render_offline(0, 0).err(),
        Some(FilmCueAudioError::InvalidRenderLength { frames: 0 })
    );

    for i in 0..MAX_SCHEDULED_TWO_POPS {
        assert!(engine.schedule_two_pop(i as u64 * 100).is_ok());
    }
    assert_eq!(
        engine.schedule_two_pop(99_999),
        Err(FilmCueAudioError::EventCapacityExceeded {
            max_capacity: MAX_SCHEDULED_TWO_POPS
        })
    );

    for i in 0..MAX_SCHEDULED_STREAMERS {
        assert!(engine.schedule_streamer(48_000 + i as u64 * 100).is_ok());
    }
    assert_eq!(
        engine.schedule_streamer(99_999),
        Err(FilmCueAudioError::EventCapacityExceeded {
            max_capacity: MAX_SCHEDULED_STREAMERS
        })
    );

    for i in 0..MAX_SCHEDULED_CLICKS {
        assert!(
            engine
                .schedule_click(i as u64 * 100, ClickKind::Beat)
                .is_ok()
        );
    }
    assert_eq!(
        engine.schedule_click(99_999, ClickKind::Beat),
        Err(FilmCueAudioError::EventCapacityExceeded {
            max_capacity: MAX_SCHEDULED_CLICKS
        })
    );

    engine.clear_events();
    assert!(engine.schedule_two_pop(0).is_ok());
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/film_cue_audio_dsp");
    let entries = fs::read_dir(&dir).ok().unwrap();
    let mut checked_files = BTreeSet::new();

    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let content = fs::read_to_string(&path).ok().unwrap();
        assert!(
            !content.contains(concat!("/", "/")),
            "line comment found in {name}"
        );
        assert!(
            !content.contains(concat!("/", "*")),
            "block comment found in {name}"
        );
        if name != "tests.rs" {
            for forbidden in [
                "unsafe",
                "extern ",
                "HashMap",
                "HashSet",
                ".unwrap(",
                ".expect(",
                "panic!(",
                "todo!(",
                "unimplemented!(",
            ] {
                assert!(
                    !content.contains(forbidden),
                    "forbidden token '{forbidden}' found in {name}"
                );
            }
        }
        checked_files.insert(name);
    }

    assert!(checked_files.len() >= 6);
    assert!(checked_files.contains("mod.rs"));
    assert!(checked_files.contains("ltc_codec.rs"));
    assert!(checked_files.contains("cue_synth.rs"));
    assert!(checked_files.contains("engine.rs"));
    assert!(checked_files.contains("error.rs"));
    assert!(checked_files.contains("tests.rs"));
}
