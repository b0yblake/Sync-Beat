use crate::{
    engine::{valid_rate, Timeline},
    ingress::Ingress,
    safety::{self, Gate},
};
use std::{fs::File, path::Path, sync::atomic::Ordering::Relaxed, thread::sleep, time::Duration};
use std::{
    io::Seek,
    path::PathBuf,
    sync::{
        atomic::{
            AtomicBool,
            Ordering::{AcqRel, Release},
        },
        Arc,
    },
};
use symphonia::core::{
    audio::SampleBuffer, codecs::Decoder, errors::Error, formats::FormatReader,
    io::MediaSourceStream, probe::Hint,
};

// A longer unreadable end of a file is an error, not a song that finished early.
const LOST_TAIL_SECS: u64 = 10;

// Ingress refuses PCM after a fault, which has a reason, or after Stop, which is no error.
fn refused(gate: &Gate) -> Result<(), String> {
    gate.reason().map_or(Ok(()), |why| Err(why.into()))
}

pub struct Selection {
    file: File,
    path: PathBuf,
    playing: Arc<AtomicBool>,
}
struct ReaderLease(Arc<AtomicBool>);
impl Drop for ReaderLease {
    fn drop(&mut self) {
        self.0.store(false, Release);
    }
}

pub struct Song {
    decoder: Box<dyn Decoder>,
    demux: Box<dyn FormatReader>,
    track: u32,
    pub rate: u32,
    _lease: ReaderLease,
}
impl Selection {
    pub fn open(path: &Path) -> Result<Self, String> {
        let mut opts = File::options();
        opts.read(true);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            // Keep the same file object throughout decoding. Refuse concurrent writes/deletes.
            opts.share_mode(1);
        }
        let file = opts.open(path).map_err(|e| e.to_string())?;
        if !file.metadata().map_err(|e| e.to_string())?.is_file() {
            return Err("Cần chọn tệp âm thanh thông thường.".into());
        }

        Ok(Self {
            file,
            path: path.to_owned(),
            playing: Arc::default(),
        })
    }
    pub fn path(&self) -> &Path {
        &self.path
    }
}
impl Song {
    pub fn open(path: &Path) -> Result<Self, String> {
        Self::from_selection(&Selection::open(path)?)
    }
    pub fn from_selection(selection: &Selection) -> Result<Self, String> {
        // Duplicated handles share the cursor. Never rewind a still-running decoder.
        if selection.playing.swap(true, AcqRel) {
            return Err("Tệp đã có một bộ giải mã đang chạy.".into());
        }
        let lease = ReaderLease(selection.playing.clone());
        let mut file = selection.file.try_clone().map_err(|e| e.to_string())?;
        file.rewind().map_err(|e| e.to_string())?;
        let path = selection.path();
        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|x| x.to_str()) {
            hint.with_extension(ext);
        }
        let stream = MediaSourceStream::new(Box::new(file), Default::default());
        let demux = symphonia::default::get_probe()
            .format(&hint, stream, &Default::default(), &Default::default())
            .map_err(|e| e.to_string())?
            .format;
        for t in demux.tracks() {
            if let Some(rate) = t.codec_params.sample_rate.filter(|r| valid_rate(*r)) {
                if let Ok(decoder) =
                    symphonia::default::get_codecs().make(&t.codec_params, &Default::default())
                {
                    let track = t.id;
                    return Ok(Self {
                        _lease: lease,
                        decoder,
                        demux,
                        track,
                        rate,
                    });
                }
            }
        }
        Err("Không tìm thấy luồng nhạc phù hợp.".into())
    }
    pub fn feed(self, line: &Timeline) -> Result<(), String> {
        self.feed_checked(line, &Gate::new(Default::default(), safety::SESSION_SECS))
    }
    pub fn feed_checked(mut self, line: &Timeline, gate: &Gate) -> Result<(), String> {
        let mut ingress = Ingress::new(self.rate);
        let mut layout = None;
        let mut lost = 0;
        let mut buf: Option<SampleBuffer<f32>> = None;
        while !line.stop.load(Relaxed) {
            if line.head() as f64 / self.rate as f64 > line.elapsed().max(0.) + 0.32 {
                sleep(Duration::from_millis(12));
                continue;
            }
            let packet = match self.demux.next_packet() {
                Ok(p) => p,
                Err(Error::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
                Err(e) => return Err(e.to_string()),
            };
            if packet.track_id() != self.track {
                continue;
            }
            if packet.data.len() > 8 * 1024 * 1024 {
                gate.trip(safety::FORMAT);
                return Err("Gói âm thanh quá lớn.".into());
            }
            let audio = match self.decoder.decode(&packet) {
                Ok(audio) => audio,
                // Symphonia: discard an undecodable packet and continue with the next one.
                // It also refuses some valid silent MP3 frames, so long runs are normal.
                Err(Error::DecodeError(_) | Error::IoError(_)) => {
                    lost = packet.dur().saturating_add(lost);
                    continue;
                }
                Err(e) => return Err(e.to_string()),
            };
            lost = 0;
            let spec = *audio.spec();
            let ch = spec.channels.count();
            if spec.rate != self.rate
                || !(1..=8).contains(&ch)
                || layout.is_some_and(|old| old != spec.channels)
                || audio.capacity() > 262144
                || audio.frames() > audio.capacity()
            {
                gate.trip(safety::FORMAT);
                return Err("Tệp đổi định dạng giữa bài hoặc quá 8 kênh.".into());
            }
            layout = Some(spec.channels);
            if buf
                .as_ref()
                .is_none_or(|b| b.capacity() < audio.capacity() * ch)
            {
                buf = Some(SampleBuffer::new(audio.capacity() as u64, spec));
            }
            let b = buf.as_mut().unwrap();
            b.copy_interleaved_ref(audio);
            for part in b.samples().chunks(ch * 2048) {
                while line.head() as f64 / self.rate as f64 > line.elapsed().max(0.) + 0.4 {
                    if line.stop.load(Relaxed) {
                        return Ok(());
                    }
                    sleep(Duration::from_millis(10));
                }
                if ingress.push(line, gate, ch, part).is_err() {
                    return refused(gate);
                }
            }
        }
        if line.stop.load(Relaxed) || gate.stop.load(Relaxed) {
            return Ok(());
        }
        if lost > LOST_TAIL_SECS * u64::from(self.rate) {
            return Err("Phần cuối tệp không giải mã được.".into());
        }
        if ingress.finish(line, gate).is_err() {
            return refused(gate);
        }
        if line.head() == 0 && !line.stop.load(Relaxed) {
            return Err("Tệp không có dữ liệu âm thanh.".into());
        }
        line.write(std::iter::repeat_n([0.; 2], 512));
        line.finished.store(true, Relaxed);
        Ok(())
    }
}
