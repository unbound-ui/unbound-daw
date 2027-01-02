use core::f64::consts::TAU;
use core::fmt::Write;

use super::{
    CathodeBiasSagTracker, DcBlockerFilter, EqualLoudnessDryWetMixer, HalfbandOversampler2x,
    TriodeAsymmetricWaveshaper, TubeTriodeConfig, TubeTriodeError, TubeTriodeModel,
    TubeTriodeSaturatorMono, TubeTriodeSaturatorStereo, db_to_linear, exp_f64, flush_denormal_f64,
    linear_to_db, ln_f64, sin_cos_f64, sqrt_f64, tanh_f64,
};

struct FixedTextBuf<const N: usize> {
    bytes: [u8; N],
    len: usize,
}

impl<const N: usize> FixedTextBuf<N> {
    fn new() -> Self {
        Self {
            bytes: [0u8; N],
            len: 0,
        }
    }

    fn as_str(&self) -> &str {
        match core::str::from_utf8(&self.bytes[..self.len]) {
            Ok(s) => s,
            Err(_) => "",
        }
    }
}

impl<const N: usize> Write for FixedTextBuf<N> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let src = s.as_bytes();
        let copy_len = src.len().min(N.saturating_sub(self.len));
        let mut idx = 0usize;
        while idx < copy_len {
            self.bytes[self.len + idx] = src[idx];
            idx += 1;
        }
        self.len += copy_len;
        Ok(())
    }
}

fn fill_sine(buf: &mut [f32], freq_hz: f64, sample_rate_hz: f64, amp: f64) {
    let mut idx = 0usize;
    while idx < buf.len() {
        let (s, _) = sin_cos_f64(TAU * freq_hz * (idx as f64) / sample_rate_hz);
        buf[idx] = (amp * s) as f32;
        idx += 1;
    }
}

fn rms_slice(buf: &[f32]) -> f64 {
    if buf.is_empty() {
        return 0.0;
    }
    let mut acc = 0.0f64;
    let mut idx = 0usize;
    while idx < buf.len() {
        let v = f64::from(buf[idx]);
        acc += v * v;
        idx += 1;
    }
    sqrt_f64(acc / (buf.len() as f64))
}

fn mean_slice(buf: &[f32]) -> f64 {
    if buf.is_empty() {
        return 0.0;
    }
    let mut acc = 0.0f64;
    let mut idx = 0usize;
    while idx < buf.len() {
        acc += f64::from(buf[idx]);
        idx += 1;
    }
    acc / (buf.len() as f64)
}

fn dft_magnitude(buf: &[f32], target_hz: f64, sample_rate_hz: f64) -> f64 {
    if buf.is_empty() {
        return 0.0;
    }
    let n = buf.len();
    let mut re = 0.0f64;
    let mut im = 0.0f64;
    let mut idx = 0usize;
    while idx < n {
        let w = 0.5 * (1.0 - sin_cos_f64(TAU * (idx as f64) / (n as f64)).1);
        let sample = f64::from(buf[idx]) * w;
        let (s, c) = sin_cos_f64(TAU * target_hz * (idx as f64) / sample_rate_hz);
        re += sample * c;
        im -= sample * s;
        idx += 1;
    }
    sqrt_f64(re * re + im * im) / (n as f64)
}

fn make_mono(cfg: TubeTriodeConfig) -> TubeTriodeSaturatorMono {
    match TubeTriodeSaturatorMono::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            loop {}
        }
    }
}

fn make_stereo(cfg: TubeTriodeConfig, link: f64) -> TubeTriodeSaturatorStereo {
    match TubeTriodeSaturatorStereo::new(cfg, link) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            loop {}
        }
    }
}

