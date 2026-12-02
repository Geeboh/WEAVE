use std::collections::BTreeSet;

pub const MAX_MEMBERS: usize = 500;
pub const MAX_ARCHIVE_BYTES: u64 = 20 * 1024 * 1024;
pub const MAX_MEMBER_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveMemberKind {
    Regular,
    Directory,
    Symlink,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveMember {
    pub path: String,
    pub kind: ArchiveMemberKind,
    pub size_bytes: u64,
    pub compressed_bytes: u64,
    pub sha256: String,
    pub encrypted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveInspection {
    pub archive_sha256: String,
    pub members: Vec<ArchiveMember>,
    pub total_bytes: u64,
    pub coverage_complete: bool,
    pub errors: Vec<String>,
}

pub fn inspect_archive(
    archive_sha256: &str,
    archive_bytes: u64,
    mut members: Vec<ArchiveMember>,
) -> ArchiveInspection {
    let mut errors = Vec::new();
    if !is_digest(archive_sha256) {
        errors.push("archive digest is invalid".to_owned());
    }
    if archive_bytes > MAX_ARCHIVE_BYTES {
        errors.push("archive exceeds byte limit".to_owned());
    }
    if members.len() > MAX_MEMBERS {
        errors.push("archive exceeds member limit".to_owned());
    }
    let mut paths = BTreeSet::new();
    let mut total_bytes = 0u64;
    for member in &members {
        if !safe_path(&member.path) {
            errors.push(format!("unsafe member path: {}", bounded(&member.path)));
        }
        let folded = member.path.to_ascii_lowercase();
        if !paths.insert(folded) {
            errors.push("duplicate or case-colliding member path".to_owned());
        }
        if member.kind == ArchiveMemberKind::Symlink {
            errors.push(format!(
                "symlink member rejected: {}",
                bounded(&member.path)
            ));
        }
        if member.encrypted {
            errors.push(format!(
                "encrypted member rejected: {}",
                bounded(&member.path)
            ));
        }
        if member.size_bytes > MAX_MEMBER_BYTES {
            errors.push(format!(
                "member exceeds byte limit: {}",
                bounded(&member.path)
            ));
        }
        if member.size_bytes > member.compressed_bytes.saturating_mul(200)
            && member.size_bytes > 1024 * 1024
        {
            errors.push(format!(
                "suspicious compression ratio: {}",
                bounded(&member.path)
            ));
        }
        total_bytes = total_bytes.saturating_add(member.size_bytes);
    }
    if total_bytes > MAX_ARCHIVE_BYTES {
        errors.push("aggregate extracted size exceeds limit".to_owned());
    }
    errors.sort();
    errors.dedup();
    members.sort_by(|left, right| left.path.cmp(&right.path));
    ArchiveInspection {
        archive_sha256: archive_sha256.to_owned(),
        members,
        total_bytes,
        coverage_complete: errors.is_empty(),
        errors,
    }
}

fn safe_path(path: &str) -> bool {
    if path.is_empty()
        || path.starts_with('/')
        || path.starts_with('\\')
        || path.contains('\\')
        || path.bytes().any(|byte| byte == 0)
    {
        return false;
    }
    let mut parts = path.split('/');
    let Some(first) = parts.next() else {
        return false;
    };
    if first.is_empty() || first == "." || first == ".." || first.ends_with(':') {
        return false;
    }
    parts.all(|part| !part.is_empty() && part != "." && part != "..")
}

fn is_digest(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}
fn bounded(value: &str) -> String {
    value.chars().take(128).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn member(path: &str) -> ArchiveMember {
        ArchiveMember {
            path: path.into(),
            kind: ArchiveMemberKind::Regular,
            size_bytes: 10,
            compressed_bytes: 10,
            sha256: "a".repeat(64),
            encrypted: false,
        }
    }
    #[test]
    fn safe_members_are_sorted_and_complete() {
        let report = inspect_archive(&"b".repeat(64), 20, vec![member("z.txt"), member("a.txt")]);
        assert!(report.coverage_complete);
        assert_eq!(report.members[0].path, "a.txt");
    }
    #[test]
    fn hostile_members_fail_closed() {
        let mut link = member("../secret");
        link.kind = ArchiveMemberKind::Symlink;
        let mut encrypted = member("secret.txt");
        encrypted.encrypted = true;
        let report = inspect_archive("bad", 20, vec![link, encrypted]);
        assert!(!report.coverage_complete);
        assert!(report.errors.iter().any(|error| error.contains("unsafe")));
        assert!(report.errors.iter().any(|error| error.contains("symlink")));
        assert!(report
            .errors
            .iter()
            .any(|error| error.contains("encrypted")));
    }
}
