//! 手动参数解析（std only，无 clap）；支持 `--name value` 与 `--name=value`。

use std::collections::BTreeMap;

use crate::envelope::{OutputFormat, SCHEMA_VERSION};
use crate::error::{CliError, ErrorCode};

#[derive(Debug, Clone, Copy)]
pub struct OptSpec {
    pub name: &'static str,
    pub takes_value: bool,
}

pub const fn flag(name: &'static str) -> OptSpec {
    OptSpec {
        name,
        takes_value: false,
    }
}

pub const fn value_opt(name: &'static str) -> OptSpec {
    OptSpec {
        name,
        takes_value: true,
    }
}

#[derive(Debug, Clone)]
pub struct ParsedArgs {
    pub command: String,
    pub input: Option<String>,
    pub output: Option<String>,
    pub format: OutputFormat,
    pub schema_version: u32,
    pub values: BTreeMap<String, Option<String>>,
    pub positionals: Vec<String>,
}

impl ParsedArgs {
    pub fn has(&self, name: &str) -> bool {
        self.values.contains_key(name)
    }

    pub fn value(&self, name: &str) -> Option<&str> {
        self.values.get(name).and_then(|value| value.as_deref())
    }

    pub fn require_input(&self) -> Result<&str, CliError> {
        self.input
            .as_deref()
            .ok_or_else(|| CliError::invalid_argument("missing required option --input <path|->"))
    }
}

fn set_once<T>(slot: &mut Option<T>, value: T, label: &str) -> Result<(), CliError> {
    if slot.is_some() {
        return Err(CliError::invalid_argument(format!(
            "option {label} given more than once"
        )));
    }
    *slot = Some(value);
    Ok(())
}

pub fn parse_args(
    command: &str,
    raw: &[String],
    specs: &[OptSpec],
    allow_positionals: bool,
) -> Result<ParsedArgs, CliError> {
    let mut input: Option<String> = None;
    let mut output: Option<String> = None;
    let mut format: Option<OutputFormat> = None;
    let mut schema_version: Option<u32> = None;
    let mut values: BTreeMap<String, Option<String>> = BTreeMap::new();
    let mut positionals: Vec<String> = Vec::new();

    let mut index = 0usize;
    while index < raw.len() {
        let token = &raw[index];
        index += 1;
        if let Some(rest) = token.strip_prefix("--") {
            let (name, inline) = match rest.split_once('=') {
                Some((name, value)) => (name, Some(value.to_owned())),
                None => (rest, None),
            };
            let full = format!("--{name}");
            let is_global = matches!(name, "input" | "output" | "format" | "schema-version");
            let takes_value = if is_global {
                true
            } else if let Some(spec) = specs.iter().find(|spec| spec.name == full) {
                spec.takes_value
            } else {
                return Err(CliError::invalid_argument(format!(
                    "unknown option {full} for command `{command}`"
                )));
            };
            let value = if takes_value {
                match inline {
                    Some(value) => Some(value),
                    None => {
                        let Some(next) = raw.get(index) else {
                            return Err(CliError::invalid_argument(format!(
                                "option {full} requires a value"
                            )));
                        };
                        index += 1;
                        Some(next.clone())
                    }
                }
            } else {
                if inline.is_some() {
                    return Err(CliError::invalid_argument(format!(
                        "option {full} does not take a value"
                    )));
                }
                None
            };
            match name {
                "input" => set_once(&mut input, value.unwrap_or_default(), "--input")?,
                "output" => set_once(&mut output, value.unwrap_or_default(), "--output")?,
                "format" => {
                    let parsed = OutputFormat::parse(value.as_deref().unwrap_or_default())?;
                    set_once(&mut format, parsed, "--format")?;
                }
                "schema-version" => {
                    let raw_value = value.as_deref().unwrap_or_default();
                    if raw_value != SCHEMA_VERSION.to_string() {
                        return Err(CliError::new(
                            ErrorCode::Unsupported,
                            format!(
                                "unsupported --schema-version `{raw_value}` (supported: {SCHEMA_VERSION})"
                            ),
                        ));
                    }
                    set_once(&mut schema_version, SCHEMA_VERSION, "--schema-version")?;
                }
                _ => {
                    if values.contains_key(&full) {
                        return Err(CliError::invalid_argument(format!(
                            "option {full} given more than once"
                        )));
                    }
                    values.insert(full, value);
                }
            }
        } else if token == "-" {
            positionals.push(token.clone());
        } else if token.starts_with('-') {
            return Err(CliError::invalid_argument(format!(
                "unknown option `{token}` for command `{command}`"
            )));
        } else {
            positionals.push(token.clone());
        }
    }

    if !allow_positionals && !positionals.is_empty() {
        return Err(CliError::invalid_argument(format!(
            "unexpected positional argument `{}` for command `{command}`",
            positionals[0]
        )));
    }

    Ok(ParsedArgs {
        command: command.to_owned(),
        input,
        output,
        format: format.unwrap_or(if command == "batch" {
            OutputFormat::Jsonl
        } else {
            OutputFormat::Json
        }),
        schema_version: schema_version.unwrap_or(SCHEMA_VERSION),
        values,
        positionals,
    })
}
