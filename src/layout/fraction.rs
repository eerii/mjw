use crate::font::{MathConstant, MathFont, constant_length};
use crate::geometry::{
    LogicalPoint, LogicalSize, MathBoxMetrics, MathLayout, MathRule, PlacedChild,
};
use crate::layout::{ChildLayout, StretchTarget, push_runs, snap_rule_thickness};
use app_units::Au;
use style::computed_values::math_style::T as MathStyle;
use style::properties::ComputedValues;

#[derive(Clone, Copy)]
pub struct FractionBar {
    pub thickness: Option<Au>,
    pub device_pixel: Au,
}

/// A fraction bar spans the fraction's content box.
/// <https://w3c.github.io/mathml-core/#fractions-mfrac>
pub fn stretch_fraction(layout: &mut MathLayout, target: Au) {
    let delta = target - layout.metrics.inline_size;
    if delta <= Au(0) {
        return;
    }
    let shift = delta / 2;
    for child in &mut layout.children {
        child.offset.x += shift;
    }
    for run in &mut layout.glyphs {
        run.origin.x += shift;
    }
    for rule in &mut layout.rules {
        rule.offset.x = Au(0);
        rule.size.width = target;
    }
    layout.metrics.inline_size = target;
}

/// <https://w3c.github.io/mathml-core/#x3-3-2-1-fraction-with-nonzero-line-thickness>
/// <https://w3c.github.io/mathml-core/#fraction-with-zero-line-thickness>
///
/// Every constant resolves against this element's font, not against its smaller children.
pub fn layout_fraction(
    style: &ComputedValues,
    font: &impl MathFont,
    bar: FractionBar,
    child_layout: &impl ChildLayout,
    stretch: Option<StretchTarget>,
) -> MathLayout {
    let FractionBar {
        thickness: rule_thickness,
        device_pixel,
    } = bar;
    let display_style = style.get_font().math_style != MathStyle::Compact;
    let axis_height = constant_length(font, MathConstant::AxisHeight);
    let rule_thickness = snap_rule_thickness(
        rule_thickness
            .unwrap_or_else(|| constant_length(font, MathConstant::FractionRuleThickness)),
        device_pixel,
    );
    // A resolved thickness of zero asks for no bar at all, its own algorithm.
    let without_bar = rule_thickness == Au(0);
    let numerator = child_layout.layout_child(0, stretch);
    let denominator = child_layout.layout_child(1, None);
    let (numerator_shift, denominator_shift) = if without_bar {
        stack_shifts(
            display_style,
            font,
            &numerator.metrics,
            &denominator.metrics,
        )
    } else {
        (
            numerator_shift(
                display_style,
                font,
                axis_height,
                rule_thickness,
                &numerator.metrics,
            ),
            denominator_shift(
                display_style,
                font,
                axis_height,
                rule_thickness,
                &denominator.metrics,
            ),
        )
    };
    // The bar is centred on the axis. Without one the box holds no axis term either.
    let (bar_top, bar_bottom) = if without_bar {
        (Au(0), Au(0))
    } else {
        (
            axis_height + rule_thickness / 2,
            -axis_height + rule_thickness / 2,
        )
    };
    let ascent = (numerator_shift + numerator.metrics.ascent)
        .max(-denominator_shift + denominator.metrics.ascent)
        .max(bar_top);
    let descent = (-numerator_shift + numerator.metrics.descent)
        .max(denominator_shift + denominator.metrics.descent)
        .max(bar_bottom)
        .max(Au(0));
    let ink_ascent = (numerator_shift + numerator.metrics.ink_ascent)
        .max(-denominator_shift + denominator.metrics.ink_ascent)
        .max(bar_top);
    let ink_descent = (-numerator_shift + numerator.metrics.ink_descent)
        .max(denominator_shift + denominator.metrics.ink_descent)
        .max(bar_bottom)
        .max(Au(0));
    let inline_size = numerator
        .metrics
        .inline_size
        .max(denominator.metrics.inline_size);
    let numerator_offset = LogicalPoint::new(
        (inline_size - numerator.metrics.inline_size) / 2,
        -numerator_shift,
    );
    let denominator_offset = LogicalPoint::new(
        (inline_size - denominator.metrics.inline_size) / 2,
        denominator_shift,
    );
    let children = vec![
        PlacedChild {
            index: 0,
            offset: numerator_offset,
        },
        PlacedChild {
            index: 1,
            offset: denominator_offset,
        },
    ];
    let mut glyphs = Vec::new();
    push_runs(
        &mut glyphs,
        &numerator,
        0,
        numerator_offset.x,
        numerator_offset.y,
    );
    push_runs(
        &mut glyphs,
        &denominator,
        1,
        denominator_offset.x,
        denominator_offset.y,
    );
    let rules = if rule_thickness > Au(0) {
        vec![MathRule {
            offset: LogicalPoint::new(Au(0), -axis_height - rule_thickness / 2),
            size: LogicalSize::new(inline_size, rule_thickness),
        }]
    } else {
        Vec::new()
    };
    MathLayout {
        metrics: MathBoxMetrics {
            inline_size,
            ascent,
            descent,
            ink_ascent,
            ink_descent,
            italic_correction: Au(0),
            top_accent_attachment: None,
        },
        children,
        rules,
        glyphs,
    }
}

