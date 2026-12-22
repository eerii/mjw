mod support;

use app_units::Au;
use mjw::dictionary::{Axis, OperatorForm, StretchSize, lookup, properties};
use mjw::layout::row::{RowChild, RowParent, row_adds_space};
use mjw::mathml_italics::map_char;
use mjw::style::{
    fraction_rule_thickness, is_compact, is_cramped, moves_limits, mspace_parameters,
    operator_attributes, padded_parameters,
};
use mjw::unicode::bidi_mirrored;
use style::computed_values::math_shift::T as MathShift;
use style::computed_values::math_style::T as MathStyle;
use style::values::computed::{
    Length, LengthPercentage, MathBoolean, MathForm, MathLength, MathLineThickness, Percentage,
};
use support::{TestFont, px, style, style_with};

fn length(value: f32) -> LengthPercentage {
    LengthPercentage::new_length(Length::new(value))
}

fn percent(value: f32) -> LengthPercentage {
    LengthPercentage::new_percent(Percentage(value))
}

#[test]
fn dictionary_lookup_forms_overlays_and_axes() {
    let plus = lookup("+", OperatorForm::Infix);
    assert_eq!(plus.left_space, 4.0 / 18.0);
    assert_eq!(plus.right_space, 4.0 / 18.0);
    assert_eq!(plus.stretch_axis, Axis::Block);
    assert!(!plus.fence);

    let open = lookup("(", OperatorForm::Prefix);
    assert!(open.stretchy);
    assert!(open.symmetric);
    assert!(open.fence);
    assert_eq!(open.stretch_axis, Axis::Block);

    let arrow = lookup("\u{2192}", OperatorForm::Infix);
    assert!(arrow.stretchy);
    assert_eq!(arrow.stretch_axis, Axis::Inline);

    let equals = lookup("=", OperatorForm::Infix);
    assert_eq!(equals.stretch_axis, Axis::Inline);

    let sum = properties("\u{2211}", OperatorForm::Infix, false);
    assert!(sum.large_op);
    assert!(sum.movable_limits);
    assert_eq!(sum.left_space, 3.0 / 18.0);

    let forced = properties("\u{2211}", OperatorForm::Infix, true);
    assert!(!forced.large_op);
    assert_eq!(forced.left_space, 5.0 / 18.0);

    let overlay = lookup("\u{2192}\u{20D2}", OperatorForm::Infix);
    assert_eq!(overlay.stretchy, arrow.stretchy);
    assert_eq!(overlay.left_space, arrow.left_space);

    let wire = lookup("\u{223F}", OperatorForm::Infix);
    assert_eq!(wire.left_space, 3.0 / 18.0);
    assert_eq!(wire.right_space, 3.0 / 18.0);
}

#[test]
fn stretch_sizes_resolve_against_the_glyph() {
    assert_eq!(StretchSize::Length(px(12.0)).resolve(px(10.0)), px(12.0));
    assert_eq!(StretchSize::Percentage(1.5).resolve(px(10.0)), px(15.0));
    assert_eq!(
        StretchSize::Calc {
            length: px(2.0),
            ratio: 2.0,
        }
        .resolve(px(10.0)),
        px(22.0)
    );
}

#[test]
fn operator_attributes_preserve_percentages_for_the_stretch() {
    let style = style_with(|style| {
        let math = style.mutate_math();
        math.math_form = MathForm::Postfix;
        math.math_lspace =
            style::values::computed::LengthPercentageOrAuto::LengthPercentage(length(3.0));
        math.math_rspace = style::values::computed::LengthPercentageOrAuto::Auto;
        math.math_stretchy = MathBoolean::True;
        math.math_symmetric = MathBoolean::False;
        math.math_largeop = MathBoolean::True;
        math.math_movablelimits = MathBoolean::False;
        math.math_minsize =
            style::values::computed::LengthPercentageOrAuto::LengthPercentage(percent(2.0));
        math.math_maxsize =
            style::values::computed::LengthPercentageOrAuto::LengthPercentage(length(7.0));
    });
    let (attributes, _font_size) = operator_attributes(&style);
    assert_eq!(attributes.form, Some(OperatorForm::Postfix));
    assert_eq!(attributes.left_space, Some(px(3.0)));
    assert_eq!(attributes.right_space, None);
    assert_eq!(attributes.stretchy, Some(true));
    assert_eq!(attributes.symmetric, Some(false));
    assert_eq!(attributes.large_op, Some(true));
    assert_eq!(attributes.movable_limits, Some(false));
    assert_eq!(attributes.min_size, Some(StretchSize::Percentage(2.0)));
    assert_eq!(attributes.max_size, Some(StretchSize::Length(px(7.0))));
}

