//! Which operator a child of a row reduces to.
//! <https://w3c.github.io/mathml-core/#dfn-embellished-operator>

use app_units::Au;
use style::properties::ComputedValues;
use style::servo_arc::Arc;

use crate::dictionary::{Axis, OperatorAttributes, OperatorForm, OperatorProperties, properties};
use crate::element::{Role, Wrapper};
use crate::layout::row::{RowChild, RowParent, operator_properties};
use crate::style::operator_attributes;

#[derive(Clone, Debug)]
pub struct Operator {
    pub text: String,
    pub style: Arc<ComputedValues>,
    pub attributes: OperatorAttributes,
    pub font_size: Au,
}

impl Operator {
    pub fn new(text: String, style: Arc<ComputedValues>) -> Self {
        let (attributes, font_size) = operator_attributes(&style);
        Self {
            text,
            style,
            attributes,
            font_size,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Node {
    /// The operator this element is, when it is an `<mo>`.
    pub operator: Option<usize>,
    pub space_like: bool,
    pub role: Role,
    /// Whether this element lays its content out around its first in-flow child, as a fraction, a
    /// scripted element, a limit or a multiscripts does.
    pub is_construct: bool,
    /// The in-flow children, as indices into the same list.
    pub children: Vec<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoreOperator {
    /// The index of the operator, in the list the host passed.
    pub operator: usize,
    pub replaces: bool,
}

/// The operator a child reduces to, with its style and attributes.
#[derive(Clone, Debug)]
pub struct RowOperator {
    pub text: String,
    pub style: Arc<ComputedValues>,
    pub attributes: OperatorAttributes,
    pub font_size: Au,
    pub replaces: bool,
}

/// A row's children and the operator metadata for each in-flow child.
#[derive(Clone, Debug)]
pub struct Row {
    /// The direct child index of each in-flow position. A [`crate::geometry::PlacedChild`] `index`
    /// is the position in this row's child list, not a direct child index.
    pub in_flow: Vec<usize>,
    pub operators: Vec<Option<RowOperator>>,
    pub children: Vec<RowChild>,
    pub properties: Vec<Option<OperatorProperties>>,
}

/// A tree of operator nodes for one math container.
pub struct Tree {
    pub nodes: Vec<Node>,
    child_nodes: Vec<usize>,
    operators: Vec<Operator>,
}

impl Tree {
    pub fn new(space_like: bool, role: Role, is_construct: bool) -> Self {
        Self {
            nodes: vec![Node {
                operator: None,
                space_like,
                role,
                is_construct,
                children: Vec::new(),
            }],
            child_nodes: Vec::new(),
            operators: Vec::new(),
        }
    }

    pub fn add_operator(&mut self, text: String, style: Arc<ComputedValues>) -> usize {
        self.operators.push(Operator::new(text, style));
        self.operators.len() - 1
    }

    pub fn push_node(
        &mut self,
        operator: Option<usize>,
        space_like: bool,
        role: Role,
        is_construct: bool,
        children: Vec<usize>,
    ) -> usize {
        self.nodes.push(Node {
            operator,
            space_like,
            role,
            is_construct,
            children,
        });
        self.nodes.len() - 1
    }

    pub fn add_child(&mut self, node: usize, in_flow: bool) {
        self.child_nodes.push(node);
        if in_flow {
            self.nodes[0].children.push(node);
        }
    }

    /// The operator a direct child reduces to.
    pub fn child_operator(&self, index: usize) -> Option<RowOperator> {
        let node = *self.child_nodes.get(index)?;
        self.row_operator(node)
    }

    /// The core operator of a node, with the operator data the tree holds.
    pub fn core_operator(&self, node: usize) -> Option<CoreOperator> {
        core_operator(&self.nodes, &self.operators, node)
    }

    /// The row over the children at `in_flow`. `in_flow` holds direct child indices.
    pub fn row(&self, parent: RowParent, in_flow: &[usize]) -> Row {
        let operators: Vec<Option<RowOperator>> = in_flow
            .iter()
            .map(|&index| self.row_operator(*self.child_nodes.get(index)?))
            .collect();
        let children: Vec<RowChild> = in_flow
            .iter()
            .enumerate()
            .map(|(position, &index)| match &operators[position] {
                Some(operator) => RowChild::Operator {
                    text: operator.text.clone(),
                    attributes: operator.attributes,
                    font_size: operator.font_size,
                },
                None => RowChild::Box {
                    space_like: self
                        .child_nodes
                        .get(index)
                        .and_then(|&node| self.nodes.get(node))
                        .is_some_and(|node| node.space_like),
                },
            })
            .collect();
        let properties = operator_properties(parent, &children);
        Row {
            in_flow: in_flow.to_vec(),
            operators,
            children,
            properties,
        }
    }

    fn row_operator(&self, node: usize) -> Option<RowOperator> {
        let core = core_operator(&self.nodes, &self.operators, node)?;
        let operator = self.operators.get(core.operator)?;
        Some(RowOperator {
            text: operator.text.clone(),
            style: operator.style.clone(),
            attributes: operator.attributes,
            font_size: operator.font_size,
            replaces: core.replaces,
        })
    }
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
    let child = if current.is_construct || current.role == Role::Semantics {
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
    if current.is_construct {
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
