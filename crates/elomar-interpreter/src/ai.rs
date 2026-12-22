//! Running `ai.infer<T>(...)`: converting values to and from JSON and
//! turning provider failures into `Err(AIError)` values (spec §13.3).

use std::collections::HashMap;
use std::rc::Rc;

use elomar_ai_core::{AiError, AiRequest, AiRuntime, Schema};
use elomar_ast::{TypeExpr, TypeExprKind};
use serde_json::{Map, Number, Value as Json};

use crate::Value;

/// A pending `ai.infer` call, created when the call is evaluated and run
/// when it is awaited.
#[derive(Debug, Clone)]
pub struct InferCall {
    pub schema: Schema,
    pub model: String,
    pub instructions: String,
    pub input: Value,
    pub timeout_ms: Option<i64>,
    /// Where the answer's type has `where` clauses (since 2.2).
    pub shape: Option<elomar_ast::Shape>,
}

/// A pending `ai.stream` call: the request (for a `String` answer) and
/// the function that gets each piece.
#[derive(Debug, Clone)]
pub struct StreamCall {
    pub infer: InferCall,
    pub on_text: Rc<crate::value::Function>,
}

/// One tool of an `ai.run` call.
#[derive(Debug, Clone)]
pub struct RunTool {
    /// The name the model sees (the function's own name).
    pub name: String,
    /// The function to call (with its module prefix).
    pub fn_name: String,
    /// Parameters in declaration order.
    pub params: Vec<(String, Schema)>,
    /// `None` for a function that returns nothing.
    pub ret: Option<Schema>,
}

/// A pending `ai.run` or `agent.run` call.
#[derive(Debug, Clone)]
pub struct RunCall {
    pub infer: InferCall,
    pub tools: Vec<RunTool>,
    pub max_steps: i64,
    /// MCP servers whose tools the model may use (`agent.run`).
    pub servers: Vec<String>,
    /// Tools that need `approve`; `None` means all of them.
    pub require_approval: Option<Vec<String>>,
    pub approve: Option<Rc<crate::value::Function>>,
    pub on_step: Option<Rc<crate::value::Function>>,
}

impl InferCall {
    pub(crate) fn request(&self, ai: &AiRuntime) -> AiRequest {
        AiRequest {
            model: self.model.clone(),
            instructions: self.instructions.clone(),
            input: to_json(&self.input),
            schema: self.schema.clone(),
            timeout_ms: self
                .timeout_ms
                .map_or_else(|| ai.default_timeout_ms(), |ms| ms.max(0) as u64),
        }
    }
}

/// The checker has already expanded aliases, so this is purely structural;
/// a remaining name is an enum of plain variants.
pub(crate) fn schema_of(t: &TypeExpr, unit_enums: &HashMap<String, Vec<String>>) -> Schema {
    match &t.kind {
        TypeExprKind::Fn { .. } | TypeExprKind::Tuple(_) => {
            unreachable!("checker rejects functions and tuples in AI answers")
        }
        TypeExprKind::Record(fields) => Schema::Record(
            fields
                .iter()
                .map(|(n, t)| (n.name.clone(), schema_of(t, unit_enums)))
                .collect(),
        ),
        TypeExprKind::Named { name, args } => match name.name.as_str() {
            "String" => Schema::String,
            "Int" => Schema::Int,
            "Float" => Schema::Float,
            "Bool" => Schema::Bool,
            "List" => Schema::List(Box::new(schema_of(&args[0], unit_enums))),
            "Option" => Schema::Option(Box::new(schema_of(&args[0], unit_enums))),
            // Keys are always strings here (checked).
            "Map" => Schema::Map(Box::new(schema_of(&args[1], unit_enums))),
            other => match unit_enums.get(other) {
                Some(variants) => Schema::Enum {
                    name: other.to_string(),
                    variants: variants.clone(),
                },
                None => unreachable!("checker allows only JSON data types, got `{other}`"),
            },
        },
    }
}

/// Performs the call. Never fails at the interpreter level: every problem
/// becomes an `Err(AIError)` value the program can `match` on.
pub(crate) fn run_infer(ai: &mut AiRuntime, call: &InferCall) -> Value {
    let request = call.request(ai);
    infer_result(call, ai.infer(&request))
}

