use super::model::{MasterDeliveryFormat, MasterManifestError};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FormatSpecRule {
    pub format: MasterDeliveryFormat,
    pub allowed_extensions: &'static [&'static str],
    pub allowed_sample_rates_hz: &'static [u32],
    pub allowed_bit_depths: &'static [u16],
    pub min_channels: u8,
    pub max_channels: u8,
    pub min_lufs: f32,
    pub max_lufs: f32,
    pub max_true_peak_dbtp: f32,
    pub warn_true_peak_dbtp: f32,
    pub max_lra_lu: f32,
    pub max_dc_offset_abs: f32,
    pub min_head_silence_ms: u32,
    pub max_tail_silence_ms: u32,
}

const WAV_EXTS: &[&str] = &["wav"];
const BWF_EXTS: &[&str] = &["wav", "bwf"];
const FLAC_EXTS: &[&str] = &["flac"];
const MP3_EXTS: &[&str] = &["mp3"];
const AAC_EXTS: &[&str] = &["m4a", "aac"];

const PCM_RATES: &[u32] = &[44_100, 48_000, 88_200, 96_000, 176_400, 192_000];
const BROADCAST_RATES: &[u32] = &[48_000, 96_000];
const ATMOS_RATES: &[u32] = &[48_000, 96_000];
const MP3_RATES: &[u32] = &[44_100, 48_000];

const BIT_24: &[u16] = &[24];
const BIT_32: &[u16] = &[32];
const BIT_16_24: &[u16] = &[16, 24];
const BIT_0_OR_16_24: &[u16] = &[0, 16, 24];

pub fn format_spec_rule(format: MasterDeliveryFormat) -> FormatSpecRule {
    match format {
        MasterDeliveryFormat::WavPcm24 => FormatSpecRule {
            format,
            allowed_extensions: WAV_EXTS,
            allowed_sample_rates_hz: PCM_RATES,
            allowed_bit_depths: BIT_24,
            min_channels: 1,
            max_channels: 2,
            min_lufs: -24.0,
            max_lufs: -6.0,
            max_true_peak_dbtp: -0.1,
            warn_true_peak_dbtp: -1.0,
            max_lra_lu: 20.0,
            max_dc_offset_abs: 0.005,
            min_head_silence_ms: 50,
            max_tail_silence_ms: 10_000,
        },
        MasterDeliveryFormat::WavFloat32 => FormatSpecRule {
            format,
            allowed_extensions: WAV_EXTS,
            allowed_sample_rates_hz: PCM_RATES,
            allowed_bit_depths: BIT_32,
            min_channels: 1,
            max_channels: 8,
            min_lufs: -30.0,
            max_lufs: -6.0,
            max_true_peak_dbtp: -0.1,
            warn_true_peak_dbtp: -1.0,
            max_lra_lu: 24.0,
            max_dc_offset_abs: 0.005,
            min_head_silence_ms: 0,
            max_tail_silence_ms: 15_000,
        },
        MasterDeliveryFormat::BwfBroadcast => FormatSpecRule {
            format,
            allowed_extensions: BWF_EXTS,
            allowed_sample_rates_hz: BROADCAST_RATES,
            allowed_bit_depths: BIT_24,
            min_channels: 1,
            max_channels: 8,
            min_lufs: -25.0,
            max_lufs: -18.0,
            max_true_peak_dbtp: -1.0,
            warn_true_peak_dbtp: -2.0,
            max_lra_lu: 18.0,
            max_dc_offset_abs: 0.002,
            min_head_silence_ms: 100,
            max_tail_silence_ms: 8_000,
        },
        MasterDeliveryFormat::FlacLossless => FormatSpecRule {
            format,
            allowed_extensions: FLAC_EXTS,
            allowed_sample_rates_hz: PCM_RATES,
            allowed_bit_depths: BIT_16_24,
            min_channels: 1,
            max_channels: 2,
            min_lufs: -24.0,
            max_lufs: -6.0,
            max_true_peak_dbtp: -0.1,
            warn_true_peak_dbtp: -1.0,
            max_lra_lu: 20.0,
            max_dc_offset_abs: 0.005,
            min_head_silence_ms: 50,
            max_tail_silence_ms: 10_000,
        },
        MasterDeliveryFormat::AdmBwfAtmos => FormatSpecRule {
            format,
            allowed_extensions: BWF_EXTS,
            allowed_sample_rates_hz: ATMOS_RATES,
            allowed_bit_depths: BIT_24,
            min_channels: 10,
            max_channels: 128,
            min_lufs: -24.0,
            max_lufs: -16.0,
            max_true_peak_dbtp: -1.0,
            warn_true_peak_dbtp: -1.5,
            max_lra_lu: 20.0,
            max_dc_offset_abs: 0.002,
            min_head_silence_ms: 100,
            max_tail_silence_ms: 10_000,
        },
        MasterDeliveryFormat::Mp3Cbr320 => FormatSpecRule {
            format,
            allowed_extensions: MP3_EXTS,
            allowed_sample_rates_hz: MP3_RATES,
            allowed_bit_depths: BIT_0_OR_16_24,
            min_channels: 1,
            max_channels: 2,
            min_lufs: -24.0,
            max_lufs: -6.0,
            max_true_peak_dbtp: -0.5,
            warn_true_peak_dbtp: -1.0,
            max_lra_lu: 20.0,
            max_dc_offset_abs: 0.005,
            min_head_silence_ms: 20,
            max_tail_silence_ms: 10_000,
        },
        MasterDeliveryFormat::AacLc256 => FormatSpecRule {
            format,
            allowed_extensions: AAC_EXTS,
            allowed_sample_rates_hz: MP3_RATES,
            allowed_bit_depths: BIT_0_OR_16_24,
            min_channels: 1,
            max_channels: 2,
            min_lufs: -24.0,
            max_lufs: -6.0,
            max_true_peak_dbtp: -0.5,
            warn_true_peak_dbtp: -1.0,
            max_lra_lu: 20.0,
            max_dc_offset_abs: 0.005,
            min_head_silence_ms: 20,
            max_tail_silence_ms: 10_000,
        },
    }
}

