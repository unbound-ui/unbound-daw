use super::error::ScalaExchangeError;

pub const MTS_SINGLE_NOTE_SYSEX_LEN: usize = 12;
pub const MTS_BULK_DUMP_SYSEX_LEN: usize = 408;
pub const MTS_NAME_BYTE_LEN: usize = 16;
pub const MTS_FRACTION_STEPS: f64 = 16384.0;
pub const MTS_MAX_TOTAL_UNITS: u32 = 127 * 16384 + 16382;
const MTS_SYSEX_START: u8 = 0xF0;
const MTS_SYSEX_END: u8 = 0xF7;
const MTS_UNIVERSAL_REALTIME: u8 = 0x7F;
const MTS_UNIVERSAL_NON_REALTIME: u8 = 0x7E;
const MTS_SUB_ID_TUNING: u8 = 0x08;
const MTS_SUB_ID_BULK_DUMP: u8 = 0x01;
const MTS_SUB_ID_SINGLE_NOTE: u8 = 0x02;
const MTS_A4_FREQ_HZ: f64 = 440.0;
const MTS_A4_MIDI_KEY: f64 = 69.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MtsFrequencyWord {
    pub semitone: u8,
    pub msb: u8,
    pub lsb: u8,
}

pub fn freq_hz_to_mts_word(freq_hz: f64) -> Result<MtsFrequencyWord, ScalaExchangeError> {
    if !freq_hz.is_finite() || freq_hz <= 0.0 {
        return Err(ScalaExchangeError::InvalidFrequency {
            freq_hz,
            message: "MTS 频率必须为有限正数".to_string(),
        });
    }
    let midi_float = MTS_A4_MIDI_KEY + 12.0 * (freq_hz / MTS_A4_FREQ_HZ).log2();
    let total_units_f = (midi_float * MTS_FRACTION_STEPS).round();
    if !total_units_f.is_finite()
        || total_units_f < 0.0
        || total_units_f > f64::from(MTS_MAX_TOTAL_UNITS)
    {
        return Err(ScalaExchangeError::InvalidFrequency {
            freq_hz,
            message: "频率超出 MTS 3 字节可表示范围".to_string(),
        });
    }
    let total_units = total_units_f as u32;
    let semitone = (total_units / 16384) as u8;
    let frac = (total_units % 16384) as u16;
    let msb = ((frac >> 7) & 0x7F) as u8;
    let lsb = (frac & 0x7F) as u8;
    Ok(MtsFrequencyWord { semitone, msb, lsb })
}

#[must_use]
pub fn mts_word_to_freq_hz(word: MtsFrequencyWord) -> f64 {
    let frac = (u16::from(word.msb & 0x7F) << 7) | u16::from(word.lsb & 0x7F);
    let midi_float = f64::from(word.semitone & 0x7F) + f64::from(frac) / MTS_FRACTION_STEPS;
    MTS_A4_FREQ_HZ * 2.0_f64.powf((midi_float - MTS_A4_MIDI_KEY) / 12.0)
}

fn validate_7bit(field: &'static str, value: u8) -> Result<(), ScalaExchangeError> {
    if value > 0x7F {
        return Err(ScalaExchangeError::InvalidMidiParameter {
            field,
            value,
            max: 0x7F,
        });
    }
    Ok(())
}

pub fn encode_mts_single_note_sysex(
    device_id: u8,
    program: u8,
    midi_key: u8,
    freq_hz: f64,
) -> Result<[u8; 12], ScalaExchangeError> {
    validate_7bit("device_id", device_id)?;
    validate_7bit("program", program)?;
    validate_7bit("midi_key", midi_key)?;
    let word = freq_hz_to_mts_word(freq_hz)?;
    Ok([
        MTS_SYSEX_START,
        MTS_UNIVERSAL_REALTIME,
        device_id,
        MTS_SUB_ID_TUNING,
        MTS_SUB_ID_SINGLE_NOTE,
        program,
        0x01,
        midi_key,
        word.semitone,
        word.msb,
        word.lsb,
        MTS_SYSEX_END,
    ])
}

fn compute_mts_xor_checksum(payload: &[u8]) -> u8 {
    let mut acc = 0u8;
    for &byte in payload {
        acc ^= byte;
    }
    acc & 0x7F
}

