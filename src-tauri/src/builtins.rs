pub const BUILTINS: &[(&str, &[u8])] = &[
    ("code", include_bytes!("../../src/assets/code.svg")),
    ("terminal", include_bytes!("../../src/assets/terminal.svg")),
    ("database", include_bytes!("../../src/assets/database.svg")),
    ("branch", include_bytes!("../../src/assets/branch.svg")),
    ("bug", include_bytes!("../../src/assets/bug.svg")),
    ("wrench", include_bytes!("../../src/assets/wrench.svg")),
    ("hammer", include_bytes!("../../src/assets/hammer.svg")),
    ("scissors", include_bytes!("../../src/assets/scissors.svg")),
    ("ruler", include_bytes!("../../src/assets/ruler.svg")),
    ("key", include_bytes!("../../src/assets/key.svg")),
    ("arrow-up", include_bytes!("../../src/assets/arrow-up.svg")),
    (
        "arrow-down",
        include_bytes!("../../src/assets/arrow-down.svg"),
    ),
    (
        "arrow-left",
        include_bytes!("../../src/assets/arrow-left.svg"),
    ),
    (
        "arrow-right",
        include_bytes!("../../src/assets/arrow-right.svg"),
    ),
    ("refresh", include_bytes!("../../src/assets/refresh.svg")),
    ("play", include_bytes!("../../src/assets/play.svg")),
    ("pause", include_bytes!("../../src/assets/pause.svg")),
    ("music", include_bytes!("../../src/assets/music.svg")),
    ("camera", include_bytes!("../../src/assets/camera.svg")),
    (
        "microphone",
        include_bytes!("../../src/assets/microphone.svg"),
    ),
    ("document", include_bytes!("../../src/assets/document.svg")),
    ("book", include_bytes!("../../src/assets/book.svg")),
    ("bookmark", include_bytes!("../../src/assets/bookmark.svg")),
    ("notebook", include_bytes!("../../src/assets/notebook.svg")),
    ("archive", include_bytes!("../../src/assets/archive.svg")),
    (
        "briefcase",
        include_bytes!("../../src/assets/briefcase.svg"),
    ),
    ("calendar", include_bytes!("../../src/assets/calendar.svg")),
    ("clock", include_bytes!("../../src/assets/clock.svg")),
    (
        "checklist",
        include_bytes!("../../src/assets/checklist.svg"),
    ),
    ("inbox", include_bytes!("../../src/assets/inbox.svg")),
    ("palette", include_bytes!("../../src/assets/palette.svg")),
    ("pen", include_bytes!("../../src/assets/pen.svg")),
    ("layers", include_bytes!("../../src/assets/layers.svg")),
    ("image", include_bytes!("../../src/assets/image.svg")),
    ("sparkles", include_bytes!("../../src/assets/sparkles.svg")),
    ("cloud", include_bytes!("../../src/assets/cloud.svg")),
    ("globe", include_bytes!("../../src/assets/globe.svg")),
    ("download", include_bytes!("../../src/assets/download.svg")),
    ("upload", include_bytes!("../../src/assets/upload.svg")),
    ("link", include_bytes!("../../src/assets/link.svg")),
    ("lock", include_bytes!("../../src/assets/lock.svg")),
    ("shield", include_bytes!("../../src/assets/shield.svg")),
    ("eye", include_bytes!("../../src/assets/eye.svg")),
    (
        "fingerprint",
        include_bytes!("../../src/assets/fingerprint.svg"),
    ),
    ("vault", include_bytes!("../../src/assets/vault.svg")),
    ("wallet", include_bytes!("../../src/assets/wallet.svg")),
    ("receipt", include_bytes!("../../src/assets/receipt.svg")),
    ("chart", include_bytes!("../../src/assets/chart.svg")),
    ("tag", include_bytes!("../../src/assets/tag.svg")),
    (
        "shopping-bag",
        include_bytes!("../../src/assets/shopping-bag.svg"),
    ),
    ("user", include_bytes!("../../src/assets/user.svg")),
    ("users", include_bytes!("../../src/assets/users.svg")),
    ("mail", include_bytes!("../../src/assets/mail.svg")),
    ("chat", include_bytes!("../../src/assets/chat.svg")),
    (
        "megaphone",
        include_bytes!("../../src/assets/megaphone.svg"),
    ),
    ("home", include_bytes!("../../src/assets/home.svg")),
    ("star", include_bytes!("../../src/assets/star.svg")),
    ("heart", include_bytes!("../../src/assets/heart.svg")),
    ("gamepad", include_bytes!("../../src/assets/gamepad.svg")),
    ("plane", include_bytes!("../../src/assets/plane.svg")),
];

pub fn builtin(id: &str) -> Option<&'static [u8]> {
    BUILTINS
        .iter()
        .find(|(key, _)| *key == id)
        .map(|(_, bytes)| *bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_matches_embedded_assets_and_every_icon_normalizes() {
        let catalog: Vec<serde_json::Value> =
            serde_json::from_str(include_str!("../../src/assets/icons.json")).unwrap();
        assert_eq!(catalog.len(), 60);
        assert_eq!(catalog.len(), BUILTINS.len());
        for (icon, &(embedded_id, bytes)) in catalog.iter().zip(BUILTINS) {
            let id = icon["id"].as_str().unwrap();
            assert_eq!(id, embedded_id);
            assert_eq!(builtin(id), Some(bytes));
            assert_eq!(
                bytes,
                std::fs::read(format!(
                    "{}/../src/assets/{id}.svg",
                    env!("CARGO_MANIFEST_DIR")
                ))
                .unwrap()
            );
            let mask = crate::assets::svg_mask(bytes).unwrap();
            assert!(mask.width > 0 && mask.width <= 1024);
            assert!(mask.height > 0 && mask.height <= 1024);
            assert!(!mask.opaque);
            assert_eq!(icon["source"], format!("src/assets/{id}.svg"));
        }
        assert!(builtin("../../arbitrary.svg").is_none());
    }
}
