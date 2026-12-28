// Which rows the window has, which of them are checked, and who leads.
mod pretend;
use pretend::*;
use std::collections::BTreeSet;
use syncbeat::share::*;

fn names(list: &[Device]) -> Vec<&str> {
    list.iter().map(|d| d.name.as_str()).collect()
}
fn set(keys: &[&str]) -> BTreeSet<String> {
    keys.iter().map(|k| k.to_string()).collect()
}
#[test]
fn a_headset_is_one_row_with_its_good_output() {
    let mut all = vec![laptop()];
    all.extend(bose());
    all.extend(sony());
    let list = devices(&all);
    assert_eq!(
        names(&list),
        ["Bose QuietComfort", "WH-1000XM4", "Loa của máy"]
    );
    assert_eq!(list[0].id, "bose");
    assert_eq!(list[1].id, "sony");
    assert!(list[0].owns("bose-call") && list[1].owns("sony-call"));
    assert!(list[..2]
        .iter()
        .all(|d| d.bluetooth && d.kind == Kind::Headphones));
    assert_eq!(list[2].kind, Kind::Computer);
    assert!(!list[2].bluetooth);

    // While it connects, only the output for calls is there. Same row, same name.
    let list = devices(&bose()[..1]);
    assert_eq!(names(&list), ["Bose QuietComfort"]);
    assert_eq!(
        (list[0].id.as_str(), list[0].key.as_str()),
        ("bose-call", "{b0}")
    );
    // One output for both uses, as newer drivers have it.
    let one = output("x", "{x}", "Buds", "Headset", "BTHENUM", 5);
    assert_eq!(devices(&[one])[0].id, "x");
}
#[test]
fn names_that_people_know() {
    let mut two = output("u2", "{u2}", "2- USB Audio Device", "Speakers", "USB", 1);
    let list = devices(&[
        output(
            "tv",
            COMPUTER,
            "Intel(R) Display Audio",
            "LG TV",
            "INTELAUDIO",
            9,
        ),
        output(
            "jack",
            COMPUTER,
            "Realtek(R) Audio",
            "Headphones",
            "HDAUDIO",
            3,
        ),
        output(
            "cable",
            COMPUTER,
            "VB-Audio Virtual Cable",
            "CABLE Input",
            "ROOT",
            1,
        ),
        two.clone(),
        output("u1", "{u1}", "USB Audio Device", "Speakers", "USB", 1),
        laptop(),
        speaker("f1", "JBL Flip 5"),
        speaker("f2", "JBL Flip 5"),
        speaker("nameless", ""),
    ]);
    assert_eq!(
        names(&list),
        [
            "JBL Flip 5",
            "JBL Flip 5 (2)",
            "Thiết bị âm thanh",
            "Tai nghe cắm dây",
            "Loa của máy",
            "CABLE Input (VB-Audio Virtual Cable)",
            "USB Audio Device",
            "USB Audio Device (2)",
            "LG TV",
        ]
    );
    assert_eq!(list[0].kind, Kind::Speaker, "Windows says headphones");
    assert_eq!(list[8].kind, Kind::Screen);
    two.form = 5;
    assert_eq!(devices(&[two])[0].kind, Kind::Headphones);
    assert!(devices(&[]).is_empty());
}

