# Provider catalog

The settings WebView has a searchable provider directory with a compact category filter, role-specific choices, official documentation links and an explicit Fetch models action. The current settings backend still performs `offers::for_work` or `for_speech` via its real HTTP client, `probe::probe` / `hearing::probe` for capability checking, and `Accounts::enter` for persistent configuration. A catalog row is not a connected account. Only successful model probes allow the normal Use flow.

Data is bundled in `defaults/provider-presets.json`. The supported operation protocols are the existing Responses, Chat Completions and Anthropic Messages adapters, not a new generic protocol or subscription sharing mechanism. Gemini uses its official OpenAI-compatible endpoint; speech uses the existing STT or audio-in-chat probe rather than assuming availability. Model lists may be empty or require a manually chosen ID, e.g. some deployment-based platforms. Do not claim a model supports vision and desktop tool calls until its compatibility test passes.

The catalog design takes inspiration from [DeskDive](https://github.com/lymvista/DeskDive) provider presets and role-based model configuration. No source code copied; each entry includes the provider's documentation link. Qwen Beijing/Singapore retain documented compatible legacy hosts; current workspace-specific hosts can be entered in the address field and keys must match the region. The local entries use loopback addresses and require the user to start an appropriate model server. A local endpoint may itself proxy to the cloud.

## Quality gates

- Catalog unit tests: unique identifiers, valid explicit protocol endpoints, no embedded credentials or nonlocal cleartext addresses, role/origin checks, documentation allowlist.
- Existing model-list integration tests: synthetic HTTP services, real requests, capability filtering, pagination and error handling.
- Settings UI flow: verify catalog filtering, search, empty state, template selection, no network on selection, fetch and model selection, probe then use, origin changes clearing typed credentials, documentation link allowlist, and saved provider switching.
- Live third-party services require their own authorized key and a compatible vision/tool-calling or transcription model. No paid API is called by browsing the catalog. A successful local fixture test is not evidence every cloud provider works.

Brand marks are bundled as offline SVGs with attribution in [provider-logos.md](third-party/provider-logos.md). The staggered honeycomb and saved-provider row use the original marks, not generated avatars; unknown user-defined endpoints use a neutral server symbol.

## Settings screenshots

Actual embedded HTML rendered during isolated UI tests with synthetic WebView state. The 3/2 staggered honeycomb reflows after search or filter; each cell is a real keyboard-accessible button. Hover and focus styles illuminate the relevant cell, with an entry animation respecting reduced motion.

| All providers | Hover | Local providers |
| --- | --- | --- |
| ![All](images/provider-honeycomb.png) | ![Hover](images/provider-honeycomb-hover.png) | ![Local](images/provider-honeycomb-local.png) |

![Configuration](images/provider-setup.png)