#[test]
fn math_primitives_accuracy_and_bounds() {
    assert!((sqrt_f64(9.0) - 3.0).abs() < 1.0e-12);
    assert!((sqrt_f64(2.0) - 1.414_213_562_373_095_1).abs() < 1.0e-12);
    assert_eq!(sqrt_f64(-1.0), 0.0);

    assert!((exp_f64(0.0) - 1.0).abs() < 1.0e-12);
    assert!((exp_f64(1.0) - core::f64::consts::E).abs() < 1.0e-11);
    assert!((ln_f64(core::f64::consts::E) - 1.0).abs() < 1.0e-11);
    assert!((ln_f64(10.0) - 2.302_585_092_994_046).abs() < 1.0e-10);

    assert!((db_to_linear(0.0) - 1.0).abs() < 1.0e-12);
    assert!((db_to_linear(20.0) - 10.0).abs() < 1.0e-10);
    assert!((linear_to_db(10.0) - 20.0).abs() < 1.0e-9);
    assert!(linear_to_db(0.0) <= -119.9);

    assert!(tanh_f64(0.0).abs() < 1.0e-12);
    assert!((tanh_f64(25.0) - 1.0).abs() < 1.0e-12);
    assert!((tanh_f64(-25.0) + 1.0).abs() < 1.0e-12);

    let (s_zero, c_zero) = sin_cos_f64(0.0);
    assert!(s_zero.abs() < 1.0e-12);
    assert!((c_zero - 1.0).abs() < 1.0e-12);
    let (s_half, c_half) = sin_cos_f64(core::f64::consts::FRAC_PI_2);
    assert!((s_half - 1.0).abs() < 1.0e-11);
    assert!(c_half.abs() < 1.0e-11);
    let (s_pi, c_pi) = sin_cos_f64(core::f64::consts::PI);
    assert!(s_pi.abs() < 1.0e-11);
    assert!((c_pi + 1.0).abs() < 1.0e-11);

    assert_eq!(flush_denormal_f64(1.0e-35), 0.0);
    assert_eq!(flush_denormal_f64(f64::NAN), 0.0);
    assert_eq!(flush_denormal_f64(f64::INFINITY), 0.0);
}

#[test]
fn config_validation_and_chinese_error_messages() {
    let base = TubeTriodeConfig::default_for_sample_rate(48_000.0);
    assert!(base.validate().is_ok());

    let mut bad = base;
    bad.sample_rate_hz = 1_000.0;
    assert_eq!(bad.validate(), Err(TubeTriodeError::InvalidSampleRate));

    let mut bad = base;
    bad.drive_db = 40.0;
    assert_eq!(bad.validate(), Err(TubeTriodeError::InvalidDriveDb));

    let mut bad = base;
    bad.asymmetry = -1.5;
    assert_eq!(bad.validate(), Err(TubeTriodeError::InvalidAsymmetry));

    let mut bad = base;
    bad.even_harmonic_mix = 1.2;
    assert_eq!(bad.validate(), Err(TubeTriodeError::InvalidEvenHarmonicMix));

    let mut bad = base;
    bad.odd_harmonic_mix = -0.1;
    assert_eq!(bad.validate(), Err(TubeTriodeError::InvalidOddHarmonicMix));

    let mut bad = base;
    bad.bias_resting = 0.8;
    assert_eq!(bad.validate(), Err(TubeTriodeError::InvalidBiasResting));

    let mut bad = base;
    bad.sag_depth = 1.5;
    assert_eq!(bad.validate(), Err(TubeTriodeError::InvalidSagDepth));

    let mut bad = base;
    bad.sag_attack_ms = 0.1;
    assert_eq!(bad.validate(), Err(TubeTriodeError::InvalidSagTimeMs));

    let mut bad = base;
    bad.dc_blocker_hz = 150.0;
    assert_eq!(bad.validate(), Err(TubeTriodeError::InvalidDcBlockerHz));

    let mut bad = base;
    bad.wet_mix = -0.2;
    assert_eq!(bad.validate(), Err(TubeTriodeError::InvalidWetMix));

    let mut bad = base;
    bad.output_trim_db = 30.0;
    assert_eq!(bad.validate(), Err(TubeTriodeError::InvalidOutputTrimDb));

    let mut bad = base;
    bad.warmth_tilt = 2.0;
    assert_eq!(bad.validate(), Err(TubeTriodeError::InvalidWarmthTilt));

    assert!(TubeTriodeSaturatorStereo::new(base, 1.5).is_err());

    let all_errors = [
        TubeTriodeError::InvalidSampleRate,
        TubeTriodeError::InvalidDriveDb,
        TubeTriodeError::InvalidAsymmetry,
        TubeTriodeError::InvalidEvenHarmonicMix,
        TubeTriodeError::InvalidOddHarmonicMix,
        TubeTriodeError::InvalidBiasResting,
        TubeTriodeError::InvalidSagDepth,
        TubeTriodeError::InvalidSagTimeMs,
        TubeTriodeError::InvalidDcBlockerHz,
        TubeTriodeError::InvalidWetMix,
        TubeTriodeError::InvalidOutputTrimDb,
        TubeTriodeError::InvalidWarmthTilt,
        TubeTriodeError::InvalidStereoLink,
        TubeTriodeError::BufferLengthMismatch,
        TubeTriodeError::ChannelBufferLengthMismatch,
    ];
    let mut idx = 0usize;
    while idx < all_errors.len() {
        let mut buf = FixedTextBuf::<256>::new();
        assert!(write!(&mut buf, "{}", all_errors[idx]).is_ok());
        let text = buf.as_str();
        assert!(!text.is_empty());
        assert!(text.chars().all(|c| !c.is_ascii_alphabetic()));
        idx += 1;
    }
}

