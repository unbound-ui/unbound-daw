use std::f64::consts::TAU;
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use crate::BLOCK_FRAMES;

use super::{
    BeatFxKind, BeatFxParams, BeatFxProcessor, BipolarColorFilter, CrossfaderAssign,
    CrossfaderCurve, DEFAULT_DJ_SAMPLE_RATE_HZ, DeckLoopRange, DeckPlaybackMode,
    DeckTransportParams, DjDeckConfig, DjStemRemixEngine, IsolatorEqParams, MAX_DJ_DSP_DECKS,
    StemGains, StereoAudioBufferView, ThreeBandIsolatorEq, VarispeedKeylockDeck,
    WhiteboxStemSplitter, WhiteboxStemSplitterConfig, evaluate_crossfader_gains,
};

fn build_sine_stereo(len: usize, freq_hz: f64, sr: f64, amp: f32) -> (Vec<f32>, Vec<f32>) {
    let mut l = Vec::with_capacity(len);
    let mut r = Vec::with_capacity(len);
    for i in 0..len {
        let s = (TAU * freq_hz * (i as f64) / sr).sin() as f32 * amp;
        l.push(s);
        r.push(s);
    }
    (l, r)
}

fn build_rich_dj_track(len: usize, sr: f64, base_hz: f64) -> (Vec<f32>, Vec<f32>) {
    let mut l = Vec::with_capacity(len);
    let mut r = Vec::with_capacity(len);
    for i in 0..len {
        let t = (i as f64) / sr;
        let bass = 0.35 * (TAU * 90.0 * t).sin();
        let vocal = 0.25 * (TAU * base_hz * t).sin();
        let synth = 0.20 * (TAU * (base_hz * 3.1) * t).sin();
        let impulse = if i % 6_000 < 6 { 0.4 } else { 0.0 };
        l.push((bass + vocal + synth + impulse) as f32);
        r.push((bass + vocal - synth + impulse) as f32);
    }
    (l, r)
}

fn rms_slice(samples: &[f64]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_sq: f64 = samples.iter().map(|v| v * v).sum();
    (sum_sq / (samples.len() as f64)).sqrt()
}

fn configure_full_4deck_engine(engine: &mut DjStemRemixEngine) {
    let modes = [
        DeckPlaybackMode::VinylVarispeed,
        DeckPlaybackMode::KeyLock,
        DeckPlaybackMode::VinylVarispeed,
        DeckPlaybackMode::KeyLock,
    ];
    let assigns = [
        CrossfaderAssign::SideA,
        CrossfaderAssign::SideB,
        CrossfaderAssign::Thru,
        CrossfaderAssign::SideB,
    ];
    let fx_kinds = [
        BeatFxKind::BeatEcho,
        BeatFxKind::SyncFlanger,
        BeatFxKind::StutterGate,
        BeatFxKind::WashReverb,
    ];
    let ratios = [1.0, 1.08, 0.94, 1.15];

    for idx in 0..MAX_DJ_DSP_DECKS {
        let cfg = DjDeckConfig {
            transport: DeckTransportParams {
                playing: true,
                reverse: false,
                mode: modes[idx],
                tempo_ratio: ratios[idx],
                jog_nudge_delta: if idx == 0 { 0.01 } else { 0.0 },
                vinyl_brake_enabled: true,
                vinyl_brake_tau_ms: 120.0,
                slip_mode: idx == 2,
                base_bpm: 128.0,
                phase_error_beats: 0.01 * (idx as f32),
                loop_range: DeckLoopRange {
                    start_sample: 0.0,
                    end_sample: 32_768.0,
                    active: true,
                },
            },
            stem_gains: StemGains {
                drums: 1.0,
                bass: 0.9,
                vocals: 0.85,
                other: 0.8,
                drums_kill: false,
                bass_kill: false,
                vocals_kill: false,
                other_kill: false,
            },
            stem_bass_crossover_hz: 180.0,
            isolator_eq: IsolatorEqParams {
                low_gain: 1.0,
                mid_gain: 0.95,
                high_gain: 1.05,
                low_kill: false,
                mid_kill: false,
                high_kill: false,
            },
            color_filter_position: if idx == 1 { -0.25 } else { 0.0 },
            color_filter_resonance: 0.3,
            beat_fx: BeatFxParams {
                kind: fx_kinds[idx],
                wet_mix: 0.35,
                beat_division: 0.5,
                feedback: 0.4,
                bpm: 128.0,
            },
            trim_gain: 0.9,
            channel_fader: 0.85,
            crossfader_assign: assigns[idx],
            pfl_cue_enabled: idx == 0 || idx == 1,
        };
        engine.set_deck_config(idx, cfg);
    }
    engine.set_crossfader(0.5, CrossfaderCurve::ConstantPower);
    engine.set_cue_master_mix(0.35);
    engine.set_master_beat_fx(BeatFxParams {
        kind: BeatFxKind::BeatEcho,
        wet_mix: 0.2,
        beat_division: 0.5,
        feedback: 0.35,
        bpm: 128.0,
    });
}

