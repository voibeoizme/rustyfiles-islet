//! Screen recording to an MP4 file (Islet's recorder): a part of the screen or all of it, at 30 or 60 frames a second, with the
//! pointer (and a soft yellow ring round it if asked), the sound the PC plays and the microphone. Pause and resume leave no gap in
//! the file; the microphone can be muted while it records.
//!
//! THREE THREADS. The picture thread copies the screen (GDI `BitBlt` from the screen into a DIB, with `CAPTUREBLT` so that layered
//! windows are in it; a window that asked to be left out of captures stays out), draws the pointer, turns the frame into NV12 (on all
//! cores) and hands it on. The sound thread reads the system's sound (WASAPI loopback of the default output) and the microphone,
//! brings both to 48 kHz stereo, mixes them and hands on 10 ms pieces that keep pace with the clock (silence where nothing plays). The
//! writer thread owns Media Foundation's sink writer: H.264 video, AAC sound, an MP4 file.
//!
//! WHY IT IS SMOOTH (as Islet 1.0.8's recorder, which pulls a frame only when its transcoder asks for one):
//! - a few frame buffers go round between the picture and the writer threads; a frame is taken only when one is free, so the screen
//!   is never copied for a frame the encoder cannot take, and nothing is allocated per frame (it used to be two 15 MB buffers a frame
//!   at 1440p, and the frames the full queue then dropped);
//! - the encoder gets NV12, its own format: given BGRA, Media Foundation put a software colour converter before it that ran on one
//!   core and could not keep up with a big area at 60 frames a second;
//! - frames are stamped on an even grid (frame n at n / fps), not at the moment they were taken, and the system timer runs at 1 ms
//!   while recording (its 15.6 ms default is about a whole frame at 60, so the frames came unevenly spaced).
//!
//! THE CLOCK. Every piece carries its time on the recording's clock, which stands still while paused: the file plays on without the
//! pause.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, HGDIOBJ, ReleaseDC,
    SRCCOPY, SelectObject,
};
use windows::Win32::Media::Audio::{
    AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator, MMDeviceEnumerator, WAVEFORMATEX, WAVEFORMATEXTENSIBLE,
    eCapture, eConsole, eRender,
};
use windows::Win32::Media::MediaFoundation::{
    IMFAttributes, IMFMediaType, IMFSinkWriter, MF_MT_AAC_PAYLOAD_TYPE, MF_MT_ALL_SAMPLES_INDEPENDENT, MF_MT_AUDIO_AVG_BYTES_PER_SECOND, MF_MT_AUDIO_BITS_PER_SAMPLE,
    MF_MT_AUDIO_BLOCK_ALIGNMENT, MF_MT_AUDIO_NUM_CHANNELS, MF_MT_AUDIO_SAMPLES_PER_SECOND, MF_MT_AVG_BITRATE, MF_MT_DEFAULT_STRIDE, MF_MT_FRAME_RATE, MF_MT_FRAME_SIZE,
    MF_MT_INTERLACE_MODE, MF_MT_MAJOR_TYPE, MF_MT_PIXEL_ASPECT_RATIO, MF_MT_SUBTYPE, MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, MF_VERSION, MFAudioFormat_AAC,
    MFAudioFormat_PCM, MFCreateAttributes, MFCreateMediaType, MFCreateMemoryBuffer, MFCreateSample, MFCreateSinkWriterFromURL, MFMediaType_Audio, MFMediaType_Video,
    MFNominalRange_16_235, MFSTARTUP_FULL, MFShutdown, MFStartup, MFVideoFormat_H264, MFVideoFormat_NV12, MFVideoFormat_RGB32, MFVideoInterlace_Progressive,
    MFVideoTransferMatrix_BT601, MFVideoTransferMatrix_BT709, MF_MT_VIDEO_NOMINAL_RANGE, MF_MT_YUV_MATRIX,
};
use windows::Win32::Media::{timeBeginPeriod, timeEndPeriod};
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
use windows::Win32::UI::WindowsAndMessaging::{CURSOR_SHOWING, CURSORINFO, DI_NORMAL, DrawIconEx, GetCursorInfo, GetIconInfo, HICON, ICONINFO};
use windows::core::PCWSTR;

/// The sound in the file: 48 kHz, stereo, 16 bits.
pub const RATE: u32 = 48_000;
const CHANNELS: usize = 2;

/// What to record.
#[derive(Clone, Debug)]
pub struct Options {
    /// The part of the screen (device px of the virtual screen): left, top, width, height.
    pub rect: (i32, i32, i32, i32),
    pub fps: u32,
    pub cursor: bool,
    /// A soft yellow ring round the pointer (red while the left button is down).
    pub highlight: bool,
    pub microphone: bool,
    pub system_audio: bool,
    pub path: PathBuf,
}

/// The recording's clock: it stands still while paused.
struct Clock {
    start: Instant,
    paused_at: Option<Instant>,
    paused: Duration,
}

