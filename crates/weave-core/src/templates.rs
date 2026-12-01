//! Pure template validation, rendering, provenance, and update decisions.
//!
//! This module only transforms caller-owned values. It performs no I/O, secret
//! lookup, clock access, path resolution, or arbitrary code execution.

use std::borrow::Borrow;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::{self, Display, Formatter, Write as FmtWrite};

/// Redacted representation used in effective-value metadata.
pub const REDACTED_SECRET: &str = "[REDACTED]";
const MAX_ERROR_FIELD_LENGTH: usize = 128;

/// A complete, immutable template definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateDefinition {
    pub id: String,
    pub revision: String,
    pub source_revision: String,
    pub renderer_version: String,
    pub output_path: String,
    pub body: String,
    pub fields: Vec<TemplateField>,
    /// Names that are implementation invariants, not caller substitutions.
    pub fixed_invariants: Vec<String>,
}

/// Type declared for one template field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TemplateFieldKind {
    String,
    Integer,
    Boolean,
    SecretReference,
}

/// A value accepted by a template field.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum TemplateValue {
    String(String),
    Integer(i64),
    Boolean(bool),
    /// A scoped reference, never the referenced secret contents.
    SecretReference(String),
    /// Explicit secret contents are rejected at the rendering boundary.
    Secret(String),
}
impl From<&str> for TemplateValue {
    fn from(value: &str) -> Self {
        Self::String(value.to_owned())
    }
}

impl From<String> for TemplateValue {
    fn from(value: String) -> Self {
        Self::String(value)
    }
}

impl From<bool> for TemplateValue {
    fn from(value: bool) -> Self {
        Self::Boolean(value)
    }
}

impl From<i8> for TemplateValue {
    fn from(value: i8) -> Self {
        Self::Integer(i64::from(value))
    }
}

impl From<i16> for TemplateValue {
    fn from(value: i16) -> Self {
        Self::Integer(i64::from(value))
    }
}

impl From<i32> for TemplateValue {
    fn from(value: i32) -> Self {
        Self::Integer(i64::from(value))
    }
}

impl From<i64> for TemplateValue {
    fn from(value: i64) -> Self {
        Self::Integer(value)
    }
}

impl From<u8> for TemplateValue {
    fn from(value: u8) -> Self {
        Self::Integer(i64::from(value))
    }
}

impl From<u16> for TemplateValue {
    fn from(value: u16) -> Self {
        Self::Integer(i64::from(value))
    }
}

impl From<u32> for TemplateValue {
    fn from(value: u32) -> Self {
        Self::Integer(i64::from(value))
    }
}

/// A field declaration and its optional explicit default/example.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateField {
    pub name: String,
    pub kind: TemplateFieldKind,
    pub required: bool,
    pub default: Option<TemplateValue>,
    pub example: Option<TemplateValue>,
}

/// Strict name-to-value input for one render.
pub type RenderInput = BTreeMap<String, TemplateValue>;

/// Compatibility alias for callers that name the field kind directly.
pub type FieldKind = TemplateFieldKind;
/// Compatibility alias for callers that name values as render values.
pub type RenderValue = TemplateValue;

/// Where one effective field value came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ValueSource {
    Input,
    Default,
}

/// Effective metadata returned for one field. Secret references are redacted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectiveValue {
    pub value: String,
    pub source: ValueSource,
    pub kind: TemplateFieldKind,
}

impl EffectiveValue {
    /// Return whether this value is intentionally redacted.
    pub fn is_redacted(&self) -> bool {
        self.kind == TemplateFieldKind::SecretReference
    }

    /// Return the already-redacted display value.
    pub fn display_value(&self) -> &str {
        &self.value
    }
}
/// Compatibility alias for effective field metadata.
pub type ResolvedValue = EffectiveValue;

