use crate::{
    assets::{BadgeFormat, FILE_LIMIT, file_format},
    localization::AppError,
};
use objc2::runtime::AnyObject;
use objc2::{MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSApplication, NSPasteboard, NSView, NSWorkspace};
use objc2_foundation::{MainThreadMarker, NSArray, NSObject, NSString, NSURL};
use std::{path::PathBuf, sync::OnceLock};
static APP: OnceLock<tauri::AppHandle> = OnceLock::new();

#[tauri::command]
pub fn open_project_github() -> Result<(), crate::localization::AppError> {
    open_url("https://github.com/draph/dimple-mac")
}

pub(crate) fn open_url(value: &str) -> Result<(), crate::localization::AppError> {
    let url = NSURL::URLWithString(&NSString::from_str(value))
        .ok_or_else(|| crate::localization::AppError::reason("about_error", "open"))?;
    if NSWorkspace::sharedWorkspace().openURL(&url) {
        Ok(())
    } else {
        Err(crate::localization::AppError::reason("about_error", "open"))
    }
}

fn release_tag(value: &str) -> Option<&str> {
    let body = value.strip_prefix('v').unwrap_or(value);
    let mut parts = body.split('.');
    for _ in 0..3 {
        let part = parts.next()?;
        if part.is_empty()
            || part.len() > 10
            || (part.len() > 1 && part.starts_with('0'))
            || !part.bytes().all(|byte| byte.is_ascii_digit())
            || part.parse::<u32>().is_err()
        {
            return None;
        }
    }
    parts.next().is_none().then_some(value)
}

#[tauri::command]
pub fn open_releases(tag: Option<String>) -> Result<(), crate::localization::AppError> {
    let url = match tag {
        Some(tag) => format!(
            "https://github.com/draph/dimple-mac/releases/tag/{}",
            release_tag(&tag)
                .ok_or_else(|| crate::localization::AppError::reason("about_error", "open"))?
        ),
        None => "https://github.com/draph/dimple-mac/releases".to_owned(),
    };
    open_url(&url)
}

pub fn finder_is_frontmost() -> bool {
    NSWorkspace::sharedWorkspace()
        .frontmostApplication()
        .and_then(|a| a.bundleIdentifier())
        .is_some_and(|s| s.to_string() == "com.apple.finder")
}
fn file_path(
    value: Option<&NSString>,
    index: usize,
) -> Result<PathBuf, crate::localization::AppError> {
    if value.is_some_and(|value| value.len() > 1024 * 1024) {
        return Err(crate::localization::AppError::reason(
            "invalid_input",
            "budget",
        ));
    }
    value
        .and_then(NSURL::URLWithString)
        .filter(|url| {
            url.isFileURL()
                && url
                    .host()
                    .is_none_or(|host| host.is_empty() || host.to_string() == "localhost")
        })
        .and_then(|url| url.path())
        .map(|path| PathBuf::from(path.to_string()))
        .filter(|path| path.is_absolute())
        .ok_or_else(|| {
            crate::localization::AppError::reason("invalid_input", "file_url")
                .param("index", index + 1)
        })
}
pub enum ClipboardBadge {
    File(PathBuf),
    Bytes { format: BadgeFormat, data: Vec<u8> },
}

pub fn read_clipboard_badge() -> Result<ClipboardBadge, AppError> {
    let empty = || AppError::reason("asset_error", "clipboardEmpty");
    let items = NSPasteboard::generalPasteboard()
        .pasteboardItems()
        .ok_or_else(empty)?;
    if items.len() != 1 {
        return Err(empty());
    }
    clipboard_item(&items.objectAtIndex(0))
}

fn clipboard_item(item: &objc2_app_kit::NSPasteboardItem) -> Result<ClipboardBadge, AppError> {
    if let Some(url) = item.stringForType(&NSString::from_str("public.file-url"))
        && let Ok(path) = file_path(Some(&url), 0)
        && file_format(&path).is_some()
    {
        return Ok(ClipboardBadge::File(path));
    }
    for (kind, format) in [
        ("public.svg-image", BadgeFormat::Svg),
        ("public.utf8-plain-text", BadgeFormat::Svg),
        ("public.png", BadgeFormat::Png),
        ("public.jpeg", BadgeFormat::Jpeg),
        ("public.tiff", BadgeFormat::Tiff),
    ] {
        let Some(bytes) = item.dataForType(&NSString::from_str(kind)) else {
            continue;
        };
        if bytes.len() > FILE_LIMIT {
            return Err(AppError::reason("asset_error", "size"));
        }
        let data = bytes.to_vec();
        if kind == "public.utf8-plain-text" {
            let Ok(text) = std::str::from_utf8(&data) else {
                continue;
            };
            let text = text.trim_start_matches('\u{feff}').trim_start();
            if !text.starts_with("<svg") && !text.starts_with("<?xml") {
                continue;
            }
        }
        if !data.is_empty() {
            return Ok(ClipboardBadge::Bytes { format, data });
        }
    }
    Err(AppError::reason("asset_error", "clipboardEmpty"))
}

