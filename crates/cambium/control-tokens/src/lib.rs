use std::path::Path;

pub const THEME_PREFIX: &str = "--tabard-";

pub const SIZED_PROPERTIES: [&str; 13] = [
    "font-size",
    "padding",
    "padding-block",
    "padding-inline",
    "padding-inline-start",
    "padding-inline-end",
    "padding-top",
    "padding-right",
    "padding-bottom",
    "padding-left",
    "gap",
    "min-height",
    "border-radius",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ControlTokenKind {
    Color,
    Length,
    Number,
    FontFamily,
    Shadow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ControlToken {
    pub name: &'static str,
    pub kind: ControlTokenKind,
    pub legacy: &'static [&'static str],
    pub default: &'static str,
}

impl ControlToken {
    pub fn unset_value(&self) -> String {
        let mut value = self.default.to_owned();
        for legacy in self.legacy.iter().rev() {
            value = format!("var({legacy}, {value})");
        }
        value
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ControlSheet {
    pub name: &'static str,
    pub label: &'static str,
    pub file: &'static str,
    pub prefix: &'static str,
    pub legacy_prefixes: &'static [&'static str],
    pub drawn_selectors: &'static [&'static str],
    pub measured_selectors: &'static [&'static str],
    pub tokens: &'static [ControlToken],
}

impl ControlSheet {
    pub fn token(&self, name: &str) -> Option<&'static ControlToken> {
        let name = name.strip_prefix(self.prefix).unwrap_or(name);
        self.tokens.iter().find(|token| token.name == name)
    }

    pub fn property(&self, token: &ControlToken) -> String {
        format!("{}{}", self.prefix, token.name)
    }

    pub fn reference(&self, token: &ControlToken) -> String {
        format!("var({}, {})", self.property(token), token.unset_value())
    }

    fn reference_start(&self) -> String {
        format!("var({}", self.prefix)
    }
}

#[macro_export]
macro_rules! control_tokens {
    ($($kind:ident $name:literal [$($legacy:literal),*] => $default:literal;)*) => {
        &[$($crate::ControlToken {
            name: $name,
            kind: $crate::ControlTokenKind::$kind,
            legacy: &[$($legacy),*],
            default: $default,
        }),*]
    };
}

fn is_token_name_byte(byte: u8) -> bool {
    byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-'
}

fn token_references<'a>(value: &'a str, start: &str) -> Vec<(usize, usize, &'a str, bool)> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(at) = value[from..].find(start).map(|at| at + from) {
        let name_start = at + start.len();
        let name_len = value[name_start..]
            .bytes()
            .position(|byte| !is_token_name_byte(byte))
            .unwrap_or(value.len() - name_start);
        let name_end = name_start + name_len;
        let bare = value[name_end..].starts_with(')');
        let end = if bare { name_end + 1 } else { name_end };
        found.push((at, end, &value[name_start..name_end], bare));
        from = end;
    }
    found
}

pub fn expand_control_tokens(css: &str, sheet: &ControlSheet) -> Result<String, Vec<String>> {
    let mut out = String::with_capacity(css.len() * 2);
    let mut errors = Vec::new();
    let mut copied = 0;
    for (at, end, name, bare) in token_references(css, &sheet.reference_start()) {
        out.push_str(&css[copied..at]);
        copied = end;
        let prefix = sheet.prefix;
        match sheet.token(name) {
            _ if !bare => {
                errors.push(format!(
                    "{prefix}{name}: a control stylesheet names the token alone; its default lives in the token table"
                ));
                out.push_str(&css[at..end]);
            }
            Some(token) => out.push_str(&sheet.reference(token)),
            None => {
                errors.push(format!("{prefix}{name} is not in the {} token table", sheet.name));
                out.push_str(&css[at..end]);
            }
        }
    }
    out.push_str(&css[copied..]);
    if errors.is_empty() { Ok(out) } else { Err(errors) }
}

