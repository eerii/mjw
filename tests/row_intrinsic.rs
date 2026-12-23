mod support;

use app_units::Au;
use mjw::dictionary::{Axis, OperatorAttributes, OperatorForm, OperatorProperties, lookup};
use mjw::element::Kind;
use mjw::font::MathConstant;
use mjw::geometry::{MathBoxMetrics, MathLayout};
use mjw::layout::Element;
use mjw::layout::intrinsic::{IntrinsicHost, IntrinsicRow, IntrinsicSize, intrinsic_inline_size};
use mjw::layout::row::{Row, RowChild, RowParent, layout_row, needs_stretch_relayout};
use mjw::layout::{StretchTarget, layout_element};
use support::{FixedLayouts, TestFont, px, style};

fn layout(width: f32, ascent: f32, descent: f32, italic: f32) -> MathLayout {
    let mut metrics = MathBoxMetrics::new(px(width), px(ascent), px(descent));
    metrics.italic_correction = px(italic);
    MathLayout::from_metrics(metrics)
}

fn layout_with_ink(
    width: f32,
    ascent: f32,
    descent: f32,
    ink_ascent: f32,
    ink_descent: f32,
) -> MathLayout {
    let mut metrics = MathBoxMetrics::new(px(width), px(ascent), px(descent));
    metrics.ink_ascent = px(ink_ascent);
    metrics.ink_descent = px(ink_descent);
    MathLayout::from_metrics(metrics)
}

fn operator_child_with_form(text: &str, form: OperatorForm) -> RowChild {
    RowChild::Operator {
        text: text.to_owned(),
        attributes: OperatorAttributes {
            form: Some(form),
            ..OperatorAttributes::default()
        },
        font_size: px(18.0),
    }
}

fn operator_child(text: &str, font_size: f32) -> RowChild {
    RowChild::Operator {
        text: text.to_owned(),
        attributes: OperatorAttributes::default(),
        font_size: px(font_size),
    }
}

#[test]
fn row_operator_spacing_and_overrides() {
    let font = TestFont::new();
    let style = style();
    let children = [
        RowChild::Box { space_like: false },
        operator_child("+", 18.0),
        RowChild::Box { space_like: false },
    ];
    let layouts = FixedLayouts::new(vec![
        layout(5.0, 8.0, 2.0, 0.0),
        layout(6.0, 8.0, 2.0, 0.0),
        layout(5.0, 8.0, 2.0, 0.0),
    ]);
    let result = layout_row(
        &style,
        &font,
        Row {
            parent: RowParent::Grouping,
            add_space: true,
            children: &children,
            stretch: None,
        },
        &layouts,
        &layouts,
    );
    assert_eq!(result.children[0].offset.x, Au(0));
    assert_eq!(result.children[1].offset.x, px(9.0));
    assert_eq!(result.children[2].offset.x, px(19.0));
    assert_eq!(result.metrics.inline_size, px(24.0));

    let packed = layout_row(
        &style,
        &font,
        Row {
            parent: RowParent::Grouping,
            add_space: false,
            children: &children,
            stretch: None,
        },
        &layouts,
        &layouts,
    );
    assert_eq!(packed.children[1].offset.x, px(5.0));
    assert_eq!(packed.children[2].offset.x, px(11.0));
    assert_eq!(packed.metrics.inline_size, px(16.0));

    let attributes = OperatorAttributes {
        left_space: Some(px(2.0)),
        right_space: Some(px(3.0)),
        ..OperatorAttributes::default()
    };
    let overridden = [
        children[0].clone(),
        RowChild::Operator {
            text: "+".to_owned(),
            attributes,
            font_size: px(18.0),
        },
        children[2].clone(),
    ];
    let result = layout_row(
        &style,
        &font,
        Row {
            parent: RowParent::Grouping,
            add_space: true,
            children: &overridden,
            stretch: None,
        },
        &layouts,
        &layouts,
    );
    assert_eq!(result.children[1].offset.x, px(7.0));
    assert_eq!(result.children[2].offset.x, px(16.0));
    assert_eq!(result.metrics.inline_size, px(21.0));
}

