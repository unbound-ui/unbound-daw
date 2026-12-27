use crate::timebase::RoundingMode;

use super::types::{MAX_VLQ_VALUE, SmfError};

pub(crate) fn scale_tick(
    src_tick: u64,
    src_ppq: u16,
    dst_ppq: u64,
    rounding: RoundingMode,
) -> Result<u64, SmfError> {
    if u64::from(src_ppq) == dst_ppq {
        return Ok(src_tick);
    }
    let numerator = u128::from(src_tick)
        .checked_mul(u128::from(dst_ppq))
        .ok_or(SmfError::Overflow)?;
    div_rounded_u128(numerator, u128::from(src_ppq), rounding)
}

pub(crate) fn div_rounded_u128(
    numerator: u128,
    denominator: u128,
    rounding: RoundingMode,
) -> Result<u64, SmfError> {
    let quotient = numerator / denominator;
    let remainder = numerator % denominator;
    let rounded = match rounding {
        RoundingMode::Floor => quotient,
        RoundingMode::Ceil => {
            if remainder == 0 {
                quotient
            } else {
                quotient.checked_add(1).ok_or(SmfError::Overflow)?
            }
        }
        RoundingMode::Nearest => {
            if remainder >= denominator - remainder {
                quotient.checked_add(1).ok_or(SmfError::Overflow)?
            } else {
                quotient
            }
        }
    };
    u64::try_from(rounded).map_err(|_| SmfError::Overflow)
}

pub(crate) fn read_u8(data: &[u8], pos: &mut usize) -> Result<u8, SmfError> {
    let byte = *data.get(*pos).ok_or(SmfError::UnexpectedEof)?;
    *pos += 1;
    Ok(byte)
}

pub(crate) fn read_slice<'a>(
    data: &'a [u8],
    pos: &mut usize,
    len: usize,
) -> Result<&'a [u8], SmfError> {
    let end = pos.checked_add(len).ok_or(SmfError::Overflow)?;
    if end > data.len() {
        return Err(SmfError::UnexpectedEof);
    }
    let slice = &data[*pos..end];
    *pos = end;
    Ok(slice)
}

pub(crate) fn skip_bytes(data: &[u8], pos: &mut usize, len: usize) -> Result<(), SmfError> {
    let _ = read_slice(data, pos, len)?;
    Ok(())
}

pub(crate) fn read_vlq(data: &[u8], pos: &mut usize) -> Result<u32, SmfError> {
    let mut value = 0_u32;
    for _ in 0..4 {
        let byte = *data.get(*pos).ok_or(SmfError::InvalidVlq)?;
        *pos += 1;
        value = (value << 7) | u32::from(byte & 0x7F);
        if byte & 0x80 == 0 {
            return Ok(value);
        }
    }
    Err(SmfError::InvalidVlq)
}

pub(crate) fn write_vlq(out: &mut Vec<u8>, value: u32) -> Result<(), SmfError> {
    if value > MAX_VLQ_VALUE {
        return Err(SmfError::Overflow);
    }
    let mut buf = [0_u8; 4];
    let mut count = 1_usize;
    buf[0] = (value & 0x7F) as u8;
    let mut rem = value >> 7;
    while rem > 0 {
        buf[count] = ((rem & 0x7F) as u8) | 0x80;
        count += 1;
        rem >>= 7;
    }
    for i in (0..count).rev() {
        out.push(buf[i]);
    }
    Ok(())
}
