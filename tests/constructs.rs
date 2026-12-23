mod support;

use app_units::Au;
use mjw::dictionary::{Axis, OperatorForm, OperatorProperties, lookup};
use mjw::font::{Glyph, MathConstant};
use mjw::geometry::{LogicalPoint, LogicalSize, MathBoxMetrics, MathGlyphRun, MathLayout};
use mjw::layout::StretchTarget;
use mjw::layout::fraction::{FractionBar, layout_fraction, stretch_fraction};
use mjw::layout::multiscripts::{Multiscripts, layout_multiscripts, split};
use mjw::layout::padded::{PaddedLength, PaddedParameters, layout_mpadded};
use mjw::layout::radical::{RadicalKind, layout_radical};
use mjw::layout::script::{Script, ScriptKind, layout_script, script_shifts};
use mjw::layout::space::layout_space;
use mjw::layout::under_over::{UnderOver, UnderOverFlags, UnderOverKind, layout_under_over};
use mjw::style::padded_parameters;
use style::computed_values::math_style::T as MathStyle;
use support::{FixedLayouts, TestFont, px, style, style_with};

fn layout(width: f32, ascent: f32, descent: f32) -> MathLayout {
    MathLayout::from_metrics(MathBoxMetrics::new(px(width), px(ascent), px(descent)))
}

fn layout_with_ink(
    width: f32,
    ascent: f32,
    descent: f32,
    ink_ascent: f32,
    ink_descent: f32,
) -> MathLayout {
    let mut metrics = MathBoxMetrics::new(px(width), px(ascent), px(descent));
    metrics.ink_ascent = px(ink_ascent);
    metrics.ink_descent = px(ink_descent);
    MathLayout::from_metrics(metrics)
}

fn fraction_font() -> TestFont {
    let mut font = TestFont::new();
    font.set_constant(MathConstant::AxisHeight, px(2.0));
    font.set_constant(MathConstant::FractionRuleThickness, px(1.0));
    font.set_constant(MathConstant::FractionNumeratorDisplayStyleShiftUp, px(6.0));
    font.set_constant(MathConstant::FractionNumeratorShiftUp, px(4.0));
    font.set_constant(
        MathConstant::FractionDenominatorDisplayStyleShiftDown,
        px(6.0),
    );
    font.set_constant(MathConstant::FractionDenominatorShiftDown, px(4.0));
    font.set_constant(MathConstant::FractionNumDisplayStyleGapMin, px(2.0));
    font.set_constant(MathConstant::FractionNumeratorGapMin, px(1.0));
    font.set_constant(MathConstant::FractionDenomDisplayStyleGapMin, px(2.0));
    font.set_constant(MathConstant::FractionDenominatorGapMin, px(1.0));
    font.set_constant(MathConstant::StackTopDisplayStyleShiftUp, px(5.0));
    font.set_constant(MathConstant::StackBottomDisplayStyleShiftDown, px(5.0));
    font.set_constant(MathConstant::StackDisplayStyleGapMin, px(3.0));
    font
}

