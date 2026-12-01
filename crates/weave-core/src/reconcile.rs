//! Pure planning for revision-pinned structural reconciliation.
//!
//! This module only validates caller-owned values and returns plan data. It
//! never reads or writes source, resolves paths, contacts a service, or reads
//! the clock. A later executor must revalidate every preimage before writing.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as FmtWrite;

/// A source snapshot and the exact digest pinned for each known path.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PinnedSource {
    pub revision: String,
    pub preimages: BTreeMap<String, String>,
}

impl PinnedSource {
    pub fn new(revision: impl Into<String>, preimages: BTreeMap<String, String>) -> Self {
        Self {
            revision: revision.into(),
            preimages,
        }
    }

    /// Alias for callers that describe the map by its path-oriented role.
    pub fn path_digests(&self) -> &BTreeMap<String, String> {
        &self.preimages
    }
}

/// A deterministic, structural replacement recipe.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StructuralRecipe {
    pub id: String,
    pub revision: String,
    pub input_paths: Vec<String>,
    pub output_path: String,
    pub replacement_digest: String,
    pub dependency_recipe_ids: Vec<String>,
    pub equivalence_claim: bool,
}

/// Plan state. Only ready plans may be considered by a future executor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlanStatus {
    Ready,
    Stale,
    Blocked,
}

/// Compatibility name for callers that use the reconciliation-specific term.
pub type ReconcileStatus = PlanStatus;

/// One ordered file replacement proposed by a recipe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanChange {
    pub recipe_id: String,
    pub recipe_revision: String,
    pub input_paths: Vec<String>,
    pub path: String,
    pub preimage_digest: String,
    pub replacement_digest: String,
}

/// Compatibility names for the plan operation.
pub type ReconcileChange = PlanChange;
pub type PlannedChange = PlanChange;

/// Deterministic output of [`plan_reconciliation`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReconcilePlan {
    pub plan_id: String,
    pub source_revision: String,
    pub recipe_revisions: BTreeMap<String, String>,
    pub standard_revision: String,
    pub changes: Vec<PlanChange>,
    pub blockers: Vec<String>,
    pub status: PlanStatus,
}

impl ReconcilePlan {
    /// Return the stable SHA-256 digest of plan content, excluding its derived ID.
    pub fn digest(&self) -> String {
        let mut encoded = String::new();
        write_field(&mut encoded, &self.source_revision);
        write_field(&mut encoded, &self.standard_revision);
        encoded.push_str("recipes\n");
        for (id, revision) in &self.recipe_revisions {
            write_field(&mut encoded, id);
            write_field(&mut encoded, revision);
        }
        encoded.push_str("changes\n");
        for change in &self.changes {
            write_field(&mut encoded, &change.recipe_id);
            write_field(&mut encoded, &change.recipe_revision);
            for input in &change.input_paths {
                write_field(&mut encoded, input);
            }
            encoded.push_str("inputs-end\n");
            write_field(&mut encoded, &change.path);
            write_field(&mut encoded, &change.preimage_digest);
            write_field(&mut encoded, &change.replacement_digest);
        }
        encoded.push_str("blockers\n");
        for blocker in &self.blockers {
            write_field(&mut encoded, blocker);
        }
        encoded.push_str("status\n");
        encoded.push(match self.status {
            PlanStatus::Ready => 'r',
            PlanStatus::Stale => 's',
            PlanStatus::Blocked => 'b',
        });
        sha256_hex(encoded.as_bytes())
    }

    /// Alias for [`Self::digest`].
    pub fn plan_digest(&self) -> String {
        self.digest()
    }

    pub fn is_ready(&self) -> bool {
        self.status == PlanStatus::Ready
    }
}

/// Compare the current path digests to all pinned preimages.
///
/// A missing current path is stale. Extra current paths are irrelevant because
/// the source snapshot only pins paths used by this planner.
pub fn check_stale(source: &PinnedSource, current_path_digests: &BTreeMap<String, String>) -> bool {
    source
        .preimages
        .iter()
        .any(|(path, pinned)| current_path_digests.get(path) != Some(pinned))
}

