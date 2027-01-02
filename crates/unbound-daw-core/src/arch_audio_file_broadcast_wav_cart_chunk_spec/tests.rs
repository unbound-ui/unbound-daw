use super::{
    BroadcastScheduleWindow, CartCategory, CartChunk, CartChunkError, CartDate, CartDateField,
    CartDecodePolicy, CartEncodePolicy, CartPostTimer, CartTagText, CartTextField, CartTime,
    CartTimeField, CartValidationContext, CartVersion, LevelReference, PostTimerUsage,
    build_minimal_wav_container, cart_fixed_header_size, cart_post_timer_capacity,
    cart_reserved_field_size, cart_spec_schema_id, cart_url_field_size, decode_cart_payload,
    decode_riff_cart_chunk, encode_cart_payload, encode_riff_cart_chunk,
    export_cart_audit_manifest, extract_cart_from_wav, project_cart_timeline, scan_wav_riff_chunks,
    strip_cart_from_wav, upsert_cart_in_wav, verify_cart_audit_manifest,
};

fn build_sample_broadcast_chunk() -> CartChunk {
    let mut chunk = CartChunk::new("Morning Drive Theme", "CUT-2027-0318");
    chunk.artist = String::from("Unbound Broadcast Ensemble");
    chunk.client_id = String::from("CLIENT-FM98");
    chunk.category = CartCategory::Music;
    chunk.classification = String::from("A-ROTATION");
    chunk.out_cue = String::from("Fade on final snare hit");
    chunk.schedule = BroadcastScheduleWindow {
        start_date: Some(CartDate {
            year: 2027,
            month: 1,
            day: 1,
        }),
        start_time: Some(CartTime {
            hour: 6,
            minute: 0,
            second: 0,
        }),
        end_date: Some(CartDate {
            year: 2027,
            month: 12,
            day: 31,
        }),
        end_time: Some(CartTime {
            hour: 23,
            minute: 59,
            second: 59,
        }),
    };
    chunk.user_def = String::from("STUDIO-A-MASTER");
    chunk.level_reference = match LevelReference::from_pcm_bit_depth(16) {
        Ok(v) => v,
        Err(err) => panic!("构造 16 位参考电平失败: {}", err),
    };
    chunk.post_timers = vec![
        CartPostTimer::new(PostTimerUsage::AudStart, 0),
        CartPostTimer::new(PostTimerUsage::IntStart, 0),
        CartPostTimer::new(PostTimerUsage::IntEnd, 480_000),
        CartPostTimer::new(PostTimerUsage::SegStart, 8_160_000),
        CartPostTimer::new(PostTimerUsage::SegEnd, 8_400_000),
        CartPostTimer::new(PostTimerUsage::AudEnd, 8_640_000),
    ];
    chunk.url = concat!("https:", "/", "/", "broadcast.unbound.example/cuts/0318").to_owned();
    let mut tags = CartTagText::new();
    assert!(tags.insert_kv("ISRC", "CNUBD2700318").is_ok());
    assert!(tags.insert_kv("LOUDNESS_LUFS", "-23.0").is_ok());
    assert!(tags.push_extra_line("TRAFFIC_APPROVED").is_ok());
    chunk.tag_text = tags;
    chunk
}

