use crate::dictionary::Axis;
use crate::geometry::MathBoxMetrics;
use app_units::Au;

/// A constant of the font's MATH table, numbered as the OpenType table lists it so that a host can
/// pass the value straight to the font library it reads the table with.
/// <https://learn.microsoft.com/en-us/typography/opentype/spec/math#mathconstants-table>
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(u8)]
pub enum MathConstant {
    ScriptPercentScaleDown = 0,
    ScriptScriptPercentScaleDown = 1,
    DelimitedSubFormulaMinHeight = 2,
    DisplayOperatorMinHeight = 3,
    MathLeading = 4,
    AxisHeight = 5,
    AccentBaseHeight = 6,
    FlattenedAccentBaseHeight = 7,
    SubscriptShiftDown = 8,
    SubscriptTopMax = 9,
    SubscriptBaselineDropMin = 10,
    SuperscriptShiftUp = 11,
    SuperscriptShiftUpCramped = 12,
    SuperscriptBottomMin = 13,
    SuperscriptBaselineDropMax = 14,
    SubSuperscriptGapMin = 15,
    SuperscriptBottomMaxWithSubscript = 16,
    SpaceAfterScript = 17,
    UpperLimitGapMin = 18,
    UpperLimitBaselineRiseMin = 19,
    LowerLimitGapMin = 20,
    LowerLimitBaselineDropMin = 21,
    StackTopShiftUp = 22,
    StackTopDisplayStyleShiftUp = 23,
    StackBottomShiftDown = 24,
    StackBottomDisplayStyleShiftDown = 25,
    StackGapMin = 26,
    StackDisplayStyleGapMin = 27,
    StretchStackTopShiftUp = 28,
    StretchStackBottomShiftDown = 29,
    StretchStackGapAboveMin = 30,
    StretchStackGapBelowMin = 31,
    FractionNumeratorShiftUp = 32,
    FractionNumeratorDisplayStyleShiftUp = 33,
    FractionDenominatorShiftDown = 34,
    FractionDenominatorDisplayStyleShiftDown = 35,
    FractionNumeratorGapMin = 36,
    FractionNumDisplayStyleGapMin = 37,
    FractionRuleThickness = 38,
    FractionDenominatorGapMin = 39,
    FractionDenomDisplayStyleGapMin = 40,
    SkewedFractionHorizontalGap = 41,
    SkewedFractionVerticalGap = 42,
    OverbarVerticalGap = 43,
    OverbarRuleThickness = 44,
    OverbarExtraAscender = 45,
    UnderbarVerticalGap = 46,
    UnderbarRuleThickness = 47,
    UnderbarExtraDescender = 48,
    RadicalVerticalGap = 49,
    RadicalDisplayStyleVerticalGap = 50,
    RadicalRuleThickness = 51,
    RadicalExtraAscender = 52,
    RadicalKernBeforeDegree = 53,
    RadicalKernAfterDegree = 54,
    RadicalDegreeBottomRaisePercent = 55,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fallback {
    Length(Au),
    Fraction(f32),
}

#[derive(Clone, Copy, Debug)]
pub struct FallbackMetrics {
    pub font_size: Au,
    pub default_rule_thickness: Au,
    pub x_height: Au,
    pub subscript_offset: Au,
    pub superscript_offset: Au,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glyph(u32);

impl Glyph {
    pub const fn new(index: u32) -> Self {
        Glyph(index)
    }

