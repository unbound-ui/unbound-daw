use std::collections::BTreeMap;

use super::types::{InterchangeError, SecurityLimits};

const ZIP_LOCAL_FILE_HEADER_SIG: u32 = 0x0403_4B50;
const ZIP_CENTRAL_DIR_HEADER_SIG: u32 = 0x0201_4B50;
const ZIP_EOCD_SIG: u32 = 0x0605_4B50;
const ZIP_METHOD_STORE: u16 = 0;
const ZIP_VERSION_NEEDED: u16 = 20;
const ZIP_UTF8_FLAG: u16 = 1 << 11;

pub fn validate_archive_entry_path(path: &str) -> Result<(), InterchangeError> {
    if path.is_empty()
        || path.len() > 1024
        || path.bytes().any(|b| b == 0 || b < 0x20 || b == 0x7F)
        || path.starts_with('/')
        || path.starts_with('\\')
        || path.ends_with('/')
        || path.contains('\\')
    {
        return Err(InterchangeError::UnsafeArchivePath {
            path: path.to_owned(),
        });
    }

    let bytes = path.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return Err(InterchangeError::UnsafeArchivePath {
            path: path.to_owned(),
        });
    }

    for segment in path.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            return Err(InterchangeError::UnsafeArchivePath {
                path: path.to_owned(),
            });
        }
    }
    Ok(())
}

pub(crate) fn build_dawproject_zip(entries: &[(&str, &[u8])]) -> Result<Vec<u8>, InterchangeError> {
    let mut archive = Vec::new();
    let mut central_dir = Vec::new();

    if entries.len() > usize::from(u16::MAX) {
        return Err(InterchangeError::InvalidArchiveFormat {
            reason: "归档条目数超出 ZIP 标准上限".to_owned(),
        });
    }

    for &(name, data) in entries {
        validate_archive_entry_path(name)?;
        let name_bytes = name.as_bytes();
        let name_len =
            u16::try_from(name_bytes.len()).map_err(|_| InterchangeError::UnsafeArchivePath {
                path: name.to_owned(),
            })?;
        let data_len =
            u32::try_from(data.len()).map_err(|_| InterchangeError::InvalidArchiveFormat {
                reason: format!("条目「{name}」体积超出标准 ZIP32 范围"),
            })?;
        let local_header_offset =
            u32::try_from(archive.len()).map_err(|_| InterchangeError::InvalidArchiveFormat {
                reason: "归档偏移量超出标准 ZIP32 范围".to_owned(),
            })?;
        let crc = crc32_ieee(data);

        archive.extend_from_slice(&ZIP_LOCAL_FILE_HEADER_SIG.to_le_bytes());
        archive.extend_from_slice(&ZIP_VERSION_NEEDED.to_le_bytes());
        archive.extend_from_slice(&ZIP_UTF8_FLAG.to_le_bytes());
        archive.extend_from_slice(&ZIP_METHOD_STORE.to_le_bytes());
        archive.extend_from_slice(&0u16.to_le_bytes());
        archive.extend_from_slice(&0u16.to_le_bytes());
        archive.extend_from_slice(&crc.to_le_bytes());
        archive.extend_from_slice(&data_len.to_le_bytes());
        archive.extend_from_slice(&data_len.to_le_bytes());
        archive.extend_from_slice(&name_len.to_le_bytes());
        archive.extend_from_slice(&0u16.to_le_bytes());
        archive.extend_from_slice(name_bytes);
        archive.extend_from_slice(data);

        central_dir.extend_from_slice(&ZIP_CENTRAL_DIR_HEADER_SIG.to_le_bytes());
        central_dir.extend_from_slice(&ZIP_VERSION_NEEDED.to_le_bytes());
        central_dir.extend_from_slice(&ZIP_VERSION_NEEDED.to_le_bytes());
        central_dir.extend_from_slice(&ZIP_UTF8_FLAG.to_le_bytes());
        central_dir.extend_from_slice(&ZIP_METHOD_STORE.to_le_bytes());
        central_dir.extend_from_slice(&0u16.to_le_bytes());
        central_dir.extend_from_slice(&0u16.to_le_bytes());
        central_dir.extend_from_slice(&crc.to_le_bytes());
        central_dir.extend_from_slice(&data_len.to_le_bytes());
        central_dir.extend_from_slice(&data_len.to_le_bytes());
        central_dir.extend_from_slice(&name_len.to_le_bytes());
        central_dir.extend_from_slice(&0u16.to_le_bytes());
        central_dir.extend_from_slice(&0u16.to_le_bytes());
        central_dir.extend_from_slice(&0u16.to_le_bytes());
        central_dir.extend_from_slice(&0u16.to_le_bytes());
        central_dir.extend_from_slice(&0u32.to_le_bytes());
        central_dir.extend_from_slice(&local_header_offset.to_le_bytes());
        central_dir.extend_from_slice(name_bytes);
    }

    let central_dir_offset =
        u32::try_from(archive.len()).map_err(|_| InterchangeError::InvalidArchiveFormat {
            reason: "中央目录偏移量超出标准 ZIP32 范围".to_owned(),
        })?;
    let central_dir_size =
        u32::try_from(central_dir.len()).map_err(|_| InterchangeError::InvalidArchiveFormat {
            reason: "中央目录体积超出标准 ZIP32 范围".to_owned(),
        })?;
    let entry_count =
        u16::try_from(entries.len()).map_err(|_| InterchangeError::InvalidArchiveFormat {
            reason: "归档条目数超出 ZIP 标准上限".to_owned(),
        })?;

    archive.extend_from_slice(&central_dir);
    archive.extend_from_slice(&ZIP_EOCD_SIG.to_le_bytes());
    archive.extend_from_slice(&0u16.to_le_bytes());
    archive.extend_from_slice(&0u16.to_le_bytes());
    archive.extend_from_slice(&entry_count.to_le_bytes());
    archive.extend_from_slice(&entry_count.to_le_bytes());
    archive.extend_from_slice(&central_dir_size.to_le_bytes());
    archive.extend_from_slice(&central_dir_offset.to_le_bytes());
    archive.extend_from_slice(&0u16.to_le_bytes());

    Ok(archive)
}

