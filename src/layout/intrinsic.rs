//! The intrinsic inline size algorithm for MathML boxes.
//! <https://w3c.github.io/mathml-core/#layout-of-mrow>

use app_units::Au;
use style::properties::ComputedValues;

use crate::dictionary::{Axis, OperatorProperties};
use crate::element::Kind;
use crate::geometry::{MathBoxMetrics, MathLayout};
use crate::layout::StretchTarget;
use crate::layout::row::{RowChild, RowParent, operator_spacing};
use crate::style::{mspace_parameters, padded_parameters};

/// The max-content inline size of one child, its italic correction, and whether it depends on
/// block constraints.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IntrinsicSize {
    pub inline_size: Au,
    /// The italic correction of a non-operator child, zero when it is not slanted.
    pub italic_correction: Au,
    pub depends_on_block_constraints: bool,
}

/// The intrinsic inline size result of a math box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IntrinsicResult {
    pub inline_size: Au,
    pub depends_on_block_constraints: bool,
}

/// The host operations the intrinsic size algorithm calls out to.
pub trait IntrinsicHost {
    /// The max-content inline size and italic correction of the in-flow child at `position`.
    fn child_size(&self, position: usize) -> Option<IntrinsicSize>;

    /// Lays out every in-flow child at the given inline container size, returning their metrics.
    fn layout_children(&mut self, inline_size: Au) -> Option<Vec<MathBoxMetrics>>;

    /// Lays out the anonymous row that wraps a square root or `mpadded`.
    fn layout_group_row(
        &mut self,
        style: &ComputedValues,
        metrics: &[MathBoxMetrics],
    ) -> MathLayout;

    /// Lays out the element's own algorithm at the intrinsic child metrics.
    fn layout_element(
        &mut self,
        style: &ComputedValues,
        kind: Kind,
        stretch: Option<StretchTarget>,
        add_space: bool,
        metrics: &[MathBoxMetrics],
    ) -> MathLayout;
}

/// The inputs describing one row to the intrinsic size algorithm.
pub struct IntrinsicRow<'a> {
    pub kind: Kind,
    pub parent: RowParent,
    pub children: &'a [RowChild],
    pub properties: &'a [Option<OperatorProperties>],
    pub add_space: bool,
    pub has_scripts: bool,
    pub stretch: Option<StretchTarget>,
}

/// The min-content and max-content inline size of a math box.
/// <https://w3c.github.io/mathml-core/#the-min-content-inline-size-and-max-content-inline-size-of-a-math-content-box>
pub fn intrinsic_inline_size<H: IntrinsicHost>(
    style: &ComputedValues,
    row: IntrinsicRow<'_>,
    host: &mut H,
) -> IntrinsicResult {
    let IntrinsicRow {
        kind,
        parent,
        children,
        properties,
        add_space,
        has_scripts,
        stretch,
    } = row;
    let mut depends_on_block_constraints = false;
    let mut child_metrics = Vec::with_capacity(children.len());
    for (position, child) in children.iter().enumerate() {
        let child_size = host.child_size(position);
        let inline_size = child_size.map_or(Au(0), |size| size.inline_size);
        let italic_correction = match child {
            RowChild::Operator { .. } => Au(0),
            RowChild::Box { .. } => child_size.map_or(Au(0), |size| size.italic_correction),
        };
        depends_on_block_constraints |=
            child_size.is_some_and(|size| size.depends_on_block_constraints);
        child_metrics.push(MathBoxMetrics {
            inline_size,
            italic_correction,
            ..MathBoxMetrics::zero()
        });
    }
    // The spacing is a fraction of the operator's own font size, and slanted children add their
    // italic correction under the same rule as the layout path.
    let mut content_size = row_inline_size(children, properties, add_space, &child_metrics);
    // A stretched operator reaches the tallest sibling, so the row needs block metrics that the
    // content sizes do not carry. Only worth laying out where an operator stretches.
    let stretches = children.iter().enumerate().any(|(position, child)| {
        matches!(child, RowChild::Operator { .. })
            && properties
                .get(position)
                .copied()
                .flatten()
                .is_some_and(|properties| {
                    properties.large_op
                        || (properties.stretchy && properties.stretch_axis == Axis::Block)
                })
    });
    // Laying a child out here needs a containing block the intrinsic pass does not have, so it
    // is only done when no child reads it. A percentage or aspect-ratio child keeps the sum.
    if stretches
        && !child_metrics.is_empty()
        && !depends_on_block_constraints
        && let Some(metrics) = host.layout_children(content_size)
    {
        child_metrics = metrics;
        content_size = row_inline_size(children, properties, add_space, &child_metrics);
    }
    // A square root or an `mpadded` wraps several children in one anonymous row, and the crate
    // reads one child for it, so the intrinsic size is the row's.
    let algorithm_kind = kind.algorithm(style, parent, children, child_metrics.len(), has_scripts);
    let grouped = match algorithm_kind {
        Kind::Radical(false) if child_metrics.len() != 1 => true,
        Kind::Padded => true,
        _ => false,
    };
    if grouped {
        let group = host.layout_group_row(style, &child_metrics);
        child_metrics = vec![group.metrics];
    }
    let content_size = match kind {
        // An `mspace` is as wide as its `width` attribute, and an `mpadded` as wide as its
        // requested width.
        Kind::Space => mspace_parameters(style).width.max(Au(0)),
        Kind::Padded => padded_parameters(style)
            .width
            .resolve(content_size)
            .max(Au(0)),
        _ => {
            // An element whose children do not fit its algorithm lays out as a row, and the
            // sum of its children's sizes is the width there is.
            if !kind.fits(child_metrics.len(), has_scripts) {
                return IntrinsicResult {
                    inline_size: content_size,
                    depends_on_block_constraints,
                };
            }
            let algorithm_kind =
                kind.algorithm(style, parent, children, child_metrics.len(), has_scripts);
            host.layout_element(style, algorithm_kind, stretch, add_space, &child_metrics)
                .metrics
                .inline_size
        }
    };
    IntrinsicResult {
        inline_size: content_size,
        depends_on_block_constraints,
    }
}

fn row_inline_size(
    children: &[RowChild],
    properties: &[Option<OperatorProperties>],
    add_space: bool,
    metrics: &[MathBoxMetrics],
) -> Au {
    let mut inline_offset = Au(0);
    let mut previous_italic = Au(0);
    for (position, child) in children.iter().enumerate() {
        let metric = metrics
            .get(position)
            .copied()
            .unwrap_or_else(MathBoxMetrics::zero);
        let italic = match child {
            RowChild::Operator { .. } => Au(0),
            RowChild::Box { .. } => metric.italic_correction,
        };
        let slanted = italic != Au(0);
        if !slanted {
            inline_offset += previous_italic;
        }
        if let RowChild::Operator {
            attributes,
            font_size,
            ..
        } = child
            && add_space
        {
            let properties = properties.get(position).copied().flatten();
            let (left, right) = operator_spacing(*font_size, properties, *attributes);
            inline_offset += left;
            inline_offset += metric.inline_size;
            inline_offset += right;
        } else {
            inline_offset += metric.inline_size;
        }
        previous_italic = if slanted { italic } else { Au(0) };
    }
    inline_offset + previous_italic
}
