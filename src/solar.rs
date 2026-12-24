//! Offline apparent sunrise and sunset, using NOAA solar equations.
//! The civil date is expressed as whole days since 1970-01-01.
fn sin(a: f64) -> f64 {
    a.to_radians().sin()
}
fn cos(a: f64) -> f64 {
    a.to_radians().cos()
}

/// UTC minutes relative to the requested date. Negative values are valid.
/// Polar days/nights produce NaN, handled by the caller.
#[unsafe(no_mangle)]
pub extern "C" fn solar_event(day: i32, lat: f64, lon: f64, rise: i32) -> f64 {
    if lat.abs() > 90. || lon.abs() > 180. {
        return f64::NAN;
    }
    let direction = if rise != 0 { -1. } else { 1. };
    let mut min = 720. - 4. * lon + direction * 360.;
    for _ in 0..4 {
        let t = (day as f64 - 10957.5 + min / 1440.) / 36525.;
        let l = (280.46646 + t * (36000.76983 + 0.0003032 * t)) % 360.;
        let m = 357.52911 + t * (35999.05029 - 0.0001537 * t);
        let e = 0.016708634 - t * (0.000042037 + 0.0000001267 * t);
        let w = 125.04 - 1934.136 * t;
        let lambda = l
            + sin(m) * (1.914602 - t * (0.004817 + 0.000014 * t))
            + sin(2. * m) * (0.019993 - 0.000101 * t)
            + sin(3. * m) * 0.000289
            - 0.00569
            - 0.00478 * sin(w);
        let ob = 23.43929111 - 0.01300417 * t + 0.00256 * cos(w);
        let dec = (sin(ob) * sin(lambda)).asin().to_degrees();
        let y = (ob / 2.).to_radians().tan().powi(2);
        let eq = 4.
            * (y * sin(2. * l) - 2. * e * sin(m) + 4. * e * y * sin(m) * cos(2. * l)
                - 0.5 * y * y * sin(4. * l)
                - 1.25 * e * e * sin(2. * m))
            .to_degrees();
        let h = ((cos(90.833) - sin(lat) * sin(dec)) / (cos(lat) * cos(dec)))
            .acos()
            .to_degrees();
        min = 720. - 4. * lon + direction * 4. * h - eq;
    }
    min
}

/// Handles schedules crossing midnight, with inclusive start and exclusive end.
#[unsafe(no_mangle)]
pub extern "C" fn light_at(now: i32, start: i32, end: i32) -> i32 {
    i32::from((now - start).rem_euclid(86400) < (end - start).rem_euclid(86400))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shanghai() {
        let a = solar_event(20811, 31.2304, 121.4737, 1) + 480.;
        let b = solar_event(20811, 31.2304, 121.4737, 0) + 480.;
        assert!((a - 410.).abs() < 2. && (b - 1017.).abs() < 2.);
    }
    #[test]
    fn year() {
        for day in 20811..21177 {
            let a = ((solar_event(day, 31.23, 121.47, 1) + 480.) * 60.) as i32;
            let b = ((solar_event(day, 31.23, 121.47, 0) + 480.) * 60.) as i32;
            assert!(a > 0 && a < b && b < 86400);
            assert_eq!(
                [
                    light_at(a - 1, a, b),
                    light_at(a, a, b),
                    light_at(b - 1, a, b),
                    light_at(b, a, b)
                ],
                [0, 1, 1, 0]
            );
        }
    }
    #[test]
    fn overnight() {
        assert_eq!(light_at(0, 80000, 5000), 1);
        assert_eq!(light_at(40000, 80000, 5000), 0);
    }
    #[test]
    fn polar() {
        assert!(solar_event(20811, 89., 0., 1).is_nan());
    }
}
