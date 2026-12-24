// SPDX-License-Identifier: Apache-2.0
// Measures what a free session's restore point holds and what comparing a
// folder against it costs (paneles-a-un-gesto 2.1). The figures of
// docs/qa/2026-12-24-cambios-de-una-sesion-medida.md come from here.
//
// It builds its own fixture in the directory it is given: a repository of
// <files> files, what a person leaves around before a session, the point taken
// the way `core/meltemid/src/checkpoints.rs` takes it, and what a session then
// changes. It reads no project of anybody's, starts no daemon and no agent,
// and uses no network. Node only, no dependency.
//
//   node scripts/measure-session-changes.mjs <empty-work-directory> [files]
//
// Prints one JSON report. Times are the median of five runs, in milliseconds.
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  rmSync,
  statSync,
  unlinkSync,
  renameSync,
  writeFileSync,
  appendFileSync,
} from "node:fs";
import { join } from "node:path";

const [, , workdir, filesArg] = process.argv;
const FILES = Number(filesArg ?? 50000);
const repo = join(workdir, `repo-${FILES}`);
const outside = join(workdir, `outside-${FILES}`);
const emptyGlobal = join(workdir, "empty-gitconfig");
rmSync(repo, { recursive: true, force: true });
rmSync(outside, { recursive: true, force: true });
mkdirSync(repo, { recursive: true });
mkdirSync(outside, { recursive: true });
writeFileSync(emptyGlobal, "");

const baseEnv = { ...process.env, GIT_CONFIG_GLOBAL: emptyGlobal };
delete baseEnv.GIT_INDEX_FILE;

function git(args, { env = {}, ok = [0], cwd = repo } = {}) {
  const started = process.hrtime.bigint();
  const out = spawnSync("git", args, {
    cwd,
    env: { ...baseEnv, ...env },
    encoding: "utf-8",
    maxBuffer: 1 << 30,
  });
  const ms = Number(process.hrtime.bigint() - started) / 1e6;
  if (!ok.includes(out.status)) {
    throw new Error(`git ${args.join(" ")} -> ${out.status}\n${out.stderr}`);
  }
  return { stdout: out.stdout, ms };
}

function median(values) {
  const sorted = [...values].sort((a, b) => a - b);
  return sorted[Math.floor(sorted.length / 2)];
}

/** Runs `step` five times and answers the median, in milliseconds. */
function timed(step, runs = 5) {
  const all = [];
  for (let i = 0; i < runs; i += 1) {
    const started = process.hrtime.bigint();
    step();
    all.push(Number(process.hrtime.bigint() - started) / 1e6);
  }
  return Math.round(median(all));
}

const sha = (path) => createHash("sha256").update(readFileSync(path)).digest("hex");
const report = {};

// ---------------------------------------------------------------- the fixture
const line = (i, j) => `export const value_${i}_${j} = ${i * 31 + j}; // ${"x".repeat(40)}\n`;
let bytes = 0;
const started = Date.now();
for (let i = 0; i < FILES; i += 1) {
  const dir = join(repo, "src", `pkg${String(i % 500).padStart(3, "0")}`);
  if (i < 500) mkdirSync(dir, { recursive: true });
  let body = "";
  for (let j = 0; j < 20; j += 1) body += line(i, j);
  writeFileSync(join(dir, `file${i}.ts`), body);
  bytes += body.length;
}
writeFileSync(join(repo, ".gitignore"), "build/\n*.log\n");
report.fixture = { files: FILES, megabytes: Math.round(bytes / 1e6), secondsToWrite: Math.round((Date.now() - started) / 1000) };

git(["init", "-q", "-b", "main"]);
git(["config", "user.email", "measure@meltemi.test"]);
git(["config", "user.name", "Meltemi Measure"]);
git(["add", "-A"]);
git(["commit", "-q", "-m", "fixture"]);

// What the person had in the folder before the session started.
mkdirSync(join(repo, "build"), { recursive: true });
for (let i = 0; i < 2000; i += 1) writeFileSync(join(repo, "build", `out${i}.o`), "ignored\n");
writeFileSync(join(repo, "debug.log"), "ignored by pattern\n");
writeFileSync(join(repo, "untracked-before.md"), "an untracked note the person had\n");
mkdirSync(join(repo, "drafts"), { recursive: true });
writeFileSync(join(repo, "drafts", "idea.md"), "a draft in an untracked folder\n");
appendFileSync(join(repo, "src", "pkg000", "file0.ts"), "// modified, not staged\n");
appendFileSync(join(repo, "src", "pkg001", "file1.ts"), "// staged\n");
git(["add", "src/pkg001/file1.ts"]);
appendFileSync(join(repo, "src", "pkg001", "file1.ts"), "// and modified again after staging\n");
unlinkSync(join(repo, "src", "pkg002", "file2.ts"));

