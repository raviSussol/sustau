//! APP-14: hearing about new versions. Once a day the native layer asks GitHub for the latest published release
//! (drafts and pre-releases never count); this decides when a check is due, reads the answer, and says when a newer
//! version should be told. APP-10: when that release carries an update archive, it can be installed: this says
//! where the archive is, what an install has reached, and when the restart may come. Nothing here touches the
//! network, the disk or the clock: the runner passes the time in, and the native layer downloads, checks and swaps.

use std::path::Path;

pub use semver::Version;
use serde_json::{Value, json};

use crate::links::REPO;

/// A minute in ms.
const MIN: i64 = 60_000;

/// APP-10: the public half of the update key (Ed25519, its raw 32 bytes in base64; specs/design/release.md). Only an
/// archive signed by its private half is installed, and no build accepts another key. Never change it: installed
/// copies accept only this one, so a new key means everyone updates by hand once more. (Empty, nothing would be
/// offered as installable.)
pub const UPDATE_KEY: &str = "b6YHzsd6Jp53w2lXmxN56a8VSiyUqC6XSh6je17C9ZA=";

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

/// APP-10: the update archive's file names for a version: `sustau-<version>.zip` and its signature, `.zip.sig`.
pub fn archive_names(v: &Version) -> (String, String) {
    let zip = format!("sustau-{v}.zip");
    let sig = format!("{zip}.sig");
    (zip, sig)
}

/// APP-10: where the archive and its signature are, built here from the repository and the version, never taken from
/// GitHub's answer: the release's downloads on `github.com`. With the hand-test switch (`hand_test`: the check's
/// `SUSTAU_UPDATE_URL`), they sit beside that URL instead.
pub fn archive_urls(v: &Version, hand_test: Option<&str>) -> (String, String) {
    let (zip, sig) = archive_names(v);
    let base = match hand_test {
        Some(url) => {
            let url = url.split(['?', '#']).next().unwrap_or(url);
            url.rsplit_once('/').map_or(url, |(dir, _)| dir).to_string()
        }
        None => format!("{REPO}/releases/download/v{v}"),
    };
    (format!("{base}/{zip}"), format!("{base}/{sig}"))
}

/// APP-10: what Rust hands the native layer to install `v` (`sm_install_update`): both addresses, the version the
/// unpacked app must have, the check's `User-Agent` and the update key's public half.
pub fn install_request(v: &Version, hand_test: Option<&str>, running: &str) -> Value {
    let (archive, signature) = archive_urls(v, hand_test);
    json!({
        "archive": archive,
        "signature": signature,
        "version": v.to_string(),
        "user_agent": user_agent(running),
        "public_key": UPDATE_KEY,
    })
}

/// APP-10: the app bundle a binary runs from (`…/sustau.app` for `…/sustau.app/Contents/MacOS/sustau`), or `None` for
/// a bare binary (a debug build), which has nothing to replace.
pub fn bundle_of(exe: &Path) -> Option<&Path> {
    let macos = exe.parent()?;
    let contents = macos.parent()?;
    let bundle = contents.parent()?;
    let ok = macos.file_name()? == "MacOS"
        && contents.file_name()? == "Contents"
        && bundle.extension().is_some_and(|e| e == "app");
    ok.then_some(bundle)
}

/// APP-10: whether an update may replace `bundle`. Hand tests (`SUSTAU_FAST`, `test_profile`) never replace a copy
/// in an `Applications` folder, so a test can't swap out the copy someone uses every day.
pub fn may_replace(bundle: &Path, test_profile: bool) -> bool {
    !(test_profile && bundle.ancestors().skip(1).any(|a| a.file_name().is_some_and(|n| n == "Applications")))
}

/// What one check learned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    /// The latest published release, and whether it carries an update archive (APP-10).
    Latest { version: Version, installable: bool },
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
                Some(version) if published => {
                    // APP-10: the answer is read only to learn that both files are there; their addresses are ours
                    let (zip, sig) = archive_names(&version);
                    let assets = v["assets"].as_array().map(Vec::as_slice).unwrap_or_default();
                    let has = |name: &str| assets.iter().any(|a| a["name"] == name);
                    Answer::Latest { installable: has(&zip) && has(&sig), version }
                }
                _ => Answer::Failed,
            }
        }
        Some(404) => Answer::NoRelease,
        _ => Answer::Failed,
    }
}

