//! The runner, asked as Hako asks it: with messages alone, each written as JSON
//! and read again on its way, as if the two were in processes of their own.

mod fake;
mod host;
mod real;

/// The runner is to move to a process of its own as it is, and so has only what
/// it cannot do without. Tauri is not among it.
#[test]
fn depends_on_nothing_of_hako_and_three_libraries() {
    let manifest = include_str!("../../Cargo.toml");
    let dependencies: Vec<&str> = manifest
        .lines()
        .skip_while(|line| *line != "[dependencies]")
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect();

    assert_eq!(
        dependencies,
        [
            "serde = { workspace = true }",
            "serde_json = { workspace = true }",
            "libc = { workspace = true }",
        ]
    );
    assert_eq!(manifest.matches("dependencies").count(), 1);
}
