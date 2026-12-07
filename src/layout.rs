pub mod fraction;
pub mod multiscripts;
pub mod padded;
pub mod radical;
pub mod row;
pub mod script;
pub mod space;
pub mod under_over;

use crate::font::MathFont;
use crate::geometry::{LogicalPoint, MathGlyphRun, MathLayout};
use app_units::Au;
use style::properties::ComputedValues;

use self::fraction::{FractionBar, layout_fraction};
use self::multiscripts::{Multiscripts, layout_multiscripts};
use self::padded::{PaddedParameters, layout_mpadded};
use self::radical::{RadicalKind, layout_radical};
use self::row::{Row, RowChild, RowParent, layout_row};
use self::script::{Script, layout_script};
use self::space::layout_space;
use self::under_over::{UnderOver, layout_under_over};

/// A rule thickness snapped to whole device pixels, so that a rule the grid would round away still
/// paints. A thickness of zero stays zero, the separate zero thickness algorithm.
/// <https://drafts.csswg.org/css-values-4/#snap-as-a-line-width>
/// <https://w3c.github.io/mathml-core/#fraction-with-zero-line-thickness>
pub fn snap_rule_thickness(thickness: Au, device_pixel: Au) -> Au {
    if thickness <= Au(0) {
        return Au(0);
    }
    let device_pixel = device_pixel.max(Au(1));
    Au(thickness.0 / device_pixel.0).max(Au(1)) * device_pixel.0
}

/// The inline offset that centres a math content box in its container. A content box wider than
/// its container hangs out of both sides.
/// <https://w3c.github.io/mathml-core/#the-top-level-math-element>
/// <https://w3c.github.io/mathml-core/#table-or-matrix-mtable>
pub fn centering_offset(container: Au, content: Au) -> Au {
    (container - content) / 2
}

/// The sizes a parent gives an operator to stretch to, the block extent the row reserved for it and
/// the inline size it must cover.
/// <https://w3c.github.io/mathml-core/#dfn-inline-stretch-size-constraint>
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StretchTarget {
    pub ascent: Au,
    pub descent: Au,
    /// The inline size an operator stretched along the inline axis covers. Zero where no parent
    /// gives it a constraint, leaving the glyph at its own size.
    pub inline: Au,
}

impl StretchTarget {
    /// Whether the target asks for nothing, leaving every glyph at its own size.
    pub fn is_empty(&self) -> bool {
        self.ascent + self.descent <= Au(0) && self.inline <= Au(0)
    }
}

pub trait ChildLayout {
    /// Lays out the child at `index` in the in-flow order. A construct may ask for the same child
    /// more than once, with and without a stretch target, so a host must treat this as repeatable.
    fn layout_child(&self, index: usize, stretch: Option<StretchTarget>) -> MathLayout;
}

pub trait TokenShaper {
    fn shape_token(&self, index: usize, text: &str, stretch: Option<StretchTarget>) -> MathLayout;
}

/// One element to lay out, with the inputs only its algorithm reads.
#[derive(Clone)]
pub enum Construct<'a> {
    Row {
        parent: RowParent,
        add_space: bool,
        children: &'a [RowChild],
    },
    Space {
        width: Au,
        ascent: Au,
        descent: Au,
    },
    Padded(PaddedParameters),
    Multiscripts(Multiscripts),
    Fraction(FractionBar),
    Script(Script<'a>),
    Radical {
        kind: RadicalKind,
        device_pixel: Au,
    },
    UnderOver(UnderOver<'a>),
}

pub fn layout<C: ChildLayout + TokenShaper>(
    style: &ComputedValues,
    font: &impl MathFont,
    construct: Construct<'_>,
    children: &C,
) -> MathLayout {
    match construct {
        Construct::Row {
            parent,
            add_space,
            children: row_children,
        } => layout_row(
            style,
            font,
            Row {
                parent,
                add_space,
                children: row_children,
            },
            children,
            children,
        ),
        Construct::Space {
            width,
            ascent,
            descent,
        } => layout_space(width, ascent, descent),
        Construct::Padded(parameters) => layout_mpadded(children, parameters),
        Construct::Multiscripts(multiscripts) => {
            layout_multiscripts(style, font, children, multiscripts)
        }
        Construct::Fraction(bar) => layout_fraction(style, font, bar, children),
        Construct::Script(script) => layout_script(style, font, children, script),
        Construct::Radical { kind, device_pixel } => {
            layout_radical(style, font, device_pixel, children, kind)
        }
        Construct::UnderOver(under_over) => layout_under_over(style, font, children, under_over),
    }
}

/// The glyph runs a child paints, moved to its place in the parent and marked as replacing that
/// child: a host paints the run instead of the child's own content. A run that already replaced a
/// grandchild is retargeted to the child, because a run's `replaces` is a position in its own row.
pub fn push_runs(glyphs: &mut Vec<MathGlyphRun>, child: &MathLayout, index: usize, x: Au, y: Au) {
    glyphs.extend(child.glyphs.iter().map(|run| MathGlyphRun {
        origin: LogicalPoint::new(run.origin.x + x, run.origin.y + y),
        size: run.size,
        glyphs: run.glyphs.clone(),
        replaces: Some(index),
    }));
}
