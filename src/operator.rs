use crate::{
    protocol::*,
    render,
    storage::{self, Config},
};
use anyhow::{Result, ensure};
use serde_json::{Value, json};
use std::{
    io::{self, Write},
    path::{Path, PathBuf},
};

fn prompt(label: &str, default: &str) -> Result<String> {
    print!("{label} [{default:?}] ");
    io::stdout().flush()?;
    let mut answer = String::new();
    ensure!(io::stdin().read_line(&mut answer)? > 0, "cancelled");
    Ok(if answer.trim().is_empty() {
        default
    } else {
        answer.trim()
    }
    .to_owned())
}

pub fn setup(path: &Path) -> Result<()> {
    let mut cfg: toml::Table = toml::from_str(include_str!("../examples/foundry.toml"))?;
    cfg.remove("pairs");
    let name = prompt("Foundry name", "My Foundry")?;
    let website = prompt("Website (HTTPS)", "")?;
    ensure!(storage::link(&website), "enter an HTTPS website");
    let origin = prompt("Public origin", cfg["origin"].as_str().unwrap())?;
    storage::origin(&origin)?;
    let listen = prompt("Listen address", cfg["listen"].as_str().unwrap())?;
    listen.parse::<std::net::SocketAddr>()?;
    let storage = prompt("Private directory", ".private")?;
    for (key, val) in [
        ("name", name),
        ("website", website),
        ("origin", origin),
        ("listen", listen),
        ("storage", storage),
    ] {
        cfg.insert(key.into(), toml::Value::String(val));
    }
    storage::create(path, toml::to_string_pretty(&cfg)?.as_bytes())?;
    Config::load(path)?;
    println!("Ready. Run specimen draft to prepare your first manifest.");
    Ok(())
}

pub async fn draft(c: &Config, key: String, out: &Path, fonts: Vec<PathBuf>) -> Result<()> {
    ensure!(
        id(&key) && fonts.len() <= 64,
        "invalid family ID or too many styles"
    );
    let mut styles = Vec::new();
    let mut family = None;
    for (i, path) in fonts.iter().enumerate() {
        let meta: Value = serde_json::from_slice(
            &render::run(storage::regular(path)?, None, c.limits.timeout_ms).await?,
        )?;
        family.get_or_insert(meta["family"].as_str().unwrap_or(&key).to_owned());
        styles.push(json!({"id":format!("style-{}",i+1),"name":meta["style"].as_str().unwrap_or("Regular"),"version":meta["version"].as_str().unwrap_or("unknown"),"axes":meta.get("axes").cloned().unwrap_or(json!([])),"instances":meta.get("instances").cloned().unwrap_or(json!([]))}));
    }
    let draft = json!({"id":key,"name":family,"classification":"","description":"","tags":[],"credits":[],"provenance":"","scripts":[],"languages":[],"coverage":"","license":"","license_url":"","specimen_url":c.website,"access":"disabled","revision":"v1","styles":styles});
    storage::create(out, &serde_json::to_vec_pretty(&draft)?)?;
    println!(
        "Review names, coverage and styles. Complete provenance, license and license_url before import."
    );
    Ok(())
}

pub async fn doctor(c: &Config) -> Result<()> {
    let db = c.db()?;
    ensure!(
        db.query_row("PRAGMA quick_check", [], |r| r.get::<_, String>(0))? == "ok",
        "catalog damaged"
    );
    db.execute_batch("BEGIN IMMEDIATE; ROLLBACK;")?;
    println!("OK private directory and SQLite");
    let catalog = c.catalog()?;
    for (f, files) in catalog.values() {
        for (style, file) in f.styles.iter().zip(files) {
            let p: Preview = serde_json::from_value(
                json!({"family_id":f.id,"style_id":style.id,"text":"A","size_px":16.min(c.limits.size),"width_px":64,"height_px":48}),
            )?;
            let bytes = render::run(
                c.font(file)?,
                Some((&p, &c.limits.watermark)),
                c.limits.timeout_ms,
            )
            .await?;
            ensure!(bytes.get(1..5) == Some(b"\x89PNG"), "worker failed");
            println!("OK {}/{} digest and isolated render", f.id, style.id);
        }
    }
    if catalog.is_empty() {
        println!("No published families. Import a family to test rendering.")
    }
    if !c.listen.ip().is_loopback() {
        println!("Check firewall and reverse proxy before exposing this listener.")
    }
    Ok(())
}

pub fn admin(c: &Config) -> Result<()> {
    let db = c.db()?;
    let mut stmt = db.prepare("SELECT metadata FROM families ORDER BY id")?;
    for row in stmt.query_map([], |r| r.get::<_, String>(0))? {
        let f: Family = serde_json::from_str(&row?)?;
        println!(
            "{}  {}  {:?}",
            f.id,
            serde_json::to_string(&f.access)?,
            f.name
        );
    }
    let key = prompt("Edit family ID (blank to exit)", "")?;
    if key.is_empty() {
        return Ok(());
    }
    let (old, files): (String, String) = db.query_row(
        "SELECT metadata,files FROM families WHERE id=?",
        [&key],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let mut f: Family = serde_json::from_str(&old)?;
    f.description = prompt("Description", &f.description)?;
    f.access = serde_json::from_value(json!(prompt(
        "Access (public, authenticated, catalog, disabled)",
        serde_json::to_value(&f.access)?.as_str().unwrap()
    )?))?;
    f.revision = prompt("Revision", &f.revision)?;
    let paths: Vec<String> = serde_json::from_str(&files)?;
    storage::validate(&f, paths.len())?;
    for path in paths {
        c.font(&path)?;
    }
    println!("{}", serde_json::to_string_pretty(&f)?);
    if prompt("Save changes? Type yes", "no")? == "yes" {
        ensure!(
            db.execute(
                "UPDATE families SET metadata=? WHERE id=? AND metadata=? AND files=?",
                rusqlite::params![serde_json::to_string(&f)?, key, old, files]
            )? == 1,
            "concurrent edit, retry"
        );
        println!("Saved. Restart the server to apply changes.");
    }
    Ok(())
}
