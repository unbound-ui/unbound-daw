use super::*;

fn make_box(fourcc: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let total = (payload.len() + 8) as u32;
    let mut out = Vec::with_capacity(total as usize);
    out.extend_from_slice(&total.to_be_bytes());
    out.extend_from_slice(fourcc);
    out.extend_from_slice(payload);
    out
}

fn make_fullbox(fourcc: &[u8; 4], version: u8, flags: [u8; 3], body: &[u8]) -> Vec<u8> {
    let mut payload = Vec::with_capacity(4 + body.len());
    payload.push(version);
    payload.extend_from_slice(&flags);
    payload.extend_from_slice(body);
    make_box(fourcc, &payload)
}

fn make_alac_config(frame_length: u32, bit_depth: u8, channels: u8, sample_rate: u32) -> Vec<u8> {
    let mut cfg = Vec::with_capacity(24);
    cfg.extend_from_slice(&frame_length.to_be_bytes());
    cfg.push(0);
    cfg.push(bit_depth);
    cfg.push(40);
    cfg.push(10);
    cfg.push(14);
    cfg.push(channels);
    cfg.extend_from_slice(&255u16.to_be_bytes());
    cfg.extend_from_slice(&4096u32.to_be_bytes());
    cfg.extend_from_slice(&900_000u32.to_be_bytes());
    cfg.extend_from_slice(&sample_rate.to_be_bytes());
    cfg
}

fn build_valid_m4a(sample_sizes: &[u32]) -> Vec<u8> {
    let mut ftyp_payload = Vec::new();
    ftyp_payload.extend_from_slice(b"M4A ");
    ftyp_payload.extend_from_slice(&0u32.to_be_bytes());
    ftyp_payload.extend_from_slice(b"M4A ");
    ftyp_payload.extend_from_slice(b"mp42");
    ftyp_payload.extend_from_slice(b"isom");
    let ftyp = make_box(b"ftyp", &ftyp_payload);

    let mut mdat_payload = Vec::new();
    for (i, &sz) in sample_sizes.iter().enumerate() {
        mdat_payload.resize(mdat_payload.len() + sz as usize, (i as u8).wrapping_add(1));
    }
    let mdat = make_box(b"mdat", &mdat_payload);
    let first_chunk_offset = (ftyp.len() + 8) as u32;

    let alac_cfg = make_alac_config(4096, 24, 2, 48_000);
    let alac_inner = make_fullbox(b"alac", 0, [0, 0, 0], &alac_cfg);
    let mut sample_entry = vec![0u8; 28];
    sample_entry.extend_from_slice(&alac_inner);
    let alac_entry = make_box(b"alac", &sample_entry);
    let mut stsd_body = Vec::new();
    stsd_body.extend_from_slice(&1u32.to_be_bytes());
    stsd_body.extend_from_slice(&alac_entry);
    let stsd = make_fullbox(b"stsd", 0, [0, 0, 0], &stsd_body);

    let mut stsz_body = Vec::new();
    stsz_body.extend_from_slice(&0u32.to_be_bytes());
    stsz_body.extend_from_slice(&(sample_sizes.len() as u32).to_be_bytes());
    for &sz in sample_sizes {
        stsz_body.extend_from_slice(&sz.to_be_bytes());
    }
    let stsz = make_fullbox(b"stsz", 0, [0, 0, 0], &stsz_body);

    let mut stsc_body = Vec::new();
    stsc_body.extend_from_slice(&1u32.to_be_bytes());
    stsc_body.extend_from_slice(&1u32.to_be_bytes());
    stsc_body.extend_from_slice(&(sample_sizes.len() as u32).to_be_bytes());
    stsc_body.extend_from_slice(&1u32.to_be_bytes());
    let stsc = make_fullbox(b"stsc", 0, [0, 0, 0], &stsc_body);

    let mut stco_body = Vec::new();
    stco_body.extend_from_slice(&1u32.to_be_bytes());
    stco_body.extend_from_slice(&first_chunk_offset.to_be_bytes());
    let stco = make_fullbox(b"stco", 0, [0, 0, 0], &stco_body);

    let mut stbl_payload = Vec::new();
    stbl_payload.extend_from_slice(&stsd);
    stbl_payload.extend_from_slice(&stsz);
    stbl_payload.extend_from_slice(&stsc);
    stbl_payload.extend_from_slice(&stco);
    let stbl = make_box(b"stbl", &stbl_payload);
    let minf = make_box(b"minf", &stbl);
    let mdia = make_box(b"mdia", &minf);
    let trak = make_box(b"trak", &mdia);
    let moov = make_box(b"moov", &trak);

    let mut file = Vec::new();
    file.extend_from_slice(&ftyp);
    file.extend_from_slice(&mdat);
    file.extend_from_slice(&moov);
    file
}

