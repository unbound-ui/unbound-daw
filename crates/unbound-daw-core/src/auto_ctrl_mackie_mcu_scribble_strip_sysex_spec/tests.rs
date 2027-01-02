use super::{
    McuDeviceKind, McuScribbleBatchCodec, McuScribbleError, McuScribbleFrame, ScribbleRow,
    ScribbleSurfaceState, TextAlignment, format_cell_ascii,
};
use std::error::Error;

#[test]
fn roundtrip_single_channel_frame() -> Result<(), Box<dyn Error>> {
    let frame = McuScribbleFrame::new(McuDeviceKind::McuMain, 7, b"SNARE  ".to_vec())?;
    let encoded = frame.encode()?;
    assert_eq!(
        encoded,
        vec![
            0xF0, 0x00, 0x00, 0x66, 0x14, 0x12, 0x07, b'S', b'N', b'A', b'R', b'E', b' ', b' ',
            0xF7
        ]
    );
    let decoded = McuScribbleFrame::decode(&encoded)?;
    assert_eq!(decoded, frame);
    assert_eq!(decoded.row_and_channel(), Some((ScribbleRow::Top, 1)));
    assert_eq!(decoded.as_ascii_str()?, "SNARE  ");
    Ok(())
}

#[test]
fn device_kind_mapping_and_validation() -> Result<(), Box<dyn Error>> {
    assert_eq!(McuDeviceKind::LogicControl.device_id()?, 0x10);
    assert_eq!(McuDeviceKind::LogicControlXt.device_id()?, 0x11);
    assert_eq!(McuDeviceKind::McuMain.device_id()?, 0x14);
    assert_eq!(McuDeviceKind::McuExtender.device_id()?, 0x15);
    assert_eq!(McuDeviceKind::from_device_id(0x14)?, McuDeviceKind::McuMain);
    assert_eq!(
        McuDeviceKind::from_device_id(0x7F)?,
        McuDeviceKind::Custom(0x7F)
    );
    assert_eq!(McuDeviceKind::McuExtender.label_zh(), "麦基扩展控台");
    assert_eq!(
        McuDeviceKind::from_device_id(0x80),
        Err(McuScribbleError::InvalidDeviceId { value: 0x80 })
    );
    Ok(())
}

#[test]
fn format_cell_alignment_and_sanitization() {
    assert_eq!(format_cell_ascii("KICK", TextAlignment::Left), *b"KICK   ");
    assert_eq!(format_cell_ascii("KICK", TextAlignment::Right), *b"   KICK");
    assert_eq!(
        format_cell_ascii("KICK", TextAlignment::Center),
        *b" KICK  "
    );
    assert_eq!(
        format_cell_ascii("GUITAR_LEAD", TextAlignment::Left),
        *b"GUITAR_"
    );
    assert_eq!(format_cell_ascii("鼓轨", TextAlignment::Left), *b"??     ");
}

#[test]
fn surface_dirty_coalescing_and_snapshot() -> Result<(), Box<dyn Error>> {
    let mut surface = ScribbleSurfaceState::new(McuDeviceKind::McuMain)?;
    let initial_digest = surface.surface_digest();
    surface.set_channel_text(0, ScribbleRow::Top, "VOX", TextAlignment::Center)?;
    surface.set_channel_text(1, ScribbleRow::Top, "BASS", TextAlignment::Left)?;
    surface.set_channel_text(5, ScribbleRow::Top, "KEYS", TextAlignment::Right)?;
    surface.set_channel_text(2, ScribbleRow::Bottom, "-3.2dB", TextAlignment::Right)?;

    assert_ne!(surface.surface_digest(), initial_digest);
    assert_eq!(surface.dirty_channels(ScribbleRow::Top).len(), 3);
    assert_eq!(surface.dirty_channels(ScribbleRow::Bottom).len(), 1);

    let frames = surface.encode_dirty_frames()?;
    assert_eq!(frames.len(), 3);
    assert_eq!(frames[0].offset(), 0);
    assert_eq!(frames[0].payload().len(), 14);
    assert_eq!(frames[1].offset(), 35);
    assert_eq!(frames[1].payload().len(), 7);
    assert_eq!(frames[2].offset(), 70);
    assert_eq!(frames[2].payload().len(), 7);
    assert!(surface.dirty_channels(ScribbleRow::Top).is_empty());
    assert!(surface.dirty_channels(ScribbleRow::Bottom).is_empty());

    let (top, bottom) = surface.channel_snapshot(2)?;
    assert_eq!(top, "       ");
    assert_eq!(bottom, " -3.2dB");

    surface.clear_channel(0)?;
    assert_eq!(surface.read_channel_text(0, ScribbleRow::Top)?, "       ");
    surface.clear_all();
    assert_eq!(surface.surface_digest(), initial_digest);
    Ok(())
}

