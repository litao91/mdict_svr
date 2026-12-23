use std::sync::Arc;

use axum::{
    body::{to_bytes, Body},
    http::{header, Request},
    response::Response,
    Router,
};
use mdict_svr::{
    auth::AuthStore,
    lookup::Dict,
    qmd::{Meta, QmdBuilder, KIND_HTML, KIND_RESOURCE},
    server::{router, AppState, DictEntry, Registry},
};
use tower::ServiceExt;

async fn call(app: &Router, method: &str, uri: &str, token: &str, cookie: &str) -> Response {
    let mut req = Request::builder().uri(uri).method(method);
    if !token.is_empty() {
        req = req.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    if !cookie.is_empty() {
        req = req.header(header::COOKIE, cookie);
    }
    app.clone()
        .oneshot(req.body(Body::empty()).unwrap())
        .await
        .unwrap()
}

#[tokio::test]
async fn token_and_session_access() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("auth.db");
    let auth = AuthStore::open(db.to_str().unwrap()).await.unwrap();
    let (id, token) = auth.generate("reader").await.unwrap();
    let (_, other) = auth.generate("other").await.unwrap();
    assert_ne!(token, other);
    drop(auth);

    let build = |filename: &str, key, data, kind| {
        let path = dir.path().join(filename);
        let mut builder =
            QmdBuilder::create(&path, kind == KIND_RESOURCE, Meta::default()).unwrap();
        builder.add(key, data, kind).unwrap();
        builder.finish().unwrap();
        Arc::new(Dict::open(path).unwrap())
    };
    let entry = DictEntry {
        name: "test".into(),
        dict: build("test.qmd", "cat", b"<b>cat</b>", KIND_HTML),
        res: Some(build("test.res.qmd", "cat.css", b"body{}", KIND_RESOURCE)),
    };
    let state = Arc::new(AppState::new(
        Arc::new(Registry::new(vec![entry])),
        AuthStore::open(db.to_str().unwrap()).await.unwrap(),
        None,
        None,
    ));
    assert_eq!(
        state.auth.list().await.unwrap()[0],
        (id.clone(), "reader".into())
    );
    let app = router(state.clone());
    assert_eq!(
        call(&app, "GET", "/suggest?prefix=c", "", "")
            .await
            .status(),
        401
    );
    let suggestions = call(&app, "GET", "/suggest?prefix=Ca&dict=test", &token, "").await;
    assert_eq!(suggestions.status(), 200);
    let bytes = to_bytes(suggestions.into_body(), 1024).await.unwrap();
    let result: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(result["words"], serde_json::json!(["cat"]));
    assert_eq!(result["suggestions"], result["words"]);
    let home = call(&app, "GET", "/", "", "").await;
    assert_eq!(home.status(), 303);
    assert_eq!(home.headers()[header::LOCATION], "/login");
    assert_eq!(call(&app, "GET", "/login", "", "").await.status(), 200);
    assert_eq!(call(&app, "GET", "/", &token, "").await.status(), 200);
    let shared = call(
        &app,
        "GET",
        "/?word=ice%20cream&dict=test&token=ignored&next=ignored",
        "",
        "",
    )
    .await;
    assert_eq!(
        shared.headers()[header::LOCATION],
        "/login?word=ice+cream&dict=test"
    );
    let shell = call(&app, "GET", "/index.html?word=cat", &token, "").await;
    let shell = to_bytes(shell.into_body(), 4096).await.unwrap();
    assert!(std::str::from_utf8(&shell)
        .unwrap()
        .contains("/_mdict/login.js"));
    for path in ["/lookup?word=cat&dict=test", "/word/cat?dict=test"] {
        let request = Request::get(path)
            .header(header::AUTHORIZATION, format!("Bearer {token}"))
            .header("sec-fetch-dest", "document")
            .body(Body::empty())
            .unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), 302);
        assert_eq!(response.headers()[header::LOCATION], "/?word=cat&dict=test");
        assert_eq!(call(&app, "GET", path, &token, "").await.status(), 200);
    }
    assert_eq!(call(&app, "POST", "/register", "", "").await.status(), 401);
    assert_eq!(
        call(&app, "POST", "/session", "invalid", "").await.status(),
        401
    );
    assert_eq!(call(&app, "DELETE", "/session", "", "").await.status(), 401);
    let query = format!("/lookup?word=cat&token={token}");
    assert_eq!(call(&app, "GET", &query, "", "").await.status(), 401);

    assert_eq!(
        call(&app, "GET", "/transcode/cat.mp3", "", "")
            .await
            .status(),
        401
    );
    for path in [
        "/health",
        "/nearby?word=cat",
        "/dicts",
        "/info",
        "/lookup?word=cat",
        "/word/cat?format=json",
        "/lookup?word=cat&format=reader",
        "/res/test/cat.css",
        "/cat.css",
        "/_mdict/search.js",
    ] {
        for invalid in ["", "invalid"] {
            let denied = call(&app, "GET", path, invalid, "").await;
            assert_eq!(denied.status(), 401, "{path}");
            assert_eq!(denied.headers()[header::WWW_AUTHENTICATE], "Bearer");
        }
        assert_eq!(
            call(&app, "GET", path, &token, "").await.status(),
            200,
            "{path}"
        );
    }

    for logout in [true, false] {
        let login = call(&app, "POST", "/session", &token, "").await;
        assert_eq!(login.status(), 204);
        let value = login.headers()[header::SET_COOKIE].to_str().unwrap();
        assert!(!value.contains(&token));
        for flag in ["HttpOnly", "Secure", "SameSite=Strict"] {
            assert!(value.contains(flag));
        }
        let cookie = value.split(';').next().unwrap();
        let suggestions = call(&app, "GET", "/suggest?q=Ca&dict=test", "", cookie).await;
        assert_eq!(suggestions.status(), 200);
        let bytes = to_bytes(suggestions.into_body(), 1024).await.unwrap();
        let result: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(result["suggestions"], serde_json::json!(["cat"]));
        let home = call(&app, "GET", "/", "", cookie).await;
        assert_eq!(home.status(), 200);
        assert_eq!(home.headers()[header::CACHE_CONTROL], "no-store");
        let response = call(&app, "GET", "/cat.css", "", cookie).await;
        assert_eq!(to_bytes(response.into_body(), 100).await.unwrap(), "body{}");
        assert_eq!(
            call(&app, "GET", "/dicts", "invalid", cookie)
                .await
                .status(),
            401
        );
        if logout {
            assert_eq!(
                call(&app, "DELETE", "/session", "", cookie).await.status(),
                204
            );
        } else {
            state.auth.revoke(&id).await.unwrap();
        }
        assert_eq!(
            call(&app, "GET", "/cat.css", "", cookie).await.status(),
            401
        );
    }
    assert_eq!(call(&app, "GET", "/dicts", &token, "").await.status(), 401);
    assert_eq!(call(&app, "GET", "/dicts", &other, "").await.status(), 200);
}

