//! The phone's own encoders and decoders, through the NDK (docs/SHELL.md "Recording and playing"): AAC-LC in an MP4
//! (`.m4a`) and AMR-WB in a 3GPP file (`.3gp`), made with `AMediaCodec` (the `ndk` crate) and `AMediaMuxer`; and
//! any file the phone can read (AMR-WB, HE-AAC from another app) decoded with `AMediaExtractor` and `AMediaCodec`,
//! for what `plenty-audio` (symphonia) can't. No GPL-compatible Rust AAC or AMR-WB encoder exists. The muxer and
//! extractor have no safe wrapper in the `ndk` crate: their few calls are the reviewed ones below.
//!
//! ```
//! use plenty_shell::codec::{Container, MIME_AAC, MIME_AMR_WB};
//! assert_eq!(Container::Mp4.code(), 0);
//! assert_eq!(Container::ThreeGpp.code(), 2);
//! assert_eq!((MIME_AAC, MIME_AMR_WB), ("audio/mp4a-latm", "audio/amr-wb"));
//! ```

/// AAC's type.
pub const MIME_AAC: &str = "audio/mp4a-latm";
/// AMR-WB's type.
pub const MIME_AMR_WB: &str = "audio/amr-wb";
/// AAC-LC (`MediaCodecInfo.CodecProfileLevel.AACObjectLC`).
pub const AAC_LC: i32 = 2;

/// The file the encoded sound goes in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Container {
    /// MP4 (`.m4a`).
    Mp4,
    /// 3GPP (`.3gp`).
    ThreeGpp,
}

impl Container {
    /// The NDK's number for it (`AMEDIAMUXER_OUTPUT_FORMAT_*`).
    pub fn code(self) -> u32 {
        match self {
            Container::Mp4 => 0,
            Container::ThreeGpp => 2,
        }
    }
}

/// Samples an encoder takes at a time: AMR is made in whole 20 ms frames, which some phones insist on.
pub fn frame_samples(mime: &str, rate: u32, channels: u16) -> usize {
    if mime == MIME_AMR_WB {
        (rate / 50) as usize * usize::from(channels)
    } else {
        0
    }
}

#[cfg(target_os = "android")]
mod android {
    use std::fs::File;
    use std::os::fd::AsRawFd;
    use std::path::Path;
    use std::ptr::NonNull;
    use std::time::Duration;

    use ndk::media::media_codec::{
        DequeuedInputBufferResult, DequeuedOutputBufferInfoResult, MediaCodec, MediaCodecDirection,
    };
    use ndk::media::media_format::MediaFormat;
    use ndk_sys as ffi;
    use plenty_audio::{AudioError, SoundWriter};

    use super::{frame_samples, Container, AAC_LC, MIME_AAC};

    const WAIT: Duration = Duration::from_millis(10);
    const EOS: u32 = 4;
    const CONFIG: u32 = 2;

    /// The phone's encoder writing into an MP4 or 3GPP file.
    pub struct PlatformWriter {
        codec: MediaCodec,
        muxer: NonNull<ffi::AMediaMuxer>,
        _file: File,
        track: Option<usize>,
        started: bool,
        rate: u32,
        channels: u16,
        fed: u64,
        frame: usize,
        held: Vec<i16>,
        bytes: u64,
    }

    // SAFETY (reviewed, docs/SHELL.md "Codecs"): the muxer pointer is owned by this writer alone and only used from
    // whichever one thread holds it; the NDK's muxer isn't tied to the thread that made it.
    #[allow(unsafe_code)]
    unsafe impl Send for PlatformWriter {}

