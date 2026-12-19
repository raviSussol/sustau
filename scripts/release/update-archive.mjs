#!/usr/bin/env node
// APP-10: the update archive (specs/design/release.md, Build and delivery), in two steps the release workflow runs in
// separate jobs, so the update key never shares a runner with the build and its dependencies.
//
//   node scripts/release/update-archive.mjs pack <sustau.app> <version> <out-dir>
//     The build's job (macOS, no secret): packs the verified app as sustau-<version>.zip (`ditto -c -k --keepParent`),
//     then unpacks it and checks the app inside with scripts/release/verify.sh, as an installed copy will.
//
//   SUSTAU_UPDATE_KEY="$(cat key.pem)" node scripts/release/update-archive.mjs sign <sustau-version.zip> <version>
//     The signing job (any OS; Node's built-ins only, no `npm ci`, nothing from the build but the zip): signs it,
//     Ed25519 over the zip's bytes, as sustau-<version>.zip.sig (the raw 64 bytes), with the private key (PKCS#8
//     PEM), and checks the signature against the public key built into the app (UPDATE_KEY in
//     crates/sustau-core/src/update.rs).
//
// A local `npm run release:build` makes no archive. SUSTAU_UPDATE_PUBLIC (base64) checks `sign` against another
// public key, to try it with a throwaway pair on your own Mac; on CI (GITHUB_ACTIONS) it's refused.
import { execFileSync } from "node:child_process";
import { createPrivateKey, createPublicKey, sign, verify } from "node:crypto";
import { mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const fail = (why) => {
  console.error(`update-archive: ${why}`);
  process.exit(1);
};
const repo = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const [, , mode, ...args] = process.argv;

if (mode === "pack") pack(...args);
else if (mode === "sign") signArchive(...args);
else fail("usage: update-archive.mjs pack <sustau.app> <version> <out-dir> | sign <sustau-<version>.zip> <version>");

/** The archive, checked as an installed copy will unpack it: one app, at this version, verified as on the .dmg. */
function pack(app, version, out) {
  if (!app || !version || !out) fail("usage: update-archive.mjs pack <sustau.app> <version> <out-dir>");
  const zip = join(resolve(out), `sustau-${version}.zip`);
  const unpacked = mkdtempSync(join(tmpdir(), "sustau-update-"));
  /** Fail without leaving an archive behind. */
  const bad = (why) => {
    for (const f of [zip, unpacked]) rmSync(f, { recursive: true, force: true });
    fail(why);
  };
  const run = (tool, argv) => {
    try {
      execFileSync(tool, argv, { stdio: "inherit" });
    } catch {
      bad(`${tool} failed`);
    }
  };
  run("ditto", ["-c", "-k", "--keepParent", resolve(app), zip]);
  run("ditto", ["-x", "-k", zip, unpacked]);
  const apps = readdirSync(unpacked).filter((n) => n.endsWith(".app"));
  if (apps.length !== 1) bad(`the archive should hold one app, it holds: ${apps.join(", ") || "none"}`);
  run(join(repo, "scripts/release/verify.sh"), [join(unpacked, apps[0]), version]);
  rmSync(unpacked, { recursive: true, force: true });
  console.log(`update-archive: ${zip}, unpacked and verified`);
}

/** The signature, checked against the key the app holds. */
function signArchive(zipArg, version) {
  if (!zipArg || !version) fail("usage: update-archive.mjs sign <sustau-<version>.zip> <version>");
  const zip = resolve(zipArg);
  if (basename(zip) !== `sustau-${version}.zip`) fail(`${basename(zip)} isn't sustau-${version}.zip`);

  // the private key, out of the environment at once
  const pem = process.env.SUSTAU_UPDATE_KEY;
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

  // the public half the app holds: its raw 32 bytes in base64
  const source = readFileSync(join(repo, "crates/sustau-core/src/update.rs"), "utf8");
  const built = source.match(/^pub const UPDATE_KEY: &str = "([^"]*)";$/m)?.[1];
  const other = process.env.SUSTAU_UPDATE_PUBLIC;
  if (other && process.env.GITHUB_ACTIONS) fail("SUSTAU_UPDATE_PUBLIC is refused on CI: only UPDATE_KEY counts");
  if (other) console.error("update-archive: checking against SUSTAU_UPDATE_PUBLIC, not the key built into the app");
  const publicB64 = other || built;
  if (!publicB64) fail("UPDATE_KEY in crates/sustau-core/src/update.rs is empty: no copy could check an update");
  const raw = Buffer.from(publicB64, "base64");
  if (raw.length !== 32) fail(`the public key should be 32 bytes, it's ${raw.length}`);
  // an Ed25519 SubjectPublicKeyInfo: this fixed prefix, then the raw key
  const spki = Buffer.concat([Buffer.from("302a300506032b6570032100", "hex"), raw]);
  const publicKey = createPublicKey({ key: spki, format: "der", type: "spki" });

  let bytes;
  try {
    bytes = readFileSync(zip);
  } catch {
    fail(`can't read ${zip}`);
  }
  const signature = sign(null, bytes, privateKey);
  if (!verify(null, bytes, publicKey, signature)) fail("the signature doesn't verify with the public key in the app");
  writeFileSync(`${zip}.sig`, signature);
  console.log(`update-archive: ${zip}.sig, checked with the app's key`);
}