#[test]
fn triode_model_presets_produce_distinct_harmonic_profiles() {
    let models = [
        TubeTriodeModel::Triode12Ax7,
        TubeTriodeModel::Triode12Au7,
        TubeTriodeModel::Triode6Sn7,
        TubeTriodeModel::Triode300B,
        TubeTriodeModel::TriodeEf86TriodeMode,
    ];
    let mut input = [0.0f32; 2048];
    fill_sine(&mut input, 1_000.0, 48_000.0, 0.55);

    let mut h2_levels = [0.0f64; 5];
    let mut idx = 0usize;
    while idx < models.len() {
        let cfg = TubeTriodeConfig::preset_for_model(48_000.0, models[idx]);
        let mut dsp = make_mono(cfg);
        let mut out = [0.0f32; 2048];
        assert!(dsp.process_block(&input, &mut out).is_ok());
        h2_levels[idx] = dft_magnitude(&out[512..], 2_000.0, 48_000.0);
        assert!(h2_levels[idx] > 1.0e-5);
        idx += 1;
    }
    assert!(h2_levels[3] > h2_levels[1] * 2.0);
}

#[test]
fn asymmetric_waveshaper_generates_even_harmonics_vs_symmetric() {
    let mut input = [0.0f32; 2048];
    fill_sine(&mut input, 1_000.0, 48_000.0, 0.5);

    let mut sym_cfg = TubeTriodeConfig::default_for_sample_rate(48_000.0);
    sym_cfg.drive_db = 16.0;
    sym_cfg.asymmetry = 0.0;
    sym_cfg.even_harmonic_mix = 0.0;
    sym_cfg.odd_harmonic_mix = 0.8;
    sym_cfg.bias_resting = -0.08;
    sym_cfg.sag_depth = 0.0;

    let mut asym_cfg = sym_cfg;
    asym_cfg.asymmetry = 0.75;
    asym_cfg.even_harmonic_mix = 0.90;
    asym_cfg.bias_resting = 0.25;

    let mut sym_dsp = make_mono(sym_cfg);
    let mut asym_dsp = make_mono(asym_cfg);
    let mut sym_out = [0.0f32; 2048];
    let mut asym_out = [0.0f32; 2048];
    assert!(sym_dsp.process_block(&input, &mut sym_out).is_ok());
    assert!(asym_dsp.process_block(&input, &mut asym_out).is_ok());

    let sym_h2 = dft_magnitude(&sym_out[512..], 2_000.0, 48_000.0);
    let asym_h2 = dft_magnitude(&asym_out[512..], 2_000.0, 48_000.0);
    let sym_h3 = dft_magnitude(&sym_out[512..], 3_000.0, 48_000.0);

    assert!(asym_h2 > sym_h2 * 5.0);
    assert!(sym_h3 > 1.0e-3);
}