/// With no bar the shifts start from the stack constants, and a gap short of `StackGapMin` is split
/// between them.
/// <https://w3c.github.io/mathml-core/#fraction-with-zero-line-thickness>
fn stack_shifts(
    display_style: bool,
    font: &impl MathFont,
    numerator: &MathBoxMetrics,
    denominator: &MathBoxMetrics,
) -> (Au, Au) {
    let (top, bottom, gap_min) = if display_style {
        (
            MathConstant::StackTopDisplayStyleShiftUp,
            MathConstant::StackBottomDisplayStyleShiftDown,
            MathConstant::StackDisplayStyleGapMin,
        )
    } else {
        (
            MathConstant::StackTopShiftUp,
            MathConstant::StackBottomShiftDown,
            MathConstant::StackGapMin,
        )
    };
    let mut numerator_shift = constant_length(font, top);
    let mut denominator_shift = constant_length(font, bottom);
    let gap =
        (denominator_shift - denominator.ink_ascent) + (numerator_shift - numerator.ink_descent);
    let delta = constant_length(font, gap_min) - gap;
    if delta > Au(0) {
        numerator_shift += delta / 2;
        denominator_shift += delta - delta / 2;
    }
    (numerator_shift, denominator_shift)
}

fn numerator_shift(
    display_style: bool,
    font: &impl MathFont,
    axis_height: Au,
    rule_thickness: Au,
    numerator: &MathBoxMetrics,
) -> Au {
    let shift = if display_style {
        MathConstant::FractionNumeratorDisplayStyleShiftUp
    } else {
        MathConstant::FractionNumeratorShiftUp
    };
    let gap = if display_style {
        MathConstant::FractionNumDisplayStyleGapMin
    } else {
        MathConstant::FractionNumeratorGapMin
    };
    let lowest =
        axis_height + rule_thickness / 2 + constant_length(font, gap) + numerator.ink_descent;
    constant_length(font, shift).max(lowest)
}

fn denominator_shift(
    display_style: bool,
    font: &impl MathFont,
    axis_height: Au,
    rule_thickness: Au,
    denominator: &MathBoxMetrics,
) -> Au {
    let shift = if display_style {
        MathConstant::FractionDenominatorDisplayStyleShiftDown
    } else {
        MathConstant::FractionDenominatorShiftDown
    };
    let gap = if display_style {
        MathConstant::FractionDenomDisplayStyleGapMin
    } else {
        MathConstant::FractionDenominatorGapMin
    };
    let highest =
        rule_thickness / 2 + constant_length(font, gap) + denominator.ink_ascent - axis_height;
    constant_length(font, shift).max(highest)
}
