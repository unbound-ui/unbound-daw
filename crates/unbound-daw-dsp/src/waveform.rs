use unbound_daw_core::audio_clip::{
    WAVEFORM_PYRAMID_BUCKET_SIZES, WaveformPeakBucket, WaveformPeakLevel, WaveformPeaks,
};

pub fn build_waveform_peaks(
    left: &[f32],
    right: &[f32],
    sample_rate_hz: u32,
    channels: u16,
) -> WaveformPeaks {
    let frame_count = left.len().min(right.len());
    if frame_count == 0 {
        return WaveformPeaks {
            source_sample_rate_hz: sample_rate_hz,
            source_frame_count: 0,
            channels,
            levels: Vec::new(),
        };
    }

    let base_bucket_size = WAVEFORM_PYRAMID_BUCKET_SIZES[0] as usize;
    let base_bucket_count = frame_count.div_ceil(base_bucket_size);
    let mut base_buckets = Vec::with_capacity(base_bucket_count);

    let mut offset = 0usize;
    while offset < frame_count {
        let end = (offset + base_bucket_size).min(frame_count);
        let first_l = sanitize_sample(left[offset]);
        let first_r = sanitize_sample(right[offset]);
        let mut min_l = first_l;
        let mut max_l = first_l;
        let mut min_r = first_r;
        let mut max_r = first_r;

        for idx in (offset + 1)..end {
            let sl = sanitize_sample(left[idx]);
            let sr = sanitize_sample(right[idx]);
            if sl < min_l {
                min_l = sl;
            }
            if sl > max_l {
                max_l = sl;
            }
            if sr < min_r {
                min_r = sr;
            }
            if sr > max_r {
                max_r = sr;
            }
        }

        base_buckets.push(WaveformPeakBucket {
            min_l,
            max_l,
            min_r,
            max_r,
        });
        offset = end;
    }

    let mut levels = Vec::with_capacity(WAVEFORM_PYRAMID_BUCKET_SIZES.len());
    levels.push(WaveformPeakLevel {
        frames_per_bucket: WAVEFORM_PYRAMID_BUCKET_SIZES[0],
        buckets: base_buckets,
    });

    for &bucket_size in &WAVEFORM_PYRAMID_BUCKET_SIZES[1..] {
        let prev = &levels[levels.len() - 1].buckets;
        let next_count = prev.len().div_ceil(4);
        let mut next_buckets = Vec::with_capacity(next_count);
        let mut idx = 0usize;
        while idx < prev.len() {
            let end = (idx + 4).min(prev.len());
            let mut acc = prev[idx];
            for item in &prev[(idx + 1)..end] {
                acc = merge_buckets(acc, *item);
            }
            next_buckets.push(acc);
            idx = end;
        }
        levels.push(WaveformPeakLevel {
            frames_per_bucket: bucket_size,
            buckets: next_buckets,
        });
    }

    WaveformPeaks {
        source_sample_rate_hz: sample_rate_hz,
        source_frame_count: frame_count as u64,
        channels,
        levels,
    }
}

pub fn query_waveform_envelope(
    peaks: &WaveformPeaks,
    start_frame: u64,
    frame_span: u64,
    target_columns: usize,
) -> Vec<WaveformPeakBucket> {
    if target_columns == 0 {
        return Vec::new();
    }
    if peaks.is_empty() || frame_span == 0 {
        return vec![WaveformPeakBucket::default(); target_columns];
    }

    let frames_per_col = frame_span / (target_columns as u64);
    let mut selected_level = &peaks.levels[0];
    for level in &peaks.levels {
        if u64::from(level.frames_per_bucket) <= frames_per_col && !level.buckets.is_empty() {
            selected_level = level;
        }
    }
    if selected_level.buckets.is_empty() {
        return vec![WaveformPeakBucket::default(); target_columns];
    }

    let bucket_frames = u64::from(selected_level.frames_per_bucket.max(1));
    let max_bucket_idx = selected_level.buckets.len() - 1;
    let total_cols = target_columns as u128;
    let span_u128 = u128::from(frame_span);

    let mut out = Vec::with_capacity(target_columns);
    for col in 0..target_columns {
        let col_u128 = col as u128;
        let rel_start = ((col_u128 * span_u128) / total_cols) as u64;
        let rel_end = (((col_u128 + 1) * span_u128) / total_cols) as u64;
        let col_start = start_frame.saturating_add(rel_start);
        let col_end = start_frame
            .saturating_add(rel_end)
            .max(col_start.saturating_add(1));

        if col_start >= peaks.source_frame_count {
            out.push(WaveformPeakBucket::default());
            continue;
        }
        let clamped_end = col_end.min(peaks.source_frame_count);
        let b_start = ((col_start / bucket_frames) as usize).min(max_bucket_idx);
        let b_end = (((clamped_end - 1) / bucket_frames) as usize).min(max_bucket_idx);

        let mut acc = selected_level.buckets[b_start];
        for item in &selected_level.buckets[(b_start + 1)..=b_end] {
            acc = merge_buckets(acc, *item);
        }
        out.push(acc);
    }

    out
}

fn sanitize_sample(sample: f32) -> f32 {
    if sample.is_finite() { sample } else { 0.0 }
}

fn merge_buckets(a: WaveformPeakBucket, b: WaveformPeakBucket) -> WaveformPeakBucket {
    WaveformPeakBucket {
        min_l: a.min_l.min(b.min_l),
        max_l: a.max_l.max(b.max_l),
        min_r: a.min_r.min(b.min_r),
        max_r: a.max_r.max(b.max_r),
    }
}
