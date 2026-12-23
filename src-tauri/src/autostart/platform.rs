//! What macOS keeps of the apps it starts at login, and how it tells one that
//! it started it.

#[cfg(target_os = "macos")]
mod imp {
    use std::path::Path;

    use objc2_core_services::{kAEOpenApplication, keyAELaunchedAsLogInItem, keyAEPropData};
    use objc2_foundation::{NSAppleEventManager, NSString, NSURL};
    use objc2_service_management::{SMAppService, SMAppServiceStatus};

    use super::super::Status;

    pub fn status() -> Status {
        // SAFETY: both only ask macOS about the app that runs, from any thread.
        said(unsafe { SMAppService::mainAppService().status() })
    }

    pub fn register() -> Result<(), String> {
        // SAFETY: as `status`.
        unsafe { SMAppService::mainAppService().registerAndReturnError() }
            .map_err(|error| error.to_string())
    }

    pub fn unregister() -> Result<(), String> {
        // SAFETY: as `status`.
        unsafe { SMAppService::mainAppService().unregisterAndReturnError() }
            .map_err(|error| error.to_string())
    }

    pub fn open_settings() {
        // SAFETY: it takes nothing, and only has System Settings open.
        unsafe { SMAppService::openSystemSettingsLoginItems() }
    }

    /// What macOS says of a file in the folder of launch agents. It has not
    /// looked at one that is new, which starts at the next login.
    pub fn status_of_file(file: &Path) -> Status {
        let url = NSURL::fileURLWithPath(&NSString::from_str(&file.to_string_lossy()));
        // SAFETY: the address is of a file.
        match unsafe { SMAppService::statusForLegacyURL(&url) } {
            SMAppServiceStatus::RequiresApproval => Status::Denied,
            _ => Status::On,
        }
    }

    fn said(status: SMAppServiceStatus) -> Status {
        match status {
            SMAppServiceStatus::Enabled => Status::On,
            SMAppServiceStatus::RequiresApproval => Status::Denied,
            // Never registered, or taken off the list in System Settings.
            _ => Status::Off,
        }
    }

    /// Whether the event macOS opened Hako with says that it is one of the apps
    /// opened at login. The event is at hand only while Hako finishes launching.
    pub fn launched_as_login_item() -> bool {
        NSAppleEventManager::sharedAppleEventManager()
            .currentAppleEvent()
            .filter(|event| event.eventID() == kAEOpenApplication)
            .and_then(|event| event.paramDescriptorForKeyword(keyAEPropData))
            .is_some_and(|reason| reason.enumCodeValue() == keyAELaunchedAsLogInItem)
    }
}

/// Linux builds are for checking and testing the code, and start nothing.
#[cfg(not(target_os = "macos"))]
mod imp {
    use std::path::Path;

    use super::super::Status;

    pub fn status() -> Status {
        Status::Off
    }

    pub fn register() -> Result<(), String> {
        Ok(())
    }

    pub fn unregister() -> Result<(), String> {
        Ok(())
    }

    pub fn open_settings() {}

    pub fn status_of_file(_file: &Path) -> Status {
        Status::On
    }

    pub fn launched_as_login_item() -> bool {
        false
    }
}

pub use imp::{
    launched_as_login_item, open_settings, register, status, status_of_file, unregister,
};
