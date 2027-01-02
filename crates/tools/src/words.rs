//! What agents are told about dawai and its tools, and whether what they pass fits that. Both come from tools.json, so
//! what's described is what's checked.
use crate::Refusal;
use serde_json::{Map, Value};
use std::sync::LazyLock;

static WORDS: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("tools.json")).expect("a test reads it"));

pub fn introduction() -> &'static str {
    WORDS["instructions"].as_str().expect("a test reads it")
}

/// What a tool no longer takes, and an agent may still send: it's as if it weren't there. `anyway` opened a song although others
/// were here, and nobody is asked about that any more (#2366).
const NOT_ANY_MORE: [(&str, &str); 1] = [("project", "anyway")];

/// Every tool with its description and fields, as the protocol wants them.
pub fn tools() -> &'static Value {
    &WORDS["tools"]
}

/// Whether these are fields the tool has, of the right type, with none missing that it needs. Some apps send `null` for
/// what they leave out, so those are taken away.
pub fn check(tool: &str, fields: &mut Map<String, Value>) -> Result<(), Refusal> {
    fields.retain(|name, _| !NOT_ANY_MORE.contains(&(tool, name.as_str())));
    let tools = tools().as_array().expect("a test reads it");
    let words = tools.iter().find(|words| words["name"] == tool);
    object(
        &words.expect("every tool has words")["inputSchema"],
        fields,
        tool,
    )
}

/// `at` is what it's called in a refusal, such as `edit` or `steps[2]`.
fn object(words: &Value, fields: &mut Map<String, Value>, at: &str) -> Result<(), Refusal> {
    let none = Map::new();
    let known = words["properties"].as_object().unwrap_or(&none);
    let list = || match known
        .keys()
        .map(|name| format!("`{name}`"))
        .collect::<Vec<_>>()
    {
        names if names.is_empty() => format!("`{at}` takes no fields"),
        names => format!("`{at}` takes {}", names.join(", ")),
    };
    if words["additionalProperties"] == false
        && let Some(name) = fields.keys().find(|name| !known.contains_key(*name))
    {
        let name = short(name);
        return Err(Refusal::new(
            format!("`{at}` has no field {name:?}"),
            list(),
        ));
    }
    let needed = words["required"].as_array().into_iter().flatten();
    let needed: Vec<_> = needed.filter_map(Value::as_str).collect();
    fields.retain(|name, value| !value.is_null() || needed.contains(&name.as_str()));
    for name in needed {
        // Whoever works out who's asking has better words for a missing name.
        if !fields.contains_key(name) && name != "me" {
            let what = known[name]["description"]
                .as_str()
                .unwrap_or("what it's for");
            let fix = format!("Pass `{name}`: {}", what.trim_end_matches('.'));
            return Err(Refusal::new(format!("`{at}` needs `{name}`"), fix));
        }
    }
    for (name, value) in fields {
        if let Some(words) = known.get(name) {
            fits(words, value, name)?;
        }
    }
    Ok(())
}

fn fits(words: &Value, value: &mut Value, at: &str) -> Result<(), Refusal> {
    let wrong = |is: &str| {
        Err(Refusal::new(
            format!("`{at}` isn't {is}"),
            format!("Pass {is} for `{at}`"),
        ))
    };
    match words["type"].as_str() {
        Some("string") if !value.is_string() => wrong("text"),
        Some("number") if !value.is_number() => wrong("a number"),
        Some("integer") if !value.is_i64() => wrong("a whole number"),
        Some("boolean") if !value.is_boolean() => wrong("true or false"),
        Some("array") => {
            let Some(all) = value.as_array_mut() else {
                return wrong("a list");
            };
            for (i, value) in all.iter_mut().enumerate() {
                fits(&words["items"], value, &format!("{at}[{i}]"))?;
            }
            Ok(())
        }
        Some("object") => match value.as_object_mut() {
            Some(fields) => object(words, fields, at),
            None => wrong("an object"),
        },
        _ => match words["enum"].as_array() {
            Some(choices) if !choices.contains(&*value) => {
                let choices: Vec<_> = choices.iter().map(Value::to_string).collect();
                let fix = format!("Pass one of {}", choices.join(", "));
                Err(Refusal::new(
                    format!("`{at}` can't be {}", short(&value.to_string())),
                    fix,
                ))
            }
            _ => Ok(()),
        },
    }
}