#[test]
fn row_italic_corrections_skip_adjacent_slanted_children() {
    let font = TestFont::new();
    let style = style();
    let children = [
        RowChild::Box { space_like: false },
        RowChild::Box { space_like: false },
        RowChild::Box { space_like: false },
        RowChild::Box { space_like: false },
    ];
    let layouts = FixedLayouts::new(vec![
        layout(5.0, 8.0, 2.0, 3.0),
        layout(4.0, 8.0, 2.0, 0.0),
        layout(2.0, 8.0, 2.0, 2.0),
        layout(4.0, 8.0, 2.0, 0.0),
    ]);
    let result = layout_row(
        &style,
        &font,
        Row {
            parent: RowParent::Grouping,
            add_space: true,
            children: &children,
            stretch: None,
        },
        &layouts,
        &layouts,
    );
    assert_eq!(result.children[0].offset.x, Au(0));
    assert_eq!(result.children[1].offset.x, px(8.0));
    assert_eq!(result.children[2].offset.x, px(12.0));
    assert_eq!(result.children[3].offset.x, px(16.0));
    assert_eq!(result.metrics.inline_size, px(20.0));
    assert_eq!(result.metrics.italic_correction, Au(0));

    // A slanted last child leaves its italic correction in the row width.
    let trailing = FixedLayouts::new(vec![layout(4.0, 8.0, 2.0, 0.0), layout(2.0, 8.0, 2.0, 2.0)]);
    let result = layout_row(
        &style,
        &font,
        Row {
            parent: RowParent::Grouping,
            add_space: true,
            children: &children[..2],
            stretch: None,
        },
        &trailing,
        &trailing,
    );
    assert_eq!(result.children[1].offset.x, px(4.0));
    assert_eq!(result.metrics.inline_size, px(8.0));
    assert_eq!(result.metrics.italic_correction, px(2.0));
}

#[test]
fn embellished_operators_are_not_slanted() {
    let font = TestFont::new();
    let style = style();
    let children = [
        operator_child("+", 18.0),
        RowChild::Box { space_like: false },
    ];
    let layouts = FixedLayouts::new(vec![layout(5.0, 8.0, 2.0, 3.0), layout(4.0, 8.0, 2.0, 0.0)]);
    let result = layout_row(
        &style,
        &font,
        Row {
            parent: RowParent::Grouping,
            add_space: false,
            children: &children,
            stretch: None,
        },
        &layouts,
        &layouts,
    );
    assert_eq!(result.children[1].offset.x, px(5.0));
    assert_eq!(result.metrics.inline_size, px(9.0));
    assert_eq!(result.metrics.italic_correction, Au(0));
}

#[test]
fn row_stretches_operators_to_the_other_children_and_parent_target() {
    let font = TestFont::new();
    let style = style();
    let children = [
        RowChild::Box { space_like: false },
        operator_child("(", 18.0),
    ];
    let layouts = FixedLayouts::new(vec![
        layout(20.0, 5.0, 2.0, 0.0),
        layout(10.0, 8.0, 2.0, 0.0),
    ]);
    let result = layout_row(
        &style,
        &font,
        Row {
            parent: RowParent::Grouping,
            add_space: false,
            children: &children,
            stretch: Some(StretchTarget {
                ascent: px(10.0),
                descent: px(4.0),
                inline: px(30.0),
            }),
        },
        &layouts,
        &layouts,
    );
    assert_eq!(result.metrics.inline_size, px(30.0));
    let calls = layouts.calls.borrow();
    assert!(calls.iter().any(|(index, stretch)| {
        *index == 1
            && *stretch
                == Some(StretchTarget {
                    ascent: px(10.0),
                    descent: px(4.0),
                    inline: px(30.0),
                })
    }));
}

#[test]
fn row_grows_a_large_operator_to_its_display_minimum() {
    let mut font = TestFont::new();
    font.set_constant(MathConstant::DisplayOperatorMinHeight, px(30.0));
    let style = style();
    let children = [
        RowChild::Box { space_like: false },
        operator_child("\u{2211}", 18.0),
    ];
    let layouts = FixedLayouts::new(vec![
        layout(20.0, 5.0, 2.0, 0.0),
        layout(10.0, 8.0, 2.0, 0.0),
    ]);
    let result = layout_row(
        &style,
        &font,
        Row {
            parent: RowParent::Grouping,
            add_space: false,
            children: &children,
            stretch: None,
        },
        &layouts,
        &layouts,
    );
    assert_eq!(result.metrics.inline_size, px(30.0));
    let calls = layouts.calls.borrow();
    assert!(calls.iter().any(|(index, stretch)| {
        *index == 1
            && stretch.is_some_and(|target| {
                target.ascent == px(30.0) && target.descent == Au(0) && target.inline == Au(0)
            })
    }));
}

struct RowIntrinsicHost<'a> {
    font: &'a TestFont,
    children: &'a [RowChild],
    sizes: Vec<IntrinsicSize>,
    laid_metrics: Option<Vec<MathBoxMetrics>>,
    received_metrics: Option<Vec<MathBoxMetrics>>,
}

