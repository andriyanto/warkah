//! Which app an installer or an update works on.

/// The app, as its releases know it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct App {
    /// Machine name: repo, binary, package and asset stem (`warkah`).
    pub id: &'static str,
    /// Display name (`Warkah`).
    pub name: &'static str,
    /// What it's for, in a few words (English). Written into the menu entries installers add.
    pub tagline: &'static str,
    /// GitHub `owner/repo`. Releases are only ever downloaded from this repository.
    pub repo: &'static str,
    /// Older names its release assets may carry (Warkah shipped as WordKu until 2.1.0).
    pub former_ids: &'static [&'static str],
    /// Older display names its installers registered (Warkah's MSI said WordKu until 2.1.0).
    pub former_names: &'static [&'static str],
    /// Its 128 px PNG icon, for the menu entry written beside an AppImage. `None`: no icon.
    pub icon_png: Option<&'static [u8]>,
    /// Its accent colour (sRGB), for the update prompt's buttons and highlights: the app's brand
    /// colour, `None`: the default blue.
    pub accent: Option<[u8; 3]>,
    /// The colour of its windows' headers in the light theme (sRGB). `None`: the card's own white.
    pub header: Option<[u8; 3]>,
    /// Who makes it, shown as "by <developer>" in the update prompt. [`DEVELOPER`] unless the app
    /// says otherwise.
    pub developer: &'static str,
}

/// Who makes the app, unless it says otherwise.
pub const DEVELOPER: &str = "andriyanto";

impl App {
    /// An app with no former names and no icon.
    pub const fn new(id: &'static str, name: &'static str, tagline: &'static str, repo: &'static str) -> Self {
        Self { id, name, tagline, repo, former_ids: &[], former_names: &[], icon_png: None, accent: None, header: None, developer: DEVELOPER }
    }

    pub fn releases_url(&self) -> String {
        format!("https://github.com/{}/releases", self.repo)
    }

    pub fn repo_url(&self) -> String {
        format!("https://github.com/{}", self.repo)
    }

    /// Asset stems this app's releases may use, current first.
    pub fn stems(&self) -> impl Iterator<Item = &'static str> + '_ {
        std::iter::once(self.id).chain(self.former_ids.iter().copied())
    }

    /// Display names this app's installers may have registered, current first.
    pub fn names(&self) -> impl Iterator<Item = &'static str> + '_ {
        std::iter::once(self.name).chain(self.former_names.iter().copied())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn former_names_follow_the_current_one() {
        let pdf = App { former_ids: &["wordku"], former_names: &["WordKu"], ..App::new("warkah", "Warkah", "PDFs", "andriyanto/warkah-release") };
        assert_eq!(pdf.stems().collect::<Vec<_>>(), ["warkah", "wordku"]);
        assert_eq!(pdf.names().collect::<Vec<_>>(), ["Warkah", "WordKu"]);
        assert_eq!(pdf.releases_url(), "https://github.com/andriyanto/warkah-release/releases");
    }
}
