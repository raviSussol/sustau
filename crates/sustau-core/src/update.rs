//! APP-14: hearing about new versions. Once a day the native layer asks GitHub for the latest published release
//! (drafts and pre-releases never count); this decides when a check is due, reads the answer, and says when a newer
//! version should be told. Nothing here touches the network or the clock: the runner passes the time in.

pub use semver::Version;
use serde_json::Value;

use crate::links::REPO;

/// A minute in ms.
const MIN: i64 = 60_000;

/// The address the check asks: the repository's latest published release.
pub fn latest_url() -> String {
    format!("{}/releases/latest", REPO.replacen("https://github.com/", "https://api.github.com/repos/", 1))
}

/// The `User-Agent` the check sends: sustau's version, and nothing else about the Mac or the person.
pub fn user_agent(running: &str) -> String {
    format!("sustau/{running}")
}

/// A release tag (`v1.1.0`, `v1.0.0-rc.2`) as a version; anything else is `None`.
pub fn tag_version(tag: &str) -> Option<Version> {
    Version::parse(tag.strip_prefix('v')?).ok()
}

/// Whether `latest` is newer than `running`, by semantic versioning (`1.0.0` is newer than `1.0.0-rc.2`).
pub fn is_newer(latest: &Version, running: &Version) -> bool {
    latest.cmp_precedence(running).is_gt()
}

/// What one check learned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    /// The latest published release.
    Latest(Version),
    /// Nothing is published yet (only drafts or pre-releases): up to date.
    NoRelease,
    /// Offline, an error, GitHub's rate limit, or an answer that isn't a release.
    Failed,
}

/// Read GitHub's answer: the HTTP `status` (`None` when the request itself failed) and the answer's text.
pub fn read_answer(status: Option<u16>, body: &str) -> Answer {
    match status {
        Some(200) => {
            let v: Value = serde_json::from_str(body).unwrap_or_default();
            let published = v["draft"] != true && v["prerelease"] != true;
            match v["tag_name"].as_str().and_then(tag_version) {
                Some(version) if published => Answer::Latest(version),
                _ => Answer::Failed,
            }
        }
        Some(404) => Answer::NoRelease,
        _ => Answer::Failed,
    }
}

/// What About says (`get_update`, the `update` event).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// Not checked since launch.
    Idle,
    Checking,
    /// You're up to date.
    Current,
    /// This newer version is out.
    Newer(Version),
    /// Couldn't check.
    Failed,
}

impl State {
    /// As the UI gets it: `{state: idle | checking | current | newer | failed, version?}`.
    pub fn to_value(&self) -> Value {
        match self {
            State::Idle => serde_json::json!({ "state": "idle" }),
            State::Checking => serde_json::json!({ "state": "checking" }),
            State::Current => serde_json::json!({ "state": "current" }),
            State::Newer(v) => serde_json::json!({ "state": "newer", "version": v.to_string() }),
            State::Failed => serde_json::json!({ "state": "failed" }),
        }
    }
}

/// When checks are due.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timing {
    /// The first check, this long after launch (ms).
    pub first_after: i64,
    /// Then one every this long (ms).
    pub every: i64,
}

impl Timing {
    /// About a minute after launch, then every 24 h.
    pub const DAILY: Timing = Timing { first_after: MIN, every: 24 * 60 * MIN };
    /// `SUSTAU_FAST` hand tests: 10 s after launch, then every 2 min.
    pub const FAST: Timing = Timing { first_after: 10_000, every: 2 * MIN };
}

/// What's kept between launches (`kv.updateCheckedAt`, `kv.updateLatest`, `kv.updateTold`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Saved {
    /// The last check, whatever its answer (epoch ms).
    pub checked_at: Option<i64>,
    /// The newest published version seen.
    pub latest: Option<Version>,
    /// The last version the toast told (or a check by hand showed).
    pub told: Option<Version>,
}

