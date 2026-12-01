use serde_json::{Map, Value, json};

use super::write;

fn streamed(json_mode: bool, head: &Value, key: &'static str, items: &[Value]) -> String {
    let mut out = Vec::new();
    let head = head.as_object().cloned().unwrap_or_else(Map::new);
    write(&mut out, json_mode, head, key, items.iter().cloned()).unwrap();
    String::from_utf8(out).unwrap()
}

fn whole(json_mode: bool, head: &Value, key: &str, items: &[Value]) -> String {
    let mut value = head.clone();
    value[key] = Value::Array(items.to_vec());
    if json_mode {
        value["schema_version"] = json!(1);
        format!("{value}\n")
    } else {
        format!("{}\n", serde_json::to_string_pretty(&value).unwrap())
    }
}

#[test]
fn prints_what_a_whole_value_prints() {
    let head = json!({"a": 1, "m": {"x": [1, 2]}, "z": "\"q\"\n"});
    let items = [json!({"b": [], "a": null}), json!([]), json!("é😀")];
    for key in ["0", "b", "m0", "zz"] {
        for json_mode in [false, true] {
            for items in [&items[..], &[]] {
                assert_eq!(
                    streamed(json_mode, &head, key, items),
                    whole(json_mode, &head, key, items),
                    "key {key}, json {json_mode}, {} items",
                    items.len()
                );
            }
        }
    }
    assert_eq!(
        streamed(true, &json!({}), "k", &[]),
        whole(true, &json!({}), "k", &[])
    );
}
