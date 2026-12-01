use rusqlite::OptionalExtension;
use weave_core::templates::{
    RenderedTemplate, TemplateDefinition, TemplateField, TemplateFieldKind, TemplateValue,
};

use crate::{Store, StoreError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredTemplate {
    pub definition: TemplateDefinition,
    pub created_at: i64,
}

impl Store {
    pub fn record_template(
        &mut self,
        definition: &TemplateDefinition,
    ) -> Result<StoredTemplate, StoreError> {
        weave_core::templates::validate_template(definition).map_err(|_| {
            StoreError::InvalidManifest {
                field: "template",
                reason: "invalid template definition",
            }
        })?;
        let definition_json = serde_json::to_string(&template_json(definition))?;
        let created_at = crate::unix_timestamp()?;
        self.connection.execute(
            "INSERT OR IGNORE INTO template_definitions(template_id, revision, source_revision, renderer_version, output_path, definition_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            rusqlite::params![definition.id, definition.revision, definition.source_revision, definition.renderer_version, definition.output_path, definition_json, created_at],
        )?;
        Ok(StoredTemplate {
            definition: definition.clone(),
            created_at,
        })
    }

    pub fn get_template(
        &self,
        template_id: &str,
        revision: &str,
    ) -> Result<Option<StoredTemplate>, StoreError> {
        let Some(row) = self.connection.query_row(
            "SELECT definition_json, created_at FROM template_definitions WHERE template_id = ?1 AND revision = ?2",
            rusqlite::params![template_id, revision],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
        ).optional()? else { return Ok(None); };
        Ok(Some(StoredTemplate {
            definition: parse_template(&row.0)?,
            created_at: row.1,
        }))
    }

    pub fn record_template_render(
        &mut self,
        rendered: &RenderedTemplate,
    ) -> Result<(), StoreError> {
        let provenance_json = serde_json::to_string(&serde_json::json!({
            "template_id": rendered.provenance.template_id,
            "template_revision": rendered.provenance.template_revision,
            "source_revision": rendered.provenance.source_revision,
            "renderer_version": rendered.provenance.renderer_version,
            "output_path": rendered.provenance.output_path,
            "input_digest": rendered.provenance.input_digest,
        }))?;
        self.connection.execute(
            "INSERT OR IGNORE INTO template_renders(output_digest, template_id, template_revision, output_path, provenance_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            rusqlite::params![rendered.output_digest, rendered.provenance.template_id, rendered.provenance.template_revision, rendered.output_path, provenance_json, crate::unix_timestamp()?],
        )?;
        Ok(())
    }
}

fn template_json(definition: &TemplateDefinition) -> serde_json::Value {
    serde_json::json!({
        "id": definition.id,
        "revision": definition.revision,
        "source_revision": definition.source_revision,
        "renderer_version": definition.renderer_version,
        "output_path": definition.output_path,
        "body": definition.body,
        "fixed_invariants": definition.fixed_invariants,
        "fields": definition.fields.iter().map(|field| serde_json::json!({
            "name": field.name,
            "kind": field_kind_name(field.kind),
            "required": field.required,
            "default": field.default.as_ref().map(value_json),
            "example": field.example.as_ref().map(value_json),
        })).collect::<Vec<_>>(),
    })
}

fn value_json(value: &TemplateValue) -> serde_json::Value {
    match value {
        TemplateValue::String(value) => serde_json::json!({"kind":"string","value":value}),
        TemplateValue::Integer(value) => serde_json::json!({"kind":"integer","value":value}),
        TemplateValue::Boolean(value) => serde_json::json!({"kind":"boolean","value":value}),
        TemplateValue::SecretReference(value) => {
            serde_json::json!({"kind":"secret_reference","value":value})
        }
        TemplateValue::Secret(_) => serde_json::json!({"kind":"secret","value":"[REDACTED]"}),
    }
}

fn field_kind_name(kind: TemplateFieldKind) -> &'static str {
    match kind {
        TemplateFieldKind::String => "string",
        TemplateFieldKind::Integer => "integer",
        TemplateFieldKind::Boolean => "boolean",
        TemplateFieldKind::SecretReference => "secret_reference",
    }
}

