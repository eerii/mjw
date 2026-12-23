use crate::dictionary::{Axis, OperatorAttributes, OperatorForm, OperatorProperties, properties};
use crate::font::{Glyph, MathConstant, MathFont, constant_length};
use crate::geometry::{LogicalPoint, MathBoxMetrics, MathLayout, PlacedChild};
use crate::layout::{ChildLayout, StretchTarget, TokenShaper, push_runs};
use crate::stretch::{Symmetry, glyph_block_size, large_operator_stretch, stretch, stretch_target};
use app_units::Au;
use style::properties::ComputedValues;

/// What the children of a row sit in. Their form depends on it, besides their position.
/// <https://w3c.github.io/mathml-core/#dfn-algorithm-for-determining-the-form-of-an-embellished-operator>
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RowParent {
    /// A grouping element, `mpadded` or `msqrt`. Its first and last in-flow children get `prefix`
    /// and `postfix`.
    Grouping,
    /// A scripted element. Its in-flow children other than the first get `postfix`.
    Scripted,
    /// Any other element, where the position in the parent gives no form.
    Other,
}

#[derive(Clone, Debug)]
pub enum RowChild {
    /// A child that is not an embellished operator. `space_like` is per the spec's definition.
    Box { space_like: bool },
    Operator {
        text: String,
        attributes: OperatorAttributes,
        /// The operator's own font size. Its dictionary spacing is a fraction of it.
        font_size: Au,
    },
}

#[derive(Clone, Copy)]
pub struct Row<'a> {
    pub parent: RowParent,
    pub add_space: bool,
    pub children: &'a [RowChild],
    pub stretch: Option<StretchTarget>,
}

/// <https://w3c.github.io/mathml-core/#layout-of-mrow>
/// <https://w3c.github.io/mathml-core/#dictionary-based-attributes>
pub fn layout_row(
    style: &ComputedValues,
    font: &impl MathFont,
    row: Row<'_>,
    child_layout: &impl ChildLayout,
    token_shaper: &impl TokenShaper,
) -> MathLayout {
    let Row {
        parent,
        add_space,
        children,
        stretch,
    } = row;
    let stretch = stretch.filter(|target| !target.is_empty());
    let properties = operator_properties(parent, children);
    let mut layouts: Vec<MathLayout> = children
        .iter()
        .enumerate()
        .map(|(index, child)| shape(child, index, None, child_layout, token_shaper))
        .collect();
    // An embellished operator that receives a stretch constraint hands it unchanged to its core
    // operator child, leaving the space-like children alone.
    // <https://w3c.github.io/mathml-core/#algorithm-for-stretching-operators-along-the-block-axis>
    if let Some(stretch) = stretch
        && is_operator_row(children)
        && let Some(index) = children
            .iter()
            .position(|child| matches!(child, RowChild::Operator { .. }))
        && properties[index].is_some_and(|properties| properties.stretchy)
    {
        layouts[index] = shape(
            &children[index],
            index,
            Some(stretch),
            child_layout,
            token_shaper,
        );
        return place(add_space, children, &properties, &layouts);
    }
    // A large operator grows to the height the font gives it rather than to the row, so it is
    // sized before the row stretches its other operators.
    for index in 0..children.len() {
        let Some(target) = large_operator_stretch(style, font, properties[index]) else {
            continue;
        };
        layouts[index] = shape(
            &children[index],
            index,
            Some(target),
            child_layout,
            token_shaper,
        );
    }
    let deferred: Vec<usize> = (0..children.len())
        .filter(|index| is_stretchy(&properties, *index))
        .collect();
    if !deferred.is_empty() {
        let inline_constraint = stretch.is_some_and(|stretch| stretch.inline > Au(0));
        let mut target = row_stretch_target(&layouts, &properties);
        if !inline_constraint {
            target.inline = Au(0);
        }
        if let Some(stretch) = stretch {
            target.ascent = target.ascent.max(stretch.ascent);
            target.descent = target.descent.max(stretch.descent);
            target.inline = target.inline.max(stretch.inline);
        }
        for index in deferred {
            layouts[index] = shape(
                &children[index],
                index,
                Some(target),
                child_layout,
                token_shaper,
            );
        }
    }
    place(add_space, children, &properties, &layouts)
}