pub(crate) fn read_dawproject_zip(
    bytes: &[u8],
    limits: &SecurityLimits,
) -> Result<BTreeMap<String, Vec<u8>>, InterchangeError> {
    limits.validate()?;
    if bytes.len() > limits.max_archive_bytes {
        return Err(InterchangeError::ArchiveTooLarge {
            actual: bytes.len(),
            limit: limits.max_archive_bytes,
        });
    }
    if bytes.len() < 22 {
        return Err(InterchangeError::InvalidArchiveFormat {
            reason: "归档长度小于最小 ZIP 尾记录长度".to_owned(),
        });
    }

    let eocd_pos = find_eocd(bytes).ok_or_else(|| InterchangeError::InvalidArchiveFormat {
        reason: "未找到合法的 ZIP 中央目录结束记录".to_owned(),
    })?;

    let entry_count = usize::from(read_u16_le(bytes, eocd_pos + 10)?);
    if entry_count > limits.max_archive_entries {
        return Err(InterchangeError::TooManyArchiveEntries {
            actual: entry_count,
            limit: limits.max_archive_entries,
        });
    }

    let central_dir_size = usize::try_from(read_u32_le(bytes, eocd_pos + 12)?).map_err(|_| {
        InterchangeError::InvalidArchiveFormat {
            reason: "中央目录长度无效".to_owned(),
        }
    })?;
    let central_dir_offset = usize::try_from(read_u32_le(bytes, eocd_pos + 16)?).map_err(|_| {
        InterchangeError::InvalidArchiveFormat {
            reason: "中央目录偏移量无效".to_owned(),
        }
    })?;
    let central_dir_end = central_dir_offset
        .checked_add(central_dir_size)
        .ok_or_else(|| InterchangeError::InvalidArchiveFormat {
            reason: "中央目录范围溢出".to_owned(),
        })?;
    if central_dir_end > eocd_pos {
        return Err(InterchangeError::InvalidArchiveFormat {
            reason: "中央目录超出归档边界".to_owned(),
        });
    }

    let mut entries = BTreeMap::new();
    let mut cursor = central_dir_offset;
    let mut total_unpacked = 0usize;

    for _ in 0..entry_count {
        if cursor + 46 > central_dir_end {
            return Err(InterchangeError::InvalidArchiveFormat {
                reason: "中央目录条目被截断".to_owned(),
            });
        }
        let sig = read_u32_le(bytes, cursor)?;
        if sig != ZIP_CENTRAL_DIR_HEADER_SIG {
            return Err(InterchangeError::InvalidArchiveFormat {
                reason: "中央目录条目标识符无效".to_owned(),
            });
        }

        let method = read_u16_le(bytes, cursor + 10)?;
        let expected_crc = read_u32_le(bytes, cursor + 16)?;
        let compressed_size = usize::try_from(read_u32_le(bytes, cursor + 20)?).map_err(|_| {
            InterchangeError::InvalidArchiveFormat {
                reason: "条目压缩体积无效".to_owned(),
            }
        })?;
        let uncompressed_size =
            usize::try_from(read_u32_le(bytes, cursor + 24)?).map_err(|_| {
                InterchangeError::InvalidArchiveFormat {
                    reason: "条目解压体积无效".to_owned(),
                }
            })?;
        let name_len = usize::from(read_u16_le(bytes, cursor + 28)?);
        let extra_len = usize::from(read_u16_le(bytes, cursor + 30)?);
        let comment_len = usize::from(read_u16_le(bytes, cursor + 32)?);
        let local_header_offset =
            usize::try_from(read_u32_le(bytes, cursor + 42)?).map_err(|_| {
                InterchangeError::InvalidArchiveFormat {
                    reason: "本地文件头偏移量无效".to_owned(),
                }
            })?;

        let name_start = cursor + 46;
        let name_end = name_start.checked_add(name_len).ok_or_else(|| {
            InterchangeError::InvalidArchiveFormat {
                reason: "条目名长度溢出".to_owned(),
            }
        })?;
        let next_cursor = name_end
            .checked_add(extra_len)
            .and_then(|v| v.checked_add(comment_len))
            .ok_or_else(|| InterchangeError::InvalidArchiveFormat {
                reason: "中央目录条目偏移溢出".to_owned(),
            })?;
        if next_cursor > central_dir_end {
            return Err(InterchangeError::InvalidArchiveFormat {
                reason: "条目元数据超出中央目录边界".to_owned(),
            });
        }

        let name = std::str::from_utf8(&bytes[name_start..name_end])
            .map_err(|_| InterchangeError::InvalidArchiveFormat {
                reason: "归档条目名不是合法 UTF-8".to_owned(),
            })?
            .to_owned();
        validate_archive_entry_path(&name)?;

        if uncompressed_size > limits.max_entry_bytes {
            return Err(InterchangeError::EntryTooLarge {
                entry: name,
                actual: uncompressed_size,
                limit: limits.max_entry_bytes,
            });
        }
        if compressed_size > limits.max_entry_bytes {
            return Err(InterchangeError::EntryTooLarge {
                entry: name,
                actual: compressed_size,
                limit: limits.max_entry_bytes,
            });
        }
        total_unpacked = total_unpacked.checked_add(uncompressed_size).ok_or(
            InterchangeError::ArchiveTooLarge {
                actual: usize::MAX,
                limit: limits.max_archive_bytes,
            },
        )?;
        if total_unpacked > limits.max_archive_bytes {
            return Err(InterchangeError::ArchiveTooLarge {
                actual: total_unpacked,
                limit: limits.max_archive_bytes,
            });
        }

        if method != ZIP_METHOD_STORE {
            return Err(InterchangeError::UnsupportedCompressionMethod {
                entry: name,
                method,
            });
        }
        if compressed_size != uncompressed_size {
            return Err(InterchangeError::InvalidArchiveFormat {
                reason: format!("未压缩条目「{name}」体积声明不一致"),
            });
        }

        let data = extract_local_entry(bytes, local_header_offset, compressed_size, &name)?;
        let actual_crc = crc32_ieee(data);
        if actual_crc != expected_crc {
            return Err(InterchangeError::ArchiveCrcMismatch {
                entry: name,
                expected: expected_crc,
                actual: actual_crc,
            });
        }
        entries.insert(name, data.to_vec());
        cursor = next_cursor;
    }

    Ok(entries)
}

