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
    /// The `minsize` and `maxsize` attributes, `None` when absent. The host resolves a percentage
    /// against the height of the unstretched glyph, which only the font has.
    pub min_size: Option<Au>,
    pub max_size: Option<Au>,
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
    entry(text, form).unwrap_or(DEFAULT)
}

/// The properties of `text` in `form`. When no `form` attribute forced the form, the spec retries
/// the other forms before falling back to `Default`.
/// <https://w3c.github.io/mathml-core/#algorithm-for-determining-the-properties-of-an-embellished-operator>
pub fn properties(text: &str, form: OperatorForm, explicit_form: bool) -> OperatorProperties {
    let found = entry(text, form);
    if found.is_some() || explicit_form {
        return found.unwrap_or(DEFAULT);
    }
    [
        OperatorForm::Infix,
        OperatorForm::Postfix,
        OperatorForm::Prefix,
    ]
    .into_iter()
    .filter(|fallback| *fallback != form)
    .find_map(|fallback| entry(text, fallback))
    .unwrap_or(DEFAULT)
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