impl Clock {
    fn active(&self) -> Duration {
        let now = self.paused_at.unwrap_or_else(Instant::now);
        now.saturating_duration_since(self.start).saturating_sub(self.paused)
    }
}

struct Shared {
    stop: AtomicBool,
    mic_muted: AtomicBool,
    clock: Mutex<Clock>,
    failed: Mutex<Option<String>>,
}

impl Shared {
    fn paused(&self) -> bool {
        self.clock.lock().map(|c| c.paused_at.is_some()).unwrap_or(false)
    }
    fn active(&self) -> Duration {
        self.clock.lock().map(|c| c.active()).unwrap_or_default()
    }
    fn fail(&self, why: String) {
        log::warn!("record: {why}");
        if let Ok(mut f) = self.failed.lock()
            && f.is_none()
        {
            *f = Some(why);
        }
        self.stop.store(true, Ordering::SeqCst);
    }
}

enum Piece {
    /// A frame (in the writer's [`Format`], top row first) and its time (100 ns). The writer gives the buffer back when written.
    Video(Vec<u8>, i64),
    /// Sound (16-bit stereo), its time and length (100 ns).
    Audio(Vec<i16>, i64, i64),
}

/// A recording under way.
pub struct Recorder {
    shared: Arc<Shared>,
    threads: Vec<JoinHandle<()>>,
    path: PathBuf,
    has_mic: bool,
}

/// Starts recording. Fails at once when the file cannot be made or the encoder takes neither size nor format.
pub fn start(o: Options) -> Result<Recorder, String> {
    let (x, y, w, h) = o.rect;
    // (the encoder takes an even width and height)
    let (w, h) = (w & !1, h & !1);
    if w < 16 || h < 16 {
        return Err("the area is too small".into());
    }
    let fps = o.fps.clamp(10, 60);
    let shared = Arc::new(Shared {
        stop: AtomicBool::new(false),
        mic_muted: AtomicBool::new(false),
        clock: Mutex::new(Clock { start: Instant::now(), paused_at: None, paused: Duration::ZERO }),
        failed: Mutex::new(None),
    });
    let audio = o.microphone || o.system_audio;
    let (tx, rx) = sync_channel::<Piece>(24);
    let (ready_tx, ready_rx) = sync_channel::<Result<Format, String>>(1);
    // the frame buffers that go round: the picture thread takes a free one, the writer gives it back once written
    let (free_tx, free_rx) = sync_channel::<Vec<u8>>(BUFFERS);
    let path = o.path.clone();
    let mut threads = Vec::new();
    {
        let shared = shared.clone();
        let path = path.clone();
        let free_tx = free_tx.clone();
        threads.push(
            std::thread::Builder::new()
                .name("islet-rec-writer".into())
                .spawn(move || writer(&path, w as u32, h as u32, fps, audio, rx, free_tx, ready_tx, &shared))
                .map_err(|e| e.to_string())?,
        );
    }
    let format = match ready_rx.recv_timeout(Duration::from_secs(10)) {
        Ok(Ok(f)) => f,
        Ok(Err(e)) => return Err(e),
        Err(_) => return Err("the encoder did not start".into()),
    };
    for _ in 0..BUFFERS {
        let _ = free_tx.send(vec![0u8; format.len(w as usize, h as usize)]);
    }
    // the clock starts with the first frame
    if let Ok(mut c) = shared.clock.lock() {
        c.start = Instant::now();
    }
    {
        let shared = shared.clone();
        let tx = tx.clone();
        let (cursor, highlight) = (o.cursor, o.highlight);
        threads.push(
            std::thread::Builder::new()
                .name("islet-rec-video".into())
                .spawn(move || video(x, y, w, h, fps, cursor, highlight, format, tx, free_rx, free_tx, &shared))
                .map_err(|e| e.to_string())?,
        );
    }
    if audio {
        let shared = shared.clone();
        let (mic, system) = (o.microphone, o.system_audio);
        threads.push(std::thread::Builder::new().name("islet-rec-audio".into()).spawn(move || sound(mic, system, tx, &shared)).map_err(|e| e.to_string())?);
    } else {
        drop(tx);
    }
    Ok(Recorder { shared, threads, path, has_mic: o.microphone })
}

