use crate::stretch::{
    ElasticStretchConfig, ElasticStretchEngine, StretchError, TransientMarker, WarpMap,
    render_elastic_offline,
};

pub fn verify_elastic_rt_offline_parity(
    src_l: &[f32],
    src_r: &[f32],
    config: ElasticStretchConfig,
    warp_map: &WarpMap,
    transients: &[TransientMarker],
    block_sizes: &[usize],
) -> Result<f32, StretchError> {
    let (off_l, off_r) =
        render_elastic_offline(src_l, src_r, config, warp_map.clone(), transients)?;
    let total = off_l.len().min(off_r.len());
    let mut engine = ElasticStretchEngine::new(config, warp_map.clone(), transients)?;
    let mut rt_l = vec![0.0_f32; total];
    let mut rt_r = vec![0.0_f32; total];

    let fallback = [256_usize];
    let pattern = if block_sizes.is_empty() {
        &fallback[..]
    } else {
        block_sizes
    };

    let mut pos = 0;
    let mut idx = 0;
    while pos < total {
        let bs = pattern[idx % pattern.len()].max(1).min(total - pos);
        engine.render_block(
            src_l,
            src_r,
            &mut rt_l[pos..pos + bs],
            &mut rt_r[pos..pos + bs],
        );
        pos += bs;
        idx += 1;
    }

    let mut max_diff = 0.0_f32;
    for i in 0..total {
        if !rt_l[i].is_finite()
            || !rt_r[i].is_finite()
            || !off_l[i].is_finite()
            || !off_r[i].is_finite()
        {
            return Err(StretchError::InvalidParameter {
                name: "rendered_sample",
                value: f64::NAN,
            });
        }
        max_diff = max_diff.max((rt_l[i] - off_l[i]).abs());
        max_diff = max_diff.max((rt_r[i] - off_r[i]).abs());
    }
    Ok(max_diff)
}
