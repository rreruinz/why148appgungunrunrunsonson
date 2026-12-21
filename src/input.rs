use std::{mem::size_of, thread::sleep, time::Duration};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

pub fn is_down(vk: u16) -> bool {
    unsafe { (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 }
}

pub fn any_down() -> bool {
    (1u16..=0xFE).any(is_down)
}

/// First pressed key / mouse button that may be used as a keybind.
/// Left click, Esc and the generic Shift/Ctrl/Alt codes are skipped.
pub fn pressed_binding() -> Option<u16> {
    (2u16..=0xFE).find(|&vk| !matches!(vk, 0x1B | 0x10 | 0x11 | 0x12) && is_down(vk))
}

fn send(inputs: &[INPUT]) {
    unsafe {
        SendInput(inputs.len() as u32, inputs.as_ptr(), size_of::<INPUT>() as i32);
    }
}

fn key_event(vk: u16, up: bool) -> INPUT {
    let scan = unsafe { MapVirtualKeyW(vk as u32, 0) } as u16;
    let mut flags = KEYEVENTF_SCANCODE;
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT { wVk: 0, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: 0 },
        },
    }
}

fn mouse_event(flags: u32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT { dx: 0, dy: 0, mouseData: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 },
        },
    }
}

pub fn key_tap(vk: u16) {
    send(&[key_event(vk, false)]);
    sleep(Duration::from_millis(8));
    send(&[key_event(vk, true)]);
}

pub fn left_click() {
    send(&[mouse_event(MOUSEEVENTF_LEFTDOWN)]);
    sleep(Duration::from_millis(1));
    send(&[mouse_event(MOUSEEVENTF_LEFTUP)]);
}

pub fn vk_name(vk: u16) -> String {
    match vk {
        0x01 => "Left Click".into(),
        0x02 => "Right Click".into(),
        0x04 => "Middle Click".into(),
        0x05 => "Mouse 4".into(),
        0x06 => "Mouse 5".into(),
        0x08 => "Backspace".into(),
        0x09 => "Tab".into(),
        0x0D => "Enter".into(),
        0x13 => "Pause".into(),
        0x14 => "Caps Lock".into(),
        0x20 => "Space".into(),
        0x21 => "Page Up".into(),
        0x22 => "Page Down".into(),
        0x23 => "End".into(),
        0x24 => "Home".into(),
        0x25 => "Left".into(),
        0x26 => "Up".into(),
        0x27 => "Right".into(),
        0x28 => "Down".into(),
        0x2D => "Insert".into(),
        0x2E => "Delete".into(),
        0x30..=0x39 => ((vk as u8) as char).to_string(),
        0x41..=0x5A => ((vk as u8) as char).to_string(),
        0x60..=0x69 => format!("Num {}", vk - 0x60),
        0x6A => "Num *".into(),
        0x6B => "Num +".into(),
        0x6D => "Num -".into(),
        0x6E => "Num .".into(),
        0x6F => "Num /".into(),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        0x90 => "Num Lock".into(),
        0x91 => "Scroll Lock".into(),
        0xA0 => "Left Shift".into(),
        0xA1 => "Right Shift".into(),
        0xA2 => "Left Ctrl".into(),
        0xA3 => "Right Ctrl".into(),
        0xA4 => "Left Alt".into(),
        0xA5 => "Right Alt".into(),
        0xBA => ";".into(),
        0xBB => "=".into(),
        0xBC => ",".into(),
        0xBD => "-".into(),
        0xBE => ".".into(),
        0xBF => "/".into(),
        0xC0 => "`".into(),
        0xDB => "[".into(),
        0xDC => "\\".into(),
        0xDD => "]".into(),
        0xDE => "'".into(),
        _ => format!("Key 0x{:02X}", vk),
    }
}

/// Number of DirectX presents the Windows compositor has seen so far.
/// Its rate is the FPS of the game in the foreground (windowed / borderless games).
pub fn dx_presents() -> u64 {
    use windows_sys::Win32::Graphics::Dwm::{DwmGetCompositionTimingInfo, DWM_TIMING_INFO};
    use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    unsafe {
        let mut ti: DWM_TIMING_INFO = std::mem::zeroed();
        ti.cbSize = size_of::<DWM_TIMING_INFO>() as u32;
        if DwmGetCompositionTimingInfo(GetForegroundWindow(), &mut ti) == 0 {
            ti.cDXPresent as u64
        } else {
            0
        }
    }
}
