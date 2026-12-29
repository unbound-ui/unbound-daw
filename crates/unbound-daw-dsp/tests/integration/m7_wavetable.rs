use std::collections::BTreeSet;
use std::f64::consts::TAU;

use assert_no_alloc::assert_no_alloc;
use unbound_daw_dsp::nodes::wavetable::params::{
    HASH_FILTER1_CUTOFF_HZ, HASH_FM_B_TO_A, HASH_MASTER_GAIN, HASH_MOD_AMOUNT, HASH_OSC_A_MORPH,
    HASH_OSC_A_WARP_AMOUNT, HASH_OSC_B_MORPH,
};
use unbound_daw_dsp::nodes::wavetable::{
    FilterRouting, LfoWaveform, ModSlot, ModSource, ModTarget, NODE_KIND_SYNTH_WAVETABLE,
    SynthWavetable, SynthWavetableParams, WarpMode, WavetableBankKind, WavetableFilterMode,
    build_synth_wavetable_descriptor,
};
use unbound_daw_dsp::{BLOCK_FRAMES, NoteSource, RenderSeed};

fn render_blocks(synth: &mut SynthWavetable, blocks: usize) -> (Vec<f64>, Vec<f64>) {
    let mut all_l = Vec::with_capacity(blocks * BLOCK_FRAMES);
    let mut all_r = Vec::with_capacity(blocks * BLOCK_FRAMES);
    let mut buf_l = [0.0_f64; BLOCK_FRAMES];
    let mut buf_r = [0.0_f64; BLOCK_FRAMES];
    for _ in 0..blocks {
        synth.render_range(&mut buf_l, &mut buf_r, 0, BLOCK_FRAMES);
        all_l.extend_from_slice(&buf_l);
        all_r.extend_from_slice(&buf_r);
    }
    (all_l, all_r)
}

fn assert_audio_health(left: &[f64], right: &[f64], min_rms: f64, max_dc: f64) {
    assert_eq!(left.len(), right.len());
    assert!(!left.is_empty());
    let mut sum_sq = 0.0;
    let mut sum_l = 0.0;
    let mut sum_r = 0.0;
    let mut peak = 0.0_f64;
    for (&l, &r) in left.iter().zip(right.iter()) {
        assert!(l.is_finite(), "left sample is not finite: {l}");
        assert!(r.is_finite(), "right sample is not finite: {r}");
        assert!(l.abs() <= 1.0, "left sample clipped: {l}");
        assert!(r.abs() <= 1.0, "right sample clipped: {r}");
        peak = peak.max(l.abs()).max(r.abs());
        sum_sq += 0.5 * (l * l + r * r);
        sum_l += l;
        sum_r += r;
    }
    let n = left.len() as f64;
    let rms = (sum_sq / n).sqrt();
    let dc_l = (sum_l / n).abs();
    let dc_r = (sum_r / n).abs();
    assert!(
        rms >= min_rms,
        "signal too quiet: rms={rms}, peak={peak}, expected >= {min_rms}"
    );
    assert!(
        dc_l <= max_dc && dc_r <= max_dc,
        "dc offset exceeded: dc_l={dc_l}, dc_r={dc_r}, max={max_dc}"
    );
}

fn dft_magnitudes(samples: &[f64]) -> Vec<f64> {
    let n = samples.len();
    let half = n / 2;
    let mut mags = Vec::with_capacity(half + 1);
    for k in 0..=half {
        let mut re = 0.0;
        let mut im = 0.0;
        let freq = TAU * (k as f64) / (n as f64);
        for (i, &x) in samples.iter().enumerate() {
            let win = 0.5 - 0.5 * (TAU * (i as f64) / (n as f64)).cos();
            let w = x * win;
            let angle = freq * (i as f64);
            re += w * angle.cos();
            im -= w * angle.sin();
        }
        mags.push((re * re + im * im).sqrt());
    }
    mags
}