#[test]
fn fraction_bar_layout_and_zero_thickness() {
    let font = fraction_font();
    let style = style();
    let children = FixedLayouts::new(vec![layout(8.0, 4.0, 1.0), layout(6.0, 3.0, 2.0)]);
    let result = layout_fraction(
        &style,
        &font,
        FractionBar {
            thickness: None,
            device_pixel: Au::from_px(1),
        },
        &children,
        None,
    );
    assert_eq!(result.metrics.inline_size, px(8.0));
    assert_eq!(result.metrics.ascent, px(10.0));
    assert_eq!(result.metrics.descent, px(8.0));
    assert_eq!(result.children[0].offset.x, Au(0));
    assert_eq!(result.children[0].offset.y, px(-6.0));
    assert_eq!(result.children[1].offset.x, px(1.0));
    assert_eq!(result.children[1].offset.y, px(6.0));
    assert_eq!(result.rules.len(), 1);
    assert_eq!(result.rules[0].offset.x, Au(0));
    assert_eq!(result.rules[0].offset.y, px(-2.5));
    assert_eq!(result.rules[0].size.width, px(8.0));
    assert_eq!(result.rules[0].size.height, px(1.0));

    let no_bar = layout_fraction(
        &style,
        &font,
        FractionBar {
            thickness: Some(Au(0)),
            device_pixel: Au::from_px(1),
        },
        &children,
        None,
    );
    assert!(no_bar.rules.is_empty());
    assert_eq!(no_bar.metrics.ascent, px(9.0));
    assert_eq!(no_bar.metrics.descent, px(7.0));
    assert_eq!(no_bar.children[0].offset.y, px(-5.0));
    assert_eq!(no_bar.children[1].offset.y, px(5.0));

    let mut stretched = result.clone();
    stretch_fraction(&mut stretched, px(20.0));
    assert_eq!(stretched.metrics.inline_size, px(20.0));
    assert_eq!(stretched.children[0].offset.x, px(6.0));
    assert_eq!(stretched.children[1].offset.x, px(7.0));
    assert_eq!(stretched.rules[0].size.width, px(20.0));
    assert_eq!(stretched.rules[0].offset.x, Au(0));

    let compact = style_with(|style| {
        style.mutate_font().math_style = MathStyle::Compact;
    });
    let compact_fraction = layout_fraction(
        &compact,
        &font,
        FractionBar {
            thickness: None,
            device_pixel: Au::from_px(1),
        },
        &children,
        None,
    );
    assert_eq!(compact_fraction.children[0].offset.y, px(-4.5));
    assert_eq!(compact_fraction.children[1].offset.y, px(4.0));
}

fn radical_font() -> (TestFont, Glyph) {
    let mut font = TestFont::new();
    let surd = font.add_glyph(
        '\u{221A}',
        support::GlyphData {
            advance: px(10.0),
            ascent: px(12.0),
            descent: px(2.0),
            italic_correction: Au(0),
        },
    );
    font.set_constant(MathConstant::RadicalRuleThickness, px(1.0));
    font.set_constant(MathConstant::RadicalExtraAscender, px(1.0));
    font.set_constant(MathConstant::RadicalVerticalGap, px(2.0));
    font.set_constant(MathConstant::RadicalDisplayStyleVerticalGap, px(3.0));
    font.set_constant(MathConstant::RadicalKernBeforeDegree, px(2.0));
    font.set_constant(MathConstant::RadicalKernAfterDegree, px(-1.0));
    // Percent constants are stored in hundredths by the MATH table.
    font.set_constant(MathConstant::RadicalDegreeBottomRaisePercent, px(60.0));
    (font, surd)
}

#[test]
fn square_root_places_surd_rule_and_radicand() {
    let (font, sulf) = radical_font();
    let style = style();
    let children = FixedLayouts::new(vec![layout_with_ink(20.0, 5.0, 2.0, 5.0, 2.0)]);
    let result = layout_radical(
        &style,
        &font,
        Au::from_px(1),
        &children,
        RadicalKind::SquareRoot,
    );
    assert_eq!(result.metrics.inline_size, px(30.0));
    assert_eq!(result.metrics.ascent, px(10.0));
    assert_eq!(result.metrics.descent, px(5.0));
    assert_eq!(result.children[0].offset.x, px(10.0));
    assert_eq!(
        result.rules[0].offset,
        mjw::geometry::LogicalPoint::new(px(10.0), px(-9.0))
    );
    assert_eq!(
        result.rules[0].size,
        mjw::geometry::LogicalSize::new(px(20.0), px(1.0))
    );
    assert_eq!(result.glyphs.len(), 1);
    assert_eq!(result.glyphs[0].origin.x, Au(0));
    assert_eq!(result.glyphs[0].origin.y, px(-10.0));
    assert_eq!(result.glyphs[0].glyphs[0].glyph, sulf);
}

#[test]
fn square_root_with_zero_rule_paints_no_rule() {
    let (mut font, _surd) = radical_font();
    font.set_constant(MathConstant::RadicalRuleThickness, Au(0));
    let style = style();
    let children = FixedLayouts::new(vec![layout_with_ink(20.0, 5.0, 2.0, 5.0, 2.0)]);
    let result = layout_radical(
        &style,
        &font,
        Au::from_px(1),
        &children,
        RadicalKind::SquareRoot,
    );
    assert!(result.rules.is_empty());
}

