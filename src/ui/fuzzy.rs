//! Pencarian longgar: salah ketik tetap ketemu.

/// Huruf kecil tanpa spasi dan tanda baca.
fn normal(text: &str) -> Vec<char> {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Jarak sunting terkecil antara `needle` dan potongan mana pun dari `hay`
/// (huruf tertukar dihitung satu kesalahan).
fn distance(needle: &[char], hay: &[char]) -> usize {
    let n = needle.len();
    let (mut before, mut previous) = (vec![0; n + 1], (0..=n).collect::<Vec<_>>());
    let mut best = previous[n];
    for (j, h) in hay.iter().enumerate() {
        let mut row = vec![0; n + 1];
        for i in 1..=n {
            let cost = usize::from(needle[i - 1] != *h);
            row[i] = (previous[i - 1] + cost)
                .min(previous[i] + 1)
                .min(row[i - 1] + 1);
            if i > 1 && j > 0 && needle[i - 1] == hay[j - 1] && needle[i - 2] == *h {
                row[i] = row[i].min(before[i - 2] + 1);
            }
        }
        best = best.min(row[n]);
        before = std::mem::replace(&mut previous, row);
    }
    best
}

/// Makin kecil makin cocok; `None` = tidak cocok.
pub fn score(needle: &str, hay: &str) -> Option<usize> {
    let (needle, hay) = (normal(needle), normal(hay));
    if needle.is_empty() {
        return Some(0);
    }
    if needle.len() > 40 {
        return None;
    }
    if let Some(at) = hay.windows(needle.len()).position(|w| w == needle) {
        return Some(at.min(9));
    }
    let allowed = match needle.len() {
        0..=2 => 0,
        3..=5 => 1,
        n => n / 3,
    };
    let d = distance(&needle, &hay);
    (d <= allowed).then_some(10 * d + 10)
}

#[cfg(test)]
mod tests {
    use super::score;

    #[test]
    fn typos_still_match() {
        assert_eq!(score("mont", "Montserrat"), Some(0));
        assert!(score("monserat", "Montserrat").is_some());
        assert!(score("jakrata", "Plus Jakarta Sans").is_some());
        assert!(score("opasity", "Opacity").is_some());
        assert!(score("zzz", "Montserrat").is_none());
        assert!(score("ab", "Montserrat").is_none());
    }
}