/// Build a pure, deterministic reconciliation plan.
///
/// `current_path_digests` is the caller's current read-only snapshot. A stale
/// snapshot yields [`PlanStatus::Stale`], while invalid inputs and unresolved
/// policy data yield [`PlanStatus::Blocked`]. `unresolved_requirements` names
/// standard requirements that have not been resolved by the boundary service.
/// The planner never claims semantic equivalence, so a recipe with
/// `equivalence_claim` set is rejected.
pub fn plan_reconciliation(
    source: &PinnedSource,
    current_path_digests: &BTreeMap<String, String>,
    recipes: &[StructuralRecipe],
    standard_revision: &str,
    unresolved_requirements: &[String],
) -> ReconcilePlan {
    let mut blockers = Vec::new();

    if source.revision.trim().is_empty() {
        blockers.push("source revision is empty".to_owned());
    }
    validate_source(source, &mut blockers);

    let mut by_id = BTreeMap::new();
    let mut recipe_revisions = BTreeMap::new();
    for recipe in recipes {
        if recipe.id.trim().is_empty() {
            blockers.push("recipe id is empty".to_owned());
            continue;
        }
        if by_id.contains_key(&recipe.id) {
            blockers.push(format!("duplicate recipe: {}", recipe.id));
            continue;
        }
        by_id.insert(recipe.id.clone(), recipe);
        recipe_revisions
            .entry(recipe.id.clone())
            .and_modify(|revision: &mut String| {
                if recipe.revision < *revision {
                    *revision = recipe.revision.clone();
                }
            })
            .or_insert_with(|| recipe.revision.clone());
    }

    for recipe in by_id.values() {
        validate_recipe(recipe, source, &mut blockers);
    }

    if standard_revision.trim().is_empty() {
        blockers.push("standard revision is unresolved".to_owned());
    }
    let mut unresolved = unresolved_requirements.to_vec();
    unresolved.sort();
    unresolved.dedup();
    for requirement in unresolved {
        if requirement.trim().is_empty() {
            blockers.push("standard requirement is unresolved".to_owned());
        } else {
            blockers.push(format!("standard requirement is unresolved: {requirement}"));
        }
    }

    let order = dependency_order(&by_id, &mut blockers);
    let stale = check_stale(source, current_path_digests);

    blockers.sort();
    blockers.dedup();
    let status = if !blockers.is_empty() {
        PlanStatus::Blocked
    } else if stale {
        PlanStatus::Stale
    } else {
        PlanStatus::Ready
    };

    let changes = if status == PlanStatus::Blocked {
        Vec::new()
    } else {
        order
            .into_iter()
            .filter_map(|id| by_id.get(&id).map(|recipe| change_for(recipe, source)))
            .collect()
    };

    let mut plan = ReconcilePlan {
        plan_id: String::new(),
        source_revision: source.revision.clone(),
        recipe_revisions,
        standard_revision: standard_revision.to_owned(),
        changes,
        blockers,
        status,
    };
    plan.plan_id = format!("WEAVE-RCN-{}", plan.digest());
    plan
}

fn validate_source(source: &PinnedSource, blockers: &mut Vec<String>) {
    for (path, digest) in &source.preimages {
        if !is_safe_relative_path(path) {
            blockers.push(format!("unsafe source path: {path}"));
        }
        if !is_hex_digest(digest) {
            blockers.push(format!("invalid preimage digest for path: {path}"));
        }
    }
}

