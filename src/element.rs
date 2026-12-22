//! What an element is to the row around it.
//! <https://w3c.github.io/mathml-core/#mathml-elements-and-attributes>

use style::properties::ComputedValues;

use crate::layout::row::{RowChild, RowParent};
use crate::layout::script::ScriptKind;
use crate::layout::under_over::UnderOverKind;
use crate::style::moves_limits;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Role {
    /// `mtext` and `mspace`, space-like on their own.
    SpaceLike,
    /// A grouping element whose content is space-like when all of it is.
    Grouping,
    /// A grouping element that can reduce to the core operator of its content.
    Wrapper,
    /// `semantics`. Only its first in-flow child renders.
    Semantics,
    /// `msqrt`. It groups its content and is never space-like.
    Radical,
    /// A scripted element.
    Scripted,
    /// A token, a fraction, a table or a cell. Never space-like.
    Token,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wrapper {
    Grouping,
    Semantics,
}

pub fn role(name: &str) -> Role {
    match name {
        "mtext" | "mspace" => Role::SpaceLike,
        "mrow" | "mstyle" | "mphantom" | "merror" | "maction" | "mpadded" => Role::Wrapper,
        "semantics" => Role::Semantics,
        "msqrt" => Role::Radical,
        "mmultiscripts" | "mover" | "msub" | "msubsup" | "msup" | "munder" | "munderover" => {
            Role::Scripted
        }
        "mi" | "mn" | "mo" | "ms" | "mfrac" | "mroot" | "mtable" | "mtr" | "mtd" => Role::Token,
        // The annotations lay out like `mtext` but the space-like definition leaves them out.
        // <https://w3c.github.io/mathml-core/#definition-of-space-like-elements>
        "annotation" | "annotation-xml" => Role::Token,
        // The top-level element groups its content and is not a wrapper of an operator.
        "math" => Role::Grouping,
        // An unknown MathML element behaves like `mrow`.
        _ => Role::Wrapper,
    }
}

impl Role {
    /// Which kind of parent an element is for the form of the operators in its row.
    /// <https://w3c.github.io/mathml-core/#dfn-algorithm-for-determining-the-form-of-an-embellished-operator>
    pub fn row_parent(self) -> RowParent {
        match self {
            Role::Scripted => RowParent::Scripted,
            Role::Grouping | Role::Wrapper | Role::Semantics | Role::Radical => RowParent::Grouping,
            Role::SpaceLike | Role::Token => RowParent::Other,
        }
    }

    /// The wrapper an element is, when its content can reduce to a core operator.
    pub fn wrapper(self) -> Option<Wrapper> {
        match self {
            Role::Wrapper => Some(Wrapper::Grouping),
            Role::Semantics => Some(Wrapper::Semantics),
            _ => None,
        }
    }

    /// Whether an element with this role is space-like, given whether each in-flow child is.
    /// <https://w3c.github.io/mathml-core/#definition-of-space-like-elements>
    pub fn space_like(self, children: impl IntoIterator<Item = bool>) -> bool {
        match self {
            Role::SpaceLike => true,
            Role::Wrapper | Role::Grouping => children.into_iter().all(|child| child),
            _ => false,
        }
    }
}

/// The layout algorithm an element selects.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Row,
    Space,
    Padded,
    Multiscripts,
    Fraction,
    Script(ScriptKind),
    /// `msqrt` or `mroot`, with whether the root has an index.
    Radical(bool),
    UnderOver(UnderOverKind),
}

pub fn kind(name: &str) -> Kind {
    match name {
        "mspace" => Kind::Space,
        "mpadded" => Kind::Padded,
        "mmultiscripts" => Kind::Multiscripts,
        "mfrac" => Kind::Fraction,
        "msup" => Kind::Script(ScriptKind::Superscript),
        "msub" => Kind::Script(ScriptKind::Subscript),
        "msubsup" => Kind::Script(ScriptKind::SubscriptSuperscript),
        "msqrt" => Kind::Radical(false),
        "mroot" => Kind::Radical(true),
        "munder" => Kind::UnderOver(UnderOverKind::Under),
        "mover" => Kind::UnderOver(UnderOverKind::Over),
        "munderover" => Kind::UnderOver(UnderOverKind::UnderOver),
        _ => Kind::Row,
    }
}

