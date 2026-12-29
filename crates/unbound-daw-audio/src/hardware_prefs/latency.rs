use crate::hardware_prefs::config::{HardwareBufferFrames, HardwareSampleRate};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverloadRiskLevel {
    Low,
    Elevated,
    High,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LatencyBreakdown {
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub input_ms: f64,
    pub output_ms: f64,
    pub round_trip_ms: f64,
    pub callback_budget_ms: f64,
    pub overload_risk: OverloadRiskLevel,
    pub suggested_min_buffer_frames: u32,
    pub overload_hint: &'static str,
}

pub fn compute_latency_breakdown(
    sample_rate: HardwareSampleRate,
    buffer_frames: HardwareBufferFrames,
    input_extra_frames: u32,
    output_extra_frames: u32,
) -> LatencyBreakdown {
    let sr = f64::from(sample_rate.as_hz());
    let frames = buffer_frames.as_frames();
    let callback_budget_ms = (f64::from(frames) / sr) * 1000.0;
    let input_ms = (f64::from(frames.saturating_add(input_extra_frames)) / sr) * 1000.0;
    let output_ms = (f64::from(frames.saturating_add(output_extra_frames)) / sr) * 1000.0;
    let round_trip_ms = input_ms + output_ms;

    let (overload_risk, suggested_min_buffer_frames, overload_hint) = if callback_budget_ms < 2.0 {
        let min_buf = match sample_rate {
            HardwareSampleRate::Hz96000 => 256,
            HardwareSampleRate::Hz48000 | HardwareSampleRate::Hz44100 => 128,
        };
        (
            OverloadRiskLevel::High,
            min_buf,
            "当前缓冲极小，高轨数工程易出现爆音或丢帧，建议提高缓冲至安全档位",
        )
    } else if callback_budget_ms < 5.0 {
        let min_buf = match sample_rate {
            HardwareSampleRate::Hz96000 => 512,
            HardwareSampleRate::Hz48000 | HardwareSampleRate::Hz44100 => 256,
        };
        (
            OverloadRiskLevel::Elevated,
            min_buf,
            "低延迟演奏档位，混音重负载时可适当提高缓冲以留出处理余量",
        )
    } else {
        (
            OverloadRiskLevel::Low,
            frames,
            "实时余量充足，适合多轨编曲与稳定混音",
        )
    };

    LatencyBreakdown {
        sample_rate_hz: sample_rate.as_hz(),
        buffer_frames: frames,
        input_ms,
        output_ms,
        round_trip_ms,
        callback_budget_ms,
        overload_risk,
        suggested_min_buffer_frames,
        overload_hint,
    }
}
