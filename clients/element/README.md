# Type Specimen

Run npm install ./clients/element in your site project using the path to this directory. Import @ducks/type-specimen in a browser module. Alternatively serve index.js as a module on your own site.

    <type-specimen foundry="https://specimens.example.com" family="example-serif"
      style="regular" size="72" text="Good things take time."></type-specimen>

Use a public family. The style attribute holds the style ID. Size is in pixels. Set type-specimen img { max-width: 100% } in your stylesheet. Allow the foundry in connect-src and blob: in img-src. The foundry must list the embedding origin in embed_origins for cross-origin use. Text is posted to the foundry, so avoid sensitive information.
