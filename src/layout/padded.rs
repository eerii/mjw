use crate::geometry::{LogicalPoint, MathBoxMetrics, MathLayout, PlacedChild};
use crate::layout::ChildLayout;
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
/// absolute `height` below the inner one lets the content overflow.
/// <https://w3c.github.io/mathml-core/#inner-box-and-requested-parameters>
/// <https://w3c.github.io/mathml-core/#layout-of-mpadded>
pub fn layout_mpadded(child_layout: &impl ChildLayout, parameters: PaddedParameters) -> MathLayout {
    let child = child_layout.layout_child(0, None);
    let metrics = &child.metrics;
    // A negative requested size clamps to zero.
    // <https://w3c.github.io/mathml-core/#inner-box-and-requested-parameters>
    let height = parameters.height.resolve(metrics.ascent).max(Au(0));
    // TODO: the spec would give an `mpadded` with no attributes the depth of its height. The inner
    // line-descent keeps the child's box, as the reftests and both engines do, so the text needs fixing.
    let depth = parameters.depth.resolve(metrics.descent).max(Au(0));
    let voffset = parameters.voffset.resolve(Au(0));
    let lspace = parameters.lspace.resolve(Au(0)).max(Au(0));
    MathLayout {
        metrics: MathBoxMetrics {
            inline_size: parameters.width.resolve(metrics.inline_size),
            ascent: height,
            descent: depth,
            ink_ascent: (voffset + metrics.ink_ascent).max(Au(0)),
            ink_descent: (metrics.ink_descent - voffset).max(Au(0)),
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