/// APP-10: how far an install has come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Install {
    /// Downloading and checking the archive.
    Downloading,
    /// Downloaded and checked: the restart waits for nothing of a break to be on screen.
    Ready,
    /// Swapping and quitting.
    Restarting,
    /// The download, a check or the swap failed: the running version carries on.
    Failed,
    /// This copy can't replace itself: update by hand.
    ByHand,
}

impl Install {
    /// Still going: another *Install and restart* does nothing.
    pub fn under_way(self) -> bool {
        matches!(self, Install::Downloading | Install::Ready | Install::Restarting)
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
    /// APP-10: installing this version.
    Installing(Version, Install),
}

impl State {
    /// As the UI gets it: `{state: idle | checking | current | newer | failed | downloading | ready | restarting |
    /// install-failed | by-hand, version?}`.
    pub fn to_value(&self) -> Value {
        match self {
            State::Idle => json!({ "state": "idle" }),
            State::Checking => json!({ "state": "checking" }),
            State::Current => json!({ "state": "current" }),
            State::Newer(v) => json!({ "state": "newer", "version": v.to_string() }),
            State::Failed => json!({ "state": "failed" }),
            State::Installing(v, i) => {
                let state = match i {
                    Install::Downloading => "downloading",
                    Install::Ready => "ready",
                    Install::Restarting => "restarting",
                    Install::Failed => "install-failed",
                    Install::ByHand => "by-hand",
                };
                json!({ "state": state, "version": v.to_string() })
            }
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

/// What's kept between launches (`kv.updateCheckedAt`, `kv.updateLatest`, `kv.updateTold`, `kv.updateInstallable`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Saved {
    /// The last check, whatever its answer (epoch ms).
    pub checked_at: Option<i64>,
    /// The newest published version seen.
    pub latest: Option<Version>,
    /// The last version the toast told (or a check by hand showed).
    pub told: Option<Version>,
    /// APP-10: `latest`'s release carries an update archive.
    pub installable: bool,
}

impl Saved {
    /// From the `kv` values as stored (each may be missing or unreadable).
    pub fn read(
        checked_at: Option<&str>,
        latest: Option<&str>,
        told: Option<&str>,
        installable: Option<&str>,
    ) -> Saved {
        Saved {
            checked_at: checked_at.and_then(|s| s.parse().ok()),
            latest: latest.and_then(|s| Version::parse(s).ok()),
            told: told.and_then(|s| Version::parse(s).ok()),
            installable: installable == Some("1"),
        }
    }

    /// `kv.updateInstallable` as stored.
    pub fn installable_text(&self) -> &'static str {
        if self.installable { "1" } else { "" }
    }
}

/// The check's rules: when one is due, what it learned, what's been told; and an install's (APP-10).
#[derive(Clone, Debug)]
pub struct Updates {
    pub saved: Saved,
    running: Version,
    /// When sustau started (epoch ms).
    launched: i64,
    timing: Timing,
    /// The last answer since launch, for About.
    state: State,
    /// APP-10: the version being installed, and how far it has come.
    install: Option<(Version, Install)>,
    /// APP-10: this build has the update key; without it nothing can be installed, so nothing is offered.
    has_key: bool,
}

impl Updates {
    pub fn new(running: Version, launched: i64, saved: Saved, timing: Timing) -> Updates {
        Updates { saved, running, launched, timing, state: State::Idle, install: None, has_key: !UPDATE_KEY.is_empty() }
    }

    /// Whether the daily check is due `now` (epoch ms). `on`: *Check for updates*. A last check in the future (the
    /// clock went back) doesn't hold it off.
    pub fn due(&self, now: i64, on: bool) -> bool {
        let first = self.launched + self.timing.first_after;
        let next = self.saved.checked_at.filter(|&c| c <= now).map_or(first, |c| (c + self.timing.every).max(first));
        on && now >= next
    }

    /// A check has started (daily or by hand). An install that ended (failed, or by hand) gives way to its answer.
    pub fn checking(&mut self) {
        self.state = State::Checking;
        if self.install.as_ref().is_some_and(|(_, i)| !i.under_way()) {
            self.install = None;
        }
    }

