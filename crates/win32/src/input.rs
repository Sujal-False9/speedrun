//! Synthetic keyboard input. Replaces helper.ps1's `keybd_event` calls (helper.ps1:84-97, 223-230)
//! with `SendInput`, which Microsoft documents as the successor and which queues the whole chord
//! in one call.

use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY,
};

pub(crate) const VK_CONTROL: u16 = 0x11;
pub(crate) const VK_V: u16 = 0x56;
pub(crate) const VK_W: u16 = 0x57;
pub(crate) const VK_VOLUME_MUTE: u16 = 0xAD;
pub(crate) const VK_VOLUME_DOWN: u16 = 0xAE;
pub(crate) const VK_VOLUME_UP: u16 = 0xAF;

fn key(vk: u16, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(vk),
                wScan: 0,
                dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn send(inputs: &[INPUT]) {
    // SAFETY: `inputs` is a valid slice of fully initialised INPUT structs and cbsize is the
    // size of one element, as SendInput requires.
    unsafe { SendInput(inputs, size_of::<INPUT>() as i32) };
}

/// Press and release one key (helper.ps1:84-87 `RC.Key`).
pub(crate) fn tap(vk: u16) {
    send(&[key(vk, false), key(vk, true)]);
}

/// Ctrl+`vk`: Ctrl down, key down, key up, Ctrl up (helper.ps1:92-95, 225-228).
pub(crate) fn ctrl_chord(vk: u16) {
    send(&[key(VK_CONTROL, false), key(vk, false), key(vk, true), key(VK_CONTROL, true)]);
}
