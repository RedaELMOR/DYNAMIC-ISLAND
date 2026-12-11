use std::sync::Arc;
use tracing::debug;

use crate::core::events::AppEvent;
use crate::core::state::AppState;

pub fn start_hotkey_listener(state: Arc<AppState>) {
    #[cfg(windows)]
    std::thread::Builder::new()
        .name("global-hotkeys".to_string())
        .spawn(move || {
            use windows::Win32::UI::Input::KeyboardAndMouse::{
                RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_ALT, MOD_NOREPEAT,
                MOD_SHIFT, VK_C, VK_F, VK_N, VK_P, VK_SPACE,
            };
            use windows::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY};

            const ID_TOGGLE_ISLAND: i32 = 1;
            const ID_PLAY_PAUSE: i32 = 2;
            const ID_NEXT_TRACK: i32 = 3;
            const ID_TOGGLE_FOCUS: i32 = 4;
            const ID_COLOR_PICKER: i32 = 5;

            unsafe {
                let alt_nr = HOT_KEY_MODIFIERS(MOD_ALT.0 | MOD_NOREPEAT.0);
                let alt_shift_nr = HOT_KEY_MODIFIERS(MOD_ALT.0 | MOD_SHIFT.0 | MOD_NOREPEAT.0);

                let _ = RegisterHotKey(None, ID_TOGGLE_ISLAND, alt_nr, VK_SPACE.0 as u32);
                let _ = RegisterHotKey(None, ID_PLAY_PAUSE, alt_shift_nr, VK_P.0 as u32);
                let _ = RegisterHotKey(None, ID_NEXT_TRACK, alt_shift_nr, VK_N.0 as u32);
                let _ = RegisterHotKey(None, ID_TOGGLE_FOCUS, alt_shift_nr, VK_F.0 as u32);
                let _ = RegisterHotKey(None, ID_COLOR_PICKER, alt_shift_nr, VK_C.0 as u32);

                let mut msg = MSG::default();
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    if msg.message == WM_HOTKEY {
                        if !state.settings.read().unwrap().modules.hotkeys {
                            continue;
                        }
                        let action = match msg.wParam.0 as i32 {
                            ID_TOGGLE_ISLAND => Some("toggle-island"),
                            ID_PLAY_PAUSE => Some("play-pause"),
                            ID_NEXT_TRACK => Some("next-track"),
                            ID_TOGGLE_FOCUS => Some("toggle-focus"),
                            ID_COLOR_PICKER => Some("color-picker"),
                            _ => None,
                        };
                        if let Some(act) = action {
                            debug!("global hotkey triggered: {}", act);
                            state
                                .event_bus
                                .publish(AppEvent::HotkeyTriggered(act.to_string()));
                        }
                    }
                }

                let _ = UnregisterHotKey(None, ID_TOGGLE_ISLAND);
                let _ = UnregisterHotKey(None, ID_PLAY_PAUSE);
                let _ = UnregisterHotKey(None, ID_NEXT_TRACK);
                let _ = UnregisterHotKey(None, ID_TOGGLE_FOCUS);
                let _ = UnregisterHotKey(None, ID_COLOR_PICKER);
            }
        })
        .ok();

    #[cfg(not(windows))]
    let _ = state;
}
