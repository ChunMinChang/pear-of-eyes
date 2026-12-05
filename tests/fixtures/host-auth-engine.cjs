#!/usr/bin/env node
const fs = require("node:fs");
const { join } = require("node:path");
const { id, method, params } = JSON.parse(fs.readFileSync(0, "utf8"));
const { url, operation, token } = params;
fs.appendFileSync(join(process.argv[2], "requests"), JSON.stringify({ method, url, operation }) + "\n");
let response;
const { hostname, pathname } = new URL(url);
if (method === "import" && pathname === "/example/public/pull/1") {
  response = { result: { id: 42 } };
} else if (pathname.endsWith("/pull/404") || (pathname === "/example/private/pull/8" && token !== "test-valid")) {
  response = { error: { code: -32002, message: "Check the URL and the token’s access to this repository.", data: { reason: "pullRequestNotFound" } } };
} else if (pathname === "/D404" || pathname.endsWith("/pull/500")) {
  response = { error: { code: -32000, message: "Revision unavailable" } };
} else if (token !== "test-valid") {
  response = { error: { code: hostname === "github.com" ? -32002 : -32001, message: "Authentication required" } };
} else {
  response = { result: { id: 42 } };
}
console.log(JSON.stringify({ jsonrpc: "2.0", id, ...response }));
