//! Exercise the desktop HTTP client against this workspace's actual server.
//! The test needs neither a GPUI window nor an installed dictionary.
use crate::api::{LookupAction, Server, lookup_action};
use anyhow::Result;
use mdict_svr::{
    auth::AuthStore,
    lookup::Dict,
    qmd::{KIND_HTML, KIND_RESOURCE, Meta, QmdBuilder},
    server::{AppState, DictEntry, Registry, router},
};
use std::{io::Cursor, path::Path, sync::Arc};
use tokio::{net::TcpListener, task};

fn fixture(dir: &Path) -> Result<DictEntry> {
    let words = dir.join("words.qmd");
    let mut builder = QmdBuilder::create(&words, false, Meta::default())?;
    builder.add(
        "pear",
        br#"<p>A <b>fruit</b> like an <a href="entry://apple">apple</a>.</p>
            <img src="pictures/pear.png" alt="Pear"><a href="sound://uk/pear.mp3">UK</a>"#,
        KIND_HTML,
    )?;
    builder.finish()?;

    let mut png = Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(1, 1, image::Rgba([10, 20, 30, 255]))
        .write_to(&mut png, image::ImageFormat::Png)?;
    let resources = dir.join("words.res.qmd");
    let mut builder = QmdBuilder::create(&resources, true, Meta::default())?;
    builder.add("pictures/pear.png", png.get_ref(), KIND_RESOURCE)?;
    builder.add("uk/pear.mp3", b"recording", KIND_RESOURCE)?;
    builder.finish()?;

    Ok(DictEntry {
        name: "Fruit & 中文".into(),
        dict: Arc::new(Dict::open(&words)?),
        res: Some(Arc::new(Dict::open(&resources)?)),
    })
}

#[tokio::test]
async fn desktop_reads_the_workspace_server() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let fruit = fixture(dir.path())?;
    let other = |name: &str| DictEntry {
        name: name.into(),
        dict: fruit.dict.clone(),
        res: fruit.res.clone(),
    };
    let registry = Registry::new(vec![other("First"), other("Skip"), fruit]);
    let auth = AuthStore::open(dir.path().join("auth.db").to_str().unwrap()).await?;
    let (id, token) = auth.generate("desktop test").await?;
    let state = Arc::new(AppState::new(Arc::new(registry), auth, None));
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let mut client = Server::new(&format!("http://{}", listener.local_addr()?), &token)?;
    let app = router(state.clone());
    let service = tokio::spawn(async move { axum::serve(listener, app).await });

    // Keep the client's synchronous HTTP calls off the server's runtime thread.
    let client = task::spawn_blocking(move || -> Result<Server> {
        let catalog = client.catalog()?;
        assert!(catalog.ordered_lookup);
        client.ordered_lookup = catalog.ordered_lookup;
        let name = &catalog.dictionaries[2].name;
        assert_eq!(name, "Fruit & 中文");
        assert_eq!(client.suggest(name, "pe")?, ["pear"]);
        assert!(client.lookup(name, "pear")?.text.contains("fruit"));

        client.all = vec![name.clone(), "First".into()].into();
        assert_eq!(client.suggest("", "pe")?, ["pear"]);
        let sections = client.sections("", "pear")?;
        assert_eq!(sections.len(), 2);
        assert_eq!(sections[1].name, "First");
        assert_eq!(client.sections("Skip", "pear")?[0].name, "Skip");
        let hover = client.lookup("", "pear")?;
        assert!(!hover.text.contains("Skip"));
        assert!(hover.text.find("Fruit").unwrap() < hover.text.find("First").unwrap());
        let entry = &sections[0];
        assert_eq!(&entry.name, name);
        assert_eq!(entry.links[0].1, "apple");
        let picture = client.illustration(name, &entry.images[0].path)?;
        assert_eq!(picture.as_bytes(0).unwrap(), &[30, 20, 10, 255]);
        assert_eq!(client.recording(name, &entry.audio[0].path)?, b"recording");
        // The same custom selection still works with pre-migration servers.
        client.ordered_lookup = false;
        assert_eq!(client.suggest("", "pe")?, ["pear"]);
        let sections = client.sections("", "pear")?;
        assert_eq!(sections.len(), 2);
        assert_eq!(sections[0].name, *name);
        assert_eq!(sections[1].name, "First");
        let legacy = client.lookup("", "pear")?;
        assert!(legacy.text.contains("fruit"));
        assert!(!legacy.text.contains("Skip"));
        assert!(legacy.text.find("Fruit").unwrap() < legacy.text.find("First").unwrap());
        Ok(client)
    })
    .await??;

    state.auth.revoke(&id).await?;
    let error = task::spawn_blocking(move || client.sections("", "pear").unwrap_err()).await?;
    assert_eq!(lookup_action(&error, true), Some(LookupAction::Settings));
    service.abort();
    Ok(())
}