    impl PlatformWriter {
        /// Starts a file at `path`: `mime` ([`MIME_AAC`] or [`super::MIME_AMR_WB`]) at `rate` with `channels`
        /// and `bitrate`.
        pub fn create(
            path: &Path,
            container: Container,
            mime: &str,
            rate: u32,
            channels: u16,
            bitrate: u32,
        ) -> Result<PlatformWriter, AudioError> {
            let file = File::create(path)?;
            let mut f = MediaFormat::new();
            f.set_str("mime", mime);
            f.set_i32("sample-rate", rate as i32);
            f.set_i32("channel-count", i32::from(channels));
            f.set_i32("bitrate", bitrate as i32);
            f.set_i32("max-input-size", 64 * 1024);
            if mime == MIME_AAC {
                f.set_i32("aac-profile", AAC_LC);
            }
            let codec = MediaCodec::from_encoder_type(mime).ok_or(AudioError::Unsupported)?;
            codec
                .configure(&f, None, MediaCodecDirection::Encoder)
                .map_err(|_| AudioError::Unsupported)?;
            codec.start().map_err(|_| AudioError::Encoder)?;
            // SAFETY (reviewed, docs/SHELL.md "Codecs"): the file descriptor is open for writing and outlives the
            // muxer (kept in the writer); a null answer is refused.
            #[allow(unsafe_code)]
            let raw = unsafe {
                ffi::AMediaMuxer_new(file.as_raw_fd(), ffi::OutputFormat(container.code()))
            };
            let muxer = NonNull::new(raw).ok_or(AudioError::Encoder)?;
            Ok(PlatformWriter {
                codec,
                muxer,
                _file: file,
                track: None,
                started: false,
                rate,
                channels,
                fed: 0,
                frame: frame_samples(mime, rate, channels),
                held: Vec::new(),
                bytes: 0,
            })
        }

        fn feed(&mut self, pcm: &[i16], end: bool) -> Result<(), AudioError> {
            let mut at = 0;
            loop {
                if at >= pcm.len() && !end {
                    break;
                }
                match self
                    .codec
                    .dequeue_input_buffer(WAIT)
                    .map_err(|_| AudioError::Encoder)?
                {
                    DequeuedInputBufferResult::Buffer(mut buf) => {
                        let room = buf.buffer_mut().len() / 2;
                        let n = (pcm.len() - at).min(room);
                        let n = n - n % usize::from(self.channels).max(1);
                        {
                            let dst = buf.buffer_mut();
                            for (pair, s) in dst
                                .as_chunks_mut::<2>()
                                .0
                                .iter_mut()
                                .zip(pcm.iter().skip(at).take(n))
                            {
                                for (slot, byte) in pair.iter_mut().zip(s.to_le_bytes()) {
                                    slot.write(byte);
                                }
                            }
                        }
                        let time = self.fed * 1_000_000 / u64::from(self.rate.max(1));
                        at += n;
                        self.fed += (n / usize::from(self.channels).max(1)) as u64;
                        let last = end && at >= pcm.len();
                        self.codec
                            .queue_input_buffer(buf, 0, n * 2, time, if last { EOS } else { 0 })
                            .map_err(|_| AudioError::Encoder)?;
                        if last {
                            break;
                        }
                    }
                    DequeuedInputBufferResult::TryAgainLater => {}
                }
                self.drain(false)?;
            }
            self.drain(end)
        }

        fn drain(&mut self, to_end: bool) -> Result<(), AudioError> {
            let mut idle = 0;
            loop {
                match self
                    .codec
                    .dequeue_output_buffer(WAIT)
                    .map_err(|_| AudioError::Encoder)?
                {
                    DequeuedOutputBufferInfoResult::TryAgainLater => {
                        if !to_end {
                            return Ok(());
                        }
                        idle += 1;
                        if idle > 500 {
                            return Err(AudioError::Encoder);
                        }
                    }
                    DequeuedOutputBufferInfoResult::OutputFormatChanged => {
                        let fmt = self.codec.output_format();
                        // SAFETY (reviewed, docs/SHELL.md "Codecs"): the muxer is live and the format is the codec's
                        // own, valid for the call.
                        #[allow(unsafe_code)]
                        let t =
                            unsafe { ffi::AMediaMuxer_addTrack(self.muxer.as_ptr(), fmt.as_ptr()) };
                        if t < 0 {
                            return Err(AudioError::Encoder);
                        }
                        self.track = Some(t as usize);
                        // SAFETY (reviewed): the muxer is live and has its one track.
                        #[allow(unsafe_code)]
                        let st = unsafe { ffi::AMediaMuxer_start(self.muxer.as_ptr()) };
                        if st.0 != 0 {
                            return Err(AudioError::Encoder);
                        }
                        self.started = true;
                    }
                    DequeuedOutputBufferInfoResult::OutputBuffersChanged => {}
                    DequeuedOutputBufferInfoResult::Buffer(out) => {
                        let info = *out.info();
                        let flags = info.flags();
                        if let (Some(track), true, false) =
                            (self.track, info.size() > 0, flags & CONFIG != 0)
                        {
                            let data = out.buffer();
                            let raw = ffi::AMediaCodecBufferInfo {
                                offset: 0,
                                size: data.len() as i32,
                                presentationTimeUs: info.presentation_time_us(),
                                flags,
                            };
                            // SAFETY (reviewed, docs/SHELL.md "Codecs"): the muxer is started with this track, and
                            // `data` is the codec's output buffer of exactly `size` bytes, valid until released below.
                            #[allow(unsafe_code)]
                            let st = unsafe {
                                ffi::AMediaMuxer_writeSampleData(
                                    self.muxer.as_ptr(),
                                    track,
                                    data.as_ptr(),
                                    &raw,
                                )
                            };
                            if st.0 != 0 {
                                return Err(AudioError::Encoder);
                            }
                            self.bytes += data.len() as u64;
                        }
                        self.codec
                            .release_output_buffer(out, false)
                            .map_err(|_| AudioError::Encoder)?;
                        if flags & EOS != 0 {
                            return Ok(());
                        }
                    }
                }
            }
        }
    }

