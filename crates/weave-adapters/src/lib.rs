//! Boundary contracts for future I/O adapters. No adapter is implemented here.
//! Implementations must enforce authorization, resource limits and redaction.

use weave_core::policy::AssetCandidate;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdapterError {
    pub code: &'static str,
    pub safe_message: String,
    pub retryable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectRef {
    pub sha256: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthorizedScope {
    pub scope_id: String,
    pub policy_digest: String,
    pub expires_at: u64,
}

/// Writes must verify the digest, stage atomically and never overwrite a digest.
pub trait ObjectStore {
    fn get(&self, object: &ObjectRef, scope: &AuthorizedScope) -> Result<Vec<u8>, AdapterError>;
    fn put(&mut self, bytes: &[u8], scope: &AuthorizedScope) -> Result<ObjectRef, AdapterError>;
}

/// Snapshot IDs pin all lookups. Never accept a mutable `latest` as apply evidence.
pub trait AssetCatalogue {
    fn lookup(
        &self,
        asset_id: &str,
        revision: &str,
        snapshot: &str,
        scope: &AuthorizedScope,
    ) -> Result<Option<AssetCandidate>, AdapterError>;
}

pub trait TokenCounter {
    fn tokenizer_id(&self) -> &str;
    fn count(&self, exact_output: &str) -> Result<usize, AdapterError>;
}

pub trait SandboxRunner {
    /// Recipe, input set and policy resolve to pinned immutable objects.
    /// A result handle is evidence only; it cannot authorize promotion itself.
    fn run(
        &mut self,
        recipe: &ObjectRef,
        input_set: &ObjectRef,
        scope: &AuthorizedScope,
    ) -> Result<ObjectRef, AdapterError>;
}

pub trait BackupEngine {
    fn snapshot(
        &mut self,
        consistent_checkpoint: &ObjectRef,
        scope: &AuthorizedScope,
    ) -> Result<ObjectRef, AdapterError>;
    fn verify_restore(
        &self,
        backup: &ObjectRef,
        isolated_destination: &AuthorizedScope,
    ) -> Result<ObjectRef, AdapterError>;
}
