use crate::{
    protocol::*,
    storage::{Catalog, Config},
};
use maud::{DOCTYPE, Markup, html};
fn frame(c: &Config, title: &str, body: Markup) -> String {
    html!{(DOCTYPE)html lang="en"{head{meta charset="utf-8";meta name="viewport" content="width=device-width,initial-scale=1";title{(title)" — "(c.name)}link rel="stylesheet" href="/style.css";script defer src="/app.js"{}}
body{header{a.brand href="/"{i{"///"}" Specimen"}nav{a href="/"{"Catalog"}a href="/compare"{"Compare"}a href="/docs"{"Docs"}a href="/spec"{"Protocol"}a.external href=(c.website){(c.name)" ↗"}}}
main{(body)}
footer{span{"Evaluation only · Preview access grants no usage rights."}a href="/.well-known/specimen.json"{"Protocol "(VERSION)" ↗"}}}}}.into_string()
}
fn links(f: &Family) -> Markup {
    html! {a href=(f.license_url){"License ↗"}a href=(f.specimen_url){"Official specimen ↗"}@if let Some(link)=&f.purchase_url{a href=(link){"Purchase ↗"}}}
}
pub fn page(c: &Config, cat: &Catalog, detail: Option<&Family>) -> String {
    if let Some(f) = detail {
        return frame(
            c,
            &f.name,
            html! {
            div.kicker{a href="/"{"← Catalog"}" / "(f.classification)}
            h1{(f.name)}p{(f.description)}(pairing(c,cat,f))
            @if f.access==Access::Public{(editor(c,cat,Some(f)))}@else{(restricted(f))}
            (family_api(c,f))
            section.meta{h2{"Family notes"}p{(f.credits.join(", "))" · "(f.license)}p{(f.scripts.join(" / "))" · "(f.languages.join(", "))" · "(f.coverage)}p{(f.styles.iter().map(|s|s.name.clone()).collect::<Vec<_>>().join(" · "))}div.links{(links(f))}}
            },
        );
    }
    let classes: std::collections::BTreeSet<_> =
        cat.values().map(|(f, _)| &f.classification).collect();
    frame(
        c,
        "Catalog",
        html! {
        div.kicker{(c.name)" / "(cat.len())" families"}
        div.intro{h1{"Type in " em{"context."}}
        p{"Try your own words in every face. Compare layouts, then use the " a href="/docs"{"API"} " to render the same proofs in your tools. Font files stay with the foundry."}}
        form #filter{label{span.sr{"Search families"}input type="search" placeholder="Search families…" name="query";}label{span.sr{"Classification"}select name="classification"{option value=""{"All classifications"}@for k in classes{option{(k)}}}}button{"Search"}}
        div #cards{@for (i,(f,_)) in cat.values().enumerate(){
        article data-id=(f.id){
        div.row{a.name href=(format!("/family/{}",f.id)){(f.name)" ↗"}span{(f.classification)" · "(f.styles.len())@if f.styles.len()==1{" style"}@else{" styles"}}}
        @if f.access==Access::Public{
        a.sample href=(format!("/family/{}",f.id)) data-style=(f.styles[0].id) data-text=(["Edition","NIGHT SHIFT","ARCADE","Field notes","Forma","01:24:36","Sunday","Modular","Chapter II","Orbit"][i%10]){span role="status"{"Rendering…"}}
        }@else{(restricted(f))}
        div.row.small{(pairing(c,cat,f))span{(f.credits.join(" · "))}a href=(f.license_url){"License ↗"}}
        }
        }}
        p #empty hidden[!cat.is_empty()]{"No matching families."}
        },
    )
}
fn pairing(c: &Config, cat: &Catalog, f: &Family) -> Markup {
    html! {
        @for pair in &c.pairs {
            @if let Some(i)=pair.iter().position(|id|id==&f.id) {
                @if let Some((other,_))=cat.get(&pair[1-i]) {
                    @if other.access==Access::Public && f.access==Access::Public {
                        a.pair href=(format!("/compare?left={}&right={}",f.id,other.id)){"Pair with "(other.name)" →"}
                    }
                }
            }
        }
    }
}
fn restricted(f: &Family) -> Markup {
    html! {p{@if f.access==Access::Authenticated{"A scoped API key is required. Use the CLI to preview."}@else{"Catalog only · Previews disabled."}}}
}
pub fn compare(c: &Config, cat: &Catalog) -> String {
    frame(
        c,
        "Compare",
        html! {div.kicker{(c.name)" / Proofs"}h1{"Compare type"}@if cat.values().filter(|(f,_)|f.access==Access::Public).count()>=2{(editor(c,cat,None))}@else{p{"Two public families are required."}}},
    )
}
fn editor(c: &Config, cat: &Catalog, detail: Option<&Family>) -> Markup {
    let l = &c.limits;
    html! {form #editor method="post" action="/v1/previews"{
    div.settings.layouts{@for layout in ["Editorial","Branding","Poster","Interface"]{button type="button" data-layout=(layout){(layout)}}}
    label{"Sample text" textarea name="text" rows="2" required maxlength=(l.characters){"A little type goes a long way."}}
    div.settings{
    label{"Size (px)" input type="number" name="size_px" min="8" max=(l.size) value=(48.min(l.size));}
    label{"Tracking (px)" input type="number" min="-4" max="20" step="0.1" value="0" name="tracking";}
    label{"Line height" input type="number" min="0.8" max="3" step="0.1" value="1.2" name="line_height";}
    label{"Language" input name="language" value="en" required;}
    label{"Direction" select name="direction"{option{"ltr"}option{"rtl"}}}
    label{"Align" select name="align"{option{"left"}option{"center"}option{"right"}}}
    label{"Ink" input type="color" name="foreground" value="#f6f4ec";}
    label{"Paper" input type="color" name="background" value="#212321";}
    button type="button" id="invert"{"Swap colors"}button{"Render"}
    }
    @for index in 0..if detail.is_some(){1}else{2}{
    section.proof{
    label{"Family & style" select class="face"{
    @for (i,(f,_)) in cat.values().filter(|(f,_)|f.access==Access::Public&&detail.is_none_or(|d|d.id==f.id)).enumerate(){
    @for (j,s) in f.styles.iter().enumerate(){
    option data-axes=(serde_json::json!(s.axes)) data-instances=(serde_json::json!(s.instances)) value=(format!("{}/{}",f.id,s.id)) selected[i==index&&j==0]{(f.name)" · "(s.name)}
    }
    }
    }}
    div.axes {}
    div.output role="status"{"Waiting for preview"}
    }
    }
    }}
}