pub fn validate_isrc(code: &str) -> Result<(), MasterManifestError> {
    let normalized: String = code.chars().filter(|ch| *ch != '-').collect();
    let bytes = normalized.as_bytes();
    if bytes.len() != 12 {
        return Err(MasterManifestError::InvalidIsrcFormat(code.to_string()));
    }
    let valid_country = bytes[0].is_ascii_uppercase() && bytes[1].is_ascii_uppercase();
    let valid_registrant = bytes[2..5].iter().all(u8::is_ascii_alphanumeric);
    let valid_year = bytes[5].is_ascii_digit() && bytes[6].is_ascii_digit();
    let valid_designation = bytes[7..12].iter().all(u8::is_ascii_digit);
    if !valid_country || !valid_registrant || !valid_year || !valid_designation {
        return Err(MasterManifestError::InvalidIsrcFormat(code.to_string()));
    }
    Ok(())
}

pub fn validate_upc_ean(code: &str) -> Result<(), MasterManifestError> {
    let digits = code.as_bytes();
    if (digits.len() != 12 && digits.len() != 13) || !digits.iter().all(u8::is_ascii_digit) {
        return Err(MasterManifestError::InvalidUpcEanFormat(code.to_string()));
    }
    let body = &digits[..digits.len() - 1];
    let check_digit = u32::from(digits[digits.len() - 1] - b'0');
    let mut sum = 0u32;
    for (idx, byte) in body.iter().rev().enumerate() {
        let weight = if idx % 2 == 0 { 3 } else { 1 };
        sum += u32::from(*byte - b'0') * weight;
    }
    let expected = (10 - (sum % 10)) % 10;
    if check_digit != expected {
        return Err(MasterManifestError::InvalidUpcEanFormat(code.to_string()));
    }
    Ok(())
}

pub fn validate_sha256_hex(hex: &str) -> Result<(), MasterManifestError> {
    if hex.len() != 64 {
        return Err(MasterManifestError::InvalidSha256Hex(hex.to_string()));
    }
    if !hex
        .bytes()
        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(MasterManifestError::InvalidSha256Hex(hex.to_string()));
    }
    Ok(())
}

pub fn validate_relative_path(path: &str) -> Result<(), MasterManifestError> {
    if path.is_empty()
        || path.starts_with('/')
        || path.starts_with('\\')
        || path.contains('\\')
        || path.contains('\0')
        || path.contains(':')
    {
        return Err(MasterManifestError::InvalidPathTraversal(path.to_string()));
    }
    for segment in path.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            return Err(MasterManifestError::InvalidPathTraversal(path.to_string()));
        }
        if segment.chars().any(char::is_control) {
            return Err(MasterManifestError::InvalidPathTraversal(path.to_string()));
        }
    }
    Ok(())
}
