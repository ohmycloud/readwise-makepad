//! Desktop EPUB / PDF file picker bridge (macOS, Windows, Linux).
//!
//! Makepad's current `SelectFileDialog` operation is still a placeholder on
//! desktop platforms, so ReadWise opens each OS's native multi-select file
//! chooser without blocking the UI thread and reports selected paths back via
//! `DesktopImportAction`.

#[cfg(target_os = "macos")]
use makepad_apple_sys::*;
use makepad_widgets::Cx;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, PartialEq, Eq)]
pub enum DesktopImportAction {
    Picked(Vec<String>),
    Cancelled,
    Error(String),
}

static PICKER_OPEN: AtomicBool = AtomicBool::new(false);

fn filter_supported_paths<I, S>(raw: I) -> DesktopImportAction
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut paths = Vec::new();
    for item in raw {
        let trimmed = item.as_ref().trim();
        if trimmed.is_empty() {
            continue;
        }
        if readwise_core::books::supported_format(std::path::Path::new(trimmed)).is_some() {
            paths.push(trimmed.to_string());
        }
    }
    if paths.is_empty() {
        DesktopImportAction::Error("没有选择 EPUB / PDF 文件".to_string())
    } else {
        DesktopImportAction::Picked(paths)
    }
}

#[cfg(any(target_os = "windows", target_os = "linux", test))]
fn parse_picker_output(stdout: &str) -> DesktopImportAction {
    filter_supported_paths(stdout.lines())
}

#[cfg(target_os = "macos")]
unsafe fn selected_epub_paths(panel: ObjcId) -> DesktopImportAction {
    let filenames: ObjcId = msg_send![panel, filenames];
    if filenames == nil {
        return DesktopImportAction::Error("文件选择器没有返回路径".to_string());
    }
    let count: usize = msg_send![filenames, count];
    let mut raw = Vec::with_capacity(count);
    for index in 0..count {
        let path: ObjcId = msg_send![filenames, objectAtIndex: index];
        if path != nil {
            raw.push(nsstring_to_string(path));
        }
    }
    filter_supported_paths(raw)
}

/// Opens a native, multi-select EPUB / PDF file picker.
///
/// Results arrive as `DesktopImportAction`. Selected files remain owned by
/// the user; unlike iOS/Android import mode, the caller must not delete these
/// sources.
#[cfg(target_os = "macos")]
pub fn open_epub_picker(title: &str, prompt: &str) -> Result<(), String> {
    if PICKER_OPEN.swap(true, Ordering::AcqRel) {
        return Err("文件选择器已经打开".to_string());
    }
    let title = title.to_string();
    let prompt = prompt.to_string();
    unsafe {
        let block = objc_block!(move || {
            open_epub_picker_on_main_thread(&title, &prompt);
        });
        let main_queue: ObjcId = msg_send![class!(NSOperationQueue), mainQueue];
        if main_queue == nil {
            PICKER_OPEN.store(false, Ordering::Release);
            return Err("无法取得 macOS 主队列".to_string());
        }
        let _: () = msg_send![main_queue, addOperationWithBlock: &block];
    }
    Ok(())
}

#[cfg(target_os = "macos")]
unsafe fn open_epub_picker_on_main_thread(title: &str, prompt: &str) {
    let app: ObjcId = msg_send![class!(NSApplication), sharedApplication];
    let mut window: ObjcId = msg_send![app, keyWindow];
    if window == nil {
        window = msg_send![app, mainWindow];
    }
    if window == nil {
        PICKER_OPEN.store(false, Ordering::Release);
        Cx::post_action(DesktopImportAction::Error("无法找到书库窗口".to_string()));
        return;
    }
    let panel: ObjcId = msg_send![class!(NSOpenPanel), openPanel];
    if panel == nil {
        PICKER_OPEN.store(false, Ordering::Release);
        Cx::post_action(DesktopImportAction::Error(
            "无法创建 macOS 文件选择器".to_string(),
        ));
        return;
    }

    let _: () = msg_send![panel, setCanChooseFiles: YES];
    let _: () = msg_send![panel, setCanChooseDirectories: NO];
    let _: () = msg_send![panel, setAllowsMultipleSelection: YES];
    let _: () = msg_send![panel, setAllowsOtherFileTypes: NO];
    let _: () = msg_send![panel, setResolvesAliases: YES];
    let _: () = msg_send![panel, setTitle: str_to_nsstring(title)];
    let _: () = msg_send![panel, setPrompt: str_to_nsstring(prompt)];

    // `setAllowedFileTypes:` is deprecated by newer SDKs but remains
    // available at runtime across every macOS version supported by the
    // locked Makepad revision, without adding a UniformTypeIdentifiers
    // framework dependency.
    let types = [str_to_nsstring("epub"), str_to_nsstring("pdf")];
    let file_types: ObjcId =
        msg_send![class!(NSArray), arrayWithObjects: types.as_ptr() count: types.len()];
    let _: () = msg_send![panel, setAllowedFileTypes: file_types];

    // The callback can run after this function returns. Keep the panel
    // alive until its result has been copied into an owned action.
    let _: ObjcId = msg_send![panel, retain];
    let panel_addr = panel as usize;
    let window_addr = window as usize;
    let completion = objc_block!(move |response: i64| {
        let panel = panel_addr as ObjcId;
        let window = window_addr as ObjcId;
        let action = if response == 1 {
            unsafe { selected_epub_paths(panel) }
        } else {
            DesktopImportAction::Cancelled
        };
        unsafe {
            // AppKit may call this while the sheet is still onscreen.
            // Dismiss it before returning key focus to Makepad's window.
            let _: () = msg_send![panel, orderOut: nil];
            let visible: BOOL = msg_send![window, isVisible];
            if visible == YES {
                let _: () = msg_send![window, makeKeyAndOrderFront: nil];
            }
        }
        PICKER_OPEN.store(false, Ordering::Release);
        Cx::post_action(action);
        let _: () = unsafe { msg_send![panel, autorelease] };
    });
    let _: () = msg_send![panel, beginSheetModalForWindow: window completionHandler: &completion];
}