impl Recorder {
    pub fn pause(&self, on: bool) {
        if let Ok(mut c) = self.shared.clock.lock() {
            match (on, c.paused_at) {
                (true, None) => c.paused_at = Some(Instant::now()),
                (false, Some(at)) => {
                    c.paused += at.elapsed();
                    c.paused_at = None;
                }
                _ => {}
            }
        }
    }
    pub fn paused(&self) -> bool {
        self.shared.paused()
    }
    pub fn set_mic_muted(&self, on: bool) {
        self.shared.mic_muted.store(on, Ordering::Relaxed);
    }
    pub fn mic_muted(&self) -> bool {
        self.shared.mic_muted.load(Ordering::Relaxed)
    }
    pub fn has_mic(&self) -> bool {
        self.has_mic
    }
    /// How long it has recorded (pauses left out).
    pub fn elapsed(&self) -> Duration {
        self.shared.active()
    }
    /// Why it stopped by itself (the encoder or the disk failed).
    pub fn failed(&self) -> Option<String> {
        self.shared.failed.lock().ok().and_then(|f| f.clone())
    }
    pub fn path(&self) -> &Path {
        &self.path
    }
    /// Stops and finishes the file (blocks until it is written: call it off the UI thread).
    pub fn stop(mut self) -> Result<PathBuf, String> {
        self.shared.stop.store(true, Ordering::SeqCst);
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
        match self.failed() {
            Some(e) if !self.path.exists() => Err(e),
            _ => Ok(self.path.clone()),
        }
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::SeqCst);
    }
}

// ---- the picture

/// How many frame buffers go round (one being filled, one waiting, one in the encoder).
const BUFFERS: usize = 3;

/// What the encoder is given.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Format {
    /// NV12 (the encoder's own format), converted here on all cores; BT.709 colours (BT.601 below 720 rows, as players assume).
    Nv12 { bt709: bool },
    /// BGRA as copied (an encoder that would not take NV12: Media Foundation converts it, slowly).
    Rgb32,
}

impl Format {
    fn len(self, w: usize, h: usize) -> usize {
        match self {
            Format::Nv12 { .. } => w * h * 3 / 2,
            Format::Rgb32 => w * h * 4,
        }
    }
}

/// Which slot of the even grid (frame n at n × `frame` 100 ns) a frame taken at `at` (100 ns) goes in: the nearest, and after
/// the `last` one used (`None` before the first). `None`: the frame is not needed (its slot is taken).
fn slot(at: i64, frame: i64, last: Option<i64>) -> Option<i64> {
    let n = (at + frame / 2) / frame;
    match last {
        Some(l) if n <= l => None,
        _ => Some(n),
    }
}

