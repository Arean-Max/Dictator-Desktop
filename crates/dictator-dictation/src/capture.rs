use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;

use dictator_core::CoreError;

use crate::audio::{window_rms_dbfs, SAMPLE_RATE};

const MAX_RECORD_SAMPLES: usize = SAMPLE_RATE as usize * 120;

pub struct AudioCapture {
    stop: Arc<AtomicBool>,
    level_bits: Arc<AtomicU32>,
    worker: Option<JoinHandle<Result<Vec<f32>, CoreError>>>,
}

impl AudioCapture {
    pub fn start() -> Result<Self, CoreError> {
        Self::start_on(None)
    }

    pub fn start_on(device: Option<&str>) -> Result<Self, CoreError> {
        let stop = Arc::new(AtomicBool::new(false));
        let level_bits = Arc::new(AtomicU32::new(0.0f32.to_bits()));
        let stop_flag = Arc::clone(&stop);
        let meter = Arc::clone(&level_bits);
        let dev_owned = device.map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
        let worker = std::thread::spawn(move || record_loop(&stop_flag, &meter, dev_owned.as_deref()));
        Ok(Self { stop, level_bits, worker: Some(worker) })
    }

    pub fn loudness(&self) -> f32 {
        f32::from_bits(self.level_bits.load(Ordering::Relaxed))
    }

    pub fn finish(mut self) -> Result<Vec<f32>, CoreError> {
        self.stop.store(true, Ordering::Release);
        match self.worker.take() {
            Some(handle) => handle.join().unwrap_or_else(|_| Err(CoreError::Io("capture panicked".into()))),
            None => Ok(Vec::new()),
        }
    }
}

fn update_meter(meter: &AtomicU32, chunk: &[f32]) {
    let db = window_rms_dbfs(chunk);
    let norm = ((db + 60.0) / 50.0).clamp(0.0, 1.0);
    meter.store(norm.to_bits(), Ordering::Relaxed);
}

#[cfg(target_os = "linux")]
pub fn list_input_devices() -> Vec<String> {
    let Ok(out) = std::process::Command::new("pactl")
        .args(["list", "short", "sources"])
        .output()
    else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| line.split_whitespace().nth(1))
        .filter(|name| !name.ends_with(".monitor"))
        .map(str::to_string)
        .collect()
}

#[cfg(target_os = "linux")]
fn record_loop(
    stop: &AtomicBool,
    meter: &AtomicU32,
    device: Option<&str>,
) -> Result<Vec<f32>, CoreError> {
    use std::ffi::{c_void, CString};
    use std::os::raw::{c_char, c_int};

    #[repr(C)]
    struct SampleSpec {
        format: c_int,
        rate: u32,
        channels: u8,
    }

    type PaNew = unsafe extern "C" fn(*const c_char, *const c_char, c_int, *const c_char, *const c_char, *const SampleSpec, *const c_void, *const c_void, *mut c_int) -> *mut c_void;
    type PaRead = unsafe extern "C" fn(*mut c_void, *mut c_void, usize, *mut c_int) -> c_int;
    type PaFree = unsafe extern "C" fn(*mut c_void);

    let lib = unsafe { libloading::Library::new("libpulse-simple.so.0") }
        .map_err(|e| CoreError::Io(format!("pulseaudio unavailable: {e}")))?;
    let pa_new: libloading::Symbol<PaNew> = unsafe { lib.get(b"pa_simple_new\0") }.map_err(|e| CoreError::Io(e.to_string()))?;
    let pa_read: libloading::Symbol<PaRead> = unsafe { lib.get(b"pa_simple_read\0") }.map_err(|e| CoreError::Io(e.to_string()))?;
    let pa_free: libloading::Symbol<PaFree> = unsafe { lib.get(b"pa_simple_free\0") }.map_err(|e| CoreError::Io(e.to_string()))?;

    let spec = SampleSpec { format: 5, rate: SAMPLE_RATE, channels: 1 };
    let dev_cstr = device.and_then(|d| CString::new(d).ok());
    let dev_ptr = dev_cstr.as_ref().map_or(std::ptr::null(), |s| s.as_ptr());
    let mut err: c_int = 0;
    let handle = unsafe { pa_new(std::ptr::null(), c"Dictator".as_ptr(), 2, dev_ptr, c"dictation".as_ptr(), &spec, std::ptr::null(), std::ptr::null(), &mut err) };
    if handle.is_null() {
        return Err(CoreError::Io(format!("pulseaudio open failed: {err}")));
    }

    let mut samples = Vec::with_capacity(SAMPLE_RATE as usize * 4);
    let mut buf = [0.0f32; 480];
    while !stop.load(Ordering::Acquire) && samples.len() < MAX_RECORD_SAMPLES {
        let rc = unsafe { pa_read(handle, buf.as_mut_ptr().cast(), std::mem::size_of_val(&buf), &mut err) };
        if rc < 0 {
            break;
        }
        update_meter(meter, &buf);
        samples.extend_from_slice(&buf);
    }
    unsafe { pa_free(handle) };
    Ok(samples)
}

