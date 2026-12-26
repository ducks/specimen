# A type consultation over MCP

Start make dev and run this command in another terminal with a local Ollama model.

    python3 examples/pairings.py --model qwen3:4b --name "Sora Clay" --brief "A quiet, tactile, contemporary ceramics studio with Japanese influences" --copy "Hand-thrown vessels for the everyday table."

Open pairings.html locally. Each direction pairs the studio name with a caption. Expand the comparison to see the same name set in the second face. Review missing glyph warnings and check both licenses before using a font. Recommendations come from catalog descriptions. The model does not see the rendered pixels.

Use --foundry to change origin, --binary to point at an installed executable and --out to choose a fresh report path. Use --offline for a keyword ranking smoke test without Ollama. Both modes contact the configured foundry and require at least three public families. The MCP client inherits SPECIMEN_KEY if set.

The local model sees the brief, business name and public family details. Only validated IDs are used for tools. The foundry sees the sample text in nine render requests. The report contains embedded proofs that outlive their private URLs. Keep it private and follow the foundry's retention and licensing terms.
