//! Where windows are comes from the window manager. What they look like comes from there, too.
//! What is in them comes from UI Automation.

use crate::{
    eyes::{App, Clear, Eyes, Frame, Now, Refusal, WindowRef},
    picture::Picture,
    tree::{Node, Role},
};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};
use windows::{
    Win32::{
        Foundation::{CloseHandle, FILETIME, HWND, LPARAM, RECT},
        Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute},
        Graphics::Gdi::{
            BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC,
            DeleteObject, GdiFlush, SelectObject,
        },
        Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW},
        Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow},
        System::{
            Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx},
            RemoteDesktop::{
                WTS_CURRENT_SESSION, WTS_SESSIONSTATE_LOCK, WTS_SESSIONSTATE_UNLOCK, WTSFreeMemory, WTSINFOEXW,
                WTSQuerySessionInformationW, WTSSessionInfoEx,
            },
            Threading::{
                GetProcessTimes, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
                QueryFullProcessImageNameW,
            },
        },
        UI::{
            Accessibility::{
                CUIAutomation8, IUIAutomation2, IUIAutomationElement, IUIAutomationSelectionItemPattern,
                IUIAutomationTreeWalker, IUIAutomationValuePattern, UIA_ComboBoxControlTypeId, UIA_EditControlTypeId,
                UIA_SelectionItemPatternId, UIA_SliderControlTypeId, UIA_SpinnerControlTypeId,
                UIA_TabItemControlTypeId, UIA_TextControlTypeId, UIA_ValuePatternId,
            },
            WindowsAndMessaging::{
                EnumWindows, GWL_EXSTYLE, GetForegroundWindow, GetShellWindow, GetWindowLongPtrW, GetWindowRect,
                GetWindowTextW, GetWindowThreadProcessId, IsHungAppWindow, IsIconic, IsWindowVisible,
                PW_RENDERFULLCONTENT, WINDOW_EX_STYLE, WS_EX_TOOLWINDOW,
            },
        },
    },
    core::{BOOL, HSTRING, Interface, PWSTR, w},
};

/// In milliseconds. An app that hangs is not waited for.
const PATIENCE: u32 = 1_000;
const MOST_CHILDREN: usize = 300;
const MOST_KNOWN: usize = 200;

#[derive(Default)]
pub struct WindowsEyes {
    /// By the number of the process and when it began, because it takes a file to find out.
    apps: HashMap<(u32, u64), App>,
}

impl Eyes for WindowsEyes {
    fn windows(&mut self) -> Vec<WindowRef> {
        unsafe extern "system" fn add(window: HWND, list: LPARAM) -> BOOL {
            // SAFETY: `list` is the vector below, which nothing else uses meanwhile.
            unsafe { (*(list.0 as *mut Vec<HWND>)).push(window) };
            true.into()
        }
        let mut windows: Vec<HWND> = Vec::new();
        // SAFETY: it calls `add` only before it returns.
        let _ = unsafe { EnumWindows(Some(add), LPARAM(&raw mut windows as isize)) };
        windows.into_iter().filter_map(|window| self.window_ref(window)).collect()
    }

    fn now(&mut self) -> Now {
        // SAFETY: it only asks.
        let active = unsafe { GetForegroundWindow() };
        Now {
            front: self.windows().into_iter().next().filter(|front| front.id == active.0 as u64),
            is_locked: is_locked(),
            types_secret: types_secret(),
        }
    }

    fn title(&mut self, clear: Clear) -> Result<Option<String>, Refusal> {
        let mut title = [0; 512];
        // SAFETY: it fills in no more than there is.
        let length = unsafe { GetWindowTextW(handle(clear.window()), &mut title) };
        Ok((length > 0).then(|| String::from_utf16_lossy(&title[..length as usize])))
    }

    fn content(&mut self, clear: Clear) -> Result<Box<dyn Node>, Refusal> {
        let root = || {
            let automation = automation()?;
            // SAFETY: a window that is gone only makes it fail.
            unsafe {
                let element = automation.ElementFromHandle(handle(clear.window()))?;
                windows::core::Result::Ok(Element { element, walker: automation.ControlViewWalker()? })
            }
        };
        Ok(Box::new(root().map_err(|_| Refusal::Unreadable)?))
    }

