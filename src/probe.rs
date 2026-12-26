// Two short frequency sweeps per endpoint. The microphone clock has an unknown
// constant offset, so only differences between measured peaks are meaningful.
pub const SLOT: f64 = 2.0;
pub const LEAD: f64 = 0.55;
pub const PERIOD: f64 = 0.95;
pub const LEN: f64 = 0.045;
pub fn pulse(t: f64) -> f32 {
    if !(0.0..LEN).contains(&t) {
        return 0.;
    }
    let a = std::f64::consts::PI;
    ((2. * a * t * (650. + 1050. * t / LEN)).sin() * (a * t / LEN).sin().powi(2)) as f32
}
pub fn tone(time: f64, index: usize) -> f32 {
    let t = time - LEAD - index as f64 * SLOT;
    0.10 * (pulse(t) + pulse(t - PERIOD))
}
fn peak(samples: &[f32], rate: u32, start: f64) -> Option<f64> {
    let step = (rate / 12000).max(1) as usize;
    let hz = rate as f64;
    let template: Vec<_> = (0..(LEN * hz) as usize)
        .step_by(step)
        .map(|i| pulse(i as f64 / hz))
        .collect();
    let energy = template.iter().map(|x| x * x).sum::<f32>();
    let mut best = (0f32, 0usize);
    let mut power = 0.;
    for i in ((hz * (start - 0.18)) as usize..(hz * (start + 0.78)) as usize).step_by(step) {
        if i + template.len() * step > samples.len() {
            break;
        }
        let (mut dot, mut norm) = (0., 0.);
        for (j, x) in template.iter().enumerate() {
            let y = samples[i + j * step];
            dot += x * y;
            norm += y * y;
        }
        if norm < template.len() as f32 * 1e-9 {
            continue;
        }
        let score = dot.abs() / (norm * energy).sqrt();
        if score > best.0 {
            best = (score, i);
            power = norm;
        }
    }
    if best.0 < 0.32 || power < template.len() as f32 * 1e-8 {
        return None;
    }
    Some(1000. * (best.1 as f64 / hz - start))
}
pub fn measure(x: &[f32], rate: u32, count: usize, origin: f64) -> Result<Vec<u32>, String> {
    let mut lags = Vec::new();
    for idx in 0..count {
        let t = LEAD + idx as f64 * SLOT - origin;
        let get = |a| {
            peak(x, rate, a).ok_or_else(|| {
                format!(
                    "Tín hiệu yếu ở thiết bị {}. Đặt sát mic và thử lại.",
                    idx + 1
                )
            })
        };
        let a = get(t)?;
        let b = get(t + PERIOD)?;
        if (a - b).abs() > 18. {
            return Err(format!(
                "Hai lần đo thiết bị {} lệch quá 18 ms. Hãy đo lại.",
                idx + 1
            ));
        }
        lags.push((a + b) * 0.5);
    }
    let max = lags.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    lags.into_iter()
        .map(|ms| {
            let delta = (max - ms).round() as u32;
            if delta > crate::engine::MAX_DELAY {
                Err("Độ lệch vượt giới hạn bù.".into())
            } else {
                Ok(delta)
            }
        })
        .collect()
}

// Estimated loopback latency consumes part of the positive delay budget.
// The second component is the portion that would require advancing audio.
pub fn mirror_delay(measured_ms: u32, buffer_ms: u32) -> (u32, u32) {
    (
        measured_ms.saturating_sub(buffer_ms),
        buffer_ms.saturating_sub(measured_ms),
    )
}
