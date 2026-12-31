use super::{CrossfeedConfig, CrossfeedError, CrossfeedPreset, HeadphoneCrossfeedDsp};

fn has_ascii_letter(text: &str) -> bool {
    text.bytes().any(|b| b.is_ascii_alphabetic())
}

fn has_hanzi(text: &str) -> bool {
    text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
}

#[test]
fn test_presets_and_validation() -> Result<(), CrossfeedError> {
    let presets = [
        CrossfeedPreset::BauerDefault,
        CrossfeedPreset::ChuMoy,
        CrossfeedPreset::JanMeier,
        CrossfeedPreset::StudioNearfield,
    ];
    for preset in presets {
        let dsp = HeadphoneCrossfeedDsp::from_preset(preset, 48_000.0)?;
        assert!(dsp.level_compensation_linear() > 0.0);
        assert!(dsp.level_compensation_linear() <= 1.0);
        assert!(dsp.crossfeed_delay_samples() > 0.0);
    }

    let bad_sr = CrossfeedConfig {
        sample_rate_hz: 4_000.0,
        ..CrossfeedConfig::default()
    };
    assert_eq!(bad_sr.validate(), Err(CrossfeedError::InvalidSampleRate));

    let bad_fc = CrossfeedConfig {
        cutoff_hz: 100.0,
        ..CrossfeedConfig::default()
    };
    assert_eq!(bad_fc.validate(), Err(CrossfeedError::InvalidCutoffHz));

    let bad_feed = CrossfeedConfig {
        feed_db: -30.0,
        ..CrossfeedConfig::default()
    };
    assert_eq!(bad_feed.validate(), Err(CrossfeedError::InvalidFeedDb));

    let bad_delay = CrossfeedConfig {
        delay_us: 2_000.0,
        ..CrossfeedConfig::default()
    };
    assert_eq!(bad_delay.validate(), Err(CrossfeedError::InvalidDelayUs));

    let bad_gain = CrossfeedConfig {
        output_gain_db: 24.0,
        ..CrossfeedConfig::default()
    };
    assert_eq!(
        bad_gain.validate(),
        Err(CrossfeedError::InvalidOutputGainDb)
    );

    let bad_fade = CrossfeedConfig {
        bypass_fade_ms: 0.1,
        ..CrossfeedConfig::default()
    };
    assert_eq!(
        bad_fade.validate(),
        Err(CrossfeedError::InvalidBypassFadeMs)
    );
    Ok(())
}

#[test]
fn test_error_messages_are_simplified_chinese() -> Result<(), &'static str> {
    let errors = [
        CrossfeedError::InvalidSampleRate,
        CrossfeedError::InvalidCutoffHz,
        CrossfeedError::InvalidFeedDb,
        CrossfeedError::InvalidDelayUs,
        CrossfeedError::InvalidOutputGainDb,
        CrossfeedError::InvalidBypassFadeMs,
        CrossfeedError::InvalidFrequencyHz,
        CrossfeedError::OddInterleavedBufferLength,
        CrossfeedError::PlanarBufferLengthMismatch,
    ];
    for err in errors {
        let mut buf = [0u8; 256];
        let written = write_display(&err, &mut buf)?;
        let text = core::str::from_utf8(written).map_err(|_| "utf8")?;
        assert!(has_hanzi(text));
        assert!(!text.is_empty());
        assert!(!text.contains("invalid"));
        assert!(!text.contains("error"));
        assert!(!text.contains("buffer"));
        assert!(!text.contains("length"));
        assert!(has_ascii_letter(text) || has_hanzi(text));
    }
    Ok(())
}

struct FixedWriter<'a> {
    buf: &'a mut [u8],
    pos: usize,
}

impl core::fmt::Write for FixedWriter<'_> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let bytes = s.as_bytes();
        if self.pos + bytes.len() > self.buf.len() {
            return Err(core::fmt::Error);
        }
        self.buf[self.pos..self.pos + bytes.len()].copy_from_slice(bytes);
        self.pos += bytes.len();
        Ok(())
    }
}