fn validate_recipe(recipe: &StructuralRecipe, source: &PinnedSource, blockers: &mut Vec<String>) {
    if recipe.revision.trim().is_empty() {
        blockers.push(format!("recipe revision is empty: {}", recipe.id));
    }
    if recipe.input_paths.is_empty() {
        blockers.push(format!("recipe has no inputs: {}", recipe.id));
    }
    let mut seen_inputs = BTreeSet::new();
    for path in &recipe.input_paths {
        if !is_safe_relative_path(path) {
            blockers.push(format!("unsafe input path: {path}"));
        }
        if !seen_inputs.insert(path) {
            blockers.push(format!("duplicate input path: {path}"));
        }
        if !source.preimages.contains_key(path) {
            blockers.push(format!("missing preimage for input path: {path}"));
        }
    }
    if !is_safe_relative_path(&recipe.output_path) {
        blockers.push(format!("unsafe output path: {}", recipe.output_path));
    }
    if !source.preimages.contains_key(&recipe.output_path) {
        blockers.push(format!(
            "missing preimage for output path: {}",
            recipe.output_path
        ));
    }
    if !is_hex_digest(&recipe.replacement_digest) {
        blockers.push(format!("invalid replacement digest: {}", recipe.id));
    }
    if recipe.equivalence_claim {
        blockers.push(format!("semantic equivalence is unclaimed: {}", recipe.id));
    }
}

fn change_for(recipe: &StructuralRecipe, source: &PinnedSource) -> PlanChange {
    PlanChange {
        recipe_id: recipe.id.clone(),
        recipe_revision: recipe.revision.clone(),
        input_paths: recipe.input_paths.clone(),
        path: recipe.output_path.clone(),
        preimage_digest: source
            .preimages
            .get(&recipe.output_path)
            .cloned()
            .unwrap_or_default(),
        replacement_digest: recipe.replacement_digest.clone(),
    }
}

fn dependency_order(
    recipes: &BTreeMap<String, &StructuralRecipe>,
    blockers: &mut Vec<String>,
) -> Vec<String> {
    let mut indegree = BTreeMap::new();
    let mut dependents: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for id in recipes.keys() {
        indegree.insert(id.clone(), 0usize);
        dependents.insert(id.clone(), BTreeSet::new());
    }

    for (id, recipe) in recipes {
        let mut dependencies = BTreeSet::new();
        for dependency in &recipe.dependency_recipe_ids {
            if !dependencies.insert(dependency.clone()) {
                blockers.push(format!("duplicate dependency {dependency} for recipe {id}"));
                continue;
            }
            if !recipes.contains_key(dependency) {
                blockers.push(format!("missing dependency {dependency} for recipe {id}"));
            } else {
                *indegree.get_mut(id).expect("recipe IDs initialized") += 1;
                dependents
                    .get_mut(dependency)
                    .expect("recipe IDs initialized")
                    .insert(id.clone());
            }
        }
    }

    let mut ready = indegree
        .iter()
        .filter_map(|(id, degree)| (*degree == 0).then_some(id.clone()))
        .collect::<BTreeSet<_>>();
    let mut order = Vec::with_capacity(recipes.len());
    while let Some(id) = ready.pop_first() {
        order.push(id.clone());
        for dependent in dependents.get(&id).into_iter().flatten() {
            let degree = indegree
                .get_mut(dependent)
                .expect("dependent IDs initialized");
            *degree -= 1;
            if *degree == 0 {
                ready.insert(dependent.clone());
            }
        }
    }

    if order.len() != recipes.len() {
        blockers.push("recipe dependency cycle".to_owned());
    }
    order
}

fn is_safe_relative_path(path: &str) -> bool {
    if path.is_empty()
        || path.starts_with('/')
        || path.starts_with('\\')
        || path.contains('\\')
        || path.bytes().any(|byte| byte == 0)
    {
        return false;
    }
    let mut components = path.split('/');
    let Some(first) = components.next() else {
        return false;
    };
    if first.is_empty() || first == "." || first == ".." || first.ends_with(':') {
        return false;
    }
    components.all(|component| !component.is_empty() && component != "." && component != "..")
}