#[test]
fn test_aes46_fixed_layout_constants_and_strict_roundtrip() {
    assert_eq!(cart_fixed_header_size(), 2048);
    assert_eq!(cart_post_timer_capacity(), 8);
    assert_eq!(cart_url_field_size(), 1024);
    assert_eq!(cart_reserved_field_size(), 276);
    assert_eq!(cart_spec_schema_id(), "ARCH_BROADCAST_WAV_CART_SPEC_V1");

    let original = build_sample_broadcast_chunk();
    let ctx = CartValidationContext {
        sample_rate_hz: Some(48_000),
        total_audio_samples: Some(8_640_000),
        pcm_bit_depth: Some(16),
    };
    let payload = match encode_cart_payload(&original, CartEncodePolicy::aes46_strict(), ctx) {
        Ok(bytes) => bytes,
        Err(err) => panic!("严格编码 Cart 负载失败: {}", err),
    };
    assert!(payload.len() > 2048);
    assert_eq!(&payload[0..4], b"0101");
    assert_eq!(&payload[452..462], b"2027-01-01");
    assert_eq!(&payload[462..470], b"06:00:00");
    assert_eq!(&payload[470..480], b"2027-12-31");
    assert_eq!(&payload[480..488], b"23:59:59");
    assert_eq!(
        u32::from_le_bytes([payload[680], payload[681], payload[682], payload[683]]),
        32768
    );
    assert!(payload[748..1024].iter().all(|&b| b == 0));

    let decoded = match decode_cart_payload(&payload, CartDecodePolicy::strict(), ctx) {
        Ok(parsed) => parsed,
        Err(err) => panic!("严格解码 Cart 负载失败: {}", err),
    };
    assert_eq!(decoded, original);

    let riff_chunk = match encode_riff_cart_chunk(&original, CartEncodePolicy::aes46_strict(), ctx)
    {
        Ok(bytes) => bytes,
        Err(err) => panic!("封装 RIFF Cart 块失败: {}", err),
    };
    assert_eq!(&riff_chunk[0..4], b"cart");
    assert_eq!(riff_chunk.len() % 2, 0);

    let decoded_riff = match decode_riff_cart_chunk(&riff_chunk, CartDecodePolicy::strict(), ctx) {
        Ok(parsed) => parsed,
        Err(err) => panic!("解码 RIFF Cart 块失败: {}", err),
    };
    assert_eq!(decoded_riff, original);
}

#[test]
fn test_broadcast_compatible_mode_handles_slash_dates_space_padding_and_reserved() {
    let original = build_sample_broadcast_chunk();
    let mut payload = match encode_cart_payload(
        &original,
        CartEncodePolicy::space_padded_legacy(),
        CartValidationContext::default(),
    ) {
        Ok(bytes) => bytes,
        Err(err) => panic!("空格填充编码失败: {}", err),
    };
    payload[452..462].copy_from_slice(b"2027/01/01");
    payload[470..480].copy_from_slice(b"2027/12/31");
    payload[750] = 0x5A;
    payload[751] = 0xA5;

    let strict_err = decode_cart_payload(
        &payload,
        CartDecodePolicy::strict(),
        CartValidationContext::default(),
    );
    assert!(matches!(
        strict_err,
        Err(CartChunkError::InvalidDateFormat {
            field: CartDateField::StartDate,
            ..
        })
    ));

    let compat = match decode_cart_payload(
        &payload,
        CartDecodePolicy::broadcast_compatible(),
        CartValidationContext::default(),
    ) {
        Ok(parsed) => parsed,
        Err(err) => panic!("兼容模式解码失败: {}", err),
    };
    assert_eq!(compat.title, "Morning Drive Theme");
    assert_eq!(compat.reserved_non_zero_count, 2);
    assert_eq!(
        compat.schedule.start_date,
        Some(CartDate {
            year: 2027,
            month: 1,
            day: 1
        })
    );
}

#[test]
fn test_date_time_calendar_and_schedule_window_validation() {
    assert!(CartDate::new(2024, 2, 29, CartDateField::StartDate).is_ok());
    assert!(matches!(
        CartDate::new(2025, 2, 29, CartDateField::StartDate),
        Err(CartChunkError::InvalidDateCalendar {
            year: 2025,
            month: 2,
            day: 29,
            ..
        })
    ));
    assert!(matches!(
        CartTime::new(24, 0, 0, CartTimeField::EndTime),
        Err(CartChunkError::InvalidTimeRange { hour: 24, .. })
    ));

    let inverted = BroadcastScheduleWindow {
        start_date: Some(CartDate {
            year: 2027,
            month: 5,
            day: 10,
        }),
        start_time: Some(CartTime {
            hour: 12,
            minute: 0,
            second: 0,
        }),
        end_date: Some(CartDate {
            year: 2027,
            month: 5,
            day: 10,
        }),
        end_time: Some(CartTime {
            hour: 11,
            minute: 59,
            second: 59,
        }),
    };
    assert!(matches!(
        inverted.validate(),
        Err(CartChunkError::ScheduleWindowInverted { .. })
    ));

    let active_window = BroadcastScheduleWindow {
        start_date: Some(CartDate {
            year: 2027,
            month: 1,
            day: 1,
        }),
        start_time: Some(CartTime::midnight()),
        end_date: Some(CartDate::open_ended_max()),
        end_time: Some(CartTime::end_of_day()),
    };
    assert!(active_window.is_open_ended());
    assert!(active_window.is_active_at(
        CartDate {
            year: 2027,
            month: 6,
            day: 15
        },
        CartTime {
            hour: 14,
            minute: 30,
            second: 0
        }
    ));
    assert!(!active_window.is_active_at(
        CartDate {
            year: 2026,
            month: 12,
            day: 31
        },
        CartTime::end_of_day()
    ));
}

