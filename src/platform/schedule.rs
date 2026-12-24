//! Inspect Task Scheduler's typed definition, including exact action path and
//! UTC boundaries. Comparing XML substrings can accept unrelated actions.
use super::*;
use chrono::{DateTime, TimeZone};
use std::path::Path;
pub(super) fn exe() -> Res<String> {
    env::current_exe()
        .map_err(err)?
        .into_os_string()
        .into_string()
        .map_err(|_| "Unsupported executable path".to_string())
}
pub(super) fn same(a: &str, b: &str) -> bool {
    a.trim_start_matches(r"\\?\")
        .eq_ignore_ascii_case(b.trim_start_matches(r"\\?\"))
}
pub(super) fn existing_other(owner: &str, here: &str) -> bool {
    !owner.is_empty() && !same(owner, here) && Path::new(owner).try_exists().unwrap_or(true)
}
fn unix(date: f64) -> Option<i64> {
    // COM DATE is in the machine's local wall time. 1899 and 1999 are
    // returned by different Windows versions for tasks that never ran.
    if !date.is_finite() || date < 36526. {
        return None;
    }
    let naive = DateTime::from_timestamp(((date - 25569.) * 86400.).round() as i64, 0)?.naive_utc();
    Some(Local.from_local_datetime(&naive).latest()?.timestamp())
}
pub fn task_info() -> (bool, Option<i64>, Option<i32>) {
    let Ok(Some(t)) = task() else {
        return (false, None, None);
    };
    unsafe {
        (
            true,
            t.LastRunTime().ok().and_then(unix),
            t.LastTaskResult().ok(),
        )
    }
}
fn action(t: &IRegisteredTask) -> Result<(String, String)> {
    unsafe {
        let actions = t.Definition()?.Actions()?;
        let mut n = 0;
        actions.Count(&mut n)?;
        if n != 1 {
            return Err(Error::from(E_FAIL));
        }
        let a: IExecAction = actions.get_Item(1)?.cast()?;
        let mut path = BSTR::new();
        let mut args = BSTR::new();
        a.Path(&mut path)?;
        a.Arguments(&mut args)?;
        Ok((path.display().to_string(), args.display().to_string()))
    }
}
pub(super) fn legacy_owner() -> Res<Option<String>> {
    let Some(t) = task().map_err(err)? else {
        return Ok(None);
    };
    let (path, args) = action(&t).map_err(err)?;
    if args != "--sync" {
        return Err("Unexpected task action".into());
    }
    Ok(Some(path))
}
fn daily_boundary(value: &str, today: chrono::NaiveDate) -> bool {
    let Some((day, time)) = value.split_once('T') else {
        return false;
    };
    time.starts_with("00:02:00")
        && chrono::NaiveDate::parse_from_str(day, "%Y-%m-%d")
            .is_ok_and(|date| date <= today.succ_opt().unwrap_or(today))
}
fn event_subscription(value: &str) -> bool {
    let query = value.split_whitespace().collect::<String>();
    let exact = |id: &str| {
        query.split("EventID=").skip(1).any(|s| {
            s.strip_prefix(id)
                .is_some_and(|tail| tail.starts_with([')', ']']))
        })
    };
    query.contains("Microsoft-Windows-Power-Troubleshooter")
        && query.contains("Microsoft-Windows-Kernel-General")
        && exact("1")
        && exact("22")
}
fn matches(t: &IRegisteredTask, c: &Config) -> Result<bool> {
    let (path, args) = action(t)?;
    let Some(here) = exe().ok() else {
        return Ok(false);
    };
    if args != "--sync" || !same(&path, &here) || (!c.owner.is_empty() && !same(&c.owner, &here)) {
        return Ok(false);
    }
    let now = Utc::now();
    let mut times = vec![];
    let mut found = [false; 4];
    unsafe {
        if !t.Enabled()?.as_bool() || !matches!(t.LastTaskResult()?, 0 | 267009 | 267011) {
            return Ok(false);
        }
        let definition = t.Definition()?;
        let settings = definition.Settings()?;
        let mut flag = VARIANT_BOOL::default();
        settings.StartWhenAvailable(&mut flag)?;
        if !flag.as_bool() {
            return Ok(false);
        }
        settings.StopIfGoingOnBatteries(&mut flag)?;
        if flag.as_bool() {
            return Ok(false);
        }
        settings.DisallowStartIfOnBatteries(&mut flag)?;
        if flag.as_bool() {
            return Ok(false);
        }
        let list = definition.Triggers()?;
        let mut count = 0;
        list.Count(&mut count)?;
        if count != 10 {
            return Ok(false);
        }
        for i in 1..=count {
            let tr = list.get_Item(i)?;
            let mut ty = TASK_TRIGGER_TYPE2::default();
            tr.Type(&mut ty)?;
            tr.Enabled(&mut flag)?;
            if !flag.as_bool() {
                return Ok(false);
            }
            let mut value = BSTR::new();
            tr.EndBoundary(&mut value)?;
            if !value.is_empty() {
                return Ok(false);
            }
            match ty {
                TASK_TRIGGER_TIME => {
                    tr.StartBoundary(&mut value)?;
                    let Ok(at) = DateTime::parse_from_rfc3339(&value.display().to_string()) else {
                        return Ok(false);
                    };
                    if at > now {
                        times.push(at.timestamp())
                    }
                }
                TASK_TRIGGER_DAILY => {
                    let mut interval = 0;
                    tr.cast::<IDailyTrigger>()?.DaysInterval(&mut interval)?;
                    tr.StartBoundary(&mut value)?;
                    found[0] = interval == 1
                        && daily_boundary(&value.display().to_string(), Local::now().date_naive());
                }
                TASK_TRIGGER_LOGON => found[1] = true,
                TASK_TRIGGER_SESSION_STATE_CHANGE => {
                    let mut change = TASK_SESSION_STATE_CHANGE_TYPE::default();
                    tr.cast::<ISessionStateChangeTrigger>()?
                        .StateChange(&mut change)?;
                    found[2] = change == TASK_SESSION_UNLOCK;
                }
                TASK_TRIGGER_EVENT => {
                    tr.cast::<IEventTrigger>()?.Subscription(&mut value)?;
                    found[3] = event_subscription(&value.display().to_string());
                }
                _ => return Ok(false),
            }
        }
    }
    times.sort_unstable();
    let expected = plan(c, now)
        .future
        .into_iter()
        .take(6)
        .map(|x| x.0.timestamp())
        .collect::<Vec<_>>();
    Ok(found.into_iter().all(|v| v) && times == expected)
}
pub(super) fn current(c: &Config) -> bool {
    c.mode == 2
        && task()
            .ok()
            .flatten()
            .is_some_and(|t| matches(&t, c).unwrap_or(false))
}
pub fn healthy() -> bool {
    read().ok().flatten().as_ref().is_some_and(current)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn delayed_calibration_or_wrong_wake_event_is_unhealthy() {
        let today = chrono::NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
        assert!(daily_boundary("2027-01-01T00:02:00", today));
        assert!(!daily_boundary("2028-01-01T00:02:00", today));
        assert!(!daily_boundary("2026-12-31T00:12:00", today));
        let query = "(Microsoft-Windows-Power-Troubleshooter and EventID=1) or (Microsoft-Windows-Kernel-General and EventID=22)";
        assert!(event_subscription(query));
        assert!(!event_subscription(
            &query.replace("EventID=1", "EventID=12")
        ));
        assert!(!event_subscription(
            &query.replace("EventID=22", "EventID=221")
        ));
    }
    #[test]
    fn local_ole_timestamp() {
        assert_eq!(unix(36494.), None);
        let date = unix(45292.5).unwrap();
        assert_eq!(
            DateTime::from_timestamp(date, 0)
                .unwrap()
                .with_timezone(&Local)
                .format("%F %T")
                .to_string(),
            "2024-01-01 12:00:00"
        );
    }
    #[test]
    fn path_checks() {
        assert!(same(r"\\?\D:\App\SunShift.exe", r"d:\APP\SunShift.exe"));
        assert!(!same(r"D:\App\SunShift.exe.bak", r"D:\App\SunShift.exe"));
        assert!(existing_other(&exe().unwrap(), r"D:\Other\SunShift.exe"));
    }
}
