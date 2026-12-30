use crate::notation_layout::gourlay::MeasureSpacingMetrics;
use crate::notation_layout::input_contract::{LayoutConfig, LayoutMode};

#[derive(Debug, Clone, PartialEq)]
pub struct BrokenSystemPlan {
    pub system_index: usize,
    pub measure_range: (usize, usize),
    pub measure_widths: Vec<f32>,
    pub prefix_width: f32,
    pub target_width: f32,
    pub justified_width: f32,
    pub is_last_system: bool,
}

fn system_target_width(system_index: usize, config: &LayoutConfig) -> f32 {
    let base = config.usable_width_sp();
    if system_index == 0 {
        (base - config.first_system_indent_sp).max(16.0)
    } else {
        base
    }
}

fn line_badness(
    natural_width: f32,
    total_stretch: f32,
    target_width: f32,
    is_last: bool,
    config: &LayoutConfig,
) -> f64 {
    let diff = target_width - natural_width;
    if is_last {
        if diff < 0.0 {
            let compress = f64::from((-diff) / total_stretch.max(0.5));
            return compress * compress * 80.0;
        }
        let fill_ratio = natural_width / target_width.max(1.0);
        if fill_ratio >= config.last_system_justify_threshold {
            let stretch = f64::from(diff / total_stretch.max(0.5));
            return stretch * stretch * 4.0;
        }
        let underfill = f64::from(config.last_system_justify_threshold - fill_ratio);
        return underfill * underfill * 2.0;
    }

    let ratio = f64::from(diff.abs() / total_stretch.max(0.5));
    if diff < 0.0 {
        ratio * ratio * 50.0 + 10.0
    } else {
        ratio * ratio * 18.0
    }
}

pub fn break_measures_into_systems(
    metrics: &[MeasureSpacingMetrics],
    prefix_widths: &[f32],
    config: &LayoutConfig,
) -> Vec<BrokenSystemPlan> {
    if metrics.is_empty() {
        return Vec::new();
    }

    if config.mode == LayoutMode::Scroll {
        let prefix = prefix_widths.first().copied().unwrap_or(0.0);
        let widths: Vec<f32> = metrics.iter().map(|m| m.ideal_width).collect();
        let total = prefix + widths.iter().sum::<f32>();
        return vec![BrokenSystemPlan {
            system_index: 0,
            measure_range: (0, metrics.len()),
            measure_widths: widths,
            prefix_width: prefix,
            target_width: total,
            justified_width: total,
            is_last_system: true,
        }];
    }

    let n = metrics.len();
    let mut dp = vec![f64::INFINITY; n + 1];
    let mut next_break = vec![n; n + 1];
    dp[n] = 0.0;

    for i in (0..n).rev() {
        let approx_target = if i == 0 {
            system_target_width(0, config)
        } else {
            config.usable_width_sp()
        };
        let prefix = prefix_widths.get(i).copied().unwrap_or(0.0);
        let avail = (approx_target - prefix).max(8.0);

        let mut sum_ideal = 0.0_f32;
        let mut sum_min = 0.0_f32;
        let mut sum_stretch = 0.0_f32;

        for j in (i + 1)..=n {
            let m = &metrics[j - 1];
            sum_ideal += m.ideal_width;
            sum_min += m.min_width;
            sum_stretch += m.stretchability;

            if j > i + 1 && sum_min > avail * 1.15 {
                break;
            }

            let is_last = j == n;
            let cost = line_badness(sum_ideal, sum_stretch, avail, is_last, config) + dp[j];
            if cost < dp[i] {
                dp[i] = cost;
                next_break[i] = j;
            }
        }
    }

    let mut plans = Vec::new();
    let mut start = 0_usize;
    let mut sys_idx = 0_usize;

    while start < n {
        let end = next_break[start].max(start + 1).min(n);
        let is_last = end == n;
        let prefix = prefix_widths.get(start).copied().unwrap_or(0.0);
        let target_width = system_target_width(sys_idx, config);
        let target_measures_w = (target_width - prefix).max(8.0);

        let slice = &metrics[start..end];
        let sum_ideal: f32 = slice.iter().map(|m| m.ideal_width).sum();
        let sum_stretch: f32 = slice.iter().map(|m| m.stretchability).sum::<f32>().max(0.5);
        let fill_ratio = sum_ideal / target_measures_w;
        let should_justify = !is_last || fill_ratio >= config.last_system_justify_threshold;

        let mut widths = Vec::with_capacity(slice.len());
        if should_justify {
            let delta = target_measures_w - sum_ideal;
            let mut acc = 0.0_f32;
            for (k, m) in slice.iter().enumerate() {
                if k + 1 == slice.len() {
                    let exact = (target_measures_w - acc).max(m.min_width * 0.5);
                    widths.push(exact);
                } else {
                    let share = m.stretchability / sum_stretch;
                    let w = (m.ideal_width + delta * share).max(m.min_width * 0.5);
                    acc += w;
                    widths.push(w);
                }
            }
            let sum_w: f32 = widths.iter().sum();
            let err = target_measures_w - sum_w;
            if let Some(last_w) = widths.last_mut() {
                *last_w += err;
            }
        } else {
            for m in slice {
                widths.push(m.ideal_width);
            }
        }

        let justified_width = prefix + widths.iter().sum::<f32>();
        plans.push(BrokenSystemPlan {
            system_index: sys_idx,
            measure_range: (start, end),
            measure_widths: widths,
            prefix_width: prefix,
            target_width,
            justified_width,
            is_last_system: is_last,
        });

        start = end;
        sys_idx += 1;
    }

    plans
}
