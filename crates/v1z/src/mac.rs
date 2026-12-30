use objc2::{MainThreadMarker, MainThreadOnly, msg_send};
use objc2_app_kit::{NSAutoresizingMaskOptions, NSView};
use objc2_foundation::{NSActivityOptions, NSNumber, NSProcessInfo, NSString, NSURL, NSURLRequest};
use objc2_web_kit::{WKWebView, WKWebViewConfiguration};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

/// Keep macOS from slowing the show to a crawl when its window is covered, and
/// the display from going to sleep under it.
pub fn stay_awake() {
    let options = NSActivityOptions::UserInitiated | NSActivityOptions::LatencyCritical | NSActivityOptions::IdleDisplaySleepDisabled;
    let activity = NSProcessInfo::processInfo().beginActivityWithOptions_reason(options, &NSString::from_str("drawing the show"));
    std::mem::forget(activity);
}

fn view(window: &Window) -> anyhow::Result<&NSView> {
    let RawWindowHandle::AppKit(handle) = window.window_handle()?.as_raw() else {
        anyhow::bail!("no AppKit view in the window");
    };
    // ! winit keeps its view alive for as long as the window, and this runs on its thread.
    Ok(unsafe { handle.ns_view.cast().as_ref() })
}

/// Give the page a key the window heard, unless a click already moved the
/// keyboard to the page and it heard the key itself.
pub fn press(window: &Window, key: &str) {
    let Ok(view) = view(window) else { return };
    let ours = view.window().and_then(|w| w.firstResponder()).is_some_and(|r| std::ptr::addr_eq(&*r, view));
    let page = view.subviews().firstObject().and_then(|v| v.downcast::<WKWebView>().ok());
    if let (true, Some(page), Ok(key)) = (ours, page, serde_json::to_string(key)) {
        let script = format!("dispatchEvent(new KeyboardEvent('keydown', {{ key: {key} }}))");
        unsafe { page.evaluateJavaScript_completionHandler(&NSString::from_str(&script), None) };
    }
}

/// Lay a web page over the window's picture; the picture shows wherever the
/// page draws nothing.
pub fn lay_over(window: &Window, page: &str) -> anyhow::Result<()> {
    let mtm = MainThreadMarker::new().ok_or_else(|| anyhow::anyhow!("the window is made on the main thread"))?;
    let view = view(window)?;
    let url = NSURL::URLWithString(&NSString::from_str(page)).ok_or_else(|| anyhow::anyhow!("bad page {page}"))?;
    unsafe {
        let web = WKWebView::initWithFrame_configuration(WKWebView::alloc(mtm), view.bounds(), &WKWebViewConfiguration::new(mtm));
        web.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable);
        let _: () = msg_send![&web, setValue: &*NSNumber::new_bool(false), forKey: &*NSString::from_str("drawsBackground")];
        web.loadRequest(&NSURLRequest::requestWithURL(&url));
        view.addSubview(&web);
        web.setWantsLayer(true);
        // ! wgpu's layer is not a view's, so AppKit does not order it below this one by itself.
        if let Some(layer) = web.layer() {
            layer.setZPosition(1.0);
        }
    }
    Ok(())
}
