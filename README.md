# OpenCode integration for Agent of Empires

Provider-native OpenCode session status and explicit approval/question replies
in AoE's session list. This repository contains two independently installed
artifacts, the same split the paired OMP integration uses:

- `aoe-plugin.toml` is the AoE plugin manifest. From a checkout, install it with
  `aoe plugin install --dev .` and approve its `session.integration` capability
  through AoE's normal install flow. The id sits in the reserved
  `agent-of-empires.*` namespace, so a plain `aoe plugin install` or a `gh:`
  install is refused until core's featured index pins a release of this
  repository.
- `opencode-extension/index.ts` is the provider-native OpenCode plugin. It is
  loaded inside OpenCode and observes OpenCode's own event bus. OpenCode 2.x
  loads `tui.ts` beside it as the TUI part, and only when that directory is
  listed under `plugin` in `~/.config/opencode/cli.json` as well: that file
  spells the key `plugin`, and an `opencode.json` entry loads the server part
  alone.

Neither artifact configures the other. Install both, and restart OpenCode after
installing the extension: a running OpenCode process does not load a plugin it
did not start with.

## Supported OpenCode versions

The manifest declares two provider ranges, and the extension enforces the same
ranges before it activates:

| Range | Notes |
| --- | --- |
| `>=1.18.29, <2.0.0` | OpenCode 1.x loads the default export's `server()`, and answers permissions through the server's reply routes. |
| `>=2.0.0-0, <3.0.0` | OpenCode 2.x loads `setup(ctx)`, subscribes to the event bus, and replies to permissions through `ctx.permission.reply`. Questions are forms there: from 2.4.5 the server part answers them through `ctx.session.form.reply`; earlier 2.x builds use the TUI part through `context.data.session.form.reply`. 2.x is still in beta; the plugin API may change, and a compatible extension release will be published when it does. V2 has no combined status event, so the extension maps the execution lifecycle (`session.execution.started` and its terminal events) onto AoE's statuses. |

Prereleases are excluded from the 1.x range and included in the 2.x range.
OpenCode 1.18.28 and earlier and OpenCode 3.x are not supported.

One entrypoint serves both generations: OpenCode 1.x calls the default export's
`server()`, and OpenCode 2.x calls `setup()`. One classifier serves them: V1
carries event fields under `properties`, V2 under `data`, and V2 names its
lifecycle events differently, so the classifier translates both.

### Verified builds

OpenCode `1.19.6` (`serve`) was verified live with a permission rule asking for
`bash`: the extension published `waiting` with the approval prompt, an AoE `allow`
reply ran the command and cleared the prompt, and an AoE `deny` reply left the
tool failed without running it. That build loads the default export's `server()`
and reads its `plugin` config key with a file path.

OpenCode `2.3.0` (`serve`) was verified the same way: `setup(ctx)` loaded, the
extension published `running`/`idle` from the execution lifecycle, published
`waiting` with a `permission.asked` prompt, and an AoE `allow` reply delivered
through `ctx.permission.reply` ran the command.

OpenCode `2.3.2` answered a form end to end. A form created in a session
published `waiting` with a question prompt whose options carry the field labels,
an AoE answer written to the reply file closed the form and the TUI part removed
the file. The TUI part loads only when the plugin directory is also listed under
`plugin` in `cli.json`; an `opencode.json` entry loads the server part alone, and
that file spells the key `plugin`, so a `plugins` list there is ignored.

Only these builds were exercised. Earlier 1.x releases share the V1 hook shape,
and other 2.x betas may rename events before the API stabilizes.

OpenCode `2.4.5` added `ctx.session.form` (`get`, `reply`) to the server plugin
context. The extension probes for it at runtime and answers forms from the
server part when it is present. That path is covered by unit tests but has not
yet been exercised against a live 2.4.5 or newer build.

### Verification performed for this change

The only OpenCode binary available in this environment was `2.5.1`
(`/opt/homebrew/Cellar/opencode/2.5.1`); OpenCode `1.19.6` and `2.3.0` were not
installed, so those builds could not be re-exercised here. Blocker: no archived
builds or package source for `1.19.6` or `2.3.0` is available through Homebrew
or the local toolchain, so live parity checks on those versions remain
unverified. The `2.5.1` build exposes `ctx.session.form`, which exercised the
server-side form reply path (`>= 2.4.5`); the older `2.x` TUI relay path
(`< 2.4.5`) remains covered by unit tests.

