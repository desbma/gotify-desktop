//! Desktop notification

#[cfg(all(unix, not(target_os = "macos")))]
use std::{collections::HashMap, sync::LazyLock};

use crate::gotify;

/// Name of the XDG Desktop entry, without the .desktop suffix
const DESKTOP_ENTRY_NAME: &str = env!("CARGO_PKG_NAME");

/// Freedesktop notification D-Bus name and interface
#[cfg(all(unix, not(target_os = "macos")))]
const NOTIFICATIONS_DBUS_NAME: &str = "org.freedesktop.Notifications";

/// Freedesktop notification D-Bus object path
#[cfg(all(unix, not(target_os = "macos")))]
const NOTIFICATIONS_DBUS_PATH: &str = "/org/freedesktop/Notifications";

/// Show notification
pub(crate) fn show(msg: &gotify::Message) -> anyhow::Result<()> {
    let icon = if let Some(img_filepath) = &msg.app_img_filepath.as_ref() {
        img_filepath
            .to_str()
            .ok_or_else(|| anyhow::anyhow!("Unable to convert path to string"))?
    } else {
        DESKTOP_ENTRY_NAME
    };

    #[cfg(all(unix, not(target_os = "macos")))]
    send(msg, icon)?;
    #[cfg(not(all(unix, not(target_os = "macos"))))]
    notify_rust::Notification::new()
        .summary(&msg.title)
        .body(&msg.text)
        .icon(icon)
        .show()?;

    Ok(())
}

/// Send notification over D-Bus
#[cfg(all(unix, not(target_os = "macos")))]
fn send(msg: &gotify::Message, icon: &str) -> anyhow::Result<()> {
    // GNOME Shell drops notifications associated with a desktop entry when their sender
    // disconnects, and notify-rust opens a new connection for each notification, see:
    // - https://gitlab.gnome.org/GNOME/gnome-shell/-/issues/9413
    // - https://gitlab.gnome.org/GNOME/gnome-shell/-/issues/8797
    // - https://github.com/hoodie/notify-rust/issues/218
    /// Long lived D-Bus session connection
    static DBUS_CONNECTION: LazyLock<zbus::Result<zbus::Connection>> =
        LazyLock::new(|| zbus::block_on(zbus::Connection::session()));

    let connection = DBUS_CONNECTION.as_ref().map_err(Clone::clone)?;

    // Freedesktop urgency levels: low, normal, critical
    let urgency: u8 = match msg.priority {
        0..=3 => 0,
        4..=7 => 1,
        8..=10 => 2,
        v => {
            log::warn!("Unexpected urgency value {v}");
            1
        }
    };
    let hints = HashMap::from([
        ("urgency", zbus::Variant::U8(urgency)),
        ("desktop-entry", zbus::Variant::from(DESKTOP_ENTRY_NAME)),
    ]);
    let id: u32 = zbus::block_on(connection.call_method(
        Some(NOTIFICATIONS_DBUS_NAME),
        NOTIFICATIONS_DBUS_PATH,
        Some(NOTIFICATIONS_DBUS_NAME),
        "Notify",
        &(
            "Gotify Desktop",
            0_u32,
            icon,
            &msg.title,
            &msg.text,
            Vec::<&str>::new(),
            hints,
            -1_i32,
        ),
    ))?
    .body()
    .deserialize()?;
    log::debug!("Notification sent with id {id}");

    Ok(())
}
