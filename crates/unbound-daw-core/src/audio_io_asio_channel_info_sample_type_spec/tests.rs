use super::{
    AsioChannelDirection, AsioChannelInfo, AsioChannelRegistry, AsioEndianness, AsioSampleEncoding,
    AsioSampleType, AsioSampleTypeError, calculate_buffer_bytes, convert_sample_buffer,
    decode_buffer_to_f64, decode_sample_to_f32, decode_sample_to_f64, encode_f32_to_sample,
    encode_f64_to_buffer, encode_f64_to_sample,
};

#[test]
fn raw_code_roundtrip_and_endian_swap() {
    for sample_type in AsioSampleType::all_supported() {
        let code = sample_type.raw_code();
        let parsed = AsioSampleType::from_raw_code(code);
        assert_eq!(parsed, Ok(sample_type));

        let swapped = sample_type.swapped_endian();
        assert_eq!(swapped.swapped_endian(), sample_type);
        assert_ne!(swapped.endianness(), sample_type.endianness());
        assert_eq!(swapped.byte_width(), sample_type.byte_width());
    }

    assert_eq!(
        AsioSampleType::from_raw_code(99),
        Err(AsioSampleTypeError::UnknownRawCode(99))
    );
}

#[test]
fn format_spec_metadata_matches_asio_layout() {
    let i16_le = AsioSampleType::Int16Lsb.spec();
    assert_eq!(i16_le.encoding, AsioSampleEncoding::SignedInt);
    assert_eq!(i16_le.endianness, AsioEndianness::Little);
    assert_eq!(i16_le.container_bytes, 2);
    assert_eq!(i16_le.valid_bits, 16);
    assert!(!i16_le.is_packed_24bit);

    let i24_be = AsioSampleType::Int24Msb.spec();
    assert_eq!(i24_be.encoding, AsioSampleEncoding::SignedInt);
    assert_eq!(i24_be.endianness, AsioEndianness::Big);
    assert_eq!(i24_be.container_bytes, 3);
    assert_eq!(i24_be.valid_bits, 24);
    assert!(i24_be.is_packed_24bit);

    let f64_le = AsioSampleType::Float64Lsb.spec();
    assert_eq!(f64_le.encoding, AsioSampleEncoding::Float);
    assert_eq!(f64_le.container_bytes, 8);
    assert_eq!(f64_le.valid_bits, 64);

    let i32_lsb18 = AsioSampleType::Int32Lsb18.spec();
    assert_eq!(i32_lsb18.container_bytes, 4);
    assert_eq!(i32_lsb18.valid_bits, 18);
    assert!(!i32_lsb18.is_packed_24bit);
}

#[test]
fn int16_int24_int32_roundtrip_both_endians() {
    let values = [-1.0_f64, -0.5, 0.0, 0.25, 0.5, 0.9999];
    let int_types = [
        (AsioSampleType::Int16Lsb, 1e-4),
        (AsioSampleType::Int16Msb, 1e-4),
        (AsioSampleType::Int24Lsb, 1e-6),
        (AsioSampleType::Int24Msb, 1e-6),
        (AsioSampleType::Int32Lsb, 1e-9),
        (AsioSampleType::Int32Msb, 1e-9),
        (AsioSampleType::Int32Lsb16, 1e-4),
        (AsioSampleType::Int32Msb16, 1e-4),
        (AsioSampleType::Int32Lsb18, 2e-5),
        (AsioSampleType::Int32Msb18, 2e-5),
        (AsioSampleType::Int32Lsb20, 5e-6),
        (AsioSampleType::Int32Msb20, 5e-6),
        (AsioSampleType::Int32Lsb24, 1e-6),
        (AsioSampleType::Int32Msb24, 1e-6),
    ];

    for (sample_type, tol) in int_types {
        let mut buf = vec![0_u8; sample_type.byte_width()];
        for v in values {
            assert!(encode_f64_to_sample(sample_type, v, &mut buf).is_ok());
            let decoded = match decode_sample_to_f64(sample_type, &buf) {
                Ok(val) => val,
                Err(err) => {
                    assert!(false, "解码失败: {err}");
                    0.0
                }
            };
            assert!(
                (decoded - v).abs() <= tol,
                "format={sample_type:?} input={v} decoded={decoded} tol={tol}"
            );
        }
    }
}

