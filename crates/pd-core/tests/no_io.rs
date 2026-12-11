//! Architecture test: pd-core must not depend on std::fs. Cheap, brutal,
//! and catches the slow drift where "just one read" appears in the domain crate.

#[test]
fn core_has_no_filesystem_calls() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut bad = Vec::new();
    let mut directories = vec![dir];
    while let Some(directory) = directories.pop() {
        for e in std::fs::read_dir(directory).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                directories.push(p);
                continue;
            }
            if p.extension().and_then(|x| x.to_str()) != Some("rs") {
                continue;
            }
            let s = std::fs::read_to_string(&p).unwrap();
            for (i, line) in s.lines().enumerate() {
                let t = line.trim_start();
                if t.starts_with("//") {
                    continue;
                }
                if t.contains("std::fs") {
                    bad.push(format!("{}:{}: {}", p.display(), i + 1, t));
                }
            }
        }
    }
    assert!(
        bad.is_empty(),
        "pd-core must stay I/O free:\n{}",
        bad.join("\n")
    );
}
