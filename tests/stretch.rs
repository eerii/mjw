mod support;

use app_units::Au;
use mjw::dictionary::{Axis, OperatorAttributes, OperatorProperties, StretchSize, lookup};
use mjw::font::{Glyph, GlyphAssembly, GlyphPart, GlyphVariant, MathConstant};
use mjw::layout::StretchTarget;
use mjw::layout::row::stretched_operator;
use mjw::stretch::{StretchedGlyph, Symmetry, glyph_block_size, stretch, stretch_target};
use support::{GlyphData, TestFont, px};

fn block_stretch_font() -> (TestFont, Glyph) {
    let mut font = TestFont::new();
    let base = font.add_glyph(
        'S',
        GlyphData {
            advance: px(10.0),
            ascent: px(8.0),
            descent: px(4.0),
            italic_correction: px(2.0),
        },
    );
    font.set_constant(MathConstant::AxisHeight, px(2.0));
    (font, base)
}

#[test]
fn stretch_picks_variants_and_falls_back_to_the_last() {
    let (mut font, base) = block_stretch_font();
    let small = font.add_glyph('a', GlyphData::default());
    let large = font.add_glyph('b', GlyphData::default());
    font.glyph_data(
        small,
        GlyphData {
            advance: px(12.0),
            ascent: px(10.0),
            descent: px(0.0),
            ..GlyphData::default()
        },
    );
    font.glyph_data(
        large,
        GlyphData {
            advance: px(14.0),
            ascent: px(30.0),
            descent: px(0.0),
            ..GlyphData::default()
        },
    );
    font.add_variant(
        base,
        Axis::Block,
        GlyphVariant {
            glyph: small,
            size: px(20.0),
        },
    );
    font.add_variant(
        base,
        Axis::Block,
        GlyphVariant {
            glyph: large,
            size: px(30.0),
        },
    );
    let original = stretch(&font, base, Axis::Block, px(5.0));
    assert_eq!(
        original,
        StretchedGlyph::Variant {
            glyph: base,
            size: px(12.0),
            axis: Axis::Block,
        }
    );
    let variant = stretch(&font, base, Axis::Block, px(25.0));
    assert_eq!(
        variant,
        StretchedGlyph::Variant {
            glyph: large,
            size: px(30.0),
            axis: Axis::Block,
        }
    );
    let fallback = stretch(&font, base, Axis::Block, px(100.0));
    assert_eq!(
        fallback,
        StretchedGlyph::Variant {
            glyph: large,
            size: px(30.0),
            axis: Axis::Block,
        }
    );
}

#[test]
fn stretch_assembles_and_repeats_extenders() {
    let (mut font, base) = block_stretch_font();
    let top = font.add_glyph('t', GlyphData::default());
    let ext = font.add_glyph('e', GlyphData::default());
    let bottom = font.add_glyph('b', GlyphData::default());
    font.set_min_connector_overlap(px(1.0));
    let assembly = GlyphAssembly {
        parts: vec![
            GlyphPart {
                glyph: top,
                full_advance: px(5.0),
                start_connector: px(2.0),
                end_connector: px(2.0),
                extends: false,
            },
            GlyphPart {
                glyph: ext,
                full_advance: px(10.0),
                start_connector: px(2.0),
                end_connector: px(2.0),
                extends: true,
            },
            GlyphPart {
                glyph: bottom,
                full_advance: px(5.0),
                start_connector: px(2.0),
                end_connector: px(2.0),
                extends: false,
            },
        ],
        italic_correction: px(1.0),
    };
    font.set_assembly(base, Axis::Block, assembly);
    let stretched = stretch(&font, base, Axis::Block, px(100.0));
    match stretched {
        StretchedGlyph::Assembly {
            axis,
            parts,
            size,
            italic_correction,
        } => {
            assert_eq!(axis, Axis::Block);
            assert!(size >= px(100.0));
            assert_eq!(italic_correction, px(1.0));
            // Two non-extenders and 11 extenders from the repetition count.
            assert_eq!(parts.len(), 13);
            assert_eq!(parts.last().unwrap().glyph, bottom);
        }
        other => panic!("expected assembly, got {other:?}"),
    }
}

#[test]
fn stretch_assembles_large_targets_within_a_part_budget() {
    let (mut font, base) = block_stretch_font();
    let top = font.add_glyph('t', GlyphData::default());
    let ext = font.add_glyph('e', GlyphData::default());
    font.set_min_connector_overlap(px(1.0));
    font.set_assembly(
        base,
        Axis::Block,
        GlyphAssembly {
            parts: vec![
                GlyphPart {
                    glyph: top,
                    full_advance: px(5.0),
                    start_connector: px(1.0),
                    end_connector: px(1.0),
                    extends: false,
                },
                GlyphPart {
                    glyph: ext,
                    full_advance: px(10.0),
                    start_connector: px(1.0),
                    end_connector: px(1.0),
                    extends: true,
                },
            ],
            italic_correction: Au(0),
        },
    );
    let target = px(20000.0);
    let stretched = stretch(&font, base, Axis::Block, target);
    match stretched {
        StretchedGlyph::Assembly { parts, size, .. } => {
            assert!(size >= target);
            assert!(parts.len() > 2000, "parts = {}", parts.len());
        }
        other => panic!("expected assembly, got {other:?}"),
    }
    let capped = stretch(&font, base, Axis::Block, px(1_000_000.0));
    assert_eq!(
        capped,
        StretchedGlyph::Variant {
            glyph: base,
            size: glyph_block_size(&font, base),
            axis: Axis::Block,
        }
    );
}