/// `ai.embed`: `Ok` with the vector, or `Err(AIError)`.
pub(crate) fn run_embed(
    ai: &mut AiRuntime,
    model: String,
    text: String,
    timeout_ms: Option<i64>,
) -> Value {
    let request = embed_request(ai, &model, &text, timeout_ms);
    embed_result(ai.embed(&request))
}

/// `ai.search`: the texts with their similarity to `query`, most similar
/// first (equal scores keep the order of `texts`). The query and the texts
/// are embedded together, as by `await all`; the first error is the result.
pub(crate) fn run_search(
    ai: &mut AiRuntime,
    model: &str,
    query: &str,
    texts: &[String],
    timeout_ms: Option<i64>,
) -> Value {
    if texts.is_empty() {
        return Value::Result(Ok(Rc::new(Value::list(Vec::new()))));
    }
    let requests: Vec<AiRequest> = std::iter::once(query)
        .chain(texts.iter().map(String::as_str))
        .map(|t| embed_request(ai, model, t, timeout_ms))
        .collect();
    let mut vectors = Vec::with_capacity(requests.len());
    for answer in ai.embed_all(&requests) {
        match answer {
            Ok(v) => vectors.push(v),
            Err(e) => return Value::Result(Err(Rc::new(ai_error_value(&e)))),
        }
    }
    let q = &vectors[0];
    let mut hits: Vec<(f64, &String)> = texts
        .iter()
        .zip(&vectors[1..])
        .map(|(t, v)| (cosine(q, v), t))
        .collect();
    hits.sort_by(|a, b| b.0.total_cmp(&a.0));
    let hits = hits
        .into_iter()
        .map(|(score, text)| {
            Value::Record(Rc::new(vec![
                (Rc::from("text"), Value::Str(Rc::new(text.clone()))),
                (Rc::from("score"), Value::Float(score)),
            ]))
        })
        .collect();
    Value::Result(Ok(Rc::new(Value::list(hits))))
}

/// The request of an `ai.embed(model, text[, timeout])` call.
pub(crate) fn embed_request(
    ai: &AiRuntime,
    model: &str,
    text: &str,
    timeout_ms: Option<i64>,
) -> AiRequest {
    AiRequest {
        model: model.to_string(),
        instructions: String::new(),
        input: Json::String(text.to_string()),
        schema: Schema::List(Box::new(Schema::Float)),
        timeout_ms: timeout_ms.map_or_else(|| ai.default_timeout_ms(), |ms| ms.max(0) as u64),
    }
}

/// `Ok` with the vector, or `Err(AIError)`.
pub(crate) fn embed_result(answer: Result<Vec<f64>, AiError>) -> Value {
    match answer {
        Ok(v) => Value::Result(Ok(Rc::new(Value::list(
            v.into_iter().map(Value::Float).collect(),
        )))),
        Err(e) => Value::Result(Err(Rc::new(ai_error_value(&e)))),
    }
}

/// `ai.similarity(a, b)`: the cosine of the angle between two vectors,
/// from -1 (opposite) to 1 (the same direction); 0 when either is all
/// zeros. Lists of different lengths are compared on the shorter length.
pub(crate) fn similarity(args: &[Value]) -> f64 {
    let floats = |v: Option<&Value>| -> Vec<f64> {
        match v {
            Some(Value::List(xs)) => xs.iter().filter_map(Value::as_f64).collect(),
            _ => Vec::new(),
        }
    };
    cosine(&floats(args.first()), &floats(args.get(1)))
}

fn cosine(a: &[f64], b: &[f64]) -> f64 {
    let dot: f64 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let n = a.len().min(b.len());
    let na = a[..n].iter().map(|x| x * x).sum::<f64>().sqrt();
    let nb = b[..n].iter().map(|x| x * x).sum::<f64>().sqrt();
    if na == 0.0 || nb == 0.0 {
        0.0
    } else {
        (dot / (na * nb)).clamp(-1.0, 1.0)
    }
}