    /// A check answered at `now`. `by_hand`: About shows the result, so a newer version counts as told. Returns what
    /// About says now.
    pub fn answered(&mut self, now: i64, answer: Answer, by_hand: bool) -> State {
        self.saved.checked_at = Some(now);
        self.state = match answer {
            Answer::Latest { version: v, installable } => {
                self.saved.latest = Some(v.clone());
                self.saved.installable = installable;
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
                // nothing published (any more): no newer version to offer
                self.saved.latest = None;
                self.saved.installable = false;
                State::Current
            }
            Answer::Failed => State::Failed,
        };
        self.state()
    }

    /// What About says: an install's progress; else the last answer since launch, or a newer version already known
    /// from an earlier one.
    pub fn state(&self) -> State {
        if let Some((v, i)) = &self.install {
            return State::Installing(v.clone(), *i);
        }
        match (&self.state, self.newer()) {
            (State::Idle, Some(v)) => State::Newer(v.clone()),
            (s, _) => s.clone(),
        }
    }

    /// [`Self::state`] as the UI gets it, with `installable` beside a newer version (APP-10).
    pub fn to_value(&self) -> Value {
        let state = self.state();
        let mut v = state.to_value();
        if matches!(state, State::Newer(_)) {
            v["installable"] = json!(self.installable());
        }
        v
    }

    /// The newest version seen, if it's newer than the one running.
    pub fn newer(&self) -> Option<&Version> {
        self.saved.latest.as_ref().filter(|v| is_newer(v, &self.running))
    }

