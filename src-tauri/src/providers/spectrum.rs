use std::f32::consts::PI;
use std::sync::Arc;
use std::time::Duration;
use tracing::debug;

use crate::core::events::AppEvent;
use crate::core::state::AppState;

const BAND_FREQS: [f32; 8] = [65.0, 140.0, 300.0, 620.0, 1250.0, 2500.0, 5200.0, 10500.0];

fn goertzel_magnitude(samples: &[f32], sample_rate: f32, target_hz: f32) -> f32 {
    let n = samples.len();
    if n == 0 || sample_rate <= 0.0 {
        return 0.0;
    }
    let w = 2.0 * PI * target_hz / sample_rate;
    let coeff = 2.0 * w.cos();
    let mut s0;
    let mut s1 = 0.0f32;
    let mut s2 = 0.0f32;
    for &x in samples {
        s0 = x + coeff * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    let power = (s1 * s1 + s2 * s2 - coeff * s1 * s2).max(0.0);
    power.sqrt() / (n as f32 * 0.5).max(1.0)
}

#[cfg(windows)]
fn run_wasapi_loop(state: Arc<AppState>) {
    use windows::Win32::Media::Audio::{
        eConsole, eRender, IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator,
        MMDeviceEnumerator, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, WAVEFORMATEX,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED,
    };

    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }

    loop {
        let should_run = {
            let s = state.settings.read().unwrap();
            s.modules.audio_visualizer && !s.performance_mode
        };
        if !should_run {
            std::thread::sleep(Duration::from_millis(600));
            continue;
        }

        let setup = unsafe {
            (|| -> Option<(IAudioClient, IAudioCaptureClient, u32, u16, u16)> {
                let enumerator: IMMDeviceEnumerator =
                    CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
                let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
                let client: IAudioClient = device.Activate(CLSCTX_ALL, None).ok()?;
                let fmt_ptr: *mut WAVEFORMATEX = client.GetMixFormat().ok()?;
                if fmt_ptr.is_null() {
                    return None;
                }
                let sample_rate = (*fmt_ptr).nSamplesPerSec;
                let channels = (*fmt_ptr).nChannels;
                let bits = (*fmt_ptr).wBitsPerSample;

                let hns_duration: i64 = 1_000_000; // 100ms buffer
                let init_ok = client
                    .Initialize(
                        AUDCLNT_SHAREMODE_SHARED,
                        AUDCLNT_STREAMFLAGS_LOOPBACK,
                        hns_duration,
                        0,
                        fmt_ptr,
                        None,
                    )
                    .is_ok();
                CoTaskMemFree(Some(fmt_ptr as *const _));
                if !init_ok {
                    return None;
                }

                let capture: IAudioCaptureClient = client.GetService().ok()?;
                client.Start().ok()?;
                Some((client, capture, sample_rate, channels, bits))
            })()
        };

        let Some((client, capture, sample_rate, channels, bits)) = setup else {
            std::thread::sleep(Duration::from_secs(3));
            continue;
        };

        debug!(
            "WASAPI loopback spectrum started: {}Hz {}ch {}bit",
            sample_rate, channels, bits
        );

        let mut smoothed = [0.0f32; 8];
        let mut mono_buf: Vec<f32> = Vec::with_capacity(512);
        let mut silent_frames: u32 = 0;

        loop {
            let enabled = {
                let s = state.settings.read().unwrap();
                s.modules.audio_visualizer && !s.performance_mode
            };
            if !enabled {
                break;
            }

            mono_buf.clear();
            let mut failed = false;

            unsafe {
                loop {
                    let Ok(packet_frames) = capture.GetNextPacketSize() else {
                        failed = true;
                        break;
                    };
                    if packet_frames == 0 {
                        break;
                    }
                    let mut data_ptr = std::ptr::null_mut();
                    let mut num_frames = 0u32;
                    let mut flags = 0u32;
                    if capture
                        .GetBuffer(&mut data_ptr, &mut num_frames, &mut flags, None, None)
                        .is_err()
                    {
                        failed = true;
                        break;
                    }

                    let is_silent = (flags & 0x2) != 0 || data_ptr.is_null();
                    if !is_silent && num_frames > 0 && channels > 0 {
                        let ch = channels as usize;
                        let take = (num_frames as usize).min(512);
                        if bits == 32 {
                            let floats =
                                std::slice::from_raw_parts(data_ptr as *const f32, take * ch);
                            for f in 0..take {
                                let mut sum = 0.0f32;
                                for c in 0..ch {
                                    sum += floats[f * ch + c];
                                }
                                mono_buf.push(sum / ch as f32);
                            }
                        } else if bits == 16 {
                            let ints =
                                std::slice::from_raw_parts(data_ptr as *const i16, take * ch);
                            for f in 0..take {
                                let mut sum = 0.0f32;
                                for c in 0..ch {
                                    sum += ints[f * ch + c] as f32 / 32768.0;
                                }
                                mono_buf.push(sum / ch as f32);
                            }
                        }
                    }

                    let _ = capture.ReleaseBuffer(num_frames);
                }
            }

            if failed {
                break;
            }

            let mut max_energy = 0.0f32;
            if mono_buf.len() >= 32 {
                let window = &mono_buf[mono_buf.len().saturating_sub(384)..];
                for (i, &freq) in BAND_FREQS.iter().enumerate() {
                    let mag = goertzel_magnitude(window, sample_rate as f32, freq);
                    // Boost higher frequencies slightly for balanced visual spectrum
                    let gain = 4.2 + (i as f32) * 0.9;
                    let norm = (mag * gain).sqrt().clamp(0.0, 1.0);
                    let alpha = if norm > smoothed[i] { 0.58 } else { 0.25 };
                    smoothed[i] = smoothed[i] * (1.0 - alpha) + norm * alpha;
                    if smoothed[i] > max_energy {
                        max_energy = smoothed[i];
                    }
                }
            } else {
                for v in &mut smoothed {
                    *v *= 0.72;
                    if *v > max_energy {
                        max_energy = *v;
                    }
                }
            }

            if max_energy > 0.025 {
                silent_frames = 0;
                state.event_bus.publish(AppEvent::SpectrumUpdated(smoothed));
                std::thread::sleep(Duration::from_millis(42));
            } else {
                if silent_frames == 0 {
                    smoothed = [0.0; 8];
                    state.event_bus.publish(AppEvent::SpectrumUpdated(smoothed));
                }
                silent_frames = silent_frames.saturating_add(1);
                let sleep_ms = if silent_frames > 25 { 220 } else { 70 };
                std::thread::sleep(Duration::from_millis(sleep_ms));
            }
        }

        unsafe {
            let _ = client.Stop();
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

pub fn start_spectrum_provider(state: Arc<AppState>) {
    #[cfg(windows)]
    std::thread::Builder::new()
        .name("wasapi-spectrum".to_string())
        .spawn(move || run_wasapi_loop(state))
        .ok();

    #[cfg(not(windows))]
    let _ = state;
}