fn write_display<'a>(err: &CrossfeedError, buf: &'a mut [u8]) -> Result<&'a [u8], &'static str> {
    let len = {
        let mut writer = FixedWriter { buf, pos: 0 };
        core::fmt::write(&mut writer, format_args!("{err}")).map_err(|_| "fmt")?;
        writer.pos
    };
    Ok(&buf[..len])
}

#[test]
fn test_auto_level_comp_preserves_mono_dc_unity() -> Result<(), CrossfeedError> {
    let mut dsp = HeadphoneCrossfeedDsp::from_preset(CrossfeedPreset::BauerDefault, 48_000.0)?;
    let mut last_l = 0.0;
    let mut last_r = 0.0;
    for _ in 0..4_000 {
        let (l, r) = dsp.process_sample(0.5, 0.5);
        last_l = l;
        last_r = r;
    }
    assert!((last_l - 0.5).abs() < 1.0e-3);
    assert!((last_r - 0.5).abs() < 1.0e-3);

    let uncomp_cfg = CrossfeedConfig {
        auto_level_comp: false,
        ..CrossfeedConfig::from_preset(CrossfeedPreset::BauerDefault, 48_000.0)?
    };
    let mut uncomp = HeadphoneCrossfeedDsp::new(uncomp_cfg)?;
    let mut raw_l = 0.0;
    for _ in 0..4_000 {
        let (l, _) = uncomp.process_sample(0.5, 0.5);
        raw_l = l;
    }
    assert!(raw_l > 0.7);
    Ok(())
}

#[test]
fn test_low_freq_crossfeed_delay_and_hf_shadowing() -> Result<(), CrossfeedError> {
    let mut dsp = HeadphoneCrossfeedDsp::from_preset(CrossfeedPreset::JanMeier, 48_000.0)?;
    let low_db = dsp.crossfeed_magnitude_db_at(50.0)?;
    let mid_db = dsp.crossfeed_magnitude_db_at(700.0)?;
    let high_db = dsp.crossfeed_magnitude_db_at(12_000.0)?;
    assert!(low_db > mid_db);
    assert!(mid_db > high_db);
    assert!(low_db - high_db > 15.0);

    let mut first_r_nonzero = None;
    for idx in 0..128 {
        let inp = if idx == 0 { 1.0 } else { 0.0 };
        let (_, r) = dsp.process_sample(inp, 0.0);
        if first_r_nonzero.is_none() && r.abs() > 1.0e-6 {
            first_r_nonzero = Some(idx);
        }
    }
    let onset = match first_r_nonzero {
        Some(v) => v,
        None => return Err(CrossfeedError::InvalidDelayUs),
    };
    let expected = dsp.crossfeed_delay_samples() as usize;
    assert!(onset >= expected.saturating_sub(1));
    assert!(onset <= expected + 2);
    Ok(())
}

#[test]
fn test_smooth_bypass_fade() -> Result<(), CrossfeedError> {
    let cfg = CrossfeedConfig {
        bypass_fade_ms: 5.0,
        ..CrossfeedConfig::default()
    };
    let mut dsp = HeadphoneCrossfeedDsp::new(cfg)?;
    for _ in 0..1_000 {
        let _ = dsp.process_sample(0.6, 0.0);
    }
    assert!(!dsp.is_bypassed());
    assert_eq!(dsp.bypass_mix(), 0.0);

    dsp.set_bypassed(true);
    let (mid_l, mid_r) = dsp.process_sample(0.6, 0.0);
    let mix_after_one = dsp.bypass_mix();
    assert!(mix_after_one > 0.0 && mix_after_one < 1.0);
    assert!(mid_l.is_finite() && mid_r.is_finite());

    for _ in 0..500 {
        let (l, r) = dsp.process_sample(0.6, 0.0);
        assert!(l.is_finite() && r.is_finite());
    }
    assert_eq!(dsp.bypass_mix(), 1.0);
    let (dry_l, dry_r) = dsp.process_sample(0.6, 0.0);
    assert!((dry_l - 0.6).abs() < 1.0e-6);
    assert!(dry_r.abs() < 1.0e-6);

    dsp.set_bypassed(false);
    for _ in 0..500 {
        let _ = dsp.process_sample(0.6, 0.0);
    }
    assert_eq!(dsp.bypass_mix(), 0.0);
    Ok(())
}