#[tokio::test]
async fn non_ascii_dictionary_name() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("index.qmd");
    let mut builder = QmdBuilder::create(&path, false, Meta::default()).unwrap();
    builder.add("cat", b"<b>cat</b>", KIND_HTML).unwrap();
    builder.finish().unwrap();
    let entry = DictEntry {
        name: "英汉".into(),
        dict: Arc::new(Dict::open(&path).unwrap()),
        res: None,
    };
    let auth = AuthStore::open(dir.path().join("auth.db").to_str().unwrap())
        .await
        .unwrap();
    let (_, token) = auth.generate("reader").await.unwrap();
    let app = router(Arc::new(AppState::new(
        Arc::new(Registry::new(vec![entry])),
        auth,
        None,
        None,
    )));
    for param in ["q", "prefix"] {
        let uri = format!("/suggest?{param}=ca");
        let result = call(&app, "GET", &uri, &token, "").await;
        assert_eq!(result.status(), 200);
        assert_eq!(
            result.headers()["x-dictionary"].as_bytes(),
            "英汉".as_bytes()
        );
        let data = to_bytes(result.into_body(), 1024).await.unwrap();
        let data: serde_json::Value = serde_json::from_slice(&data).unwrap();
        assert_eq!(data["words"], serde_json::json!(["cat"]));
        assert_eq!(data["words"], data["suggestions"]);
    }
    for format in ["md", "html", "json", "reader"] {
        let uri = format!("/lookup?word=cat&format={format}");
        let result = call(&app, "GET", &uri, &token, "").await;
        assert_eq!(result.status(), 200);
        assert_eq!(
            result.headers()["x-dictionary"].as_bytes(),
            "英汉".as_bytes()
        );
        if format == "reader" {
            let body = to_bytes(result.into_body(), 1024).await.unwrap();
            let sections: serde_json::Value = serde_json::from_slice(&body).unwrap();
            assert_eq!(sections[0]["name"], "英汉");
            assert_eq!(sections[0]["runs"][0]["text"], "cat");
            assert_eq!(sections[0]["runs"][0]["bold"], true);
        }
    }
}

#[tokio::test]
async fn optional_web_shell_and_assets_require_access() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    std::fs::create_dir(root.join("assets")).unwrap();
    std::fs::write(root.join("index.html"), "<body>Optional reader</body>").unwrap();
    std::fs::write(root.join("assets/test.js"), "void 0").unwrap();
    let auth = AuthStore::open(root.join("auth.db").to_str().unwrap())
        .await
        .unwrap();
    let (_, token) = auth.generate("web").await.unwrap();
    let web = mdict_svr::web::WebRoot::open(root).unwrap();
    let app = router(Arc::new(AppState::new(
        Arc::new(Registry::new(vec![])),
        auth,
        Some(web),
        None,
    )));
    for path in ["/", "/index.html"] {
        let guest = call(&app, "GET", path, "", "").await;
        assert_eq!(guest.status(), 303);
        assert_eq!(guest.headers()[header::LOCATION], "/login");
        let page = call(&app, "GET", path, &token, "").await;
        assert_eq!(page.status(), 200);
        assert_eq!(page.headers()[header::CACHE_CONTROL], "no-store");
        let html = to_bytes(page.into_body(), 4096).await.unwrap();
        assert!(std::str::from_utf8(&html)
            .unwrap()
            .contains("Optional reader"));
    }
    let path = "/assets/test.js";
    assert_eq!(call(&app, "GET", path, "", "").await.status(), 401);
    let asset = call(&app, "GET", path, &token, "").await;
    assert_eq!(asset.status(), 200);
    assert_eq!(asset.headers()[header::CACHE_CONTROL], "no-store");
}

