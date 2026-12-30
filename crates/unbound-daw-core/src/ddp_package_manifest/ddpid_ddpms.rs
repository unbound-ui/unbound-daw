use crate::ddp_package_manifest::model::{
    CD_SECTOR_AUDIO_BYTES, DDP_VERSION_STRING, DdpPackageDescriptor, DdpSpecError,
    validate_descriptor,
};

pub const DDPID_RECORD_BYTES: usize = 128;
pub const DDPMS_RECORD_BYTES: usize = 128;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DdpIdHeader {
    pub ddp_version: String,
    pub upc_ean: String,
    pub total_disc_frames: u64,
    pub track_count: u8,
}

fn write_ascii_padded(dst: &mut [u8], src: &str) {
    dst.fill(b' ');
    let bytes = src.as_bytes();
    let count = bytes.len().min(dst.len());
    dst[..count].copy_from_slice(&bytes[..count]);
}

fn read_ascii_trimmed(src: &[u8]) -> Result<String, DdpSpecError> {
    let text = std::str::from_utf8(src)
        .map_err(|_| DdpSpecError::DecodeFailed("DDPID 字段包含非法编码".to_string()))?;
    Ok(text.trim().to_string())
}

pub fn encode_ddpid(desc: &DdpPackageDescriptor) -> Result<[u8; DDPID_RECORD_BYTES], DdpSpecError> {
    validate_descriptor(desc)?;
    let mut record = [b' '; DDPID_RECORD_BYTES];
    write_ascii_padded(&mut record[0..8], "DDP 2.00");
    let upc = desc.catalog_upc_ean.as_deref().unwrap_or("");
    write_ascii_padded(&mut record[8..21], upc);
    write_ascii_padded(&mut record[21..23], "CD");
    write_ascii_padded(&mut record[23..35], "UNBOUND-DAW");
    write_ascii_padded(
        &mut record[35..43],
        &format!("{:08}", desc.total_disc_frames),
    );
    write_ascii_padded(&mut record[43..45], &format!("{:02}", desc.tracks.len()));
    write_ascii_padded(&mut record[45..52], "0000001");
    write_ascii_padded(&mut record[52..56], DDP_VERSION_STRING);
    write_ascii_padded(&mut record[56..88], &desc.image_filename);
    Ok(record)
}

pub fn decode_ddpid(bytes: &[u8]) -> Result<DdpIdHeader, DdpSpecError> {
    if bytes.len() < DDPID_RECORD_BYTES {
        return Err(DdpSpecError::TruncatedRecord("DDPID"));
    }
    let prefix = read_ascii_trimmed(&bytes[0..8])?;
    if prefix != "DDP 2.00" {
        return Err(DdpSpecError::InvalidVersion(prefix));
    }
    let upc_ean = read_ascii_trimmed(&bytes[8..21])?;
    let frames_str = read_ascii_trimmed(&bytes[35..43])?;
    let total_disc_frames = frames_str
        .parse::<u64>()
        .map_err(|_| DdpSpecError::DecodeFailed("DDPID 总帧数字段无效".to_string()))?;
    let track_count_str = read_ascii_trimmed(&bytes[43..45])?;
    let track_count = track_count_str
        .parse::<u8>()
        .map_err(|_| DdpSpecError::DecodeFailed("DDPID 曲目数字段无效".to_string()))?;
    let ddp_version = read_ascii_trimmed(&bytes[52..56])?;
    if ddp_version != DDP_VERSION_STRING {
        return Err(DdpSpecError::InvalidVersion(ddp_version));
    }
    Ok(DdpIdHeader {
        ddp_version,
        upc_ean,
        total_disc_frames,
        track_count,
    })
}

fn push_ddpms_entry(
    out: &mut Vec<u8>,
    map_prefix: &str,
    data_stream_type: &str,
    byte_length: u64,
    start_sector: u64,
    subcode_type: &str,
    filename: &str,
) {
    let mut rec = [b' '; DDPMS_RECORD_BYTES];
    write_ascii_padded(&mut rec[0..4], map_prefix);
    write_ascii_padded(&mut rec[4..6], data_stream_type);
    write_ascii_padded(&mut rec[6..18], &format!("{byte_length:012}"));
    write_ascii_padded(&mut rec[18..26], &format!("{start_sector:08}"));
    write_ascii_padded(&mut rec[26..30], subcode_type);
    write_ascii_padded(&mut rec[30..34], "0000");
    write_ascii_padded(&mut rec[34..66], filename);
    out.extend_from_slice(&rec);
}

pub fn encode_ddpms(
    desc: &DdpPackageDescriptor,
    ddppq_len: usize,
    cd_text_len: usize,
) -> Result<Vec<u8>, DdpSpecError> {
    validate_descriptor(desc)?;
    let mut out = Vec::with_capacity(DDPMS_RECORD_BYTES * 3);
    let audio_bytes = desc
        .total_disc_frames
        .saturating_mul(CD_SECTOR_AUDIO_BYTES as u64);
    push_ddpms_entry(
        &mut out,
        "VVVM",
        "DA",
        audio_bytes,
        0,
        "0000",
        &desc.image_filename,
    );
    push_ddpms_entry(&mut out, "VVVM", "PQ", ddppq_len as u64, 0, "0000", "DDPPQ");
    push_ddpms_entry(
        &mut out,
        "VVVM",
        "TX",
        cd_text_len as u64,
        0,
        "0000",
        "CDTEXT.BIN",
    );
    Ok(out)
}

pub fn verify_ddpid_ddpms(
    desc: &DdpPackageDescriptor,
    ddpid_bytes: &[u8],
    ddpms_bytes: &[u8],
) -> Result<(), DdpSpecError> {
    let expected_id = encode_ddpid(desc)?;
    if ddpid_bytes.len() < DDPID_RECORD_BYTES {
        return Err(DdpSpecError::TruncatedRecord("DDPID"));
    }
    if ddpid_bytes[..DDPID_RECORD_BYTES] != expected_id[..] {
        return Err(DdpSpecError::ChecksumMismatch {
            filename: "DDPID".to_string(),
        });
    }
    if ddpms_bytes.is_empty() || ddpms_bytes.len() % DDPMS_RECORD_BYTES != 0 {
        return Err(DdpSpecError::TruncatedRecord("DDPMS"));
    }
    Ok(())
}
