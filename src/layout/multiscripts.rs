use crate::font::{MathConstant, MathFont, constant_length};
use crate::geometry::{LogicalPoint, MathLayout, PlacedChild};
use crate::layout::ChildLayout;
use crate::layout::script::script_shifts;
use app_units::Au;
use style::computed_values::math_style::T as MathStyle;
use style::properties::ComputedValues;

#[derive(Clone, Debug)]
pub struct Multiscripts {
    pub postscripts: Vec<(usize, usize)>,
    pub prescripts: Vec<(usize, usize)>,
}

fn pair_inline_size(pair: &(MathLayout, MathLayout)) -> Au {
    pair.0.metrics.inline_size.max(pair.1.metrics.inline_size)
}

/// <https://w3c.github.io/mathml-core/#prescripts-and-tensor-indices-mmultiscripts>
pub fn layout_multiscripts(
    style: &ComputedValues,
    font: &impl MathFont,
    child_layout: &impl ChildLayout,
    children: Multiscripts,
) -> MathLayout {
    let cramped = style.get_font().math_style == MathStyle::Compact;
    let space_after_script = constant_length(font, MathConstant::SpaceAfterScript);
    let base = child_layout.layout_child(0, None);
    let layout_pairs = |pairs: &[(usize, usize)]| -> Vec<(MathLayout, MathLayout)> {
        pairs
            .iter()
            .map(|&(subscript, superscript)| {
                (
                    child_layout.layout_child(subscript, None),
                    child_layout.layout_child(superscript, None),
                )
            })
            .collect()
    };
    let postscripts = layout_pairs(&children.postscripts);
    let prescripts = layout_pairs(&children.prescripts);
    // A tall script of one pair moves the scripts of every pair, so each shift is the maximum over
    // the pairs of both sides.
    let mut shift_down = None;
    let mut shift_up = None;
    for (subscript, superscript) in prescripts.iter().chain(postscripts.iter()) {
        let (down, up) = script_shifts(
            cramped,
            font,
            &base.metrics,
            Some(&subscript.metrics),
            Some(&superscript.metrics),
        );
        shift_down = shift_down.max(down);
        shift_up = shift_up.max(up);
    }
    let shift_down = shift_down.unwrap_or(Au(0));
    let shift_up = shift_up.unwrap_or(Au(0));
    // Every pair sits at the same two shifts, so the box holds the base and each script there.
    let mut metrics = base.metrics;
    for (subscript, superscript) in prescripts.iter().chain(postscripts.iter()) {
        metrics = metrics
            .union(&subscript.metrics.shifted(shift_down))
            .union(&superscript.metrics.shifted(-shift_up));
    }
    let mut inline_offset = Au(0);
    for pair in &prescripts {
        inline_offset += space_after_script + pair_inline_size(pair);
    }
    let base_offset = inline_offset;
    let mut inline_size = base_offset + base.metrics.inline_size;
    let mut placed = vec![PlacedChild {
        index: 0,
        offset: LogicalPoint::new(base_offset, Au(0)),
    }];
    // TODO: the base's italic correction should move the scripts once the layout reads it from the font.
    for (&(subscript, superscript), pair) in children.postscripts.iter().zip(&postscripts) {
        placed.push(PlacedChild {
            index: subscript,
            offset: LogicalPoint::new(inline_size, shift_down),
        });
        placed.push(PlacedChild {
            index: superscript,
            offset: LogicalPoint::new(inline_size, -shift_up),
        });
        inline_size += pair_inline_size(pair) + space_after_script;
    }
    let mut offset = Au(0);
    for (&(subscript, superscript), pair) in children.prescripts.iter().zip(&prescripts) {
        offset += space_after_script;
        let pair_inline_size = pair_inline_size(pair);
        // A script is aligned with the inline end of its pair's column. The base follows.
        placed.push(PlacedChild {
            index: subscript,
            offset: LogicalPoint::new(
                offset + pair_inline_size - pair.0.metrics.inline_size,
                shift_down,
            ),
        });
        placed.push(PlacedChild {
            index: superscript,
            offset: LogicalPoint::new(
                offset + pair_inline_size - pair.1.metrics.inline_size,
                -shift_up,
            ),
        });
        offset += pair_inline_size;
    }
    metrics.inline_size = inline_size;
    metrics.italic_correction = Au(0);
    metrics.top_accent_attachment = None;
    MathLayout::from_metrics(metrics).with_children(placed)
}
