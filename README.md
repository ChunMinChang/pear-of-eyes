<img src="resources/pear-of-eyes.png" alt="A smiling pear wearing round glasses with plus and minus lenses" width="96" height="96">

# Pear of Eyes – Local Code Review with AI

Review local code changes with Codex or Claude Code, discuss the diff line by line, and guide the next edit from your editor. Start with uncommitted changes, a patch, or an existing pull request.

In VS Code or VSCodium, open **Pear of Eyes → Start Local Review → Working tree** to review your first diff. Click beside a changed line to **Save Comment**. Collect related comments across files, then choose **Implement Review Round…** to ask the agent to address them together.

- **Stay in your agent terminal.** Open a diff in Pear of Eyes, leave private feedback, and ask the same terminal session to pick it up when you’re ready.
- **Review a hosted change.** Open a GitHub pull request or Git-backed Phabricator Differential revision. Refine suggestions locally, then select which comments and patches to send.

![A reviewer opens a working-tree diff, saves a comment on retry.js, and refines its wording](docs/demos/local-diff.gif)

The demos show a sample project in VS Code with scripted agent replies. Watch the [inline conversation](#review-a-local-change) or the [terminal-driven review](#keep-the-agent-in-the-original-terminal) for the next steps.

See the [architecture overview](ARCHITECTURE.md) for the engine boundary and code-flow diagrams, and the [project roadmap](ROADMAP.md) for completed work and proposed next steps.

## Install from a VSIX

Use VS Code 1.96 or later, or a compatible VSCodium build. Choose a VSIX matching the operating system and architecture of your editor.

| Platform | VSIX target |
| --- | --- |
| macOS on Apple Silicon | `darwin-arm64` |
| macOS on Intel | `darwin-x64` |
| Linux on ARM64 | `linux-arm64` |
| Linux on x86-64 | `linux-x64` |

A [source build](#build-and-test) creates `dist/pear-of-eyes-<target>.vsix` for the host platform. The 0.1.0 pre-release packages use the filename `pear-of-eyes-0.1.0-<target>.vsix`. All four packages have been checked for the correct native executables. The installed extension has also been tested in VS Code and VSCodium on Apple Silicon.

In the editor, choose **Extensions → … → Install from VSIX** and select your package. From a terminal, use `code --install-extension /path/to/package.vsix` or `codium --install-extension /path/to/package.vsix`. Open a trusted local Git workspace. The extension bundles the Rust engine and launcher and uses Git and sqlite3 from your PATH. Agent actions use your installed, authenticated `codex` or `claude` CLI.

## Open a review from a live agent session

Pear of Eyes includes a native `pear-of-eyes` launcher. After installing the VSIX, run **Pear of Eyes: Copy Agent Launcher Path** from the editor command palette to get its absolute path. A source build also creates `bin/pear-of-eyes`. To use the examples below, add that binary’s directory to your shell’s `PATH`.

An agent can pass feedback from the current conversation and its existing unified diff in one command. This example reviews a suggestion made against `HEAD` in the current repository.

```sh
pear-of-eyes review --editor codium --base HEAD \
  --comment 'As discussed, keep the existing fallback for empty input.' \
  --suggestion fix.patch
```

The editor opens the review, expands the first anchored thread, and shows the comment with its proposed change. The patch stays local until the reviewer uses **Suggestion Actions**. The launcher prints the saved review ID after the editor acknowledges it. For VS Code use `--editor code`. Set `PEAR_OF_EYES_EDITOR` for a persistent default, or pass an absolute editor CLI path.

**Choose what the reviewer sees.** With no source options Pear of Eyes snapshots the working tree. Use `--staged` for the index, `--base REV` for a particular revision, or `--base BASE --head HEAD` to compare revisions. Use `--patch FILE --base REV` when the code under review is itself a unified diff. A separate `--suggestion FILE` is a proposed edit against the resulting reviewed snapshot. For example, an agent can pipe the implementation and attach an additional fix:

```sh
git diff HEAD | pear-of-eyes review --patch - --base HEAD \
  --comment-file feedback.txt --suggestion follow-up.patch
```

**Import several drafts.** The agent can pass the reviewer’s earlier wording through `--comment`, `--comment-file`, or a UTF-8 JSON array supplied with `--drafts`. Each structured draft has a `body` and may include an `author`, a repository-relative `path`, a 1-based inclusive `line` and `endLine`, and a `side` of `RIGHT` (reviewed) or `LEFT` (base). A `replacement` supplies whole lines on the reviewed side, without the final line ending. An empty replacement deletes the selected range. Alternatively a draft can carry unified diff text in `patch`. The following example assumes the reviewed revision contains `src/config.ts`:

```sh
pear-of-eyes review --base HEAD --editor code --drafts - <<'JSON'
[
  {
    "path": "src/config.ts",
    "line": 12,
    "body": "Use the shared default here, as we discussed.",
    "replacement": "  return defaultValue;"
  },
  {
    "path": "src/config.ts",
    "line": 18,
    "body": "Does the caller already validate this value?"
  }
]
JSON
```

An unlocated draft gets an inline anchor when its suggestion (or the reviewed diff) identifies a single range of existing lines. Otherwise Pear of Eyes keeps the comment and its patch together in a review-level thread. Invalid explicit anchors or conflicting patches fail the import before saving the review.

Use `--repo DIR` from outside the checkout and `--title TEXT` to name the review. If the live agent knows its session ID, add `--session codex:ID` or `--session claude:ID` to seed follow-up conversations in that review. The calling agent supplies the relevant chat excerpts directly. Only one input can use stdin per invocation. Run `pear-of-eyes review --help` for the command synopsis.

## Keep the agent in the original terminal

![The editor shows a proposed comment, the reviewer's private request, then the revised code and addressed feedback](docs/demos/terminal-feedback.gif)

Use a **terminal review** when Pear of Eyes is the place to review proposals and your existing terminal is the place to direct the agent. The same review ID follows every revision.

1. **Open the proposal.** The agent can pass the proposed implementation as a patch and its proposed review comments as drafts. Omit `--patch` to review the working tree. To polish feedback for a hosted review, use `--url PR_OR_DIFFERENTIAL_URL` in a matching checkout.

   ```sh
   review_id=$(pear-of-eyes review --terminal --patch implementation.diff --base HEAD --drafts drafts.json)
   ```

   From the corresponding Git checkout, pass the HTTPS review page URL. Use `--repo /path/to/checkout` when launching from another directory.

   ```sh
   pear-of-eyes review --terminal --url https://github.com/OWNER/REPO/pull/123
   pear-of-eyes review --terminal --url https://phabricator.example.org/D123
   ```

   The GitHub importer reads the PR changes and discussion. For Differential, the importer reads the active patch through Conduit and applies it to its Git base using a temporary Git index. If you already use `moz-phab`, Pear of Eyes can use its saved login to import revisions from the same server.

2. **Leave private feedback.** In Pear of Eyes, use **Save Comment** on changed lines or reply to a proposed comment in its thread. For a review-level thread, choose **Leave Private Feedback…** in the sidebar. Save as many comments as needed. Only the reviewer decides which proposed comments and patches to publish later using **Finish Review** on a hosted review.

   To correct a saved comment, hover over its text, click the **Edit Comment** pencil, change the wording, and choose **Update Comment**. **Cancel Edit** keeps the original. Updating previously addressed private feedback makes it pending again.

   To suggest a change to the overview itself, open its thread under **Threads**. In `Discussion.md`, select the passage, right-click and choose **Suggest Replacement Wording…**. Enter your wording or clear the field to request deletion. Pear of Eyes keeps the original overview and saves your suggestion in the same thread. The original terminal agent receives the passage and suggested wording through `pear-of-eyes feedback`. For a code suggestion, choose **Attach Suggested Patch to Overview…** and select a unified diff against the reviewed snapshot.

   To remove a redundant follow-up, hover over that comment, click the **Delete Comment** trash icon, and confirm. Pear of Eyes removes just that message from the saved review and the agent’s feedback report. A thread disappears when its last comment is deleted and it has no attached suggestions.

3. **Direct the agent in the original terminal.** Ask it to run the following command and address the pending feedback. The command works while the editor is closed. It prints JSON with pending message IDs, the review version, thread IDs, 1-based line ranges, selected code, proposed comments and patches, and previous feedback. **Copy Feedback Command** on the review copies the command with its ID.

   ```sh
   pear-of-eyes feedback "$review_id"
   ```

4. **Show the next revision.** After editing the checkout, the agent runs `update` as the last step of its turn. Pear of Eyes refreshes the open review or launches the same editor and reopens the saved review. Pass one `--addressed` per feedback message handled. The reviewer can inspect the result, leave another round of comments, or resolve the thread.

   ```sh
   pear-of-eyes update "$review_id" --working --addressed "$feedback_id"
   ```

   For a revised patch and revised proposed comments, send the new files together. Use the version from `feedback` to catch intervening edits. If the version has changed, read the feedback again.

   ```sh
   pear-of-eyes update "$review_id" --patch revised.diff --drafts revisions.json \
     --if-version "$review_version" --addressed "$feedback_id"
   ```

Each entry in `revisions.json` uses the draft format above. Supply a `threadId` from the report to revise the proposal in that thread, preserving the human replies. For example, `{"threadId":"…","body":"Default the limit to three so callers can omit it.","replacement":"function retryLimit(configured = 3) {"}` updates both the proposed wording and the suggested code. A body-only revision keeps its existing suggestion. Use `"clearSuggestion":true` to withdraw the draft patch. Entries without a thread ID add new proposals. On hosted reviews use `--drafts` for these revisions and keep the host revision as the source.

Plain `pear-of-eyes update "$review_id"` recaptures the saved source. Working-tree and staged updates compare against the original review base, so committed fixes remain visible. A patch review retains its supplied patch text until the agent passes a revised patch or switches to `--working`. The hosted publication picker lists the proposed comments and patches. Private feedback stays in the local review. The launcher keeps the repository, editor command and profile storage path under `$XDG_STATE_HOME/pear-of-eyes/reviews` (default `~/.local/state/pear-of-eyes/reviews`). The saved discussion lives in the editor profile’s review database.

## Review a local change

![The reviewer discusses a default parameter, asks the agent to apply it, and sees the new signature in the diff](docs/demos/agent-conversation.gif)

1. Open **Pear of Eyes** in the activity bar. Choose **Start Local Review**, then **Working tree**, **Staged changes**, or **Compare two revisions**. Working tree includes saved untracked files that Git considers eligible for addition.
2. Expand **Files**, open a diff, and click the gutter comment button beside the lines you want to discuss. Enter your question and choose **Reply to Agent**. The answer appears in that thread. Use **Save Comment** for a local draft. You can revisit either from **Threads**.
3. To make an edit, reply with a direct request or accept the agent’s proposal. Pear of Eyes shows the updated diff and reopens the conversation at the edited lines. A working-tree review also applies the edit to disk. Staged, patch, revision-pair, and hosted reviews keep edits in a local Git snapshot with an exportable patch. If the checkout changes during a working-tree review, Pear of Eyes saves the patch in **Suggestions** for inspection.

   For example, ask “Could we give `configured` a default parameter?” If the agent proposes `retryLimit(configured = 3)` and removing the unused constant, reply “Yes, let’s use that.” You can also request both changes in your first message.

   **Reply to Agent** uses the review’s main agent. For a fresh review, `pear-of-eyes.defaultAgent` selects `codex` (default) or `claude`.
4. **Preview a patch** runs the agent in a disposable worktree. Open the result under **Suggestions**. Use **Suggestion Actions** to export it, apply it to the checkout, or commit it on a new local branch. **Edit current checkout** lets the agent edit that checkout directly and captures a working-tree snapshot afterward.
5. Use **Refresh Review Snapshot** after the code changes. Earlier snapshots remain available from their threads. To move an outdated thread manually, select replacement lines in the latest diff and choose **Re-anchor to Editor Selection** from the thread's sidebar context menu.

## Submit related comments in one round

1. Use **Save Comment** on as many lines or files as needed. These drafts stay local while you review.
2. On the review in the sidebar, choose **Implement Review Round…**. The picker preselects pending comments on current, open threads. Deselect anything you want to keep for later and submit the selection.
3. The main agent receives one request containing the selected comments, their locations, relevant diffs, and prior discussion. Each participating thread receives its own answer. When the agent edits code, Pear of Eyes shows the refreshed diff and keeps one combined patch. Later rounds pick up the remaining drafts. Hosted publication still uses **Finish Review**.

## Main agent and delegation

Each review remembers its active provider and session in local storage. Inline replies, review rounds, and managed **Ask Agent** and **Request Fix** turns resume that conversation across threads and editor restarts. Hover over the review title to see its active session after a managed turn. `pear-of-eyes review --session codex:ID` or `--session claude:ID` starts from an existing conversation. Choosing a different provider or entering another session ID changes the review’s main agent. Each turn launches a CLI process and resumes the saved conversation. The provider must still have access to that session.

You can include a request such as “Use subagents to check the callers and the tests, then integrate their findings.” Codex uses the subagent tools available in your local CLI configuration. For Claude Code, enable `pear-of-eyes.allowClaudeSubagents` to expose the native Agent tool during inline replies, review rounds, and patch previews. The main agent returns the result to Pear of Eyes. [Codex subagents](https://developers.openai.com/codex/subagents/) · [Claude Code subagents](https://code.claude.com/docs/en/sub-agents)

For Claude Code’s experimental **agent teams**, use **Hand off to an open agent terminal** with a team-enabled Claude session. The interactive Claude terminal manages teammates, messaging, and their lifecycle. [Claude Code agent teams](https://code.claude.com/docs/en/agent-teams)

## Review a hosted change

### Set a GitHub access token

Public PRs open anonymously. When a PR may be private, a token is rejected, or you save a draft or publish, Pear of Eyes automatically opens a masked GitHub token prompt in the editor. This also works for terminal-launched reviews. Paste a token for the repository and press **Enter** to retry. If GitHub returns a 404, check the PR URL or try a token with access to that repository, even if you already have a token saved. If the replacement also gets a 404, Pear of Eyes shows the error and keeps your saved token. After a successful retry the editor saves the new token for github.com. Press **Escape** to cancel and keep your local feedback. To configure a token manually, use the following steps.

1. On GitHub, create a fine-grained personal access token. Choose the PR’s base repository owner under **Resource owner**, select the target repository under **Repository access**, and set **Repository permissions → Pull requests → Read and write**. Generate and copy the token. If the organization requires approval, wait for approval before saving a draft. [Create a token](https://github.com/settings/personal-access-tokens/new) · [GitHub review permissions](https://docs.github.com/en/rest/pulls/reviews#create-a-review-for-a-pull-request)
2. Open a trusted workspace in VS Code or VSCodium. Press **⌘⇧P** on macOS or **Ctrl+Shift+P** on Windows or Linux and run **Pear of Eyes: Set Host Access Token**.
3. Accept `https://github.com` at the **HTTPS code host origin** prompt. Paste the token into the masked **Access token** prompt and press **Enter**. To replace or remove it, run the same command again and enter the new token or submit an empty value.

For a public repository you contribute to as an outside collaborator or nonmember, GitHub supports a **classic** token with the `public_repo` scope, subject to organization policy. Enter it in Pear of Eyes using the same steps. [GitHub token limitations](https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/managing-your-personal-access-tokens#fine-grained-personal-access-tokens-limitations) · [GitHub token scopes](https://docs.github.com/en/apps/oauth-apps/building-oauth-apps/scopes-for-oauth-apps#available-scopes)

Pear of Eyes stores the token in the editor’s secret storage for that origin. Git fetch, clone and push use your Git credentials.

### Sign in to Phabricator

Open the Differential revision from the editor or with the terminal launcher. If Phabricator requires a token or rejects an expired one, Pear of Eyes opens a masked input box in the editor. Generate a Conduit API token at the address shown (for Mozilla, use the link below), paste it, and press **Enter**. Pear of Eyes retries the operation and saves the token in editor secret storage for that HTTPS origin after success. Press **Escape** to cancel. You can resume a pending publication through **Finish Review**. [Generate a Mozilla Phabricator token](https://phabricator.services.mozilla.com/conduit/login/)

For imports and refreshes, Pear of Eyes uses the editor token when configured. It can also read a matching login from `~/.arcrc` set up by `moz-phab install-certificate`. Publishing uses the editor token. You can replace or remove it with **Pear of Eyes: Set Host Access Token** and the server’s HTTPS origin.

For example, run this inside a Firefox Git checkout that contains the base of the Mozilla revision:

```sh
pear-of-eyes review --terminal --url https://phabricator.services.mozilla.com/D338350
```

### Open a review and share feedback

Open **Open Hosted Review** with a github.com pull request URL or a Differential revision URL ending in a D-number. Select a matching checkout or clone into Pear of Eyes storage. Differential import needs an accessible Git base commit. The active diff and available discussion are imported locally.

Edits made through **Reply to Agent** accumulate in a single local patch against the imported revision. **Refresh Review Snapshot** keeps those edits while the source revision is the same. If the source changes, the refreshed diff shows the new revision and the earlier patch is still available under **Suggestions**.

For a GitHub draft, choose **Finish Review → Save as draft on GitHub**. Select the overview comments, inline comments and patches to include, add an optional summary, inspect the preview, and choose **Save draft**. **Open draft on GitHub** takes you to the PR’s **Files changed** tab, where you can finish editing and submit the review. Private wording suggestions and terminal feedback stay local.

To revise the same pending review, use **Finish Review → Update draft on GitHub**. Deselecting a previously uploaded Pear of Eyes comment removes it from the draft. Comments added directly on GitHub stay there. Pear of Eyes checks for conflicting edits and remembers the review ID across editor restarts.

To publish immediately, use **Finish Review** and choose **Publish review** on GitHub. Select the comments and suggestions, choose a verdict, and inspect the outgoing review. A second **Publish** action submits it. GitHub receives eligible replacements as native suggestions. Other patches appear as diff blocks. On Phabricator your proposed comments and private terminal feedback stay local while you draft. When you confirm publication, Pear of Eyes sends the selected feedback through Conduit. Differential can also submit your outstanding server-side inline drafts when publishing inline feedback.

To publish a larger change, commit the suggestion locally and choose **Publish companion review** in its actions. For GitHub, specify a writable repository in the same fork network. Pear of Eyes pushes a new branch and opens a PR against the original contributor's head branch. For Differential it creates a revision containing the suggestion patch and a link to the original review.

## Storage and recovery

Drafts, agent replies, patches, managed clones and publication receipts live in the extension's global storage for the editor profile. Stable Git objects are retained under `refs/pear-of-eyes/snapshots/` in each reviewed repository. Commits requested by a reviewer appear under `pear-of-eyes/suggestion-…`. Reload Saved Reviews picks up another window's changes.

A failed patch application leaves the suggestion available for export. A changed remote base or head requires refreshing and previewing again. Successful publishing steps have local receipts. If the connection breaks during an uncertain write, the engine reports its pending receipt. Inspect the remote review or branch before retrying. Remove that pending file only after verifying the operation did not take effect.

## Build and test

Use Node.js 22 or later with npm, stable Rust, Git and sqlite3. From this directory run:

```sh
npm ci
npm run package
npm test
```

The package command compiles TypeScript and the locked Rust dependencies, bundles both native executables and writes a VSIX for the host platform to `dist/`. The editor uses the stable VS Code API with a minimum version of 1.96. The versioned JSON-RPC interface travels over a child process's standard streams. Review storage, Git operations, agent adapters and code-host operations live under engine/src.

## Verification

After packaging, run `npm run test:codium` for a fresh VSCodium profile and `npm run test:vscode` for the minimum supported VS Code version. The latter downloads VS Code on its first run. The tests install the VSIX, open a native diff, save a comment, request a fixture-agent fix, preview and commit the suggestion on a separate branch, and verify both moved and outdated thread anchors.

The engine tests exercise both agent CLI protocols with fixture executables and both publication APIs with fixture responses. A public GitHub PR import was also exercised against octocat/Hello-World. In some Differential installations the API leaves inline feedback as server drafts. Pear of Eyes checks that the posted inlines appear in the revision and reports any drafts awaiting submission on the host. Authenticated agent generation, remote review publication, and companion creation require the reviewer's account and host permissions.

For a different code host, select **Start Local Review → Import a patch file**, choose its Git base, and review the result. Export suggestions from the sidebar to share with that host. To hand feedback to an existing interactive agent, select **Hand off to an open agent terminal**. Pear of Eyes focuses the selected terminal with the prompt on your clipboard so you can paste and submit it.

Before publication Pear of Eyes saves the selected payload locally. Opening **Finish Review** after an interruption lets you inspect and resume that same submission. A Differential installation that omits the side of an imported inline comment will show its path and line in **Threads**, where you can re-anchor it to the correct side.

## License

Pear of Eyes’s source code is licensed under the [Mozilla Public License 2.0](https://www.mozilla.org/MPL/2.0/).