/// BGRA (top row first, `w`×`h`, both even) into NV12: the Y plane, then U and V interleaved at half size. Limited range (16–235),
/// BT.709 or BT.601 colours. Rows go in pairs on all cores.
pub fn bgra_to_nv12(src: &[u8], w: usize, h: usize, dst: &mut [u8], bt709: bool) {
    use rayon::prelude::*;
    // (the standard's coefficients × 256)
    let (ky, ku, kv): ([i32; 3], [i32; 3], [i32; 3]) =
        if bt709 { ([47, 157, 16], [-26, -87, 112], [112, -102, -10]) } else { ([66, 129, 25], [-38, -74, 112], [112, -94, -18]) };
    let (yp, uvp) = dst[..w * h * 3 / 2].split_at_mut(w * h);
    yp.par_chunks_mut(2 * w).zip(uvp.par_chunks_mut(w)).enumerate().with_min_len(8).for_each(|(j, (ys, uv))| {
        let row = 4 * w;
        let r0 = &src[2 * j * row..(2 * j + 1) * row];
        let r1 = &src[(2 * j + 1) * row..(2 * j + 2) * row];
        let luma = |p: &[u8]| ((ky[0] * p[2] as i32 + ky[1] * p[1] as i32 + ky[2] * p[0] as i32 + 128) >> 8) + 16;
        for x in 0..w {
            ys[x] = luma(&r0[4 * x..4 * x + 3]) as u8;
            ys[w + x] = luma(&r1[4 * x..4 * x + 3]) as u8;
        }
        for x in (0..w).step_by(2) {
            // the 2×2 block's colour, summed
            let mut s = [0i32; 3];
            for p in [&r0[4 * x..], &r0[4 * x + 4..], &r1[4 * x..], &r1[4 * x + 4..]] {
                s[0] += p[2] as i32;
                s[1] += p[1] as i32;
                s[2] += p[0] as i32;
            }
            let chroma = |k: [i32; 3]| ((k[0] * s[0] + k[1] * s[1] + k[2] * s[2] + (128 << 10) + 512) >> 10).clamp(0, 255) as u8;
            uv[x] = chroma(ku);
            uv[x + 1] = chroma(kv);
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn video(
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    fps: u32,
    cursor: bool,
    highlight: bool,
    format: Format,
    tx: SyncSender<Piece>,
    free: Receiver<Vec<u8>>,
    give_back: SyncSender<Vec<u8>>,
    shared: &Shared,
) {
    unsafe {
        // the system timer at 1 ms while recording, for frames taken on time (undone below)
        let fine = timeBeginPeriod(1) == 0;
        let screen = GetDC(None);
        let mem = CreateCompatibleDC(Some(screen));
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                // (negative: the top row first)
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let dib = match CreateDIBSection(Some(mem), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
            Ok(d) if !bits.is_null() => d,
            _ => {
                let _ = DeleteDC(mem);
                ReleaseDC(None, screen);
                if fine {
                    timeEndPeriod(1);
                }
                return shared.fail("the picture buffer could not be made".into());
            }
        };
        let old = SelectObject(mem, HGDIOBJ(dib.0));
        let len = (w * h * 4) as usize;
        let period = Duration::from_nanos(1_000_000_000 / fps as u64);
        let frame_100ns = 10_000_000 / fps as i64;
        let t0 = Instant::now();
        let mut n: u64 = 0;
        let mut last_slot: Option<i64> = None;
        while !shared.stop.load(Ordering::Relaxed) {
            // the next frame's moment (frames that are late are skipped, not caught up)
            let due = t0 + period * n as u32;
            let now = Instant::now();
            if due > now {
                std::thread::sleep(due - now);
            } else if now - due > period {
                n = ((now - t0).as_nanos() / period.as_nanos()) as u64;
            }
            n += 1;
            if shared.paused() {
                continue;
            }
            // the slot this frame would fill on the even grid (none: the last frame already filled it)
            let Some(at) = slot(shared.active().as_nanos() as i64 / 100, frame_100ns, last_slot) else { continue };
            // a free buffer, or no frame this time: the encoder is behind, and copying the screen for it would only slow it more
            let Ok(mut buf) = free.try_recv() else { continue };
            if BitBlt(mem, 0, 0, w, h, Some(screen), x, y, SRCCOPY | CAPTUREBLT).is_err() {
                let _ = give_back.try_send(buf);
                continue;
            }
            if cursor || highlight {
                let mut ci = CURSORINFO { cbSize: std::mem::size_of::<CURSORINFO>() as u32, ..Default::default() };
                if GetCursorInfo(&mut ci).is_ok() && ci.flags.0 & CURSOR_SHOWING.0 != 0 {
                    let (px, py) = (ci.ptScreenPos.x - x, ci.ptScreenPos.y - y);
                    if highlight {
                        let down = GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000 != 0;
                        let px_buf = std::slice::from_raw_parts_mut(bits as *mut u8, len);
                        ring(px_buf, w, h, px, py, if down { (0x30, 0x3B, 0xFF) } else { (0x00, 0xCC, 0xFF) });
                    }
                    if cursor {
                        let mut ii = ICONINFO::default();
                        let icon = HICON(ci.hCursor.0);
                        if GetIconInfo(icon, &mut ii).is_ok() {
                            let _ = DrawIconEx(mem, px - ii.xHotspot as i32, py - ii.yHotspot as i32, icon, 0, 0, 0, None, DI_NORMAL);
                            if !ii.hbmMask.is_invalid() {
                                let _ = DeleteObject(HGDIOBJ(ii.hbmMask.0));
                            }
                            if !ii.hbmColor.is_invalid() {
                                let _ = DeleteObject(HGDIOBJ(ii.hbmColor.0));
                            }
                        }
                    }
                }
            }
            let pixels = std::slice::from_raw_parts(bits as *const u8, len);
            match format {
                Format::Nv12 { bt709 } => bgra_to_nv12(pixels, w as usize, h as usize, &mut buf, bt709),
                Format::Rgb32 => buf.copy_from_slice(pixels),
            }
            last_slot = Some(at);
            match tx.try_send(Piece::Video(buf, at * frame_100ns)) {
                Ok(()) => {}
                Err(TrySendError::Full(Piece::Video(buf, _))) => {
                    let _ = give_back.try_send(buf);
                }
                Err(TrySendError::Full(_)) => {}
                Err(TrySendError::Disconnected(_)) => break,
            }
        }
        SelectObject(mem, old);
        let _ = DeleteObject(HGDIOBJ(dib.0));
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        if fine {
            timeEndPeriod(1);
        }
    }
}

/// A soft ring round the pointer, blended into the frame (BGRA). `bgr`: its colour.
fn ring(px: &mut [u8], w: i32, h: i32, cx: i32, cy: i32, bgr: (u8, u8, u8)) {
    const R: i32 = 22;
    for y in (cy - R).max(0)..(cy + R).min(h) {
        for x in (cx - R).max(0)..(cx + R).min(w) {
            let d = (((x - cx) * (x - cx) + (y - cy) * (y - cy)) as f32).sqrt();
            if d > R as f32 {
                continue;
            }
            // filled softly, stronger towards its edge
            let a = 0.22 + 0.18 * (d / R as f32) - if d > R as f32 - 1.5 { 0.2 } else { 0.0 };
            let i = ((y * w + x) * 4) as usize;
            for (k, c) in [bgr.0, bgr.1, bgr.2].into_iter().enumerate() {
                px[i + k] = (px[i + k] as f32 * (1.0 - a) + c as f32 * a) as u8;
            }
        }
    }
}

// ---- the sound

/// One source of sound (the system's or the microphone) being read.
struct Source {
    client: IAudioClient,
    capture: IAudioCaptureClient,
    channels: usize,
    kind: Sample,
    step: f64,
    pos: f64,
    last: [f32; 2],
    /// 48 kHz stereo, waiting to be mixed.
    queue: VecDeque<f32>,
    mic: bool,
}

#[derive(Clone, Copy)]
enum Sample {
    F32,
    I16,
    I24,
    I32,
}

unsafe fn open_source(en: &IMMDeviceEnumerator, mic: bool) -> Result<Source, String> {
    unsafe {
        let dev = en.GetDefaultAudioEndpoint(if mic { eCapture } else { eRender }, eConsole).map_err(|e| e.to_string())?;
        let client: IAudioClient = dev.Activate(CLSCTX_ALL, None).map_err(|e| e.to_string())?;
        let fmt = client.GetMixFormat().map_err(|e| e.to_string())?;
        let f: WAVEFORMATEX = std::ptr::read_unaligned(fmt);
        let (tag, bits, channels, rate) = (f.wFormatTag, f.wBitsPerSample, f.nChannels, f.nSamplesPerSec);
        let float = match tag {
            3 => true,
            0xFFFE => {
                let x: WAVEFORMATEXTENSIBLE = std::ptr::read_unaligned(fmt as *const WAVEFORMATEXTENSIBLE);
                let sub = x.SubFormat;
                sub.data1 == 3
            }
            _ => false,
        };
        let kind = match (float, bits) {
            (true, 32) => Sample::F32,
            (false, 16) => Sample::I16,
            (false, 24) => Sample::I24,
            (false, 32) => Sample::I32,
            _ => {
                CoTaskMemFree(Some(fmt as *const _));
                return Err(format!("a sound format not read: {bits} bits"));
            }
        };
        let flags = if mic { 0 } else { AUDCLNT_STREAMFLAGS_LOOPBACK };
        let r = client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 2_000_000, 0, fmt, None);
        let channels = channels as usize;
        CoTaskMemFree(Some(fmt as *const _));
        r.map_err(|e| e.to_string())?;
        let capture: IAudioCaptureClient = client.GetService().map_err(|e| e.to_string())?;
        client.Start().map_err(|e| e.to_string())?;
        Ok(Source { client, capture, channels: channels.max(1), kind, step: rate as f64 / RATE as f64, pos: 0.0, last: [0.0; 2], queue: VecDeque::new(), mic })
    }
}

impl Source {
    /// Reads what came, at 48 kHz stereo, into the queue (silence for a muted microphone; nothing while paused).
    unsafe fn read(&mut self, keep: bool, silent: bool) {
        unsafe {
            loop {
                let Ok(n) = self.capture.GetNextPacketSize() else { return };
                if n == 0 {
                    return;
                }
                let mut data: *mut u8 = std::ptr::null_mut();
                let mut frames = 0u32;
                let mut flags = 0u32;
                if self.capture.GetBuffer(&mut data, &mut frames, &mut flags, None, None).is_err() {
                    return;
                }
                if keep {
                    let quiet = silent || flags & 2 != 0 || data.is_null();
                    let stereo = to_stereo(data, frames as usize, self.channels, self.kind, quiet);
                    resample(&stereo, self.step, &mut self.pos, &mut self.last, &mut self.queue);
                }
                let _ = self.capture.ReleaseBuffer(frames);
            }
        }
    }
}

/// A packet as stereo float frames.
unsafe fn to_stereo(data: *const u8, frames: usize, channels: usize, kind: Sample, quiet: bool) -> Vec<[f32; 2]> {
    if quiet {
        return vec![[0.0; 2]; frames];
    }
    let bytes = match kind {
        Sample::F32 | Sample::I32 => 4,
        Sample::I16 => 2,
        Sample::I24 => 3,
    };
    let all = unsafe { std::slice::from_raw_parts(data, frames * channels * bytes) };
    let at = |i: usize| -> f32 {
        let b = &all[i * bytes..i * bytes + bytes];
        match kind {
            Sample::F32 => f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
            Sample::I16 => i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0,
            Sample::I24 => (i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8) as f32 / 8_388_608.0,
            Sample::I32 => i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32 / 2_147_483_648.0,
        }
    };
    (0..frames)
        .map(|f| {
            let l = at(f * channels);
            let r = if channels > 1 { at(f * channels + 1) } else { l };
            [l, r]
        })
        .collect()
}

/// From the source's rate to 48 kHz (straight lines between the samples; `step`: source samples a 48 kHz sample).
pub fn resample(input: &[[f32; 2]], step: f64, pos: &mut f64, last: &mut [f32; 2], out: &mut VecDeque<f32>) {
    if (step - 1.0).abs() < 1e-9 {
        for s in input {
            out.push_back(s[0]);
            out.push_back(s[1]);
        }
        if let Some(l) = input.last() {
            *last = *l;
        }
        return;
    }
    // `pos` is where the next output sample is, counted from the sample before this packet's first (index -1 = `last`)
    let n = input.len() as f64;
    while *pos < n {
        let i = pos.floor();
        let t = (*pos - i) as f32;
        let a = if i < 1.0 { *last } else { input[i as usize - 1] };
        let b = input[(i as usize).min(input.len().saturating_sub(1))];
        let b = if i < 1.0 && input.is_empty() { a } else { b };
        out.push_back(a[0] + (b[0] - a[0]) * t);
        out.push_back(a[1] + (b[1] - a[1]) * t);
        *pos += step;
    }
    *pos -= n;
    if let Some(l) = input.last() {
        *last = *l;
    }
}

fn sound(mic: bool, system: bool, tx: SyncSender<Piece>, shared: &Shared) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(en) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else {
            CoUninitialize();
            return;
        };
        let mut sources = Vec::new();
        for (on, is_mic) in [(system, false), (mic, true)] {
            if !on {
                continue;
            }
            match open_source(&en, is_mic) {
                Ok(s) => sources.push(s),
                // (no microphone, a format not read: the recording goes on without it)
                Err(e) => log::warn!("record: {} not recorded: {e}", if is_mic { "microphone" } else { "system sound" }),
            }
        }
        let mut written: u64 = 0;
        let piece = (RATE / 100) as u64;
        while !shared.stop.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(10));
            let paused = shared.paused();
            let muted = shared.mic_muted.load(Ordering::Relaxed);
            for s in &mut sources {
                s.read(!paused, s.mic && muted);
                // (never more than half a second ahead of the clock: a source that runs fast loses its oldest sound)
                let max = RATE as usize;
                while s.queue.len() > max {
                    s.queue.pop_front();
                }
            }
            if paused {
                continue;
            }
            let target = (shared.active().as_secs_f64() * RATE as f64) as u64;
            if target < written + piece {
                continue;
            }
            let frames = (target - written) as usize;
            let mut mix = vec![0i16; frames * CHANNELS];
            for (i, m) in mix.iter_mut().enumerate() {
                let mut v = 0.0f32;
                for s in &mut sources {
                    v += s.queue.pop_front().unwrap_or(0.0);
                    let _ = i;
                }
                *m = (v.clamp(-1.0, 1.0) * 32767.0) as i16;
            }
            let ts = (written as i64) * 10_000_000 / RATE as i64;
            let dur = (frames as i64) * 10_000_000 / RATE as i64;
            written += frames as u64;
            if tx.send(Piece::Audio(mix, ts, dur)).is_err() {
                break;
            }
        }
        for s in &sources {
            let _ = s.client.Stop();
        }
        drop(sources);
        CoUninitialize();
    }
}

