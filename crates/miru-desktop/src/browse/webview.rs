//! Windows-only WebView2 child. Own both objects for exactly the life of the
//! page, in declaration order (Wry closes its controller before the context).
use super::{Child, Link, Nav, Sender, TOOLBAR, Window, link::allowed_navigation};
use wry::dpi::{LogicalPosition, LogicalSize};
use wry::{NewWindowResponse, PermissionResponse, Rect, WebContext, WebView, WebViewBuilder};

const UNAVAILABLE: &str = "WebView2 could not start. Check the Microsoft Edge WebView2 Runtime or use your system browser.";
const BLOCKED: &str =
    "Only public SIMKL media pages open here. Use your browser for sign-in and other sites.";
const FAILED: &str = "Navigation failed. Retry or open the original link in your browser.";

struct Site {
    view: WebView,
    _profile: WebContext,
}

fn bounds(w: &Window) -> Rect {
    let size = w.viewport_size();
    Rect {
        position: LogicalPosition::new(0., TOOLBAR).into(),
        size: LogicalSize::new(
            f32::from(size.width).max(1.),
            (f32::from(size.height) - TOOLBAR).max(1.),
        )
        .into(),
    }
}

pub(super) fn open(
    window: &Window,
    link: &Link,
    alerts: Sender<&'static str>,
) -> Result<Box<dyn Child>, &'static str> {
    if !wry::webview_version().is_ok_and(|v| !v.trim().is_empty()) {
        return Err(UNAVAILABLE);
    }
    // Never use the executable directory, a library's directory, the default
    // browser profile, or the profile for SIMKL API authorization.
    let base = std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or("No per-user WebView2 folder is available. Use your system browser.")?;
    let mut profile = WebContext::new(Some(base.join("MiruSync").join("MiruBrowse").join("SIMKL")));
    let page =
        child_builder(window, &mut profile, alerts, allowed_navigation).with_url(link.as_str());
    let view = mount(window, page)?;
    Ok(Box::new(Site {
        view,
        _profile: profile,
    }))
}

fn child_builder<'a>(
    window: &Window,
    profile: &'a mut WebContext,
    alerts: Sender<&'static str>,
    allow: fn(&str) -> bool,
) -> WebViewBuilder<'a> {
    let popups = alerts.clone();
    WebViewBuilder::new_with_web_context(profile)
        .with_bounds(bounds(window))
        .with_visible(false)
        .with_focused(false)
        .with_devtools(false)
        .with_hotkeys_zoom(true)
        .with_general_autofill_enabled(false)
        .with_clipboard(false)
        .with_drag_drop_handler(|_| true)
        .with_permission_handler(|_| PermissionResponse::Deny)
        .with_download_started_handler(|_, _| false)
        .with_new_window_req_handler(move |_, _| {
            let _ = popups.try_send(BLOCKED);
            NewWindowResponse::Deny
        })
        .with_navigation_handler(move |url| {
            let allowed = allow(&url);
            if !allowed {
                let _ = alerts.try_send(BLOCKED);
            }
            allowed
        })
}

fn mount<'a>(window: &'a Window, page: WebViewBuilder<'a>) -> Result<WebView, &'static str> {
    let view = page.build_as_child(window).map_err(|_| UNAVAILABLE)?;
    view.set_visible(true).map_err(|_| UNAVAILABLE)?;
    Ok(view)
}

impl Child for Site {
    fn public_page(&self) -> Option<Link> {
        Link::from_public_media(self.view.url().ok()?)
    }

    fn navigate(&self, command: Nav) -> Result<(), &'static str> {
        match command {
            Nav::Reload => self.view.reload(),
            Nav::Back if self.view.can_go_back().map_err(|_| FAILED)? => self.view.go_back(),
            Nav::Forward if self.view.can_go_forward().map_err(|_| FAILED)? => {
                self.view.go_forward()
            }
            Nav::Back => return Err("You are at the first page."),
            Nav::Forward => return Err("You are at the latest page."),
        }
        .map_err(|_| FAILED)
    }

    fn resize(&self, window: &Window) -> Result<(), &'static str> {
        self.view
            .set_bounds(bounds(window))
            .map_err(|_| UNAVAILABLE)
    }
}

#[cfg(test)]
mod tests;
