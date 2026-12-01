//! Strict Gregorian calendar arithmetic shared by planning models.
//! This is derived calendar policy, not a game-engine age prediction.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Date {
    year: i32,
    month: usize,
    day: i32,
}

fn months(year: i32) -> [i32; 12] {
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ]
}

impl Date {
    fn parse(iso: &str) -> Option<Self> {
        if iso.len() != 10
            || !iso.is_ascii()
            || &iso[4..5] != "-"
            || &iso[7..8] != "-"
            || !iso
                .bytes()
                .enumerate()
                .all(|(i, b)| i == 4 || i == 7 || b.is_ascii_digit())
        {
            return None;
        }
        let year: i32 = iso[..4].parse().ok()?;
        let month: usize = iso[5..7].parse().ok()?;
        let day: i32 = iso[8..].parse().ok()?;
        if !(1001..=2999).contains(&year)
            || !(1..=12).contains(&month)
            || !(1..=months(year)[month - 1]).contains(&day)
        {
            return None;
        }
        Some(Self { year, month, day })
    }
}

/// Strict Gregorian ordinal day, using the accepted years of the browser model.
pub fn calendar_day(iso: &str) -> Option<i32> {
    let date = Date::parse(iso)?;
    let prior = date.year - 1;
    Some(
        prior * 365 + prior / 4 - prior / 100
            + prior / 400
            + months(date.year)[..date.month - 1].iter().sum::<i32>()
            + date.day,
    )
}

/// Completed years, with the Feb 29 anniversary on March 1 in common years.
pub fn calendar_age(birth: &str, as_of: &str) -> Option<u16> {
    let born = Date::parse(birth)?;
    let now = Date::parse(as_of)?;
    if now < born {
        return None;
    }
    Some((now.year - born.year - i32::from((now.month, now.day) < (born.month, born.day))) as u16)
}

/// Add calendar years, carrying Feb 29 to March 1 in common years.
pub fn calendar_anniversary(iso: &str, years: u16) -> Option<String> {
    let Date {
        year,
        mut month,
        mut day,
    } = Date::parse(iso)?;
    let year = year + i32::from(years);
    if year >= 3000 {
        return None;
    }
    if month == 2 && day == 29 && months(year)[1] == 28 {
        month = 3;
        day = 1;
    }
    Some(format!("{year:04}-{month:02}-{day:02}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leap_anniversaries_and_age_boundaries() {
        assert_eq!(calendar_age("2000-02-29", "2017-02-28"), Some(16));
        assert_eq!(calendar_age("2000-02-29", "2017-03-01"), Some(17));
        assert_eq!(calendar_age("2000-02-29", "2016-02-29"), Some(16));
        assert_eq!(calendar_age("2017-01-01", "2016-12-31"), None);
        assert_eq!(
            calendar_anniversary("2012-02-29", 1).as_deref(),
            Some("2013-03-01")
        );
        assert_eq!(
            calendar_anniversary("2012-02-29", 4).as_deref(),
            Some("2016-02-29")
        );
        assert_eq!(calendar_anniversary("2999-12-31", 1), None);
        assert_eq!(calendar_anniversary("2013-02-29", 1), None);
    }
}
