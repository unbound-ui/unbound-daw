use super::*;

#[test]
fn lod_selection_and_hysteresis_stability() {
    let config = LodLadderConfig::new(1.0, 10, 0.15).ok();
    assert!(config.is_some());
    if let Some(cfg) = config {
        let l0 = cfg.select_lod(0.5, None).ok();
        assert_eq!(l0.map(|l| (l.level, l.samples_per_pixel)), Some((0, 1)));

        let l2 = cfg.select_lod(4.2, None).ok();
        assert_eq!(l2.map(|l| (l.level, l.samples_per_pixel)), Some((2, 4)));

        let stay_l2 = cfg.select_lod(3.6, Some(2)).ok();
        assert_eq!(stay_l2.map(|l| l.level), Some(2));

        let drop_l1 = cfg.select_lod(3.0, Some(2)).ok();
        assert_eq!(drop_l1.map(|l| l.level), Some(1));

        let clamped = cfg.select_lod(999999.0, None).ok();
        assert_eq!(clamped.map(|l| l.level), Some(10));

        assert!(cfg.select_lod(0.0, None).is_err());
        assert!(cfg.select_lod(f64::NAN, None).is_err());
        assert!(cfg.samples_per_pixel_for_level(11).is_err());
    }
    assert!(LodLadderConfig::new(0.0, 10, 0.1).is_err());
    assert!(LodLadderConfig::new(1.0, 31, 0.1).is_err());
    assert!(LodLadderConfig::new(1.0, 10, 0.6).is_err());
}

#[test]
fn tile_coordinate_alignment_and_viewport_span() {
    let grid = TileGridConfig::new(256, 2000, 8).ok();
    assert!(grid.is_some());
    if let Some(g) = grid {
        assert_eq!(g.samples_per_tile(0).ok(), Some(256));
        assert_eq!(g.samples_per_tile(2).ok(), Some(1024));
        assert_eq!(g.align_tile_index(0, 0).ok(), Some(0));
        assert_eq!(g.align_tile_index(255, 0).ok(), Some(0));
        assert_eq!(g.align_tile_index(256, 0).ok(), Some(1));
        assert_eq!(g.align_tile_index(-1, 0).ok(), Some(-1));

        let span = g.tile_span(7, 0, 0, 7).ok();
        assert_eq!(
            span.map(|s| (s.start_sample, s.end_sample, s.pixel_width)),
            Some((1792, 2000, 208))
        );
        assert_eq!(g.estimate_tile_bytes(208).ok(), Some(1664));

        let visible = g.visible_tiles_for_viewport(7, 0, 0, 250, 600).ok();
        let indices: Vec<i64> = visible
            .unwrap_or_default()
            .into_iter()
            .map(|s| s.key.tile_index)
            .collect();
        assert_eq!(indices, vec![0, 1, 2]);
        assert_eq!(g.max_tile_index(0).ok(), Some(7));
        assert!(g.visible_tiles_for_viewport(7, 0, 0, 500, 500).is_err());
    }
    assert!(TileGridConfig::new(0, 100, 8).is_err());
    assert!(TileGridConfig::new(256, -5, 8).is_err());
}

#[test]
fn lru_eviction_and_viewport_pin_protection() {
    let budget = CacheBudget::new(300, 200).ok();
    assert!(budget.is_some());
    if let Some(b) = budget {
        let mut cache = TileEvictionCache::new(b);
        let k0 = TileKey::new(1, 0, 0, 0);
        let k1 = TileKey::new(1, 0, 0, 1);
        let k2 = TileKey::new(1, 0, 0, 2);
        let k3 = TileKey::new(1, 0, 0, 3);

        assert!(
            cache
                .insert_or_promote(k0, 100, 100, CacheTier::Vram, 0)
                .is_ok()
        );
        assert!(
            cache
                .insert_or_promote(k1, 100, 100, CacheTier::Vram, 0)
                .is_ok()
        );
        assert!(
            cache
                .insert_or_promote(k2, 100, 0, CacheTier::Memory, 0)
                .is_ok()
        );

        let mut pins = BTreeSet::new();
        pins.insert(k0);
        cache.set_viewport_pins(&pins);
        assert!(cache.is_pinned(&k0));

        let dec = cache
            .insert_or_promote(k3, 100, 100, CacheTier::Vram, 0)
            .ok();
        assert!(dec.is_some());
        if let Some(d) = dec {
            assert!(d.demoted_from_vram.contains(&k1));
            assert!(d.evicted_from_memory.contains(&k1));
            assert!(!d.blocked_by_pins);
        }
        assert!(cache.contains(&k0));
        assert!(!cache.contains(&k1));
        assert!(cache.contains(&k2));
        assert!(cache.contains(&k3));

        assert!(cache.access_tile(&k2).is_some());
        assert!(cache.access_tile(&k1).is_none());
        let st = cache.stats();
        assert_eq!(st.hit_count, 1);
        assert_eq!(st.miss_count, 1);
        assert!((st.hit_ratio() - 0.5).abs() < 1e-6);

        let far = TileKey::new(1, 0, 5, 0);
        let _ = cache.remove_tile(&k2);
        assert!(
            cache
                .insert_or_promote(far, 50, 0, CacheTier::Memory, 5)
                .is_ok()
        );
        let far_dec = cache.evict_far_lod_tiles(0, 2);
        assert_eq!(far_dec.evicted_from_memory, vec![far]);
        assert!(cache.require_tile(&far).is_err());

        assert!(
            cache
                .insert_or_promote(k1, 500, 0, CacheTier::Memory, 0)
                .is_err()
        );
    }
    assert!(CacheBudget::new(0, 100).is_err());
}