#[cfg(target_os = "windows")]
#[repr(C)]
struct WaveInCapsW {
    mid: u16,
    pid: u16,
    driver_version: u32,
    sz_pname: [u16; 32],
    formats: u32,
    channels: u16,
    reserved: u16,
}

#[cfg(target_os = "windows")]
pub fn list_input_devices() -> Vec<String> {
    type GetNumDevs = unsafe extern "system" fn() -> u32;
    type GetDevCapsW = unsafe extern "system" fn(usize, *mut WaveInCapsW, u32) -> u32;

    let Ok(lib) = (unsafe { libloading::Library::new("winmm.dll") }) else {
        return Vec::new();
    };
    let (Ok(count_fn), Ok(caps_fn)) = (unsafe {
        (
            lib.get::<GetNumDevs>(b"waveInGetNumDevs\0"),
            lib.get::<GetDevCapsW>(b"waveInGetDevCapsW\0"),
        )
    }) else {
        return Vec::new();
    };

    let count = unsafe { count_fn() };
    let caps_size = std::mem::size_of::<WaveInCapsW>() as u32;
    let mut out = Vec::new();
    for idx in 0..count {
        let mut caps: WaveInCapsW = unsafe { std::mem::zeroed() };
        if unsafe { caps_fn(idx as usize, &mut caps, caps_size) } == 0 {
            let end = caps.sz_pname.iter().position(|&c| c == 0).unwrap_or(caps.sz_pname.len());
            let name = String::from_utf16_lossy(&caps.sz_pname[..end]).trim().to_string();
            if !name.is_empty() {
                out.push(name);
            }
        }
    }
    out
}