fn find_eocd(bytes: &[u8]) -> Option<usize> {
    let min_pos = bytes.len().saturating_sub(22 + usize::from(u16::MAX));
    let mut pos = bytes.len() - 22;
    loop {
        if let Ok(sig) = read_u32_le(bytes, pos)
            && sig == ZIP_EOCD_SIG
        {
            let comment_len = usize::from(read_u16_le(bytes, pos + 20).ok()?);
            if pos + 22 + comment_len == bytes.len() {
                return Some(pos);
            }
        }
        if pos == min_pos {
            return None;
        }
        pos -= 1;
    }
}

fn extract_local_entry<'a>(
    bytes: &'a [u8],
    local_offset: usize,
    data_size: usize,
    entry_name: &str,
) -> Result<&'a [u8], InterchangeError> {
    let header_end =
        local_offset
            .checked_add(30)
            .ok_or_else(|| InterchangeError::InvalidArchiveFormat {
                reason: format!("条目「{entry_name}」本地头偏移溢出"),
            })?;
    if header_end > bytes.len() {
        return Err(InterchangeError::InvalidArchiveFormat {
            reason: format!("条目「{entry_name}」本地文件头超出归档边界"),
        });
    }
    let sig = read_u32_le(bytes, local_offset)?;
    if sig != ZIP_LOCAL_FILE_HEADER_SIG {
        return Err(InterchangeError::InvalidArchiveFormat {
            reason: format!("条目「{entry_name}」本地文件头标识符无效"),
        });
    }
    let name_len = usize::from(read_u16_le(bytes, local_offset + 26)?);
    let extra_len = usize::from(read_u16_le(bytes, local_offset + 28)?);
    let data_start = header_end
        .checked_add(name_len)
        .and_then(|v| v.checked_add(extra_len))
        .ok_or_else(|| InterchangeError::InvalidArchiveFormat {
            reason: format!("条目「{entry_name}」数据起始偏移溢出"),
        })?;
    let data_end = data_start.checked_add(data_size).ok_or_else(|| {
        InterchangeError::InvalidArchiveFormat {
            reason: format!("条目「{entry_name}」数据结束偏移溢出"),
        }
    })?;
    if data_end > bytes.len() {
        return Err(InterchangeError::InvalidArchiveFormat {
            reason: format!("条目「{entry_name}」数据区被截断"),
        });
    }
    Ok(&bytes[data_start..data_end])
}

fn read_u16_le(bytes: &[u8], offset: usize) -> Result<u16, InterchangeError> {
    let end = offset
        .checked_add(2)
        .ok_or_else(|| InterchangeError::InvalidArchiveFormat {
            reason: "读取 u16 偏移溢出".to_owned(),
        })?;
    let slice = bytes
        .get(offset..end)
        .ok_or_else(|| InterchangeError::InvalidArchiveFormat {
            reason: "归档数据被截断".to_owned(),
        })?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Result<u32, InterchangeError> {
    let end = offset
        .checked_add(4)
        .ok_or_else(|| InterchangeError::InvalidArchiveFormat {
            reason: "读取 u32 偏移溢出".to_owned(),
        })?;
    let slice = bytes
        .get(offset..end)
        .ok_or_else(|| InterchangeError::InvalidArchiveFormat {
            reason: "归档数据被截断".to_owned(),
        })?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

pub(crate) fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}
