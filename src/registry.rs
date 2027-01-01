use std::path::Path;

#[cfg(windows)]
use winreg::RegKey;
#[cfg(windows)]
use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_64KEY, KEY_WRITE};

pub(crate) const REG_PATH: &str = r"SOFTWARE\Nox Medical\Noxturnal";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Settings {
    pub(crate) all_users_location: String,
    pub(crate) user_location: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            all_users_location: r"%PROGRAMDATA%\Nox Medical\Noxturnal".into(),
            user_location: r"%LOCALAPPDATA%\Nox Medical\Noxturnal".into(),
        }
    }
}

/// Développe les variables `%NOM%` sans tenir compte de la casse du nom Windows.
pub(crate) fn expand_env(path: &str) -> String {
    expand_env_with(path, |name| {
        std::env::vars_os()
            .find(|(key, _)| key.to_string_lossy().eq_ignore_ascii_case(name))
            .map(|(_, value)| value.to_string_lossy().into_owned())
    })
}

fn expand_env_with(path: &str, lookup: impl Fn(&str) -> Option<String>) -> String {
    let mut expanded = String::with_capacity(path.len());
    let mut remaining = path;

    while let Some(start) = remaining.find('%') {
        expanded.push_str(&remaining[..start]);
        let after_start = &remaining[start + 1..];
        let Some(end) = after_start.find('%') else {
            expanded.push('%');
            expanded.push_str(after_start);
            return expanded;
        };
        let name = &after_start[..end];
        if name.is_empty() {
            expanded.push_str("%%");
        } else if let Some(value) = lookup(name) {
            expanded.push_str(&value);
        } else {
            expanded.push_str(&remaining[start..start + end + 2]);
        }
        remaining = &after_start[end + 1..];
    }
    expanded.push_str(remaining);
    expanded
}

#[cfg(windows)]
pub(crate) fn has_admin_rights() -> bool {
    use std::mem::{size_of, zeroed};
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::Security::{
        GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    let mut token = 0;
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
        return false;
    }

    let mut elevation: TOKEN_ELEVATION = unsafe { zeroed() };
    let mut returned = 0;
    let result = unsafe {
        GetTokenInformation(
            token,
            TokenElevation,
            &mut elevation as *mut TOKEN_ELEVATION as *mut std::ffi::c_void,
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut returned,
        )
    };
    unsafe {
        CloseHandle(token);
    }
    result != 0 && elevation.TokenIsElevated != 0
}

#[cfg(windows)]
pub(crate) fn load() -> Settings {
    let mut settings = Settings::default();
    if let Ok(key) = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey_with_flags(REG_PATH, KEY_READ | KEY_WOW64_64KEY)
    {
        if let Ok(value) = key.get_value("AllUsersLocation") {
            settings.all_users_location = value;
        }
        if let Ok(value) = key.get_value("UserLocation") {
            settings.user_location = value;
        }
    }
    settings
}

#[cfg(windows)]
fn write_value<T: winreg::types::ToRegValue>(
    key: &RegKey,
    name: &str,
    value: &T,
) -> Result<(), String> {
    key.set_value(name, value)
        .map_err(|error| format!("impossible d’écrire {name} : {error}"))
}

#[cfg(windows)]
pub(crate) fn save(settings: &Settings) -> Result<(), String> {
    let (key, _) = RegKey::predef(HKEY_LOCAL_MACHINE)
        .create_subkey_with_flags(REG_PATH, KEY_WRITE | KEY_WOW64_64KEY)
        .map_err(|error| format!("impossible d’ouvrir la clé de registre : {error}"))?;

    write_value(&key, "UseAllUsersSettingsOnly", &1u32)?;
    write_value(&key, "UserCanModifyLocations", &0u32)?;
    write_value(&key, "AllUsersLocation", &settings.all_users_location)?;
    write_value(&key, "UserLocation", &settings.user_location)?;
    write_value(&key, "RecordingLibraryLocation", &settings.user_location)?;
    Ok(())
}

fn escape_registry_value(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

pub(crate) fn registry_export_content(settings: &Settings) -> String {
    let all_users_location = escape_registry_value(&settings.all_users_location);
    let user_location = escape_registry_value(&settings.user_location);
    format!(
        r#"Windows Registry Editor Version 5.00

[HKEY_LOCAL_MACHINE\{}]
"UseAllUsersSettingsOnly"=dword:00000001
"UserCanModifyLocations"=dword:00000000
"AllUsersLocation"="{}"
"UserLocation"="{}"
"RecordingLibraryLocation"="{}"
"#,
        REG_PATH, all_users_location, user_location, user_location,
    )
}

/// Les fichiers .reg version 5 sont encodés en UTF-16 little endian avec BOM.
pub(crate) fn write_export(path: &Path, settings: &Settings) -> std::io::Result<()> {
    let content = registry_export_content(settings);
    let mut bytes = vec![0xff, 0xfe];
    for unit in content.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    std::fs::write(path, bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_windows_variables_case_insensitively() {
        let expanded = expand_env_with(r"%programdata%\Nox %COMPUTERNAME%", |name| {
            match name.to_ascii_uppercase().as_str() {
                "PROGRAMDATA" => Some(r"C:\ProgramData".to_owned()),
                "COMPUTERNAME" => Some("PC01".to_owned()),
                _ => None,
            }
        });
        assert_eq!(expanded, r"C:\ProgramData\Nox PC01");
    }

    #[test]
    fn preserves_unknown_and_unclosed_variables() {
        let expanded = expand_env_with(r"%INCONNU%\%COMPLET", |_| None);
        assert_eq!(expanded, r"%INCONNU%\%COMPLET");
    }

    #[test]
    fn export_escapes_registry_strings() {
        let settings = Settings {
            all_users_location: r"\\serveur\partage".into(),
            user_location: r"%LOCALAPPDATA%\Nox".into(),
        };
        let content = registry_export_content(&settings);
        assert!(content.contains(r"\\serveur\\partage"));
        assert!(content.contains(r"%LOCALAPPDATA%\\Nox"));
        assert_eq!(escape_registry_value("a\\b\"c"), "a\\\\b\\\"c");
    }

    #[test]
    fn export_is_utf16_with_bom() -> Result<(), String> {
        let directory = tempfile::tempdir().map_err(|error| error.to_string())?;
        let path = directory.path().join("settings.reg");
        write_export(&path, &Settings::default()).map_err(|error| error.to_string())?;
        let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
        assert_eq!(&bytes[..2], &[0xff, 0xfe]);
        assert_eq!((bytes.len() - 2) % 2, 0);
        let units: Vec<u16> = (0..(bytes.len() - 2) / 2)
            .map(|index| {
                let offset = 2 + index * 2;
                u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
            })
            .collect();
        let content = String::from_utf16(&units).map_err(|error| error.to_string())?;
        assert!(content.starts_with("Windows Registry Editor Version 5.00"));
        Ok(())
    }
}