pub fn docs(c: &Config, cat: &Catalog) -> String {
    let example = cat.values().find(|(f, _)| f.access == Access::Public);
    frame(
        c,
        "API docs",
        html! {
            div.kicker { "Specimen / Protocol " (VERSION) }
            h1 { "API docs" }
            div.links {
                a href="/.well-known/specimen.json" { "Discovery JSON ↗" }
                a href="/v1/capabilities" { "Live limits ↗" }
                a href="/schemas/openapi.yaml" download="openapi.yaml" { "OpenAPI ↓" }
            }
            section.guide {
                h2 { "Find a family" }
                p { "Search the catalog and choose a family ID and style ID. Check access before rendering." }
                pre { code { "curl -sS " (c.origin) "/v1/families" } }
                h2 { "Render a proof" }
                @if let Some((family,_)) = example {
                    p { "Try " (family.name) " with this POST request. Send custom text in the JSON body." }
                    pre { code { "curl -sS " (c.origin) "/v1/previews --json '" (serde_json::json!({"family_id":family.id,"style_id":family.styles[0].id,"text":"Office · café"}).to_string()) "'" } }
                } @else {
                    p { "This catalog has no anonymous previews. Authenticated families require a scoped bearer key." }
                }
                p { "Open data.url from the response to retrieve the PNG. Keep this link private. It expires after " (c.limits.ttl_seconds) " seconds and may be evicted earlier." }
                h2 { "Rate limits" }
                p { "Per minute, this foundry allows " (c.limits.per_minute) " anonymous renders per IP, "
                    (c.limits.key_per_minute) " renders per valid key and " (c.limits.global_per_minute)
                    " renders in total. Catalog and discovery reads share a separate limit of "
                    (c.limits.reads_per_minute) " per IP. On HTTP 429, wait the number of seconds in Retry-After." }
                h2 { "Endpoints" }
                @for (path,desc) in [("/v1/foundry","Foundry identity"),("/v1/capabilities","Limits and features"),("/v1/families","Search and filter families"),("/v1/families/{family_id}","Family details"),("/v1/families/{family_id}/styles","Available styles"),("/v1/previews","Create a proof"),("/v1/previews/{preview_id}","Retrieve a PNG")] {
                    div.row { code { @if path=="/v1/previews" {"POST "} @else {"GET "} (path) } span { (desc) } }
                }
                h2 { "JSON schemas" }
                div.links { @for name in ["Family","Preview","Proof","Limits"] { a href=(format!("/schemas/{name}.json")) { (name) " ↗" } } }
            }
        },
    )
}