    fn picture(&mut self, clear: Clear) -> Result<Picture, Refusal> {
        picture(handle(clear.window())).ok_or(Refusal::Unreadable)
    }
}

/// Of this window alone, as the system puts it together, even if something lies over it.
fn picture(window: HWND) -> Option<Picture> {
    let mut area = RECT::default();
    // SAFETY: it only asks.
    unsafe {
        GetWindowRect(window, &mut area).ok()?;
        // It would have to be waited for.
        if IsHungAppWindow(window).as_bool() {
            return None;
        }
    }
    let (width, height) = (area.right - area.left, area.bottom - area.top);
    if width <= 0 || height <= 0 {
        return None;
    }
    let mut info = BITMAPINFO::default();
    info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = width;
    // From top to bottom.
    info.bmiHeader.biHeight = -height;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    info.bmiHeader.biCompression = BI_RGB.0;
    let mut bits = std::ptr::null_mut();
    // SAFETY: the pixels are as many as the header says, they are only used before the bitmap goes, and all goes on every way out.
    unsafe {
        let canvas = CreateCompatibleDC(None);
        let bitmap = CreateDIBSection(Some(canvas), &info, DIB_RGB_COLORS, &mut bits, None, 0);
        let picture = bitmap.as_ref().ok().filter(|_| !bits.is_null()).and_then(|bitmap| {
            let before = SelectObject(canvas, (*bitmap).into());
            let is_there = PrintWindow(window, canvas, PRINT_WINDOW_FLAGS(PW_RENDERFULLCONTENT)).as_bool();
            let _ = GdiFlush();
            SelectObject(canvas, before);
            let (width, height) = (width as usize, height as usize);
            let pixels = std::slice::from_raw_parts(bits.cast::<u8>(), width * height * 4);
            is_there.then(|| Picture::new(width, height, width * 4, pixels, [2, 1, 0])).flatten()
        });
        if let Ok(bitmap) = bitmap {
            let _ = DeleteObject(bitmap.into());
        }
        let _ = DeleteDC(canvas);
        picture
    }
}

fn handle(window: &WindowRef) -> HWND {
    HWND(window.id as usize as *mut _)
}

impl WindowsEyes {
    fn window_ref(&mut self, window: HWND) -> Option<WindowRef> {
        let mut process = 0;
        let mut frame = RECT::default();
        // SAFETY: it only asks, and what is filled in has the size that is given.
        unsafe {
            GetWindowThreadProcessId(window, Some(&mut process));
            let style = WINDOW_EX_STYLE(GetWindowLongPtrW(window, GWL_EXSTYLE) as u32);
            let is_shown = IsWindowVisible(window).as_bool() && !IsIconic(window).as_bool();
            let is_ours = process == std::process::id();
            if !is_shown || is_ours || window == GetShellWindow() || style.contains(WS_EX_TOOLWINDOW) {
                return None;
            }
            // On another desktop, or an app that the system has put to sleep.
            let mut cloaked = 0u32;
            let _ = DwmGetWindowAttribute(window, DWMWA_CLOAKED, (&raw mut cloaked).cast(), size_of::<u32>() as u32);
            let size = size_of::<RECT>() as u32;
            DwmGetWindowAttribute(window, DWMWA_EXTENDED_FRAME_BOUNDS, (&raw mut frame).cast(), size).ok()?;
            if cloaked != 0 {
                return None;
            }
        }
        let RECT { left, top, right, bottom } = frame;
        let frame =
            Frame { x: left.into(), y: top.into(), width: (right - left).into(), height: (bottom - top).into() };
        let (started, app) = match program(process) {
            Some((started, file)) => (started, self.app(process, started, &file)),
            None => (0, App { id: String::new(), name: String::new() }),
        };
        Some(WindowRef { id: window.0 as u64, process, started, app, frame })
    }

    fn app(&mut self, process: u32, started: u64, file: &Path) -> App {
        if self.apps.len() >= MOST_KNOWN {
            self.apps.clear();
        }
        let known = self.apps.entry((process, started)).or_insert_with(|| {
            let part = |part: Option<&std::ffi::OsStr>| part.unwrap_or_default().to_string_lossy().into_owned();
            App {
                id: part(file.file_name()).to_lowercase(),
                name: description(file).unwrap_or_else(|| part(file.file_stem())),
            }
        });
        known.clone()
    }
}