    pub const fn index(self) -> u32 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InkBounds {
    pub ascent: Au,
    pub descent: Au,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlyphVariant {
    pub glyph: Glyph,
    /// The size the font measured for the variant along the stretch axis, its advance for a
    /// horizontal variant and its height for a vertical one.
    pub size: Au,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlyphPart {
    pub glyph: Glyph,
    pub full_advance: Au,
    pub start_connector: Au,
    pub end_connector: Au,
    pub extends: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GlyphAssembly {
    pub parts: Vec<GlyphPart>,
    pub italic_correction: Au,
}

pub trait MathFont {
    /// The constants the font's MATH table leaves out, and the metrics they are derived from.
    /// <https://w3c.github.io/mathml-core/#layout-constants-mathconstants>
    fn fallbacks(&self) -> FallbackMetrics;

    /// The value of a constant the MATH table stores as a percentage. The default reads it as
    /// hundredths of a pixel, how the MATH table encodes them.
    fn percent(&self, constant: MathConstant) -> Option<f32> {
        self.constant(constant)
            .map(|value| value.to_f32_px() / 100.0)
    }

    fn constant(&self, constant: MathConstant) -> Option<Au>;

    fn glyph(&self, character: char) -> Option<Glyph>;

    fn advance(&self, glyph: Glyph) -> Au;

    fn ink_bounds(&self, glyph: Glyph) -> InkBounds;

    fn italic_correction(&self, glyph: Glyph) -> Au;

    /// The growing variants the MATH table names for `glyph` along `axis`, smallest first.
    /// <https://w3c.github.io/mathml-core/#algorithms-for-glyph-stretching>
    fn variants(&self, glyph: Glyph, axis: Axis) -> Vec<GlyphVariant>;

    /// How the MATH table assembles the glyph from parts along `axis`.
    /// <https://w3c.github.io/mathml-core/#algorithms-for-glyph-stretching>
    fn assembly(&self, glyph: Glyph, axis: Axis) -> Option<GlyphAssembly>;

    /// The MATH table's minimum connector overlap.
    /// The MATH table's minimum connector overlap.
    fn min_connector_overlap(&self) -> Au {
        Au(0)
    }

    fn character_metrics(&self, character: char) -> Option<MathBoxMetrics> {
        let glyph = self.glyph(character)?;
        let ink = self.ink_bounds(glyph);
        Some(MathBoxMetrics {
            inline_size: self.advance(glyph),
            ascent: ink.ascent,
            descent: ink.descent,
            ink_ascent: ink.ascent,
            ink_descent: ink.descent,
            italic_correction: self.italic_correction(glyph),
            top_accent_attachment: None,
        })
    }
}

impl MathConstant {
    /// <https://w3c.github.io/mathml-core/#layout-constants-mathconstants>
    pub fn fallback(self, metrics: &FallbackMetrics) -> Option<Fallback> {
        let rule = metrics.default_rule_thickness;
        match self {
            MathConstant::ScriptPercentScaleDown => Some(Fallback::Fraction(0.71)),
            MathConstant::ScriptScriptPercentScaleDown => Some(Fallback::Fraction(0.5041)),
            MathConstant::DelimitedSubFormulaMinHeight => None,
            MathConstant::DisplayOperatorMinHeight => length(Au(0)),
            MathConstant::MathLeading => None,
            MathConstant::AxisHeight => length(metrics.x_height / 2),
            MathConstant::AccentBaseHeight => length(metrics.x_height),
            MathConstant::FlattenedAccentBaseHeight => None,
            MathConstant::SubscriptShiftDown => length(metrics.subscript_offset),
            MathConstant::SubscriptTopMax => length(metrics.x_height * 4 / 5),
            MathConstant::SubscriptBaselineDropMin => length(Au(0)),
            MathConstant::SuperscriptShiftUp => length(metrics.superscript_offset),
            MathConstant::SuperscriptShiftUpCramped => length(Au(0)),
            MathConstant::SuperscriptBottomMin => length(metrics.x_height / 4),
            MathConstant::SuperscriptBaselineDropMax => length(Au(0)),
            MathConstant::SubSuperscriptGapMin => length(rule * 4),
            MathConstant::SuperscriptBottomMaxWithSubscript => length(metrics.x_height * 4 / 5),
            MathConstant::SpaceAfterScript => length(metrics.font_size / 24),
            MathConstant::UpperLimitGapMin => length(Au(0)),
            MathConstant::UpperLimitBaselineRiseMin => length(Au(0)),
            MathConstant::LowerLimitGapMin => length(Au(0)),
            MathConstant::LowerLimitBaselineDropMin => length(Au(0)),
            MathConstant::StackTopShiftUp => length(Au(0)),
            MathConstant::StackTopDisplayStyleShiftUp => length(Au(0)),
            MathConstant::StackBottomShiftDown => length(Au(0)),
            MathConstant::StackBottomDisplayStyleShiftDown => length(Au(0)),
            MathConstant::StackGapMin => length(rule * 3),
            MathConstant::StackDisplayStyleGapMin => length(rule * 7),
            MathConstant::StretchStackTopShiftUp => length(Au(0)),
            MathConstant::StretchStackBottomShiftDown => length(Au(0)),
            MathConstant::StretchStackGapAboveMin => length(Au(0)),
            MathConstant::StretchStackGapBelowMin => length(Au(0)),
            MathConstant::FractionNumeratorShiftUp => length(Au(0)),
            MathConstant::FractionNumeratorDisplayStyleShiftUp => length(Au(0)),
            MathConstant::FractionDenominatorShiftDown => length(Au(0)),
            MathConstant::FractionDenominatorDisplayStyleShiftDown => length(Au(0)),
            MathConstant::FractionNumeratorGapMin => length(rule),
            MathConstant::FractionNumDisplayStyleGapMin => length(rule * 3),
            MathConstant::FractionRuleThickness => length(rule),
            MathConstant::FractionDenominatorGapMin => length(rule),
            MathConstant::FractionDenomDisplayStyleGapMin => length(rule * 3),
            MathConstant::SkewedFractionHorizontalGap => None,
            MathConstant::SkewedFractionVerticalGap => None,
            MathConstant::OverbarVerticalGap => length(rule * 3),
            MathConstant::OverbarRuleThickness => None,
            MathConstant::OverbarExtraAscender => length(rule),
            MathConstant::UnderbarVerticalGap => length(rule * 3),
            MathConstant::UnderbarRuleThickness => None,
            MathConstant::UnderbarExtraDescender => length(rule),
            MathConstant::RadicalVerticalGap => length(rule * 5 / 4),
            MathConstant::RadicalDisplayStyleVerticalGap => length(rule + metrics.x_height / 4),
            MathConstant::RadicalRuleThickness => length(rule),
            MathConstant::RadicalExtraAscender => length(rule),
            MathConstant::RadicalKernBeforeDegree => length(metrics.font_size * 5 / 18),
            MathConstant::RadicalKernAfterDegree => length(metrics.font_size * -10 / 18),
            MathConstant::RadicalDegreeBottomRaisePercent => Some(Fallback::Fraction(0.6)),
        }
    }
}

fn length(value: Au) -> Option<Fallback> {
    Some(Fallback::Length(value))
}

/// <https://w3c.github.io/mathml-core/#layout-constants-mathconstants>
pub fn constant_length(font: &impl MathFont, constant: MathConstant) -> Au {
    if let Some(length) = font.constant(constant) {
        return length;
    }
    match constant.fallback(&font.fallbacks()) {
        Some(Fallback::Length(length)) => length,
        _ => Au(0),
    }
}

/// <https://w3c.github.io/mathml-core/#layout-constants-mathconstants>
pub fn constant_ratio(font: &impl MathFont, constant: MathConstant) -> f32 {
    if let Some(ratio) = font.percent(constant) {
        return ratio;
    }
    match constant.fallback(&font.fallbacks()) {
        Some(Fallback::Fraction(fraction)) => fraction,
        _ => 0.0,
    }
}

/// A [`MathFont`] for a host with no OpenType MATH table. Every constant comes from the spec
/// fallback table and no glyph is available.
pub struct FallbackFont {
    pub fallbacks: FallbackMetrics,
}

impl FallbackFont {
    pub fn new(fallbacks: FallbackMetrics) -> FallbackFont {
        FallbackFont { fallbacks }
    }
}

impl FallbackMetrics {
    /// No fallback at all, for a font that reports every constant it needs.
    pub fn zero() -> FallbackMetrics {
        FallbackMetrics {
            font_size: Au(0),
            default_rule_thickness: Au(0),
            x_height: Au(0),
            subscript_offset: Au(0),
            superscript_offset: Au(0),
        }
    }
}

impl MathFont for FallbackFont {
    fn fallbacks(&self) -> FallbackMetrics {
        self.fallbacks
    }

    fn constant(&self, _constant: MathConstant) -> Option<Au> {
        None
    }

    fn glyph(&self, _character: char) -> Option<Glyph> {
        None
    }

    fn advance(&self, _glyph: Glyph) -> Au {
        Au(0)
    }

    fn ink_bounds(&self, _glyph: Glyph) -> InkBounds {
        InkBounds {
            ascent: Au(0),
            descent: Au(0),
        }
    }

    fn italic_correction(&self, _glyph: Glyph) -> Au {
        Au(0)
    }

    fn variants(&self, _glyph: Glyph, _axis: Axis) -> Vec<GlyphVariant> {
        Vec::new()
    }

    fn assembly(&self, _glyph: Glyph, _axis: Axis) -> Option<GlyphAssembly> {
        None
    }
}
