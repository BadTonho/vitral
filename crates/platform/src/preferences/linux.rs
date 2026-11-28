//! System preferences on Linux, through the XDG desktop portal's
//! settings, which GNOME, KDE and other desktops provide.

use super::{
    PreferencesError,
    parse::{PortalValue, apply_portal},
};
use std::collections::HashMap;
use vitral_theme::SystemPreferences;
use zbus::{
    blocking::{Connection, Proxy},
    zvariant::{OwnedValue, Value},
};

const DESTINATION: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
const INTERFACE: &str = "org.freedesktop.portal.Settings";
const NAMESPACES: [&str; 4] = [
    "org.freedesktop.appearance",
    "org.gnome.desktop.interface",
    "org.kde.kdeglobals.General",
    "org.kde.kdeglobals.KDE",
];

fn portal_value(value: &Value<'_>) -> Option<PortalValue> {
    Some(match value {
        Value::U32(value) => PortalValue::U32(*value),
        Value::I32(value) => PortalValue::I32(*value),
        Value::U8(value) => PortalValue::U32(u32::from(*value)),
        Value::Bool(value) => PortalValue::U32(u32::from(*value)),
        Value::F64(value) => PortalValue::F64(*value),
        Value::Str(text) => PortalValue::Text(text.to_string()),
        Value::Value(inner) => return portal_value(inner),
        Value::Structure(structure) => match structure.fields() {
            [Value::F64(red), Value::F64(green), Value::F64(blue)] => {
                PortalValue::Rgb(*red, *green, *blue)
            }
            _ => return None,
        },
        _ => return None,
    })
}

/// Whether an error only means the desktop has no portal, which is not a problem.
fn means_no_portal(error: &zbus::Error) -> bool {
    match error {
        zbus::Error::MethodError(name, _, _) => matches!(
            name.as_str(),
            "org.freedesktop.DBus.Error.ServiceUnknown"
                | "org.freedesktop.DBus.Error.UnknownMethod"
                | "org.freedesktop.DBus.Error.UnknownInterface"
                | "org.freedesktop.DBus.Error.UnknownObject"
                | "org.freedesktop.DBus.Error.NameHasNoOwner"
        ),
        zbus::Error::FDO(error) => matches!(
            **error,
            zbus::fdo::Error::ServiceUnknown(_)
                | zbus::fdo::Error::UnknownMethod(_)
                | zbus::fdo::Error::UnknownInterface(_)
                | zbus::fdo::Error::UnknownObject(_)
                | zbus::fdo::Error::NameHasNoOwner(_)
        ),
        _ => false,
    }
}

pub(crate) fn read() -> Result<SystemPreferences, PreferencesError> {
    let mut preferences = SystemPreferences::default();
    // Without a session bus, such as in a bare container, there is nothing to read.
    let Ok(connection) = Connection::session() else {
        return Ok(preferences);
    };
    let proxy = Proxy::new(&connection, DESTINATION, PATH, INTERFACE)
        .map_err(|error| PreferencesError(format!("desktop portal: {error}")))?;
    let all: Result<HashMap<String, HashMap<String, OwnedValue>>, _> =
        proxy.call("ReadAll", &(NAMESPACES.as_slice(),));
    let all = match all {
        Ok(all) => all,
        Err(error) if means_no_portal(&error) => return Ok(preferences),
        Err(error) => return Err(PreferencesError(format!("desktop portal: {error}"))),
    };
    // The portal's own appearance namespace is applied last, so it wins over desktop ones.
    let mut namespaces: Vec<_> = all.iter().collect();
    namespaces.sort_by_key(|(namespace, _)| *namespace == "org.freedesktop.appearance");
    for (namespace, values) in namespaces {
        for (key, value) in values {
            if let Some(value) = portal_value(value) {
                apply_portal(&mut preferences, namespace, key, &value);
            }
        }
    }
    Ok(preferences.sanitized())
}

/// Listens for changes on a background thread for as long as the application runs.
pub(crate) struct Watcher;

pub(crate) fn watch(
    notify: impl Fn() + Send + Sync + Clone + 'static,
) -> Result<Watcher, PreferencesError> {
    std::thread::Builder::new()
        .name("vitral-preferences".into())
        .spawn(move || {
            let Ok(connection) = Connection::session() else {
                return;
            };
            let Ok(proxy) = Proxy::new(&connection, DESTINATION, PATH, INTERFACE) else {
                return;
            };
            let Ok(signals) = proxy.receive_signal("SettingChanged") else {
                return;
            };
            for _ in signals {
                notify();
            }
        })
        .map_err(|error| PreferencesError(format!("cannot watch the preferences: {error}")))?;
    Ok(Watcher)
}
