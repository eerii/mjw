use crate::dictionary::OperatorProperties;
use crate::font::{Glyph, MathConstant, MathFont, constant_length};
use crate::geometry::{LogicalPoint, MathLayout, PlacedChild};
use crate::layout::script::script_shifts;
use crate::layout::{ChildLayout, StretchTarget, push_runs};
use crate::stretch::{large_operator_stretch, merge_large_operator_target};
use crate::style::is_cramped;
use app_units::Au;
use style::properties::ComputedValues;

#[derive(Clone, Debug)]
pub struct Multiscripts {
    pub postscripts: Vec<(usize, usize)>,
    pub prescripts: Vec<(usize, usize)>,
    pub base_glyph: Option<Glyph>,
    pub base_properties: Option<OperatorProperties>,
    /// The position of the `mprescripts` marker child in the in-flow list, placed with the base.
    pub prescripts_marker: Option<usize>,
}

/// Splits an `mmultiscripts` into pairs around its base.
/// <https://w3c.github.io/mathml-core/#prescripts-and-tensor-indices-mmultiscripts>
pub fn split(in_flow: usize, prescripts: Option<usize>) -> Option<Multiscripts> {
    let postscripts_end = prescripts.unwrap_or(in_flow);
    let postscripts = postscripts_end.checked_sub(1)?;
    let pre_start = prescripts.map_or(in_flow, |position| position + 1);
    let prescript_count = in_flow.checked_sub(pre_start)?;
    if postscripts % 2 != 0 || prescript_count % 2 != 0 {
        return None;
    }
    let pairs = |start: usize, count: usize| {
        (0..count / 2)
            .map(|pair| (start + 2 * pair, start + 2 * pair + 1))
            .collect()
    };
    Some(Multiscripts {
        postscripts: pairs(1, postscripts),
        prescripts: pairs(pre_start, prescript_count),
        base_glyph: None,
        base_properties: None,
        prescripts_marker: prescripts,
    })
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
    stretch: Option<StretchTarget>,
) -> MathLayout {
    let cramped = is_cramped(style);
    let space_after_script = constant_length(font, MathConstant::SpaceAfterScript);
    let base_properties = children.base_properties;
    let target = merge_large_operator_target(
        large_operator_stretch(style, font, base_properties),
        stretch,
    );
    let base = child_layout.layout_child(0, target);
    let correction = if base.glyphs.is_empty() {
        children
            .base_glyph
            .map_or(base.metrics.italic_correction, |glyph| {
                font.italic_correction(glyph)
            })
    } else {
        base.metrics.italic_correction
    };
    let (large_op_correction, italic_correction) =
        if base_properties.is_some_and(|properties| properties.large_op) {
            (correction, Au(0))
        } else {
            (Au(0), correction)
        };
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
    let base_end = base_offset + base.metrics.inline_size;
    let mut inline_size = base_end;
    let mut placed = vec![PlacedChild {
        index: 0,
        offset: LogicalPoint::new(base_offset, Au(0)),
    }];
    let mut glyphs = Vec::new();
    push_runs(&mut glyphs, &base, 0, base_offset, Au(0));
    for (&(subscript, superscript), pair) in children.postscripts.iter().zip(&postscripts) {
        let sub_x = inline_size - large_op_correction;
        let sup_x = inline_size + italic_correction;
        placed.push(PlacedChild {
            index: subscript,
            offset: LogicalPoint::new(sub_x, shift_down),
        });
        placed.push(PlacedChild {
            index: superscript,
            offset: LogicalPoint::new(sup_x, -shift_up),
        });
        push_runs(&mut glyphs, &pair.0, subscript, sub_x, shift_down);
        push_runs(&mut glyphs, &pair.1, superscript, sup_x, -shift_up);
        let pair_advance = (pair.0.metrics.inline_size - large_op_correction)
            .max(italic_correction + pair.1.metrics.inline_size)
            .max(Au(0));
        inline_size += pair_advance + space_after_script;
    }
    let mut offset = Au(0);
    for (&(subscript, superscript), pair) in children.prescripts.iter().zip(&prescripts) {
        offset += space_after_script;
        let pair_inline_size = pair_inline_size(pair);
        // A script is aligned with the inline end of its pair's column. The base follows.
        let sub_x = offset + pair_inline_size - pair.0.metrics.inline_size;
        let sup_x = offset + pair_inline_size - pair.1.metrics.inline_size;
        placed.push(PlacedChild {
            index: subscript,
            offset: LogicalPoint::new(sub_x, shift_down),
        });
        placed.push(PlacedChild {
            index: superscript,
            offset: LogicalPoint::new(sup_x, -shift_up),
        });
        push_runs(&mut glyphs, &pair.0, subscript, sub_x, shift_down);
        push_runs(&mut glyphs, &pair.1, superscript, sup_x, -shift_up);
        offset += pair_inline_size;
    }
    if let Some(marker) = children.prescripts_marker {
        placed.push(PlacedChild {
            index: marker,
            offset: LogicalPoint::new(base_offset, Au(0)),
        });
    }
    metrics.inline_size = inline_size;
    metrics.italic_correction = Au(0);
    metrics.top_accent_attachment = None;
    MathLayout {
        metrics,
        children: placed,
        rules: Vec::new(),
        glyphs,
    }
}
