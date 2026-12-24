//! Configuration persistence. The primary file is the commit point; the
//! second copy is never authoritative over a valid primary or newer schema.
use super::*;
use std::io::{ErrorKind, Write};
use std::path::Path;

const CORRUPT: &str = "Invalid configuration";
const FUTURE: &str = "Newer SunShift configuration. Use the newer version.";
fn load(path: &Path) -> Res<Option<Config>> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(err(e)),
    };
    let data: serde_json::Value =
        serde_json::from_slice(bytes.strip_prefix(&[239, 187, 191]).unwrap_or(&bytes))
            .map_err(|_| CORRUPT)?;
    if data
        .get("schema")
        .and_then(|v| v.as_u64())
        .is_some_and(|v| v > 1)
    {
        return Err(FUTURE.into());
    }
    let c: Config = serde_json::from_value(data).map_err(|_| CORRUPT)?;
    if !c.valid() || (!c.owner.is_empty() && !Path::new(&c.owner).is_absolute()) {
        return Err(CORRUPT.into());
    }
    Ok(Some(c))
}
fn backup(path: &Path) -> PathBuf {
    path.with_file_name("config.backup.json")
}

pub(super) fn read_locked(path: &Path) -> Res<Option<Config>> {
    match load(path) {
        Ok(None) => {
            // A successful restore removes the backup first. If just the
            // primary vanished we can still recover the managed targets.
            let copy = load(&backup(path))?;
            if let Some(c) = copy.as_ref() {
                replace(path, &serde_json::to_vec_pretty(c).map_err(err)?)?;
            }
            Ok(copy)
        }
        Err(e) if e == CORRUPT => {
            if let Some(c) = load(&backup(path))? {
                replace(path, &serde_json::to_vec_pretty(&c).map_err(err)?)?;
                #[cfg(not(test))]
                log("Recovered damaged configuration from redundant snapshot");
                Ok(Some(c))
            } else {
                Err(e)
            }
        }
        result => result,
    }
}
pub fn read() -> Res<Option<Config>> {
    load(&file())
}
fn replace(path: &Path, bytes: &[u8]) -> Res<()> {
    let tmp = path.with_extension("new");
    let mut writer = fs::File::create(&tmp).map_err(err)?;
    writer.write_all(bytes).map_err(err)?;
    writer.sync_all().map_err(err)?;
    drop(writer);
    fs::rename(&tmp, path).map_err(err)
}
pub(super) fn save_to(path: &Path, c: &Config) -> Res<()> {
    let bytes = serde_json::to_vec_pretty(c).map_err(err)?;
    replace(&backup(path), &bytes)?;
    replace(path, &bytes)
}
pub(super) fn save(c: &Config) -> Res<()> {
    save_to(&file(), c)
}
pub(super) fn clear(path: &Path) -> Res<()> {
    for p in [backup(path), path.to_owned()] {
        match fs::remove_file(p) {
            Ok(()) => {}
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(err(e)),
        }
    }
    Ok(())
}
pub(super) fn recover_for_open(path: &Path) -> Res<Option<Config>> {
    match read_locked(path) {
        Err(e) if e == CORRUPT => {
            // Never quarantine newer versions or transient read errors.
            let suffix = Utc::now().timestamp_micros();
            for candidate in [backup(path), path.to_owned()] {
                if candidate.is_file() {
                    fs::rename(
                        &candidate,
                        candidate.with_extension(format!("invalid-{suffix}")),
                    )
                    .map_err(err)?;
                }
            }
            Err("Corrupt configuration isolated. Review settings before applying.".into())
        }
        r => r,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn snapshot_recovery_and_forward_compatibility() {
        // A temporary test directory is isolated from the user's real profile.
        let dir = env::temp_dir().join(format!(
            "SunShift-snapshot-{}-{}",
            std::process::id(),
            Utc::now().timestamp_micros()
        ));
        fs::create_dir(&dir).unwrap();
        let f = dir.join("config.json");
        let c = Config {
            orig: [0, 1],
            mode: 1,
            ..Config::default()
        };
        save_to(&f, &c).unwrap();
        fs::remove_file(&f).unwrap();
        assert_eq!(read_locked(&f).unwrap().unwrap().orig, [0, 1]);
        assert!(f.is_file());
        fs::write(&f, b"truncated").unwrap();
        assert_eq!(read_locked(&f).unwrap().unwrap().orig, [0, 1]);
        fs::write(&f, br#"{"schema":100}"#).unwrap();
        assert_eq!(recover_for_open(&f).unwrap_err(), FUTURE);
        assert_eq!(fs::read(&f).unwrap(), br#"{"schema":100}"#);
        let mut legacy = serde_json::to_value(c).unwrap();
        legacy.as_object_mut().unwrap().remove("schema");
        legacy.as_object_mut().unwrap().remove("owner");
        fs::write(&f, serde_json::to_vec(&legacy).unwrap()).unwrap();
        assert_eq!(load(&f).unwrap().unwrap().schema, 0);
        clear(&f).unwrap();
        assert!(!f.exists() && !backup(&f).exists());
        fs::remove_dir(dir).unwrap();
    }
}
