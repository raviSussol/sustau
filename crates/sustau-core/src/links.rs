//! APP-13: the Help menu's and About's links. Each is built here, from the one repository address and the running
//! version, so the UI asks for a link only by its name and nothing can open another address.

use crate::i18n::Text;

/// The project's repository: the one place its address is written.
pub const REPO: &str = "https://github.com/raviSussol/sustau";

/// The only Macs sustau is built for ([ADR 0007](../../../specs/decisions/0007-apple-silicon-only.md)).
pub const ARCH: &str = "Apple silicon";

/// A link the Help menu and About offer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Link {
    /// `docs/user-guide.md` at this version's tag.
    Guide,
    /// This version's release.
    Notes,
    /// A new issue, its body filled in.
    Issue,
    /// The repository.
    Repo,
    /// APP-14: the newer release a check found (*What's new*); not in the Help menu.
    Latest,
}

impl Link {
    /// The Help menu's, in its order.
    pub const ALL: [Link; 4] = [Link::Guide, Link::Notes, Link::Issue, Link::Repo];

    /// The link with this name (`guide`, `notes`, `issue`, `repo`, `latest`), or `None`.
    pub fn parse(name: &str) -> Option<Link> {
        Link::ALL.into_iter().chain([Link::Latest]).find(|l| l.name() == name)
    }

    /// What the UI and the menu's IDs (`link:<name>`) call it.
    pub fn name(self) -> &'static str {
        match self {
            Link::Guide => "guide",
            Link::Notes => "notes",
            Link::Issue => "issue",
            Link::Repo => "repo",
            Link::Latest => "latest",
        }
    }

    /// As the Help menu and About show it, to be put into words (APP-11).
    pub fn label(self) -> Text {
        Text::new(match self {
            Link::Guide => "link.guide",
            Link::Notes => "link.notes",
            Link::Issue => "link.issue",
            Link::Repo => "link.repo",
            Link::Latest => "link.latest",
        })
    }

    /// Whether a separator comes before it in the Help menu.
    pub fn starts_group(self) -> bool {
        self == Link::Repo
    }

    /// Its address, for the app at `version` (e.g. `1.0.0-rc.2`; its tag is `v1.0.0-rc.2`) on `os`, the macOS version
    /// as the system words it (only the issue uses it). For [`Link::Latest`], `version` is the newer release's.
    pub fn url(self, version: &str, os: Option<&str>) -> String {
        match self {
            Link::Guide => format!("{REPO}/blob/v{version}/docs/user-guide.md"),
            Link::Notes | Link::Latest => format!("{REPO}/releases/tag/v{version}"),
            Link::Issue => format!("{REPO}/issues/new?body={}", encode(&issue_body(version, os))),
            Link::Repo => REPO.to_string(),
        }
    }
}

/// A new issue's body: a short template, then what it's running on. The person sees and can change all of it before
/// submitting.
pub fn issue_body(version: &str, os: Option<&str>) -> String {
    // macOS words it "Version 26.1 (Build 25B78)"
    let os = os.map(|s| s.trim().trim_start_matches("Version ").trim()).filter(|s| !s.is_empty());
    let os = os.map_or_else(|| "macOS".to_string(), |s| format!("macOS {s}"));
    format!(
        "**What happened?**\n\n\n**What did you expect?**\n\n\n**Steps to reproduce**\n\n\n---\nsustau {version} · {os} · {ARCH}\n"
    )
}

/// Percent-encode for a query value: everything but the unreserved characters (RFC 3986), as UTF-8 bytes.
pub fn encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Proves APP-13 AC1.
    #[test]
    fn links_point_at_this_version_and_the_issue_body_is_encoded() {
        let os = Some("Version 26.1 (Build 25B78)");
        assert_eq!(
            Link::Guide.url("1.0.0-rc.2", os),
            "https://github.com/raviSussol/sustau/blob/v1.0.0-rc.2/docs/user-guide.md"
        );
        assert_eq!(Link::Notes.url("1.0.0", os), "https://github.com/raviSussol/sustau/releases/tag/v1.0.0");
        assert_eq!(Link::Repo.url("1.0.0", os), "https://github.com/raviSussol/sustau");
        assert_eq!(Link::Latest.url("1.1.0", os), "https://github.com/raviSussol/sustau/releases/tag/v1.1.0");

        let body = issue_body("1.0.0-rc.2", os);
        assert!(body.starts_with("**What happened?**"));
        assert!(body.ends_with("sustau 1.0.0-rc.2 · macOS 26.1 (Build 25B78) · Apple silicon\n"), "{body}");
        assert!(issue_body("1.0.0", None).contains("sustau 1.0.0 · macOS · Apple silicon"));

        let issue = Link::Issue.url("1.0.0-rc.2", os);
        let (base, query) = issue.split_once('?').unwrap();
        assert_eq!(base, "https://github.com/raviSussol/sustau/issues/new");
        let value = query.strip_prefix("body=").unwrap();
        assert_eq!(value, encode(&body));
        // nothing a URL reads specially survives unencoded
        assert!(value.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._~%".contains(&b)), "{value}");
        assert!(value.contains("sustau%201.0.0-rc.2%20%C2%B7%20macOS%2026.1%20%28Build%2025B78%29"), "{value}");
        assert!(value.starts_with("%2A%2AWhat%20happened%3F%2A%2A%0A"));
        assert_eq!(encode("a b&c=d#e/f?é"), "a%20b%26c%3Dd%23e%2Ff%3F%C3%A9");
    }

    /// Proves APP-13 AC2.
    #[test]
    fn only_known_names_have_a_link() {
        assert_eq!(Link::parse("latest"), Some(Link::Latest));
        assert!(!Link::ALL.contains(&Link::Latest), "What's new isn't in the Help menu");
        for l in Link::ALL {
            assert_eq!(Link::parse(l.name()), Some(l));
            assert!(l.url("1.0.0", None).starts_with("https://github.com/raviSussol/sustau"));
        }
        for name in ["", "Guide", "https://example.com", "guide ", "link:guide", "../repo"] {
            assert_eq!(Link::parse(name), None, "{name}");
        }
        assert_eq!(Link::ALL.iter().filter(|l| l.starts_group()).collect::<Vec<_>>(), [&Link::Repo]);
    }
}
