//! Whether some app uses the microphone, which mostly means that the person talks to someone. The system tells that much to everyone.
//! Nothing is heard here, and nobody is asked which app it is.

#[cfg(target_os = "macos")]
pub fn is_on() -> bool {
    use objc2_core_audio::{
        AudioObjectGetPropertyData, AudioObjectID, AudioObjectPropertyAddress, AudioObjectPropertySelector,
        kAudioDevicePropertyDeviceIsRunningSomewhere, kAudioHardwarePropertyDefaultInputDevice,
        kAudioObjectPropertyElementMain, kAudioObjectPropertyScopeGlobal, kAudioObjectSystemObject,
    };
    use std::ptr::{NonNull, null};
    let ask = |of: AudioObjectID, what: AudioObjectPropertySelector| {
        let mut address = AudioObjectPropertyAddress {
            mSelector: what,
            mScope: kAudioObjectPropertyScopeGlobal,
            mElement: kAudioObjectPropertyElementMain,
        };
        let (mut answer, mut size) = (0u32, size_of::<u32>() as u32);
        // SAFETY: both questions are answered with a u32, and that is the size that is given.
        let status = unsafe {
            AudioObjectGetPropertyData(
                of,
                NonNull::from(&mut address),
                0,
                null(),
                NonNull::from(&mut size),
                NonNull::from(&mut answer).cast(),
            )
        };
        (status == 0).then_some(answer)
    };
    let input = ask(kAudioObjectSystemObject as AudioObjectID, kAudioHardwarePropertyDefaultInputDevice);
    let is_running = input.and_then(|input| ask(input, kAudioDevicePropertyDeviceIsRunningSomewhere));
    is_running.is_some_and(|running| running != 0)
}

/// The system writes down when an app has last stopped to use it, and 0 as long as it has not.
#[cfg(target_os = "windows")]
pub fn is_on() -> bool {
    use windows::{
        Win32::{Foundation::ERROR_SUCCESS, System::Registry::*},
        core::{PCWSTR, PWSTR, w},
    };
    const APPS: [PCWSTR; 2] = [
        w!(r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone"),
        w!(r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone\NonPackaged"),
    ];
    let any_uses = |apps: PCWSTR| {
        let mut key = HKEY::default();
        // SAFETY: the key is closed below, and each size is that of what is filled in.
        unsafe {
            if RegOpenKeyExW(HKEY_CURRENT_USER, apps, None, KEY_READ, &mut key) != ERROR_SUCCESS {
                return false;
            }
            let uses = (0..).map_while(|nth| {
                let mut name = [0u16; 256];
                let mut length = name.len() as u32;
                let found =
                    RegEnumKeyExW(key, nth, Some(PWSTR(name.as_mut_ptr())), &mut length, None, None, None, None);
                (found == ERROR_SUCCESS).then(|| {
                    let (mut stopped, mut size) = (0u64, size_of::<u64>() as u32);
                    let answer = Some((&raw mut stopped).cast());
                    let value = w!("LastUsedTimeStop");
                    let known = RegGetValueW(
                        key,
                        PCWSTR(name.as_ptr()),
                        value,
                        RRF_RT_REG_QWORD,
                        None,
                        answer,
                        Some(&mut size),
                    );
                    known == ERROR_SUCCESS && stopped == 0
                })
            });
            let is_used = uses.into_iter().any(|uses| uses);
            let _ = RegCloseKey(key);
            is_used
        }
    };
    APPS.into_iter().any(any_uses)
}

/// There are too many ways to ask here.
#[cfg(target_os = "linux")]
pub fn is_on() -> bool {
    false
}
