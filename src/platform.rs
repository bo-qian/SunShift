mod schedule;
mod snapshot;
use crate::core::*;
use chrono::{Local, Utc};
use schedule::{current, exe, existing_other, legacy_owner, same};
pub use schedule::{healthy, task_info};
pub use snapshot::read;
use snapshot::{clear, read_locked, recover_for_open, save};
use std::{env, fs, path::PathBuf, time::Duration};
use windows::{
    Devices::Geolocation::*,
    Foundation::TimeSpan,
    Win32::{
        Foundation::*,
        System::{Com::*, Registry::*, TaskScheduler::*, Variant::VARIANT, WinRT::*},
        UI::WindowsAndMessaging::*,
    },
    core::*,
};
pub type Res<T> = std::result::Result<T, String>;
const KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
const VALUES: [PCWSTR; 2] = [w!("SystemUsesLightTheme"), w!("AppsUseLightTheme")];
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
pub fn dir() -> PathBuf {
    PathBuf::from(env::var_os("LOCALAPPDATA").unwrap_or_default()).join("SunShift-Rust")
}
fn file() -> PathBuf {
    dir().join("config.json")
}
pub fn save_lang(v: u8) {
    let _ = fs::create_dir_all(dir());
    let _ = fs::write(dir().join("language"), [v]);
}
pub fn lang() -> u8 {
    fs::read(dir().join("language"))
        .ok()
        .and_then(|s| s.first().copied())
        .filter(|v| *v < 3)
        .unwrap_or(0)
}
pub fn en(v: u8) -> bool {
    v == 2
        || v == 0
            && unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() & 1023 != 4 }
}
pub fn log(reason: &str) {
    let _ = fs::create_dir_all(dir());
    let _ = fs::write(
        dir().join("last-error.txt"),
        format!("{} {}", Local::now().format("%F %T"), reason),
    );
}
fn guard() -> Res<fs::File> {
    fs::create_dir_all(dir()).map_err(err)?;
    let f = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(dir().join("state.lock"))
        .map_err(err)?;
    for _ in 0..80 {
        if f.try_lock().is_ok() {
            return Ok(f);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Err("Busy".into())
}
pub fn themes() -> [u32; 2] {
    unsafe {
        VALUES.map(|v| {
            let mut n = 1u32;
            let mut size = 4;
            let _ = RegGetValueW(
                HKEY_CURRENT_USER,
                KEY,
                v,
                RRF_RT_REG_DWORD,
                None,
                Some((&raw mut n).cast()),
                Some(&mut size),
            );
            n.min(1)
        })
    }
}
fn write(v: [u32; 2], targets: [bool; 2]) -> Res<()> {
    let prev = themes();
    if !(0..2).any(|i| targets[i] && v[i] != prev[i]) {
        return Ok(());
    }
    unsafe {
        for (i, key) in VALUES.into_iter().enumerate() {
            if targets[i] && v[i] != prev[i] {
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    KEY,
                    key,
                    REG_DWORD.0,
                    Some((&raw const v[i]).cast()),
                    4,
                )
                .ok()
                .map_err(err)?;
            }
        }
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            WPARAM(0),
            LPARAM(w!("ImmersiveColorSet").as_ptr() as isize),
            SMTO_ABORTIFHUNG,
            400,
            None,
        );
    }
    Ok(())
}
fn folder() -> Result<ITaskFolder> {
    unsafe {
        let svc: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        let v = VARIANT::default();
        svc.Connect(&v, &v, &v, &v)?;
        svc.GetFolder(&BSTR::from("\\"))
    }
}
fn user() -> String {
    format!(
        "{}\\{}",
        env::var("USERDOMAIN").unwrap_or_default(),
        env::var("USERNAME").unwrap_or_default()
    )
}
fn name() -> BSTR {
    BSTR::from(format!("SunShift-Rust-{}", user().replace('\\', "-")).as_str())
}
fn xml(x: &str) -> String {
    x.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
fn task() -> Result<Option<IRegisteredTask>> {
    unsafe {
        match folder()?.GetTask(&name()) {
            Ok(t) => Ok(Some(t)),
            Err(e) if e.code().0 as u32 == 0x80070002 => Ok(None),
            Err(e) => Err(e),
        }
    }
}
fn stop() -> Res<()> {
    if task().map_err(err)?.is_some() {
        unsafe {
            folder().map_err(err)?.DeleteTask(&name(), 0).map_err(err)?;
        }
    }
    Ok(())
}
fn register(c: &Config) -> Res<()> {
    if c.mode != 2 {
        return stop();
    }
    let plan = plan(c, Utc::now());
    if plan.future.windows(2).any(|x| x[0].0 == x[1].0) {
        return Err("Coincident times".into());
    }
    let mut triggers = String::new();
    for (dt, _) in plan.future.iter().take(6) {
        triggers.push_str(&format!(
            "<TimeTrigger><StartBoundary>{}</StartBoundary></TimeTrigger>",
            dt.format("%FT%TZ")
        ));
    }
    let day = Local::now().date_naive().succ_opt().unwrap();
    let exe = xml(&exe()?);
    let id = xml(&user());
    let body = format!(
        r#"<Task version="1.4" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
<RegistrationInfo><Description>SunShift Rust · appearance schedule</Description></RegistrationInfo>
<Triggers>{triggers}
<CalendarTrigger><StartBoundary>{day}T00:02:00</StartBoundary><ScheduleByDay><DaysInterval>1</DaysInterval></ScheduleByDay></CalendarTrigger>
<LogonTrigger><UserId>{id}</UserId></LogonTrigger>
<SessionStateChangeTrigger><UserId>{id}</UserId><StateChange>SessionUnlock</StateChange></SessionStateChangeTrigger>
<EventTrigger><Subscription>&lt;QueryList&gt;&lt;Query Id='0' Path='System'&gt;&lt;Select Path='System'&gt;*[System[(Provider[@Name='Microsoft-Windows-Power-Troubleshooter'] and EventID=1) or (Provider[@Name='Microsoft-Windows-Kernel-General'] and EventID=22)]]&lt;/Select&gt;&lt;/Query&gt;&lt;/QueryList&gt;</Subscription></EventTrigger>
</Triggers>
<Principals><Principal id="Owner"><UserId>{id}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
<Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><StartWhenAvailable>true</StartWhenAvailable><ExecutionTimeLimit>PT2M</ExecutionTimeLimit></Settings>
<Actions Context="Owner"><Exec><Command>{exe}</Command><Arguments>--sync</Arguments></Exec></Actions></Task>"#
    );
    unsafe {
        let v = VARIANT::default();
        folder()
            .map_err(err)?
            .RegisterTask(
                &name(),
                &BSTR::from(body.as_str()),
                6,
                &v,
                &v,
                TASK_LOGON_INTERACTIVE_TOKEN,
                &v,
            )
            .map_err(err)?;
    }
    Ok(())
}
const OTHER: &str = "Another SunShift copy is active. Restore it before switching copies.";
fn ownership(c: &Config) -> Res<String> {
    if !c.owner.is_empty() {
        return Ok(c.owner.clone());
    }
    if c.mode == 2 {
        return Ok(legacy_owner()?.unwrap_or_default());
    }
    Ok(String::new())
}
fn migrate(c: &mut Config, here: &str) {
    // 0.x saved the approximate device fix. Keep public city coordinates only.
    if c.schema == 0
        && c.locate
        && let Some(p) = nearest(c.lat, c.lon)
    {
        c.select(&p);
    }
    c.schema = 1;
    c.owner = here.to_owned();
}
fn original_for(c: &Config, prior: [u32; 2]) -> [u32; 2] {
    [
        if c.system { c.orig[0] } else { prior[0] },
        if c.apps { c.orig[1] } else { prior[1] },
    ]
}
fn transition(c: &mut Config, old: Option<&Config>, prior: [u32; 2], v: u32) -> [u32; 2] {
    // Capture each target when first acquiring it. Release a deselected
    // target immediately and never touch a target we haven't managed.
    c.orig = old.map_or(prior, |o| original_for(o, prior));
    [
        if c.system { v } else { c.orig[0] },
        if c.apps { v } else { c.orig[1] },
    ]
}
fn managed(c: &Config, old: Option<&Config>) -> [bool; 2] {
    // Include releases, but never overwrite a concurrent manual edit to an
    // unrelated target between our initial read and the final registry write.
    [
        c.system || old.is_some_and(|v| v.system),
        c.apps || old.is_some_and(|v| v.apps),
    ]
}
fn rollback(
    old: Option<&Config>,
    prior: [u32; 2],
    targets: [bool; 2],
    reschedule: bool,
    cause: String,
) -> String {
    let themes_result = write(prior, targets);
    let settings = old.map_or_else(|| clear(&file()), save);
    let schedule = if reschedule {
        old.map_or_else(stop, register)
    } else {
        Ok(())
    };
    if themes_result.is_err() || settings.is_err() || schedule.is_err() {
        format!("{cause}. Rollback incomplete. Check settings and task.")
    } else {
        cause
    }
}
pub fn apply(c: &mut Config, background: bool) -> Res<()> {
    let _guard = guard()?;
    if !c.valid() {
        return Err("Invalid settings".into());
    }
    let old = read_locked(&file())?;
    if background
        && old
            .as_ref()
            .is_none_or(|o| o.mode != 2 || o.revision != c.revision)
    {
        return Ok(());
    }
    if dir()
        .parent()
        .is_some_and(|p| p.join("SunShift/settings.json").exists())
    {
        return Err("Restore WinUI SunShift first".into());
    }
    let here = exe()?;
    if let Some(o) = &old {
        if existing_other(&ownership(o)?, &here) {
            return Err(OTHER.into());
        }
        if !background && c.revision != o.revision {
            return Err("Settings changed. Reopen SunShift.".into());
        }
    } else if c.revision != 0 {
        return Err("Settings were restored. Reopen SunShift.".into());
    }
    let prior = themes();
    let mut next = c.clone();
    migrate(&mut next, &here);
    let now = Utc::now();
    let light = plan(&next, now).light as u32;
    let after = transition(&mut next, old.as_ref(), prior, light);
    // Only an intentional edit changes the revision. An automatic refresh
    // must not invalidate a user's open draft every time a trigger runs.
    if !background {
        next.revision = now.timestamp_micros().max(c.revision.saturating_add(1));
    }
    next.switched = if after != prior {
        now.timestamp()
    } else {
        old.as_ref().map_or(0, |o| o.switched)
    };
    // Do not require an operational scheduler to apply a standalone fixed
    // theme. Leaving automatic mode still requires cancelling the old job.
    let reschedule = next.mode == 2 || old.as_ref().is_some_and(|c| c.mode == 2);
    if reschedule {
        register(&next)?;
    }
    if let Err(e) = save(&next) {
        return Err(rollback(old.as_ref(), prior, [false; 2], reschedule, e));
    }
    let targets = managed(&next, old.as_ref());
    if let Err(e) = write(after, targets) {
        return Err(rollback(old.as_ref(), prior, targets, reschedule, e));
    }
    *c = next;
    Ok(())
}
fn release(uninstalling: bool) -> Res<()> {
    let _guard = guard()?;
    let here = exe()?;
    let Some(c) = read_locked(&file())? else {
        if legacy_owner()
            .ok()
            .flatten()
            .is_some_and(|owner| same(&here, &owner))
        {
            stop()?
        }
        return Ok(());
    };
    let owner = ownership(&c)?;
    if uninstalling && !same(&owner, &here) {
        return Ok(());
    }
    if existing_other(&owner, &here) {
        return Err(OTHER.into());
    }
    let prior = themes();
    if c.mode == 2 {
        stop()?;
    }
    let targets = managed(&c, None);
    if let Err(e) = write(original_for(&c, prior), targets).and_then(|_| clear(&file())) {
        return Err(rollback(Some(&c), prior, targets, c.mode == 2, e));
    }
    Ok(())
}
pub fn restore() -> Res<()> {
    release(false)
}
pub fn uninstall() -> Res<()> {
    release(true)
}

fn reconcile(mut c: Config, force: bool) -> Res<Config> {
    let here = exe()?;
    let owner = ownership(&c)?;
    if existing_other(&owner, &here) {
        return Ok(c);
    }
    // A fixed-mode legacy profile has no task to establish ownership.
    if owner.is_empty() && c.mode != 2 && force {
        return Ok(c);
    }
    let changed = c.schema == 0 || !same(&c.owner, &here);
    let original = c.clone();
    migrate(&mut c, &here);
    if changed {
        c.revision = Utc::now().timestamp_micros();
    }
    // Migration must not redirect a task until its updated owner is durable.
    if changed && let Err(e) = save(&c) {
        if save(&original).is_err() {
            log("Could not restore original profile after failed migration")
        }
        return Err(e);
    }
    let result = if c.mode == 2 && (force || changed || !current(&c)) {
        register(&c)
    } else if c.mode != 2
        && legacy_owner()
            .ok()
            .flatten()
            .is_some_and(|v| same(&v, &here))
    {
        stop()
    } else {
        Ok(())
    };
    if let Err(e) = result {
        if changed {
            save(&original)?;
        }
        return Err(e);
    }
    Ok(c)
}
pub fn repair() -> Res<()> {
    let _g = guard()?;
    if let Some(c) = read_locked(&file())? {
        reconcile(c, true)?;
    }
    Ok(())
}
pub fn open() -> Res<Option<Config>> {
    let _g = guard()?;
    match recover_for_open(&file()) {
        Ok(Some(c)) => match reconcile(c.clone(), false) {
            Ok(updated) => Ok(Some(updated)),
            Err(e) => {
                log(&e);
                Ok(Some(c))
            }
        },
        Ok(None) => Ok(None),
        Err(e) => {
            if e.starts_with("Corrupt")
                && let Ok(Some(owner)) = legacy_owner()
                && same(&owner, &exe()?)
            {
                stop()?;
            }
            log(&e);
            Err(e)
        }
    }
}
pub fn locate(prompt: bool) -> Result<Config> {
    unsafe {
        RoInitialize(RO_INIT_MULTITHREADED)?;
    }
    if prompt && Geolocator::RequestAccessAsync()?.join()? != GeolocationAccessStatus::Allowed {
        return Err(Error::from(E_ACCESSDENIED));
    }
    let g = Geolocator::new()?;
    let fix = g
        .GetGeopositionAsyncWithAgeAndTimeout(
            TimeSpan {
                Duration: if prompt { 0 } else { 3_000_000_000 },
            },
            TimeSpan {
                Duration: 100_000_000,
            },
        )?
        .join()?
        .Coordinate()?;
    let (lat, lon) = (fix.Latitude()?, fix.Longitude()?);
    let p = nearest(lat, lon)
        .filter(|_| fix.Accuracy().unwrap_or(1e9) < 50000.)
        .ok_or_else(|| Error::from(E_FAIL))?;
    let mut c = Config::default();
    c.select(&p);

    Ok(c)
}
pub fn set_pos(c: &mut Config, pos: Config) {
    c.name = pos.name;
    c.english = pos.english;
    c.zone = pos.zone;
    c.lat = pos.lat;
    c.lon = pos.lon;
    c.fallback = false;
}
fn resolve_location(c: &mut Config, fix: Option<Config>) {
    match fix {
        Some(pos) => set_pos(c, pos),
        None => c.fallback = true,
    }
}
pub fn sync() -> Res<()> {
    let cfg = {
        let _guard = guard()?;
        read_locked(&file())?
    };
    if let Some(mut c) = cfg
        && c.mode == 2
    {
        if existing_other(&ownership(&c)?, &exe()?) {
            return Err(OTHER.into());
        }
        if c.locate && !c.fixed {
            let fix = std::thread::Builder::new()
                .spawn(|| locate(false).ok())
                .ok()
                .and_then(|t| t.join().ok())
                .flatten();
            resolve_location(&mut c, fix);
            if c.fallback {
                log("Location unavailable. Retaining previous city.");
            }
        }
        apply(&mut c, true)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn target_mask_excludes_manual_changes_but_includes_releases() {
        let apps = Config {
            system: false,
            ..Config::default()
        };
        let system = Config {
            apps: false,
            ..Config::default()
        };
        assert_eq!(managed(&apps, None), [false, true]);
        assert_eq!(managed(&system, Some(&system)), [true, false]);
        assert_eq!(managed(&apps, Some(&system)), [true, true]);
    }
    #[test]
    fn denied_location_keeps_the_previous_city_and_recovers_on_next_sync() {
        let mut c = Config {
            locate: true,
            rise: 12,
            apps: false,
            ..Config::default()
        };
        resolve_location(&mut c, None);
        assert!(c.locate && c.fallback);
        assert_eq!(c.zone, "Asia/Shanghai");
        let mut london = Config::default();
        london.select(&exact_cities("London")[0]);
        resolve_location(&mut c, Some(london));
        assert!(c.locate && !c.fallback && !c.apps);
        assert_eq!(c.rise, 12);
        assert_eq!(c.zone, "Europe/London");
    }
    #[test]
    fn restore_never_changes_an_unmanaged_target() {
        for (system, apps) in [(true, false), (false, true), (true, true)] {
            let mut c = Config {
                system,
                apps,
                ..Config::default()
            };
            let first = transition(&mut c, None, [0, 0], 1);
            assert_eq!(first, [system as u32, apps as u32]);
            // The user manually changed whichever target we don't own.
            assert_eq!(
                original_for(&c, [1, 1]),
                [u32::from(!system), u32::from(!apps)]
            );
        }
    }
    #[test]
    fn release_and_reacquire_use_the_correct_baseline() {
        let mut c = Config {
            apps: false,
            ..Config::default()
        };
        assert_eq!(transition(&mut c, None, [0, 0], 1), [1, 0]);
        let mut swapped = Config {
            system: false,
            ..Config::default()
        };
        assert_eq!(transition(&mut swapped, Some(&c), [1, 1], 0), [0, 0]);
        assert_eq!(swapped.orig, [0, 1]);
        assert_eq!(original_for(&swapped, [1, 0]), [1, 1]);
        let mut both = Config::default();
        assert_eq!(transition(&mut both, Some(&swapped), [1, 0], 0), [0, 0]);
        assert_eq!(original_for(&both, [0, 0]), [1, 1]);
    }
    #[test]
    fn legacy_location_is_replaced_by_public_city_coordinates() {
        let mut c = Config {
            schema: 0,
            locate: true,
            lat: 31.18,
            lon: 121.43,
            ..Config::default()
        };
        let p = nearest(c.lat, c.lon).unwrap();
        migrate(&mut c, "example");
        assert_eq!(c.schema, 1);
        assert_eq!(c.owner, "example");
        assert_eq!((c.lat, c.lon), (p.lat, p.lon));
    }
}