#[test]
fn float32_float64_roundtrip_and_non_finite_handling() {
    let mut f32_buf = [0_u8; 4];
    assert!(encode_f32_to_sample(AsioSampleType::Float32Lsb, -0.75, &mut f32_buf).is_ok());
    assert_eq!(
        decode_sample_to_f32(AsioSampleType::Float32Lsb, &f32_buf),
        Ok(-0.75)
    );

    assert!(encode_f64_to_sample(AsioSampleType::Float32Msb, f64::NAN, &mut f32_buf).is_ok());
    assert_eq!(
        decode_sample_to_f64(AsioSampleType::Float32Msb, &f32_buf),
        Ok(0.0)
    );

    let mut f64_buf = [0_u8; 8];
    let target = 0.123_456_789_012_345;
    assert!(encode_f64_to_sample(AsioSampleType::Float64Msb, target, &mut f64_buf).is_ok());
    assert_eq!(
        decode_sample_to_f64(AsioSampleType::Float64Msb, &f64_buf),
        Ok(target)
    );

    assert!(encode_f64_to_sample(AsioSampleType::Float64Lsb, f64::INFINITY, &mut f64_buf).is_ok());
    assert_eq!(
        decode_sample_to_f64(AsioSampleType::Float64Lsb, &f64_buf),
        Ok(0.0)
    );
}

#[test]
fn clamping_for_int_overflow_and_nan() {
    let mut buf = [0_u8; 2];
    assert!(encode_f64_to_sample(AsioSampleType::Int16Lsb, 2.5, &mut buf).is_ok());
    assert_eq!(buf, 32_767_i16.to_le_bytes());

    assert!(encode_f64_to_sample(AsioSampleType::Int16Msb, -2.5, &mut buf).is_ok());
    assert_eq!(buf, (-32_768_i16).to_be_bytes());

    assert!(encode_f64_to_sample(AsioSampleType::Int16Lsb, f64::NAN, &mut buf).is_ok());
    assert_eq!(buf, 0_i16.to_le_bytes());
}

#[test]
fn buffer_encode_decode_and_cross_format_convert() {
    let frames = [-0.5_f64, 0.0, 0.25, 0.75];
    let src_type = AsioSampleType::Int24Lsb;
    let dst_type = AsioSampleType::Float32Msb;

    let src_len = match calculate_buffer_bytes(src_type, frames.len()) {
        Ok(len) => len,
        Err(err) => {
            assert!(false, "计算源缓冲大小失败: {err}");
            return;
        }
    };
    let dst_len = match calculate_buffer_bytes(dst_type, frames.len()) {
        Ok(len) => len,
        Err(err) => {
            assert!(false, "计算目标缓冲大小失败: {err}");
            return;
        }
    };

    let mut src_buf = vec![0_u8; src_len];
    let mut dst_buf = vec![0_u8; dst_len];
    let mut out_frames = vec![0_f64; frames.len()];

    assert!(encode_f64_to_buffer(src_type, &frames, &mut src_buf).is_ok());
    assert!(convert_sample_buffer(src_type, dst_type, &src_buf, &mut dst_buf).is_ok());
    assert!(decode_buffer_to_f64(dst_type, &dst_buf, &mut out_frames).is_ok());

    for (orig, conv) in frames.iter().zip(out_frames.iter()) {
        assert!((orig - conv).abs() <= 1e-6);
    }

    assert_eq!(
        calculate_buffer_bytes(AsioSampleType::Float64Lsb, usize::MAX),
        Err(AsioSampleTypeError::FrameCountOverflow)
    );
}