pub fn operator_properties(
    parent: RowParent,
    children: &[RowChild],
) -> Vec<Option<OperatorProperties>> {
    let counted: Vec<usize> = children
        .iter()
        .enumerate()
        .filter(|(_, child)| match child {
            RowChild::Box { space_like } => !space_like,
            RowChild::Operator { .. } => true,
        })
        .map(|(index, _)| index)
        .collect();
    children
        .iter()
        .enumerate()
        .map(|(index, child)| match child {
            RowChild::Box { .. } => None,
            RowChild::Operator {
                text, attributes, ..
            } => {
                let form = attributes
                    .form
                    .unwrap_or_else(|| form_for(parent, &counted, index));
                let mut properties = properties(text, form, attributes.form.is_some());
                // An attribute that is present overrides the dictionary property.
                properties.stretchy = attributes.stretchy.unwrap_or(properties.stretchy);
                properties.symmetric = attributes.symmetric.unwrap_or(properties.symmetric);
                properties.large_op = attributes.large_op.unwrap_or(properties.large_op);
                properties.movable_limits = attributes
                    .movable_limits
                    .unwrap_or(properties.movable_limits);
                Some(properties)
            }
        })
        .collect()
}

/// The row adds the operator spacing itself unless it is an operator row.
/// <https://w3c.github.io/mathml-core/#layout-of-mrow>
pub fn row_adds_space(children: &[RowChild]) -> bool {
    !is_operator_row(children)
}

/// Whether a row adds its operator spacing, as a math root or a non-operator row.
/// <https://w3c.github.io/mathml-core/#layout-of-mrow>
pub fn adds_space(is_math: bool, has_core_operator: bool) -> bool {
    is_math || !has_core_operator
}

/// Whether a token that stretches needs its child laid out again.
pub fn needs_stretch_relayout(
    properties: Option<OperatorProperties>,
    stretch: Option<StretchTarget>,
    in_flow_len: usize,
    external_stretch: bool,
) -> bool {
    let (Some(properties), Some(target)) = (properties, stretch) else {
        return false;
    };
    if !properties.stretchy {
        return false;
    }
    match properties.stretch_axis {
        Axis::Block => {
            target.ascent + target.descent > Au(0) && (in_flow_len > 1 || external_stretch)
        }
        Axis::Inline => target.inline > Au(0),
    }
}

/// The `lspace` and `rspace` around an operator, from the attributes when present and from the
/// dictionary otherwise. The basis is the operator's own font size.
/// <https://w3c.github.io/mathml-core/#dictionary-based-attributes>
pub fn operator_spacing(
    font_size: Au,
    properties: Option<OperatorProperties>,
    attributes: OperatorAttributes,
) -> (Au, Au) {
    // A row that adds no spacing of its own contributes nothing at all, attributes included: the
    // row that owns the spacing decision is the one that spaces the wrapper, and it applies both.
    let Some(properties) = properties else {
        return (Au(0), Au(0));
    };
    (
        attributes
            .left_space
            .unwrap_or_else(|| font_size.scale_by(properties.left_space)),
        attributes
            .right_space
            .unwrap_or_else(|| font_size.scale_by(properties.right_space)),
    )
}

/// `counted` holds the indices of the children that are not space-like.
fn form_for(parent: RowParent, counted: &[usize], index: usize) -> OperatorForm {
    match parent {
        RowParent::Grouping if counted.len() > 1 => {
            if counted.first() == Some(&index) {
                OperatorForm::Prefix
            } else if counted.last() == Some(&index) {
                OperatorForm::Postfix
            } else {
                OperatorForm::Infix
            }
        }
        RowParent::Scripted if index > 0 => OperatorForm::Postfix,
        _ => OperatorForm::Infix,
    }
}

fn is_stretchy(properties: &[Option<OperatorProperties>], index: usize) -> bool {
    properties
        .get(index)
        .copied()
        .flatten()
        .is_some_and(|properties| properties.stretchy)
}

fn stretches_block(properties: &[Option<OperatorProperties>], index: usize) -> bool {
    properties
        .get(index)
        .copied()
        .flatten()
        .is_some_and(|properties| properties.stretchy && properties.stretch_axis == Axis::Block)
}

pub fn is_operator_row(children: &[RowChild]) -> bool {
    let mut operators = children
        .iter()
        .filter(|child| matches!(child, RowChild::Operator { .. }));
    if operators.next().is_none() || operators.next().is_some() {
        return false;
    }
    children.iter().all(|child| match child {
        RowChild::Operator { .. } => true,
        RowChild::Box { space_like } => *space_like,
    })
}

