//! Structured output formats for the collected layout rows.
//!
//! `--format markdown`, `--format html` and `--format yaml` render the same
//! label/value rows as the terminal layout, without ANSI escapes, so the
//! output can be pasted into a README, a page or a config file.

/// Renders a JSON value as pretty JSON with a trailing newline.
///
/// Used by the introspection commands (`config`, `cache`, `--list-themes`,
/// `--list-modules`) so their `--json` output matches the pretty layout of
/// `infors --json`.
pub fn render_json(value: &serde_json::Value) -> String {
    let mut out = serde_json::to_string_pretty(value).unwrap_or_else(|_| "null".to_string());
    out.push('\n');
    out
}

/// Renders rows as a Markdown table.
pub fn render_markdown(rows: &[(String, String)]) -> String {
    let mut out = String::from("# infors\n\n| Module | Value |\n| --- | --- |\n");
    for (label, value) in rows {
        out.push_str(&format!(
            "| {} | {} |\n",
            escape_markdown(label),
            escape_markdown(value)
        ));
    }
    out
}

fn escape_markdown(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('|', "\\|")
        .replace(['\r', '\n'], " ")
}

/// Renders rows as a self-contained HTML page.
pub fn render_html(rows: &[(String, String)]) -> String {
    let mut out = String::from(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
<title>infors</title>\n<style>\n\
:root { color-scheme: light dark; }\n\
body { font-family: system-ui, sans-serif; margin: 2rem; line-height: 1.5; }\n\
table { border-collapse: collapse; }\n\
th, td { border: 1px solid #8884; padding: 0.35rem 0.75rem; text-align: left; vertical-align: top; }\n\
th { background: #8881; }\n\
</style>\n</head>\n<body>\n<main>\n<h1>infors</h1>\n<table>\n\
<thead><tr><th>Module</th><th>Value</th></tr></thead>\n<tbody>\n",
    );
    for (label, value) in rows {
        out.push_str(&format!(
            "<tr><td>{}</td><td>{}</td></tr>\n",
            escape_html(label),
            escape_html(value)
        ));
    }
    out.push_str("</tbody>\n</table>\n</main>\n</body>\n</html>\n");
    out
}

fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Renders rows as a YAML mapping.
pub fn render_yaml(rows: &[(String, String)]) -> String {
    let mut out = String::from("# infors system information\n");
    for (label, value) in rows {
        out.push_str(&format!("{}: {}\n", yaml_key(label), yaml_scalar(value)));
    }
    out
}

fn yaml_key(key: &str) -> String {
    let plain = !key.is_empty()
        && key == key.trim()
        && key
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' || ch == ' ');
    if plain {
        key.to_string()
    } else {
        yaml_quote(key)
    }
}

fn yaml_scalar(value: &str) -> String {
    let lower = value.to_ascii_lowercase();
    let needs_quote = value.is_empty()
        || value != value.trim()
        || value
            .chars()
            .any(|ch| matches!(ch, ':' | '#' | '\n' | '\r' | '\t' | '"' | '\'' | '\\'))
        || value.starts_with([
            '-', '?', ':', ',', '[', ']', '{', '}', '&', '*', '!', '|', '>', '%', '@', '`',
        ])
        || matches!(
            lower.as_str(),
            "true" | "false" | "null" | "~" | "yes" | "no" | "on" | "off"
        )
        || value.parse::<f64>().is_ok();
    if needs_quote {
        yaml_quote(value)
    } else {
        value.to_string()
    }
}

fn yaml_quote(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(ch),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows() -> Vec<(String, String)> {
        vec![
            ("User".to_string(), "me@host".to_string()),
            ("Distro".to_string(), "Arch Linux".to_string()),
            ("Kernel".to_string(), "6.14.6-arch1-1".to_string()),
        ]
    }

    #[test]
    fn json_renders_pretty_with_a_trailing_newline() {
        let value = serde_json::json!({ "ok": true, "path": "/tmp/config.jsonc" });
        let rendered = render_json(&value);
        assert!(rendered.ends_with('\n'));
        assert!(rendered.contains("\n  \"ok\": true,"));
        assert!(rendered.contains("\"path\": \"/tmp/config.jsonc\""));
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&rendered).expect("valid JSON"),
            value
        );
    }

    #[test]
    fn markdown_renders_a_table_and_escapes_pipes() {
        let output = render_markdown(&[("Note".to_string(), "a | b\nc".to_string())]);
        assert!(output.starts_with("# infors\n\n| Module | Value |\n| --- | --- |\n"));
        assert!(output.contains("| Note | a \\| b c |"));
    }

    #[test]
    fn html_renders_a_page_and_escapes_markup() {
        let output = render_html(&[("<script>".to_string(), "a & b < c \"quoted\"".to_string())]);
        assert!(output.starts_with("<!DOCTYPE html>"));
        assert!(output.contains("<table>"));
        assert!(output.contains("&lt;script&gt;"));
        assert!(output.contains("a &amp; b &lt; c &quot;quoted&quot;"));
        assert!(!output.contains("<script>"));
    }

    #[test]
    fn yaml_quotes_ambiguous_scalars() {
        let output = render_yaml(&rows());
        assert!(output.contains("User: me@host"));
        assert!(output.contains("Distro: Arch Linux"));
        assert!(output.contains("Kernel: 6.14.6-arch1-1"));

        let tricky = render_yaml(&[
            ("Empty".to_string(), String::new()),
            ("Bool".to_string(), "true".to_string()),
            ("Number".to_string(), "42".to_string()),
            ("Colon".to_string(), "a: b".to_string()),
            ("Quote".to_string(), "say \"hi\"".to_string()),
            ("Key: with colon".to_string(), "value".to_string()),
        ]);
        assert!(tricky.contains("Empty: \"\""));
        assert!(tricky.contains("Bool: \"true\""));
        assert!(tricky.contains("Number: \"42\""));
        assert!(tricky.contains("Colon: \"a: b\""));
        assert!(tricky.contains("Quote: \"say \\\"hi\\\"\""));
        assert!(tricky.contains("\"Key: with colon\": value"));
    }
}
