be short and in the context and
If you do not know exactly what to do next, even for a small part of the task, ask me before proceeding with that part. Do not guess or silently choose an assumption. When asking, explain the relevant context, what is unclear, and what my answer will decide so I can give you the answer immediately.
use subagents and don't close them instead use them only if that subagent context was actually against the sub problem we are now referring to
use the ponytail skills before writing any code and use the ecc skills agents-skills too and use the superpowers to write a plan and use the grill me and and grilling to get to know that what to implement before implementing a new thing or modifying 
and must use skills to accomplish a task 
use the superpowers plugin to plan before editing the code and use the caveman pulgin for the every session these is must 
and use the "sub-agent-driven-development" skill for impleenting any feature or task after the plan is apploved

- For coding work, follow `karpathy-guidelines`: state assumptions, prefer the simplest solution, keep edits focused, and verify the result.
- Apply I Have ADHD for structure: lead with the answer or next action, use numbered bounded steps, and restate progress on ongoing work. Keep Caveman for voice: terse, direct phrasing. Use both; prioritize clarity, safety, and explicit user instructions if rules conflict.

keep all code changes clean, simple, and well structured.
Do not overengineer the implementation or write unnecessarily complicated code. Prefer the simplest approach that correctly solves the problem.
Keep the existing modular project structure. When adding a new feature, place it in the appropriate module or folder instead of dumping all the logic into one large file.
If some logic is reused by multiple parts of the application, put that shared logic in one appropriate module and import/reuse it where needed instead of duplicating it.
At the same time, do not create unnecessary files, folders, abstractions, classes, or helper functions just for the sake of modularity. If something is small and only used in one place, keep it close to where it is used.
The goal is:
- simple code
- clear responsibilities
- small, understandable files
- reusable logic only when reuse is actually needed
- easy for me to find and edit a specific feature later
- no unnecessary abstraction or complexity
Follow the style and structure already present in the codebase where it makes sense. Before adding new files or abstractions, first check whether an appropriate place already exists.
I should be able to open the project later, find the feature I want to change, understand it quickly, and modify it without having to trace through unnecessary layers.

and never push the superpowers plans to the github keep it local only 
## Model Routing

- **Exploration, implementation and testing:** GPT-6 Luna — High.
- **Code verification and visual inspection:** GPT-6.1 Terra — Medium, only when necessary.
- **Complex debugging and architecture:** GPT-6.2 Sol — Medium.
- Use Luna directly for simple tasks without spawning subagents.
- Escalate to stronger models only when cheaper models fail or the task requires deeper reasoning.


<!-- CODEGRAPH_START -->
## CodeGraph

In repositories indexed by CodeGraph (a `.codegraph/` directory exists at the repo root), reach for it BEFORE grep/find or reading files when you need to understand or locate code:

- **MCP tool** (when available): `codegraph_explore` answers most code questions in one call — the relevant symbols' verbatim source plus the call paths between them, including dynamic-dispatch hops grep can't follow. Name a file or symbol in the query to read its current line-numbered source. If it's listed but deferred, load it by name via tool search.
- **Shell** (always works): `codegraph explore "<symbol names or question>"` prints the same output.

If there is no `.codegraph/` directory, skip CodeGraph entirely — indexing is the user's decision.
<!-- CODEGRAPH_END -->

## Testing

Run every applicable suite:

- `cargo test --locked`
- `cargo test --locked --manifest-path desktop/Cargo.toml`
- `npm --prefix frontend ci` then `npm --prefix frontend run build` then `node scripts/test-svelte-build.cjs`
- Serve the repo at `http://127.0.0.1:8396`, set `NODE_PATH` to `frontend/node_modules`, set `CHROMIUM` to the local Chrome/Chromium path, then run `node scripts/test-<name>.cjs` for: production-controls, desktop-design-states, desktop-setup, desktop-projects, settings-toggles, desktop-thread-usage, desktop-usage-limits, desktop-ram, scan-status, desktop-overview, projects-svelte, project-svelte-ownership, settings-svelte, toolbar-svelte