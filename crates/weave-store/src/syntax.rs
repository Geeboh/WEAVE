use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};

use crate::{sha256_hex, Store, StoreError};

pub const MAX_SYNTAX_INPUT_BYTES: usize = 4 * 1024 * 1024;
const MAX_SYNTAX_ENTRIES: usize = 256;
const MAX_ISSUES: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyntaxLanguage {
    JavaScript,
    TypeScript,
    Jsx,
    Tsx,
    Unknown,
}

impl SyntaxLanguage {
    pub fn from_path(path: &str) -> Self {
        match path
            .rsplit('.')
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str()
        {
            "js" | "mjs" | "cjs" => Self::JavaScript,
            "ts" => Self::TypeScript,
            "jsx" => Self::Jsx,
            "tsx" => Self::Tsx,
            _ => Self::Unknown,
        }
    }

    fn storage_name(self) -> &'static str {
        match self {
            Self::JavaScript => "javascript",
            Self::TypeScript => "typescript",
            Self::Jsx => "jsx",
            Self::Tsx => "tsx",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyntaxCoverage {
    Complete,
    Degraded,
    Unsupported,
}

impl SyntaxCoverage {
    fn storage_name(self) -> &'static str {
        match self {
            Self::Complete => "complete",
            Self::Degraded => "degraded",
            Self::Unsupported => "unsupported",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyntaxSymbol {
    pub kind: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyntaxReport {
    pub language: SyntaxLanguage,
    pub coverage: SyntaxCoverage,
    pub adapter: String,
    pub raw_sha256: String,
    pub normalized_fingerprint: String,
    pub imports: Vec<String>,
    pub exports: Vec<String>,
    pub symbols: Vec<SyntaxSymbol>,
    pub issues: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CandidateFamily {
    pub family_id: String,
    pub language: SyntaxLanguage,
    pub normalized_fingerprint: String,
    pub revision_ids: Vec<String>,
}

pub fn extract_syntax(path: &str, bytes: &[u8]) -> SyntaxReport {
    let language = SyntaxLanguage::from_path(path);
    let raw_sha256 = sha256_hex(bytes);
    if language == SyntaxLanguage::Unknown {
        return unsupported(language, raw_sha256, "unsupported file extension");
    }
    if bytes.len() > MAX_SYNTAX_INPUT_BYTES {
        return unsupported(language, raw_sha256, "input exceeds syntax byte limit");
    }
    let source = String::from_utf8_lossy(bytes);
    let tokens = tokenize(&source);
    let mut issues = Vec::new();
    check_delimiters(&tokens, &mut issues);
    let imports = bounded_names(imports(&tokens));
    let exports = bounded_names(exports(&tokens));
    let symbols = bounded_symbols(symbols(&tokens));
    let normalized = normalize_tokens(&tokens);
    let normalized_fingerprint = sha256_hex(normalized.as_bytes());
    if tokens.iter().any(|token| token.starts_with('\0')) {
        issues.push("unrecognized token sequence".to_owned());
    }
    issues.truncate(MAX_ISSUES);
    SyntaxReport {
        language,
        coverage: SyntaxCoverage::Degraded,
        adapter: "lexical-fallback/1".to_owned(),
        raw_sha256,
        normalized_fingerprint,
        imports,
        exports,
        symbols,
        issues,
    }
}

impl Store {
    pub fn index_syntax(
        &mut self,
        revision_id: &str,
        path: &str,
        bytes: &[u8],
    ) -> Result<SyntaxReport, StoreError> {
        let revision = self
            .get_revision(revision_id)?
            .ok_or_else(|| StoreError::AssetNotFound(revision_id.to_owned()))?;
        let report = extract_syntax(path, bytes);
        if report.raw_sha256 != revision.manifest.object_digest() {
            return Err(StoreError::ObjectDigestMismatch {
                expected: revision.manifest.object_digest().to_owned(),
                actual: report.raw_sha256.clone(),
            });
        }
        let report_json = serde_json::to_string(&report)?;
        let analysis_id = sha256_hex(
            format!(
                "{}\0{}\0{}",
                revision_id, report.adapter, report.normalized_fingerprint
            )
            .as_bytes(),
        );
        let family_id = sha256_hex(
            format!(
                "{}\0{}",
                report.language.storage_name(),
                report.normalized_fingerprint
            )
            .as_bytes(),
        );
        let now = super::unix_timestamp()?;
        let transaction = self.connection.transaction()?;
        transaction.execute(
            "INSERT OR IGNORE INTO syntax_analyses(
                analysis_id, revision_id, language, coverage, adapter, raw_sha256,
                normalized_fingerprint, report_json, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            rusqlite::params![
                analysis_id,
                revision_id,
                report.language.storage_name(),
                report.coverage.storage_name(),
                report.adapter,
                report.raw_sha256,
                report.normalized_fingerprint,
                report_json,
                now,
            ],
        )?;
        transaction.execute(
            "INSERT OR IGNORE INTO candidate_families(
                family_id, language, normalized_fingerprint, created_at
             ) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![
                family_id,
                report.language.storage_name(),
                report.normalized_fingerprint,
                now
            ],
        )?;
        transaction.execute(
            "INSERT OR IGNORE INTO syntax_family_members(family_id, analysis_id, revision_id)
             VALUES (?1, ?2, ?3)",
            rusqlite::params![family_id, analysis_id, revision_id],
        )?;
        transaction.commit()?;
        Ok(report)
    }

    pub fn candidate_family(&self, family_id: &str) -> Result<Option<CandidateFamily>, StoreError> {
        let Some((language, fingerprint)) = self
            .connection
            .query_row(
                "SELECT language, normalized_fingerprint FROM candidate_families WHERE family_id = ?1",
                rusqlite::params![family_id],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
            )
            .optional()?
        else {
            return Ok(None);
        };
        let mut statement = self.connection.prepare(
            "SELECT revision_id FROM syntax_family_members
             WHERE family_id = ?1 ORDER BY revision_id",
        )?;
        let revision_ids = statement
            .query_map(rusqlite::params![family_id], |row| row.get(0))?
            .collect::<Result<Vec<String>, _>>()?;
        let language = match language.as_str() {
            "javascript" => SyntaxLanguage::JavaScript,
            "typescript" => SyntaxLanguage::TypeScript,
            "jsx" => SyntaxLanguage::Jsx,
            "tsx" => SyntaxLanguage::Tsx,
            _ => SyntaxLanguage::Unknown,
        };
        Ok(Some(CandidateFamily {
            family_id: family_id.to_owned(),
            language,
            normalized_fingerprint: fingerprint,
            revision_ids,
        }))
    }
}

fn unsupported(language: SyntaxLanguage, raw_sha256: String, issue: &str) -> SyntaxReport {
    SyntaxReport {
        language,
        coverage: SyntaxCoverage::Unsupported,
        adapter: "lexical-fallback/1".to_owned(),
        raw_sha256,
        normalized_fingerprint: String::new(),
        imports: Vec::new(),
        exports: Vec::new(),
        symbols: Vec::new(),
        issues: vec![issue.to_owned()],
    }
}

fn tokenize(source: &str) -> Vec<String> {
    let bytes = source.as_bytes();
    let mut tokens = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            byte if byte.is_ascii_whitespace() => index += 1,
            b'/' if bytes.get(index + 1) == Some(&b'/') => {
                index += 2;
                while index < bytes.len() && bytes[index] != b'\n' {
                    index += 1;
                }
            }
            b'/' if bytes.get(index + 1) == Some(&b'*') => {
                index += 2;
                while index + 1 < bytes.len() && !(bytes[index] == b'*' && bytes[index + 1] == b'/')
                {
                    index += 1;
                }
                index = (index + 2).min(bytes.len());
            }
            b'\'' | b'"' | b'`' => {
                let quote = bytes[index];
                let start = index + 1;
                index += 1;
                while index < bytes.len() {
                    if bytes[index] == b'\\' {
                        index = (index + 2).min(bytes.len());
                        continue;
                    }
                    if bytes[index] == quote {
                        index += 1;
                        break;
                    }
                    index += 1;
                }
                let end = if index > start && bytes.get(index - 1) == Some(&quote) {
                    index - 1
                } else {
                    index
                };
                tokens.push(format!("\0string:{}", sha256_hex(&bytes[start..end])));
            }
            byte if byte.is_ascii_digit() => {
                let start = index;
                index += 1;
                while index < bytes.len()
                    && (bytes[index].is_ascii_alphanumeric()
                        || bytes[index] == b'.'
                        || bytes[index] == b'_')
                {
                    index += 1;
                }
                tokens.push(format!("\0number:{}", &source[start..index]));
            }
            byte if byte.is_ascii_alphabetic() || byte == b'_' || byte == b'$' => {
                let start = index;
                index += 1;
                while index < bytes.len()
                    && (bytes[index].is_ascii_alphanumeric()
                        || bytes[index] == b'_'
                        || bytes[index] == b'$')
                {
                    index += 1;
                }
                tokens.push(source[start..index].to_owned());
            }
            _ => {
                let start = index;
                index += 1;
                if index < bytes.len()
                    && matches!(
                        (bytes[start], bytes[index]),
                        (b'=', b'=')
                            | (b'!', b'=')
                            | (b'=', b'>')
                            | (b'&', b'&')
                            | (b'|', b'|')
                            | (b'+', b'+')
                            | (b'-', b'-')
                    )
                {
                    index += 1;
                }
                tokens.push(source[start..index].to_owned());
            }
        }
    }
    tokens
}

fn normalize_tokens(tokens: &[String]) -> String {
    const KEYWORDS: &[&str] = &[
        "as",
        "async",
        "await",
        "case",
        "catch",
        "class",
        "const",
        "default",
        "else",
        "export",
        "extends",
        "finally",
        "for",
        "from",
        "function",
        "if",
        "import",
        "in",
        "interface",
        "let",
        "new",
        "of",
        "return",
        "switch",
        "throw",
        "try",
        "type",
        "var",
        "while",
        "with",
        "yield",
    ];
    tokens
        .iter()
        .map(|token| {
            if token.starts_with('\0') {
                token.as_str()
            } else if KEYWORDS.contains(&token.as_str()) {
                token.as_str()
            } else if token
                .as_bytes()
                .first()
                .is_some_and(u8::is_ascii_alphabetic)
                || token.starts_with('_')
                || token.starts_with('$')
            {
                "\0identifier"
            } else {
                token.as_str()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn imports(tokens: &[String]) -> Vec<String> {
    let mut values = Vec::new();
    for index in 0..tokens.len() {
        if tokens[index] != "import" {
            continue;
        }
        for token in tokens.iter().skip(index + 1).take(12) {
            if token.starts_with("\0string") {
                values.push(token.clone());
                break;
            }
            if token == ";" {
                break;
            }
        }
    }
    values
}

fn exports(tokens: &[String]) -> Vec<String> {
    let mut values = Vec::new();
    for index in 0..tokens.len() {
        if tokens[index] != "export" {
            continue;
        }
        let name = tokens
            .get(index + 1)
            .cloned()
            .unwrap_or_else(|| "default".to_owned());
        values.push(name);
    }
    values
}

fn symbols(tokens: &[String]) -> Vec<SyntaxSymbol> {
    let mut values = Vec::new();
    for index in 0..tokens.len() {
        let Some(kind) = tokens.get(index) else {
            continue;
        };
        let kind = match kind.as_str() {
            "function" | "class" | "interface" | "type" | "enum" => kind,
            "const" | "let" | "var" => "variable",
            _ => continue,
        };
        if let Some(name) = tokens
            .get(index + 1)
            .filter(|value| !value.starts_with('\0'))
        {
            values.push(SyntaxSymbol {
                kind: kind.to_owned(),
                name: name.to_owned(),
            });
        }
    }
    values
}

fn bounded_names(mut values: Vec<String>) -> Vec<String> {
    values.sort();
    values.dedup();
    values.truncate(MAX_SYNTAX_ENTRIES);
    values
}

fn bounded_symbols(mut values: Vec<SyntaxSymbol>) -> Vec<SyntaxSymbol> {
    values.sort_by(|left, right| left.kind.cmp(&right.kind).then(left.name.cmp(&right.name)));
    values.dedup();
    values.truncate(MAX_SYNTAX_ENTRIES);
    values
}

fn check_delimiters(tokens: &[String], issues: &mut Vec<String>) {
    let mut stack = Vec::new();
    for token in tokens {
        match token.as_str() {
            "(" | "[" | "{" => stack.push(token.as_str()),
            ")" | "]" | "}" => {
                let expected = match token.as_str() {
                    ")" => "(",
                    "]" => "[",
                    _ => "{",
                };
                if stack.pop() != Some(expected) {
                    issues.push("unbalanced delimiters".to_owned());
                    break;
                }
            }
            _ => {}
        }
    }
    if !stack.is_empty() {
        issues.push("unclosed delimiter".to_owned());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_source_bound_facts_and_stable_fingerprint() {
        let first = extract_syntax(
            "example.ts",
            br#"import x from 'x'; export function add(a: number) { return a + 1; }"#,
        );
        let second = extract_syntax(
            "other.ts",
            br#"// comment
import y from 'x'; export function add(value: number) { return value + 1; }"#,
        );
        let changed_literal = extract_syntax(
            "changed.ts",
            br#"import z from 'x'; export function add(value: number) { return value + 2; }"#,
        );
        assert_eq!(first.language, SyntaxLanguage::TypeScript);
        assert_eq!(first.coverage, SyntaxCoverage::Degraded);
        assert!(first.imports[0].starts_with("\0string:"));
        assert_eq!(first.exports, vec!["function"]);
        assert_ne!(first.raw_sha256, second.raw_sha256);
        assert_eq!(first.normalized_fingerprint, second.normalized_fingerprint);
        assert_ne!(
            first.normalized_fingerprint,
            changed_literal.normalized_fingerprint
        );
    }

    #[test]
    fn unsupported_and_oversized_inputs_are_explicit() {
        assert_eq!(
            extract_syntax("readme.md", b"text").coverage,
            SyntaxCoverage::Unsupported
        );
        assert_eq!(
            extract_syntax("large.js", &vec![b'x'; MAX_SYNTAX_INPUT_BYTES + 1]).coverage,
            SyntaxCoverage::Unsupported
        );
    }
    #[test]
    fn indexing_persists_one_candidate_family_per_normalized_shape() {
        let root = std::env::temp_dir().join(format!(
            "weave-syntax-{}-{}",
            std::process::id(),
            super::super::NEXT_STAGE_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        let bytes = br#"export function add(value) { return value + 1; }"#;
        let mut store = Store::open(&root).expect("open store");
        let manifest = crate::RevisionManifest::new(
            crate::MANIFEST_SCHEMA_VERSION,
            "syntax-asset",
            crate::sha256_hex(bytes),
            bytes.len() as u64,
            "test",
            "syntax-test",
            Some("example.ts".to_owned()),
            None,
            1,
            None,
            None,
            Vec::new(),
        )
        .expect("manifest");
        let revision = store.put_revision(&manifest, bytes).expect("publish");
        let report = store
            .index_syntax(&revision.revision_id, "example.ts", bytes)
            .expect("index");
        let family_id = crate::sha256_hex(
            format!(
                "{}\0{}",
                report.language.storage_name(),
                report.normalized_fingerprint
            )
            .as_bytes(),
        );
        let family = store
            .candidate_family(&family_id)
            .expect("family")
            .expect("family exists");
        assert_eq!(family.revision_ids, vec![revision.revision_id]);
        drop(store);
        std::fs::remove_dir_all(root).expect("remove test store");
    }
}
