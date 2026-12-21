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
    let min = min_size.map_or(Au(0), |min| min.max(Au(0)));
    let max = max_size.map(|max| max.max(min));
    let size = target.ascent + target.descent;
    // The spec clamps the ascent to zero but leaves the descent, so a maximum below the axis height
    // would give the box a negative descent. Clamp both ends.
    // <https://w3c.github.io/mathml-core/#layout-of-operators>
    let sized = |size: Au, ascent: Au| {
        let ascent = ascent.clamp(Au(0), size);
        StretchTarget {
            ascent,
            descent: size - ascent,
            inline: target.inline,
        }
    };
    let scale_to = |size: Au| {
        let ratio = size.to_f32_px() / (target.ascent + target.descent).to_f32_px();
        // The spec clamps the part above the axis to zero before scaling, so an operator keeps the
        // axis height even when its target is flatter than the axis.
        sized(
            size,
            (target.ascent - axis).max(Au(0)).scale_by(ratio) + axis,
        )
    };
    if min_size.is_some() && size <= Au(0) {
        // An empty target still has the minimum size, centred on the axis.
        sized(min, min.scale_by(0.5) + axis)
    } else if size < min {
        scale_to(min)
    } else if let Some(max) = max.filter(|max| *max < size) {
        scale_to(max)
    } else {
        target
    }
}

/// `overlap` taken `count` times, clamped to the range of an `Au` so that a large count cannot
/// overflow. Font connectors are small, so only a hostile count reaches the clamp.
fn overlap_times(overlap: Au, count: i32) -> Au {
    let product = i64::from(overlap.0) * i64::from(count);
    Au(product.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32)
}

const MAX_REPEATS: i32 = 1000;

/// <https://w3c.github.io/mathml-core/#x5-3-2-algorithms-for-glyph-stretching>
pub fn stretch(font: &impl MathFont, glyph: Glyph, axis: Axis, target: Au) -> StretchedGlyph {
    // A glyph with no variant is as wide as its advance and as tall as its ink, which are the
    // sizes of the glyph the font already shapes.
    let size = match axis {
        Axis::Block => {
            let ink = font.ink_bounds(glyph);
            ink.ascent + ink.descent
        }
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
    let repeats = repetition_count(&parts, min_overlap, target)?;
    let parts = repeat_extenders(&parts, repeats);
    let overlap = connector_overlap(&parts, min_overlap, target);
    // The records run along the axis from the start of the assembly, so every part starts where
    // the one before it ends, less the overlap, and the last record ends at the far side.
    let mut start = Au(0);
    let mut starts = Vec::with_capacity(parts.len());
    for part in &parts {
        starts.push(start);
        start += part.full_advance - overlap;
    }
    let size = start + overlap;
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
fn repetition_count(parts: &[GlyphPart], min_overlap: Au, target: Au) -> Option<i32> {
    let mut extenders = 0;
    let mut extender_sum = Au(0);
    let mut non_extenders = 0;
    let mut non_extender_sum = Au(0);
    for part in parts {
        if part.extends {
            extenders += 1;
            extender_sum += part.full_advance;
        } else {
            non_extenders += 1;
            non_extender_sum += part.full_advance;
        }
    }
    // The spec calls an assembly with no extender, or with extenders that do not grow it once the
    // minimum overlap is taken out, invalid.
    let growth = extender_sum - overlap_times(min_overlap, extenders);
    if extenders == 0 || growth <= Au(0) {
        return None;
    }
    let needed = target - non_extender_sum + overlap_times(min_overlap, non_extenders - 1);
    if needed <= Au(0) {
        return Some(0);
    }
    // A target far larger than any glyph needs is markup, not layout, so the assembly stops at a
    // count no font asks for. A page can still reach `maxsize` of a million pixels.
    Some(((needed + growth - Au(1)) / growth).min(MAX_REPEATS))
}

fn repeat_extenders(parts: &[GlyphPart], repeats: i32) -> Vec<GlyphPart> {
    let mut repeated = Vec::new();
    for part in parts {
        let count = if part.extends { repeats } else { 1 };
        for _ in 0..count {
            repeated.push(*part);
        }
    }
    repeated
}

/// How much each pair of neighbouring parts overlaps, the spec's `omax`. It spreads the overshoot
/// over the joins, inside the connectors the parts report.
fn connector_overlap(parts: &[GlyphPart], min_overlap: Au, target: Au) -> Au {
    let last = parts.len().saturating_sub(1);
    let mut connectors = Au(i32::MAX);
    for (index, part) in parts.iter().enumerate() {
        // The connectors at the ends of the assembly have nothing to join to.
        if part.extends || index != 0 {
            connectors = connectors.min(part.start_connector);
        }
        if part.extends || index != last {
            connectors = connectors.min(part.end_connector);
        }
    }
    let size: Au = parts.iter().map(|part| part.full_advance).sum();
    let overlap = if last == 0 {
        Au(0)
    } else {
        (size - target) / last as i32
    };
    Au(0).max(overlap.max(min_overlap).min(connectors))
}
