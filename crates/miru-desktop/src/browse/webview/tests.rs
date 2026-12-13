//! Opt-in, real Windows GPUI HWND + WebView2 smoke. The only document is a
//! static string with no scripts or subresources; no website, account or
//! production browser profile is used. Never pass a user URL to this test.
use super::*;
use crate::browse::{Action, Target};
use crate::{Command, Desktop, Edit, Model, bindings};
use gpui::{AppContext, AsyncApp, WindowBounds, WindowHandle, WindowOptions, px, size};
use std::{cell::Cell, path::Path, rc::Rc, time::Duration};

const MARK: &str = "MiruSync inline fixture";
const HTML: &str = r#"<!doctype html><meta http-equiv="Content-Security-Policy"
    content="default-src 'none'"><title>MiruSync inline fixture</title><p>Offline test</p>"#;
const CLOSED: &str = "Native smoke window closed early";

fn fixture(
    window: &Window,
    path: &Path,
    alerts: Sender<&'static str>,
    loaded: Rc<Cell<bool>>,
) -> Result<Box<dyn Child>, &'static str> {
    let mut profile = WebContext::new(Some(path.to_owned()));
    // NavigateToString uses about:blank; the public allowlist is *not* widened.
    let page = child_builder(window, &mut profile, alerts, |url| url == "about:blank")
        .with_javascript_disabled()
        .with_document_title_changed_handler(move |title| {
            if title == MARK {
                loaded.set(true);
            }
        })
        .with_html(HTML);
    let view = mount(window, page)?;
    let site = Site {
        view,
        _profile: profile,
    };
    site.resize(window)?;
    let actual = site.view.bounds().map_err(|_| "No child bounds")?;
    let scale = f64::from(window.scale_factor());
    let pos = actual.position.to_logical::<f64>(scale);
    let size = actual.size.to_logical::<f64>(scale);
    if pos.x.abs() > 1.
        || (pos.y - f64::from(TOOLBAR)).abs() > 1.
        || size.width < 1.
        || size.height < 1.
    {
        return Err("Child is empty or obscures the native toolbar");
    }
    Ok(Box::new(site))
}

async fn exercise(
    window: WindowHandle<Desktop>,
    profile: &Path,
    cx: &mut AsyncApp,
) -> Result<(), &'static str> {
    for pass in 1..=2 {
        let loaded = Rc::new(Cell::new(false));
        window
            .update(cx, |ui, w, cx| {
                ui.act(Command::OpenBrowse(ui.model.selected), w, cx);
                ui.browse_with(Action::Open(Target::Home), w, cx, |window, _, alerts| {
                    fixture(window, profile, alerts, loaded.clone())
                });
                let pane = ui.browse.pane.as_ref().ok_or("No browser panel")?;
                if pane.page.is_none() {
                    eprintln!("WebView2 child open failed: {:?}", pane.message);
                    return Err("Cannot attach native WebView2 child");
                }
                Ok(())
            })
            .map_err(|_| CLOSED)??;
        // Keep the STA message pump running while WebView2 delivers callbacks.
        for _ in 0..300 {
            if loaded.get() {
                break;
            }
            cx.background_executor()
                .timer(Duration::from_millis(50))
                .await;
        }
        if !loaded.get() {
            return Err("WebView2 did not load the local document within 15 seconds");
        }
        window
            .update(cx, |ui, w, cx| {
                ui.act(Command::Browse(Action::ChoosePage), w, cx);
                let pane = ui.browse.pane.as_ref().ok_or("Browser vanished")?;
                if pane.page.is_none()
                    || pane.message.is_none()
                    || !pane.input.read(cx).text().is_empty()
                {
                    return Err("A local test document must not become a public link");
                }
                ui.act(Command::Browse(Action::Close), w, cx);
                if ui.browse.pane.is_some()
                    || !ui.browse.links.is_empty()
                    || !ui
                        .model
                        .events_since(0)
                        .map_err(|_| "Cannot read local history")?
                        .is_empty()
                    || ui.model.selected().is_none_or(|e| e.watched)
                {
                    return Err("Close did not restore the unwatched local card");
                }
                Ok(())
            })
            .map_err(|_| CLOSED)??;
        println!(
            "MiruBrowse local child pass {pass}: loaded, bounded, rejected local link, closed"
        );
    }
    Ok(())
}

#[test]
#[ignore = "requires native Windows GUI and Microsoft Edge WebView2 Runtime"]
fn local_child_smoke() {
    assert!(
        std::env::var_os("WEBVIEW2_USER_DATA_FOLDER").is_none(),
        "Run on a disposable Windows runner without a WebView2 profile override"
    );
    let version = wry::webview_version().expect("WebView2 Runtime is required");
    assert!(!version.trim().is_empty());
    let profile = tempfile::tempdir().unwrap();
    let root = profile.path().join("fixture");
    let path = Path::new(":memory:");
    let mut model = Model::open(path).unwrap();
    model.save(Edit::Add, "Moon Show E12").unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    gpui_platform::application().run(move |cx| {
        bindings(cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::centered(None, size(px(800.), px(520.)), cx)),
            ..Default::default()
        };
        let opening = cx.open_window(options, move |w, cx| {
            cx.new(|cx| Desktop::new(model, path, w, cx))
        });
        cx.spawn(async move |cx| {
            let outcome = match opening.await {
                Ok(window) => exercise(window, &root, cx).await,
                Err(_) => Err("Failed to create native GPUI window"),
            };
            let _ = tx.send(outcome);
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
    rx.try_recv()
        .expect("Windows event loop exited without a result")
        .expect("Local WebView2 smoke failed");
    println!("MIRUBROWSE_LOCAL_SMOKE_PASS WebView2 {version}");
}
