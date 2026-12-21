use crate::dictionary::OperatorProperties;
use crate::font::{MathConstant, MathFont, constant_length};
use crate::geometry::{LogicalPoint, MathBoxMetrics, MathLayout, PlacedChild};
use crate::layout::row::stretches_inline;
use crate::layout::{ChildLayout, StretchTarget, push_runs};
use crate::stretch::large_operator_stretch;
use app_units::Au;
use style::properties::ComputedValues;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UnderOverKind {
    Under,
    Over,
    UnderOver,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct UnderOverFlags {
    pub accent: bool,
    pub accent_under: bool,
}

impl UnderOverKind {
    /// The in-flow positions of the underscript and overscript children.
    pub fn script_positions(self) -> (Option<usize>, Option<usize>) {
        match self {
            UnderOverKind::Under => (Some(1), None),
            UnderOverKind::Over => (None, Some(1)),
            UnderOverKind::UnderOver => (Some(1), Some(2)),
        }
    }

    /// The children an under/over construct with these scripts has, the base included.
    pub fn children(self) -> usize {
        match self {
            UnderOverKind::Under | UnderOverKind::Over => 2,
            UnderOverKind::UnderOver => 3,
        }
    }
}

#[derive(Clone, Copy)]
pub struct UnderOver<'a> {
    pub kind: UnderOverKind,
    pub properties: &'a [Option<OperatorProperties>],
    pub flags: UnderOverFlags,
    pub stretch: Option<StretchTarget>,
}