fn spectral_centroid_hz(samples: &[f64], sample_rate_hz: f64) -> f64 {
    let mags = dft_magnitudes(samples);
    let n = samples.len() as f64;
    let mut num = 0.0;
    let mut den = 0.0;
    for (k, &m) in mags.iter().enumerate().skip(1) {
        let hz = (k as f64) * sample_rate_hz / n;
        num += hz * m;
        den += m;
    }
    if den > 1e-12 { num / den } else { 0.0 }
}

#[test]
fn m7_wavetable_descriptor_and_preview_contract() {
    let desc = build_synth_wavetable_descriptor().expect("wavetable descriptor");
    assert_eq!(desc.kind.as_str(), NODE_KIND_SYNTH_WAVETABLE);
    assert_eq!(desc.display_name, "双振荡器波表合成器");
    assert_eq!(desc.ports.len(), 2);

    let groups: BTreeSet<&str> = desc.params.iter().map(|p| p.group.as_str()).collect();
    for expected in [
        "振荡器 A",
        "振荡器 B",
        "畸变与合唱",
        "滤波器 1",
        "滤波器 2",
        "包络",
        "LFO",
        "调制矩阵",
        "输出",
    ] {
        assert!(groups.contains(expected), "missing param group: {expected}");
    }

    let synth = SynthWavetable::with_default_seed(SynthWavetableParams::default(), 48_000.0);
    for bank in WavetableBankKind::ALL {
        let wave_lo = synth.sample_bank_waveform(bank, 0.0, 256);
        let wave_hi = synth.sample_bank_waveform(bank, 1.0, 256);
        assert_eq!(wave_lo.len(), 256);
        assert_eq!(wave_hi.len(), 256);
        assert!(wave_lo.iter().all(|v| v.is_finite() && v.abs() <= 1.0));
        assert!(wave_hi.iter().all(|v| v.is_finite() && v.abs() <= 1.0));
        let diff: f64 = wave_lo
            .iter()
            .zip(wave_hi.iter())
            .map(|(a, b)| (a - b).abs())
            .sum();
        assert!(diff > 1.0, "bank {:?} morph endpoints must differ", bank);
    }
}

#[test]
fn m7_wavetable_realtime_hotpath_zero_alloc() {
    let mut params = SynthWavetableParams::default();
    params.osc_a.unison_voices = 8;
    params.osc_a.unison_detune_cents = 28.0;
    params.osc_a.unison_spread = 0.9;
    params.osc_a.warp_mode = WarpMode::BendPlus;
    params.osc_a.warp_amount = 0.4;
    params.osc_b.unison_voices = 8;
    params.osc_b.unison_detune_cents = 22.0;
    params.osc_b.unison_spread = 0.85;
    params.osc_b.warp_mode = WarpMode::Fold;
    params.osc_b.warp_amount = 0.3;
    params.fm_b_to_a = 0.35;
    params.filter1_mode = WavetableFilterMode::Lp24;
    params.filter2_mode = WavetableFilterMode::Hp12;
    params.filter_routing = FilterRouting::Parallel;

    let mut synth = SynthWavetable::new(params, 48_000.0, RenderSeed::new(42));
    let mut out_l = [0.0_f64; BLOCK_FRAMES];
    let mut out_r = [0.0_f64; BLOCK_FRAMES];

    assert_no_alloc(|| {
        for idx in 0..20_u8 {
            synth.note_on(48 + (idx % 24), 100, NoteSource::Sequence);
            assert!(synth.set_float_param_by_hash(HASH_OSC_A_MORPH, f64::from(idx) / 20.0,));
            assert!(synth.set_float_param_by_hash(HASH_OSC_B_MORPH, 1.0 - f64::from(idx) / 20.0,));
            assert!(synth.set_float_param_by_hash(
                HASH_OSC_A_WARP_AMOUNT,
                (f64::from(idx) * 0.05).clamp(0.0, 1.0),
            ));
            assert!(
                synth.set_float_param_by_hash(
                    HASH_FM_B_TO_A,
                    (f64::from(idx) * 0.04).clamp(0.0, 1.0),
                )
            );
            assert!(
                synth.set_float_param_by_hash(
                    HASH_FILTER1_CUTOFF_HZ,
                    800.0 + f64::from(idx) * 400.0,
                )
            );
            assert!(
                synth.set_float_param_by_hash(HASH_MOD_AMOUNT[0], -0.5 + f64::from(idx) * 0.05,)
            );
            assert!(synth.set_float_param_by_hash(HASH_MASTER_GAIN, 0.8));
            synth.render_range(&mut out_l, &mut out_r, 0, BLOCK_FRAMES);
        }
        synth.note_off(48, NoteSource::Sequence);
        synth.render_range(&mut out_l, &mut out_r, 0, 64);
        synth.render_range(&mut out_l, &mut out_r, 64, BLOCK_FRAMES);
        synth.release_sequence_notes();
        synth.render_range(&mut out_l, &mut out_r, 0, BLOCK_FRAMES);
        synth.hard_fade(64);
        synth.render_range(&mut out_l, &mut out_r, 0, BLOCK_FRAMES);
        synth.all_notes_off();
    });

    for (&l, &r) in out_l.iter().zip(out_r.iter()) {
        assert!(l.is_finite() && r.is_finite());
        assert!(l.abs() <= 1.0 && r.abs() <= 1.0);
    }
}