    impl SoundWriter for PlatformWriter {
        fn write(&mut self, pcm: &[i16]) -> Result<(), AudioError> {
            if self.frame == 0 {
                return self.feed(pcm, false);
            }
            self.held.extend_from_slice(pcm);
            let whole = self.held.len() - self.held.len() % self.frame;
            let rest = self.held.split_off(whole);
            let take = std::mem::replace(&mut self.held, rest);
            self.feed(&take, false)
        }

        fn finish(mut self: Box<Self>) -> Result<(), AudioError> {
            let mut last = std::mem::take(&mut self.held);
            if self.frame > 0 && !last.is_empty() {
                last.resize(self.frame, 0);
            }
            self.feed(&last, true)?;
            let _ = self.codec.stop();
            if self.started {
                // SAFETY (reviewed, docs/SHELL.md "Codecs"): the muxer was started; stopped once.
                #[allow(unsafe_code)]
                unsafe {
                    ffi::AMediaMuxer_stop(self.muxer.as_ptr());
                }
                self.started = false;
            }
            Ok(())
        }

        fn bytes(&self) -> u64 {
            self.bytes
        }
    }

    impl Drop for PlatformWriter {
        fn drop(&mut self) {
            // SAFETY (reviewed, docs/SHELL.md "Codecs"): the muxer is owned here; stopped if it was started (the
            // app closing mid-recording), then deleted once.
            #[allow(unsafe_code)]
            unsafe {
                if self.started {
                    ffi::AMediaMuxer_stop(self.muxer.as_ptr());
                }
                ffi::AMediaMuxer_delete(self.muxer.as_ptr());
            }
        }
    }