#[test]
fn test_nan_inf_denormal_protection() -> Result<(), CrossfeedError> {
    let mut dsp = HeadphoneCrossfeedDsp::from_preset(CrossfeedPreset::ChuMoy, 48_000.0)?;
    let inputs = [
        (f32::NAN, 0.2),
        (f32::INFINITY, f32::NEG_INFINITY),
        (1.0e-30, -1.0e-32),
        (0.0, 0.0),
    ];
    for (l, r) in inputs {
        let (ol, or) = dsp.process_sample(l, r);
        assert!(ol.is_finite());
        assert!(or.is_finite());
    }
    assert!(dsp.sanitized_sample_count() >= 5);
    dsp.reset();
    let (ol, or) = dsp.process_sample(0.0, 0.0);
    assert_eq!(ol, 0.0);
    assert_eq!(or, 0.0);
    Ok(())
}

#[test]
fn test_interleaved_and_planar_buffers() -> Result<(), CrossfeedError> {
    let mut dsp_inter =
        HeadphoneCrossfeedDsp::from_preset(CrossfeedPreset::StudioNearfield, 44_100.0)?;
    let mut dsp_planar =
        HeadphoneCrossfeedDsp::from_preset(CrossfeedPreset::StudioNearfield, 44_100.0)?;

    let mut odd = [0.1f32, 0.2, 0.3];
    assert_eq!(
        dsp_inter.process_interleaved(&mut odd),
        Err(CrossfeedError::OddInterleavedBufferLength)
    );

    let mut short_r = [0.1f32; 2];
    let mut long_l = [0.1f32; 4];
    assert_eq!(
        dsp_planar.process_planar(&mut long_l, &mut short_r),
        Err(CrossfeedError::PlanarBufferLengthMismatch)
    );

    let mut interleaved = [0.8f32, -0.4, 0.3, 0.5, -0.2, 0.1, 0.0, 0.0];
    let mut left = [0.8f32, 0.3, -0.2, 0.0];
    let mut right = [-0.4f32, 0.5, 0.1, 0.0];

    assert_eq!(dsp_inter.process_interleaved(&mut interleaved)?, 4);
    assert_eq!(dsp_planar.process_planar(&mut left, &mut right)?, 4);

    for i in 0..4 {
        assert!((interleaved[i * 2] - left[i]).abs() < 1.0e-6);
        assert!((interleaved[i * 2 + 1] - right[i]).abs() < 1.0e-6);
    }
    Ok(())
}

#[test]
fn test_config_update_and_freq_error() -> Result<(), CrossfeedError> {
    let mut dsp = HeadphoneCrossfeedDsp::new(CrossfeedConfig::default())?;
    assert_eq!(
        dsp.crossfeed_magnitude_db_at(-1.0),
        Err(CrossfeedError::InvalidFrequencyHz)
    );
    assert_eq!(
        dsp.crossfeed_magnitude_db_at(30_000.0),
        Err(CrossfeedError::InvalidFrequencyHz)
    );
    let updated = CrossfeedConfig::from_preset(CrossfeedPreset::JanMeier, 96_000.0)?;
    dsp.set_config(updated)?;
    assert_eq!(*dsp.config(), updated);
    assert!(dsp.crossfeed_delay_samples() > 20.0);
    Ok(())
}
