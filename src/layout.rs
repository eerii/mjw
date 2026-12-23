pub mod fraction;
pub mod intrinsic;
pub mod multiscripts;
pub mod padded;
pub mod radical;
pub mod row;
pub mod script;
pub mod space;
pub mod under_over;

use crate::dictionary::OperatorProperties;
use crate::element::Kind;
use crate::font::{Glyph, MathFont};
use crate::geometry::{LogicalPoint, MathGlyphRun, MathLayout};
use app_units::Au;
use style::properties::ComputedValues;

use self::fraction::{FractionBar, layout_fraction, stretch_fraction};
use self::multiscripts::{Multiscripts, layout_multiscripts};
use self::padded::layout_mpadded;
use self::radical::{RadicalKind, layout_radical};
use self::row::{Row, RowChild, RowParent, layout_row};
use self::script::{Script, layout_script};
use self::space::layout_space;
use self::under_over::{UnderOver, UnderOverFlags, layout_under_over};
use crate::style::{fraction_rule_thickness, is_cramped, mspace_parameters, padded_parameters};

/// A rule thickness snapped to whole device pixels.
/// <https://w3c.github.io/mathml-core/#fraction-with-zero-line-thickness>
pub fn snap_rule_thickness(thickness: Au, device_pixel: Au) -> Au {
    if thickness <= Au(0) {
        return Au(0);
    }
    let device_pixel = device_pixel.max(Au(1));
    Au(thickness.0 / device_pixel.0).max(Au(1)) * device_pixel.0
}

/// The inline offset that centres a math content box in its container.
/// <https://w3c.github.io/mathml-core/#the-top-level-math-element>
pub fn centering_offset(container: Au, content: Au) -> Au {
    (container - content) / 2
}

/// The inline offset of math content in its container.
/// <https://w3c.github.io/mathml-core/#the-top-level-math-element>
pub fn content_offset(kind: Kind, is_math: bool, in_cell: bool, container: Au, content: Au) -> Au {
    let centres = matches!(kind, Kind::Fraction | Kind::UnderOver(..));
    if !is_math && !centres && !in_cell {
        return Au(0);
    }
    let offset = centering_offset(container, content);
    if in_cell || centres {
        offset
    } else {
        offset.max(Au(0))
    }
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
pub struct Element<'a> {
    pub kind: Kind,
    pub parent: RowParent,
    pub row_children: &'a [RowChild],
    pub properties: &'a [Option<OperatorProperties>],
    pub scripts: Option<Multiscripts>,
    pub base_glyph: Option<Glyph>,
    pub under_over_flags: UnderOverFlags,
    pub add_space: bool,
    pub stretch: Option<StretchTarget>,
    pub device_pixel: Au,
    pub containing_inline_size: Option<Au>,
}

/// Lays out the element described by `element`.
pub fn layout_element<C: ChildLayout + TokenShaper>(
    style: &ComputedValues,
    font: &impl MathFont,
    element: Element<'_>,
    children: &C,
) -> MathLayout {
    let Element {
        kind,
        parent,
        row_children,
        properties,
        scripts,
        base_glyph,
        under_over_flags,
        add_space,
        stretch,
        device_pixel,
        containing_inline_size,
    } = element;
    match kind {
        Kind::Row => layout_row(
            style,
            font,
            Row {
                parent,
                add_space,
                children: row_children,
                stretch,
            },
            children,
            children,
        ),
        Kind::Space => {
            let parameters = mspace_parameters(style);
            layout_space(parameters.width, parameters.ascent, parameters.descent)
        }
        Kind::Padded => layout_mpadded(children, padded_parameters(style), stretch),
        Kind::Multiscripts => match scripts {
            Some(mut scripts) => {
                scripts.base_glyph = base_glyph;
                scripts.base_properties = properties.first().copied().flatten();
                layout_multiscripts(style, font, children, scripts, stretch)
            }
            None => layout_row(
                style,
                font,
                Row {
                    parent,
                    add_space,
                    children: row_children,
                    stretch,
                },
                children,
                children,
            ),
        },
        Kind::Fraction => {
            let mut layout = layout_fraction(
                style,
                font,
                FractionBar {
                    thickness: fraction_rule_thickness(style, font),
                    device_pixel,
                },
                children,
                stretch,
            );
            if let Some(target) = containing_inline_size {
                stretch_fraction(&mut layout, target);
            }
            layout
        }
        Kind::Script(kind) => layout_script(
            style,
            font,
            children,
            Script {
                kind,
                properties,
                base_glyph,
                stretch,
                cramped: is_cramped(style),
            },
        ),
        Kind::Radical(has_index) => layout_radical(
            style,
            font,
            device_pixel,
            children,
            if has_index {
                RadicalKind::Root
            } else {
                RadicalKind::SquareRoot
            },
        ),
        Kind::UnderOver(kind) => layout_under_over(
            style,
            font,
            children,
            UnderOver {
                kind,
                properties,
                flags: under_over_flags,
                stretch,
            },
        ),
    }
}

/// Moves a child's glyph runs into its parent, replacing the child at `index`.
pub fn push_runs(glyphs: &mut Vec<MathGlyphRun>, child: &MathLayout, index: usize, x: Au, y: Au) {
    glyphs.extend(child.glyphs.iter().map(|run| MathGlyphRun {
        origin: LogicalPoint::new(run.origin.x + x, run.origin.y + y),
        size: run.size,
        glyphs: run.glyphs.clone(),
        replaces: Some(index),
    }));
}