#[test]
fn scroll_prefetch_queue_ordering_and_stale_cancellation() {
    let budget = CacheBudget::new(1024, 1024).ok();
    let policy = PrefetchPolicy::new(3, 1, 32, true).ok();
    assert!(budget.is_some() && policy.is_some());
    if let (Some(b), Some(p)) = (budget, policy) {
        let cache = TileEvictionCache::new(b);
        let mut pq = PrefetchQueue::new(p);
        let vp = ViewportWindow::new(1, 0, 1, 4, 5, 120.0).ok();
        assert!(vp.is_some());
        if let Some(viewport) = vp {
            assert_eq!(viewport.scroll_direction(), ScrollDirection::Forward);
            let added = pq.plan_for_viewport(&viewport, &cache, 20, 6);
            assert!(added > 0);
            assert!(!pq.is_empty());

            let ordered = pq.drain_ordered();
            assert_eq!(
                ordered.first().map(|r| (r.priority, r.key.tile_index)),
                Some((PrefetchPriority::Immediate, 4))
            );
            assert!(
                ordered
                    .iter()
                    .any(|r| r.priority == PrefetchPriority::Directional && r.key.tile_index == 6)
            );
            assert!(
                ordered
                    .iter()
                    .any(|r| r.priority == PrefetchPriority::Adjacent && r.key.tile_index == 3)
            );
            assert!(ordered.iter().any(|r| r.priority == PrefetchPriority::CoarseFallback && r.key.lod_level == 2));

            let _ = pq.plan_for_viewport(&viewport, &cache, 20, 6);
            let jumped = ViewportWindow::new(1, 0, 1, 15, 16, -80.0).ok();
            assert!(jumped.is_some());
            if let Some(jvp) = jumped {
                assert_eq!(jvp.scroll_direction(), ScrollDirection::Backward);
                let canceled = pq.cancel_stale(&jvp, 2);
                assert!(canceled > 0);
            }
            pq.clear();
            assert!(pq.is_empty());
        }
    }
    assert!(PrefetchPolicy::new(2, 1, 0, false).is_err());
    assert!(ViewportWindow::new(1, 0, 0, 5, 4, 0.0).is_err());
}

#[test]
fn coordinator_end_to_end_and_error_messages_chinese() {
    let lod = LodLadderConfig::default();
    let grid = TileGridConfig::default_for_peaks(4096).ok();
    let budget = CacheBudget::new(8192, 4096).ok();
    let policy = PrefetchPolicy::default();
    assert!(grid.is_some() && budget.is_some());
    if let (Some(g), Some(b)) = (grid, budget) {
        let mut coord = WaveformLodTileCoordinator::new(lod, g, b, policy);
        let first = coord.update_viewport(9, 0, 2.0, 0, 1024, 50.0).ok();
        assert!(first.is_some());
        if let Some(rep) = first {
            assert_eq!(rep.selected_lod_level, 1);
            assert_eq!(rep.samples_per_pixel, 2);
            assert_eq!(rep.cache_hits, 0);
            assert_eq!(rep.cache_misses, rep.visible_tiles.len());
            assert!(rep.prefetched_queued > 0);
            if let Some(first_key) = rep.visible_tiles.first().copied() {
                assert!(
                    coord
                        .cache_mut()
                        .insert_or_promote(first_key, 256, 256, CacheTier::Vram, 1)
                        .is_ok()
                );
            }
        }
        let second = coord.update_viewport(9, 0, 2.0, 0, 1024, 0.0).ok();
        assert_eq!(second.map(|r| r.cache_hits), Some(1));
    }

    let err_msg = WaveformLodSpecError::InvalidTileWidth { tile_width_px: 0 }.to_string();
    assert!(err_msg.contains("瓦片像素宽度非法"));
}