/// Whether the operator at `index` stretches along the inline axis, to the rest of the row.
/// <https://w3c.github.io/mathml-core/#algorithm-for-stretching-operators-along-the-inline-axis>
pub(crate) fn stretches_inline(properties: &[Option<OperatorProperties>], index: usize) -> bool {
    properties
        .get(index)
        .copied()
        .flatten()
        .is_some_and(|properties| properties.stretchy && properties.stretch_axis == Axis::Inline)
}

/// The box the row stretches to, the size of the children it does not stretch.
/// <https://w3c.github.io/mathml-core/#algorithm-for-stretching-operators-along-the-block-axis>
fn row_stretch_target(
    layouts: &[MathLayout],
    properties: &[Option<OperatorProperties>],
) -> StretchTarget {
    let mut ascent = Au(0);
    let mut descent = Au(0);
    let mut inline = Au(0);
    let mut plain = false;
    for (index, layout) in layouts.iter().enumerate() {
        if !stretches_block(properties, index) {
            plain = true;
            ascent = ascent.max(layout.metrics.ascent);
            descent = descent.max(layout.metrics.descent);
        }
        // Only an operator stretched along the inline axis reaches for the width of the row, so
        // only that one is left out of the width the row gives it.
        if !stretches_inline(properties, index) {
            inline = inline.max(layout.metrics.inline_size);
        }
    }
    if !plain {
        for layout in layouts {
            ascent = ascent.max(layout.metrics.ascent);
            descent = descent.max(layout.metrics.descent);
        }
    }
    StretchTarget {
        ascent,
        descent,
        inline,
    }
}

fn shape(
    child: &RowChild,
    index: usize,
    stretch: Option<StretchTarget>,
    child_layout: &impl ChildLayout,
    token_shaper: &impl TokenShaper,
) -> MathLayout {
    match child {
        RowChild::Box { .. } => child_layout.layout_child(index, stretch),
        RowChild::Operator { text, .. } => token_shaper.shape_token(index, text, stretch),
    }
}

fn place(
    add_space: bool,
    row_children: &[RowChild],
    properties: &[Option<OperatorProperties>],
    layouts: &[MathLayout],
) -> MathLayout {
    let mut inline_offset = Au(0);
    let mut previous_italic = Au(0);
    let mut ascent = Au(0);
    let mut descent = Au(0);
    let mut ink_ascent: Option<Au> = None;
    let mut ink_descent: Option<Au> = None;
    let mut children = Vec::with_capacity(layouts.len());
    let mut glyphs = Vec::new();
    for (index, layout) in layouts.iter().enumerate() {
        let metrics = &layout.metrics;
        // A stretched run is painted from its glyphs, and an embellished operator is never slanted,
        // since the row spaces it with its lspace and rspace.
        let italic = if matches!(row_children[index], RowChild::Operator { .. })
            || !layout.glyphs.is_empty()
        {
            Au(0)
        } else {
            metrics.italic_correction
        };
        if italic == Au(0) {
            inline_offset += previous_italic;
        }
        let spaced = if add_space { properties[index] } else { None };
        let (attributes, font_size) = match row_children[index] {
            RowChild::Operator {
                attributes,
                font_size,
                ..
            } => (attributes, font_size),
            RowChild::Box { .. } => (OperatorAttributes::default(), Au(0)),
        };
        let (left_space, right_space) = operator_spacing(font_size, spaced, attributes);
        inline_offset += left_space;
        children.push(PlacedChild {
            index,
            offset: LogicalPoint::new(inline_offset, Au(0)),
        });
        // The row paints a stretched child as a run of glyphs, not as its own content.
        push_runs(&mut glyphs, layout, index, inline_offset, Au(0));
        inline_offset += metrics.inline_size + right_space;
        previous_italic = italic;
        ascent = ascent.max(metrics.ascent);
        descent = descent.max(metrics.descent);
        ink_ascent = Some(ink_ascent.map_or(metrics.ink_ascent, |highest| {
            highest.max(metrics.ink_ascent)
        }));
        ink_descent = Some(ink_descent.map_or(metrics.ink_descent, |lowest| {
            lowest.max(metrics.ink_descent)
        }));
    }
    MathLayout {
        metrics: MathBoxMetrics {
            inline_size: inline_offset + previous_italic,
            ascent,
            descent,
            ink_ascent: ink_ascent.unwrap_or(Au(0)),
            ink_descent: ink_descent.unwrap_or(Au(0)),
            italic_correction: previous_italic,
            top_accent_attachment: None,
        },
        children,
        rules: Vec::new(),
        glyphs,
    }
}