    /// Decodes a file with the phone's own decoder: `each` gets the samples (16-bit, interleaved), the rate and the
    /// channels, and returns false to stop. Errors when the phone can't read it.
    pub fn decode(
        path: &Path,
        mut each: impl FnMut(&[i16], u32, u16) -> bool,
    ) -> Result<(), AudioError> {
        let file = File::open(path)?;
        let len = file.metadata()?.len() as i64;
        // SAFETY (reviewed, docs/SHELL.md "Codecs"): the extractor is made, used and deleted here, with a file that
        // outlives it.
        #[allow(unsafe_code)]
        let ex = NonNull::new(unsafe { ffi::AMediaExtractor_new() }).ok_or(AudioError::NotSound)?;
        let guard = Extractor(ex);
        #[allow(unsafe_code)]
        let st =
            unsafe { ffi::AMediaExtractor_setDataSourceFd(ex.as_ptr(), file.as_raw_fd(), 0, len) };
        if st.0 != 0 {
            return Err(AudioError::NotSound);
        }
        #[allow(unsafe_code)]
        let tracks = unsafe { ffi::AMediaExtractor_getTrackCount(ex.as_ptr()) };
        let mut chosen = None;
        for i in 0..tracks {
            #[allow(unsafe_code)]
            let raw = unsafe { ffi::AMediaExtractor_getTrackFormat(ex.as_ptr(), i) };
            let Some(raw) = NonNull::new(raw) else {
                continue;
            };
            // SAFETY (reviewed): a new format the extractor hands over; the MediaFormat owns and deletes it.
            #[allow(unsafe_code)]
            let mut fmt = unsafe { MediaFormat::from_ptr(raw) };
            if fmt.str("mime").is_some_and(|m| m.starts_with("audio/")) {
                chosen = Some((i, fmt));
                break;
            }
        }
        let (track, mut fmt) = chosen.ok_or(AudioError::NotSound)?;
        let mime = fmt.str("mime").unwrap_or_default().to_string();
        let mut rate = fmt.i32("sample-rate").unwrap_or(0).max(0) as u32;
        let mut channels = fmt.i32("channel-count").unwrap_or(1).clamp(1, 8) as u16;
        #[allow(unsafe_code)]
        unsafe {
            ffi::AMediaExtractor_selectTrack(ex.as_ptr(), track);
        }
        let codec = MediaCodec::from_decoder_type(&mime).ok_or(AudioError::NotSound)?;
        codec
            .configure(&fmt, None, MediaCodecDirection::Decoder)
            .map_err(|_| AudioError::NotSound)?;
        codec.start().map_err(|_| AudioError::NotSound)?;
        let mut input_done = false;
        let mut idle = 0;
        let mut pcm: Vec<i16> = Vec::new();
        loop {
            if idle > 1000 {
                return Err(AudioError::NotSound);
            }
            if !input_done {
                if let Ok(DequeuedInputBufferResult::Buffer(mut buf)) =
                    codec.dequeue_input_buffer(WAIT)
                {
                    let dst = buf.buffer_mut();
                    // SAFETY (reviewed): `dst` is the codec's input buffer of `dst.len()` bytes, written by the
                    // extractor up to that length.
                    #[allow(unsafe_code)]
                    let n = unsafe {
                        ffi::AMediaExtractor_readSampleData(
                            ex.as_ptr(),
                            dst.as_mut_ptr().cast(),
                            dst.len(),
                        )
                    };
                    if n < 0 {
                        codec
                            .queue_input_buffer(buf, 0, 0, 0, EOS)
                            .map_err(|_| AudioError::NotSound)?;
                        input_done = true;
                    } else {
                        #[allow(unsafe_code)]
                        let t = unsafe { ffi::AMediaExtractor_getSampleTime(ex.as_ptr()) };
                        codec
                            .queue_input_buffer(buf, 0, n as usize, t.max(0) as u64, 0)
                            .map_err(|_| AudioError::NotSound)?;
                        #[allow(unsafe_code)]
                        unsafe {
                            ffi::AMediaExtractor_advance(ex.as_ptr());
                        }
                    }
                }
            }
            match codec
                .dequeue_output_buffer(WAIT)
                .map_err(|_| AudioError::NotSound)?
            {
                DequeuedOutputBufferInfoResult::TryAgainLater => idle += 1,
                DequeuedOutputBufferInfoResult::OutputFormatChanged => {
                    idle = 0;
                    let f = codec.output_format();
                    rate = f.i32("sample-rate").unwrap_or(rate as i32).max(0) as u32;
                    channels = f
                        .i32("channel-count")
                        .unwrap_or(i32::from(channels))
                        .clamp(1, 8) as u16;
                }
                DequeuedOutputBufferInfoResult::OutputBuffersChanged => idle = 0,
                DequeuedOutputBufferInfoResult::Buffer(out) => {
                    idle = 0;
                    let flags = out.info().flags();
                    let data = out.buffer();
                    pcm.clear();
                    pcm.extend(
                        data.as_chunks::<2>()
                            .0
                            .iter()
                            .map(|b| i16::from_le_bytes(*b)),
                    );
                    let whole = pcm.len() - pcm.len() % usize::from(channels);
                    let more = whole == 0 || each(pcm.get(..whole).unwrap_or(&[]), rate, channels);
                    codec
                        .release_output_buffer(out, false)
                        .map_err(|_| AudioError::NotSound)?;
                    if !more || flags & EOS != 0 {
                        let _ = codec.stop();
                        drop(guard);
                        return Ok(());
                    }
                }
            }
        }
    }

    struct Extractor(NonNull<ffi::AMediaExtractor>);

    impl Drop for Extractor {
        fn drop(&mut self) {
            // SAFETY (reviewed, docs/SHELL.md "Codecs"): made in `decode`, deleted once here.
            #[allow(unsafe_code)]
            unsafe {
                ffi::AMediaExtractor_delete(self.0.as_ptr());
            }
        }
    }
}

#[cfg(target_os = "android")]
pub use android::{decode, PlatformWriter};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amr_goes_in_whole_frames() {
        assert_eq!(frame_samples(MIME_AMR_WB, 16_000, 1), 320);
        assert_eq!(frame_samples(MIME_AAC, 44_100, 2), 0);
    }
}