#[test]
fn padded_and_mspace_parameters_follow_the_attributes() {
    let style = style_with(|style| {
        let math = style.mutate_math();
        math.math_mpadded_width = MathLength::Relative(length(-2.0));
        math.math_mpadded_height = MathLength::Absolute(percent(0.5));
        math.math_mpadded_depth = MathLength::Absolute(length(3.0));
        math.math_mpadded_voffset = MathLength::Relative(length(1.0));
        math.math_mpadded_lspace = MathLength::Absolute(length(5.0));
        math.math_mspace_width =
            style::values::computed::LengthPercentageOrAuto::LengthPercentage(length(6.0));
        math.math_mspace_height =
            style::values::computed::LengthPercentageOrAuto::LengthPercentage(length(-1.0));
        math.math_mspace_depth =
            style::values::computed::LengthPercentageOrAuto::LengthPercentage(percent(0.5));
        math.math_linethickness = MathLineThickness::Length(percent(2.0));
    });
    let padded = padded_parameters(&style);
    assert_eq!(padded.width.resolve(px(10.0)), px(8.0));
    assert_eq!(padded.height.resolve(px(10.0)), px(10.0));
    assert_eq!(padded.depth.resolve(px(10.0)), px(3.0));
    assert_eq!(padded.voffset.resolve(Au(0)), px(1.0));
    assert_eq!(padded.lspace.resolve(Au(0)), px(5.0));

    let space = mspace_parameters(&style);
    assert_eq!(space.width, px(6.0));
    assert_eq!(space.ascent, Au(0));
    assert_eq!(space.descent, Au(0));

    let font = TestFont::new();
    assert_eq!(fraction_rule_thickness(&style, &font), Some(px(2.0)));
    let suggested = style_with(|style| {
        style.mutate_math().math_linethickness = MathLineThickness::Medium;
    });
    assert_eq!(fraction_rule_thickness(&suggested, &font), None);
    let thin = style_with(|style| {
        style.mutate_math().math_linethickness = MathLineThickness::Thin;
    });
    assert_eq!(fraction_rule_thickness(&thin, &font), None);
}

#[test]
fn compact_style_and_limit_movement() {
    let normal = style();
    assert!(!is_compact(&normal));
    assert!(!is_cramped(&normal));

    let compact = style_with(|style| {
        let font = style.mutate_font();
        font.math_style = MathStyle::Compact;
        font.math_shift = MathShift::Compact;
    });
    assert!(is_compact(&compact));
    assert!(is_cramped(&compact));

    let children = [RowChild::Operator {
        text: "\u{2211}".to_owned(),
        attributes: Default::default(),
        font_size: px(20.0),
    }];
    assert!(moves_limits(&compact, RowParent::Grouping, &children));
    assert!(!moves_limits(&normal, RowParent::Grouping, &children));
    assert!(!row_adds_space(&children));
    assert!(row_adds_space(&[
        children[0].clone(),
        RowChild::Box { space_like: false },
    ]));
    assert!(!row_adds_space(&[
        RowChild::Operator {
            text: "+".to_owned(),
            attributes: Default::default(),
            font_size: px(20.0),
        },
        RowChild::Box { space_like: true },
    ]));
}

#[test]
fn unicode_and_italics_helpers() {
    assert_eq!(bidi_mirrored('('), Some(')'));
    assert_eq!(bidi_mirrored(')'), Some('('));
    assert_eq!(bidi_mirrored('a'), None);
    assert_eq!(map_char('a'), Some('\u{1D44E}'));
    assert_eq!(map_char('1'), None);
}
