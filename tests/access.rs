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

fn store(dir: &tempfile::TempDir, file: &str, kind: u32, rows: &[(&str, &[u8])]) -> Arc<Dict> {
    let path = dir.path().join(file);
    let mut qmd = QmdBuilder::create(&path, kind == KIND_RESOURCE, Meta::default()).unwrap();
    for &(key, bytes) in rows {
        qmd.add(key, bytes, kind).unwrap();
    }
    qmd.finish().unwrap();
    Arc::new(Dict::open(&path).unwrap())
}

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

    let entry = DictEntry {
        name: "test".into(),
        dict: store(&dir, "test.qmd", KIND_HTML, &[("cat", b"<b>cat</b>")]),
        res: Some(store(
            &dir,
            "test.res.qmd",
            KIND_RESOURCE,
            &[("cat.css", b"body{}")],
        )),
    };
    let state = Arc::new(AppState::new(
        Arc::new(Registry::new(vec![entry])),
        AuthStore::open(db.to_str().unwrap()).await.unwrap(),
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
    for path in [
        "/session",
        "/session?remember=true",
        "/session?remember=false",
    ] {
        let denied = call(&app, "POST", path, "invalid", "").await;
        assert_eq!(denied.status(), 401);
        assert!(!denied.headers().contains_key(header::SET_COOKIE));
    }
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

    for (path, max_age, logout) in [
        ("/session", Some("Max-Age=43200"), true),
        ("/session?remember=false", None, true),
        ("/session?remember=true", Some("Max-Age=2592000"), false),
    ] {
        let login = call(&app, "POST", path, &token, "").await;
        assert_eq!(login.status(), 204);
        let value = login.headers()[header::SET_COOKIE].to_str().unwrap();
        assert!(!value.contains(&token));
        assert_eq!(
            value.split("; ").find(|part| part.starts_with("Max-Age=")),
            max_age
        );
        assert!(!value.contains("Expires="));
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
async fn ordered_dictionary_selection_applies_before_lookup_and_suggestions() {
    let dir = tempfile::tempdir().unwrap();
    let auth = AuthStore::open(dir.path().join("auth.db").to_str().unwrap())
        .await
        .unwrap();
    let (_, token) = auth.generate("ordered").await.unwrap();
    let entries = ["A", "B", "C, & 中文"]
        .into_iter()
        .enumerate()
        .map(|(i, name)| DictEntry {
            name: name.to_owned(),
            dict: store(
                &dir,
                &format!("{i}.qmd"),
                KIND_HTML,
                &[
                    ("cat", ["first", "second", "third"][i].as_bytes()),
                    (["cart", "cabin", "car"][i], b"another entry"),
                    ("alias", "⇒ <a href='entry://cat'>cat</a>".as_bytes()),
                    ("loop", "⇒ <a href='entry://loop'>loop</a>".as_bytes()),
                    (
                        "leaf",
                        [
                            "<span class='def'>a part of a plant</span>",
                            "<a href='/res/B/leaf.mp3'>leaf</a>",
                            "<p>noun</p><p>/liːf/</p>",
                        ][i]
                            .as_bytes(),
                    ),
                ],
            ),
            res: None,
        })
        .collect();
    let app = router(Arc::new(AppState::new(
        Arc::new(Registry::new(entries)),
        auth,
        None,
    )));
    let selection = "dict=C%2C+%26+%E4%B8%AD%E6%96%87&dict=A&dict=A";
    let catalog = call(&app, "GET", "/dicts", &token, "").await;
    let body = to_bytes(catalog.into_body(), 4096).await.unwrap();
    let catalog: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(catalog["ordered_lookup"], true);

    let navigation = Request::get("/word/cat?dict=B&dict=A")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .header("sec-fetch-dest", "document")
        .body(Body::empty())
        .unwrap();
    let response = app.clone().oneshot(navigation).await.unwrap();
    let target = response.headers()[header::LOCATION].to_str().unwrap();
    assert_eq!(target, "/?word=cat&dict=B&dict=A");
    let sign_in = call(&app, "GET", target, "", "").await;
    assert_eq!(
        sign_in.headers()[header::LOCATION],
        "/login?word=cat&dict=B&dict=A"
    );

    for format in ["md", "html", "json", "reader"] {
        for route in ["lookup?word=cat&", "word/cat?"] {
            let uri = format!("/{route}{selection}&format={format}");
            let result = call(&app, "GET", &uri, &token, "").await;
            assert_eq!(result.status(), 200, "{uri}");
            assert_eq!(
                result.headers()["x-dictionary"].as_bytes(),
                "C, & 中文,A".as_bytes()
            );
            let body = to_bytes(result.into_body(), 4096).await.unwrap();
            let text = std::str::from_utf8(&body).unwrap();
            assert!(text.find("third").unwrap() < text.find("first").unwrap());
            assert!(!text.contains("second"));
            assert_eq!(text.matches("first").count(), 1);
        }
    }
    for (query, expected) in [
        ("prefix=ca", serde_json::json!(["car", "cart", "cat"])),
        ("q=ca&limit=1", serde_json::json!(["car"])),
        ("q=ca*", serde_json::json!(["car", "cat", "cart"])),
    ] {
        let uri = format!("/suggest?{query}&{selection}");
        let result = call(&app, "GET", &uri, &token, "").await;
        assert_eq!(result.status(), 200);
        let body = to_bytes(result.into_body(), 1024).await.unwrap();
        let data: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(data["words"], expected);
        assert!(data.get("previews").is_none());
    }
    for (query, name, definition) in [
        (selection, "C, & 中文", "third"),
        ("dict=A&dict=B", "A", "first"),
        ("dict=B", "B", "second"),
    ] {
        let uri = format!("/suggest?q=ca&preview=true&{query}");
        let response = call(&app, "GET", &uri, &token, "").await;
        let bytes = to_bytes(response.into_body(), 4096).await.unwrap();
        let data: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        let previews = &data["previews"];
        assert_eq!(previews["cat"]["dictionary"], name);
        assert_eq!(previews["cat"]["text"], definition);
        assert_eq!(
            previews.as_object().unwrap().len(),
            data["words"].as_array().unwrap().len()
        );
        if query == selection {
            assert_eq!(previews["cart"]["dictionary"], "A");
            assert!(previews.get("cabin").is_none());
        }
    }
    for (word, expected) in [("alias", Some("third")), ("loop", None)] {
        let uri = format!("/suggest?q={word}&preview=true&{selection}");
        let response = call(&app, "GET", &uri, &token, "").await;
        let bytes = to_bytes(response.into_body(), 4096).await.unwrap();
        let data: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(data["previews"][word]["text"].as_str(), expected);
    }
    // With no readable meaning in B or C, only include A's preview if it is selected.
    for (query, source) in [
        ("dict=B", None),
        ("dict=B&dict=A", Some("A")),
        (selection, Some("A")),
    ] {
        let uri = format!("/suggest?q=lea&preview=true&{query}");
        let response = call(&app, "GET", &uri, &token, "").await;
        let bytes = to_bytes(response.into_body(), 4096).await.unwrap();
        let data: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(data["words"], serde_json::json!(["leaf"]));
        assert_eq!(data["previews"]["leaf"]["dictionary"].as_str(), source);
    }
    for uri in [
        format!("/lookup?word=cabin&{selection}"),
        "/lookup?word=cat&dict=A&dict=unknown".into(),
        "/suggest?q=ca&dict=unknown".into(),
    ] {
        assert_eq!(call(&app, "GET", &uri, &token, "").await.status(), 404);
    }
    for (query, names) in [
        ("", "A,B,C, & 中文"),
        ("&except=B", "A,C, & 中文"),
        ("&dict=B&except=B", "B"),
    ] {
        let uri = format!("/lookup?word=cat{query}");
        let result = call(&app, "GET", &uri, &token, "").await;
        assert_eq!(
            result.headers()["x-dictionary"].as_bytes(),
            names.as_bytes()
        );
    }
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
    )));
    for (origin, name, secure) in [
        ("http://192.0.2.10:8080", "mdict-http", false),
        ("https://dictionary.example", "__Host-mdict", true),
    ] {
        let post = Request::post("/session?remember=true")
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
        assert!(set.contains("Max-Age=2592000"));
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
    let entry = DictEntry {
        name: "English UK".into(),
        dict: store(&dir, "words.qmd", KIND_HTML, &[("pear", br#"<img src="/media/thumb/pear.jpg" alt="Pear"><img src="missing.jpg"><a href="sound://pear.mp3">UK</a>"#)]),
        res: Some(store(&dir, "words.res.qmd", KIND_RESOURCE, &[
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

// A passthrough process simulates the header FFmpeg writes to a pipe. The
// integration test needs no installed codecs or dictionary recordings.
#[cfg(unix)]
#[tokio::test]
async fn resource_and_transcode_share_the_finished_wav() {
    use std::{fs, os::unix::fs::PermissionsExt};

    let dir = tempfile::tempdir().unwrap();
    let decoder = dir.path().join("decoder");
    fs::write(&decoder, "#!/bin/sh\ncat\n").unwrap();
    fs::set_permissions(&decoder, fs::Permissions::from_mode(0o700)).unwrap();
    let mut stream = b"RIFF\xff\xff\xff\xffWAVEfmt \x10\0\0\0\x01\0\x01\0\
                       \x40\x1f\0\0\x80\x3e\0\0\x02\0\x10\0data\xff\xff\xff\xff"
        .to_vec();
    // Exceed ordinary pipe buffers so the decoder must drain stdout while
    // sending the input. The two different samples also check byte order.
    const PCM_LEN: u32 = 512 * 1024;
    stream.extend([1, 0, 2, 0].into_iter().cycle().take(PCM_LEN as usize));
    let entry = DictEntry {
        name: "Sounds".into(),
        dict: store(&dir, "words.qmd", KIND_HTML, &[("pear", b"pear")]),
        res: Some(store(
            &dir,
            "words.res.qmd",
            KIND_RESOURCE,
            &[("pear.spx", &stream)],
        )),
    };
    let auth = AuthStore::open(dir.path().join("auth.db").to_str().unwrap())
        .await
        .unwrap();
    let (_, token) = auth.generate("reader").await.unwrap();
    let app = router(Arc::new(AppState::new(
        Arc::new(Registry::new(vec![entry])),
        auth,
        Some(decoder.clone()),
    )));
    let mut expected = stream;
    expected[4..8].copy_from_slice(&(36 + PCM_LEN).to_le_bytes());
    expected[40..44].copy_from_slice(&PCM_LEN.to_le_bytes());
    for path in ["/res/Sounds/pear.spx", "/transcode/pear.spx?dict=Sounds"] {
        let response = call(&app, "GET", path, &token, "").await;
        assert_eq!(response.status(), 200);
        assert_eq!(response.headers()[header::CONTENT_TYPE], "audio/wav");
        let body = to_bytes(response.into_body(), expected.len())
            .await
            .unwrap();
        assert_eq!(body.len(), expected.len());
        assert_eq!(&body[..44], &expected[..44]);
        assert!(body[44..] == expected[44..]);
        // After the first response only the shared cache can satisfy a request.
        if decoder.exists() {
            fs::remove_file(&decoder).unwrap();
        }
        assert_eq!(call(&app, "GET", path, "", "").await.status(), 401);
    }
}
