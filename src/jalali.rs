//! Jalaali (Persian) calendar conversion.
//!
//! The app stores due dates as Gregorian epoch days (see `model::DueDate`);
//! this module only converts for display. The conversion is the Borkowski
//! algorithm (*The Persian calendar for 3000 years*, 1996) — the same one
//! used by the `jalaali-js` library — exact for Jalaali years −61…3177 and
//! verified against known anchors plus a full 1900–2100 round-trip in the
//! unit tests below.
//!
//! Dates outside the supported range are clamped into it rather than
//! panicking: a task app should never crash over a display conversion.

/// A date in the Jalaali calendar. `year` is e.g. 1405, `month` 1…12
/// (1 = Farvardin), `day` 1…31.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JalaliDate {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

/// Jalaali years that start a new 33-year leap cycle (Borkowski's table).
const BREAKS: [i32; 20] = [
    -61, 9, 38, 199, 426, 686, 756, 818, 1111, 1181, 1210, 1635, 2060, 2097, 2192, 2262, 2324,
    2394, 2456, 3178,
];

const MIN_YEAR: i32 = -61;
const MAX_YEAR: i32 = 3177;

/// Julian Day Number of 1970-01-01, the epoch `DueDate` counts from.
const EPOCH_JDN: i64 = 2_440_588;

/// Converts days-since-epoch (the `DueDate` representation) to a Jalaali date.
pub fn from_epoch_days(days: i64) -> JalaliDate {
    d2j((days + EPOCH_JDN) as i32)
}

/// Converts a precise Jalaali date back to days-since-epoch.
pub fn to_epoch_days(date: JalaliDate) -> i64 {
    j2d(date.year, date.month, date.day) as i64 - EPOCH_JDN
}

/// Whether the given Jalaali year is a leap year (Esfand has 30 days).
pub fn is_leap_year(jy: i32) -> bool {
    jal_cal(jy).0 == 0
}

/// Number of days in a Jalaali month: 31 for months 1–6, 30 for 7–11,
/// and 29/30 for month 12 depending on the leap cycle.
pub fn month_length(jy: i32, jm: u32) -> u32 {
    match jm {
        1..=6 => 31,
        7..=11 => 30,
        _ => {
            if is_leap_year(jy) {
                30
            } else {
                29
            }
        }
    }
}

/// Month names in English transliteration, Farvardin (1) through Esfand
/// (12). The English tables stay canonical here; the Persian mirrors
/// live alongside them and `crate::strings` picks by interface language.
pub const MONTH_NAMES_EN: [&str; 12] = [
    "Farvardin",
    "Ordibehesht",
    "Khordad",
    "Tir",
    "Mordad",
    "Shahrivar",
    "Mehr",
    "Aban",
    "Azar",
    "Dey",
    "Bahman",
    "Esfand",
];

/// Weekday names, Saturday (the Shamsi week start) through Friday.
pub const WEEKDAY_NAMES_EN: [&str; 7] = [
    "Saturday",
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
];

/// Short weekday names for badges, same Saturday-first order.
pub const WEEKDAY_SHORT_EN: [&str; 7] = ["Sat", "Sun", "Mon", "Tue", "Wed", "Thu", "Fri"];

/// Persian month names, mirroring [`MONTH_NAMES_EN`].
pub const MONTH_NAMES_FA: [&str; 12] = [
    "فروردین", "اردیبهشت", "خرداد", "تیر", "مرداد", "شهریور",
    "مهر", "آبان", "آذر", "دی", "بهمن", "اسفند",
];

/// Persian weekday names (Saturday first), mirroring [`WEEKDAY_NAMES_EN`].
pub const WEEKDAY_NAMES_FA: [&str; 7] = [
    "شنبه", "یکشنبه", "دوشنبه", "سه‌شنبه", "چهارشنبه", "پنجشنبه", "جمعه",
];

/// Persian short weekday names; the full words are already compact.
pub const WEEKDAY_SHORT_FA: [&str; 7] = WEEKDAY_NAMES_FA;

