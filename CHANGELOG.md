# Changelog

## 0.1.1 (pre-release)

- Update the Pear of Eyes extension icon.

## 0.1.0

- Review working-tree changes, staged changes, revision pairs, and unified patches with inline comments in VS Code or VSCodium. Saving a new comment keeps its thread open for follow-up replies.
- Discuss a diff with Codex or Claude Code, group related requests into a review round, or return private feedback to an existing agent terminal.
- Import GitHub pull requests and Git-backed Phabricator Differential reviews. Select feedback for publication or save it as a pending GitHub review.
- Open and refresh Git-backed Differential revisions with a matching moz-phab login or an editor token. Pear of Eyes applies the active diff in a temporary Git index, preserving staged and working-tree changes.
- Enter a missing or rejected GitHub or Phabricator token in a masked editor prompt, including when launching from a terminal. Pear of Eyes retries the operation and saves the accepted token for that host. Cancelling keeps pending feedback available for later.
- Built pre-release VSIX packages for macOS and Linux on ARM64 and x64. Verified installation and the review workflow in VS Code and VSCodium on Apple Silicon.
