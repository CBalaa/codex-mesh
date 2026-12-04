//! Shared filters for native thread/list, using native data and request semantics.
use serde_json::Value;

pub fn event_thread(event: &Value) -> Option<&str> {
    event
        .pointer("/params/threadId")
        .and_then(Value::as_str)
        .or_else(|| event.pointer("/params/thread/id").and_then(Value::as_str))
}

pub fn public_node_event(event: &Value) -> bool {
    matches!(
        event["method"].as_str(),
        Some("deprecationNotice" | "mesh/resyncRequired")
    )
}

pub fn matches(thread: &Value, p: &Value) -> bool {
    for (parameter, field) in [("sectionId", "section"), ("projectId", "projectId")] {
        if let Some(requested) = p.get(parameter) {
            let actual = if field == "section" {
                &thread["section"]["id"]
            } else {
                &thread[field]
            };
            if requested != actual {
                return false;
            }
        }
    }
    if let Some(cwd) = p.get("cwd").filter(|v| !v.is_null()) {
        let matches = match cwd {
            Value::String(_) => cwd == &thread["cwd"],
            Value::Array(paths) => paths.contains(&thread["cwd"]),
            _ => false,
        };
        if !matches {
            return false;
        }
    }
    if p["includedThreadIds"]
        .as_array()
        .is_some_and(|ids| !ids.contains(&thread["id"]))
    {
        return false;
    }
    if p["excludedThreadIds"]
        .as_array()
        .is_some_and(|ids| ids.contains(&thread["id"]))
    {
        return false;
    }
    if p["modelProviders"].as_array().is_some_and(|providers| {
        !providers.is_empty() && !providers.contains(&thread["modelProvider"])
    }) {
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn native_pinned_and_unsectioned_queries_are_distinct() {
        let normal = json!({"id":"one","section":null,"projectId":null,"cwd":"/data/a"});
        let pinned =
            json!({"id":"two","section":{"id":"pinned"},"projectId":"project","cwd":"/data/b"});
        assert!(matches(&normal, &json!({})) && matches(&pinned, &json!({})));
        assert!(matches(&normal, &json!({"sectionId":null})));
        assert!(!matches(&pinned, &json!({"sectionId":null})));
        assert!(!matches(&normal, &json!({"sectionId":"pinned"})));
        assert!(matches(&pinned, &json!({"sectionId":"pinned"})));
        assert!(matches(
            &normal,
            &json!({"projectId":null,"cwd":["/data/a","/data/b"]})
        ));
        assert!(!matches(&normal, &json!({"projectId":"project"})));
        assert!(!matches(&normal, &json!({"excludedThreadIds":["one"]})));
    }

    #[test]
    fn both_native_event_identity_shapes_are_scoped() {
        assert_eq!(
            event_thread(&json!({"params":{"threadId":"direct"}})),
            Some("direct")
        );
        assert_eq!(
            event_thread(&json!({"params":{"thread":{"id":"nested"}}})),
            Some("nested")
        );
        assert!(!public_node_event(
            &json!({"method":"account/rateLimits/updated"})
        ));
        assert!(!public_node_event(
            &json!({"method":"item/commandExecution/requestApproval"})
        ));
    }
}