pub fn encode_mts_bulk_dump_sysex(
    device_id: u8,
    program: u8,
    name_ascii: &str,
    freqs_hz: &[f64; 128],
) -> Result<Vec<u8>, ScalaExchangeError> {
    validate_7bit("device_id", device_id)?;
    validate_7bit("program", program)?;

    if !name_ascii.is_ascii() {
        return Err(ScalaExchangeError::InvalidSysex {
            message: "MTS 调律名称必须为纯 7 位 ASCII 字符".to_string(),
        });
    }

    let mut out = Vec::with_capacity(MTS_BULK_DUMP_SYSEX_LEN);
    out.push(MTS_SYSEX_START);
    out.push(MTS_UNIVERSAL_NON_REALTIME);
    out.push(device_id);
    out.push(MTS_SUB_ID_TUNING);
    out.push(MTS_SUB_ID_BULK_DUMP);
    out.push(program);

    let mut name_buf = [b' '; MTS_NAME_BYTE_LEN];
    let name_bytes = name_ascii.as_bytes();
    let copy_len = name_bytes.len().min(MTS_NAME_BYTE_LEN);
    name_buf[..copy_len].copy_from_slice(&name_bytes[..copy_len]);
    out.extend_from_slice(&name_buf);

    for &freq_hz in freqs_hz {
        let word = freq_hz_to_mts_word(freq_hz)?;
        out.push(word.semitone);
        out.push(word.msb);
        out.push(word.lsb);
    }

    let checksum = compute_mts_xor_checksum(&out[1..]);
    out.push(checksum);
    out.push(MTS_SYSEX_END);
    Ok(out)
}

pub fn decode_mts_bulk_dump_sysex(
    bytes: &[u8],
) -> Result<(String, [f64; 128]), ScalaExchangeError> {
    if bytes.len() != MTS_BULK_DUMP_SYSEX_LEN {
        return Err(ScalaExchangeError::InvalidSysex {
            message: format!(
                "MTS 批量转储长度必须为 {MTS_BULK_DUMP_SYSEX_LEN} 字节，实际为 {} 字节",
                bytes.len()
            ),
        });
    }
    if bytes[0] != MTS_SYSEX_START || bytes[MTS_BULK_DUMP_SYSEX_LEN - 1] != MTS_SYSEX_END {
        return Err(ScalaExchangeError::InvalidSysex {
            message: "缺少 SysEx 起止字节 F0/F7".to_string(),
        });
    }
    if bytes[1] != MTS_UNIVERSAL_NON_REALTIME
        || bytes[3] != MTS_SUB_ID_TUNING
        || bytes[4] != MTS_SUB_ID_BULK_DUMP
    {
        return Err(ScalaExchangeError::InvalidSysex {
            message: "MTS 批量转储头部标识不匹配".to_string(),
        });
    }
    for (idx, &byte) in bytes[1..MTS_BULK_DUMP_SYSEX_LEN - 1].iter().enumerate() {
        if byte > 0x7F {
            return Err(ScalaExchangeError::InvalidSysex {
                message: format!("SysEx 载荷第 {} 字节包含非法高位字节 0x{byte:02X}", idx + 1),
            });
        }
    }

    let checksum_idx = MTS_BULK_DUMP_SYSEX_LEN - 2;
    let expected = compute_mts_xor_checksum(&bytes[1..checksum_idx]);
    let actual = bytes[checksum_idx];
    if expected != actual {
        return Err(ScalaExchangeError::SysexChecksumMismatch { expected, actual });
    }

    let name_raw =
        std::str::from_utf8(&bytes[6..22]).map_err(|_| ScalaExchangeError::InvalidSysex {
            message: "MTS 调律名称不是有效 ASCII 文本".to_string(),
        })?;
    let name = name_raw.trim_end().to_string();

    let mut freqs_hz = [0.0f64; 128];
    for (key_idx, slot) in freqs_hz.iter_mut().enumerate() {
        let offset = 22 + key_idx * 3;
        let semitone = bytes[offset];
        let msb = bytes[offset + 1];
        let lsb = bytes[offset + 2];
        if semitone == 0x7F && msb == 0x7F && lsb == 0x7F {
            return Err(ScalaExchangeError::InvalidSysex {
                message: format!("MIDI 键 {key_idx} 包含保留未变更哨兵字 7F 7F 7F"),
            });
        }
        *slot = mts_word_to_freq_hz(MtsFrequencyWord { semitone, msb, lsb });
    }

    Ok((name, freqs_hz))
}
