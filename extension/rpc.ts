import { spawn } from "node:child_process";
import { randomUUID } from "node:crypto";
import { join } from "node:path";
import * as v from "vscode";
import { Call } from "./model";
class HostAuthRequired extends Error {
  constructor(readonly provider: "GitHub" | "Phabricator", message: string, readonly missingPullRequest = false) {
    super(message);
  }
}

export function hostTokenKey(url: string) {
  return "pear-of-eyes:" + new URL(url).origin;
}

export function backend(ctx: v.ExtensionContext, showInputBox = v.window.showInputBox): Call {
  const binary = join(ctx.extensionPath, "bin", "pear-of-eyes-engine");
  const request: Call = <T>(method: string, params: object) =>
    new Promise<T>((resolve, reject) => {
      const id = randomUUID();
      const child = spawn(binary, [ctx.globalStorageUri.fsPath], {
        stdio: ["pipe", "pipe", "pipe"],
      });
      const output: Buffer[] = [],
        errors: Buffer[] = [];
      child.stdout.on("data", (b) => output.push(b));
      child.stderr.on("data", (b) => errors.push(b));
      child.on("error", reject);
      child.stdin.on("error", reject);
      child.on("close", (code) => {
        try {
          if (code !== 0)
            throw Error(
              Buffer.concat(errors).toString() || "Review engine stopped",
            );
          const response = JSON.parse(Buffer.concat(output).toString());
          if (response.id !== id) throw Error("Invalid review engine response");
          if (response.error?.code === -32001)
            throw new HostAuthRequired("Phabricator", response.error.message);
          if (response.error?.code === -32002)
            throw new HostAuthRequired("GitHub", response.error.message, response.error.data?.reason === "pullRequestNotFound");
          if (response.error) throw Error(response.error.message);
          resolve(response.result);
        } catch (e) {
          reject(e);
        }
      });
      child.stdin.end(
        JSON.stringify({ jsonrpc: "2.0", version: 1, id, method, params }),
      );
    });

  return async <T>(method: string, params: object) => {
    let credential: { key: string; value: string } | undefined;
    for (;;) {
      let result: T;
      try {
        result = await request<T>(method, credential ? { ...params, token: credential.value } : params);
      } catch (error) {
        if (!(error instanceof HostAuthRequired) || !("url" in params) || typeof params.url !== "string")
          throw error;
        const url = new URL(params.url);
        if (url.protocol !== "https:" || url.username || url.password) throw error;
        const github = error.provider === "GitHub";
        if (github && url.origin !== "https://github.com") throw error;
        // An inaccessible private PR and a bad URL both return 404. Offer one new token.
        if (error.missingPullRequest && credential) throw error;
        const tokenType = github ? "GitHub personal access token" : "Conduit API token";
        const tokenPage = github ? "https://github.com/settings/personal-access-tokens/new" : url.origin + "/conduit/login/";
        const permission = github
          ? ` Grant Pull requests ${method === "import" || method === "hostInfo" ? "read" : "read and write"} access to the repository.`
          : "";
        const value = await showInputBox({
          title: `${error.provider} access token for ${url.host}`,
          prompt: error.missingPullRequest
            ? `Check the PR URL, or enter a token with access to this repository to retry.${permission} Generate one at ${tokenPage}`
            : `Generate a token at ${tokenPage}.${permission} Paste it here to retry and save it for this host.`,
          placeHolder: !error.missingPullRequest && (credential || ("token" in params && params.token))
            ? `Token rejected. Enter a valid ${tokenType}.` : tokenType,
          password: true,
          ignoreFocusOut: true,
          validateInput: (input) => input.trim() ? undefined : "Enter a token or press Escape to cancel.",
        });
        if (value === undefined) {
          const cancelled = new v.CancellationError();
          cancelled.message = `${error.provider} sign-in cancelled in the editor.`;
          throw cancelled;
        }
        credential = { key: hostTokenKey(url.origin), value: value.trim() };
        continue;
      }
      if (credential) {
        try {
          await ctx.secrets.store(credential.key, credential.value);
        } catch {
          void v.window.showWarningMessage("The operation succeeded, but the editor could not save the access token.");
        }
      }
      return result;
    }
  };
}