// -- Borkowski algorithm ---------------------------------------------------
//
// All arithmetic is truncating integer division (`/` and `%` on `i32` in
// Rust already truncate toward zero), matching the reference implementation.

/// JDN of the first supported day / last supported day, used to clamp.
fn clamp_jdn(jdn: i32) -> i32 {
    let first = j2d(MIN_YEAR, 1, 1);
    let last = j2d(MAX_YEAR, 12, month_length(MAX_YEAR, 12));
    jdn.clamp(first, last)
}

/// `(gy, march, jump, n)` for a Jalaali year: the Gregorian year in which it
/// starts, the March day of Farvardin 1, the length of the 33-year-aligned
/// cycle the year sits in, and the year's offset inside that cycle.
fn jal_cal_core(jy: i32) -> (i32, i32, i32, i32) {
    let gy = jy + 621;
    let mut leap_j: i32 = -14;
    let mut jp = BREAKS[0];
    let mut jump: i32 = 0;

    for jm in BREAKS.iter().skip(1) {
        jump = jm - jp;
        if jy < *jm {
            break;
        }
        leap_j += (jump / 33) * 8 + (jump % 33) / 4;
        jp = *jm;
    }
    let n = jy - jp;

    // Leap days accumulated in the Jalaali calendar up to the start of `jy`.
    leap_j += (n / 33) * 8 + ((n % 33) + 3) / 4;
    if jump % 33 == 4 && jump - n == 4 {
        leap_j += 1;
    }

    // The same count for the Gregorian calendar up to year `gy`.
    let leap_g = gy / 4 - ((gy / 100 + 1) * 3) / 4 - 150;

    let march = 20 + leap_j - leap_g;
    (gy, march, jump, n)
}

fn leap_from_cycle(jump: i32, n: i32) -> i32 {
    let mut adjusted = n;
    if jump - n < 6 {
        adjusted = n - jump + ((jump + 4) / 33) * 33;
    }
    let leap = ((adjusted + 1) % 33 - 1) % 4;
    if leap == -1 {
        4
    } else {
        leap
    }
}

/// `(leap, gy, march)` — years since the last leap year (0 = leap itself).
fn jal_cal(jy: i32) -> (i32, i32, i32) {
    let jy = jy.clamp(MIN_YEAR, MAX_YEAR);
    let (gy, march, jump, n) = jal_cal_core(jy);
    (leap_from_cycle(jump, n), gy, march)
}

/// Gregorian `(gy, gm, gd)` to Julian Day Number.
fn g2d(gy: i32, gm: i32, gd: i32) -> i32 {
    let mut d = ((gy + (gm - 8) / 6 + 100_100) * 1461) / 4
        + (153 * ((gm + 9) % 12) + 2) / 5
        + gd
        - 34_840_408;
    d -= (((gy + 100_100 + (gm - 8) / 6) / 100) * 3) / 4;
    d += 752;
    d
}

/// Julian Day Number to Gregorian `(gy, gm, gd)`.
fn d2g(jdn: i32) -> (i32, i32, i32) {
    let mut j = 4 * jdn + 139_361_631;
    j += (((4 * jdn + 183_187_720) / 146_097) * 3) / 4 * 4 - 3908;
    let i = ((j % 1461) / 4) * 5 + 308;
    let gd = (i % 153) / 5 + 1;
    let gm = (i / 153) % 12 + 1;
    let gy = j / 1461 - 100_100 + (8 - gm) / 6;
    (gy, gm, gd)
}

/// Jalaali `(jy, jm, jd)` to Julian Day Number.
fn j2d(jy: i32, jm: u32, jd: u32) -> i32 {
    let (gy, march, _, _) = jal_cal_core(jy.clamp(MIN_YEAR, MAX_YEAR));
    let jm = jm as i32;
    g2d(gy, 3, march) + (jm - 1) * 31 - (jm / 7) * (jm - 7) + jd as i32 - 1
}

