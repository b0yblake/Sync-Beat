// What the window says, in two languages. One sentence at a time, the most important one.
// Names can be plural ("AirPods"), so no English sentence begins with "AirPods is".
use crate::desk::{Job, Notice, Row, State, View};
use crate::share::{Kind, NAMELESS, PC_SPEAKER, WIRED};
use serde::{Deserialize, Serialize};
use Lang::{English, Vietnamese};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lang {
    #[default]
    #[serde(rename = "vi")]
    Vietnamese,
    #[serde(rename = "en")]
    English,
}
impl Lang {
    // From the number of the language that Windows itself speaks. English is for all others.
    pub fn of_windows(number: u16) -> Self {
        if number & 0x3ff == 0x2a {
            Vietnamese
        } else {
            English
        }
    }
    pub fn other(self) -> Self {
        match self {
            Vietnamese => English,
            English => Vietnamese,
        }
    }
    pub fn pick(self, vi: &'static str, en: &'static str) -> &'static str {
        match self {
            Vietnamese => vi,
            English => en,
        }
    }
    // In the language itself, so that everybody can find their own.
    pub fn name(self) -> &'static str {
        self.pick("Tiếng Việt", "English")
    }
}
// The same for sentences with a value in them.
macro_rules! both {
    ($lang:expr, $vi:literal, $en:literal) => {
        match $lang {
            Vietnamese => format!($vi),
            English => format!($en),
        }
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Plain,
    Good,
    Bad,
}
type Text = (String, Tone);
fn plain(s: impl Into<String>) -> Text {
    (s.into(), Tone::Plain)
}
fn good(s: impl Into<String>) -> Text {
    (s.into(), Tone::Good)
}
fn bad(s: impl Into<String>) -> Text {
    (s.into(), Tone::Bad)
}

// What a device is called in the window. Those without a name of their own get one here, and
// may have a number behind it.
pub fn name(l: Lang, name: &str) -> String {
    for (mark, vi, en) in [
        (PC_SPEAKER, "Loa của máy", "PC speaker"),
        (WIRED, "Tai nghe cắm dây", "Wired headphones"),
        (NAMELESS, "Thiết bị âm thanh", "Audio device"),
    ] {
        if let Some(number) = name.strip_prefix(mark) {
            return l.pick(vi, en).to_owned() + number;
        }
    }
    name.to_owned()
}

// The first thing that keeps one of these devices silent.
fn trouble(l: Lang, rows: &[&Row]) -> Option<Text> {
    let find = |f: &dyn Fn(&Row) -> bool| rows.iter().find(|r| f(r)).map(|r| &r.name);
    if let Some(name) = find(&|r| r.state == State::Away) {
        return Some(bad(both!(
            l,
            "{name} đã ngắt kết nối. Sẽ tự phát lại khi kết nối lại.",
            "{name} disconnected. Sound will return after reconnecting."
        )));
    }
    if let Some(name) = find(&|r| r.state == State::Stuck) {
        return Some(bad(both!(
            l,
            "Chưa mở được {name}. Đang thử lại…",
            "Can't open {name} yet. Trying again…"
        )));
    }
    if let Some(name) = find(&|r| r.muted) {
        return Some(bad(both!(
            l,
            "{name} đang tắt tiếng.",
            "Sound on {name} is muted."
        )));
    }
    find(&|r| r.state == State::Opening).map(|_| plain(l.pick("Đang kết nối…", "Connecting…")))
}
fn barred(l: Lang) -> Text {
    bad(l.pick(
        "Ứng dụng đang phát không cho chia sẻ tiếng. Hãy thử ứng dụng khác.",
        "The app that is playing does not allow sharing. Try another app.",
    ))
}
fn looking(l: Lang) -> Text {
    plain(l.pick("Đang tìm thiết bị…", "Looking for devices…"))
}
fn ended(v: &View) -> Option<Text> {
    let l = v.lang;
    Some(match v.notice? {
        Notice::Stopped if v.job != Job::None => return None,
        Notice::Stopped | Notice::Alone => plain(match &v.main {
            Some(main) => both!(
                l,
                "Đã dừng. Nhạc chỉ còn phát ở {main}.",
                "Stopped. The sound now plays only on {main}."
            ),
            None => l.pick("Đã dừng.", "Stopped.").into(),
        }),
        Notice::Nap => plain(l.pick(
            "Đã tự dừng vì 30 phút không có tiếng.",
            "Stopped after 30 minutes without sound.",
        )),
    })
}

pub fn share(v: &View) -> Text {
    let l = v.lang;
    let on: Vec<_> = v.rows.iter().filter(|r| r.ticked).collect();
    let count = on.len();
    if v.job == Job::Share {
        return if let Some(text) = trouble(l, &on) {
            text
        } else if v.barred {
            barred(l)
        } else if v.sound {
            good(both!(
                l,
                "Đang phát trên {count} thiết bị.",
                "Playing on {count} devices."
            ))
        } else {
            good(l.pick(
                "Đã sẵn sàng. Hãy mở nhạc trên máy.",
                "Ready. Now play something on your PC.",
            ))
        };
    }
    if !v.ready {
        return looking(l);
    }
    if let Some(text) = ended(v) {
        return text;
    }
    plain(match count {
        _ if v.rows.len() < 2 => l.pick(
            "Kết nối thêm tai nghe hoặc loa Bluetooth.",
            "Connect more Bluetooth headphones or speakers.",
        ),
        0 => l.pick("Chọn hai thiết bị.", "Select two devices."),
        1 => l.pick("Chọn thêm một thiết bị nữa.", "Select one more device."),
        _ => l.pick(
            "Bấm Chia sẻ, rồi mở nhạc như bình thường.",
            "Press Share, then play something as usual.",
        ),
    })
}

// Second line of a device. True for the one that should stand out.
pub fn place(r: &Row, v: &View) -> (&'static str, bool) {
    let l = v.lang;
    match r.state {
        State::Away => (l.pick("Đã ngắt kết nối", "Disconnected"), false),
        State::Stuck => (
            l.pick("Chưa mở được, đang thử lại", "Can't open yet, trying again"),
            false,
        ),
        _ if r.ticked && r.muted => (l.pick("Đang tắt tiếng", "Muted"), false),
        State::Opening => (l.pick("Đang kết nối…", "Connecting…"), false),
        State::On if v.sound => (l.pick("Đang phát", "Playing"), true),
        State::On => (l.pick("Đã sẵn sàng", "Ready"), true),
        State::Idle if r.main => (
            l.pick("Windows đang phát ra đây", "Windows plays here"),
            true,
        ),
        State::Idle if r.bluetooth => ("Bluetooth", false),
        State::Idle => (
            match r.kind {
                Kind::Computer => l.pick("Có sẵn trên máy", "Built in"),
                Kind::Screen => l.pick("Màn hình", "Display"),
                _ => l.pick("Có dây", "Wired"),
            },
            false,
        ),
    }
}

pub fn film(v: &View) -> Text {
    let l = v.lang;
    let [left, center, right] = &v.spots;
    let all: Vec<_> = v.spots.iter().flatten().collect();
    if v.job == Job::Film {
        if let Some(text) = trouble(l, &all) {
            return text;
        }
        if let (Some(c), Some(main)) = (center.as_ref().filter(|c| !c.main), &v.main) {
            let name = &c.name;
            return bad(both!(
                l,
                "Windows đang phát ra {main}, không phải {name}.",
                "Windows is playing on {main}, not on {name}."
            ));
        }
        if v.barred {
            return barred(l);
        }
        return good(if !v.sound {
            l.pick("Đã sẵn sàng. Hãy mở phim.", "Ready. Now play your film.")
        } else if v.wide {
            l.pick("Rạp đang bật.", "Cinema is on.")
        } else {
            l.pick(
                "Rạp đang bật. Đoạn này chỉ có tiếng ở giữa.",
                "Cinema is on. This part only has sound in the center.",
            )
        });
    }
    if !v.ready {
        return looking(l);
    }
    if let Some(text) = ended(v) {
        return text;
    }
    if let Some(c) = center.as_ref().filter(|c| c.state == State::Away) {
        let name = &c.name;
        return plain(both!(
            l,
            "Bật {name} để dùng làm loa giữa.",
            "Switch on {name} to use it in the center."
        ));
    }
    plain(if !here(center) {
        l.pick(
            "Bấm vào hình để chọn loa giữa.",
            "Click the picture to choose the center speaker.",
        )
    } else if !here(left) && !here(right) {
        l.pick(
            "Kết nối thêm loa Bluetooth cho hai bên.",
            "Connect Bluetooth speakers for the two sides.",
        )
    } else {
        l.pick(
            "Bấm Bật Rạp, rồi mở phim như bình thường.",
            "Press Start cinema, then play your film as usual.",
        )
    })
}
fn here(r: &Option<Row>) -> bool {
    r.as_ref().is_some_and(|r| r.state != State::Away)
}

// The same questions for either page.
pub fn say(v: &View, page: Job) -> Text {
    if page == Job::Film {
        film(v)
    } else {
        share(v)
    }
}
pub fn members(v: &View, page: Job) -> Vec<&Row> {
    if page == Job::Film {
        v.spots.iter().flatten().collect()
    } else {
        v.rows.iter().filter(|r| r.ticked).collect()
    }
}
pub fn can(v: &View, page: Job) -> bool {
    let [left, center, right] = &v.spots;
    if page == Job::Film {
        here(center) && (here(left) || here(right))
    } else {
        members(v, page).len() >= 2
    }
}
// What the large button does now. It always does something that helps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Push {
    Connect, // opens the Bluetooth settings of Windows
    Start,
    Stop,
}
pub fn push(v: &View, page: Job) -> (Push, &'static str) {
    let l = v.lang;
    let film = page == Job::Film;
    let [left, center, right] = v.spots.each_ref().map(here);
    let missing = if film {
        v.rows.is_empty() || center && !left && !right
    } else {
        v.rows.len() < 2
    };
    if v.job == page {
        let name = if film {
            l.pick("Tắt Rạp", "Stop cinema")
        } else {
            l.pick("Dừng chia sẻ", "Stop sharing")
        };
        (Push::Stop, name)
    } else if v.ready && missing {
        let name = l.pick("Kết nối thiết bị Bluetooth", "Connect a Bluetooth device");
        (Push::Connect, name)
    } else {
        let name = if film {
            l.pick("Bật Rạp", "Start cinema")
        } else {
            l.pick("Chia sẻ", "Share")
        };
        (Push::Start, name)
    }
}
// Devices to unmute, when that is what the window complains about.
pub fn silent(v: &View, page: Job) -> Vec<String> {
    let all = members(v, page);
    let worse = |r: &&Row| matches!(r.state, State::Away | State::Stuck);
    if v.job != page || all.iter().any(worse) {
        return Vec::new();
    }
    let muted = all.iter().filter(|r| r.muted);
    muted.map(|r| r.key.clone()).collect()
}
// How well a copy keeps up with the others.
pub fn timing(l: Lang, r: &Row) -> Option<String> {
    let s = r.sync.filter(|_| r.state == State::On)?;
    let error = format!("{:.1}", f64::from(s.error_us.abs()) / 1000.);
    Some(match l {
        Vietnamese => format!(
            "Lệch {} ms  ·  Bù tốc độ {} ppm  ·  Đệm {} ms  ·  Hụt {}  ·  Căn lại {}",
            error.replace('.', ","),
            s.drift,
            s.cushion,
            s.gaps,
            s.relocks
        ),
        English => format!(
            "Off by {error} ms  ·  Speed {} ppm  ·  Buffer {} ms  ·  Gaps {}  ·  Resyncs {}",
            s.drift, s.cushion, s.gaps, s.relocks
        ),
    })
}
