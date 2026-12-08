# Building the documentation site

The public docs are served as static HTML. Edit their Markdown sources in the repository; Eleventy applies the shared layout at build time. The README, Python guide, fluency skill, and every Markdown page under `docs/` are included, along with concepts, changelog, and license pages. Local agent notes and executable examples stay out of the site.

## Build and preview

Use Node.js 22 or newer:

```console
npm --prefix site ci --ignore-scripts
npm --prefix site run check
python -m http.server 4178 --bind 127.0.0.1 --directory target/site
```

Open `http://127.0.0.1:4178/`. The HTML output lives in `target/site`, outside the tracked source. Stop the preview with Ctrl+C. Rebuild after changing source pages or site files.

The build preserves source-relative routes and converts Markdown links to their HTML destinations. Relative assets and navigation also work beneath a GitHub Pages project path such as `/catsnack/`. Markdown template evaluation is disabled so Jinja examples, GitHub expressions, and catsnack tags remain literal. YAML frontmatter stays in source; a declared document status appears on the HTML page.

## The token ledger

The [harness guide](harness-developers.md) contains a Markdown fallback between `token-ledger` comments. The HTML build replaces that region with an accessible ledger from `site/ledger.mjs`. Calculations live in `site/src/assets/token-model.mjs`, shared by the build and the browser. Keep the Markdown fallback in sync; the tests check its numbers.

The worked example is an estimate with stated assumptions. It separates uncached input, cached input, and generated tokens. Both comparison paths receive the same useful instructions. The controls change cache reuse and the number of later requests; they don't simulate a provider's tokenizer, cache boundaries, pricing, or retained reasoning.

The guide also records a development-chat activity snapshot. Those overlapping tool/read counts establish scale only. The separate sensitivity table estimates transcript overhead for hypothetical avoidable reads; it never treats observed tool calls as model requests or measured token usage. Both tables respond to the same cache and later-request controls, but cover different accounting scopes and must not be added together.

## Publish to GitHub Pages

In the repository's **Settings → Pages**, select **GitHub Actions** as the source. Then run the **Documentation site** workflow manually from `main`. It builds and checks the site before uploading and deploying the artifact. Pull requests build and test only. Any environment approval remains a human step. See GitHub's [custom Pages workflow guide](https://docs.github.com/en/pages/getting-started-with-github-pages/using-custom-workflows-with-github-pages).

No domain or remote Pages setting is changed by a local build.

## Dependencies

Eleventy handles the static build and Markdown/frontmatter processing. GitHub Slugger keeps heading links compatible with GitHub. LinkeDOM checks the generated HTML in tests. Versions and integrity hashes are pinned in `site/package-lock.json`; their package license notices are retained in the installed build dependencies. None is shipped as browser code. The site loads only its own CSS and small navigation/ledger scripts, with no analytics or external fonts.

<!-- 🐈{#raw} -->
