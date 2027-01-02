use super::{
    AdatBitDepth, AdatClockSource, AdatSampleRate, AdatSmuxChannelMapSpec, AdatSmuxError,
    AdatSpeedMode, LogicalChannelMapping, OpticalPortDescriptor, PhysicalSlot, SmuxMappingOrder,
};
use std::collections::BTreeMap;

#[test]
fn sample_rate_and_speed_mode_properties() {
    assert_eq!(AdatSampleRate::from_hz(48_000), Ok(AdatSampleRate::Hz48000));
    assert_eq!(AdatSampleRate::from_hz(96_000), Ok(AdatSampleRate::Hz96000));
    assert_eq!(
        AdatSampleRate::from_hz(192_000),
        Ok(AdatSampleRate::Hz192000)
    );
    assert_eq!(
        AdatSampleRate::from_hz(32_000),
        Err(AdatSmuxError::UnsupportedSampleRate(32_000))
    );

    assert_eq!(
        AdatSampleRate::Hz44100.speed_mode(),
        AdatSpeedMode::SingleSpeed
    );
    assert_eq!(AdatSampleRate::Hz44100.channel_capacity_per_port(), 8);
    assert_eq!(AdatSampleRate::Hz44100.physical_slots_per_channel(), 1);
    assert_eq!(
        AdatSampleRate::Hz44100.nominal_port_bitrate_bps(),
        11_289_600
    );

    assert_eq!(
        AdatSampleRate::Hz96000.speed_mode(),
        AdatSpeedMode::DoubleSpeed
    );
    assert_eq!(AdatSampleRate::Hz96000.channel_capacity_per_port(), 4);
    assert_eq!(AdatSampleRate::Hz96000.physical_slots_per_channel(), 2);
    assert_eq!(
        AdatSampleRate::Hz96000.nominal_port_bitrate_bps(),
        12_288_000
    );
    assert_eq!(AdatSampleRate::Hz96000.base_rate_hz(), 48_000);

    assert_eq!(
        AdatSampleRate::Hz192000.speed_mode(),
        AdatSpeedMode::QuadSpeed
    );
    assert_eq!(AdatSampleRate::Hz192000.channel_capacity_per_port(), 2);
    assert_eq!(AdatSampleRate::Hz192000.physical_slots_per_channel(), 4);
    assert_eq!(AdatSampleRate::Hz176400.base_rate_hz(), 44_100);
    assert_eq!(AdatSampleRate::Hz48000.frame_period_ns(), 20_833);
}

#[test]
fn build_standard_single_double_quad_speed_maps() {
    let spec_1x = AdatSmuxChannelMapSpec::build_standard(
        2,
        AdatSampleRate::Hz48000,
        SmuxMappingOrder::InterleavedContiguous,
        AdatBitDepth::Bit24,
        AdatClockSource::OpticalPort(0),
    );
    assert!(spec_1x.is_ok());
    if let Ok(s) = spec_1x {
        assert!(s.is_contiguous_logical_numbering());
        assert_eq!(s.registered_ports().len(), 2);
        let summary = s.summary();
        assert_eq!(summary.logical_channel_count, 16);
        assert_eq!(summary.mapped_physical_slots, 16);
        assert_eq!(summary.unused_physical_slots, 0);
        assert_eq!(summary.total_nominal_bitrate_bps, 24_576_000);
        assert_eq!(s.lookup_physical(1, 7), Some(15));
    }

    let spec_2x = AdatSmuxChannelMapSpec::build_standard(
        2,
        AdatSampleRate::Hz96000,
        SmuxMappingOrder::SplitBankPair,
        AdatBitDepth::Bit24,
        AdatClockSource::WordClockBnc,
    );
    assert!(spec_2x.is_ok());
    if let Ok(s) = spec_2x {
        let ch0 = s.lookup_logical(0);
        assert!(ch0.is_some());
        if let Some(m) = ch0 {
            let subs: Vec<u8> = m.slots.iter().map(|slot| slot.sub_channel).collect();
            assert_eq!(subs, vec![0, 4]);
        }
        assert_eq!(s.lookup_physical(0, 4), Some(0));
        assert_eq!(s.lookup_physical(1, 7), Some(7));
        assert_eq!(s.summary().logical_channel_count, 8);
    }

    let spec_4x = AdatSmuxChannelMapSpec::build_standard(
        1,
        AdatSampleRate::Hz192000,
        SmuxMappingOrder::InterleavedContiguous,
        AdatBitDepth::Bit24,
        AdatClockSource::Internal,
    );
    assert!(spec_4x.is_ok());
    if let Ok(s) = spec_4x {
        assert_eq!(s.summary().logical_channel_count, 2);
        let ch1 = s.lookup_logical(1);
        assert!(ch1.is_some());
        if let Some(m) = ch1 {
            let subs: Vec<u8> = m.slots.iter().map(|slot| slot.sub_channel).collect();
            assert_eq!(subs, vec![4, 5, 6, 7]);
        }
    }
}

#[test]
fn pack_and_unpack_roundtrip_smux2() {
    let spec_res = AdatSmuxChannelMapSpec::build_standard(
        2,
        AdatSampleRate::Hz96000,
        SmuxMappingOrder::SplitBankPair,
        AdatBitDepth::Bit24,
        AdatClockSource::Internal,
    );
    assert!(spec_res.is_ok());
    if let Ok(spec) = spec_res {
        let mut input = BTreeMap::new();
        for ch in 0u16..8 {
            input.insert(ch, (i32::from(ch) + 1) * 1000 - 4000);
        }
        let packed = spec.pack_smux_frame(&input);
        assert!(packed.is_ok());
        if let Ok(frames) = packed {
            assert_eq!(frames.len(), 2);
            if let Some(p0) = frames.get(&0) {
                assert_eq!(p0[0], p0[4]);
                assert_eq!(p0[1], p0[5]);
                assert_eq!(p0[2], p0[6]);
                assert_eq!(p0[3], p0[7]);
            }
            let unpacked = spec.unpack_smux_frame(&frames);
            assert_eq!(unpacked, Ok(input));
        }
    }
}

