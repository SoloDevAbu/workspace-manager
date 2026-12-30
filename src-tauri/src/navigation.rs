//! Top-level WebView destinations are fixed. Websites are resources and always
//! go through the approval-bound native launch path.
use tauri::Url;

fn permitted(label: &str, url: &Url, dev: bool) -> bool {
    let page = matches!(
        (label, url.path()),
        ("main", "/" | "/index.html") | ("quick", "/quick.html")
    );
    let origin = (url.scheme(), url.host_str(), url.port());
    let local = if dev {
        origin == ("http", Some("127.0.0.1"), Some(1420))
    } else if cfg!(windows) {
        origin == ("http", Some("tauri.localhost"), None)
    } else {
        origin == ("tauri", Some("localhost"), None)
    };
    page && local && url.username().is_empty() && url.password().is_none() && url.query().is_none()
}

pub fn guard() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri::plugin::Builder::new("local-navigation")
        .on_navigation(|view, url| {
            permitted(view.label(), url, cfg!(debug_assertions) && tauri::is_dev())
        })
        .build()
}

#[test]
fn production_navigation_is_scoped_to_each_entry() {
    let home = Url::parse(if cfg!(windows) {
        "http://tauri.localhost/"
    } else {
        "tauri://localhost/"
    })
    .unwrap();
    assert!(permitted("main", &home, false));
    assert!(!permitted("quick", &home, false));
    let quick = home.join("quick.html").unwrap();
    assert!(permitted("quick", &quick, false));
    assert!(!permitted("main", &quick, false));
    let dev = Url::parse("http://127.0.0.1:1420/").unwrap();
    assert!(permitted("main", &dev, true));
    assert!(!permitted("main", &dev, false));
    for value in [
        "https://example.org/",
        "http://tauri.localhost.example/",
        "tauri://localhost:1420/",
        "file:///index.html",
        "data:text/html,example",
        "http://someone@tauri.localhost/",
    ] {
        assert!(!permitted("main", &Url::parse(value).unwrap(), false));
    }
}
