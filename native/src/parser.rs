use std::collections::HashSet;

use crate::value::Param;

pub(crate) fn parse_signature(raw: &str) -> Result<(Vec<Param>, Option<String>), String> {
    let close = raw
        .rfind(')')
        .ok_or("function signature is missing ')'".to_string())?;
    let params_raw = &raw[..close];
    let suffix = raw[close + 1..].trim();
    let return_annotation = suffix
        .strip_prefix("->")
        .map(str::trim)
        .filter(|x| !x.is_empty())
        .map(str::to_string);
    let params = split_signature_params(params_raw)
        .into_iter()
        .filter(|x| !x.trim().is_empty())
        .map(|item| {
            let item = item.trim();
            let (item, default) = item
                .split_once('=')
                .map(|(left, right)| {
                    let value = right.trim();
                    (left.trim(), (!value.is_empty()).then(|| value.to_string()))
                })
                .unwrap_or((item, None));
            if item.contains('=') && default.is_none() {
                return Err("parameter default expression cannot be empty".to_string());
            }
            let (name, annotation) = item
                .split_once(':')
                .map(|(n, a)| (n.trim().to_string(), Some(a.trim().to_string())))
                .unwrap_or((item.to_string(), None));
            if name.is_empty() {
                Err("parameter name cannot be empty".to_string())
            } else if annotation.as_deref() == Some("") {
                Err(format!("parameter '{name}' annotation cannot be empty"))
            } else {
                Ok(Param {
                    name,
                    annotation,
                    default,
                })
            }
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut names = HashSet::new();
    for param in &params {
        if !names.insert(param.name.clone()) {
            return Err(format!("duplicate parameter name: {}", param.name));
        }
    }
    Ok((params, return_annotation))
}

pub(crate) fn parse_type_parameters(raw: &str) -> Result<Vec<String>, String> {
    let value = raw.trim();
    if value.is_empty() {
        return Err("generic type-parameter list cannot be empty".to_string());
    }
    let mut parameters = Vec::new();
    let mut names = HashSet::new();
    for item in value.split(',') {
        let parameter = item.trim();
        let valid = parameter.chars().enumerate().all(|(index, character)| {
            character == '_'
                || character.is_ascii_alphanumeric()
                    && (index > 0 || character.is_ascii_uppercase())
        });
        if !valid || parameter.is_empty() {
            return Err(format!("invalid generic type parameter '{parameter}'"));
        }
        if !names.insert(parameter.to_string()) {
            return Err(format!("duplicate generic type parameter: {parameter}"));
        }
        parameters.push(parameter.to_string());
    }
    Ok(parameters)
}

pub(crate) fn parse_function_name_and_type_parameters(
    raw: &str,
) -> Result<(String, Vec<String>), String> {
    let value = raw.trim();
    let Some(open) = value.find('<') else {
        return Ok((value.to_string(), Vec::new()));
    };
    if !value.ends_with('>') || value[..open].trim().is_empty() {
        return Err(format!("malformed generic function declaration '{value}'"));
    }
    let name = value[..open].trim();
    let inner = &value[open + 1..value.len() - 1];
    if inner.contains('<') || inner.contains('>') {
        return Err(format!(
            "nested generic function parameters are unsupported: '{value}'"
        ));
    }
    Ok((name.to_string(), parse_type_parameters(inner)?))
}

pub(crate) fn static_literal_type(raw: &str) -> Option<&'static str> {
    let value = raw.trim();
    if value.len() >= 2
        && ((value.starts_with('"') && value.ends_with('"'))
            || (value.starts_with('\'') && value.ends_with('\'')))
    {
        Some("text")
    } else if value.parse::<i64>().is_ok() {
        Some("number")
    } else if value == "true" || value == "false" {
        Some("bool")
    } else if value == "none" {
        Some("none")
    } else if value.starts_with('[') && value.ends_with(']') {
        Some("list")
    } else if value.starts_with('{') && value.ends_with('}') {
        Some("map")
    } else {
        None
    }
}
pub(crate) fn split_signature_params(raw: &str) -> Vec<&str> {
    let mut params = Vec::new();
    let mut start = 0;
    let mut delimiter_depth = 0i32;
    let mut generic_depth = 0i32;
    let mut quote = None;
    for (index, ch) in raw.char_indices() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
            continue;
        }
        if ch == '"' || ch == '\'' {
            quote = Some(ch);
        } else if matches!(ch, '(' | '[' | '{') {
            delimiter_depth += 1;
        } else if matches!(ch, ')' | ']' | '}') {
            delimiter_depth -= 1;
        } else if ch == '<' {
            generic_depth += 1;
        } else if ch == '>' && generic_depth > 0 {
            generic_depth -= 1;
        } else if ch == ',' && delimiter_depth == 0 && generic_depth == 0 {
            let parameter = raw[start..index].trim();
            if !parameter.is_empty() {
                params.push(parameter);
            }
            start = index + ch.len_utf8();
        }
    }
    let parameter = raw[start..].trim();
    if !parameter.is_empty() {
        params.push(parameter);
    }
    params
}

