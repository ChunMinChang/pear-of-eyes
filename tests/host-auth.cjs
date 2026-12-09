const v = require("vscode");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const execFile = require("node:util").promisify(require("node:child_process").execFile);
const { join } = require("node:path");

module.exports = async (extension, repo) => {
  await checkPrompt(extension, repo, "https://phabricator.example.test:8443/D7");
  await checkPrompt(extension, repo, "https://github.com/example/demo/pull/7");
};

async function checkPrompt(extension, repo, url) {
  const { backend } = require(join(extension.extensionPath, "out", "rpc.js"));
  const { Reviews } = require(join(extension.extensionPath, "out", "reviews.js"));
  const { deliver } = require(join(extension.extensionPath, "out", "publish.js"));
  const profile = fs.mkdtempSync(join(process.env.PEAR_OF_EYES_TEST_PROFILE, "host-auth-"));
  fs.mkdirSync(join(profile, "bin"));
  const engine = join(profile, "bin", "pear-of-eyes-engine");
  fs.copyFileSync(join(__dirname, "fixtures", "host-auth-engine.cjs"), engine);
  fs.chmodSync(engine, 0o755);
  const saved = new Map();
  const ctx = {
    extensionPath: profile,
    globalStorageUri: v.Uri.file(profile),
    secrets: { get: key => saved.get(key), store: (key, value) => saved.set(key, value) },
  };
  const { origin } = new URL(url);
  const github = origin === "https://github.com";
  const key = "pear-of-eyes:" + origin;
  const answers = [undefined, "test-invalid", "test-valid"];
  const rpc = backend(ctx, async options => {
    assert.equal(options.password, true);
    assert.equal(options.ignoreFocusOut, true);
    assert.ok(options.title.includes(new URL(url).host));
    assert.ok(options.prompt.includes(github ? "github.com/settings/personal-access-tokens/new" : origin + "/conduit/login/"));
    if (github) assert.match(options.prompt, /Pull requests read and write/);
    assert.ok(options.validateInput("   "));
    assert.ok(!saved.has(key), "Only a successful token is stored");
    assert.ok(answers.length, "Unexpected token prompt");
    const value = answers.shift();
    if (value === "test-valid") assert.match(options.placeHolder, /rejected/i);
    // Exercise the native masked prompt with synthetic input and accept or cancel it.
    const cancellation = new v.CancellationTokenSource();
    const timer = setTimeout(() => cancellation.cancel(), 6000);
    try {
      const input = v.window.showInputBox({ ...options, value }, cancellation.token);
      const action = value ? "workbench.action.acceptSelectedQuickOpenItem" : "workbench.action.closeQuickOpen";
      const interval = setInterval(() => void v.commands.executeCommand(action), 500);
      try {
        const answer = await input;
        assert.equal(answer, value, "Native token input returned the expected answer");
        return answer;
      } finally {
        clearInterval(interval);
      }
    } finally {
      clearTimeout(timer);
      cancellation.dispose();
    }
  });
  const pending = { selected: [], payload: { url, operation: "same-publication", comments: [] } };
  if (github) pending.draft = { summary: "Overview", fingerprints: {} };
  const review = { pending: structuredClone(pending), threads: [], suggestions: [], receipts: [] };
  const app = { ctx, rpc, save: async r => r };
  if (github) {
    assert.deepEqual(await Reviews.prototype.host.call(app, origin + "/example/public/pull/1", repo), { id: 42 });
    assert.equal(answers.length, 3, "public reads do not prompt");
  }
  await assert.rejects(deliver(app, review), e => e instanceof v.CancellationError);
  assert.deepEqual(review.pending, pending);
  assert.deepEqual(review.receipts, []);
  await deliver(app, review);
  assert.equal(review.pending, undefined);
  assert.deepEqual([...saved], [[key, "test-valid"]]);
  assert.deepEqual(await Reviews.prototype.host.call(app, url, repo), { id: 42 });
  await assert.rejects(Reviews.prototype.host.call(app, github ? origin + "/example/demo/pull/500" : origin + "/D404", repo), /Revision unavailable/);
  assert.deepEqual(answers, []);
  const requests = fs.readFileSync(join(profile, "requests"), "utf8").trim().split("\n").map(JSON.parse);
  const write = github ? "githubDraftStart" : "publish";
  assert.deepEqual(requests.map(r => r.method), [
    ...(github ? ["import"] : []), write, write, write, write, ...(github ? ["githubDraft"] : []), "import", "import",
  ]);
  assert.ok(requests.filter(r => r.method !== "import").every(r => r.operation === pending.payload.operation));

  if (github) {
    saved.set(key, "test-expired");
    let prompts = 0;
    app.rpc = backend(ctx, async options => {
      assert.equal(++prompts, 1);
      assert.match(options.placeHolder, /rejected/i);
      assert.match(options.prompt, /Pull requests read access/);
      return "test-valid";
    });
    assert.deepEqual(await Reviews.prototype.host.call(app, url, repo), { id: 42 });
    assert.equal(prompts, 1);
    assert.equal(saved.get(key), "test-valid");

    // A valid token scoped to a different repository also gets a 404.
    const privateUrl = origin + "/example/private/pull/8";
    saved.set(key, "test-other-repo");
    prompts = 0;
    let replacement;
    app.rpc = backend(ctx, async options => {
      assert.equal(++prompts, 1, "Offer one replacement for a hidden or missing PR");
      assert.match(options.prompt, /Check the PR URL/);
      assert.doesNotMatch(options.placeHolder, /rejected/i);
      return replacement;
    });
    await assert.rejects(Reviews.prototype.host.call(app, privateUrl, repo), e => e instanceof v.CancellationError);
    assert.equal(saved.get(key), "test-other-repo");

    prompts = 0;
    replacement = "test-valid";
    assert.deepEqual(await Reviews.prototype.host.call(app, privateUrl, repo), { id: 42 });
    assert.equal(saved.get(key), "test-valid");

    saved.set(key, "test-other-repo");
    prompts = 0;
    await assert.rejects(Reviews.prototype.host.call(app, origin + "/example/demo/pull/404", repo), /Check the URL/);
    assert.equal(prompts, 1);
    assert.equal(saved.get(key), "test-other-repo");
  }

  // Send the real launcher's import through the fixture so both providers can
  // exercise the terminal cancellation message without contacting a code host.
  const originalHost = Reviews.prototype.host;
  const cancelledRpc = backend(ctx, async () => undefined);
  Reviews.prototype.host = function(target, checkout) {
    if (target === url) return cancelledRpc("import", { url, repo: checkout });
    return originalHost.call(this, target, checkout);
  };
  try {
    const binary = join(extension.extensionPath, "bin", "pear-of-eyes");
    const args = ["review", "--terminal", "--url", url, "--repo", repo, "--editor", process.env.PEAR_OF_EYES_TEST_EDITOR];
    const provider = github ? "GitHub" : "Phabricator";
    await assert.rejects(execFile(binary, args, { timeout: 30000 }), error => {
      assert.equal(error.code, 1);
      assert.equal(error.stderr.trim(), `pear-of-eyes: ${provider} sign-in cancelled in the editor.`);
      return true;
    });
  } finally {
    Reviews.prototype.host = originalHost;
  }
}