#[test]
fn halfband_oversampler_preserves_passband_and_reduces_aliasing() {
    let mut os = HalfbandOversampler2x::new();
    let mut low_in = [0.0f32; 1024];
    fill_sine(&mut low_in, 1_000.0, 48_000.0, 0.7);
    let mut low_out = [0.0f32; 1024];
    let mut idx = 0usize;
    while idx < low_in.len() {
        let pair = os.upsample_pair(f64::from(low_in[idx]));
        low_out[idx] = os.downsample_pair(pair) as f32;
        idx += 1;
    }
    assert!((rms_slice(&low_out[256..]) - rms_slice(&low_in[256..])).abs() < 0.03);

    let mut high_in = [0.0f32; 2048];
    fill_sine(&mut high_in, 11_000.0, 48_000.0, 0.8);

    let mut cfg_no_os = TubeTriodeConfig::default_for_sample_rate(48_000.0);
    cfg_no_os.drive_db = 22.0;
    cfg_no_os.asymmetry = 0.5;
    cfg_no_os.even_harmonic_mix = 0.7;
    cfg_no_os.odd_harmonic_mix = 0.8;
    cfg_no_os.sag_depth = 0.0;
    cfg_no_os.warmth_tilt = 0.0;
    cfg_no_os.oversampling_enabled = false;

    let mut cfg_os = cfg_no_os;
    cfg_os.oversampling_enabled = true;

    let mut dsp_no_os = make_mono(cfg_no_os);
    let mut dsp_os = make_mono(cfg_os);
    let mut out_no_os = [0.0f32; 2048];
    let mut out_os = [0.0f32; 2048];
    assert!(dsp_no_os.process_block(&high_in, &mut out_no_os).is_ok());
    assert!(dsp_os.process_block(&high_in, &mut out_os).is_ok());

    let alias_no_os = dft_magnitude(&out_no_os[512..], 15_000.0, 48_000.0);
    let alias_os = dft_magnitude(&out_os[512..], 15_000.0, 48_000.0);
    assert!(alias_os < alias_no_os * 0.6);
}

#[test]
fn dynamic_cathode_bias_sag_tracks_transient_and_recovers() {
    let profile = TubeTriodeModel::Triode300B.profile();
    let mut tracker = CathodeBiasSagTracker::new(48_000.0, 0.10, 0.85, 5.0, 60.0, profile);
    let resting_bias = tracker.current_bias();
    assert!(tracker.current_sag_amount().abs() < 1.0e-9);

    let mut idx = 0usize;
    while idx < 1_500 {
        let _ = tracker.update(2.5);
        idx += 1;
    }
    assert!(tracker.current_bias() < resting_bias - 0.10);
    assert!(tracker.current_sag_amount() > 0.10);
    assert!(tracker.plate_sag_gain() < 0.96);

    let mut rel = 0usize;
    while rel < 16_000 {
        let _ = tracker.update(0.0);
        rel += 1;
    }
    assert!((tracker.current_bias() - resting_bias).abs() < 0.02);
    assert!(tracker.current_sag_amount() < 0.02);
}

#[test]
fn dc_blocker_eliminates_steady_state_offset() {
    let mut blocker = DcBlockerFilter::new(48_000.0, 20.0);
    let mut idx = 0usize;
    let mut last_y = 0.0;
    while idx < 8_192 {
        last_y = blocker.process(0.45);
        idx += 1;
    }
    assert!(last_y.abs() < 1.0e-3);
    assert!((blocker.estimated_dc_offset() - 0.45).abs() < 0.02);

    let mut cfg = TubeTriodeConfig::default_for_sample_rate(48_000.0);
    cfg.drive_db = 24.0;
    cfg.asymmetry = 0.95;
    cfg.even_harmonic_mix = 1.0;
    cfg.bias_resting = 0.45;
    cfg.sag_depth = 0.80;
    cfg.dc_blocker_hz = 25.0;

    let mut dsp = make_mono(cfg);
    let mut input = [0.0f32; 4096];
    fill_sine(&mut input, 440.0, 48_000.0, 0.7);
    let mut out = [0.0f32; 4096];
    assert!(dsp.process_block(&input, &mut out).is_ok());
    assert!(mean_slice(&out[2048..]).abs() < 0.005);
}