#[test]
fn m7_wavetable_dual_path_sample_exact_determinism() {
    let mut params = SynthWavetableParams::default();
    params.osc_a.unison_voices = 8;
    params.osc_a.unison_detune_cents = 24.0;
    params.osc_a.unison_spread = 0.85;
    params.osc_b.unison_voices = 4;
    params.fm_b_to_a = 0.25;
    params.lfo3.waveform = LfoWaveform::SampleHold;
    params.lfo3.rate_hz = 12.0;
    params.mod_matrix.slots[2] = ModSlot::new(ModSource::Lfo3, ModTarget::OscAMorph, 0.4);

    let seed = RenderSeed::new(0xDEAD_BEEF_CAFE_BABE);
    let mut offline = SynthWavetable::new(params, 48_000.0, seed);
    let mut realtime = SynthWavetable::new(params, 48_000.0, seed);
    let mut different_seed = SynthWavetable::new(params, 48_000.0, RenderSeed::new(0x1111_2222));

    let notes = [(60_u8, 110_u8), (64_u8, 96_u8), (67_u8, 104_u8)];
    for &(p, v) in &notes {
        offline.note_on(p, v, NoteSource::Sequence);
        realtime.note_on(p, v, NoteSource::Sequence);
        different_seed.note_on(p, v, NoteSource::Sequence);
    }

    let total_blocks = 32;
    let (off_l, off_r) = render_blocks(&mut offline, total_blocks);
    let (diff_l, _) = render_blocks(&mut different_seed, total_blocks);

    let mut rt_l = Vec::with_capacity(total_blocks * BLOCK_FRAMES);
    let mut rt_r = Vec::with_capacity(total_blocks * BLOCK_FRAMES);
    let chunks = [17_usize, 43, 68];
    let mut buf_l = [0.0_f64; BLOCK_FRAMES];
    let mut buf_r = [0.0_f64; BLOCK_FRAMES];
    for _ in 0..total_blocks {
        let mut cursor = 0;
        for &len in &chunks {
            let end = cursor + len;
            realtime.render_range(&mut buf_l, &mut buf_r, cursor, end);
            cursor = end;
        }
        assert_eq!(cursor, BLOCK_FRAMES);
        rt_l.extend_from_slice(&buf_l);
        rt_r.extend_from_slice(&buf_r);
    }

    let mut max_abs_diff = 0.0_f64;
    for i in 0..off_l.len() {
        max_abs_diff = max_abs_diff.max((off_l[i] - rt_l[i]).abs());
        max_abs_diff = max_abs_diff.max((off_r[i] - rt_r[i]).abs());
    }
    assert_eq!(
        max_abs_diff, 0.0,
        "offline and realtime sub-block rendering must be sample-exact"
    );

    let seed_diff: f64 = off_l
        .iter()
        .zip(diff_l.iter())
        .map(|(a, b)| (a - b).abs())
        .fold(0.0_f64, f64::max);
    assert!(
        seed_diff > 1e-3,
        "different RenderSeed must change unison phases"
    );
    assert_audio_health(&off_l, &off_r, 0.02, 0.015);
}

