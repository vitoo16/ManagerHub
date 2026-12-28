//! Zero-dependency Unicode diacritic-insensitive text folding for fast live search
//! across Vietnamese and European Latin names (`Özil` → `ozil`, `Việt Nam` → `viet nam`).

/// Lowercase and fold common Latin & Vietnamese diacritics to ASCII base characters.
#[must_use]
pub fn fold_search_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        for lc in ch.to_lowercase() {
            match lc {
                'a' | 'à' | 'á' | 'ả' | 'ã' | 'ạ' | 'ă' | 'ằ' | 'ắ' | 'ẳ' | 'ẵ' | 'ặ' | 'â'
                | 'ầ' | 'ấ' | 'ẩ' | 'ẫ' | 'ậ' | 'ä' | 'å' | 'ā' | 'ą' => {
                    out.push('a')
                }
                'c' | 'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => out.push('c'),
                'd' | 'đ' | 'ď' | 'ð' => out.push('d'),
                'e' | 'è' | 'é' | 'ẻ' | 'ẽ' | 'ẹ' | 'ê' | 'ề' | 'ế' | 'ể' | 'ễ' | 'ệ' | 'ë'
                | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => out.push('e'),
                'g' | 'ĝ' | 'ğ' | 'ġ' | 'ģ' => out.push('g'),
                'h' | 'ĥ' | 'ħ' => out.push('h'),
                'i' | 'ì' | 'í' | 'ỉ' | 'ĩ' | 'ị' | 'î' | 'ï' | 'ī' | 'ĭ' | 'į' | 'ı' => {
                    out.push('i')
                }
                'j' | 'ĵ' => out.push('j'),
                'k' | 'ķ' => out.push('k'),
                'l' | 'ĺ' | 'ļ' | 'ľ' | 'ŀ' | 'ł' => out.push('l'),
                'n' | 'ñ' | 'ń' | 'ņ' | 'ň' => out.push('n'),
                'o' | 'ò' | 'ó' | 'ỏ' | 'õ' | 'ọ' | 'ô' | 'ồ' | 'ố' | 'ổ' | 'ỗ' | 'ộ' | 'ơ'
                | 'ờ' | 'ớ' | 'ở' | 'ỡ' | 'ợ' | 'ö' | 'ø' | 'ō' | 'ŏ' | 'ő' => {
                    out.push('o')
                }
                'r' | 'ŕ' | 'ŗ' | 'ř' => out.push('r'),
                's' | 'ś' | 'ŝ' | 'ş' | 'š' | 'ș' => out.push('s'),
                't' | 'ţ' | 'ť' | 'ŧ' | 'ț' => out.push('t'),
                'u' | 'ù' | 'ú' | 'ủ' | 'ũ' | 'ụ' | 'ư' | 'ừ' | 'ứ' | 'ử' | 'ữ' | 'ự' | 'û'
                | 'ü' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => out.push('u'),
                'w' | 'ŵ' => out.push('w'),
                'y' | 'ỳ' | 'ý' | 'ỷ' | 'ỹ' | 'ỵ' | 'ÿ' | 'ŷ' => out.push('y'),
                'z' | 'ź' | 'ż' | 'ž' => out.push('z'),
                'ß' => out.push_str("ss"),
                'æ' => out.push_str("ae"),
                'œ' => out.push_str("oe"),
                'þ' => out.push_str("th"),
                // Skip Unicode combining diacritical marks (NFD decomposed accents).
                '\u{0300}'..='\u{036F}' => {}
                other => out.push(other),
            }
        }
    }
    out
}

/// Returns `true` when `haystack` contains the already-folded `needle_folded`.
#[must_use]
pub fn contains_folded(haystack: &str, needle_folded: &str) -> bool {
    if needle_folded.is_empty() {
        return true;
    }
    fold_search_text(haystack).contains(needle_folded)
}

#[cfg(test)]
mod tests {
    use super::{contains_folded, fold_search_text};

    #[test]
    fn folds_european_and_vietnamese_diacritics() {
        assert_eq!(fold_search_text("Mesut Özil"), "mesut ozil");
        assert_eq!(fold_search_text("Thomas Müller"), "thomas muller");
        assert_eq!(fold_search_text("Łukasz Piszczek"), "lukasz piszczek");
        assert_eq!(fold_search_text("Martin Škrtel"), "martin skrtel");
        assert_eq!(fold_search_text("Việt Nam"), "viet nam");
        assert_eq!(fold_search_text("Đặng Văn Lâm"), "dang van lam");
        assert_eq!(fold_search_text("Cứa lòng xoáy"), "cua long xoay");
        assert_eq!(fold_search_text("François"), "francois");
    }

    #[test]
    fn contains_folded_matches_accented_targets() {
        assert!(contains_folded("Mesut Özil", &fold_search_text("ozil")));
        assert!(contains_folded(
            "Sân vận động Mỹ Đình",
            &fold_search_text("my dinh")
        ));
        assert!(contains_folded(
            "Cứa lòng xoáy",
            &fold_search_text("Cua Long")
        ));
        assert!(!contains_folded("Mesut Özil", &fold_search_text("kaka")));
    }
}