#[test]
fn root_places_index_and_shifts_the_surd_and_radicand() {
    let (font, surd) = radical_font();
    let style = style();
    let children = FixedLayouts::new(vec![
        layout_with_ink(20.0, 5.0, 2.0, 5.0, 2.0),
        layout(4.0, 3.0, 1.0),
    ]);
    let result = layout_radical(&style, &font, Au::from_px(1), &children, RadicalKind::Root);
    // before = 2, index = 4, adjusted after = max(-4, -1) = -1.
    assert_eq!(result.metrics.inline_size, px(35.0));
    assert_eq!(result.children[0].offset.x, px(15.0));
    assert_eq!(result.children[1].offset.x, px(2.0));
    assert_eq!(result.rules[0].offset.x, px(15.0));
    assert_eq!(result.glyphs[0].origin.x, px(5.0));
    assert_eq!(result.glyphs[0].glyphs[0].glyph, surd);
    assert_eq!(children.calls.borrow().len(), 2);
}

#[test]
fn script_layout_and_italic_correction() {
    let mut font = TestFont::new();
    font.set_constant(MathConstant::SubscriptShiftDown, px(4.0));
    font.set_constant(MathConstant::SubscriptTopMax, px(8.0));
    font.set_constant(MathConstant::SubscriptBaselineDropMin, px(1.0));
    font.set_constant(MathConstant::SuperscriptShiftUp, px(5.0));
    font.set_constant(MathConstant::SuperscriptShiftUpCramped, px(3.0));
    font.set_constant(MathConstant::SuperscriptBottomMin, px(2.0));
    font.set_constant(MathConstant::SuperscriptBaselineDropMax, px(1.0));
    font.set_constant(MathConstant::SubSuperscriptGapMin, px(3.0));
    font.set_constant(MathConstant::SuperscriptBottomMaxWithSubscript, px(4.0));
    font.set_constant(MathConstant::SpaceAfterScript, px(2.0));
    let style = style();
    let mut base = MathBoxMetrics::new(px(10.0), px(6.0), px(2.0));
    base.italic_correction = px(3.0);
    let base_layout = MathLayout::from_metrics(base);
    let children = FixedLayouts::new(vec![
        base_layout,
        layout(4.0, 3.0, 1.0),
        layout(5.0, 2.0, 1.0),
    ]);
    let result = layout_script(
        &style,
        &font,
        &children,
        Script {
            kind: ScriptKind::SubscriptSuperscript,
            properties: &[None],
            base_glyph: None,
            stretch: None,
            cramped: false,
        },
    );
    assert_eq!(result.metrics.inline_size, px(20.0));
    assert_eq!(result.metrics.ascent, px(7.0));
    assert_eq!(result.metrics.descent, px(5.0));
    assert_eq!(
        result.children[0].offset,
        mjw::geometry::LogicalPoint::new(Au(0), Au(0))
    );
    assert_eq!(
        result.children[1].offset,
        mjw::geometry::LogicalPoint::new(px(10.0), px(4.0))
    );
    assert_eq!(
        result.children[2].offset,
        mjw::geometry::LogicalPoint::new(px(13.0), px(-5.0))
    );

    let large = OperatorProperties {
        large_op: true,
        ..lookup("\u{2211}", OperatorForm::Prefix)
    };
    let large_children = FixedLayouts::new(vec![
        MathLayout::from_metrics(base),
        layout(4.0, 3.0, 1.0),
        layout(5.0, 2.0, 1.0),
    ]);
    let result = layout_script(
        &style,
        &font,
        &large_children,
        Script {
            kind: ScriptKind::SubscriptSuperscript,
            properties: &[Some(large)],
            base_glyph: None,
            stretch: None,
            cramped: false,
        },
    );
    assert_eq!(result.metrics.inline_size, px(17.0));
    assert_eq!(result.children[1].offset.x, px(7.0));
    assert_eq!(result.children[2].offset.x, px(10.0));

    let cramped_children = FixedLayouts::new(vec![
        MathLayout::from_metrics(MathBoxMetrics::new(px(10.0), px(2.0), px(1.0))),
        layout(4.0, 3.0, 1.0),
        layout(5.0, 2.0, 1.0),
    ]);
    let result = layout_script(
        &style,
        &font,
        &cramped_children,
        Script {
            kind: ScriptKind::SubscriptSuperscript,
            properties: &[None],
            base_glyph: None,
            stretch: None,
            cramped: true,
        },
    );
    assert_eq!(result.children[2].offset.y, px(-3.0));

    let (down, up) = script_shifts(
        true,
        &font,
        &MathBoxMetrics::new(px(10.0), px(2.0), px(1.0)),
        Some(&MathBoxMetrics::new(px(4.0), px(3.0), px(1.0))),
        Some(&MathBoxMetrics::new(px(5.0), px(2.0), px(1.0))),
    );
    assert_eq!(down, Some(px(4.0)));
    assert_eq!(up, Some(px(3.0)));
}

