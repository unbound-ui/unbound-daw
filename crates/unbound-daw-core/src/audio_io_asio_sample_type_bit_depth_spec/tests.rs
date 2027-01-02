use super::{
    AsioBitAlignment, AsioByteOrder, AsioChannelFormatSpec, AsioFormatValidationError,
    AsioSampleEncoding, AsioSampleType, all_asio_sample_types, decode_sample_to_f64,
    encode_f64_to_sample, is_endian_swap_pair, sample_type_from_asio_code, spec_for_sample_type,
    validate_buffer_layout, validate_channel_spec, validate_float_buffer_finite,
    validate_int32_padding_words, validate_stream_channel_specs,
};

#[test]
fn test_all_asio_codes_roundtrip() -> Result<(), AsioFormatValidationError> {
    let all = all_asio_sample_types();
    assert_eq!(all.len(), 18);
    for st in all {
        let spec = spec_for_sample_type(st);
        let decoded = sample_type_from_asio_code(spec.asio_code)?;
        assert_eq!(decoded, st);
        assert_eq!(spec.container_bits, spec.valid_bits + spec.padding_bits);
        assert_eq!(usize::from(spec.container_bits / 8), spec.byte_stride);
    }
    let err = sample_type_from_asio_code(99);
    assert_eq!(
        err,
        Err(AsioFormatValidationError::UnknownAsioCode { code: 99 })
    );
    Ok(())
}

#[test]
fn test_endian_swap_pairs() {
    assert!(is_endian_swap_pair(
        AsioSampleType::Int16Lsb,
        AsioSampleType::Int16Msb
    ));
    assert!(is_endian_swap_pair(
        AsioSampleType::Int24Lsb,
        AsioSampleType::Int24Msb
    ));
    assert!(is_endian_swap_pair(
        AsioSampleType::Int32Lsb24,
        AsioSampleType::Int32Msb24
    ));
    assert!(is_endian_swap_pair(
        AsioSampleType::Float32Lsb,
        AsioSampleType::Float32Msb
    ));
    assert!(is_endian_swap_pair(
        AsioSampleType::Float64Lsb,
        AsioSampleType::Float64Msb
    ));
    assert!(!is_endian_swap_pair(
        AsioSampleType::Int32Lsb,
        AsioSampleType::Int32Lsb
    ));
    assert!(!is_endian_swap_pair(
        AsioSampleType::Int32Lsb,
        AsioSampleType::Float32Msb
    ));
}

#[test]
fn test_validate_channel_spec_ok_and_errors() -> Result<(), AsioFormatValidationError> {
    let ok_spec = AsioChannelFormatSpec {
        channel_index: 0,
        sample_type: AsioSampleType::Int32Lsb24,
        byte_order: AsioByteOrder::Lsb,
        container_bits: 32,
        valid_bits: 24,
        alignment: AsioBitAlignment::LsbAligned,
    };
    let resolved = validate_channel_spec(&ok_spec)?;
    assert_eq!(resolved.encoding, AsioSampleEncoding::SignedInt);
    assert_eq!(resolved.padding_bits, 8);

    let bad_endian = AsioChannelFormatSpec {
        byte_order: AsioByteOrder::Msb,
        ..ok_spec
    };
    assert!(matches!(
        validate_channel_spec(&bad_endian),
        Err(AsioFormatValidationError::ByteOrderMismatch { .. })
    ));

    let bad_container = AsioChannelFormatSpec {
        container_bits: 24,
        ..ok_spec
    };
    assert!(matches!(
        validate_channel_spec(&bad_container),
        Err(AsioFormatValidationError::ContainerWidthMismatch { .. })
    ));

    let bad_valid = AsioChannelFormatSpec {
        valid_bits: 32,
        ..ok_spec
    };
    assert!(matches!(
        validate_channel_spec(&bad_valid),
        Err(AsioFormatValidationError::ValidBitDepthInvalid { .. })
    ));

    let bad_align = AsioChannelFormatSpec {
        alignment: AsioBitAlignment::TightPacked,
        ..ok_spec
    };
    assert!(matches!(
        validate_channel_spec(&bad_align),
        Err(AsioFormatValidationError::AlignmentMismatch { .. })
    ));
    Ok(())
}

#[test]
fn test_buffer_layout_validation() -> Result<(), AsioFormatValidationError> {
    let req = validate_buffer_layout(AsioSampleType::Int24Lsb, 128, 2, 768)?;
    assert_eq!(req, 768);
    assert!(matches!(
        validate_buffer_layout(AsioSampleType::Int24Lsb, 128, 2, 769),
        Err(AsioFormatValidationError::BufferNotAligned { .. })
    ));
    assert!(matches!(
        validate_buffer_layout(AsioSampleType::Int24Lsb, 128, 2, 384),
        Err(AsioFormatValidationError::BufferTooShort { .. })
    ));
    assert!(matches!(
        validate_buffer_layout(AsioSampleType::Int32Lsb, 0, 2, 64),
        Err(AsioFormatValidationError::InvalidFrameCount { frames: 0 })
    ));
    assert!(matches!(
        validate_buffer_layout(AsioSampleType::Int32Lsb, 64, 0, 64),
        Err(AsioFormatValidationError::InvalidChannelCount { channels: 0 })
    ));
    Ok(())
}