#[test]
fn rt_zero_alloc_4_decks_1000_blocks_under_assert_no_alloc() {
    let sr = DEFAULT_DJ_SAMPLE_RATE_HZ;
    let t0 = build_rich_dj_track(65_536, sr, 440.0);
    let t1 = build_rich_dj_track(65_536, sr, 554.37);
    let t2 = build_rich_dj_track(65_536, sr, 659.25);
    let t3 = build_rich_dj_track(65_536, sr, 880.0);
    let sources = [
        Some(StereoAudioBufferView::new(&t0.0, &t0.1)),
        Some(StereoAudioBufferView::new(&t1.0, &t1.1)),
        Some(StereoAudioBufferView::new(&t2.0, &t2.1)),
        Some(StereoAudioBufferView::new(&t3.0, &t3.1)),
    ];

    let mut engine = DjStemRemixEngine::new(sr);
    configure_full_4deck_engine(&mut engine);

    let mut master_l = [0.0_f32; BLOCK_FRAMES];
    let mut master_r = [0.0_f32; BLOCK_FRAMES];
    let mut cue_l = [0.0_f32; BLOCK_FRAMES];
    let mut cue_r = [0.0_f32; BLOCK_FRAMES];

    assert_no_alloc(|| {
        for block_idx in 0..1_000usize {
            let xfade = ((block_idx as f32) / 999.0).clamp(0.0, 1.0);
            engine.set_crossfader(xfade, CrossfaderCurve::ConstantPower);
            engine.process_block(
                &sources,
                &mut master_l,
                &mut master_r,
                &mut cue_l,
                &mut cue_r,
            );
        }
    });

    let tele = *engine.telemetry();
    assert!(tele.master_peak_l.is_finite() && tele.master_peak_l > 0.0);
    assert!(tele.cue_peak_l.is_finite() && tele.cue_peak_l > 0.0);
    assert_eq!(engine.sanitized_anomaly_count(), 0);
}

