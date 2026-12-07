//! Which operator a child of a row reduces to.
//! <https://w3c.github.io/mathml-core/#dfn-embellished-operator>

use crate::dictionary::{Axis, OperatorAttributes, OperatorForm, properties};
use crate::element::{Role, Wrapper};

#[derive(Clone, Debug)]
pub struct Operator {
    pub text: String,
    pub attributes: OperatorAttributes,
}

#[derive(Clone, Debug)]
pub struct Node {
    /// The operator this element is, when it is an `<mo>`.
    pub operator: Option<usize>,
    pub space_like: bool,
    pub role: Role,
    /// Whether this element lays its content out around its first in-flow child, as a fraction, a
    /// scripted element, a limit or a multiscripts does.
    pub construct: bool,
    /// The in-flow children, as indices into the same list.
    pub children: Vec<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoreOperator {
    /// The index of the operator, in the list the host passed.
    pub operator: usize,
    pub replaces: bool,
}

/// <https://w3c.github.io/mathml-core/#dfn-embellished-operator>
pub fn core_operator(nodes: &[Node], operators: &[Operator], node: usize) -> Option<CoreOperator> {
    let current = nodes.get(node)?;
    // An `<mo>` is its own core operator, and a stretched run of it may replace it.
    if let Some(operator) = current.operator {
        return Some(CoreOperator {
            operator,
            replaces: true,
        });
    }
    let child = if current.construct || current.role == Role::Semantics {
        *current.children.first()?
    } else if current.role.wrapper()? == Wrapper::Grouping {
        // A grouping wrapper is an embellished operator when one in-flow child is and the rest is
        // space-like.
        let mut in_flow = current
            .children
            .iter()
            .filter(|&&child| nodes.get(child).is_some_and(|node| !node.space_like));
        let first = *in_flow.next()?;
        if in_flow.next().is_some() {
            return None;
        }
        first
    } else {
        return None;
    };
    let core = core_operator(nodes, operators, child)?;
    if current.construct {
        // A construct lays its children out around its base, so the parent cannot replace it with
        // a glyph run.
        return Some(CoreOperator {
            operator: core.operator,
            replaces: false,
        });
    }
    let data = operators.get(core.operator)?;
    let found = properties(
        &data.text,
        data.attributes.form.unwrap_or(OperatorForm::Infix),
        data.attributes.form.is_some(),
    );
    // A block-stretchy or large operator still spaces the parent row, but the wrapper lays out
    // around the stretch, so no glyph run stands in for it.
    let stretches = found.stretchy && found.stretch_axis == Axis::Block;
    Some(CoreOperator {
        operator: core.operator,
        replaces: core.replaces && !found.large_op && !stretches,
    })
}
