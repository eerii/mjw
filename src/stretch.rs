use crate::dictionary::{Axis, OperatorProperties};
use crate::font::{Glyph, GlyphAssembly, GlyphPart, MathConstant, MathFont};
use crate::geometry::LogicalPoint;
use crate::geometry::{LogicalSize, MathGlyphRun, PlacedGlyph};
use crate::layout::StretchTarget;
use app_units::Au;
use style::computed_values::math_style::T as MathStyle;
use style::properties::ComputedValues;

#[derive(Clone, Debug, PartialEq)]
pub enum StretchedGlyph {
    Variant {
        glyph: Glyph,
        /// The size the glyph covers along the stretch axis, its advance for an inline stretch and
        /// its height for a block one.
        size: Au,
        axis: Axis,
    },
    Assembly {
        axis: Axis,
        parts: Vec<PlacedPart>,
        size: Au,
        italic_correction: Au,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedPart {
    pub glyph: Glyph,
    /// How far along the stretch axis from the start of the run the part starts, from the top for a
    /// vertical assembly and from the inline start for a horizontal one.
    pub offset: Au,
    /// How far the part advances along the stretch axis from its own start. A vertical part advances
    /// up from its baseline, a horizontal one to the right.
    pub advance: Au,
}

impl StretchedGlyph {
    fn axis(&self) -> Axis {
        match self {
            StretchedGlyph::Variant { axis, .. } | StretchedGlyph::Assembly { axis, .. } => *axis,
        }
    }

    /// How far the stretched glyph covers along the stretch axis. Never less than the target.
    pub fn size(&self) -> Au {
        match self {
            StretchedGlyph::Variant { size, .. } | StretchedGlyph::Assembly { size, .. } => *size,
        }
    }

    /// The inline space the glyphs take, the widest of them. An assembly the font designed keeps
    /// one width.
    pub fn advance(&self, font: &impl MathFont) -> Au {
        match self {
            StretchedGlyph::Variant { glyph, .. } => font.advance(*glyph),
            StretchedGlyph::Assembly { parts, .. } => parts
                .iter()
                .map(|part| font.advance(part.glyph))
                .max()
                .unwrap_or(Au(0)),
        }
    }

    /// How wide the run is. A horizontal assembly takes the size it reached, not the advance of its
    /// parts.
    pub fn inline_size(&self, font: &impl MathFont) -> Au {
        match self.axis() {
            Axis::Block => self.advance(font),
            Axis::Inline => self.size().max(self.advance(font)),
        }
    }

    /// How tall the run is. A glyph stretched along the inline axis is as tall as its ink, where a
    /// block stretch overflows the box the font measured.
    pub fn block_size(&self, font: &impl MathFont) -> Au {
        match self.axis() {
            Axis::Inline => {
                let (ink_top, ink_bottom) = self.ink_extent(font);
                ink_bottom - ink_top
            }
            Axis::Block => self.size(),
        }
    }

    /// How far from the top of the run the alphabetic baseline the glyphs sit on lies.
    pub fn baseline(&self, font: &impl MathFont) -> Au {
        self.glyphs(font)
            .iter()
            .map(|glyph| glyph.baseline)
            .max()
            .unwrap_or(Au(0))
    }

    /// The glyph run a host paints, with the distance from the top left of the run to each glyph.
    /// A vertical part advances up from its baseline, so the baseline is one advance below its top.
    pub fn glyphs(&self, font: &impl MathFont) -> Vec<PlacedGlyph> {
        match self {
            StretchedGlyph::Variant { glyph, .. } => vec![PlacedGlyph {
                glyph: *glyph,
                inline: Au(0),
                baseline: font.ink_bounds(*glyph).ascent,
            }],
            StretchedGlyph::Assembly {
                axis: Axis::Block,
                parts,
                ..
            } => parts
                .iter()
                .map(|part| PlacedGlyph {
                    glyph: part.glyph,
                    inline: Au(0),
                    baseline: part.offset + part.advance,
                })
                .collect(),
            // Every part of a horizontal assembly sits on the same baseline, which is the ink
            // ascent of the tallest of them, and they advance along the inline axis.
            StretchedGlyph::Assembly {
                axis: Axis::Inline,
                parts,
                ..
            } => {
                let baseline = parts
                    .iter()
                    .map(|part| font.ink_bounds(part.glyph).ascent)
                    .max()
                    .unwrap_or(Au(0));
                parts
                    .iter()
                    .map(|part| PlacedGlyph {
                        glyph: part.glyph,
                        inline: part.offset,
                        baseline,
                    })
                    .collect()
            }
        }
    }

    /// How far the ink of the run reaches from its top, which is not always the height the font
    /// measured for the glyph along the stretch axis.
    pub fn ink_extent(&self, font: &impl MathFont) -> (Au, Au) {
        let mut top: Option<Au> = None;
        let mut bottom: Option<Au> = None;
        for placed in self.glyphs(font) {
            let ink = font.ink_bounds(placed.glyph);
            let glyph_top = placed.baseline - ink.ascent;
            let glyph_bottom = placed.baseline + ink.descent;
            top = Some(top.map_or(glyph_top, |top| top.min(glyph_top)));
            bottom = Some(bottom.map_or(glyph_bottom, |bottom| bottom.max(glyph_bottom)));
        }
        (top.unwrap_or(Au(0)), bottom.unwrap_or(Au(0)))
    }

    /// The italic correction of the glyph the font chose to paint.
    pub fn italic_correction(&self, font: &impl MathFont) -> Au {
        match self {
            StretchedGlyph::Variant { glyph, .. } => font.italic_correction(*glyph),
            StretchedGlyph::Assembly {
                italic_correction, ..
            } => *italic_correction,
        }
    }

    /// The run to paint with its top at `origin` and its block extent at least `block_size`, which
    /// is the block size the surrounding layout reserved for it.
    pub fn run(&self, font: &impl MathFont, origin: LogicalPoint, block_size: Au) -> MathGlyphRun {
        MathGlyphRun {
            origin,
            size: LogicalSize::new(
                self.inline_size(font),
                block_size.max(self.block_size(font)),
            ),
            glyphs: self.glyphs(font),
            replaces: None,
        }
    }
}

/// <https://w3c.github.io/mathml-core/#layout-of-operators>: in display style a large operator is
/// grown to the minimum height the font gives it, unlike a stretchy one, which grows to the row.
pub fn large_operator_target(font: &impl MathFont) -> Au {
    // The spec's fallback for the constant is 0, leaving the glyph at its own size.
    font.constant(MathConstant::DisplayOperatorMinHeight)
        .unwrap_or(Au(0))
}

/// Raises the target a parent gave an operator to its display-size minimum.
pub fn include_large_operator(
    style: &ComputedValues,
    font: &impl MathFont,
    properties: Option<OperatorProperties>,
    mut target: StretchTarget,
) -> StretchTarget {
    if let Some(large) = large_operator_stretch(style, font, properties) {
        target.ascent = target.ascent.max(large.ascent);
        target.descent = target.descent.max(large.descent);
        target.inline = target.inline.max(large.inline);
    }
    target
}

/// The stretch target a construct gives its base: its parent's constraint or the large operator's
/// display minimum, whichever reaches further on each axis.
pub(crate) fn merge_large_operator_target(
    large: Option<StretchTarget>,
    stretch: Option<StretchTarget>,
) -> Option<StretchTarget> {
    match (large, stretch) {
        (Some(large), Some(stretch)) => Some(StretchTarget {
            ascent: stretch.ascent.max(large.ascent),
            descent: stretch.descent.max(large.descent),
            inline: stretch.inline,
        }),
        (large, stretch) => large.or(stretch),
    }
}

/// The target a large operator is laid out with. In display style it grows to
/// `DisplayOperatorMinHeight`, and a compact one keeps the size the font shaped.
/// <https://w3c.github.io/mathml-core/#layout-of-operators>
pub fn large_operator_stretch(
    style: &ComputedValues,
    font: &impl MathFont,
    properties: Option<OperatorProperties>,
) -> Option<StretchTarget> {
    let properties = properties?;
    if !properties.large_op
        || properties.stretchy
        || style.get_font().math_style == MathStyle::Compact
    {
        return None;
    }
    Some(StretchTarget {
        ascent: large_operator_target(font),
        descent: Au(0),
        inline: Au(0),
    })
}

/// How a symmetric operator straddles the math axis.
/// <https://w3c.github.io/mathml-core/#layout-of-operators>
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Symmetry {
    /// The target does not ask for it.
    None,
    /// The operator grows until the row's box fits in it, what a stretchy operator does.
    Grow,
    /// The target is already the operator's size, which a large operator's minimum height is, so
    /// the operator only moves to straddle the axis.
    Move,
}

/// The target one stretchy operator stretches to, the row's box, which a symmetric operator
/// straddles the axis with, clamped to `minsize` and `maxsize` by scaling about the axis.
/// <https://w3c.github.io/mathml-core/#layout-of-operators>
pub fn stretch_target(
    symmetry: Symmetry,
    min_size: Option<Au>,
    max_size: Option<Au>,
    axis: Au,
    target: StretchTarget,
) -> StretchTarget {
    let target = match symmetry {
        Symmetry::None => target,
        Symmetry::Grow => {
            let half = (target.ascent - axis).max(target.descent + axis);
            StretchTarget {
                ascent: half + axis,
                descent: half - axis,
                inline: target.inline,
            }
        }
        Symmetry::Move => {
            // An operator that only moves to the axis still has to straddle it, so a box flatter
            // than the axis grows to twice the axis rather than taking a negative descent.
            let half = ((target.ascent + target.descent) / 2).max(axis);
            StretchTarget {
                ascent: half + axis,
                descent: half - axis,
                inline: target.inline,
            }
        }
    };
    let min = min_size.map(|size| size.max(Au(0)));
    let max = max_size.map(|max| max.max(min.unwrap_or(Au(0))));
    let size = target.ascent + target.descent;
    // <https://w3c.github.io/mathml-core/#layout-of-operators>
    let scale_to = |size: Au| {
        let ratio = size.to_f32_px() / (target.ascent + target.descent).to_f32_px();
        let ascent = ((target.ascent - axis).to_f32_px() * ratio + axis.to_f32_px()).max(0.0);
        let ascent = Au::from_f32_px(ascent);
        StretchTarget {
            ascent,
            descent: size - ascent,
            inline: target.inline,
        }
    };
    if size <= Au(0) {
        let Some(min) = min else {
            return target;
        };
        let ascent = min.scale_by(0.5) + axis;
        StretchTarget {
            ascent,
            descent: min - ascent,
            inline: target.inline,
        }
    } else if let Some(min) = min.filter(|min| size < *min) {
        scale_to(min)
    } else if let Some(max) = max.filter(|max| *max < size) {
        scale_to(max)
    } else {
        target
    }
}

fn clamp_au(value: i64) -> Au {
    Au(value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32)
}

/// Upper bound on the parts an assembly may expand to. Keeps a hostile target and font from
/// exhausting memory through an overcommitted allocation.
const MAX_ASSEMBLY_PARTS: usize = 100_000;

/// The height of a glyph along the block axis, the basis a percentage `minsize`/`maxsize`
/// resolves against.
pub fn glyph_block_size(font: &impl MathFont, glyph: Glyph) -> Au {
    let ink = font.ink_bounds(glyph);
    ink.ascent + ink.descent
}

/// <https://w3c.github.io/mathml-core/#x5-3-2-algorithms-for-glyph-stretching>
pub fn stretch(font: &impl MathFont, glyph: Glyph, axis: Axis, target: Au) -> StretchedGlyph {
    // A glyph with no variant is as wide as its advance and as tall as its ink, which are the
    // sizes of the glyph the font already shapes.
    let size = match axis {
        Axis::Block => glyph_block_size(font, glyph),
        Axis::Inline => font.advance(glyph),
    };
    if size >= target {
        return StretchedGlyph::Variant { glyph, size, axis };
    }
    let variants = font.variants(glyph, axis);
    if let Some(variant) = variants.iter().find(|variant| variant.size >= target) {
        return StretchedGlyph::Variant {
            glyph: variant.glyph,
            size: variant.size,
            axis,
        };
    }
    if let Some(assembly) = font
        .assembly(glyph, axis)
        .and_then(|assembly| assemble(font, assembly, target, axis))
    {
        return assembly;
    }
    let last = variants.last();
    StretchedGlyph::Variant {
        glyph: last.map_or(glyph, |variant| variant.glyph),
        size: last.map_or(size, |variant| variant.size),
        axis,
    }
}

fn assemble(
    font: &impl MathFont,
    assembly: GlyphAssembly,
    target: Au,
    axis: Axis,
) -> Option<StretchedGlyph> {
    let parts = assembly.parts;
    let min_overlap = font.min_connector_overlap();
    // An assembly whose joined connectors cannot satisfy the minimum overlap is invalid. The free
    // outer connector of the first and last non-extender is not joined to anything.
    let last = parts.len().saturating_sub(1);
    if parts.iter().enumerate().any(|(index, part)| {
        (part.extends || index != 0) && part.start_connector < min_overlap
            || (part.extends || index != last) && part.end_connector < min_overlap
    }) {
        return None;
    }
    let repeats = repetition_count(&parts, min_overlap, target)?;
    let parts = repeat_extenders(&parts, repeats)?;
    let overlap = connector_overlap(&parts, min_overlap, target);
    // The records run along the axis from the start of the assembly, so every part starts where
    // the one before it ends, less the overlap, and the last record ends at the far side.
    let mut start = 0i64;
    let mut starts = Vec::with_capacity(parts.len());
    for part in &parts {
        starts.push(clamp_au(start));
        start += i64::from(part.full_advance.0) - i64::from(overlap.0);
    }
    let size = clamp_au(start + i64::from(overlap.0));
    // A vertical assembly is measured from its top, which is the far side of the axis, while a
    // horizontal one starts at its left edge where the first record does.
    let offsets: Vec<Au> = match axis {
        Axis::Inline => starts,
        Axis::Block => parts
            .iter()
            .zip(&starts)
            .map(|(part, start)| size - (*start + part.full_advance))
            .collect(),
    };
    Some(StretchedGlyph::Assembly {
        axis,
        parts: parts
            .iter()
            .zip(offsets)
            .map(|(part, offset)| PlacedPart {
                glyph: part.glyph,
                offset,
                advance: part.full_advance,
            })
            .collect(),
        size,
        italic_correction: assembly.italic_correction,
    })
}

/// How often each extender is repeated so that the assembly covers `target`, `rmin` in the spec.
/// `None` when repeating the extenders cannot grow it.
fn repetition_count(parts: &[GlyphPart], min_overlap: Au, target: Au) -> Option<usize> {
    let mut extenders = 0i64;
    let mut extender_sum = 0i64;
    let mut non_extenders = 0i64;
    let mut non_extender_sum = 0i64;
    for part in parts {
        if part.extends {
            extenders += 1;
            extender_sum += i64::from(part.full_advance.0);
        } else {
            non_extenders += 1;
            non_extender_sum += i64::from(part.full_advance.0);
        }
    }
    // The spec calls an assembly with no extender, or with extenders that do not grow it once the
    // minimum overlap is taken out, invalid.
    let growth = extender_sum - i64::from(min_overlap.0) * extenders;
    if extenders == 0 || growth <= 0 {
        return None;
    }
    let needed =
        i64::from(target.0) - non_extender_sum + i64::from(min_overlap.0) * (non_extenders - 1);
    if needed <= 0 {
        return Some(0);
    }
    let repeats = usize::try_from((needed + growth - 1) / growth).ok()?;
    let parts = repeats
        .checked_mul(usize::try_from(extenders).ok()?)?
        .checked_add(usize::try_from(non_extenders).ok()?)?;
    (parts <= MAX_ASSEMBLY_PARTS).then_some(repeats)
}

fn repeat_extenders(parts: &[GlyphPart], repeats: usize) -> Option<Vec<GlyphPart>> {
    let mut repeated = Vec::new();
    for part in parts {
        let count = if part.extends { repeats } else { 1 };
        repeated.try_reserve(count).ok()?;
        for _ in 0..count {
            repeated.push(*part);
        }
    }
    Some(repeated)
}

/// How much each pair of neighbouring parts overlaps, the spec's `omax`. It spreads the overshoot
/// over the joins, inside the connectors the parts report.
fn connector_overlap(parts: &[GlyphPart], min_overlap: Au, target: Au) -> Au {
    let last = parts.len().saturating_sub(1);
    let mut connectors = i64::from(i32::MAX);
    for (index, part) in parts.iter().enumerate() {
        // The connectors at the ends of the assembly have nothing to join to.
        if part.extends || index != 0 {
            connectors = connectors.min(i64::from(part.start_connector.0));
        }
        if part.extends || index != last {
            connectors = connectors.min(i64::from(part.end_connector.0));
        }
    }
    let size: i64 = parts
        .iter()
        .map(|part| i64::from(part.full_advance.0))
        .sum();
    let overlap = if last == 0 {
        0
    } else {
        (size - i64::from(target.0)) / last as i64
    };
    clamp_au(0.max(overlap.max(i64::from(min_overlap.0)).min(connectors)))
}
