//! The lines of two texts, in order, with the ones that differ marked.
//!
//! Myers' method on the lines between the common start and end, with a limit on
//! how far it searches: past `MOST_EDITS` the middle is shown as removed, then
//! added, which is still true, only less tidy.

use std::collections::HashMap;

use crate::model::{DiffLine, LineChange};

/// The most lines removed and added that the search looks for before it stops.
const MOST_EDITS: usize = 1_000;

/// Every line of both texts: the same ones once, the removed and the added ones in their places.
pub fn lines(before: &str, after: &str) -> Vec<DiffLine> {
    let old: Vec<&str> = split(before);
    let new: Vec<&str> = split(after);
    let start = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    let end = old[start..].iter().rev().zip(new[start..].iter().rev()).take_while(|(a, b)| a == b).count();
    let middle = edits(&old[start..old.len() - end], &new[start..new.len() - end]);

    let mut out = Vec::with_capacity(old.len().max(new.len()) + middle.len());
    let (mut o, mut n) = (0usize, 0usize);
    let mut push = |change: LineChange, o: &mut usize, n: &mut usize| {
        let (before, after, text) = match change {
            LineChange::Same => (Some(*o), Some(*n), old[*o]),
            LineChange::Removed => (Some(*o), None, old[*o]),
            LineChange::Added => (None, Some(*n), new[*n]),
        };
        out.push(DiffLine {
            change,
            before: before.map(number),
            after: after.map(number),
            text: text.to_owned(),
        });
        if before.is_some() {
            *o += 1;
        }
        if after.is_some() {
            *n += 1;
        }
    };
    for _ in 0..start {
        push(LineChange::Same, &mut o, &mut n);
    }
    for change in middle {
        push(change, &mut o, &mut n);
    }
    for _ in 0..end {
        push(LineChange::Same, &mut o, &mut n);
    }
    out
}

/// A text's lines without their ends. A last line with no end is a line; an empty text has none.
fn split(text: &str) -> Vec<&str> {
    if text.is_empty() {
        return Vec::new();
    }
    let text = text.strip_suffix('\n').unwrap_or(text);
    text.split('\n').map(|line| line.strip_suffix('\r').unwrap_or(line)).collect()
}

fn number(index: usize) -> u32 {
    u32::try_from(index + 1).unwrap_or(u32::MAX)
}

/// The shortest list of same, removed and added lines that turns `old` into `new`, or the whole
/// of both when that list is longer than `MOST_EDITS`.
fn edits(old: &[&str], new: &[&str]) -> Vec<LineChange> {
    let whole = || {
        let mut all = vec![LineChange::Removed; old.len()];
        all.extend(vec![LineChange::Added; new.len()]);
        all
    };
    if old.is_empty() || new.is_empty() {
        return whole();
    }
    // Lines as numbers: comparing them is then cheap.
    let mut ids: HashMap<&str, u32> = HashMap::new();
    let a = numbered(&mut ids, old);
    let b = numbered(&mut ids, new);
    let (n, m) = (a.len() as isize, b.len() as isize);
    let most = (n + m).min(MOST_EDITS as isize);
    let offset = most + 1;
    let mut v = vec![0isize; 2 * offset as usize + 1];
    // For each step, the furthest reach on the diagonals it can touch, from diagonal -d-1: kept
    // to walk back. At most about MOST_EDITS² numbers.
    let mut trace: Vec<Vec<isize>> = Vec::new();
    let mut found = None;
    'search: for d in 0..=most {
        trace.push(v[(offset - d - 1) as usize..=(offset + d + 1) as usize].to_vec());
        let mut k = -d;
        while k <= d {
            let at = (k + offset) as usize;
            let mut x = if k == -d || (k != d && v[at - 1] < v[at + 1]) { v[at + 1] } else { v[at - 1] + 1 };
            let mut y = x - k;
            while x < n && y < m && a[x as usize] == b[y as usize] {
                x += 1;
                y += 1;
            }
            v[at] = x;
            if x >= n && y >= m {
                found = Some(d);
                break 'search;
            }
            k += 2;
        }
    }
    let Some(steps) = found else { return whole() };

    // Walk back from the end, one step at a time.
    let mut changes = Vec::new();
    let (mut x, mut y) = (n, m);
    for d in (1..=steps).rev() {
        let reach = &trace[d as usize];
        let on = |k: isize| reach[(k + d + 1) as usize];
        let k = x - y;
        let down = k == -d || (k != d && on(k - 1) < on(k + 1));
        let previous_k = if down { k + 1 } else { k - 1 };
        let previous_x = on(previous_k);
        let previous_y = previous_x - previous_k;
        while x > previous_x && y > previous_y {
            changes.push(LineChange::Same);
            x -= 1;
            y -= 1;
        }
        changes.push(if down { LineChange::Added } else { LineChange::Removed });
        x = previous_x;
        y = previous_y;
    }
    while x > 0 && y > 0 {
        changes.push(LineChange::Same);
        x -= 1;
        y -= 1;
    }
    changes.reverse();
    changes
}

