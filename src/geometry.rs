use app_units::Au;
use euclid::{Point2D, Size2D};

use crate::font::Glyph;

#[derive(Clone, Copy, Debug)]
pub enum Logical {}

pub type LogicalPoint = Point2D<Au, Logical>;
pub type LogicalSize = Size2D<Au, Logical>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MathBoxMetrics {
    pub inline_size: Au,
    /// The distance from the top of the box to the alphabetic baseline.
    pub ascent: Au,
    pub descent: Au,
    /// The same distances for the ink of the content, which can sit inside the box.
    /// <https://w3c.github.io/mathml-core/#dfn-ink-line-ascent>
    pub ink_ascent: Au,
    pub ink_descent: Au,
    pub italic_correction: Au,
    pub top_accent_attachment: Option<Au>,
}

impl MathBoxMetrics {
    /// A box whose ink is the box itself and which carries no italic correction.
    pub fn new(inline_size: Au, ascent: Au, descent: Au) -> MathBoxMetrics {
        MathBoxMetrics {
            inline_size,
            ascent,
            descent,
            ink_ascent: ascent,
            ink_descent: descent,
            italic_correction: Au(0),
            top_accent_attachment: None,
        }
    }

    pub fn zero() -> MathBoxMetrics {
        MathBoxMetrics::new(Au(0), Au(0), Au(0))
    }

    /// These metrics for a box placed `offset` below the baseline they were measured against.
    pub fn shifted(&self, offset: Au) -> MathBoxMetrics {
        MathBoxMetrics {
            ascent: self.ascent - offset,
            descent: self.descent + offset,
            ink_ascent: self.ink_ascent - offset,
            ink_descent: self.ink_descent + offset,
            ..*self
        }
    }

    /// The box that holds both boxes on one baseline.
    pub fn union(&self, other: &MathBoxMetrics) -> MathBoxMetrics {
        MathBoxMetrics {
            inline_size: self.inline_size.max(other.inline_size),
            ascent: self.ascent.max(other.ascent),
            descent: self.descent.max(other.descent),
            ink_ascent: self.ink_ascent.max(other.ink_ascent),
            ink_descent: self.ink_descent.max(other.ink_descent),
            italic_correction: self.italic_correction.max(other.italic_correction),
            top_accent_attachment: self.top_accent_attachment,
        }
    }

    /// The centre of a table is aligned with the math axis.
    /// <https://w3c.github.io/mathml-core/#table-or-matrix-mtable>
    pub fn center_on_math_axis(mut self, axis: Au) -> MathBoxMetrics {
        let size = self.ascent + self.descent;
        let centred = size / 2 + axis;
        let shift = centred - self.ascent;
        self.ascent = centred;
        self.descent = size - centred;
        self.ink_ascent += shift;
        self.ink_descent -= shift;
        self
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlacedChild {
    /// The child's position in the in-flow list the algorithm was given.
    pub index: usize,
    pub offset: LogicalPoint,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MathRule {
    pub offset: LogicalPoint,
    pub size: LogicalSize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedGlyph {
    pub glyph: Glyph,
    pub inline: Au,
    pub baseline: Au,
}

/// Glyphs a box paints itself, such as an assembled surd. Shaping the source text cannot produce
/// them.
#[derive(Clone, Debug, PartialEq)]
pub struct MathGlyphRun {
    /// The top of the run, relative to the alphabetic baseline like the child offsets.
    pub origin: LogicalPoint,
    /// How far the run covers from `origin`, outside which the host paints ink overflow.
    pub size: LogicalSize,
    pub glyphs: Vec<PlacedGlyph>,
    /// The child whose own content this run replaces when it is that child stretched. The host
    /// paints the run instead of the child.
    pub replaces: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MathLayout {
    pub metrics: MathBoxMetrics,
    pub children: Vec<PlacedChild>,
    pub rules: Vec<MathRule>,
    pub glyphs: Vec<MathGlyphRun>,
}

impl MathLayout {
    pub fn with_children(mut self, children: Vec<PlacedChild>) -> MathLayout {
        self.children = children;
        self
    }

    /// A box with nothing of its own to paint.
    pub fn from_metrics(metrics: MathBoxMetrics) -> MathLayout {
        MathLayout {
            metrics,
            children: Vec::new(),
            rules: Vec::new(),
            glyphs: Vec::new(),
        }
    }
}