#[test]
fn multiscripts_layout_places_prescripts_and_marker() {
    let mut font = TestFont::new();
    font.set_constant(MathConstant::SubscriptShiftDown, px(4.0));
    font.set_constant(MathConstant::SubscriptTopMax, px(8.0));
    font.set_constant(MathConstant::SubscriptBaselineDropMin, px(1.0));
    font.set_constant(MathConstant::SuperscriptShiftUp, px(5.0));
    font.set_constant(MathConstant::SuperscriptShiftUpCramped, px(3.0));
    font.set_constant(MathConstant::SuperscriptBottomMin, px(2.0));
    font.set_constant(MathConstant::SuperscriptBaselineDropMax, px(1.0));
    font.set_constant(MathConstant::SubSuperscriptGapMin, px(3.0));
    font.set_constant(MathConstant::SuperscriptBottomMaxWithSubscript, px(4.0));
    font.set_constant(MathConstant::SpaceAfterScript, px(2.0));
    let style = style();
    let mut base = MathBoxMetrics::new(px(10.0), px(6.0), px(2.0));
    base.italic_correction = px(3.0);
    let scripts = split(4, Some(1)).expect("prescripts");
    assert_eq!(scripts.postscripts, Vec::<(usize, usize)>::new());
    assert_eq!(scripts.prescripts, vec![(2, 3)]);
    assert_eq!(scripts.prescripts_marker, Some(1));
    let children = FixedLayouts::new(vec![
        MathLayout::from_metrics(base),
        MathLayout::from_metrics(MathBoxMetrics::zero()),
        layout(4.0, 3.0, 1.0),
        layout(5.0, 2.0, 1.0),
    ]);
    let result = layout_multiscripts(&style, &font, &children, scripts, None);
    assert_eq!(result.metrics.inline_size, px(17.0));
    let placed = |index: usize| {
        result
            .children
            .iter()
            .find(|child| child.index == index)
            .unwrap_or_else(|| panic!("child {index} was not placed"))
            .offset
    };
    assert_eq!(placed(0).x, px(7.0));
    assert_eq!(placed(1).x, px(7.0));
    assert_eq!(
        placed(2),
        mjw::geometry::LogicalPoint::new(px(3.0), px(4.0))
    );
    assert_eq!(
        placed(3),
        mjw::geometry::LogicalPoint::new(px(2.0), px(-5.0))
    );

    let post = Multiscripts {
        postscripts: vec![(1, 2)],
        prescripts: Vec::new(),
        base_glyph: None,
        base_properties: None,
        prescripts_marker: None,
    };
    let post_children = FixedLayouts::new(vec![
        MathLayout::from_metrics(base),
        layout(4.0, 3.0, 1.0),
        layout(5.0, 2.0, 1.0),
    ]);
    let result = layout_multiscripts(&style, &font, &post_children, post, None);
    assert_eq!(result.metrics.inline_size, px(20.0));
    assert_eq!(result.children[1].offset.x, px(10.0));
    assert_eq!(result.children[2].offset.x, px(13.0));
}

