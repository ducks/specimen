use crate::{
    protocol::*,
    render,
    storage::{Catalog, Config, token},
    web,
};
use axum::{
    Json, Router,
    body::{Bytes, to_bytes},
    extract::{ConnectInfo, Request, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, VecDeque},
    net::{IpAddr, SocketAddr},
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::sync::Semaphore;
type Error = (u16, &'static str);
type Reply = Result<Response, Error>;
struct Entry {
    key: String,
    expiry: Instant,
    png: Bytes,
}
// Trust a single address supplied by an explicitly configured immediate proxy.
// X-Forwarded-For and Forwarded may contain caller-provided entries.
fn client_ip(peer: IpAddr, proxy: Option<IpAddr>, headers: &HeaderMap) -> IpAddr {
    let peer = peer.to_canonical();
    if proxy.map(|ip| ip.to_canonical()) != Some(peer) {
        return peer;
    }
    let mut ips = headers.get_all("x-specimen-client-ip").iter();
    match (ips.next(), ips.next()) {
        (Some(value), None) => value
            .to_str()
            .ok()
            .and_then(|s| s.parse::<IpAddr>().ok())
            .map(|ip| ip.to_canonical())
            .unwrap_or(peer),
        _ => peer,
    }
}

#[derive(Hash, Eq, PartialEq)]
enum Bucket {
    Read(IpAddr),
    Attempt(IpAddr),
    Anonymous(IpAddr),
    Key(String),
}

#[derive(Default)]
struct Guard {
    proofs: VecDeque<Entry>,
    rates: HashMap<Bucket, (Instant, u32)>,
    renders: VecDeque<Instant>,
}
impl Guard {
    fn cleanup(&mut self) {
        let now = Instant::now();
        self.proofs.retain(|e| e.expiry > now);
        self.rates.retain(|_, (time, _)| *time > now);
    }
    fn count(&mut self, k: Bucket, max: u32) -> Result<(), Error> {
        if self.rates.len() >= 8192 && !self.rates.contains_key(&k) {
            return Err((429, "rate_limit"));
        }
        let now = Instant::now();
        let (expiry, used) = self
            .rates
            .entry(k)
            .or_insert((now + Duration::from_secs(60), 0));
        if *expiry <= now {
            *expiry = now + Duration::from_secs(60);
            *used = 0;
        }
        if *used >= max {
            return Err((429, "rate_limit"));
        }
        *used += 1;
        Ok(())
    }

    fn admit_render(&mut self, ip: IpAddr, key: Option<String>, l: &Limits) -> Result<(), Error> {
        let now = Instant::now();
        while self.renders.front().is_some_and(|expiry| *expiry <= now) {
            self.renders.pop_front();
        }
        if self.renders.len() >= l.global_per_minute as usize {
            return Err((429, "rate_limit"));
        }
        match key {
            Some(id) => self.count(Bucket::Key(id), l.key_per_minute)?,
            None => self.count(Bucket::Anonymous(ip), l.per_minute)?,
        }
        self.renders.push_back(now + Duration::from_secs(60));
        Ok(())
    }
}
struct App {
    c: Arc<Config>,
    cat: Catalog,
    guard: Mutex<Guard>,
    slots: Semaphore,
}
pub async fn serve(c: Config) -> anyhow::Result<()> {
    let listener = tokio::net::TcpListener::bind(c.listen).await?;
    let state = Arc::new(App {
        cat: c.catalog()?,
        slots: Semaphore::new(c.limits.jobs),
        c: Arc::new(c),
        guard: Mutex::default(),
    });
    let app = Router::new().fallback(handle).with_state(state.clone());
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(1)).await;
            state.guard.lock().unwrap().cleanup();
        }
    });
    eprintln!("Specimen listening on {}", listener.local_addr()?);
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;
    Ok(())
}
fn error((status, code): Error) -> Response {
    let mut response = (
        StatusCode::from_u16(status).unwrap(),
        Json(json!({"error":{"code":code}})),
    )
        .into_response();
    if status == 429 {
        response.headers_mut().insert(
            header::RETRY_AFTER,
            HeaderValue::from_static(if code == "busy" { "1" } else { "60" }),
        );
    }
    response
}
async fn handle(
    State(a): State<Arc<App>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    req: Request,
) -> Response {
    let embed = req
        .headers()
        .get(header::ORIGIN)
        .filter(|v| {
            !req.headers().contains_key(header::AUTHORIZATION)
                && !req.headers().contains_key(header::COOKIE)
                && a.c.embed_origins.iter().any(|item| *v == item.as_str())
                && matches!(
                    req.uri().path().split('/').collect::<Vec<_>>().as_slice(),
                    ["", "v1", "previews"] | ["", "v1", "previews", _]
                )
        })
        .cloned();
    let mut r = tokio::time::timeout(
        Duration::from_secs(9),
        dispatch(a, peer, req, embed.is_some()),
    )
    .await
    .unwrap_or(Err((408, "timeout")))
    .unwrap_or_else(error);
    if let Some(origin) = embed {
        let h = r.headers_mut();
        h.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin);
        h.insert(header::VARY, HeaderValue::from_static("Origin"));
        h.insert(
            header::ACCESS_CONTROL_ALLOW_METHODS,
            HeaderValue::from_static("GET, POST"),
        );
        h.insert(
            header::ACCESS_CONTROL_ALLOW_HEADERS,
            HeaderValue::from_static("Content-Type"),
        );
    }
    for (key, value) in [
        ("cache-control", "private, no-store"),
        ("referrer-policy", "no-referrer"),
        ("x-content-type-options", "nosniff"),
        ("cross-origin-resource-policy", "same-origin"),
        (
            "content-security-policy",
            "default-src 'self'; frame-ancestors 'none'; base-uri 'none'; object-src 'none'; form-action 'self'",
        ),
    ] {
        r.headers_mut().insert(key, HeaderValue::from_static(value));
    }
    r
}
fn ok(v: Value) -> Reply {
    Ok(Json(json!({"data":v})).into_response())
}
fn asset(mime: &'static str, body: impl IntoResponse) -> Reply {
    Ok(([(header::CONTENT_TYPE, mime)], body).into_response())
}
const UNKNOWN: Error = (404, "not_found");
async fn dispatch(a: Arc<App>, peer: SocketAddr, req: Request, embed: bool) -> Reply {
    let c = &a.c;
    let path = req.uri().path();
    let headers = req.headers();
    if headers
        .get("specimen-version")
        .is_some_and(|v| v != VERSION)
    {
        return Err((400, "unsupported_version"));
    }
    if !embed
        && headers
            .get(header::ORIGIN)
            .is_some_and(|v| v != c.origin.as_str())
    {
        return Err((403, "origin_denied"));
    }
    let ip = client_ip(peer.ip(), c.trusted_proxy, headers);
    if embed && req.method() == Method::OPTIONS {
        return Ok(StatusCode::NO_CONTENT.into_response());
    }
    if req.method() == Method::POST && path == "/v1/previews" {
        // Bound body parsing and key checks even for invalid requests.
        a.guard.lock().unwrap().count(
            Bucket::Attempt(ip),
            c.limits.per_minute + c.limits.key_per_minute,
        )?;
        return preview(&a, ip, req).await;
    }
    if req.method() != Method::GET {
        return Err((405, "method_not_allowed"));
    }
    if !matches!(path, "/healthz" | "/readyz" | "/app.js" | "/style.css")
        && !path.starts_with("/v1/previews/")
    {
        a.guard
            .lock()
            .unwrap()
            .count(Bucket::Read(ip), c.limits.reads_per_minute)?;
    }
    let foundry = json!({"id":c.origin,"name":c.name,"website":c.website});
    let caps = json!({"limits":c.limits,"formats":["png"],"directions":["ltr","rtl"],"align":["left","center","right"],"axes":a.cat.values().flat_map(|(f,_)|&f.styles).flat_map(|s|&s.axes).map(|a|&a.tag).collect::<std::collections::BTreeSet<_>>(),"authentication":"Bearer per family","modes":["raster"],"fallback":false});
    let parts: Vec<_> = path.split('/').collect();
    let family = |id: &str| a.cat.get(id).map(|(f, _)| f).ok_or(UNKNOWN);
    match parts.as_slice() {
        ["", "healthz"] | ["", "readyz"] => ok(json!({"ok":true})),
        ["", ".well-known", "specimen.json"] => ok(
            json!({"version":VERSION,"api_base":format!("{}/v1",c.origin),"foundry":foundry,"capabilities":caps,"links":{"catalog":"/v1/families","web":"/","docs":"/docs","openapi":"/schemas/openapi.yaml"},"policy":"Evaluation only. See individual licenses."}),
        ),
        ["", "v1", "foundry"] => ok(foundry),
        ["", "v1", "capabilities"] => ok(caps),
        ["", "v1", "families"] => list(&a, req.uri().query().unwrap_or_default()),
        ["", "v1", "families", k] => ok(json!(family(k)?)),
        ["", "v1", "families", k, "styles"] => ok(json!(family(k)?.styles)),
        ["", "v1", "previews", key] => {
            if key.len() != 64 {
                return Err(UNKNOWN);
            }
            let guard = a.guard.lock().unwrap();
            let now = Instant::now();
            let e = guard
                .proofs
                .iter()
                .find(|e| e.key == *key && e.expiry > now)
                .ok_or(UNKNOWN)?;
            asset("image/png", e.png.clone())
        }
        ["", ""] => Ok(axum::response::Html(web::page(c, &a.cat, None)).into_response()),
        ["", "family", k] => {
            Ok(axum::response::Html(web::page(c, &a.cat, Some(family(k)?))).into_response())
        }
        ["", "compare"] => Ok(axum::response::Html(web::compare(c, &a.cat)).into_response()),
        ["", "spec"] => Ok(axum::response::Html(web::spec(c, &a.cat)).into_response()),
        ["", "spec.md"] => asset(
            "text/plain; charset=utf-8",
            include_str!("../docs/protocol/20261226.md"),
        ),
        ["", "clients", file] => asset(
            "text/plain; charset=utf-8",
            match *file {
                "specimen.py" => include_str!("../clients/specimen.py"),
                "specimen.ts" => include_str!("../clients/specimen.ts"),
                "conformance.py" => include_str!("../clients/conformance.py"),
                "type-specimen.js" => include_str!("../clients/element/index.js"),
                _ => return Err(UNKNOWN),
            },
        ),
        ["", "docs"] => Ok(axum::response::Html(web::docs(c, &a.cat)).into_response()),
        ["", "schemas", "openapi.yaml"] => {
            asset("application/yaml", include_str!("../schemas/openapi.yaml"))
        }
        ["", "schemas", name] => {
            let schema = match *name {
                "Family.json" => schemars::schema_for!(Family),
                "Proof.json" => schemars::schema_for!(Proof),
                "Preview.json" => schemars::schema_for!(Preview),
                "Limits.json" => schemars::schema_for!(Limits),
                _ => return Err(UNKNOWN),
            };
            Ok(Json(schema).into_response())
        }
        ["", "app.js"] => asset(
            "text/javascript; charset=utf-8",
            include_str!("../web/app.js"),
        ),
        ["", "style.css"] => asset("text/css; charset=utf-8", include_str!("../web/style.css")),
        ["", v, ..] if v.starts_with('v') && *v != "v1" && v[1..].parse::<u32>().is_ok() => {
            Err((400, "unsupported_version"))
        }
        _ => Err(UNKNOWN),
    }
}
fn list(a: &App, query: &str) -> Reply {
    let mut q = HashMap::new();
    for (k, v) in url::form_urlencoded::parse(query.as_bytes()) {
        if !matches!(
            k.as_ref(),
            "query" | "classification" | "supports" | "cursor" | "limit"
        ) || v.len() > 256
            || q.insert(k.to_string(), v.to_lowercase()).is_some()
        {
            return Err((400, "invalid_query"));
        }
    }
    let limit = q
        .get("limit")
        .map_or(Ok(20), |v| v.parse::<usize>())
        .ok()
        .filter(|n| (1..=25).contains(n))
        .ok_or((400, "invalid_limit"))?;
    let cursor = if let Some(s) = q.get("cursor") {
        Some(
            a.cat
                .keys()
                .find(|k| cursor_for(k) == *s)
                .ok_or((400, "invalid_cursor"))?,
        )
    } else {
        None
    };
    let mut matches = a.cat.values().map(|(f, _)| f).filter(|f| {
        cursor.is_none_or(|k| f.id > *k)
            && q.get("query").is_none_or(|s| {
                format!(
                    "{} {} {} {}",
                    f.id,
                    f.name,
                    f.classification,
                    f.tags.join(" ")
                )
                .to_lowercase()
                .contains(s)
            })
            && q.get("classification")
                .is_none_or(|s| s.is_empty() || f.classification.to_lowercase() == *s)
            && q.get("supports").is_none_or(|s| {
                s.is_empty()
                    || f.scripts
                        .iter()
                        .chain(&f.languages)
                        .any(|v| v.to_lowercase() == *s)
            })
    });
    let items: Vec<_> = matches.by_ref().take(limit).collect();
    let next = matches
        .next()
        .map(|_| cursor_for(&items.last().unwrap().id));
    ok(json!({"items":items,"next_cursor":next}))
}
fn cursor_for(k: &str) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(k.as_bytes()))[..24].into()
}