### Unsupported versions and missing plugins

On an unsupported version the extension logs one line naming the running
version and the supported ranges, publishes status only (no prompts, no reply
keys), and calls no reply route. OpenCode keeps its own prompts and keymap.
AoE treats a report whose `provider_version` is outside the declared ranges as
unsupported, leaves the session to its pane rules, and logs the reported
version and declared ranges, so status stays visible instead of turning into an
owned `Unknown`. The status-only report is what lets the host read that version
and say why it stepped aside.

While the extension or the AoE plugin is missing, disabled, or unapproved, pane
detection remains the status source. A missing report is not an invalid one: the
host keeps the session's pane status until the extension publishes, so
installing the AoE plugin before the extension does not blank status.

### Declared pane fallback

The manifest declares `detection.mode = "native_or_pane"` with nine pane rules
(API 39), so the plugin carries the fallback its sessions need instead of
depending on a detector in core. They read the same screen signals in the same
order the detector core still ships for the tool: the interrupt hints and the
spinner are `running`, then the permission and question phrasings, the
`Allow once` row, a `❯`-marked numbered choice and a parked `>` prompt are
`waiting`. A parked prompt counts in the last ten non-empty lines, the window
core reads it from, so a prompt that has scrolled further up is not one. No rule
matching reads `idle`, as a configured rule set does.

Core keeps its own detector for a tool it still ships, so these rules are not
read yet: the built-in detector wins by design, and the rules take over when
core drops OpenCode's. Until then they are what licenses that removal. The
manifest test checks the declaration against the pinned schema and reads screens
through the rules, including a prompt scrolled out of that window; it does not
call core's detector, so it pins what the rules read, not parity with the
detector on every screen.

The manifest needs a host implementing API 39. An older host refuses it with an
unsupported-API-version or invalid-declaration error and keeps the built-in
detector, so the session's status does not change.

## Install

### OpenCode extension

OpenCode 1.x and 2.x both discover direct files in the plugin directory, and
OpenCode 2.x resolves a plugin's `tui` entrypoint only through a plugin
directory. Install all three files as one directory:

```sh
mkdir -p ~/.config/opencode/plugins/aoe-status
cp opencode-extension/index.ts opencode-extension/tui.ts opencode-extension/forms.ts ~/.config/opencode/plugins/aoe-status/
```

