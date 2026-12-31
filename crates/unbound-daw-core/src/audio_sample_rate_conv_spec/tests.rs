use super::*;

#[test]
fn sample_rate_roundtrip_and_families() {
    for rate in SampleRate::ALL {
        assert_eq!(SampleRate::from_hz(rate.as_hz()), Ok(rate));
        assert_eq!(rate.nyquist_hz(), f64::from(rate.as_hz()) * 0.5);
    }
    assert_eq!(
        SampleRate::from_hz(32_000),
        Err(SrcSpecError::UnsupportedSampleRate)
    );
    assert!(SampleRate::Hz44100.same_clock_family(SampleRate::Hz88200));
    assert!(SampleRate::Hz48000.same_clock_family(SampleRate::Hz192000));
    assert!(!SampleRate::Hz44100.same_clock_family(SampleRate::Hz48000));
}

#[test]
fn conversion_ratio_simplifies_exact_rationals() {
    let up = match ConversionRatio::from_rates(SampleRate::Hz44100, SampleRate::Hz48000) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(up.numerator(), 160);
    assert_eq!(up.denominator(), 147);
    assert!(up.is_upsampling());
    assert!(!up.is_downsampling());
    assert!(!up.is_identity());

    let down = up.reciprocal();
    assert_eq!(down.numerator(), 147);
    assert_eq!(down.denominator(), 160);
    assert!(down.is_downsampling());

    let id = match up.checked_compose(down) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert!(id.is_identity());
    assert_eq!(id.numerator(), 1);
    assert_eq!(id.denominator(), 1);

    let dbl = match ConversionRatio::from_rates(SampleRate::Hz48000, SampleRate::Hz96000) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(dbl.numerator(), 2);
    assert_eq!(dbl.denominator(), 1);

    assert_eq!(
        ConversionRatio::from_raw(0, 48_000),
        Err(SrcSpecError::ZeroRatioComponent)
    );
    assert_eq!(
        ConversionRatio::from_raw(48_000, 0),
        Err(SrcSpecError::ZeroRatioComponent)
    );
}

#[test]
fn filter_tier_defaults_and_validation() {
    for tier in FilterTier::ALL {
        let spec = tier.default_spec();
        assert_eq!(spec.validate(), Ok(()));
    }

    let mut bad_stopband = FilterTier::Mastering.default_spec();
    bad_stopband.stopband_attenuation_db = 90.0;
    assert_eq!(
        bad_stopband.validate(),
        Err(SrcSpecError::InvalidStopbandAttenuation)
    );

    let mut bad_ripple = FilterTier::Balanced.default_spec();
    bad_ripple.passband_ripple_db = 1.5;
    assert_eq!(
        bad_ripple.validate(),
        Err(SrcSpecError::InvalidPassbandRipple)
    );

    let mut bad_transition = FilterTier::Draft.default_spec();
    bad_transition.transition_bandwidth_ratio = 0.0;
    assert_eq!(
        bad_transition.validate(),
        Err(SrcSpecError::InvalidTransitionBandwidth)
    );

    let mut bad_even_linear = FilterTier::LinearPhase.default_spec();
    bad_even_linear.min_tap_count = 512;
    assert_eq!(
        bad_even_linear.validate(),
        Err(SrcSpecError::LinearPhaseRequiresOddTaps)
    );

    let mut bad_delay = FilterTier::LinearPhase.default_spec();
    bad_delay.group_delay_frames = 100;
    assert_eq!(bad_delay.validate(), Err(SrcSpecError::InvalidGroupDelay));
}

