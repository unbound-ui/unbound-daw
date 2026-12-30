use crate::views::i18n::engine::Translator;
use crate::views::i18n::keys::MessageKey;
use crate::views::i18n::locale::Locale;

const SILENCE_FLOOR_DB: f64 = -120.0;

fn normalize_zero(value: f64, epsilon: f64) -> f64 {
    if value.abs() < epsilon { 0.0 } else { value }
}

pub fn format_lufs(value: f64) -> String {
    if value.is_nan() {
        return "-- LUFS".to_string();
    }
    if value.is_infinite() && value.is_sign_negative() || value <= SILENCE_FLOOR_DB {
        return "-∞ LUFS".to_string();
    }
    if value.is_infinite() {
        return "+∞ LUFS".to_string();
    }
    let clean = normalize_zero(value, 0.05);
    if clean > 0.0 {
        format!("+{clean:.1} LUFS")
    } else {
        format!("{clean:.1} LUFS")
    }
}

pub fn format_dbtp(value: f64) -> String {
    if value.is_nan() {
        return "-- dBTP".to_string();
    }
    if value.is_infinite() && value.is_sign_negative() || value <= SILENCE_FLOOR_DB {
        return "-∞ dBTP".to_string();
    }
    if value.is_infinite() {
        return "+∞ dBTP".to_string();
    }
    let clean = normalize_zero(value, 0.05);
    if clean > 0.0 {
        format!("+{clean:.1} dBTP")
    } else {
        format!("{clean:.1} dBTP")
    }
}

pub fn format_db(value: f64) -> String {
    if value.is_nan() {
        return "-- dB".to_string();
    }
    if value.is_infinite() && value.is_sign_negative() || value <= SILENCE_FLOOR_DB {
        return "-∞ dB".to_string();
    }
    if value.is_infinite() {
        return "+∞ dB".to_string();
    }
    let clean = normalize_zero(value, 0.05);
    if clean > 0.0 {
        format!("+{clean:.1} dB")
    } else {
        format!("{clean:.1} dB")
    }
}

pub fn format_hz(value: f64) -> String {
    if !value.is_finite() || value < 0.0 {
        return "-- Hz".to_string();
    }
    let clean = normalize_zero(value, 0.005);
    if clean >= 1000.0 {
        let khz = clean / 1000.0;
        if khz >= 10.0 {
            format!("{khz:.1} kHz")
        } else {
            format!("{khz:.2} kHz")
        }
    } else if (clean - clean.round()).abs() < 0.05 {
        format!("{:.0} Hz", clean.round())
    } else {
        format!("{clean:.1} Hz")
    }
}

pub fn format_ms(value: f64) -> String {
    if !value.is_finite() || value < 0.0 {
        return "-- ms".to_string();
    }
    let clean = normalize_zero(value, 0.005);
    if clean < 10.0 {
        format!("{clean:.2} ms")
    } else if clean < 100.0 {
        format!("{clean:.1} ms")
    } else {
        format!("{:.0} ms", clean.round())
    }
}

pub fn format_bpm(bpm: f64) -> String {
    if !bpm.is_finite() || bpm <= 0.0 {
        return "-- BPM".to_string();
    }
    let rounded = (bpm * 10.0).round() / 10.0;
    if (rounded - rounded.round()).abs() < 0.05 {
        format!("{:.0} BPM", rounded.round())
    } else {
        format!("{rounded:.1} BPM")
    }
}

pub fn format_bpm_milli(bpm_milli: u32) -> String {
    if bpm_milli == 0 {
        return "-- BPM".to_string();
    }
    format_bpm(f64::from(bpm_milli) / 1000.0)
}

pub fn format_tempo_signature(bpm: f64, numerator: u8, denominator: u8) -> String {
    let bpm_text = format_bpm(bpm);
    format!("{bpm_text} · {numerator}/{denominator}")
}

pub fn format_duration_ms(total_ms: u64) -> String {
    let minutes = total_ms / 60_000;
    let seconds = (total_ms % 60_000) / 1000;
    let millis = total_ms % 1000;
    format!("{minutes:02}:{seconds:02}.{millis:03}")
}

pub fn format_loudness_target(locale: Locale, lufs: f64, dbtp: f64) -> String {
    let lufs_str = format_lufs(lufs);
    let dbtp_str = format_dbtp(dbtp);
    Translator::new(locale)
        .format(
            MessageKey::I18nLoudnessTargetSummary,
            &[("lufs", &lufs_str), ("dbtp", &dbtp_str)],
        )
        .unwrap_or_else(|_| format!("{lufs_str} / {dbtp_str}"))
}

pub fn format_latency_summary(locale: Locale, input_ms: f64, output_ms: f64) -> String {
    let in_str = format_ms(input_ms);
    let out_str = format_ms(output_ms);
    let rt_str = format_ms(input_ms + output_ms);
    Translator::new(locale)
        .format(
            MessageKey::I18nLatencySummary,
            &[
                ("input", &in_str),
                ("output", &out_str),
                ("round_trip", &rt_str),
            ],
        )
        .unwrap_or_else(|_| format!("{in_str} / {out_str} / {rt_str}"))
}
