pub(crate) fn hostname(name: &str) -> String {
    let mut result = String::new();
    let mut separator = false;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            if separator && !result.is_empty() {
                if result.len() >= 62 {
                    break;
                }
                result.push('-');
            }
            if result.len() == 63 {
                break;
            }
            result.push(ch.to_ascii_lowercase());
            separator = false;
        } else {
            separator = true;
        }
    }
    result
}

#[cfg(target_os = "linux")]
pub(crate) fn pretty_hostname() -> Option<String> {
    let output = std::process::Command::new("hostnamectl")
        .args(["--pretty", "status"])
        .output()
        .ok()?;
    let name = std::str::from_utf8(&output.stdout).ok()?.trim();
    (output.status.success() && !name.is_empty()).then(|| name.to_owned())
}

#[cfg(target_os = "linux")]
fn set_hostname(kinds: &[&str], value: &str) -> bool {
    std::process::Command::new("hostnamectl")
        .arg("--no-ask-password")
        .args(kinds)
        .args(["set-hostname", "--", value])
        .status()
        .is_ok_and(|status| status.success())
}

#[cfg(target_os = "linux")]
pub fn restore_hostname() -> Result<(), &'static str> {
    let Some(name) = pretty_hostname() else {
        return Ok(());
    };
    let host = hostname(&name);
    if host.is_empty()
        || std::fs::read_to_string("/etc/hostname").is_ok_and(|old| old.trim() == host)
    {
        return Ok(());
    }
    if set_hostname(&["--static", "--transient"], &host) {
        Ok(())
    } else {
        Err("Could not restore the device hostname")
    }
}

#[cfg(target_os = "linux")]
pub(crate) fn apply(name: &str, host: &str) -> Result<Option<&'static str>, &'static str> {
    use std::process::Command;

    let previous = std::fs::read_to_string("/etc/hostname").unwrap_or_default();
    if !set_hostname(&["--static", "--transient"], host) {
        return Err("Could not update the hostname");
    }
    if !set_hostname(&["--pretty"], name) {
        return if set_hostname(&["--static", "--transient"], previous.trim()) {
            Err("Could not save the device name")
        } else {
            Err("Hostname updated, but the device name could not be saved")
        };
    }

    let adapters = Command::new("busctl")
        .args(["--system", "--timeout=5s", "--list", "tree", "org.bluez"])
        .output();
    let mut found_adapter = false;
    let mut bluetooth_updated = true;
    if let Ok(output) = adapters
        && output.status.success()
    {
        for path in String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(str::trim)
        {
            let Some(index) = path.strip_prefix("/org/bluez/hci") else {
                continue;
            };
            if index.is_empty() || !index.bytes().all(|c| c.is_ascii_digit()) {
                continue;
            }
            found_adapter = true;
            bluetooth_updated &= Command::new("busctl")
                .args([
                    "--system",
                    "--timeout=5s",
                    "--",
                    "set-property",
                    "org.bluez",
                    path,
                    "org.bluez.Adapter1",
                    "Alias",
                    "s",
                    name,
                ])
                .status()
                .is_ok_and(|status| status.success());
        }
    }
    Ok((!found_adapter || !bluetooth_updated)
        .then_some("Device name saved. Bluetooth name could not be updated."))
}

#[cfg(test)]
mod tests {
    use super::hostname;

    #[test]
    fn normalizes_to_one_dns_label() {
        assert_eq!(hostname("  My  Poco_F1!  "), "my-poco-f1");
        assert_eq!(hostname("—!!!"), "");
        assert_eq!(hostname(&format!("{} b", "a".repeat(62))), "a".repeat(62));
        assert_eq!(hostname(&"A".repeat(80)), "a".repeat(63));
    }
}