fn picked(c: &Choice, list: &[Device], main: Option<&str>) -> Vec<String> {
    c.picked(list, main)
}
#[test]
fn check_marks_appear_by_themselves() {
    let mut all = vec![laptop()];
    let mut c = Choice::default();
    let step = |c: &mut Choice, all: &[Output], main: &str| {
        let list = devices(all);
        let main = owner(&list, main).map(|d| d.key.clone());
        c.meet(&list, main.as_deref());
        picked(c, &list, main.as_deref())
    };
    // Headphones are switched on one after the other, Windows moves to the new one.
    assert_eq!(step(&mut c, &all, "pc"), ["pc"]);
    all.extend(bose());
    assert_eq!(step(&mut c, &all, "bose"), ["{b0}"]);
    all.extend(sony());
    assert_eq!(step(&mut c, &all, "sony"), ["{b0}", "{50}"]);
    // A third one joins as soon as Windows plays to it, nobody loses a mark.
    all.push(speaker("go", "JBL Go 4"));
    assert_eq!(step(&mut c, &all, "sony"), ["{b0}", "{50}"]);
    assert_eq!(step(&mut c, &all, "go"), ["{b0}", "{go}", "{50}"]);
}
#[test]
fn two_bluetooth_devices_are_chosen_without_a_click() {
    let mut all = vec![laptop()];
    all.extend(bose());
    all.extend(sony());
    let list = devices(&all);
    // Even if Windows still plays to the PC speaker.
    let mut c = Choice::default();
    c.meet(&list, Some("pc"));
    assert_eq!(picked(&c, &list, Some("pc")), ["{b0}", "{50}"]);
    // An old set does not bring the PC speaker back.
    let mut c = Choice::new(set(&["pc", "{b0}"]));
    c.meet(&list, Some("{50}"));
    assert_eq!(picked(&c, &list, Some("{50}")), ["{b0}", "{50}"]);
    // Unless there is only one Bluetooth device, as the last time.
    let list = devices(&all[..3]);
    let mut c = Choice::new(set(&["pc", "{b0}"]));
    c.meet(&list, Some("{b0}"));
    assert_eq!(picked(&c, &list, Some("{b0}")), ["{b0}", "pc"]);
    // With three of them the last set counts.
    all.push(speaker("go", "JBL Go 4"));
    let list = devices(&all);
    let mut c = Choice::new(set(&["{go}", "{b0}"]));
    c.meet(&list, Some("{b0}"));
    assert_eq!(picked(&c, &list, Some("{b0}")), ["{b0}", "{go}"]);
}
#[test]
fn a_click_always_wins() {
    let mut all = vec![laptop()];
    all.extend(bose());
    all.extend(sony());
    let list = devices(&all);
    let mut c = Choice::default();
    let main = Some("{b0}");
    c.meet(&list, main);
    c.toggle("{b0}", &list, main);
    assert_eq!(picked(&c, &list, main), ["{50}"]);
    c.meet(&list, main);
    assert_eq!(picked(&c, &list, main), ["{50}"], "ticked again by itself");
    c.toggle("pc", &list, main);
    assert_eq!(picked(&c, &list, main), ["{50}", "pc"]);
    // Every click changes exactly the row that was clicked.
    for key in ["{b0}", "pc", "{50}", "{b0}", "{50}", "pc", "{b0}"] {
        let before = set(&picked(&c, &list, main)
            .iter()
            .map(|s| &**s)
            .collect::<Vec<_>>());
        c.toggle(key, &list, main);
        c.meet(&list, main);
        let after = set(&picked(&c, &list, main)
            .iter()
            .map(|s| &**s)
            .collect::<Vec<_>>());
        let changed: Vec<_> = before.symmetric_difference(&after).collect();
        assert_eq!(changed, [key]);
    }
    // A device that was off keeps its mark.
    let mut c = Choice::default();
    c.meet(&list, main);
    c.toggle("pc", &list, main);
    let fewer = devices(&all[..3]);
    c.meet(&fewer, main);
    assert_eq!(picked(&c, &fewer, main), ["{b0}", "pc"]);
    c.meet(&list, main);
    assert_eq!(picked(&c, &list, main), ["{b0}", "{50}", "pc"]);
}