// ---- the file

fn media_type() -> Result<IMFMediaType, String> {
    unsafe { MFCreateMediaType().map_err(|e| e.to_string()) }
}

#[allow(clippy::too_many_arguments)]
fn writer(
    path: &Path,
    w: u32,
    h: u32,
    fps: u32,
    audio: bool,
    rx: Receiver<Piece>,
    give_back: SyncSender<Vec<u8>>,
    ready: SyncSender<Result<Format, String>>,
    shared: &Shared,
) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        if let Err(e) = MFStartup(MF_VERSION, MFSTARTUP_FULL) {
            let _ = ready.send(Err(format!("Media Foundation: {e}")));
            CoUninitialize();
            return;
        }
        let made = make_writer(path, w, h, fps, audio);
        let (sink, vs, aus, format) = match made {
            Ok(v) => v,
            Err(e) => {
                let _ = ready.send(Err(e));
                let _ = MFShutdown();
                CoUninitialize();
                return;
            }
        };
        let _ = ready.send(Ok(format));
        let frame_len = format.len(w as usize, h as usize);
        let frame_dur = 10_000_000 / fps as i64;
        let mut wrote_video = false;
        loop {
            let piece = match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(p) => p,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    if shared.stop.load(Ordering::Relaxed) {
                        // the threads that feed it have ended: what is left is written, then the file is closed
                        match rx.try_recv() {
                            Ok(p) => p,
                            Err(_) => break,
                        }
                    } else {
                        continue;
                    }
                }
                Err(_) => break,
            };
            let r = match piece {
                Piece::Video(frame, ts) if frame.len() == frame_len => {
                    wrote_video = true;
                    let r = write(&sink, vs, &frame, ts, frame_dur);
                    // (the buffer goes round again)
                    let _ = give_back.try_send(frame);
                    r
                }
                Piece::Audio(samples, ts, dur) => match aus {
                    Some(a) => {
                        let bytes = std::slice::from_raw_parts(samples.as_ptr() as *const u8, samples.len() * 2);
                        write(&sink, a, bytes, ts, dur)
                    }
                    None => Ok(()),
                },
                _ => Ok(()),
            };
            if let Err(e) = r {
                shared.fail(format!("writing: {e}"));
                break;
            }
        }
        if wrote_video {
            if let Err(e) = sink.Finalize() {
                shared.fail(format!("finishing the file: {e}"));
            }
        } else {
            drop(sink);
            let _ = std::fs::remove_file(path);
            shared.fail("nothing was recorded".into());
        }
        let _ = MFShutdown();
        CoUninitialize();
    }
}

