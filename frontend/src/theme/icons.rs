//! Lucide icons (ISC licence, `icons/LICENSE`), embedded. Only the icons the application uses.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IconName {
    Dashboard,
    Calendar,
    Plus,
    Sadaqah,
    Transfer,
    Settings,
    Users,
    Shield,
    Audit,
    ChangeLog,
    Backups,
    SignOut,
    ChevronDown,
    ChevronUp,
    ChevronLeft,
    ChevronRight,
    Close,
    Check,
    Error,
    Info,
    Warning,
    Search,
    Filter,
    Download,
    Upload,
    Trash,
    Edit,
    More,
    User,
    Key,
    Spinner,
    Menu,
    Save,
    Reset,
    Book,
    Lock,
    Eye,
    Sort,
    Phone,
    Copy,
    Refresh,
}

macro_rules! icon_bytes {
    ($file:literal) => {
        include_bytes!(concat!("icons/", $file, ".svg")) as &'static [u8]
    };
}

impl IconName {
    pub fn svg(self) -> &'static [u8] {
        match self {
            Self::Dashboard => icon_bytes!("layout-dashboard"),
            Self::Calendar => icon_bytes!("calendar-days"),
            Self::Plus => icon_bytes!("plus"),
            Self::Sadaqah => icon_bytes!("hand-coins"),
            Self::Transfer => icon_bytes!("arrow-left-right"),
            Self::Settings => icon_bytes!("settings"),
            Self::Users => icon_bytes!("users"),
            Self::Shield => icon_bytes!("shield-check"),
            Self::Audit => icon_bytes!("scroll-text"),
            Self::ChangeLog => icon_bytes!("history"),
            Self::Backups => icon_bytes!("archive"),
            Self::SignOut => icon_bytes!("log-out"),
            Self::ChevronDown => icon_bytes!("chevron-down"),
            Self::ChevronUp => icon_bytes!("chevron-up"),
            Self::ChevronLeft => icon_bytes!("chevron-left"),
            Self::ChevronRight => icon_bytes!("chevron-right"),
            Self::Close => icon_bytes!("x"),
            Self::Check => icon_bytes!("check"),
            Self::Error => icon_bytes!("circle-alert"),
            Self::Info => icon_bytes!("info"),
            Self::Warning => icon_bytes!("triangle-alert"),
            Self::Search => icon_bytes!("search"),
            Self::Filter => icon_bytes!("filter"),
            Self::Download => icon_bytes!("download"),
            Self::Upload => icon_bytes!("upload"),
            Self::Trash => icon_bytes!("trash-2"),
            Self::Edit => icon_bytes!("pencil"),
            Self::More => icon_bytes!("ellipsis"),
            Self::User => icon_bytes!("user"),
            Self::Key => icon_bytes!("key-round"),
            Self::Spinner => icon_bytes!("loader"),
            Self::Menu => icon_bytes!("menu"),
            Self::Save => icon_bytes!("save"),
            Self::Reset => icon_bytes!("rotate-ccw"),
            Self::Book => icon_bytes!("book-open"),
            Self::Lock => icon_bytes!("lock"),
            Self::Eye => icon_bytes!("eye"),
            Self::Sort => icon_bytes!("arrow-up-down"),
            Self::Phone => icon_bytes!("smartphone"),
            Self::Copy => icon_bytes!("copy"),
            Self::Refresh => icon_bytes!("refresh-cw"),
        }
    }

    /// Plain words for screen readers and tooltips.
    pub fn name(self) -> &'static str {
        match self {
            Self::Dashboard => "Dashboard",
            Self::Calendar => "Calendar",
            Self::Plus => "Add",
            Self::Sadaqah => "Sadaqah",
            Self::Transfer => "Import and export",
            Self::Settings => "Settings",
            Self::Users => "People",
            Self::Shield => "Security",
            Self::Audit => "Audit log",
            Self::ChangeLog => "Change log",
            Self::Backups => "Backups",
            Self::SignOut => "Sign out",
            Self::ChevronDown => "Open",
            Self::ChevronUp => "Close",
            Self::ChevronLeft => "Previous",
            Self::ChevronRight => "Next",
            Self::Close => "Close",
            Self::Check => "Done",
            Self::Error => "Error",
            Self::Info => "Information",
            Self::Warning => "Warning",
            Self::Search => "Search",
            Self::Filter => "Filters",
            Self::Download => "Download",
            Self::Upload => "Upload",
            Self::Trash => "Delete",
            Self::Edit => "Edit",
            Self::More => "More actions",
            Self::User => "Person",
            Self::Key => "Password",
            Self::Spinner => "Loading",
            Self::Menu => "Menu",
            Self::Save => "Save",
            Self::Reset => "Reset",
            Self::Book => "Book",
            Self::Lock => "Locked",
            Self::Eye => "View",
            Self::Sort => "Sort",
            Self::Phone => "Phone",
            Self::Copy => "Copy",
            Self::Refresh => "Refresh",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_is_a_real_svg() {
        let all = [
            IconName::Dashboard,
            IconName::Calendar,
            IconName::Plus,
            IconName::Sadaqah,
            IconName::Transfer,
            IconName::Settings,
            IconName::Users,
            IconName::Shield,
            IconName::Audit,
            IconName::ChangeLog,
            IconName::Backups,
            IconName::SignOut,
            IconName::ChevronDown,
            IconName::ChevronUp,
            IconName::ChevronLeft,
            IconName::ChevronRight,
            IconName::Close,
            IconName::Check,
            IconName::Error,
            IconName::Info,
            IconName::Warning,
            IconName::Search,
            IconName::Filter,
            IconName::Download,
            IconName::Upload,
            IconName::Trash,
            IconName::Edit,
            IconName::More,
            IconName::User,
            IconName::Key,
            IconName::Spinner,
            IconName::Menu,
            IconName::Save,
            IconName::Reset,
            IconName::Book,
            IconName::Lock,
            IconName::Eye,
            IconName::Sort,
            IconName::Phone,
            IconName::Copy,
            IconName::Refresh,
        ];
        for i in all {
            let svg = std::str::from_utf8(i.svg()).expect("utf8");
            assert!(svg.contains("<svg") && svg.contains("currentColor"), "{i:?}");
            assert!(!i.name().is_empty());
        }
    }
}