/// When a process began, and what it runs.
fn program(process: u32) -> Option<(u64, PathBuf)> {
    // SAFETY: what is filled in has the size that is given, and the handle is closed on every way out.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok()?;
        let [mut began, mut ended, mut kernel, mut user] = [FILETIME::default(); 4];
        let times = GetProcessTimes(handle, &mut began, &mut ended, &mut kernel, &mut user);
        let mut file = [0; 1_024];
        let mut length = file.len() as u32;
        let named = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(file.as_mut_ptr()), &mut length);
        let _ = CloseHandle(handle);
        times.and(named).ok()?;
        let began = u64::from(began.dwHighDateTime) << 32 | u64::from(began.dwLowDateTime);
        Some((began, String::from_utf16_lossy(&file[..length as usize]).into()))
    }
}

/// What a program calls itself, as the task manager shows it.
fn description(file: &Path) -> Option<String> {
    let file = HSTRING::from(file);
    // SAFETY: the values point into `info`, which lives as long as they are used, and have the length that comes with them.
    unsafe {
        let size = GetFileVersionInfoSizeW(&file, None);
        let mut info = vec![0u8; size as usize];
        GetFileVersionInfoW(&file, None, size, info.as_mut_ptr().cast()).ok()?;
        let (mut value, mut length) = (std::ptr::null_mut(), 0);
        let is_there = VerQueryValueW(info.as_ptr().cast(), w!("\\VarFileInfo\\Translation"), &mut value, &mut length);
        if !is_there.as_bool() || length < 4 {
            return None;
        }
        let [language, codes] = value.cast::<[u16; 2]>().read_unaligned();
        let key = HSTRING::from(format!("\\StringFileInfo\\{language:04x}{codes:04x}\\FileDescription"));
        if !VerQueryValueW(info.as_ptr().cast(), &key, &mut value, &mut length).as_bool() {
            return None;
        }
        let name = String::from_utf16_lossy(std::slice::from_raw_parts(value.cast::<u16>(), length as usize));
        Some(name.trim_matches(|c: char| c == '\0' || c.is_whitespace()).to_string()).filter(|name| !name.is_empty())
    }
}

fn is_locked() -> Option<bool> {
    let (mut info, mut size) = (PWSTR::null(), 0);
    // SAFETY: what comes back is of this type if it is as long, and it is only used before it is freed.
    unsafe {
        WTSQuerySessionInformationW(None, WTS_CURRENT_SESSION, WTSSessionInfoEx, &mut info, &mut size).ok()?;
        let flags = (size as usize >= size_of::<WTSINFOEXW>())
            .then(|| info.0.cast::<WTSINFOEXW>().read_unaligned())
            .filter(|info| info.Level == 1)
            .map(|info| info.Data.WTSInfoExLevel1.SessionFlags as u32);
        WTSFreeMemory(info.0.cast());
        match flags? {
            WTS_SESSIONSTATE_LOCK => Some(true),
            WTS_SESSIONSTATE_UNLOCK => Some(false),
            _ => None,
        }
    }
}

fn types_secret() -> Option<bool> {
    // SAFETY: it only asks.
    unsafe { automation().ok()?.GetFocusedElement().ok()?.CurrentIsPassword().ok().map(|is| is.as_bool()) }
}

fn automation() -> windows::core::Result<IUIAutomation2> {
    // SAFETY: to call it again on the same thread does nothing. It stays like that until the thread ends.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let automation: IUIAutomation2 = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
        automation.SetConnectionTimeout(PATIENCE)?;
        automation.SetTransactionTimeout(PATIENCE)?;
        Ok(automation)
    }
}

struct Element {
    element: IUIAutomationElement,
    walker: IUIAutomationTreeWalker,
}

impl Element {
    fn pattern<T: Interface>(&self, id: windows::Win32::UI::Accessibility::UIA_PATTERN_ID) -> Option<T> {
        // SAFETY: an element without it only makes it fail.
        unsafe { self.element.GetCurrentPatternAs(id) }.ok()
    }

