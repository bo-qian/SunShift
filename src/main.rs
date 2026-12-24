#![windows_subsystem = "windows"]
#![allow(unsafe_op_in_unsafe_fn)]
mod core;
mod paint;
mod platform;
mod solar;
mod support;
mod ui;
mod update;
use crate::core::*;
use crate::platform::*;
use chrono::Utc;
use windows::{
    Win32::{
        Foundation::*,
        System::{Console::*, Threading::CreateMutexW, WinRT::*},
        UI::WindowsAndMessaging::*,
    },
    core::w,
};

const USAGE: &str = "SunShift.exe [--status | --diagnostics | --sync | --repair | --light | --dark | --auto [CITY [--country CC]] | --time HH:MM HH:MM | --restore | --licenses | --version]";
fn minutes(s: &str) -> Res<i32> {
    let invalid = || "Expected a 24-hour time (HH:MM)".to_string();
    let (h, m) = s.split_once(':').ok_or_else(invalid)?;
    if h.is_empty()
        || h.len() > 2
        || m.len() != 2
        || !h.bytes().chain(m.bytes()).all(|c| c.is_ascii_digit())
    {
        return Err(invalid());
    }
    let h: i32 = h.parse().map_err(|_| invalid())?;
    let m: i32 = m.parse().map_err(|_| invalid())?;
    if h >= 24 || m >= 60 {
        return Err(invalid());
    }
    Ok(h * 60 + m)
}
fn city(query: &str, country: Option<&str>) -> Res<Place> {
    if country.is_some_and(|c| c.len() != 2 || !c.bytes().all(|b| b.is_ascii_alphabetic())) {
        return Err("Use a two-letter country code".into());
    }
    let mut list = exact_cities(query)
        .into_iter()
        .filter(|p| country.is_none_or(|c| p.country.eq_ignore_ascii_case(c)));
    let first = list
        .next()
        .ok_or("City not found. Specify a complete city name.")?;
    if list.next().is_some() {
        return Err("Ambiguous city. Specify --country CC or choose a city in the app.".into());
    }
    Ok(first)
}
fn command(c: &mut Config, args: &[&str]) -> Res<()> {
    match args {
        ["--light"] => c.mode = 0,
        ["--dark"] => c.mode = 1,
        ["--auto"] => {
            c.mode = 2;
            c.fixed = false
        }
        ["--auto", q] | ["--auto", q, "--country", _] => {
            let place = city(q, args.get(3).copied())?;
            c.select(&place);
            c.locate = false;
            c.fixed = false;
            c.mode = 2;
        }
        ["--time", a, b] => {
            let (a, b) = (minutes(a)?, minutes(b)?);
            if a == b {
                return Err("Light and dark times must differ".into());
            }
            c.mode = 2;
            c.fixed = true;
            c.start = a;
            c.end = b;
        }
        _ => return Err(USAGE.into()),
    }
    Ok(())
}
fn gui() -> Res<()> {
    // Serialize only the preferences window. Scheduled tasks can still run while it is open.
    unsafe {
        let handle = CreateMutexW(None, false, w!("Local\\SunShift-Rust-Settings"))
            .map_err(|e| e.to_string())?;
        let existing = GetLastError() == ERROR_ALREADY_EXISTS;
        let result = if existing {
            let mut shown = false;
            for _ in 0..50 {
                if let Ok(h) = FindWindowW(w!("SunShiftRustPreview"), None) {
                    if IsIconic(h).as_bool() {
                        let _ = ShowWindowAsync(h, SW_RESTORE);
                    }
                    let _ = SetForegroundWindow(h);
                    shown = true;
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(40));
            }
            if shown {
                Ok(())
            } else {
                Err("SunShift is already starting".into())
            }
        } else {
            ui::run()
        };
        let _ = CloseHandle(handle);
        result
    }
}
fn run(args: &[&str]) -> Res<()> {
    match args {
        [] => gui(),
        ["--sync"] => sync(),
        ["--repair"] => support::repair(),
        ["--restore"] => restore(),
        ["--uninstall"] => uninstall(),
        ["--status"] => {
            let c = read()?;
            let x = themes();
            println!(
                "SunShift Rust {} | system={} apps={} | saved={} scheduled={}",
                env!("CARGO_PKG_VERSION"),
                x[0],
                x[1],
                c.is_some(),
                healthy()
            );
            if let Some(c) = c {
                let p = plan(&c, Utc::now());
                let next = if c.mode == 2 {
                    p.future.first().map(|t| t.0.to_rfc3339())
                } else {
                    None
                };
                println!(
                    "mode={} zone={} light={} next_utc={}",
                    c.mode,
                    c.zone,
                    p.light,
                    next.as_deref().unwrap_or("-")
                );
            }
            Ok(())
        }
        ["--diagnostics"] => {
            println!("{}", support::diagnostics(true));
            Ok(())
        }
        ["--version"] => {
            println!("SunShift {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        ["--licenses"] => {
            let data = miniz_oxide::inflate::decompress_to_vec(include_bytes!(concat!(
                env!("OUT_DIR"),
                "/licenses.bin"
            )))
            .map_err(|_| "License data unreadable")?;
            println!("{}", String::from_utf8_lossy(&data));
            Ok(())
        }
        ["--help"] | ["-h"] => {
            println!("{USAGE}");
            Ok(())
        }
        ["--time" | "--auto" | "--light" | "--dark", ..] => {
            let mut c = read()?.unwrap_or_default();
            command(&mut c, args)?;
            apply(&mut c, false)
        }
        _ => Err(USAGE.into()),
    }
}
fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    unsafe {
        if !args.is_empty() && !matches!(args[0], "--sync" | "--uninstall") {
            let _ = AttachConsole(ATTACH_PARENT_PROCESS);
        }
        if RoInitialize(RO_INIT_SINGLETHREADED).is_err() {
            std::process::exit(2)
        }
    }
    let result = run(&args);
    unsafe {
        RoUninitialize();
    }
    if let Err(e) = result {
        if matches!(
            args.as_slice(),
            [] | ["--sync"] | ["--repair"] | ["--restore"] | ["--uninstall"]
        ) {
            log(&e)
        }
        if args.is_empty() {
            let msg: Vec<_> = e.encode_utf16().chain([0]).collect();
            unsafe {
                let _ = MessageBoxW(
                    None,
                    windows::core::PCWSTR(msg.as_ptr()),
                    w!("SunShift"),
                    MB_ICONERROR,
                );
            }
        } else {
            eprintln!("{e}")
        }
        std::process::exit(1)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn command_input() {
        let mut c = Config::default();
        for args in [
            &["--time", "24:00", "09:30"][..],
            &["--time", "7:05", "07:05"],
            &["--time", "7:60", "01:00"],
            &["--light", "unexpected"],
            &["--auto", ""],
        ] {
            assert!(command(&mut c, args).is_err())
        }
        command(&mut c, &["--time", "22:30", "6:00"]).unwrap();
        assert_eq!((c.start, c.end, c.mode), (1350, 360, 2));
    }
    #[test]
    fn command_cities() {
        assert!(city("Lond", None).is_err());
        assert!(city("London", None).is_err());
        assert_eq!(city("lun dun", Some("gb")).unwrap().zone, "Europe/London");
        assert_eq!(city("上海", None).unwrap().zone, "Asia/Shanghai");
    }
}