/// Provenance attached to a deterministic render.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateProvenance {
    pub template_id: String,
    pub template_revision: String,
    pub source_revision: String,
    pub renderer_version: String,
    pub output_path: String,
    pub input_digest: String,
}
/// Compatibility alias for render provenance.
pub type Provenance = TemplateProvenance;

/// Rendered output and its effective, redacted metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedTemplate {
    pub output_path: String,
    pub effective_values: BTreeMap<String, EffectiveValue>,
    pub content: String,
    pub output_digest: String,
    pub provenance: TemplateProvenance,
}

impl RenderedTemplate {
    /// Return rendered output content.
    pub fn output(&self) -> &str {
        &self.content
    }

    /// Return the content digest.
    pub fn digest(&self) -> &str {
        &self.output_digest
    }
}

/// Bounded, field-specific render failures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenderError {
    InvalidDefinition,
    InvalidOutputPath,
    InvalidFieldName {
        field: String,
    },
    DuplicateField {
        field: String,
    },
    DuplicateInvariant {
        field: String,
    },
    UnknownInputField {
        field: String,
    },
    UnknownPlaceholder {
        field: String,
    },
    MalformedPlaceholder,
    MissingRequiredField {
        field: String,
    },
    MissingValue {
        field: String,
    },
    FixedInvariantSubstitution {
        field: String,
    },
    InvalidValue {
        field: String,
        expected: TemplateFieldKind,
    },
    SecretValue {
        field: String,
    },
    InvalidSecretReference {
        field: String,
    },
    ValueContainsPlaceholder {
        field: String,
    },
}

/// Compatibility alias for callers that use the longer error name.
pub type TemplateRenderError = RenderError;
/// Short compatibility alias for render failures.
pub type TemplateError = RenderError;

impl Display for RenderError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDefinition => formatter.write_str("invalid template definition"),
            Self::InvalidOutputPath => formatter.write_str("invalid template output path"),
            Self::InvalidFieldName { field } => {
                write!(formatter, "invalid template field `{field}`")
            }
            Self::DuplicateField { field } => {
                write!(formatter, "duplicate template field `{field}`")
            }
            Self::DuplicateInvariant { field } => {
                write!(formatter, "duplicate fixed invariant `{field}`")
            }
            Self::UnknownInputField { field } => {
                write!(formatter, "unknown template field `{field}`")
            }
            Self::UnknownPlaceholder { field } => {
                write!(formatter, "unknown template placeholder `{field}`")
            }
            Self::MalformedPlaceholder => formatter.write_str("malformed template placeholder"),
            Self::MissingRequiredField { field } => {
                write!(formatter, "missing required template field `{field}`")
            }
            Self::MissingValue { field } => {
                write!(formatter, "missing template value for `{field}`")
            }
            Self::FixedInvariantSubstitution { field } => {
                write!(formatter, "fixed invariant cannot be substituted `{field}`")
            }
            Self::InvalidValue { field, expected } => {
                write!(
                    formatter,
                    "invalid value for `{field}`; expected {expected}"
                )
            }
            Self::SecretValue { field } => {
                write!(formatter, "secret value rejected for `{field}`")
            }
            Self::InvalidSecretReference { field } => {
                write!(formatter, "invalid secret reference for `{field}`")
            }
            Self::ValueContainsPlaceholder { field } => {
                write!(
                    formatter,
                    "template value for `{field}` contains a placeholder"
                )
            }
        }
    }
}

impl Error for RenderError {}

impl Display for TemplateFieldKind {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::String => "string",
            Self::Integer => "integer",
            Self::Boolean => "boolean",
            Self::SecretReference => "secret_reference",
        })
    }
}