fn under_over_font() -> TestFont {
    let mut font = TestFont::new();
    font.set_constant(MathConstant::AxisHeight, px(2.0));
    font.set_constant(MathConstant::UnderbarVerticalGap, px(2.0));
    font.set_constant(MathConstant::UnderbarExtraDescender, px(1.0));
    font.set_constant(MathConstant::OverbarVerticalGap, px(2.0));
    font.set_constant(MathConstant::OverbarExtraAscender, px(1.0));
    font.set_constant(MathConstant::AccentBaseHeight, px(8.0));
    font.set_constant(MathConstant::LowerLimitBaselineDropMin, px(4.0));
    font.set_constant(MathConstant::LowerLimitGapMin, px(1.0));
    font.set_constant(MathConstant::UpperLimitBaselineRiseMin, px(4.0));
    font.set_constant(MathConstant::UpperLimitGapMin, px(1.0));
    font.set_constant(MathConstant::StretchStackBottomShiftDown, px(3.0));
    font.set_constant(MathConstant::StretchStackTopShiftUp, px(3.0));
    font.set_constant(MathConstant::StretchStackGapBelowMin, px(4.0));
    font.set_constant(MathConstant::StretchStackGapAboveMin, px(5.0));
    font
}

#[test]
fn under_over_shifts_follow_limit_stretchy_and_accent_cases() {
    let font = under_over_font();
    let style = style();
    let base = layout(10.0, 6.0, 2.0);
    let script = layout(6.0, 3.0, 1.0);

    let props = [Some(lookup("x", OperatorForm::Prefix))];
    let children = FixedLayouts::new(vec![base.clone(), script.clone()]);
    let result = layout_under_over(
        &style,
        &font,
        &children,
        UnderOver {
            kind: UnderOverKind::Under,
            properties: &props,
            flags: UnderOverFlags::default(),
            stretch: None,
        },
    );
    // The third case uses UnderbarVerticalGap alone, with no term for the script's ascent.
    assert_eq!(
        result.children[1].offset,
        mjw::geometry::LogicalPoint::new(px(2.0), px(4.0))
    );
    assert_eq!(result.metrics.ascent, px(6.0));
    assert_eq!(result.metrics.descent, px(6.0));

    let large = [Some(lookup("\u{2211}", OperatorForm::Prefix))];
    let children = FixedLayouts::new(vec![base.clone(), script.clone()]);
    let result = layout_under_over(
        &style,
        &font,
        &children,
        UnderOver {
            kind: UnderOverKind::Under,
            properties: &large,
            flags: UnderOverFlags::default(),
            stretch: None,
        },
    );
    assert_eq!(result.children[1].offset.y, px(6.0));
    assert_eq!(result.metrics.descent, px(7.0));

    let both = OperatorProperties {
        large_op: true,
        stretchy: true,
        stretch_axis: Axis::Inline,
        ..lookup("\u{2192}", OperatorForm::Infix)
    };
    let children = FixedLayouts::new(vec![base.clone(), script.clone()]);
    let result = layout_under_over(
        &style,
        &font,
        &children,
        UnderOver {
            kind: UnderOverKind::Under,
            properties: &[Some(both)],
            flags: UnderOverFlags::default(),
            stretch: None,
        },
    );
    // The large-op limit case takes priority over the stretchy-inline case.
    assert_eq!(result.children[1].offset.y, px(6.0));

    let stretchy = OperatorProperties {
        large_op: false,
        stretchy: true,
        stretch_axis: Axis::Inline,
        ..lookup("\u{2192}", OperatorForm::Infix)
    };
    let children = FixedLayouts::new(vec![base.clone(), script.clone()]);
    let result = layout_under_over(
        &style,
        &font,
        &children,
        UnderOver {
            kind: UnderOverKind::Under,
            properties: &[Some(stretchy)],
            flags: UnderOverFlags::default(),
            stretch: None,
        },
    );
    // The stretchy base reads StretchStackGapAboveMin below it.
    assert_eq!(result.children[1].offset.y, px(10.0));

    let mut slanted_base = MathBoxMetrics::new(px(10.0), px(6.0), px(2.0));
    slanted_base.italic_correction = px(2.0);
    let children = FixedLayouts::new(vec![MathLayout::from_metrics(slanted_base), script.clone()]);
    let result = layout_under_over(
        &style,
        &font,
        &children,
        UnderOver {
            kind: UnderOverKind::Under,
            properties: &large,
            flags: UnderOverFlags::default(),
            stretch: None,
        },
    );
    // The large operator's italic correction shifts the underscript left by half of it.
    assert_eq!(result.children[1].offset.x, px(1.0));
    assert_eq!(result.metrics.inline_size, px(10.0));

    let accent_base = layout(10.0, 6.0, 2.0);
    let accent_over = {
        let mut metrics = MathBoxMetrics::new(px(8.0), px(2.0), px(1.0));
        metrics.top_accent_attachment = Some(px(1.0));
        MathLayout::from_metrics(metrics)
    };
    let children = FixedLayouts::new(vec![accent_base, accent_over]);
    let result = layout_under_over(
        &style,
        &font,
        &children,
        UnderOver {
            kind: UnderOverKind::Over,
            properties: &props,
            flags: UnderOverFlags {
                accent: true,
                accent_under: false,
            },
            stretch: None,
        },
    );
    // The accent's attachment lands at the base centre, widening the box to 12px.
    assert_eq!(result.metrics.inline_size, px(12.0));
    assert_eq!(result.children[0].offset.x, Au(0));
    assert_eq!(
        result.children[1].offset,
        mjw::geometry::LogicalPoint::new(px(4.0), px(-8.0))
    );
    // AccentBaseHeight (8) minus the base line-ascent (6), plus the base ink ascent (6) and the
    // overbar extra ascender (1).
    assert_eq!(result.metrics.ascent, px(11.0));
    assert_eq!(result.metrics.descent, px(2.0));

    let over_stretchy = FixedLayouts::new(vec![base.clone(), script.clone()]);
    let result = layout_under_over(
        &style,
        &font,
        &over_stretchy,
        UnderOver {
            kind: UnderOverKind::Over,
            properties: &[Some(stretchy)],
            flags: UnderOverFlags::default(),
            stretch: None,
        },
    );
    // The stretchy base reads StretchStackGapBelowMin above it: 4 + descent 1 = 5.
    assert_eq!(result.children[1].offset.y, px(-11.0));
}