fn strip_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        match rest[start..].find("*/") {
            Some(end) => rest = &rest[start + end + 2..],
            None => return out,
        }
    }
    out.push_str(rest);
    out
}

fn has_raw_color(value: &str) -> bool {
    let bytes = value.as_bytes();
    for (index, byte) in bytes.iter().enumerate() {
        if *byte == b'#' {
            let digits = bytes[index + 1..]
                .iter()
                .take_while(|byte| byte.is_ascii_hexdigit())
                .count();
            if matches!(digits, 3 | 4 | 6 | 8) {
                return true;
            }
        }
    }
    ["rgb(", "rgba(", "hsl(", "hsla(", "oklch(", "oklab(", "color("]
        .iter()
        .any(|function| {
            value.match_indices(function).any(|(at, _)| {
                at == 0 || !(bytes[at - 1].is_ascii_alphanumeric() || bytes[at - 1] == b'-')
            })
        })
}

fn has_raw_length(value: &str, start: &str) -> bool {
    let mut stripped = String::new();
    let mut copied = 0;
    for (at, end, _, bare) in token_references(value, start) {
        stripped.push_str(&value[copied..at]);
        stripped.push(' ');
        copied = if bare { end } else { at + start.len() };
    }
    stripped.push_str(&value[copied..]);
    let bytes = stripped.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        let starts_number = bytes[index].is_ascii_digit()
            || (bytes[index] == b'.' && index + 1 < bytes.len() && bytes[index + 1].is_ascii_digit());
        if !starts_number {
            index += 1;
            continue;
        }
        let start = index;
        while index < bytes.len() && (bytes[index].is_ascii_digit() || bytes[index] == b'.') {
            index += 1;
        }
        let unit_start = index;
        while index < bytes.len() && bytes[index].is_ascii_alphabetic() {
            index += 1;
        }
        let number: f64 = stripped[start..unit_start].parse().unwrap_or(0.0);
        let unit = &stripped[unit_start..index];
        if number != 0.0 && matches!(unit, "px" | "em" | "rem" | "pt" | "ch" | "vh" | "vw") {
            return true;
        }
    }
    false
}

fn check_declarations(
    sheet: &ControlSheet,
    selector: &str,
    body: &str,
    used: &mut Vec<String>,
    errors: &mut Vec<String>,
) {
    let drawn = sheet.drawn_selectors.iter().any(|mark| selector.contains(mark));
    let measured = sheet.measured_selectors.iter().any(|mark| selector.contains(mark));
    let selector = selector.split_whitespace().collect::<Vec<_>>().join(" ");
    let start = sheet.reference_start();
    for declaration in body.split(';') {
        let Some((property, value)) = declaration.split_once(':') else {
            continue;
        };
        let (property, value) = (property.trim(), value.trim());
        used.extend(
            token_references(value, &start)
                .into_iter()
                .map(|(_, _, name, _)| name.to_owned()),
        );
        if property.starts_with("--") {
            if property.starts_with(sheet.prefix) {
                errors.push(format!(
                    "{selector}: sets {property}; a control never sets a control token, an app or a person does"
                ));
            }
            continue;
        }
        if has_raw_color(value) {
            errors.push(format!("{selector}: {property} holds a raw colour ({value})"));
        }
        if value.contains(THEME_PREFIX) {
            errors.push(format!(
                "{selector}: {property} names a theme value ({value}); name a control token whose default is that theme value"
            ));
        }
        for prefix in sheet.legacy_prefixes {
            if value.contains(prefix) {
                errors.push(format!(
                    "{selector}: {property} reads the legacy variable family {prefix}* ({value})"
                ));
            }
        }
        let exempt = (drawn && property == "border-radius")
            || (measured && property != "border-radius" && property != "font-size");
        let sized = SIZED_PROPERTIES.contains(&property) && !exempt;
        if sized && has_raw_length(value, &start) {
            errors.push(format!("{selector}: {property} holds a raw length ({value})"));
        }
    }
}

