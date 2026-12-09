//! Help: the user guide is the project's GitHub wiki (the `wiki/` folder,
//! published by `.github/workflows/wiki.yml`). The ⚙ menu, F1 and the (?)
//! buttons in the windows open a page of it in the browser.

type CmdResult<T> = Result<T, String>;

/// The wiki's address.
const WIKI: &str = "https://github.com/dkallenberg/EpiscoPresenter/wiki";

/// The address of a wiki page (`Prayer-List`, `Bulletin-and-Script#reading-texts`),
/// or of the wiki's Home for none. Only page names and section anchors
/// (letters, digits, `-`, `#`) are taken, so nothing else can be opened.
fn page_url(page: Option<&str>) -> CmdResult<String> {
    match page.map(str::trim).filter(|p| !p.is_empty()) {
        None => Ok(WIKI.into()),
        Some(p) if p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '#') => Ok(format!("{WIKI}/{p}")),
        Some(p) => Err(format!("not a page of the guide: {p}")),
    }
}

/// Opens a page of the user guide in the browser.
#[tauri::command]
pub fn open_help(page: Option<String>) -> CmdResult<()> {
    crate::drive::open_browser(&page_url(page.as_deref())?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_pages_of_the_guide_are_opened() {
        assert_eq!(page_url(None).unwrap(), WIKI);
        assert_eq!(page_url(Some("Prayer-List")).unwrap(), format!("{WIKI}/Prayer-List"));
        assert_eq!(
            page_url(Some("Bulletin-and-Script#reading-texts")).unwrap(),
            format!("{WIKI}/Bulletin-and-Script#reading-texts")
        );
        assert!(page_url(Some("../../evil")).is_err());
        assert!(page_url(Some("x?y=1")).is_err());
    }
}
