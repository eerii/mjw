//! The computed style an element carries into its layout algorithm.

use app_units::Au;
use style::computed_values::math_shift::T as MathShift;
use style::computed_values::math_style::T as MathStyle;
use style::properties::ComputedValues;
use style::values::computed::MathLineThickness;
use style::values::computed::{
    LengthPercentage, LengthPercentageOrAuto, MathBoolean, MathForm, MathLength,
};

use crate::dictionary::{OperatorAttributes, OperatorForm, StretchSize};
use crate::font::{MathConstant, MathFont, constant_length};
use crate::layout::padded::{PaddedLength, PaddedParameters};
use crate::layout::row::{RowChild, RowParent, operator_properties};
use crate::layout::under_over::UnderOverFlags;

/// Accent operators in the MathML3 operator dictionary, which `<mo accent>` defaults to.
const ACCENT_OPERATORS: &str = concat!(
    "\u{2B}\u{2D}\u{2E}\u{5E}\u{5F}\u{60}\u{7E}\u{A8}\u{AF}\u{B4}\u{B8}\u{2C6}",
    "\u{2C7}\u{2D8}\u{2D9}\u{2DB}\u{2DC}\u{2DD}\u{203E}\u{2190}\u{2192}\u{2212}\u{27F6}",
);

/// A percentage basis large enough that resolving a `calc()` twice recovers its percentage term
/// without losing small coefficients to app-unit truncation.
const CALC_PERCENTAGE_BASIS_PX: f32 = 10_000.0;

/// A script child of an under/over construct, with its style and operator text.
pub struct AccentScript<'a> {
    pub style: &'a ComputedValues,
    pub operator: Option<&'a str>,
}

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

/// The `<mo>` attributes overriding the dictionary, with spaces resolved against its font size.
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
        min_size: stretch_size(&math.math_minsize),
        max_size: stretch_size(&math.math_maxsize),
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

fn percentage_free_length(value: &LengthPercentage, font_size: Au) -> Option<Au> {
    if value.to_percentage().is_some() {
        return None;
    }
    if !value.has_percentage() {
        return Some(value.to_used_value(font_size));
    }
    // A calc() is affine in its percentage basis, so equal resolutions mean no percentage term.
    let at_zero = value.to_used_value(Au(0));
    let at_basis = value.to_used_value(Au::from_f32_px(CALC_PERCENTAGE_BASIS_PX));
    (at_zero == at_basis).then(|| value.to_used_value(font_size))
}

fn stretch_size(value: &LengthPercentageOrAuto) -> Option<StretchSize> {
    let LengthPercentageOrAuto::LengthPercentage(value) = value else {
        return None;
    };
    if let Some(percentage) = value.to_percentage() {
        return Some(StretchSize::Percentage(percentage.0));
    }
    if let Some(length) = percentage_free_length(value, Au(0)) {
        return Some(StretchSize::Length(length));
    }
    // A calc() is affine in its percentage basis, so two resolutions recover its two terms.
    let length = value.to_used_value(Au(0));
    let at_basis = value.to_used_value(Au::from_f32_px(CALC_PERCENTAGE_BASIS_PX));
    let ratio = (at_basis.to_f32_px() - length.to_f32_px()) / CALC_PERCENTAGE_BASIS_PX;
    Some(StretchSize::Calc { length, ratio })
}

fn accent_operator(character: char) -> bool {
    ACCENT_OPERATORS.contains(character)
}

fn accent_flag(parent: MathBoolean, child: Option<bool>) -> bool {
    match parent {
        MathBoolean::True => true,
        MathBoolean::False => false,
        MathBoolean::None => child.unwrap_or(false),
    }
}

fn accent_child(script: AccentScript<'_>) -> Option<bool> {
    match script.style.get_math().math_accent {
        MathBoolean::True => Some(true),
        MathBoolean::False => Some(false),
        MathBoolean::None => {
            let operator = script.operator?;
            let mut characters = operator.chars();
            let character = characters.next()?;
            if characters.next().is_some() {
                return Some(false);
            }
            Some(accent_operator(character))
        }
    }
}

/// The accent flags of an under/over construct, including legacy `mo@accent` defaults.
/// <https://w3c.github.io/mathml-core/#underscripts-and-overscripts-munder-mover-munderover>
pub fn under_over_flags(
    style: &ComputedValues,
    under: Option<AccentScript<'_>>,
    over: Option<AccentScript<'_>>,
) -> UnderOverFlags {
    let math = style.get_math();
    UnderOverFlags {
        accent: accent_flag(math.math_accent, over.and_then(accent_child)),
        accent_under: accent_flag(math.math_accent_under, under.and_then(accent_child)),
    }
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
        MathLength::Absolute(value) => percentage_free_length(value, font_size)
            .map_or(PaddedLength::Default, PaddedLength::Absolute),
        MathLength::Relative(value) => percentage_free_length(value, font_size)
            .map_or(PaddedLength::Default, PaddedLength::Relative),
        MathLength::None => PaddedLength::Default,
    }
}

/// The value of a `math-mspace-*` longhand, where a percentage resolves against no box, so it is
/// as good as absent.
/// <https://w3c.github.io/mathml-core/#space-mspace>
pub fn mspace_length(value: &LengthPercentageOrAuto, font_size: Au) -> Au {
    let LengthPercentageOrAuto::LengthPercentage(value) = value else {
        return Au(0);
    };
    percentage_free_length(value, font_size).map_or(Au(0), |length| length.max(Au(0)))
}

/// The sizes requested by `mspace`, with percentages absent and negatives clamped to zero.
/// <https://w3c.github.io/mathml-core/#space-mspace>
pub fn mspace_parameters(style: &ComputedValues) -> SpaceParameters {
    let math = style.get_math();
    let font_size = font_size(style);
    SpaceParameters {
        width: mspace_length(&math.math_mspace_width, font_size),
        ascent: mspace_length(&math.math_mspace_height, font_size),
        descent: mspace_length(&math.math_mspace_depth, font_size),
    }
}

/// The resolved `mspace` dimensions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpaceParameters {
    pub width: Au,
    pub ascent: Au,
    pub descent: Au,
}

/// The `mfrac` bar thickness, with percentages relative to `FractionRuleThickness`.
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