#[test]
fn rt_chunked_vs_offline_render_parity_le_1e6() {
    let sr = DEFAULT_DJ_SAMPLE_RATE_HZ;
    let total_frames = BLOCK_FRAMES * 32;
    let t0 = build_rich_dj_track(32_768, sr, 440.0);
    let t1 = build_rich_dj_track(32_768, sr, 523.25);
    let sources = [
        Some(StereoAudioBufferView::new(&t0.0, &t0.1)),
        Some(StereoAudioBufferView::new(&t1.0, &t1.1)),
        None,
        None,
    ];

    let mut rt_engine = DjStemRemixEngine::new(sr);
    let mut offline_engine = DjStemRemixEngine::new(sr);
    configure_full_4deck_engine(&mut rt_engine);
    configure_full_4deck_engine(&mut offline_engine);

    let offline = offline_engine.render_offline(&sources, total_frames);

    let mut rt_ml = vec![0.0_f32; total_frames];
    let mut rt_mr = vec![0.0_f32; total_frames];
    let mut rt_cl = vec![0.0_f32; total_frames];
    let mut rt_cr = vec![0.0_f32; total_frames];

    for offset in (0..total_frames).step_by(BLOCK_FRAMES) {
        let end = (offset + BLOCK_FRAMES).min(total_frames);
        rt_engine.process_block(
            &sources,
            &mut rt_ml[offset..end],
            &mut rt_mr[offset..end],
            &mut rt_cl[offset..end],
            &mut rt_cr[offset..end],
        );
    }

    let mut max_diff = 0.0_f32;
    for i in 0..total_frames {
        max_diff = max_diff
            .max((rt_ml[i] - offline.master_l[i]).abs())
            .max((rt_mr[i] - offline.master_r[i]).abs())
            .max((rt_cl[i] - offline.cue_l[i]).abs())
            .max((rt_cr[i] - offline.cue_r[i]).abs());
    }
    assert!(
        max_diff <= 1e-6,
        "RT vs offline max_abs_diff exceeded 1e-6: {max_diff}"
    );
}

#[test]
fn whitebox_stem_splitter_identity_reconstruction_le_1e5() {
    let sr = DEFAULT_DJ_SAMPLE_RATE_HZ;
    let total = 16_384;
    let (in_l, in_r) = build_rich_dj_track(total, sr, 600.0);

    let mut splitter = WhiteboxStemSplitter::new(WhiteboxStemSplitterConfig {
        sample_rate_hz: sr,
        bass_crossover_hz: 180.0,
        bass_center_focus: 0.75,
    });
    let latency = splitter.latency_samples();

    let mut max_err = 0.0_f64;
    for i in 0..total {
        let frame = splitter.process_sample(f64::from(in_l[i]), f64::from(in_r[i]));
        if i >= latency + 2_048 {
            let sum_l = frame.drums_l + frame.bass_l + frame.vocals_l + frame.other_l;
            let sum_r = frame.drums_r + frame.bass_r + frame.vocals_r + frame.other_r;
            let ref_l = f64::from(in_l[i - latency]);
            let ref_r = f64::from(in_r[i - latency]);
            max_err = max_err
                .max((sum_l - ref_l).abs())
                .max((sum_r - ref_r).abs());
        }
    }

    assert!(
        max_err <= 1e-5,
        "4-Stem identity reconstruction error exceeded 1e-5: {max_err}"
    );
}

#[test]
fn whitebox_stem_bass_isolation_and_drums_transient_selectivity() {
    let sr = DEFAULT_DJ_SAMPLE_RATE_HZ;
    let len = 12_288;

    let (low_l, low_r) = build_sine_stereo(len, 100.0, sr, 0.8);
    let mut bass_low_splitter = WhiteboxStemSplitter::new(WhiteboxStemSplitterConfig::default());
    let mut low_out = Vec::with_capacity(len);
    for i in 0..len {
        let f = bass_low_splitter.process_sample(f64::from(low_l[i]), f64::from(low_r[i]));
        low_out.push(f.bass_l);
    }
    let low_rms = rms_slice(&low_out[4_096..]);

    let (hi_l, hi_r) = build_sine_stereo(len, 2_000.0, sr, 0.8);
    let mut bass_hi_splitter = WhiteboxStemSplitter::new(WhiteboxStemSplitterConfig::default());
    let mut hi_out = Vec::with_capacity(len);
    for i in 0..len {
        let f = bass_hi_splitter.process_sample(f64::from(hi_l[i]), f64::from(hi_r[i]));
        hi_out.push(f.bass_l);
    }
    let hi_rms = rms_slice(&hi_out[4_096..]);
    let attenuation_db = 20.0 * (low_rms / hi_rms.max(1e-12)).log10();
    assert!(
        low_rms > 0.45,
        "100 Hz bass should be preserved, got rms={low_rms}"
    );
    assert!(
        attenuation_db >= 24.0,
        "2 kHz attenuation in Bass stem must be >= 24 dB, got {attenuation_db} dB"
    );

    let mut steady_splitter = WhiteboxStemSplitter::new(WhiteboxStemSplitterConfig::default());
    let (sine_l, sine_r) = build_sine_stereo(len, 1_500.0, sr, 0.8);
    let mut sine_drums_peak = 0.0_f64;
    for i in 0..len {
        let f = steady_splitter.process_sample(f64::from(sine_l[i]), f64::from(sine_r[i]));
        if i >= 6_144 {
            sine_drums_peak = sine_drums_peak.max(f.drums_l.abs());
        }
    }
    let sine_retention = sine_drums_peak / 0.8;

    let mut impulse_splitter = WhiteboxStemSplitter::new(WhiteboxStemSplitterConfig::default());
    let mut impulse_drums_peak = 0.0_f64;
    for i in 0..len {
        let x = if i == 6_144 { 0.8 } else { 0.0 };
        let f = impulse_splitter.process_sample(x, x);
        if i >= 6_144 {
            impulse_drums_peak = impulse_drums_peak.max(f.drums_l.abs());
        }
    }
    let impulse_retention = impulse_drums_peak / 0.8;

    assert!(
        impulse_retention > sine_retention * 3.0,
        "Drums stem should retain transient impulse ({impulse_retention}) far above steady sine ({sine_retention})"
    );
}