/// Validate a definition without rendering it.
pub fn validate_template(definition: &TemplateDefinition) -> Result<(), RenderError> {
    if definition.id.trim().is_empty()
        || definition.revision.trim().is_empty()
        || definition.source_revision.trim().is_empty()
        || definition.renderer_version.trim().is_empty()
    {
        return Err(RenderError::InvalidDefinition);
    }
    validate_output_path(&definition.output_path)?;

    let mut fields = BTreeSet::new();
    for field in &definition.fields {
        if !is_identifier(&field.name) {
            return Err(RenderError::InvalidFieldName {
                field: bounded_name(&field.name),
            });
        }
        if !fields.insert(field.name.as_str()) {
            return Err(RenderError::DuplicateField {
                field: bounded_name(&field.name),
            });
        }
        if let Some(value) = &field.default {
            validate_field_value(field, value)?;
        }
        if let Some(value) = &field.example {
            validate_field_value(field, value)?;
        }
    }

    let mut invariants = BTreeSet::new();
    for invariant in &definition.fixed_invariants {
        if !is_identifier(invariant) {
            return Err(RenderError::InvalidFieldName {
                field: bounded_name(invariant),
            });
        }
        if !invariants.insert(invariant.as_str()) {
            return Err(RenderError::DuplicateInvariant {
                field: bounded_name(invariant),
            });
        }
        if fields.contains(invariant.as_str()) {
            return Err(RenderError::InvalidDefinition);
        }
    }
    Ok(())
}

/// Render a template using strict typed values and explicit defaults.
pub fn render_template<I>(
    definition: &TemplateDefinition,
    input: I,
) -> Result<RenderedTemplate, RenderError>
where
    I: Borrow<RenderInput>,
{
    validate_template(definition)?;
    let input = input.borrow();
    let field_by_name: BTreeMap<&str, &TemplateField> = definition
        .fields
        .iter()
        .map(|field| (field.name.as_str(), field))
        .collect();
    let invariant_names: BTreeSet<&str> = definition
        .fixed_invariants
        .iter()
        .map(String::as_str)
        .collect();

    for (name, value) in input {
        if invariant_names.contains(name.as_str()) {
            return Err(RenderError::FixedInvariantSubstitution {
                field: bounded_name(name),
            });
        }
        if !field_by_name.contains_key(name.as_str()) {
            return Err(RenderError::UnknownInputField {
                field: bounded_name(name),
            });
        }
        if matches!(value, TemplateValue::Secret(_)) {
            return Err(RenderError::SecretValue {
                field: bounded_name(name),
            });
        }
    }

    let mut resolved = BTreeMap::new();
    let mut effective_values = BTreeMap::new();
    for field in &definition.fields {
        let (value, source) = match input.get(&field.name) {
            Some(value) => (value.clone(), ValueSource::Input),
            None => match &field.default {
                Some(value) => (value.clone(), ValueSource::Default),
                None if field.required => {
                    return Err(RenderError::MissingRequiredField {
                        field: bounded_name(&field.name),
                    });
                }
                None => continue,
            },
        };
        validate_field_value(field, &value)?;
        let display = match &value {
            TemplateValue::String(value) => value.clone(),
            TemplateValue::Integer(value) => value.to_string(),
            TemplateValue::Boolean(value) => value.to_string(),
            TemplateValue::SecretReference(_) => REDACTED_SECRET.to_owned(),
            TemplateValue::Secret(_) => {
                return Err(RenderError::SecretValue {
                    field: bounded_name(&field.name),
                });
            }
        };
        resolved.insert(field.name.clone(), value);
        effective_values.insert(
            field.name.clone(),
            EffectiveValue {
                value: display,
                source,
                kind: field.kind,
            },
        );
    }

    let content = render_body(
        &definition.body,
        &resolved,
        &field_by_name,
        &invariant_names,
    )?;
    let output_digest = sha256_hex(content.as_bytes());
    let input_digest = digest_effective_inputs(&resolved, &effective_values);
    let provenance = TemplateProvenance {
        template_id: definition.id.clone(),
        template_revision: definition.revision.clone(),
        source_revision: definition.source_revision.clone(),
        renderer_version: definition.renderer_version.clone(),
        output_path: definition.output_path.clone(),
        input_digest,
    };

    Ok(RenderedTemplate {
        output_path: definition.output_path.clone(),
        effective_values,
        content,
        output_digest,
        provenance,
    })
}

