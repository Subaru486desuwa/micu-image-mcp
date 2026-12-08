pub mod basename;
pub mod routing;
pub mod size;

/// Quotes a caller value in error texts: single quotes, with `\` and `'` escaped.
pub fn python_string_repr(value: &str) -> String {
    let escaped = value.replace('\\', "\\\\").replace('\'', "\\'");
    format!("'{escaped}'")
}