#[cfg(target_os = "linux")]
pub fn open_epub_picker(title: &str, _prompt: &str) -> Result<(), String> {
    if PICKER_OPEN.swap(true, Ordering::AcqRel) {
        return Err("文件选择器已经打开".to_string());
    }
    let title = title.to_string();
    std::thread::Builder::new()
        .name("readwise-linux-picker".into())
        .spawn(move || {
            let action = run_linux_picker(&title);
            PICKER_OPEN.store(false, Ordering::Release);
            Cx::post_action(action);
        })
        .map_err(|error| {
            PICKER_OPEN.store(false, Ordering::Release);
            error.to_string()
        })?;
    Ok(())
}

#[cfg(target_os = "linux")]
fn run_linux_picker(title: &str) -> DesktopImportAction {
    use std::process::Command;

    let zenity = Command::new("zenity")
        .args([
            "--file-selection",
            "--multiple",
            "--separator=\n",
            "--title",
            title,
            "--file-filter=EPUB / PDF | *.epub *.EPUB *.pdf *.PDF",
        ])
        .output();
    match zenity {
        Ok(out) => {
            if out.status.success() {
                return parse_picker_output(&String::from_utf8_lossy(&out.stdout));
            }
            if out.status.code() == Some(1) {
                return DesktopImportAction::Cancelled;
            }
        }
        Err(err) if err.kind() != std::io::ErrorKind::NotFound => {
            return DesktopImportAction::Error(err.to_string());
        }
        Err(_) => {}
    }

    let start_dir = std::env::var("HOME")
        .ok()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| ".".to_string());
    let kdialog = Command::new("kdialog")
        .args([
            "--getopenfilename",
            "--multiple",
            "--separate-output",
            "--title",
            title,
            &start_dir,
            "*.epub *.EPUB *.pdf *.PDF | Books (EPUB, PDF)",
        ])
        .output();
    match kdialog {
        Ok(out) => {
            if out.status.success() {
                parse_picker_output(&String::from_utf8_lossy(&out.stdout))
            } else if out.status.code() == Some(1) {
                DesktopImportAction::Cancelled
            } else {
                DesktopImportAction::Error(String::from_utf8_lossy(&out.stderr).trim().to_string())
            }
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => DesktopImportAction::Error(
            "未检测到 zenity 或 kdialog；请安装其中之一，或直接拖入 EPUB / PDF 文件".to_string(),
        ),
        Err(err) => DesktopImportAction::Error(err.to_string()),
    }
}

#[cfg(target_os = "windows")]
pub fn open_epub_picker(title: &str, _prompt: &str) -> Result<(), String> {
    if PICKER_OPEN.swap(true, Ordering::AcqRel) {
        return Err("文件选择器已经打开".to_string());
    }
    let title = title.to_string();
    std::thread::Builder::new()
        .name("readwise-windows-picker".into())
        .spawn(move || {
            let action = run_windows_picker(&title);
            PICKER_OPEN.store(false, Ordering::Release);
            Cx::post_action(action);
        })
        .map_err(|error| {
            PICKER_OPEN.store(false, Ordering::Release);
            error.to_string()
        })?;
    Ok(())
}

#[cfg(target_os = "windows")]
fn run_windows_picker(title: &str) -> DesktopImportAction {
    use std::process::Command;

    const SCRIPT: &str = r#"
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
Add-Type -AssemblyName System.Windows.Forms
$dlg = New-Object System.Windows.Forms.OpenFileDialog
$dlg.Title = $env:READWISE_PICKER_TITLE
$dlg.Filter = 'Books (*.epub;*.pdf)|*.epub;*.pdf'
$dlg.Multiselect = $true
if ($dlg.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {
    foreach ($f in $dlg.FileNames) { [Console]::WriteLine($f) }
    exit 0
}
exit 1
"#;
    match Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-STA", "-Command", SCRIPT])
        .env("READWISE_PICKER_TITLE", title)
        .output()
    {
        Ok(out) => {
            if out.status.success() {
                parse_picker_output(&String::from_utf8_lossy(&out.stdout))
            } else if out.status.code() == Some(1) {
                DesktopImportAction::Cancelled
            } else {
                let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                DesktopImportAction::Error(if err.is_empty() {
                    "无法打开 Windows 文件选择器".to_string()
                } else {
                    err
                })
            }
        }
        Err(err) => DesktopImportAction::Error(err.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picker_output_keeps_only_epub_and_pdf_and_handles_unicode() {
        let out = "/tmp/三体.epub\r\n/tmp/notes.txt\n/Users/me/Paper.PDF\n  \n";
        assert_eq!(
            parse_picker_output(out),
            DesktopImportAction::Picked(vec![
                "/tmp/三体.epub".to_string(),
                "/Users/me/Paper.PDF".to_string(),
            ])
        );
    }

    #[test]
    fn picker_output_rejects_unsupported_only_selection() {
        assert!(matches!(
            parse_picker_output("/tmp/readme.md\n/tmp/cover.png\n"),
            DesktopImportAction::Error(_)
        ));
    }
}