#[test]
fn three_band_isolator_full_kill_attenuation_ge_90db() {
    let sr = DEFAULT_DJ_SAMPLE_RATE_HZ;
    let len = 16_384;

    let cases = [
        (60.0, true, false, false),
        (1_000.0, false, true, false),
        (10_000.0, false, false, true),
    ];

    for (freq, kill_low, kill_mid, kill_high) in cases {
        let mut eq = ThreeBandIsolatorEq::new(sr);
        eq.snap_params(IsolatorEqParams {
            low_gain: 1.0,
            mid_gain: 1.0,
            high_gain: 1.0,
            low_kill: kill_low,
            mid_kill: kill_mid,
            high_kill: kill_high,
        });
        let (in_l, in_r) = build_sine_stereo(len, freq, sr, 0.8);
        let mut out = Vec::with_capacity(len);
        for i in 0..len {
            let (yl, _) = eq.process_sample(f64::from(in_l[i]), f64::from(in_r[i]));
            out.push(yl);
        }
        let in_rms = 0.8 / 2.0_f64.sqrt();
        let out_rms = rms_slice(&out[8_192..]);
        let att_db = 20.0 * (in_rms / out_rms.max(1e-15)).log10();
        assert!(
            att_db >= 90.0,
            "Full-Kill EQ at {freq} Hz expected >= 90 dB attenuation, got {att_db} dB"
        );
    }
}

#[test]
fn bipolar_color_filter_center_bypass_and_lpf_hpf() {
    let sr = DEFAULT_DJ_SAMPLE_RATE_HZ;
    let mut filter = BipolarColorFilter::new(sr);
    filter.snap_position(0.0);
    let (in_l, in_r) = build_sine_stereo(2_048, 1_000.0, sr, 0.7);
    let mut max_bypass_err = 0.0_f64;
    for i in 0..2_048 {
        let (yl, yr) = filter.process_sample(f64::from(in_l[i]), f64::from(in_r[i]));
        max_bypass_err = max_bypass_err
            .max((yl - f64::from(in_l[i])).abs())
            .max((yr - f64::from(in_r[i])).abs());
    }
    assert!(
        max_bypass_err <= 1e-12,
        "Center Color Filter must be zero-coloration bypass, err={max_bypass_err}"
    );

    filter.reset();
    filter.snap_position(-0.85);
    let (hi_l, hi_r) = build_sine_stereo(4_096, 8_000.0, sr, 0.8);
    let mut lp_out = Vec::with_capacity(4_096);
    for i in 0..4_096 {
        let (yl, _) = filter.process_sample(f64::from(hi_l[i]), f64::from(hi_r[i]));
        lp_out.push(yl);
    }
    assert!(rms_slice(&lp_out[2_048..]) < 0.02);

    filter.reset();
    filter.snap_position(0.85);
    let (lo_l, lo_r) = build_sine_stereo(4_096, 80.0, sr, 0.8);
    let mut hp_out = Vec::with_capacity(4_096);
    for i in 0..4_096 {
        let (yl, _) = filter.process_sample(f64::from(lo_l[i]), f64::from(lo_r[i]));
        hp_out.push(yl);
    }
    assert!(rms_slice(&hp_out[2_048..]) < 0.02);
}

