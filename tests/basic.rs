use app_units::Au;
use mjw::dictionary::{Axis, OperatorForm, OperatorProperties, lookup, properties};
use mjw::font::{Fallback, FallbackFont, FallbackMetrics, MathConstant, MathFont, constant_length};
use mjw::geometry::MathBoxMetrics;
use mjw::layout::{centering_offset, snap_rule_thickness};

#[test]
fn box_metrics_shift_and_union() {
    let first = MathBoxMetrics {
        inline_size: Au::from_px(10),
        ascent: Au::from_px(8),
        descent: Au::from_px(2),
        ink_ascent: Au::from_px(7),
        ink_descent: Au::from_px(1),
        italic_correction: Au::from_px(3),
        top_accent_attachment: None,
    };
    let second = MathBoxMetrics::new(Au::from_px(6), Au::from_px(5), Au::from_px(4));
    let shifted = first.shifted(Au::from_px(2));
    assert_eq!(shifted.ascent, Au::from_px(6));
    assert_eq!(shifted.descent, Au::from_px(4));
    assert_eq!(shifted.ink_ascent, Au::from_px(5));
    assert_eq!(shifted.ink_descent, Au::from_px(3));
    let union = first.union(&second);
    assert_eq!(union.inline_size, Au::from_px(10));
    assert_eq!(union.ascent, Au::from_px(8));
    assert_eq!(union.descent, Au::from_px(4));
}

#[test]
fn dictionary_retries_other_forms_without_explicit_form() {
    let infix = lookup("%", OperatorForm::Infix);
    assert_ne!(
        infix,
        OperatorProperties {
            left_space: 5.0 / 18.0,
            right_space: 5.0 / 18.0,
            stretch_axis: Axis::Block,
            stretchy: false,
            symmetric: false,
            fence: false,
            separator: false,
            large_op: false,
            movable_limits: false,
        }
    );
    assert_eq!(properties("%", OperatorForm::Prefix, false), infix);
    assert_eq!(
        properties("%", OperatorForm::Prefix, true).left_space,
        5.0 / 18.0
    );
}

#[test]
fn fallback_constants_and_rule_snapping() {
    let font = FallbackFont::new(FallbackMetrics::zero());
    assert_eq!(
        MathConstant::ScriptPercentScaleDown.fallback(&font.fallbacks()),
        Some(Fallback::Fraction(0.71))
    );
    assert_eq!(constant_length(&font, MathConstant::MathLeading), Au(0));
    assert_eq!(snap_rule_thickness(Au(0), Au(60)), Au(0));
    assert_eq!(snap_rule_thickness(Au(1), Au(60)), Au(60));
    assert_eq!(snap_rule_thickness(Au(61), Au(60)), Au(60));
    assert_eq!(centering_offset(Au(100), Au(40)), Au(30));
}

#[test]
fn fallback_font_has_no_glyphs() {
    let font = FallbackFont::new(FallbackMetrics::zero());
    assert!(font.glyph('x').is_none());
    assert_eq!(font.advance(mjw::font::Glyph::new(1)), Au(0));
}
