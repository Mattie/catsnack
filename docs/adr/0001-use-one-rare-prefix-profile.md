# Use one rare-prefix syntax profile

catsnack uses one active rare-prefix profile, Unicode `🐈` or exact ASCII `CAT`, for an entry source and its entire include tree; ordinary braces and the inactive profile remain literal. We chose collision resistance over familiar template delimiters because agent-facing Markdown commonly embeds JSON, Jinja, and GitHub expressions, and allowing profiles to change inside includes would make a source tree harder to read and audit.

<!-- 🐈{#raw} -->
