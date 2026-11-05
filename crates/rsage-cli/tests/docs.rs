//! Repository document placement, local links and brief budgets (structure only;
//! no prose heuristics).
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Minimal percent-decoding for link targets such as `tournament%20desert`.
fn unquote(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(v) = u8::from_str_radix(&text[i + 1..i + 3], 16)
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap()
}

/// Targets of `[text](target)` links, excluding images.
fn links(text: &str) -> Vec<String> {
    let mut out = vec![];
    for line in text.lines() {
        let mut rest = line;
        while let Some(at) = rest.find("](") {
            let open = rest[..at].rfind('[');
            let target_end = rest[at + 2..].find(')');
            if let (Some(open), Some(end)) = (open, target_end) {
                if !rest[..open].ends_with('!') {
                    out.push(rest[at + 2..at + 2 + end].to_owned());
                }
                rest = &rest[at + 2 + end..];
            } else {
                break;
            }
        }
    }
    out
}

#[test]
fn documents_live_in_docs_and_local_links_resolve() {
    let root = root();
    for entry in std::fs::read_dir(&root).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let upper = name.to_uppercase();
        if path.is_file() && name != "AGENTS.md" {
            assert!(
                !(name.to_lowercase().ends_with(".md") || upper == "LICENSE" || upper == "LICENCE"),
                "root documents belong in docs/: {name}"
            );
        }
    }
    let mut documents = vec![root.join("AGENTS.md")];
    for entry in std::fs::read_dir(root.join("docs")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "md") {
            documents.push(path);
        }
    }
    for document in documents {
        let text = std::fs::read_to_string(&document).unwrap();
        for link in links(&text) {
            let target = unquote(link.split('#').next().unwrap());
            if !target.is_empty() && !target.contains("://") {
                assert!(
                    document.parent().unwrap().join(&target).exists(),
                    "{}: missing link target {target}",
                    document.display()
                );
            }
        }
    }
}

#[test]
fn status_and_next_stay_brief_and_linked() {
    let docs = root().join("docs");
    for (name, limit) in [("STATUS.md", 60), ("NEXT.md", 100)] {
        let lines = std::fs::read_to_string(docs.join(name))
            .unwrap()
            .lines()
            .count();
        assert!(
            lines <= limit,
            "{name}: {lines} lines exceeds brief budget {limit}"
        );
    }
    let status = std::fs::read_to_string(docs.join("STATUS.md")).unwrap();
    for link in ["NEXT.md", "PARITY.md", "WORKFLOW.md"] {
        assert!(status.contains(link), "STATUS.md must link to {link}");
    }
    let next = std::fs::read_to_string(docs.join("NEXT.md")).unwrap();
    for heading in ["## Outcome", "## First reads", "## Acceptance"] {
        assert!(next.contains(heading), "NEXT.md needs {heading}");
    }
    assert!(next.contains("(UAT.md)"), "NEXT.md must link to UAT.md");
    let uat = std::fs::read_to_string(docs.join("UAT.md")).unwrap();
    assert!(
        uat.contains("## Pending reviews"),
        "UAT.md needs a pending review queue"
    );
}