#[test]
fn chunk_frame_bound_and_drift_budget() {
    let ratio = match ConversionRatio::from_rates(SampleRate::Hz44100, SampleRate::Hz48000) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let spec = FilterTier::Balanced.default_spec();
    let bound = match estimate_output_frame_bound(147, ratio, &spec, 100.0) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(bound.min_output_frames, 160);
    assert_eq!(bound.filter_margin_frames, 32);
    assert_eq!(bound.drift_margin_frames, 1);
    assert_eq!(bound.max_output_frames, 193);

    let budget = match evaluate_drift_phase_budget(128, ratio, 50.0, 0.5) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(budget.estimated_frames_before_resync, 10_000);
    assert!(budget.accumulated_error_per_block_samples > 0.0);

    let zero_drift = match evaluate_drift_phase_budget(128, ratio, 0.0, 0.5) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(zero_drift.estimated_frames_before_resync, u64::MAX);

    assert_eq!(
        estimate_output_frame_bound(0, ratio, &spec, 10.0),
        Err(SrcSpecError::InvalidBlockFrames)
    );
    assert_eq!(
        evaluate_drift_phase_budget(128, ratio, f64::NAN, 0.5),
        Err(SrcSpecError::InvalidClockDriftPpm)
    );
    assert_eq!(
        evaluate_drift_phase_budget(128, ratio, 10.0, 0.0),
        Err(SrcSpecError::InvalidPhaseErrorBudget)
    );
}

#[test]
fn phase_step_quantization_and_realtime_contract() {
    let ratio = match ConversionRatio::from_rates(SampleRate::Hz48000, SampleRate::Hz96000) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let q32 = match phase_step_quantization_error(ratio, 32) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert!(q32 > 0.0 && q32 < 1e-9);
    assert_eq!(
        phase_step_quantization_error(ratio, 8),
        Err(SrcSpecError::InvalidQuantBits)
    );

    let mut bad_alloc = RealtimeAllocContract::strict_realtime(1024, 2);
    bad_alloc.allow_heap_alloc_in_callback = true;
    assert_eq!(
        bad_alloc.validate(256),
        Err(SrcSpecError::RealtimeHeapAllocationForbidden)
    );

    let mut bad_dealloc = RealtimeAllocContract::strict_realtime(1024, 2);
    bad_dealloc.allow_heap_dealloc_in_callback = true;
    assert_eq!(
        bad_dealloc.validate(256),
        Err(SrcSpecError::RealtimeHeapDeallocationForbidden)
    );

    let contract = SrcContractSpec {
        source_rate: SampleRate::Hz44100,
        target_rate: SampleRate::Hz48000,
        filter_spec: FilterTier::Mastering.default_spec(),
        alloc_contract: RealtimeAllocContract::strict_realtime(512, 2),
        input_block_frames: 128,
        bytes_per_sample: 8,
        max_clock_drift_ppm: 50.0,
        max_phase_error_samples: 0.25,
    };
    let report = match contract.validate() {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert!(!report.same_clock_family);
    assert!(report.is_realtime_alloc_free);
    assert_eq!(report.ratio.numerator(), 160);
    assert_eq!(report.ratio.denominator(), 147);
    assert!(report.required_scratch_bytes > 0);
}

#[test]
fn error_messages_are_non_empty_chinese() {
    let errors = [
        SrcSpecError::UnsupportedSampleRate,
        SrcSpecError::ZeroRatioComponent,
        SrcSpecError::RatioOverflow,
        SrcSpecError::InvalidStopbandAttenuation,
        SrcSpecError::InvalidPassbandRipple,
        SrcSpecError::InvalidTransitionBandwidth,
        SrcSpecError::InvalidTapCount,
        SrcSpecError::LinearPhaseRequiresOddTaps,
        SrcSpecError::InvalidGroupDelay,
        SrcSpecError::InvalidBlockFrames,
        SrcSpecError::InvalidChannelCount,
        SrcSpecError::InvalidSampleByteWidth,
        SrcSpecError::InvalidClockDriftPpm,
        SrcSpecError::InvalidPhaseErrorBudget,
        SrcSpecError::InvalidQuantBits,
        SrcSpecError::BufferEstimateOverflow,
        SrcSpecError::RealtimeHeapAllocationForbidden,
        SrcSpecError::RealtimeHeapDeallocationForbidden,
        SrcSpecError::InsufficientPreallocatedScratch,
    ];
    for err in errors {
        let msg = err.message();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}