const indexPath = join(repo, ".git", "index");
const state = () => ({
  index: sha(indexPath),
  head: git(["rev-parse", "HEAD"]).stdout.trim(),
  branches: git(["for-each-ref", "refs/heads"]).stdout,
  stash: git(["stash", "list"]).stdout,
  status: git(["status", "--porcelain"], { env: { GIT_OPTIONAL_LOCKS: "0" } }).stdout,
  objects: git(["count-objects", "-v"]).stdout,
});

// ------------------------------------------ the restore point, as the daemon takes it
// Mirrors `core/meltemid/src/checkpoints.rs::create`: a scratch index under
// `.meltemi/checkpoints/`, seeded from HEAD, `add -A`, a commit with no branch.
const before = state();
const cpDir = join(repo, ".meltemi", "checkpoints");
mkdirSync(cpDir, { recursive: true });
const scratchIn = join(cpDir, "index-session-mock-agent");
const ref = "refs/meltemi/checkpoints/free/session-mock-agent";
const env = { GIT_INDEX_FILE: scratchIn };
let createMs = 0;
createMs += git(["read-tree", "HEAD"], { env }).ms;
createMs += git(["add", "-A"], { env }).ms;
const tree = git(["write-tree"], { env });
createMs += tree.ms;
const commit = git(["commit-tree", tree.stdout.trim(), "-p", before.head, "-m", "meltemi checkpoint"]);
createMs += commit.ms;
createMs += git(["update-ref", ref, commit.stdout.trim()]).ms;
rmSync(scratchIn, { force: true });
writeFileSync(join(cpDir, "registry.jsonl"), '{"change":"free"}\n');
const afterCreate = state();
const pointSha = commit.stdout.trim();

const held = new Set(git(["ls-tree", "-r", "--name-only", "-z", ref]).stdout.split("\0").filter(Boolean));
const show = (path) => git(["show", `${ref}:${path}`]).stdout;
report.restorePoint = {
  millisecondsToTake: Math.round(createMs),
  entries: held.size,
  holdsUntrackedFile: held.has("untracked-before.md"),
  holdsFileOfUntrackedFolder: held.has("drafts/idea.md"),
  holdsIgnoredFolder: [...held].some((p) => p.startsWith("build/")),
  holdsIgnoredByPattern: held.has("debug.log"),
  holdsItsOwnScratchIndex: [...held].some((p) => p.startsWith(".meltemi/checkpoints/index-")),
  holdsTheRegistry: held.has(".meltemi/checkpoints/registry.jsonl"),
  holdsFileDeletedInTheFolder: held.has("src/pkg002/file2.ts"),
  unstagedEditIsInThePoint: show("src/pkg000/file0.ts").includes("modified, not staged"),
  stagedThenEditedHoldsTheFolderVersion: show("src/pkg001/file1.ts").includes("modified again after staging"),
  indexUntouched: before.index === afterCreate.index,
  headAndBranchesUntouched: before.head === afterCreate.head && before.branches === afterCreate.branches,
  stashUntouched: before.stash === afterCreate.stash,
  looseObjectsWritten: afterCreate.objects !== before.objects,
};

// --------------------------------------------------- what the session then does
appendFileSync(join(repo, "src", "pkg010", "file10.ts"), "// the agent edited this\n");
appendFileSync(join(repo, "src", "pkg011", "file11.ts"), "// and this\n");
appendFileSync(join(repo, "untracked-before.md"), "the agent added a line to the person's note\n");
writeFileSync(join(repo, "src", "pkg010", "new-module.ts"), "export const added = true;\n".repeat(30));
unlinkSync(join(repo, "src", "pkg012", "file12.ts"));
renameSync(join(repo, "src", "pkg013", "file13.ts"), join(repo, "src", "pkg013", "renamed13.ts"));
writeFileSync(join(repo, "logo.bin"), Buffer.from([0, 1, 2, 3, 0, 255, 254, 0, 9, 9]));
writeFileSync(join(repo, "build", "artifact.o"), "ignored output of the session\n");
const expected = [
  "M src/pkg010/file10.ts",
  "M src/pkg011/file11.ts",
  "M untracked-before.md",
  "A src/pkg010/new-module.ts",
  "D src/pkg012/file12.ts",
  "D src/pkg013/file13.ts",
  "A src/pkg013/renamed13.ts",
  "A logo.bin",
].sort();

const quiet = ["-c", "core.splitIndex=false", "-c", "core.fsmonitor=false", "-c", "core.untrackedCache=false", "-c", "index.sparse=false"];
const beforeCompare = state();

// (a) The obvious command, for scale: tree against the folder through the
// person's own index. It cannot see what is untracked.
const naive = () => git(["diff", "--name-status", "--no-renames", ref], { env: { GIT_OPTIONAL_LOCKS: "0" } }).stdout;
const naiveNames = naive().trim().split("\n").map((l) => l.replace("\t", " ")).sort();
report.naiveDiff = {
  milliseconds: timed(() => naive()),
  lists: naiveNames,
  missesWhatIsUntracked: !naiveNames.includes("A src/pkg010/new-module.ts"),
  callsAnUntrackedFileOfThePointDeleted: naiveNames.includes("D untracked-before.md"),
};

