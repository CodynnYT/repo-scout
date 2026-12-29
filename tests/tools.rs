use std::fs;

use repo_scout::tools::{Sandbox, ToolError, list, read, search};
use tempfile::TempDir;

fn project() -> (TempDir, Sandbox) {
    let outer = TempDir::new().unwrap();
    fs::write(outer.path().join("outside.txt"), "private").unwrap();
    let root = outer.path().join("project");
    fs::create_dir_all(root.join("src")).unwrap();
    fs::create_dir_all(root.join("target")).unwrap();
    fs::write(root.join(".gitignore"), "target\n").unwrap();
    fs::write(root.join(".env"), "KEY=abc").unwrap();
    fs::write(root.join("README.md"), "# Demo\nLogin guide").unwrap();
    fs::write(root.join("src/auth.rs"), "// first\npub fn login() {}\n").unwrap();
    fs::write(root.join("target/junk.rs"), "login").unwrap();
    fs::write(root.join("logo.bin"), [0u8, 159, 146, 150]).unwrap();
    let sandbox = Sandbox::new(&root).unwrap();
    (outer, sandbox)
}

#[test]
fn blocks_paths_outside_the_folder() {
    let (outer, sandbox) = project();
    let absolute = outer.path().join("outside.txt");
    for path in [
        "../outside.txt",
        "../../.env",
        "src/../../outside.txt",
        absolute.to_str().unwrap(),
    ] {
        assert_eq!(sandbox.resolve(path), Err(ToolError::Outside), "{path}");
    }
}

#[test]
fn allows_parent_paths_that_stay_inside() {
    let (_outer, sandbox) = project();
    assert!(sandbox.resolve("src/../README.md").is_ok());
}

#[cfg(unix)]
#[test]
fn blocks_links_that_lead_outside() {
    let (outer, sandbox) = project();
    let link = outer.path().join("project/link.txt");
    std::os::unix::fs::symlink(outer.path().join("outside.txt"), link).unwrap();
    assert_eq!(sandbox.resolve("link.txt"), Err(ToolError::Outside));
}

#[test]
fn keeps_secrets_private() {
    let (_outer, sandbox) = project();
    assert_eq!(read(&sandbox, ".env", 1), Err(ToolError::Secret));
    assert_eq!(search(&sandbox, "KEY=abc").unwrap(), "No matches found.");
}

#[test]
fn lists_files_and_respects_gitignore() {
    let (_outer, sandbox) = project();
    let all = list(&sandbox, ".").unwrap();
    assert_eq!(all, "README.md\nlogo.bin\nsrc/auth.rs");
    assert_eq!(list(&sandbox, "src").unwrap(), "src/auth.rs");
}

#[test]
fn search_ignores_case_and_gives_line_numbers() {
    let (_outer, sandbox) = project();
    let found = search(&sandbox, "LOGIN").unwrap();
    assert_eq!(
        found,
        "README.md:2  Login guide\nsrc/auth.rs:2  pub fn login() {}"
    );
    assert_eq!(search(&sandbox, "  "), Err(ToolError::EmptyQuery));
}

#[test]
fn reads_with_line_numbers() {
    let (_outer, sandbox) = project();
    assert_eq!(
        read(&sandbox, "src/auth.rs", 2).unwrap(),
        "   2  pub fn login() {}\n"
    );
    assert_eq!(
        read(&sandbox, "src/auth.rs", 9).unwrap(),
        "The file only has 2 lines."
    );
    assert!(matches!(
        read(&sandbox, "logo.bin", 1),
        Err(ToolError::NotText(_))
    ));
    assert!(matches!(
        read(&sandbox, "nope.rs", 1),
        Err(ToolError::NotFound(_))
    ));
}

#[test]
fn cuts_long_files() {
    let (outer, sandbox) = project();
    fs::write(
        outer.path().join("project/long.txt"),
        "line\n".repeat(1_000),
    )
    .unwrap();
    let text = read(&sandbox, "long.txt", 1).unwrap();
    assert!(text.ends_with("... cut here. Read on with start_line 301."));
}