fn family_api(c: &Config, f: &Family) -> Markup {
    let path = format!("/v1/families/{}", f.id);
    let preview = f.access == Access::Public;
    html! {
        section.meta.guide #family-api data-origin=(c.origin) {
            h2 {"Use the API"}
            @if preview {
                p { "POST " code {"/v1/previews"} " renders " (f.name) " with the settings above. No key required." }
            } @else {
                p { "GET " code {(path)} " returns metadata and licensing links." }
                @if f.access==Access::Authenticated {p {"Rendering requires a scoped bearer key. Keep it out of browser code."}}
            }
            div.command {
                div.row {span { @if preview {"Current preview"} @else {"Family metadata"} }
                    button type="button" id="copy-curl" hidden {"Copy curl"}
                }
                pre tabindex="0" { code #curl-command { "curl -fsS '" (c.origin) (path) "'" } }
                span #copy-status role="status" {}
            }
            @if preview {
                p { "Open " code {"data.url"} " in the JSON response to see the PNG. The private link lasts up to "
                    (c.limits.ttl_seconds) " seconds. Copied commands contain your text and may enter shell history." }
            }
            div.links {
                a href=(path) {"Family JSON ↗"}
                a href=(format!("{path}/styles")) {"Styles ↗"}
                a href="/docs" {"API docs ↗"}
            }
        }
    }
}

pub fn spec(c: &Config, cat: &Catalog) -> String {
    frame(
        c,
        "Protocol",
        html! {
            div.kicker{"Draft / "(VERSION)}
            h1{"Specimen protocol"}
            section.guide{
                p{"Discover a foundry, choose a family and style, then send sample text in a JSON POST. The response points to a temporary PNG. Keep the proof URL private."}
                div.links{a href="/spec.md"{"Read the draft"}a href="/schemas/openapi.yaml"{"OpenAPI"}a href="/docs"{"API guide and schemas"}}
                h2{"Try a request"}
                form #playground method="post" action="/v1/previews"{
                    label{"Endpoint" select #endpoint{option value="capabilities"{"GET /v1/capabilities"}option value="families"{"GET /v1/families"}option value="previews"{"POST /v1/previews"}}}
                    div #payload hidden{
                        label{"Start with a public face" select #example{
                            @for (f,_) in cat.values().filter(|(f,_)|f.access==Access::Public){
                                @for s in &f.styles{option value=(format!("{}/{}",f.id,s.id)){(f.name)" · "(s.name)}}
                            }
                        }}
                        label{"Edit JSON" textarea #request rows="7" spellcheck="false"{}}
                    }
                    button{"Send request"}
                }
                div #result role="status"{}
                pre{code #response{"Ready"}}
                h2{"Build a client"}
                p{"Use the Python or TypeScript client, check another implementation or install the type-specimen element."}
                div.links{@for name in ["specimen.py","specimen.ts","conformance.py","type-specimen.js"]{a href=(format!("/clients/{name}")) download=(name){(name)" ↓"}}}
            }
        },
    )
}
