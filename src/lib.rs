//! MathML Core layout algorithms.
//! Named after María Josefa Wonenburger.

pub mod dictionary;
pub mod element;
mod dictionary_table {
    include!(concat!(env!("OUT_DIR"), "/dictionary_table.rs"));
}
pub mod font;
pub mod geometry;
pub mod layout;
pub mod mathml_italics;
pub mod operator;
pub mod stretch;
pub mod style;
pub mod unicode;