/// The block placement does not depend on `math-style`. A compact element with a movablelimits base
/// goes to the script algorithms. The host decides before dispatch.
/// <https://w3c.github.io/mathml-core/#underscripts-and-overscripts-munder-mover-munderover>
pub fn layout_under_over(
    style: &ComputedValues,
    font: &impl MathFont,
    child_layout: &impl ChildLayout,
    under_over: UnderOver,
) -> MathLayout {
    let UnderOver {
        kind,
        properties,
        flags,
        stretch,
    } = under_over;
    // A target that asks for nothing is not a constraint: the base keeps its own size, and so does
    // a base that stretches along the inline axis, which waits for the width of its scripts below.
    let stretch = stretch.filter(|stretch| !stretch.is_empty());
    // A base the parent constrains covers that, on whichever axis the parent asks for, and a large
    // one in display style grows to `DisplayOperatorMinHeight`. Any other inline-stretchy base
    // waits for the width of its scripts, below.
    // <https://w3c.github.io/mathml-core/#algorithm-for-stretching-operators-along-the-inline-axis>
    // <https://w3c.github.io/mathml-core/#underscripts-and-overscripts-munder-mover-munderover>
    // A large operator in display style grows to the font's minimum even when the parent also
    // constrains the base, and the parent's inline constraint still applies.
    let large = large_operator_stretch(style, font, properties.first().copied().flatten());
    let base_target = match (stretch, large) {
        (Some(stretch), Some(large)) => Some(StretchTarget {
            ascent: stretch.ascent.max(large.ascent),
            descent: stretch.descent.max(large.descent),
            inline: stretch.inline,
        }),
        (stretch, large) => stretch.or(large),
    };
    let base = child_layout.layout_child(0, base_target);
    let under_index = 1;
    let over_index = if kind == UnderOverKind::UnderOver {
        2
    } else {
        1
    };
    let under = matches!(kind, UnderOverKind::Under | UnderOverKind::UnderOver)
        .then(|| child_layout.layout_child(under_index, None));
    let over = matches!(kind, UnderOverKind::Over | UnderOverKind::UnderOver)
        .then(|| child_layout.layout_child(over_index, None));
    // Every child that stretches along the inline axis grows to the width of the widest child that
    // does not, the base included, so a stretchy base meets the width of its scripts just as a
    // stretchy script meets the width of its base.
    // <https://w3c.github.io/mathml-core/#algorithm-for-stretching-operators-along-the-inline-axis>
    let base_stretches = stretches_inline(properties, 0);
    // A base the parent gives an inline constraint already covers it, and the scripts reach that
    // width instead. A base with only a block constraint still reaches for its scripts' width.
    let base_covers = base_stretches && stretch.is_none_or(|stretch| stretch.inline <= Au(0));
    let under_stretches = stretches_inline(properties, under_index) && under.is_some();
    let over_stretches = stretches_inline(properties, over_index) && over.is_some();
    let mut target = StretchTarget {
        ascent: Au(0),
        descent: Au(0),
        inline: Au(0),
    };
    let mut plain = false;
    for (stretches, layout) in [
        (base_covers, Some(&base)),
        (under_stretches, under.as_ref()),
        (over_stretches, over.as_ref()),
    ] {
        if let (false, Some(layout)) = (stretches, layout) {
            plain = true;
            target.inline = target.inline.max(layout.metrics.inline_size);
        }
    }
    // With nothing but stretchy children there is no width to reach for, so they all grow to the
    // widest of them at its own size.
    if !plain {
        for layout in [Some(&base), under.as_ref(), over.as_ref()]
            .into_iter()
            .flatten()
        {
            target.inline = target.inline.max(layout.metrics.inline_size);
        }
    }
    let base = match base_covers {
        // The base keeps the block part of the constraint its parent gave it.
        true => child_layout.layout_child(
            0,
            Some(StretchTarget {
                ascent: stretch.map_or(Au(0), |stretch| stretch.ascent),
                descent: stretch.map_or(Au(0), |stretch| stretch.descent),
                inline: target.inline,
            }),
        ),
        false => base,
    };
    let mut under = under;
    if under_stretches {
        under = under.map(|_| child_layout.layout_child(under_index, Some(target)));
    }
    let mut over = over;
    if over_stretches {
        over = over.map(|_| child_layout.layout_child(over_index, Some(target)));
    }
    let limit = properties
        .first()
        .copied()
        .flatten()
        .is_some_and(|properties| properties.large_op);
    // A base that stretches along the inline axis spaces its scripts with the stretch stack
    // constants.
    // <https://w3c.github.io/mathml-core/#base-with-underscript>
    let stretchy_base = stretches_inline(properties, 0);
    let under_shift = under.as_ref().map(|under| {
        under_shift(
            font,
            &base.metrics,
            &under.metrics,
            limit,
            stretchy_base,
            flags.accent_under,
        )
    });
    let over_shift = over.as_ref().map(|over| {
        over_shift(
            font,
            &base.metrics,
            &over.metrics,
            limit,
            stretchy_base,
            flags.accent,
        )
    });
    let inline_size = base
        .metrics
        .inline_size
        .max(
            under
                .as_ref()
                .map_or(Au(0), |under| under.metrics.inline_size),
        )
        .max(over.as_ref().map_or(Au(0), |over| over.metrics.inline_size));
    let base_x = (inline_size - base.metrics.inline_size) / 2;
    let under_x = |under: &MathBoxMetrics| (inline_size - under.inline_size) / 2;
    // TODO: widening the box for an accent offset past the widest child waits for the spec's box widening.
    let over_x = |over: &MathBoxMetrics| {
        if flags.accent {
            let attachment = base
                .metrics
                .top_accent_attachment
                .unwrap_or(base.metrics.inline_size / 2);
            base_x + attachment - over.inline_size / 2
        } else {
            (inline_size - over.inline_size) / 2
        }
    };
    let mut children = vec![PlacedChild {
        index: 0,
        offset: LogicalPoint::new(base_x, Au(0)),
    }];
    let mut glyphs = Vec::new();
    push_runs(&mut glyphs, &base, 0, base_x, Au(0));
    if let (Some(under), Some((shift, _))) = (under.as_ref(), under_shift) {
        let offset = under_x(&under.metrics);
        children.push(PlacedChild {
            index: under_index,
            offset: LogicalPoint::new(offset, shift),
        });
        push_runs(&mut glyphs, under, under_index, offset, shift);
    }
    if let (Some(over), Some((shift, _))) = (over.as_ref(), over_shift) {
        let offset = over_x(&over.metrics);
        children.push(PlacedChild {
            index: over_index,
            offset: LogicalPoint::new(offset, -shift),
        });
        push_runs(&mut glyphs, over, over_index, offset, -shift);
    }
    // The box keeps each child's own metrics at the baseline it is placed on. The spec's line
    // ascent and descent lines add UnderShift alone, dropping ink the script's baseline passed.
    let mut metrics = base.metrics;
    for (layout, shift, downwards) in [
        (under.as_ref(), under_shift, true),
        (over.as_ref(), over_shift, false),
    ] {
        if let (Some(layout), Some((shift, extra))) = (layout, shift) {
            let mut shifted = layout
                .metrics
                .shifted(if downwards { shift } else { -shift });
            if downwards {
                shifted.descent += extra;
            } else {
                shifted.ascent += extra;
            }
            metrics = metrics.union(&shifted);
        }
    }
    metrics.inline_size = inline_size;
    MathLayout {
        metrics,
        children,
        rules: Vec::new(),
        glyphs,
    }
}