/// `Result<T, AIError>` from a model's checked answer.
pub(crate) fn infer_result(
    call: &InferCall,
    answer: Result<serde_json::Value, elomar_ai_core::AiError>,
) -> Value {
    match answer {
        Ok(json) => Value::Result(Ok(Rc::new(from_json(&call.schema, &json)))),
        Err(e) => Value::Result(Err(Rc::new(ai_error_value(&e)))),
    }
}

/// `AIError` as a value: the variant named by the error kind, carrying the
/// message, e.g. `AIError.Timeout("no answer within 10000 ms")`.
pub(crate) fn ai_error_value(e: &AiError) -> Value {
    Value::enum_value(
        "AIError",
        e.kind.name(),
        vec![Value::str(e.message.as_str())],
    )
}

pub(crate) fn to_json(v: &Value) -> Json {
    match v {
        Value::Int(n) => Json::from(*n),
        Value::Float(x) => Number::from_f64(*x).map_or(Json::Null, Json::Number),
        Value::Bool(b) => Json::Bool(*b),
        Value::Str(s) => Json::String(s.to_string()),
        Value::List(items) => Json::Array(items.iter().map(to_json).collect()),
        Value::Tuple(items) => Json::Array(items.iter().map(to_json).collect()),
        Value::Record(fields) => Json::Object(
            fields
                .iter()
                .map(|(n, v)| (n.to_string(), to_json(v)))
                .collect::<Map<_, _>>(),
        ),
        Value::Enum(e) => Json::String(e.variant.to_string()),
        Value::Map(entries) => Json::Object(
            entries
                .iter()
                .map(|(k, v)| {
                    let key = match k {
                        crate::MapKey::Str(s) => s.to_string(),
                        crate::MapKey::Int(n) => n.to_string(),
                    };
                    (key, to_json(v))
                })
                .collect::<Map<_, _>>(),
        ),
        Value::Option(None) => Json::Null,
        Value::Option(Some(v)) => to_json(v),
        // The checker only lets JSON data types reach a model.
        _ => Json::Null,
    }
}

/// Converts JSON that has passed `schema.validate`.
pub(crate) fn from_json(schema: &Schema, json: &Json) -> Value {
    match (schema, json) {
        (Schema::String, Json::String(s)) => Value::str(s.as_str()),
        (Schema::Int, Json::Number(n)) => Value::Int(
            n.as_i64()
                .unwrap_or_else(|| n.as_f64().unwrap_or(0.0) as i64),
        ),
        (Schema::Float, Json::Number(n)) => Value::Float(n.as_f64().unwrap_or(0.0)),
        (Schema::Bool, Json::Bool(b)) => Value::Bool(*b),
        (Schema::Enum { name, .. }, Json::String(s)) => {
            Value::enum_value(name.as_str(), s.as_str(), Vec::new())
        }
        (Schema::List(t), Json::Array(items)) => {
            Value::list(items.iter().map(|i| from_json(t, i)).collect())
        }
        (Schema::Map(t), Json::Object(obj)) => Value::Map(Rc::new(
            obj.iter()
                .map(|(k, v)| (crate::MapKey::Str(Rc::new(k.clone())), from_json(t, v)))
                .collect(),
        )),
        (Schema::Option(_), Json::Null) => Value::none(),
        (Schema::Option(t), v) => Value::some(from_json(t, v)),
        (Schema::Record(fields), Json::Object(obj)) => Value::Record(Rc::new(
            fields
                .iter()
                .map(|(name, t)| {
                    let v = obj.get(name).map_or(Value::none(), |j| from_json(t, j));
                    (Rc::from(name.as_str()), v)
                })
                .collect(),
        )),
        _ => unreachable!("response was validated against {}", schema.describe()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn round_trips_records() {
        let schema = Schema::Record(vec![
            ("name".into(), Schema::String),
            ("score".into(), Schema::Option(Box::new(Schema::Float))),
            ("tags".into(), Schema::List(Box::new(Schema::Int))),
        ]);
        let v = from_json(&schema, &json!({"name": "Lina", "tags": [1, 2]}));
        assert_eq!(
            v.to_string(),
            "{ name: \"Lina\", score: None, tags: [1, 2] }"
        );
        assert_eq!(
            to_json(&v),
            json!({"name": "Lina", "score": null, "tags": [1, 2]})
        );
    }
}