fn paths(board: &NSPasteboard) -> Vec<Result<PathBuf, crate::localization::AppError>> {
    // Finder supplies file URLs; never split or trim decoded filesystem paths.
    let mut paths = Vec::new();
    if let Some(items) = board.pasteboardItems() {
        if items.len() > 4096 {
            return vec![Err(crate::localization::AppError::reason(
                "invalid_input",
                "budget",
            ))];
        }
        let mut length = 0usize;
        for (index, item) in items.iter().enumerate() {
            let value = item.stringForType(&NSString::from_str("public.file-url"));
            length = length.saturating_add(value.as_ref().map_or(0, |value| value.len()));
            if length > 1024 * 1024 {
                return vec![Err(crate::localization::AppError::reason(
                    "invalid_input",
                    "budget",
                ))];
            }
            paths.push(file_path(value.as_deref(), index));
        }
    }
    paths
}
define_class!(
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    struct Service;
    impl Service {
        #[unsafe(method(folderify:userData:error:))]
        fn serve(&self, board: &NSPasteboard, _data: Option<&NSString>, _error: *mut *mut NSString) {
            if let Some(app) = APP.get() { crate::entry::receive_native(app, "service", paths(board)); }
        }
    }
);
define_class!(
    #[unsafe(super = NSView)]
    #[thread_kind = MainThreadOnly]
    struct DropView;
    impl DropView {
        #[unsafe(method(hitTest:))]
        fn hit_test(&self, _point: objc2_foundation::NSPoint) -> Option<&NSView> { None }
        #[unsafe(method(draggingEntered:))]
        fn entered(&self, _sender: &AnyObject) -> usize { 1 }
        #[unsafe(method(performDragOperation:))]
        fn perform(&self, sender: &AnyObject) -> bool {
            // SAFETY: AppKit supplies an NSDraggingInfo object for this selector.
            let board: objc2::rc::Retained<NSPasteboard> = unsafe { msg_send![sender, draggingPasteboard] };
            if let Some(app) = APP.get() { crate::entry::receive_native(app, "tray-drop", paths(&board)); }
            true
        }
    }
);
pub fn install(app: &tauri::AppHandle, tray: &tauri::tray::TrayIcon) -> tauri::Result<()> {
    let _ = APP.set(app.clone());
    let mtm = MainThreadMarker::new().expect("Native setup requires main thread");
    // SAFETY: Service is an NSObject subclass with a valid default initializer.
    let service: objc2::rc::Retained<Service> = unsafe { msg_send![Service::alloc(mtm), init] };
    unsafe {
        NSApplication::sharedApplication(mtm).setServicesProvider(Some(&service));
    }
    objc2_app_kit::NSUpdateDynamicServices();
    tray.with_inner_tray_icon(|tray| {
        let mtm = MainThreadMarker::new().unwrap();
        if let Some(item) = tray.ns_status_item()
            && let Some(button) = item.button(mtm)
        {
            // SAFETY: The view is initialized on the main thread; the button retains it.
            let view: objc2::rc::Retained<DropView> =
                unsafe { msg_send![DropView::alloc(mtm), initWithFrame: button.bounds()] };
            view.registerForDraggedTypes(&NSArray::from_retained_slice(&[NSString::from_str(
                "public.file-url",
            )]));
            button.addSubview(&view);
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clipboard_prefers_file_then_svg_then_bitmap_and_ignores_plain_text() {
        use ClipboardBadge::*;
        let item = objc2_app_kit::NSPasteboardItem::new();
        let set = |kind: &str, data: &[u8]| {
            assert!(item.setData_forType(
                &objc2_foundation::NSData::with_bytes(data),
                &NSString::from_str(kind)
            ))
        };
        set("public.utf8-plain-text", b"hello");
        assert_eq!(
            clipboard_item(&item).err().unwrap().params["reason"],
            "clipboardEmpty"
        );
        set("public.tiff", b"tiff");
        set("public.jpeg", b"jpeg");
        set("public.png", b"png");
        assert!(matches!(
            clipboard_item(&item),
            Ok(Bytes {
                format: BadgeFormat::Png,
                ..
            })
        ));
        set("public.utf8-plain-text", b"  <svg/>");
        assert!(matches!(
            clipboard_item(&item),
            Ok(Bytes {
                format: BadgeFormat::Svg,
                ..
            })
        ));
        set("public.file-url", b"file://remote/tmp/badge.png");
        assert!(matches!(
            clipboard_item(&item),
            Ok(Bytes {
                format: BadgeFormat::Svg,
                ..
            })
        ));
        set("public.file-url", b"file:///tmp/badge.PNG");
        assert!(matches!(clipboard_item(&item), Ok(File(_))));
    }

    #[test]
    fn release_tags_accept_only_plain_versions() {
        for value in ["v1.0.0", "1.2.3", "4294967295.0.0"] {
            assert_eq!(release_tag(value), Some(value));
        }
        for value in [
            "",
            "v",
            "v1.0",
            "1.2.3.4",
            "v01.0.0",
            "v1.0.0-beta",
            "v1.0.0/..",
            "4294967296.0.0",
            "vv1.0.0",
            " 1.0.0",
        ] {
            assert_eq!(release_tag(value), None, "{value}");
        }
    }

    #[test]
    fn native_file_urls_preserve_paths_and_report_each_invalid_item() {
        objc2::rc::autoreleasepool(|_| {
            let path = "/tmp/ 中文\nquote\"\\ space ";
            let url = NSURL::fileURLWithPath(&NSString::from_str(path));
            let value = url.absoluteString().unwrap();
            assert_eq!(file_path(Some(&value), 0).unwrap(), PathBuf::from(path));
            for value in [
                None,
                Some(NSString::from_str("https://example.com/file")),
                Some(NSString::from_str("file://remote.example/tmp/folder")),
                Some(NSString::from_str("not a file URL")),
            ] {
                let error = file_path(value.as_deref(), 2).unwrap_err();
                assert_eq!(error.params["reason"], "file_url");
                assert_eq!(error.params["index"], 3);
            }
        });
    }
}
