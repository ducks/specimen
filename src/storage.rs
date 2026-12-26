use crate::{protocol::*, render};
use anyhow::{Result, ensure};
use rusqlite::{Connection, params};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
};
use subtle::ConstantTimeEq;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub embed_origins: Vec<String>,
    pub origin: String,
    pub listen: std::net::SocketAddr,
    pub trusted_proxy: Option<std::net::IpAddr>,
    #[serde(default)]
    pub pairs: Vec<[String; 2]>,
    pub name: String,
    pub website: String,
    pub storage: PathBuf,
    pub limits: Limits,
}
pub fn origin(s: &str) -> Result<()> {
    let u = url::Url::parse(s)?;
    ensure!(
        u.origin().ascii_serialization() == s
            && (u.scheme() == "https"
                || u.scheme() == "http"
                    && matches!(u.host_str(), Some("127.0.0.1" | "[::1]" | "localhost"))),
        "expected a canonical HTTPS origin or loopback HTTP"
    );
    Ok(())
}
pub(crate) fn link(s: &str) -> bool {
    url::Url::parse(s).is_ok_and(|u| {
        u.scheme() == "https" && u.has_host() && u.username().is_empty() && u.password().is_none()
    })
}
pub fn token() -> String {
    format!(
        "{:032x}{:032x}",
        rand::random::<u128>(),
        rand::random::<u128>()
    )
}
fn hash(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
pub(crate) fn regular(path: &Path) -> Result<Vec<u8>> {
    let mut file = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?;
    ensure!(file.metadata()?.is_file());
    let mut bytes = vec![];
    (&mut file).take((16 << 20) + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= 16 << 20, "font too large");
    Ok(bytes)
}
pub fn create(path: &Path, data: &[u8]) -> Result<()> {
    let mut f = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(path)?;
    f.write_all(data)?;
    f.sync_all()?;
    Ok(())
}
pub type Catalog = BTreeMap<String, (Family, Vec<String>)>;
impl Config {
    pub fn load(file: &Path) -> Result<Self> {
        let mut c: Config = toml::from_str(&fs::read_to_string(file)?)?;
        origin(&c.origin)?;
        for item in &c.embed_origins {
            origin(item)?;
        }
        let l = &c.limits;
        ensure!(
            link(&c.website)
                && !c.name.trim().is_empty()
                && (1..=1024).contains(&l.characters)
                && (1..=256).contains(&l.distinct)
                && (8..=256).contains(&l.size)
                && (64..=4096).contains(&l.width)
                && (48..=2048).contains(&l.height)
                && (3072..=2000000).contains(&l.pixels)
                && l.features
                    .iter()
                    .all(|k| matches!(k.as_str(), "liga" | "kern"))
                && (1..=16).contains(&l.jobs)
                && [
                    l.per_minute,
                    l.key_per_minute,
                    l.global_per_minute,
                    l.reads_per_minute
                ]
                .into_iter()
                .all(|n| (1..=10000).contains(&n))
                && (1..=5000).contains(&l.timeout_ms)
                && (1..=600).contains(&l.ttl_seconds)
                && (1024..=536870912).contains(&l.cache_bytes)
                && l.watermark.len() <= 64
                && !l.watermark.chars().any(char::is_control),
            "invalid foundry settings"
        );
        let dir = file.canonicalize()?.parent().unwrap().join(&c.storage);
        ensure!(
            !dir.components()
                .any(|v| matches!(v, std::path::Component::ParentDir))
        );
        let mut part = PathBuf::new();
        for v in dir.components() {
            part.push(v);
            ensure!(!part.is_symlink(), "symlink in private path")
        }
        if !dir.exists() {
            fs::create_dir(&dir)?;
            fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))?;
        }
        ensure!(
            dir.is_dir() && dir.metadata()?.permissions().mode() & 0o077 == 0,
            "private directory must be mode 700"
        );
        c.storage = dir;
        c.db()?.execute_batch("CREATE TABLE IF NOT EXISTS families(id TEXT PRIMARY KEY, metadata TEXT NOT NULL, files TEXT NOT NULL);CREATE TABLE IF NOT EXISTS keys(id TEXT PRIMARY KEY,digest TEXT NOT NULL,scope TEXT NOT NULL);")?;
        Ok(c)
    }
    pub(crate) fn db(&self) -> Result<Connection> {
        let path = self.storage.join("catalog.sqlite");
        ensure!(!path.is_symlink());
        let db = Connection::open(path)?;
        db.busy_timeout(std::time::Duration::from_millis(100))?;
        Ok(db)
    }
    pub fn issue(&self, scope: &str) -> Result<()> {
        ensure!(scope == "*" || id(scope));
        let name = token()[..16].to_string();
        let secret = format!("{name}.{}", token());
        self.db()?.execute(
            "INSERT INTO keys VALUES(?,?,?)",
            params![name, hash(secret.as_bytes()), scope],
        )?;
        println!("{secret}");
        Ok(())
    }
    pub fn revoke(&self, name: &str) -> Result<()> {
        ensure!(
            self.db()?.execute("DELETE FROM keys WHERE id=?", [name])? == 1,
            "unknown key ID"
        );
        Ok(())
    }
    pub fn auth(&self, key: &str, family: &str) -> Option<String> {
        let (name, _) = key.split_once('.')?;
        let (digest, scope): (String, String) = self
            .db()
            .ok()?
            .query_row("SELECT digest,scope FROM keys WHERE id=?", [name], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .ok()?;
        (bool::from(hash(key.as_bytes()).as_bytes().ct_eq(digest.as_bytes()))
            && (scope == "*" || scope == family))
            .then(|| name.into())
    }
    pub fn font(&self, file: &str) -> Result<Vec<u8>> {
        ensure!(file.len() == 64 && file.bytes().all(|b| b.is_ascii_hexdigit()));
        let bytes = regular(&self.storage.join(file))?;
        ensure!(hash(&bytes) == file);
        Ok(bytes)
    }
    pub fn catalog(&self) -> Result<Catalog> {
        let db = self.db()?;
        let mut stmt = db.prepare("SELECT metadata,files FROM families")?;
        let mut cat = Catalog::new();
        for row in stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (meta, files) = row?;
            let family: Family = serde_json::from_str(&meta)?;
            if family.access == Access::Disabled {
                continue;
            }
            let files: Vec<String> = serde_json::from_str(&files)?;
            validate(&family, files.len())?;
            for f in &files {
                self.font(f)?;
            }
            cat.insert(family.id.clone(), (family, files));
        }
        Ok(cat)
    }
    pub async fn import(
        &self,
        manifest: &Path,
        paths: &[PathBuf],
        dry: bool,
        yes: bool,
    ) -> Result<()> {
        let family: Family = serde_json::from_slice(&fs::read(manifest)?)?;
        validate(&family, paths.len())?;
        let mut files = vec![];
        for (style, path) in family.styles.iter().zip(paths) {
            ensure!(
                path.canonicalize()? == std::path::absolute(path)?,
                "use a direct path without symlinks or .."
            );
            let bytes = regular(path)?;
            let report = render::run(bytes.clone(), None, self.limits.timeout_ms).await?;
            let report: serde_json::Value = serde_json::from_slice(&report)?;
            println!("{} extracted {}", style.id, report);
            let available: Vec<Axis> = serde_json::from_value(report["axes"].clone())?;
            for axis in &style.axes {
                ensure!(
                    available.iter().any(|actual| actual.tag == axis.tag
                        && actual.min <= axis.min
                        && actual.max >= axis.max),
                    "axis {} is absent or exceeds font bounds",
                    axis.tag
                );
            }
            files.push(hash(&bytes));
        }
        println!(
            "Proposed public record\n{}",
            serde_json::to_string_pretty(&family)?
        );
        if dry {
            return Ok(());
        }
        if !yes {
            eprint!("Replace this family? Type YES to confirm metadata, rights and policy: ");
            let mut answer = String::new();
            std::io::stdin().read_line(&mut answer)?;
            ensure!(answer.trim() == "YES", "cancelled");
        }
        for (file, path) in files.iter().zip(paths) {
            let bytes = regular(path)?;
            ensure!(hash(&bytes) == *file);
            let dest = self.storage.join(file);
            if !dest.exists() {
                create(&dest, &bytes)?;
            }
            self.font(file)?;
        }
        self.db()?.execute(
            "INSERT OR REPLACE INTO families VALUES(?,?,?)",
            params![
                family.id,
                serde_json::to_string(&family)?,
                serde_json::to_string(&files)?
            ],
        )?;
        Ok(())
    }
}
pub(crate) fn validate(f: &Family, n: usize) -> Result<()> {
    ensure!(
        id(&f.id)
            && id(&f.revision)
            && !f.name.trim().is_empty()
            && !f.license.trim().is_empty()
            && !f.provenance.trim().is_empty()
            && link(&f.license_url)
            && link(&f.specimen_url)
            && f.purchase_url.as_deref().is_none_or(link)
            && n == f.styles.len()
            && (1..=64).contains(&n)
            && serde_json::to_vec(f)?.len() < 32768,
        "invalid family"
    );
    for (i, s) in f.styles.iter().enumerate() {
        ensure!(
            id(&s.id)
                && !s.name.trim().is_empty()
                && s.axes.len() <= 32
                && s.instances.len() <= 128
                && !f.styles[..i].iter().any(|t| t.id == s.id),
            "expected unique styles"
        );
        for (j, a) in s.axes.iter().enumerate() {
            ensure!(
                a.tag.len() == 4
                    && a.tag.bytes().all(|b| b.is_ascii_alphanumeric())
                    && a.min < a.max
                    && (a.min..=a.max).contains(&a.default)
                    && !s.axes[..j].iter().any(|prev| prev.tag == a.tag),
                "invalid axis policy"
            );
        }
        for (j, inst) in s.instances.iter().enumerate() {
            ensure!(
                !inst.name.trim().is_empty()
                    && !inst.axes.is_empty()
                    && !s.instances[..j].iter().any(|prev| prev.name == inst.name)
                    && s.resolve_axes(&inst.axes).is_ok(),
                "invalid instance"
            );
        }
    }
    Ok(())
}
