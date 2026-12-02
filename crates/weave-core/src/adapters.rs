use std::collections::{BTreeSet, VecDeque};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinnedRef {
    pub remote: String,
    pub reference: String,
    pub commit: String,
    pub path: Option<String>,
    pub complete: bool,
}

pub fn validate_pinned_ref(reference: &PinnedRef) -> Result<(), &'static str> {
    if reference.remote.len() > 512
        || !(reference.remote.starts_with("https://") || reference.remote.starts_with("ssh://"))
    {
        return Err("unsupported remote");
    }
    if reference.reference.trim().is_empty()
        || reference.commit.len() != 40
        || !reference.commit.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err("ref or commit is not pinned");
    }
    if reference
        .path
        .as_deref()
        .is_some_and(|p| p.starts_with('/') || p.split('/').any(|part| part == ".."))
    {
        return Err("unsafe path");
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebProfile {
    pub allowed_origin: String,
    pub max_pages: usize,
    pub max_resources: usize,
    pub include_content: bool,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebResource {
    pub url: String,
    pub kind: String,
    pub bytes: u64,
    pub same_origin: bool,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebSelection {
    pub resources: Vec<WebResource>,
    pub content_excluded: bool,
    pub complete: bool,
    pub limitations: Vec<String>,
}

pub fn select_web_resources(profile: &WebProfile, candidates: &[WebResource]) -> WebSelection {
    let mut selected = Vec::new();
    let mut limitations = Vec::new();
    for resource in candidates {
        if selected.len() >= profile.max_resources {
            limitations.push("resource limit reached".into());
            break;
        }
        if !resource.same_origin {
            limitations.push("cross-origin resource excluded".into());
            continue;
        }
        if !profile.include_content && resource.kind == "content" {
            continue;
        }
        selected.push(resource.clone());
    }
    let pages = selected.iter().filter(|r| r.kind == "page").count();
    let complete =
        pages <= profile.max_pages && !limitations.iter().any(|l| l == "resource limit reached");
    WebSelection {
        resources: selected,
        content_excluded: !profile.include_content,
        complete,
        limitations,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentSummary {
    pub format: String,
    pub entries: usize,
    pub complete: bool,
    pub limitations: Vec<String>,
}
pub fn summarize_document(format: &str, entries: usize, max_entries: usize) -> DocumentSummary {
    DocumentSummary {
        format: format.to_owned(),
        entries: entries.min(max_entries),
        complete: entries <= max_entries,
        limitations: (entries > max_entries)
            .then(|| vec!["entry limit reached".into()])
            .unwrap_or_default(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphEdge {
    pub source: String,
    pub target: String,
    pub kind: String,
    pub resolved: bool,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Graph {
    pub nodes: BTreeSet<String>,
    pub edges: Vec<GraphEdge>,
    pub unresolved: Vec<String>,
}
pub fn normalize_graph(mut edges: Vec<GraphEdge>) -> Graph {
    edges.sort_by(|a, b| {
        (&a.source, &a.target, &a.kind, &a.resolved).cmp(&(
            &b.source,
            &b.target,
            &b.kind,
            &b.resolved,
        ))
    });
    edges.dedup();
    let mut nodes = BTreeSet::new();
    let mut unresolved = Vec::new();
    for edge in &edges {
        nodes.insert(edge.source.clone());
        nodes.insert(edge.target.clone());
        if !edge.resolved {
            unresolved.push(format!("{}->{}", edge.source, edge.target));
        }
    }
    Graph {
        nodes,
        edges,
        unresolved,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Closure {
    pub nodes: Vec<String>,
    pub unresolved: Vec<String>,
    pub limited: bool,
}
pub fn dependency_closure(graph: &Graph, root: &str, max_nodes: usize) -> Closure {
    let mut queue = VecDeque::from([root.to_owned()]);
    let mut seen = BTreeSet::new();
    let mut unresolved = Vec::new();
    while let Some(node) = queue.pop_front() {
        if !seen.insert(node.clone()) {
            continue;
        }
        if seen.len() > max_nodes {
            return Closure {
                nodes: seen.into_iter().take(max_nodes).collect(),
                unresolved,
                limited: true,
            };
        }
        for edge in graph.edges.iter().filter(|e| e.source == node) {
            if edge.resolved {
                queue.push_back(edge.target.clone());
            } else {
                unresolved.push(edge.target.clone());
            }
        }
    }
    Closure {
        nodes: seen.into_iter().collect(),
        unresolved,
        limited: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pinned_ref_rejects_unpinned_or_unsafe_inputs() {
        let r = PinnedRef {
            remote: "https://github.com/x/y".into(),
            reference: "main".into(),
            commit: "a".repeat(40),
            path: Some("src/lib.rs".into()),
            complete: true,
        };
        assert!(validate_pinned_ref(&r).is_ok());
        let mut bad = r;
        bad.path = Some("../secret".into());
        assert!(validate_pinned_ref(&bad).is_err());
    }
    #[test]
    fn web_selection_excludes_content_and_cross_origin() {
        let p = WebProfile {
            allowed_origin: "https://example.test".into(),
            max_pages: 1,
            max_resources: 3,
            include_content: false,
        };
        let r = select_web_resources(
            &p,
            &[
                WebResource {
                    url: "https://example.test".into(),
                    kind: "page".into(),
                    bytes: 1,
                    same_origin: true,
                },
                WebResource {
                    url: "https://other".into(),
                    kind: "script".into(),
                    bytes: 1,
                    same_origin: false,
                },
                WebResource {
                    url: "https://example.test/a".into(),
                    kind: "content".into(),
                    bytes: 1,
                    same_origin: true,
                },
            ],
        );
        assert_eq!(r.resources.len(), 1);
        assert!(r.content_excluded);
    }
    #[test]
    fn graph_closure_preserves_unresolved_edges_and_limits() {
        let graph = normalize_graph(vec![
            GraphEdge {
                source: "a".into(),
                target: "b".into(),
                kind: "imports".into(),
                resolved: true,
            },
            GraphEdge {
                source: "b".into(),
                target: "?".into(),
                kind: "imports".into(),
                resolved: false,
            },
        ]);
        let c = dependency_closure(&graph, "a", 10);
        assert_eq!(c.nodes, vec!["a", "b"]);
        assert_eq!(c.unresolved, vec!["?"]);
    }
}