#[test]
fn m7_wavetable_high_register_antialiasing_gate() {
    let sr = 48_000.0;
    for pitch in [84_u8, 96_u8, 108_u8] {
        let mut params = SynthWavetableParams::default();
        params.osc_a.bank = WavetableBankKind::BasicAnalog;
        params.osc_a.morph = 0.43;
        params.osc_a.unison_voices = 1;
        params.osc_mix = 0.0;
        params.filter1_mode = WavetableFilterMode::Bypass;
        params.filter2_mode = WavetableFilterMode::Bypass;
        params.mod_matrix.slots = [ModSlot::empty(); 8];
        params.env1.attack_ms = 2.0;
        params.env1.sustain = 1.0;

        let mut synth = SynthWavetable::new(params, sr, RenderSeed::new(100 + u64::from(pitch)));
        synth.note_on(pitch, 127, NoteSource::Sequence);
        let (left, right) = render_blocks(&mut synth, 24);
        assert_audio_health(&left, &right, 0.02, 0.01);

        let window = &left[1024..2048];
        let mags = dft_magnitudes(window);
        let f0 = 440.0 * 2.0_f64.powf((f64::from(pitch) - 69.0) / 12.0);
        let bin_hz = sr / (window.len() as f64);

        let mut harmonic_energy = 0.0;
        let mut non_harmonic_energy = 0.0;
        for (k, &m) in mags.iter().enumerate().skip(1) {
            let hz = (k as f64) * bin_hz;
            let mut near_harmonic = false;
            let mut h = 1;
            while (h as f64) * f0 < sr * 0.49 {
                if (hz - (h as f64) * f0).abs() <= bin_hz * 2.5 {
                    near_harmonic = true;
                    break;
                }
                h += 1;
            }
            let e = m * m;
            if near_harmonic {
                harmonic_energy += e;
            } else {
                non_harmonic_energy += e;
            }
        }
        let ratio = harmonic_energy / (harmonic_energy + non_harmonic_energy + 1e-18);
        assert!(
            ratio > 0.96,
            "high register pitch {pitch} (f0={f0:.1} Hz) aliasing detected: harmonic_ratio={ratio:.4}"
        );
    }
}

#[test]
fn m7_wavetable_morph_scan_spectral_centroid_progression() {
    let sr = 48_000.0;
    let morph_points = [0.0_f64, 0.25, 0.5, 0.75, 1.0];
    let mut centroids = Vec::with_capacity(morph_points.len());

    for &morph in &morph_points {
        let mut params = SynthWavetableParams::default();
        params.osc_a.bank = WavetableBankKind::HarmonicSeries;
        params.osc_a.morph = morph;
        params.osc_mix = 0.0;
        params.filter1_mode = WavetableFilterMode::Bypass;
        params.filter2_mode = WavetableFilterMode::Bypass;
        params.mod_matrix.slots = [ModSlot::empty(); 8];
        params.env1.attack_ms = 2.0;
        params.env1.sustain = 1.0;

        let mut synth = SynthWavetable::new(params, sr, RenderSeed::new(777));
        synth.note_on(48, 120, NoteSource::Sequence);
        let (left, right) = render_blocks(&mut synth, 20);
        assert_audio_health(&left, &right, 0.02, 0.01);
        centroids.push(spectral_centroid_hz(&left[1024..2048], sr));
    }

    assert!(
        centroids[4] > centroids[0] * 1.4,
        "morph scan should increase brightness: {centroids:?}"
    );
    for pair in centroids.windows(2) {
        assert!(
            pair[1] >= pair[0] * 0.95,
            "morph centroid should progress smoothly without abrupt collapse: {centroids:?}"
        );
    }
}

