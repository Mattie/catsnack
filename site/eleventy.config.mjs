import { readFile, readdir } from "node:fs/promises";
import path from "node:path";
import GithubSlugger from "github-slugger";
import { renderLedger } from "./ledger.mjs";

const repo = path.resolve(import.meta.dirname, "..");

/** Select public documents explicitly; never publish local agent notes or fixtures. */
export async function documentSources() {
  async function markdownBelow(directory) {
    const entries = await readdir(path.join(repo, directory), { withFileTypes: true });
    const groups = await Promise.all(entries.map(entry => {
      const relative = `${directory}/${entry.name}`;
      if (entry.isDirectory()) return markdownBelow(relative);
      return entry.name.endsWith(".md") && !/^AGENTS(?:\.|$)/i.test(entry.name) ? [relative] : [];
    }));
    return groups.flat().sort();
  }
  return ["README.md", "CONCEPTS.md", "CHANGELOG.md", "LICENSE.md", "THIRD_PARTY.md", "python/README.md", "skills/catsnack-md-reader/SKILL.md", "skills/catsnack-fluency/SKILL.md", ...await markdownBelow("docs")];
}

/** Retain source-relative routes so the site works under any Pages project prefix. */
export function outputPath(source) {
  return source.replace(/(?:README|SKILL)\.md$/, "index.html").replace(/\.md$/, ".html");
}

export default async function (config) {
  const sources = await documentSources();
  const routes = new Map(sources.map(source => [source, outputPath(source)]));
  const labels = {
    "README.md": "Overview", "docs/best-practices.md": "Best practices", "docs/harness-developers.md": "Harness developers",
    "python/README.md": "Python", "skills/catsnack-md-reader/SKILL.md": "Markdown reader skill", "skills/catsnack-fluency/SKILL.md": "Fluency skill", "docs/language.md": "Language",
    "CONCEPTS.md": "Concepts", "docs/security.md": "Security", "docs/architecture.md": "Architecture", "docs/local-cli-telemetry.md": "Local telemetry",
    "CHANGELOG.md": "Changelog", "docs/release-readiness.md": "Release readiness", "docs/test-list.md": "Test strategy",
    "docs/documentation-site.md": "Building these docs", "LICENSE.md": "License", "THIRD_PARTY.md": "Third-party notices",
  };
  const documents = await Promise.all(sources.map(async source => {
    const content = await readFile(path.join(repo, source), "utf8");
    const heading = content.match(/^# (.+)$/m)?.[1] ?? labels[source] ?? source;
    return { source, output: routes.get(source), content, title: heading.replace(/[*`]/g, ""), label: labels[source] ?? heading.replace(/^Plan: /, "") };
  }));
  const groups = [
    { label: "Start here", sources: ["README.md", "docs/best-practices.md", "docs/harness-developers.md", "python/README.md", "skills/catsnack-md-reader/SKILL.md", "skills/catsnack-fluency/SKILL.md"] },
    { label: "Reference", sources: ["docs/language.md", "CONCEPTS.md", "docs/security.md", "docs/architecture.md", "docs/local-cli-telemetry.md"] },
    { label: "Project", sources: ["CHANGELOG.md", "docs/release-readiness.md", "docs/test-list.md", "docs/documentation-site.md", "LICENSE.md", "THIRD_PARTY.md"] },
    { label: "Decisions", sources: sources.filter(source => source.startsWith("docs/adr/")) },
    { label: "Design notes", sources: sources.filter(source => source.startsWith("docs/reference/") || source.startsWith("docs/plan_notes/")) },
  ];
  const grouped = new Set(groups.flatMap(group => group.sources));
  groups[2].sources.push(...sources.filter(source => !grouped.has(source)));
  config.addGlobalData("navigation", groups.map(group => ({ label: group.label, items: group.sources.map(source => documents.find(doc => doc.source === source)).filter(Boolean).map(({ source, output, label }) => ({ source, output, label })) })));

  config.amendLibrary("md", md => {
    md.core.ruler.push("github-heading-ids", state => {
      const slugger = new GithubSlugger();
      state.tokens.forEach((token, index) => {
        if (token.type === "heading_open") {
          const children = state.tokens[index + 1].children ?? [];
          const text = children.filter(child => ["text", "code_inline", "emoji"].includes(child.type)).map(child => child.content).join("");
          token.attrSet("id", slugger.slug(text));
        }
      });
    });
    const original = md.renderer.rules.link_open ?? ((tokens, index, options, env, self) => self.renderToken(tokens, index, options));
    md.renderer.rules.link_open = (tokens, index, options, env, self) => {
      const href = tokens[index].attrGet("href");
      if (href && !/^(?:[a-z]+:|\/|#)/i.test(href)) {
        const [file, suffix = ""] = href.split(/(?=[?#])/s, 2);
        let destination = file;
        if (file.endsWith(".md")) destination = outputPath(file);
        else if (["skills/catsnack-md-reader", "skills/catsnack-fluency"].some(skill => file.replace(/\/$/, "").endsWith(skill))) destination = `${file.replace(/\/$/, "")}/index.html`;
        tokens[index].attrSet("href", destination + suffix);
      }
      return original(tokens, index, options, env, self);
    };
    const tableOpen = md.renderer.rules.table_open ?? (() => "<table>\n");
    const tableClose = md.renderer.rules.table_close ?? (() => "</table>\n");
    md.renderer.rules.table_open = (...args) => `<div class="table-scroll" tabindex="0" role="region" aria-label="Scrollable table">${tableOpen(...args)}`;
    md.renderer.rules.table_close = (...args) => `${tableClose(...args)}</div>`;
  });

  for (const doc of documents) {
    let content = doc.content;
    if (!/^# /m.test(content)) content = `# ${doc.title}\n\n${content}`;
    const isHarness = doc.source === "docs/harness-developers.md";
    if (isHarness) content = content.replace(/<!-- token-ledger:start -->[\s\S]*?<!-- token-ledger:end -->/, renderLedger());
    config.addTemplate(doc.source, content, {
      layout: "layout.njk", title: doc.title, sourcePath: doc.source, isHarness,
      permalink: doc.output,
      rootPrefix: "../".repeat(doc.output.split("/").length - 1),
    });
  }
  config.addPassthroughCopy({ "src/assets": "assets", "../docs/plan_notes/raw-header-cat-mode/AGENT_PLAN.svg": "docs/plan_notes/raw-header-cat-mode/AGENT_PLAN.svg", "../docs/plan_notes/raw-header-cat-mode/AGENT_PLAN.mmd": "docs/plan_notes/raw-header-cat-mode/AGENT_PLAN.mmd", "../conformance/cases.json": "conformance/cases.json", "../THIRD_PARTY-LICENSES.html": "THIRD_PARTY-LICENSES.html" });
  config.addTemplate("nojekyll.njk", "", { permalink: ".nojekyll", eleventyExcludeFromCollections: true, eleventyAllowMissingExtension: true });
  return { dir: { input: "src", includes: "_includes", output: "../target/site" }, markdownTemplateEngine: false, htmlTemplateEngine: false, templateFormats: ["md", "njk"] };
}