    /// APP-10: the newer version can be installed: its release carries an update archive, and this build has the
    /// key to check it.
    pub fn installable(&self) -> bool {
        self.has_key && self.newer().is_some() && self.saved.installable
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

    // ── APP-10: installing ──────────────────────────────────────────────────────────────────────────────────

    /// *Install and restart*: the version to download now, or `None` when there's nothing installable or an install
    /// is already under way (then it does nothing).
    pub fn install(&mut self) -> Option<Version> {
        if self.install.as_ref().is_some_and(|(_, i)| i.under_way()) || !self.installable() {
            return None;
        }
        let v = self.newer()?.clone();
        self.install = Some((v.clone(), Install::Downloading));
        Some(v)
    }

    /// What the native layer said: `install{stage: downloading | ready}` or `install{error: unwritable | download |
    /// signature | bundle}`. `unwritable` is *Update by hand*; any other error, *Couldn't update*. Only while
    /// downloading: anything else is late, and ignored.
    pub fn progress(&mut self, stage: Option<&str>, error: Option<&str>) {
        let Some((_, i)) = &mut self.install else { return };
        if *i != Install::Downloading {
            return;
        }
        *i = match (stage, error) {
            (_, Some("unwritable")) => Install::ByHand,
            (_, Some(_)) => Install::Failed,
            (Some("ready"), None) => Install::Ready,
            _ => Install::Downloading,
        };
    }

    /// Ready, and nothing of a break on screen (the heads-up, the last seconds, the break, a check-in, or a toast):
    /// restart now.
    pub fn restart_due(&self, on_screen: bool) -> bool {
        matches!(self.install, Some((_, Install::Ready))) && !on_screen
    }

    /// The restart has begun: sustau saves, swaps and quits.
    pub fn restarting(&mut self) {
        if let Some((_, i)) = &mut self.install {
            *i = Install::Restarting;
        }
    }

    /// The swap (or the last look before it) failed: sustau carries on, and About says *Couldn't update*.
    pub fn swap_failed(&mut self) {
        if let Some((_, i)) = &mut self.install {
            *i = Install::Failed;
        }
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

    /// A published release without an update archive (as every release before APP-10).
    fn latest(version: &str) -> Answer {
        Answer::Latest { version: v(version), installable: false }
    }

    /// GitHub's answer for a published release carrying these files.
    fn with_assets(tag: &str, names: &[&str]) -> String {
        let assets: Vec<Value> = names
            .iter()
            .map(|n| json!({ "name": n, "browser_download_url": format!("https://example.com/elsewhere/{n}") }))
            .collect();
        let mut v: Value = serde_json::from_str(&release(tag)).unwrap();
        v["assets"] = json!(assets);
        v.to_string()
    }

    /// With an update key, whatever this build holds (`UPDATE_KEY` is checked by the release's signing step).
    fn updates(running: &str, saved: Saved) -> Updates {
        Updates { has_key: true, ..Updates::new(v(running), T0, saved, Timing::DAILY) }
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
        let saved = Saved::read(Some(&(T0 - 2 * H).to_string()), None, None, None);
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
        assert_eq!(read_answer(Some(200), &release("v1.1.0")), latest("1.1.0"));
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
        assert_eq!(u.answered(T0, latest("1.0.0-rc.2"), false), State::Current);
        assert_eq!(u.answered(T0, latest("1.0.0-rc.1"), false), State::Current, "older than this one");
        assert_eq!(u.answered(T0, latest("1.0.0"), false), State::Newer(v("1.0.0")));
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
        u.answered(T0, latest("1.1.0"), false);
        assert_eq!(u.to_tell(true, false), Some(v("1.1.0")));
        assert_eq!(u.to_tell(false, false), None, "with the daily check off there's no toast");
        u.told(&v("1.1.0"));
        assert_eq!(u.to_tell(true, false), None);
        u.answered(T0 + 24 * H, latest("1.1.0"), false);
        assert_eq!(u.to_tell(true, false), None, "Later: quiet until a newer one");
        // a restart remembers what was told
        let saved = Saved::read(Some(&T0.to_string()), Some("1.1.0"), Some("1.1.0"), None);
        let mut u = Updates::new(v("1.0.0"), T0, saved, Timing::DAILY);
        assert_eq!(u.state(), State::Newer(v("1.1.0")), "About knows a newer one from an earlier check");
        assert_eq!(u.to_tell(true, false), None);
        u.answered(T0 + 24 * H, latest("1.2.0"), false);
        assert_eq!(u.to_tell(true, false), Some(v("1.2.0")));
        // a check by hand shows it in About, so it's been told
        let mut u = updates("1.0.0", Saved::default());
        assert_eq!(u.answered(T0, latest("1.1.0"), true), State::Newer(v("1.1.0")));
        assert_eq!(u.to_tell(true, false), None);
        assert_eq!(u.saved.told, Some(v("1.1.0")));
        // updated by hand to the version told about, or past it: nothing to tell
        let saved = Saved::read(None, Some("1.1.0"), None, None);
        assert_eq!(Updates::new(v("1.1.0"), T0, saved.clone(), Timing::DAILY).to_tell(true, false), None);
        assert_eq!(Updates::new(v("1.1.0"), T0, saved, Timing::DAILY).state(), State::Idle);
    }

    /// Proves APP-14 AC5.
    #[test]
    fn the_notice_waits_until_nothing_is_on_screen() {
        let mut u = updates("1.0.0", Saved::default());
        u.answered(T0, latest("1.1.0"), false);
        assert_eq!(u.to_tell(true, true), None, "a break or another toast is on screen");
        assert_eq!(u.to_tell(true, false), Some(v("1.1.0")), "told once the screen is clear");
    }

    /// Proves APP-10 AC1.
    #[test]
    fn an_update_is_installable_only_with_both_files_at_addresses_built_here() {
        let both = ["sustau-1.2.0.zip", "sustau-1.2.0.zip.sig", "sustau-1.2.0.dmg"];
        assert_eq!(
            read_answer(Some(200), &with_assets("v1.2.0", &both)),
            Answer::Latest { version: v("1.2.0"), installable: true }
        );
        for names in [
            &["sustau-1.2.0.zip"][..],
            &["sustau-1.2.0.zip.sig"],
            &["sustau-1.2.0.dmg", "sustau-1.2.0.dmg.sha256"],
            &["sustau-1.1.0.zip", "sustau-1.1.0.zip.sig"], // another version's files
            &["sustau.zip", "sustau.zip.sig"],
            &[],
        ] {
            assert_eq!(read_answer(Some(200), &with_assets("v1.2.0", names)), latest("1.2.0"), "{names:?}");
        }
        assert_eq!(read_answer(Some(200), &release("v1.2.0")), latest("1.2.0"), "no assets listed at all");
        let rc = ["sustau-1.2.0-rc.2.zip", "sustau-1.2.0-rc.2.zip.sig"];
        assert_eq!(
            read_answer(Some(200), &with_assets("v1.2.0-rc.2", &rc)),
            Answer::Latest { version: v("1.2.0-rc.2"), installable: true }
        );

        // the addresses are built from the repository and the version, never from the answer's
        assert_eq!(
            archive_urls(&v("1.2.0"), None),
            (
                "https://github.com/raviSussol/sustau/releases/download/v1.2.0/sustau-1.2.0.zip".to_string(),
                "https://github.com/raviSussol/sustau/releases/download/v1.2.0/sustau-1.2.0.zip.sig".to_string(),
            )
        );
        // the hand-test switch: beside its URL
        assert_eq!(
            archive_urls(&v("1.2.0-rc.2"), Some("http://127.0.0.1:8123/fake/latest.json?x=1")),
            (
                "http://127.0.0.1:8123/fake/sustau-1.2.0-rc.2.zip".to_string(),
                "http://127.0.0.1:8123/fake/sustau-1.2.0-rc.2.zip.sig".to_string(),
            )
        );
        assert_eq!(
            archive_urls(&v("1.2.0"), Some("file:///tmp/t/latest.json")).1,
            "file:///tmp/t/sustau-1.2.0.zip.sig"
        );
        let req = install_request(&v("1.2.0"), None, "1.1.0");
        assert_eq!(req["archive"], "https://github.com/raviSussol/sustau/releases/download/v1.2.0/sustau-1.2.0.zip");
        assert_eq!(req["version"], "1.2.0");
        assert_eq!(req["user_agent"], "sustau/1.1.0");
        assert_eq!(req["public_key"], UPDATE_KEY);

        // only an installable newer version can be installed
        let mut u = updates("1.1.0", Saved::default());
        u.answered(T0, latest("1.2.0"), false);
        assert!(!u.installable());
        assert_eq!(u.to_value(), json!({ "state": "newer", "version": "1.2.0", "installable": false }));
        assert_eq!(u.install(), None, "a release without an archive: nothing to install");
        u.answered(T0, Answer::Latest { version: v("1.2.0"), installable: true }, false);
        assert_eq!(u.to_value(), json!({ "state": "newer", "version": "1.2.0", "installable": true }));
        // a build without the update key offers nothing: it couldn't check the archive
        let mut keyless = Updates { has_key: false, ..updates("1.1.0", Saved::default()) };
        keyless.answered(T0, Answer::Latest { version: v("1.2.0"), installable: true }, false);
        assert_eq!(keyless.to_value()["installable"], false);
        assert_eq!(keyless.install(), None);
        let mut current = updates("1.2.0", Saved::default());
        current.answered(T0, Answer::Latest { version: v("1.2.0"), installable: true }, false);
        assert_eq!((current.installable(), current.install()), (false, None), "not newer: nothing to install");
    }

    /// Proves APP-10 AC2.
    #[test]
    fn the_restart_waits_until_nothing_of_a_break_is_on_screen() {
        let mut u = updates("1.1.0", Saved::default());
        u.answered(T0, Answer::Latest { version: v("1.2.0"), installable: true }, false);
        assert_eq!(u.install(), Some(v("1.2.0")));
        assert!(!u.restart_due(false), "downloading: not yet");
        u.progress(Some("ready"), None);
        assert_eq!(u.to_value(), json!({ "state": "ready", "version": "1.2.0" }));
        assert!(!u.restart_due(true), "the heads-up, a break or a check-in is on screen: the restart waits");
        assert!(!u.restart_due(true));
        assert!(u.restart_due(false), "nothing is: now");
        u.restarting();
        assert_eq!(u.to_value(), json!({ "state": "restarting", "version": "1.2.0" }));
        assert!(!u.restart_due(false), "only once");
        // the swap failed: sustau carries on and says so
        u.swap_failed();
        assert_eq!(u.to_value(), json!({ "state": "install-failed", "version": "1.2.0" }));
        assert!(!u.restart_due(false));
    }

    /// Proves APP-10 AC3.
    #[test]
    fn whether_it_is_installable_is_kept_across_a_restart() {
        let mut u = updates("1.1.0", Saved::default());
        u.answered(T0, Answer::Latest { version: v("1.2.0"), installable: true }, false);
        assert_eq!(u.saved.installable_text(), "1");
        // as the runner keeps it in kv, and reads it at the next launch
        let s = &u.saved;
        let (checked, newest) = (s.checked_at.map(|c| c.to_string()), s.latest.as_ref().map(|v| v.to_string()));
        let saved = Saved::read(checked.as_deref(), newest.as_deref(), None, Some(s.installable_text()));
        let after = Updates { has_key: true, ..Updates::new(v("1.1.0"), T0 + H, saved, Timing::DAILY) };
        assert_eq!(after.to_value(), json!({ "state": "newer", "version": "1.2.0", "installable": true }));
        // a check that finds no archive (or nothing published) forgets it
        u.answered(T0 + 24 * H, latest("1.2.0"), false);
        assert_eq!(u.saved.installable_text(), "");
        u.answered(T0 + 24 * H, Answer::Latest { version: v("1.2.0"), installable: true }, false);
        u.answered(T0 + 48 * H, Answer::NoRelease, false);
        assert!(!u.saved.installable);
        // from before APP-10: nothing stored, not installable
        assert!(!Saved::read(None, Some("1.2.0"), None, None).installable);
    }

    #[test]
    fn an_install_goes_once_and_says_how_far_it_has_come() {
        let ready = Answer::Latest { version: v("1.2.0"), installable: true };
        let mut u = updates("1.1.0", Saved::default());
        u.answered(T0, ready.clone(), false);
        assert_eq!(u.install(), Some(v("1.2.0")));
        assert_eq!(u.to_value(), json!({ "state": "downloading", "version": "1.2.0" }));
        assert_eq!(u.install(), None, "again while it downloads: nothing");
        u.checking();
        u.answered(T0, ready.clone(), false);
        assert_eq!(u.to_value()["state"], "downloading", "a check meanwhile doesn't hide it");
        u.progress(Some("ready"), None);
        assert_eq!(u.install(), None, "nor once it's ready");
        u.progress(None, Some("signature"));
        assert_eq!(u.to_value()["state"], "ready", "late news is ignored");

        for (error, state) in [
            ("download", "install-failed"),
            ("signature", "install-failed"),
            ("bundle", "install-failed"),
            ("unwritable", "by-hand"),
        ] {
            let mut u = updates("1.1.0", Saved::default());
            u.answered(T0, ready.clone(), false);
            u.install();
            u.progress(Some("downloading"), None);
            assert_eq!(u.to_value()["state"], "downloading");
            u.progress(None, Some(error));
            assert_eq!(u.to_value(), json!({ "state": state, "version": "1.2.0" }), "{error}");
            assert!(!u.restart_due(false));
            // a check by hand after it shows its answer, and the install can be tried again
            u.checking();
            assert_eq!(u.to_value(), json!({ "state": "checking" }));
            u.answered(T0, ready.clone(), true);
            assert_eq!(u.install(), Some(v("1.2.0")));
        }
    }

    #[test]
    fn the_update_key_is_built_in() {
        // the raw 32 bytes in base64: 44 characters, one `=` of padding (release.md; the release's signing step checks
        // each archive against it)
        assert_eq!(UPDATE_KEY.len(), 44);
        assert!(UPDATE_KEY.ends_with('=') && !UPDATE_KEY.ends_with("=="));
        let mut u = Updates::new(v("1.1.0"), T0, Saved::default(), Timing::DAILY);
        u.answered(T0, Answer::Latest { version: v("1.2.0"), installable: true }, false);
        assert!(u.installable(), "this build offers installable versions");
    }

    #[test]
    fn only_an_app_bundle_is_replaced_and_hand_tests_never_replace_one_in_applications() {
        let p = Path::new;
        assert_eq!(bundle_of(p("/Applications/sustau.app/Contents/MacOS/sustau")), Some(p("/Applications/sustau.app")));
        assert_eq!(bundle_of(p("/tmp/t/My sustau.app/Contents/MacOS/sustau")), Some(p("/tmp/t/My sustau.app")));
        assert_eq!(bundle_of(p("/Users/me/sustau/target/debug/sustau")), None, "a debug build: nothing to replace");
        assert_eq!(bundle_of(p("/tmp/sustau.app/sustau")), None);
        assert_eq!(bundle_of(p("sustau")), None);

        assert!(may_replace(p("/Applications/sustau.app"), false), "a real launch may update itself");
        for bundle in
            ["/Applications/sustau.app", "/Applications/Utilities/sustau.app", "/Users/me/Applications/sustau.app"]
        {
            assert!(!may_replace(p(bundle), true), "{bundle}");
        }
        assert!(may_replace(p("/private/tmp/scratch/rc1/sustau.app"), true));
        assert!(may_replace(p("/tmp/Applications.app"), true), "only a folder named Applications counts");
    }
}