#[tokio::test]
async fn remote_browser_sessions_follow_the_login_origin() {
    let dir = tempfile::tempdir().unwrap();
    let auth = AuthStore::open(dir.path().join("auth.db").to_str().unwrap())
        .await
        .unwrap();
    let (_, token) = auth.generate("browser").await.unwrap();
    let app = router(Arc::new(AppState::new(
        Arc::new(Registry::new(vec![])),
        auth,
        None,
        None,
    )));
    for (origin, name, secure) in [
        ("http://192.0.2.10:8080", "mdict-http", false),
        ("https://dictionary.example", "__Host-mdict", true),
    ] {
        let post = Request::post("/session")
            .header(header::ORIGIN, origin)
            .header(header::AUTHORIZATION, format!("Bearer {token}"))
            .body(Body::empty())
            .unwrap();
        let login = app.clone().oneshot(post).await.unwrap();
        assert_eq!(login.status(), 204);
        let set = login.headers()[header::SET_COOKIE].to_str().unwrap();
        assert!(set.starts_with(&format!("{name}=")));
        assert_eq!(set.contains("; Secure"), secure);
        assert!(set.contains("HttpOnly") && set.contains("SameSite=Strict"));
        assert!(!set.contains("Domain="));
        let cookie = set.split(';').next().unwrap();
        assert_eq!(call(&app, "GET", "/health", "", cookie).await.status(), 200);
        let logout = call(&app, "DELETE", "/session", "", cookie).await;
        assert_eq!(logout.status(), 204);
        let clear = logout.headers()[header::SET_COOKIE].to_str().unwrap();
        assert!(clear.starts_with(&format!("{name}=;")));
        assert!(clear.contains("Max-Age=0"));
        assert_eq!(clear.contains("; Secure"), secure);
        assert_eq!(call(&app, "GET", "/health", "", cookie).await.status(), 401);
    }
}

#[tokio::test]
async fn reader_returns_attached_images_and_audio_including_media_only_entries() {
    let dir = tempfile::tempdir().unwrap();
    let store = |file: &str, resource: bool, rows: &[(&str, &[u8])]| {
        let path = dir.path().join(file);
        let mut qmd = QmdBuilder::create(&path, resource, Meta::default()).unwrap();
        for &(key, bytes) in rows {
            qmd.add(key, bytes, if resource { KIND_RESOURCE } else { KIND_HTML })
                .unwrap();
        }
        qmd.finish().unwrap();
        Arc::new(Dict::open(&path).unwrap())
    };
    let entry = DictEntry {
        name: "English UK".into(),
        dict: store("words.qmd", false, &[("pear", br#"<img src="/media/thumb/pear.jpg" alt="Pear"><img src="missing.jpg"><a href="sound://pear.mp3">UK</a>"#)]),
        res: Some(store("words.res.qmd", true, &[
            ("media/fullsize/pear.jpg", b"image"),
            ("media/thumb/pear.jpg", b"thumb"),
            ("pear.mp3", b"audio"),
        ])),
    };
    let auth = AuthStore::open(dir.path().join("auth.db").to_str().unwrap())
        .await
        .unwrap();
    let (_, token) = auth.generate("reader").await.unwrap();
    let app = router(Arc::new(AppState::new(
        Arc::new(Registry::new(vec![entry])),
        auth,
        None,
        None,
    )));
    let response = call(&app, "GET", "/lookup?word=pear&format=reader", &token, "").await;
    let bytes = to_bytes(response.into_body(), 4096).await.unwrap();
    let sections: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(sections[0]["runs"], serde_json::json!([]));
    assert_eq!(
        sections[0]["images"],
        serde_json::json!([{"path":"media/fullsize/pear.jpg","label":"Pear"}])
    );
    assert_eq!(
        sections[0]["audio"],
        serde_json::json!([{"path":"pear.mp3","label":"UK"}])
    );
    for path in [
        "/res/English%20UK/media/fullsize/pear.jpg",
        "/res/English%20UK/pear.mp3",
    ] {
        assert_eq!(call(&app, "GET", path, "", "").await.status(), 401);
        assert_eq!(call(&app, "GET", path, &token, "").await.status(), 200);
    }
}
