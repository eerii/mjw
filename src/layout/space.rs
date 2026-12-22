use crate::geometry::{MathBoxMetrics, MathLayout};
use app_units::Au;

/// The box of an `mspace`, the requested sizes with the ascent and descent clamped to zero. Its ink
/// is its box, or a script would be placed against nothing.
/// <https://w3c.github.io/mathml-core/#space-mspace>
pub fn layout_space(width: Au, height: Au, depth: Au) -> MathLayout {
    MathLayout::from_metrics(MathBoxMetrics::new(
        width.max(Au(0)),
        height.max(Au(0)),
        depth.max(Au(0)),
    ))
}
