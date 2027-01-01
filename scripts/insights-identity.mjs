import { createPublicKey, verify } from "node:crypto";

const issuer = "https://token.actions.githubusercontent.com";
const audience = "api://AzureADTokenExchange";
const decode = part => JSON.parse(Buffer.from(part, "base64url").toString());

export function verifyIdentity(token, keys, sha) {
  const denied = new Error("Invalid deployment identity");
  const parts = token.split(".");
  if (parts.length !== 3) throw denied;
  const [header, payload, signature] = parts;
  const { kid, alg } = decode(header);
  const key = keys.find(k => k.kid === kid && k.kty === "RSA");
  if (!key || alg !== "RS256" || !verify("RSA-SHA256", Buffer.from(header + "." + payload),
    createPublicKey({ key, format: "jwk" }), Buffer.from(signature, "base64url"))) throw denied;

  const expected = {
    iss: issuer, aud: audience,
    repository_id: "1503856093", repository_owner_id: "1965019",
    sub: "repo:jwh3times@1965019/fennec-racing@1503856093:environment:insights-rehearsal",
    environment: "insights-rehearsal", event_name: "push", ref: "refs/heads/main",
    workflow_ref: "jwh3times/fennec-racing/.github/workflows/main.yml@refs/heads/main",
    sha, workflow_sha: sha,
  };
  const claims = decode(payload);
  const now = Date.now() / 1000;
  if (!Number.isFinite(claims.nbf) || claims.nbf > now ||
      !Number.isFinite(claims.exp) || claims.exp <= now ||
      Object.entries(expected).some(([name, value]) => claims[name] !== value)) throw denied;
}

export async function authorize(sha) {
  try {
    const url = new URL(process.env.ACTIONS_ID_TOKEN_REQUEST_URL);
    url.searchParams.set("audience", audience);
    const response = await fetch(url, {
      redirect: "error", headers: { Authorization: "Bearer " + process.env.ACTIONS_ID_TOKEN_REQUEST_TOKEN },
    });
    const jwks = await fetch(issuer + "/.well-known/jwks", { redirect: "error" });
    if (!response.ok || !jwks.ok) throw new Error();
    verifyIdentity((await response.json()).value, (await jwks.json()).keys, sha);
  } catch {
    // Never include token fragments or provider responses in logs.
    throw new Error("Unable to verify GitHub deployment identity");
  }
}
