//! Which lines of a text changed. No Tauri types.

use std::ops::Range;

use similar::{Algorithm, DiffOp, capture_diff_slices, group_diff_ops};

use super::Hunk;
use super::line::Text;

/// How many lines there are around what changed, as Claude Code has them.
const AROUND: usize = 3;

/// What changed from `old` to `new`, with some lines around it.
pub fn hunks(old: &str, new: &str) -> Vec<Hunk> {
    let (old, new) = (lines_of(old), lines_of(new));
    let ops = capture_diff_slices(Algorithm::Myers, &old, &new);
    group_diff_ops(ops, AROUND)
        .iter()
        .filter_map(|ops| {
            let (_, before, after) = ops.first()?.as_tag_tuple();
            Some(Hunk {
                old_start: number(&before, &old),
                new_start: number(&after, &new),
                lines: signed(ops, &old, &new).into_iter().map(Text).collect(),
            })
        })
        .collect()
}

/// All lines of `old` and `new`, the ones that are the same once.
pub fn whole(old: &str, new: &str) -> Vec<String> {
    let (old, new) = (lines_of(old), lines_of(new));
    let ops = capture_diff_slices(Algorithm::Myers, &old, &new);
    signed(&ops, &old, &new)
}

/// Without what ends them, so that the last one is the same with and without a line break.
fn lines_of(text: &str) -> Vec<&str> {
    text.lines().collect()
}

/// From 1, and 0 when there is no line.
fn number(range: &Range<usize>, lines: &[&str]) -> u32 {
    let at = range.start + usize::from(!lines.is_empty());
    u32::try_from(at).unwrap_or(u32::MAX)
}

/// Each line with a `-`, a `+` or a space before it.
fn signed(ops: &[DiffOp], old: &[&str], new: &[&str]) -> Vec<String> {
    let slices = ops.iter().flat_map(|op| op.iter_slices(old, new));
    let signed = slices.flat_map(|(tag, lines)| lines.iter().map(move |line| (tag, line)));
    signed.map(|(tag, line)| format!("{tag}{line}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(hunks: &[Hunk]) -> Vec<(u32, u32, Vec<&str>)> {
        let hunks = hunks.iter().map(|hunk| {
            let lines = hunk.lines.iter().map(|line| line.0.as_str());
            (hunk.old_start, hunk.new_start, lines.collect())
        });
        hunks.collect()
    }

    #[test]
    fn has_some_lines_around_what_changed() {
        let old = "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n";
        let new = old.replace("2\n3", "2\nx").replace("12\n", "12\ny");
        assert_eq!(
            texts(&hunks(old, &new)),
            [
                (1, 1, vec![" 1", " 2", "-3", "+x", " 4", " 5", " 6"]),
                (10, 10, vec![" 10", " 11", " 12", "+y"]),
            ]
        );
    }

    #[test]
    fn a_line_break_at_the_end_is_no_change() {
        assert_eq!(texts(&hunks("a", "a\nb")), [(1, 1, vec![" a", "+b"])]);
        for (old, new) in [("a", "a\n"), ("a", "a"), ("", "")] {
            assert_eq!(hunks(old, new), []);
        }
        assert_eq!(texts(&hunks("", "a\nb")), [(0, 1, vec!["+a", "+b"])]);
        assert_eq!(texts(&hunks("a\n", "")), [(1, 0, vec!["-a"])]);
    }

    /// Also between two that did.
    #[test]
    fn has_what_stayed_once() {
        let lines = whole("a\nb\nc\nd", "a\nx\nc\ny");
        assert_eq!(lines, [" a", "-b", "+x", " c", "-d", "+y"]);
    }
}