struct Stage {
    list: Vec<Device>,
    members: Vec<String>,
    early: Vec<String>,
    director: Director,
    now: u64,
}
impl Stage {
    fn plan(&mut self, main: Option<&str>, ms: u64) -> Plan {
        self.sound(main, ms, false, &[])
    }
    fn sound(&mut self, main: Option<&str>, ms: u64, quiet: bool, at: &[&str]) -> Plan {
        self.now += ms;
        let sounding: Vec<String> = at.iter().map(|s| s.to_string()).collect();
        self.director.plan(&Scene {
            now: self.now,
            main,
            devices: &self.list,
            members: &self.members,
            early: &self.early,
            quiet,
            sounding: &sounding,
        })
    }
}
fn stage(members: &[&str], director: Director) -> Stage {
    let mut all = vec![laptop()];
    all.extend(bose());
    all.extend(sony());
    all.push(speaker("go", "JBL Go 4"));
    let members: Vec<String> = members.iter().map(|k| k.to_string()).collect();
    Stage {
        list: devices(&all),
        early: members.clone(),
        members,
        director,
        now: 1000,
    }
}
fn copies(p: &Plan) -> Vec<&str> {
    p.copies.iter().map(|(_, id)| id.as_str()).collect()
}
#[test]
fn windows_may_refuse_the_good_output() {
    let mut s = stage(&["{b0}", "{50}"], Director::default());
    // Windows plays to the output for calls. The good one is asked for once.
    let p = s.plan(Some("bose-call"), 0);
    assert_eq!(
        (p.ask.as_deref(), p.lead.as_deref()),
        (Some("bose"), Some("bose"))
    );
    assert_eq!(copies(&p), ["sony"]);
    let mut asks = 0;
    for _ in 0..200 {
        let p = s.plan(Some("bose-call"), 100);
        asks += usize::from(p.ask.is_some());
        // In no case a copy to the same headset.
        assert_eq!(copies(&p), ["sony"]);
        if s.now > 2000 {
            assert_eq!(p.lead.as_deref(), Some("bose-call"));
        }
    }
    assert_eq!(asks, 0);
}
#[test]
fn a_short_visit_to_another_output_changes_nothing() {
    let mut s = stage(&["{b0}", "{50}"], Director::default());
    assert_eq!(s.plan(Some("bose"), 0).lead.as_deref(), Some("bose"));
    for main in ["pc", "bose", "pc", "bose"] {
        for _ in 0..8 {
            let p = s.plan(Some(main), 100);
            assert_eq!(p.lead.as_deref(), Some("bose"));
            assert_eq!((p.ask, p.join), (None, None));
        }
    }
    // No main output at all is no reason to move either.
    assert_eq!(s.plan(None, 5000).lead.as_deref(), Some("bose"));
}
#[test]
fn sound_on_another_output_is_found() {
    let mut s = stage(&["{b0}", "{50}"], Director::default());
    s.plan(Some("bose"), 0);
    // Not while the lead has sound, not for two outputs at once, not for a short noise.
    for (quiet, at) in [(false, &["sony"][..]), (true, &["sony", "pc"]), (true, &[])] {
        for _ in 0..30 {
            let p = s.sound(Some("bose"), 100, quiet, at);
            assert_eq!(p.lead.as_deref(), Some("bose"));
        }
    }
    s.sound(Some("bose"), 100, true, &["sony"]);
    let p = s.sound(Some("bose"), 300, true, &["sony"]);
    assert_eq!(p.lead.as_deref(), Some("bose"));
    let p = s.sound(Some("bose"), 300, true, &["sony"]);
    assert_eq!(p.lead.as_deref(), Some("sony"));
    assert_eq!(copies(&p), ["bose"]);
    // The app stops there and plays to the main output again.
    s.sound(Some("bose"), 100, true, &["bose"]);
    let p = s.sound(Some("bose"), 600, true, &["bose"]);
    assert_eq!((p.lead.as_deref(), p.ask), (Some("bose"), None));
}
#[test]
fn the_one_that_plays_first_leads() {
    let mut s = stage(&["{b0}", "{50}"], Director::default());
    s.plan(Some("bose"), 0);
    // Now the Bose shall play later. Only a copy can do that, so Windows has to change over.
    s.early = vec!["{50}".into()];
    let p = s.plan(Some("bose"), 100);
    assert_eq!(p.ask.as_deref(), Some("sony"));
    for _ in 0..4 {
        assert_eq!(s.plan(Some("sony"), 100).ask, None);
    }
    let p = s.plan(Some("sony"), 100);
    assert_eq!(p.lead.as_deref(), Some("sony"));
    assert_eq!(copies(&p), ["bose"]);
    // Both alike: everything stays as it is.
    s.early.push("{b0}".into());
    assert_eq!(s.plan(Some("sony"), 1000), p);

    // The right one leads from the beginning, too.
    let mut s = stage(&["{b0}", "{50}"], Director::default());
    s.early = vec!["{50}".into()];
    let p = s.plan(Some("bose"), 0);
    assert_eq!(
        (p.ask.as_deref(), p.lead.as_deref()),
        (Some("sony"), Some("sony"))
    );
}
#[test]
fn nobody_fights_for_the_order() {
    // Windows refuses. The music goes on where it is, and Windows is not asked again.
    let mut s = stage(&["{b0}", "{50}"], Director::default());
    s.plan(Some("bose"), 0);
    s.early = vec!["{50}".into()];
    let mut asks = 0;
    for _ in 0..600 {
        let p = s.plan(Some("bose"), 100);
        asks += usize::from(p.ask.is_some());
        assert_eq!(p.lead.as_deref(), Some("bose"));
    }
    assert_eq!(asks, 1);

    // An app has an output of its own and stays there.
    let mut s = stage(&["{b0}", "{50}"], Director::default());
    s.plan(Some("sony"), 0);
    s.early = vec!["{50}".into()];
    for i in 0..100 {
        let p = s.sound(Some("sony"), 100, i < 20, &["bose"]);
        assert_eq!(p.ask, None);
        // Found after half a second.
        assert_eq!(p.lead.as_deref() == Some("bose"), i >= 5);
    }

    // Another program wants another output, again and again.
    for director in [Director::default(), Director::film("{50}".into())] {
        let mut s = stage(&["{b0}", "{50}"], director);
        s.early = vec!["{50}".into()];
        let (mut main, mut asks) = ("bose", 0);
        for i in 0..6000 {
            if s.plan(Some(main), 100).ask.is_some() {
                (main, asks) = ("sony", asks + 1);
            } else if i % 10 == 0 {
                main = "bose";
            }
        }
        assert!((2..=7).contains(&asks), "{asks} times in ten minutes");
    }
}
#[test]
fn the_center_keeps_the_film() {
    let mut s = stage(&["{b0}", "{50}"], Director::film("{go}".into()));
    let p = s.plan(Some("pc"), 0);
    assert_eq!(
        (p.ask.as_deref(), p.lead.as_deref()),
        (Some("go"), Some("go"))
    );
    assert_eq!(copies(&p), ["bose", "sony"]);
    assert_eq!(s.plan(Some("go"), 100).ask, None);
    // Windows jumps to a side speaker that has just connected.
    assert_eq!(s.plan(Some("sony"), 100).ask, None);
    assert_eq!(s.plan(Some("sony"), 400).ask.as_deref(), Some("go"));
    s.plan(Some("go"), 100);
    // The user wants the film on the PC speaker. Nobody argues.
    for _ in 0..100 {
        let p = s.plan(Some("pc"), 100);
        assert_eq!((p.ask, p.lead.as_deref()), (None, Some("go")));
    }
    // The center goes and comes back.
    let all = s.list.clone();
    s.list.retain(|d| d.key != "{go}");
    let p = s.plan(Some("pc"), 100);
    assert_eq!((p.lead, p.copies.len(), p.ask), (None, 0, None));
    s.list = all;
    assert_eq!(s.plan(Some("pc"), 100).ask.as_deref(), Some("go"));
}
