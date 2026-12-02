//! Understanding meals with a language model on this computer: Ollama (`/api/chat`) or
//! any OpenAI-compatible server such as llama.cpp's (`/v1/chat/completions`). The model
//! answers in JSON (a schema is asked for): the dish, if it's one, and each ingredient with
//! grams and, for foods the database doesn't have, its nutrition per 100 g.

use std::time::Duration;

use serde_json::{Value, json};

use crate::foods::{Food, Per100};
use crate::parse::{Item, Understood};

/// POSTs JSON, reads JSON.
fn post(url: &str, body: &Value, timeout: u64) -> Result<Value, String> {
    let text = agent(timeout)
        .post(url)
        .header("Content-Type", "application/json")
        .send(body.to_string())
        .map_err(|e| format!("The model server didn't answer: {e}"))?
        .body_mut()
        .read_to_string()
        .map_err(|e| e.to_string())?;
    serde_json::from_str(&text)
        .map_err(|e| format!("The model server sent something unexpected: {e}"))
}

fn get(url: &str, timeout: u64) -> Result<Value, String> {
    let text = agent(timeout)
        .get(url)
        .call()
        .map_err(|e| format!("No answer from {url}: {e}"))?
        .body_mut()
        .read_to_string()
        .map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

fn agent(timeout: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(timeout)))
        .build()
        .into()
}

const PROMPT: &str = "You are a nutrition assistant. The user describes what they ate. Answer in JSON only: \
{\"dish\": the name of the dish if it is a known recipe, else \"\", \"items\": [{\"food\": a plain food name, \
\"grams\": a realistic weight, \"kcal\": per 100 g, \"protein\": g per 100 g, \"carbs\": g per 100 g, \"fat\": g per 100 g, \
\"fiber\": g per 100 g, \"sugar\": g per 100 g, \"gi\": glycemic index or 0}]}. Split dishes into their ingredients. \
Use typical portion sizes when no amount is given.";

fn schema() -> Value {
    let n = json!({ "type": "number" });
    json!({
        "type": "object",
        "properties": {
            "dish": { "type": "string" },
            "items": { "type": "array", "items": { "type": "object",
                "properties": { "food": { "type": "string" }, "grams": n, "kcal": n, "protein": n, "carbs": n, "fat": n, "fiber": n, "sugar": n, "gi": n },
                "required": ["food", "grams", "kcal", "protein", "carbs", "fat"] } }
        },
        "required": ["dish", "items"]
    })
}

/// Whether `url` is an Ollama server (else OpenAI-compatible).
fn is_ollama(url: &str) -> bool {
    url.contains(":11434") || url.trim_end_matches('/').ends_with("/api")
}

/// Asks the model about `text`. Foods it names that the database has keep the database's
/// values; others take the model's.
pub fn understand(url: &str, model: &str, text: &str, all: &[Food]) -> Result<Understood, String> {
    let base = url
        .trim_end_matches('/')
        .trim_end_matches("/api")
        .trim_end_matches("/v1")
        .to_owned();
    let messages =
        json!([{ "role": "system", "content": PROMPT }, { "role": "user", "content": text }]);
    let answer: String = if is_ollama(url) {
        let body = json!({ "model": model, "messages": messages, "stream": false, "format": schema(), "options": { "temperature": 0 } });
        let v = post(&format!("{base}/api/chat"), &body, 120)?;
        v["message"]["content"].as_str().unwrap_or("").to_owned()
    } else {
        let body = json!({ "model": model, "messages": messages, "temperature": 0,
                           "response_format": { "type": "json_schema", "json_schema": { "name": "meal", "schema": schema() } } });
        let v = post(&format!("{base}/v1/chat/completions"), &body, 120)?;
        v["choices"][0]["message"]["content"]
            .as_str()
            .unwrap_or("")
            .to_owned()
    };
    from_answer(&answer, all)
}