#[test]
fn padded_and_space_boxes_clamp_negative_sizes() {
    let child = layout(10.0, 8.0, 2.0);
    let children = FixedLayouts::new(vec![child]);
    let parameters = PaddedParameters {
        width: PaddedLength::Relative(px(-20.0)),
        height: PaddedLength::Relative(px(-10.0)),
        depth: PaddedLength::Absolute(px(-1.0)),
        voffset: PaddedLength::Absolute(px(3.0)),
        lspace: PaddedLength::Relative(px(-5.0)),
    };
    let result = layout_mpadded(&children, parameters, None);
    assert_eq!(result.metrics.inline_size, Au(0));
    assert_eq!(result.metrics.ascent, Au(0));
    assert_eq!(result.metrics.descent, Au(0));
    assert_eq!(result.metrics.ink_ascent, px(11.0));
    assert_eq!(result.metrics.ink_descent, px(-1.0));
    assert_eq!(
        result.children[0].offset,
        mjw::geometry::LogicalPoint::new(Au(0), px(-3.0))
    );

    let default = layout_mpadded(&children, PaddedParameters::default(), None);
    // The default requested depth is the inner line-ascent, per the spec.
    assert_eq!(default.metrics.inline_size, px(10.0));
    assert_eq!(default.metrics.ascent, px(8.0));
    assert_eq!(default.metrics.descent, px(8.0));
    assert_eq!(default.metrics.ink_ascent, px(8.0));
    assert_eq!(default.metrics.ink_descent, px(2.0));
    assert_eq!(
        default.children[0].offset,
        mjw::geometry::LogicalPoint::new(Au(0), Au(0))
    );

    let style = style();
    let padded_style = padded_parameters(&style);
    assert_eq!(padded_style, PaddedParameters::default());

    let space = layout_space(px(-1.0), px(-2.0), px(-3.0));
    assert_eq!(space.metrics, MathBoxMetrics::zero());
    let space = layout_space(px(4.0), px(5.0), px(1.0));
    assert_eq!(
        space.metrics,
        MathBoxMetrics::new(px(4.0), px(5.0), px(1.0))
    );
}

