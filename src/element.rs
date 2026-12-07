//! What an element is to the row around it.
//! <https://w3c.github.io/mathml-core/#mathml-elements-and-attributes>

use crate::layout::row::RowParent;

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
        // An unknown MathML element behaves like `mrow`, which reduces to the core operator of its
        // content.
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
}
