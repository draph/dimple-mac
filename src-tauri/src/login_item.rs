use crate::{localization::AppError, settings::Settings};
use objc2::{
    class, msg_send,
    rc::{Retained, autoreleasepool},
    runtime::AnyObject,
};
use objc2_foundation::{NSBundle, NSError};

#[link(name = "ServiceManagement", kind = "framework")]
unsafe extern "C" {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LaunchAtLoginState {
    Enabled,
    Disabled,
    RequiresApproval,
    Unavailable,
}

impl LaunchAtLoginState {
    fn from_status(status: isize) -> Self {
        match status {
            0 => Self::Disabled,
            1 => Self::Enabled,
            2 => Self::RequiresApproval,
            _ => Self::Unavailable,
        }
    }
}

fn error(reason: &str) -> AppError {
    AppError::reason("login_item_error", reason)
}

fn require_settings(open: bool, visible: bool, reason: &str) -> Result<(), AppError> {
    if open && visible {
        Ok(())
    } else {
        Err(error(reason))
    }
}

fn change_result(
    previous: LaunchAtLoginState,
    current: LaunchAtLoginState,
    succeeded: bool,
) -> Result<LaunchAtLoginState, AppError> {
    // Registration can fail with denied consent while moving to RequiresApproval.
    if !succeeded && current == previous {
        return Err(error("change"));
    }
    Ok(current)
}

fn login_item(change: Option<bool>) -> Result<LaunchAtLoginState, AppError> {
    use LaunchAtLoginState::*;
    autoreleasepool(|_| {
        if !NSBundle::mainBundle()
            .bundlePath()
            .to_string()
            .ends_with(".app")
        {
            return Ok(Unavailable);
        }
        // SMAppService is available from macOS 13. Its status is an NSInteger.
        let service: Retained<AnyObject> =
            unsafe { msg_send![class!(SMAppService), mainAppService] };
        let status = || LaunchAtLoginState::from_status(unsafe { msg_send![&*service, status] });
        let current = status();
        // A pending service is already registered, even when consent was revoked.
        let result: Result<(), Retained<NSError>> = match (change, current) {
            (Some(true), Disabled) => unsafe { msg_send![&*service, registerAndReturnError: _] },
            (Some(false), Enabled | RequiresApproval) => unsafe {
                msg_send![&*service, unregisterAndReturnError: _]
            },
            _ => return Ok(current),
        };
        change_result(current, status(), result.is_ok())
    })
}

#[tauri::command]
pub fn get_launch_at_login() -> Result<LaunchAtLoginState, AppError> {
    login_item(None)
}

#[tauri::command]
pub fn set_launch_at_login(
    window: tauri::WebviewWindow,
    settings: tauri::State<'_, Settings>,
    enabled: bool,
) -> Result<LaunchAtLoginState, AppError> {
    require_settings(settings.is_open(), crate::panel_visible(window), "change")?;
    login_item(Some(enabled))
}

#[tauri::command]
pub fn open_login_items_settings(
    window: tauri::WebviewWindow,
    settings: tauri::State<'_, Settings>,
) -> Result<(), AppError> {
    require_settings(settings.is_open(), crate::panel_visible(window), "open")?;
    autoreleasepool(|_| {
        crate::macos::open_url("x-apple.systempreferences:com.apple.LoginItems-Settings.extension")
            .map_err(|_| error("open"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_states_serialize_for_settings() {
        for (status, expected) in [
            (0, "disabled"),
            (1, "enabled"),
            (2, "requiresApproval"),
            (3, "unavailable"),
            (-1, "unavailable"),
        ] {
            assert_eq!(
                serde_json::to_value(LaunchAtLoginState::from_status(status)).unwrap(),
                expected
            );
        }
    }

    #[test]
    fn unbundled_commands_never_register() {
        assert_eq!(
            get_launch_at_login().unwrap(),
            LaunchAtLoginState::Unavailable
        );
        assert!(objc2::runtime::AnyClass::get(c"SMAppService").is_some());
    }

    #[test]
    fn hidden_or_closed_settings_reject_actions() {
        for reason in ["change", "open"] {
            assert_eq!(require_settings(true, false, reason), Err(error(reason)));
            assert_eq!(require_settings(false, true, reason), Err(error(reason)));
            assert_eq!(require_settings(true, true, reason), Ok(()));
        }
    }

    #[test]
    fn denied_registration_reports_pending_consent_immediately() {
        use LaunchAtLoginState::*;
        assert_eq!(
            change_result(Disabled, RequiresApproval, false),
            Ok(RequiresApproval)
        );
        assert_eq!(change_result(Enabled, Disabled, false), Ok(Disabled));
        assert_eq!(
            change_result(Disabled, Disabled, false),
            Err(error("change"))
        );
        assert_eq!(
            change_result(RequiresApproval, RequiresApproval, false),
            Err(error("change"))
        );
    }

    #[test]
    fn errors_only_expose_stable_reasons() {
        for reason in ["change", "open"] {
            assert_eq!(
                serde_json::to_value(error(reason)).unwrap(),
                serde_json::json!({"code":"login_item_error","params":{"reason":reason}})
            );
        }
    }
}
