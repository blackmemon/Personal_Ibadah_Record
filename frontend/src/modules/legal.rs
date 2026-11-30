//! The three legal pages every project carries. Plain words, written for a personal, self-hosted tool.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Privacy,
    Terms,
    Cookies,
}

impl Page {
    pub const ALL: [Page; 3] = [Page::Privacy, Page::Terms, Page::Cookies];

    pub fn path(self) -> &'static str {
        match self {
            Page::Privacy => "/legal/privacy",
            Page::Terms => "/legal/terms",
            Page::Cookies => "/legal/cookies",
        }
    }

    pub fn from_path(path: &str) -> Option<Page> {
        Page::ALL.into_iter().find(|p| p.path() == path.trim_end_matches('/'))
    }

    pub fn title(self) -> &'static str {
        match self {
            Page::Privacy => "Privacy notice",
            Page::Terms => "Terms of use",
            Page::Cookies => "Cookie notice",
        }
    }

    pub fn paragraphs(self) -> &'static [&'static str] {
        match self {
            Page::Privacy => &[
                "Personal Ibadah Record stores the prayer days and sadaqah months you enter, your settings, and your account (a user name and a password that is stored only as a one-way hash).",
                "Everything is kept in the database of the installation you are using. Nothing is sent to other companies, and the app loads no outside scripts, fonts or trackers.",
                "Administrators can see who signed in and which actions were taken (the audit log and the change log). They cannot read your records, and notes and amounts are never written to those logs.",
                "Your records are kept until you delete them. You can download them at any time and delete all of them from Import and export. An administrator can also delete your records and close your account.",
                "Backups of the database are made every day and contain your records. They are not encrypted, so the person running the installation must keep them safe.",
            ],
            Page::Terms => &[
                "This is a personal tracking tool. It does not give religious rulings or advice.",
                "You are responsible for keeping your password and your recovery codes safe. Turn on two-step verification to protect your account better.",
                "The software is open source under the MIT licence and comes without warranty. Keep your own copy of anything you cannot afford to lose.",
            ],
            Page::Cookies => &[
                "The app uses two cookies, both strictly necessary: one keeps you signed in, and one protects the sign-in form from forged requests.",
                "Both are set by this installation only, are not readable by scripts, and are removed when you sign out or they expire. There are no analytics or advertising cookies, so there is nothing to opt out of.",
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_have_distinct_paths_and_text() {
        for p in Page::ALL {
            assert_eq!(Page::from_path(p.path()), Some(p));
            assert!(!p.paragraphs().is_empty() && p.paragraphs().iter().all(|t| t.len() > 40));
        }
        assert_eq!(Page::from_path("/legal/privacy/"), Some(Page::Privacy));
        assert_eq!(Page::from_path("/legal/other"), None);
    }
}
