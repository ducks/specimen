# Implement the protocol

Visit /spec for the draft and a live request editor. Run python3 clients/conformance.py http://127.0.0.1:47391 against a test server with a public family. This checks the public subset with one render and an invalid request. It does not certify authentication, quotas or expiry.

From clients/ with Python 3 use

    from specimen import Specimen
    api = Specimen("http://127.0.0.1:47391")
    api.discover()
    family = api.family("sans")
    print(family["license_url"])
    png = api.png(api.preview("sans", "regular", "Hello"))

With TypeScript and Fetch use

    import {Specimen} from "./specimen.ts"
    const api = new Specimen("http://127.0.0.1:47391")
    await api.discover()
    const page = await api.search({query:"sans"})
    const png = await api.png(await api.preview({family_id:"sans",style_id:"regular",text:"Hello"}))

Pass an optional scoped key as the second constructor argument in a trusted server environment only. Compare faces by repeating the preview call with the same text and settings. Keep proof URLs private.

For the standalone web component see clients/element/README.md. To authorize a site add embed_origins=["https://shop.example"] above [limits] in the foundry TOML and restart. Only anonymous proof requests accept these additional origins. The default list is empty.