#[test]
fn equal_loudness_dry_wet_mix_alignment_and_stability() {
    let mut cfg = TubeTriodeConfig::default_for_sample_rate(48_000.0);
    cfg.drive_db = 14.0;
    cfg.wet_mix = 0.0;
    cfg.oversampling_enabled = true;
    cfg.auto_gain_comp = true;

    let mut dsp = make_mono(cfg);
    let latency = dsp.latency_samples();
    assert_eq!(latency, 7);

    let mut input = [0.0f32; 512];
    fill_sine(&mut input, 800.0, 48_000.0, 0.5);
    let mut out_dry = [0.0f32; 512];
    assert!(dsp.process_block(&input, &mut out_dry).is_ok());
    let mut idx = latency;
    while idx < input.len() {
        assert!((out_dry[idx] - input[idx - latency]).abs() < 1.0e-5);
        idx += 1;
    }

    let mix_points = [0.0, 0.25, 0.5, 0.75, 1.0];
    let mut rms_values = [0.0f64; 5];
    let mut big_in = [0.0f32; 2048];
    fill_sine(&mut big_in, 600.0, 48_000.0, 0.45);
    let mut m_idx = 0usize;
    while m_idx < mix_points.len() {
        let mut mix_cfg = cfg;
        mix_cfg.wet_mix = mix_points[m_idx];
        let mut mix_dsp = make_mono(mix_cfg);
        let mut out = [0.0f32; 2048];
        assert!(mix_dsp.process_block(&big_in, &mut out).is_ok());
        rms_values[m_idx] = rms_slice(&out[512..]);
        m_idx += 1;
    }

    let mut min_rms = rms_values[0];
    let mut max_rms = rms_values[0];
    let mut k = 1usize;
    while k < rms_values.len() {
        min_rms = min_rms.min(rms_values[k]);
        max_rms = max_rms.max(rms_values[k]);
        k += 1;
    }
    assert!(linear_to_db(max_rms / min_rms.max(1.0e-9)) < 6.5);

    let mixer = EqualLoudnessDryWetMixer::new(0.5, 12.0, 0.0, true);
    let power_sum = mixer.dry_gain() * mixer.dry_gain() + mixer.wet_gain() * mixer.wet_gain();
    assert!((power_sum - 1.0).abs() < 1.0e-6);
    assert!(mixer.auto_comp_gain() < 0.85);
}

#[test]
fn warmth_tilt_shapes_high_frequency_energy() {
    let mut input = [0.0f32; 2048];
    fill_sine(&mut input, 9_500.0, 48_000.0, 0.35);

    let mut warm_cfg = TubeTriodeConfig::default_for_sample_rate(48_000.0);
    warm_cfg.drive_db = 4.0;
    warm_cfg.warmth_tilt = 0.85;
    let mut bright_cfg = warm_cfg;
    bright_cfg.warmth_tilt = -0.85;

    let mut warm_dsp = make_mono(warm_cfg);
    let mut bright_dsp = make_mono(bright_cfg);
    let mut warm_out = [0.0f32; 2048];
    let mut bright_out = [0.0f32; 2048];
    assert!(warm_dsp.process_block(&input, &mut warm_out).is_ok());
    assert!(bright_dsp.process_block(&input, &mut bright_out).is_ok());
    assert!(rms_slice(&bright_out[512..]) > rms_slice(&warm_out[512..]) * 1.15);
}

#[test]
fn stereo_sag_link_couples_or_isolates_channels() {
    let mut cfg = TubeTriodeConfig::default_for_sample_rate(48_000.0);
    cfg.drive_db = 16.0;
    cfg.sag_depth = 0.90;
    cfg.sag_attack_ms = 2.0;

    let mut linked = make_stereo(cfg, 1.0);
    let mut unlinked = make_stereo(cfg, 0.0);

    let mut idx = 0usize;
    while idx < 1_024 {
        let l = (0.85 * sin_cos_f64(TAU * 500.0 * (idx as f64) / 48_000.0).0) as f32;
        let _ = linked.process_frame(l, 0.0);
        let _ = unlinked.process_frame(l, 0.0);
        idx += 1;
    }

    let t_linked = linked.telemetry();
    let t_unlinked = unlinked.telemetry();
    assert!(t_linked.right.bias_sag_amount > 0.05);
    assert!(t_unlinked.right.bias_sag_amount < 1.0e-5);
    assert!((t_linked.stereo_sag_link - 1.0).abs() < 1.0e-6);
}

