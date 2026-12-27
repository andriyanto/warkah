//! Whether this copy came from the Microsoft Store (`packaging/msix`).
//!
//! The Store installs and updates Warkah itself, so that copy doesn't look for releases on
//! GitHub, and Windows knows it by its package instead of by what the MSI registers.

use std::path::Path;

/// Warkah's page in the Microsoft Store (its Store ID, from Partner Center).
pub const PAGE: &str = "https://apps.microsoft.com/detail/9PJCKBZF2HKK";

/// Every MSIX package has this file at its root, beside the program; no other package of ours has.
const MANIFEST: &str = "AppxManifest.xml";

/// Whether the running program is the one in the Store package.
pub fn is_store_copy() -> bool {
    cfg!(windows) && std::env::current_exe().ok().and_then(|exe| exe.parent().map(is_package)).unwrap_or(false)
}

/// Whether `folder` is the root of an MSIX package.
fn is_package(folder: &Path) -> bool {
    folder.join(MANIFEST).is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str = include_str!("../../../packaging/msix/AppxManifest.xml.in");

    /// The values of every `<tag>value</tag>` in `xml`, in order.
    fn values<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
        xml.split(&format!("<{tag}>")).skip(1).filter_map(|rest| rest.split('<').next()).collect()
    }

    #[test]
    fn a_folder_with_a_package_manifest_is_the_store_copy() {
        let dir = std::env::temp_dir().join(format!("warkah-store-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(!is_package(&dir), "an MSI or portable folder");
        std::fs::write(dir.join(MANIFEST), "<Package/>").unwrap();
        assert!(is_package(&dir));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The Store refuses a package whose identity isn't the one Partner Center assigned.
    #[test]
    fn the_manifest_has_the_identity_partner_center_assigned() {
        assert!(SOURCE.contains(r#"Name="AndriYanto.Warkah""#));
        assert!(SOURCE.contains(r#"Publisher="CN=7D79760E-39CC-4AD2-9E33-EBEBF2CB8C99""#));
        assert_eq!(values(SOURCE, "PublisherDisplayName"), ["Andri Yanto"]);
        // The fourth part of the version is the Store's own and must be 0.
        assert!(SOURCE.contains(r#"Version="@VERSION@.0""#));
    }

    /// The Store copy opens the same file types as the MSI's.
    #[test]
    fn the_manifest_registers_the_file_types_the_installer_does() {
        let wxs = include_str!("../../../packaging/windows/warkah.wxs");
        let mut installer: Vec<&str> = wxs
            .split(r#"Key="Software\Classes\"#)
            .skip(1)
            .filter_map(|r| r.split_once(r"\OpenWithProgids").map(|(ext, _)| ext))
            .filter(|e| e.starts_with('.') && !e.contains('"'))
            .collect();
        let mut package = values(SOURCE, "uap:FileType");
        installer.sort_unstable();
        installer.dedup();
        package.sort_unstable();
        assert!(!installer.is_empty());
        assert_eq!(package, installer);
    }

    /// The installer's last page offers to launch Warkah unticked: the box's property is not
    /// given a value there, and the button starts the app only when the person ticked it.
    #[test]
    fn the_installer_offers_to_launch_the_app_unticked() {
        let wxs = include_str!("../../../packaging/windows/warkah.wxs");
        assert!(
            wxs.contains(r#"Property="WIXUI_EXITDIALOGOPTIONALCHECKBOX" CheckBoxValue="1" Text="{\CraftScopeText}&amp;Jalankan Warkah sekarang""#),
            "the box is offered"
        );
        assert!(!wxs.contains(r#"<Property Id="WIXUI_EXITDIALOGOPTIONALCHECKBOX""#), "and nothing ticks it beforehand");
        assert!(wxs.contains(r#"Value="LaunchWarkah" Order="1" Condition="WIXUI_EXITDIALOGOPTIONALCHECKBOX = 1 AND NOT Installed""#));
    }

    /// The last page is the installer's own: it takes the place of WiX's, says how to support
    /// Warkah with the wallets and the name About > Dukungan shows, and its picture carries
    /// the QRIS code. Text beside the code ends before the code begins.
    #[test]
    fn the_installer_ends_on_the_page_about_support() {
        let wxs = include_str!("../../../packaging/windows/warkah.wxs");
        assert!(wxs.contains(r#"<Show Dialog="WarkahExitDlg" OnExit="success" />"#), "it is the page shown at the end");
        assert!(!wxs.contains(r#"Dialog="ExitDialog""#), "nothing is wired to the page it replaces");
        let page = wxs.split(r#"<Dialog Id="WarkahExitDlg""#).nth(1).and_then(|rest| rest.split("</Dialog>").next()).expect("the page");
        assert!(page.contains(r#"Type="Bitmap" X="0" Y="0" Width="370" Height="234" TabSkip="no" Text="WarkahExitBmp""#));
        assert!(wxs.contains(r#"<Binary Id="WarkahExitBmp" SourceFile="$(sys.SOURCEFILEDIR)art\exit.bmp" />"#));
        for (_, number) in warkah_ui_egui::support::WALLETS {
            assert!(page.contains(&format!("}}{number}\"")), "the number {number} is the app's");
        }
        assert!(page.contains(&format!("a.n. {}", warkah_ui_egui::support::ACCOUNT_NAME)));
        // The code starts at 222 dialog units (296 px of 493 over 370 units); the lines beside it,
        // from 100 units down, end at 217.
        let beside = page.lines().filter(|l| l.contains(r#"Id="Support"#)).collect::<Vec<_>>();
        assert_eq!(beside.len(), 6);
        assert!(beside.iter().all(|l| l.contains(r#"X="135""#) && l.contains(r#"Width="82""#)), "{beside:?}");
        assert_eq!(bmp_shape(include_bytes!("../../../packaging/windows/art/exit.bmp")), (493, 312, 24));
    }

    /// Width, height and bits per pixel of a Windows bitmap file.
    fn bmp_shape(bytes: &[u8]) -> (u32, u32, u16) {
        assert_eq!(&bytes[..2], b"BM", "a BMP file");
        let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        (word(18), word(22), u16::from_le_bytes(bytes[28..30].try_into().unwrap()))
    }

    /// The installer's pages carry Warkah's pictures, not WiX's red ones: the panel with the icon
    /// on the first page, the strip on the progress page, and the panel alone on the two
    /// pages of our own. Each is a 24-bit bitmap of the size its page shows.
    #[test]
    fn the_installer_pages_show_the_warkah_panel() {
        let wxs = include_str!("../../../packaging/windows/warkah.wxs");
        let policy = include_str!("../../../packaging/windows/install-policy.wxi");
        assert!(wxs.contains(r#"<WixVariable Id="WixUIDialogBmp" Value="$(sys.SOURCEFILEDIR)art\dialog.bmp" />"#));
        assert!(wxs.contains(r#"<WixVariable Id="WixUIBannerBmp" Value="$(sys.SOURCEFILEDIR)art\banner.bmp" />"#));
        assert!(wxs.contains(r#"<Binary Id="WarkahSideBmp" SourceFile="$(sys.SOURCEFILEDIR)art\side.bmp" />"#));
        let panel = r#"<Control Id="SideArt" Type="Bitmap" X="0" Y="0" Width="120" Height="220" TabSkip="no" Text="WarkahSideBmp" />"#;
        for (name, page) in [("shortcuts", wxs), ("who it is installed for", policy)] {
            assert_eq!(page.matches(panel).count(), 1, "the page about {name} has the panel");
            // Nothing of the page starts under the panel, which is 120 units wide.
            assert!(
                !page.contains(r#"Type="Text" X="20""#)
                    && !page.contains(r#"Type="CheckBox" X="20""#)
                    && !page.contains(r#"Type="RadioButtonGroup" X="20""#),
                "{name}"
            );
        }
        assert_eq!(bmp_shape(include_bytes!("../../../packaging/windows/art/dialog.bmp")), (493, 312, 24));
        assert_eq!(bmp_shape(include_bytes!("../../../packaging/windows/art/banner.bmp")), (493, 58, 24));
        assert_eq!(bmp_shape(include_bytes!("../../../packaging/windows/art/side.bmp")), (160, 293, 24));
    }
}