#[test]
fn valid_m4a_container_parses_and_validates() {
    let data = build_valid_m4a(&[120, 240, 180]);
    let policy = ValidationPolicy::default();
    let report = parse_alac_mp4_container(&data, &policy);
    assert!(report.is_ok());
    let Ok(report) = report else {
        return;
    };
    assert_eq!(report.tracks.len(), 1);
    let track = &report.tracks[0];
    assert_eq!(track.magic_cookie.frame_length, 4096);
    assert_eq!(track.magic_cookie.bit_depth, 24);
    assert_eq!(track.magic_cookie.channels, 2);
    assert_eq!(track.magic_cookie.sample_rate, 48_000);
    assert_eq!(track.sample_count, 3);
    assert_eq!(track.total_sample_bytes, 540);
    assert_eq!(track.min_sample_size, 120);
    assert_eq!(track.max_sample_size, 240);
    assert_eq!(track.estimated_duration_samples, 3 * 4096);
    assert_eq!(report.validated_spans.len(), 3);
    assert!(report.seen_required_boxes.contains("ftyp"));
    assert!(report.seen_required_boxes.contains("moov"));
    assert!(report.seen_required_boxes.contains("stsz"));
    assert!(report.seen_required_boxes.contains("stco"));
    assert!(report.seen_required_boxes.contains("alac"));
}

#[test]
fn extended_64bit_box_header_parses_properly() {
    let mut buf = Vec::new();
    buf.extend_from_slice(&1u32.to_be_bytes());
    buf.extend_from_slice(b"mdat");
    buf.extend_from_slice(&20u64.to_be_bytes());
    buf.extend_from_slice(&[0xAA, 0xBB, 0xCC, 0xDD]);
    let header = parse_box_header(&buf, 0, buf.len());
    assert!(header.is_ok());
    let Ok(header) = header else {
        return;
    };
    assert_eq!(header.header_size, 16);
    assert_eq!(header.total_size, 20);
    assert_eq!(header.payload_size, 4);
    assert_eq!(header.end_offset, 20);
}

#[test]
fn invalid_alac_magic_cookie_reports_chinese_error() {
    let bad_depth = make_alac_config(4096, 12, 2, 44_100);
    let err = parse_alac_magic_cookie(&bad_depth);
    assert!(matches!(
        err,
        Err(AlacSpecError::InvalidAlacBitDepth { bit_depth: 12 })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("位深"));
    }

    let bad_ch = make_alac_config(4096, 16, 0, 44_100);
    assert!(matches!(
        parse_alac_magic_cookie(&bad_ch),
        Err(AlacSpecError::InvalidAlacChannels { channels: 0 })
    ));

    let bad_sr = make_alac_config(4096, 16, 2, 4_000);
    assert!(matches!(
        parse_alac_magic_cookie(&bad_sr),
        Err(AlacSpecError::InvalidAlacSampleRate { sample_rate: 4_000 })
    ));
}

