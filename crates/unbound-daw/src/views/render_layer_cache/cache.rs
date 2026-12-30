use std::collections::BTreeMap;

use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use super::copy::{
    CACHE_STATUS_HIT_LABEL, CACHE_STATUS_IDLE, CACHE_STATUS_MISS_LABEL, CACHE_STATUS_REUSE_PREFIX,
};
use super::fingerprint::CacheFingerprint;
use super::layer::{CachedCanvasLayers, CanvasLayerId, CanvasLayerMask};

pub const DEFAULT_MAX_CACHED_CANVASES: usize = 32;
pub const DEFAULT_MAX_TOTAL_COMMANDS: usize = 250_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayeredCacheConfig {
    pub max_canvases: usize,
    pub max_total_commands: usize,
}

impl LayeredCacheConfig {
    #[must_use]
    pub const fn new(max_canvases: usize, max_total_commands: usize) -> Self {
        Self {
            max_canvases: if max_canvases == 0 { 1 } else { max_canvases },
            max_total_commands: if max_total_commands == 0 {
                1
            } else {
                max_total_commands
            },
        }
    }

    #[must_use]
    pub const fn with_defaults() -> Self {
        Self {
            max_canvases: DEFAULT_MAX_CACHED_CANVASES,
            max_total_commands: DEFAULT_MAX_TOTAL_COMMANDS,
        }
    }
}