#[test]
fn crossfader_four_curves_and_beat_fx_suite() {
    let (la, lb) = evaluate_crossfader_gains(0.25, CrossfaderCurve::Linear);
    assert!((la - 0.75).abs() < 1e-6 && (lb - 0.25).abs() < 1e-6);

    for step in 0..=10 {
        let x = (step as f32) / 10.0;
        let (ca, cb) = evaluate_crossfader_gains(x, CrossfaderCurve::ConstantPower);
        let power = ca * ca + cb * cb;
        assert!((power - 1.0).abs() < 1e-5);
    }

    let (fa, fb) = evaluate_crossfader_gains(0.5, CrossfaderCurve::FastCutScratch);
    assert!((fa - 1.0).abs() < 1e-6 && (fb - 1.0).abs() < 1e-6);
    let (fa_edge, fb_edge) = evaluate_crossfader_gains(0.025, CrossfaderCurve::FastCutScratch);
    assert!((fa_edge - 1.0).abs() < 1e-6 && (fb_edge - 0.5).abs() < 1e-6);

    let (da, db) = evaluate_crossfader_gains(0.5, CrossfaderCurve::CenterDip);
    let center_sum_db = 20.0 * (da + db).log10();
    assert!((center_sum_db - (-3.0103)).abs() < 0.05);

    let sr = DEFAULT_DJ_SAMPLE_RATE_HZ;
    let kinds = [
        BeatFxKind::Bypass,
        BeatFxKind::BeatEcho,
        BeatFxKind::BeatRoll,
        BeatFxKind::StutterGate,
        BeatFxKind::SyncFlanger,
        BeatFxKind::WashReverb,
    ];
    for kind in kinds {
        let mut fx = BeatFxProcessor::new(sr);
        fx.set_params(BeatFxParams {
            kind,
            wet_mix: 0.75,
            beat_division: 0.25,
            feedback: 0.5,
            bpm: 128.0,
        });
        let mut peak = 0.0_f64;
        for i in 0..8_192 {
            let x = if i < 2_048 {
                (TAU * 440.0 * (i as f64) / sr).sin() * 0.5
            } else {
                0.0
            };
            let (yl, yr) = fx.process_sample(x, x);
            assert!(yl.is_finite() && yr.is_finite());
            peak = peak.max(yl.abs()).max(yr.abs());
        }
        assert!(peak > 0.01);
    }
}

#[test]
fn nan_inf_denormal_immunity_and_self_healing() {
    let sr = DEFAULT_DJ_SAMPLE_RATE_HZ;
    let mut left = vec![0.25_f32; 4_096];
    let mut right = vec![0.25_f32; 4_096];
    left[64] = f32::NAN;
    right[65] = f32::INFINITY;
    left[66] = f32::NEG_INFINITY;
    right[67] = f32::MIN_POSITIVE * 0.1;

    let sources = [
        Some(StereoAudioBufferView::new(&left, &right)),
        None,
        None,
        None,
    ];

    let mut engine = DjStemRemixEngine::new(sr);
    let mut cfg = DjDeckConfig::default();
    cfg.transport.playing = true;
    cfg.transport.vinyl_brake_enabled = false;
    cfg.crossfader_assign = CrossfaderAssign::SideA;
    cfg.pfl_cue_enabled = true;
    engine.set_deck_config(0, cfg);
    engine.set_crossfader(f32::NAN, CrossfaderCurve::ConstantPower);

    let mut ml = [0.0_f32; BLOCK_FRAMES];
    let mut mr = [0.0_f32; BLOCK_FRAMES];
    let mut cl = [0.0_f32; BLOCK_FRAMES];
    let mut cr = [0.0_f32; BLOCK_FRAMES];

    for _ in 0..24 {
        engine.process_block(&sources, &mut ml, &mut mr, &mut cl, &mut cr);
        for i in 0..BLOCK_FRAMES {
            assert!(ml[i].is_finite() && !ml[i].is_subnormal());
            assert!(mr[i].is_finite() && !mr[i].is_subnormal());
            assert!(cl[i].is_finite() && !cl[i].is_subnormal());
            assert!(cr[i].is_finite() && !cr[i].is_subnormal());
        }
    }
    assert!(engine.sanitized_anomaly_count() >= 3);
}

