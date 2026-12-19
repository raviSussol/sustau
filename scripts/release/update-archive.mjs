#!/usr/bin/env node
// APP-10: the update archive (specs/design/release.md, Build and delivery). Packs the verified app as
// sustau-<version>.zip (`ditto -c -k --keepParent`) and signs it, Ed25519 over the zip's bytes, as
// sustau-<version>.zip.sig (the raw 64 bytes), with the private key from SUSTAU_UPDATE_KEY (PKCS#8 PEM). Before it
// answers it checks what an installed copy will: the signature against the public key built into the app
// (UPDATE_KEY in crates/sustau-core/src/update.rs), and the app unpacked from the zip with scripts/release/verify.sh.
// The release workflow runs it after `npm run release:build`; a local build makes no archive.
//
//   SUSTAU_UPDATE_KEY="$(cat key.pem)" node scripts/release/update-archive.mjs <sustau.app> <version> <out-dir>
//
// SUSTAU_UPDATE_PUBLIC (base64) checks against another public key instead, to try this with a throwaway pair on your
// own Mac; on CI (GITHUB_ACTIONS) it's refused.
import { execFileSync } from "node:child_process";
import { createPrivateKey, createPublicKey, sign, verify } from "node:crypto";
import { mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const fail = (why) => {
  console.error(`update-archive: ${why}`);
  process.exit(1);
};

const [, , app, version, out] = process.argv;
if (!app || !version || !out) fail("usage: node scripts/release/update-archive.mjs <sustau.app> <version> <out-dir>");
const repo = resolve(dirname(fileURLToPath(import.meta.url)), "../..");

// the public half the app holds: its raw 32 bytes in base64
const source = readFileSync(join(repo, "crates/sustau-core/src/update.rs"), "utf8");
const built = source.match(/^pub const UPDATE_KEY: &str = "([^"]*)";$/m)?.[1];
const other = process.env.SUSTAU_UPDATE_PUBLIC;
if (other && process.env.GITHUB_ACTIONS) fail("SUSTAU_UPDATE_PUBLIC is refused on CI: a release checks only UPDATE_KEY");
if (other) console.error("update-archive: checking against SUSTAU_UPDATE_PUBLIC, not the key built into the app");
const publicB64 = other || built;
if (!publicB64) fail("UPDATE_KEY in crates/sustau-core/src/update.rs is empty: no copy could check an update");
const raw = Buffer.from(publicB64, "base64");
if (raw.length !== 32) fail(`the public key should be 32 bytes, it's ${raw.length}`);
// an Ed25519 SubjectPublicKeyInfo: this fixed prefix, then the raw key
const publicKey = createPublicKey({
  key: Buffer.concat([Buffer.from("302a300506032b6570032100", "hex"), raw]),
  format: "der",
  type: "spki",
});

const pem = process.env.SUSTAU_UPDATE_KEY;
// the tools run below (ditto, verify.sh and what it runs) never see the private key
delete process.env.SUSTAU_UPDATE_KEY;
if (!pem) fail("SUSTAU_UPDATE_KEY (the private key, PKCS#8 PEM) isn't set");
let privateKey;
try {
  privateKey = createPrivateKey(pem);
} catch {
  fail("SUSTAU_UPDATE_KEY isn't a private key in PEM");
}
const type = privateKey.asymmetricKeyType;
if (type !== "ed25519") fail(`SUSTAU_UPDATE_KEY is ${type}, not ed25519`);

const zip = join(resolve(out), `sustau-${version}.zip`);
const sig = `${zip}.sig`;
const unpacked = mkdtempSync(join(tmpdir(), "sustau-update-"));
/** Run a tool; if it fails, the archive isn't kept. */
const run = (tool, args) => {
  try {
    execFileSync(tool, args, { stdio: "inherit" });
  } catch {
    bad(`${tool} failed`);
  }
};
/** Fail without leaving an archive behind. */
const bad = (why) => {
  for (const f of [zip, sig, unpacked]) rmSync(f, { recursive: true, force: true });
  fail(why);
};

try {
  run("ditto", ["-c", "-k", "--keepParent", resolve(app), zip]);
  const bytes = readFileSync(zip);
  const signature = sign(null, bytes, privateKey);
  if (!verify(null, bytes, publicKey, signature)) bad("the signature doesn't verify with the public key in the app");
  writeFileSync(sig, signature);

  // what an installed copy will unpack: one app, at this version, ad-hoc signed and verified as on the .dmg
  run("ditto", ["-x", "-k", zip, unpacked]);
  const apps = readdirSync(unpacked).filter((n) => n.endsWith(".app"));
  if (apps.length !== 1) bad(`the archive should hold one app, it holds: ${apps.join(", ") || "none"}`);
  run(join(repo, "scripts/release/verify.sh"), [join(unpacked, apps[0]), version]);
} catch (e) {
  bad(String(e?.message ?? e));
}
rmSync(unpacked, { recursive: true, force: true });
console.log(`update-archive: ${zip} and its signature, checked with the app's key`);
