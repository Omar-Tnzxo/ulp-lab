# Sample data for testing ULP Lab

Text files use **real, public website URLs** (Wikipedia, GitHub, Mozilla, Reuters, etc.) so scans behave like real-world runs. No personal emails or credentials are included.

## Try in the app

1. **Folder path**: this directory  
   `…/ULP-Project/sample-data`
2. **Domains (comma-separated)** — examples that will match lines above:

   `wikipedia.org, github.com`

   Other single-domain tries:

   - `mozilla.org`
   - `reuters.com`
   - `rust-lang.org` (matches `doc.rust-lang.org` in `nested/more_lines.txt`)

3. **Start scan** → **Open results folder** → check `results/matches_*.txt`.

Recursive scanning includes `nested/more_lines.txt`.