/// Short alias for [`render_template`].
pub fn render<I>(definition: &TemplateDefinition, input: I) -> Result<RenderedTemplate, RenderError>
where
    I: Borrow<RenderInput>,
{
    render_template(definition, input)
}

fn validate_output_path(path: &str) -> Result<(), RenderError> {
    if path.is_empty()
        || path.starts_with('/')
        || path.starts_with('\\')
        || path.contains('\\')
        || path.as_bytes().get(1) == Some(&b':')
        || path.chars().any(|character| character.is_control())
        || path.contains('{')
        || path.contains('}')
        || path.split('/').any(|component| component == "..")
    {
        return Err(RenderError::InvalidOutputPath);
    }
    Ok(())
}

fn validate_field_value(field: &TemplateField, value: &TemplateValue) -> Result<(), RenderError> {
    match (&field.kind, value) {
        (TemplateFieldKind::String, TemplateValue::String(value)) => {
            if value.contains("{{") || value.contains("}}") {
                return Err(RenderError::ValueContainsPlaceholder {
                    field: bounded_name(&field.name),
                });
            }
        }
        (TemplateFieldKind::Integer, TemplateValue::Integer(_))
        | (TemplateFieldKind::Boolean, TemplateValue::Boolean(_)) => {}
        (TemplateFieldKind::SecretReference, TemplateValue::SecretReference(value)) => {
            if !is_secret_reference(value) {
                return Err(RenderError::InvalidSecretReference {
                    field: bounded_name(&field.name),
                });
            }
        }
        (_, TemplateValue::Secret(_)) => {
            return Err(RenderError::SecretValue {
                field: bounded_name(&field.name),
            });
        }
        _ => {
            return Err(RenderError::InvalidValue {
                field: bounded_name(&field.name),
                expected: field.kind,
            });
        }
    }
    Ok(())
}

fn is_secret_reference(value: &str) -> bool {
    value.starts_with("secret://")
        && value.len() > "secret://".len()
        && !value
            .chars()
            .any(|character| character.is_whitespace() || character.is_control())
        && !value.contains("{{")
        && !value.contains("}}")
}

fn render_body(
    body: &str,
    values: &BTreeMap<String, TemplateValue>,
    fields: &BTreeMap<&str, &TemplateField>,
    invariants: &BTreeSet<&str>,
) -> Result<String, RenderError> {
    let mut output = String::with_capacity(body.len());
    let mut cursor = 0;
    while let Some(relative_open) = body[cursor..].find('{') {
        let open = cursor + relative_open;
        output.push_str(&body[cursor..open]);
        if !body[open..].starts_with("{{") {
            return Err(RenderError::MalformedPlaceholder);
        }
        let inner_start = open + 2;
        let Some(relative_close) = body[inner_start..].find("}}") else {
            return Err(RenderError::MalformedPlaceholder);
        };
        let close = inner_start + relative_close;
        let name = &body[inner_start..close];
        if !is_identifier(name) {
            return Err(RenderError::MalformedPlaceholder);
        }
        if invariants.contains(name) {
            return Err(RenderError::FixedInvariantSubstitution {
                field: bounded_name(name),
            });
        }
        if !fields.contains_key(name) {
            return Err(RenderError::UnknownPlaceholder {
                field: bounded_name(name),
            });
        }
        let Some(value) = values.get(name) else {
            return Err(RenderError::MissingValue {
                field: bounded_name(name),
            });
        };
        match value {
            TemplateValue::String(value) => output.push_str(value),
            TemplateValue::Integer(value) => write!(output, "{value}").expect("String cannot fail"),
            TemplateValue::Boolean(value) => write!(output, "{value}").expect("String cannot fail"),
            TemplateValue::SecretReference(value) => output.push_str(value),
            TemplateValue::Secret(_) => {
                return Err(RenderError::SecretValue {
                    field: bounded_name(name),
                });
            }
        }
        cursor = close + 2;
    }
    if body[cursor..].contains('}') {
        return Err(RenderError::MalformedPlaceholder);
    }
    output.push_str(&body[cursor..]);
    Ok(output)
}

