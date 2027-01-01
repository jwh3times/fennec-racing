import assert from "node:assert/strict";
import { generateKeyPairSync, sign } from "node:crypto";
import test from "node:test";
import { verifyIdentity } from "./insights-identity.mjs";

test("only a signed main deployment token for this immutable environment authorizes the release", () => {
  const sha = "a".repeat(40);
  const now = Math.floor(Date.now() / 1000);
  const claims = {
    iss: "https://token.actions.githubusercontent.com", aud: "api://AzureADTokenExchange",
    sub: "repo:jwh3times@1965019/fennec-racing@1503856093:environment:insights-rehearsal",
    repository_id: "1503856093", repository_owner_id: "1965019",
    workflow_ref: "jwh3times/fennec-racing/.github/workflows/main.yml@refs/heads/main",
    environment: "insights-rehearsal", ref: "refs/heads/main", event_name: "push",
    sha, workflow_sha: sha, nbf: now - 60, exp: now + 300,
  };
  const { privateKey, publicKey } = generateKeyPairSync("rsa", { modulusLength: 2048 });
  const keys = [{ ...publicKey.export({ format: "jwk" }), kid: "fixture" }];
  const encode = data => Buffer.from(JSON.stringify(data)).toString("base64url");
  function token(overrides = {}) {
    const input = encode({ alg: "RS256", kid: "fixture" }) + "." + encode({ ...claims, ...overrides });
    return input + "." + sign("RSA-SHA256", Buffer.from(input), privateKey).toString("base64url");
  }
  verifyIdentity(token(), keys, sha);
  for (const key of Object.keys(claims)) {
    const bad = key === "exp" ? now - 10 : key === "nbf" ? now + 60 : "other";
    assert.throws(() => verifyIdentity(token({ [key]: bad }), keys, sha), /identity/, key);
  }
  assert.throws(() => verifyIdentity(token().split(".").slice(0, 2).join(".") + ".AAAA", keys, sha), /identity/);
});