#[test]
fn varispeed_vinyl_reverse_brake_slip_and_keylock() {
    let sr = DEFAULT_DJ_SAMPLE_RATE_HZ;
    let (l, r) = build_sine_stereo(16_384, 440.0, sr, 0.5);
    let view = StereoAudioBufferView::new(&l, &r);
    let mut deck = VarispeedKeylockDeck::new(sr);
    let mut anomalies = 0_u64;

    deck.set_params(DeckTransportParams {
        playing: true,
        reverse: false,
        mode: DeckPlaybackMode::VinylVarispeed,
        tempo_ratio: 1.0,
        vinyl_brake_enabled: false,
        slip_mode: true,
        loop_range: DeckLoopRange {
            start_sample: 100.0,
            end_sample: 500.0,
            active: true,
        },
        ..DeckTransportParams::default()
    });
    deck.seek(100.0);
    for _ in 0..1_000 {
        let _ = deck.process_sample(Some(view), &mut anomalies);
    }
    assert!(deck.playhead_sample() >= 100.0 && deck.playhead_sample() < 500.0);
    assert!(deck.slip_sample() > 900.0);

    let mut keylock_params = *deck.params();
    keylock_params.slip_mode = false;
    keylock_params.loop_range.active = false;
    keylock_params.mode = DeckPlaybackMode::KeyLock;
    keylock_params.tempo_ratio = 1.25;
    deck.set_params(keylock_params);
    let mut kl_peak = 0.0_f64;
    for _ in 0..2_048 {
        let (yl, yr) = deck.process_sample(Some(view), &mut anomalies);
        assert!(yl.is_finite() && yr.is_finite());
        kl_peak = kl_peak.max(yl.abs()).max(yr.abs());
    }
    assert!(kl_peak > 0.1);
    assert_eq!(anomalies, 0);
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/dj_stem_remix_dsp");
    let entries = fs::read_dir(&dir);
    assert!(entries.is_ok(), "failed to read dj_stem_remix_dsp dir");

    let global_forbidden = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("*", "/"),
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
    ];
    let prod_forbidden = [
        concat!("un", "wrap("),
        concat!("ex", "pect("),
        concat!("pan", "ic!("),
        concat!("to", "do!("),
        concat!("unimp", "lemented!("),
    ];

    let mut scanned_files = 0usize;
    if let Ok(read_dir) = entries {
        for entry in read_dir.flatten() {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("rs") {
                continue;
            }
            scanned_files += 1;
            let file_name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or_default();
            let content = fs::read_to_string(&path).unwrap_or_default();
            for token in global_forbidden {
                assert!(
                    !content.contains(token),
                    "forbidden token '{token}' found in {file_name}"
                );
            }
            if file_name != "tests.rs" {
                for token in prod_forbidden {
                    assert!(
                        !content.contains(token),
                        "forbidden production token '{token}' found in {file_name}"
                    );
                }
            }
        }
    }
    assert_eq!(
        scanned_files, 6,
        "expected 6 .rs files in dj_stem_remix_dsp"
    );
}
