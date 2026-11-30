use fastboot_protocol::nusb::{NusbFastBoot, devices};
use spectre_installer::Detection;
use std::time::Duration;

pub async fn detect(expected_product: &str) -> Detection {
    // Bound the whole probe, including opening the device and pending USB transfers.
    tokio::time::timeout(Duration::from_secs(4), probe(expected_product))
        .await
        .unwrap_or(Detection::Unavailable)
}

async fn probe(expected_product: &str) -> Detection {
    let Ok(mut devices) = devices().await else {
        return Detection::Unavailable;
    };
    let Some(info) = devices.next() else {
        return Detection::NoDevice;
    };
    if devices.next().is_some() {
        return Detection::Multiple;
    }
    let Ok(mut phone) = NusbFastBoot::from_info(&info).await else {
        return Detection::Unavailable;
    };
    match phone.get_var("product").await {
        Ok(product) if product.trim() == expected_product => {}
        Ok(_) => return Detection::Unsupported,
        Err(_) => return Detection::Unavailable,
    }
    match phone.get_var("is-userspace").await {
        Ok(mode) if mode.trim() == "yes" => return Detection::Userspace,
        Ok(mode) if mode.trim() == "no" => {}
        // Older Poco bootloaders may omit the variable. A successful OEM
        // device-info lock reply confirms the bootloader in that case.
        _ if expected_product == "beryllium" => return poco_lock(&mut phone).await,
        _ => return Detection::Unavailable,
    }
    match phone.get_var("unlocked").await.as_deref() {
        Ok("yes") => Detection::Ready,
        Ok("no") => Detection::Locked,
        _ if expected_product == "beryllium" => poco_lock(&mut phone).await,
        _ => Detection::Unavailable,
    }
}

async fn poco_lock(phone: &mut NusbFastBoot) -> Detection {
    let Ok(lines) = phone.oem_device_info().await else {
        return Detection::Unavailable;
    };
    lines
        .iter()
        .find_map(|line| {
            let (key, value) = line
                .trim()
                .trim_start_matches("(bootloader)")
                .trim()
                .split_once(':')?;
            if !key.trim().eq_ignore_ascii_case("Device unlocked") {
                return None;
            }
            match value.trim() {
                "true" => Some(Detection::Ready),
                "false" => Some(Detection::Locked),
                _ => None,
            }
        })
        .unwrap_or(Detection::Unavailable)
}
