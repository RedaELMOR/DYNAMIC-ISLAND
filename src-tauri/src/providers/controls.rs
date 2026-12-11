use std::sync::Arc;
use std::time::Duration;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;
use tracing::{debug, warn};

use crate::core::events::AppEvent;
use crate::core::state::AppState;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ControlsSnapshot {
    pub volume_available: bool,
    pub volume: u8,
    pub muted: bool,
    pub mic_available: bool,
    pub mic_muted: bool,
    pub brightness_available: bool,
    pub brightness: u8,
}

impl Default for ControlsSnapshot {
    fn default() -> Self {
        Self {
            volume_available: false,
            volume: 50,
            muted: false,
            mic_available: false,
            mic_muted: false,
            brightness_available: false,
            brightness: 70,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ControlsHudEvent {
    pub kind: String,
    pub value: u8,
    pub muted: bool,
}

#[derive(Debug, Clone)]
pub enum ControlsCommand {
    SetVolume(u8),
    ToggleMute,
    SetMute(bool),
    ToggleMicMute,
    SetBrightness(u8),
    Refresh,
}

pub struct ControlsController {
    tx: mpsc::UnboundedSender<ControlsCommand>,
}

impl ControlsController {
    pub fn send(&self, cmd: ControlsCommand) -> Result<(), String> {
        self.tx.send(cmd).map_err(|e| e.to_string())
    }
}

#[cfg(windows)]
mod win_controls {
    use super::*;
    use windows::core::{w, BSTR, VARIANT};
    use windows::Win32::Devices::Display::{
        DestroyPhysicalMonitors, GetMonitorBrightness, GetNumberOfPhysicalMonitorsFromHMONITOR,
        GetPhysicalMonitorsFromHMONITOR, SetMonitorBrightness, PHYSICAL_MONITOR,
    };
    use windows::Win32::Foundation::POINT;
    use windows::Win32::Graphics::Gdi::{MonitorFromPoint, MONITOR_DEFAULTTOPRIMARY};
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::{
        eCapture, eCommunications, eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoSetProxyBlanket, CLSCTX_ALL, CLSCTX_INPROC_SERVER,
        COINIT_MULTITHREADED, EOAC_NONE, RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE,
    };
    use windows::Win32::System::Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE};
    use windows::Win32::System::Variant::VT_UI1;
    use windows::Win32::System::Wmi::{
        IWbemClassObject, IWbemLocator, IWbemServices, WbemLocator, WBEM_FLAG_FORWARD_ONLY,
        WBEM_FLAG_RETURN_IMMEDIATELY, WBEM_GENERIC_FLAG_TYPE, WBEM_INFINITE,
    };

    struct AudioHandle {
        endpoint: IAudioEndpointVolume,
    }

    impl AudioHandle {
        fn open() -> Option<Self> {
            unsafe {
                let enumerator: IMMDeviceEnumerator =
                    CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
                let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
                let endpoint: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None).ok()?;
                Some(Self { endpoint })
            }
        }

        fn read(&self) -> Option<(u8, bool)> {
            unsafe {
                let scalar = self.endpoint.GetMasterVolumeLevelScalar().ok()?;
                let muted = self.endpoint.GetMute().ok()?.as_bool();
                let pct = (scalar * 100.0).round().clamp(0.0, 100.0) as u8;
                Some((pct, muted))
            }
        }

        fn set_volume(&self, pct: u8) -> bool {
            let scalar = (pct.min(100) as f32) / 100.0;
            unsafe {
                if pct > 0 {
                    let _ = self.endpoint.SetMute(false, std::ptr::null());
                }
                self.endpoint
                    .SetMasterVolumeLevelScalar(scalar, std::ptr::null())
                    .is_ok()
            }
        }

        fn set_mute(&self, muted: bool) -> bool {
            unsafe { self.endpoint.SetMute(muted, std::ptr::null()).is_ok() }
        }
    }

    struct MicHandle {
        endpoint: IAudioEndpointVolume,
    }

    impl MicHandle {
        fn open() -> Option<Self> {
            unsafe {
                let enumerator: IMMDeviceEnumerator =
                    CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
                let device = enumerator
                    .GetDefaultAudioEndpoint(eCapture, eCommunications)
                    .or_else(|_| enumerator.GetDefaultAudioEndpoint(eCapture, eConsole))
                    .ok()?;
                let endpoint: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None).ok()?;
                Some(Self { endpoint })
            }
        }

        fn is_muted(&self) -> Option<bool> {
            unsafe { self.endpoint.GetMute().ok().map(|b| b.as_bool()) }
        }

        fn set_mute(&self, muted: bool) -> bool {
            unsafe { self.endpoint.SetMute(muted, std::ptr::null()).is_ok() }
        }
    }