/// Each line as a number, the same number for the same text.
fn numbered<'t>(ids: &mut HashMap<&'t str, u32>, lines: &[&'t str]) -> Vec<u32> {
    lines
        .iter()
        .map(|line| {
            let next = u32::try_from(ids.len()).unwrap_or(u32::MAX);
            *ids.entry(line).or_insert(next)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marks(before: &str, after: &str) -> String {
        lines(before, after)
            .iter()
            .map(|line| {
                let sign = match line.change {
                    LineChange::Same => ' ',
                    LineChange::Added => '+',
                    LineChange::Removed => '-',
                };
                format!("{sign}{}", line.text)
            })
            .collect::<Vec<_>>()
            .join("|")
    }

    #[test]
    fn a_changed_line_is_removed_then_added_and_the_rest_is_the_same() {
        assert_eq!(marks("a\nb\nc\n", "a\nB\nc\n"), " a|-b|+B| c");
        assert_eq!(marks("a\nb\nc\n", "a\nb\nc\n"), " a| b| c");
        assert_eq!(marks("", "a\n"), "+a");
        assert_eq!(marks("a\n", ""), "-a");
        assert_eq!(marks("", ""), "");
        assert_eq!(marks("a\nb\nc\nd\n", "b\nc\nx\nd\ny\n"), "-a| b| c|+x| d|+y");
        assert_eq!(marks("x\r\ny", "x\ny\n"), " x| y");
    }

    #[test]
    fn line_numbers_count_each_side_from_one() {
        let all = lines("a\nb\nc\n", "a\nc\nd\n");
        let numbers: Vec<_> = all.iter().map(|line| (line.change, line.before, line.after)).collect();
        assert_eq!(
            numbers,
            [
                (LineChange::Same, Some(1), Some(1)),
                (LineChange::Removed, Some(2), None),
                (LineChange::Same, Some(3), Some(2)),
                (LineChange::Added, None, Some(3)),
            ]
        );
    }

    #[test]
    fn the_lines_always_rebuild_both_sides() {
        let cases = [
            ("a\nb\nc\nd\ne\n", "e\nd\nc\nb\na\n"),
            ("x\nx\nx\ny\n", "y\nx\nx\n"),
            ("[a]\nk = 1\n\n[b]\nk = 2\n", "[a]\nk = 3\n\n[c]\n[b]\nk = 2\nend\n"),
        ];
        for (before, after) in cases {
            let all = lines(before, after);
            let side = |keep: LineChange| {
                all.iter()
                    .filter(|line| line.change != keep)
                    .map(|line| line.text.as_str())
                    .collect::<Vec<_>>()
            };
            assert_eq!(side(LineChange::Added), split(before), "{before:?} → {after:?}");
            assert_eq!(side(LineChange::Removed), split(after), "{before:?} → {after:?}");
        }
    }

    #[test]
    fn a_large_rewrite_past_the_limit_is_still_true() {
        let before: String = (0..3_000).map(|i| format!("old {i}\n")).collect();
        let after: String = (0..3_000).map(|i| format!("new {i}\n")).collect();
        let all = lines(&before, &after);
        assert_eq!(all.len(), 6_000);
        assert!(all[..3_000].iter().all(|line| line.change == LineChange::Removed));
        assert!(all[3_000..].iter().all(|line| line.change == LineChange::Added));
    }
}