#[test]
fn m7_wavetable_unison_stereo_width_and_warp_fm_modes() {
    let sr = 48_000.0;

    let mut mono_params = SynthWavetableParams::default();
    mono_params.osc_a.unison_voices = 1;
    mono_params.osc_a.unison_spread = 0.0;
    mono_params.osc_mix = 0.0;
    mono_params.filter1_mode = WavetableFilterMode::Bypass;
    mono_params.mod_matrix.slots = [ModSlot::empty(); 8];

    let mut mono_synth = SynthWavetable::new(mono_params, sr, RenderSeed::new(901));
    mono_synth.note_on(57, 115, NoteSource::Sequence);
    let (mono_l, mono_r) = render_blocks(&mut mono_synth, 24);
    assert_audio_health(&mono_l, &mono_r, 0.02, 0.01);

    let mut wide_params = mono_params;
    wide_params.osc_a.unison_voices = 8;
    wide_params.osc_a.unison_detune_cents = 26.0;
    wide_params.osc_a.unison_spread = 0.95;

    let mut wide_synth = SynthWavetable::new(wide_params, sr, RenderSeed::new(901));
    wide_synth.note_on(57, 115, NoteSource::Sequence);
    let (wide_l, wide_r) = render_blocks(&mut wide_synth, 24);
    assert_audio_health(&wide_l, &wide_r, 0.02, 0.015);

    let side_ratio = |l: &[f64], r: &[f64]| -> f64 {
        let side: f64 = l.iter().zip(r.iter()).map(|(a, b)| (a - b).powi(2)).sum();
        let mid: f64 = l.iter().zip(r.iter()).map(|(a, b)| (a + b).powi(2)).sum();
        (side / (mid + 1e-18)).sqrt()
    };

    let mono_side = side_ratio(&mono_l, &mono_r);
    let wide_side = side_ratio(&wide_l, &wide_r);
    assert!(
        mono_side < 1e-6,
        "mono unison should have zero stereo side: {mono_side}"
    );
    assert!(
        wide_side > 0.15,
        "8-voice unison spread should create wide stereo field: {wide_side}"
    );

    let base_centroid = spectral_centroid_hz(&mono_l[1024..2048], sr);
    for mode in [
        WarpMode::BendPlus,
        WarpMode::BendMinus,
        WarpMode::Asym,
        WarpMode::Fold,
        WarpMode::HardSync,
    ] {
        let mut warp_params = mono_params;
        warp_params.osc_a.warp_mode = mode;
        warp_params.osc_a.warp_amount = 0.65;
        let mut synth = SynthWavetable::new(warp_params, sr, RenderSeed::new(902));
        synth.note_on(57, 115, NoteSource::Sequence);
        let (wl, wr) = render_blocks(&mut synth, 24);
        assert_audio_health(&wl, &wr, 0.01, 0.02);
        let diff: f64 = wl
            .iter()
            .zip(mono_l.iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f64, f64::max);
        assert!(diff > 0.02, "warp mode {:?} must alter waveform", mode);
    }

    let mut fm_params = mono_params;
    fm_params.osc_b.bank = WavetableBankKind::BasicAnalog;
    fm_params.osc_b.morph = 0.0;
    fm_params.osc_b.semi = 12.0;
    fm_params.fm_b_to_a = 0.7;
    let mut fm_synth = SynthWavetable::new(fm_params, sr, RenderSeed::new(903));
    fm_synth.note_on(57, 115, NoteSource::Sequence);
    let (fl, fr) = render_blocks(&mut fm_synth, 24);
    assert_audio_health(&fl, &fr, 0.01, 0.02);
    let fm_centroid = spectral_centroid_hz(&fl[1024..2048], sr);
    assert!(
        (fm_centroid - base_centroid).abs() > 40.0,
        "FM B->A should shift spectrum: base={base_centroid:.1}, fm={fm_centroid:.1}"
    );
}