/// What an agent passed, for in a refusal. It can be of any length.
fn short(text: &str) -> String {
    let mut short: String = text.chars().take(40).collect();
    if short.len() < text.len() {
        short.push('…');
    }
    short
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TOOLS;
    use serde_json::json;

    /// Four letters to a token.
    const MOST: usize = 3_500 * 4;
    /// Claude Code cuts off the rest of an introduction or of a tool's description.
    const LOADED: usize = 4_096;

    #[test]
    fn every_tool_has_words_and_they_stay_short() {
        let names: Vec<_> = tools()
            .as_array()
            .unwrap()
            .iter()
            .map(|tool| tool["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, TOOLS.map(|(name, _)| name));
        let over = |what: &str, long: usize, limit: usize| {
            assert!(
                long < limit,
                "{what} is {} characters over {limit}",
                long + 1 - limit
            );
        };
        let introduction = introduction().chars().count();
        over("the introduction", introduction, LOADED);
        let all = tools().to_string().chars().count() + introduction;
        over("all the words together", all, MOST);
        for tool in tools().as_array().unwrap() {
            let fields = &tool["inputSchema"];
            assert_eq!(fields["additionalProperties"], false, "{tool}");
            let long = tool["description"].as_str().unwrap().chars().count();
            over(&format!("{}'s description", tool["name"]), long, LOADED);
            assert_eq!(fields["properties"]["me"]["type"], "string", "{tool}");
        }
    }

    /// What agents got wrong by not being told (#2183, #2126, #2156).
    #[test]
    fn the_words_say_what_agents_stumbled_on() {
        let says = |name: &str, words: &str| {
            let mut all = tools().as_array().unwrap().iter();
            let tool = all.find(|tool| tool["name"] == name).unwrap();
            let long = tool["description"].as_str().unwrap();
            assert!(long.contains(words), "{long}");
        };
        says("edit", "Must be the first step\n");
        let loops = r#"Also "off", "on" again and "remove"."#;
        says("cue", loops);
        let mut pages = crate::help::pages();
        let sections = pages.find(|page| page.name == "add section").unwrap();
        let taken = r#"It can't be called "Main": that's the final mix."#;
        assert!(sections.text.contains(taken), "{}", sections.text);
    }

    fn refused(mut fields: Value) -> String {
        let words = json!({"type": "object", "additionalProperties": false, "required": ["say"], "properties": {
            "say": {"type": "string", "description": "Why you do this."},
            "bars": {"type": "integer"},
            "loud": {"type": "number"},
            "now": {"type": "boolean"},
            "when": {"type": "string", "enum": ["now", "bar"]},
            "steps": {"type": "array", "items": {
                "type": "object", "additionalProperties": false, "properties": {"add": {"type": "string"}}}},
        }});
        match object(&words, fields.as_object_mut().unwrap(), "edit") {
            Ok(()) => "fits".into(),
            Err(refusal) => refusal.to_string(),
        }
    }

    #[test]
    fn what_doesnt_fit_is_refused_with_what_does() {
        let all = json!({"say": "a", "bars": 2, "loud": 1, "now": true, "when": "bar", "steps": [{"add": "x"}, {}]});
        assert_eq!(refused(all), "fits");
        let mut left_out = json!({"me": null}).as_object().unwrap().clone();
        assert_eq!(check("look", &mut left_out), Ok(()));
        assert!(left_out.is_empty());
        for anyway in [json!(true), json!(false), json!("yes")] {
            let fields = json!({"do": "open", "name": "Rain", "anyway": anyway});
            let mut fields = fields.as_object().unwrap().clone();
            assert_eq!(check("project", &mut fields), Ok(()));
            assert!(!fields.contains_key("anyway"));
        }
        for (fields, says) in [
            (
                json!({"say": "a", "sya": 1}),
                "`edit` has no field \"sya\". `edit` takes `bars`, `loud`, `now`, `say`, `steps`, `when`.",
            ),
            (
                json!({}),
                "`edit` needs `say`. Pass `say`: Why you do this.",
            ),
            (json!({"say": 1}), "`say` isn't text. Pass text for `say`."),
            (
                json!({"say": null}),
                "`say` isn't text. Pass text for `say`.",
            ),
            (
                json!({"say": "a", "bars": 1.5}),
                "`bars` isn't a whole number. Pass a whole number for `bars`.",
            ),
            (
                json!({"say": "a", "loud": "1"}),
                "`loud` isn't a number. Pass a number for `loud`.",
            ),
            (
                json!({"say": "a", "now": 1}),
                "`now` isn't true or false. Pass true or false for `now`.",
            ),
            (
                json!({"say": "a", "when": "bra"}),
                "`when` can't be \"bra\". Pass one of \"now\", \"bar\".",
            ),
            (
                json!({"say": "a", "steps": {}}),
                "`steps` isn't a list. Pass a list for `steps`.",
            ),
            (
                json!({"say": "a", "steps": [{}, 1]}),
                "`steps[1]` isn't an object. Pass an object for `steps[1]`.",
            ),
            (
                json!({"say": "a", "steps": [{"ad": 1}]}),
                "`steps[0]` has no field \"ad\". `steps[0]` takes `add`.",
            ),
        ] {
            assert_eq!(refused(fields), says);
        }
    }
}