pub(crate) fn split_static_args(raw: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut depth = 0i32;
    let mut quote = None;
    for ch in raw.chars() {
        if let Some(q) = quote {
            current.push(ch);
            if ch == q {
                quote = None;
            }
            continue;
        }
        if ch == '"' || ch == '\'' {
            quote = Some(ch);
            current.push(ch);
        } else if ch == '(' || ch == '[' || ch == '{' {
            depth += 1;
            current.push(ch);
        } else if ch == ')' || ch == ']' || ch == '}' {
            depth -= 1;
            current.push(ch);
        } else if ch == ',' && depth == 0 {
            if !current.trim().is_empty() {
                args.push(current.trim().to_string());
            }
            current.clear();
        } else {
            current.push(ch);
        }
    }
    if !current.trim().is_empty() {
        args.push(current.trim().to_string());
    }
    args
}
pub(crate) fn matching_paren(line: &str, open: usize) -> Option<usize> {
    let chars: Vec<char> = line.chars().collect();
    let mut depth = 0i32;
    let mut quote = None;
    for (index, ch) in chars.iter().enumerate().skip(open) {
        if let Some(q) = quote {
            if *ch == q {
                quote = None;
            }
            continue;
        }
        if *ch == '"' || *ch == '\'' {
            quote = Some(*ch);
        } else if *ch == '(' {
            depth += 1;
        } else if *ch == ')' {
            depth -= 1;
            if depth == 0 {
                return Some(index);
            }
        }
    }
    None
}
pub(crate) fn generic_type(base: &str, inner: &str) -> String {
    format!("{base}<{}>", inner.trim())
}

pub(crate) fn generic_parts(annotation: &str) -> Option<(&str, &str)> {
    let open = annotation.find('<')?;
    if !annotation.ends_with('>') || open == 0 {
        return None;
    }
    Some((
        &annotation[..open],
        &annotation[open + 1..annotation.len() - 1],
    ))
}

pub(crate) fn split_type_args(inner: &str) -> Option<Vec<&str>> {
    let mut args = Vec::new();
    let mut start = 0;
    let mut depth = 0usize;
    for (index, ch) in inner.char_indices() {
        match ch {
            '<' => depth += 1,
            '>' => depth = depth.checked_sub(1)?,
            ',' if depth == 0 => {
                let part = inner[start..index].trim();
                if part.is_empty() {
                    return None;
                }
                args.push(part);
                start = index + 1;
            }
            _ => {}
        }
    }
    if depth != 0 {
        return None;
    }
    let part = inner[start..].trim();
    if part.is_empty() {
        return None;
    }
    args.push(part);
    Some(args)
}

pub(crate) fn is_allowed_annotation(annotation: &str) -> bool {
    let value = annotation.trim();
    if [
        "text", "number", "bool", "list", "map", "object", "none", "any", "result", "option",
        "function",
    ]
    .contains(&value)
    {
        return true;
    }
    let Some((base, inner)) = generic_parts(value) else {
        return false;
    };
    let Some(args) = split_type_args(inner) else {
        return false;
    };
    match base {
        "list" | "option" => args.len() == 1 && is_allowed_annotation(args[0]),
        // `result<T>` is the legacy single-payload form; `result<T, E>`
        // names the ok and error payload types separately.
        "result" => {
            (args.len() == 1 || args.len() == 2)
                && args.iter().all(|arg| is_allowed_annotation(arg))
        }
        "map" => args.len() == 2 && args.iter().all(|arg| is_allowed_annotation(arg)),
        _ => false,
    }
}

