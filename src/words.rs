// What the window says. One sentence at a time, the most important one.
use crate::desk::{Job, Notice, Row, State, View};
use crate::share::Kind;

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

const BARRED: &str = "Ứng dụng đang phát không cho chia sẻ tiếng. Hãy thử ứng dụng khác.";

// The first thing that keeps one of these devices silent.
fn trouble(rows: &[&Row]) -> Option<Text> {
    let find = |f: &dyn Fn(&Row) -> bool| rows.iter().find(|r| f(r)).map(|r| &r.name);
    if let Some(name) = find(&|r| r.state == State::Away) {
        return Some(bad(format!(
            "{name} đã ngắt kết nối. Sẽ tự phát lại khi kết nối lại."
        )));
    }
    if let Some(name) = find(&|r| r.state == State::Stuck) {
        return Some(bad(format!("Chưa mở được {name}. Đang thử lại…")));
    }
    if let Some(name) = find(&|r| r.muted) {
        return Some(bad(format!("{name} đang tắt tiếng.")));
    }
    find(&|r| r.state == State::Opening).map(|_| plain("Đang kết nối…"))
}
fn ended(v: &View, what: &str) -> Option<Text> {
    let only = |main: &String| format!("Nhạc chỉ còn phát ở {main}.");
    Some(match v.notice? {
        Notice::Stopped if v.job != Job::None => return None,
        Notice::Stopped | Notice::Alone => plain(match &v.main {
            Some(main) => format!("Đã dừng. {}", only(main)),
            None => "Đã dừng.".into(),
        }),
        Notice::Nap => plain(format!("Đã tự dừng vì 30 phút không có {what}.")),
    })
}

pub fn share(v: &View) -> Text {
    let on: Vec<_> = v.rows.iter().filter(|r| r.ticked).collect();
    if v.job == Job::Share {
        return if let Some(text) = trouble(&on) {
            text
        } else if v.barred {
            bad(BARRED)
        } else if v.sound {
            good(format!("Đang phát trên {} thiết bị.", on.len()))
        } else {
            good("Đã sẵn sàng. Hãy mở nhạc trên máy.")
        };
    }
    if !v.ready {
        return plain("Đang tìm thiết bị…");
    }
    if let Some(text) = ended(v, "nhạc") {
        return text;
    }
    match on.len() {
        _ if v.rows.len() < 2 => plain("Kết nối thêm tai nghe hoặc loa Bluetooth."),
        0 => plain("Chọn hai thiết bị."),
        1 => plain("Chọn thêm một thiết bị nữa."),
        _ => plain("Bấm Chia sẻ, rồi mở nhạc như bình thường."),
    }
}

// Second line of a device. True for the one that should stand out.
pub fn place(r: &Row, v: &View) -> (&'static str, bool) {
    match r.state {
        State::Away => ("Đã ngắt kết nối", false),
        State::Stuck => ("Chưa mở được, đang thử lại", false),
        _ if r.ticked && r.muted => ("Đang tắt tiếng", false),
        State::Opening => ("Đang kết nối…", false),
        State::On if v.sound => ("Đang phát", true),
        State::On => ("Đã sẵn sàng", true),
        State::Idle if r.main => ("Windows đang phát ra đây", true),
        State::Idle if r.bluetooth => ("Bluetooth", false),
        State::Idle => match r.kind {
            Kind::Computer => ("Có sẵn trên máy", false),
            Kind::Screen => ("Màn hình", false),
            _ => ("Có dây", false),
        },
    }
}

pub fn film(v: &View) -> Text {
    let [left, center, right] = &v.spots;
    let all: Vec<_> = v.spots.iter().flatten().collect();
    if v.job == Job::Film {
        if let Some(text) = trouble(&all) {
            return text;
        }
        if let (Some(c), Some(main)) = (center.as_ref().filter(|c| !c.main), &v.main) {
            return bad(format!(
                "Windows đang phát ra {main}, không phải {}.",
                c.name
            ));
        }
        if v.barred {
            return bad(BARRED);
        }
        return good(if !v.sound {
            "Đã sẵn sàng. Hãy mở phim."
        } else if v.wide {
            "Rạp đang bật."
        } else {
            "Rạp đang bật. Đoạn này chỉ có tiếng ở giữa."
        });
    }
    if !v.ready {
        return plain("Đang tìm thiết bị…");
    }
    if let Some(text) = ended(v, "tiếng phim") {
        return text;
    }
    if let Some(c) = center.as_ref().filter(|c| c.state == State::Away) {
        plain(format!("Bật {} để dùng làm loa giữa.", c.name))
    } else if !here(center) {
        plain("Bấm vào hình để chọn loa giữa.")
    } else if !here(left) && !here(right) {
        plain("Kết nối thêm loa Bluetooth cho hai bên.")
    } else {
        plain("Bấm Bật Rạp, rồi mở phim như bình thường.")
    }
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
    let film = page == Job::Film;
    let [left, center, right] = v.spots.each_ref().map(here);
    let missing = if film {
        v.rows.is_empty() || center && !left && !right
    } else {
        v.rows.len() < 2
    };
    if v.job == page {
        let name = if film {
            "Tắt Rạp"
        } else {
            "Dừng chia sẻ"
        };
        (Push::Stop, name)
    } else if v.ready && missing {
        (Push::Connect, "Kết nối thiết bị Bluetooth")
    } else {
        (Push::Start, if film { "Bật Rạp" } else { "Chia sẻ" })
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
pub fn timing(r: &Row) -> Option<String> {
    let s = r.sync.filter(|_| r.state == State::On)?;
    let error = format!("{:.1}", f64::from(s.error_us.abs()) / 1000.).replace('.', ",");
    Some(format!(
        "Lệch {error} ms  ·  Bù tốc độ {} ppm  ·  Đệm {} ms  ·  Hụt {}  ·  Căn lại {}",
        s.drift, s.cushion, s.gaps, s.relocks
    ))
}