/// A stretchy operator painted as the stretched glyph the font names. A symmetric one straddles
/// the math axis, the others reach the target box.
/// <https://w3c.github.io/mathml-core/#algorithm-for-stretching-operators-along-the-block-axis>
/// <https://w3c.github.io/mathml-core/#symmetric-and-non-symmetric-vertical-stretching>
pub fn stretched_operator(
    font: &impl MathFont,
    glyph: Glyph,
    properties: OperatorProperties,
    attributes: OperatorAttributes,
    target: StretchTarget,
) -> Option<MathLayout> {
    if properties.stretch_axis == Axis::Inline {
        return inline_operator(font, glyph, target);
    }
    let axis = constant_length(font, MathConstant::AxisHeight);
    // A large operator that is not stretchy only moves to the axis.
    let symmetry = match (properties.symmetric, properties.stretchy) {
        (false, _) => Symmetry::None,
        (true, true) => Symmetry::Grow,
        (true, false) => Symmetry::Move,
    };
    let basis = glyph_block_size(font, glyph);
    let min_size = attributes
        .min_size
        .map_or(basis, |size| size.resolve(basis));
    let max_size = attributes.max_size.map(|size| size.resolve(basis));
    let target = stretch_target(symmetry, Some(min_size), max_size, axis, target);
    let stretched = stretch(font, glyph, Axis::Block, target.ascent + target.descent);
    let italic_correction = stretched.italic_correction(font);
    let (ink_start, ink_end) = stretched.ink_extent(font);
    let height = ink_end - ink_start;
    // The glyph is shifted so that the centre of its ink is the centre of the box, which is what
    // makes a fence straddle the axis.
    // <https://w3c.github.io/mathml-core/#layout-of-operators>
    let (mut ascent, mut descent) = if target.ascent + target.descent <= Au(0) {
        // A zero target keeps the glyph's own ink height, centred on the math axis.
        let half = height / 2;
        (axis + half, (half - axis).max(Au(0)))
    } else {
        (target.ascent, target.descent)
    };
    // A font variant or assembly larger than the target grows the box symmetrically about it.
    // Ignore sub-pixel overshoot from separate ascent and descent rounding.
    let extra = (stretched.block_size(font) - ascent - descent).max(Au(0));
    if extra > Au::from_f32_px(0.5) {
        ascent += extra / 2;
        descent += extra - extra / 2;
    }
    let ink_offset = (ascent + descent - height) / 2;
    let mut run = stretched.run(font, LogicalPoint::new(Au(0), -ascent), ascent + descent);
    let glyph_shift = ink_offset - ink_start;
    for glyph in &mut run.glyphs {
        glyph.baseline += glyph_shift;
    }
    Some(MathLayout {
        metrics: MathBoxMetrics {
            inline_size: stretched.advance(font),
            ascent,
            descent,
            // A glyph that covers more than the target reports the part that hangs out.
            ink_ascent: (ascent - ink_offset).max(Au(0)),
            ink_descent: (ink_offset + height - ascent).max(Au(0)),
            italic_correction,
            top_accent_attachment: None,
        },
        children: Vec::new(),
        rules: Vec::new(),
        glyphs: vec![run],
    })
}

/// An operator stretched along the inline axis covers the constraint of its parent, the width of
/// what it sits over, under or beside.
/// <https://w3c.github.io/mathml-core/#layout-of-operators>
fn inline_operator(
    font: &impl MathFont,
    glyph: Glyph,
    target: StretchTarget,
) -> Option<MathLayout> {
    if target.inline <= Au(0) {
        return None;
    }
    let stretched = stretch(font, glyph, Axis::Inline, target.inline);
    let italic_correction = stretched.italic_correction(font);
    let baseline = stretched.baseline(font);
    let (ink_top, ink_bottom) = stretched.ink_extent(font);
    let run = stretched.run(font, LogicalPoint::new(Au(0), -baseline), Au(0));
    let descent = ink_bottom - baseline;
    Some(MathLayout {
        metrics: MathBoxMetrics {
            inline_size: run.size.width,
            ascent: baseline,
            descent,
            ink_ascent: baseline - ink_top,
            ink_descent: descent,
            italic_correction,
            top_accent_attachment: None,
        },
        children: Vec::new(),
        rules: Vec::new(),
        glyphs: vec![run],
    })
}
