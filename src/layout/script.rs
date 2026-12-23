use crate::dictionary::OperatorProperties;
use crate::font::{Glyph, MathConstant, MathFont, constant_length};
use crate::geometry::{LogicalPoint, MathBoxMetrics, MathLayout, PlacedChild};
use crate::layout::{ChildLayout, StretchTarget, push_runs};
use crate::mathml_italics::map_char;
use crate::stretch::{large_operator_stretch, merge_large_operator_target};
use app_units::Au;
use style::properties::ComputedValues;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ScriptKind {
    Base,
    Subscript,
    Superscript,
    SubscriptSuperscript,
}

impl ScriptKind {
    /// The children a scripted element with these scripts has, the base included.
    pub fn children(self) -> usize {
        match self {
            ScriptKind::Base => 1,
            ScriptKind::Subscript | ScriptKind::Superscript => 2,
            ScriptKind::SubscriptSuperscript => 3,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Script<'a> {
    pub kind: ScriptKind,
    pub properties: &'a [Option<OperatorProperties>],
    pub base_glyph: Option<Glyph>,
    /// The stretch constraint the scripted element hands its base, when its parent gives it one.
    pub stretch: Option<StretchTarget>,
    /// Whether compact `math-shift` applies here, asking for the cramped shift.
    /// <https://w3c.github.io/mathml-core/#the-math-shift>
    pub cramped: bool,
}

/// <https://w3c.github.io/mathml-core/#subscripts-and-superscripts-msub-msup-msubsup>
pub fn layout_script(
    style: &ComputedValues,
    font: &impl MathFont,
    child_layout: &impl ChildLayout,
    script: Script,
) -> MathLayout {
    let Script {
        kind,
        properties,
        base_glyph,
        stretch,
        cramped,
    } = script;
    let base_properties = properties.first().copied().flatten();
    let space_after_script = constant_length(font, MathConstant::SpaceAfterScript);
    // A large operator in display style grows to `DisplayOperatorMinHeight` here too.
    // <https://w3c.github.io/mathml-core/#base-with-subscript>
    let target = merge_large_operator_target(
        large_operator_stretch(style, font, base_properties),
        stretch,
    );
    let base = child_layout.layout_child(0, target);
    // The base's italic correction belongs to the subscript of a large operator and to the
    // superscript of any other base. It moves the script, not the base.
    // <https://w3c.github.io/mathml-core/#base-with-subscript>
    let correction = if base.glyphs.is_empty() {
        base_glyph.map_or(base.metrics.italic_correction, |glyph| {
            font.italic_correction(glyph)
        })
    } else {
        base.metrics.italic_correction
    };
    let (large_op_correction, italic_correction) =
        if base_properties.is_some_and(|properties| properties.large_op) {
            (correction, Au(0))
        } else {
            (Au(0), correction)
        };
    let subscript = matches!(
        kind,
        ScriptKind::Subscript | ScriptKind::SubscriptSuperscript
    )
    .then(|| child_layout.layout_child(1, None));
    let superscript_index = if subscript.is_some() { 2 } else { 1 };
    let superscript = matches!(
        kind,
        ScriptKind::Superscript | ScriptKind::SubscriptSuperscript
    )
    .then(|| child_layout.layout_child(superscript_index, None));
    let (subscript_shift_down, superscript_shift_up) = script_shifts(
        cramped,
        font,
        &base.metrics,
        subscript.as_ref().map(|layout| &layout.metrics),
        superscript.as_ref().map(|layout| &layout.metrics),
    );
    // The box is as wide as the wider of the two formulas, and `SpaceAfterScript` follows the
    // scripts rather than sitting between the base and them.
    // <https://w3c.github.io/mathml-core/#base-with-subscript-and-superscript>
    let inline_size = subscript
        .iter()
        .map(|layout| base.metrics.inline_size - large_op_correction + layout.metrics.inline_size)
        .chain(superscript.iter().map(|layout| {
            base.metrics.inline_size + italic_correction + layout.metrics.inline_size
        }))
        .max()
        .map_or(base.metrics.inline_size, |size| size + space_after_script);
    // The box holds the base and the scripts at the baselines their shifts put them on.
    let mut metrics = base.metrics;
    for (layout, shift, downwards) in [
        (subscript.as_ref(), subscript_shift_down, true),
        (superscript.as_ref(), superscript_shift_up, false),
    ] {
        if let (Some(layout), Some(shift)) = (layout, shift) {
            metrics =
                metrics.union(
                    &layout
                        .metrics
                        .shifted(if downwards { shift } else { -shift }),
                );
        }
    }
    metrics.inline_size = inline_size;
    // A stretched base paints the run the font assembled, from the origin it was measured at.
    let mut glyphs = Vec::new();
    push_runs(&mut glyphs, &base, 0, Au(0), Au(0));
    let mut children = vec![PlacedChild {
        index: 0,
        offset: LogicalPoint::new(Au(0), Au(0)),
    }];
    if let (Some(_), Some(shift)) = (subscript.as_ref(), subscript_shift_down) {
        children.push(PlacedChild {
            index: 1,
            offset: LogicalPoint::new(base.metrics.inline_size - large_op_correction, shift),
        });
    }
    if let (Some(_), Some(shift)) = (superscript.as_ref(), superscript_shift_up) {
        children.push(PlacedChild {
            index: superscript_index,
            offset: LogicalPoint::new(base.metrics.inline_size + italic_correction, -shift),
        });
    }
    MathLayout {
        metrics,
        children,
        rules: Vec::new(),
        glyphs,
    }
}

/// The single character of a script's base, with `math-auto` applied to tokens.
/// <https://w3c.github.io/mathml-core/#base-with-subscript>
pub fn base_character(
    operator: Option<&str>,
    token: Option<char>,
    math_auto: bool,
) -> Option<char> {
    if let Some(operator) = operator {
        let mut characters = operator.chars();
        let character = characters.next()?;
        return characters.next().is_none().then_some(character);
    }
    let character = token?;
    Some(if math_auto {
        map_char(character).unwrap_or(character)
    } else {
        character
    })
}

/// The subscript and superscript shifts of one sub/superscript pair, downwards and upwards.
/// <https://w3c.github.io/mathml-core/#base-with-subscript-and-superscript>
pub fn script_shifts(
    cramped: bool,
    font: &impl MathFont,
    base: &MathBoxMetrics,
    subscript: Option<&MathBoxMetrics>,
    superscript: Option<&MathBoxMetrics>,
) -> (Option<Au>, Option<Au>) {
    let mut shift_down = subscript.map(|subscript| {
        constant_length(font, MathConstant::SubscriptShiftDown)
            .max(subscript.ink_ascent - constant_length(font, MathConstant::SubscriptTopMax))
            .max(base.ink_descent + constant_length(font, MathConstant::SubscriptBaselineDropMin))
    });
    let mut shift_up = superscript.map(|superscript| {
        let shift = if cramped {
            MathConstant::SuperscriptShiftUpCramped
        } else {
            MathConstant::SuperscriptShiftUp
        };
        constant_length(font, shift)
            .max(
                constant_length(font, MathConstant::SuperscriptBottomMin) + superscript.ink_descent,
            )
            .max(base.ink_ascent - constant_length(font, MathConstant::SuperscriptBaselineDropMax))
    });
    if let (Some(subscript), Some(mut down), Some(superscript), Some(mut up)) =
        (subscript, shift_down, superscript, shift_up)
    {
        let gap_min = constant_length(font, MathConstant::SubSuperscriptGapMin);
        let gap = down - subscript.ink_ascent + up - superscript.ink_descent;
        if gap < gap_min {
            let delta = constant_length(font, MathConstant::SuperscriptBottomMaxWithSubscript)
                - (up - superscript.ink_descent);
            if delta > Au(0) {
                up += delta.min(gap_min - gap);
            }
            let remaining = gap_min - (down - subscript.ink_ascent + up - superscript.ink_descent);
            if remaining > Au(0) {
                down += remaining;
            }
        }
        shift_down = Some(down);
        shift_up = Some(up);
    }
    (shift_down, shift_up)
}
