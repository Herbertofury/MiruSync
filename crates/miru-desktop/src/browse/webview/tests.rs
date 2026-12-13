//! Opt-in, real Windows GPUI HWND + WebView2 smoke. The only document is a
//! static string with no scripts or subresources; no website, account or
//! production browser profile is used. Never pass a user URL to this test.
use super::*;
use crate::browse::{Action, Target};
use crate::{Command, Desktop, Edit, Model, bindings};
use gpui::{AppContext, AsyncApp, WindowBounds, WindowHandle, WindowOptions, px, size};
use std::{
    borrow::Cow,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use wry::{
    PageLoadEvent,
    http::{Method, Request, Response},
};

// Wry 0.58.2 maps this virtual URL to a WebResourceRequested filter on
// Windows. No server, socket, website, or production navigation exception.
const SOURCE: &str = "mirutest://localhost/index.html";
const WINDOWS_URL: &str = "http://mirutest.localhost/index.html";
const MARK: &str = "MiruSync inline fixture";
const HTML: &str = r#"<!doctype html><meta http-equiv="Content-Security-Policy"
    content="default-src 'none'"><title>MiruSync inline fixture</title><p>Offline test</p>"#;
const CLOSED: &str = "Native smoke window closed early";

#[derive(Default, Debug)]
struct Evidence {
    served: AtomicBool,
    started: AtomicBool,
    finished: AtomicBool,
    title: AtomicBool,
}

impl Evidence {
    fn complete(&self) -> bool {
        [&self.served, &self.started, &self.finished, &self.title]
            .into_iter()
            .all(|v| v.load(Ordering::Relaxed))
    }

    fn respond(&self, request: Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
        if request.method() != Method::GET || request.uri() != SOURCE {
            return Response::builder()
                .status(404)
                .body(Cow::Borrowed(&[][..]))
                .unwrap();
        }
        self.served.store(true, Ordering::Relaxed);
        println!("MIRUBROWSE_PROBE fixture_response=200");
        Response::builder()
            .header("Content-Type", "text/html; charset=utf-8")
            .header("Cache-Control", "no-store")
            .body(Cow::Borrowed(HTML.as_bytes()))
            .unwrap()
    }
}

fn fixture(
    window: &Window,
    path: &Path,
    alerts: Sender<&'static str>,
    proof: Arc<Evidence>,
) -> Result<Box<dyn Child>, &'static str> {
    let mut profile = WebContext::new(Some(path.to_owned()));
    // Exercise the same Navigate(URL) path as the app. NavigateToString
    // leaves an about:blank document, not a stable request identity.
    let handler = proof.clone();
    let events = proof.clone();
    let page = child_builder(window, &mut profile, alerts, |url| {
        let allowed = url == WINDOWS_URL;
        println!("MIRUBROWSE_PROBE navigation_match={allowed}");
        allowed
    })
    .with_javascript_disabled()
    .with_custom_protocol("mirutest".into(), move |_, request| {
        handler.respond(request)
    })
    .with_on_page_load_handler(move |event, url| {
        let (phase, flag) = match event {
            PageLoadEvent::Started => ("start", &events.started),
            PageLoadEvent::Finished => ("finish", &events.finished),
        };
        let matched = url == WINDOWS_URL;
        println!("MIRUBROWSE_PROBE load={phase} route_match={matched}");
        flag.store(matched, Ordering::Relaxed);
    })
    .with_document_title_changed_handler(move |title| {
        let matched = title == MARK;
        println!("MIRUBROWSE_PROBE title_match={matched}");
        proof.title.store(matched, Ordering::Relaxed);
    })
    .with_url(SOURCE);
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
    println!("MIRUBROWSE_PROBE bounds_ok=true");
    Ok(Box::new(site))
}

async fn exercise(
    window: WindowHandle<Desktop>,
    profile: &Path,
    cx: &mut AsyncApp,
) -> Result<(), &'static str> {
    let before = window
        .update(cx, |ui, _, _| ui.model.shared_library().list())
        .map_err(|_| CLOSED)?
        .map_err(|_| "Cannot read the baseline library")?;
    for pass in 1..=2 {
        let proof = Arc::new(Evidence::default());
        println!("MIRUBROWSE_PROBE pass={pass}");
        window
            .update(cx, |ui, w, cx| {
                ui.act(Command::OpenBrowse(ui.model.selected), w, cx);
                ui.browse_with(Action::Open(Target::Home), w, cx, |window, _, alerts| {
                    fixture(window, profile, alerts, proof.clone())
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
        let start = Instant::now();
        let mut ticks = 0;
        while !proof.complete() && start.elapsed() < Duration::from_secs(15) {
            cx.background_executor()
                .timer(Duration::from_millis(50))
                .await;
            ticks += 1;
        }
        println!(
            "MIRUBROWSE_PROBE ticks={ticks} elapsed_ms={} {proof:?}",
            start.elapsed().as_millis()
        );
        if !proof.complete() {
            return Err(
                "WebView2 local response, load and exact title were not all observed within 15 seconds",
            );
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
                    || ui
                        .model
                        .shared_library()
                        .list()
                        .map_err(|_| "Cannot read restored library")?
                        != before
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
    println!("MIRUBROWSE_PROBE runtime={version}");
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

#[test]
fn local_response_is_exact_and_title_or_load_alone_cannot_pass() {
    let evidence = Evidence::default();
    for (method, url) in [
        ("GET", "mirutest://localhost/index.html?x=1"),
        ("POST", SOURCE),
        ("GET", "mirutest://localhost/favicon.ico"),
    ] {
        let request = Request::builder()
            .method(method)
            .uri(url)
            .body(vec![])
            .unwrap();
        assert_eq!(evidence.respond(request).status(), 404);
        assert!(!evidence.served.load(Ordering::Relaxed));
    }
    evidence.title.store(true, Ordering::Relaxed);
    assert!(!evidence.complete());
    let response = evidence.respond(Request::get(SOURCE).body(vec![]).unwrap());
    assert_eq!(response.status(), 200);
    assert_eq!(response.body().as_ref(), HTML.as_bytes());
    assert!(!evidence.complete());
    evidence.started.store(true, Ordering::Relaxed);
    evidence.finished.store(true, Ordering::Relaxed);
    assert!(evidence.complete());
    evidence.title.store(false, Ordering::Relaxed);
    assert!(!evidence.complete());
    assert!(!allowed_navigation(WINDOWS_URL));
    assert!(!allowed_navigation(SOURCE));
}