#[test]
fn validation_rejects_conflicts_and_cross_port_slots() {
    let ports = vec![
        OpticalPortDescriptor {
            port_id: 0,
            name: String::from("ADAT-1"),
            enabled: true,
        },
        OpticalPortDescriptor {
            port_id: 1,
            name: String::from("ADAT-2"),
            enabled: true,
        },
    ];

    let s0 = PhysicalSlot::new(0, 0);
    let s1 = PhysicalSlot::new(1, 0);
    assert!(s0.is_ok() && s1.is_ok());
    if let (Ok(slot0), Ok(slot1)) = (s0, s1) {
        let cross_port = AdatSmuxChannelMapSpec::from_parts(
            AdatSampleRate::Hz96000,
            AdatBitDepth::Bit24,
            AdatClockSource::Internal,
            SmuxMappingOrder::InterleavedContiguous,
            ports.clone(),
            vec![LogicalChannelMapping {
                logical_channel: 0,
                label: String::from("CH1"),
                port_id: 0,
                slots: vec![slot0, slot1],
                active: true,
            }],
        );
        assert_eq!(
            cross_port,
            Err(AdatSmuxError::CrossPortSlotSpan {
                logical_channel: 0,
                expected_port: 0,
                actual_port: 1,
            })
        );
    }

    let dup_a = PhysicalSlot::new(0, 0);
    let dup_b = PhysicalSlot::new(0, 1);
    if let (Ok(sa), Ok(sb)) = (dup_a, dup_b) {
        let conflict = AdatSmuxChannelMapSpec::from_parts(
            AdatSampleRate::Hz96000,
            AdatBitDepth::Bit24,
            AdatClockSource::Internal,
            SmuxMappingOrder::InterleavedContiguous,
            ports,
            vec![
                LogicalChannelMapping {
                    logical_channel: 0,
                    label: String::from("CH1"),
                    port_id: 0,
                    slots: vec![sa, sb],
                    active: true,
                },
                LogicalChannelMapping {
                    logical_channel: 1,
                    label: String::from("CH2"),
                    port_id: 0,
                    slots: vec![sa, sb],
                    active: true,
                },
            ],
        );
        assert_eq!(
            conflict,
            Err(AdatSmuxError::DuplicatePhysicalSlot {
                port: 0,
                sub_channel: 0,
                existing_channel: 0,
                new_channel: 1,
            })
        );
    }
}

#[test]
fn rerate_report_and_error_messages_in_chinese() {
    let spec_res = AdatSmuxChannelMapSpec::build_standard(
        2,
        AdatSampleRate::Hz48000,
        SmuxMappingOrder::InterleavedContiguous,
        AdatBitDepth::Bit24,
        AdatClockSource::Internal,
    );
    assert!(spec_res.is_ok());
    if let Ok(mut spec) = spec_res {
        let report_2x = spec.evaluate_rerate(AdatSampleRate::Hz96000);
        assert_eq!(report_2x.old_capacity, 16);
        assert_eq!(report_2x.new_capacity, 8);
        assert_eq!(report_2x.preserved_channels.len(), 8);
        assert_eq!(report_2x.dropped_channels.len(), 8);

        let report_4x = spec.evaluate_rerate(AdatSampleRate::Hz192000);
        assert_eq!(report_4x.new_capacity, 4);
        assert_eq!(report_4x.dropped_channels.len(), 12);

        assert_eq!(spec.set_channel_active(15, false), Ok(()));
        assert_eq!(spec.summary().active_logical_channel_count, 15);
    }

    let msg = AdatSmuxError::UnsupportedSampleRate(32_000).to_string();
    assert!(msg.contains("不支持的 ADAT 采样率"));
    let clock_err = AdatSmuxError::ClockSourcePortMissing(3).to_string();
    assert!(clock_err.contains("时钟源指向的光纤端口"));
}

#[test]
fn sample_range_validation_and_clock_port_check() {
    let missing_clock = AdatSmuxChannelMapSpec::build_standard(
        1,
        AdatSampleRate::Hz48000,
        SmuxMappingOrder::InterleavedContiguous,
        AdatBitDepth::Bit16,
        AdatClockSource::OpticalPort(5),
    );
    assert_eq!(missing_clock, Err(AdatSmuxError::ClockSourcePortMissing(5)));

    let spec_res = AdatSmuxChannelMapSpec::build_standard(
        1,
        AdatSampleRate::Hz48000,
        SmuxMappingOrder::InterleavedContiguous,
        AdatBitDepth::Bit16,
        AdatClockSource::Internal,
    );
    assert!(spec_res.is_ok());
    if let Ok(spec) = spec_res {
        let mut samples = BTreeMap::new();
        for ch in 0u16..8 {
            samples.insert(ch, 0);
        }
        samples.insert(0, 40_000);
        assert_eq!(
            spec.pack_smux_frame(&samples),
            Err(AdatSmuxError::SampleOutOfRange {
                logical_channel: 0,
                value: 40_000,
                bit_depth: 16,
            })
        );
    }
}