#[test]
fn test_post_timers_validation_and_daw_timeline_projection() {
    let chunk = build_sample_broadcast_chunk();
    let projection = match project_cart_timeline(&chunk, 48_000) {
        Ok(p) => p,
        Err(err) => panic!("时间轴投影失败: {}", err),
    };
    assert_eq!(projection.sample_rate_hz, 48_000);
    assert_eq!(projection.markers.len(), 6);
    assert_eq!(projection.spans.len(), 3);
    assert!(projection.has_segue_cue);
    assert!(projection.has_intro_cue);

    let intro_span = projection
        .spans
        .iter()
        .find(|s| s.start_usage == PostTimerUsage::IntStart);
    assert!(intro_span.is_some());
    if let Some(span) = intro_span {
        assert_eq!(span.duration_samples, 480_000);
        assert_eq!(span.duration_ms, 10_000);
    }

    let ms_timer = match CartPostTimer::from_milliseconds(PostTimerUsage::Seg, 5_500, 48_000) {
        Ok(t) => t,
        Err(err) => panic!("毫秒转换定时器失败: {}", err),
    };
    assert_eq!(ms_timer.sample_offset, 264_000);
    assert_eq!(ms_timer.to_milliseconds(48_000), Ok(5_500));

    let mut bad_chunk = build_sample_broadcast_chunk();
    bad_chunk.post_timers = vec![
        CartPostTimer::new(PostTimerUsage::SegStart, 500_000),
        CartPostTimer::new(PostTimerUsage::SegEnd, 400_000),
    ];
    let err = encode_cart_payload(
        &bad_chunk,
        CartEncodePolicy::aes46_strict(),
        CartValidationContext::default(),
    );
    assert!(matches!(err, Err(CartChunkError::TimerPairInverted { .. })));

    let mut dup_chunk = build_sample_broadcast_chunk();
    dup_chunk.post_timers = vec![
        CartPostTimer::new(PostTimerUsage::Seg, 1000),
        CartPostTimer::new(PostTimerUsage::Seg, 2000),
    ];
    let dup_err = encode_cart_payload(
        &dup_chunk,
        CartEncodePolicy::aes46_strict(),
        CartValidationContext::default(),
    );
    assert!(matches!(
        dup_err,
        Err(CartChunkError::DuplicateTimerUsage { .. })
    ));
}

#[test]
fn test_wav_container_upsert_extract_and_strip_roundtrip() {
    let pcm = vec![0x11u8, 0x22, 0x33, 0x44, 0x55];
    let wav = match build_minimal_wav_container(48_000, 2, 16, &pcm) {
        Ok(bytes) => bytes,
        Err(err) => panic!("构造最小 WAV 容器失败: {}", err),
    };
    assert!(matches!(
        extract_cart_from_wav(
            &wav,
            CartDecodePolicy::strict(),
            CartValidationContext::default()
        ),
        Err(CartChunkError::CartChunkNotFound)
    ));

    let chunk_v1 = build_sample_broadcast_chunk();
    let wav_with_cart = match upsert_cart_in_wav(
        &wav,
        &chunk_v1,
        CartEncodePolicy::aes46_strict(),
        CartValidationContext::default(),
    ) {
        Ok(bytes) => bytes,
        Err(err) => panic!("写入 Cart 块到 WAV 失败: {}", err),
    };
    let extracted_v1 = match extract_cart_from_wav(
        &wav_with_cart,
        CartDecodePolicy::strict(),
        CartValidationContext::default(),
    ) {
        Ok(parsed) => parsed,
        Err(err) => panic!("从 WAV 提取 Cart 块失败: {}", err),
    };
    assert_eq!(extracted_v1, chunk_v1);

    let mut chunk_v2 = chunk_v1.clone();
    chunk_v2.title = String::from("Evening News Bumper");
    chunk_v2.category = CartCategory::News;
    let wav_updated = match upsert_cart_in_wav(
        &wav_with_cart,
        &chunk_v2,
        CartEncodePolicy::aes46_strict(),
        CartValidationContext::default(),
    ) {
        Ok(bytes) => bytes,
        Err(err) => panic!("更新 WAV 中的 Cart 块失败: {}", err),
    };
    let spans = match scan_wav_riff_chunks(&wav_updated) {
        Ok(s) => s,
        Err(err) => panic!("扫描 RIFF 子块失败: {}", err),
    };
    let cart_count = spans.iter().filter(|s| s.fourcc == *b"cart").count();
    assert_eq!(cart_count, 1);

    let extracted_v2 = match extract_cart_from_wav(
        &wav_updated,
        CartDecodePolicy::strict(),
        CartValidationContext::default(),
    ) {
        Ok(parsed) => parsed,
        Err(err) => panic!("提取更新后的 Cart 块失败: {}", err),
    };
    assert_eq!(extracted_v2.title, "Evening News Bumper");
    assert_eq!(extracted_v2.category, CartCategory::News);

    let (stripped, removed) = match strip_cart_from_wav(&wav_updated) {
        Ok(pair) => pair,
        Err(err) => panic!("剥离 Cart 块失败: {}", err),
    };
    assert_eq!(removed, 1);
    assert!(matches!(
        extract_cart_from_wav(
            &stripped,
            CartDecodePolicy::strict(),
            CartValidationContext::default()
        ),
        Err(CartChunkError::CartChunkNotFound)
    ));
}

