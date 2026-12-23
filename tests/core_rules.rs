use app_units::Au;
use mjw::dictionary::{OperatorAttributes, OperatorForm, lookup};
use mjw::element::{Kind, Role, kind};
use mjw::geometry::{MathBoxMetrics, MathLayout};
use mjw::layout::intrinsic::{IntrinsicHost, IntrinsicRow, IntrinsicSize, intrinsic_inline_size};
use mjw::layout::multiscripts::split;
use mjw::layout::row::{RowChild, RowParent};
use mjw::layout::script::base_character;
use mjw::layout::{StretchTarget, content_offset};
use mjw::mathml_italics::map_char;
use mjw::operator::Tree;
use mjw::style::{AccentScript, under_over_flags};
use style::properties::ComputedValues;
use style::properties::style_structs::Font;
use style::servo_arc::Arc;

fn initial_style() -> ComputedValues {
    ComputedValues::initial_values_with_font_override(Font::initial_values())
        .as_ref()
        .clone()
}

#[test]
fn kinds_and_slot_groups_follow_the_spec() {
    assert_eq!(kind("mfrac"), Kind::Fraction);
    assert_eq!(kind("unknown"), Kind::Row);
    assert!(Kind::Fraction.fits(2, false));
    assert!(!Kind::Fraction.fits(3, false));
    assert!(Kind::Multiscripts.fits(0, true));
    assert!(!Kind::Multiscripts.fits(0, false));
    assert!(Kind::Fraction.is_construct());
    assert!(!Kind::Row.is_construct());

    let radical = Kind::Radical(false).slot_groups(2);
    assert_eq!(radical.len(), 1);
    assert_eq!(radical[0].members, vec![0, 1]);
    assert!(radical[0].anonymous_row);

    let root = Kind::Radical(true).slot_groups(2);
    assert_eq!(root.len(), 2);
    assert_eq!(root[0].members, vec![0]);
    assert!(root[0].anonymous_row);
    assert_eq!(root[1].members, vec![1]);
    assert!(!root[1].anonymous_row);
    let wide_root = Kind::Radical(true).slot_groups(3);
    assert!(wide_root[0].anonymous_row);
    assert!(wide_root[1..].iter().all(|group| !group.anonymous_row));

    let empty_padded = Kind::Padded.slot_groups(0);
    assert_eq!(empty_padded.len(), 1);
    assert!(empty_padded[0].members.is_empty());
    assert!(!empty_padded[0].anonymous_row);
}

#[test]
fn space_like_definition_uses_role_and_children() {
    assert!(Role::SpaceLike.space_like([]));
    assert!(Role::Wrapper.space_like([true, true]));
    assert!(!Role::Wrapper.space_like([true, false]));
    assert!(Role::Grouping.space_like([]));
    assert!(!Role::Token.space_like([true]));
}

#[test]
fn mathml_italics_and_base_character() {
    assert_eq!(map_char('a'), Some('\u{1D44E}'));
    assert_eq!(map_char('1'), None);
    assert_eq!(base_character(Some("→"), None, false), Some('→'));
    assert_eq!(base_character(Some("ab"), None, false), None);
    assert_eq!(base_character(None, Some('a'), true), Some('\u{1D44E}'));
    assert_eq!(base_character(None, Some('a'), false), Some('a'));
}

#[test]
fn legacy_accent_rules_live_in_the_crate() {
    let style = initial_style();
    let flags = under_over_flags(
        &style,
        None,
        Some(AccentScript {
            style: &style,
            operator: Some("˘"),
        }),
    );
    assert!(flags.accent);
    assert!(!flags.accent_under);

    let flags = under_over_flags(
        &style,
        Some(AccentScript {
            style: &style,
            operator: Some("°"),
        }),
        Some(AccentScript {
            style: &style,
            operator: Some("°"),
        }),
    );
    assert!(!flags.accent);
    assert!(!flags.accent_under);

    let flags = under_over_flags(
        &style,
        Some(AccentScript {
            style: &style,
            operator: Some("˘"),
        }),
        None,
    );
    assert!(flags.accent_under);
}

#[test]
fn multiscripts_split_and_keep_the_marker() {
    let scripts = split(6, Some(3)).expect("valid prescripts");
    assert_eq!(scripts.postscripts, vec![(1, 2)]);
    assert_eq!(scripts.prescripts, vec![(4, 5)]);
    assert_eq!(scripts.prescripts_marker, Some(3));
    assert!(split(4, None).is_none());
}

