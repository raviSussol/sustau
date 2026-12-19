#!/usr/bin/env node
// APP-10: make the update key (specs/design/release.md, The key's form). An Ed25519 pair from Node's own crypto: the
// private half goes, as PKCS#8 PEM readable only by you, to a file outside the repository, for the SUSTAU_UPDATE_KEY
// secret and one offline backup; only the public half is printed, as its raw 32 bytes in base64, for UPDATE_KEY in
// crates/sustau-core/src/update.rs. Run once; a new key means every installed copy updates by hand once more.
//
//   node scripts/release/update-key.mjs ~/sustau-update-key.pem
import { generateKeyPairSync } from "node:crypto";
import { existsSync, writeFileSync } from "node:fs";
import { dirname, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const fail = (why) => {
  console.error(`update-key: ${why}`);
  process.exit(1);
};

const [, , out] = process.argv;
if (!out) fail("usage: node scripts/release/update-key.mjs <private-key-file, outside the repository>");
const repo = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const file = resolve(out);
const inside = relative(repo, file);
if (!inside.startsWith("..") && !inside.startsWith("/")) fail(`${file} is inside the repository; put it elsewhere`);
if (existsSync(file)) fail(`${file} already exists; a key is never overwritten`);

const { publicKey, privateKey } = generateKeyPairSync("ed25519");
// mode 600, and `wx`: never over an existing file
writeFileSync(file, privateKey.export({ type: "pkcs8", format: "pem" }), { mode: 0o600, flag: "wx" });
// an Ed25519 SubjectPublicKeyInfo ends with the raw 32-byte key
const raw = publicKey.export({ type: "spki", format: "der" }).subarray(-32);

console.error(`update-key: the private half is in ${file} (only you can read it)`);
console.log(raw.toString("base64"));