`index.ts` is the server part; `tui.ts` is the TUI part OpenCode loads beside
it; `forms.ts` is the shared form mapping imported by both. Keep all three
files together: `index.ts` imports `forms.ts` unconditionally, so copying
`index.ts` alone does not load. On OpenCode 2.4.5 and newer the server part
answers OpenCode 2 forms directly; on earlier 2.x builds only the TUI part can
reply to them, so both entrypoints are needed there. See
[OpenCode plugins](https://opencode.ai/docs/plugins/) for package-based installs.

### AoE plugin

```sh
aoe plugin install --dev .
aoe plugin list
```

Updates that change the manifest's agent integration require approval again;
removals alone do not.

## Behavior

The extension publishes schema-1 provider snapshots to the session's private
hook directory, `/tmp/aoe-hooks-<euid>/<instance id>/integration-agent-of-empires.opencode.json`:

| OpenCode event | AoE status | Prompt |
| --- | --- | --- |
| `session.status` `busy`/`active`/`running`/`streaming`/`retry`/`pending`/`working` | Running | |
| `session.status` `idle`, `session.idle` | Idle | |
| `permission.asked` | Waiting | Approval, with `allow_always` when OpenCode offers saved approvals |
| `question.asked` | Waiting | Question, one entry per asked question |
| `form.created` | Waiting | Question, one entry per form field |
| `form.replied`, `form.cancelled` | Running | Prompt cleared |
| `permission.replied`, `question.replied`, `question.rejected` | Running | Prompt cleared |
| `tool.execute.before`/`after`, `chat.message`, `session.compacted` | Running | |
| `session.error` | Error | |
| child (subagent) session status | ignored | Prompts raised there are still answerable |

Snapshots carry the live writer PID, a revision that changes only when the
prompt changes, and `F12` as the only wake key. The extension rewrites the
snapshot every 5 seconds so AoE's 15-second freshness window keeps holding.

Beside the snapshot the extension writes the root conversation id as
`session_id.<launch id>`, named after the `AOE_SESSION_SOURCE` the launch
exports, or plain `session_id` when the launch names no source. That is the
identity AoE stores for a resume; a subagent's id never replaces the root's.
A sandboxed launch has only this directory mounted and names it in
`AOE_INTEGRATION_DIR`, so the extension writes where the host reads without
deriving a path from a uid it does not have on the host. The current release
declares status only, so AoE still preassigns OpenCode's id; the sidecar is
what a later manifest declares with `capture.backend = "extension_sidecar"`
once OpenCode's launch contract moves into the manifest.

In AoE's session list, select the OpenCode session and press `a` to open the
approval or question dialog. AoE validates the reply against the current
snapshot, writes it to `integration-agent-of-empires.opencode.reply.json`, and
sends the declared wake key. The extension reads the reply, commits it through
OpenCode's own reply API, removes the reply file, and publishes the resulting
Running state. A reply for an older revision or an already-consumed prompt is
ignored.

Replies commit the same semantic decision that OpenCode's configured permission
keymap commits (`once`, `always`, `reject`, or the selected labels), through
OpenCode's reply routes rather than synthesized keystrokes. A custom question
answer is sent as an extra label after the selected options.

OpenCode remains the approval authority. This extension does not intercept tool
execution, approve calls on AoE's behalf, or change OpenCode's ruleset. If
reporting or reply delivery fails, OpenCode's native prompt stays available.

OpenCode 2.x asks through forms, not questions. On builds whose server context
exposes `ctx.session.form` (2.4.5 and newer), the server part reads the pending
form's fields, maps the selected labels back onto their option values, submits
the answer through `ctx.session.form.reply`, and marks the integration
directory so the TUI relay leaves that form to it. On earlier 2.x builds the
server context has no form API: the server part publishes the form as an AoE
question prompt and leaves the AoE reply on disk; the TUI part reads it, maps
the selected labels back onto the form's option values, and submits the answer
through `context.data.session.form.reply`. Without the TUI part on those builds
(or when the form is missing or cannot be mapped completely) the prompt is
published but must be answered in OpenCode.

## Development

```sh
bun test tests
cargo test --locked --manifest-path tests/manifest/Cargo.toml
```

The manifest test validates `aoe-plugin.toml` against the pinned API 39 schema,
fails if a rule stops carrying exactly one matcher, and reads a set of screens
through the declared rules. It also checks that a manifest declaring API 38 is
refused by that validator: the declaration gate, not an older host's parser, so
older-host compatibility rests on the version check in the section above rather
than on this test.

The tests cover the version gate, event classification, prompt mapping, reply
validation and application, report file hardening, and the unsupported-version
path. They run without an OpenCode install.

Live runs were driven with a local OpenAI-compatible stub model that asks for
one `bash` command, so a permission prompt can be produced without provider
credentials. Both verified builds are recorded above; rerun the same way against
a new OpenCode release before widening the declared ranges.

## Release

Release Please opens a PR with the next version and changelog. If GitHub
requests approval to run the bot's checks, select **Approve workflows to run**
on the latest commit. Review the release PR and merge after CI passes.

Before using this workflow, enable a tag ruleset that covers stable release
tags and blocks updates and deletions without bypass, while allowing Release
Please to create tags. The publisher cannot lock a tag during publication.

A retry leaves invalid or unexpected draft assets untouched. Ask a maintainer
to inspect the draft if publication stops for this reason or if workflow files
changed on `main` after the tagged commit. A retry of an older version does not
replace a newer stable release as Latest. If a newer run supersedes a pending
publisher, retry the unpublished draft from `main`.

The merge tags the release commit and creates a draft. GitHub Actions checks
that exact commit and uploads the source archive and SHA-256 before making
it public. Retry an unpublished draft with
`gh workflow run release.yml --ref main -f tag=vX.Y.Z`. Do not move release tags
or use this workflow to change an already published release.

If Release Please fails before creating a draft, fix the failure and rerun
**Release Please** from `main` (`gh workflow run release-please.yml --ref main`).
Use `release.yml` only after a draft exists. If a tag exists but the draft
cannot be recovered, leave the tag unchanged and ask a maintainer to recover
the draft for that exact commit.

## License

MIT