async fn preview(a: &App, ip: IpAddr, req: Request) -> Reply {
    let l = &a.c.limits;
    if req.uri().query().is_some() {
        return Err((400, "invalid_query"));
    }
    if !req
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.split(';').next() == Some("application/json"))
    {
        return Err((415, "expected_json"));
    }
    let (parts, body) = req.into_parts();
    let bytes = to_bytes(body, 16384)
        .await
        .map_err(|_| (413, "body_limit"))?;
    let mut p: Preview = serde_json::from_slice(&bytes).map_err(|_| (400, "invalid_json"))?;
    p.validate(l).map_err(|e| (422, e))?;
    let (f, files) = a.cat.get(&p.family_id).ok_or(UNKNOWN)?;
    if f.access == Access::Catalog {
        return Err((403, "catalog_only"));
    }
    let index = f
        .styles
        .iter()
        .position(|s| s.id == p.style_id)
        .ok_or(UNKNOWN)?;
    p.axes = f.styles[index]
        .resolve_axes(&p.axes)
        .map_err(|code| (422, code))?;
    let file = files[index].clone();
    let _permit = a.slots.try_acquire().map_err(|_| (429, "busy"))?;
    let scope = if let Some(h) = parts.headers.get(header::AUTHORIZATION) {
        let secret = h
            .to_str()
            .ok()
            .and_then(|v| v.strip_prefix("Bearer "))
            .ok_or((401, "bad_key"))?
            .to_owned();
        let c = a.c.clone();
        let family = f.id.clone();
        Some(
            tokio::task::spawn_blocking(move || c.auth(&secret, &family))
                .await
                .ok()
                .flatten()
                .ok_or((401, "bad_key"))?,
        )
    } else if f.access == Access::Authenticated {
        return Err((401, "key_required"));
    } else {
        None
    };
    a.guard.lock().unwrap().admit_render(ip, scope, l)?;
    let c = a.c.clone();
    let font = tokio::task::spawn_blocking(move || c.font(&file))
        .await
        .ok()
        .and_then(Result::ok)
        .ok_or((503, "font_unavailable"))?;
    let output = render::run(font, Some((&p, &l.watermark)), l.timeout_ms)
        .await
        .map_err(|e| {
            if e.is::<tokio::time::error::Elapsed>() {
                (504, "render_timeout")
            } else {
                (503, "render_failed")
            }
        })?;
    let missing = output[0] != 0;
    let png = Bytes::from(output).slice(1..);
    if !png.starts_with(b"\x89PNG\r\n\x1a\n") || png.len() > l.cache_bytes {
        return Err((503, "proof_unavailable"));
    }
    let key = token();
    let ttl = Duration::from_secs(l.ttl_seconds);
    let mut guard = a.guard.lock().unwrap();
    let mut total = guard.proofs.iter().map(|e| e.png.len()).sum::<usize>() + png.len();
    while total > l.cache_bytes || guard.proofs.len() >= 2048 {
        total -= guard.proofs.pop_front().unwrap().png.len();
    }
    guard.proofs.push_back(Entry {
        key: key.clone(),
        expiry: Instant::now() + ttl,
        png,
    });
    let proof = Proof {
        url: format!("{}/v1/previews/{key}", a.c.origin),
        preview_id: key,
        width_px: p.width_px,
        height_px: p.height_px,
        media_type: "image/png".into(),
        family_id: p.family_id,
        style_id: p.style_id,
        axes: p.axes,
        revision: f.revision.clone(),
        warnings: if missing && l.warnings {
            vec!["missing_glyph".into()]
        } else {
            vec![]
        },
        attribution: format!("{} · {}", a.c.name, f.name),
        expires_at: (SystemTime::now().duration_since(UNIX_EPOCH).unwrap() + ttl).as_secs(),
    };
    Ok((StatusCode::CREATED, Json(json!({"data":proof}))).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proxy_header_must_be_unambiguous_and_from_the_configured_peer() {
        let peer = "127.0.0.1".parse().unwrap();
        let other = "192.0.2.1".parse().unwrap();
        let mut h = HeaderMap::new();
        h.insert("x-forwarded-for", "192.0.2.1".parse().unwrap());
        assert_eq!(client_ip(peer, Some(peer), &h), peer);
        let name = "x-specimen-client-ip";
        h.insert(name, "::ffff:192.0.2.1".parse().unwrap());
        assert_eq!(client_ip(peer, None, &h), peer);
        assert_eq!(client_ip(peer, Some(other), &h), peer);
        assert_eq!(client_ip(peer, Some(peer), &h), other);
        h.append(name, "192.0.2.2".parse().unwrap());
        assert_eq!(client_ip(peer, Some(peer), &h), peer);
        h.insert(name, "192.0.2.1, 192.0.2.2".parse().unwrap());
        assert_eq!(client_ip(peer, Some(peer), &h), peer);
    }

    #[test]
    fn expired_windows_reopen_without_background_cleanup() {
        let ip = "192.0.2.1".parse().unwrap();
        let mut g = Guard::default();
        let mut limits = toml::from_str::<Config>(include_str!("../examples/foundry.toml"))
            .unwrap()
            .limits;
        limits.global_per_minute = 1;
        limits.per_minute = 1;
        g.admit_render(ip, None, &limits).unwrap();
        assert!(g.admit_render(ip, None, &limits).is_err());
        g.renders[0] = Instant::now();
        assert!(g.admit_render(ip, None, &limits).is_err());
        assert!(g.renders.is_empty());
        g.rates.get_mut(&Bucket::Anonymous(ip)).unwrap().0 = Instant::now();
        g.admit_render(ip, None, &limits).unwrap();
    }
}