    pub(super) struct WmiBrightness {
        services: IWbemServices,
        instance_path: BSTR,
        method_in_sig: IWbemClassObject,
    }

    fn variant_to_u8(val: &VARIANT) -> Option<u8> {
        unsafe {
            let raw = val.as_raw();
            if raw.Anonymous.Anonymous.vt == VT_UI1.0 {
                return Some(raw.Anonymous.Anonymous.Anonymous.bVal.min(100));
            }
        }
        i32::try_from(val)
            .ok()
            .map(|n| n.clamp(0, 100) as u8)
            .or_else(|| u32::try_from(val).ok().map(|n| n.min(100) as u8))
            .or_else(|| val.to_string().trim().parse::<u8>().ok().map(|n| n.min(100)))
    }

    impl WmiBrightness {
        pub(super) fn open() -> Option<Self> {
            unsafe {
                let locator: IWbemLocator =
                    match CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER) {
                        Ok(l) => l,
                        Err(e) => {
                            warn!("WMI locator init failed: {:?}", e);
                            return None;
                        }
                    };
                let services = match locator.ConnectServer(
                    &BSTR::from("ROOT\\WMI"),
                    &BSTR::default(),
                    &BSTR::default(),
                    &BSTR::default(),
                    0,
                    &BSTR::default(),
                    None,
                ) {
                    Ok(s) => s,
                    Err(e) => {
                        warn!("WMI ConnectServer(ROOT\\WMI) failed: {:?}", e);
                        return None;
                    }
                };

                if let Err(e) = CoSetProxyBlanket(
                    &services,
                    RPC_C_AUTHN_WINNT,
                    RPC_C_AUTHZ_NONE,
                    None,
                    RPC_C_AUTHN_LEVEL_CALL,
                    RPC_C_IMP_LEVEL_IMPERSONATE,
                    None,
                    EOAC_NONE,
                ) {
                    warn!("WMI CoSetProxyBlanket warning: {:?}", e);
                }

                let enum_methods = match services.CreateInstanceEnum(
                    &BSTR::from("WmiMonitorBrightnessMethods"),
                    WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
                    None,
                ) {
                    Ok(e) => e,
                    Err(err) => {
                        warn!("WMI enum WmiMonitorBrightnessMethods failed: {:?}", err);
                        return None;
                    }
                };

                let mut objs = [None; 1];
                let mut returned = 0u32;
                let hr = enum_methods.Next(WBEM_INFINITE, &mut objs, &mut returned);
                if hr.is_err() || returned == 0 {
                    warn!(
                        "WMI WmiMonitorBrightnessMethods Next failed: hr={:?} returned={}",
                        hr, returned
                    );
                    return None;
                }
                let instance = objs[0].as_ref()?;
                let mut path_var = VARIANT::default();
                if let Err(e) = instance.Get(w!("__RELPATH"), 0, &mut path_var, None, None) {
                    warn!("WMI Get(__RELPATH) failed: {:?}", e);
                    return None;
                }
                let path_str = BSTR::try_from(&path_var)
                    .ok()
                    .unwrap_or_else(|| BSTR::from(path_var.to_string()));
                if path_str.is_empty() {
                    warn!("WMI empty __RELPATH");
                    return None;
                }

                let mut class_obj: Option<IWbemClassObject> = None;
                if let Err(e) = services.GetObject(
                    &BSTR::from("WmiMonitorBrightnessMethods"),
                    WBEM_GENERIC_FLAG_TYPE(0),
                    None,
                    Some(&mut class_obj),
                    None,
                ) {
                    warn!("WMI GetObject failed: {:?}", e);
                    return None;
                }
                let class_obj = class_obj?;
                let mut in_sig: Option<IWbemClassObject> = None;
                if let Err(e) =
                    class_obj.GetMethod(w!("WmiSetBrightness"), 0, &mut in_sig, std::ptr::null_mut())
                {
                    warn!("WMI GetMethod(WmiSetBrightness) failed: {:?}", e);
                    return None;
                }
                let method_in_sig = in_sig?;

                Some(Self {
                    services,
                    instance_path: path_str,
                    method_in_sig,
                })
            }
        }