#[cfg(target_os = "windows")]
fn record_loop(
    stop: &AtomicBool,
    meter: &AtomicU32,
    device: Option<&str>,
) -> Result<Vec<f32>, CoreError> {
    use std::ffi::c_void;

    #[repr(C)]
    struct WaveFormatEx {
        format_tag: u16,
        channels: u16,
        samples_per_sec: u32,
        avg_bytes_per_sec: u32,
        block_align: u16,
        bits_per_sample: u16,
        cb_size: u16,
    }

    #[repr(C)]
    struct WaveHdr {
        data: *mut u8,
        buffer_len: u32,
        bytes_recorded: u32,
        user: usize,
        flags: u32,
        loops: u32,
        next: *mut c_void,
        reserved: usize,
    }

    type WaveOpen = unsafe extern "system" fn(*mut *mut c_void, u32, *const WaveFormatEx, usize, usize, u32) -> u32;
    type WaveHdrFn = unsafe extern "system" fn(*mut c_void, *mut WaveHdr, u32) -> u32;
    type WaveCtrl = unsafe extern "system" fn(*mut c_void) -> u32;

    let lib = unsafe { libloading::Library::new("winmm.dll") }
        .map_err(|e| CoreError::Io(format!("winmm unavailable: {e}")))?;
    let open: libloading::Symbol<WaveOpen> = unsafe { lib.get(b"waveInOpen\0") }.map_err(|e| CoreError::Io(e.to_string()))?;
    let prep: libloading::Symbol<WaveHdrFn> = unsafe { lib.get(b"waveInPrepareHeader\0") }.map_err(|e| CoreError::Io(e.to_string()))?;
    let add: libloading::Symbol<WaveHdrFn> = unsafe { lib.get(b"waveInAddBuffer\0") }.map_err(|e| CoreError::Io(e.to_string()))?;
    let unprep: libloading::Symbol<WaveHdrFn> = unsafe { lib.get(b"waveInUnprepareHeader\0") }.map_err(|e| CoreError::Io(e.to_string()))?;
    let start: libloading::Symbol<WaveCtrl> = unsafe { lib.get(b"waveInStart\0") }.map_err(|e| CoreError::Io(e.to_string()))?;
    let reset: libloading::Symbol<WaveCtrl> = unsafe { lib.get(b"waveInReset\0") }.map_err(|e| CoreError::Io(e.to_string()))?;
    let stop_fn: libloading::Symbol<WaveCtrl> = unsafe { lib.get(b"waveInStop\0") }.map_err(|e| CoreError::Io(e.to_string()))?;
    let close: libloading::Symbol<WaveCtrl> = unsafe { lib.get(b"waveInClose\0") }.map_err(|e| CoreError::Io(e.to_string()))?;

    let device_id = device
        .and_then(|wanted| list_input_devices().into_iter().position(|n| n == wanted))
        .map(|i| i as u32)
        .unwrap_or(u32::MAX);

    let fmt = WaveFormatEx {
        format_tag: 1,
        channels: 1,
        samples_per_sec: SAMPLE_RATE,
        avg_bytes_per_sec: SAMPLE_RATE * 2,
        block_align: 2,
        bits_per_sample: 16,
        cb_size: 0,
    };
    let mut dev: *mut c_void = std::ptr::null_mut();
    if unsafe { open(&mut dev, device_id, &fmt, 0, 0, 0) } != 0 {
        return Err(CoreError::Io("waveInOpen failed".into()));
    }
    let mut bufs = [vec![0i16; 480], vec![0i16; 480]];
    let mut hdrs = [
        WaveHdr {
            data: bufs[0].as_mut_ptr().cast(),
            buffer_len: 960,
            bytes_recorded: 0,
            user: 0,
            flags: 0,
            loops: 0,
            next: std::ptr::null_mut(),
            reserved: 0,
        },
        WaveHdr {
            data: bufs[1].as_mut_ptr().cast(),
            buffer_len: 960,
            bytes_recorded: 0,
            user: 0,
            flags: 0,
            loops: 0,
            next: std::ptr::null_mut(),
            reserved: 0,
        },
    ];
    let hdr_size = std::mem::size_of::<WaveHdr>() as u32;
    for i in 0..2 {
        if unsafe { prep(dev, &mut hdrs[i], hdr_size) } != 0
            || unsafe { add(dev, &mut hdrs[i], hdr_size) } != 0
        {
            let _ = unsafe { reset(dev) };
            let _ = unsafe { close(dev) };
            return Err(CoreError::Io("waveInPrepareHeader failed".into()));
        }
    }
    let mut samples = Vec::with_capacity(SAMPLE_RATE as usize * 4);
    let _ = unsafe { start(dev) };
    let mut slot = 0usize;
    while !stop.load(Ordering::Acquire) && samples.len() < MAX_RECORD_SAMPLES {
        while (hdrs[slot].flags & 1) == 0 && !stop.load(Ordering::Acquire) {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        if (hdrs[slot].flags & 1) != 0 {
            let count = (hdrs[slot].bytes_recorded as usize / 2).min(bufs[slot].len());
            if count > 0 {
                let floats: Vec<f32> = bufs[slot][..count]
                    .iter()
                    .map(|&s| f32::from(s) / 32768.0)
                    .collect();
                update_meter(meter, &floats);
                samples.extend_from_slice(&floats);
            }
            if !stop.load(Ordering::Acquire) {
                hdrs[slot].flags &= !1;
                hdrs[slot].bytes_recorded = 0;
                if unsafe { add(dev, &mut hdrs[slot], hdr_size) } != 0 {
                    break;
                }
            }
        }
        slot = 1 - slot;
    }
    let _ = unsafe { stop_fn(dev) };
    let _ = unsafe { reset(dev) };
    for i in 0..2 {
        let _ = unsafe { unprep(dev, &mut hdrs[i], hdr_size) };
    }
    let _ = unsafe { close(dev) };
    Ok(samples)
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn list_input_devices() -> Vec<String> {
    Vec::new()
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
fn record_loop(
    stop: &AtomicBool,
    _meter: &AtomicU32,
    _device: Option<&str>,
) -> Result<Vec<f32>, CoreError> {
    while !stop.load(Ordering::Acquire) {
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
    Ok(Vec::new())
}