#[test]
fn apply_frame_updates_surface_state() -> Result<(), Box<dyn Error>> {
    let mut surface = ScribbleSurfaceState::new(McuDeviceKind::McuExtender)?;
    let frame = McuScribbleFrame::new(McuDeviceKind::McuExtender, 56, b"PAN C  ".to_vec())?;
    surface.apply_frame(&frame)?;
    assert_eq!(
        surface.read_channel_text(0, ScribbleRow::Bottom)?,
        "PAN C  "
    );
    let encoded_row = surface.encode_full_row(ScribbleRow::Bottom)?;
    assert_eq!(encoded_row.offset(), 56);
    assert_eq!(encoded_row.payload().len(), 56);
    Ok(())
}

#[test]
fn batch_codec_and_stream_parsing() -> Result<(), Box<dyn Error>> {
    let labels = ["CH1", "CH2", "CH3", "CH4", "CH5", "CH6", "CH7", "CH8"];
    let values = [
        "0.0dB", "-1.5", "-3.0", "+2.0", "MUTE", "SOLO", "L25", "R40",
    ];
    let (top, bottom) = McuScribbleBatchCodec::encode_parameter_strip(
        McuDeviceKind::McuMain,
        &labels,
        &values,
        TextAlignment::Center,
    )?;
    let mut stream = Vec::new();
    stream.extend_from_slice(&top.encode()?);
    stream.extend_from_slice(&bottom.encode()?);

    let parsed = McuScribbleBatchCodec::parse_stream(&stream)?;
    assert_eq!(parsed.len(), 2);
    assert_eq!(parsed[0], top);
    assert_eq!(parsed[1], bottom);
    Ok(())
}

#[test]
fn decode_and_validation_errors_are_chinese() {
    let bad_len = McuScribbleFrame::decode(&[0xF0, 0x00, 0xF7]);
    assert_eq!(bad_len, Err(McuScribbleError::FrameTooShort { length: 3 }));
    if let Err(err) = bad_len {
        assert!(err.to_string().contains("系统专属帧长度"));
    }

    let bad_mfr = McuScribbleFrame::decode(&[0xF0, 0x01, 0x02, 0x03, 0x14, 0x12, 0x00, b'A', 0xF7]);
    assert_eq!(
        bad_mfr,
        Err(McuScribbleError::InvalidManufacturerId {
            bytes: [0x01, 0x02, 0x03]
        })
    );

    let bad_cmd = McuScribbleFrame::decode(&[0xF0, 0x00, 0x00, 0x66, 0x14, 0x99, 0x00, b'A', 0xF7]);
    assert_eq!(
        bad_cmd,
        Err(McuScribbleError::InvalidCommandByte { value: 0x99 })
    );

    let bad_ascii = McuScribbleFrame::new(McuDeviceKind::McuMain, 0, vec![0x80]);
    assert_eq!(
        bad_ascii,
        Err(McuScribbleError::InvalidAsciiByte {
            index: 0,
            value: 0x80
        })
    );

    let overflow = McuScribbleFrame::new(McuDeviceKind::McuMain, 110, b"ABCD".to_vec());
    assert_eq!(
        overflow,
        Err(McuScribbleError::PayloadTooLong {
            offset: 110,
            length: 4,
            max_length: 2
        })
    );

    let unclosed = McuScribbleBatchCodec::parse_stream(&[0xF0, 0x00, 0x00, 0x66]);
    assert_eq!(
        unclosed,
        Err(McuScribbleError::UnclosedSysexStream { offset: 0 })
    );

    let bad_count = McuScribbleBatchCodec::encode_channel_names(
        McuDeviceKind::McuMain,
        &["CH1", "CH2"],
        ScribbleRow::Top,
        TextAlignment::Left,
    );
    assert_eq!(
        bad_count,
        Err(McuScribbleError::ChannelCountMismatch {
            expected: 8,
            actual: 2
        })
    );
}
