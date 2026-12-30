//! The coded values of a data dictionary's columns, shared by `viz` & `writestat`.

use std::collections::HashSet;

use indexmap::IndexMap;
use serde_json::Value;

/// A property & the local definitions (`#/$defs/...`) its `$ref`s lead to.
pub fn definitions<'a>(doc: &'a Value, prop: &'a Value) -> Vec<&'a Value> {
    let mut defs = vec![prop];
    while let Some(target) = defs
        .last()
        .and_then(|def| def["$ref"].as_str()?.strip_prefix('#'))
        .and_then(|pointer| doc.pointer(pointer))
        && !defs.iter().any(|def| std::ptr::eq(*def, target))
    {
        defs.push(target);
    }
    defs
}

/// The `oneOf` & `anyOf` branches of `defs`.
pub fn branches<'a>(defs: &[&'a Value]) -> impl Iterator<Item = &'a Value> {
    defs.iter()
        .flat_map(|def| [&def["oneOf"], &def["anyOf"]])
        .filter_map(Value::as_array)
        .flatten()
}

/// The codes `prop` allows, null aside, each with its label if it has one.
///
/// Labels come from `x-qsv.value_labels`, or without it, from the `title`s of
/// one-code branches. Codes without a label come from `const`s & `enum`s.
pub fn coded_values(doc: &Value, prop: &Value) -> Vec<(Value, Option<String>)> {
    let mut listed = IndexMap::new();
    add_listed(doc, prop, &mut HashSet::new(), &mut listed);
    let defs = definitions(doc, prop);
    // a property's own list narrows the shared one it refers to
    if let Some(allowed) = defs.iter().find_map(|def| own_codes(def)) {
        let allowed: HashSet<String> = allowed.iter().map(key).collect();
        listed.retain(|key, _| allowed.contains(key));
    }

    let Some(labels) = defs
        .iter()
        .find_map(|def| def["x-qsv"]["value_labels"].as_array())
    else {
        return listed.into_values().collect();
    };
    let mut codes: Vec<(Value, Option<String>)> = labels
        .iter()
        .filter_map(|e| Some((e["value"].clone(), Some(e["label"].as_str()?.to_string()))))
        .collect();
    // readstat may have written labels for the codes, which `enum` then lists
    let flags = &doc["x-qsv"]["readstat_flags"];
    let decoded = flags["value_labels"] == true || flags["sentinels_as"] == "label";
    let known: HashSet<String> = codes
        .iter()
        .flat_map(|(code, label)| {
            let label = label.clone().filter(|_| decoded);
            [Some(key(code)), label.map(|l| key(&l.into()))]
        })
        .flatten()
        .collect();
    codes.extend(
        listed
            .into_iter()
            .filter(|(key, _)| !known.contains(key))
            .map(|(_, (code, _))| (code, None)),
    );
    codes
}

/// The codes `def` itself lists.
fn own_codes(def: &Value) -> Option<&[Value]> {
    def.get("const")
        .map(std::slice::from_ref)
        .or_else(|| def["enum"].as_array().map(Vec::as_slice))
}

/// 1 & 1.0 are the same code, "1" is another.
fn key(code: &Value) -> String {
    match code.as_f64() {
        Some(n) if code.is_f64() => n.to_string(),
        _ => code.to_string(),
    }
}

