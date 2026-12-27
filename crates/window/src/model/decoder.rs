//! How a computer without a decoder for moving pictures gets one.

/// What to do, for the distribution that `/etc/os-release` describes.
pub fn how_to_get(os_release: &str) -> String {
    let entry = |name: &str| {
        let value = os_release.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix('='));
        value.unwrap_or_default().trim_matches('"')
    };
    let family = format!("{} {}", entry("ID"), entry("ID_LIKE"));
    let is = |name: &str| family.split_whitespace().any(|one| one == name);
    // With version 2.6 the number in the name of the package went from 7 to 8.
    let older = matches!(entry("VERSION_ID"), "12" | "24.04" | "24.10")
        || matches!(entry("UBUNTU_CODENAME"), "noble")
        || entry("VERSION_ID").starts_with("22.");
    let number = if older { 7 } else { 8 };
    let command = if is("fedora") {
        "dnf install openh264".to_owned()
    } else if is("arch") {
        "pacman -S openh264".to_owned()
    } else if is("suse") || is("opensuse") {
        "zypper install libopenh264-8".to_owned()
    } else if is("debian") || is("ubuntu") {
        format!("apt install libopenh264-{number}")
    } else {
        return "To see films, get the library OpenH264, version 2.3 or newer, from your distribution or from \
                Cisco, and start Tactotum again."
            .to_owned();
    };
    format!("To see films, enter “sudo {command}” in a terminal and start Tactotum again.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_distribution_has_its_own_command() {
        for (release, command) in [
            ("NAME=\"Fedora Linux\"\nID=fedora\nVERSION_ID=43\n", "sudo dnf install openh264"),
            ("ID=arch\nBUILD_ID=rolling\n", "sudo pacman -S openh264"),
            ("ID=\"opensuse-tumbleweed\"\nID_LIKE=\"opensuse suse\"\n", "sudo zypper install libopenh264-8"),
            ("ID=ubuntu\nID_LIKE=debian\nVERSION_ID=\"24.04\"\n", "sudo apt install libopenh264-7"),
            ("ID=ubuntu\nID_LIKE=debian\nVERSION_ID=\"26.04\"\n", "sudo apt install libopenh264-8"),
            ("ID=debian\nVERSION_ID=\"12\"\n", "sudo apt install libopenh264-7"),
            ("ID=debian\nVERSION_ID=\"13\"\n", "sudo apt install libopenh264-8"),
            (
                "ID=linuxmint\nID_LIKE=\"ubuntu debian\"\nVERSION_ID=\"22.1\"\nUBUNTU_CODENAME=noble\n",
                "sudo apt install libopenh264-7",
            ),
        ] {
            let said = how_to_get(release);
            assert!(said.contains(&format!("“{command}”")), "{said}");
        }
    }

    #[test]
    fn who_is_not_known_gets_the_name_of_the_library() {
        for release in ["", "ID=somethingelse\n", "ID"] {
            assert!(how_to_get(release).contains("OpenH264"));
        }
    }
}