pub(crate) fn is_allowed_annotation_with_type_params(
    annotation: &str,
    type_params: &[String],
) -> bool {
    let value = annotation.trim();
    if type_params.iter().any(|parameter| parameter == value) {
        return true;
    }
    if is_allowed_annotation(value) {
        return true;
    }
    let Some((base, inner)) = generic_parts(value) else {
        return false;
    };
    let Some(args) = split_type_args(inner) else {
        return false;
    };
    match base {
        "list" | "option" => {
            args.len() == 1 && is_allowed_annotation_with_type_params(args[0], type_params)
        }
        "result" => {
            (args.len() == 1 || args.len() == 2)
                && args
                    .iter()
                    .all(|arg| is_allowed_annotation_with_type_params(arg, type_params))
        }
        "map" => {
            args.len() == 2
                && args
                    .iter()
                    .all(|arg| is_allowed_annotation_with_type_params(arg, type_params))
        }
        _ => false,
    }
}

pub(crate) fn annotation_matches(expected: &str, actual: &str) -> bool {
    let expected = expected.trim();
    let actual = actual.trim();
    if expected == "any" || expected == actual {
        return true;
    }
    let (Some((expected_base, expected_inner)), Some((actual_base, actual_inner))) =
        (generic_parts(expected), generic_parts(actual))
    else {
        return false;
    };
    if expected_base != actual_base {
        return false;
    }
    if actual_base == "option" && actual_inner == "any" {
        // `option_none()` carries no element type yet, so it matches
        // any element type the context fixes. `list<any>` must not
        // do the same here: a heterogeneous literal (`[1, "wrong"]`)
        // also infers `list<any>`, and accepting it against
        // `list<number>` would mask the element that disagrees. The
        // empty literal `[]` is accepted at the expression site
        // instead, where it can be told apart from a heterogeneous
        // one (see `annotation_matches_expression` in main.rs).
        return true;
    }
    let (Some(expected_args), Some(actual_args)) = (
        split_type_args(expected_inner),
        split_type_args(actual_inner),
    ) else {
        return false;
    };
    if expected_base == "result" && expected_args.len() != actual_args.len() {
        // Constructor inference records a single payload type
        // (`ok(7)` / `err("x")` both infer `result<payload>`), so a
        // one-argument actual matches `result<T, E>` when its payload
        // matches either side; the runtime typed-boundary check still
        // enforces which side a concrete value is on. The legacy
        // one-argument expected form constrains both payloads, so a
        // two-argument actual must match it on both sides.
        return match (expected_args.len(), actual_args.len()) {
            (2, 1) => expected_args
                .iter()
                .any(|expected| annotation_matches(expected, actual_args[0])),
            (1, 2) => actual_args
                .iter()
                .all(|actual| annotation_matches(expected_args[0], actual)),
            _ => false,
        };
    }
    if expected_args.len() != actual_args.len() {
        return false;
    }
    if expected_base == "map"
        && expected_args
            .first()
            .is_some_and(|key| *key != "text" && *key != "any")
    {
        return false;
    }
    expected_args
        .iter()
        .zip(actual_args)
        .all(|(expected, actual)| annotation_matches(expected, actual))
}

#[cfg(test)]
mod tests {
    use super::{
        annotation_matches, is_allowed_annotation, is_allowed_annotation_with_type_params,
        parse_function_name_and_type_parameters, parse_signature, split_signature_params,
        split_static_args, static_literal_type,
    };

    #[test]
    fn parser_golden_static_literal_types_are_stable() {
        let cases = [
            ("\"Zap\"", Some("text")),
            ("'Zepa'", Some("text")),
            ("42", Some("number")),
            ("false", Some("bool")),
            ("none", Some("none")),
            ("[1, 2]", Some("list")),
            ("{\"name\": \"Zap\"}", Some("map")),
            ("answer", None),
        ];
        for (source, expected) in cases {
            assert_eq!(static_literal_type(source), expected, "literal {source:?}");
        }
    }

    #[test]
    fn parser_splits_generic_signature_parameters_without_losing_inner_commas() {
        assert_eq!(
            split_signature_params("value: map<K, V>, fallback: list<option<T>>"),
            vec!["value: map<K, V>", "fallback: list<option<T>>"]
        );
    }

