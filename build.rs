//! Generates the operator dictionary into `OUT_DIR`.
//!
//! `data/operator-dictionary.json` is written by `data/update-operator-dictionary.py`, which merges the
//! WPT table with the `fence` and `separator` flags that only the MathML Core table has.
//! <https://w3c.github.io/mathml-core/#operator-dictionary>

use std::collections::BTreeMap;
use std::env;
use std::fmt::Write;
use std::fs;
use std::path::PathBuf;

const FORMS: [&str; 3] = ["prefix", "infix", "postfix"];
const DEFAULT_SPACING: i64 = 5;

fn main() {
    println!("cargo:rerun-if-changed=data/operator-dictionary.json");

    let json = fs::read_to_string("data/operator-dictionary.json").unwrap();
    let json: serde_json::Value = serde_json::from_str(&json).unwrap();
    let dictionary = json["dictionary"].as_object().unwrap();

    let mut forms: BTreeMap<String, [Option<String>; 3]> = BTreeMap::new();
    for (key, value) in dictionary {
        let Some((text, form)) = key.rsplit_once(' ') else {
            continue;
        };
        let Some(form) = FORMS.iter().position(|candidate| *candidate == form) else {
            continue;
        };
        forms.entry(text.to_owned()).or_default()[form] = Some(properties(value));
    }

    let mut map = phf_codegen::Map::new();
    for (text, forms) in &forms {
        let forms: Vec<String> = forms
            .iter()
            .map(|form| match form {
                Some(properties) => format!("Some({properties})"),
                None => "None".to_owned(),
            })
            .collect();
        map.entry(
            text.as_str(),
            format!(
                "Forms {{ prefix: {}, infix: {}, postfix: {} }}",
                forms[0], forms[1], forms[2]
            ),
        );
    }

    let mut source = String::from(
        "use crate::dictionary::{Axis, Forms, OperatorProperties};\n\n\
         pub static DICTIONARY: phf::Map<&'static str, Forms> = ",
    );
    write!(source, "{}", map.build()).unwrap();
    source.push_str(";\n");

    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("dictionary_table.rs");
    fs::write(out, source).unwrap();
}

fn space(eighteenths: i64) -> String {
    if eighteenths == 0 {
        "0.0".to_owned()
    } else {
        format!("{eighteenths}.0 / 18.0")
    }
}

fn properties(value: &serde_json::Value) -> String {
    let flag = |name: &str| {
        value
            .get(name)
            .and_then(|value| value.as_bool())
            .unwrap_or(false)
    };
    let size = |name: &str| {
        value
            .get(name)
            .and_then(|value| value.as_i64())
            .unwrap_or(DEFAULT_SPACING)
    };
    let axis = if flag("horizontal") {
        "Inline"
    } else {
        "Block"
    };
    format!(
        "OperatorProperties {{ left_space: {}, right_space: {}, stretch_axis: Axis::{axis}, \
         stretchy: {}, symmetric: {}, fence: {}, separator: {}, large_op: {}, movable_limits: {} }}",
        space(size("lspace")),
        space(size("rspace")),
        flag("stretchy"),
        flag("symmetric"),
        flag("fence"),
        flag("separator"),
        flag("largeop"),
        flag("movablelimits"),
    )
}