        pub(super) fn read(&self) -> Option<u8> {
            unsafe {
                let enumerator = self
                    .services
                    .CreateInstanceEnum(
                        &BSTR::from("WmiMonitorBrightness"),
                        WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
                        None,
                    )
                    .ok()?;
                let mut objs = [None; 1];
                let mut returned = 0u32;
                let hr = enumerator.Next(WBEM_INFINITE, &mut objs, &mut returned);
                if hr.is_err() || returned == 0 {
                    return None;
                }
                let obj = objs[0].as_ref()?;
                let mut val = VARIANT::default();
                obj.Get(w!("CurrentBrightness"), 0, &mut val, None, None)
                    .ok()?;
                variant_to_u8(&val)
            }
        }

        pub(super) fn set(&self, level: u8) -> bool {
            unsafe {
                let Ok(in_params) = self.method_in_sig.SpawnInstance(0) else {
                    warn!("WMI SpawnInstance failed");
                    return false;
                };
                // WMI COM Put expects VT_I4 (i32) for CIM_UINT32 parameters like Timeout
                if let Err(e) = in_params.Put(w!("Timeout"), 0, &VARIANT::from(0i32), 0) {
                    warn!("WMI Put(Timeout) failed: {:?}", e);
                    return false;
                }
                let clamped = level.min(100);
                if let Err(e) = in_params.Put(w!("Brightness"), 0, &VARIANT::from(clamped), 0) {
                    if let Err(e2) =
                        in_params.Put(w!("Brightness"), 0, &VARIANT::from(clamped as i32), 0)
                    {
                        warn!("WMI Put(Brightness) failed: {:?} / {:?}", e, e2);
                        return false;
                    }
                }
                match self.services.ExecMethod(
                    &self.instance_path,
                    &BSTR::from("WmiSetBrightness"),
                    WBEM_GENERIC_FLAG_TYPE(0),
                    None,
                    &in_params,
                    None,
                    None,
                ) {
                    Ok(()) => true,
                    Err(e) => {
                        warn!("WMI ExecMethod(WmiSetBrightness) failed: {:?}", e);
                        false
                    }
                }
            }
        }
    }

    fn dxva2_read_brightness() -> Option<u8> {
        unsafe {
            let hmon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
            let mut count = 0u32;
            if GetNumberOfPhysicalMonitorsFromHMONITOR(hmon, &mut count).is_err() || count == 0 {
                return None;
            }
            let mut mons = vec![PHYSICAL_MONITOR::default(); count as usize];
            if GetPhysicalMonitorsFromHMONITOR(hmon, &mut mons).is_err() {
                return None;
            }
            let mut min = 0u32;
            let mut cur = 0u32;
            let mut max = 100u32;
            let ok = GetMonitorBrightness(mons[0].hPhysicalMonitor, &mut min, &mut cur, &mut max) != 0;
            let _ = DestroyPhysicalMonitors(&mons);
            if ok && max > min {
                let pct = (((cur.saturating_sub(min)) as f64 / (max - min) as f64) * 100.0)
                    .round()
                    .clamp(0.0, 100.0) as u8;
                Some(pct)
            } else {
                None
            }
        }
    }

    fn dxva2_set_brightness(pct: u8) -> bool {
        unsafe {
            let hmon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
            let mut count = 0u32;
            if GetNumberOfPhysicalMonitorsFromHMONITOR(hmon, &mut count).is_err() || count == 0 {
                return false;
            }
            let mut mons = vec![PHYSICAL_MONITOR::default(); count as usize];
            if GetPhysicalMonitorsFromHMONITOR(hmon, &mut mons).is_err() {
                return false;
            }
            let mut min = 0u32;
            let mut cur = 0u32;
            let mut max = 100u32;
            let mut success = false;
            if GetMonitorBrightness(mons[0].hPhysicalMonitor, &mut min, &mut cur, &mut max) != 0
                && max > min
            {
                let target = min + (((max - min) as f64 * (pct.min(100) as f64 / 100.0)).round() as u32);
                success = SetMonitorBrightness(mons[0].hPhysicalMonitor, target) != 0;
            }
            let _ = DestroyPhysicalMonitors(&mons);
            success
        }
    }

    pub fn spawn_worker(state: Arc<AppState>, mut rx: mpsc::UnboundedReceiver<ControlsCommand>) {
        std::thread::Builder::new()
            .name("controls-worker".to_string())
            .spawn(move || {
                unsafe {
                    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                }

                let mut audio = AudioHandle::open();
                let mut mic = MicHandle::open();
                let wmi_bright = WmiBrightness::open();
                let use_dxva2 = wmi_bright.is_none() && dxva2_read_brightness().is_some();

                debug!(
                    "controls worker ready: audio={} mic={} wmi_brightness={} dxva2={}",
                    audio.is_some(),
                    mic.is_some(),
                    wmi_bright.is_some(),
                    use_dxva2
                );

                let read_all = |audio: &mut Option<AudioHandle>,
                                mic: &mut Option<MicHandle>|
                 -> ControlsSnapshot {
                    let (volume_available, volume, muted) = match audio.as_ref().and_then(|a| a.read()) {
                        Some((v, m)) => (true, v, m),
                        None => {
                            *audio = AudioHandle::open();
                            match audio.as_ref().and_then(|a| a.read()) {
                                Some((v, m)) => (true, v, m),
                                None => (false, 50, false),
                            }
                        }
                    };

                    let (mic_available, mic_muted) = match mic.as_ref().and_then(|m| m.is_muted()) {
                        Some(m) => (true, m),
                        None => {
                            *mic = MicHandle::open();
                            match mic.as_ref().and_then(|m| m.is_muted()) {
                                Some(m) => (true, m),
                                None => (false, false),
                            }
                        }
                    };

                    let (brightness_available, brightness) = if let Some(wmi) = &wmi_bright {
                        match wmi.read() {
                            Some(b) => (true, b),
                            None => (false, 70),
                        }
                    } else if use_dxva2 {
                        match dxva2_read_brightness() {
                            Some(b) => (true, b),
                            None => (false, 70),
                        }
                    } else {
                        (false, 70)
                    };

                    ControlsSnapshot {
                        volume_available,
                        volume,
                        muted,
                        mic_available,
                        mic_muted,
                        brightness_available,
                        brightness,
                    }
                };

                let mut last = read_all(&mut audio, &mut mic);
                *state.controls.write().unwrap() = last.clone();
                state.event_bus.publish(AppEvent::ControlsUpdated(last.clone()));

                let mut poll_ticks: u32 = 0;

                loop {
                    let mut pending_vol: Option<u8> = None;
                    let mut pending_mute: Option<bool> = None;
                    let mut toggle_mute = false;
                    let mut toggle_mic = false;
                    let mut pending_bright: Option<u8> = None;
                    let mut force_refresh = false;

                    while let Ok(cmd) = rx.try_recv() {
                        match cmd {
                            ControlsCommand::SetVolume(v) => pending_vol = Some(v.min(100)),
                            ControlsCommand::SetMute(m) => pending_mute = Some(m),
                            ControlsCommand::ToggleMute => toggle_mute = !toggle_mute,
                            ControlsCommand::ToggleMicMute => toggle_mic = !toggle_mic,
                            ControlsCommand::SetBrightness(b) => pending_bright = Some(b.min(100)),
                            ControlsCommand::Refresh => force_refresh = true,
                        }
                    }

                    let mut local_changed = false;

                    if let Some(v) = pending_vol {
                        if audio.is_none() {
                            audio = AudioHandle::open();
                        }
                        if let Some(a) = &audio {
                            if a.set_volume(v) {
                                last.volume_available = true;
                                last.volume = v;
                                if v > 0 {
                                    last.muted = false;
                                }
                                local_changed = true;
                            }
                        }
                    }

                    if toggle_mute {
                        pending_mute = Some(!last.muted);
                    }
                    if let Some(m) = pending_mute {
                        if audio.is_none() {
                            audio = AudioHandle::open();
                        }
                        if let Some(a) = &audio {
                            if a.set_mute(m) {
                                last.volume_available = true;
                                last.muted = m;
                                local_changed = true;
                            }
                        }
                    }

                    if toggle_mic {
                        if mic.is_none() {
                            mic = MicHandle::open();
                        }
                        if let Some(m_handle) = &mic {
                            let target = !last.mic_muted;
                            if m_handle.set_mute(target) {
                                last.mic_available = true;
                                last.mic_muted = target;
                                local_changed = true;
                            }
                        }
                    }

                    if let Some(b) = pending_bright {
                        let ok = if let Some(wmi) = &wmi_bright {
                            wmi.set(b)
                        } else if use_dxva2 {
                            dxva2_set_brightness(b)
                        } else {
                            false
                        };
                        if ok {
                            last.brightness_available = true;
                            last.brightness = b;
                            local_changed = true;
                        } else {
                            warn!("failed to set screen brightness to {}", b);
                        }
                    }

                    if local_changed {
                        *state.controls.write().unwrap() = last.clone();
                        state
                            .event_bus
                            .publish(AppEvent::ControlsUpdated(last.clone()));
                    }

                    poll_ticks = poll_ticks.wrapping_add(1);
                    let check_external = force_refresh || poll_ticks % 10 == 0;
                    if check_external {
                        let enabled = state.settings.read().unwrap().modules.controls;
                        if enabled {
                            let current = read_all(&mut audio, &mut mic);
                            if current != last {
                                let vol_changed =
                                    current.volume != last.volume || current.muted != last.muted;
                                let bright_changed = current.brightness != last.brightness;
                                last = current.clone();
                                *state.controls.write().unwrap() = current.clone();
                                state
                                    .event_bus
                                    .publish(AppEvent::ControlsUpdated(current.clone()));

                                if !local_changed {
                                    if vol_changed && current.volume_available {
                                        state.event_bus.publish(AppEvent::ControlsHudTriggered(
                                            ControlsHudEvent {
                                                kind: "volume".to_string(),
                                                value: current.volume,
                                                muted: current.muted,
                                            },
                                        ));
                                    } else if bright_changed && current.brightness_available {
                                        state.event_bus.publish(AppEvent::ControlsHudTriggered(
                                            ControlsHudEvent {
                                                kind: "brightness".to_string(),
                                                value: current.brightness,
                                                muted: false,
                                            },
                                        ));
                                    }
                                }
                            }
                        }
                    }

                    std::thread::sleep(Duration::from_millis(25));
                }
            })
            .ok();
    }
}

pub fn start_controls_provider(state: Arc<AppState>) -> ControlsController {
    let (tx, rx) = mpsc::unbounded_channel();
    #[cfg(windows)]
    {
        win_controls::spawn_worker(state, rx);
    }
    #[cfg(not(windows))]
    {
        let _ = (state, rx);
    }
    ControlsController { tx }
}

#[cfg(all(test, windows))]
mod tests {
    use super::win_controls::WmiBrightness;
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

    #[test]
    fn wmi_brightness_read_and_write_roundtrip() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        if let Some(wmi) = WmiBrightness::open() {
            let cur = wmi.read().expect("WMI read CurrentBrightness should return Some");
            assert!(cur <= 100);
            assert!(wmi.set(cur), "WMI WmiSetBrightness should succeed");
            println!("WMI_ROUNDTRIP_OK brightness={}", cur);
        } else {
            println!("WMI_NOT_AVAILABLE_IN_ENV");
        }
    }
}