fn is_hex_digest(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn write_field(output: &mut String, value: &str) {
    writeln!(output, "{}:{value}", value.len()).expect("String cannot fail");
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

    const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    const C: &str = "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";

    fn source() -> PinnedSource {
        PinnedSource::new(
            "source-1",
            BTreeMap::from([
                ("src/base.rs".into(), A.into()),
                ("src/output.rs".into(), B.into()),
            ]),
        )
    }

    fn recipe(id: &str) -> StructuralRecipe {
        StructuralRecipe {
            id: id.into(),
            revision: format!("{id}-r1"),
            input_paths: vec!["src/base.rs".into()],
            output_path: "src/output.rs".into(),
            replacement_digest: C.into(),
            dependency_recipe_ids: Vec::new(),
            equivalence_claim: false,
        }
    }

    fn plan(
        source: &PinnedSource,
        current: &BTreeMap<String, String>,
        recipes: &[StructuralRecipe],
        standard: &str,
        unresolved: &[String],
    ) -> ReconcilePlan {
        plan_reconciliation(source, current, recipes, standard, unresolved)
    }

    #[test]
    fn ready_plan_is_ordered_and_has_stable_digest() {
        let source = source();
        let current = source.preimages.clone();
        let first = plan(
            &source,
            &current,
            &[recipe("z"), recipe("a")],
            "standard-1",
            &[],
        );
        let second = plan(
            &source,
            &current,
            &[recipe("a"), recipe("z")],
            "standard-1",
            &[],
        );

        assert_eq!(first.status, PlanStatus::Ready);
        assert_eq!(first.changes[0].recipe_id, "a");
        assert_eq!(first.changes[1].recipe_id, "z");
        assert_eq!(first.plan_id, second.plan_id);
        assert_eq!(first.digest(), second.digest());
        assert_eq!(first.plan_id, format!("WEAVE-RCN-{}", first.digest()));
    }

    #[test]
    fn stale_current_digest_fails_closed() {
        let source = source();
        let mut current = source.preimages.clone();
        current.insert("src/base.rs".into(), C.into());
        assert!(check_stale(&source, &current));
        let plan = plan(&source, &current, &[recipe("one")], "standard-1", &[]);
        assert_eq!(plan.status, PlanStatus::Stale);
        assert!(!plan.is_ready());
    }

    #[test]
    fn unsafe_paths_and_missing_preimages_block() {
        let mut source = source();
        source.preimages.insert("../escape.rs".into(), A.into());
        let mut bad = recipe("bad");
        bad.input_paths = vec!["../escape.rs".into(), "src/missing.rs".into()];
        let current = source.preimages.clone();
        let plan = plan(&source, &current, &[bad], "standard-1", &[]);
        assert_eq!(plan.status, PlanStatus::Blocked);
        assert!(plan
            .blockers
            .iter()
            .any(|blocker| blocker.contains("unsafe")));
        assert!(plan
            .blockers
            .iter()
            .any(|blocker| blocker.contains("missing preimage")));
        assert!(plan.changes.is_empty());
    }

    #[test]
    fn missing_dependencies_and_cycles_block() {
        let source = source();
        let current = source.preimages.clone();
        let mut missing = recipe("missing");
        missing.dependency_recipe_ids = vec!["no-such-recipe".into()];
        let missing_plan = plan(&source, &current, &[missing], "standard-1", &[]);
        assert_eq!(missing_plan.status, PlanStatus::Blocked);
        assert!(missing_plan
            .blockers
            .iter()
            .any(|blocker| blocker.contains("missing dependency")));

        let mut first = recipe("first");
        first.dependency_recipe_ids = vec!["second".into()];
        let mut second = recipe("second");
        second.dependency_recipe_ids = vec!["first".into()];
        let cycle = plan(&source, &current, &[first, second], "standard-1", &[]);
        assert_eq!(cycle.status, PlanStatus::Blocked);
        assert!(cycle
            .blockers
            .iter()
            .any(|blocker| blocker.contains("dependency cycle")));
    }

    #[test]
    fn unresolved_requirements_and_equivalence_claim_block() {
        let source = source();
        let current = source.preimages.clone();
        let unresolved = vec!["check-format".into()];
        let planned = plan(
            &source,
            &current,
            &[recipe("one")],
            "standard-1",
            &unresolved,
        );
        assert_eq!(planned.status, PlanStatus::Blocked);
        assert!(planned
            .blockers
            .iter()
            .any(|blocker| blocker.contains("standard requirement")));

        let mut claiming = recipe("claiming");
        claiming.equivalence_claim = true;
        let claim_plan = plan(&source, &current, &[claiming], "standard-1", &[]);
        assert_eq!(claim_plan.status, PlanStatus::Blocked);
    }
}
