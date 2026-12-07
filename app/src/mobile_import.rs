//! iOS EPUB / PDF document picker bridge.
//!
//! The Makepad file-dialog operation is not implemented on iOS, so the app owns
//! this small UIKit bridge until the platform crate exposes a real picker event.
//! Under `makepad-hal`, `App::handle_event` runs on the `makepad-app` thread,
//! so presentation is dispatched onto `NSOperationQueue.mainQueue`.

use makepad_apple_sys::*;
use makepad_widgets::Cx;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::OnceLock;

#[derive(Debug)]
pub enum IosImportAction {
    Picked(Vec<String>),
    Cancelled,
    Error(String),
}

static DELEGATE_CLASS: OnceLock<usize> = OnceLock::new();
static PICKER_OPEN: AtomicBool = AtomicBool::new(false);
static ACTIVE_DELEGATE: AtomicUsize = AtomicUsize::new(0);

fn release_active_delegate() {
    let delegate = ACTIVE_DELEGATE.swap(0, Ordering::AcqRel) as ObjcId;
    if delegate != nil {
        unsafe {
            // Balance `new` after the delegate callback has returned. Releasing
            // immediately from inside its own method can deallocate the receiver
            // before Objective-C finishes unwinding that invocation.
            let _: () = msg_send![delegate, autorelease];
        }
    }
    PICKER_OPEN.store(false, Ordering::Release);
}

fn delegate_class() -> *const Class {
    *DELEGATE_CLASS.get_or_init(|| {
        let mut decl = ClassDecl::new("ReadWiseDocumentPickerDelegate", class!(NSObject))
            .expect("failed to declare document picker delegate");
        if let Some(protocol) = Protocol::get("UIDocumentPickerDelegate") {
            decl.add_protocol(protocol);
        }

        extern "C" fn did_pick_documents(_: &Object, _: Sel, _: ObjcId, urls: ObjcId) {
            let mut paths = Vec::new();
            unsafe {
                let count: usize = msg_send![urls, count];
                for index in 0..count {
                    let url: ObjcId = msg_send![urls, objectAtIndex: index];
                    let path: ObjcId = msg_send![url, path];
                    if path != nil {
                        let path = nsstring_to_string(path);
                        if readwise_core::books::supported_format(std::path::Path::new(&path))
                            .is_some()
                        {
                            paths.push(path);
                        }
                    }
                }
            }
            release_active_delegate();
            Cx::post_action(if paths.is_empty() {
                IosImportAction::Error("没有选择 EPUB / PDF 文件".to_string())
            } else {
                IosImportAction::Picked(paths)
            });
        }

        extern "C" fn picker_cancelled(_: &Object, _: Sel, _: ObjcId) {
            release_active_delegate();
            Cx::post_action(IosImportAction::Cancelled);
        }

        unsafe {
            decl.add_method(
                sel!(documentPicker: didPickDocumentsAtURLs:),
                did_pick_documents as extern "C" fn(&Object, Sel, ObjcId, ObjcId),
            );
            decl.add_method(
                sel!(documentPickerWasCancelled:),
                picker_cancelled as extern "C" fn(&Object, Sel, ObjcId),
            );
        }
        decl.register() as *const Class as usize
    }) as *const Class
}

unsafe fn present_epub_picker_on_main_thread() {
    let window = crate::ios_scene::active_key_window();
    if window == nil {
        PICKER_OPEN.store(false, Ordering::Release);
        Cx::post_action(IosImportAction::Error("无法取得 iOS 主窗口".to_string()));
        return;
    }
    let mut presenter: ObjcId = msg_send![window, rootViewController];
    if presenter == nil {
        PICKER_OPEN.store(false, Ordering::Release);
        Cx::post_action(IosImportAction::Error(
            "无法取得 iOS 主视图控制器".to_string(),
        ));
        return;
    }
    loop {
        let presented: ObjcId = msg_send![presenter, presentedViewController];
        if presented == nil {
            break;
        }
        presenter = presented;
    }

    let types = [
        str_to_nsstring("org.idpf.epub-container"),
        str_to_nsstring("com.adobe.pdf"),
    ];
    let document_types: ObjcId =
        msg_send![class!(NSArray), arrayWithObjects: types.as_ptr() count: types.len()];
    let picker: ObjcId = msg_send![class!(UIDocumentPickerViewController), alloc];
    // UIDocumentPickerModeImport = 0. The older initializer remains available
    // on every iOS version supported by Makepad and avoids a hard dependency
    // on the newer UniformTypeIdentifiers framework.
    let picker: ObjcId = msg_send![picker, initWithDocumentTypes: document_types inMode: 0i64];
    if picker == nil {
        PICKER_OPEN.store(false, Ordering::Release);
        Cx::post_action(IosImportAction::Error(
            "无法创建 iOS 文件选择器".to_string(),
        ));
        return;
    }
    let delegate: ObjcId = msg_send![delegate_class(), new];
    ACTIVE_DELEGATE.store(delegate as usize, Ordering::Release);
    let _: () = msg_send![picker, setDelegate: delegate];
    let _: () = msg_send![picker, setAllowsMultipleSelection: YES];
    let _: () = msg_send![presenter, presentViewController: picker animated: YES completion: nil];
    let _: () = msg_send![picker, release];
}

/// Presents a Files picker in import mode on the UIKit main queue. In that
/// mode iOS gives the app a private copy, so the importer can read it after
/// the picker is dismissed.
pub fn open_epub_picker() -> Result<(), String> {
    if PICKER_OPEN.swap(true, Ordering::AcqRel) {
        return Err("文件选择器已经打开".to_string());
    }

    unsafe {
        let block = objc_block!(move || {
            present_epub_picker_on_main_thread();
        });
        let main_queue: ObjcId = msg_send![class!(NSOperationQueue), mainQueue];
        if main_queue == nil {
            PICKER_OPEN.store(false, Ordering::Release);
            return Err("无法取得 iOS 主队列".to_string());
        }
        let _: () = msg_send![main_queue, addOperationWithBlock: &block];
    }
    Ok(())
}