/// The model's JSON as items.
pub fn from_answer(answer: &str, all: &[Food]) -> Result<Understood, String> {
    let start = answer.find('{').ok_or("The model didn't answer in JSON.")?;
    let v: Value =
        serde_json::from_str(&answer[start..answer.rfind('}').map_or(answer.len(), |e| e + 1)])
            .map_err(|e| format!("The model's answer wasn't valid JSON: {e}"))?;
    let num = |x: &Value, k: &str| x[k].as_f64().unwrap_or(0.0).max(0.0);
    let mut out = Understood {
        recipe: v["dish"]
            .as_str()
            .filter(|d| !d.trim().is_empty())
            .map(str::to_owned),
        ..Understood::default()
    };
    for it in v["items"].as_array().into_iter().flatten() {
        let Some(name) = it["food"].as_str().filter(|n| !n.trim().is_empty()) else {
            continue;
        };
        let grams = num(it, "grams").clamp(1.0, 2000.0);
        let food = crate::foods::find(all, name)
            .cloned()
            .unwrap_or_else(|| Food {
                name: capitalise(name),
                aliases: Vec::new(),
                n: Per100 {
                    kcal: num(it, "kcal").min(900.0),
                    protein: num(it, "protein").min(100.0),
                    carbs: num(it, "carbs").min(100.0),
                    fat: num(it, "fat").min(100.0),
                    fiber: num(it, "fiber").min(100.0),
                    sugar: num(it, "sugar").min(100.0),
                    gi: num(it, "gi").min(110.0),
                    ..Per100::default()
                },
                piece: 0.0,
                slice: 0.0,
                cup: 0.0,
            });
        out.items.push(Item {
            name: food.name.clone(),
            amount: grams.round(),
            unit: 0,
            food: Some(food),
        });
    }
    if out.items.is_empty() {
        return Err("The model didn't find any food in that.".into());
    }
    Ok(out)
}

fn capitalise(s: &str) -> String {
    let s = s.trim();
    let mut c = s.chars();
    c.next().map_or_else(String::new, |f| {
        f.to_uppercase().collect::<String>() + c.as_str()
    })
}

/// Says whether the server answers and has the model: for Settings' Test.
pub fn test(url: &str, model: &str) -> Result<String, String> {
    let base = url
        .trim_end_matches('/')
        .trim_end_matches("/api")
        .trim_end_matches("/v1")
        .to_owned();
    let names: Vec<String> = if is_ollama(url) {
        let v = get(&format!("{base}/api/tags"), 5)?;
        v["models"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|m| m["name"].as_str().map(str::to_owned))
            .collect()
    } else {
        let v = get(&format!("{base}/v1/models"), 5)?;
        v["data"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|m| m["id"].as_str().map(str::to_owned))
            .collect()
    };
    if names
        .iter()
        .any(|n| n == model || n.split(':').next() == Some(model))
        || (!is_ollama(url) && !names.is_empty())
    {
        Ok(format!(
            "Connected: {model} is there ({} model{} in all).",
            names.len(),
            if names.len() == 1 { "" } else { "s" }
        ))
    } else if names.is_empty() {
        Err("Connected, but there are no models. With Ollama: ollama pull llama3.2".into())
    } else {
        Err(format!(
            "Connected, but there's no {model}. There are: {}.",
            names.join(", ")
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_models_answer() {
        let foods = crate::foods::all();
        let a = r#"Here: {"dish": "Shakshuka", "items": [{"food": "egg", "grams": 100, "kcal": 143, "protein": 12, "carbs": 1, "fat": 9},
                   {"food": "shakshuka sauce", "grams": 200, "kcal": 60, "protein": 2, "carbs": 8, "fat": 2, "fiber": 2, "sugar": 5, "gi": 20}]}"#;
        let u = from_answer(a, &foods).unwrap();
        assert_eq!(u.recipe.as_deref(), Some("Shakshuka"));
        assert_eq!(u.items[0].name, "Egg"); // the database's
        assert_eq!(u.items[1].name, "Shakshuka sauce");
        assert_eq!(u.items[1].food.as_ref().unwrap().n.kcal, 60.0);
        assert!(from_answer("no", &foods).is_err());
        assert!(from_answer(r#"{"dish":"","items":[]}"#, &foods).is_err());
        assert!(is_ollama("http://127.0.0.1:11434"));
        assert!(!is_ollama("http://127.0.0.1:8080/v1"));
    }
}
