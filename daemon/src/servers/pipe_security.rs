//! Restricts the Windows IPC named pipe (`\\.\pipe\goxlr.socket`) to the current user and SYSTEM,
//! explicitly denying network users and other local accounts.

use interprocess::os::windows::security_descriptor::SecurityDescriptor;
use log::warn;
use widestring::U16CString;
use windows::Win32::Foundation::{CloseHandle, HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows::Win32::Security::{GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::core::PWSTR;

/// Returns a SecurityDescriptor granting access only to SYSTEM and the current user,
/// or `None` (graceful fallback to OS default) if the token/SID cannot be queried.
pub fn pipe_security() -> Option<SecurityDescriptor> {
    let Some(sid) = current_user_sid() else {
        warn!("Unable to determine current user SID; IPC pipe uses default security");
        return None;
    };
    // Deny Network (NU), allow SYSTEM (SY) and current user SID; P disables inherited ACEs.
    let sddl = format!("D:P(D;;GA;;;NU)(A;;GA;;;SY)(A;;GA;;;{sid})");
    let Ok(wide) = U16CString::from_str(&sddl) else {
        return None;
    };
    match SecurityDescriptor::deserialize(&wide) {
        Ok(descriptor) => Some(descriptor),
        Err(e) => {
            warn!("Unable to deserialize IPC pipe SDDL ({e}); using default security");
            None
        }
    }
}

fn current_user_sid() -> Option<String> {
    let mut token = HANDLE::default();
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) }.ok()?;
    let sid = token_user_sid(token);
    let _ = unsafe { CloseHandle(token) };
    sid
}

fn token_user_sid(token: HANDLE) -> Option<String> {
    let mut size = 0_u32;
    let _ = unsafe { GetTokenInformation(token, TokenUser, None, 0, &mut size) };
    if size == 0 {
        return None;
    }

    let mut buffer = vec![0_u64; (size as usize).div_ceil(8)];
    unsafe {
        GetTokenInformation(
            token,
            TokenUser,
            Some(buffer.as_mut_ptr().cast()),
            size,
            &mut size,
        )
    }
    .ok()?;

    let token_user = unsafe { &*(buffer.as_ptr() as *const TOKEN_USER) };
    let mut sid_ptr = PWSTR::null();
    unsafe { ConvertSidToStringSidW(token_user.User.Sid, &mut sid_ptr) }.ok()?;
    if sid_ptr.is_null() {
        return None;
    }

    let sid = unsafe { sid_ptr.to_string().ok() };
    let _ = unsafe { LocalFree(Some(HLOCAL(sid_ptr.0.cast()))) };
    sid
}

#[cfg(test)]
mod tests {
    use super::{current_user_sid, pipe_security};

    #[test]
    fn builds_valid_security_descriptor_for_current_windows_user() {
        let sid = current_user_sid().expect("current Windows user SID");
        assert!(sid.starts_with("S-1-"));
        assert!(pipe_security().is_some());
    }
}