#[test]
fn table_axis_centering_and_content_offsets() {
    let metrics = MathBoxMetrics::new(Au::from_px(10), Au::from_px(8), Au::from_px(2))
        .center_on_math_axis(Au::from_px(1));
    assert_eq!(metrics.ascent, Au::from_px(6));
    assert_eq!(metrics.descent, Au::from_px(4));
    assert_eq!(metrics.ink_ascent, Au::from_px(6));
    assert_eq!(metrics.ink_descent, Au::from_px(4));

    assert_eq!(
        content_offset(
            Kind::Fraction,
            false,
            false,
            Au::from_px(100),
            Au::from_px(40)
        ),
        Au::from_px(30)
    );
    assert_eq!(
        content_offset(Kind::Row, false, false, Au::from_px(100), Au::from_px(40)),
        Au(0)
    );
    assert_eq!(
        content_offset(Kind::Row, false, true, Au::from_px(100), Au::from_px(120)),
        Au::from_px(-10)
    );
    assert_eq!(
        content_offset(
            Kind::Fraction,
            false,
            false,
            Au::from_px(100),
            Au::from_px(120)
        ),
        Au::from_px(-10)
    );
}

struct IntrinsicTestHost {
    child_size: Au,
    inline_size: Au,
}

impl IntrinsicHost for IntrinsicTestHost {
    fn child_size(&self, _: usize) -> Option<IntrinsicSize> {
        Some(IntrinsicSize {
            inline_size: self.child_size,
            italic_correction: Au(0),
            depends_on_block_constraints: false,
        })
    }

    fn layout_children(&mut self, _: Au) -> Option<Vec<MathBoxMetrics>> {
        None
    }

    fn layout_group_row(&mut self, _: &ComputedValues, _: &[MathBoxMetrics]) -> MathLayout {
        unreachable!("the test row is never grouped")
    }

    fn layout_element(
        &mut self,
        _: &ComputedValues,
        _: Kind,
        _: Option<StretchTarget>,
        _: bool,
        _: &[MathBoxMetrics],
    ) -> MathLayout {
        MathLayout::from_metrics(MathBoxMetrics::new(self.inline_size, Au(0), Au(0)))
    }
}

#[test]
fn intrinsic_size_adds_operator_spacing() {
    let style = initial_style();
    let children = [RowChild::Operator {
        text: "+".to_owned(),
        attributes: OperatorAttributes::default(),
        font_size: Au::from_px(18),
    }];
    let properties = [Some(lookup("+", OperatorForm::Infix))];
    let mut host = IntrinsicTestHost {
        child_size: Au::from_px(10),
        inline_size: Au::from_px(20),
    };
    let result = intrinsic_inline_size(
        &style,
        IntrinsicRow {
            kind: Kind::Row,
            parent: RowParent::Grouping,
            children: &children,
            properties: &properties,
            add_space: true,
            has_scripts: false,
            stretch: None,
        },
        &mut host,
    );
    assert_eq!(result.inline_size, Au::from_px(20));
}

#[test]
fn unicode_bidi_mirroring() {
    assert_eq!(mjw::unicode::bidi_mirrored('('), Some(')'));
    assert_eq!(mjw::unicode::bidi_mirrored(')'), Some('('));
    assert_eq!(mjw::unicode::bidi_mirrored('a'), None);
}

#[test]
fn a_block_stretchy_wrapper_is_not_replaced_by_a_glyph_run() {
    let mut tree = Tree::new(false, Role::Wrapper, false);
    let operator = tree.add_operator("(".to_owned(), Arc::new(initial_style()));
    let child = tree.push_node(Some(operator), false, Role::Token, false, Vec::new());
    tree.add_child(child, true);
    assert!(tree.core_operator(child).expect("<mo>").replaces);
    assert!(!tree.core_operator(0).expect("wrapper").replaces);

    let mut inline_tree = Tree::new(false, Role::Wrapper, false);
    let operator = inline_tree.add_operator("\u{2192}".to_owned(), Arc::new(initial_style()));
    let child = inline_tree.push_node(Some(operator), false, Role::Token, false, Vec::new());
    inline_tree.add_child(child, true);
    assert!(inline_tree.core_operator(child).expect("<mo>").replaces);
    assert!(inline_tree.core_operator(0).expect("wrapper").replaces);
}
