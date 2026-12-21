//! Solar to lunar date (Vietnamese calendar, UTC+7), after Hồ Ngọc Đức's algorithm. Pure; nothing is fetched.
//!
//! The reference days of the tests come from the Hong Kong Observatory's published Gregorian-Lunar table (the Tết days 2025 to 2028) and
//! the leap sixth month of 2025 (25 July to 22 August); not from this code. The new moon of 2027 falls at 23:56 on 6 February in Hong
//! Kong (22:56 in Vietnam): Tết 2027 is 6 February (the lunar calendar built into Node says 7 February, which is why it is no reference).

use std::f64::consts::PI;

const TZ: f64 = 7.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lunar {
    pub day: u32,
    pub month: u32,
    pub leap: bool,
    pub year: i32,
}

fn jd_from_date(dd: i32, mm: i32, yy: i32) -> i32 {
    let a = (14 - mm) / 12;
    let y = yy + 4800 - a;
    let m = mm + 12 * a - 3;
    let jd = dd + (153 * m + 2) / 5 + 365 * y + y / 4 - y / 100 + y / 400 - 32045;
    if jd < 2299161 { dd + (153 * m + 2) / 5 + 365 * y + y / 4 - 32083 } else { jd }
}

fn new_moon(k: i32) -> f64 {
    let kf = f64::from(k);
    let t = kf / 1236.85;
    let (t2, t3, dr) = (t * t, t * t * t, PI / 180.0);
    let mut jd1 = 2415020.75933 + 29.53058868 * kf + 0.0001178 * t2 - 0.000000155 * t3;
    jd1 += 0.00033 * ((166.56 + 132.87 * t - 0.009173 * t2) * dr).sin();
    let m = 359.2242 + 29.10535608 * kf - 0.0000333 * t2 - 0.00000347 * t3;
    let mpr = 306.0253 + 385.81691806 * kf + 0.0107306 * t2 + 0.00001236 * t3;
    let f = 21.2964 + 390.67050646 * kf - 0.0016528 * t2 - 0.00000239 * t3;
    let mut c1 = (0.1734 - 0.000393 * t) * (m * dr).sin() + 0.0021 * (2.0 * dr * m).sin();
    c1 = c1 - 0.4068 * (mpr * dr).sin() + 0.0161 * (dr * 2.0 * mpr).sin();
    c1 -= 0.0004 * (dr * 3.0 * mpr).sin();
    c1 = c1 + 0.0104 * (dr * 2.0 * f).sin() - 0.0051 * (dr * (m + mpr)).sin();
    c1 = c1 - 0.0074 * (dr * (m - mpr)).sin() + 0.0004 * (dr * (2.0 * f + m)).sin();
    c1 = c1 - 0.0004 * (dr * (2.0 * f - m)).sin() - 0.0006 * (dr * (2.0 * f + mpr)).sin();
    c1 = c1 + 0.0010 * (dr * (2.0 * f - mpr)).sin() + 0.0005 * (dr * (2.0 * mpr + m)).sin();
    let delta_t = if t < -11.0 {
        0.001 + 0.000839 * t + 0.0002261 * t2 - 0.00000845 * t3 - 0.000000081 * t * t3
    } else {
        -0.000278 + 0.000265 * t + 0.000262 * t2
    };
    jd1 + c1 - delta_t
}

fn sun_longitude(jdn: f64) -> i32 {
    let t = (jdn - 2451545.0) / 36525.0;
    let (t2, dr) = (t * t, PI / 180.0);
    let m = 357.52910 + 35999.05030 * t - 0.0001559 * t2 - 0.00000048 * t * t2;
    let l0 = 280.46645 + 36000.76983 * t + 0.0003032 * t2;
    let dl = (1.9146 - 0.004817 * t - 0.000014 * t2) * (dr * m).sin() + (0.019993 - 0.000101 * t) * (dr * 2.0 * m).sin() + 0.00029 * (dr * 3.0 * m).sin();
    let mut l = (l0 + dl) * dr;
    l -= PI * 2.0 * (l / (PI * 2.0)).floor();
    (l / PI * 6.0).floor() as i32
}

fn new_moon_day(k: i32) -> i32 {
    (new_moon(k) + 0.5 + TZ / 24.0).floor() as i32
}