impl IntrinsicHost for RowIntrinsicHost<'_> {
    fn child_size(&self, position: usize) -> Option<IntrinsicSize> {
        self.sizes.get(position).copied()
    }

    fn layout_children(&mut self, _inline_size: Au) -> Option<Vec<MathBoxMetrics>> {
        self.laid_metrics.take()
    }

    fn layout_group_row(
        &mut self,
        _style: &style::properties::ComputedValues,
        metrics: &[MathBoxMetrics],
    ) -> MathLayout {
        MathLayout::from_metrics(
            metrics
                .first()
                .copied()
                .unwrap_or_else(MathBoxMetrics::zero),
        )
    }

    fn layout_element(
        &mut self,
        style: &style::properties::ComputedValues,
        kind: Kind,
        stretch: Option<StretchTarget>,
        add_space: bool,
        metrics: &[MathBoxMetrics],
    ) -> MathLayout {
        assert_eq!(kind, Kind::Row);
        self.received_metrics = Some(metrics.to_vec());
        let layouts: Vec<MathLayout> = metrics
            .iter()
            .map(|metrics| MathLayout::from_metrics(*metrics))
            .collect();
        let layouts = FixedLayouts::new(layouts);
        layout_row(
            style,
            self.font,
            Row {
                parent: RowParent::Grouping,
                add_space,
                children: self.children,
                stretch,
            },
            &layouts,
            &layouts,
        )
    }
}

#[test]
fn intrinsic_row_adds_slant_and_operator_spacing() {
    let font = TestFont::new();
    let style = style();
    let children = [
        RowChild::Box { space_like: false },
        operator_child("+", 18.0),
        RowChild::Box { space_like: false },
    ];
    let mut host = RowIntrinsicHost {
        font: &font,
        children: &children,
        sizes: vec![
            IntrinsicSize {
                inline_size: px(5.0),
                italic_correction: px(3.0),
                depends_on_block_constraints: false,
            },
            IntrinsicSize {
                inline_size: px(6.0),
                italic_correction: px(0.0),
                depends_on_block_constraints: false,
            },
            IntrinsicSize {
                inline_size: px(4.0),
                italic_correction: px(2.0),
                depends_on_block_constraints: false,
            },
        ],
        laid_metrics: None,
        received_metrics: None,
    };
    let result = intrinsic_inline_size(
        &style,
        IntrinsicRow {
            kind: Kind::Row,
            parent: RowParent::Grouping,
            children: &children,
            properties: &[None, Some(lookup("+", OperatorForm::Infix)), None],
            add_space: true,
            has_scripts: false,
            stretch: None,
        },
        &mut host,
    );
    assert_eq!(result.inline_size, px(28.0));
    let received = host.received_metrics.expect("row layout was called");
    assert_eq!(received[0].italic_correction, px(3.0));
    assert_eq!(received[1].italic_correction, Au(0));
    assert_eq!(received[2].italic_correction, px(2.0));
}