#[test]
fn mpadded_forwards_stretch_to_its_inner_row() {
    let children = FixedLayouts::new(vec![layout(10.0, 8.0, 2.0)]);
    let target = StretchTarget {
        ascent: px(20.0),
        descent: px(4.0),
        inline: Au(0),
    };
    let _ = layout_mpadded(&children, PaddedParameters::default(), Some(target));
    assert_eq!(*children.calls.borrow(), vec![(0, Some(target))]);
}

#[test]
fn fraction_with_zero_default_rule_uses_the_no_bar_algorithm() {
    let mut font = fraction_font();
    font.set_constant(MathConstant::FractionRuleThickness, Au(0));
    let style = style();
    let children = FixedLayouts::new(vec![layout(8.0, 4.0, 1.0), layout(6.0, 3.0, 2.0)]);
    let result = layout_fraction(
        &style,
        &font,
        FractionBar {
            thickness: None,
            device_pixel: px(1.0),
        },
        &children,
        None,
    );
    assert!(result.rules.is_empty());
    assert_eq!(
        result.children[0].offset,
        LogicalPoint::new(px(0.0), px(-5.0))
    );
    assert_eq!(
        result.children[1].offset,
        LogicalPoint::new(px(1.0), px(5.0))
    );
}

#[test]
fn fraction_numerator_takes_the_parent_stretch_and_moves_its_glyphs() {
    let font = fraction_font();
    let style = style();
    let mut numerator = layout(8.0, 4.0, 1.0);
    numerator.glyphs.push(MathGlyphRun {
        origin: LogicalPoint::new(Au(0), Au(0)),
        size: LogicalSize::new(px(8.0), px(5.0)),
        glyphs: Vec::new(),
        replaces: None,
    });
    let children = FixedLayouts::new(vec![numerator, layout(6.0, 3.0, 2.0)]);
    let target = StretchTarget {
        ascent: Au(0),
        descent: Au(0),
        inline: px(30.0),
    };
    let mut result = layout_fraction(
        &style,
        &font,
        FractionBar {
            thickness: None,
            device_pixel: px(1.0),
        },
        &children,
        Some(target),
    );
    assert_eq!(*children.calls.borrow(), vec![(0, Some(target)), (1, None)]);
    assert_eq!(result.glyphs.len(), 1);
    assert_eq!(result.glyphs[0].origin.x, Au(0));
    stretch_fraction(&mut result, px(20.0));
    assert_eq!(result.children[0].offset.x, px(6.0));
    assert_eq!(result.glyphs[0].origin.x, px(6.0));
}

#[test]
fn scripted_base_takes_the_parent_stretch() {
    let font = TestFont::new();
    let style = style();
    let children = FixedLayouts::new(vec![layout(8.0, 4.0, 1.0), layout(4.0, 3.0, 1.0)]);
    let target = StretchTarget {
        ascent: px(12.0),
        descent: px(2.0),
        inline: Au(0),
    };
    let _ = layout_script(
        &style,
        &font,
        &children,
        Script {
            kind: ScriptKind::Subscript,
            properties: &[None],
            base_glyph: None,
            stretch: Some(target),
            cramped: false,
        },
    );
    assert_eq!(*children.calls.borrow(), vec![(0, Some(target)), (1, None)]);
}

#[test]
fn multiscripts_base_takes_the_parent_stretch() {
    let font = TestFont::new();
    let style = style();
    let scripts = split(3, None).expect("a postscript pair");
    let children = FixedLayouts::new(vec![
        layout(8.0, 4.0, 1.0),
        layout(4.0, 3.0, 1.0),
        layout(5.0, 2.0, 1.0),
    ]);
    let target = StretchTarget {
        ascent: px(12.0),
        descent: px(2.0),
        inline: Au(0),
    };
    let _ = layout_multiscripts(&style, &font, &children, scripts, Some(target));
    assert_eq!(
        *children.calls.borrow(),
        vec![(0, Some(target)), (1, None), (2, None)]
    );
}