unsafe fn make_writer(path: &Path, w: u32, h: u32, fps: u32, audio: bool) -> Result<(IMFSinkWriter, u32, Option<u32>, Format), String> {
    unsafe {
        let mut attrs: Option<IMFAttributes> = None;
        MFCreateAttributes(&mut attrs, 2).map_err(|e| e.to_string())?;
        let attrs = attrs.ok_or("attributes")?;
        let _ = attrs.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1);
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let wide: Vec<u16> = path.as_os_str().to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
        let sink = MFCreateSinkWriterFromURL(PCWSTR(wide.as_ptr()), None, &attrs).map_err(|e| format!("the file: {e}"))?;
        let e = |e: windows::core::Error| e.to_string();
        // the video: H.264 from top-down NV12 frames (BGRA if the encoder will not take NV12)
        let bitrate = ((w as f64 * h as f64 * fps as f64 * 0.12) as u32).clamp(2_000_000, 40_000_000);
        let bt709 = h >= 720;
        let matrix = if bt709 { MFVideoTransferMatrix_BT709 } else { MFVideoTransferMatrix_BT601 };
        let out = media_type()?;
        out.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).map_err(e)?;
        out.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264).map_err(e)?;
        out.SetUINT32(&MF_MT_AVG_BITRATE, bitrate).map_err(e)?;
        out.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32).map_err(e)?;
        out.SetUINT64(&MF_MT_FRAME_SIZE, ((w as u64) << 32) | h as u64).map_err(e)?;
        out.SetUINT64(&MF_MT_FRAME_RATE, ((fps as u64) << 32) | 1).map_err(e)?;
        out.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, (1u64 << 32) | 1).map_err(e)?;
        // (the colours the frames are in, so that players read them right; an encoder that does not keep them is no worse off)
        let _ = out.SetUINT32(&MF_MT_YUV_MATRIX, matrix.0 as u32);
        let _ = out.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32);
        let vs = sink.AddStream(&out).map_err(|x| format!("H.264: {x}"))?;
        let input_of = |format: Format| -> Result<IMFMediaType, String> {
            let input = media_type()?;
            input.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).map_err(e)?;
            input.SetGUID(&MF_MT_SUBTYPE, if format == Format::Rgb32 { &MFVideoFormat_RGB32 } else { &MFVideoFormat_NV12 }).map_err(e)?;
            input.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32).map_err(e)?;
            input.SetUINT64(&MF_MT_FRAME_SIZE, ((w as u64) << 32) | h as u64).map_err(e)?;
            input.SetUINT64(&MF_MT_FRAME_RATE, ((fps as u64) << 32) | 1).map_err(e)?;
            input.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, (1u64 << 32) | 1).map_err(e)?;
            input.SetUINT32(&MF_MT_DEFAULT_STRIDE, if format == Format::Rgb32 { w * 4 } else { w }).map_err(e)?;
            input.SetUINT32(&MF_MT_ALL_SAMPLES_INDEPENDENT, 1).map_err(e)?;
            if format != Format::Rgb32 {
                let _ = input.SetUINT32(&MF_MT_YUV_MATRIX, matrix.0 as u32);
                let _ = input.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32);
            }
            Ok(input)
        };
        let format = match sink.SetInputMediaType(vs, &input_of(Format::Nv12 { bt709 })?, None) {
            Ok(()) => Format::Nv12 { bt709 },
            Err(x) => {
                log::warn!("record: the encoder takes no NV12 ({x}): BGRA, converted by Media Foundation");
                sink.SetInputMediaType(vs, &input_of(Format::Rgb32)?, None).map_err(|x| format!("the video's size {w}x{h}: {x}"))?;
                Format::Rgb32
            }
        };
        // the sound: AAC from 16-bit PCM
        let aus = if audio {
            let out = media_type()?;
            out.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio).map_err(e)?;
            out.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_AAC).map_err(e)?;
            out.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16).map_err(e)?;
            out.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, RATE).map_err(e)?;
            out.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, CHANNELS as u32).map_err(e)?;
            out.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 24_000).map_err(e)?;
            out.SetUINT32(&MF_MT_AAC_PAYLOAD_TYPE, 0).map_err(e)?;
            match sink.AddStream(&out) {
                Ok(a) => {
                    let input = media_type()?;
                    input.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio).map_err(e)?;
                    input.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM).map_err(e)?;
                    input.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16).map_err(e)?;
                    input.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, RATE).map_err(e)?;
                    input.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, CHANNELS as u32).map_err(e)?;
                    input.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, (CHANNELS * 2) as u32).map_err(e)?;
                    input.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, RATE * (CHANNELS as u32) * 2).map_err(e)?;
                    sink.SetInputMediaType(a, &input, None).map_err(|x| format!("the sound: {x}"))?;
                    Some(a)
                }
                Err(x) => {
                    log::warn!("record: no AAC encoder: {x}");
                    None
                }
            }
        } else {
            None
        };
        sink.BeginWriting().map_err(|x| format!("begin: {x}"))?;
        Ok((sink, vs, aus, format))
    }
}