/// The distance from the parent baseline down to the underscript baseline, and the extra room kept
/// below the underscript.
/// <https://w3c.github.io/mathml-core/#base-with-underscript>
fn under_shift(
    font: &impl MathFont,
    base: &MathBoxMetrics,
    under: &MathBoxMetrics,
    limit: bool,
    stretchy_base: bool,
    accent: bool,
) -> (Au, Au) {
    let (shift, extra) = if stretchy_base {
        // The stretch stack constants read the underscript's margin box. The gap is the one
        // OpenType names for the element below, `StretchStackGapBelowMin`, where the spec prose
        // asks for `StretchStackGapAboveMin`. The reftests, Blink and OpenType agree.
        // <https://learn.microsoft.com/en-us/typography/opentype/spec/math#mathconstants-table>
        // <https://w3c.github.io/mathml-core/#base-with-underscript>
        (
            constant_length(font, MathConstant::StretchStackBottomShiftDown)
                .max(constant_length(font, MathConstant::StretchStackGapBelowMin) + under.ascent),
            Au(0),
        )
    } else if limit {
        // The limit case reads the ascent of the margin box, not the ink.
        let shift = constant_length(font, MathConstant::LowerLimitBaselineDropMin)
            .max(constant_length(font, MathConstant::LowerLimitGapMin) + under.ascent);
        (shift, Au(0))
    } else {
        // TODO: the spec's middle case needs the inline stretch the host applies. The crate cannot read it yet.
        // The bar gap separates the base's ink from the underscript's box, so the shift carries the
        // ascent too.
        // TODO: the spec's third case places the baseline by the base's ink line-descent plus
        // UnderbarVerticalGap alone, so a script taller than the gap overlaps the base. The ascent
        // term below is what the reftests and both engines expect, so the spec text needs fixing.
        // <https://w3c.github.io/mathml-core/#figure-box-munder>
        let shift = if accent {
            under.ascent
        } else {
            constant_length(font, MathConstant::UnderbarVerticalGap) + under.ascent
        };
        let extra = constant_length(font, MathConstant::UnderbarExtraDescender);
        (shift, extra)
    };
    (base.ink_descent + shift, extra)
}

/// The distance from the parent baseline up to the overscript baseline, and the extra room kept
/// above the overscript.
/// <https://w3c.github.io/mathml-core/#base-with-overscript>
fn over_shift(
    font: &impl MathFont,
    base: &MathBoxMetrics,
    over: &MathBoxMetrics,
    limit: bool,
    stretchy_base: bool,
    accent: bool,
) -> (Au, Au) {
    let (shift, extra) = if stretchy_base {
        // The stretch stack constants read the overscript's margin box. The gap is the one
        // OpenType names for the element above, `StretchStackGapAboveMin`, where the spec prose
        // asks for `StretchStackGapBelowMin`. The reftests, Blink and OpenType agree.
        // <https://learn.microsoft.com/en-us/typography/opentype/spec/math#mathconstants-table>
        // <https://w3c.github.io/mathml-core/#base-with-overscript>
        (
            constant_length(font, MathConstant::StretchStackTopShiftUp)
                .max(constant_length(font, MathConstant::StretchStackGapAboveMin) + over.descent),
            Au(0),
        )
    } else if limit {
        // The limit case reads the descent of the margin box, not the ink.
        let shift = constant_length(font, MathConstant::UpperLimitBaselineRiseMin)
            .max(constant_length(font, MathConstant::UpperLimitGapMin) + over.descent);
        (shift, Au(0))
    } else if accent {
        // The baseline stays `AccentBaseHeight` above the baseline, or clear of a taller base,
        // which keeps the ink of a designed accent on the base. The accent's signed ink descent
        // puts its painted bottom on the base ink top rather than its baseline.
        let height = constant_length(font, MathConstant::AccentBaseHeight);
        (
            (height - base.ascent).max(Au(0)) + over.ink_descent,
            constant_length(font, MathConstant::OverbarExtraAscender),
        )
    } else {
        // As under the base, the bar gap separates the box from the base's ink.
        // <https://w3c.github.io/mathml-core/#figure-box-mover>
        (
            constant_length(font, MathConstant::OverbarVerticalGap) + over.descent,
            constant_length(font, MathConstant::OverbarExtraAscender),
        )
    };
    (base.ink_ascent + shift, extra)
}