impl Saved {
    /// From the `kv` values as stored (each may be missing or unreadable).
    pub fn read(checked_at: Option<&str>, latest: Option<&str>, told: Option<&str>) -> Saved {
        Saved {
            checked_at: checked_at.and_then(|s| s.parse().ok()),
            latest: latest.and_then(|s| Version::parse(s).ok()),
            told: told.and_then(|s| Version::parse(s).ok()),
        }
    }
}

/// The check's rules: when one is due, what it learned, what's been told.
#[derive(Clone, Debug)]
pub struct Updates {
    pub saved: Saved,
    running: Version,
    /// When sustau started (epoch ms).
    launched: i64,
    timing: Timing,
    /// The last answer since launch, for About.
    state: State,
}

impl Updates {
    pub fn new(running: Version, launched: i64, saved: Saved, timing: Timing) -> Updates {
        Updates { saved, running, launched, timing, state: State::Idle }
    }

    /// Whether the daily check is due `now` (epoch ms). `on`: *Check for updates*. A last check in the future (the
    /// clock went back) doesn't hold it off.
    pub fn due(&self, now: i64, on: bool) -> bool {
        let first = self.launched + self.timing.first_after;
        let next = self.saved.checked_at.filter(|&c| c <= now).map_or(first, |c| (c + self.timing.every).max(first));
        on && now >= next
    }

    /// A check has started (daily or by hand).
    pub fn checking(&mut self) {
        self.state = State::Checking;
    }

    /// A check answered at `now`. `by_hand`: About shows the result, so a newer version counts as told. Returns what
    /// About says now.
    pub fn answered(&mut self, now: i64, answer: Answer, by_hand: bool) -> State {
        self.saved.checked_at = Some(now);
        self.state = match answer {
            Answer::Latest(v) => {
                self.saved.latest = Some(v.clone());
                if is_newer(&v, &self.running) {
                    if by_hand {
                        self.told(&v);
                    }
                    State::Newer(v)
                } else {
                    State::Current
                }
            }
            Answer::NoRelease => {
                self.saved.latest = None; // nothing published (any more): no newer version to offer
                State::Current
            }
            Answer::Failed => State::Failed,
        };
        self.state.clone()
    }

    /// What About says: the last answer since launch, or a newer version already known from an earlier one.
    pub fn state(&self) -> State {
        match (&self.state, self.newer()) {
            (State::Idle, Some(v)) => State::Newer(v.clone()),
            (s, _) => s.clone(),
        }
    }

    /// The newest version seen, if it's newer than the one running.
    pub fn newer(&self) -> Option<&Version> {
        self.saved.latest.as_ref().filter(|v| is_newer(v, &self.running))
    }

    /// The version the toast should tell now, if any: newer than the one running and than the last one told, the
    /// daily check on, and nothing of a break or another toast on screen.
    pub fn to_tell(&self, on: bool, on_screen: bool) -> Option<Version> {
        let v = self.newer()?;
        let told = self.saved.told.as_ref().is_some_and(|t| t.cmp_precedence(v).is_ge());
        (on && !on_screen && !told).then(|| v.clone())
    }

