//! The program `adb`: finding it, and having it start the server.

use std::{
    env,
    ffi::OsString,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

use tokio::{process::Command, time::timeout};

use crate::Error;

const PATIENCE: Duration = Duration::from_secs(15);

/// Where `adb` may be, the likeliest place first.
fn places(var: impl Fn(&str) -> Option<OsString>) -> Vec<PathBuf> {
    let path = var("PATH").unwrap_or_default();
    let mut folders: Vec<PathBuf> = env::split_paths(&path).collect();
    for name in ["ANDROID_HOME", "ANDROID_SDK_ROOT"] {
        folders.extend(var(name).map(|sdk| Path::new(&sdk).join("platform-tools")));
    }
    if let Some(home) = var("HOME") {
        folders.push(Path::new(&home).join("Android/Sdk/platform-tools"));
    }
    folders.extend(
        ["/usr/bin", "/usr/lib/android-sdk/platform-tools", "/opt/android-sdk/platform-tools"]
            .map(PathBuf::from),
    );
    // A folder that is not named from the root would depend on where we were started.
    folders.into_iter().filter(|folder| folder.is_absolute()).map(|folder| folder.join("adb")).collect()
}

fn find() -> Result<PathBuf, Error> {
    places(|name| env::var_os(name)).into_iter().find(|place| place.is_file()).ok_or(Error::NoProgram)
}

/// Has `adb` start its server. The server goes on when we end.
pub(crate) async fn start_server() -> Result<(), Error> {
    let adb = find()?;
    tracing::info!(adb = %adb.display(), "starting the adb server");
    let mut command = Command::new(adb);
    command.arg("start-server").current_dir("/").stdin(Stdio::null()).stdout(Stdio::null());
    // The server would inherit a pipe and keep it open for as long as it lives, so what it says is not collected.
    command.stderr(Stdio::null()).kill_on_drop(true);
    let status = timeout(PATIENCE, command.status())
        .await
        .map_err(|_| Error::TooSlow("starting the adb server"))?
        .map_err(|error| Error::Silent(error.to_string()))?;
    if status.success() { Ok(()) } else { Err(Error::Silent(format!("adb start-server: {status}"))) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adb_is_looked_for_where_people_have_it() {
        let vars = |name: &str| match name {
            "PATH" => Some("/first/bin:relative/bin".into()),
            "ANDROID_HOME" => Some("/sdk".into()),
            _ => None,
        };
        let places = places(vars);
        assert_eq!(places[0], Path::new("/first/bin/adb"));
        assert_eq!(places[1], Path::new("/sdk/platform-tools/adb"));
        assert!(places.iter().all(|place| place.is_absolute()));
    }
}