fn check_block(sheet: &ControlSheet, css: &str, used: &mut Vec<String>, errors: &mut Vec<String>) {
    let bytes = css.as_bytes();
    let mut index = 0;
    while let Some(open) = css[index..].find('{').map(|at| at + index) {
        let prelude = css[index..open].trim();
        let mut depth = 1;
        let mut close = open + 1;
        while close < bytes.len() && depth > 0 {
            match bytes[close] {
                b'{' => depth += 1,
                b'}' => depth -= 1,
                _ => {}
            }
            close += 1;
        }
        let body = &css[open + 1..close.saturating_sub(1).max(open + 1)];
        if prelude.starts_with('@') {
            check_block(sheet, body, used, errors);
        } else {
            check_declarations(sheet, prelude, body, used, errors);
        }
        index = close;
    }
}

pub fn check_control_stylesheet(css: &str, sheet: &ControlSheet) -> Result<(), Vec<String>> {
    let css = strip_comments(css);
    let mut used = Vec::new();
    let mut errors = Vec::new();
    check_block(sheet, &css, &mut used, &mut errors);
    let prefix = sheet.prefix;
    for name in &used {
        if sheet.token(name).is_none() {
            errors.push(format!("{prefix}{name} is not in the {} token table", sheet.name));
        }
    }
    for (index, token) in sheet.tokens.iter().enumerate() {
        if !used.iter().any(|name| name == token.name) {
            errors.push(format!("{prefix}{} is in the table and unused", token.name));
        }
        if sheet.tokens[..index].iter().any(|earlier| earlier.name == token.name) {
            errors.push(format!("{prefix}{} is listed twice", token.name));
        }
    }
    errors.sort();
    errors.dedup();
    if errors.is_empty() { Ok(()) } else { Err(errors) }
}

pub fn control_token_overrides<'a>(
    sheets: &[&ControlSheet],
    selector: &str,
    overrides: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> Result<String, String> {
    let mut declarations = String::new();
    for (name, value) in overrides {
        let (sheet, token) = sheets
            .iter()
            .find_map(|sheet| sheet.token(name).map(|token| (sheet, token)))
            .ok_or_else(|| format!("{name} is not a control token"))?;
        let property = sheet.property(token);
        let value = value.trim();
        if value.is_empty() || value.contains([';', '{', '}', '<', '\\']) || value.contains("/*") {
            return Err(format!("{property}: {value:?} is not a single CSS value"));
        }
        declarations.push_str(&format!("  {property}: {value};\n"));
    }
    if declarations.is_empty() {
        return Ok(String::new());
    }
    Ok(format!("{selector} {{\n{declarations}}}\n"))
}

pub fn build_sheets(source: &Path, out: &Path, sheets: &[&ControlSheet]) {
    let mut failures = Vec::new();
    for sheet in sheets {
        let path = source.join(sheet.file);
        println!("cargo:rerun-if-changed={}", path.display());
        let css = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
        if let Err(errors) = check_control_stylesheet(&css, sheet) {
            failures.extend(errors.into_iter().map(|error| format!("{}: {error}", sheet.file)));
        }
        match expand_control_tokens(&css, sheet) {
            Ok(expanded) => {
                let target = out.join(sheet.file);
                if let Some(parent) = target.parent() {
                    std::fs::create_dir_all(parent)
                        .unwrap_or_else(|error| panic!("create {}: {error}", parent.display()));
                }
                std::fs::write(&target, expanded)
                    .unwrap_or_else(|error| panic!("write {}: {error}", target.display()));
            }
            Err(errors) => {
                failures.extend(errors.into_iter().map(|error| format!("{}: {error}", sheet.file)));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "control stylesheets break the control-token rule:\n  {}",
        failures.join("\n  ")
    );
}

#[cfg(test)]
mod tests;