// What the daemon itself writes in the folder is not what the session changed.
const OWN = [".", ":(exclude).meltemi/checkpoints", ":(exclude).meltemi/worktrees", ":(exclude).meltemi/edits"];

/** Compares the point against the folder through a private index outside the repository. */
function compare(prepare) {
  const index = join(outside, `index-${Math.random().toString(16).slice(2)}`);
  const env = { GIT_INDEX_FILE: index };
  const prepared = prepare(index, env);
  // The plumbing does not read a file whose date it does not know: it calls it
  // modified. Refreshing the private index is what reads those, once.
  const refreshed = git([...quiet, "update-index", "-q", "--refresh"], { env, ok: [0, 1] });
  const changed = git([...quiet, "diff-files", "--no-ext-diff", "--no-textconv", "--no-renames", "--raw", "--numstat", "-z", "--", ...OWN], { env });
  const others = git([...quiet, "ls-files", "--others", "--exclude-standard", "-z", "--", ...OWN], { env });
  rmSync(index, { force: true });
  const names = [];
  const parts = changed.stdout.split("\0").filter(Boolean);
  let numstat = "";
  for (let i = 0; i < parts.length; i += 1) {
    if (parts[i].startsWith(":")) {
      names.push(`${parts[i].split(" ").pop()} ${parts[i + 1]}`);
      i += 1;
    } else {
      numstat += `${parts[i].replaceAll("\t", " ")}; `;
    }
  }
  for (const path of others.stdout.split("\0").filter(Boolean)) names.push(`A ${path}`);
  return {
    names: names.sort(),
    ms: { prepare: prepared, refresh: refreshed.ms, changed: changed.ms, untracked: others.ms },
    numstat,
  };
}

// (b) A private index read from the point alone: it knows no file's date, so
// every file is read and hashed again.
const cold = (index, env) => git([...quiet, "read-tree", pointSha], { env }).ms;
// (c) A private index that starts as a COPY of the person's: what matches the
// point keeps the dates their index already had, so only what differs is read.
const warm = (index, env) => {
  const started = process.hrtime.bigint();
  copyFileSync(indexPath, index);
  git([...quiet, "read-tree", "--reset", pointSha], { env });
  return Number(process.hrtime.bigint() - started) / 1e6;
};

for (const [name, prepare] of [["privateIndexFromThePoint", cold], ["privateIndexFromACopy", warm]]) {
  const first = compare(prepare);
  const runs = [];
  for (let i = 0; i < 5; i += 1) runs.push(compare(prepare).ms);
  const med = (key) => Math.round(median(runs.map((r) => r[key])));
  const total = Math.round(median(runs.map((r) => r.prepare + r.refresh + r.changed + r.untracked)));
  report[name] = {
    millisecondsTotal: total,
    millisecondsPrepare: med("prepare"),
    millisecondsRefresh: med("refresh"),
    millisecondsChanged: med("changed"),
    millisecondsUntracked: med("untracked"),
    listsExactlyWhatChanged: JSON.stringify(first.names) === JSON.stringify(expected),
    lists: first.names,
    counts: first.numstat,
  };
}

report.gitStatusForScale = { milliseconds: timed(() => git(["status", "--porcelain"], { env: { GIT_OPTIONAL_LOCKS: "0" } })) };

// The diff of one file through the private index.
{
  const index = join(outside, "index-one");
  const env = { GIT_INDEX_FILE: index };
  copyFileSync(indexPath, index);
  git([...quiet, "read-tree", "--reset", pointSha], { env });
  git([...quiet, "update-index", "-q", "--refresh"], { env, ok: [0, 1] });
  const one = () => git([...quiet, "diff-files", "--no-ext-diff", "--no-textconv", "-p", "--", "src/pkg010/file10.ts"], { env });
  report.diffOfOneFile = { milliseconds: timed(() => one()), bytes: one().stdout.length };
  rmSync(index, { force: true });
}

const afterCompare = state();
report.comparingChangedNothing = {
  index: beforeCompare.index === afterCompare.index,
  headAndBranches: beforeCompare.head === afterCompare.head && beforeCompare.branches === afterCompare.branches,
  stash: beforeCompare.stash === afterCompare.stash,
  status: beforeCompare.status === afterCompare.status,
  objects: beforeCompare.objects === afterCompare.objects,
  nothingLeftOutside: readdirSync(outside).length === 0,
  nothingNewInGitDir: !existsSync(join(repo, ".git", "index.lock")),
};
report.indexBytes = statSync(indexPath).size;

console.log(JSON.stringify(report, null, 2));
