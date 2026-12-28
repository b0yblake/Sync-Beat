// What the audio threads do with every block. The code that opens the outputs is
// elsewhere, so all of this runs in tests as well.
use crate::{
    cinema::{Split, Stage, ROOM},
    engine::{clean, Controls, Cushion, Fade, Frame, Line, Loudness, Meter, Player, Timeline},
};
use std::sync::{
    atomic::{
        AtomicU32, AtomicU64,
        Ordering::{Acquire, Relaxed},
    },
    Arc,
};

// Hears what Windows plays on the lead and writes it down for everybody else.
pub struct Listener {
    line: Arc<Timeline>,
    split: Option<Split>,
    level: Loudness,
}
impl Listener {
    pub fn new(line: Arc<Timeline>, film: bool, meter: Arc<Meter>) -> Self {
        Self {
            split: film.then(|| Split::new(line.rate)),
            level: Loudness::new(line.rate, meter),
            line,
        }
    }
    // Left and right samples in turn.
    pub fn hear(&mut self, block: &[f32]) {
        let (split, level) = (&mut self.split, &mut self.level);
        self.line.write(block.as_chunks().0.iter().map(|x: &Frame| {
            let x = x.map(clean);
            level.add(if x[0].abs() > x[1].abs() { x[0] } else { x[1] });
            match split {
                Some(split) => split.process(x).map(|y| y / ROOM),
                None => x,
            }
        }));
    }
}

// Everything a copy needs, except the output it goes to.
#[derive(Clone)]
pub struct Feed {
    pub line: Arc<Line>,
    pub knob: Arc<Controls>,
    pub lane: Option<Arc<AtomicU32>>, // film mode: 0 for the left side, 1 for the right
    pub number: u64,                  // of the session
    pub halt: Arc<AtomicU64>,         // sessions up to this number are over
}
enum End {
    Both(Fade, Loudness),
    Side(Arc<AtomicU32>, Stage),
}
pub struct Mixer {
    feed: Feed,
    rate: u32,
    turn: Option<u32>,
    player: Option<Player>,
    cushion: Cushion,
    end: End,
}
impl Mixer {
    pub fn new(feed: Feed, rate: u32, meter: Arc<Meter>) -> Self {
        let end = match &feed.lane {
            Some(lane) => End::Side(lane.clone(), Stage::new(rate, meter, lane.load(Relaxed))),
            None => End::Both(Fade::new(rate), Loudness::new(rate, meter)),
        };
        Self {
            feed,
            rate,
            turn: None,
            player: None,
            cushion: Cushion::default(),
            end,
        }
    }
    pub fn halted(&self) -> bool {
        self.feed.halt.load(Acquire) >= self.feed.number
    }
    // Left and right samples in turn. Every sample is written.
    pub fn fill(&mut self, block: &mut [f32], now_ms: u64, stop: bool) {
        block.fill(0.);
        let turn = self.feed.line.turn();
        if self.turn != Some(turn) {
            self.turn = Some(turn);
            let line = self.feed.line.get();
            self.player = line.map(|l| Player::new(l, self.rate, self.feed.knob.clone()));
        }
        let open = !stop && !self.halted();
        let end = &mut self.end;
        let mut finish = |x: [f32; 2]| match end {
            End::Both(fade, level) => {
                let gain = fade.next(open);
                let y = x.map(|v| v * gain);
                level.add(if y[0].abs() > y[1].abs() { y[0] } else { y[1] });
                y
            }
            End::Side(lane, stage) => [stage.process(x, lane.load(Relaxed), open); 2],
        };
        let n = block.len() / 2;
        match &mut self.player {
            Some(player) => {
                player.render(now_ms as f64 * 1e-3, n, |i, x| {
                    block[2 * i..][..2].copy_from_slice(&finish(x));
                });
                self.cushion.check(&self.feed.knob, now_ms);
            }
            None => {
                for _ in 0..n {
                    finish([0.; 2]);
                }
            }
        }
    }
}
