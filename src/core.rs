use crate::solar::solar_event;
use chrono::{DateTime, Duration, Local, NaiveDate, TimeZone, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Config {
    /// Missing on 0.x releases. Upgrade only after validating the old snapshot.
    #[serde(default)]
    pub schema: u32,
    #[serde(default)]
    pub owner: String,
    pub name: String,
    pub english: String,
    pub zone: String,
    pub lat: f64,
    pub lon: f64,
    pub mode: u8,
    pub system: bool,
    pub apps: bool,
    pub locate: bool,
    pub fixed: bool,
    pub start: i32,
    pub end: i32,
    pub rise: i32,
    pub set: i32,
    pub orig: [u32; 2],
    pub revision: i64,
    pub switched: i64,
    pub fallback: bool,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            schema: 1,
            owner: String::new(),
            name: "上海".into(),
            english: "Shanghai".into(),
            zone: "Asia/Shanghai".into(),
            lat: 31.2304,
            lon: 121.4737,
            mode: 2,
            system: true,
            apps: true,
            locate: false,
            fixed: false,
            start: 420,
            end: 1080,
            rise: 0,
            set: 0,
            orig: [0, 0],
            revision: 0,
            switched: 0,
            fallback: false,
        }
    }
}
impl Config {
    pub fn valid(&self) -> bool {
        self.mode <= 2
            && self.schema <= 1
            && !self.name.trim().is_empty()
            && !self.english.trim().is_empty()
            && self.name.len() <= 1024
            && self.english.len() <= 1024
            && (self.system || self.apps)
            && self.orig.iter().all(|v| *v < 2)
            && self.lat.abs() <= 90.
            && self.lon.abs() <= 180.
            && (0..1440).contains(&self.start)
            && (0..1440).contains(&self.end)
            && self.start != self.end
            && (-120..=120).contains(&self.rise)
            && (-120..=120).contains(&self.set)
            && self.zone.parse::<Tz>().is_ok()
    }
    pub fn select(&mut self, p: &Place) {
        self.name = p.cn.into();
        self.english = p.en.into();
        self.lat = p.lat;
        self.lon = p.lon;
        self.zone = p.zone.into();
        self.fallback = false;
    }
    pub fn title(&self, en: bool) -> &str {
        if en { &self.english } else { &self.name }
    }
    pub fn time(&self, dt: DateTime<Utc>, fmt: &str) -> String {
        if self.fixed {
            dt.with_timezone(&Local).format(fmt).to_string()
        } else {
            dt.with_timezone(&self.zone.parse::<Tz>().unwrap_or(chrono_tz::UTC))
                .format(fmt)
                .to_string()
        }
    }
}
pub struct Plan {
    pub rise: Option<DateTime<Utc>>,
    pub set: Option<DateTime<Utc>>,
    pub night: bool,
    pub pct: f32,
    pub light: bool,
    pub future: Vec<(DateTime<Utc>, bool)>,
}
fn custom<T: TimeZone>(tz: &T, date: NaiveDate, minute: i32) -> DateTime<Utc> {
    let mut time = date.and_hms_opt(0, 0, 0).unwrap() + Duration::minutes(minute as i64);
    loop {
        if let Some(t) = tz.from_local_datetime(&time).earliest() {
            return t.with_timezone(&Utc);
        }
        time += Duration::minutes(1);
    }
}
pub fn plan(c: &Config, now: DateTime<Utc>) -> Plan {
    let zone = c.zone.parse::<Tz>().unwrap_or(chrono_tz::UTC);
    let solar_day = now.with_timezone(&zone).date_naive();
    let local_day = now.with_timezone(&Local).date_naive();
    let mut sky = Vec::new();
    let mut events = Vec::new();
    let mut rise = None;
    let mut set = None;
    for i in -3..=4 {
        let day = solar_day + Duration::days(i);
        let at = |r| {
            [0, -1, 1].into_iter().find_map(|j| {
                let d = day + Duration::days(j);
                let min = solar_event(
                    (d - NaiveDate::from_ymd_opt(1970, 1, 1)?).num_days() as i32,
                    c.lat,
                    c.lon,
                    r,
                );
                if !min.is_finite() {
                    return None;
                }
                let t = d.and_hms_opt(0, 0, 0)?.and_utc()
                    + Duration::seconds((min * 60.).round() as i64);
                (t.with_timezone(&zone).date_naive() == day).then_some(t)
            })
        };
        let a = at(1);
        let b = at(0);
        if i == 0 {
            rise = a;
            set = b
        }
        if let Some(t) = a {
            sky.push((t, true))
        }
        if let Some(t) = b {
            sky.push((t, false))
        }
        let (s, e) = match (a, b) {
            _ if c.fixed => {
                let d = local_day + Duration::days(i);
                (custom(&Local, d, c.start), custom(&Local, d, c.end))
            }
            (Some(x), Some(y)) => (
                x + Duration::minutes(c.rise.into()),
                y + Duration::minutes(c.set.into()),
            ),
            _ => (custom(&zone, day, c.start), custom(&zone, day, c.end)),
        };
        // Both times can fall inside the same spring-forward gap. No
        // transition is necessary if the entire interval was skipped.
        if s != e {
            events.extend([(s, true), (e, false)]);
        } else if !c.fixed {
            events.extend([
                (custom(&zone, day, c.start), true),
                (custom(&zone, day, c.end), false),
            ]);
        }
    }
    events.sort();
    sky.sort();
    let light = match c.mode {
        0 => true,
        1 => false,
        _ => events
            .iter()
            .rev()
            .find(|x| x.0 <= now)
            .is_some_and(|x| x.1),
    };
    let future = events.into_iter().filter(|x| x.0 > now).collect();
    let (night, pct) = match (
        sky.iter().rev().find(|x| x.0 <= now),
        sky.iter().find(|x| x.0 > now),
    ) {
        (Some(&(a, l)), Some(&(b, next))) if l != next => {
            // The two captions must describe the same interval as the arc,
            // even when midnight separates its endpoints.
            (rise, set) = if l {
                (Some(a), Some(b))
            } else {
                (Some(b), Some(a))
            };
            (
                !l,
                (now - a).num_seconds() as f32 / (b - a).num_seconds() as f32,
            )
        }
        _ => (!light, now.timestamp().rem_euclid(86400) as f32 / 86400.),
    };
    Plan {
        rise,
        set,
        night,
        pct,
        light,
        future,
    }
}
#[derive(Clone, Copy)]
pub struct Place {
    pub cn: &'static str,
    pub en: &'static str,
    pub zone: &'static str,
    pub lat: f64,
    pub lon: f64,
    pub country: &'static str,
    pub region: &'static str,
}
fn places() -> impl Iterator<Item = (Place, &'static str, &'static str)> {
    static DATA: OnceLock<String> = OnceLock::new();
    DATA.get_or_init(|| {
        String::from_utf8(
            miniz_oxide::inflate::decompress_to_vec(include_bytes!(concat!(
                env!("OUT_DIR"),
                "/places.bin"
            )))
            .unwrap(),
        )
        .unwrap()
    })
    .lines()
    .filter_map(|row| {
        let mut f = row.split('\t');
        let p = Place {
            lat: f.next()?.parse().ok()?,
            lon: f.next()?.parse().ok()?,
            cn: f.next()?,
            en: f.next()?,
            country: f.next()?,
            zone: f.next()?,
            region: "",
        };
        let py = f.next()?;
        let region = f.next()?;
        f.next()?;
        Some((Place { region, ..p }, py, f.next()?))
    })
}
pub fn search(q: &str) -> Vec<Place> {
    matches(q, false)
}
pub fn exact_cities(q: &str) -> Vec<Place> {
    matches(q, true)
}
fn matches(q: &str, exact: bool) -> Vec<Place> {
    let key = q.trim().to_lowercase().replace([' ', '\'', '-'], "");
    if exact && key.is_empty() {
        return vec![];
    }
    let mut found = vec![];
    let mut seen = std::collections::HashSet::new();
    for (p, py, raw) in places() {
        let score = if key.is_empty() {
            0
        } else {
            [p.cn, p.en, py, raw]
                .iter()
                .map(|s| {
                    let s = s.to_lowercase().replace([' ', '\'', '-'], "");
                    if s == key {
                        0
                    } else if s.starts_with(&key) {
                        1
                    } else if s.contains(&key) {
                        2
                    } else {
                        3
                    }
                })
                .min()
                .unwrap()
        };
        if score < 3 && (!exact || score == 0) && seen.insert((p.cn, p.en, p.country, p.region)) {
            found.push((score, p));
        }
        if key.is_empty() && found.len() == 60 {
            break;
        }
    }
    found.sort_by_key(|x| x.0);
    found.into_iter().map(|v| v.1).collect()
}
pub fn nearest(lat: f64, lon: f64) -> Option<Place> {
    let mut best = None;
    let mut dist = 50.0;
    for (p, _, _) in places() {
        if (lat - p.lat).abs() > 0.46 {
            continue;
        }
        let h = ((lat - p.lat).to_radians() / 2.).sin().powi(2)
            + lat.to_radians().cos()
                * p.lat.to_radians().cos()
                * ((lon - p.lon).to_radians() / 2.).sin().powi(2);
        let km = 12742. * h.sqrt().asin();
        if km < dist {
            best = Some(p);
            dist = km;
        }
    }
    best
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cities() {
        assert!(exact_cities("  ").is_empty());
        assert!(exact_cities("Shangha").is_empty());
        assert_eq!(exact_cities("shang hai")[0].cn, "上海");
        assert!(exact_cities("London").len() >= 2);
        for (q, name) in [
            ("上海", "上海"),
            ("London", "伦敦"),
            ("lun dun", "伦敦"),
            ("Tokyo", "东京"),
            ("beijing", "北京"),
        ] {
            assert_eq!(search(q)[0].cn, name);
        }
        assert_eq!(nearest(31.18, 121.43).unwrap().cn, "上海");
        assert!(nearest(0., 0.).is_none());
    }
    #[test]
    fn scrollable_results() {
        assert!(search("").len() > 9);
        assert!(search("an").len() > 60);
        assert!(search("zzzzzzzzzz").is_empty());
        let london = search("lundun");
        assert_eq!(london[0].zone, "Europe/London");
        assert!(london.iter().any(|p| p.zone == "America/Toronto"));
    }
    #[test]
    fn zones() {
        let mut c = Config::default();
        for q in [
            "Shanghai", "New York", "London", "Auckland", "Honolulu", "Tokyo",
        ] {
            c.select(&search(q)[0]);
            for i in 0..366 {
                let now = Utc.with_ymd_and_hms(2026, 1, 1, 12, 0, 0).unwrap() + Duration::days(i);
                let (dt, on) = plan(&c, now).future[0];
                assert!(dt > now);
                assert_eq!(plan(&c, dt).light, on);
                assert_ne!(plan(&c, dt - Duration::seconds(1)).light, on);
            }
        }
    }
    #[test]
    fn night_arc_spans_the_same_sunset_and_sunrise_across_midnight() {
        let c = Config {
            rise: 30,
            set: -20,
            ..Config::default()
        };
        let noon = Utc.with_ymd_and_hms(2026, 12, 24, 4, 0, 0).unwrap();
        let day = plan(&c, noon);
        let tomorrow = plan(&c, noon + Duration::days(1));
        let dusk = day.set.unwrap();
        let dawn = tomorrow.rise.unwrap();
        assert!(!day.night && !tomorrow.night);
        assert!(!plan(&c, dusk - Duration::seconds(1)).night);
        let mut progress = -1.;
        for t in [
            dusk,
            noon + Duration::hours(11),
            noon + Duration::hours(14),
            dawn - Duration::seconds(1),
        ] {
            let p = plan(&c, t);
            assert!(p.night && p.pct > progress);
            assert_eq!((p.set, p.rise), (Some(dusk), Some(dawn)));
            progress = p.pct;
        }
        let sunrise = plan(&c, dawn);
        assert!(!sunrise.night);
        assert_eq!((sunrise.rise, sunrise.set), (Some(dawn), tomorrow.set));
    }
    #[test]
    fn dst() {
        let ny = chrono_tz::America::New_York;
        assert_eq!(
            custom(&ny, NaiveDate::from_ymd_opt(2026, 3, 8).unwrap(), 150)
                .format("%H:%M")
                .to_string(),
            "07:00"
        );
        assert_eq!(
            custom(&ny, NaiveDate::from_ymd_opt(2026, 11, 1).unwrap(), 90)
                .format("%H:%M")
                .to_string(),
            "05:30"
        );
    }
    #[test]
    fn polar_fallback_and_cross_midnight() {
        let c = Config {
            lat: 90.,
            zone: "UTC".into(),
            start: 1320,
            end: 180,
            ..Config::default()
        };
        let midnight = Utc.with_ymd_and_hms(2026, 6, 21, 0, 0, 0).unwrap();
        let p = plan(&c, midnight);
        assert!(p.light && p.rise.is_none() && p.set.is_none());
        assert_eq!(p.future[0], (midnight + Duration::hours(3), false));
        assert!(!plan(&c, p.future[0].0).light);
        assert!(plan(&c, midnight + Duration::hours(22)).light);
    }
}