fn sun_at(jdn: i32) -> i32 {
    sun_longitude(f64::from(jdn) - 0.5 - TZ / 24.0)
}

fn month11(yy: i32) -> i32 {
    let off = f64::from(jd_from_date(31, 12, yy) - 2415021);
    let k = (off / 29.530588853).floor() as i32;
    let nm = new_moon_day(k);
    if sun_at(nm) >= 9 { new_moon_day(k - 1) } else { nm }
}

fn leap_month_offset(a11: i32) -> i32 {
    let k = ((f64::from(a11) - 2415021.076998695) / 29.530588853 + 0.5).floor() as i32;
    let mut i = 1;
    let mut arc = sun_at(new_moon_day(k + i));
    loop {
        let last = arc;
        i += 1;
        arc = sun_at(new_moon_day(k + i));
        if arc == last || i >= 14 {
            break;
        }
    }
    i - 1
}

/// The lunar date of a solar day (a real date: month 1 to 12, day 1 to 31).
pub fn from_solar(year: i32, month: u32, day: u32) -> Lunar {
    let day_number = jd_from_date(day as i32, month as i32, year);
    let k = ((f64::from(day_number) - 2415021.076998695) / 29.530588853).floor() as i32;
    let mut month_start = new_moon_day(k + 1);
    if month_start > day_number {
        month_start = new_moon_day(k);
        // The mean month can run ahead of the true new moon by a day.
        if month_start > day_number {
            month_start = new_moon_day(k - 1);
        }
    }
    let mut a11 = month11(year);
    let mut b11 = a11;
    let mut lunar_year = year;
    if a11 >= month_start {
        a11 = month11(year - 1);
    } else {
        lunar_year = year + 1;
        b11 = month11(year + 1);
    }
    let diff = (month_start - a11) / 29;
    let mut lunar_month = diff + 11;
    let mut leap = false;
    if b11 - a11 > 365 {
        let leap_diff = leap_month_offset(a11);
        if diff >= leap_diff {
            lunar_month = diff + 10;
            leap = diff == leap_diff;
        }
    }
    if lunar_month > 12 {
        lunar_month -= 12;
    }
    if lunar_month >= 11 && diff < 4 {
        lunar_year -= 1;
    }
    Lunar { day: (day_number - month_start + 1) as u32, month: lunar_month as u32, leap, year: lunar_year }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn l(y: i32, m: u32, d: u32) -> (u32, u32, bool) {
        let x = from_solar(y, m, d);
        (x.day, x.month, x.leap)
    }

    #[test]
    fn the_last_day_before_a_late_new_moon_is_not_zero() {
        for (y, m, d) in [(2054, 5, 7), (2062, 4, 9)] {
            assert!((29..=30).contains(&l(y, m, d).0));
        }
    }

    #[test]
    fn tet_is_the_first_of_the_first_month_in_every_year_of_the_table() {
        for (y, m, d) in [(2025, 1, 29), (2026, 2, 17), (2027, 2, 6), (2028, 1, 26)] {
            assert_eq!(l(y, m, d), (1, 1, false), "{y}-{m}-{d}");
        }
    }

    #[test]
    fn the_day_before_tet_closes_the_twelfth_month() {
        assert_eq!(l(2025, 1, 28), (29, 12, false));
        assert_eq!(l(2026, 2, 16), (29, 12, false));
        assert_eq!(l(2027, 2, 5), (29, 12, false));
        assert_eq!(from_solar(2026, 2, 16).year, 2025, "still the old lunar year");
        assert_eq!(from_solar(2026, 2, 17).year, 2026);
    }

    #[test]
    fn an_ordinary_day_and_the_turn_of_the_solar_year() {
        assert_eq!(l(2026, 12, 20), (12, 11, false));
        assert_eq!(l(2025, 12, 31), (12, 11, false));
        assert_eq!(l(2026, 1, 1), (13, 11, false));
    }

    #[test]
    fn the_leap_sixth_month_of_2025_has_its_edges_right() {
        assert_eq!(l(2025, 7, 24), (30, 6, false));
        assert_eq!(l(2025, 7, 25), (1, 6, true));
        assert_eq!(l(2025, 8, 22), (29, 6, true));
        assert_eq!(l(2025, 8, 23), (1, 7, false));
    }
}
