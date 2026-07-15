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
        let stop = Arc::new(AtomicBool::new(false));
        let level_bits = Arc::new(AtomicU32::new(0.0f32.to_bits()));
        let stop_flag = Arc::clone(&stop);
        let meter = Arc::clone(&level_bits);
        let worker = std::thread::spawn(move || record_loop(&stop_flag, &meter));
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
fn record_loop(stop: &AtomicBool, meter: &AtomicU32) -> Result<Vec<f32>, CoreError> {
    use std::ffi::c_void;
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
    let mut err: c_int = 0;
    let handle = unsafe { pa_new(std::ptr::null(), c"Dictator".as_ptr(), 2, std::ptr::null(), c"dictation".as_ptr(), &spec, std::ptr::null(), std::ptr::null(), &mut err) };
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

#[cfg(not(target_os = "linux"))]
fn record_loop(stop: &AtomicBool, meter: &AtomicU32) -> Result<Vec<f32>, CoreError> {
    let mut samples = Vec::new();
    while !stop.load(Ordering::Acquire) && samples.len() < MAX_RECORD_SAMPLES {
        update_meter(meter, &[]);
        std::thread::sleep(std::time::Duration::from_millis(30));
        samples.clear();
    }
    Ok(samples)
}