unsafe fn write(sink: &IMFSinkWriter, stream: u32, bytes: &[u8], ts: i64, dur: i64) -> windows::core::Result<()> {
    unsafe {
        let buf = MFCreateMemoryBuffer(bytes.len() as u32)?;
        let mut p: *mut u8 = std::ptr::null_mut();
        buf.Lock(&mut p, None, None)?;
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
        buf.Unlock()?;
        buf.SetCurrentLength(bytes.len() as u32)?;
        let sample = MFCreateSample()?;
        sample.AddBuffer(&buf)?;
        sample.SetSampleTime(ts)?;
        sample.SetSampleDuration(dur)?;
        sink.WriteSample(stream, &sample)
    }
}

/// Where a new recording goes: `Videos\Islet\Recording 2026-12-05 01.52.33.mp4`.
pub fn new_path() -> PathBuf {
    let dir = crate::known::KnownFolder::Videos.path().unwrap_or_else(std::env::temp_dir).join("Islet");
    let t = crate::snip::save::local_time();
    dir.join(format!("Recording {:04}-{:02}-{:02} {:02}.{:02}.{:02}.mp4", t.year, t.month, t.day, t.hour, t.minute, t.second))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame of one colour (BGRA).
    fn plain(w: usize, h: usize, bgr: (u8, u8, u8)) -> Vec<u8> {
        (0..w * h).flat_map(|_| [bgr.0, bgr.1, bgr.2, 255]).collect()
    }

    fn nv12(src: &[u8], w: usize, h: usize, bt709: bool) -> Vec<u8> {
        let mut out = vec![0u8; Format::Nv12 { bt709 }.len(w, h)];
        bgra_to_nv12(src, w, h, &mut out, bt709);
        out
    }

    #[test]
    fn black_white_and_grey_land_on_the_limited_range() {
        for bt709 in [true, false] {
            let (w, h) = (8, 4);
            for (bgr, y) in [((0, 0, 0), 16), ((255, 255, 255), 235), ((128, 128, 128), 126)] {
                let out = nv12(&plain(w, h, bgr), w, h, bt709);
                assert!(out[..w * h].iter().all(|&v| (v as i32 - y).abs() <= 1), "{bgr:?} {bt709}: {}", out[0]);
                // no colour: U and V in the middle
                assert!(out[w * h..].iter().all(|&v| (v as i32 - 128).abs() <= 1), "{bgr:?} {bt709}");
            }
        }
    }

    #[test]
    fn colours_go_to_the_right_side_of_u_and_v() {
        let (w, h) = (4, 2);
        // pure red (BGRA 0, 0, 255): V high, U low; pure blue: U high
        let red = nv12(&plain(w, h, (0, 0, 255)), w, h, true);
        assert!(red[w * h] < 128 && red[w * h + 1] > 200, "{:?}", &red[w * h..]);
        let blue = nv12(&plain(w, h, (255, 0, 0)), w, h, true);
        assert!(blue[w * h] > 200 && blue[w * h + 1] < 128, "{:?}", &blue[w * h..]);
    }

    #[test]
    fn every_row_and_column_is_converted() {
        // a big frame, on all cores: the bottom right pixel is white, all else black
        let (w, h) = (1920, 1080);
        let mut src = plain(w, h, (0, 0, 0));
        let last = (w * h - 1) * 4;
        src[last..last + 3].copy_from_slice(&[255, 255, 255]);
        let out = nv12(&src, w, h, true);
        assert_eq!(out.len(), w * h * 3 / 2);
        assert_eq!(out[w * h - 1], 235);
        assert_eq!(out[w * h - 2], 16);
        assert_eq!(out[0], 16);
    }

    #[test]
    fn frames_go_on_an_even_grid() {
        let f = 10_000_000 / 60;
        assert_eq!(slot(0, f, None), Some(0));
        // a frame taken a little early or late lands in its slot, not at the moment it was taken
        assert_eq!(slot(f - 3_000, f, Some(0)), Some(1));
        assert_eq!(slot(f + 3_000, f, Some(0)), Some(1));
        // a slot already used is not filled twice; a late frame skips ahead and leaves a gap
        assert_eq!(slot(f, f, Some(1)), None);
        assert_eq!(slot(5 * f, f, Some(1)), Some(5));
    }
}
