//! Přirozené řazení názvů: `foto2` patří před `foto10`.

use std::cmp::Ordering;

pub fn compare(a: &str, b: &str) -> Ordering {
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return a.cmp(b),
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(p), Some(q)) if p.is_ascii_digit() && q.is_ascii_digit() => {
                let (m, n) = (take_number(&mut x), take_number(&mut y));
                // Delší číslo bez úvodních nul je větší, takže nehrozí přetečení.
                let ord = m.len().cmp(&n.len()).then_with(|| m.cmp(&n));
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            (Some(p), Some(q)) => {
                let ord = p.to_lowercase().cmp(q.to_lowercase());
                if ord != Ordering::Equal {
                    return ord;
                }
                x.next();
                y.next();
            }
        }
    }
}

fn take_number(it: &mut std::iter::Peekable<std::str::Chars>) -> String {
    let mut digits = String::new();
    while let Some(c) = it.next_if(char::is_ascii_digit) {
        if !(digits.is_empty() && c == '0') {
            digits.push(c);
        }
    }
    digits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_sort_by_value() {
        let mut v = ["foto10", "Foto2", "foto1", "foto002", "a"];
        v.sort_by(|a, b| compare(a, b));
        assert_eq!(v[0], "a");
        assert_eq!(v[1], "foto1");
        assert_eq!(v[4], "foto10");
    }

    #[test]
    fn different_names_are_never_equal() {
        assert_ne!(compare("a1", "a01"), Ordering::Equal);
        assert_ne!(compare("A", "a"), Ordering::Equal);
        assert_eq!(compare("a1", "a1"), Ordering::Equal);
    }
}
