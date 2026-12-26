// This is the only non-microphone capture path. Never fall back to endpoint loopback.
use std::sync::{
    atomic::Ordering::{Acquire, Relaxed},
    Arc,
};
use syncbeat::{
    engine::Timeline,
    ingress::Ingress,
    safety::{self, Gate},
};
use wasapi::{AudioClient, Direction, SampleType, StreamMode, WaveFormat};
pub fn capture(
    pid: u32,
    line: &Arc<Timeline>,
    g: &Arc<Gate>,
) -> Result<(), Box<dyn std::error::Error>> {
    let _com = crate::endpoint::Apartment::enter()?;
    let mut client = AudioClient::new_application_loopback_client(pid, true)?;
    let fmt = WaveFormat::new(32, 32, SampleType::Float, 48000, 2, None);
    let mode = StreamMode::EventsShared {
        autoconvert: true,
        buffer_duration_hns: 0,
    };
    client.initialize_client(&fmt, Direction::Capture, mode, None)?;
    let ready = client.set_get_eventhandle()?;
    let rx = client.get_audiocaptureclient()?;
    let mut raw = vec![0u8; 4800 * 8];
    let mut pcm = vec![0f32; 4800 * 2];
    let mut first = true;
    let mut checks = Ingress::new(48000);
    if line.stop.load(Acquire) || g.stop.load(Acquire) || g.fault.load(Acquire) != 0 {
        return Ok(());
    }
    client.start_stream()?;
    while !line.stop.load(Relaxed) && !g.stop.load(Relaxed) && g.fault.load(Acquire) == 0 {
        ready.wait_for_event(1200)?;
        while let Some(n) = rx.get_next_packet_size()?.filter(|v| *v > 0) {
            if n > 4800 {
                g.trip(safety::FORMAT);
                return Err("buffer size".into());
            }
            let (count, info) = rx.read_from_device(&mut raw)?;
            if count != n || info.flags.timestamp_error || (!first && info.flags.data_discontinuity)
            {
                g.trip(safety::GAP);
                return Err("capture discontinuity".into());
            }
            first = false;
            let data = &mut pcm[..count as usize * 2];
            for (sample, bytes) in data.iter_mut().zip(raw.chunks_exact(4)) {
                *sample = f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
            }
            if checks.push(line, g, 2, data).is_err() || line.stop.load(Relaxed) {
                return Ok(());
            }
        }
    }
    client.stop_stream()?;
    Ok(())
}
