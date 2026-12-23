use crate::dictionary::Axis;
use crate::font::{MathConstant, MathFont, constant_length, constant_ratio};
use crate::geometry::{
    LogicalPoint, LogicalSize, MathBoxMetrics, MathLayout, MathRule, PlacedChild,
};
use crate::layout::{ChildLayout, snap_rule_thickness};
use crate::stretch::stretch;
use app_units::Au;
use style::computed_values::math_style::T as MathStyle;
use style::properties::ComputedValues;

const SURD: char = '\u{221a}';

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RadicalKind {
    SquareRoot,
    Root,
}

/// <https://w3c.github.io/mathml-core/#radicals-msqrt-mroot>
pub fn layout_radical(
    style: &ComputedValues,
    font: &impl MathFont,
    device_pixel: Au,
    child_layout: &impl ChildLayout,
    kind: RadicalKind,
) -> MathLayout {
    let display_style = style.get_font().math_style != MathStyle::Compact;
    let gap = if display_style {
        MathConstant::RadicalDisplayStyleVerticalGap
    } else {
        MathConstant::RadicalVerticalGap
    };
    let gap = constant_length(font, gap);
    let rule_thickness = snap_rule_thickness(
        constant_length(font, MathConstant::RadicalRuleThickness),
        device_pixel,
    );
    let extra_ascender = constant_length(font, MathConstant::RadicalExtraAscender);
    let radicand = child_layout.layout_child(0, None);
    // The surd reaches the top of its extra ascender and the bottom of the radicand's ink, so its
    // own ink covers the rule and hangs below the baseline the way the font drew it.
    let surd_top = -(radicand.metrics.ink_ascent + gap + rule_thickness + extra_ascender);
    let surd_height = -surd_top + radicand.metrics.ink_descent;
    let surd = font
        .glyph(SURD)
        .map(|glyph| stretch(font, glyph, Axis::Block, surd_height));
    let surd_advance = surd.as_ref().map_or(Au(0), |surd| surd.advance(font));
    let surd_size = surd
        .as_ref()
        .map_or(Au(0), |surd| surd_height.max(surd.size()));
    let mut ascent = radicand.metrics.ascent.max(-surd_top);
    // The surd's own box hangs below the baseline as far as its height reaches past the ascent the
    // overbar forced, and the spec charges `RadicalExtraAscender` to the descent as well.
    let mut descent = radicand
        .metrics
        .descent
        .max(surd_size + extra_ascender - ascent);
    let mut ink_ascent = radicand.metrics.ink_ascent.max(-surd_top);
    let mut ink_descent = radicand.metrics.ink_descent;
    let mut prefix = Au(0);
    let index_offset = match kind {
        RadicalKind::SquareRoot => None,
        RadicalKind::Root => {
            let index = child_layout.layout_child(1, None);
            let before = constant_length(font, MathConstant::RadicalKernBeforeDegree).max(Au(0));
            let after = constant_length(font, MathConstant::RadicalKernAfterDegree)
                .max(-index.metrics.inline_size);
            let percent = constant_ratio(font, MathConstant::RadicalDegreeBottomRaisePercent);
            // The raise is a share of the block size of B, the square root box the index sits
            // against, the overbar and the surd included, not the radicand alone.
            let block_size = ascent + descent;
            let raise = Au::from_f32_px(block_size.to_f32_px() * percent);
            prefix = before + index.metrics.inline_size + after;
            // The spec's baseline rule and its line-descent line disagree with its line-ascent
            // line, so this keeps the offset the line-ascent line implies.
            let offset = LogicalPoint::new(before, descent - raise);
            ascent = ascent.max(index.metrics.ascent - offset.y);
            descent = descent.max(index.metrics.descent + offset.y);
            ink_ascent = ink_ascent.max(index.metrics.ink_ascent - offset.y);
            ink_descent = ink_descent.max(index.metrics.ink_descent + offset.y);
            Some(offset)
        }
    };
    let radicand_inline_offset = prefix + surd_advance;
    let mut children = vec![PlacedChild {
        index: 0,
        offset: LogicalPoint::new(radicand_inline_offset, Au(0)),
    }];
    if let Some(offset) = index_offset {
        children.push(PlacedChild { index: 1, offset });
    }
    MathLayout {
        metrics: MathBoxMetrics {
            inline_size: radicand_inline_offset + radicand.metrics.inline_size,
            ascent,
            descent,
            ink_ascent,
            ink_descent,
            italic_correction: Au(0),
            top_accent_attachment: None,
        },
        children,
        rules: if rule_thickness > Au(0) {
            vec![MathRule {
                offset: LogicalPoint::new(
                    radicand_inline_offset,
                    -(radicand.metrics.ink_ascent + gap + rule_thickness),
                ),
                size: LogicalSize::new(radicand.metrics.inline_size, rule_thickness),
            }]
        } else {
            Vec::new()
        },
        glyphs: surd
            .map(|surd| surd.run(font, LogicalPoint::new(prefix, surd_top), surd_height))
            .into_iter()
            .collect(),
    }
}