/// One slot the host lays out for a box: the in-flow positions in the slot and whether the slot
/// is an anonymous row rather than a single child.
#[derive(Clone, Debug, PartialEq)]
pub struct SlotGroup {
    pub members: Vec<usize>,
    pub anonymous_row: bool,
}

impl Kind {
    /// Whether this element lays its children out around its first in-flow child, as a fraction, a
    /// scripted element, a limit or a multiscripts does.
    pub fn is_construct(self) -> bool {
        matches!(
            self,
            Kind::Fraction | Kind::Script(..) | Kind::UnderOver(..) | Kind::Multiscripts
        )
    }

    /// Whether the children this box has fit its own algorithm, and not an `mrow`.
    /// <https://w3c.github.io/mathml-core/#mathml-elements-and-attributes>
    pub fn fits(self, child_count: usize, has_scripts: bool) -> bool {
        match self {
            Kind::Fraction => child_count == 2,
            // A square root always applies to an anonymous `mrow` base, even when it is empty.
            // <https://w3c.github.io/mathml-core/#radicals-msqrt-mroot>
            Kind::Script(kind) => child_count == kind.children(),
            Kind::Radical(has_index) => !has_index || child_count == 2,
            Kind::UnderOver(kind) => child_count == kind.children(),
            Kind::Multiscripts => has_scripts,
            Kind::Row | Kind::Space | Kind::Padded => true,
        }
    }

    /// The algorithm that lays this box out, the element's own unless its children do not fit it,
    /// and then an `mrow`.
    pub fn algorithm(
        self,
        style: &ComputedValues,
        parent: RowParent,
        row_children: &[RowChild],
        child_count: usize,
        has_scripts: bool,
    ) -> Kind {
        if !self.fits(child_count, has_scripts) {
            return Kind::Row;
        }
        // In compact style a `movablelimits` base gets its scripts beside it, like `msub` does.
        // <https://w3c.github.io/mathml-core/#underscripts-and-overscripts-munder-mover-munderover>
        match self {
            Kind::UnderOver(kind) if moves_limits(style, parent, row_children) => {
                Kind::Script(match kind {
                    UnderOverKind::Under => ScriptKind::Subscript,
                    UnderOverKind::Over => ScriptKind::Superscript,
                    UnderOverKind::UnderOver => ScriptKind::SubscriptSuperscript,
                })
            }
            kind => kind,
        }
    }

    /// The slots a box lays out, including anonymous row children.
    /// <https://w3c.github.io/mathml-core/#anonymous-mrow-boxes>
    pub fn slot_groups(self, in_flow: usize) -> Vec<SlotGroup> {
        let single = |index: usize| SlotGroup {
            members: vec![index],
            anonymous_row: false,
        };
        match self {
            Kind::Radical(false) => vec![SlotGroup {
                members: (0..in_flow).collect(),
                anonymous_row: true,
            }],
            // The base of an indexed radical is still an embellished operator and follows the
            // operator layout, so it is laid out as a one-child row like the square root base.
            Kind::Radical(true) if in_flow > 0 => {
                let mut groups = vec![SlotGroup {
                    members: vec![0],
                    anonymous_row: true,
                }];
                groups.extend((1..in_flow).map(single));
                groups
            }
            Kind::Padded if in_flow == 0 => vec![SlotGroup {
                members: Vec::new(),
                anonymous_row: false,
            }],
            Kind::Padded => vec![SlotGroup {
                members: (0..in_flow).collect(),
                anonymous_row: true,
            }],
            _ => (0..in_flow).map(single).collect(),
        }
    }
}