#[test]
fn channel_info_validation_and_chinese_errors() {
    let bad_index = AsioChannelInfo::new(-1, true, true, 0, AsioSampleType::Int32Lsb, "IN 1");
    assert_eq!(bad_index, Err(AsioSampleTypeError::InvalidChannelIndex(-1)));
    if let Err(err) = bad_index {
        assert!(err.to_string().contains("通道编号"));
    }

    let bad_group = AsioChannelInfo::new(0, false, true, -2, AsioSampleType::Int32Lsb, "OUT 1");
    assert_eq!(bad_group, Err(AsioSampleTypeError::InvalidChannelGroup(-2)));

    let empty_name = AsioChannelInfo::new(0, true, false, 0, AsioSampleType::Int16Lsb, "   ");
    assert_eq!(empty_name, Err(AsioSampleTypeError::EmptyChannelName));

    let long_name = "A".repeat(32);
    let too_long = AsioChannelInfo::new(0, true, false, 0, AsioSampleType::Int16Lsb, long_name);
    assert_eq!(
        too_long,
        Err(AsioSampleTypeError::ChannelNameTooLong {
            length: 32,
            max_length: 31,
        })
    );
}

#[test]
fn channel_registry_grouping_and_uniform_format_check() {
    let ch0 = AsioChannelInfo::new(0, true, true, 0, AsioSampleType::Int32Lsb, "Mic L");
    let ch1 = AsioChannelInfo::new(1, true, true, 0, AsioSampleType::Int32Lsb, "Mic R");
    let ch2 = AsioChannelInfo::new(2, true, false, 1, AsioSampleType::Float32Lsb, "Line 1");
    let out0 = AsioChannelInfo::new(0, false, true, 0, AsioSampleType::Int24Msb, "Main L");

    let (ch0, ch1, ch2, out0) = match (ch0, ch1, ch2, out0) {
        (Ok(a), Ok(b), Ok(c), Ok(d)) => (a, b, c, d),
        _ => {
            assert!(false, "构建通道信息失败");
            return;
        }
    };

    let registry = match AsioChannelRegistry::from_channels(vec![ch0, ch1, ch2, out0]) {
        Ok(reg) => reg,
        Err(err) => {
            assert!(false, "注册表构建失败: {err}");
            return;
        }
    };

    assert_eq!(registry.total_channel_count(), 4);
    assert_eq!(
        registry.active_channels(AsioChannelDirection::Input).len(),
        2
    );
    assert_eq!(
        registry.active_channels(AsioChannelDirection::Output).len(),
        1
    );
    assert!(registry.enforce_uniform_group_format().is_ok());

    let in_groups = registry.list_groups(AsioChannelDirection::Input);
    assert_eq!(in_groups.len(), 2);
    assert_eq!(in_groups[0].channel_count(), 2);
    assert_eq!(in_groups[0].active_count(), 2);
    assert!(in_groups[0].is_uniform_format());
    assert_eq!(in_groups[1].channel_count(), 1);
    assert_eq!(in_groups[1].active_count(), 0);

    let mut mixed_registry = registry.clone();
    let mixed_ch = AsioChannelInfo::new(3, true, true, 0, AsioSampleType::Float64Lsb, "Aux In");
    if let Ok(ch) = mixed_ch {
        assert!(mixed_registry.register(ch).is_ok());
    }
    assert_eq!(
        mixed_registry.enforce_uniform_group_format(),
        Err(AsioSampleTypeError::MixedFormatInGroup {
            direction: AsioChannelDirection::Input,
            channel_group: 0,
            expected: AsioSampleType::Int32Lsb,
            actual: AsioSampleType::Float64Lsb,
        })
    );

    let dup_ch = AsioChannelInfo::new(0, true, false, 0, AsioSampleType::Int32Lsb, "Dup");
    if let Ok(ch) = dup_ch {
        assert_eq!(
            mixed_registry.register(ch),
            Err(AsioSampleTypeError::DuplicateChannel {
                direction: AsioChannelDirection::Input,
                channel: 0,
            })
        );
    }
}
