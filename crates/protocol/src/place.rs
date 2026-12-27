//! Where the service and its clients meet.

use std::env;
use std::path::{self, Path, PathBuf};

/// The folder with the settings.
///
/// `TACTOTUM_HOME` moves it, which gives tests and curious people a Tactotum of their own.
pub fn home() -> PathBuf {
    told_by(|name| env::var_os(name).map(PathBuf::from))
}

/// The socket on which the service listens.
///
/// Its name is made from [`home`], which every user has to themselves: two users never meet, and a service with
/// another home is another service.
pub fn address() -> PathBuf {
    // The system empties this folder when the user logs out, and nobody else may look into it.
    let own = env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|folder| folder.is_absolute());
    address_for(&home(), own)
}

/// The socket on which the window listens for a second start, which brings the first to the front.
pub fn window_address() -> PathBuf {
    let mut name = address().into_os_string();
    name.push("-window");
    name.into()
}

fn told_by(variable: impl Fn(&str) -> Option<PathBuf>) -> PathBuf {
    if let Some(home) = variable("TACTOTUM_HOME").filter(|home| !home.as_os_str().is_empty()) {
        // Service and clients may be started from different folders.
        return path::absolute(&home).unwrap_or(home);
    }
    let folder = |name: &str| variable(name).filter(|folder| folder.is_absolute());
    // Without either there is nowhere to keep things, and the service will say so itself. This stands for a folder
    // that is not there: one that everybody can write to would be no place to meet.
    folder("XDG_CONFIG_HOME")
        .or_else(|| folder("HOME").map(|home| home.join(".config")))
        .unwrap_or_else(|| PathBuf::from("/nonexistent"))
        .join("tactotum")
}

fn address_for(home: &Path, own: Option<PathBuf>) -> PathBuf {
    let name = format!("tactotum-{:08x}.sock", checksum(home));
    own.unwrap_or_else(|| home.to_owned()).join(name)
}

/// FNV-1a. The standard library's hasher may change between compilers, and all programs have to come to the same
/// result.
fn checksum(path: &Path) -> u32 {
    let bytes = path.as_os_str().as_encoded_bytes();
    bytes.iter().fold(0x811c_9dc5, |sum, byte| (sum ^ u32::from(*byte)).wrapping_mul(0x0100_0193))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn only(wanted: &'static str, folder: &'static str) -> impl Fn(&str) -> Option<PathBuf> {
        move |name| (name == wanted).then(|| folder.into())
    }

    #[test]
    fn one_variable_moves_everything() {
        let home = told_by(|name| Some(if name == "TACTOTUM_HOME" { "/stick" } else { "/home/ada" }.into()));
        assert_eq!(home, Path::new("/stick"));
        assert!(told_by(only("TACTOTUM_HOME", "stick")).is_absolute());
    }

    #[test]
    fn the_settings_are_where_people_look_for_them() {
        assert_eq!(told_by(only("HOME", "/home/ada")), Path::new("/home/ada/.config/tactotum"));
        assert_eq!(told_by(only("XDG_CONFIG_HOME", "/home/ada/c")), Path::new("/home/ada/c/tactotum"));
        let relative = told_by(only("XDG_CONFIG_HOME", "c"));
        assert!(!relative.exists(), "a relative folder would depend on where one stands: {relative:?}");
    }

    #[test]
    fn everybody_has_an_address_of_their_own_that_does_not_change() {
        let at = |home: &str| address_for(Path::new(home), Some("/run/user/1000".into()));
        assert_ne!(at("/home/ada"), at("/home/ben"));
        assert_eq!(at("/home/ada"), at("/home/ada"));
        assert!(at(&"/very/long".repeat(20)).as_os_str().len() < 100, "a socket's path may have 104 bytes");
    }

    #[test]
    fn without_a_folder_of_the_session_the_socket_lies_with_the_settings() {
        let address = address_for(Path::new("/home/ada/.config/tactotum"), None);
        assert!(address.starts_with("/home/ada/.config/tactotum"));
    }
}