    /// This version has been told: only a newer one is told after it.
    pub fn told(&mut self, v: &Version) {
        self.saved.told = Some(v.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const H: i64 = 60 * MIN;
    const T0: i64 = 1_800_000_000_000;

    fn v(s: &str) -> Version {
        Version::parse(s).unwrap()
    }

    fn release(tag: &str) -> String {
        format!(r#"{{"tag_name":"{tag}","html_url":"https://example.com/elsewhere","draft":false,"prerelease":false}}"#)
    }

    fn updates(running: &str, saved: Saved) -> Updates {
        Updates::new(v(running), T0, saved, Timing::DAILY)
    }

    #[test]
    fn the_check_asks_github_for_the_latest_release_and_sends_only_the_version() {
        assert_eq!(latest_url(), "https://api.github.com/repos/raviSussol/sustau/releases/latest");
        assert_eq!(user_agent("1.0.0-rc.2"), "sustau/1.0.0-rc.2");
    }

    /// Proves APP-14 AC1.
    #[test]
    fn versions_compare_by_semver() {
        let newer = |a: &str, b: &str| is_newer(&v(a), &v(b));
        assert!(newer("1.0.0", "1.0.0-rc.2"));
        assert!(newer("1.0.0-rc.10", "1.0.0-rc.2"));
        assert!(newer("1.10.0", "1.9.0"));
        assert!(newer("2.0.0", "1.99.99"));
        assert!(!newer("1.0.0", "1.0.0"));
        assert!(!newer("1.0.0-rc.2", "1.0.0"));
        assert!(!newer("1.0.0+build.5", "1.0.0"), "build metadata doesn't make a version newer");
        assert_eq!(tag_version("v1.1.0"), Some(v("1.1.0")));
        assert_eq!(tag_version("v1.0.0-rc.2"), Some(v("1.0.0-rc.2")));
        for bad in ["1.1.0", "v1.1", "release-1.1.0", "vx", "", "v1.1.0 "] {
            assert_eq!(tag_version(bad), None, "{bad}");
        }
    }

    /// Proves APP-14 AC2.
    #[test]
    fn a_check_is_due_a_minute_after_launch_then_daily() {
        let mut u = updates("1.0.0", Saved::default());
        assert!(!u.due(T0, true));
        assert!(!u.due(T0 + MIN - 1, true));
        assert!(u.due(T0 + MIN, true));
        assert!(!u.due(T0 + MIN, false), "turned off, never on its own");
        u.answered(T0 + MIN, Answer::Failed, false);
        assert!(!u.due(T0 + MIN + 23 * H, true), "a failed check waits for the next due time too");
        assert!(u.due(T0 + MIN + 24 * H, true));
        assert!(!u.due(T0 + 1000 * H, false));

        // a restart: the last check is remembered
        let saved = Saved::read(Some(&(T0 - 2 * H).to_string()), None, None);
        let u = Updates::new(v("1.0.0"), T0, saved, Timing::DAILY);
        assert!(!u.due(T0 + MIN, true), "checked 2 h ago: not again at launch");
        assert!(!u.due(T0 + 22 * H - 1, true));
        assert!(u.due(T0 + 22 * H, true));
        // checked long ago: a minute after launch, not at once
        let u =
            Updates::new(v("1.0.0"), T0, Saved { checked_at: Some(T0 - 100 * H), ..Saved::default() }, Timing::DAILY);
        assert!(!u.due(T0 + 1000, true));
        assert!(u.due(T0 + MIN, true));
        // a last check in the future (the clock went back) doesn't hold it off
        let u =
            Updates::new(v("1.0.0"), T0, Saved { checked_at: Some(T0 + 50 * H), ..Saved::default() }, Timing::DAILY);
        assert!(u.due(T0 + MIN, true));
        // hand tests
        let u = Updates::new(v("1.0.0"), T0, Saved::default(), Timing::FAST);
        assert!(u.due(T0 + 10_000, true));
    }

    /// Proves APP-14 AC3.
    #[test]
    fn reads_githubs_answer_and_is_quiet_on_failure() {
        assert_eq!(read_answer(Some(200), &release("v1.1.0")), Answer::Latest(v("1.1.0")));
        assert_eq!(read_answer(Some(404), r#"{"message":"Not Found"}"#), Answer::NoRelease);
        for (status, body) in [
            (Some(403), r#"{"message":"API rate limit exceeded"}"#.to_string()),
            (Some(429), String::new()),
            (Some(500), String::new()),
            (None, String::new()),
            (Some(200), "<html>a captive portal</html>".to_string()),
            (Some(200), r#"{"message":"something else"}"#.to_string()),
            (Some(200), release("nightly")),
            (Some(200), release("v1.1.0").replace(r#""prerelease":false"#, r#""prerelease":true"#)),
            (Some(200), release("v1.1.0").replace(r#""draft":false"#, r#""draft":true"#)),
        ] {
            assert_eq!(read_answer(status, &body), Answer::Failed, "{status:?} {body}");
        }

        let mut u = updates("1.0.0-rc.2", Saved::default());
        assert_eq!(u.state(), State::Idle);
        u.checking();
        assert_eq!(u.state().to_value(), serde_json::json!({ "state": "checking" }));
        assert_eq!(u.answered(T0, Answer::NoRelease, false), State::Current, "only pre-releases: up to date");
        assert_eq!(u.answered(T0, Answer::Failed, false), State::Failed);
        assert_eq!(u.to_tell(true, false), None, "a failed check tells nothing");
        assert_eq!(u.answered(T0, Answer::Latest(v("1.0.0-rc.2")), false), State::Current);
        assert_eq!(u.answered(T0, Answer::Latest(v("1.0.0-rc.1")), false), State::Current, "older than this one");
        assert_eq!(u.answered(T0, Answer::Latest(v("1.0.0")), false), State::Newer(v("1.0.0")));
        assert_eq!(u.state().to_value(), serde_json::json!({ "state": "newer", "version": "1.0.0" }));
        // a failed check later doesn't forget the newer version for the toast
        u.answered(T0, Answer::Failed, false);
        assert_eq!(u.to_tell(true, false), Some(v("1.0.0")));
        // nothing published any more: nothing newer to offer
        assert_eq!(u.answered(T0, Answer::NoRelease, false), State::Current);
        assert_eq!((u.newer(), u.to_tell(true, false)), (None, None));
    }

    /// Proves APP-14 AC4.
    #[test]
    fn each_new_version_is_told_once() {
        let mut u = updates("1.0.0", Saved::default());
        u.answered(T0, Answer::Latest(v("1.1.0")), false);
        assert_eq!(u.to_tell(true, false), Some(v("1.1.0")));
        assert_eq!(u.to_tell(false, false), None, "with the daily check off there's no toast");
        u.told(&v("1.1.0"));
        assert_eq!(u.to_tell(true, false), None);
        u.answered(T0 + 24 * H, Answer::Latest(v("1.1.0")), false);
        assert_eq!(u.to_tell(true, false), None, "Later: quiet until a newer one");
        // a restart remembers what was told
        let saved = Saved::read(Some(&T0.to_string()), Some("1.1.0"), Some("1.1.0"));
        let mut u = Updates::new(v("1.0.0"), T0, saved, Timing::DAILY);
        assert_eq!(u.state(), State::Newer(v("1.1.0")), "About knows a newer one from an earlier check");
        assert_eq!(u.to_tell(true, false), None);
        u.answered(T0 + 24 * H, Answer::Latest(v("1.2.0")), false);
        assert_eq!(u.to_tell(true, false), Some(v("1.2.0")));
        // a check by hand shows it in About, so it's been told
        let mut u = updates("1.0.0", Saved::default());
        assert_eq!(u.answered(T0, Answer::Latest(v("1.1.0")), true), State::Newer(v("1.1.0")));
        assert_eq!(u.to_tell(true, false), None);
        assert_eq!(u.saved.told, Some(v("1.1.0")));
        // updated by hand to the version told about, or past it: nothing to tell
        let saved = Saved::read(None, Some("1.1.0"), None);
        assert_eq!(Updates::new(v("1.1.0"), T0, saved.clone(), Timing::DAILY).to_tell(true, false), None);
        assert_eq!(Updates::new(v("1.1.0"), T0, saved, Timing::DAILY).state(), State::Idle);
    }

    /// Proves APP-14 AC5.
    #[test]
    fn the_notice_waits_until_nothing_is_on_screen() {
        let mut u = updates("1.0.0", Saved::default());
        u.answered(T0, Answer::Latest(v("1.1.0")), false);
        assert_eq!(u.to_tell(true, true), None, "a break or another toast is on screen");
        assert_eq!(u.to_tell(true, false), Some(v("1.1.0")), "told once the screen is clear");
    }
}