impl Default for LayeredCacheConfig {
    fn default() -> Self {
        Self::with_defaults()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LayerCacheStats {
    pub hit_count: u64,
    pub miss_count: u64,
    pub eviction_count: u64,
    pub invalidation_count: u64,
    pub dynamic_update_count: u64,
    pub full_dirty_fallback_count: u64,
}

impl LayerCacheStats {
    #[must_use]
    pub const fn total_lookups(&self) -> u64 {
        self.hit_count.saturating_add(self.miss_count)
    }

    #[must_use]
    pub fn hit_rate(&self) -> f64 {
        let total = self.total_lookups();
        if total == 0 {
            0.0
        } else {
            self.hit_count as f64 / total as f64
        }
    }

    #[must_use]
    pub fn format_status_summary(&self) -> String {
        if self.total_lookups() == 0 {
            return CACHE_STATUS_IDLE.to_string();
        }
        let pct = self.hit_rate() * 100.0;
        format!(
            "{CACHE_STATUS_REUSE_PREFIX} {pct:.1}% · {CACHE_STATUS_HIT_LABEL} {} 次 · {CACHE_STATUS_MISS_LABEL} {} 次",
            self.hit_count, self.miss_count
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameResolveOutcome {
    pub static_cache_hit: bool,
    pub rebuilt_layers: CanvasLayerMask,
    pub static_command_count: usize,
    pub dynamic_command_count: usize,
    pub total_command_count: usize,
}

#[derive(Debug, Clone)]
pub struct LayeredDrawCache {
    entries: BTreeMap<u64, CachedCanvasLayers>,
    config: LayeredCacheConfig,
    stats: LayerCacheStats,
    frame_clock: u64,
    total_cached_commands: usize,
}

impl Default for LayeredDrawCache {
    fn default() -> Self {
        Self::with_default_config()
    }
}

impl LayeredDrawCache {
    #[must_use]
    pub fn new(config: LayeredCacheConfig) -> Self {
        Self {
            entries: BTreeMap::new(),
            config: LayeredCacheConfig::new(config.max_canvases, config.max_total_commands),
            stats: LayerCacheStats::default(),
            frame_clock: 0,
            total_cached_commands: 0,
        }
    }

    #[must_use]
    pub fn with_default_config() -> Self {
        Self::new(LayeredCacheConfig::with_defaults())
    }

    #[must_use]
    pub const fn config(&self) -> LayeredCacheConfig {
        self.config
    }

    #[must_use]
    pub const fn stats(&self) -> &LayerCacheStats {
        &self.stats
    }

    #[must_use]
    pub const fn hit_count(&self) -> u64 {
        self.stats.hit_count
    }

    #[must_use]
    pub const fn miss_count(&self) -> u64 {
        self.stats.miss_count
    }

    #[must_use]
    pub fn hit_rate(&self) -> f64 {
        self.stats.hit_rate()
    }

    #[must_use]
    pub fn canvas_count(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub const fn total_cached_commands(&self) -> usize {
        self.total_cached_commands
    }

    #[must_use]
    pub fn get(&self, canvas_id: u64) -> Option<&CachedCanvasLayers> {
        self.entries.get(&canvas_id)
    }

    #[must_use]
    pub fn layer_slices(&self, canvas_id: u64) -> Option<[&[Draw2dCommand]; 3]> {
        self.entries
            .get(&canvas_id)
            .map(CachedCanvasLayers::layer_slices)
    }

    pub fn invalidate_canvas(&mut self, canvas_id: u64) {
        if let Some(entry) = self.entries.get_mut(&canvas_id) {
            entry.dirty_mask = CanvasLayerMask::ALL;
            entry.dirty_regions.mark_full_dirty();
            self.stats.invalidation_count = self.stats.invalidation_count.saturating_add(1);
        }
    }

    pub fn invalidate_layer(&mut self, canvas_id: u64, layer: CanvasLayerId) {
        if let Some(entry) = self.entries.get_mut(&canvas_id) {
            entry.dirty_mask.insert(layer);
            if layer.is_static() {
                self.stats.invalidation_count = self.stats.invalidation_count.saturating_add(1);
            }
        }
    }

    pub fn invalidate_all(&mut self) {
        if self.entries.is_empty() {
            return;
        }
        for entry in self.entries.values_mut() {
            entry.dirty_mask = CanvasLayerMask::ALL;
            entry.dirty_regions.mark_full_dirty();
        }
        self.stats.invalidation_count = self
            .stats
            .invalidation_count
            .saturating_add(self.entries.len() as u64);
    }

    pub fn mark_dirty_region(&mut self, canvas_id: u64, rect: Rect) {
        if let Some(entry) = self.entries.get_mut(&canvas_id) {
            let before_overflow = entry.dirty_regions.overflow_count();
            entry.dirty_regions.mark_rect(rect);
            let after_overflow = entry.dirty_regions.overflow_count();
            if after_overflow > before_overflow {
                self.stats.full_dirty_fallback_count = self
                    .stats
                    .full_dirty_fallback_count
                    .saturating_add(after_overflow.saturating_sub(before_overflow));
            }
            entry.dirty_mask.insert(CanvasLayerId::DynamicOverlay);
        }
    }

    pub fn remove_canvas(&mut self, canvas_id: u64) -> bool {
        if let Some(removed) = self.entries.remove(&canvas_id) {
            self.total_cached_commands = self
                .total_cached_commands
                .saturating_sub(removed.total_command_count());
            true
        } else {
            false
        }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.total_cached_commands = 0;
    }

    pub fn resolve_frame<FStaticBg, FStaticGeo, FDynamic>(
        &mut self,
        canvas_id: u64,
        fingerprint: CacheFingerprint,
        canvas_bounds: Rect,
        build_static_bg: FStaticBg,
        build_static_geo: FStaticGeo,
        build_dynamic: FDynamic,
    ) -> FrameResolveOutcome
    where
        FStaticBg: FnOnce(&mut Vec<Draw2dCommand>),
        FStaticGeo: FnOnce(&mut Vec<Draw2dCommand>),
        FDynamic: FnOnce(&mut Vec<Draw2dCommand>),
    {
        self.frame_clock = self.frame_clock.saturating_add(1);
        let clock = self.frame_clock;

        let can_hit_static = self.entries.get(&canvas_id).is_some_and(|entry| {
            entry.fingerprint.matches_static(&fingerprint) && !entry.dirty_mask.has_static()
        });

        if can_hit_static && let Some(entry) = self.entries.get_mut(&canvas_id) {
            let prev_dynamic = entry.dynamic_command_count();
            entry.dynamic_overlay.clear();
            build_dynamic(&mut entry.dynamic_overlay);
            let new_dynamic = entry.dynamic_command_count();

            self.total_cached_commands = self
                .total_cached_commands
                .saturating_sub(prev_dynamic)
                .saturating_add(new_dynamic);
            entry.last_access_frame = clock;
            entry.dynamic_build_count = entry.dynamic_build_count.saturating_add(1);
            entry.dirty_mask = CanvasLayerMask::NONE;
            entry.dirty_regions.clear();

            self.stats.hit_count = self.stats.hit_count.saturating_add(1);
            self.stats.dynamic_update_count = self.stats.dynamic_update_count.saturating_add(1);

            let outcome = FrameResolveOutcome {
                static_cache_hit: true,
                rebuilt_layers: CanvasLayerMask::DYNAMIC_OVERLAY,
                static_command_count: entry.static_command_count(),
                dynamic_command_count: new_dynamic,
                total_command_count: entry.total_command_count(),
            };
            self.enforce_capacity_preserving(canvas_id);
            return outcome;
        }

        let had_existing = self.entries.contains_key(&canvas_id);
        let prev_total = self
            .entries
            .get(&canvas_id)
            .map_or(0, CachedCanvasLayers::total_command_count);

        let entry = self
            .entries
            .entry(canvas_id)
            .or_insert_with(|| CachedCanvasLayers::new(fingerprint, canvas_bounds, clock));

        let fingerprint_changed = !entry.fingerprint.matches_static(&fingerprint);
        entry.static_background.clear();
        build_static_bg(&mut entry.static_background);
        entry.static_geometry.clear();
        build_static_geo(&mut entry.static_geometry);
        entry.dynamic_overlay.clear();
        build_dynamic(&mut entry.dynamic_overlay);

        entry.fingerprint = fingerprint;
        entry.dirty_regions.resize_bounds(canvas_bounds);
        entry.dirty_regions.clear();
        entry.dirty_mask = CanvasLayerMask::NONE;
        entry.last_access_frame = clock;
        entry.static_build_count = entry.static_build_count.saturating_add(1);
        entry.dynamic_build_count = entry.dynamic_build_count.saturating_add(1);

        let new_total = entry.total_command_count();
        let static_count = entry.static_command_count();
        let dynamic_count = entry.dynamic_command_count();

        self.total_cached_commands = self
            .total_cached_commands
            .saturating_sub(prev_total)
            .saturating_add(new_total);
        self.stats.miss_count = self.stats.miss_count.saturating_add(1);
        self.stats.dynamic_update_count = self.stats.dynamic_update_count.saturating_add(1);
        if had_existing && fingerprint_changed {
            self.stats.invalidation_count = self.stats.invalidation_count.saturating_add(1);
        }

        self.enforce_capacity_preserving(canvas_id);

        FrameResolveOutcome {
            static_cache_hit: false,
            rebuilt_layers: CanvasLayerMask::ALL,
            static_command_count: static_count,
            dynamic_command_count: dynamic_count,
            total_command_count: new_total,
        }
    }

    pub fn compose_canvas(&self, canvas_id: u64, out: &mut Vec<Draw2dCommand>) -> bool {
        if let Some(entry) = self.entries.get(&canvas_id) {
            entry.compose_into(out);
            true
        } else {
            out.clear();
            false
        }
    }

    #[must_use]
    pub fn compose_canvas_owned(&self, canvas_id: u64) -> Vec<Draw2dCommand> {
        self.entries
            .get(&canvas_id)
            .map(CachedCanvasLayers::compose)
            .unwrap_or_default()
    }

    fn enforce_capacity_preserving(&mut self, protected_canvas_id: u64) {
        loop {
            let over_canvas_limit = self.entries.len() > self.config.max_canvases;
            let over_command_limit = self.total_cached_commands > self.config.max_total_commands
                && self.entries.len() > 1;
            if !over_canvas_limit && !over_command_limit {
                break;
            }
            let victim_id = self
                .entries
                .iter()
                .filter(|&(&id, _)| id != protected_canvas_id)
                .min_by_key(|&(&id, entry)| (entry.last_access_frame, id))
                .map(|(&id, _)| id);

            let Some(evict_id) = victim_id else {
                break;
            };
            if let Some(removed) = self.entries.remove(&evict_id) {
                self.total_cached_commands = self
                    .total_cached_commands
                    .saturating_sub(removed.total_command_count());
                self.stats.eviction_count = self.stats.eviction_count.saturating_add(1);
            } else {
                break;
            }
        }
    }
}
