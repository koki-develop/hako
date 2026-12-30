//! Hako Bots, asked as Hako asks it: the one in Hako.app is started, becomes its
//! copy, and gets and says messages alone.

mod app;
mod between;
mod bots;
mod due;
mod fake;
mod host;
mod pause;
mod real;
mod workers;
mod worktree;

/// Hako Bots is to go on while Hako updates, later, and so has only what it
/// cannot do without. Tauri is not among it.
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
