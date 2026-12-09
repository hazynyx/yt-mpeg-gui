use std::fs;
use std::path::Path;

fn is_forbidden_emoji_char(ch: char) -> bool {
    let cp = ch as u32;
    matches!(
        cp,
        0x1F000..=0x1FAFF
            | 0x2600..=0x27BF
            | 0x231A..=0x231B
            | 0x23E9..=0x23FA
            | 0x25AA..=0x25AB
            | 0x25B6
            | 0x25C0
            | 0x25FB..=0x25FE
            | 0x2B05..=0x2B07
            | 0x2B1B..=0x2B1C
            | 0x2B50
            | 0x2B55
            | 0x2139
            | 0x3030
            | 0x303D
            | 0x3297
            | 0x3299
            | 0xFE0F
            | 0x200D
    )
}

fn scan_dir(dir: &Path, violations: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name == ".git" || name == "target" || name == "dist" || name == "build" {
            continue;
        }
        if path.is_dir() {
            scan_dir(&path, violations);
            continue;
        }
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if !matches!(ext, "rs" | "toml" | "md" | "yml" | "yaml") {
            continue;
        }
        if let Ok(text) = fs::read_to_string(&path) {
            for (line_idx, line) in text.lines().enumerate() {
                for ch in line.chars() {
                    if is_forbidden_emoji_char(ch) {
                        violations.push(format!(
                            "{}:{}: found emoji/symbol U+{:04X} ({})",
                            path.display(),
                            line_idx + 1,
                            ch as u32,
                            ch
                        ));
                    }
                }
            }
        }
    }
}

#[test]
fn repository_contains_zero_emojis() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut violations = Vec::new();
    scan_dir(root, &mut violations);
    assert!(
        violations.is_empty(),
        "Emoji policy violations detected:\n{}",
        violations.join("\n")
    );
}