#[test]
fn test_error_boundaries_chinese_messages_and_audit_manifest() {
    let mut bad = build_sample_broadcast_chunk();
    bad.title = "A".repeat(65);
    let len_err = encode_cart_payload(
        &bad,
        CartEncodePolicy::aes46_strict(),
        CartValidationContext::default(),
    );
    assert!(matches!(
        len_err,
        Err(CartChunkError::FieldExceedsByteLimit {
            field: CartTextField::Title,
            actual: 65,
            limit: 64
        })
    ));
    if let Err(err) = len_err {
        let msg = err.to_string();
        assert!(msg.contains("字节长度超限"));
    }

    let mut bad_url = build_sample_broadcast_chunk();
    bad_url.url = String::from("not a valid url");
    let url_err = encode_cart_payload(
        &bad_url,
        CartEncodePolicy::aes46_strict(),
        CartValidationContext::default(),
    );
    assert!(matches!(
        url_err,
        Err(CartChunkError::InvalidUrlFormat { .. })
    ));

    assert!(CartVersion::parse_bytes(b"01A1").is_err());
    let ref_16 = match LevelReference::from_pcm_bit_depth(16) {
        Ok(v) => v,
        Err(err) => panic!("16 位参考电平创建失败: {}", err),
    };
    let headroom = match ref_16.headroom_db_relative_to_full_scale(16) {
        Ok(v) => v,
        Err(err) => panic!("计算满刻度余量失败: {}", err),
    };
    assert!(headroom.is_some());
    if let Some(db) = headroom {
        assert!(db.abs() < 1e-9);
    }

    let valid = build_sample_broadcast_chunk();
    let manifest = match export_cart_audit_manifest(
        &valid,
        CartEncodePolicy::aes46_strict(),
        CartValidationContext::default(),
    ) {
        Ok(m) => m,
        Err(err) => panic!("导出审计清单失败: {}", err),
    };
    assert_eq!(manifest.schema_id, "ARCH_BROADCAST_WAV_CART_SPEC_V1");
    assert_eq!(manifest.active_timer_count, 6);
    assert_eq!(manifest.tag_kv_count, 2);
    assert_eq!(manifest.tag_extra_line_count, 1);
    assert!(
        verify_cart_audit_manifest(
            &valid,
            &manifest,
            CartEncodePolicy::aes46_strict(),
            CartValidationContext::default()
        )
        .is_ok()
    );

    let mut tampered = valid.clone();
    tampered.cut_id = String::from("CUT-TAMPERED");
    let tamper_res = verify_cart_audit_manifest(
        &tampered,
        &manifest,
        CartEncodePolicy::aes46_strict(),
        CartValidationContext::default(),
    );
    assert!(matches!(
        tamper_res,
        Err(CartChunkError::ManifestIntegrityMismatch { .. })
    ));
}
