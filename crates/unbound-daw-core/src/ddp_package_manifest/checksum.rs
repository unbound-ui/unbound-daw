use std::collections::BTreeMap;

use crate::ddp_package_manifest::model::DdpSpecError;

pub fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320u32 & mask);
        }
    }
    !crc
}

pub fn crc16_ccitt(bytes: &[u8]) -> u16 {
    let mut crc = 0x0000u16;
    for &byte in bytes {
        crc ^= u16::from(byte) << 8;
        for _ in 0..8 {
            if (crc & 0x8000) != 0 {
                crc = (crc << 1) ^ 0x1021;
            } else {
                crc <<= 1;
            }
        }
    }
    !crc
}

const MD5_SHIFTS: [u32; 64] = [
    7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9,
    14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10, 15,
    21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
];

const MD5_K: [u32; 64] = [
    0xd76a_a478,
    0xe8c7_b756,
    0x2420_70db,
    0xc1bd_ceee,
    0xf57c_0faf,
    0x4787_c62a,
    0xa830_4613,
    0xfd46_9501,
    0x6980_98d8,
    0x8b44_f7af,
    0xffff_5bb1,
    0x895c_d7be,
    0x6b90_1122,
    0xfd98_7193,
    0xa679_438e,
    0x49b4_0821,
    0xf61e_2562,
    0xc040_b340,
    0x265e_5a51,
    0xe9b6_c7aa,
    0xd62f_105d,
    0x0244_1453,
    0xd8a1_e681,
    0xe7d3_fbc8,
    0x21e1_cde6,
    0xc337_07d6,
    0xf4d5_0d87,
    0x455a_14ed,
    0xa9e3_e905,
    0xfcef_a3f8,
    0x676f_02d9,
    0x8d2a_4c8a,
    0xfffa_3942,
    0x8771_f681,
    0x6d9d_6122,
    0xfde5_380c,
    0xa4be_ea44,
    0x4bde_cfa9,
    0xf6bb_4b60,
    0xbebf_bc70,
    0x289b_7ec6,
    0xeaa1_27fa,
    0xd4ef_3085,
    0x0488_1d05,
    0xd9d4_d039,
    0xe6db_99e5,
    0x1fa2_7cf8,
    0xc4ac_5665,
    0xf429_2244,
    0x432a_ff97,
    0xab94_23a7,
    0xfc93_a039,
    0x655b_59c3,
    0x8f0c_cc92,
    0xffef_f47d,
    0x8584_5dd1,
    0x6fa8_7e4f,
    0xfe2c_e6e0,
    0xa301_4314,
    0x4e08_11a1,
    0xf753_7e82,
    0xbd3a_f235,
    0x2ad7_d2bb,
    0xeb86_d391,
];

pub fn md5_digest(bytes: &[u8]) -> [u8; 16] {
    let mut a0 = 0x6745_2301u32;
    let mut b0 = 0xefcd_ab89u32;
    let mut c0 = 0x98ba_dcfeu32;
    let mut d0 = 0x1032_5476u32;

    let bit_len = (bytes.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(bytes.len() + 72);
    padded.extend_from_slice(bytes);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_le_bytes());

    let mut offset = 0usize;
    while offset < padded.len() {
        let block = &padded[offset..offset + 64];
        let mut m = [0u32; 16];
        for (i, word) in m.iter_mut().enumerate() {
            let base = i * 4;
            *word = u32::from_le_bytes([
                block[base],
                block[base + 1],
                block[base + 2],
                block[base + 3],
            ]);
        }

        let mut a = a0;
        let mut b = b0;
        let mut c = c0;
        let mut d = d0;

        for i in 0..64 {
            let (f, g) = if i < 16 {
                ((b & c) | ((!b) & d), i)
            } else if i < 32 {
                ((d & b) | ((!d) & c), (5 * i + 1) % 16)
            } else if i < 48 {
                (b ^ c ^ d, (3 * i + 5) % 16)
            } else {
                (c ^ (b | (!d)), (7 * i) % 16)
            };

            let temp = d;
            d = c;
            c = b;
            let sum = a.wrapping_add(f).wrapping_add(MD5_K[i]).wrapping_add(m[g]);
            b = b.wrapping_add(sum.rotate_left(MD5_SHIFTS[i]));
            a = temp;
        }

        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
        offset += 64;
    }

    let mut out = [0u8; 16];
    out[0..4].copy_from_slice(&a0.to_le_bytes());
    out[4..8].copy_from_slice(&b0.to_le_bytes());
    out[8..12].copy_from_slice(&c0.to_le_bytes());
    out[12..16].copy_from_slice(&d0.to_le_bytes());
    out
}

pub fn md5_hex(bytes: &[u8]) -> String {
    let digest = md5_digest(bytes);
    let mut hex = String::with_capacity(32);
    for byte in digest {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{byte:02x}");
    }
    hex
}

pub fn is_valid_md5_hex(raw: &str) -> bool {
    raw.len() == 32 && raw.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn format_checksums_manifest(files: &BTreeMap<String, &[u8]>) -> String {
    let mut out = String::new();
    for (filename, content) in files {
        let crc = crc32_ieee(content);
        let md5 = md5_hex(content);
        out.push_str(&format!("{filename} CRC32={crc:08X} MD5={md5}\n"));
    }
    out
}

pub fn verify_checksums_manifest(
    manifest_txt: &str,
    files: &BTreeMap<String, &[u8]>,
) -> Result<(), DdpSpecError> {
    let mut seen = BTreeMap::new();
    for raw_line in manifest_txt.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split_whitespace();
        let (Some(filename), Some(crc_part), Some(md5_part), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(DdpSpecError::DecodeFailed("校验清单行格式无效".to_string()));
        };
        let Some(crc_hex) = crc_part.strip_prefix("CRC32=") else {
            return Err(DdpSpecError::DecodeFailed(
                "校验清单缺少 CRC32 字段".to_string(),
            ));
        };
        let Some(md5_val) = md5_part.strip_prefix("MD5=") else {
            return Err(DdpSpecError::DecodeFailed(
                "校验清单缺少 MD5 字段".to_string(),
            ));
        };
        let expected_crc = u32::from_str_radix(crc_hex, 16)
            .map_err(|_| DdpSpecError::DecodeFailed("校验清单 CRC32 数值无效".to_string()))?;
        if !is_valid_md5_hex(md5_val) {
            return Err(DdpSpecError::DecodeFailed(
                "校验清单 MD5 摘要格式无效".to_string(),
            ));
        }
        if seen
            .insert(
                filename.to_string(),
                (expected_crc, md5_val.to_ascii_lowercase()),
            )
            .is_some()
        {
            return Err(DdpSpecError::DecodeFailed(format!(
                "校验清单存在重复文件条目：{filename}"
            )));
        }
    }

    for (filename, content) in files {
        let Some((expected_crc, expected_md5)) = seen.get(filename) else {
            return Err(DdpSpecError::ChecksumMismatch {
                filename: filename.clone(),
            });
        };
        let actual_crc = crc32_ieee(content);
        let actual_md5 = md5_hex(content);
        if actual_crc != *expected_crc || actual_md5 != *expected_md5 {
            return Err(DdpSpecError::ChecksumMismatch {
                filename: filename.clone(),
            });
        }
    }

    if seen.len() != files.len() {
        return Err(DdpSpecError::DecodeFailed(
            "校验清单包含未知多余条目".to_string(),
        ));
    }

    Ok(())
}