#[test]
fn in_place_matches_block_and_handles_mismatched_buffers() {
    let cfg = TubeTriodeConfig::default_for_sample_rate(48_000.0);
    let mut mono_a = make_mono(cfg);
    let mut mono_b = make_mono(cfg);

    let mut input = [0.0f32; 256];
    fill_sine(&mut input, 700.0, 48_000.0, 0.6);
    let mut out_block = [0.0f32; 256];
    let mut in_place = input;
    let mut short_out = [0.0f32; 128];

    assert_eq!(
        mono_a.process_block(&input, &mut short_out),
        Err(TubeTriodeError::BufferLengthMismatch)
    );
    assert!(mono_a.process_block(&input, &mut out_block).is_ok());
    mono_b.process_in_place(&mut in_place);
    let mut idx = 0usize;
    while idx < input.len() {
        assert_eq!(out_block[idx].to_bits(), in_place[idx].to_bits());
        idx += 1;
    }

    let mut st_a = make_stereo(cfg, 0.6);
    let mut st_b = make_stereo(cfg, 0.6);
    let mut r_in = [0.0f32; 256];
    fill_sine(&mut r_in, 1_100.0, 48_000.0, 0.4);
    let mut l_out = [0.0f32; 256];
    let mut r_out = [0.0f32; 256];
    let mut l_ip = input;
    let mut r_ip = r_in;

    assert_eq!(
        st_a.process_stereo_block(&input, &r_in[..128], &mut l_out, &mut r_out),
        Err(TubeTriodeError::ChannelBufferLengthMismatch)
    );
    assert_eq!(
        st_a.process_stereo_in_place(&mut l_ip, &mut r_ip[..128]),
        Err(TubeTriodeError::ChannelBufferLengthMismatch)
    );
    assert!(
        st_a.process_stereo_block(&input, &r_in, &mut l_out, &mut r_out)
            .is_ok()
    );
    assert!(st_b.process_stereo_in_place(&mut l_ip, &mut r_ip).is_ok());
    let mut j = 0usize;
    while j < input.len() {
        assert_eq!(l_out[j].to_bits(), l_ip[j].to_bits());
        assert_eq!(r_out[j].to_bits(), r_ip[j].to_bits());
        j += 1;
    }
}

#[test]
fn non_finite_inputs_reset_and_runtime_config_update() {
    let cfg = TubeTriodeConfig::default_for_sample_rate(48_000.0);
    let mut dsp = make_mono(cfg);

    let poison = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1.0e-42f32, 0.3];
    let mut idx = 0usize;
    while idx < poison.len() {
        assert!(dsp.process_sample(poison[idx]).is_finite());
        idx += 1;
    }

    dsp.reset();
    let mut first_pass = [0.0f32; 128];
    let mut second_pass = [0.0f32; 128];
    let mut sig = [0.0f32; 128];
    fill_sine(&mut sig, 500.0, 48_000.0, 0.5);

    assert!(dsp.process_block(&sig, &mut first_pass).is_ok());
    dsp.reset();
    assert!(dsp.process_block(&sig, &mut second_pass).is_ok());
    let mut k = 0usize;
    while k < sig.len() {
        assert_eq!(first_pass[k].to_bits(), second_pass[k].to_bits());
        k += 1;
    }

    let mut invalid_cfg = cfg;
    invalid_cfg.drive_db = 99.0;
    assert_eq!(
        dsp.update_config(invalid_cfg),
        Err(TubeTriodeError::InvalidDriveDb)
    );
    assert_eq!(dsp.config().drive_db, cfg.drive_db);

    let mut valid_update = cfg;
    valid_update.drive_db = 18.0;
    valid_update.oversampling_enabled = false;
    assert!(dsp.update_config(valid_update).is_ok());
    assert_eq!(dsp.latency_samples(), 0);
    assert!(dsp.process_sample(0.4).is_finite());

    let tele = dsp.telemetry();
    assert!(tele.input_peak_db.is_finite());
    assert!(tele.output_peak_db.is_finite());
    assert!(tele.current_bias.is_finite());
    assert!(tele.processed_samples >= 129);

    let direct_shaper =
        TriodeAsymmetricWaveshaper::new(TubeTriodeModel::Triode12Ax7.profile(), 0.4, 0.6, 0.5);
    assert!(direct_shaper.shape(0.0, 0.1, 1.0).abs() < 1.0e-12);
    assert!(direct_shaper.shape(1.0, 0.1, 1.0).is_finite());
}