#[test]
fn intrinsic_row_uses_laid_out_metrics_when_an_operator_stretches() {
    let mut font = TestFont::new();
    font.set_constant(MathConstant::AxisHeight, px(2.0));
    let style = style();
    let children = [
        RowChild::Box { space_like: false },
        operator_child("(", 18.0),
    ];
    let properties = [
        None,
        Some(OperatorProperties {
            stretchy: true,
            symmetric: true,
            ..lookup("(", OperatorForm::Prefix)
        }),
    ];
    let mut host = RowIntrinsicHost {
        font: &font,
        children: &children,
        sizes: vec![
            IntrinsicSize {
                inline_size: px(5.0),
                italic_correction: px(0.0),
                depends_on_block_constraints: false,
            },
            IntrinsicSize {
                inline_size: px(10.0),
                italic_correction: px(0.0),
                depends_on_block_constraints: false,
            },
        ],
        laid_metrics: Some(vec![
            MathBoxMetrics::new(px(5.0), px(8.0), px(2.0)),
            MathBoxMetrics::new(px(10.0), px(8.0), px(2.0)),
        ]),
        received_metrics: None,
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
    // The widened child layout is passed into the row layout and changes the result.
    let received = host.received_metrics.expect("row layout was called");
    assert_eq!(received[0].ascent, px(8.0));
    assert_eq!(result.inline_size, px(15.0));
}

#[test]
fn element_dispatches_row_and_space_and_falls_back_when_children_do_not_fit() {
    let font = TestFont::new();
    let style = style();
    let children = [RowChild::Box { space_like: false }];
    let layouts = FixedLayouts::new(vec![layout(5.0, 8.0, 2.0, 0.0)]);
    let fallback = Kind::Fraction.algorithm(&style, RowParent::Grouping, &children, 1, false);
    assert_eq!(fallback, Kind::Row);
    let result = layout_element(
        &style,
        &font,
        Element {
            kind: fallback,
            parent: RowParent::Grouping,
            row_children: &children,
            properties: &[None],
            scripts: None,
            base_glyph: None,
            under_over_flags: Default::default(),
            add_space: true,
            stretch: None,
            device_pixel: Au::from_px(1),
            containing_inline_size: None,
        },
        &layouts,
    );
    assert_eq!(result.metrics.inline_size, px(5.0));

    let space = layout_element(
        &style,
        &font,
        Element {
            kind: Kind::Space,
            parent: RowParent::Grouping,
            row_children: &[],
            properties: &[],
            scripts: None,
            base_glyph: None,
            under_over_flags: Default::default(),
            add_space: true,
            stretch: None,
            device_pixel: Au::from_px(1),
            containing_inline_size: None,
        },
        &layouts,
    );
    assert_eq!(space.metrics, MathBoxMetrics::zero());
    assert_eq!(Axis::Block, lookup("+", OperatorForm::Infix).stretch_axis);
}

#[test]
fn row_wrapper_forwards_its_parent_stretch_unchanged() {
    let font = TestFont::new();
    let style = style();
    let children = [
        RowChild::Box { space_like: true },
        operator_child("\u{2192}", 18.0),
    ];
    let layouts = FixedLayouts::new(vec![
        layout(100.0, 50.0, 10.0, 0.0),
        layout(10.0, 8.0, 2.0, 0.0),
    ]);
    let target = StretchTarget {
        ascent: px(5.0),
        descent: px(4.0),
        inline: px(20.0),
    };
    let result = layout_row(
        &style,
        &font,
        Row {
            parent: RowParent::Grouping,
            add_space: false,
            children: &children,
            stretch: Some(target),
        },
        &layouts,
        &layouts,
    );
    assert_eq!(
        *layouts.calls.borrow(),
        vec![(0, None), (1, None), (1, Some(target))]
    );
    assert_eq!(result.children[0].offset.x, Au(0));
    assert_eq!(result.children[1].offset.x, px(100.0));
    assert_eq!(result.metrics.inline_size, px(110.0));
}

#[test]
fn row_block_stretch_target_uses_ink_and_includes_inline_stretchy_children() {
    let font = TestFont::new();
    let style = style();
    let children = [
        RowChild::Box { space_like: false },
        operator_child_with_form("\u{2192}", OperatorForm::Infix),
        operator_child_with_form("(", OperatorForm::Prefix),
    ];
    let layouts = FixedLayouts::new(vec![
        layout_with_ink(10.0, 5.0, 2.0, 4.0, 2.0),
        layout_with_ink(8.0, 6.0, 2.0, 18.0, 6.0),
        layout(6.0, 6.0, 2.0, 0.0),
    ]);
    let _ = layout_row(
        &style,
        &font,
        Row {
            parent: RowParent::Grouping,
            add_space: false,
            children: &children,
            stretch: None,
        },
        &layouts,
        &layouts,
    );
    let expected = StretchTarget {
        ascent: px(18.0),
        descent: px(6.0),
        inline: Au(0),
    };
    assert!(
        layouts
            .calls
            .borrow()
            .iter()
            .any(|(index, stretch)| *index == 2 && *stretch == Some(expected))
    );
}

#[test]
fn row_keeps_signed_ink_metrics() {
    let font = TestFont::new();
    let style = style();
    let children = [RowChild::Box { space_like: false }];
    let layouts = FixedLayouts::new(vec![layout_with_ink(8.0, 6.0, 2.0, -2.0, -4.0)]);
    let result = layout_row(
        &style,
        &font,
        Row {
            parent: RowParent::Grouping,
            add_space: false,
            children: &children,
            stretch: None,
        },
        &layouts,
        &layouts,
    );
    assert_eq!(result.metrics.ink_ascent, px(-2.0));
    assert_eq!(result.metrics.ink_descent, px(-4.0));
}

#[test]
fn needs_stretch_relayout_covers_inline_wrappers() {
    let inline = lookup("\u{2192}", OperatorForm::Infix);
    let block = lookup("(", OperatorForm::Prefix);
    let inline_target = StretchTarget {
        ascent: Au(0),
        descent: Au(0),
        inline: px(20.0),
    };
    let block_target = StretchTarget {
        ascent: px(10.0),
        descent: Au(0),
        inline: Au(0),
    };
    assert!(needs_stretch_relayout(
        Some(inline),
        Some(inline_target),
        1,
        false
    ));
    assert!(!needs_stretch_relayout(None, Some(inline_target), 1, false));
    assert!(needs_stretch_relayout(
        Some(block),
        Some(block_target),
        1,
        true
    ));
    assert!(!needs_stretch_relayout(
        Some(block),
        Some(block_target),
        1,
        false
    ));
    assert!(!needs_stretch_relayout(
        Some(block),
        Some(inline_target),
        2,
        false
    ));
}