fn digest_effective_inputs(
    values: &BTreeMap<String, TemplateValue>,
    effective_values: &BTreeMap<String, EffectiveValue>,
) -> String {
    let mut canonical = Vec::new();
    for (name, value) in values {
        let source = effective_values
            .get(name)
            .map(|effective| effective.source)
            .expect("resolved values have effective metadata");
        push_bytes(&mut canonical, name.as_bytes());
        canonical.push(match source {
            ValueSource::Input => 0,
            ValueSource::Default => 1,
        });
        push_value(&mut canonical, value);
    }
    sha256_hex(&canonical)
}

fn push_bytes(target: &mut Vec<u8>, value: &[u8]) {
    target.extend_from_slice(&(value.len() as u64).to_be_bytes());
    target.extend_from_slice(value);
}

fn push_value(target: &mut Vec<u8>, value: &TemplateValue) {
    match value {
        TemplateValue::String(value) => {
            target.push(b's');
            push_bytes(target, value.as_bytes());
        }
        TemplateValue::Integer(value) => {
            target.push(b'i');
            target.extend_from_slice(&value.to_be_bytes());
        }
        TemplateValue::Boolean(value) => {
            target.push(b'b');
            target.push(u8::from(*value));
        }
        TemplateValue::SecretReference(value) => {
            target.push(b'r');
            push_bytes(target, value.as_bytes());
        }
        TemplateValue::Secret(value) => {
            target.push(b'x');
            push_bytes(target, value.as_bytes());
        }
    }
}

fn is_identifier(value: &str) -> bool {
    let mut characters = value.chars();
    let Some(first) = characters.next() else {
        return false;
    };
    (first == '_' || first.is_ascii_alphabetic())
        && characters.all(|character| character == '_' || character.is_ascii_alphanumeric())
}

fn bounded_name(value: &str) -> String {
    value.chars().take(MAX_ERROR_FIELD_LENGTH).collect()
}

/// Three-way result for a generated output update.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateDecision {
    Unchanged,
    Updated,
    Conflict,
}

/// Compatibility alias for three-way callers.
pub type ThreeWayDecision = UpdateDecision;

/// Decide whether a generated output can be updated without overwriting edits.
pub fn decide_update(
    previous_base: &str,
    current_user: &str,
    new_rendered: &str,
) -> UpdateDecision {
    if current_user == new_rendered || previous_base == new_rendered {
        UpdateDecision::Unchanged
    } else if current_user == previous_base {
        UpdateDecision::Updated
    } else {
        UpdateDecision::Conflict
    }
}

/// Explicitly named alias for [`decide_update`].
pub fn three_way_update(
    previous_base: &str,
    current_user: &str,
    new_rendered: &str,
) -> UpdateDecision {
    decide_update(previous_base, current_user, new_rendered)
}

/// Explicitly named alias for [`decide_update`].
pub fn decide_three_way_update(
    previous_base: &str,
    current_user: &str,
    new_rendered: &str,
) -> UpdateDecision {
    decide_update(previous_base, current_user, new_rendered)
}