    #[test]
    fn parser_preserves_generic_map_parameter_and_return_annotations() {
        let (params, return_type) =
            parse_signature("value: map<K, V>) -> map<K, V>").expect("valid map signature");
        assert_eq!(params.len(), 1);
        assert_eq!(params[0].name, "value");
        assert_eq!(params[0].annotation.as_deref(), Some("map<K, V>"));
        assert_eq!(return_type.as_deref(), Some("map<K, V>"));
    }

    #[test]
    fn parser_golden_signatures_preserve_defaults_and_return_types() {
        let (params, return_type) =
            parse_signature("name: text = \"Zap\", retries: number = 3) -> result<text>")
                .expect("valid signature");
        assert_eq!(params.len(), 2);
        assert_eq!(params[0].name, "name");
        assert_eq!(params[0].annotation.as_deref(), Some("text"));
        assert_eq!(params[0].default.as_deref(), Some("\"Zap\""));
        assert_eq!(params[1].name, "retries");
        assert_eq!(params[1].default.as_deref(), Some("3"));
        assert_eq!(return_type.as_deref(), Some("result<text>"));
    }

    #[test]
    fn parser_property_corpus_is_panic_free_and_deterministic() {
        let corpus = [
            "a, b, [1, 2], {\"x\": [true, none]}",
            "nested({\"a\": 1}, [2, 3]), \"comma, inside\"",
            "",
            "outer(inner(1, 2), [3, 4])",
        ];
        for input in corpus {
            let first = split_static_args(input);
            let second = split_static_args(input);
            assert_eq!(first, second, "splitter is not deterministic for {input:?}");
        }
    }

    #[test]
    fn parser_type_annotation_contract_is_stable() {
        for annotation in [
            "text",
            "number",
            "list<number>",
            "map<text, list<number>>",
            "option<result<text>>",
            "result<number>",
            "result<number, text>",
            "result<list<number>, text>",
            "option<result<number, text>>",
        ] {
            assert!(is_allowed_annotation(annotation), "rejected {annotation}");
        }
        assert!(!is_allowed_annotation("map<number>"));
        assert!(!is_allowed_annotation("result<number, text, bool>"));
        assert!(!is_allowed_annotation("result<>"));
        assert!(!is_allowed_annotation("result<number, unknown_type>"));
        assert!(is_allowed_annotation_with_type_params(
            "result<T, E>",
            &["T".to_string(), "E".to_string()]
        ));
        assert!(annotation_matches("result<number, text>", "result<number>"));
        assert!(annotation_matches("result<number, text>", "result<text>"));
        assert!(!annotation_matches("result<number, text>", "result<bool>"));
        assert!(annotation_matches(
            "result<number, text>",
            "result<number, text>"
        ));
        assert!(!annotation_matches(
            "result<number, text>",
            "result<text, number>"
        ));
        assert!(annotation_matches(
            "result<number>",
            "result<number, number>"
        ));
        assert!(!annotation_matches(
            "result<number>",
            "result<number, text>"
        ));
        assert!(annotation_matches("list<any>", "list<text>"));
        assert!(!annotation_matches("list<number>", "list<text>"));
        // `list<any>` is also what a heterogeneous literal infers,
        // so it must not match a concrete element type here; the
        // empty literal is accepted at its expression site.
        assert!(!annotation_matches("list<number>", "list<any>"));
        assert!(annotation_matches("option<number>", "option<any>"));
        assert!(!annotation_matches("list<number>", "option<any>"));
    }

    #[test]
    fn parser_generic_function_heads_are_strict_and_deterministic() {
        assert_eq!(
            parse_function_name_and_type_parameters("identity<T>").expect("valid generic head"),
            ("identity".to_string(), vec!["T".to_string()])
        );
        assert_eq!(
            parse_function_name_and_type_parameters("pair<T, U>").expect("valid generic head"),
            ("pair".to_string(), vec!["T".to_string(), "U".to_string()])
        );
        for invalid in ["identity<>", "identity<T, T>", "identity<t>", "identity<T"] {
            assert!(
                parse_function_name_and_type_parameters(invalid).is_err(),
                "accepted invalid generic head {invalid:?}"
            );
        }
    }
}