/// `seen` holds the subschemas already added, as `$ref`s can form a cycle.
fn add_listed(
    doc: &Value,
    prop: &Value,
    seen: &mut HashSet<*const Value>,
    listed: &mut IndexMap<String, (Value, Option<String>)>,
) {
    fn add(
        listed: &mut IndexMap<String, (Value, Option<String>)>,
        code: &Value,
        label: Option<&str>,
    ) {
        if code.is_null() {
            return;
        }
        let label = label.map(str::trim).filter(|l| !l.is_empty());
        let entry = listed
            .entry(key(code))
            .or_insert_with(|| (code.clone(), None));
        if entry.1.is_none() {
            entry.1 = label.map(ToString::to_string);
        }
    }

    let mut defs = definitions(doc, prop);
    defs.retain(|def| seen.insert(std::ptr::from_ref(*def)));
    for def in &defs {
        for code in own_codes(def).into_iter().flatten() {
            add(listed, code, None);
        }
    }
    for branch in branches(&defs) {
        // OpenAPI 3.0 has no `const`, only an `enum` of one
        if let Some([code]) = own_codes(branch) {
            add(listed, code, branch["title"].as_str());
        } else {
            add_listed(doc, branch, seen, listed);
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::coded_values;

    /// `coded_values` as "code=label" or "code".
    fn codes(doc: &Value, prop: &str) -> Vec<String> {
        coded_values(doc, &doc["properties"][prop])
            .into_iter()
            .map(|(code, label)| label.map_or_else(|| code.to_string(), |l| format!("{code}={l}")))
            .collect()
    }

    #[test]
    fn coded_values_of_standard_schemas() {
        let doc = json!({
            "$defs": {
                "YesNo": {"oneOf": [{"const": 1, "title": "Yes"}, {"const": 2, "title": " No "}]},
                "Color": {"enum": ["red", "blue"]},
                "Loop": {"anyOf": [{"const": 1, "title": "One"}, {"$ref": "#/$defs/Loop"}]}
            },
            "properties": {
                "enum": {"enum": [2, 1, null, "1"]},
                "const": {"title": "The column", "const": 7},
                "one_of": {"oneOf": [
                    {"const": 1, "title": "Active"}, {"const": 1.0, "title": "Again"},
                    {"const": 3}, {"const": true, "title": ""}, {"const": null, "title": "None"},
                    {"type": "null"}
                ]},
                "nullable": {"anyOf": [{"$ref": "#/$defs/YesNo"}, {"type": "null"}]},
                "nullable_enum": {"anyOf": [{"$ref": "#/$defs/Color"}, {"type": "null"}]},
                "narrowed": {"$ref": "#/$defs/YesNo", "enum": [2]},
                "enum_of_one": {"oneOf": [
                    {"enum": [1], "title": "On"}, {"enum": [0], "title": "Off"},
                    {"enum": [5, 6], "title": "Reserved"}
                ]},
                "large": {"enum": [9_007_199_254_740_992_u64, 9_007_199_254_740_993_u64]},
                "loop": {"$ref": "#/$defs/Loop"},
                "free": {"type": "string"}
            }
        });
        for (prop, expected) in [
            ("enum", vec!["2", "1", "\"1\""]),
            ("const", vec!["7"]),
            ("one_of", vec!["1=Active", "3", "true"]),
            ("nullable", vec!["1=Yes", "2=No"]),
            ("nullable_enum", vec!["\"red\"", "\"blue\""]),
            ("narrowed", vec!["2=No"]),
            ("enum_of_one", vec!["1=On", "0=Off", "5", "6"]),
            ("large", vec!["9007199254740992", "9007199254740993"]),
            ("loop", vec!["1=One"]),
            ("free", vec![]),
        ] {
            assert_eq!(codes(&doc, prop), expected, "{prop}");
        }
    }

    #[test]
    fn coded_values_of_readstat_dictionaries() {
        let labels = json!([{"value": 1, "label": "Male"}, {"value": 2, "label": "Female"}]);
        let mut doc = json!({"properties": {
            "codes": {"enum": [1, 9, null], "x-qsv": {"value_labels": labels}},
            "labels": {"enum": ["Male", "Female", "9", null], "x-qsv": {"value_labels": labels}},
            "both": {"oneOf": [{"const": 1, "title": "Standard"}, {"const": 3, "title": "Third"}],
                     "x-qsv": {"value_labels": labels}}
        }});
        assert_eq!(codes(&doc, "codes"), ["1=Male", "2=Female", "9"]);
        assert_eq!(codes(&doc, "both"), ["1=Male", "2=Female", "3"]);
        // values of the data, unless readstat wrote them for the codes
        assert_eq!(
            codes(&doc, "labels"),
            ["1=Male", "2=Female", "\"Male\"", "\"Female\"", "\"9\""]
        );
        for flags in [
            json!({"value_labels": true}),
            json!({"sentinels_as": "label"}),
        ] {
            doc["x-qsv"] = json!({"readstat_flags": flags});
            assert_eq!(codes(&doc, "labels"), ["1=Male", "2=Female", "\"9\""]);
        }
    }

    // each definition refers to the next one twice
    #[test]
    fn coded_values_visit_shared_definitions_once() {
        let mut defs = serde_json::Map::new();
        for i in 0..60 {
            let next = json!({"$ref": format!("#/$defs/d{}", i + 1)});
            defs.insert(format!("d{i}"), json!({"anyOf": [next, next]}));
        }
        defs.insert("d60".into(), json!({"enum": [1]}));
        let doc = json!({"$defs": defs, "properties": {"x": {"$ref": "#/$defs/d0"}}});
        assert_eq!(codes(&doc, "x"), ["1"]);
    }
}