    /// Something that one types into can also come as a document or a group.
    fn takes_text(&self) -> bool {
        let pattern: Option<IUIAutomationValuePattern> = self.pattern(UIA_ValuePatternId);
        // SAFETY: it only asks.
        pattern.is_some_and(|value| unsafe { value.CurrentIsReadOnly() }.map_or(true, |is| !is.as_bool()))
    }
}

impl Node for Element {
    #[allow(non_upper_case_globals, reason = "they are named by Windows")]
    fn role(&self) -> Role {
        // SAFETY: it only asks.
        let (kind, is_password) = unsafe { (self.element.CurrentControlType(), self.element.CurrentIsPassword()) };
        // What does not say what it is could be anything.
        let (Ok(kind), Ok(is_password)) = (kind, is_password) else { return Role::Secret };
        match kind {
            _ if is_password.as_bool() => Role::Secret,
            UIA_EditControlTypeId | UIA_ComboBoxControlTypeId | UIA_SpinnerControlTypeId | UIA_SliderControlTypeId => {
                Role::Field
            }
            UIA_TabItemControlTypeId => {
                let pattern: Option<IUIAutomationSelectionItemPattern> = self.pattern(UIA_SelectionItemPatternId);
                // SAFETY: it only asks.
                let is_chosen =
                    pattern.is_some_and(|tab| unsafe { tab.CurrentIsSelected() }.is_ok_and(|is| is.as_bool()));
                Role::Tab { is_chosen }
            }
            _ if self.takes_text() => Role::Field,
            UIA_TextControlTypeId => Role::Text,
            _ => Role::Group,
        }
    }

    fn is_hidden(&self) -> bool {
        // SAFETY: it only asks.
        unsafe { self.element.CurrentIsOffscreen() }.map_or(true, |is| is.as_bool())
    }

    fn text(&self) -> Option<String> {
        if self.role() == Role::Field {
            // Its name is what stands next to it.
            let pattern: Option<IUIAutomationValuePattern> = self.pattern(UIA_ValuePatternId);
            // SAFETY: it only asks.
            return unsafe { pattern?.CurrentValue() }.ok().map(|value| value.to_string());
        }
        // SAFETY: it only asks.
        unsafe { self.element.CurrentName() }.ok().map(|name| name.to_string())
    }

    fn children(&self) -> Vec<Box<dyn Node>> {
        // SAFETY: it only asks.
        let first = unsafe { self.walker.GetFirstChildElement(&self.element) }.ok();
        // SAFETY: as above.
        std::iter::successors(first, |element| unsafe { self.walker.GetNextSiblingElement(element) }.ok())
            .take(MOST_CHILDREN)
            .map(|element| Box::new(Self { element, walker: self.walker.clone() }) as Box<dyn Node>)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::tests::{check, folder};
    use std::process::Command;

    const SCRIPT: &str = r#"
Add-Type -AssemblyName System.Windows.Forms
$form = New-Object Windows.Forms.Form
$form.Text = '青い海'
$form.Width = 500; $form.Height = 400; $form.TopMost = $true
function Put($kind, $text, $top) {
  $it = New-Object "Windows.Forms.$kind"
  $it.Text = $text; $it.Top = $top; $it.Width = 300
  $form.Controls.Add($it); $it
}
$null = Put Label '見える字' 10
$null = Put TextBox '打った字' 40
(Put TextBox '合言葉' 70).UseSystemPasswordChar = $true
(Put Label '隠れた字' 100).Visible = $false
$red = New-Object Windows.Forms.Panel
$red.Dock = 'Bottom'; $red.Height = 180; $red.BackColor = [Drawing.Color]::FromArgb(230, 60, 40)
$form.Controls.Add($red)
[Windows.Forms.Application]::Run($form)
"#;

    #[test]
    #[ignore = "it opens a window"]
    fn reads_a_real_window() {
        let script = folder().join("window.ps1");
        std::fs::write(&script, format!("\u{feff}{SCRIPT}")).unwrap();
        let mut command = Command::new("powershell");
        command.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]).arg(script);
        check(WindowsEyes::default(), command, &["見える字"]);
    }
}
