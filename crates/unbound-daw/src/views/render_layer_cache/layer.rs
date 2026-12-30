use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use super::copy::{
    LAYER_LABEL_DYNAMIC_OVERLAY, LAYER_LABEL_STATIC_BACKGROUND, LAYER_LABEL_STATIC_GEOMETRY,
};
use super::dirty_region::DirtyRegionSet;
use super::fingerprint::CacheFingerprint;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CanvasLayerId {
    StaticBackground,
    StaticGeometry,
    DynamicOverlay,
}

impl CanvasLayerId {
    pub const ALL: [Self; 3] = [
        Self::StaticBackground,
        Self::StaticGeometry,
        Self::DynamicOverlay,
    ];

    #[must_use]
    pub const fn is_static(self) -> bool {
        matches!(self, Self::StaticBackground | Self::StaticGeometry)
    }

    #[must_use]
    pub const fn is_dynamic(self) -> bool {
        matches!(self, Self::DynamicOverlay)
    }

    #[must_use]
    pub const fn z_order(self) -> u8 {
        match self {
            Self::StaticBackground => 0,
            Self::StaticGeometry => 1,
            Self::DynamicOverlay => 2,
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::StaticBackground => LAYER_LABEL_STATIC_BACKGROUND,
            Self::StaticGeometry => LAYER_LABEL_STATIC_GEOMETRY,
            Self::DynamicOverlay => LAYER_LABEL_DYNAMIC_OVERLAY,
        }
    }

    #[must_use]
    pub const fn bit(self) -> u8 {
        match self {
            Self::StaticBackground => 0b001,
            Self::StaticGeometry => 0b010,
            Self::DynamicOverlay => 0b100,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct CanvasLayerMask(u8);

impl CanvasLayerMask {
    pub const NONE: Self = Self(0);
    pub const STATIC_BACKGROUND: Self = Self(CanvasLayerId::StaticBackground.bit());
    pub const STATIC_GEOMETRY: Self = Self(CanvasLayerId::StaticGeometry.bit());
    pub const DYNAMIC_OVERLAY: Self = Self(CanvasLayerId::DynamicOverlay.bit());
    pub const STATIC_ALL: Self =
        Self(CanvasLayerId::StaticBackground.bit() | CanvasLayerId::StaticGeometry.bit());
    pub const ALL: Self = Self(
        CanvasLayerId::StaticBackground.bit()
            | CanvasLayerId::StaticGeometry.bit()
            | CanvasLayerId::DynamicOverlay.bit(),
    );

    #[must_use]
    pub const fn from_layer(layer: CanvasLayerId) -> Self {
        Self(layer.bit())
    }

    #[must_use]
    pub const fn bits(self) -> u8 {
        self.0
    }

    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    #[must_use]
    pub const fn contains(self, layer: CanvasLayerId) -> bool {
        (self.0 & layer.bit()) != 0
    }

    #[must_use]
    pub const fn has_static(self) -> bool {
        (self.0 & Self::STATIC_ALL.0) != 0
    }

    #[must_use]
    pub const fn has_dynamic(self) -> bool {
        (self.0 & Self::DYNAMIC_OVERLAY.0) != 0
    }

    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub fn insert(&mut self, layer: CanvasLayerId) {
        self.0 |= layer.bit();
    }

    pub fn remove(&mut self, layer: CanvasLayerId) {
        self.0 &= !layer.bit();
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CachedCanvasLayers {
    pub(crate) fingerprint: CacheFingerprint,
    pub(crate) static_background: Vec<Draw2dCommand>,
    pub(crate) static_geometry: Vec<Draw2dCommand>,
    pub(crate) dynamic_overlay: Vec<Draw2dCommand>,
    pub(crate) dirty_regions: DirtyRegionSet,
    pub(crate) dirty_mask: CanvasLayerMask,
    pub(crate) last_access_frame: u64,
    pub(crate) static_build_count: u64,
    pub(crate) dynamic_build_count: u64,
}

impl CachedCanvasLayers {
    #[must_use]
    pub fn new(fingerprint: CacheFingerprint, canvas_bounds: Rect, frame_clock: u64) -> Self {
        Self {
            fingerprint,
            static_background: Vec::new(),
            static_geometry: Vec::new(),
            dynamic_overlay: Vec::new(),
            dirty_regions: DirtyRegionSet::new(canvas_bounds),
            dirty_mask: CanvasLayerMask::ALL,
            last_access_frame: frame_clock,
            static_build_count: 0,
            dynamic_build_count: 0,
        }
    }

    #[must_use]
    pub const fn fingerprint(&self) -> CacheFingerprint {
        self.fingerprint
    }

    #[must_use]
    pub const fn dirty_regions(&self) -> &DirtyRegionSet {
        &self.dirty_regions
    }

    #[must_use]
    pub const fn dirty_mask(&self) -> CanvasLayerMask {
        self.dirty_mask
    }

    #[must_use]
    pub const fn last_access_frame(&self) -> u64 {
        self.last_access_frame
    }

    #[must_use]
    pub const fn static_build_count(&self) -> u64 {
        self.static_build_count
    }

    #[must_use]
    pub const fn dynamic_build_count(&self) -> u64 {
        self.dynamic_build_count
    }

    #[must_use]
    pub fn layer(&self, id: CanvasLayerId) -> &[Draw2dCommand] {
        match id {
            CanvasLayerId::StaticBackground => &self.static_background,
            CanvasLayerId::StaticGeometry => &self.static_geometry,
            CanvasLayerId::DynamicOverlay => &self.dynamic_overlay,
        }
    }

    #[must_use]
    pub fn layer_slices(&self) -> [&[Draw2dCommand]; 3] {
        [
            self.static_background.as_slice(),
            self.static_geometry.as_slice(),
            self.dynamic_overlay.as_slice(),
        ]
    }

    #[must_use]
    pub fn static_command_count(&self) -> usize {
        self.static_background
            .len()
            .saturating_add(self.static_geometry.len())
    }

    #[must_use]
    pub fn dynamic_command_count(&self) -> usize {
        self.dynamic_overlay.len()
    }

    #[must_use]
    pub fn total_command_count(&self) -> usize {
        self.static_command_count()
            .saturating_add(self.dynamic_command_count())
    }

    pub fn compose_into(&self, out: &mut Vec<Draw2dCommand>) {
        out.clear();
        let total = self.total_command_count();
        if out.capacity() < total {
            out.reserve(total.saturating_sub(out.len()));
        }
        out.extend(self.static_background.iter().cloned());
        out.extend(self.static_geometry.iter().cloned());
        out.extend(self.dynamic_overlay.iter().cloned());
    }

    #[must_use]
    pub fn compose(&self) -> Vec<Draw2dCommand> {
        let mut out = Vec::with_capacity(self.total_command_count());
        self.compose_into(&mut out);
        out
    }
}
