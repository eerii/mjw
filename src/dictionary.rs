use app_units::Au;

use crate::dictionary_table::DICTIONARY;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OperatorForm {
    Prefix,
    Infix,
    Postfix,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Axis {
    Block,
    Inline,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OperatorProperties {
    pub left_space: f32,
    pub right_space: f32,
    pub stretch_axis: Axis,
    pub stretchy: bool,
    pub symmetric: bool,
    pub fence: bool,
    pub separator: bool,
    pub large_op: bool,
    pub movable_limits: bool,
}

/// A `minsize` or `maxsize` value. A percentage or a `calc()` mixing one resolves against the
/// height of the unstretched glyph, so the host keeps it unresolved until the font has the glyph.
/// <https://w3c.github.io/mathml-core/#layout-of-operators>
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StretchSize {
    Length(Au),
    /// The ratio of a pure percentage, where `1.0` is `100%`.
    Percentage(f32),
    /// A `calc()` with both a length and a percentage part.
    Calc {
        length: Au,
        ratio: f32,
    },
}

impl StretchSize {
    /// The used size for a glyph whose unstretched block size is `basis`.
    pub fn resolve(self, basis: Au) -> Au {
        match self {
            StretchSize::Length(length) => length,
            StretchSize::Percentage(ratio) => basis.scale_by(ratio),
            StretchSize::Calc { length, ratio } => length + basis.scale_by(ratio),
        }
    }
}

/// The `<mo>` attributes that override the dictionary, with `lspace` and `rspace` resolved against
/// the operator's own font size.
/// <https://w3c.github.io/mathml-core/#dictionary-based-attributes>
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OperatorAttributes {
    pub form: Option<OperatorForm>,
    pub left_space: Option<Au>,
    pub right_space: Option<Au>,
    /// The `stretchy`, `symmetric`, `largeop` and `movablelimits` attributes, overriding the
    /// dictionary property when present.
    pub stretchy: Option<bool>,
    pub symmetric: Option<bool>,
    pub large_op: Option<bool>,
    pub movable_limits: Option<bool>,
    /// The `minsize` and `maxsize` attributes, `None` when absent.
    pub min_size: Option<StretchSize>,
    pub max_size: Option<StretchSize>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Forms {
    pub prefix: Option<OperatorProperties>,
    pub infix: Option<OperatorProperties>,
    pub postfix: Option<OperatorProperties>,
}

// Category `Default` and `ForceDefault` have 5/18em on each side, unlike D, E, F, G, I and K.
// <https://w3c.github.io/mathml-core/#operator-dictionary-categories-values>
const DEFAULT: OperatorProperties = OperatorProperties {
    left_space: 5.0 / 18.0,
    right_space: 5.0 / 18.0,
    stretch_axis: Axis::Block,
    stretchy: false,
    symmetric: false,
    fence: false,
    separator: false,
    large_op: false,
    movable_limits: false,
};

/// The Unicode code points with an inline intrinsic stretch axis.
/// <https://w3c.github.io/mathml-core/#stretchy-operator-axis>
const INLINE_STRETCH_AXIS: &str = concat!(
    "\u{3D}\u{5E}\u{5F}\u{7E}\u{AF}\u{2C6}\u{2C7}\u{2C9}\u{2CD}\u{2DC}\u{2F7}\u{302}",
    "\u{332}\u{203E}\u{20D0}\u{20D1}\u{20D6}\u{20D7}\u{20E1}\u{2190}\u{2192}\u{2194}\u{2198}\u{2199}",
    "\u{219A}\u{219B}\u{219C}\u{219D}\u{219E}\u{21A0}\u{21A2}\u{21A3}\u{21A4}\u{21A6}\u{21A9}\u{21AA}",
    "\u{21AB}\u{21AC}\u{21AD}\u{21AE}\u{21B4}\u{21B9}\u{21BC}\u{21BD}\u{21C0}\u{21C1}\u{21C4}\u{21C6}",
    "\u{21C7}\u{21C9}\u{21CB}\u{21CC}\u{21CD}\u{21CE}\u{21CF}\u{21D0}\u{21D2}\u{21D4}\u{21DA}\u{21DB}",
    "\u{21DC}\u{21DD}\u{21E0}\u{21E2}\u{21E4}\u{21E5}\u{21E6}\u{21E8}\u{21F0}\u{21F4}\u{21F6}\u{21F7}",
    "\u{21F8}\u{21F9}\u{21FA}\u{21FB}\u{21FC}\u{21FD}\u{21FE}\u{21FF}\u{2322}\u{2323}\u{23B4}\u{23B5}",
    "\u{23DC}\u{23DD}\u{23DE}\u{23DF}\u{23E0}\u{23E1}\u{2500}\u{2794}\u{2799}\u{279B}\u{279C}\u{279D}",
    "\u{279E}\u{279F}\u{27A0}\u{27A1}\u{27A5}\u{27A6}\u{27A8}\u{27A9}\u{27AA}\u{27AB}\u{27AC}\u{27AD}",
    "\u{27AE}\u{27AF}\u{27B1}\u{27B3}\u{27B5}\u{27B8}\u{27BA}\u{27BB}\u{27BC}\u{27BD}\u{27BE}\u{27F4}",
    "\u{27F5}\u{27F6}\u{27F7}\u{27F8}\u{27F9}\u{27FA}\u{27FB}\u{27FC}\u{27FD}\u{27FE}\u{27FF}\u{2900}",
    "\u{2901}\u{2902}\u{2903}\u{2904}\u{2905}\u{2906}\u{2907}\u{290C}\u{290D}\u{290E}\u{290F}\u{2910}",
    "\u{2911}\u{2914}\u{2915}\u{2916}\u{2917}\u{2918}\u{2919}\u{291A}\u{291B}\u{291C}\u{291D}\u{291E}",
    "\u{291F}\u{2920}\u{2942}\u{2943}\u{2944}\u{2945}\u{2946}\u{2947}\u{2948}\u{294A}\u{294B}\u{294E}",
    "\u{2950}\u{2952}\u{2953}\u{2956}\u{2957}\u{295A}\u{295B}\u{295E}\u{295F}\u{2962}\u{2964}\u{2966}",
    "\u{2967}\u{2968}\u{2969}\u{296A}\u{296B}\u{296C}\u{296D}\u{2970}\u{2971}\u{2972}\u{2973}\u{2974}",
    "\u{2975}\u{297C}\u{297D}\u{2B04}\u{2B05}\u{2B0C}\u{2B30}\u{2B31}\u{2B32}\u{2B33}\u{2B34}\u{2B35}",
    "\u{2B36}\u{2B37}\u{2B38}\u{2B39}\u{2B3A}\u{2B3B}\u{2B3C}\u{2B3D}\u{2B3E}\u{2B40}\u{2B41}\u{2B42}",
    "\u{2B43}\u{2B44}\u{2B45}\u{2B46}\u{2B47}\u{2B48}\u{2B49}\u{2B4A}\u{2B4B}\u{2B4C}\u{2B60}\u{2B62}",
    "\u{2B64}\u{2B6A}\u{2B6C}\u{2B70}\u{2B72}\u{2B7A}\u{2B7C}\u{2B80}\u{2B82}\u{2B84}\u{2B86}\u{2B95}",
    "\u{FE35}\u{FE36}\u{FE37}\u{FE38}\u{1EEF0}\u{1EEF1}",
);

fn intrinsic_stretch_axis(text: &str) -> Axis {
    let mut chars = text.chars();
    let Some(character) = chars.next() else {
        return Axis::Block;
    };
    if chars.next().is_some() || !INLINE_STRETCH_AXIS.contains(character) {
        return Axis::Block;
    }
    Axis::Inline
}

fn with_intrinsic_stretch_axis(
    text: &str,
    mut properties: OperatorProperties,
) -> OperatorProperties {
    properties.stretch_axis = intrinsic_stretch_axis(text);
    properties
}

/// The category of `text` in `form`, or `None` for `Default`.
/// <https://w3c.github.io/mathml-core/#operator-dictionary>
fn entry(text: &str, form: OperatorForm) -> Option<OperatorProperties> {
    let forms = DICTIONARY.get(without_combining_overlay(text))?;
    match form {
        OperatorForm::Prefix => forms.prefix,
        OperatorForm::Infix => forms.infix,
        OperatorForm::Postfix => forms.postfix,
    }
}

/// <https://w3c.github.io/mathml-core/#operator-dictionary>
pub fn lookup(text: &str, form: OperatorForm) -> OperatorProperties {
    with_intrinsic_stretch_axis(text, entry(text, form).unwrap_or(DEFAULT))
}

/// The properties of `text` in `form`. When no `form` attribute forced the form, the spec retries
/// the other forms before falling back to `Default`.
/// <https://w3c.github.io/mathml-core/#algorithm-for-determining-the-properties-of-an-embellished-operator>
pub fn properties(text: &str, form: OperatorForm, explicit_form: bool) -> OperatorProperties {
    let found = entry(text, form);
    if found.is_some() || explicit_form {
        return with_intrinsic_stretch_axis(text, found.unwrap_or(DEFAULT));
    }
    let found = [
        OperatorForm::Infix,
        OperatorForm::Postfix,
        OperatorForm::Prefix,
    ]
    .into_iter()
    .filter(|fallback| *fallback != form)
    .find_map(|fallback| entry(text, fallback))
    .unwrap_or(DEFAULT);
    with_intrinsic_stretch_axis(text, found)
}

/// A two-character content whose second character is a combining overlay is looked up as its
/// first character.
fn without_combining_overlay(text: &str) -> &str {
    let mut chars = text.char_indices();
    let (Some(_), Some((offset, overlay)), None) = (chars.next(), chars.next(), chars.next())
    else {
        return text;
    };
    match overlay {
        '\u{0338}' | '\u{20D2}' => &text[..offset],
        _ => text,
    }
}
