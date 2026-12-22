#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::HashMap;

use app_units::Au;
use mjw::dictionary::Axis;
use mjw::font::{
    FallbackMetrics, Glyph, GlyphAssembly, GlyphVariant, InkBounds, MathConstant, MathFont,
};
use mjw::geometry::MathLayout;
use mjw::layout::{ChildLayout, StretchTarget, TokenShaper};
use style::properties::ComputedValues;
use style::properties::style_structs::Font;

pub fn px(value: f32) -> Au {
    Au::from_f32_px(value)
}

pub fn style() -> ComputedValues {
    style_with(|_| {})
}

pub fn style_with(mutate: impl FnOnce(&mut ComputedValues)) -> ComputedValues {
    let initial = ComputedValues::initial_values_with_font_override(Font::initial_values());
    let mut style = initial.as_ref().clone();
    mutate(&mut style);
    style
}

pub struct GlyphData {
    pub advance: Au,
    pub ascent: Au,
    pub descent: Au,
    pub italic_correction: Au,
}

impl Default for GlyphData {
    fn default() -> Self {
        Self {
            advance: px(10.0),
            ascent: px(8.0),
            descent: px(2.0),
            italic_correction: Au(0),
        }
    }
}

pub struct TestFont {
    fallbacks: FallbackMetrics,
    constants: Vec<(MathConstant, Au)>,
    characters: HashMap<char, u32>,
    glyphs: HashMap<u32, GlyphData>,
    variants: HashMap<(u32, u8), Vec<GlyphVariant>>,
    assemblies: HashMap<(u32, u8), GlyphAssembly>,
    min_connector_overlap: Au,
    next_glyph: u32,
}

impl Default for TestFont {
    fn default() -> Self {
        Self::new()
    }
}

impl TestFont {
    pub fn new() -> Self {
        Self {
            fallbacks: FallbackMetrics {
                font_size: px(20.0),
                default_rule_thickness: px(1.0),
                x_height: px(10.0),
                subscript_offset: px(4.0),
                superscript_offset: px(4.0),
            },
            constants: Vec::new(),
            characters: HashMap::new(),
            glyphs: HashMap::new(),
            variants: HashMap::new(),
            assemblies: HashMap::new(),
            min_connector_overlap: px(1.0),
            next_glyph: 1,
        }
    }

    pub fn add_glyph(&mut self, character: char, data: GlyphData) -> Glyph {
        let id = self.next_glyph;
        self.next_glyph += 1;
        self.characters.insert(character, id);
        self.glyphs.insert(id, data);
        Glyph::new(id)
    }

    pub fn add_plain_glyph(&mut self, character: char, advance: f32, height: f32) -> Glyph {
        self.add_glyph(
            character,
            GlyphData {
                advance: px(advance),
                ascent: px(height),
                descent: Au(0),
                italic_correction: Au(0),
            },
        )
    }

    pub fn glyph_data(&mut self, glyph: Glyph, data: GlyphData) {
        self.glyphs.insert(glyph.index(), data);
    }

    pub fn add_variant(&mut self, glyph: Glyph, axis: Axis, variant: GlyphVariant) {
        self.variants
            .entry((glyph.index(), axis_key(axis)))
            .or_default()
            .push(variant);
    }

    pub fn set_assembly(&mut self, glyph: Glyph, axis: Axis, assembly: GlyphAssembly) {
        self.assemblies
            .insert((glyph.index(), axis_key(axis)), assembly);
    }

    pub fn set_constant(&mut self, constant: MathConstant, value: Au) {
        if let Some(existing) = self
            .constants
            .iter_mut()
            .find(|(candidate, _)| *candidate == constant)
        {
            existing.1 = value;
        } else {
            self.constants.push((constant, value));
        }
    }

    pub fn set_min_connector_overlap(&mut self, overlap: Au) {
        self.min_connector_overlap = overlap;
    }

    fn data(&self, glyph: Glyph) -> GlyphData {
        let data = self.glyphs.get(&glyph.index()).expect("unknown glyph");
        GlyphData {
            advance: data.advance,
            ascent: data.ascent,
            descent: data.descent,
            italic_correction: data.italic_correction,
        }
    }
}

fn axis_key(axis: Axis) -> u8 {
    match axis {
        Axis::Block => 0,
        Axis::Inline => 1,
    }
}

impl MathFont for TestFont {
    fn fallbacks(&self) -> FallbackMetrics {
        self.fallbacks
    }

    fn constant(&self, constant: MathConstant) -> Option<Au> {
        self.constants
            .iter()
            .find(|(candidate, _)| *candidate == constant)
            .map(|(_, value)| *value)
    }

    fn glyph(&self, character: char) -> Option<Glyph> {
        self.characters.get(&character).map(|&id| Glyph::new(id))
    }

    fn advance(&self, glyph: Glyph) -> Au {
        self.data(glyph).advance
    }

    fn ink_bounds(&self, glyph: Glyph) -> InkBounds {
        let data = self.data(glyph);
        InkBounds {
            ascent: data.ascent,
            descent: data.descent,
        }
    }

    fn italic_correction(&self, glyph: Glyph) -> Au {
        self.data(glyph).italic_correction
    }

    fn variants(&self, glyph: Glyph, axis: Axis) -> Vec<GlyphVariant> {
        self.variants
            .get(&(glyph.index(), axis_key(axis)))
            .cloned()
            .unwrap_or_default()
    }

    fn assembly(&self, glyph: Glyph, axis: Axis) -> Option<GlyphAssembly> {
        self.assemblies
            .get(&(glyph.index(), axis_key(axis)))
            .cloned()
    }

    fn min_connector_overlap(&self) -> Au {
        self.min_connector_overlap
    }
}

pub struct FixedLayouts {
    pub layouts: Vec<MathLayout>,
    pub calls: RefCell<Vec<(usize, Option<StretchTarget>)>>,
}

impl FixedLayouts {
    pub fn new(layouts: Vec<MathLayout>) -> Self {
        Self {
            layouts,
            calls: RefCell::new(Vec::new()),
        }
    }
}

impl ChildLayout for FixedLayouts {
    fn layout_child(&self, index: usize, stretch: Option<StretchTarget>) -> MathLayout {
        self.calls.borrow_mut().push((index, stretch));
        self.layouts
            .get(index)
            .unwrap_or_else(|| panic!("no layout for child {index}"))
            .clone()
    }
}

impl TokenShaper for FixedLayouts {
    fn shape_token(&self, index: usize, _text: &str, stretch: Option<StretchTarget>) -> MathLayout {
        self.calls.borrow_mut().push((index, stretch));
        self.layouts
            .get(index)
            .unwrap_or_else(|| panic!("no layout for token {index}"))
            .clone()
    }
}