fn sha256_hex(data: &[u8]) -> String {
    const INITIAL: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    const ROUND: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];

    let bit_length = (data.len() as u64).wrapping_mul(8);
    let padded_length = ((data.len() + 9).div_ceil(64)) * 64;
    let mut padded = Vec::with_capacity(padded_length);
    padded.extend_from_slice(data);
    padded.push(0x80);
    padded.resize(padded_length - 8, 0);
    padded.extend_from_slice(&bit_length.to_be_bytes());

    let mut state = INITIAL;
    for chunk in padded.chunks_exact(64) {
        let mut schedule = [0u32; 64];
        for (index, bytes) in chunk.chunks_exact(4).take(16).enumerate() {
            schedule[index] = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        }
        for index in 16..64 {
            let s0 = schedule[index - 15].rotate_right(7)
                ^ schedule[index - 15].rotate_right(18)
                ^ (schedule[index - 15] >> 3);
            let s1 = schedule[index - 2].rotate_right(17)
                ^ schedule[index - 2].rotate_right(19)
                ^ (schedule[index - 2] >> 10);
            schedule[index] = schedule[index - 16]
                .wrapping_add(s0)
                .wrapping_add(schedule[index - 7])
                .wrapping_add(s1);
        }

        let mut working = state;
        for index in 0..64 {
            let s1 = working[4].rotate_right(6)
                ^ working[4].rotate_right(11)
                ^ working[4].rotate_right(25);
            let choice = (working[4] & working[5]) ^ ((!working[4]) & working[6]);
            let temp1 = working[7]
                .wrapping_add(s1)
                .wrapping_add(choice)
                .wrapping_add(ROUND[index])
                .wrapping_add(schedule[index]);
            let s0 = working[0].rotate_right(2)
                ^ working[0].rotate_right(13)
                ^ working[0].rotate_right(22);
            let majority =
                (working[0] & working[1]) ^ (working[0] & working[2]) ^ (working[1] & working[2]);
            let temp2 = s0.wrapping_add(majority);
            working[7] = working[6];
            working[6] = working[5];
            working[5] = working[4];
            working[4] = working[3].wrapping_add(temp1);
            working[3] = working[2];
            working[2] = working[1];
            working[1] = working[0];
            working[0] = temp1.wrapping_add(temp2);
        }
        for index in 0..8 {
            state[index] = state[index].wrapping_add(working[index]);
        }
    }

    let mut digest = String::with_capacity(64);
    for word in state {
        write!(digest, "{word:08x}").expect("String cannot fail");
    }
    digest
}

#[cfg(test)]
mod tests {
    use super::*;

    fn definition(body: &str, fields: Vec<TemplateField>) -> TemplateDefinition {
        TemplateDefinition {
            id: "template:test".into(),
            revision: "revision-1".into(),
            source_revision: "source-1".into(),
            renderer_version: "renderer-1".into(),
            output_path: "generated/config.txt".into(),
            body: body.into(),
            fields,
            fixed_invariants: vec!["protocol_version".into()],
        }
    }

    fn string_field(name: &str, required: bool, default: Option<&str>) -> TemplateField {
        TemplateField {
            name: name.into(),
            kind: TemplateFieldKind::String,
            required,
            default: default.map(|value| TemplateValue::String(value.into())),
            example: Some(TemplateValue::String("example".into())),
        }
    }

    #[test]
    fn renders_typed_values_defaults_and_redacted_secret_metadata() {
        let template = definition(
            "name={{name}} count={{count}} enabled={{enabled}} key={{key}}",
            vec![
                string_field("name", true, None),
                TemplateField {
                    name: "count".into(),
                    kind: TemplateFieldKind::Integer,
                    required: true,
                    default: None,
                    example: Some(TemplateValue::Integer(3)),
                },
                TemplateField {
                    name: "enabled".into(),
                    kind: TemplateFieldKind::Boolean,
                    required: false,
                    default: Some(TemplateValue::Boolean(true)),
                    example: Some(TemplateValue::Boolean(false)),
                },
                TemplateField {
                    name: "key".into(),
                    kind: TemplateFieldKind::SecretReference,
                    required: true,
                    default: None,
                    example: Some(TemplateValue::SecretReference(
                        "secret://example/key".into(),
                    )),
                },
            ],
        );
        let mut input = RenderInput::new();
        input.insert("name".into(), TemplateValue::String("Ada".into()));
        input.insert("count".into(), TemplateValue::Integer(7));
        input.insert(
            "key".into(),
            TemplateValue::SecretReference("secret://vault/api".into()),
        );

        let rendered = render_template(&template, &input).expect("valid template");

        assert_eq!(
            rendered.content,
            "name=Ada count=7 enabled=true key=secret://vault/api"
        );
        assert_eq!(
            rendered.output_digest,
            sha256_hex(rendered.content.as_bytes())
        );
        assert_eq!(rendered.effective_values["name"].source, ValueSource::Input);
        assert_eq!(
            rendered.effective_values["enabled"].source,
            ValueSource::Default
        );
        assert_eq!(rendered.effective_values["key"].value, REDACTED_SECRET);
        assert!(rendered.effective_values["key"].is_redacted());
        assert!(!format!("{:?}", rendered.effective_values).contains("vault/api"));
    }

