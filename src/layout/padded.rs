use crate::geometry::{LogicalPoint, MathBoxMetrics, MathLayout, PlacedChild};
use crate::layout::{ChildLayout, StretchTarget};
use app_units::Au;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PaddedParameters {
    pub width: PaddedLength,
    pub height: PaddedLength,
    pub depth: PaddedLength,
    pub voffset: PaddedLength,
    pub lspace: PaddedLength,
}

/// One requested parameter. The relative form adjusts the default, the inner box for the sizes and
/// zero for the offsets.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum PaddedLength {
    #[default]
    Default,
    Absolute(Au),
    Relative(Au),
}

impl PaddedLength {
    /// The requested value of the parameter, `default` being the one its attribute overrides.
    pub fn resolve(self, default: Au) -> Au {
        match self {
            Self::Default => default,
            Self::Absolute(value) => value,
            Self::Relative(adjust) => default + adjust,
        }
    }
}

/// An `mpadded` around its anonymous `mrow`. The requested parameters are taken as they are, so an
/// absolute `height` below the inner one lets the content overflow. The host supplies child 0 as
/// the layout of the anonymous inner row, including an empty slot when the element has no
/// in-flow children, and lays that inner row out with `stretch` when it is given one.
/// <https://w3c.github.io/mathml-core/#inner-box-and-requested-parameters>
/// <https://w3c.github.io/mathml-core/#layout-of-mpadded>
pub fn layout_mpadded(
    child_layout: &impl ChildLayout,
    parameters: PaddedParameters,
    stretch: Option<StretchTarget>,
) -> MathLayout {
    let child = child_layout.layout_child(0, stretch);
    let metrics = &child.metrics;
    // A negative requested size clamps to zero.
    // <https://w3c.github.io/mathml-core/#inner-box-and-requested-parameters>
    let height = parameters.height.resolve(metrics.ascent).max(Au(0));
    // The spec defaults the requested depth to the inner line-ascent, not the inner line-descent.
    // <https://w3c.github.io/mathml-core/#inner-box-and-requested-parameters>
    let depth = parameters.depth.resolve(metrics.ascent).max(Au(0));
    let voffset = parameters.voffset.resolve(Au(0));
    let lspace = parameters.lspace.resolve(Au(0)).max(Au(0));
    MathLayout {
        metrics: MathBoxMetrics {
            inline_size: parameters.width.resolve(metrics.inline_size).max(Au(0)),
            ascent: height,
            descent: depth,
            ink_ascent: voffset + metrics.ink_ascent,
            ink_descent: metrics.ink_descent - voffset,
            italic_correction: metrics.italic_correction,
            top_accent_attachment: metrics.top_accent_attachment,
        },
        children: vec![PlacedChild {
            index: 0,
            offset: LogicalPoint::new(lspace, -voffset),
        }],
        rules: Vec::new(),
        glyphs: Vec::new(),
    }
}
