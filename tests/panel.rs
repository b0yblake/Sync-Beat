use syncbeat::panel::*;
#[test]
fn idle_has_no_timer_and_playback_is_bounded() {
    for active in [true, false] {
        for details in [true, false] {
            assert_eq!(interval(false, false, active, details, false), None);
            assert_eq!(
                interval(false, true, active, details, false),
                Some(if !active {
                    1000
                } else if details {
                    250
                } else {
                    500
                })
            );
        }
    }
    assert_eq!(interval(true, false, true, false, false), Some(100));
    assert_eq!(interval(false, false, true, false, true), Some(480));
}
#[test]
fn approval_and_microphone_are_required() {
    for page in [Page::File, Page::System, Page::Test, Page::Measure] {
        assert!(!page.ready(0, true, true, true));
        assert!(page.ready(2, true, true, true));
    }
    assert!(!Page::System.ready(1, true, false, true));
    assert!(!Page::System.ready(1, false, true, true));
    assert!(!Page::File.ready(1, false, true, true));
    assert!(!Page::Test.ready(1, true, false, true));
    assert!(!Page::Measure.ready(2, true, true, false));
    assert!(!Page::Measure.ready(1, true, true, true));
    assert!(!Page::Measure.ready(2, false, true, true));
    // Cinema: one side speaker, a center, and the word of the user that all are speakers.
    assert!(Page::Cinema.ready(1, true, true, true));
    assert!(!Page::Cinema.ready(0, true, true, true));
    assert!(!Page::Cinema.ready(2, false, true, true));
    assert!(!Page::Cinema.ready(2, true, false, true));
}
#[test]
fn adjustments_cannot_wrap_or_raise_startup_limit() {
    assert_eq!(volume_step(15, 1, Page::System, false), 15);
    assert_eq!(volume_step(15, 1, Page::Measure, true), 15);
    // Only cinema may start above the headphone limit.
    for page in [Page::System, Page::File, Page::Test, Page::Measure] {
        assert_eq!(page.max_volume(false), syncbeat::safety::START);
    }
    assert_eq!(Page::Cinema.max_volume(false), 100);
    assert_eq!(volume_step(99, 1, Page::File, true), 100);
    assert_eq!(volume_step(0, -1, Page::File, true), 0);
    assert_eq!(delay_step(4, -1, true), 0);
    assert_eq!(delay_step(595, 1, true), 600);
    assert_eq!(delay_step(40, 1, false), 41);
    assert_eq!(buffer_step(60, -1), 30);
    assert_eq!(buffer_step(200, 1), 200);
}
#[test]
fn process_usage_respects_time_and_processor_count() {
    use std::time::Duration;
    let sec = Duration::from_secs(1);
    assert_eq!(cpu(0, 10_000_000, sec, 4), Some(25.));
    assert_eq!(cpu(50, 5_000_050, sec, 2), Some(25.));
    assert_eq!(cpu(4, 0, sec, 1), None);
    assert_eq!(cpu(0, 1, Duration::ZERO, 4), None);
    assert_eq!(cpu(0, 1, sec, 0), None);
}
