//! The computed style an element carries into its layout algorithm.

use app_units::Au;
use style::computed_values::math_shift::T as MathShift;
use style::computed_values::math_style::T as MathStyle;
use style::properties::ComputedValues;
use style::values::computed::MathLineThickness;
use style::values::computed::{LengthPercentageOrAuto, MathBoolean, MathForm, MathLength};

use crate::dictionary::{OperatorAttributes, OperatorForm};
use crate::font::{MathConstant, MathFont, constant_length};
use crate::layout::padded::{PaddedLength, PaddedParameters};
use crate::layout::row::{RowChild, RowParent, operator_properties};

pub fn font_size(style: &ComputedValues) -> Au {
    Au::from_f32_px(style.get_font().font_size.computed_size().px())
}

pub fn is_compact(style: &ComputedValues) -> bool {
    style.get_font().math_style == MathStyle::Compact
}

/// Whether compact `math-shift` applies, asking for the cramped shift.
/// <https://w3c.github.io/mathml-core/#the-math-shift>
pub fn is_cramped(style: &ComputedValues) -> bool {
    style.get_font().math_shift == MathShift::Compact
}

/// The `<mo>` attributes that override the dictionary, with `lspace` and `rspace` resolved against
/// the operator's own font size.
/// <https://w3c.github.io/mathml-core/#dictionary-based-attributes>
pub fn operator_attributes(style: &ComputedValues) -> (OperatorAttributes, Au) {
    let math = style.get_math();
    let font_size = font_size(style);
    let attributes = OperatorAttributes {
        form: match math.math_form {
            MathForm::None => None,
            MathForm::Prefix => Some(OperatorForm::Prefix),
            MathForm::Infix => Some(OperatorForm::Infix),
            MathForm::Postfix => Some(OperatorForm::Postfix),
        },
        left_space: math.math_lspace.to_used_value(font_size),
        right_space: math.math_rspace.to_used_value(font_size),
        stretchy: specified_boolean(math.math_stretchy),
        symmetric: specified_boolean(math.math_symmetric),
        large_op: specified_boolean(math.math_largeop),
        movable_limits: specified_boolean(math.math_movablelimits),
        // TODO: a `minsize`/`maxsize` percentage should resolve against the glyph. It uses the font
        // size until the operator is read with the font at hand.
        min_size: math.math_minsize.to_used_value(font_size),
        max_size: math.math_maxsize.to_used_value(font_size),
    };
    (attributes, font_size)
}

fn specified_boolean(value: MathBoolean) -> Option<bool> {
    match value {
        MathBoolean::None => None,
        MathBoolean::False => Some(false),
        MathBoolean::True => Some(true),
    }
}

/// Whether a computed `accent` or `accentunder` asks for an accent.
/// <https://w3c.github.io/mathml-core/#underscripts-and-overscripts-munder-mover-munderover>
pub fn is_true(value: &MathBoolean) -> bool {
    matches!(value, MathBoolean::True)
}

/// The requested parameters of an `mpadded`, resolved against its font size.
/// <https://w3c.github.io/mathml-core/#inner-box-and-requested-parameters>
pub fn padded_parameters(style: &ComputedValues) -> PaddedParameters {
    let math = style.get_math();
    let font_size = font_size(style);
    PaddedParameters {
        width: padded_length(&math.math_mpadded_width, font_size),
        height: padded_length(&math.math_mpadded_height, font_size),
        depth: padded_length(&math.math_mpadded_depth, font_size),
        voffset: padded_length(&math.math_mpadded_voffset, font_size),
        lspace: padded_length(&math.math_mpadded_lspace, font_size),
    }
}

fn padded_length(value: &MathLength, font_size: Au) -> PaddedLength {
    match value {
        MathLength::Absolute(value) if value.has_percentage() => PaddedLength::Default,
        MathLength::Absolute(value) => PaddedLength::Absolute(value.to_used_value(font_size)),
        MathLength::Relative(value) if value.has_percentage() => PaddedLength::Default,
        MathLength::Relative(value) => PaddedLength::Relative(value.to_used_value(font_size)),
        MathLength::None => PaddedLength::Default,
    }
}

/// The value of a `math-mspace-*` longhand, where a percentage resolves against no box, so it is
/// as good as absent.
/// <https://w3c.github.io/mathml-core/#space-mspace>
pub fn mspace_length(value: &LengthPercentageOrAuto, font_size: Au) -> Au {
    match value {
        LengthPercentageOrAuto::LengthPercentage(value) if !value.has_percentage() => {
            value.to_used_value(font_size).max(Au(0))
        }
        _ => Au(0),
    }
}

/// The `linethickness` of an `mfrac`, `None` for the `FractionRuleThickness` default. A percentage
/// resolves against that default, and the deprecated `thin`, `medium` and `thick` keep it. A
/// negative thickness is no bar.
/// <https://w3c.github.io/mathml-core/#fractions-mfrac>
pub fn fraction_rule_thickness(style: &ComputedValues, font: &impl MathFont) -> Option<Au> {
    let MathLineThickness::Length(ref thickness) = style.get_math().math_linethickness else {
        return None;
    };
    let default = constant_length(font, MathConstant::FractionRuleThickness);
    Some(thickness.to_used_value(default).max(Au(0)))
}

/// Whether an under/over construct in compact style gets its scripts beside it, like `msub` does.
/// <https://w3c.github.io/mathml-core/#underscripts-and-overscripts-munder-mover-munderover>
pub fn moves_limits(style: &ComputedValues, parent: RowParent, children: &[RowChild]) -> bool {
    is_compact(style)
        && operator_properties(parent, children)
            .first()
            .and_then(|properties| *properties)
            .is_some_and(|properties| properties.movable_limits)
}