/// Julian Day Number to Jalaali date.
fn d2j(jdn: i32) -> JalaliDate {
    let jdn = clamp_jdn(jdn);
    let gy = d2g(jdn).0;
    let mut jy = (gy - 621).min(MAX_YEAR);
    let (leap, _, march) = jal_cal(jy);
    let jdn1f = g2d(gy, 3, march);

    // Days since Farvardin 1 of `jy`.
    let mut k = jdn - jdn1f;
    if k >= 0 {
        if k <= 185 {
            // The first six months have 31 days each.
            return JalaliDate {
                year: jy,
                month: (1 + k / 31) as u32,
                day: (k % 31 + 1) as u32,
            };
        }
        // The remaining months have 30 days each.
        k -= 186;
    } else {
        // The date still belongs to the previous Jalaali year.
        jy -= 1;
        k += 179;
        if leap == 1 {
            k += 1;
        }
    }
    JalaliDate {
        year: jy,
        month: (7 + k / 30) as u32,
        day: (k % 30 + 1) as u32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn epoch_days(gy: i32, gm: i32, gd: i32) -> i64 {
        g2d(gy, gm, gd) as i64 - EPOCH_JDN
    }

    fn jalali(jy: i32, jm: u32, jd: u32) -> JalaliDate {
        JalaliDate {
            year: jy,
            month: jm,
            day: jd,
        }
    }

    /// Known anchors: Gregorian date → Jalaali date (e.g. Nowruz dates and
    /// the examples from the reference implementation's documentation).
    #[test]
    fn known_anchors() {
        let cases: [((i32, i32, i32), JalaliDate); 11] = [
            ((2024, 3, 20), jalali(1403, 1, 1)),
            ((2025, 3, 21), jalali(1404, 1, 1)),
            ((2023, 3, 21), jalali(1402, 1, 1)),
            ((2026, 3, 21), jalali(1405, 1, 1)),
            ((2020, 3, 20), jalali(1399, 1, 1)),
            ((2025, 3, 20), jalali(1403, 12, 30)),
            ((2024, 1, 1), jalali(1402, 10, 11)),
            ((2000, 3, 20), jalali(1379, 1, 1)),
            ((2000, 3, 19), jalali(1378, 12, 29)),
            ((1979, 3, 21), jalali(1358, 1, 1)),
            ((2016, 4, 11), jalali(1395, 1, 23)),
        ];
        for ((gy, gm, gd), expected) in cases {
            let days = epoch_days(gy, gm, gd);
            assert_eq!(
                from_epoch_days(days),
                expected,
                "{gy}-{gm:02}-{gd:02} should be {expected:?}"
            );
            assert_eq!(to_epoch_days(expected), days, "reverse of {expected:?}");
        }
    }

    /// Every single day across two centuries must round-trip exactly.
    #[test]
    fn round_trip_1900_to_2100() {
        let start = g2d(1900, 1, 1);
        let end = g2d(2100, 12, 31);
        for jdn in start..=end {
            let date = d2j(jdn);
            assert_eq!(j2d(date.year, date.month, date.day), jdn, "jdn {jdn}");
            assert!(
                (1..=12).contains(&date.month) && date.day >= 1 && date.day <= 31,
                "sane fields for jdn {jdn}: {date:?}"
            );
        }
    }

    #[test]
    fn leap_years_and_month_lengths() {
        assert!(is_leap_year(1403));
        assert!(is_leap_year(1399));
        assert!(is_leap_year(1379));
        assert!(!is_leap_year(1404));
        assert!(!is_leap_year(1405));
        assert_eq!(month_length(1403, 12), 30);
        assert_eq!(month_length(1404, 12), 29);
        assert_eq!(month_length(1405, 1), 31);
        assert_eq!(month_length(1405, 7), 30);
    }

    #[test]
    fn out_of_range_is_clamped_not_panic() {
        // Absurd inputs (corrupt data) must still produce a date.
        let date = from_epoch_days(i64::MIN / 2);
        assert!((MIN_YEAR..=MAX_YEAR).contains(&date.year));
        let date = from_epoch_days(i64::MAX / 2);
        assert!((MIN_YEAR..=MAX_YEAR).contains(&date.year));
    }
}