#[test]
fn test_int32_padding_words_validation() -> Result<(), AsioFormatValidationError> {
    let mut good_buf = [0u8; 8];
    encode_f64_to_sample(AsioSampleType::Int32Lsb24, 0.5, &mut good_buf[0..4])?;
    encode_f64_to_sample(AsioSampleType::Int32Lsb24, -0.5, &mut good_buf[4..8])?;
    let count = validate_int32_padding_words(AsioSampleType::Int32Lsb24, &good_buf)?;
    assert_eq!(count, 2);

    let mut bad_buf = good_buf;
    bad_buf[7] = 0x01;
    assert!(matches!(
        validate_int32_padding_words(AsioSampleType::Int32Lsb24, &bad_buf),
        Err(AsioFormatValidationError::PaddingBitsNonZero {
            valid_bits: 24,
            sample_index: 1,
            ..
        })
    ));

    assert!(matches!(
        validate_int32_padding_words(AsioSampleType::Int32Lsb, &good_buf),
        Err(AsioFormatValidationError::UnsupportedPaddingCheck { .. })
    ));
    Ok(())
}

#[test]
fn test_float_buffer_finite_validation() -> Result<(), AsioFormatValidationError> {
    let mut buf32 = [0u8; 8];
    buf32[0..4].copy_from_slice(&0.25f32.to_le_bytes());
    buf32[4..8].copy_from_slice(&(-0.75f32).to_le_bytes());
    assert_eq!(
        validate_float_buffer_finite(AsioSampleType::Float32Lsb, &buf32)?,
        2
    );

    buf32[4..8].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(matches!(
        validate_float_buffer_finite(AsioSampleType::Float32Lsb, &buf32),
        Err(AsioFormatValidationError::NonFiniteFloatSample { sample_index: 1 })
    ));

    let mut buf64 = [0u8; 16];
    buf64[0..8].copy_from_slice(&0.5f64.to_be_bytes());
    buf64[8..16].copy_from_slice(&f64::INFINITY.to_be_bytes());
    assert!(matches!(
        validate_float_buffer_finite(AsioSampleType::Float64Msb, &buf64),
        Err(AsioFormatValidationError::NonFiniteFloatSample { sample_index: 1 })
    ));
    Ok(())
}

#[test]
fn test_encode_decode_roundtrip_all_formats() -> Result<(), AsioFormatValidationError> {
    let targets = [0.0f64, 0.25, -0.5, 0.75];
    for st in all_asio_sample_types() {
        let spec = spec_for_sample_type(st);
        let mut buf = vec![0u8; spec.byte_stride];
        let tol = match spec.valid_bits {
            16 => 1e-4,
            18 => 2e-5,
            20 => 5e-6,
            24 => 5e-7,
            _ => 1e-7,
        };
        for &target in &targets {
            encode_f64_to_sample(st, target, &mut buf)?;
            let got = decode_sample_to_f64(st, &buf)?;
            assert!((got - target).abs() <= tol);
        }
    }
    let mut small = [0u8; 2];
    assert_eq!(
        encode_f64_to_sample(AsioSampleType::Int16Lsb, f64::NAN, &mut small),
        Err(AsioFormatValidationError::NonFiniteInputValue)
    );
    Ok(())
}

#[test]
fn test_stream_channel_specs_report() -> Result<(), AsioFormatValidationError> {
    let uniform = [
        AsioChannelFormatSpec {
            channel_index: 0,
            sample_type: AsioSampleType::Float32Lsb,
            byte_order: AsioByteOrder::Lsb,
            container_bits: 32,
            valid_bits: 32,
            alignment: AsioBitAlignment::TightPacked,
        },
        AsioChannelFormatSpec {
            channel_index: 1,
            sample_type: AsioSampleType::Float32Lsb,
            byte_order: AsioByteOrder::Lsb,
            container_bits: 32,
            valid_bits: 32,
            alignment: AsioBitAlignment::TightPacked,
        },
    ];
    let report = validate_stream_channel_specs(&uniform, 256, true)?;
    assert_eq!(report.total_channels, 2);
    assert_eq!(report.frame_stride_bytes, 8);
    assert_eq!(report.required_buffer_bytes, 2048);
    assert!(report.all_channels_uniform);
    assert!(report.is_valid);

    let mixed = [
        uniform[0],
        AsioChannelFormatSpec {
            channel_index: 1,
            sample_type: AsioSampleType::Int24Msb,
            byte_order: AsioByteOrder::Msb,
            container_bits: 24,
            valid_bits: 24,
            alignment: AsioBitAlignment::TightPacked,
        },
    ];
    assert!(matches!(
        validate_stream_channel_specs(&mixed, 64, true),
        Err(AsioFormatValidationError::ChannelFormatMismatch {
            channel_index: 1,
            ..
        })
    ));
    let mixed_report = validate_stream_channel_specs(&mixed, 64, false)?;
    assert!(!mixed_report.all_channels_uniform);
    assert_eq!(mixed_report.frame_stride_bytes, 7);
    assert_eq!(mixed_report.byte_order_counts.len(), 2);
    assert_eq!(mixed_report.valid_bit_depths.len(), 2);

    assert_eq!(
        validate_stream_channel_specs(&[], 64, false),
        Err(AsioFormatValidationError::EmptyChannelSpec)
    );
    let dup = [uniform[0], uniform[0]];
    assert_eq!(
        validate_stream_channel_specs(&dup, 64, false),
        Err(AsioFormatValidationError::DuplicateChannelIndex { channel_index: 0 })
    );
    Ok(())
}

#[test]
fn test_error_messages_are_chinese() {
    let err = AsioFormatValidationError::UnknownAsioCode { code: 42 };
    let msg = err.to_string();
    assert!(msg.contains("未知的 ASIO 采样格式编码"));
}