#[test]
fn stretch_rejects_assemblies_that_violate_minimum_overlap() {
    let (mut font, base) = block_stretch_font();
    let top = font.add_glyph('t', GlyphData::default());
    let ext = font.add_glyph('e', GlyphData::default());
    font.set_min_connector_overlap(px(3.0));
    font.set_assembly(
        base,
        Axis::Block,
        GlyphAssembly {
            parts: vec![
                GlyphPart {
                    glyph: top,
                    full_advance: px(5.0),
                    start_connector: px(2.0),
                    end_connector: px(2.0),
                    extends: false,
                },
                GlyphPart {
                    glyph: ext,
                    full_advance: px(10.0),
                    start_connector: px(2.0),
                    end_connector: px(2.0),
                    extends: true,
                },
            ],
            italic_correction: Au(0),
        },
    );
    let stretched = stretch(&font, base, Axis::Block, px(100.0));
    assert_eq!(
        stretched,
        StretchedGlyph::Variant {
            glyph: base,
            size: px(12.0),
            axis: Axis::Block,
        }
    );
}

#[test]
fn stretch_target_clamps_and_preserves_the_axis() {
    let axis = px(2.0);
    let target = StretchTarget {
        ascent: px(10.0),
        descent: px(4.0),
        inline: px(0.0),
    };
    let grown = stretch_target(Symmetry::Grow, None, None, axis, target);
    assert_eq!(grown.ascent - axis, grown.descent + axis);
    assert_eq!(grown.ascent, px(10.0));
    assert_eq!(grown.descent, px(6.0));

    let moved = stretch_target(Symmetry::Move, Some(px(20.0)), None, axis, target);
    assert_eq!(moved.ascent + moved.descent, px(20.0));
    assert_eq!(moved.ascent - axis, moved.descent + axis);

    let moved = stretch_target(
        Symmetry::Move,
        None,
        None,
        axis,
        StretchTarget {
            ascent: Au(0),
            descent: Au(0),
            inline: Au(0),
        },
    );
    assert_eq!(moved.ascent, px(4.0));
    assert_eq!(moved.descent, Au(0));

    let capped = stretch_target(Symmetry::None, Some(px(10.0)), Some(px(5.0)), axis, target);
    assert_eq!(capped.ascent + capped.descent, px(10.0));

    let max_only = stretch_target(Symmetry::None, None, Some(px(5.0)), axis, target);
    assert_eq!(max_only.ascent + max_only.descent, px(5.0));
}

#[test]
fn stretched_operator_resolves_percent_sizes_against_the_glyph() {
    let (font, base) = block_stretch_font();
    let properties = OperatorProperties {
        large_op: true,
        movable_limits: true,
        ..lookup("\u{2211}", mjw::dictionary::OperatorForm::Prefix)
    };
    let basis = glyph_block_size(&font, base);
    assert_eq!(basis, px(12.0));

    let attributes = OperatorAttributes {
        min_size: Some(StretchSize::Percentage(2.0)),
        ..OperatorAttributes::default()
    };
    let result = stretched_operator(
        &font,
        base,
        properties,
        attributes,
        StretchTarget {
            ascent: Au(0),
            descent: Au(0),
            inline: Au(0),
        },
    )
    .expect("operator layout");
    assert_eq!(result.metrics.ascent + result.metrics.descent, px(24.0));

    let result = stretched_operator(
        &font,
        base,
        properties,
        OperatorAttributes::default(),
        StretchTarget {
            ascent: Au(0),
            descent: Au(0),
            inline: Au(0),
        },
    )
    .expect("operator layout");
    assert_eq!(result.metrics.ascent + result.metrics.descent, px(12.0));

    let stretchy = OperatorProperties {
        stretchy: true,
        symmetric: true,
        ..properties
    };
    let capped = stretched_operator(
        &font,
        base,
        stretchy,
        OperatorAttributes {
            max_size: Some(StretchSize::Percentage(3.0)),
            ..OperatorAttributes::default()
        },
        StretchTarget {
            ascent: px(100.0),
            descent: Au(0),
            inline: Au(0),
        },
    )
    .expect("operator layout");
    assert_eq!(capped.metrics.ascent + capped.metrics.descent, px(36.0));
}

#[test]
fn inline_stretch_covers_the_constraint() {
    let (mut font, base) = block_stretch_font();
    let wide = font.add_glyph('w', GlyphData::default());
    font.glyph_data(
        wide,
        GlyphData {
            advance: px(50.0),
            ascent: px(8.0),
            descent: px(4.0),
            italic_correction: Au(0),
        },
    );
    font.add_variant(
        base,
        Axis::Inline,
        GlyphVariant {
            glyph: wide,
            size: px(50.0),
        },
    );
    let properties = OperatorProperties {
        stretchy: true,
        stretch_axis: Axis::Inline,
        symmetric: false,
        ..lookup("\u{2192}", mjw::dictionary::OperatorForm::Infix)
    };
    let result = stretched_operator(
        &font,
        base,
        properties,
        OperatorAttributes::default(),
        StretchTarget {
            ascent: Au(0),
            descent: Au(0),
            inline: px(40.0),
        },
    )
    .expect("inline layout");
    // The variant overshoots the 40px target, so the box takes its 50px size.
    assert_eq!(result.metrics.inline_size, px(50.0));
    assert_eq!(result.glyphs.len(), 1);
    assert_eq!(result.glyphs[0].glyphs[0].glyph, wide);

    let narrowed = stretched_operator(
        &font,
        base,
        OperatorProperties {
            stretch_axis: Axis::Inline,
            ..lookup("+", mjw::dictionary::OperatorForm::Infix)
        },
        OperatorAttributes::default(),
        StretchTarget {
            ascent: Au(0),
            descent: Au(0),
            inline: Au(0),
        },
    );
    assert!(narrowed.is_none());
}
