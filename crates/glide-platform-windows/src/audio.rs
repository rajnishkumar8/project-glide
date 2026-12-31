//! Zero-dependency native Windows microphone capture via winmm.dll.
//! Captures 16 kHz / 16-bit mono PCM with real-time RMS level metering,
//! VAD auto-stop on silence after speech starts, and instant Stop cancellation.

use glide_core::input::Stop;
use glide_core::voice::{is_speech_rms, rms_level, MAX_CAPTURE_SAMPLES, SPEECH_SAMPLE_RATE};
use std::{
    ffi::c_void,
    ptr,
    sync::{
        atomic::{AtomicU32, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

type HWaveIn = *mut c_void;
const WAVE_MAPPER: u32 = u32::MAX;
const WAVE_FORMAT_PCM: u16 = 1;
const CALLBACK_NULL: u32 = 0;
const WHDR_DONE: u32 = 0x0000_0001;
const MMSYSERR_NOERROR: u32 = 0;

// 4 rolling buffers × 80 ms each = smooth capture and responsive ~80 ms meter updates.
const CHUNK_SAMPLES: usize = (SPEECH_SAMPLE_RATE as usize) * 80 / 1000;
const NUM_BUFFERS: usize = 4;

#[repr(C)]
struct WaveFormatEx {
    w_format_tag: u16,
    n_channels: u16,
    n_samples_per_sec: u32,
    n_avg_bytes_per_sec: u32,
    n_block_align: u16,
    w_bits_per_sample: u16,
    cb_size: u16,
}

#[repr(C)]
struct WaveHdr {
    lp_data: *mut u8,
    dw_buffer_length: u32,
    dw_bytes_recorded: u32,
    dw_user: usize,
    dw_flags: u32,
    dw_loops: u32,
    lp_next: *mut WaveHdr,
    reserved: usize,
}

#[repr(C)]
struct WaveInCapsW {
    w_mid: u16,
    w_pid: u16,
    v_driver_version: u32,
    sz_pname: [u16; 32],
    dw_formats: u32,
    w_channels: u16,
    w_reserved1: u16,
}

#[link(name = "winmm")]
extern "system" {
    fn waveInGetNumDevs() -> u32;
    fn waveInGetDevCapsW(device_id: usize, caps: *mut WaveInCapsW, size: u32) -> u32;
    fn waveInOpen(
        handle: *mut HWaveIn,
        device_id: u32,
        format: *const WaveFormatEx,
        callback: usize,
        instance: usize,
        flags: u32,
    ) -> u32;
    fn waveInPrepareHeader(handle: HWaveIn, hdr: *mut WaveHdr, size: u32) -> u32;
    fn waveInAddBuffer(handle: HWaveIn, hdr: *mut WaveHdr, size: u32) -> u32;
    fn waveInStart(handle: HWaveIn) -> u32;
    fn waveInStop(handle: HWaveIn) -> u32;
    fn waveInReset(handle: HWaveIn) -> u32;
    fn waveInUnprepareHeader(handle: HWaveIn, hdr: *mut WaveHdr, size: u32) -> u32;
    fn waveInClose(handle: HWaveIn) -> u32;
}

/// Lists available Windows microphone input device names.
pub fn list_microphones() -> Vec<String> {
    let count = unsafe { waveInGetNumDevs() } as usize;
    let mut names = Vec::with_capacity(count);
    for id in 0..count {
        let mut caps = WaveInCapsW {
            w_mid: 0,
            w_pid: 0,
            v_driver_version: 0,
            sz_pname: [0u16; 32],
            dw_formats: 0,
            w_channels: 0,
            w_reserved1: 0,
        };
        let ok = unsafe { waveInGetDevCapsW(id, &mut caps, std::mem::size_of::<WaveInCapsW>() as u32) };
        if ok == MMSYSERR_NOERROR {
            let end = caps
                .sz_pname
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(caps.sz_pname.len());
            let name = String::from_utf16_lossy(&caps.sz_pname[..end])
                .trim()
                .to_owned();
            if !name.is_empty() {
                names.push(name);
            }
        }
    }
    names
}

/// Records one spoken utterance as 16 kHz mono PCM16 samples.
/// Updates `level_bits` continuously with `f32::to_bits()` in `[0.0, 1.0]`.
/// Stops automatically after `silence_hang_ms` of silence following speech,
/// on `stop.cancelled()`, or at `max_duration`.
pub fn record_utterance(
    stop: &Stop,
    level_bits: &Arc<AtomicU32>,
    speech_threshold: f32,
    silence_hang: Duration,
    initial_timeout: Duration,
) -> Result<Vec<i16>, String> {
    if unsafe { waveInGetNumDevs() } == 0 {
        return Err(
            "No microphone detected. Plug in a mic and enable Windows Privacy → Microphone.".into(),
        );
    }

    let format = WaveFormatEx {
        w_format_tag: WAVE_FORMAT_PCM,
        n_channels: 1,
        n_samples_per_sec: SPEECH_SAMPLE_RATE,
        n_avg_bytes_per_sec: SPEECH_SAMPLE_RATE * 2,
        n_block_align: 2,
        w_bits_per_sample: 16,
        cb_size: 0,
    };

    let mut handle: HWaveIn = ptr::null_mut();
    let res = unsafe { waveInOpen(&mut handle, WAVE_MAPPER, &format, 0, 0, CALLBACK_NULL) };
    if res != MMSYSERR_NOERROR || handle.is_null() {
        return Err(format!(
            "Could not open microphone (WinMM error {res}). Check Privacy → Microphone and close exclusive audio apps."
        ));
    }

    let hdr_size = std::mem::size_of::<WaveHdr>() as u32;
    let buf_bytes = (CHUNK_SAMPLES * 2) as u32;
    let mut buffers: Vec<Box<[u8]>> = (0..NUM_BUFFERS)
        .map(|_| vec![0u8; buf_bytes as usize].into_boxed_slice())
        .collect();
    let mut headers: Vec<Box<WaveHdr>> = buffers
        .iter_mut()
        .map(|buf| {
            Box::new(WaveHdr {
                lp_data: buf.as_mut_ptr(),
                dw_buffer_length: buf_bytes,
                dw_bytes_recorded: 0,
                dw_user: 0,
                dw_flags: 0,
                dw_loops: 0,
                lp_next: ptr::null_mut(),
                reserved: 0,
            })
        })
        .collect();

    for hdr in &mut headers {
        let p = unsafe { waveInPrepareHeader(handle, hdr.as_mut(), hdr_size) };
        let a = if p == MMSYSERR_NOERROR {
            unsafe { waveInAddBuffer(handle, hdr.as_mut(), hdr_size) }
        } else {
            p
        };
        if a != MMSYSERR_NOERROR {
            unsafe {
                waveInReset(handle);
                for h in &mut headers {
                    waveInUnprepareHeader(handle, h.as_mut(), hdr_size);
                }
                waveInClose(handle);
            }
            return Err(format!("Could not prepare microphone buffer (error {a})."));
        }
    }

    let start_res = unsafe { waveInStart(handle) };
    if start_res != MMSYSERR_NOERROR {
        unsafe {
            waveInReset(handle);
            for h in &mut headers {
                waveInUnprepareHeader(handle, h.as_mut(), hdr_size);
            }
            waveInClose(handle);
        }
        return Err(format!("Could not start microphone (error {start_res})."));
    }

    let mut samples: Vec<i16> = Vec::with_capacity(SPEECH_SAMPLE_RATE as usize * 5);
    let mut chunk_pcm: Vec<i16> = Vec::with_capacity(CHUNK_SAMPLES);
    let started = Instant::now();
    let mut last_speech = Instant::now();
    let mut heard_speech = false;
    let mut next_idx = 0usize;

    loop {
        if stop.cancelled() {
            break;
        }
        if samples.len() >= MAX_CAPTURE_SAMPLES {
            break;
        }
        let elapsed = started.elapsed();
        if !heard_speech && elapsed >= initial_timeout {
            break;
        }
        if heard_speech && last_speech.elapsed() >= silence_hang {
            break;
        }

        let hdr = headers[next_idx].as_mut();
        if (hdr.dw_flags & WHDR_DONE) == 0 {
            thread::sleep(Duration::from_millis(12));
            continue;
        }

        let recorded = (hdr.dw_bytes_recorded as usize).min(buf_bytes as usize) & !1;
        if recorded > 0 {
            chunk_pcm.clear();
            let raw = &buffers[next_idx][..recorded];
            for pair in raw.chunks_exact(2) {
                chunk_pcm.push(i16::from_le_bytes([pair[0], pair[1]]));
            }
            let level = rms_level(&chunk_pcm);
            level_bits.store(level.to_bits(), Ordering::Release);

            if is_speech_rms(&chunk_pcm, speech_threshold) {
                heard_speech = true;
                last_speech = Instant::now();
            }
            // Keep pre-roll once speech starts, or retain last ~0.5s before speech begins
            // so the first syllable is never clipped.
            if heard_speech {
                let remaining = MAX_CAPTURE_SAMPLES.saturating_sub(samples.len());
                let take = chunk_pcm.len().min(remaining);
                samples.extend_from_slice(&chunk_pcm[..take]);
            } else {
                samples.extend_from_slice(&chunk_pcm);
                let keep = (SPEECH_SAMPLE_RATE as usize) / 2;
                if samples.len() > keep {
                    let drop_n = samples.len() - keep;
                    samples.drain(0..drop_n);
                }
            }
        }

        hdr.dw_bytes_recorded = 0;
        let requeue = unsafe { waveInAddBuffer(handle, hdr, hdr_size) };
        if requeue != MMSYSERR_NOERROR {
            break;
        }
        next_idx = (next_idx + 1) % NUM_BUFFERS;
    }

    level_bits.store(0.0f32.to_bits(), Ordering::Release);
    unsafe {
        waveInStop(handle);
        waveInReset(handle);
        for hdr in &mut headers {
            waveInUnprepareHeader(handle, hdr.as_mut(), hdr_size);
        }
        waveInClose(handle);
    }

    if stop.cancelled() {
        return Err("Stopped".into());
    }
    if !heard_speech {
        return Ok(Vec::new());
    }
    Ok(samples)
}
