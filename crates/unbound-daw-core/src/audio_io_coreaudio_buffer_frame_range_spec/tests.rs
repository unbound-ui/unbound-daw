use super::*;

#[test]
fn continuous_range_validates_and_clamps() {
    let spec = match CoreAudioBufferFrameRange::continuous(32, 1024, 256) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    assert_eq!(spec.min_frames(), 32);
    assert_eq!(spec.max_frames(), 1024);
    assert_eq!(spec.nominal_frames(), 256);
    assert!(spec.is_valid_frame(128));
    assert!(!spec.is_valid_frame(16));

    let req = BufferNegotiationRequest {
        device_id: "built-in-output".to_string(),
        requested_frames: 16,
        sample_rate_hz: 48_000,
        max_latency_ms: None,
        clamp_policy: BufferClampPolicy::Nearest,
    };
    let res = match spec.negotiate(&req) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "协商失败：{e}");
            return;
        }
    };
    assert_eq!(res.selected_frames, 32);
    assert!(res.was_adjusted);
    assert!(res.reasons.contains("钳位至最小值"));
}

#[test]
fn stepped_range_aligns_with_policies() {
    let spec = match CoreAudioBufferFrameRange::stepped(64, 512, 64, 128) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    assert!(spec.is_valid_frame(192));
    assert!(!spec.is_valid_frame(150));

    let floor_req = BufferNegotiationRequest {
        device_id: "usb-interface".to_string(),
        requested_frames: 150,
        sample_rate_hz: 48_000,
        max_latency_ms: None,
        clamp_policy: BufferClampPolicy::FloorToSafe,
    };
    let floor_res = match spec.negotiate(&floor_req) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "向下对齐失败：{e}");
            return;
        }
    };
    assert_eq!(floor_res.selected_frames, 128);
    assert!(floor_res.reasons.contains("按步进值对齐"));

    let ceil_req = BufferNegotiationRequest {
        clamp_policy: BufferClampPolicy::CeilToStable,
        ..floor_req
    };
    let ceil_res = match spec.negotiate(&ceil_req) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "向上对齐失败：{e}");
            return;
        }
    };
    assert_eq!(ceil_res.selected_frames, 192);
}

#[test]
fn power_of_two_range_aligns_and_rejects_out_of_range() {
    let spec = match CoreAudioBufferFrameRange::power_of_two(32, 1024, 256) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    assert!(spec.is_valid_frame(256));
    assert!(!spec.is_valid_frame(300));

    let req = BufferNegotiationRequest {
        device_id: "tb-audio".to_string(),
        requested_frames: 300,
        sample_rate_hz: 48_000,
        max_latency_ms: None,
        clamp_policy: BufferClampPolicy::Nearest,
    };
    let res = match spec.negotiate(&req) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "协商失败：{e}");
            return;
        }
    };
    assert_eq!(res.selected_frames, 256);
    assert!(res.reasons.contains("按二的幂对齐"));

    let reject_req = BufferNegotiationRequest {
        requested_frames: 2048,
        clamp_policy: BufferClampPolicy::RejectOutOfRange,
        ..req
    };
    assert!(matches!(
        spec.negotiate(&reject_req),
        Err(BufferRangeError::OutOfRange {
            requested_frames: 2048,
            min_frames: 32,
            max_frames: 1024
        })
    ));
}

#[test]
fn discrete_range_respects_latency_budget() {
    let values = BTreeSet::from([64u32, 128, 256, 512]);
    let spec = match CoreAudioBufferFrameRange::discrete(values, 256) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "意外错误：{e}");
            return;
        }
    };
    let req = BufferNegotiationRequest {
        device_id: "hdmi-out".to_string(),
        requested_frames: 512,
        sample_rate_hz: 48_000,
        max_latency_ms: Some(3.0),
        clamp_policy: BufferClampPolicy::Nearest,
    };
    let res = match spec.negotiate(&req) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "延迟预算协商失败：{e}");
            return;
        }
    };
    assert_eq!(res.selected_frames, 128);
    assert!(res.estimated_latency_ms <= 3.0);
    assert!(res.reasons.contains("受延迟预算上限约束"));
}

#[test]
fn invalid_inputs_return_chinese_errors() {
    let empty_err = CoreAudioBufferFrameRange::continuous(512, 64, 128);
    assert!(matches!(
        empty_err,
        Err(BufferRangeError::EmptyRange { .. })
    ));
    if let Err(err) = empty_err {
        assert!(err.to_string().contains("缓冲帧范围无效"));
    }

    assert!(matches!(
        CoreAudioBufferFrameRange::stepped(32, 256, 0, 64),
        Err(BufferRangeError::ZeroStepSize)
    ));
    assert!(matches!(
        CoreAudioBufferFrameRange::discrete(BTreeSet::new(), 64),
        Err(BufferRangeError::EmptyDiscreteSet)
    ));
}

#[test]
fn multi_device_negotiation_and_duplicate_audit() {
    let mut devices = BTreeMap::new();
    if let Ok(a) = CoreAudioBufferFrameRange::continuous(32, 512, 128) {
        devices.insert("input-mic".to_string(), a);
    }
    if let Ok(b) = CoreAudioBufferFrameRange::continuous(64, 1024, 256) {
        devices.insert("output-dac".to_string(), b);
    }
    let report = match negotiate_multi_device(&devices, 48, 48_000, BufferClampPolicy::Nearest) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "多设备协商失败：{e}");
            return;
        }
    };
    assert_eq!(report.common_min_frames, 64);
    assert_eq!(report.common_max_frames, 512);
    assert_eq!(report.selected_frames, 64);
    assert_eq!(report.audits.len(), 2);

    let dup = audit_unique_device_ids(&["dev-a", "dev-b", "dev-a"]);
    assert!(matches!(
        dup,
        Err(BufferRangeError::DuplicateDeviceId { .. })
    ));
}
