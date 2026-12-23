use schemars::{JsonSchema, generate::SchemaSettings};
use serde_json::{Map, Value, json};

use crate::{Error, Result};

/// JSON Schema for `T`, in the dialect Exa understands.
///
/// Exa accepts `$ref` but ignores what it points to, and then returns values
/// of the wrong shape, so every subschema is inlined. See [`adapt`] for the rest.
pub(crate) fn of<T: JsonSchema>() -> Value {
    let settings = SchemaSettings::draft07().with(|s| {
        s.inline_subschemas = true;
        s.meta_schema = None;
    });
    let mut schema = settings.into_generator().into_root_schema_for::<T>().into();
    adapt(&mut schema);
    schema
}

/// Rewrites what `schemars` emits for `Option` and for enums with documented
/// variants. Page summaries reject the first and come back empty for the second.
fn adapt(schema: &mut Value) {
    match schema {
        Value::Array(items) => items.iter_mut().for_each(adapt),
        Value::Object(map) => {
            for (key, value) in map.iter_mut() {
                // These hold plain data, not schemas.
                if !matches!(key.as_str(), "enum" | "const" | "default" | "examples") {
                    adapt(value);
                }
            }
            merge_variants(map);
            split_nullable(map);
        }
        _ => {}
    }
}

/// `oneOf: [{const: a}, {const: b}]` becomes `enum: [a, b]`, keeping the
/// variants' descriptions as text.
fn merge_variants(map: &mut Map<String, Value>) {
    let Some(Value::Array(variants)) = map.get("oneOf") else {
        return;
    };
    let mut values = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    for variant in variants {
        if variant["type"] != "string" {
            return;
        }
        if let Some(name) = variant["const"].as_str() {
            values.push(json!(name));
            if let Some(text) = variant["description"].as_str() {
                notes.push(format!("{name}: {text}"));
            }
        } else if let Some(names) = variant["enum"].as_array() {
            values.extend(names.iter().cloned());
        } else {
            return;
        }
    }
    map.remove("oneOf");
    map.insert("type".into(), json!("string"));
    map.insert("enum".into(), values.into());
    if let Some(text) = map.get("description").and_then(Value::as_str) {
        notes.insert(0, text.to_owned());
    }
    if !notes.is_empty() {
        map.insert("description".into(), notes.join("\n").into());
    }
}

/// `type: [t, "null"]` becomes `anyOf: [{type: t}, {type: "null"}]`.
fn split_nullable(map: &mut Map<String, Value>) {
    let Some(Value::Array(types)) = map.get("type") else {
        return;
    };
    let [kind, null] = types.as_slice() else {
        return;
    };
    if null != "null" {
        return;
    }
    let kind = kind.clone();
    let mut inner = std::mem::take(map);
    for key in ["title", "description", "default"] {
        if let Some(value) = inner.remove(key) {
            map.insert(key.into(), value);
        }
    }
    inner.insert("type".into(), kind);
    if let Some(Value::Array(values)) = inner.get_mut("enum") {
        values.retain(|v| !v.is_null());
    }
    map.insert("anyOf".into(), json!([inner, { "type": "null" }]));
}

/// Rejects schemas that still hold references, i.e. recursive types.
pub(crate) fn check(schema: &Value) -> Result<()> {
    if has_ref(schema) {
        return Err(Error::UnsupportedSchema(
            "Exa does not follow `$ref`, so recursive types cannot be used".into(),
        ));
    }
    Ok(())
}

fn has_ref(value: &Value) -> bool {
    match value {
        // A property may itself be named `$ref`; then its value is a schema, not a string.
        Value::Object(map) => {
            map.get("$ref").is_some_and(Value::is_string) || map.values().any(has_ref)
        }
        Value::Array(items) => items.iter().any(has_ref),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(JsonSchema)]
    #[allow(dead_code)]
    struct Sample {
        /// How many
        count: Option<bool>,
        nested: Option<Nested>,
        plain: Option<Plain>,
        documented: Option<Documented>,
    }

    #[derive(JsonSchema)]
    #[allow(dead_code)]
    struct Nested {
        r#type: String,
    }

    #[derive(JsonSchema)]
    #[allow(dead_code)]
    enum Plain {
        A,
        B,
    }

    #[derive(JsonSchema)]
    #[allow(dead_code)]
    enum Documented {
        /// First
        A,
        B,
    }

    #[test]
    fn options_and_enums_use_forms_exa_understands() {
        let none = json!({ "type": "null" });
        let properties = &of::<Sample>()["properties"];
        assert_eq!(
            properties["count"],
            json!({ "description": "How many", "anyOf": [{ "type": "boolean" }, none] })
        );
        let nested = &properties["nested"]["anyOf"];
        assert_eq!(nested[0]["type"], "object");
        assert_eq!(nested[0]["properties"]["type"], json!({ "type": "string" }));
        assert_eq!(nested[1], none);
        assert_eq!(
            properties["plain"]["anyOf"],
            json!([{ "type": "string", "enum": ["A", "B"] }, none])
        );
        let documented = &properties["documented"]["anyOf"][0];
        assert_eq!(documented["type"], "string");
        assert_eq!(documented["enum"].as_array().unwrap().len(), 2);
        assert_eq!(documented["description"], "A: First");
        assert!(!of::<Sample>().to_string().contains("oneOf"));
    }
}