#[test]
fn stsz_default_size_and_zero_byte_rejection() {
    let policy = ValidationPolicy::default();
    let mut fixed = vec![0u8; 12];
    fixed[4..8].copy_from_slice(&256u32.to_be_bytes());
    fixed[8..12].copy_from_slice(&4u32.to_be_bytes());
    let tbl = parse_stsz(&fixed, &policy);
    assert!(tbl.is_ok());
    let Ok(tbl) = tbl else {
        return;
    };
    assert_eq!(tbl.sample_size_at(0), Some(256));
    assert_eq!(tbl.sample_size_at(3), Some(256));
    assert_eq!(tbl.sample_size_at(4), None);
    assert_eq!(tbl.total_bytes(), Ok(1024));

    let mut zero_sample = vec![0u8; 16];
    zero_sample[8..12].copy_from_slice(&1u32.to_be_bytes());
    zero_sample[12..16].copy_from_slice(&0u32.to_be_bytes());
    assert!(matches!(
        parse_stsz(&zero_sample, &policy),
        Err(AlacSpecError::StszSampleZeroSize { sample_index: 0 })
    ));
}

#[test]
fn stco_non_monotonic_and_co64_support() {
    let policy = ValidationPolicy::default();
    let mut bad_stco = vec![0u8; 16];
    bad_stco[4..8].copy_from_slice(&2u32.to_be_bytes());
    bad_stco[8..12].copy_from_slice(&500u32.to_be_bytes());
    bad_stco[12..16].copy_from_slice(&400u32.to_be_bytes());
    assert!(matches!(
        parse_stco(&bad_stco, &policy),
        Err(AlacSpecError::StcoNonMonotonicOffset { chunk_index: 1, .. })
    ));

    let mut good_co64 = vec![0u8; 24];
    good_co64[4..8].copy_from_slice(&2u32.to_be_bytes());
    good_co64[8..16].copy_from_slice(&1024u64.to_be_bytes());
    good_co64[16..24].copy_from_slice(&2048u64.to_be_bytes());
    let parsed = parse_co64(&good_co64, &policy);
    assert!(parsed.is_ok());
    let Ok(parsed) = parsed else {
        return;
    };
    assert!(parsed.is_co64);
    assert_eq!(parsed.offsets, vec![1024, 2048]);
}

#[test]
fn sample_boundary_rejects_outside_mdat_and_overlap() {
    let policy = ValidationPolicy::default();
    let stsz = StszTable {
        default_sample_size: 0,
        sample_count: 2,
        sizes: vec![100, 100],
    };
    let stsc = StscTable {
        entries: vec![StscEntry {
            first_chunk: 1,
            samples_per_chunk: 1,
            sample_description_index: 1,
        }],
    };
    let outside = StcoTable {
        is_co64: false,
        entry_count: 2,
        offsets: vec![10, 200],
    };
    assert!(matches!(
        resolve_and_validate_sample_spans(&stsz, &outside, &stsc, 500, &[(100, 400)], &policy),
        Err(AlacSpecError::SampleOutsideMdat {
            sample_index: 0,
            ..
        })
    ));

    let overlap = StcoTable {
        is_co64: false,
        entry_count: 2,
        offsets: vec![100, 150],
    };
    assert!(matches!(
        resolve_and_validate_sample_spans(&stsz, &overlap, &stsc, 500, &[(100, 400)], &policy),
        Err(AlacSpecError::SampleChunkOverlap { .. })
    ));
}

#[test]
fn missing_ftyp_and_invalid_brand_fail_validation() {
    let mut bad_brand = Vec::new();
    bad_brand.extend_from_slice(b"avi ");
    bad_brand.extend_from_slice(&0u32.to_be_bytes());
    assert!(matches!(
        parse_ftyp(&bad_brand),
        Err(AlacSpecError::InvalidFtypBrand { .. })
    ));

    let policy = ValidationPolicy::default();
    let moov_only = make_box(b"moov", &[]);
    assert!(matches!(
        parse_alac_mp4_container(&moov_only, &policy),
        Err(AlacSpecError::MissingRequiredBox { box_type }) if box_type == "ftyp"
    ));
}