#[test]
fn m7_wavetable_dual_filters_and_mod_matrix() {
    let sr = 48_000.0;
    let mut base = SynthWavetableParams::default();
    base.osc_a.bank = WavetableBankKind::BasicAnalog;
    base.osc_a.morph = 0.43;
    base.osc_mix = 0.0;
    base.mod_matrix.slots = [ModSlot::empty(); 8];
    base.filter1_cutoff_hz = 600.0;
    base.filter1_resonance = 1.2;
    base.filter1_drive = 1.5;

    let mut lp12_params = base;
    lp12_params.filter1_mode = WavetableFilterMode::Lp12;
    let mut lp12 = SynthWavetable::new(lp12_params, sr, RenderSeed::new(501));
    lp12.note_on(48, 120, NoteSource::Sequence);
    let (lp12_l, lp12_r) = render_blocks(&mut lp12, 24);
    assert_audio_health(&lp12_l, &lp12_r, 0.015, 0.015);

    let mut lp24_params = base;
    lp24_params.filter1_mode = WavetableFilterMode::Lp24;
    let mut lp24 = SynthWavetable::new(lp24_params, sr, RenderSeed::new(501));
    lp24.note_on(48, 120, NoteSource::Sequence);
    let (lp24_l, lp24_r) = render_blocks(&mut lp24, 24);
    assert_audio_health(&lp24_l, &lp24_r, 0.01, 0.015);

    let c_lp12 = spectral_centroid_hz(&lp12_l[1024..2048], sr);
    let c_lp24 = spectral_centroid_hz(&lp24_l[1024..2048], sr);
    assert!(
        c_lp24 < c_lp12,
        "LP24 should attenuate high frequencies more steeply than LP12: lp24={c_lp24:.1}, lp12={c_lp12:.1}"
    );

    let mut hp_params = base;
    hp_params.filter1_mode = WavetableFilterMode::Hp12;
    hp_params.filter1_cutoff_hz = 1_500.0;
    let mut hp = SynthWavetable::new(hp_params, sr, RenderSeed::new(501));
    hp.note_on(48, 120, NoteSource::Sequence);
    let (hp_l, hp_r) = render_blocks(&mut hp, 24);
    assert_audio_health(&hp_l, &hp_r, 0.005, 0.015);
    assert!(spectral_centroid_hz(&hp_l[1024..2048], sr) > c_lp12 * 1.5);

    let mut parallel_params = base;
    parallel_params.filter_routing = FilterRouting::Parallel;
    parallel_params.filter1_mode = WavetableFilterMode::Lp12;
    parallel_params.filter2_mode = WavetableFilterMode::Bp12;
    parallel_params.filter2_cutoff_hz = 2_400.0;
    parallel_params.filter_mix = 0.5;
    let mut parallel = SynthWavetable::new(parallel_params, sr, RenderSeed::new(501));
    parallel.note_on(48, 120, NoteSource::Sequence);
    let (par_l, par_r) = render_blocks(&mut parallel, 24);
    assert_audio_health(&par_l, &par_r, 0.01, 0.015);

    let mut mod_params = lp24_params;
    mod_params.mod_matrix.slots[0] = ModSlot::new(ModSource::Env2, ModTarget::Filter1Cutoff, 0.8);
    mod_params.mod_matrix.slots[1] = ModSlot::new(ModSource::Lfo1, ModTarget::OscAMorph, 0.4);
    let mut modulated = SynthWavetable::new(mod_params, sr, RenderSeed::new(501));
    modulated.note_on(48, 120, NoteSource::Sequence);
    let (mod_l, mod_r) = render_blocks(&mut modulated, 24);
    assert_audio_health(&mod_l, &mod_r, 0.015, 0.015);
    let c_mod = spectral_centroid_hz(&mod_l[1024..2048], sr);
    assert!(
        c_mod > c_lp24 * 1.15,
        "Env2 -> Filter1Cutoff modulation should brighten output: mod={c_mod:.1}, lp24={c_lp24:.1}"
    );
}