fn parse_template(value: &str) -> Result<TemplateDefinition, StoreError> {
    let value: serde_json::Value = serde_json::from_str(value)?;
    let fields = value
        .get("fields")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| StoreError::CorruptStore("template fields missing".to_owned()))?
        .iter()
        .map(parse_field)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(TemplateDefinition {
        id: string_field(&value, "id")?,
        revision: string_field(&value, "revision")?,
        source_revision: string_field(&value, "source_revision")?,
        renderer_version: string_field(&value, "renderer_version")?,
        output_path: string_field(&value, "output_path")?,
        body: string_field(&value, "body")?,
        fields,
        fixed_invariants: value
            .get("fixed_invariants")
            .and_then(serde_json::Value::as_array)
            .unwrap_or(&Vec::new())
            .iter()
            .filter_map(serde_json::Value::as_str)
            .map(str::to_owned)
            .collect(),
    })
}

fn parse_field(value: &serde_json::Value) -> Result<TemplateField, StoreError> {
    let kind = match string_field(value, "kind")?.as_str() {
        "string" => TemplateFieldKind::String,
        "integer" => TemplateFieldKind::Integer,
        "boolean" => TemplateFieldKind::Boolean,
        "secret_reference" => TemplateFieldKind::SecretReference,
        _ => {
            return Err(StoreError::CorruptStore(
                "unknown template field kind".to_owned(),
            ))
        }
    };
    Ok(TemplateField {
        name: string_field(value, "name")?,
        kind,
        required: value
            .get("required")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false),
        default: parse_value(value.get("default"))?,
        example: parse_value(value.get("example"))?,
    })
}

fn parse_value(value: Option<&serde_json::Value>) -> Result<Option<TemplateValue>, StoreError> {
    let Some(value) = value.filter(|value| !value.is_null()) else {
        return Ok(None);
    };
    let kind = string_field(value, "kind")?;
    let parsed = match kind.as_str() {
        "string" => TemplateValue::String(string_field(value, "value")?),
        "integer" => TemplateValue::Integer(
            value
                .get("value")
                .and_then(serde_json::Value::as_i64)
                .ok_or_else(|| {
                    StoreError::CorruptStore("invalid integer template value".to_owned())
                })?,
        ),
        "boolean" => TemplateValue::Boolean(
            value
                .get("value")
                .and_then(serde_json::Value::as_bool)
                .ok_or_else(|| {
                    StoreError::CorruptStore("invalid boolean template value".to_owned())
                })?,
        ),
        "secret_reference" => TemplateValue::SecretReference(string_field(value, "value")?),
        _ => {
            return Err(StoreError::CorruptStore(
                "invalid template value kind".to_owned(),
            ))
        }
    };
    Ok(Some(parsed))
}

fn string_field(value: &serde_json::Value, field: &str) -> Result<String, StoreError> {
    value
        .get(field)
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| StoreError::CorruptStore(format!("template field {field} missing")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn template_definition_round_trips_without_secret_contents() {
        let root = std::env::temp_dir().join(format!("weave-template-{}", std::process::id()));
        let mut store = Store::open(&root).expect("open store");
        let definition = TemplateDefinition {
            id: "tpl".into(),
            revision: "a".repeat(64),
            source_revision: "b".repeat(64),
            renderer_version: "renderer-1".into(),
            output_path: "src/config.txt".into(),
            body: "name={{name}}".into(),
            fields: vec![TemplateField {
                name: "name".into(),
                kind: TemplateFieldKind::String,
                required: true,
                default: None,
                example: Some(TemplateValue::String("demo".into())),
            }],
            fixed_invariants: vec!["protocol".into()],
        };
        store.record_template(&definition).expect("record template");
        let found = store
            .get_template("tpl", &definition.revision)
            .expect("get template")
            .expect("template");
        assert_eq!(found.definition, definition);
        let root = store.root().to_owned();
        drop(store);
        std::fs::remove_dir_all(root).expect("remove store");
    }
}
