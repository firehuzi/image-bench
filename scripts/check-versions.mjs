#!/usr/bin/env node
// SPEC §15 requires one version across the workspace and tool.json.
// Crates must inherit the workspace version; a literal version is drift.

import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");

function read(relativePath) {
  return readFileSync(resolve(root, relativePath), "utf8");
}

function workspaceVersion() {
  const text = read("Cargo.toml");
  const section = text.match(/\[workspace\.package\]([\s\S]*?)(?=\n\[|$)/);
  if (!section) throw new Error("[workspace.package] not found");
  const match = section[1].match(/^\s*version\s*=\s*"([^"]+)"/m);
  if (!match) throw new Error('no version = "..." under [workspace.package]');
  return match[1];
}

function jsonVersion(relativePath) {
  const data = JSON.parse(read(relativePath));
  if (typeof data.version !== "string") {
    throw new Error('no string "version" field');
  }
  return data.version;
}

function inheritsWorkspaceVersion(relativePath) {
  const text = read(relativePath);
  return /^\s*version(?:\.workspace\s*=\s*true|\s*=\s*\{\s*workspace\s*=\s*true\s*\})/m.test(
    text,
  );
}

const sources = [
  ["Cargo.toml [workspace.package]", workspaceVersion],
  ["tool.json", () => jsonVersion("tool.json")],
];

const versions = new Map();

for (const [label, readVersion] of sources) {
  let version;
  try {
    version = readVersion();
  } catch (error) {
    console.error(`FAIL ${label}: ${error.message}`);
    process.exit(1);
  }
  console.log(`${label}: ${version}`);
  if (!versions.has(version)) versions.set(version, []);
  versions.get(version).push(label);
}

for (const relativePath of ["crates/bench-core/Cargo.toml", "crates/cli/Cargo.toml"]) {
  if (!inheritsWorkspaceVersion(relativePath)) {
    console.error(`FAIL ${relativePath}: must inherit version from the workspace`);
    process.exit(1);
  }
  console.log(`${relativePath}: version.workspace = true`);
}

if (versions.size !== 1) {
  console.error("\nVersion mismatch:");
  for (const [version, labels] of versions) {
    console.error(`  ${version}: ${labels.join(", ")}`);
  }
  process.exit(1);
}

console.log(`\nOK: ${sources.length} declarations agree on ${[...versions.keys()][0]}.`);