    #[test]
    fn output_digest_is_known_and_render_is_reproducible() {
        let template = definition("hello", Vec::new());
        let first = render_template(&template, RenderInput::new()).expect("valid template");
        let second = render_template(&template, RenderInput::new()).expect("valid template");

        assert_eq!(first, second);
        assert_eq!(
            first.output_digest,
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
        );
        assert_eq!(first.provenance.template_revision, "revision-1");
    }

    #[test]
    fn rejects_unknown_missing_secret_and_fixed_substitutions() {
        let template = definition(
            "{{name}} {{unknown}} {{protocol_version}}",
            vec![string_field("name", true, None)],
        );
        let mut input = RenderInput::new();
        input.insert("name".into(), TemplateValue::Secret("do-not-leak".into()));
        let error = render_template(&template, &input).expect_err("secret must fail");
        assert!(matches!(error, RenderError::SecretValue { .. }));
        assert!(!error.to_string().contains("do-not-leak"));

        let missing = render_template(&template, RenderInput::new()).expect_err("name is required");
        assert!(matches!(missing, RenderError::MissingRequiredField { .. }));

        let mut fixed = RenderInput::new();
        fixed.insert(
            "protocol_version".into(),
            TemplateValue::String("v1".into()),
        );
        let fixed_error = render_template(
            &definition("{{name}}", vec![string_field("name", true, None)]),
            &fixed,
        )
        .expect_err("fixed invariant must not be supplied");
        assert!(matches!(
            fixed_error,
            RenderError::FixedInvariantSubstitution { .. }
        ));
    }

    #[test]
    fn rejects_unknown_placeholders_and_unsafe_paths() {
        let mut template = definition("{{name}}", vec![string_field("name", true, None)]);
        template.output_path = "../escape.txt".into();
        let path_error =
            render_template(&template, RenderInput::new()).expect_err("path traversal");
        assert_eq!(path_error, RenderError::InvalidOutputPath);

        template.output_path = "safe.txt".into();
        template.body = "{{unknown}}".into();
        let mut input = RenderInput::new();
        input.insert("name".into(), TemplateValue::String("Ada".into()));
        let unknown = render_template(&template, &input).expect_err("unknown placeholder");
        assert!(matches!(unknown, RenderError::UnknownPlaceholder { .. }));

        template.body = "{{name".into();
        let malformed = render_template(&template, &input).expect_err("malformed placeholder");
        assert_eq!(malformed, RenderError::MalformedPlaceholder);
    }

    #[test]
    fn three_way_update_preserves_user_edits_as_conflicts() {
        assert_eq!(
            decide_update("old", "old", "old"),
            UpdateDecision::Unchanged
        );
        assert_eq!(decide_update("old", "old", "new"), UpdateDecision::Updated);
        assert_eq!(
            decide_update("old", "edited", "old"),
            UpdateDecision::Unchanged
        );
        assert_eq!(
            decide_update("old", "edited", "new"),
            UpdateDecision::Conflict
        );
        assert_eq!(
            decide_update("old", "edited", "edited"),
            UpdateDecision::Unchanged
        );
    }
}
