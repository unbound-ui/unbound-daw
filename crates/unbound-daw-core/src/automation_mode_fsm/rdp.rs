use crate::types::AutomationRecordedPoint;

pub fn thin_recorded_points(
    points: &[AutomationRecordedPoint],
    max_vertical_error: f64,
) -> Vec<AutomationRecordedPoint> {
    if points.len() <= 2 || !max_vertical_error.is_finite() || max_vertical_error < 0.0 {
        return points.to_vec();
    }

    let len = points.len();
    let mut keep = vec![false; len];
    keep[0] = true;
    keep[len - 1] = true;

    for (idx, pt) in points.iter().enumerate() {
        if pt.touch_edge {
            keep[idx] = true;
        }
    }

    let mut stack: Vec<(usize, usize)> = Vec::new();
    let mut segment_start = 0usize;
    for idx in 1..len {
        if keep[idx] {
            if idx > segment_start + 1 {
                stack.push((segment_start, idx));
            }
            segment_start = idx;
        }
    }

    while let Some((start, end)) = stack.pop() {
        if end <= start + 1 {
            continue;
        }

        let mut max_dist = -1.0f64;
        let mut split_idx = start;

        for idx in (start + 1)..end {
            let dist = vertical_error(&points[start], &points[end], &points[idx]);
            if dist > max_dist {
                max_dist = dist;
                split_idx = idx;
            }
        }

        if max_dist > max_vertical_error && split_idx > start && split_idx < end {
            keep[split_idx] = true;
            if split_idx > start + 1 {
                stack.push((start, split_idx));
            }
            if end > split_idx + 1 {
                stack.push((split_idx, end));
            }
        }
    }

    let mut out = Vec::with_capacity(len);
    for (idx, pt) in points.iter().enumerate() {
        if keep[idx] {
            out.push(pt.clone());
        }
    }
    out
}

pub fn max_vertical_error_against(
    raw: &[AutomationRecordedPoint],
    thinned: &[AutomationRecordedPoint],
) -> f64 {
    if raw.is_empty() || thinned.is_empty() {
        return 0.0;
    }
    if thinned.len() == 1 {
        let ref_val = thinned[0].value;
        return raw
            .iter()
            .map(|p| (p.value - ref_val).abs())
            .fold(0.0f64, f64::max);
    }

    let mut seg = 0usize;
    let mut worst = 0.0f64;
    for pt in raw {
        while seg + 2 < thinned.len() && pt.tick > thinned[seg + 1].tick {
            seg += 1;
        }
        let err = vertical_error(&thinned[seg], &thinned[seg + 1], pt);
        if err > worst {
            worst = err;
        }
    }
    worst
}

fn vertical_error(
    start: &AutomationRecordedPoint,
    end: &AutomationRecordedPoint,
    point: &AutomationRecordedPoint,
) -> f64 {
    let dt = (end.tick - start.tick) as f64;
    if dt.abs() <= f64::EPSILON {
        return (point.value - start.value).abs();
    }
    let ratio = ((point.tick - start.tick) as f64 / dt).clamp(0.0, 1.0);
    let expected = start.value + (end.value - start.value) * ratio;
    (point.value - expected).abs()
}
